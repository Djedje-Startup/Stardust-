// src/api/mod.rs - AVEC CHIFFREMENT

pub mod paiement;
pub mod licence;
pub mod offre;
pub mod webhook;
pub mod auth;
pub mod etablissement;
pub mod recovery; 

use actix_cors::Cors;
use actix_web::{web, App, HttpServer, middleware::Logger};
use sqlx::PgPool;
use log::info;
use std::sync::Arc;

use crate::payment::service::PaymentService;
use crate::crypto::CryptoKeyManager;

async fn health() -> impl actix_web::Responder {
    web::Json(serde_json::json!({ "status": "ok" }))
}

pub async fn start_api(
    pool: PgPool,
    payment_service: Arc<PaymentService>,
    key_manager: web::Data<CryptoKeyManager>,  // ✅ AJOUTÉ
) -> std::io::Result<()> {
    // ✅ Port configurable : beaucoup de plateformes d'hébergement managées
    // (Railway, Render, Fly.io...) injectent PORT et attendent qu'on l'écoute.
    // Par défaut 8080 pour ne rien changer au comportement existant.
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(8080);
    let bind_addr = format!("0.0.0.0:{}", port);

    // ✅ Origines CORS configurables : ALLOWED_ORIGINS="https://djedje.exemple.com,https://autre.exemple.com"
    // Non définie/vide -> comportement actuel inchangé (toute origine acceptée),
    // pratique tant qu'on n'a pas encore décidé où Djedje sera hébergé. À
    // resserrer via cette variable d'env (sans recompiler) une fois les
    // origines de prod connues.
    let allowed_origins: Vec<String> = std::env::var("ALLOWED_ORIGINS")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .collect();

    if allowed_origins.is_empty() {
        info!("🚀 Starting Stardust API on {} (CORS: toute origine acceptée — définir ALLOWED_ORIGINS pour restreindre)...", bind_addr);
    } else {
        info!("🚀 Starting Stardust API on {} (CORS restreint à {} origine(s))...", bind_addr, allowed_origins.len());
    }

    HttpServer::new(move || {
        let cors = if allowed_origins.is_empty() {
            Cors::default().allow_any_origin()
        } else {
            allowed_origins
                .iter()
                .fold(Cors::default(), |c, origin| c.allowed_origin(origin))
        }
        .allow_any_method()
        .allow_any_header()
        .max_age(3600);

        App::new()
            .wrap(cors)
            .wrap(Logger::default())
            .app_data(web::Data::new(pool.clone()))
            .app_data(web::Data::new(payment_service.clone()))
            .app_data(key_manager.clone())  // ✅ AJOUTÉ
            // ✅ Health-check pour les plateformes d'hébergement / Docker /
            // load-balancers — hors du scope /api/v1 (pas d'auth requise).
            .route("/health", web::get().to(health))
            .service(
                web::scope("/api/v1")
                    .route("/auth/verify", web::post().to(auth::verify_api_key))
                    .service(
                        web::scope("")
                            .route("/paiements/initier", web::post().to(paiement::initier))
                            .route("/paiements/verifier/{id}", web::get().to(paiement::verifier))
                            .route("/licences/statut/{key}", web::get().to(licence::get_statut))
                            .route("/licences/activer", web::post().to(licence::activer))
                            .route("/licences/status", web::put().to(licence::update_licence_status))
                            .route("/licences/sync", web::post().to(licence::sync_licence))
                            .route("/licences/validate-challenge", web::post().to(licence::validate_challenge))
                            .route("/offres/publiques", web::get().to(offre::get_publiques))
                            .route("/offres/{id}", web::get().to(offre::get_by_id))
                            .route("/etablissements/sync", web::post().to(etablissement::sync_etablissement))
                            .route("/etablissements/{id}", web::get().to(etablissement::get_etablissement))
                            .route("/webhooks/mtn", web::post().to(webhook::mtn))
                            .route("/webhooks/airtel", web::post().to(webhook::airtel))
                            .route("/recovery/init", web::post().to(recovery::init_recovery))
                            .route("/recovery/verify", web::post().to(recovery::verify_recovery_otp))
                            .route("/recovery/complete", web::post().to(recovery::complete_recovery))
                    )
            )
    })
    .bind(&bind_addr)?
    .run()
    .await
}