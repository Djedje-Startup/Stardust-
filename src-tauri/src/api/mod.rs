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

pub async fn start_api(
    pool: PgPool,
    payment_service: Arc<PaymentService>,
    key_manager: web::Data<CryptoKeyManager>,  // ✅ AJOUTÉ
) -> std::io::Result<()> {
    info!("🚀 Starting Stardust API on port 8080...");
    
    HttpServer::new(move || {
        let cors = Cors::default()
            .allow_any_origin()
            .allow_any_method()
            .allow_any_header()
            .max_age(3600);

        App::new()
            .wrap(cors)
            .wrap(Logger::default())
            .app_data(web::Data::new(pool.clone()))
            .app_data(web::Data::new(payment_service.clone()))
            .app_data(key_manager.clone())  // ✅ AJOUTÉ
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
    .bind("0.0.0.0:8080")?
    .run()
    .await
}