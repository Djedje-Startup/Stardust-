// src/sync/mod.rs - AVEC CHIFFREMENT

pub mod service;
pub mod engine;

pub use service::SyncService;
pub use engine::SyncEngine;

use sqlx::{SqlitePool, PgPool};
use anyhow::Result;
use std::sync::Arc;
use crate::crypto::CryptoKeyManager;  // ✅ AJOUTÉ

/// ✅ Initialise le service de synchronisation avec un intervalle par défaut de 60 minutes
pub async fn init_sync_service(
    sqlite_pool: SqlitePool,
    pg_pool: PgPool,
    key_manager: CryptoKeyManager,  // ✅ AJOUTÉ
) -> Result<Arc<SyncService>> {
    let service = SyncService::new(sqlite_pool, pg_pool, 60, key_manager);
    Ok(Arc::new(service))
}

/// ✅ Initialise le service de synchronisation avec un intervalle personnalisé
pub async fn init_sync_service_with_interval(
    sqlite_pool: SqlitePool,
    pg_pool: PgPool,
    interval_minutes: u64,
    key_manager: CryptoKeyManager,  // ✅ AJOUTÉ
) -> Result<Arc<SyncService>> {
    let service = SyncService::new(sqlite_pool, pg_pool, interval_minutes, key_manager);
    Ok(Arc::new(service))
}