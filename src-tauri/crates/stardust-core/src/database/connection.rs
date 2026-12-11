// src/database/connection.rs — partie PostgreSQL (la partie SQLite liée à
// Tauri est dans l'application : src-tauri/src/connexion_locale.rs).
use sqlx::postgres::{PgPool, PgPoolOptions};
use log::info;
use std::env;

// ✅ Fonction init_pg_pool pour PostgreSQL — base PROPRE à Stardust
// (activation_keys, clients, offres, admin, sécurité, paiements...).
pub async fn init_pg_pool() -> Result<PgPool, sqlx::Error> {
    let database_url = env::var("DATABASE_URL_PG")
        .unwrap_or_else(|_| "postgres://postgres:postgres@localhost:5432/stardust".to_string());

    info!("☁️ Connecting to PostgreSQL (Stardust)...");

    PgPoolOptions::new()
        .max_connections(5)
        .min_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .idle_timeout(std::time::Duration::from_secs(60))
        .max_lifetime(std::time::Duration::from_secs(300))
        .connect(&database_url)
        .await
}

/// ✅ Pool vers la base PostgreSQL PARTAGÉE avec Djedje (DATABASE_URL_DJEDJE).
/// Type distinct (wrapper) de `PgPool` uniquement pour permettre à Tauri de
/// gérer les deux pools comme deux états séparés (`State<PgPool>` reste le
/// pool Stardust ; `State<DjedjePool>` est le pool partagé).
#[derive(Clone)]
pub struct DjedjePool(pub PgPool);

pub async fn init_djedje_pool() -> Result<DjedjePool, sqlx::Error> {
    let database_url = env::var("DATABASE_URL_DJEDJE").map_err(|_| {
        sqlx::Error::Configuration("DATABASE_URL_DJEDJE non définie dans .env".into())
    })?;

    info!("☁️ Connecting to PostgreSQL (Djedje — contrat partagé)...");

    let pool = PgPoolOptions::new()
        .max_connections(5)
        .min_connections(1)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .idle_timeout(std::time::Duration::from_secs(60))
        .max_lifetime(std::time::Duration::from_secs(300))
        .connect(&database_url)
        .await?;

    Ok(DjedjePool(pool))
}