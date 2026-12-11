//! Protocole de synchronisation (spécification 9).

use serde::{Deserialize, Serialize};

/// Nature d'une opération poussée.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NatureOperation {
    Upsert,
    Suppression,
}

/// Une opération de l'outbox du client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Operation {
    pub op_id: String,
    pub entite: String,
    pub entite_id: String,
    pub operation: NatureOperation,
    pub row_version: i64,
    /// Version serveur de l'entité connue du client au moment de l'écriture (0 = nouvelle).
    pub version_serveur_connue: i64,
    pub donnees: serde_json::Value,
    pub cree_le: String,
}

/// `POST /sync/pousser` — au plus 500 opérations.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandePousser {
    pub protocole: u32,
    pub operations: Vec<Operation>,
}

/// Nombre maximal d'opérations par lot.
pub const OPERATIONS_MAX_PAR_LOT: usize = 500;

/// Résultat d'une opération.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "statut", rename_all = "snake_case", deny_unknown_fields)]
pub enum ResultatOperation {
    Applique { op_id: String, version_serveur: i64 },
    DejaApplique { op_id: String },
    Conflit { op_id: String, version_serveur: i64, donnees_serveur: serde_json::Value, regle: String },
    Differe { op_id: String, raison: String },
    Rejete { op_id: String, code: String, detail: String },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReponsePousser {
    pub resultats: Vec<ResultatOperation>,
}

/// Un changement descendant.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Changement {
    pub entite: String,
    pub entite_id: String,
    pub version_serveur: i64,
    pub supprime: bool,
    pub donnees: serde_json::Value,
}

/// `GET /sync/tirer?depuis=<curseur>&limite=<n>`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReponseTirer {
    pub elements: Vec<Changement>,
    /// Curseur à renvoyer au prochain tirage (version serveur maximale vue).
    pub curseur_suivant: i64,
    pub encore: bool,
}

/// `GET /sync/etat`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EtatSync {
    pub version_serveur: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_resultat_porte_son_statut() {
        let r = ResultatOperation::DejaApplique { op_id: "x".into() };
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["statut"], "deja_applique");
    }

    #[test]
    fn une_operation_refuse_un_champ_inconnu() {
        let json = r#"{"op_id":"a","entite":"e","entite_id":"i","operation":"upsert","row_version":1,
            "version_serveur_connue":0,"donnees":{},"cree_le":"t","organisation_forcee":"x"}"#;
        assert!(serde_json::from_str::<Operation>(json).is_err());
    }
}

/// `GET /sync/amorcage?entite=<e>&curseur=<c>` — premier démarrage d'un poste.
/// Après la dernière page, le client tire depuis `version_serveur`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReponseAmorcage {
    pub elements: Vec<Changement>,
    pub curseur_suivant: Option<String>,
    pub version_serveur: i64,
}

/// `POST /fichiers` (corps : octets bruts).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FichierDepose {
    /// SHA-256 du contenu, en hexadécimal.
    pub empreinte: String,
    pub taille: u64,
}
