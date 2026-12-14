//! Postes d'une organisation : enrôlement, révocation, liste de révocation,
//! statut signé d'un poste (8.2, 8.5).

use super::auth::auditer;
use super::crypto;
use super::erreur::{ErreurApi, Resultat};
use super::licence::jeton_licence;
use super::permission::{exiger, Portee};
use super::principal::{maintenant, preuve_optionnelle, Principal, PrincipalAppareil};
use super::{Corps, Etat};
use axum::extract::{OriginalUri, Path, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::Json;
use chrono::{DateTime, Utc};
use serde_json::json;
use stardust_contrat::erreur::CodeErreur;
use stardust_contrat::licence::*;
use std::sync::Arc;
use uuid::Uuid;

/// `POST /appareils/enroler` — poste supplémentaire, dans la limite de l'offre.
/// Le nouveau poste prouve qu'il détient la clé annoncée (DPoP).
pub async fn enroler(
    State(etat): State<Arc<Etat>>,
    p: Principal,
    entetes: HeaderMap,
    methode: Method,
    uri: OriginalUri,
    Corps(d): Corps<AppareilActivation>,
) -> Resultat<(StatusCode, Json<ReponseEnrolement>)> {
    let org = exiger(&etat, &p, "noyau.appareils", "enroler", Portee::Organisation).await?;
    let invalide = || ErreurApi::new(CodeErreur::PreuveAppareilInvalide, "Preuve d'appareil invalide.");
    let preuve = preuve_optionnelle(&etat, &entetes, &methode, &uri)?.ok_or_else(invalide)?;
    if crypto::de_b64(&d.cle_publique).as_deref() != Some(preuve.cle_publique.as_slice()) {
        return Err(invalide());
    }
    let empreinte = crypto::de_b64(&d.empreinte_materielle).filter(|e| e.len() == 32)
        .ok_or_else(|| ErreurApi::invalide("Empreinte matérielle invalide."))?;
    let nom = d.nom.trim();
    if nom.is_empty() || nom.chars().count() > 200 {
        return Err(ErreurApi::new(CodeErreur::Validation, "Nom du poste obligatoire (200 caractères au plus)."));
    }
    let mut tx = etat.pool.begin().await?;
    // Verrou de la licence : deux enrôlements simultanés ne dépassent pas le plafond.
    /// (id, appareils_max, offre, modules, expire_le)
    type LigneLicence = (Uuid, i32, String, Vec<String>, DateTime<Utc>);
    let licence: Option<LigneLicence> = sqlx::query_as(
        "SELECT id, appareils_max, offre, modules, expire_le FROM plateforme.licence
          WHERE organisation_id = $1 AND revoquee_le IS NULL AND expire_le > now()
          ORDER BY expire_le DESC LIMIT 1 FOR UPDATE",
    )
    .bind(org)
    .fetch_optional(&mut *tx)
    .await?;
    let Some((licence_id, max, offre, modules, expire_le)) = licence else { return Err(ErreurApi::licence()) };
    // Même poste déjà enrôlé : idempotent.
    let existant: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM plateforme.appareil WHERE licence_id = $1 AND empreinte_materielle = $2 AND cle_publique = $3 AND revoque_le IS NULL",
    )
    .bind(licence_id).bind(&empreinte).bind(&preuve.cle_publique)
    .fetch_optional(&mut *tx).await?;
    let (appareil_id, statut) = match existant {
        Some(id) => (id, StatusCode::OK),
        None => {
            let actifs: i64 = sqlx::query_scalar("SELECT count(*) FROM plateforme.appareil WHERE licence_id = $1 AND revoque_le IS NULL")
                .bind(licence_id).fetch_one(&mut *tx).await?;
            if actifs >= max as i64 {
                return Err(ErreurApi::new(CodeErreur::Validation, "Le nombre maximal de postes de l'offre est atteint."));
            }
            let id = Uuid::now_v7();
            let r = sqlx::query(
                "INSERT INTO plateforme.appareil (id, organisation_id, licence_id, cle_publique, jkt, empreinte_materielle, nom)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)",
            )
            .bind(id).bind(org).bind(licence_id).bind(&preuve.cle_publique).bind(&preuve.jkt).bind(&empreinte).bind(nom)
            .execute(&mut *tx).await;
            if let Err(sqlx::Error::Database(e)) = &r {
                if e.is_unique_violation() {
                    return Err(ErreurApi::new(CodeErreur::Validation, "Ce poste est déjà enrôlé."));
                }
            }
            r?;
            auditer(&mut tx, Some(org), &p.personne_id.to_string(), "appareil.enrolement", json!({ "appareil_id": id })).await?;
            (id, StatusCode::CREATED)
        }
    };
    tx.commit().await?;
    let jeton = jeton_licence(&etat, licence_id, org, appareil_id, &preuve.jkt, &empreinte, super::licence::Droits { offre, modules, expire_le });
    Ok((statut, Json(ReponseEnrolement { appareil_id: appareil_id.to_string(), jeton_licence: jeton })))
}

/// `DELETE /appareils/{id}` — révoque un poste de SON organisation ; ses
/// sessions tombent : l'accès est coupé à la requête suivante.
pub async fn revoquer(State(etat): State<Arc<Etat>>, p: Principal, Path(id): Path<String>) -> Resultat<StatusCode> {
    let org = exiger(&etat, &p, "noyau.appareils", "revoquer", Portee::Organisation).await?;
    let id = Uuid::parse_str(&id).map_err(|_| ErreurApi::introuvable())?;
    let mut tx = etat.pool.begin().await?;
    let jkt: Option<String> = sqlx::query_scalar(
        "UPDATE plateforme.appareil SET revoque_le = now() WHERE id = $1 AND organisation_id = $2 AND revoque_le IS NULL RETURNING jkt",
    )
    .bind(id).bind(org).fetch_optional(&mut *tx).await?;
    let Some(jkt) = jkt else { return Err(ErreurApi::introuvable()) };
    sqlx::query("UPDATE plateforme.session SET revoquee_le = now() WHERE jkt = $1 AND revoquee_le IS NULL")
        .bind(&jkt).execute(&mut *tx).await?;
    auditer(&mut tx, Some(org), &p.personne_id.to_string(), "appareil.revocation", json!({ "appareil_id": id })).await?;
    tx.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `POST /appareils/statut` — statut **signé** du poste qui présente la preuve
/// (8.5). Sans jeton : un poste révoqué n'a plus de session, c'est justement
/// lui qui doit l'apprendre. La preuve DPoP établit la possession de la clé ;
/// une clé inconnue reçoit la réponse d'une ressource absente.
pub async fn statut(
    State(etat): State<Arc<Etat>>,
    ip: Option<axum::extract::ConnectInfo<std::net::SocketAddr>>,
    entetes: HeaderMap,
    methode: Method,
    uri: OriginalUri,
) -> Resultat<Json<ReponseStatutAppareil>> {
    etat.limiter("statut_ip", &super::auth::ip_de(&ip), etat.cfg.limites.activation_ip)?;
    let preuve = preuve_optionnelle(&etat, &entetes, &methode, &uri)?
        .ok_or_else(|| ErreurApi::new(CodeErreur::PreuveAppareilInvalide, "Preuve d'appareil invalide."))?;
    let ligne: Option<(Uuid, Uuid, bool)> = sqlx::query_as(
        "SELECT a.id, a.organisation_id, (a.revoque_le IS NOT NULL OR l.revoquee_le IS NOT NULL)
           FROM plateforme.appareil a JOIN plateforme.licence l ON l.id = a.licence_id
          WHERE a.jkt = $1",
    )
    .bind(&preuve.jkt)
    .fetch_optional(&etat.pool)
    .await?;
    let Some((appareil_id, organisation_id, revoque)) = ligne else { return Err(ErreurApi::introuvable()) };
    let s = StatutAppareil {
        appareil_id: appareil_id.to_string(),
        organisation_id: organisation_id.to_string(),
        jkt: preuve.jkt,
        revoque,
        emis_le: maintenant(),
    };
    Ok(Json(ReponseStatutAppareil { statut: etat.cfg.cle_licences.signer(TYP_STATUT_APPAREIL, &s) }))
}

/// `GET /licences/revocations` — liste signée ; la série ne décroît jamais
/// (une révocation n'est jamais annulée).
pub async fn revocations(State(etat): State<Arc<Etat>>, a: PrincipalAppareil) -> Resultat<Json<ReponseRevocations>> {
    let appareils: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM plateforme.appareil WHERE organisation_id = $1 AND revoque_le IS NOT NULL ORDER BY id",
    )
    .bind(a.organisation_id).fetch_all(&etat.pool).await?;
    let licences: Vec<Uuid> = sqlx::query_scalar(
        "SELECT id FROM plateforme.licence WHERE organisation_id = $1 AND revoquee_le IS NOT NULL ORDER BY id",
    )
    .bind(a.organisation_id).fetch_all(&etat.pool).await?;
    let liste = ListeRevocations {
        organisation_id: a.organisation_id.to_string(),
        serie: (appareils.len() + licences.len()) as i64,
        appareils: appareils.iter().map(Uuid::to_string).collect(),
        licences: licences.iter().map(Uuid::to_string).collect(),
        emis_le: maintenant(),
    };
    Ok(Json(ReponseRevocations { liste: etat.cfg.cle_licences.signer("revocations+jwt", &liste) }))
}

/// `GET /offres/publiques`
pub async fn offres_publiques(State(etat): State<Arc<Etat>>) -> Resultat<Json<ListeOffres>> {
    let lignes: Vec<(String, String, Vec<String>, i32, String, String)> = sqlx::query_as(
        "SELECT code, nom, modules, appareils_max, prix::text, devise FROM plateforme.offre WHERE publique ORDER BY prix, code",
    )
    .fetch_all(&etat.pool).await?;
    Ok(Json(ListeOffres {
        elements: lignes.into_iter().map(|(code, nom, modules, appareils_max, valeur, devise)| Offre {
            code, nom, modules, appareils_max, prix: Montant { valeur, devise },
        }).collect(),
    }))
}
