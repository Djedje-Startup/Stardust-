//! Licences à usage unique (spécification 8).

use serde::{Deserialize, Serialize};

/// Appareil qui s'active. La clé publique Ed25519 est générée SUR l'appareil.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppareilActivation {
    /// Clé publique Ed25519, base64url sans remplissage (32 octets).
    pub cle_publique: String,
    /// Empreinte matérielle calculée en Rust côté client (base64url, 32 octets).
    pub empreinte_materielle: String,
    pub nom: String,
}

/// Organisation créée par l'activation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrganisationActivation {
    pub nom: String,
}

/// Premier administrateur de l'organisation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdministrateurActivation {
    pub email: String,
    pub mot_de_passe: String,
    pub nom: String,
}

/// `POST /licences/activer`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandeActivation {
    pub cle: String,
    pub appareil: AppareilActivation,
    pub organisation: OrganisationActivation,
    pub administrateur: AdministrateurActivation,
}

/// Réponse d'activation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReponseActivation {
    pub organisation_id: String,
    pub appareil_id: String,
    /// Jeton de licence signé (JWS EdDSA), vérifiable hors ligne.
    pub jeton_licence: String,
    /// Vrai si l'appareil était déjà activé avec cette clé (réactivation idempotente).
    pub reactivation: bool,
}

/// Réclamations du jeton de licence (spécification 8.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReclamationsLicence {
    pub licence_id: String,
    pub organisation_id: String,
    pub appareil_id: String,
    /// Empreinte (SHA-256, base64url) de la clé publique de l'appareil.
    pub jkt: String,
    pub empreinte_materielle: String,
    pub modules: Vec<String>,
    pub emis_le: i64,
    pub expire_le: i64,
    pub revalider_avant: i64,
    pub version: u32,
}

/// `POST /admin/licences` (administration plateforme).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandeCreationLicence {
    pub offre: String,
    pub modules: Vec<String>,
    pub appareils_max: i32,
    /// Durée de validité en jours.
    pub duree_jours: i32,
}

/// Réponse : la clé en clair n'est rendue **qu'une seule fois**.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LicenceCreee {
    pub licence_id: String,
    pub cle: String,
    pub cle_suffixe: String,
    pub expire_le: String,
}
