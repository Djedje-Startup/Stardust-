//! Serveur Stardust v1.
//!
//!   stardust_v1                              démarre le serveur
//!   stardust_v1 generer-cles <fichier.env>   ajoute des clés NEUVES au fichier (jamais affichées)
//!   stardust_v1 creer-admin-plateforme <email> <nom>   mot de passe lu sur l'entrée standard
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
            let mut f = std::fs::OpenOptions::new().append(true).create(true).open(chemin)
                .unwrap_or_else(|e| quitter(&format!("{chemin} : {e}")));
            writeln!(f, "\n# Stardust v1 — clés générées par `stardust_v1 generer-cles`").unwrap();
            writeln!(f, "STARDUST_CLE_JETONS={}", crypto::b64(&crypto::Signataire::nouvelle_pkcs8())).unwrap();
            writeln!(f, "STARDUST_CLE_LICENCES={}", crypto::b64(&crypto::Signataire::nouvelle_pkcs8())).unwrap();
            writeln!(f, "STARDUST_CLE_HMAC_LICENCES={}", crypto::b64(&crypto::aleatoire::<32>())).unwrap();
            println!("clés ajoutées à {chemin}");
        }
        Some("creer-admin-plateforme") => {
            let (Some(email), Some(nom)) = (args.get(2), args.get(3)) else {
                quitter("usage : creer-admin-plateforme <email> <nom>  (mot de passe sur l'entrée standard)")
            };
            let mut mdp = String::new();
            std::io::stdin().read_line(&mut mdp).unwrap_or_else(|e| quitter(&e.to_string()));
            let mdp = mdp.trim_end_matches(['\r', '\n']).to_string();
            let email = auth::normaliser_email(email).unwrap_or_else(|_| quitter("e-mail invalide"));
            auth::valider_mot_de_passe(&mdp).unwrap_or_else(|_| quitter("mot de passe trop faible (12 caractères au moins)"));
            let hache = auth::hacher(mdp).await.unwrap_or_else(|_| quitter("hachage impossible"));
            let pool = pool().await;
            let mut tx = pool.begin().await.unwrap_or_else(|e| quitter(&e.to_string()));
            let id = uuid::Uuid::now_v7();
            sqlx::query("INSERT INTO plateforme.personne (id, typ, email, hache_mdp, nom) VALUES ($1, 'plateforme', $2, $3, $4)")
                .bind(id).bind(&email).bind(&hache).bind(nom)
                .execute(&mut *tx).await.unwrap_or_else(|e| quitter(&e.to_string()));
            auth::auditer(&mut tx, None, "console", "plateforme.creation_admin", serde_json::json!({ "personne_id": id }))
                .await.unwrap_or_else(|_| quitter("audit impossible"));
            tx.commit().await.unwrap_or_else(|e| quitter(&e.to_string()));
            println!("administrateur plateforme créé : {id}");
        }
        None => {
            let cfg = Etat::config_depuis_env().unwrap_or_else(|e| quitter(&e));
            let etat = Etat::new(pool().await, cfg);
            let adresse = std::env::var("STARDUST_ADRESSE").unwrap_or_else(|_| "127.0.0.1:8090".into());
            let ecoute = tokio::net::TcpListener::bind(&adresse).await.unwrap_or_else(|e| quitter(&format!("{adresse} : {e}")));
            log::info!("Stardust v1 à l'écoute sur {adresse}");
            axum::serve(ecoute, v1::routeur(etat)).await.unwrap_or_else(|e| quitter(&e.to_string()));
        }
        Some(autre) => quitter(&format!("commande inconnue : {autre}")),
    }
}

async fn pool() -> sqlx::PgPool {
    let url = std::env::var("DATABASE_URL_V1_APP").unwrap_or_else(|_| quitter("variable DATABASE_URL_V1_APP absente"));
    sqlx::postgres::PgPoolOptions::new().max_connections(20).connect(&url).await
        .unwrap_or_else(|_| quitter("connexion PostgreSQL impossible"))
}
