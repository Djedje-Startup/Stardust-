//! Qui appelle ? Extracteurs vérifiant le jeton d'accès, la session et, pour
//! DjeDje, la preuve de possession de la clé d'appareil (spécification 5.2, 5.3).

use super::crypto::{self, PreuveDpop};
use super::erreur::{ErreurApi, Resultat};
use super::{Etat, EMETTEUR};
use axum::async_trait;
use axum::extract::{FromRequestParts, OriginalUri};
use axum::http::request::Parts;
use axum::http::{HeaderMap, Method};
use stardust_contrat::auth::{Audience, ReclamationsAcces, TypePrincipal};
use stardust_contrat::erreur::CodeErreur;
use std::sync::Arc;
use uuid::Uuid;

pub fn maintenant() -> i64 {
    chrono::Utc::now().timestamp()
}

#[derive(Debug, Clone)]
pub struct Principal {
    pub personne_id: Uuid,
    pub organisation_id: Option<Uuid>,
    pub typ: TypePrincipal,
    pub aud: Audience,
    pub session_id: Uuid,
    pub jkt: Option<String>,
}

#[async_trait]
impl FromRequestParts<Arc<Etat>> for Principal {
    type Rejection = ErreurApi;

    async fn from_request_parts(parts: &mut Parts, etat: &Arc<Etat>) -> Resultat<Self> {
        let valeur = parts.headers.get("authorization").and_then(|v| v.to_str().ok()).ok_or_else(ErreurApi::auth)?;
        let jeton = valeur.strip_prefix("Bearer ").or_else(|| valeur.strip_prefix("DPoP ")).ok_or_else(ErreurApi::auth)?;
        let r: ReclamationsAcces = crypto::verifier(jeton, &etat.cfg.cle_jetons, "at+jwt").ok_or_else(ErreurApi::auth)?;
        if r.iss != EMETTEUR || r.exp <= maintenant() {
            return Err(ErreurApi::auth());
        }
        let personne_id = Uuid::parse_str(&r.sub).map_err(|_| ErreurApi::auth())?;
        let session_id = Uuid::parse_str(&r.sid).map_err(|_| ErreurApi::auth())?;
        let organisation_id = match r.org {
            Some(o) => Some(Uuid::parse_str(&o).map_err(|_| ErreurApi::auth())?),
            None => None,
        };
        // Session non révoquée, personne active, organisation inchangée.
        let valide: Option<bool> = sqlx::query_scalar(
            "SELECT s.revoquee_le IS NULL AND p.actif AND s.organisation_id IS NOT DISTINCT FROM $3
               FROM plateforme.session s JOIN plateforme.personne p ON p.id = s.personne_id
              WHERE s.id = $1 AND p.id = $2",
        )
        .bind(session_id)
        .bind(personne_id)
        .bind(organisation_id)
        .fetch_optional(&etat.pool)
        .await?;
        if valide != Some(true) {
            return Err(ErreurApi::auth());
        }
        Ok(Self { personne_id, organisation_id, typ: r.typ, aud: r.aud, session_id, jkt: r.cnf.map(|c| c.jkt) })
    }
}

/// Vérifie l'en-tête `DPoP` s'il est présent. Absent → `Ok(None)` ;
/// présent mais invalide ou rejoué → erreur.
pub fn preuve_optionnelle(etat: &Etat, entetes: &HeaderMap, methode: &Method, uri: &OriginalUri) -> Resultat<Option<PreuveDpop>> {
    let Some(v) = entetes.get("dpop") else { return Ok(None) };
    let invalide = || ErreurApi::new(CodeErreur::PreuveAppareilInvalide, "Preuve d'appareil invalide.");
    let preuve = v.to_str().map_err(|_| invalide())?;
    let url = format!("{}{}", etat.cfg.url_publique, uri.0.path());
    let t = maintenant();
    let p = crypto::verifier_dpop(preuve, methode.as_str(), &url, t).ok_or_else(invalide)?;
    if !etat.consommer_jti(format!("{}:{}", p.jkt, p.jti), p.iat, t) {
        return Err(invalide());
    }
    Ok(Some(p))
}

/// Utilisateur d'organisation agissant depuis un appareil DjeDje actif.
#[derive(Debug, Clone)]
pub struct PrincipalAppareil {
    pub principal: Principal,
    pub organisation_id: Uuid,
    pub appareil_id: Uuid,
    pub licence_id: Uuid,
}

#[async_trait]
impl FromRequestParts<Arc<Etat>> for PrincipalAppareil {
    type Rejection = ErreurApi;

    async fn from_request_parts(parts: &mut Parts, etat: &Arc<Etat>) -> Resultat<Self> {
        let principal = Principal::from_request_parts(parts, etat).await?;
        let invalide = || ErreurApi::new(CodeErreur::PreuveAppareilInvalide, "Preuve d'appareil invalide.");
        let (Some(org), Some(jkt_jeton)) = (principal.organisation_id, principal.jkt.clone()) else {
            return Err(invalide());
        };
        let uri = parts.extensions.get::<OriginalUri>().cloned().unwrap_or_else(|| OriginalUri(parts.uri.clone()));
        let preuve = preuve_optionnelle(etat, &parts.headers, &parts.method, &uri)?.ok_or_else(invalide)?;
        if preuve.jkt != jkt_jeton {
            return Err(invalide());
        }
        // Appareil actif, de CETTE organisation, licence valide.
        let ligne: Option<(Uuid, Uuid)> = sqlx::query_as(
            "SELECT a.id, a.licence_id FROM plateforme.appareil a
               JOIN plateforme.licence l ON l.id = a.licence_id
              WHERE a.jkt = $1 AND a.organisation_id = $2 AND a.revoque_le IS NULL
                AND l.revoquee_le IS NULL AND l.expire_le > now()",
        )
        .bind(&preuve.jkt)
        .bind(org)
        .fetch_optional(&etat.pool)
        .await?;
        let (appareil_id, licence_id) = ligne.ok_or_else(invalide)?;
        Ok(Self { principal, organisation_id: org, appareil_id, licence_id })
    }
}
