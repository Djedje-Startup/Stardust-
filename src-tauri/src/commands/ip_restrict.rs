// src/commands/ip_restrict.rs - AVEC CHIFFREMENT

use tauri::command;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use log::{info, error};
use crate::crypto::CryptoKeyManager;  // ✅ AJOUTÉ
use crate::services::ip_restrict_service::IpRestrictService;

// ================================================================
// AJOUTER UNE IP AUTORISÉE
// ================================================================

#[command]
pub async fn add_allowed_ip(
    licence_key: String,
    ip_address: String,
    description: Option<String>,
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,  // ✅ AJOUTÉ
) -> Result<Value, String> {
    info!("🔒 Ajout IP autorisée: {} pour {}", ip_address, licence_key);
    
    // ✅ Passer key_manager (2 arguments)
    let service = IpRestrictService::new(pool.inner().clone(), key_manager.inner().clone());
    
    match service.add_allowed_ip(&licence_key, &ip_address, description.as_deref(), Some("user")).await {
        Ok(_) => Ok(json!({
            "success": true,
            "message": format!("IP {} ajoutée pour {}", ip_address, licence_key)
        })),
        Err(e) => {
            error!("❌ Erreur: {}", e);
            Ok(json!({
                "success": false,
                "error": e.to_string()
            }))
        }
    }
}

// ================================================================
// SUPPRIMER UNE IP AUTORISÉE
// ================================================================

#[command]
pub async fn remove_allowed_ip(
    licence_key: String,
    ip_address: String,
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,  // ✅ AJOUTÉ
) -> Result<Value, String> {
    info!("🗑️ Suppression IP autorisée: {} pour {}", ip_address, licence_key);
    
    // ✅ Passer key_manager (2 arguments)
    let service = IpRestrictService::new(pool.inner().clone(), key_manager.inner().clone());
    
    match service.remove_allowed_ip(&licence_key, &ip_address).await {
        Ok(removed) => Ok(json!({
            "success": removed,
            "message": if removed { format!("IP {} supprimée", ip_address) } else { "IP non trouvée".to_string() }
        })),
        Err(e) => {
            error!("❌ Erreur: {}", e);
            Ok(json!({
                "success": false,
                "error": e.to_string()
            }))
        }
    }
}

// ================================================================
// LISTER LES IP AUTORISÉES
// ================================================================

#[command]
pub async fn get_allowed_ips(
    licence_key: String,
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,  // ✅ AJOUTÉ
) -> Result<Value, String> {
    info!("📋 Récupération des IP autorisées pour {}", licence_key);
    
    // ✅ Passer key_manager (2 arguments)
    let service = IpRestrictService::new(pool.inner().clone(), key_manager.inner().clone());
    
    match service.get_allowed_ips(&licence_key).await {
        Ok(ips) => Ok(json!({
            "success": true,
            "data": ips
        })),
        Err(e) => {
            error!("❌ Erreur: {}", e);
            Ok(json!({
                "success": false,
                "error": e.to_string()
            }))
        }
    }
}