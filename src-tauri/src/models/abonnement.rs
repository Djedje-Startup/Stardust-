// src/models/abonnement.rs - CORRIGÉ

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use chrono::{DateTime, Utc};

// ✅ IMPORTANT : Ne plus utiliser uuid::Uuid pour les champs TEXT en SQLite
// On utilise String pour la compatibilité SQLite/PostgreSQL

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct Abonnement {
    // ✅ Tous les IDs sont des String (compatibles SQLite TEXT et PostgreSQL TEXT/UUID)
    pub abonnement_id: String,
    pub id_etablissement: String,
    pub licence_id: String,
    pub offre_id: Option<String>,
    pub plan: String,
    pub duree: String,
    pub montant_original: i32,
    pub montant_remise: i32,
    pub montant_final: i32,
    pub devise: String,
    pub date_debut: DateTime<Utc>,
    pub date_prochain_paiement: Option<DateTime<Utc>>,
    pub date_fin: Option<DateTime<Utc>>,
    pub date_annulation: Option<DateTime<Utc>>,
    pub date_debut_periode: Option<DateTime<Utc>>,
    pub date_fin_periode: Option<DateTime<Utc>>,
    pub statut_renouvellement: String,
    pub statut: String,
    pub renouvellement_auto: bool,
    pub metadata: Option<serde_json::Value>,
    pub synced: i32,
    pub sync_date: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl Default for Abonnement {
    fn default() -> Self {
        let now = Utc::now();
        Self {
            // ✅ Génération d'un ID au format UUID en String
            abonnement_id: uuid::Uuid::new_v4().to_string(),
            id_etablissement: uuid::Uuid::new_v4().to_string(),
            licence_id: uuid::Uuid::new_v4().to_string(),
            offre_id: None,
            plan: String::new(),
            duree: String::new(),
            montant_original: 0,
            montant_remise: 0,
            montant_final: 0,
            devise: "XOF".to_string(),
            date_debut: now,
            date_prochain_paiement: None,
            date_fin: None,
            date_annulation: None,
            date_debut_periode: None,
            date_fin_periode: None,
            statut_renouvellement: "AUTO".to_string(),
            statut: "INACTIF".to_string(),
            renouvellement_auto: false,
            metadata: None,
            synced: 0,
            sync_date: None,
            created_at: now,
            updated_at: now,
        }
    }
}

// ================================================================
// REQUÊTES - Les IDs restent en String pour la compatibilité
// ================================================================

#[derive(Debug, Deserialize)]
pub struct CreateAbonnementRequest {
    pub id_etablissement: String,
    pub licence_id: String,
    pub offre_id: Option<String>,
    pub plan: String,
    pub duree: String,
    pub montant_original: i32,
    pub montant_remise: i32,
    pub montant_final: i32,
    pub devise: Option<String>,
    pub date_debut: String,
    pub date_prochain_paiement: Option<String>,
    pub renouvellement_auto: Option<bool>,
    pub metadata: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateAbonnementRequest {
    pub plan: Option<String>,
    pub duree: Option<String>,
    pub montant_final: Option<i32>,
    pub renouvellement_auto: Option<bool>,
    pub statut: Option<String>,
    pub metadata: Option<String>,
}

// ================================================================
// FONCTIONS UTILITAIRES POUR LA CONVERSION
// ================================================================

pub fn generate_uuid() -> String {
    uuid::Uuid::new_v4().to_string()
}

pub fn string_to_uuid(s: &str) -> Result<uuid::Uuid, uuid::Error> {
    uuid::Uuid::parse_str(s)
}

pub fn is_valid_uuid(s: &str) -> bool {
    uuid::Uuid::parse_str(s).is_ok()
}