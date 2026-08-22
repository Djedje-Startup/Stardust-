// src/services/licence_service.rs - VERSION CORRIGÉE (status et id_etablissement en clair)

use sqlx::SqlitePool;
use sqlx::Row;
use chrono::{Utc, Duration};
use uuid::Uuid;
use rand::Rng;
use serde_json::json;
use crate::crypto::LicenseSigner;
use crate::crypto::CryptoKeyManager;
use crate::models::licence::*;
use crate::models::etablissement::EtablissementInfo;
use crate::utils::error::AppError;
use log::{info, error, warn};

// ✅ Importer verify_totp depuis api::licence
use crate::api::licence::verify_totp;

pub struct LicenceService {
    pool: SqlitePool,
    crypto: LicenseSigner,
    key_manager: CryptoKeyManager,
}

impl LicenceService {
    pub fn new(pool: SqlitePool, key_manager: CryptoKeyManager) -> Self {
        Self {
            pool,
            crypto: LicenseSigner::new(),
            key_manager,
        }
    }

    pub fn new_without_key_manager(pool: SqlitePool) -> Self {
        let master_password = std::env::var("MASTER_PASSWORD")
            .unwrap_or_else(|_| {
                #[cfg(debug_assertions)]
                {
                    "dev_master_password".to_string()
                }
                #[cfg(not(debug_assertions))]
                {
                    panic!("MASTER_PASSWORD must be set in .env");
                }
            });
        let key_manager = CryptoKeyManager::new(&master_password);
        Self {
            pool,
            crypto: LicenseSigner::new(),
            key_manager,
        }
    }

    // ================================================================
    // EXPORT - AVEC CHIFFREMENT (CORRIGÉ - clé en clair)
    // ================================================================

    pub async fn export_licence_key(&self, licence_id: i64) -> Result<LicenceFile, AppError> {
        let row = sqlx::query(
            r#"
            SELECT 
                id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            FROM activation_keys 
            WHERE id = ?
            "#
        )
        .bind(licence_id)
        .fetch_one(&self.pool)
        .await?;

        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            // ✅ status est maintenant en clair (String)
            status: row.get::<String, _>("status"),
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
        };

        let key = self.key_manager.get_current_key();
        let activation_key = encrypted.decrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;

        let expires_at = chrono::DateTime::parse_from_rfc3339(&activation_key.expires_at)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        let challenge = uuid::Uuid::new_v4().to_string();

        info!("🔑 Challenge generated for licence {}: {}", licence_id, challenge);

        let licence_key_plain = activation_key.key_text.clone();
        
        let signature = self.crypto.sign_licence_data(
            &licence_key_plain,
            &format!("key_{}", licence_id),
            &expires_at,
            &challenge,
        )?;

        let public_key = self.crypto.get_public_key_base64()?;

        let licence_file = LicenceFile {
            licence_id: format!("key_{}", licence_id),
            licence_key: licence_key_plain,
            school_id: activation_key.school_name.clone(),
            plan: activation_key.plan.clone(),
            issued_at: Utc::now(),
            expires_at,
            max_version: env!("CARGO_PKG_VERSION").to_string(),
            install_limit: 0,
            signature,
            public_key,
            challenge: challenge.clone(),
            id_etablissement: activation_key.id_etablissement,
            etablissement: None,
        };

        info!("📤 Licence exported: {} with challenge: {}", licence_file.licence_key, challenge);
        Ok(licence_file)
    }

    // ================================================================
    // EXPORT AVEC ÉTABLISSEMENT
    // ================================================================

    pub async fn export_licence_key_with_etablissement(
        &self,
        licence_id: i64,
        etablissement: &EtablissementInfo,
    ) -> Result<LicenceFile, AppError> {
        let row = sqlx::query(
            r#"
            SELECT 
                id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            FROM activation_keys 
            WHERE id = ?
            "#
        )
        .bind(licence_id)
        .fetch_one(&self.pool)
        .await?;

        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            // ✅ status est maintenant en clair (String)
            status: row.get::<String, _>("status"),
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
        };

        let key = self.key_manager.get_current_key();
        let activation_key = encrypted.decrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;

        let expires_at = chrono::DateTime::parse_from_rfc3339(&activation_key.expires_at)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        let challenge = uuid::Uuid::new_v4().to_string();

        info!("🔑 Challenge generated for licence {} with établissement: {}", licence_id, etablissement.nom);

        let licence_key_plain = activation_key.key_text.clone();
        
        let signature = self.crypto.sign_licence_data(
            &licence_key_plain,
            &format!("key_{}", licence_id),
            &expires_at,
            &challenge,
        )?;

        let public_key = self.crypto.get_public_key_base64()?;

        let licence_file = LicenceFile {
            licence_id: format!("key_{}", licence_id),
            licence_key: licence_key_plain,
            school_id: activation_key.school_name.clone(),
            plan: activation_key.plan.clone(),
            issued_at: Utc::now(),
            expires_at,
            max_version: env!("CARGO_PKG_VERSION").to_string(),
            install_limit: 0,
            signature,
            public_key,
            challenge: challenge.clone(),
            id_etablissement: Some(etablissement.id_etablissement.clone()),
            etablissement: Some(etablissement.clone()),
        };

        info!("📤 Licence exported with établissement: {} - {}", licence_file.licence_key, etablissement.nom);
        Ok(licence_file)
    }

    // ================================================================
    // ACTIVATION
    // ================================================================

    pub async fn activate_from_file(
        &self,
        licence_file: &LicenceFile,
        appareil_info: &ActivationRequest,
    ) -> Result<ActivationResponse, AppError> {
        info!("🔍 === ACTIVATION LICENCE ===");
        info!("🔍 Licence key: {}", licence_file.licence_key);
        info!("🔍 Challenge: {}", licence_file.challenge);
        info!("🔍 Signature: {}", licence_file.signature);
        info!("🔍 Public key: {}", licence_file.public_key);
        info!("🔍 Appareil: {}", appareil_info.nom_appareil);
        info!("🔍 Device ID: {}", appareil_info.identifiant_unique);
        
        info!("🔍 Vérification de la signature...");
        let signature_valid = self.crypto.verify_license_signature(
            &licence_file.licence_key,
            &licence_file.signature,
            &licence_file.public_key,
            &licence_file.challenge,
        )?;

        info!("🔍 Signature valide: {}", signature_valid);

        if !signature_valid {
            error!("❌ Signature invalide pour la licence: {}", licence_file.licence_key);
            return Ok(ActivationResponse {
                success: false,
                activation_id: None,
                message: "Signature invalide - Fichier corrompu".to_string(),
                licence_details: None,
            });
        }

        info!("🔍 Vérification du challenge...");
        let challenge_used = self.is_challenge_used(&licence_file.challenge).await?;
        info!("🔍 Challenge déjà utilisé: {}", challenge_used);
        
        if challenge_used {
            error!("❌ Challenge déjà utilisé: {}", licence_file.challenge);
            return Ok(ActivationResponse {
                success: false,
                activation_id: None,
                message: "Cette licence a déjà été activée".to_string(),
                licence_details: None,
            });
        }

        info!("🔍 Recherche de la licence existante...");
        let existing = self.get_activation_key_by_text(&licence_file.licence_key).await?;
        
        if let Some(existing_key) = existing {
            info!("🔍 Licence existante trouvée: id={}", existing_key.id);
            
            // ✅ HW LOCK
            if existing_key.hw_lock == 1 {
                let stored_fingerprint = existing_key.fingerprint.clone().unwrap_or_default();
                let device_fingerprint = &appareil_info.identifiant_unique;
                
                if !stored_fingerprint.is_empty() && stored_fingerprint != *device_fingerprint {
                    warn!("⛔ HW Lock échec: fingerprint mismatch");
                    return Ok(ActivationResponse {
                        success: false,
                        activation_id: None,
                        message: "HW Lock - Appareil non autorisé".to_string(),
                        licence_details: None,
                    });
                }
                info!("✅ HW Lock vérifié avec succès");
            }

            // ✅ 2FA (TOTP)
            if existing_key.two_fa == 1 {
                if let Some(secret) = &existing_key.secret_2fa {
                    if let Some(code) = &appareil_info.code_totp {
                        match verify_totp(secret, code) {
                            Ok(true) => info!("✅ Code TOTP valide"),
                            Ok(false) => {
                                warn!("⛔ Code TOTP invalide");
                                return Ok(ActivationResponse {
                                    success: false,
                                    activation_id: None,
                                    message: "Code 2FA invalide".to_string(),
                                    licence_details: None,
                                });
                            }
                            Err(e) => {
                                error!("❌ Erreur vérification TOTP: {}", e);
                                return Ok(ActivationResponse {
                                    success: false,
                                    activation_id: None,
                                    message: "Erreur de vérification 2FA".to_string(),
                                    licence_details: None,
                                });
                            }
                        }
                    } else {
                        warn!("⛔ Code TOTP manquant");
                        return Ok(ActivationResponse {
                            success: false,
                            activation_id: None,
                            message: "Code 2FA requis".to_string(),
                            licence_details: None,
                        });
                    }
                } else {
                    error!("❌ 2FA activée mais pas de secret configuré");
                }
            }

            let now = Utc::now().to_rfc3339();
            let device_id = appareil_info.identifiant_unique.clone();
            let key_id = existing_key.id;

            sqlx::query(
                r#"
                UPDATE activation_keys 
                SET uses = uses + 1,
                    last_used = ?,
                    fingerprint = ?
                WHERE id = ?
                "#
            )
            .bind(&now)
            .bind(&device_id)
            .bind(key_id)
            .execute(&self.pool)
            .await?;
            
            self.mark_challenge_used(
                &licence_file.challenge,
                &licence_file.licence_key,
                &appareil_info.identifiant_unique,
            ).await?;

            let now_dt = Utc::now();
            let expiry = chrono::DateTime::parse_from_rfc3339(&existing_key.expires_at)
                .map(|dt| dt.with_timezone(&Utc))
                .unwrap_or(now_dt);

            let plan = existing_key.plan.clone();
            let uses = existing_key.uses;

            info!("✅ Activation réussie pour: {}", licence_file.licence_key);

            return Ok(ActivationResponse {
                success: true,
                activation_id: Some(format!("act_{}", existing_key.id)),
                message: "Licence activée avec succès".to_string(),
                licence_details: Some(LicenseDetails {
                    plan: plan.clone(),
                    expires_at: expiry,
                    days_remaining: (expiry - now_dt).num_days(),
                    max_installations: 0,
                    used_installations: (uses + 1) as u32,
                    is_trial: false,
                }),
            });
        }

        // Nouvelle licence
        info!("🆕 Nouvelle licence - première activation");
        let now = Utc::now().to_rfc3339();
        let key_hash = ActivationKey::generate_key_hash(&licence_file.licence_key);
        
        let licence_key = licence_file.licence_key.clone();
        let school_id = licence_file.school_id.clone();
        let plan = licence_file.plan.clone();
        let expires_at_str = licence_file.expires_at.to_rfc3339();
        let device_id = appareil_info.identifiant_unique.clone();
        let note = format!("Importée depuis fichier .licpkg - Appareil: {}", appareil_info.nom_appareil);
        
        let id_etablissement = if let Some(ref etab) = licence_file.etablissement {
            etab.id_etablissement.clone()
        } else {
            licence_file.id_etablissement.clone()
                .unwrap_or_else(|| Uuid::new_v4().to_string())
        };

        let hw_lock = 0;
        let two_fa = 0;
        let ip_restrict = 0;
        let sec_score = self.calculate_sec_score(false, false, false);

        let activation_key_plain = ActivationKey {
            id: 0,
            key_text: licence_key.clone(),
            school_name: school_id.clone(),
            plan: plan.clone(),
            status: "active".to_string(),
            created_at: now.clone(),
            expires_at: expires_at_str.clone(),
            uses: 1,
            hw_lock,
            two_fa,
            secret_2fa: None,
            ip_restrict,
            sec_score,
            fingerprint: Some(device_id.clone()),
            activation_method: "file".to_string(),
            revocations: 0,
            key_hash: key_hash.clone(),
            note: Some(note),
            created_by: Some("system".to_string()),
            id_etablissement: Some(id_etablissement.clone()),
            synced: 1,
            sync_date: Some(now.clone()),
            auto_revoke: 0,
        };

        let key = self.key_manager.get_current_key();
        let encrypted_key = activation_key_plain.encrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur chiffrement clé: {}", e)))?;

        let row = sqlx::query(
            r#"
            INSERT INTO activation_keys (
                key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            ) VALUES (?, ?, ?, 'active', ?, ?, 1, ?, ?, ?, ?, ?, 'file', 0, ?, ?, 'system', ?, 1, ?, ?)
            RETURNING id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            "#
        )
        .bind(&encrypted_key.key_text)
        .bind(&encrypted_key.school_name)
        .bind(&encrypted_key.plan)
        .bind(&encrypted_key.created_at)
        .bind(&encrypted_key.expires_at)
        .bind(encrypted_key.hw_lock)
        .bind(encrypted_key.two_fa)
        .bind(encrypted_key.ip_restrict)
        .bind(encrypted_key.sec_score)
        .bind(&encrypted_key.fingerprint)
        .bind(&encrypted_key.key_hash)
        .bind(&encrypted_key.note)
        .bind(&encrypted_key.id_etablissement)
        .bind(encrypted_key.synced)
        .bind(&encrypted_key.sync_date)
        .bind(encrypted_key.auto_revoke)
        .fetch_one(&self.pool)
        .await?;

        self.mark_challenge_used(
            &licence_file.challenge,
            &licence_file.licence_key,
            &appareil_info.identifiant_unique,
        ).await?;

        let expiry = licence_file.expires_at;

        let id: i64 = row.get("id");
        let result_plan: String = row.get("plan");
        let result_uses: i64 = row.get("uses");

        info!("✅ Activation réussie pour la nouvelle licence: {}", licence_file.licence_key);

        Ok(ActivationResponse {
            success: true,
            activation_id: Some(format!("act_{}", id)),
            message: "Licence activée avec succès".to_string(),
            licence_details: Some(LicenseDetails {
                plan: result_plan.clone(),
                expires_at: expiry,
                days_remaining: (expiry - Utc::now()).num_days(),
                max_installations: 0,
                used_installations: result_uses as u32,
                is_trial: false,
            }),
        })
    }

    // ================================================================
    // CHALLENGE
    // ================================================================

    async fn is_challenge_used(&self, challenge: &str) -> Result<bool, AppError> {
        let result: Option<i64> = sqlx::query_scalar(
            "SELECT 1 FROM used_challenges WHERE challenge = ?"
        )
        .bind(challenge)
        .fetch_optional(&self.pool)
        .await?;
        
        Ok(result.is_some())
    }

    async fn mark_challenge_used(
        &self,
        challenge: &str,
        licence_key: &str,
        device_id: &str,
    ) -> Result<(), AppError> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            INSERT INTO used_challenges (challenge, licence_key, device_id, used_at)
            VALUES (?, ?, ?, ?)
            "#
        )
        .bind(challenge)
        .bind(licence_key)
        .bind(device_id)
        .bind(&now)
        .execute(&self.pool)
        .await?;
        
        info!("🔒 Challenge marked as used: {}", challenge);
        Ok(())
    }

    // ================================================================
    // FONCTIONS AUXILIAIRES
    // ================================================================

    async fn get_activation_key_by_text(&self, key_text: &str) -> Result<Option<ActivationKey>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT 
                id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            FROM activation_keys
            WHERE key_text = ?
            "#
        )
        .bind(key_text)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = row {
            let encrypted = ActivationKeyEncrypted {
                id: row.get::<i64, _>("id"),
                key_text: row.get::<Vec<u8>, _>("key_text"),
                school_name: row.get::<Vec<u8>, _>("school_name"),
                plan: row.get::<Vec<u8>, _>("plan"),
                // ✅ status est maintenant en clair (String)
                status: row.get::<String, _>("status"),
                created_at: row.get::<Vec<u8>, _>("created_at"),
                expires_at: row.get::<Vec<u8>, _>("expires_at"),
                uses: row.get::<i64, _>("uses"),
                hw_lock: row.get::<i64, _>("hw_lock"),
                two_fa: row.get::<i64, _>("two_fa"),
                secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
                ip_restrict: row.get::<i64, _>("ip_restrict"),
                sec_score: row.get::<i64, _>("sec_score"),
                fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
                activation_method: row.get::<Vec<u8>, _>("activation_method"),
                revocations: row.get::<i64, _>("revocations"),
                key_hash: row.get::<Vec<u8>, _>("key_hash"),
                note: row.get::<Option<Vec<u8>>, _>("note"),
                created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
                // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
                id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
                synced: row.get::<i64, _>("synced"),
                sync_date: row.get::<Option<String>, _>("sync_date"),
                auto_revoke: row.get::<i64, _>("auto_revoke"),
            };

            let key = self.key_manager.get_current_key();
            let activation_key = encrypted.decrypt(&key.key)
                .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;
            Ok(Some(activation_key))
        } else {
            Ok(None)
        }
    }

    // ================================================================
    // STATISTIQUES
    // ================================================================

    pub async fn get_licence_stats(&self) -> Result<LicenceStats, AppError> {
        let rows = sqlx::query(
            r#"
            SELECT 
                id, status, uses, hw_lock, two_fa, ip_restrict,
                sec_score, revocations, synced, auto_revoke
            FROM activation_keys
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        let key = self.key_manager.get_current_key();
        let mut total = 0;
        let mut active = 0;
        let mut expired = 0;
        let mut suspended = 0;
        let mut revoked = 0;
        let mut total_sec_score = 0.0;

        for row in rows {
            let encrypted = ActivationKeyEncrypted {
                id: row.get::<i64, _>("id"),
                key_text: Vec::new(),
                school_name: Vec::new(),
                plan: Vec::new(),
                // ✅ status est maintenant en clair (String)
                status: row.get::<String, _>("status"),
                created_at: Vec::new(),
                expires_at: Vec::new(),
                uses: row.get::<i64, _>("uses"),
                hw_lock: row.get::<i64, _>("hw_lock"),
                two_fa: row.get::<i64, _>("two_fa"),
                secret_2fa: None,
                ip_restrict: row.get::<i64, _>("ip_restrict"),
                sec_score: row.get::<i64, _>("sec_score"),
                fingerprint: None,
                activation_method: Vec::new(),
                revocations: row.get::<i64, _>("revocations"),
                key_hash: Vec::new(),
                note: None,
                created_by: None,
                id_etablissement: None,
                synced: row.get::<i64, _>("synced"),
                sync_date: None,
                auto_revoke: row.get::<i64, _>("auto_revoke"),
            };

            let decrypted = encrypted.decrypt(&key.key)
                .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;
            
            total += 1;
            total_sec_score += decrypted.sec_score as f64;
            
            match decrypted.status.as_str() {
                "active" => active += 1,
                "expired" => expired += 1,
                "suspended" => suspended += 1,
                "revoked" => revoked += 1,
                _ => {}
            }
        }

        Ok(LicenceStats {
            total,
            active,
            expired,
            suspended,
            revoked,
            avg_sec_score: if total > 0 { total_sec_score / total as f64 } else { 0.0 },
        })
    }

    // ================================================================
    // CRUD - AVEC CHIFFREMENT
    // ================================================================

    pub async fn get_all_licences(&self) -> Result<Vec<ActivationKey>, AppError> {
        let rows = sqlx::query(
            r#"
            SELECT 
                id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            FROM activation_keys
            ORDER BY created_at DESC
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        let key = self.key_manager.get_current_key();
        let mut keys = Vec::new();

        for row in rows {
            let encrypted = ActivationKeyEncrypted {
                id: row.get::<i64, _>("id"),
                key_text: row.get::<Vec<u8>, _>("key_text"),
                school_name: row.get::<Vec<u8>, _>("school_name"),
                plan: row.get::<Vec<u8>, _>("plan"),
                // ✅ status est maintenant en clair (String)
                status: row.get::<String, _>("status"),
                created_at: row.get::<Vec<u8>, _>("created_at"),
                expires_at: row.get::<Vec<u8>, _>("expires_at"),
                uses: row.get::<i64, _>("uses"),
                hw_lock: row.get::<i64, _>("hw_lock"),
                two_fa: row.get::<i64, _>("two_fa"),
                secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
                ip_restrict: row.get::<i64, _>("ip_restrict"),
                sec_score: row.get::<i64, _>("sec_score"),
                fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
                activation_method: row.get::<Vec<u8>, _>("activation_method"),
                revocations: row.get::<i64, _>("revocations"),
                key_hash: row.get::<Vec<u8>, _>("key_hash"),
                note: row.get::<Option<Vec<u8>>, _>("note"),
                created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
                // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
                id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
                synced: row.get::<i64, _>("synced"),
                sync_date: row.get::<Option<String>, _>("sync_date"),
                auto_revoke: row.get::<i64, _>("auto_revoke"),
            };

            let activation_key = encrypted.decrypt(&key.key)
                .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;
            keys.push(activation_key);
        }

        Ok(keys)
    }

    pub async fn get_licence_by_id(&self, licence_id: i64) -> Result<Option<ActivationKey>, AppError> {
        let row = sqlx::query(
            r#"
            SELECT 
                id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            FROM activation_keys
            WHERE id = ?
            "#
        )
        .bind(licence_id)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = row {
            let encrypted = ActivationKeyEncrypted {
                id: row.get::<i64, _>("id"),
                key_text: row.get::<Vec<u8>, _>("key_text"),
                school_name: row.get::<Vec<u8>, _>("school_name"),
                plan: row.get::<Vec<u8>, _>("plan"),
                // ✅ status est maintenant en clair (String)
                status: row.get::<String, _>("status"),
                created_at: row.get::<Vec<u8>, _>("created_at"),
                expires_at: row.get::<Vec<u8>, _>("expires_at"),
                uses: row.get::<i64, _>("uses"),
                hw_lock: row.get::<i64, _>("hw_lock"),
                two_fa: row.get::<i64, _>("two_fa"),
                secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
                ip_restrict: row.get::<i64, _>("ip_restrict"),
                sec_score: row.get::<i64, _>("sec_score"),
                fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
                activation_method: row.get::<Vec<u8>, _>("activation_method"),
                revocations: row.get::<i64, _>("revocations"),
                key_hash: row.get::<Vec<u8>, _>("key_hash"),
                note: row.get::<Option<Vec<u8>>, _>("note"),
                created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
                // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
                id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
                synced: row.get::<i64, _>("synced"),
                sync_date: row.get::<Option<String>, _>("sync_date"),
                auto_revoke: row.get::<i64, _>("auto_revoke"),
            };

            let key = self.key_manager.get_current_key();
            let activation_key = encrypted.decrypt(&key.key)
                .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;
            Ok(Some(activation_key))
        } else {
            Ok(None)
        }
    }

    // ================================================================
    // CREATE - AVEC CHIFFREMENT
    // ================================================================

    pub async fn create_licence(&self, data: CreateLicenceRequest) -> Result<ActivationKey, AppError> {
        let key_text = self.generate_key();
        let key_hash = ActivationKey::generate_key_hash(&key_text);
        let now = Utc::now();
        let now_str = now.to_rfc3339();
        
        let offre_row = sqlx::query(
            r#"
            SELECT duree, prix, grace_period_jours
            FROM offres
            WHERE nom = ? OR code = ?
            LIMIT 1
            "#
        )
        .bind(&data.plan)
        .bind(&data.plan)
        .fetch_optional(&self.pool)
        .await?;

        let (duree, days, prix, _grace_period) = if let Some(row) = offre_row {
            let duree: String = row.get("duree");
            let prix: i32 = row.get("prix");
            let grace_period: i32 = row.get::<Option<i32>, _>("grace_period_jours").unwrap_or(7);
            
            // ⚠️ `offres.duree` (catalogue LOCAL, propre à Stardust) est en
            // codes français (MENSUEL/TRIMESTRIEL/...) — pas les codes anglais
            // du contrat partagé avec Djedje (models::plan_codes). Ne pas les
            // confondre : utiliser ici des codes anglais faisait toujours
            // retomber sur le défaut `_ => 30` quelle que soit l'offre réelle.
            let days = match duree.as_str() {
                "MENSUEL" => 30,
                "TRIMESTRIEL" => 90,
                "SEMESTRIEL" => 180,
                "ANNUEL" => 365,
                "A_VIE" => 36500,
                _ => 30,
            };

            info!("📋 Offre trouvée pour {}: {} ({} jours)", data.plan, duree, days);

            (duree, days, prix, grace_period)
        } else {
            warn!("⚠️ Aucune offre trouvée pour '{}', utilisation des valeurs par défaut", data.plan);
            ("MENSUEL".to_string(), 30, 10000, 7)
        };

        let expires_at = now + Duration::days(days);
        let expires_at_str = expires_at.to_rfc3339();

        info!("📅 Date d'expiration calculée: {} ({} jours)", expires_at_str, days);

        let sec_score = self.calculate_sec_score(data.hw_lock, data.two_fa, data.ip_restrict);
        let id_etablissement = data.id_etablissement
            .clone()
            .unwrap_or_else(|| Uuid::new_v4().to_string());

        let hw_lock = data.hw_lock as i64;
        let two_fa = data.two_fa as i64;
        let secret_2fa = if data.two_fa {
            Some(generate_totp_secret())
        } else {
            None
        };
        let ip_restrict = data.ip_restrict as i64;
        let fingerprint = format!("fp_{:x}", rand::random::<u32>());

        let activation_key_plain = ActivationKey {
            id: 0,
            key_text: key_text.clone(),
            school_name: data.school_name.clone(),
            plan: data.plan.clone(),
            status: "active".to_string(),
            created_at: now_str.clone(),
            expires_at: expires_at_str.clone(),
            uses: 0,
            hw_lock,
            two_fa,
            secret_2fa: secret_2fa.clone(),
            ip_restrict,
            sec_score,
            fingerprint: Some(fingerprint.clone()),
            activation_method: data.activation_method.clone(),
            revocations: 0,
            key_hash: key_hash.clone(),
            note: data.note.clone(),
            created_by: Some("admin".to_string()),
            id_etablissement: Some(id_etablissement.clone()),
            synced: 0,
            sync_date: None,
            auto_revoke: 0,
        };

        let key = self.key_manager.get_current_key();
        let encrypted_key = activation_key_plain.encrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur chiffrement: {}", e)))?;

        let row = sqlx::query(
            r#"
            INSERT INTO activation_keys (
                key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            ) VALUES (?, ?, ?, 'active', ?, ?, 0, ?, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?, ?, ?, ?, ?)
            RETURNING id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            "#
        )
        .bind(&encrypted_key.key_text)
        .bind(&encrypted_key.school_name)
        .bind(&encrypted_key.plan)
        .bind(&encrypted_key.created_at)
        .bind(&encrypted_key.expires_at)
        .bind(encrypted_key.hw_lock)
        .bind(encrypted_key.two_fa)
        .bind(&encrypted_key.secret_2fa)
        .bind(encrypted_key.ip_restrict)
        .bind(encrypted_key.sec_score)
        .bind(&encrypted_key.fingerprint)
        .bind(&encrypted_key.activation_method)
        .bind(&encrypted_key.key_hash)
        .bind(&encrypted_key.note)
        .bind(&encrypted_key.created_by)
        .bind(&encrypted_key.id_etablissement)
        .bind(encrypted_key.synced)
        .bind(&encrypted_key.sync_date)
        .bind(encrypted_key.auto_revoke)
        .fetch_one(&self.pool)
        .await?;

        let encrypted_result = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            // ✅ status est maintenant en clair (String)
            status: row.get::<String, _>("status"),
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
        };

        let activation_key = encrypted_result.decrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement résultat: {}", e)))?;

        let key_text_result = activation_key.key_text.clone();

        info!("✅ Activation key created: {}", key_text_result);

        // Créer la licence
        let licence_uuid = Uuid::new_v4().to_string();

        // ⚠️ `licences.duree` (contrat Djedje) est encore en codes français
        // (MENSUEL/TRIMESTRIEL/...), alors que `duree` ici est déjà le code
        // canonique anglais lu depuis `offres` — ne PAS écrire `duree` tel
        // quel dans `licences`, il faut le convertir.
        let duree_licence = match duree.as_str() {
            "MONTHLY" => "MENSUEL",
            "QUARTERLY" => "TRIMESTRIEL",
            "SEMESTER" => "SEMESTRIEL",
            "YEARLY" => "ANNUEL",
            "LIFETIME" => "A_VIE",
            _ => "MENSUEL",
        };

        let _ = sqlx::query(
            r#"
            INSERT INTO licences (
                licence_id, licence_key, id_etablissement,
                type_licence, statut, date_expiration,
                activations_max, activations_utilisees, duree,
                created_at, updated_at, synced
            ) VALUES (?, ?, ?, 'EDUCATION', 'ACTIVE', ?, 5, 0, ?, ?, ?, 0)
            "#
        )
        .bind(&licence_uuid)
        .bind(&key_text_result)
        .bind(&id_etablissement)
        .bind(&expires_at_str)
        .bind(duree_licence)
        .bind(&now_str)
        .bind(&now_str)
        .execute(&self.pool)
        .await?;

        info!("✅ Licence created: {}", licence_uuid);

        // Créer l'abonnement
        let abonnement_id = Uuid::new_v4().to_string();

        let _ = sqlx::query(
            r#"
            INSERT INTO abonnements (
                abonnement_id, id_etablissement, licence_id,
                plan, duree, montant_original, montant_remise, montant_final,
                devise, date_debut, date_prochain_paiement, date_fin,
                statut, renouvellement_auto, metadata, created_at, updated_at
            ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, 'XOF', ?, ?, ?, 'ACTIF', 1, ?, ?, ?)
            "#
        )
        .bind(&abonnement_id)
        .bind(&id_etablissement)
        .bind(&licence_uuid)
        .bind(&data.plan)
        .bind(&duree)
        .bind(prix)
        .bind(0)
        .bind(prix)
        .bind(&now_str)
        .bind(&now_str)
        .bind(&expires_at_str)
        .bind(json!({
            "created_from": "licence_creation",
            "licence_key": key_text_result,
            "school_name": data.school_name,
            "offre": data.plan,
            "duree": duree,
            "days": days,
            "prix": prix,
            "ip_range": data.ip_range,
        }).to_string())
        .bind(&now_str)
        .bind(&now_str)
        .execute(&self.pool)
        .await?;

        info!("✅ Abonnement créé: {} (expire le {})", abonnement_id, expires_at_str);

        Ok(activation_key)
    }

    // ================================================================
    // UPDATE - AVEC CHIFFREMENT
    // ================================================================

    pub async fn update_licence(&self, licence_id: i64, data: UpdateLicenceRequest) -> Result<ActivationKey, AppError> {
        let current = self.get_licence_by_id(licence_id).await?
            .ok_or_else(|| AppError::NotFound("Licence not found".to_string()))?;

        let school_name = data.school_name.unwrap_or(current.school_name);
        let plan = data.plan.unwrap_or(current.plan);
        let expires_at = data.expires_at.unwrap_or(current.expires_at);
        let hw_lock = data.hw_lock.unwrap_or(current.hw_lock == 1);
        let two_fa = data.two_fa.unwrap_or(current.two_fa == 1);
        let ip_restrict = data.ip_restrict.unwrap_or(current.ip_restrict == 1);
        let note = data.note.or(current.note);
        let id_etablissement = data.id_etablissement.or(current.id_etablissement);
        
        let sec_score = self.calculate_sec_score(hw_lock, two_fa, ip_restrict);
        
        let secret_2fa = if two_fa != (current.two_fa == 1) {
            if two_fa {
                Some(generate_totp_secret())
            } else {
                None
            }
        } else {
            current.secret_2fa.clone()
        };
        
        let hw_lock_i64 = hw_lock as i64;
        let two_fa_i64 = two_fa as i64;
        let ip_restrict_i64 = ip_restrict as i64;

        let updated_key = ActivationKey {
            id: licence_id,
            key_text: current.key_text.clone(),
            school_name: school_name.clone(),
            plan: plan.clone(),
            status: current.status.clone(),
            created_at: current.created_at.clone(),
            expires_at: expires_at.clone(),
            uses: current.uses,
            hw_lock: hw_lock_i64,
            two_fa: two_fa_i64,
            secret_2fa: secret_2fa.clone(),
            ip_restrict: ip_restrict_i64,
            sec_score,
            fingerprint: current.fingerprint.clone(),
            activation_method: current.activation_method.clone(),
            revocations: current.revocations,
            key_hash: current.key_hash.clone(),
            note: note.clone(),
            created_by: current.created_by.clone(),
            id_etablissement: id_etablissement.clone(),
            synced: current.synced,
            sync_date: current.sync_date.clone(),
            auto_revoke: current.auto_revoke,
        };

        let key = self.key_manager.get_current_key();
        let encrypted_key = updated_key.encrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur chiffrement: {}", e)))?;

        let row = sqlx::query(
            r#"
            UPDATE activation_keys SET
                school_name = ?,
                plan = ?,
                expires_at = ?,
                hw_lock = ?,
                two_fa = ?,
                secret_2fa = ?,
                ip_restrict = ?,
                sec_score = ?,
                note = ?,
                id_etablissement = ?,
                synced = ?,
                sync_date = ?
            WHERE id = ?
            RETURNING id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            "#
        )
        .bind(&encrypted_key.school_name)
        .bind(&encrypted_key.plan)
        .bind(&encrypted_key.expires_at)
        .bind(encrypted_key.hw_lock)
        .bind(encrypted_key.two_fa)
        .bind(&encrypted_key.secret_2fa)
        .bind(encrypted_key.ip_restrict)
        .bind(encrypted_key.sec_score)
        .bind(&encrypted_key.note)
        .bind(&encrypted_key.id_etablissement)
        .bind(encrypted_key.synced)
        .bind(&encrypted_key.sync_date)
        .bind(licence_id)
        .fetch_one(&self.pool)
        .await?;

        let encrypted_result = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            // ✅ status est maintenant en clair (String)
            status: row.get::<String, _>("status"),
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
        };

        let result = encrypted_result.decrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;
        
        info!("📝 Licence updated: {}", result.key_text);
        Ok(result)
    }

    // ================================================================
    // REVOKE, SUSPEND, REACTIVATE
    // ================================================================

    pub async fn revoke_licence(&self, licence_id: i64) -> Result<ActivationKey, AppError> {
        let row = sqlx::query(
            r#"
            UPDATE activation_keys
            SET status = 'revoked', revocations = revocations + 1,
                synced = 1, sync_date = ?
            WHERE id = ?
            RETURNING id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            "#
        )
        .bind(Utc::now().to_rfc3339())
        .bind(licence_id)
        .fetch_one(&self.pool)
        .await?;

        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            // ✅ status est maintenant en clair (String)
            status: row.get::<String, _>("status"),
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
        };

        let key = self.key_manager.get_current_key();
        let result = encrypted.decrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;
        
        info!("⛔ Licence revoked: {}", result.key_text);
        Ok(result)
    }

    pub async fn suspend_licence(&self, licence_id: i64) -> Result<ActivationKey, AppError> {
        let row = sqlx::query(
            r#"
            UPDATE activation_keys
            SET status = 'suspended',
                synced = 1, sync_date = ?
            WHERE id = ?
            RETURNING id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            "#
        )
        .bind(Utc::now().to_rfc3339())
        .bind(licence_id)
        .fetch_one(&self.pool)
        .await?;

        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            // ✅ status est maintenant en clair (String)
            status: row.get::<String, _>("status"),
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
        };

        let key = self.key_manager.get_current_key();
        let result = encrypted.decrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;
        
        info!("⏸️ Licence suspended: {}", result.key_text);
        Ok(result)
    }

    pub async fn reactivate_licence(&self, licence_id: i64) -> Result<ActivationKey, AppError> {
        let row = sqlx::query(
            r#"
            UPDATE activation_keys
            SET status = 'active',
                synced = 1, sync_date = ?
            WHERE id = ?
            RETURNING id, key_text, school_name, plan, status,
                created_at, expires_at, uses,
                hw_lock, two_fa, secret_2fa, ip_restrict, sec_score,
                fingerprint, activation_method, revocations,
                key_hash, note, created_by, id_etablissement,
                synced, sync_date, auto_revoke
            "#
        )
        .bind(Utc::now().to_rfc3339())
        .bind(licence_id)
        .fetch_one(&self.pool)
        .await?;

        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            // ✅ status est maintenant en clair (String)
            status: row.get::<String, _>("status"),
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            // ✅ id_etablissement est une clé étrangère, elle est en clair (Option<String>)
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
        };

        let key = self.key_manager.get_current_key();
        let result = encrypted.decrypt(&key.key)
            .map_err(|e| AppError::Crypto(format!("Erreur déchiffrement: {}", e)))?;
        
        info!("🔄 Licence reactivated: {}", result.key_text);
        Ok(result)
    }

    // ================================================================
    // UTILITAIRES
    // ================================================================

    fn generate_key(&self) -> String {
        let mut rng = rand::thread_rng();
        let segments: Vec<String> = (0..3)
            .map(|_| format!("{:04X}", rng.gen::<u16>()))
            .collect();
        format!("SCO-2025-{}-{}-{}", 
            segments[0], segments[1], segments[2]
        )
    }

    fn calculate_sec_score(&self, hw_lock: bool, two_fa: bool, ip_restrict: bool) -> i64 {
        let base = 20;
        let score = base 
            + (if hw_lock { 30 } else { 0 })
            + (if two_fa { 30 } else { 0 })
            + (if ip_restrict { 20 } else { 0 });
        score.min(100) as i64
    }
}

// ================================================================
// ✅ FONCTION UTILITAIRE: Générer un secret TOTP
// ================================================================

fn generate_totp_secret() -> String {
    use base32::Alphabet;
    let mut rng = rand::thread_rng();
    let mut bytes = [0u8; 20];
    rng.fill(&mut bytes);
    base32::encode(Alphabet::Rfc4648 { padding: false }, &bytes)
}