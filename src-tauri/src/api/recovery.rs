// src/api/recovery.rs - AVEC CHIFFREMENT (CORRIGÉ)

use actix_web::{web, HttpResponse, Responder, HttpRequest};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;
use chrono::{Utc, Duration};
use rand::Rng;
use log::{info, warn, error};

use crate::models::recovery::*;
use crate::services::recovery_service::RecoveryService;
use crate::crypto::{CryptoKeyManager, SmartEncryption, DataSensitivity};

// ================================================================
// 1. INITIER LA RÉCUPÉRATION
// ================================================================

pub async fn init_recovery(
    req: web::Json<RecoveryInitRequest>,
    req_http: HttpRequest,
    pool: web::Data<PgPool>,
    key_manager: web::Data<CryptoKeyManager>,  // ✅ AJOUTÉ
) -> impl Responder {
    info!("🔍 Initiation récupération: {}", req.identifier);
    
    // ✅ Passer key_manager
    let service = RecoveryService::new(pool.get_ref().clone(), key_manager.get_ref().clone());
    
    let client_ip = req_http
        .connection_info()
        .realip_remote_addr()
        .unwrap_or("0.0.0.0")
        .to_string();
    
    match service.init_recovery(&req.identifier, &client_ip).await {
        Ok(response) => HttpResponse::Ok().json(response),
        Err(e) => {
            error!("❌ Erreur initiation récupération: {}", e);
            HttpResponse::BadRequest().json(json!({
                "success": false,
                "error": e.to_string()
            }))
        }
    }
}

// ================================================================
// 2. VÉRIFIER L'OTP
// ================================================================

pub async fn verify_recovery_otp(
    req: web::Json<RecoveryVerifyRequest>,
    req_http: HttpRequest,
    pool: web::Data<PgPool>,
    key_manager: web::Data<CryptoKeyManager>,  // ✅ AJOUTÉ
) -> impl Responder {
    info!("🔍 Vérification OTP pour: {}", req.etablissement_id);
    
    // ✅ Passer key_manager
    let service = RecoveryService::new(pool.get_ref().clone(), key_manager.get_ref().clone());
    
    let client_ip = req_http
        .connection_info()
        .realip_remote_addr()
        .unwrap_or("0.0.0.0")
        .to_string();
    
    match service.verify_otp(&req.etablissement_id, &req.otp, &client_ip).await {
        Ok(response) => HttpResponse::Ok().json(response),
        Err(e) => {
            error!("❌ Erreur vérification OTP: {}", e);
            HttpResponse::BadRequest().json(json!({
                "success": false,
                "error": e.to_string()
            }))
        }
    }
}

// ================================================================
// 3. COMPLÉTER LA RÉCUPÉRATION (restaurer les données) - CHIFFRÉ
// ================================================================

// ================================================================
// REQUÊTE CHIFFRÉE POUR COMPLETE RECOVERY
// ================================================================

#[derive(Debug, Deserialize)]
pub struct RecoveryCompleteEncryptedRequest {
    pub etablissement_id: Vec<u8>,    // 🔐 CHIFFRÉ
    pub otp: Vec<u8>,                 // 🔐 CHIFFRÉ
    pub device_info: RecoveryDeviceInfoEncrypted, // 🔐 CHIFFRÉ
}

#[derive(Debug, Deserialize)]
pub struct RecoveryDeviceInfoEncrypted {
    pub device_id: Vec<u8>,      // 🔐 CHIFFRÉ
    pub device_name: Vec<u8>,    // 🔐 CHIFFRÉ
    pub os: Vec<u8>,             // 🔐 CHIFFRÉ
    pub version: Vec<u8>,        // 🔐 CHIFFRÉ
}

impl RecoveryCompleteEncryptedRequest {
    pub fn decrypt(&self, key: &[u8]) -> Result<RecoveryCompleteRequest, Box<dyn std::error::Error>> {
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
// RÉPONSE CHIFFRÉE POUR COMPLETE RECOVERY
// ================================================================

#[derive(Debug, Serialize)]
pub struct RecoveryCompleteEncryptedResponse {
    pub success: bool,
    pub message: String,
    pub data: Option<RecoveryDataEncrypted>,
}

#[derive(Debug, Serialize)]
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
        let etablissement_json = serde_json::to_vec(&data.etablissement)?;
        let etablissement = SmartEncryption::encrypt_smart(&etablissement_json, DataSensitivity::Sensitive, key)?;
        
        let licence_json = serde_json::to_vec(&data.licence)?;
        let licence = SmartEncryption::encrypt_smart(&licence_json, DataSensitivity::Sensitive, key)?;
        
        let config_json = serde_json::to_vec(&data.configuration)?;
        let configuration = SmartEncryption::encrypt_smart(&config_json, DataSensitivity::Sensitive, key)?;
        
        let secret_2fa = if let Some(s) = data.secret_2fa {
            SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Critical, key)?
        } else {
            Vec::new()
        };
        
        let device_fingerprint = if let Some(s) = data.device_fingerprint {
            SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key)?
        } else {
            Vec::new()
        };
        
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

/// ✅ Compléter la récupération (restaurer les données) - CHIFFRÉ
pub async fn complete_recovery(
    req: web::Json<RecoveryCompleteEncryptedRequest>,
    req_http: HttpRequest,
    pool: web::Data<PgPool>,
    key_manager: web::Data<CryptoKeyManager>,  // ✅ AJOUTÉ
) -> impl Responder {
    info!("🔄 Finalisation récupération (chiffrée)");
    
    // ✅ 1. Déchiffrer les données
    let key = key_manager.get_current_key();
    let decrypted = match req.decrypt(&key.key) {
        Ok(d) => d,
        Err(e) => {
            error!("❌ Erreur déchiffrement: {}", e);
            return HttpResponse::BadRequest().json(json!({
                "success": false,
                "error": format!("Erreur déchiffrement: {}", e)
            }));
        }
    };
    
    info!("🔍 Finalisation récupération pour: {}", decrypted.etablissement_id);
    
    // ✅ Passer key_manager
    let service = RecoveryService::new(pool.get_ref().clone(), key_manager.get_ref().clone());
    
    let client_ip = req_http
        .connection_info()
        .realip_remote_addr()
        .unwrap_or("0.0.0.0")
        .to_string();
    
    match service.complete_recovery(
        &decrypted.etablissement_id,
        &decrypted.otp,
        &decrypted.device_info,
        &client_ip,
    ).await {
        Ok(response) => {
            // ✅ 2. Chiffrer la réponse si des données sont présentes
            if let Some(data) = response.data {
                match RecoveryCompleteEncryptedResponse::encrypt(data, &key.key) {
                    Ok(encrypted_response) => HttpResponse::Ok().json(encrypted_response),
                    Err(e) => {
                        error!("❌ Erreur chiffrement réponse: {}", e);
                        HttpResponse::InternalServerError().json(json!({
                            "success": false,
                            "error": format!("Erreur chiffrement: {}", e)
                        }))
                    }
                }
            } else {
                HttpResponse::Ok().json(json!({
                    "success": response.success,
                    "message": response.message,
                    "data": None::<serde_json::Value>
                }))
            }
        }
        Err(e) => {
            error!("❌ Erreur finalisation récupération: {}", e);
            HttpResponse::BadRequest().json(json!({
                "success": false,
                "error": e.to_string()
            }))
        }
    }
}