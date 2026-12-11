//! Réponse d'erreur RFC 9457 (spécification 6).

use axum::http::{header, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use stardust_contrat::erreur::{CodeErreur, Probleme};

#[derive(Debug)]
pub struct ErreurApi {
    pub code: CodeErreur,
    pub detail: String,
    pub reessayer_dans: Option<u64>,
}

impl ErreurApi {
    pub fn new(code: CodeErreur, detail: impl Into<String>) -> Self {
        Self { code, detail: detail.into(), reessayer_dans: None }
    }
    pub fn auth() -> Self {
        Self::new(CodeErreur::AuthentificationRequise, "Authentification requise.")
    }
    pub fn introuvable() -> Self {
        Self::new(CodeErreur::RessourceIntrouvable, "Ressource introuvable.")
    }
    pub fn invalide(detail: impl Into<String>) -> Self {
        Self::new(CodeErreur::RequeteInvalide, detail)
    }
    pub fn licence() -> Self {
        // Un seul message pour clé inexistante, utilisée, expirée ou révoquée (8.6).
        Self::new(CodeErreur::LicenceIndisponible, "Cette clé de licence ne peut pas être utilisée.")
    }
    pub fn interne(cause: impl std::fmt::Display) -> Self {
        // La cause va au journal, jamais au client.
        log::error!("erreur interne : {cause}");
        Self::new(CodeErreur::ErreurInterne, "Une erreur est survenue. Réessayez plus tard.")
    }
}

impl From<sqlx::Error> for ErreurApi {
    fn from(e: sqlx::Error) -> Self {
        Self::interne(e)
    }
}

impl IntoResponse for ErreurApi {
    fn into_response(self) -> Response {
        let corps = Probleme::nouveau(self.code, self.detail, uuid::Uuid::now_v7().to_string());
        let statut = StatusCode::from_u16(corps.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut r = (statut, serde_json::to_string(&corps).unwrap_or_default()).into_response();
        r.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("application/problem+json"));
        if let Some(s) = self.reessayer_dans {
            r.headers_mut().insert(header::RETRY_AFTER, HeaderValue::from(s));
        }
        r
    }
}

pub type Resultat<T> = Result<T, ErreurApi>;
