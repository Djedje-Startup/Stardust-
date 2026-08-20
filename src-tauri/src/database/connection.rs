// src/database/connection.rs - VERSION CORRIGÉE (chemin SQLite via DATABASE_URL)
use sqlx::sqlite::{SqlitePool, SqlitePoolOptions};
use sqlx::postgres::{PgPool, PgPoolOptions};
use std::path::PathBuf;
use tauri::{AppHandle, Manager};
use log::info;
use std::fs;
use std::env;

/// ✅ Détermine le chemin du fichier SQLite.
/// Priorité :
///   1. Variable d'environnement DATABASE_URL (ex: "sqlite://./Stardust.sqlite")
///      -> utile en dev pour garder la base dans src-tauri/, configurable sans recompiler.
///   2. À défaut, dossier AppData (comportement de production historique).
pub async fn ensure_db_exists(app_handle: &AppHandle) -> Result<PathBuf, Box<dyn std::error::Error + Send + Sync + 'static>> {
    if let Ok(database_url) = env::var("DATABASE_URL") {
        // ✅ On retire le préfixe de schéma ("sqlite://" ou "sqlite:") pour
        //    ne garder que le chemin du fichier.
        let raw_path = database_url
            .trim_start_matches("sqlite://")
            .trim_start_matches("sqlite:");

        let db_path = PathBuf::from(raw_path);

        // Si le chemin est relatif, il est résolu par rapport au répertoire de
        // travail courant du processus (avec `cargo tauri dev`, c'est src-tauri/).
        if let Some(parent) = db_path.parent() {
            if !parent.as_os_str().is_empty() && !parent.exists() {
                fs::create_dir_all(parent)?;
            }
        }

        info!("📁 [DATABASE_URL] Database path: {}", db_path.display());
        return Ok(db_path);
    }

    // ✅ Fallback : dossier AppData (hors du projet) — comportement de production
    let app_dir = app_handle.path()
        .app_data_dir()
        .map_err(|e| Box::new(e) as Box<dyn std::error::Error + Send + Sync + 'static>)?;

    if !app_dir.exists() {
        fs::create_dir_all(&app_dir)?;
    }

    let db_path = app_dir.join("Stardust.sqlite");

    info!("📁 [AppData - fallback] Database path: {}", db_path.display());
    Ok(db_path)
}

// ✅ Fonction init_sqlite_pool pour SQLite
pub async fn init_sqlite_pool(app_handle: &AppHandle) -> Result<SqlitePool, sqlx::Error> {
    let db_path = ensure_db_exists(app_handle)
        .await
        .map_err(|e| sqlx::Error::Configuration(e))?;
    
    let url = format!("sqlite:{}?mode=rwc", db_path.display());
    
    info!("📁 SQLite database: {}", url);
    
    SqlitePoolOptions::new()
        .max_connections(5)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(&url)
        .await
}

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