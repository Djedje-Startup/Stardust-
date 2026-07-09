// src/services/ip_restrict_service.rs - CORRIGÉ

use sqlx::SqlitePool;
use crate::models::licence::LicenceAllowedIp;
use crate::crypto::CryptoKeyManager;
use crate::utils::error::AppError;
use crate::utils::ip::is_ip_allowed;
use log::{info, warn};

// ✅ Importer le module licence directement
use crate::database::local::repositories::licence;

pub struct IpRestrictService {
    pool: SqlitePool,
    key_manager: CryptoKeyManager,
}

impl IpRestrictService {
    pub fn new(pool: SqlitePool, key_manager: CryptoKeyManager) -> Self {
        Self { pool, key_manager }
    }

    /// ✅ Vérifie si une IP est autorisée pour une licence
    pub async fn is_ip_allowed(&self, licence_id: &str, ip_address: &str) -> Result<bool, AppError> {
        let ip_restrict_enabled = sqlx::query_scalar::<_, i64>(
            "SELECT ip_restrict FROM licences WHERE licence_id = ?"
        )
        .bind(licence_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| AppError::Database(e.to_string()))?
        .unwrap_or(0) == 1;

        if !ip_restrict_enabled {
            return Ok(true);
        }

        // ✅ Appeler la fonction du repository licence
        let allowed = licence::is_ip_allowed(&self.pool, licence_id, ip_address)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;

        if !allowed {
            warn!("⛔ IP non autorisée: {} pour licence {}", ip_address, licence_id);
        }

        Ok(allowed)
    }

    /// ✅ Ajoute une IP autorisée
    pub async fn add_allowed_ip(
        &self,
        licence_key: &str,
        ip_address: &str,
        description: Option<&str>,
        created_by: Option<&str>,
    ) -> Result<(), AppError> {
        // ✅ Appeler la fonction du repository licence
        let licence = licence::get_by_key(&self.pool, licence_key, &self.key_manager)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?
            .ok_or_else(|| AppError::NotFound("Licence non trouvée".to_string()))?;

        if licence.ip_restrict == 0 {
            sqlx::query(
                "UPDATE licences SET ip_restrict = 1 WHERE licence_key = ?"
            )
            .bind(licence_key)
            .execute(&self.pool)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?;
            info!("🔒 ip_restrict activé pour licence: {}", licence_key);
        }

        licence::add_allowed_ip(
            &self.pool,
            &licence.id.to_string(),
            ip_address,
            None,
            description,
            created_by,
        ).await
        .map_err(|e| AppError::Database(e.to_string()))?;

        info!("✅ IP {} ajoutée pour licence {}", ip_address, licence_key);
        Ok(())
    }

    /// ✅ Supprime une IP autorisée
    pub async fn remove_allowed_ip(
        &self,
        licence_key: &str,
        ip_address: &str,
    ) -> Result<bool, AppError> {
        let licence = licence::get_by_key(&self.pool, licence_key, &self.key_manager)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?
            .ok_or_else(|| AppError::NotFound("Licence non trouvée".to_string()))?;

        let removed = licence::remove_allowed_ip(
            &self.pool,
            &licence.id.to_string(),
            ip_address,
        ).await
        .map_err(|e| AppError::Database(e.to_string()))?;

        if removed {
            info!("🗑️ IP {} supprimée pour licence {}", ip_address, licence_key);
        }

        Ok(removed)
    }

    /// ✅ Récupère toutes les IP autorisées
    pub async fn get_allowed_ips(&self, licence_key: &str) -> Result<Vec<LicenceAllowedIp>, AppError> {
        let licence = licence::get_by_key(&self.pool, licence_key, &self.key_manager)
            .await
            .map_err(|e| AppError::Database(e.to_string()))?
            .ok_or_else(|| AppError::NotFound("Licence non trouvée".to_string()))?;

        Ok(licence::get_allowed_ips(&self.pool, &licence.id.to_string())
            .await
            .map_err(|e| AppError::Database(e.to_string()))?)
    }
    
}