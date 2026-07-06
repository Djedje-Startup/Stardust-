// src/database/remote/repositories/licence.rs - AVEC CHIFFREMENT (CORRIGÉ DÉFINITIVEMENT)

use sqlx::{PgPool, Row, Executor, Postgres};
use crate::models::licence::{ActivationKey, ActivationKeyEncrypted};
use crate::crypto::CryptoKeyManager;
use anyhow::Result;
use log::{info, warn};

// ================================================================
// GET - Récupération des licences (AVEC DÉCHIFFREMENT)
// ================================================================

/// ✅ Récupère toutes les licences depuis PostgreSQL (AVEC DÉCHIFFREMENT)
pub async fn get_all(
    pool: &PgPool,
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
        ORDER BY created_at DESC
        "#
    )
    .fetch_all(pool)
    .await?;

    let key = key_manager.get_current_key();
    let mut keys = Vec::new();

    for row in rows {
        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            status: row.get::<Vec<u8>, _>("status"),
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
            id_etablissement: row.get::<Option<Vec<u8>>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
        };

        match encrypted.decrypt(&key.key) {
            Ok(activation_key) => {
                keys.push(activation_key);
            }
            Err(e) => {
                let id: i64 = row.get("id");
                warn!("⚠️ Erreur déchiffrement licence id={}: {}", id, e);
            }
        }
    }

    info!("📋 {} licences récupérées depuis PostgreSQL", keys.len());
    Ok(keys)
}

/// ✅ Récupère les licences non synchronisées depuis PostgreSQL
pub async fn get_unsynced(
    pool: &PgPool,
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
        ORDER BY created_at ASC
        "#
    )
    .fetch_all(pool)
    .await?;

    let key = key_manager.get_current_key();
    let mut keys = Vec::new();

    for row in rows {
        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            status: row.get::<Vec<u8>, _>("status"),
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
            id_etablissement: row.get::<Option<Vec<u8>>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
        };

        match encrypted.decrypt(&key.key) {
            Ok(activation_key) => keys.push(activation_key),
            Err(e) => {
                let id: i64 = row.get("id");
                warn!("⚠️ Erreur déchiffrement licence id={}: {}", id, e);
            }
        }
    }

    info!("📤 {} licences non synchronisées depuis PostgreSQL", keys.len());
    Ok(keys)
}

/// ✅ Récupère une licence par son ID depuis PostgreSQL
pub async fn get_by_id(
    pool: &PgPool,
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
        WHERE id = $1
        "#
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    if let Some(row) = row {
        let key = key_manager.get_current_key();
        let encrypted = ActivationKeyEncrypted {
            id: row.get::<i64, _>("id"),
            key_text: row.get::<Vec<u8>, _>("key_text"),
            school_name: row.get::<Vec<u8>, _>("school_name"),
            plan: row.get::<Vec<u8>, _>("plan"),
            status: row.get::<Vec<u8>, _>("status"),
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
            id_etablissement: row.get::<Option<Vec<u8>>, _>("id_etablissement"),
            synced: row.get::<i64, _>("synced"),
            sync_date: row.get::<Option<String>, _>("sync_date"),
        };

        let activation_key = encrypted.decrypt(&key.key)?;
        Ok(Some(activation_key))
    } else {
        Ok(None)
    }
}

// ================================================================
// UPSERT - Insertion/Mise à jour (AVEC CHIFFREMENT)
// ================================================================

/// ✅ Insère ou met à jour une licence dans PostgreSQL (AVEC CHIFFREMENT)
pub async fn upsert<'a, E>(
    executor: E,
    key: &ActivationKey,
    key_manager: &CryptoKeyManager,
) -> Result<()>
where
    E: Executor<'a, Database = Postgres>,
{
    let crypto_key = key_manager.get_current_key();
    let encrypted = key.encrypt(&crypto_key.key)?;
    
    let created_at = chrono::DateTime::parse_from_rfc3339(&key.created_at)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now());
    
    let expires_at = chrono::DateTime::parse_from_rfc3339(&key.expires_at)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now());
    
    let sync_date = key.sync_date.as_ref()
        .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc));
    
    sqlx::query(
        r#"
        INSERT INTO activation_keys (
            id, key_text, school_name, plan, status,
            created_at, expires_at, uses,
            hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
            fingerprint, activation_method, revocations,
            key_hash, note, created_by, id_etablissement,
            synced, sync_date
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23)
        ON CONFLICT (id) DO UPDATE SET
            key_text = EXCLUDED.key_text,
            school_name = EXCLUDED.school_name,
            plan = EXCLUDED.plan,
            status = EXCLUDED.status,
            expires_at = EXCLUDED.expires_at,
            uses = EXCLUDED.uses,
            hw_lock = EXCLUDED.hw_lock,
            two_fa = EXCLUDED.two_fa,
            secret_2fa = EXCLUDED.secret_2fa,
            ip_restrict = EXCLUDED.ip_restrict,
            auto_revoke = EXCLUDED.auto_revoke,
            sec_score = EXCLUDED.sec_score,
            fingerprint = EXCLUDED.fingerprint,
            activation_method = EXCLUDED.activation_method,
            revocations = EXCLUDED.revocations,
            key_hash = EXCLUDED.key_hash,
            note = EXCLUDED.note,
            created_by = EXCLUDED.created_by,
            id_etablissement = EXCLUDED.id_etablissement,
            synced = EXCLUDED.synced,
            sync_date = EXCLUDED.sync_date
        "#
    )
    .bind(encrypted.id)
    .bind(&encrypted.key_text)
    .bind(&encrypted.school_name)
    .bind(&encrypted.plan)
    .bind(&encrypted.status)
    .bind(created_at)
    .bind(expires_at)
    .bind(encrypted.uses)          // ✅ i64 (NON CHIFFRÉ)
    .bind(encrypted.hw_lock)       // ✅ i64 (NON CHIFFRÉ)
    .bind(encrypted.two_fa)        // ✅ i64 (NON CHIFFRÉ)
    .bind(&encrypted.secret_2fa)
    .bind(encrypted.ip_restrict)   // ✅ i64 (NON CHIFFRÉ)
    .bind(encrypted.auto_revoke)   // ✅ i64 (NON CHIFFRÉ)
    .bind(encrypted.sec_score)     // ✅ i64 (NON CHIFFRÉ)
    .bind(&encrypted.fingerprint)
    .bind(&encrypted.activation_method)
    .bind(encrypted.revocations)   // ✅ i64 (NON CHIFFRÉ)
    .bind(&encrypted.key_hash)
    .bind(&encrypted.note)
    .bind(&encrypted.created_by)
    .bind(&encrypted.id_etablissement)
    .bind(encrypted.synced)        // ✅ i64 (NON CHIFFRÉ)
    .bind(sync_date)
    .execute(executor)
    .await?;

    info!("✅ Licence synchronisée vers PostgreSQL (chiffrée): id={}", key.id);
    Ok(())
}

/// ✅ Version simplifiée pour PgPool (AVEC CHIFFREMENT)
pub async fn upsert_simple(
    pool: &PgPool,
    key: &ActivationKey,
    key_manager: &CryptoKeyManager,
) -> Result<()> {
    upsert(pool, key, key_manager).await
}

// ================================================================
// DELETE - Suppression
// ================================================================

pub async fn delete(
    pool: &PgPool,
    id: i64,
) -> Result<bool> {
    let result = sqlx::query(
        "DELETE FROM activation_keys WHERE id = $1"
    )
    .bind(id)
    .execute(pool)
    .await?;
    
    let deleted = result.rows_affected() > 0;
    if deleted {
        info!("🗑️ Licence supprimée de PostgreSQL: id={}", id);
    }
    
    Ok(deleted)
}

// ================================================================
// COUNT - Compteurs
// ================================================================

pub async fn count_by_status(
    pool: &PgPool,
    status: &str,
) -> Result<i64> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM activation_keys WHERE status = $1"
    )
    .bind(status)
    .fetch_one(pool)
    .await?;
    
    Ok(count)
}

pub async fn count_all(pool: &PgPool) -> Result<i64> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM activation_keys"
    )
    .fetch_one(pool)
    .await?;
    
    Ok(count)
}

// ================================================================
// BATCH - Synchronisation en masse
// ================================================================

pub async fn upsert_batch(
    pool: &PgPool,
    keys: &[ActivationKey],
    key_manager: &CryptoKeyManager,
) -> Result<usize> {
    let mut success_count = 0;
    
    for key in keys {
        match upsert(pool, key, key_manager).await {
            Ok(_) => success_count += 1,
            Err(e) => {
                warn!("⚠️ Erreur synchronisation licence id={}: {}", key.id, e);
            }
        }
    }
    
    info!("✅ {} licences synchronisées vers PostgreSQL sur {}", success_count, keys.len());
    Ok(success_count)
}