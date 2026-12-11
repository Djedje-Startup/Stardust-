// src/services/otp_service.rs
use rand::Rng;
use chrono::{Utc, Duration};
use sqlx::{PgPool, Row};
use anyhow::Result;

pub struct OtpService {
    pool: PgPool,
}

impl OtpService {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    /// ✅ Génère un OTP à 6 chiffres
    pub fn generate_otp() -> String {
        format!("{:06}", rand::thread_rng().gen_range(100000..999999))
    }

    /// ✅ Stocke l'OTP en base avec TTL 5 minutes
    pub async fn store_otp(
        &self,
        etablissement_id: &str,
        otp: &str,
    ) -> Result<()> {
        let expires_at = Utc::now() + Duration::minutes(5);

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
        .bind(etablissement_id)
        .bind(otp)
        .bind(expires_at)
        .execute(&self.pool)
        .await?;

        Ok(())
    }

    /// ✅ Vérifie un OTP
    pub async fn verify_otp(
        &self,
        etablissement_id: &str,
        otp: &str,
        client_ip: &str,
    ) -> Result<bool> {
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
            None => return Ok(false),
        };

        // ✅ Vérifier le TTL
        if expires_at < Utc::now() {
            sqlx::query("DELETE FROM recovery_otps WHERE etablissement_id = $1")
                .bind(etablissement_id)
                .execute(&self.pool)
                .await?;
            return Ok(false);
        }

        // ✅ Vérifier les tentatives
        attempts += 1;
        if attempts > 3 {
            sqlx::query("DELETE FROM recovery_otps WHERE etablissement_id = $1")
                .bind(etablissement_id)
                .execute(&self.pool)
                .await?;

            // Journaliser la tentative
            sqlx::query(
                r#"
                INSERT INTO recovery_attempts (
                    etablissement_id, ip_address, status, created_at
                ) VALUES ($1, $2, 'MAX_ATTEMPTS', NOW())
                "#
            )
            .bind(etablissement_id)
            .bind(client_ip)
            .execute(&self.pool)
            .await?;

            return Ok(false);
        }

        // ✅ Mettre à jour le compteur
        sqlx::query(
            "UPDATE recovery_otps SET attempts = $1 WHERE etablissement_id = $2"
        )
        .bind(attempts)
        .bind(etablissement_id)
        .execute(&self.pool)
        .await?;

        // ✅ Vérifier le code
        if stored_otp != otp {
            return Ok(false);
        }

        // ✅ OTP valide
        sqlx::query("DELETE FROM recovery_otps WHERE etablissement_id = $1")
            .bind(etablissement_id)
            .execute(&self.pool)
            .await?;

        Ok(true)
    }
}