//! Identité et sessions (spécification 5.1, 5.2, 5.6, 7.1).

use super::crypto::{self, PreuveDpop};
use super::erreur::{ErreurApi, Resultat};
use super::principal::{maintenant, preuve_optionnelle, Principal};
use super::{Corps, Etat, EMETTEUR};
use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;
use axum::extract::{ConnectInfo, OriginalUri, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde::{Deserialize, Serialize};
use std::net::SocketAddr;
use serde_json::json;
use sqlx::PgConnection;
use stardust_contrat::auth::*;
use stardust_contrat::erreur::CodeErreur;
use std::sync::{Arc, OnceLock};
use uuid::Uuid;

/// id, organisation, type, hachage du mot de passe, actif, version des permissions, secondes de verrou restantes.
type LigneConnexion = (Uuid, Option<Uuid>, String, String, bool, i64, Option<i64>);
/// secret TOTP chiffré, dernier pas utilisé, actif, secondes de verrou restantes, version des permissions.
type LigneDeuxFacteurs = (Option<Vec<u8>>, i64, bool, Option<i64>, i64);

/// Durée de vie du jeton d'accès (15 min).
pub const DUREE_ACCES: i64 = 15 * 60;
/// Durée de validité d'un défi de second facteur (dans la fenêtre anti-rejeu).
pub const DUREE_DEFI: i64 = 120;

/// Adresse du client, pour la limitation de débit.
pub fn ip_de(ip: &Option<ConnectInfo<SocketAddr>>) -> String {
    ip.as_ref().map(|c| c.0.ip().to_string()).unwrap_or_else(|| "inconnue".into())
}

#[derive(Serialize, Deserialize)]
struct ReclamationsDefi {
    sub: String,
    iat: i64,
    exp: i64,
    jti: String,
}

/// Seuil d'échecs avant verrouillage progressif.
pub const SEUIL_ECHECS: i32 = 5;

fn duree_rafraichissement(aud: Audience) -> &'static str {
    match aud {
        Audience::Djedje => "30 days",
        Audience::Zenith => "7 days",
        Audience::Admin => "8 hours",
    }
}

// ---------------------------------------------------------------- mots de passe

/// Politique (5.6 / D-007) : 12 caractères au moins, pas de mot de passe courant.
pub fn valider_mot_de_passe(mdp: &str) -> Resultat<()> {
    const COURANTS: &[&str] = &[
        "motdepasse123", "azertyuiop12", "123456789012", "password1234", "qwertyuiop12",
        "administrateur", "motdepasse1234", "000000000000", "111111111111", "azerty123456",
    ];
    let n = mdp.chars().count();
    if !(12..=256).contains(&n) || COURANTS.contains(&mdp.to_lowercase().as_str()) {
        return Err(ErreurApi::new(
            CodeErreur::Validation,
            "Le mot de passe doit compter au moins 12 caractères et ne pas être un mot de passe courant.",
        ));
    }
    Ok(())
}

pub async fn hacher(mdp: String) -> Resultat<String> {
    tokio::task::spawn_blocking(move || {
        Argon2::default().hash_password(mdp.as_bytes(), &SaltString::generate(&mut OsRng)).map(|h| h.to_string())
    })
    .await
    .map_err(ErreurApi::interne)?
    .map_err(ErreurApi::interne)
}

async fn verifier_mdp(mdp: String, hache: Option<String>) -> bool {
    // Haché factice si le compte n'existe pas : même durée, pas d'énumération.
    static FACTICE: OnceLock<String> = OnceLock::new();
    tokio::task::spawn_blocking(move || {
        let reel = hache.is_some();
        let h = hache.unwrap_or_else(|| {
            FACTICE
                .get_or_init(|| Argon2::default().hash_password(b"compte-inexistant", &SaltString::generate(&mut OsRng)).unwrap().to_string())
                .clone()
        });
        let ok = PasswordHash::new(&h).map(|p| Argon2::default().verify_password(mdp.as_bytes(), &p).is_ok()).unwrap_or(false);
        reel && ok
    })
    .await
    .unwrap_or(false)
}

pub fn normaliser_email(e: &str) -> Resultat<String> {
    let e = e.trim().to_lowercase();
    let ok = e.len() <= 254 && e.split_once('@').is_some_and(|(a, d)| !a.is_empty() && d.contains('.') && !d.starts_with('.'));
    if !ok {
        return Err(ErreurApi::new(CodeErreur::Validation, "Adresse e-mail invalide."));
    }
    Ok(e)
}

// ---------------------------------------------------------------- audit

pub async fn auditer(c: &mut PgConnection, org: Option<Uuid>, acteur: &str, action: &str, detail: serde_json::Value) -> Resultat<()> {
    sqlx::query("INSERT INTO plateforme.audit (organisation_id, acteur, action, detail) VALUES ($1, $2, $3, $4)")
        .bind(org)
        .bind(acteur)
        .bind(action)
        .bind(detail)
        .execute(c)
        .await?;
    Ok(())
}

// ---------------------------------------------------------------- jetons

pub struct Identite {
    pub personne_id: Uuid,
    pub organisation_id: Option<Uuid>,
    pub typ: TypePrincipal,
    pub aud: Audience,
    pub version_perm: i64,
}

fn jeton_acces(etat: &Etat, id: &Identite, session_id: Uuid, jkt: Option<String>) -> String {
    let t = maintenant();
    etat.cfg.cle_jetons.signer(
        "at+jwt",
        &ReclamationsAcces {
            iss: EMETTEUR.into(),
            sub: id.personne_id.to_string(),
            aud: id.aud,
            typ: id.typ,
            org: id.organisation_id.map(|o| o.to_string()),
            sid: session_id.to_string(),
            jti: Uuid::now_v7().to_string(),
            iat: t,
            exp: t + DUREE_ACCES,
            pv: id.version_perm,
            cnf: jkt.map(|jkt| Confirmation { jkt }),
        },
    )
}

async fn emettre_rafraichissement(c: &mut PgConnection, session_id: Uuid, aud: Audience) -> Resultat<String> {
    let jeton = crypto::b64(&crypto::aleatoire::<32>());
    sqlx::query(&format!(
        "INSERT INTO plateforme.jeton_rafraichissement (empreinte, session_id, expire_le)
         VALUES ($1, $2, now() + interval '{}')",
        duree_rafraichissement(aud)
    ))
    .bind(crypto::sha256(jeton.as_bytes()))
    .bind(session_id)
    .execute(c)
    .await?;
    Ok(jeton)
}

/// Ouvre une session et rend la paire de jetons.
pub async fn ouvrir_session(c: &mut PgConnection, etat: &Etat, id: &Identite, jkt: Option<String>) -> Resultat<Jetons> {
    let session_id = Uuid::now_v7();
    sqlx::query(
        "INSERT INTO plateforme.session (id, personne_id, organisation_id, audience, jkt)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(session_id)
    .bind(id.personne_id)
    .bind(id.organisation_id)
    .bind(serde_json::to_value(id.aud).unwrap().as_str().unwrap().to_string())
    .bind(&jkt)
    .execute(&mut *c)
    .await?;
    let jeton_rafraichissement = emettre_rafraichissement(c, session_id, id.aud).await?;
    Ok(Jetons { jeton_acces: jeton_acces(etat, id, session_id, jkt), expire_dans: DUREE_ACCES as u64, jeton_rafraichissement })
}

// ---------------------------------------------------------------- routes

/// `POST /auth/connexion`. Avec un en-tête `DPoP` d'un appareil actif de
/// l'organisation, les jetons sont liés à cet appareil.
pub async fn connexion(
    State(etat): State<Arc<Etat>>,
    ip: Option<ConnectInfo<SocketAddr>>,
    entetes: HeaderMap,
    methode: Method,
    uri: OriginalUri,
    Corps(d): Corps<DemandeConnexion>,
) -> Resultat<Response> {
    let email = d.email.trim().to_lowercase();
    etat.limiter("connexion_ip", &ip_de(&ip), etat.cfg.limites.connexion_ip)?;
    etat.limiter("connexion_compte", &email, etat.cfg.limites.connexion_compte)?;
    let preuve: Option<PreuveDpop> = preuve_optionnelle(&etat, &entetes, &methode, &uri)?;
    let mut tx = etat.pool.begin().await?;
    let ligne: Option<LigneConnexion> = sqlx::query_as(
        "SELECT id, organisation_id, typ, hache_mdp, actif, version_perm,
                CASE WHEN verrou_jusqu > now() THEN ceil(extract(epoch FROM verrou_jusqu - now()))::bigint END
           FROM plateforme.personne WHERE email = $1 FOR UPDATE",
    )
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await?;

    if let Some((id, org, .., Some(reste))) = &ligne {
        auditer(&mut tx, *org, &id.to_string(), "connexion.verrouillee", json!({})).await?;
        tx.commit().await?;
        let mut e = ErreurApi::new(CodeErreur::CompteVerrouille, "Trop de tentatives. Réessayez plus tard.");
        e.reessayer_dans = Some((*reste).max(1) as u64);
        return Err(e);
    }

    let ok = verifier_mdp(d.mot_de_passe, ligne.as_ref().map(|l| l.3.clone())).await;
    let Some((personne_id, organisation_id, typ, _, actif, version_perm, _)) = ligne.filter(|_| ok) else {
        // Échec : compteur et verrou progressif (5 échecs → 1 min, puis double, plafond 60 min).
        let org: Option<Option<Uuid>> = sqlx::query_scalar(
            "UPDATE plateforme.personne SET echecs = echecs + 1,
                    verrou_jusqu = CASE WHEN echecs + 1 >= $2
                        THEN now() + make_interval(mins => least(power(2, echecs + 1 - $2)::int, 60))
                        ELSE verrou_jusqu END
              WHERE email = $1 RETURNING organisation_id",
        )
        .bind(&email)
        .bind(SEUIL_ECHECS)
        .fetch_optional(&mut *tx)
        .await?;
        auditer(&mut tx, org.flatten(), "anonyme", "connexion.echec", json!({})).await?;
        tx.commit().await?;
        return Err(ErreurApi::new(CodeErreur::AuthentificationRequise, "Identifiants invalides."));
    };
    let sans_role = match organisation_id {
        Some(org) if typ == "utilisateur" => !super::permission::a_un_role(&mut tx, org, personne_id).await?,
        _ => false,
    };
    if !actif || sans_role {
        return Err(ErreurApi::new(CodeErreur::AuthentificationRequise, "Identifiants invalides."));
    }
    let (typ, aud) = match typ.as_str() {
        "utilisateur" => (TypePrincipal::Utilisateur, Audience::Djedje),
        "plateforme" => (TypePrincipal::Plateforme, Audience::Admin),
        _ => (TypePrincipal::Responsable, Audience::Zenith),
    };
    // Plateforme : second facteur obligatoire. Le mot de passe seul ne donne
    // qu'un défi à usage unique ; l'échec du code compte comme un échec.
    if typ == TypePrincipal::Plateforme {
        tx.commit().await?;
        let t = maintenant();
        let defi = etat.cfg.cle_jetons.signer(
            "defi2fa+jwt",
            &ReclamationsDefi { sub: personne_id.to_string(), iat: t, exp: t + DUREE_DEFI, jti: Uuid::now_v7().to_string() },
        );
        return Ok((StatusCode::ACCEPTED, Json(Defi2fa { defi, expire_dans: DUREE_DEFI as u64 })).into_response());
    }
    // Liaison à l'appareil : il doit être actif ET de la même organisation.
    let jkt = match (preuve, organisation_id) {
        (Some(p), Some(org)) => {
            let actif: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM plateforme.appareil a JOIN plateforme.licence l ON l.id = a.licence_id
                  WHERE a.jkt = $1 AND a.organisation_id = $2 AND a.revoque_le IS NULL
                    AND l.revoquee_le IS NULL AND l.expire_le > now())",
            )
            .bind(&p.jkt)
            .bind(org)
            .fetch_one(&mut *tx)
            .await?;
            if !actif {
                return Err(ErreurApi::new(CodeErreur::PreuveAppareilInvalide, "Preuve d'appareil invalide."));
            }
            Some(p.jkt)
        }
        (Some(_), None) => return Err(ErreurApi::new(CodeErreur::PreuveAppareilInvalide, "Preuve d'appareil invalide.")),
        (None, _) => None,
    };
    sqlx::query("UPDATE plateforme.personne SET echecs = 0, verrou_jusqu = NULL WHERE id = $1")
        .bind(personne_id)
        .execute(&mut *tx)
        .await?;
    let id = Identite { personne_id, organisation_id, typ, aud, version_perm };
    let jetons = ouvrir_session(&mut tx, &etat, &id, jkt).await?;
    auditer(&mut tx, organisation_id, &personne_id.to_string(), "connexion", json!({})).await?;
    tx.commit().await?;
    Ok(Json(jetons).into_response())
}

/// `POST /auth/2fa` : défi + code TOTP → jetons d'administration.
pub async fn deux_facteurs(
    State(etat): State<Arc<Etat>>,
    ip: Option<ConnectInfo<SocketAddr>>,
    Corps(d): Corps<DemandeDeuxFacteurs>,
) -> Resultat<Json<Jetons>> {
    etat.limiter("connexion_ip", &ip_de(&ip), etat.cfg.limites.connexion_ip)?;
    let r: ReclamationsDefi = crypto::verifier(&d.defi, &etat.cfg.cle_jetons, "defi2fa+jwt").ok_or_else(ErreurApi::auth)?;
    let t = maintenant();
    if r.exp <= t {
        return Err(ErreurApi::auth());
    }
    etat.limiter("connexion_compte", &r.sub, etat.cfg.limites.connexion_compte)?;
    let personne_id = Uuid::parse_str(&r.sub).map_err(|_| ErreurApi::auth())?;
    let mut tx = etat.pool.begin().await?;
    let ligne: Option<LigneDeuxFacteurs> = sqlx::query_as(
        "SELECT totp_secret_chiffre, totp_dernier_pas, actif,
                CASE WHEN verrou_jusqu > now() THEN ceil(extract(epoch FROM verrou_jusqu - now()))::bigint END,
                version_perm
           FROM plateforme.personne WHERE id = $1 AND typ = 'plateforme' FOR UPDATE",
    )
    .bind(personne_id)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((Some(secret_chiffre), dernier_pas, true, verrou, version_perm)) = ligne else {
        return Err(ErreurApi::auth());
    };
    if let Some(reste) = verrou {
        let mut e = ErreurApi::new(CodeErreur::CompteVerrouille, "Trop de tentatives. Réessayez plus tard.");
        e.reessayer_dans = Some(reste.max(1) as u64);
        return Err(e);
    }
    let secret = crypto::dechiffrer(&etat.cfg.cle_chiffrement, &secret_chiffre).ok_or_else(|| ErreurApi::interne("secret TOTP indéchiffrable"))?;
    let Some(pas) = crypto::verifier_totp(&secret, &d.code, t, dernier_pas) else {
        sqlx::query(
            "UPDATE plateforme.personne SET echecs = echecs + 1,
                    verrou_jusqu = CASE WHEN echecs + 1 >= $2
                        THEN now() + make_interval(mins => least(power(2, echecs + 1 - $2)::int, 60))
                        ELSE verrou_jusqu END
              WHERE id = $1",
        )
        .bind(personne_id)
        .bind(SEUIL_ECHECS)
        .execute(&mut *tx)
        .await?;
        auditer(&mut tx, None, &personne_id.to_string(), "connexion.2fa_echec", json!({})).await?;
        tx.commit().await?;
        return Err(ErreurApi::new(CodeErreur::AuthentificationRequise, "Code invalide."));
    };
    // Défi à usage unique.
    if !etat.consommer_jti(format!("defi:{}", r.jti), r.iat, t) {
        return Err(ErreurApi::auth());
    }
    sqlx::query("UPDATE plateforme.personne SET totp_dernier_pas = $2, echecs = 0, verrou_jusqu = NULL WHERE id = $1")
        .bind(personne_id)
        .bind(pas)
        .execute(&mut *tx)
        .await?;
    let id = Identite { personne_id, organisation_id: None, typ: TypePrincipal::Plateforme, aud: Audience::Admin, version_perm };
    let jetons = ouvrir_session(&mut tx, &etat, &id, None).await?;
    auditer(&mut tx, None, &personne_id.to_string(), "connexion", json!({ "second_facteur": true })).await?;
    tx.commit().await?;
    Ok(Json(jetons))
}

/// `POST /auth/rafraichir` : rotation à chaque usage ; un jeton déjà consommé
/// révoque toute la session (détection de réutilisation).
pub async fn rafraichir(State(etat): State<Arc<Etat>>, Corps(d): Corps<DemandeRafraichissement>) -> Resultat<Json<Jetons>> {
    let empreinte = crypto::sha256(d.jeton_rafraichissement.as_bytes());
    let mut tx = etat.pool.begin().await?;
    type Ligne = (Uuid, bool, bool, bool, Uuid, Option<Uuid>, String, String, Option<String>, i64, bool);
    let ligne: Option<Ligne> = sqlx::query_as(
        "SELECT s.id, j.consomme_le IS NOT NULL, j.expire_le <= now(), s.revoquee_le IS NOT NULL,
                p.id, p.organisation_id, p.typ, s.audience, s.jkt, p.version_perm, p.actif
           FROM plateforme.jeton_rafraichissement j
           JOIN plateforme.session s ON s.id = j.session_id
           JOIN plateforme.personne p ON p.id = s.personne_id
          WHERE j.empreinte = $1 FOR UPDATE OF j, s",
    )
    .bind(&empreinte)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((session_id, consomme, expire, revoquee, personne_id, org, typ, audience, jkt, pv, actif)) = ligne else {
        return Err(ErreurApi::auth());
    };
    if consomme {
        sqlx::query("UPDATE plateforme.session SET revoquee_le = now() WHERE id = $1 AND revoquee_le IS NULL")
            .bind(session_id)
            .execute(&mut *tx)
            .await?;
        auditer(&mut tx, org, &personne_id.to_string(), "session.reutilisation_jeton", json!({ "session": session_id })).await?;
        tx.commit().await?;
        return Err(ErreurApi::auth());
    }
    if expire || revoquee || !actif {
        return Err(ErreurApi::auth());
    }
    sqlx::query("UPDATE plateforme.jeton_rafraichissement SET consomme_le = now() WHERE empreinte = $1")
        .bind(&empreinte)
        .execute(&mut *tx)
        .await?;
    let aud: Audience = serde_json::from_value(json!(audience)).map_err(ErreurApi::interne)?;
    let typ: TypePrincipal = serde_json::from_value(json!(typ)).map_err(ErreurApi::interne)?;
    let id = Identite { personne_id, organisation_id: org, typ, aud, version_perm: pv };
    let jeton_rafraichissement = emettre_rafraichissement(&mut tx, session_id, aud).await?;
    tx.commit().await?;
    Ok(Json(Jetons { jeton_acces: jeton_acces(&etat, &id, session_id, jkt), expire_dans: DUREE_ACCES as u64, jeton_rafraichissement }))
}

/// `POST /auth/deconnexion`
pub async fn deconnexion(State(etat): State<Arc<Etat>>, p: Principal) -> Resultat<axum::http::StatusCode> {
    let mut tx = etat.pool.begin().await?;
    sqlx::query("UPDATE plateforme.session SET revoquee_le = now() WHERE id = $1")
        .bind(p.session_id)
        .execute(&mut *tx)
        .await?;
    auditer(&mut tx, p.organisation_id, &p.personne_id.to_string(), "deconnexion", json!({})).await?;
    tx.commit().await?;
    Ok(axum::http::StatusCode::NO_CONTENT)
}

/// `GET /auth/moi`
pub async fn moi(State(etat): State<Arc<Etat>>, p: Principal) -> Resultat<Json<Moi>> {
    let mut tx = etat.pool.begin().await?;
    let email: String = sqlx::query_scalar("SELECT email FROM plateforme.personne WHERE id = $1")
        .bind(p.personne_id)
        .fetch_one(&mut *tx)
        .await?;
    let permissions = match p.organisation_id {
        Some(org) => super::permission::effectives(&mut tx, org, p.personne_id).await?,
        None => Vec::new(),
    };
    tx.commit().await?;
    Ok(Json(Moi { personne_id: p.personne_id.to_string(), organisation_id: p.organisation_id.map(|o| o.to_string()), email, typ: p.typ, permissions }))
}

/// `GET /.well-known/jwks.json`
pub async fn jwks(State(etat): State<Arc<Etat>>) -> Json<Jwks> {
    Json(Jwks { keys: vec![etat.cfg.cle_jetons.jwk()] })
}
