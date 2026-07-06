// src/services/abonnement/scheduler.rs
use std::sync::Arc;
use tokio::time;
use log::{info, error, warn};
use uuid::Uuid;

use super::service::AbonnementService;

pub async fn start_scheduler(abonnement_service: Arc<AbonnementService>) {
    info!("🕐 Démarrage du scheduler de vérification des licences");
    
    // ✅ Intervalle de vérification : 6 heures
    let interval_seconds = 6 * 3600;
    let mut consecutive_errors = 0;
    
    loop {
        time::sleep(time::Duration::from_secs(interval_seconds)).await;
        
        info!("⏰ Exécution du scheduler de maintenance...");
        
        // ================================================================
        // 1. VÉRIFICATION DES LICENCES EXPIRÉES
        // ================================================================
        match abonnement_service.verifier_licences_expirees().await {
            Ok(expirations) => {
                if !expirations.is_empty() {
                    info!("⛔ {} licences expirées automatiquement", expirations.len());
                } else {
                    info!("✅ Aucune licence expirée détectée");
                }
                consecutive_errors = 0;
            }
            Err(e) => {
                error!("❌ Erreur lors de la vérification des expirations: {}", e);
                consecutive_errors += 1;
                
                // ✅ Backoff en cas d'erreurs répétées
                if consecutive_errors > 3 {
                    warn!("⚠️ Erreurs répétées, pause de 5 minutes avant réessai...");
                    time::sleep(time::Duration::from_secs(300)).await;
                }
            }
        }

        // ================================================================
        // 2. VÉRIFICATION AUTO-REVOKE (SÉCURITÉ)
        // ================================================================
        match abonnement_service.verifier_auto_revoke().await {
            Ok(revoked) => {
                if !revoked.is_empty() {
                    warn!("🚫 {} licences révoquées automatiquement (auto-revoke)", revoked.len());
                    
                    // ✅ Log détaillé des révocations
                    for id in revoked {
                        info!("   - Licence révoquée: {}", id);
                    }
                }
            }
            Err(e) => {
                error!("❌ Erreur lors de la vérification auto-revoke: {}", e);
            }
        }

        // ================================================================
        // 3. NETTOYAGE DES CHALLENGES EXPIRÉS
        // ================================================================
        match abonnement_service.nettoyer_challenges_expires().await {
            Ok(count) => {
                if count > 0 {
                    info!("🧹 {} challenges expirés nettoyés", count);
                }
            }
            Err(e) => {
                error!("❌ Erreur lors du nettoyage des challenges: {}", e);
            }
        }

        // ================================================================
        // 4. NETTOYAGE DES SESSIONS DE PAIEMENT EXPIRÉES
        // ================================================================
        match abonnement_service.nettoyer_sessions_expirees().await {
            Ok(count) => {
                if count > 0 {
                    info!("🧹 {} sessions de paiement expirées nettoyées", count);
                }
            }
            Err(e) => {
                error!("❌ Erreur lors du nettoyage des sessions: {}", e);
            }
        }

        // ================================================================
        // 5. STATISTIQUES DE MAINTENANCE
        // ================================================================
        match abonnement_service.get_maintenance_stats().await {
            Ok(stats) => {
                info!("📊 Maintenance stats: {}", stats);
            }
            Err(e) => {
                error!("❌ Erreur lors de la récupération des stats: {}", e);
            }
        }

        info!("✅ Maintenance terminée");
    }
}