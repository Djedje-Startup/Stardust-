//! Récupération de compte (spécification 7.2). Réservée aux comptes
//! d'organisation : un compte plateforme ne contourne jamais son second facteur.

use super::auth::{auditer, hacher, ip_de, valider_mot_de_passe};
use super::crypto;
use super::erreur::{ErreurApi, Resultat};
use super::{Corps, Etat, Limite};
use axum::extract::{ConnectInfo, State};
use axum::http::StatusCode;
use axum::Json;
use serde_json::json;
use stardust_contrat::auth::*;
use stardust_contrat::erreur::CodeErreur;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

pub const DUREE_SECONDES: i64 = 600;
pub const ESSAIS_MAX: i32 = 5;
/// 3 demandes par heure et par identifiant (5.6).
const LIMITE_DEMANDES: Limite = Limite { max: 3, fenetre: 3600 };

/// Envoi du code (e-mail ou SMS) — un fournisseur tiers, appelé par le seul serveur (D-14).
pub trait Expediteur: Send + Sync {
    fn envoyer_code(&self, destinataire: &str, code: &str);
}

/// Aucun fournisseur configuré : rien n'est envoyé, et le code n'est JAMAIS journalisé.
pub struct ExpediteurAbsent;

impl Expediteur for ExpediteurAbsent {
    fn envoyer_code(&self, _destinataire: &str, _code: &str) {
        log::warn!("récupération demandée mais aucun fournisseur d'envoi n'est configuré");
    }
}

/// Pour les tests : garde les codes en mémoire.
#[derive(Default)]
pub struct ExpediteurMemoire(pub Mutex<Vec<(String, String)>>);

impl Expediteur for ExpediteurMemoire {
    fn envoyer_code(&self, destinataire: &str, code: &str) {
        self.0.lock().unwrap().push((destinataire.to_string(), code.to_string()));
    }
}

fn empreinte(etat: &Etat, valeur: &str) -> Vec<u8> {
    // HMAC avec une clé serveur : un code à 6 chiffres haché sans clé se retrouverait par force brute.
    crypto::empreinte_cle_licence(&etat.cfg.cle_hmac_licences, &format!("recuperation:{valeur}"))
}

/// `POST /recuperation/demarrer` — toujours `202`, sans rien révéler.
pub async fn demarrer(
    State(etat): State<Arc<Etat>>,
    ip: Option<ConnectInfo<SocketAddr>>,
    Corps(d): Corps<DemandeRecuperation>,
) -> Resultat<StatusCode> {
    let email = d.email.trim().to_lowercase();
    etat.limiter("connexion_ip", &ip_de(&ip), etat.cfg.limites.connexion_ip)?;
    etat.limiter("recuperation", &email, etat.cfg.limites.connexion_compte.map(|_| LIMITE_DEMANDES))?;
    let personne: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "SELECT id, organisation_id FROM plateforme.personne WHERE email = $1 AND typ = 'utilisateur' AND actif",
    )
    .bind(&email)
    .fetch_optional(&etat.pool)
    .await?;
    if let Some((id, org)) = personne {
        let code = format!("{:06}", u32::from_be_bytes(crypto::aleatoire::<4>()) % 1_000_000);
        let mut tx = etat.pool.begin().await?;
        // Une seule demande active : les précédentes sont closes.
        sqlx::query("UPDATE plateforme.recuperation SET utilisee_le = now() WHERE personne_id = $1 AND utilisee_le IS NULL")
            .bind(id).execute(&mut *tx).await?;
        sqlx::query(
            "INSERT INTO plateforme.recuperation (id, personne_id, code_empreinte, expire_le)
             VALUES ($1, $2, $3, now() + make_interval(secs => $4))",
        )
        .bind(Uuid::now_v7()).bind(id).bind(empreinte(&etat, &code)).bind(DUREE_SECONDES as f64)
        .execute(&mut *tx).await?;
        auditer(&mut tx, org, &id.to_string(), "recuperation.demande", json!({})).await?;
        tx.commit().await?;
        etat.cfg.expediteur.envoyer_code(&email, &code);
    }
    Ok(StatusCode::ACCEPTED)
}

fn refus() -> ErreurApi {
    ErreurApi::new(CodeErreur::AuthentificationRequise, "Code invalide ou expiré.")
}

/// `POST /recuperation/verifier` — code → jeton de récupération à usage unique.
pub async fn verifier(
    State(etat): State<Arc<Etat>>,
    ip: Option<ConnectInfo<SocketAddr>>,
    Corps(d): Corps<VerificationRecuperation>,
) -> Resultat<Json<JetonRecuperation>> {
    etat.limiter("connexion_ip", &ip_de(&ip), etat.cfg.limites.connexion_ip)?;
    let email = d.email.trim().to_lowercase();
    let mut tx = etat.pool.begin().await?;
    let demande: Option<(Uuid, Vec<u8>, i32)> = sqlx::query_as(
        "SELECT r.id, r.code_empreinte, r.tentatives FROM plateforme.recuperation r
           JOIN plateforme.personne p ON p.id = r.personne_id
          WHERE p.email = $1 AND r.utilisee_le IS NULL AND r.jeton_empreinte IS NULL AND r.expire_le > now()
          ORDER BY r.cree_le DESC LIMIT 1 FOR UPDATE OF r",
    )
    .bind(&email)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, attendu, tentatives)) = demande else { return Err(refus()) };
    if tentatives >= ESSAIS_MAX {
        return Err(refus());
    }
    if !crypto::egaux_temps_constant(&attendu, &empreinte(&etat, d.code.trim())) {
        sqlx::query("UPDATE plateforme.recuperation SET tentatives = tentatives + 1 WHERE id = $1").bind(id).execute(&mut *tx).await?;
        tx.commit().await?;
        return Err(refus());
    }
    let jeton = crypto::b64(&crypto::aleatoire::<32>());
    sqlx::query("UPDATE plateforme.recuperation SET jeton_empreinte = $2, expire_le = now() + make_interval(secs => $3) WHERE id = $1")
        .bind(id).bind(crypto::sha256(jeton.as_bytes())).bind(DUREE_SECONDES as f64)
        .execute(&mut *tx).await?;
    tx.commit().await?;
    Ok(Json(JetonRecuperation { jeton_recuperation: jeton, expire_dans: DUREE_SECONDES as u64 }))
}

/// `POST /recuperation/terminer` — nouveau mot de passe ; toutes les sessions tombent.
pub async fn terminer(State(etat): State<Arc<Etat>>, Corps(d): Corps<FinRecuperation>) -> Resultat<StatusCode> {
    valider_mot_de_passe(&d.nouveau_mot_de_passe)?;
    let hache = hacher(d.nouveau_mot_de_passe).await?;
    let mut tx = etat.pool.begin().await?;
    let personne: Option<(Uuid, Option<Uuid>)> = sqlx::query_as(
        "UPDATE plateforme.recuperation r SET utilisee_le = now()
           FROM plateforme.personne p
          WHERE p.id = r.personne_id AND r.jeton_empreinte = $1 AND r.utilisee_le IS NULL AND r.expire_le > now()
      RETURNING p.id, p.organisation_id",
    )
    .bind(crypto::sha256(d.jeton_recuperation.as_bytes()))
    .fetch_optional(&mut *tx)
    .await?;
    let Some((id, org)) = personne else { return Err(refus()) };
    sqlx::query("UPDATE plateforme.personne SET hache_mdp = $2, echecs = 0, verrou_jusqu = NULL WHERE id = $1")
        .bind(id).bind(hache).execute(&mut *tx).await?;
    sqlx::query("UPDATE plateforme.session SET revoquee_le = now() WHERE personne_id = $1 AND revoquee_le IS NULL")
        .bind(id).execute(&mut *tx).await?;
    auditer(&mut tx, org, &id.to_string(), "recuperation.mot_de_passe_change", json!({})).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
