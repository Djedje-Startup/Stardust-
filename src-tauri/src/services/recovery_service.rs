// src/services/recovery_service.rs - AVEC CHIFFREMENT

use sqlx::PgPool;
use sqlx::Row;
use chrono::{Utc, Duration};
use rand::Rng;
use anyhow::Result;
use log::info;
use serde_json::json;

use crate::models::recovery::*;
use crate::crypto::{CryptoKeyManager, SmartEncryption};  // ✅ AJOUTÉ

pub struct RecoveryService {
    pool: PgPool,
    key_manager: CryptoKeyManager,  // ✅ AJOUTÉ
}

impl RecoveryService {
    pub fn new(pool: PgPool, key_manager: CryptoKeyManager) -> Self {  // ✅ AJOUTÉ
        Self { pool, key_manager }
    }

    // ================================================================
    // INITIATION
    // ================================================================

    pub async fn init_recovery(
        &self,
        identifier: &str,
        client_ip: &str,
    ) -> Result<RecoveryInitResponse> {
        info!("🔍 Initiation récupération: {}", identifier);

        // ✅ 1. Vérifier l'identifiant via l'index aveugle (numero_agrement/email
        // sont chiffrés en BYTEA — comparer directement à une valeur en clair ne
        // matche jamais, voir crypto/blind_index.rs). C'était le bug d'origine :
        // cette recherche ne fonctionnait donc jamais, silencieusement.
        let key = self.key_manager.get_current_key();
        let identifier_bidx = crate::crypto::compute_blind_index(identifier, &key.key);

        let row = sqlx::query(
            r#"
            SELECT
                e.id_etablissement,
                e.nom,
                e.ville,
                e.numero_agrement,
                l.type_licence as plan,
                l.statut as statut_licence,
                l.date_expiration
            FROM Etablissement e
            JOIN licences l ON l.id_etablissement = e.id_etablissement
            WHERE
                (e.numero_agrement_bidx = $1 OR e.email_bidx = $1)
                AND e.statut = 'ACTIF'
                AND l.statut = 'ACTIVE'
            LIMIT 1
            "#
        )
        .bind(&identifier_bidx)
        .fetch_optional(&self.pool)
        .await?;

        let (etablissement_id, nom, ville, numero_agrement, plan, statut_licence, date_expiration) = match row {
            Some(r) => {
                // ✅ nom/ville/numero_agrement sont chiffrés (BYTEA) — il faut les
                // déchiffrer, jamais les lire comme String directement (ça
                // échouerait de toute façon : type BYTEA incompatible avec TEXT).
                let nom_bytes: Vec<u8> = r.get("nom");
                let ville_bytes: Vec<u8> = r.get("ville");
                let numero_agrement_bytes: Vec<u8> = r.get("numero_agrement");

                let decrypt = |bytes: &[u8]| -> Result<String> {
                    let (decrypted, _) = SmartEncryption::decrypt_smart(bytes, &key.key)?;
                    String::from_utf8(decrypted).map_err(|e| anyhow::anyhow!("UTF-8 invalide: {}", e))
                };

                (
                    r.get::<String, _>("id_etablissement"),
                    decrypt(&nom_bytes)?,
                    decrypt(&ville_bytes)?,
                    decrypt(&numero_agrement_bytes)?,
                    r.get::<String, _>("plan"),
                    r.get::<String, _>("statut_licence"),
                    r.get::<chrono::DateTime<chrono::Utc>, _>("date_expiration"),
                )
            }
            None => {
                return Ok(RecoveryInitResponse {
                    success: false,
                    message: "Aucun établissement trouvé avec cet identifiant".to_string(),
                    etablissement: None,
                    otp_required: false,
                    expires_at: None,
                });
            }
        };

        // ✅ 2. Vérifier le rate limiting
        let attempts: i64 = sqlx::query_scalar(
            r#"
            SELECT COUNT(*) FROM recovery_attempts
            WHERE etablissement_id = $1 
            AND created_at > NOW() - INTERVAL '1 hour'
            "#
        )
        .bind(&etablissement_id)
        .fetch_one(&self.pool)
        .await
        .unwrap_or(0);

        if attempts >= 5 {
            return Ok(RecoveryInitResponse {
                success: false,
                message: "Trop de tentatives. Réessayez dans 1 heure.".to_string(),
                etablissement: None,
                otp_required: false,
                expires_at: None,
            });
        }

        // ✅ 3. Générer l'OTP
        let otp = format!("{:06}", rand::thread_rng().gen_range(100000..999999));
        let expires_at = Utc::now() + Duration::minutes(5);

        // ✅ 4. Stocker l'OTP
        sqlx::query(
            r#"
            INSERT INTO recovery_otps (
                etablissement_id, otp, expires_at, created_at, attempts
            ) VALUES ($1, $2, $3, NOW(), 0)
            ON CONFLICT (etablissement_id) DO UPDATE SET
                otp = $2,
                expires_at = $3,
                created_at = NOW(),
                attempts = 0
            "#
        )
        .bind(&etablissement_id)
        .bind(&otp)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;

        // ✅ 5. Journaliser
        sqlx::query(
            r#"
            INSERT INTO recovery_attempts (
                etablissement_id, ip_address, status, created_at
            ) VALUES ($1, $2, 'INITIATED', NOW())
            "#
        )
        .bind(&etablissement_id)
        .bind(client_ip)
        .execute(&self.pool)
        .await?;

        info!("📧 OTP généré pour {}: {}", etablissement_id, otp);

        Ok(RecoveryInitResponse {
            success: true,
            message: "Un code de vérification a été envoyé à l'administrateur".to_string(),
            etablissement: Some(RecoveryEtablissementInfo {
                id_etablissement: etablissement_id,
                nom,
                ville,
                numero_agrement,
                plan,
                statut_licence,
                date_expiration,
            }),
            otp_required: true,
            expires_at: Some(expires_at),
        })
    }

    // ================================================================
    // VÉRIFICATION OTP
    // ================================================================

    pub async fn verify_otp(
        &self,
        etablissement_id: &str,
        otp: &str,
        client_ip: &str,
    ) -> Result<RecoveryVerifyResponse> {
        info!("🔍 Vérification OTP pour: {}", etablissement_id);

        let row = sqlx::query(
            r#"
            SELECT otp, expires_at, attempts
            FROM recovery_otps
            WHERE etablissement_id = $1
            "#
        )
        .bind(etablissement_id)
        .fetch_optional(&self.pool)
        .await?;

        let (stored_otp, expires_at, mut attempts) = match row {
            Some(r) => (
                r.get::<String, _>("otp"),
                r.get::<chrono::DateTime<chrono::Utc>, _>("expires_at"),
                r.get::<i32, _>("attempts"),
            ),
            None => {
                return Ok(RecoveryVerifyResponse {
                    success: false,
                    message: "Aucune demande de récupération en cours".to_string(),
                    data: None,
                });
            }
        };

        // ✅ Vérifier TTL
        if expires_at < Utc::now() {
            sqlx::query("DELETE FROM recovery_otps WHERE etablissement_id = $1")
                .bind(etablissement_id)
                .execute(&self.pool)
                .await?;

            return Ok(RecoveryVerifyResponse {
                success: false,
                message: "Code expiré. Veuillez relancer la récupération.".to_string(),
                data: None,
            });
        }

        // ✅ Vérifier les tentatives
        attempts += 1;
        if attempts > 3 {
            sqlx::query("DELETE FROM recovery_otps WHERE etablissement_id = $1")
                .bind(etablissement_id)
                .execute(&self.pool)
                .await?;

            return Ok(RecoveryVerifyResponse {
                success: false,
                message: "Trop de tentatives. Veuillez relancer la récupération.".to_string(),
                data: None,
            });
        }

        // ✅ Mettre à jour le compteur
        sqlx::query(
            "UPDATE recovery_otps SET attempts = $1 WHERE etablissement_id = $2"
        )
        .bind(attempts)
        .bind(etablissement_id)
        .execute(&self.pool)
        .await?;

        // ✅ Vérifier l'OTP
        if stored_otp != otp {
            sqlx::query(
                r#"
                INSERT INTO recovery_attempts (
                    etablissement_id, ip_address, status, created_at
                ) VALUES ($1, $2, 'FAILED_OTP', NOW())
                "#
            )
            .bind(etablissement_id)
            .bind(client_ip)
            .execute(&self.pool)
            .await?;

            return Ok(RecoveryVerifyResponse {
                success: false,
                message: format!("Code invalide. Il vous reste {} tentative(s)", 3 - attempts),
                data: None,
            });
        }

        // ✅ OTP VALIDE
        sqlx::query(
            r#"
            INSERT INTO recovery_attempts (
                etablissement_id, ip_address, status, created_at
            ) VALUES ($1, $2, 'OTP_VERIFIED', NOW())
            "#
        )
        .bind(etablissement_id)
        .bind(client_ip)
        .execute(&self.pool)
        .await?;

        // ✅ Récupérer les données
        let etablissement_row = sqlx::query(
            r#"
            SELECT 
                id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
                registre_commerciale, type_etablissement, statut_juridique,
                pays, region, ville, commune, quartier, adresse, code_postal,
                telephone_principal, telephone_secondaire, email, site_web,
                annee_scolaire_debut, annee_scolaire_fin, statut,
                date_creation, date_modification
            FROM Etablissement 
            WHERE id_etablissement = $1
            "#
        )
        .bind(etablissement_id)
        .fetch_one(&self.pool)
        .await?;

        // ✅ Construire l'objet JSON
        let etablissement_json = json!({
            "id_etablissement": etablissement_row.get::<String, _>("id_etablissement"),
            "nom": etablissement_row.get::<String, _>("nom"),
            "sigle": etablissement_row.get::<Option<String>, _>("sigle"),
            "numero_agrement": etablissement_row.get::<String, _>("numero_agrement"),
            "numero_fiscal": etablissement_row.get::<String, _>("numero_fiscal"),
            "registre_commerciale": etablissement_row.get::<Option<String>, _>("registre_commerciale"),
            "type_etablissement": etablissement_row.get::<String, _>("type_etablissement"),
            "statut_juridique": etablissement_row.get::<String, _>("statut_juridique"),
            "pays": etablissement_row.get::<String, _>("pays"),
            "region": etablissement_row.get::<String, _>("region"),
            "ville": etablissement_row.get::<String, _>("ville"),
            "commune": etablissement_row.get::<Option<String>, _>("commune"),
            "quartier": etablissement_row.get::<Option<String>, _>("quartier"),
            "adresse": etablissement_row.get::<String, _>("adresse"),
            "code_postal": etablissement_row.get::<Option<String>, _>("code_postal"),
            "telephone_principal": etablissement_row.get::<String, _>("telephone_principal"),
            "telephone_secondaire": etablissement_row.get::<Option<String>, _>("telephone_secondaire"),
            "email": etablissement_row.get::<Option<String>, _>("email"),
            "site_web": etablissement_row.get::<Option<String>, _>("site_web"),
            "annee_scolaire_debut": etablissement_row.get::<String, _>("annee_scolaire_debut"),
            "annee_scolaire_fin": etablissement_row.get::<String, _>("annee_scolaire_fin"),
            "statut": etablissement_row.get::<String, _>("statut"),
            "date_creation": etablissement_row.get::<String, _>("date_creation"),
            "date_modification": etablissement_row.get::<Option<String>, _>("date_modification"),
        });

        // ✅ Licence
        let licence_row = sqlx::query(
            r#"
            SELECT 
                licence_id, licence_key, id_etablissement,
                type_licence, statut, date_expiration,
                activations_max, activations_utilisees,
                duree, created_at, updated_at
            FROM licences
            WHERE id_etablissement = $1 AND statut = 'ACTIVE'
            LIMIT 1
            "#
        )
        .bind(etablissement_id)
        .fetch_optional(&self.pool)
        .await?;

        let licence_json = if let Some(row) = licence_row {
            json!({
                "licence_id": row.get::<String, _>("licence_id"),
                "licence_key": row.get::<String, _>("licence_key"),
                "id_etablissement": row.get::<String, _>("id_etablissement"),
                "type_licence": row.get::<String, _>("type_licence"),
                "statut": row.get::<String, _>("statut"),
                "date_expiration": row.get::<String, _>("date_expiration"),
                "activations_max": row.get::<i32, _>("activations_max"),
                "activations_utilisees": row.get::<i32, _>("activations_utilisees"),
                "duree": row.get::<String, _>("duree"),
                "created_at": row.get::<String, _>("created_at"),
                "updated_at": row.get::<Option<String>, _>("updated_at"),
            })
        } else {
            json!({})
        };

        // ✅ Configuration
        let config_row = sqlx::query(
            r#"
            SELECT 
                config_id, id_etablissement, sync_auto, reseau_sync,
                limite_bande_passante, resolution_conflits, intervalle_sync,
                derniere_sync, prochaine_sync, created_at, updated_at
            FROM configuration_sync
            WHERE id_etablissement = $1
            "#
        )
        .bind(etablissement_id)
        .fetch_optional(&self.pool)
        .await?;

        let config_json = if let Some(row) = config_row {
            json!({
                "config_id": row.get::<String, _>("config_id"),
                "id_etablissement": row.get::<String, _>("id_etablissement"),
                "sync_auto": row.get::<i32, _>("sync_auto"),
                "reseau_sync": row.get::<String, _>("reseau_sync"),
                "limite_bande_passante": row.get::<Option<i32>, _>("limite_bande_passante"),
                "resolution_conflits": row.get::<String, _>("resolution_conflits"),
                "intervalle_sync": row.get::<i32, _>("intervalle_sync"),
                "derniere_sync": row.get::<Option<String>, _>("derniere_sync"),
                "prochaine_sync": row.get::<Option<String>, _>("prochaine_sync"),
                "created_at": row.get::<String, _>("created_at"),
                "updated_at": row.get::<String, _>("updated_at"),
            })
        } else {
            json!({})
        };

        // ✅ IP autorisées
        let allowed_ips: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT ip_address FROM licence_allowed_ips
            WHERE licence_id = (
                SELECT licence_id FROM licences 
                WHERE id_etablissement = $1 AND statut = 'ACTIVE'
                LIMIT 1
            )
            "#
        )
        .bind(etablissement_id)
        .fetch_all(&self.pool)
        .await?;

        // ✅ Récupérer le secret 2FA (si présent)
        let secret_2fa: Option<String> = sqlx::query_scalar(
            r#"
            SELECT secret_2fa FROM licences
            WHERE id_etablissement = $1 AND statut = 'ACTIVE'
            LIMIT 1
            "#
        )
        .bind(etablissement_id)
        .fetch_optional(&self.pool)
        .await?;

        // ✅ Récupérer le fingerprint (si présent)
        let device_fingerprint: Option<String> = sqlx::query_scalar(
            r#"
            SELECT fingerprint FROM licences
            WHERE id_etablissement = $1 AND statut = 'ACTIVE'
            LIMIT 1
            "#
        )
        .bind(etablissement_id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(RecoveryVerifyResponse {
            success: true,
            message: "Code vérifié avec succès".to_string(),
            data: Some(RecoveryData {
                etablissement: etablissement_json,
                licence: licence_json,
                configuration: config_json,
                secret_2fa,
                device_fingerprint,
                allowed_ips,
            }),
        })
    }

    // ================================================================
    // COMPLÉTER LA RÉCUPÉRATION
    // ================================================================

    pub async fn complete_recovery(
        &self,
        etablissement_id: &str,
        otp: &str,
        device_info: &RecoveryDeviceInfo,
        client_ip: &str,
    ) -> Result<RecoveryVerifyResponse> {
        // ✅ Vérifier l'OTP (réutilise la même logique)
        let verify_response = self.verify_otp(etablissement_id, otp, client_ip).await?;

        if !verify_response.success {
            return Ok(verify_response);
        }

        // ✅ Supprimer l'OTP (utilisé)
        sqlx::query("DELETE FROM recovery_otps WHERE etablissement_id = $1")
            .bind(etablissement_id)
            .execute(&self.pool)
            .await?;

        // ✅ Journaliser la restauration complète
        sqlx::query(
            r#"
            INSERT INTO recovery_logs (
                etablissement_id, device_id, ip_address, status, message, created_at
            ) VALUES ($1, $2, $3, 'COMPLETED', $4, NOW())
            "#
        )
        .bind(etablissement_id)
        .bind(&device_info.device_id)
        .bind(client_ip)
        .bind(format!("Restauration complète depuis {}", device_info.device_name))
        .execute(&self.pool)
        .await?;

        info!("✅ Récupération complétée pour {}", etablissement_id);

        Ok(verify_response)
    }
}