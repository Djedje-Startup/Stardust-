//! Serveur Stardust v1.
//!
//!   stardust_v1                              démarre le serveur
//!   stardust_v1 generer-cles <fichier.env>   ajoute des clés NEUVES au fichier (jamais affichées)
//!   stardust_v1 creer-admin-plateforme <email> <nom>   mot de passe lu sur l'entrée standard
//!   stardust_v1 cle-publique-licences <environnement>  clé PUBLIQUE de licence, à livrer
//!                                            avec DjeDje (cles/licences.json) ; rien de secret
//!
//! Variables : DATABASE_URL_V1_APP, STARDUST_URL_PUBLIQUE, STARDUST_CLE_JETONS,
//! STARDUST_CLE_LICENCES, STARDUST_CLE_HMAC_LICENCES, [STARDUST_ADRESSE],
//! [STARDUST_REGISTRE_ENTITES]. Aucune n'a de valeur de repli.

use stardust_server::v1::{self, auth, crypto, Etat};
use std::io::Write;

fn quitter(message: &str) -> ! {
    eprintln!("stardust_v1 : {message}");
    std::process::exit(1)
}

#[tokio::main]
async fn main() {
    dotenv::dotenv().ok();
    env_logger::init();
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("generer-cles") => {
            let chemin = args.get(2).unwrap_or_else(|| quitter("usage : generer-cles <fichier.env>"));
            // N'ajoute que les clés absentes : une clé existante n'est jamais remplacée.
            let existant = std::fs::read_to_string(chemin).unwrap_or_default();
            let present = |nom: &str| existant.lines().any(|l| l.trim_start().starts_with(&format!("{nom}=")));
            let mut f = std::fs::OpenOptions::new().append(true).create(true).open(chemin)
                .unwrap_or_else(|e| quitter(&format!("{chemin} : {e}")));
            type Generateur = fn() -> Vec<u8>;
            let cles: [(&str, Generateur); 5] = [
                ("STARDUST_CLE_JETONS", crypto::Signataire::nouvelle_pkcs8),
                ("STARDUST_CLE_LICENCES", crypto::Signataire::nouvelle_pkcs8),
                ("STARDUST_CLE_HMAC_LICENCES", || crypto::aleatoire::<32>().to_vec()),
                ("STARDUST_CLE_CHIFFREMENT", || crypto::aleatoire::<32>().to_vec()),
                // D-18 : clé maîtresse des clés de données des organisations.
                ("STARDUST_KEK", || crypto::aleatoire::<32>().to_vec()),
            ];
            let mut ajoutees = Vec::new();
            for (nom, generer) in cles {
                if !present(nom) {
                    writeln!(f, "{nom}={}", crypto::b64(&generer())).unwrap();
                    ajoutees.push(nom);
                }
            }
            println!("clés ajoutées à {chemin} : {ajoutees:?}");
        }
        Some("cle-publique-licences") => {
            let environnement = args.get(2).unwrap_or_else(|| quitter("usage : cle-publique-licences <developpement|production>"));
            let pkcs8 = std::env::var("STARDUST_CLE_LICENCES").unwrap_or_else(|_| quitter("variable STARDUST_CLE_LICENCES absente"));
            let pkcs8 = crypto::de_b64(pkcs8.trim()).unwrap_or_else(|| quitter("STARDUST_CLE_LICENCES : base64url attendu"));
            let s = crypto::Signataire::depuis_pkcs8(&pkcs8).unwrap_or_else(|e| quitter(&e));
            // Partie PUBLIQUE seulement.
            println!("{}", serde_json::json!({ "kid": s.kid(), "x": crypto::b64(s.publique()), "environnement": environnement }));
        }
        Some("creer-admin-plateforme") => {
            let (Some(email), Some(nom)) = (args.get(2), args.get(3)) else {
                quitter("usage : creer-admin-plateforme <email> <nom>  (mot de passe sur l'entrée standard)")
            };
            let mut mdp = String::new();
            std::io::stdin().read_line(&mut mdp).unwrap_or_else(|e| quitter(&e.to_string()));
            let mdp = mdp.trim_end_matches(['\r', '\n']).to_string();
            let email = auth::normaliser_email(email).unwrap_or_else(|_| quitter("e-mail invalide"));
            auth::valider_mot_de_passe(&mdp).unwrap_or_else(|_| quitter("mot de passe trop faible : 12 caractères au moins, une lettre et un chiffre, ni mot de passe courant ni suite"));
            let hache = auth::hacher(mdp).await.unwrap_or_else(|_| quitter("hachage impossible"));
            let cle_chiffrement = std::env::var("STARDUST_CLE_CHIFFREMENT").ok().and_then(|v| crypto::de_b64(v.trim()))
                .filter(|c| c.len() == 32).unwrap_or_else(|| quitter("STARDUST_CLE_CHIFFREMENT absente ou invalide"));
            let secret_totp = crypto::aleatoire::<20>();
            let pool = pool().await;
            let mut tx = pool.begin().await.unwrap_or_else(|e| quitter(&e.to_string()));
            let id = uuid::Uuid::now_v7();
            sqlx::query("INSERT INTO plateforme.personne (id, typ, email, hache_mdp, nom, totp_secret_chiffre)
                          VALUES ($1, 'plateforme', $2, $3, $4, $5)")
                .bind(id).bind(&email).bind(&hache).bind(nom).bind(crypto::chiffrer(&cle_chiffrement, &secret_totp))
                .execute(&mut *tx).await.unwrap_or_else(|e| quitter(&e.to_string()));
            auth::auditer(&mut tx, None, "console", "plateforme.creation_admin", serde_json::json!({ "personne_id": id }))
                .await.unwrap_or_else(|_| quitter("audit impossible"));
            tx.commit().await.unwrap_or_else(|e| quitter(&e.to_string()));
            println!("administrateur plateforme créé : {id}");
            // Affiché UNE fois, à l'opérateur, pour son application d'authentification.
            println!("double authentification (à scanner puis effacer de l'écran) : {}", crypto::uri_totp(&secret_totp, &email));
        }
        None => {
            let cfg = Etat::config_depuis_env().unwrap_or_else(|e| quitter(&e));
            let etat = Etat::new(pool().await, cfg);
            let adresse = std::env::var("STARDUST_ADRESSE").unwrap_or_else(|_| "127.0.0.1:8090".into());
            let ecoute = tokio::net::TcpListener::bind(&adresse).await.unwrap_or_else(|e| quitter(&format!("{adresse} : {e}")));
            log::info!("Stardust v1 à l'écoute sur {adresse}");
            axum::serve(ecoute, v1::routeur(etat).into_make_service_with_connect_info::<std::net::SocketAddr>()).await.unwrap_or_else(|e| quitter(&e.to_string()));
        }
        Some(autre) => quitter(&format!("commande inconnue : {autre}")),
    }
}

async fn pool() -> sqlx::PgPool {
    let url = std::env::var("DATABASE_URL_V1_APP").unwrap_or_else(|_| quitter("variable DATABASE_URL_V1_APP absente"));
    sqlx::postgres::PgPoolOptions::new().max_connections(20).connect(&url).await
        .unwrap_or_else(|_| quitter("connexion PostgreSQL impossible"))
}
