// src/models/licence.rs - AVEC CHIFFREMENT (CORRIGÉ DÉFINITIVEMENT - v3)
// ✅ RÈGLE : seuls les champs TEXTE sensibles sont chiffrés (Vec<u8>).
//    Tous les compteurs/flags numériques restent en i64 EN CLAIR.
// ✅ status est EN CLAIR (String) car colonne TEXT avec CHECK constraint
// ⚠️ ATTENTION : decrypt_or_raw NE DOIT JAMAIS contenir de heuristique du
//    type "si c'est du texte ASCII imprimable, c'est déjà en clair".
//    Un JSON chiffré (base64 + accolades + deux-points) EST composé à 100%
//    de caractères ASCII imprimables. Une telle heuristique fait donc
//    TOUJOURS échouer le vrai déchiffrement et casse silencieusement
//    l'affichage (données "en clair" qui sont en fait le JSON chiffré brut).
//    Si ce commentaire disparaît d'une future version, vérifier que le
//    bloc heuristique n'a pas été réintroduit par erreur.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use chrono::{DateTime, Utc};
use anyhow::{Result, anyhow};
use crate::crypto::{SmartEncryption, DataSensitivity};

use crate::models::etablissement::EtablissementInfo;

// ================================================================
// MODÈLE PRINCIPAL - Activations Keys
// ================================================================

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct ActivationKey {
    pub id: i64,
    pub key_text: String,
    pub school_name: String,
    pub plan: String,
    pub status: String,          // ✅ EN CLAIR (CHECK constraint)
    pub created_at: String,
    pub expires_at: String,
    pub uses: i64,
    pub hw_lock: i64,
    pub two_fa: i64,
    pub secret_2fa: Option<String>, 
    pub ip_restrict: i64,
    pub auto_revoke: i64,
    pub sec_score: i64,
    pub fingerprint: Option<String>,
    pub activation_method: String,
    pub revocations: i64,
    pub key_hash: String,
    pub note: Option<String>,
    pub created_by: Option<String>,
    pub id_etablissement: Option<String>,  // ✅ EN CLAIR (clé étrangère)
    pub synced: i64,
    pub sync_date: Option<String>,
}

// ================================================================
// VERSION CHIFFRÉE DE ACTIVATION KEY
// ================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ActivationKeyEncrypted {
    pub id: i64,
    pub key_text: Vec<u8>,
    pub school_name: Vec<u8>,
    pub plan: Vec<u8>,
    // ✅ status est EN CLAIR (String) - CHECK constraint
    pub status: String,              // ✅ EN CLAIR (TEXT avec CHECK)
    pub created_at: Vec<u8>,
    pub expires_at: Vec<u8>,
    pub uses: i64,
    pub hw_lock: i64,
    pub two_fa: i64,
    pub ip_restrict: i64,
    pub auto_revoke: i64,
    pub sec_score: i64,
    pub revocations: i64,
    pub synced: i64,
    pub secret_2fa: Option<Vec<u8>>,
    pub fingerprint: Option<Vec<u8>>,
    pub activation_method: Vec<u8>,
    pub key_hash: Vec<u8>,
    pub note: Option<Vec<u8>>,
    pub created_by: Option<Vec<u8>>,
    // ✅ id_etablissement est une clé étrangère, elle est EN CLAIR
    pub id_etablissement: Option<String>,  // ✅ EN CLAIR (UUID)
    pub sync_date: Option<String>,
}

// ================================================================
// IMPLÉMENTATION - CHIFFREMENT
// ================================================================

impl ActivationKey {
    pub fn generate_key_hash(key_text: &str) -> String {
        use sha3::{Digest, Sha3_256};
        let mut hasher = Sha3_256::new();
        hasher.update(key_text.as_bytes());
        format!("sha256:{:x}", hasher.finalize())
    }
    
    pub fn encrypt(&self, key: &[u8]) -> Result<ActivationKeyEncrypted> {
        Ok(ActivationKeyEncrypted {
            id: self.id,
            key_text: SmartEncryption::encrypt_smart(self.key_text.as_bytes(), DataSensitivity::Critical, key)?,
            school_name: SmartEncryption::encrypt_smart(self.school_name.as_bytes(), DataSensitivity::Sensitive, key)?,
            plan: SmartEncryption::encrypt_smart(self.plan.as_bytes(), DataSensitivity::Sensitive, key)?,
            // ✅ status reste en clair
            status: self.status.clone(),
            created_at: SmartEncryption::encrypt_smart(self.created_at.as_bytes(), DataSensitivity::Public, key)?,
            expires_at: SmartEncryption::encrypt_smart(self.expires_at.as_bytes(), DataSensitivity::Sensitive, key)?,
            uses: self.uses,
            hw_lock: self.hw_lock,
            two_fa: self.two_fa,
            ip_restrict: self.ip_restrict,
            auto_revoke: self.auto_revoke,
            sec_score: self.sec_score,
            revocations: self.revocations,
            synced: self.synced,
            secret_2fa: self.secret_2fa.as_ref().map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Critical, key)).transpose()?,
            fingerprint: self.fingerprint.as_ref().map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key)).transpose()?,
            activation_method: SmartEncryption::encrypt_smart(self.activation_method.as_bytes(), DataSensitivity::Public, key)?,
            key_hash: SmartEncryption::encrypt_smart(self.key_hash.as_bytes(), DataSensitivity::Critical, key)?,
            note: self.note.as_ref().map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key)).transpose()?,
            created_by: self.created_by.as_ref().map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key)).transpose()?,
            // ✅ id_etablissement reste en clair (clé étrangère)
            id_etablissement: self.id_etablissement.clone(),
            sync_date: self.sync_date.clone(),
        })
    }
}

// ================================================================
// IMPLÉMENTATION - DÉCHIFFREMENT
// ================================================================

impl ActivationKeyEncrypted {
    /// ✅ Tente TOUJOURS le vrai déchiffrement, sans AUCUNE heuristique.
    /// ⚠️ Une erreur ici est PROPAGÉE (jamais masquée) : un ancien
    /// comportement retombait silencieusement sur les octets bruts en cas
    /// d'échec réel (mauvaise clé, donnée corrompue), ce qui affichait des
    /// données illisibles dans l'UI sans jamais signaler d'erreur claire —
    /// un bug "endormi" indétectable en usage normal. Tous les appelants de
    /// `decrypt()` gèrent déjà correctement un `Result` (échec de la
    /// commande Tauri concernée, ou enregistrement ignoré + log), donc
    /// propager est sans danger.
    fn decrypt_or_raw(data: &[u8], key: &[u8]) -> Result<Vec<u8>> {
        if data.is_empty() {
            return Ok(Vec::new());
        }

        match SmartEncryption::decrypt_smart(data, key) {
            Ok((decrypted, _)) => Ok(decrypted),
            Err(e) => {
                log::error!("❌ Échec de déchiffrement (clé invalide ou donnée corrompue): {}", e);
                Err(anyhow!("Échec de déchiffrement: {}", e))
            }
        }
    }
    
    pub fn decrypt(&self, key: &[u8]) -> Result<ActivationKey> {
        let key_text_bytes = Self::decrypt_or_raw(&self.key_text, key)?;
        let key_text = String::from_utf8(key_text_bytes)
            .unwrap_or_else(|_| String::from_utf8_lossy(&self.key_text).to_string());
        
        let school_name_bytes = Self::decrypt_or_raw(&self.school_name, key)?;
        let school_name = String::from_utf8(school_name_bytes)
            .unwrap_or_else(|_| String::from_utf8_lossy(&self.school_name).to_string());
        
        let plan_bytes = Self::decrypt_or_raw(&self.plan, key)?;
        let plan = String::from_utf8(plan_bytes)
            .unwrap_or_else(|_| String::from_utf8_lossy(&self.plan).to_string());
        
        // ✅ status est déjà en clair
        let status = self.status.clone();
        
        let created_at_bytes = Self::decrypt_or_raw(&self.created_at, key)?;
        let created_at = String::from_utf8(created_at_bytes)
            .unwrap_or_else(|_| String::from_utf8_lossy(&self.created_at).to_string());
        
        let expires_at_bytes = Self::decrypt_or_raw(&self.expires_at, key)?;
        let expires_at = String::from_utf8(expires_at_bytes)
            .unwrap_or_else(|_| String::from_utf8_lossy(&self.expires_at).to_string());
        
        let secret_2fa = if let Some(ref s) = self.secret_2fa {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .unwrap_or_else(|_| String::from_utf8_lossy(s).to_string()))
        } else { None };
        
        let fingerprint = if let Some(ref s) = self.fingerprint {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .unwrap_or_else(|_| String::from_utf8_lossy(s).to_string()))
        } else { None };
        
        let activation_method_bytes = Self::decrypt_or_raw(&self.activation_method, key)?;
        let activation_method = String::from_utf8(activation_method_bytes)
            .unwrap_or_else(|_| String::from_utf8_lossy(&self.activation_method).to_string());
        
        let key_hash_bytes = Self::decrypt_or_raw(&self.key_hash, key)?;
        let key_hash = String::from_utf8(key_hash_bytes)
            .unwrap_or_else(|_| String::from_utf8_lossy(&self.key_hash).to_string());
        
        let note = if let Some(ref s) = self.note {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .unwrap_or_else(|_| String::from_utf8_lossy(s).to_string()))
        } else { None };
        
        let created_by = if let Some(ref s) = self.created_by {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .unwrap_or_else(|_| String::from_utf8_lossy(s).to_string()))
        } else { None };
        
        // ✅ id_etablissement est déjà en clair (Option<String>)
        let id_etablissement = self.id_etablissement.clone();

        Ok(ActivationKey {
            id: self.id,
            key_text,
            school_name,
            plan,
            status,                    // ✅ Déjà en clair
            created_at,
            expires_at,
            uses: self.uses,
            hw_lock: self.hw_lock,
            two_fa: self.two_fa,
            secret_2fa,
            ip_restrict: self.ip_restrict,
            auto_revoke: self.auto_revoke,
            sec_score: self.sec_score,
            fingerprint,
            activation_method,
            revocations: self.revocations,
            key_hash,
            note,
            created_by,
            id_etablissement,          // ✅ Déjà en clair
            synced: self.synced,
            sync_date: self.sync_date.clone(),
        })
    }
}

// ================================================================
// LE RESTE DU FICHIER (inchangé)
// ================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LicenceFile {
    pub licence_id: String,
    pub licence_key: String,
    pub school_id: String,
    pub plan: String,
    pub issued_at: DateTime<Utc>,
    pub expires_at: DateTime<Utc>,
    pub max_version: String,
    pub install_limit: u32,
    pub signature: String,
    pub public_key: String,
    pub challenge: String,
    pub id_etablissement: Option<String>,
    pub etablissement: Option<EtablissementInfo>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ActivationRequest {
    pub licence_key: String,
    pub nom_appareil: String,
    pub identifiant_unique: String,
    pub adresse_mac: Option<String>,
    pub metadata: Option<String>,
    pub code_totp: Option<String>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ActivationResponse {
    pub success: bool,
    pub activation_id: Option<String>,
    pub message: String,
    pub licence_details: Option<LicenseDetails>,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct LicenseDetails {
    pub plan: String,
    pub expires_at: DateTime<Utc>,
    pub days_remaining: i64,
    pub max_installations: u32,
    pub used_installations: u32,
    pub is_trial: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateLicenceRequest {
    pub school_name: String,
    pub plan: String,
    /// ✅ Identifiant de l'offre choisie dans le catalogue local `offres`
    /// (envoyé par le frontend). Permet de résoudre l'offre exacte
    /// (nom + durée) sans dépendre d'une correspondance textuelle fragile
    /// sur `plan` — voir `commands::licence::create_licence`.
    pub offre_id: Option<String>,
    pub hw_lock: bool,
    pub two_fa: bool,
    pub ip_restrict: bool,
    pub ip_range: Option<String>,
    pub activation_method: String,
    pub note: Option<String>,
    pub id_etablissement: Option<String>,
    pub etablissement: Option<EtablissementInfo>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateLicenceRequest {
    pub school_name: Option<String>,
    pub plan: Option<String>,
    pub expires_at: Option<String>,
    pub hw_lock: Option<bool>,
    pub two_fa: Option<bool>,
    pub ip_restrict: Option<bool>,
    pub note: Option<String>,
    pub id_etablissement: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LicenceStats {
    pub total: i64,
    pub active: i64,
    pub expired: i64,
    pub suspended: i64,
    pub revoked: i64,
    pub avg_sec_score: f64,
}

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct LicenceAllowedIp {
    pub id: i64,
    pub licence_id: String,
    pub ip_address: String,
    pub ip_range: Option<String>,
    pub description: Option<String>,
    pub created_at: String,
    pub created_by: Option<String>,
    pub synced: i32,
    pub sync_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct AddAllowedIpRequest {
    pub licence_key: String,
    pub ip_address: String,
    pub ip_range: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RemoveAllowedIpRequest {
    pub licence_key: String,
    pub ip_address: String,
}

#[derive(Debug, Deserialize)]
pub struct AddAllowedIpsBatchRequest {
    pub licence_key: String,
    pub ips: Vec<String>,
}