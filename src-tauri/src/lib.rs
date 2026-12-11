// src/lib.rs - AVEC CHIFFREMENT (CORRIGÉ)

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

pub mod commands;
// B1 : la logique vit dans stardust-core, la couche HTTP dans stardust-server.
// Ré-exportées pour que les chemins `crate::…` des commandes restent inchangés.
pub use stardust_core::{crypto, database, models, payment, services, sync, utils};
pub use stardust_server::api;
mod connexion_locale;

use tauri::Manager;
use log::{info, error};
use dotenv::dotenv;
use actix_web::web;  // ✅ AJOUTÉ pour web::Data
use crate::crypto::CryptoKeyManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    dotenv().ok();
    
    info!("🚀 Starting Stardust application...");
    
    std::panic::set_hook(Box::new(|panic_info| {
        eprintln!("🔥 PANIC: {}", panic_info);
        if let Some(location) = panic_info.location() {
            eprintln!("📍 Fichier: {}:{}", location.file(), location.line());
        }
    }));

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_log::Builder::default()
                .level(if cfg!(debug_assertions) { 
                    log::LevelFilter::Info 
                } else { 
                    log::LevelFilter::Warn 
                })
                .build(),
        )
        .invoke_handler(tauri::generate_handler![
            // ---- LICENCES ----
            commands::licence::export_licence_key,
            commands::licence::get_all_licences,
            commands::licence::get_licence_by_id,
            commands::licence::create_licence,
            commands::licence::update_licence,
            commands::licence::revoke_licence,
            commands::licence::suspend_licence,
            commands::licence::reactivate_licence,
            commands::licence::get_licence_stats,
            commands::licence::create_test_licence,
            
            // ---- ABONNEMENTS ----
            commands::abonnement::get_all_abonnements,
            commands::abonnement::get_abonnement_by_id,
            commands::abonnement::create_abonnement,
            commands::abonnement::update_abonnement,
            commands::abonnement::annuler_abonnement,
            commands::abonnement::renouveler_abonnement,
            commands::abonnement::get_abonnement_stats,
            commands::abonnement::reactiver_abonnement_agence,
            commands::abonnement::suspendre_abonnement_agence,
            commands::abonnement::annuler_abonnement_agence,
            commands::abonnement::changer_offre_abonnement_agence,
            commands::abonnement::rattraper_abonnements_manquants,

            // ---- CAISSE ----
            commands::caisse::enregistrer_entree_caisse,
            commands::caisse::enregistrer_sortie_caisse,
            commands::caisse::get_mouvements_caisse,

            // ---- OFFRES ----
            commands::offre::get_all_offres,
            commands::offre::get_offre_by_id,
            commands::offre::create_offre,
            commands::offre::update_offre,
            commands::offre::delete_offre,
            commands::offre::get_offre_stats,
            commands::offre::get_offres_publiques,
            
            // ---- PAIEMENTS ----
            commands::paiement::initier_paiement,
            commands::paiement::verifier_paiement,
            commands::paiement::get_historique_paiements,
            commands::paiement::annuler_paiement,
            commands::paiement::get_paiement_stats,
            commands::paiement::webhook_mtn,
            commands::paiement::webhook_airtel,
            
            // ---- ÉTABLISSEMENTS ----
            commands::etablissement::get_all_etablissements,
            commands::etablissement::force_sync_etablissements,

            // ---- IP RESTRICT ----
            commands::ip_restrict::add_allowed_ip,
            commands::ip_restrict::remove_allowed_ip,
            commands::ip_restrict::get_allowed_ips,

            // ---- AUTHENTIFICATION / COMPTES ADMIN ----
            commands::auth::login,
            commands::auth::change_password,
            commands::auth::list_users,
            commands::auth::create_user,
            commands::auth::set_user_status,
            commands::auth::update_user_role,
            commands::auth::reset_user_password,

            // ---- STATUT ----
            get_app_status,
        ])
        .setup(|app| {
            let app_handle = app.handle().clone();
            
            // ✅ Démarrer l'API HTTP dans un thread séparé
            std::thread::spawn(move || {
                let rt = actix_rt::System::new();
                rt.block_on(async {
                    // ============================================================
                    // ✅ 1. INITIALISER LE CRYPTO KEY MANAGER (AVANT TOUT)
                    // ============================================================
                    
                    let master_password = std::env::var("MASTER_PASSWORD")
                        .unwrap_or_else(|_| {
                            #[cfg(debug_assertions)]
                            {
                                info!("⚠️ MASTER_PASSWORD non définie, utilisation de la valeur par défaut (DEV ONLY)");
                                "dev_master_password".to_string()
                            }
                            #[cfg(not(debug_assertions))]
                            {
                                panic!("MASTER_PASSWORD must be set in .env");
                            }
                        });
                    
                    let key_manager = CryptoKeyManager::new(&master_password);
                    app_handle.manage(key_manager.clone());
                    info!("✅ CryptoKeyManager initialized");

                    // 2. Charger la configuration MTN
                    let mtn_config = match payment::mtn::MtnConfig::from_env() {
                        Ok(config) => {
                            info!("✅ MTN configuration loaded");
                            Some(config)
                        }
                        Err(e) => {
                            error!("❌ MTN configuration error: {}", e);
                            None
                        }
                    };

                    // 3. Initialiser SQLite (cache local)
                    match connexion_locale::init_sqlite_pool(&app_handle).await {
                        Ok(pool) => {
                            info!("✅ Local database connected");
                            
                            match sqlx::migrate!("./migrations/sqlite").run(&pool).await {
                                Ok(_) => info!("✅ SQLite migrations executed"),
                                Err(e) => error!("❌ SQLite migrations failed: {}", e),
                            }

                            // ✅ Crée le compte superadmin par défaut si aucun compte
                            // admin n'existe encore (première exécution).
                            commands::auth::ensure_default_superadmin(&pool).await;

                            app_handle.manage(pool.clone());
                            
                            // 4. Initialiser PostgreSQL (base en ligne)
                            match database::connection::init_pg_pool().await {
                                Ok(pg_pool) => {
                                    info!("✅ PostgreSQL connected");
                                    
                                    match sqlx::migrate!("./migrations/postgres").run(&pg_pool).await {
                                        Ok(_) => info!("✅ PostgreSQL migrations executed"),
                                        Err(e) => error!("❌ PostgreSQL migrations failed: {}", e),
                                    }
                                    
                                    app_handle.manage(pg_pool.clone());

                                    // 4bis. Base PostgreSQL PARTAGÉE avec Djedje — contrat
                                    // abonnements/licences/evenements_licence uniquement.
                                    // Migrations NON exécutées ici : ce schéma est géré par
                                    // Djedje lui-même, Stardust ne fait qu'y écrire/lire.
                                    let djedje_pool = match database::connection::init_djedje_pool().await {
                                        Ok(djedje_pool) => {
                                            info!("✅ PostgreSQL (Djedje) connected");
                                            app_handle.manage(djedje_pool.clone());
                                            Some(djedje_pool.0)
                                        }
                                        Err(e) => {
                                            error!("❌ Connexion à la base Djedje (DATABASE_URL_DJEDJE) échouée: {} — réactivation/désactivation agence indisponibles", e);
                                            None
                                        }
                                    };

                                    // 5. ✅ Initialiser le service de paiement
                                    match payment::init_payment_service(
                                        pool.clone(), 
                                        pg_pool.clone(), 
                                        mtn_config, 
                                        None
                                    ).await {
                                        Ok(payment_service) => {
                                            info!("✅ Payment service initialized");
                                            
                                            let payment_service = payment_service;
                                            
                                            // 6. ✅ Démarrer l'API HTTP (pour Surya)
                                            info!("🚀 Starting Stardust API on port 8080...");
                                            let pg_pool_clone = pg_pool.clone();
                                            let payment_service_clone = payment_service.clone();
                                            
                                            // ✅ CRÉER LE web::Data POUR key_manager
                                            let key_manager_clone = web::Data::new(key_manager.clone());  // ✅ AJOUTÉ
                                            
                                            actix_rt::spawn(async move {
                                                if let Err(e) = api::start_api(
                                                    pg_pool_clone,
                                                    payment_service_clone,
                                                    key_manager_clone,  // ✅ AJOUTÉ (3ème argument)
                                                ).await {
                                                    error!("❌ API server error: {}", e);
                                                }
                                            });
                                            
                                            let _ = payment_service;
                                        }
                                        Err(e) => {
                                            error!("❌ Payment service init failed: {}", e);
                                        }
                                    }
                                    
                                    // 7. ✅ Initialiser le service de synchronisation (SQLite ↔ PostgreSQL)
                                    match sync::init_sync_service(
                                        pool.clone(),
                                        pg_pool.clone(),
                                        key_manager.clone(),
                                    ).await {
                                        Ok(sync_service) => {
                                            info!("✅ Sync service initialized");

                                            let sync_service_clone = sync_service.clone();

                                            tauri::async_runtime::spawn(async move {
                                                sync_service_clone.start_sync_loop().await;
                                            });

                                            // ✅ Géré comme état Tauri pour que les commandes puissent
                                            // appeler `.trigger()` après chaque écriture locale.
                                            app_handle.manage(sync_service);
                                        }
                                        Err(e) => {
                                            error!("❌ Sync service init failed: {}", e);
                                        }
                                    }
                                    
                                    // 8. ✅ Initialiser le service des offres
                                    match services::offre::init_offre_service(pg_pool.clone()).await {
                                        Ok(offre_service) => {
                                            info!("✅ Offre service initialized");
                                            let _ = offre_service;
                                        }
                                        Err(e) => {
                                            error!("❌ Offre service init failed: {}", e);
                                        }
                                    }
                                    
                                    // 9. ✅ Démarrer le scheduler (vérification des expirations)
                                    // — a besoin des DEUX bases (Stardust + Djedje).
                                    if let Some(djedje_pool) = djedje_pool.clone() {
                                        match services::abonnement::init_abonnement_service(pg_pool.clone(), djedje_pool, key_manager.clone()).await {
                                            Ok(abonnement_service) => {
                                                info!("🕐 Starting expiration scheduler...");
                                                tauri::async_runtime::spawn(async move {
                                                    services::abonnement::start_scheduler(abonnement_service).await;
                                                });
                                            }
                                            Err(e) => {
                                                error!("❌ Abonnement service init failed: {}", e);
                                            }
                                        }
                                    } else {
                                        error!("❌ Scheduler non démarré : base Djedje indisponible");
                                    }
                                    
                                    info!("✅ Établissement sync API endpoint available at /api/v1/etablissements/sync");
                                    info!("✅ All services initialized");
                                }
                                Err(e) => {
                                    error!("❌ PostgreSQL connection failed: {}", e);
                                    info!("📡 Running in offline mode (cache only)");
                                }
                            }
                        }
                        Err(e) => {
                            error!("❌ Local database connection failed: {}", e);
                        }
                    }

                    info!("🟢 Runtime API maintenu actif (serveur HTTP en écoute sur :8080)");
                    std::future::pending::<()>().await;
                });
            });
            
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[tauri::command]
async fn get_app_status() -> Result<serde_json::Value, String> {
    Ok(serde_json::json!({
        "status": "running",
        "version": env!("CARGO_PKG_VERSION"),
        "mode": "stardust_admin",
        "features": {
            "payment": true,
            "sync": true,
            "licences": true,
            "abonnements": true,
            "offres": true,
            "mtn": true,
            "airtel": true,
            "api": true,
            "etablissements": true
        }
    }))
    
}