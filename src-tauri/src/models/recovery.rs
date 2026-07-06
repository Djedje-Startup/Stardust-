// src/models/recovery.rs - AVEC CHIFFREMENT

use serde::{Deserialize, Serialize};
use chrono::{DateTime, Utc};
use uuid::Uuid;

// ================================================================
// REQUÊTES (EN CLAIR)
// ================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryInitRequest {
    pub identifier: String,  // email ou numéro d'agrément
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryVerifyRequest {
    pub etablissement_id: String,
    pub otp: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryCompleteRequest {
    pub etablissement_id: String,
    pub otp: String,
    pub device_info: RecoveryDeviceInfo,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryDeviceInfo {
    pub device_id: String,
    pub device_name: String,
    pub os: String,
    pub version: String,
}

// ================================================================
// REQUÊTES CHIFFRÉES (POUR COMPLETE RECOVERY)
// ================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryCompleteEncryptedRequest {
    pub etablissement_id: Vec<u8>,    // 🔐 CHIFFRÉ
    pub otp: Vec<u8>,                 // 🔐 CHIFFRÉ
    pub device_info: RecoveryDeviceInfoEncrypted, // 🔐 CHIFFRÉ
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryDeviceInfoEncrypted {
    pub device_id: Vec<u8>,      // 🔐 CHIFFRÉ
    pub device_name: Vec<u8>,    // 🔐 CHIFFRÉ
    pub os: Vec<u8>,             // 🔐 CHIFFRÉ
    pub version: Vec<u8>,        // 🔐 CHIFFRÉ
}

impl RecoveryCompleteEncryptedRequest {
    pub fn decrypt(&self, key: &[u8]) -> Result<RecoveryCompleteRequest, Box<dyn std::error::Error>> {
        use crate::crypto::{SmartEncryption, DataSensitivity};
        
        let (etablissement_id, _) = SmartEncryption::decrypt_smart(&self.etablissement_id, key)?;
        let etablissement_id = String::from_utf8(etablissement_id)?;
        
        let (otp, _) = SmartEncryption::decrypt_smart(&self.otp, key)?;
        let otp = String::from_utf8(otp)?;
        
        let (device_id, _) = SmartEncryption::decrypt_smart(&self.device_info.device_id, key)?;
        let device_id = String::from_utf8(device_id)?;
        
        let (device_name, _) = SmartEncryption::decrypt_smart(&self.device_info.device_name, key)?;
        let device_name = String::from_utf8(device_name)?;
        
        let (os, _) = SmartEncryption::decrypt_smart(&self.device_info.os, key)?;
        let os = String::from_utf8(os)?;
        
        let (version, _) = SmartEncryption::decrypt_smart(&self.device_info.version, key)?;
        let version = String::from_utf8(version)?;
        
        Ok(RecoveryCompleteRequest {
            etablissement_id,
            otp,
            device_info: RecoveryDeviceInfo {
                device_id,
                device_name,
                os,
                version,
            },
        })
    }
}

// ================================================================
// RÉPONSES (EN CLAIR)
// ================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryInitResponse {
    pub success: bool,
    pub message: String,
    pub etablissement: Option<RecoveryEtablissementInfo>,
    pub otp_required: bool,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryEtablissementInfo {
    pub id_etablissement: String,
    pub nom: String,
    pub ville: String,
    pub numero_agrement: String,
    pub plan: String,
    pub statut_licence: String,
    pub date_expiration: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryVerifyResponse {
    pub success: bool,
    pub message: String,
    pub data: Option<RecoveryData>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryData {
    pub etablissement: serde_json::Value,
    pub licence: serde_json::Value,
    pub configuration: serde_json::Value,
    pub secret_2fa: Option<String>,
    pub device_fingerprint: Option<String>,
    pub allowed_ips: Vec<String>,
}

// ================================================================
// RÉPONSES CHIFFRÉES (POUR COMPLETE RECOVERY)
// ================================================================

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryCompleteEncryptedResponse {
    pub success: bool,
    pub message: String,
    pub data: Option<RecoveryDataEncrypted>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct RecoveryDataEncrypted {
    pub etablissement: Vec<u8>,   // 🔐 CHIFFRÉ
    pub licence: Vec<u8>,         // 🔐 CHIFFRÉ
    pub configuration: Vec<u8>,   // 🔐 CHIFFRÉ
    pub secret_2fa: Vec<u8>,      // 🔐 CHIFFRÉ
    pub device_fingerprint: Vec<u8>, // 🔐 CHIFFRÉ
    pub allowed_ips: Vec<u8>,     // 🔐 CHIFFRÉ
}

impl RecoveryCompleteEncryptedResponse {
    pub fn encrypt(data: RecoveryData, key: &[u8]) -> Result<Self, Box<dyn std::error::Error>> {
        use crate::crypto::{SmartEncryption, DataSensitivity};
        
        // ✅ Sérialiser et chiffrer l'établissement
        let etablissement_json = serde_json::to_vec(&data.etablissement)?;
        let etablissement = SmartEncryption::encrypt_smart(&etablissement_json, DataSensitivity::Sensitive, key)?;
        
        // ✅ Sérialiser et chiffrer la licence
        let licence_json = serde_json::to_vec(&data.licence)?;
        let licence = SmartEncryption::encrypt_smart(&licence_json, DataSensitivity::Sensitive, key)?;
        
        // ✅ Sérialiser et chiffrer la configuration
        let config_json = serde_json::to_vec(&data.configuration)?;
        let configuration = SmartEncryption::encrypt_smart(&config_json, DataSensitivity::Sensitive, key)?;
        
        // ✅ Chiffrer le secret 2FA (si présent)
        let secret_2fa = if let Some(s) = data.secret_2fa {
            SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Critical, key)?
        } else {
            Vec::new()
        };
        
        // ✅ Chiffrer le fingerprint (si présent)
        let device_fingerprint = if let Some(s) = data.device_fingerprint {
            SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key)?
        } else {
            Vec::new()
        };
        
        // ✅ Sérialiser et chiffrer les IP autorisées
        let allowed_ips_json = serde_json::to_vec(&data.allowed_ips)?;
        let allowed_ips = SmartEncryption::encrypt_smart(&allowed_ips_json, DataSensitivity::Public, key)?;
        
        Ok(RecoveryCompleteEncryptedResponse {
            success: true,
            message: "Récupération complétée avec succès".to_string(),
            data: Some(RecoveryDataEncrypted {
                etablissement,
                licence,
                configuration,
                secret_2fa,
                device_fingerprint,
                allowed_ips,
            }),
        })
    }
}

// ================================================================
// MODÈLES DE BASE DE DONNÉES
// ================================================================

#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct RecoveryOtp {
    pub id: i64,
    pub etablissement_id: String,
    pub otp: String,
    pub expires_at: DateTime<Utc>,
    pub attempts: i32,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct RecoveryAttempt {
    pub id: i64,
    pub etablissement_id: String,
    pub ip_address: String,
    pub user_agent: Option<String>,
    pub status: String,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct RecoveryLog {
    pub id: i64,
    pub etablissement_id: String,
    pub device_id: Option<String>,
    pub ip_address: String,
    pub status: String,
    pub message: Option<String>,
    pub created_at: DateTime<Utc>,
}