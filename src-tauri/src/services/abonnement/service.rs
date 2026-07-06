// src/services/abonnement/service.rs
use sqlx::{PgPool, Row};
use chrono::{Utc, DateTime};
use log::{info, warn, error};
use anyhow::Result;
use uuid::Uuid;
use serde_json::json;

#[derive(sqlx::FromRow)]
struct LicenceExpiration {
    pub licence_id: Uuid,
    pub id_etablissement: Uuid,
    pub date_expiration: DateTime<Utc>,
    pub licence_key: String,
    pub duree: Option<String>,
    pub grace_period_jours: Option<i32>,
}

pub struct AbonnementService {
    pool: PgPool,
}

impl AbonnementService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    // ================================================================
    // 1. VÉRIFICATION DES LICENCES EXPIRÉES
    // ================================================================

    pub async fn verifier_licences_expirees(&self) -> Result<Vec<Uuid>> {
        info!("🔍 Vérification des licences expirées...");
        
        let now = Utc::now();
        
        let licences = sqlx::query_as::<_, LicenceExpiration>(
            r#"
            SELECT 
                l.licence_id, 
                l.id_etablissement, 
                l.date_expiration, 
                l.licence_key, 
                l.duree,
                COALESCE(o.grace_period_jours, c.grace_period_days, 7) as grace_period_jours
            FROM licences l
            LEFT JOIN abonnements a ON a.licence_id = l.licence_id
            LEFT JOIN offres o ON o.offre_id = a.offre_id
            LEFT JOIN configuration_paiement c ON c.id_etablissement = l.id_etablissement
            WHERE l.statut IN ('ACTIVE', 'GRACE_PERIOD')
            AND l.duree != 'A_VIE'
            AND l.date_expiration IS NOT NULL
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        let mut expirations = Vec::new();

        for licence in licences {
            let expiration = licence.date_expiration;
            let jours_restants = (expiration - now).num_days();
            let grace_period = licence.grace_period_jours.unwrap_or(7) as i64;

            // ✅ Si la licence est expirée depuis plus que la période de grâce
            if jours_restants < -grace_period {
                // Mettre à jour la licence
                sqlx::query(
                    r#"
                    UPDATE licences
                    SET statut = 'EXPIRED',
                        updated_at = CURRENT_TIMESTAMP
                    WHERE licence_id = $1
                    "#
                )
                .bind(licence.licence_id)
                .execute(&self.pool)
                .await?;

                // Mettre à jour l'abonnement associé
                sqlx::query(
                    r#"
                    UPDATE abonnements
                    SET statut = 'EXPIRE',
                        updated_at = CURRENT_TIMESTAMP
                    WHERE licence_id = $1
                    AND statut = 'ACTIF'
                    "#
                )
                .bind(licence.licence_id)
                .execute(&self.pool)
                .await?;

                expirations.push(licence.licence_id);

                // Enregistrer l'événement
                sqlx::query(
                    r#"
                    INSERT INTO evenements_licence (
                        id_etablissement, licence_id, type_event, message, details
                    ) VALUES ($1, $2, 'EXPIRATION', $3, $4)
                    "#
                )
                .bind(licence.id_etablissement)
                .bind(licence.licence_id)
                .bind(format!("Licence expirée - {} jours après la période de grâce", -jours_restants - grace_period))
                .bind(json!({
                    "date_expiration": licence.date_expiration,
                    "grace_period": grace_period,
                    "jours_restants": jours_restants
                }))
                .execute(&self.pool)
                .await?;

                info!("⛔ Licence expirée: {}", licence.licence_key);

            // ✅ Si la licence est en période de grâce
            } else if jours_restants < 0 {
                sqlx::query(
                    r#"
                    UPDATE licences
                    SET statut = 'GRACE_PERIOD',
                        updated_at = CURRENT_TIMESTAMP
                    WHERE licence_id = $1
                    "#
                )
                .bind(licence.licence_id)
                .execute(&self.pool)
                .await?;

                warn!("⏳ Licence en période de grâce: {} ({} jours)", 
                    licence.licence_key, -jours_restants);
            }
        }

        if !expirations.is_empty() {
            info!("✅ {} licences expirées", expirations.len());
        } else {
            info!("✅ Aucune licence expirée");
        }

        Ok(expirations)
    }

    // ================================================================
    // 2. VÉRIFICATION AUTO-REVOKE (SÉCURITÉ)
    // ================================================================

    pub async fn verifier_auto_revoke(&self) -> Result<Vec<Uuid>> {
        info!("🔍 Vérification des licences auto-revoke...");
        
        let mut revoked = Vec::new();
        
        // ✅ 1. Détecter les clés utilisées sur plusieurs appareils en même temps
        let suspicious = sqlx::query(
            r#"
            SELECT 
                ak.id as activation_key_id,
                ak.key_text,
                COUNT(DISTINCT a.identifiant_unique) as device_count,
                COUNT(DISTINCT a.adresse_mac) as mac_count
            FROM activation_keys ak
            JOIN licences l ON l.licence_key = ak.key_text
            JOIN activations_appareils a ON a.licence_id = l.licence_id
            WHERE a.date_activation > NOW() - INTERVAL '1 hour'
            AND ak.auto_revoke = 1
            AND ak.status = 'active'
            GROUP BY ak.id, ak.key_text
            HAVING COUNT(DISTINCT a.identifiant_unique) > 1
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        for row in suspicious {
            let key_id: i32 = row.get("activation_key_id");
            let key_text: String = row.get("key_text");
            let device_count: i64 = row.get("device_count");
            
            warn!("🚨 Clé suspecte: {} ({} appareils)", key_text, device_count);
            
            // ✅ Révocation automatique
            let result = sqlx::query(
                r#"
                UPDATE activation_keys
                SET status = 'revoked',
                    revocations = revocations + 1,
                    updated_at = NOW(),
                    sync_date = NOW()
                WHERE id = $1
                AND auto_revoke = 1
                AND status = 'active'
                RETURNING id
                "#
            )
            .bind(key_id)
            .fetch_optional(&self.pool)
            .await?;

            if let Some(row) = result {
                let revoked_id: i32 = row.get("id");
                let revoked_uuid = Uuid::from_u64_pair(revoked_id as u64, 0);
                revoked.push(revoked_uuid);
                
                // ✅ Enregistrer l'événement
                let _ = sqlx::query(
                    r#"
                    INSERT INTO evenements_licence (
                        id_etablissement, licence_id, type_event, message, details, source
                    ) 
                    SELECT 
                        l.id_etablissement, 
                        l.licence_id, 
                        'REVOCATION', 
                        $1,
                        jsonb_build_object('reason', 'auto_revoke', 'device_count', $2),
                        'SYSTEM'
                    FROM licences l
                    WHERE l.licence_key = $3
                    "#
                )
                .bind(format!("Révocation automatique - {} appareils détectés", device_count))
                .bind(device_count)
                .bind(&key_text)
                .execute(&self.pool)
                .await;
                
                warn!("🚫 Licence révoquée automatiquement: {}", key_text);
            }
        }

        // ✅ 2. Détecter les tentatives de force brute
        let brute_force = sqlx::query(
            r#"
            SELECT 
                ak.id as activation_key_id,
                ak.key_text,
                COUNT(*) as failed_attempts
            FROM security_audit_logs sal
            JOIN activation_keys ak ON ak.id = sal.activation_key_id
            WHERE sal.action = 'validate'
            AND sal.created_at > NOW() - INTERVAL '1 hour'
            AND sal.details LIKE '%failed%'
            AND ak.auto_revoke = 1
            AND ak.status = 'active'
            GROUP BY ak.id, ak.key_text
            HAVING COUNT(*) > 5
            "#
        )
        .fetch_all(&self.pool)
        .await?;

        for row in brute_force {
            let key_id: i32 = row.get("activation_key_id");
            let key_text: String = row.get("key_text");
            let failed_attempts: i64 = row.get("failed_attempts");
            
            warn!("🚨 Force brute détectée sur: {} ({} tentatives échouées)", key_text, failed_attempts);
            
            let result = sqlx::query(
                r#"
                UPDATE activation_keys
                SET status = 'revoked',
                    revocations = revocations + 1,
                    updated_at = NOW(),
                    sync_date = NOW()
                WHERE id = $1
                AND auto_revoke = 1
                AND status = 'active'
                RETURNING id
                "#
            )
            .bind(key_id)
            .fetch_optional(&self.pool)
            .await?;

            if let Some(row) = result {
                let revoked_id: i32 = row.get("id");
                let revoked_uuid = Uuid::from_u64_pair(revoked_id as u64, 0);
                revoked.push(revoked_uuid);
                warn!("🚫 Licence révoquée (force brute): {}", key_text);
            }
        }

        if !revoked.is_empty() {
            info!("✅ {} licences révoquées automatiquement", revoked.len());
        }
        
        Ok(revoked)
    }

    // ================================================================
    // 3. NETTOYAGE DES CHALLENGES EXPIRÉS
    // ================================================================

    pub async fn nettoyer_challenges_expires(&self) -> Result<usize> {
        let result = sqlx::query(
            r#"
            DELETE FROM used_challenges
            WHERE expires_at < NOW()
            "#
        )
        .execute(&self.pool)
        .await?;
        
        let count = result.rows_affected() as usize;
        if count > 0 {
            info!("🧹 {} challenges expirés nettoyés", count);
        }
        
        Ok(count)
    }

    // ================================================================
    // 4. NETTOYAGE DES SESSIONS DE PAIEMENT EXPIRÉES
    // ================================================================

    pub async fn nettoyer_sessions_expirees(&self) -> Result<usize> {
        let result = sqlx::query(
            r#"
            DELETE FROM paiement_sessions
            WHERE date_expiration < NOW()
            "#
        )
        .execute(&self.pool)
        .await?;
        
        let count = result.rows_affected() as usize;
        if count > 0 {
            info!("🧹 {} sessions de paiement expirées nettoyées", count);
        }
        
        Ok(count)
    }

    // ================================================================
    // 5. STATUT D'UNE LICENCE
    // ================================================================

    pub async fn get_statut_licence(&self, licence_key: &str) -> Result<LicenceStatusResponse> {
        let row = sqlx::query(
            r#"
            SELECT 
                l.licence_id,
                l.statut,
                l.date_expiration,
                l.duree,
                COALESCE(o.grace_period_jours, c.grace_period_days, 7) as grace_period_jours
            FROM licences l
            LEFT JOIN abonnements a ON a.licence_id = l.licence_id
            LEFT JOIN offres o ON o.offre_id = a.offre_id
            LEFT JOIN configuration_paiement c ON c.id_etablissement = l.id_etablissement
            WHERE l.licence_key = $1
            "#
        )
        .bind(licence_key)
        .fetch_optional(&self.pool)
        .await?;

        if let Some(row) = row {
            let licence_id: Uuid = row.get("licence_id");
            let statut: String = row.get("statut");
            let date_expiration: DateTime<Utc> = row.get("date_expiration");
            let duree: Option<String> = row.get("duree");
            let grace_period_jours: Option<i32> = row.get("grace_period_jours");

            let now = Utc::now();
            let jours_restants = (date_expiration - now).num_days();
            let grace_period = grace_period_jours.unwrap_or(7) as i64;

            let (statut_final, est_actif, est_suspendu, est_expire, est_en_grace_period) = 
                if duree.as_deref() == Some("A_VIE") {
                    ("ACTIVE".to_string(), true, false, false, false)
                } else if statut == "REVOKED" {
                    ("REVOKED".to_string(), false, false, true, false)
                } else if statut == "SUSPENDED" {
                    ("SUSPENDED".to_string(), false, true, false, false)
                } else if jours_restants > 0 {
                    ("ACTIVE".to_string(), true, false, false, false)
                } else if jours_restants >= -grace_period {
                    ("GRACE_PERIOD".to_string(), false, false, false, true)
                } else {
                    ("EXPIRED".to_string(), false, false, true, false)
                };

            let statut_clone = statut_final.clone();

            Ok(LicenceStatusResponse {
                statut: statut_final,
                date_expiration: Some(date_expiration),
                jours_restants: Some(jours_restants),
                est_actif,
                est_suspendu,
                est_expire,
                est_en_grace_period,
                grace_period_restante: if est_en_grace_period { Some(grace_period + jours_restants) } else { None },
                message: match statut_clone.as_str() {
                    "ACTIVE" => format!("✅ Licence active - {} jours restants", jours_restants),
                    "GRACE_PERIOD" => format!("⚠️ Période de grâce - {} jours restants", grace_period + jours_restants),
                    "EXPIRED" => "❌ Licence expirée - Veuillez renouveler".to_string(),
                    "SUSPENDED" => "⛔ Licence suspendue - Contactez l'administrateur".to_string(),
                    "REVOKED" => "🚫 Licence révoquée".to_string(),
                    _ => "Statut inconnu".to_string(),
                },
            })
        } else {
            Ok(LicenceStatusResponse {
                statut: "INEXISTANT".to_string(),
                date_expiration: None,
                jours_restants: None,
                est_actif: false,
                est_suspendu: false,
                est_expire: false,
                est_en_grace_period: false,
                grace_period_restante: None,
                message: "Licence non trouvée".to_string(),
            })
        }
    }

    // ================================================================
    // 6. STATISTIQUES DE MAINTENANCE
    // ================================================================

    pub async fn get_maintenance_stats(&self) -> Result<String> {
        let total_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences"
        )
        .fetch_one(&self.pool)
        .await?;
        
        let expired_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences WHERE statut = 'EXPIRED'"
        )
        .fetch_one(&self.pool)
        .await?;
        
        let revoked_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences WHERE statut = 'REVOKED'"
        )
        .fetch_one(&self.pool)
        .await?;
        
        let active_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences WHERE statut = 'ACTIVE'"
        )
        .fetch_one(&self.pool)
        .await?;
        
        let grace_period_licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM licences WHERE statut = 'GRACE_PERIOD'"
        )
        .fetch_one(&self.pool)
        .await?;
        
        Ok(format!(
            "Total: {}, Actives: {}, Expirées: {}, Révoquées: {}, Période de grâce: {}",
            total_licences, active_licences, expired_licences, revoked_licences, grace_period_licences
        ))
    }
}

// ================================================================
// RÉPONSE
// ================================================================

#[derive(Debug, serde::Serialize)]
pub struct LicenceStatusResponse {
    pub statut: String,
    pub date_expiration: Option<DateTime<Utc>>,
    pub jours_restants: Option<i64>,
    pub est_actif: bool,
    pub est_suspendu: bool,
    pub est_expire: bool,
    pub est_en_grace_period: bool,
    pub grace_period_restante: Option<i64>,
    pub message: String,
}