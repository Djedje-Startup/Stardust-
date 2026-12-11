// src/bin/stardust_server.rs
//
// Binaire serveur headless — même API HTTP et même logique métier que l'app
// desktop (src/lib.rs), mais sans dépendance à Tauri/webview. C'est ce
// binaire qui est fait pour être déployé sur un serveur/VPS/conteneur,
// indépendamment de l'app desktop Stardust utilisée par l'agence.
//
// Variables d'environnement attendues (voir .env.example) :
//   DATABASE_URL       - sqlite://chemin/vers/stardust.sqlite (cache local des paiements)
//   DATABASE_URL_PG    - postgres://... (base PROPRE à Stardust)
//   DATABASE_URL_DJEDJE- postgres://... (base PARTAGÉE avec Djedje — contrat
//                        abonnements/licences/evenements_licence uniquement)
//   MASTER_PASSWORD  - clé maîtresse de chiffrement (obligatoire en prod)
//   STARDUST_API_KEY - clé API vérifiée par /api/v1/auth/verify
//   PORT             - port d'écoute HTTP (def. 8080 ; beaucoup de plateformes
//                       managées injectent cette variable automatiquement)
//   MTN_*            - configuration MTN Mobile Money (optionnelle)

use stardust_server::{api, crypto::CryptoKeyManager, database, payment, services};

use actix_web::web;
use dotenv::dotenv;
use log::{error, info};
use sqlx::sqlite::SqlitePoolOptions;
use std::env;
use std::path::PathBuf;

/// Résout le chemin du fichier SQLite depuis `DATABASE_URL`, sans dépendre de
/// `tauri::AppHandle` (contrairement à `database::connection::ensure_db_exists`,
/// pensé pour l'app desktop). En headless, `DATABASE_URL` doit toujours être
/// fourni explicitement.
fn sqlite_path_from_env() -> PathBuf {
    let database_url = env::var("DATABASE_URL")
        .unwrap_or_else(|_| "sqlite://./stardust-server.sqlite".to_string());

    let raw_path = database_url
        .trim_start_matches("sqlite://")
        .trim_start_matches("sqlite:");

    PathBuf::from(raw_path)
}

async fn init_sqlite_pool_headless() -> Result<sqlx::SqlitePool, sqlx::Error> {
    let db_path = sqlite_path_from_env();

    if let Some(parent) = db_path.parent() {
        if !parent.as_os_str().is_empty() && !parent.exists() {
            std::fs::create_dir_all(parent).map_err(|e| sqlx::Error::Io(e))?;
        }
    }

    let url = format!("sqlite:{}?mode=rwc", db_path.display());
    info!("📁 SQLite (cache paiements): {}", url);

    SqlitePoolOptions::new()
        .max_connections(5)
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(&url)
        .await
}

#[actix_web::main]
async fn main() -> std::io::Result<()> {
    dotenv().ok();
    env_logger::init();

    info!("🚀 Starting stardust-server (headless)...");

    // 1. Clé de chiffrement
    let master_password = env::var("MASTER_PASSWORD").unwrap_or_else(|_| {
        if cfg!(debug_assertions) {
            info!("⚠️ MASTER_PASSWORD non définie, valeur par défaut (DEV ONLY)");
            "dev_master_password".to_string()
        } else {
            panic!("MASTER_PASSWORD must be set in .env");
        }
    });
    let key_manager = CryptoKeyManager::new(&master_password);
    info!("✅ CryptoKeyManager initialized");

    // 2. SQLite (cache local des paiements — requis par PaymentService)
    let sqlite_pool = init_sqlite_pool_headless()
        .await
        .expect("❌ Impossible d'initialiser SQLite");

    // Chemin résolu relativement au manifeste du crate (crates/stardust-server/) :
    // ../../migrations = src-tauri/migrations, le même dossier que lib.rs.
    if let Err(e) = sqlx::migrate!("../../migrations/sqlite").run(&sqlite_pool).await {
        error!("❌ SQLite migrations failed: {}", e);
    } else {
        info!("✅ SQLite migrations executed");
    }

    // 3. PostgreSQL — base PROPRE à Stardust
    let pg_pool = database::connection::init_pg_pool()
        .await
        .expect("❌ Impossible de se connecter à PostgreSQL (DATABASE_URL_PG)");
    info!("✅ PostgreSQL (Stardust) connected");

    if let Err(e) = sqlx::migrate!("../../migrations/postgres").run(&pg_pool).await {
        error!("❌ PostgreSQL migrations failed: {}", e);
    } else {
        info!("✅ PostgreSQL migrations executed");
    }

    // 3bis. PostgreSQL — base PARTAGÉE avec Djedje (pas de migrations
    // exécutées ici : ce schéma est géré par Djedje lui-même).
    let djedje_pool = database::connection::init_djedje_pool()
        .await
        .expect("❌ Impossible de se connecter à PostgreSQL (DATABASE_URL_DJEDJE)")
        .0;
    info!("✅ PostgreSQL (Djedje) connected");

    // 4. Configuration MTN (optionnelle)
    let mtn_config = match payment::MtnConfig::from_env() {
        Ok(config) => {
            info!("✅ MTN configuration loaded");
            Some(config)
        }
        Err(e) => {
            error!("⚠️ MTN configuration error: {} (paiements MTN désactivés)", e);
            None
        }
    };

    // 5. Service de paiement
    let payment_service = payment::init_payment_service(
        sqlite_pool.clone(),
        pg_pool.clone(),
        mtn_config,
        None,
    )
    .await
    .expect("❌ Impossible d'initialiser le service de paiement");

    // 6. Scheduler de maintenance (expirations, auto-revoke, nettoyage) — le
    // même que côté desktop, mais c'est désormais CE process qui en a la
    // responsabilité tant qu'il tourne (pas besoin de l'app desktop ouverte).
    match services::abonnement::init_abonnement_service(pg_pool.clone(), djedje_pool.clone(), key_manager.clone()).await {
        Ok(abonnement_service) => {
            info!("🕐 Starting expiration scheduler...");
            tokio::spawn(async move {
                services::abonnement::start_scheduler(abonnement_service).await;
            });
        }
        Err(e) => {
            error!("❌ Abonnement service init failed: {}", e);
        }
    }

    // 7. API HTTP (mêmes routes que l'app desktop) — port configurable pour
    // les plateformes managées qui injectent PORT (Railway/Render/Fly...).
    let key_manager_data = web::Data::new(key_manager);
    info!("🟢 stardust-server ready");

    api::start_api(pg_pool, payment_service, key_manager_data).await
}
