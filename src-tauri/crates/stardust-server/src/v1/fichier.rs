//! Fichiers et pièces jointes (spécification 9.6) : contenu chiffré au repos
//! (AES-256-GCM), adressé par SHA-256, rangé sous `org/<organisation_id>/`.
//! La ligne métier ne porte que l'empreinte.

use super::crypto;
use super::erreur::{ErreurApi, Resultat};
use super::permission::{exiger, Portee};
use super::principal::PrincipalAppareil;
use super::Etat;
use axum::body::Bytes;
use axum::extract::{Path, State};
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use stardust_contrat::sync::FichierDepose;
use std::path::PathBuf;
use std::sync::Arc;
use uuid::Uuid;

fn hex(o: &[u8]) -> String {
    o.iter().map(|b| format!("{b:02x}")).collect()
}

fn chemin(etat: &Etat, org: Uuid, empreinte: &str) -> PathBuf {
    // `empreinte` est validée (64 hexadécimaux) : aucune traversée de chemin possible.
    etat.cfg.dossier_fichiers.join("org").join(org.to_string()).join(&empreinte[..2]).join(empreinte)
}

fn empreinte_valide(e: &str) -> bool {
    e.len() == 64 && e.bytes().all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// `POST /fichiers` — idempotent : un même contenu n'est stocké qu'une fois.
pub async fn deposer(State(etat): State<Arc<Etat>>, a: PrincipalAppareil, contenu: Bytes) -> Resultat<(StatusCode, Json<FichierDepose>)> {
    let org = exiger(&etat, &a.principal, "noyau.fichiers", "deposer", Portee::Organisation).await?;
    let empreinte = hex(&crypto::sha256(&contenu));
    let cible = chemin(&etat, org, &empreinte);
    if !cible.exists() {
        let chiffre = crypto::chiffrer(&etat.cfg.cle_chiffrement, &contenu);
        let dossier = cible.parent().expect("chemin à plusieurs niveaux").to_path_buf();
        let temporaire = dossier.join(format!("{empreinte}.{}.tmp", Uuid::now_v7()));
        let fin = cible.clone();
        tokio::task::spawn_blocking(move || -> std::io::Result<()> {
            std::fs::create_dir_all(&dossier)?;
            std::fs::write(&temporaire, chiffre)?;
            std::fs::rename(&temporaire, &fin) // écriture atomique
        })
        .await
        .map_err(ErreurApi::interne)?
        .map_err(ErreurApi::interne)?;
    }
    let mut tx = etat.pool.begin().await?;
    super::permission::fixer_organisation(&mut tx, org).await?;
    sqlx::query(
        "INSERT INTO sync.fichier (organisation_id, empreinte, taille, depose_par) VALUES ($1, $2, $3, $4)
         ON CONFLICT (organisation_id, empreinte) DO NOTHING",
    )
    .bind(org)
    .bind(&empreinte)
    .bind(contenu.len() as i64)
    .bind(a.principal.personne_id)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(FichierDepose { empreinte, taille: contenu.len() as u64 })))
}

/// `GET /fichiers/{empreinte}` — seulement un fichier de SON organisation.
pub async fn lire(State(etat): State<Arc<Etat>>, a: PrincipalAppareil, Path(empreinte): Path<String>) -> Resultat<Response> {
    let org = exiger(&etat, &a.principal, "noyau.fichiers", "lire", Portee::Organisation).await?;
    if !empreinte_valide(&empreinte) {
        return Err(ErreurApi::introuvable());
    }
    let mut tx = etat.pool.begin().await?;
    super::permission::fixer_organisation(&mut tx, org).await?;
    let connu: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sync.fichier WHERE organisation_id = $1 AND empreinte = $2)")
        .bind(org)
        .bind(&empreinte)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    if !connu {
        return Err(ErreurApi::introuvable());
    }
    let chiffre = tokio::fs::read(chemin(&etat, org, &empreinte)).await.map_err(ErreurApi::interne)?;
    let clair = crypto::dechiffrer(&etat.cfg.cle_chiffrement, &chiffre).ok_or_else(|| ErreurApi::interne("fichier indéchiffrable"))?;
    if hex(&crypto::sha256(&clair)) != empreinte {
        return Err(ErreurApi::interne("empreinte du fichier altérée"));
    }
    Ok(([(header::CONTENT_TYPE, "application/octet-stream")], clair).into_response())
}
