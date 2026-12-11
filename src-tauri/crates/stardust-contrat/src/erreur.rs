//! Erreurs RFC 9457 et codes stables (spécification 6, « Codes d'erreur stables »).

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Codes d'erreur **stables** : un client peut s'y fier. Ne jamais renommer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CodeErreur {
    RequeteInvalide,
    AuthentificationRequise,
    PreuveAppareilInvalide,
    PermissionRefusee,
    RessourceIntrouvable,
    ConflitVersion,
    LicenceIndisponible,
    VersionPerimee,
    VersionRequise,
    Validation,
    CompteVerrouille,
    MiseAJourRequise,
    TropDeRequetes,
    OrganisationIncoherente,
    ErreurInterne,
}

impl CodeErreur {
    /// Statut HTTP associé.
    pub fn statut(self) -> u16 {
        use CodeErreur::*;
        match self {
            RequeteInvalide => 400,
            AuthentificationRequise | PreuveAppareilInvalide => 401,
            PermissionRefusee => 403,
            RessourceIntrouvable => 404,
            ConflitVersion | LicenceIndisponible => 409,
            VersionPerimee => 412,
            VersionRequise => 428,
            Validation | OrganisationIncoherente => 422,
            CompteVerrouille => 423,
            MiseAJourRequise => 426,
            TropDeRequetes => 429,
            ErreurInterne => 500,
        }
    }

    /// Titre court, en français, sans détail technique.
    pub fn titre(self) -> &'static str {
        use CodeErreur::*;
        match self {
            RequeteInvalide => "Requête invalide",
            AuthentificationRequise => "Authentification requise",
            PreuveAppareilInvalide => "Preuve d'appareil invalide",
            PermissionRefusee => "Permission refusée",
            RessourceIntrouvable => "Ressource introuvable",
            ConflitVersion => "Conflit de version",
            LicenceIndisponible => "Licence indisponible",
            VersionPerimee => "Version périmée",
            VersionRequise => "Version requise",
            Validation => "Données invalides",
            CompteVerrouille => "Compte temporairement verrouillé",
            MiseAJourRequise => "Mise à jour requise",
            TropDeRequetes => "Trop de requêtes",
            OrganisationIncoherente => "Organisation incohérente",
            ErreurInterne => "Erreur interne",
        }
    }
}

/// Corps `application/problem+json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Probleme {
    #[serde(rename = "type")]
    pub type_: String,
    pub title: String,
    pub status: u16,
    pub code: CodeErreur,
    pub detail: String,
    pub request_id: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub champs: BTreeMap<String, String>,
}

impl Probleme {
    pub fn nouveau(code: CodeErreur, detail: impl Into<String>, request_id: impl Into<String>) -> Self {
        Self {
            type_: format!("https://stardust.djedje/erreurs/{}", serde_json::to_value(code).unwrap().as_str().unwrap()),
            title: code.titre().to_string(),
            status: code.statut(),
            code,
            detail: detail.into(),
            request_id: request_id.into(),
            champs: BTreeMap::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn les_codes_se_serialisent_en_snake_case_stable() {
        let v = serde_json::to_value(CodeErreur::LicenceIndisponible).unwrap();
        assert_eq!(v, "licence_indisponible");
        assert_eq!(CodeErreur::RessourceIntrouvable.statut(), 404);
    }

    #[test]
    fn un_probleme_refuse_les_champs_inconnus() {
        let json = r#"{"type":"t","title":"x","status":404,"code":"ressource_introuvable","detail":"d","request_id":"r","pirate":1}"#;
        assert!(serde_json::from_str::<Probleme>(json).is_err());
    }
}
