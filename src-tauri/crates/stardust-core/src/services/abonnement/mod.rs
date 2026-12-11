// src/services/abonnement/mod.rs

pub mod service;
pub mod scheduler;

pub use service::AbonnementService;
pub use scheduler::start_scheduler;

use sqlx::PgPool;
use anyhow::Result;
use std::sync::Arc;
use crate::crypto::CryptoKeyManager;

pub async fn init_abonnement_service(pool: PgPool, djedje_pool: PgPool, key_manager: CryptoKeyManager) -> Result<Arc<AbonnementService>> {
    Ok(Arc::new(AbonnementService::new(pool, djedje_pool, key_manager)))
}