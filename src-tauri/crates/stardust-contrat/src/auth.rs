//! Identité et sessions (spécification 5.1, 5.2, 7.1).

use serde::{Deserialize, Serialize};

/// `POST /auth/connexion`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandeConnexion {
    pub email: String,
    pub mot_de_passe: String,
}

/// `POST /auth/rafraichir`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandeRafraichissement {
    pub jeton_rafraichissement: String,
}

/// Réponse de connexion et de rafraîchissement.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jetons {
    pub jeton_acces: String,
    /// Durée de vie du jeton d'accès, en secondes.
    pub expire_dans: u64,
    pub jeton_rafraichissement: String,
}

/// Audience d'un jeton d'accès.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Audience {
    Djedje,
    Zenith,
    Admin,
}

/// Type de principal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypePrincipal {
    Utilisateur,
    Responsable,
    Plateforme,
    Service,
}

/// Réclamations du jeton d'accès (spécification 5.2). Aucune permission
/// détaillée : elles sont résolues côté serveur à chaque requête.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReclamationsAcces {
    pub iss: String,
    /// Identifiant de la personne.
    pub sub: String,
    pub aud: Audience,
    pub typ: TypePrincipal,
    /// Organisation ; absente pour un responsable légal ou la plateforme.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub org: Option<String>,
    /// Session (famille de jetons de rafraîchissement).
    pub sid: String,
    pub jti: String,
    pub iat: i64,
    pub exp: i64,
    /// Version des permissions.
    pub pv: i64,
    /// Liaison à la clé d'appareil (RFC 9449) ; présente pour DjeDje.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cnf: Option<Confirmation>,
}

/// `cnf` : empreinte RFC 7638 de la clé publique de l'appareil.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Confirmation {
    pub jkt: String,
}

/// `GET /auth/moi`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moi {
    pub personne_id: String,
    pub organisation_id: Option<String>,
    pub email: String,
    pub typ: TypePrincipal,
    /// Permissions effectives `module:action` — pour l'affichage seulement,
    /// le serveur revérifie à chaque requête.
    pub permissions: Vec<String>,
}

/// `POST /auth/mot-de-passe`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChangementMotDePasse {
    pub ancien: String,
    pub nouveau: String,
}

/// Une clé publique du JWKS (`GET /.well-known/jwks.json`), RFC 8037 (OKP/Ed25519).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CleJwk {
    pub kty: String,
    pub crv: String,
    pub kid: String,
    /// Clé publique, base64url sans remplissage.
    pub x: String,
    #[serde(rename = "use")]
    pub usage: String,
    pub alg: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Jwks {
    pub keys: Vec<CleJwk>,
}

/// Réponse `202` de `POST /auth/connexion` quand un second facteur est exigé.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Defi2fa {
    /// Jeton de défi, à usage unique, à renvoyer à `POST /auth/2fa`.
    pub defi: String,
    pub expire_dans: u64,
}

/// `POST /auth/2fa`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandeDeuxFacteurs {
    pub defi: String,
    pub code: String,
}

/// `POST /recuperation/demarrer` — réponse identique que le compte existe ou non.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandeRecuperation {
    pub email: String,
}

/// `POST /recuperation/verifier`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct VerificationRecuperation {
    pub email: String,
    pub code: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JetonRecuperation {
    pub jeton_recuperation: String,
    pub expire_dans: u64,
}

/// `POST /recuperation/terminer`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FinRecuperation {
    pub jeton_recuperation: String,
    pub nouveau_mot_de_passe: String,
}
