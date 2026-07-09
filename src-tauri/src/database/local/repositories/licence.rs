// src/database/local/repositories/licence.rs - VERSION CORRIGÉE
// ✅ hw_lock, two_fa, ip_restrict, sec_score, revocations, synced sont des i64
//    EN CLAIR (vrais INTEGER en base), pas des Vec<u8> chiffrés.
// ✅ status est maintenant en clair (String) pour correspondre à la colonne TEXT
// ✅ id_etablissement est en clair (Option<String>) car c'est une clé étrangère

use sqlx::{SqlitePool, Row};
use crate::models::licence::{ActivationKey, ActivationKeyEncrypted, LicenceAllowedIp};
use crate::crypto::CryptoKeyManager;
use anyhow::Result;
use log::{info, warn};

// ================================================================
// GET - Récupération des licences (AVEC DÉCHIFFREMENT)
// ================================================================

/// ✅ Récupère toutes les licences non synchronisées (AVEC DÉCHIFFREMENT)
pub async fn get_unsynced(
    pool: &SqlitePool,
    key_manager: &CryptoKeyManager,
) -> Result<Vec<ActivationKey>> {
    let rows = sqlx::query(
        r#"
        SELECT 
            id, key_text, school_name, plan, status,
            created_at, expires_at, uses,
            hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
            fingerprint, activation_method, revocations,
            key_hash, note, created_by, id_etablissement,
            synced, sync_date
        FROM activation_keys 
        WHERE synced = 0
        "#
    )
    .fetch_all(pool)
    .await?;

    let key = key_manager.get_current_key();
    let mut keys = Vec::new();

    for row in rows {
        // ✅ status est maintenant en clair (String)
        // ✅ id_etablissement est en clair (Option<String>) - clé étrangère
        // ✅ Tous les autres champs sensibles restent en Vec<u8>
        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            status: row.get::<String, _>("status"),                    // ✅ EN CLAIR
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            // ✅ id_etablissement est une clé étrangère, elle est en clair (String)
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
        };

        match encrypted.decrypt(&key.key) {
            Ok(activation_key) => {
                keys.push(activation_key);
            }
            Err(e) => {
                warn!("⚠️ Erreur déchiffrement licence id={}: {}", encrypted.id, e);
            }
        }
    }

    info!("📤 {} licences non synchronisées récupérées", keys.len());
    Ok(keys)
}

/// ✅ Récupère une licence par sa clé (AVEC DÉCHIFFREMENT)
pub async fn get_by_key(
    pool: &SqlitePool,
    key_text: &str,
    key_manager: &CryptoKeyManager,
) -> Result<Option<ActivationKey>> {
    let row = sqlx::query(
        r#"
        SELECT 
            id, key_text, school_name, plan, status,
            created_at, expires_at, uses,
            hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
            fingerprint, activation_method, revocations,
            key_hash, note, created_by, id_etablissement,
            synced, sync_date
        FROM activation_keys 
        WHERE key_text = ?
        "#
    )
    .bind(key_text)
    .fetch_optional(pool)
    .await?;

    if let Some(row) = row {
        let key = key_manager.get_current_key();
        // ✅ status est maintenant en clair (String)
        // ✅ id_etablissement est en clair (Option<String>) - clé étrangère
        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            status: row.get::<String, _>("status"),                    // ✅ EN CLAIR
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
        };

        let activation_key = encrypted.decrypt(&key.key)?;
        Ok(Some(activation_key))
    } else {
        Ok(None)
    }
}

/// ✅ Récupère une licence par son ID (AVEC DÉCHIFFREMENT)
pub async fn get_by_id(
    pool: &SqlitePool,
    id: i64,
    key_manager: &CryptoKeyManager,
) -> Result<Option<ActivationKey>> {
    let row = sqlx::query(
        r#"
        SELECT 
            id, key_text, school_name, plan, status,
            created_at, expires_at, uses,
            hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
            fingerprint, activation_method, revocations,
            key_hash, note, created_by, id_etablissement,
            synced, sync_date
        FROM activation_keys 
        WHERE id = ?
        "#
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    if let Some(row) = row {
        let key = key_manager.get_current_key();
        // ✅ status est maintenant en clair (String)
        // ✅ id_etablissement est en clair (Option<String>) - clé étrangère
        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            status: row.get::<String, _>("status"),                    // ✅ EN CLAIR
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
        };

        let activation_key = encrypted.decrypt(&key.key)?;
        Ok(Some(activation_key))
    } else {
        Ok(None)
    }
}

/// ✅ Récupère toutes les licences (AVEC DÉCHIFFREMENT)
pub async fn get_all(
    pool: &SqlitePool,
    only_active: bool,
    key_manager: &CryptoKeyManager,
) -> Result<Vec<ActivationKey>> {
    let query = if only_active {
        r#"
        SELECT 
            id, key_text, school_name, plan, status,
            created_at, expires_at, uses,
            hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
            fingerprint, activation_method, revocations,
            key_hash, note, created_by, id_etablissement,
            synced, sync_date
        FROM activation_keys 
        WHERE status = 'active'
        ORDER BY created_at DESC
        "#
    } else {
        r#"
        SELECT 
            id, key_text, school_name, plan, status,
            created_at, expires_at, uses,
            hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
            fingerprint, activation_method, revocations,
            key_hash, note, created_by, id_etablissement,
            synced, sync_date
        FROM activation_keys 
        ORDER BY created_at DESC
        "#
    };

    let rows = sqlx::query(query)
        .fetch_all(pool)
        .await?;

    let key = key_manager.get_current_key();
    let mut keys = Vec::new();

    for row in rows {
        // ✅ status est maintenant en clair (String)
        // ✅ id_etablissement est en clair (Option<String>) - clé étrangère
        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            status: row.get::<String, _>("status"),                    // ✅ EN CLAIR
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
        };

        let activation_key = encrypted.decrypt(&key.key)?;
        keys.push(activation_key);
    }

    info!("📋 {} licences récupérées", keys.len());
    Ok(keys)
}

/// ✅ Récupère les licences expirées (AVEC DÉCHIFFREMENT)
pub async fn get_expired(
    pool: &SqlitePool,
    key_manager: &CryptoKeyManager,
) -> Result<Vec<ActivationKey>> {
    let now = chrono::Utc::now().to_rfc3339();
    
    let rows = sqlx::query(
        r#"
        SELECT 
            id, key_text, school_name, plan, status,
            created_at, expires_at, uses,
            hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
            fingerprint, activation_method, revocations,
            key_hash, note, created_by, id_etablissement,
            synced, sync_date
        FROM activation_keys 
        WHERE status = 'active' AND expires_at < ?
        ORDER BY expires_at ASC
        "#
    )
    .bind(&now)
    .fetch_all(pool)
    .await?;

    let key = key_manager.get_current_key();
    let mut keys = Vec::new();

    for row in rows {
        // ✅ status est maintenant en clair (String)
        // ✅ id_etablissement est en clair (Option<String>) - clé étrangère
        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            status: row.get::<String, _>("status"),                    // ✅ EN CLAIR
            created_at: row.get::<Vec<u8>, _>("created_at"),
            expires_at: row.get::<Vec<u8>, _>("expires_at"),
            uses: row.get::<i64, _>("uses"),
            hw_lock: row.get::<i64, _>("hw_lock"),
            two_fa: row.get::<i64, _>("two_fa"),
            secret_2fa: row.get::<Option<Vec<u8>>, _>("secret_2fa"),
            ip_restrict: row.get::<i64, _>("ip_restrict"),
            auto_revoke: row.get::<i64, _>("auto_revoke"),
            sec_score: row.get::<i64, _>("sec_score"),
            fingerprint: row.get::<Option<Vec<u8>>, _>("fingerprint"),
            activation_method: row.get::<Vec<u8>, _>("activation_method"),
            revocations: row.get::<i64, _>("revocations"),
            key_hash: row.get::<Vec<u8>, _>("key_hash"),
            note: row.get::<Option<Vec<u8>>, _>("note"),
            created_by: row.get::<Option<Vec<u8>>, _>("created_by"),
            id_etablissement: row.get::<Option<String>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
        };

        let activation_key = encrypted.decrypt(&key.key)?;
        keys.push(activation_key);
    }

    if !keys.is_empty() {
        warn!("⏰ {} licences expirées trouvées", keys.len());
    }
    
    Ok(keys)
}

// ================================================================
// COUNT - Compteurs
// ================================================================

pub async fn count_by_status(pool: &SqlitePool, status: &str) -> Result<i64> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM activation_keys WHERE status = ?"
    )
    .bind(status)
    .fetch_one(pool)
    .await?;
    
    Ok(count)
}

pub async fn count_all(pool: &SqlitePool) -> Result<i64> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM activation_keys"
    )
    .fetch_one(pool)
    .await?;
    
    Ok(count)
}

// ================================================================
// UPDATE - Mise à jour (AVEC CHIFFREMENT)
// ================================================================

/// ✅ Met à jour une licence (AVEC CHIFFREMENT)
pub async fn update(
    pool: &SqlitePool,
    key: &ActivationKey,
    key_manager: &CryptoKeyManager,
) -> Result<()> {
    let now = chrono::Utc::now().to_rfc3339();
    
    let crypto_key = key_manager.get_current_key();
    let encrypted = key.encrypt(&crypto_key.key)?;
    
    sqlx::query(
        r#"
        UPDATE activation_keys SET
            school_name = ?,
            plan = ?,
            status = ?,
            expires_at = ?,
            hw_lock = ?,
            two_fa = ?,
            secret_2fa = ?,
            ip_restrict = ?,
            auto_revoke = ?,
            sec_score = ?,
            fingerprint = ?,
            activation_method = ?,
            revocations = ?,
            key_hash = ?,
            note = ?,
            created_by = ?,
            id_etablissement = ?,
            synced = ?,
            sync_date = ?
        WHERE id = ?
        "#
    )
    .bind(&encrypted.school_name)
    .bind(&encrypted.plan)
    .bind(&encrypted.status)         // ✅ String (EN CLAIR)
    .bind(&encrypted.expires_at)
    .bind(encrypted.hw_lock)         // ✅ i64 (NON CHIFFRÉ)
    .bind(encrypted.two_fa)          // ✅ i64 (NON CHIFFRÉ)
    .bind(&encrypted.secret_2fa)
    .bind(encrypted.ip_restrict)     // ✅ i64 (NON CHIFFRÉ)
    .bind(encrypted.auto_revoke)     // ✅ i64 (NON CHIFFRÉ)
    .bind(encrypted.sec_score)       // ✅ i64 (NON CHIFFRÉ)
    .bind(&encrypted.fingerprint)
    .bind(&encrypted.activation_method)
    .bind(encrypted.revocations)     // ✅ i64 (NON CHIFFRÉ)
    .bind(&encrypted.key_hash)
    .bind(&encrypted.note)
    .bind(&encrypted.created_by)
    .bind(&encrypted.id_etablissement) // ✅ String (EN CLAIR)
    .bind(encrypted.synced)          // ✅ i64 (NON CHIFFRÉ)
    .bind(&now)
    .bind(encrypted.id)
    .execute(pool)
    .await?;

    info!("📝 Licence mise à jour (chiffrée): id={}", key.id);
    Ok(())
}

// ================================================================
// DELETE - Suppression
// ================================================================

pub async fn delete(pool: &SqlitePool, id: i64) -> Result<bool> {
    let result = sqlx::query(
        "DELETE FROM activation_keys WHERE id = ?"
    )
    .bind(id)
    .execute(pool)
    .await?;
    
    let deleted = result.rows_affected() > 0;
    if deleted {
        info!("🗑️ Licence supprimée: id={}", id);
    }
    
    Ok(deleted)
}

// ================================================================
// SYNC - Marqueurs de synchronisation
// ================================================================

pub async fn mark_synced(pool: &SqlitePool, id: i64) -> Result<()> {
    let now = chrono::Utc::now().to_rfc3339();
    
    sqlx::query(
        r#"
        UPDATE activation_keys 
        SET synced = 1, sync_date = ? 
        WHERE id = ?
        "#
    )
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await?;

    info!("✅ Licence marquée synchronisée: id={}", id);
    Ok(())
}

// ================================================================
// IP RESTRICT - Gestion des IP autorisées
// ================================================================

pub async fn add_allowed_ip(
    pool: &SqlitePool,
    licence_id: &str,
    ip_address: &str,
    ip_range: Option<&str>,
    description: Option<&str>,
    created_by: Option<&str>,
) -> Result<(), anyhow::Error> {
    let now = chrono::Utc::now().to_rfc3339();
    
    sqlx::query(
        r#"
        INSERT INTO licence_allowed_ips (
            licence_id, ip_address, ip_range, description,
            created_at, created_by, synced
        ) VALUES (?, ?, ?, ?, ?, ?, 0)
        "#
    )
    .bind(licence_id)
    .bind(ip_address)
    .bind(ip_range)
    .bind(description)
    .bind(&now)
    .bind(created_by)
    .execute(pool)
    .await?;
    
    Ok(())
}

pub async fn get_allowed_ips(
    pool: &SqlitePool,
    licence_id: &str,
) -> Result<Vec<LicenceAllowedIp>, anyhow::Error> {
    let rows = sqlx::query(
        r#"
        SELECT 
            id, licence_id, ip_address, ip_range, description,
            created_at, created_by, synced, sync_date
        FROM licence_allowed_ips
        WHERE licence_id = ?
        ORDER BY ip_address ASC
        "#
    )
    .bind(licence_id)
    .fetch_all(pool)
    .await?;
    
    let mut ips = Vec::new();
    for row in rows {
        ips.push(LicenceAllowedIp {
            id: row.get("id"),
            licence_id: row.get("licence_id"),
            ip_address: row.get("ip_address"),
            ip_range: row.get("ip_range"),
            description: row.get("description"),
            created_at: row.get("created_at"),
            created_by: row.get("created_by"),
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
        });
    }
    
    Ok(ips)
}

pub async fn is_ip_allowed(
    pool: &SqlitePool,
    licence_id: &str,
    ip_address: &str,
) -> Result<bool, anyhow::Error> {
    let count: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*) FROM licence_allowed_ips
        WHERE licence_id = ? AND ip_address = ?
        "#
    )
    .bind(licence_id)
    .bind(ip_address)
    .fetch_one(pool)
    .await?;
    
    Ok(count > 0)
}

pub async fn remove_allowed_ip(
    pool: &SqlitePool,
    licence_id: &str,
    ip_address: &str,
) -> Result<bool, anyhow::Error> {
    let result = sqlx::query(
        r#"
        DELETE FROM licence_allowed_ips
        WHERE licence_id = ? AND ip_address = ?
        "#
    )
    .bind(licence_id)
    .bind(ip_address)
    .execute(pool)
    .await?;
    
    Ok(result.rows_affected() > 0)
}