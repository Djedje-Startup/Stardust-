// src/api/licence.rs - VERSION COMPLÈTE AVEC CHIFFREMENT (CORRIGÉ)

use actix_web::{web, HttpResponse, Responder, HttpRequest};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgPool, Row};
use chrono::{Utc, Duration};
use uuid::Uuid;
use log::{info, error, warn}; 
use std::sync::Arc;

use crate::models::licence::{ActivationRequest, ActivationResponse, LicenseDetails};
use crate::crypto::ed25519::LicenseSigner;
use crate::crypto::{CryptoKeyManager, SmartEncryption, DataSensitivity};
use crate::utils::ip::{cidr_contains_ip, is_ip_allowed};

// ================================================================
// REQUÊTES
// ================================================================

#[derive(Debug, Deserialize)]
pub struct ActiverLicenceRequest {
    pub licence_key: String,
    pub appareil_info: ActivationRequest,
}

#[derive(Debug, Deserialize)]
pub struct UpdateLicenceStatusRequest {
    pub licence_key: String,
    pub statut: String,
    pub date_expiration: Option<String>,
}

// ================================================================
// REQUÊTE CHIFFRÉE POUR LA SYNC LICENCE
// ================================================================

#[derive(Debug, Deserialize)]
pub struct SyncLicenceEncryptedRequest {
    pub licence_key: Vec<u8>,           // 🔐 CHIFFRÉ
    pub statut: Vec<u8>,                // 🔐 CHIFFRÉ
    pub date_expiration: Option<Vec<u8>>, // 🔐 CHIFFRÉ
    pub id_etablissement: Option<Vec<u8>>, // 🔐 CHIFFRÉ
    pub type_licence: Vec<u8>,          // 🔐 CHIFFRÉ
    pub duree: Vec<u8>,                 // 🔐 CHIFFRÉ
}

#[derive(Debug, Deserialize)]
pub struct SyncLicenceRequest {
    pub licence_key: String,
    pub statut: String,
    pub date_expiration: Option<String>,
    pub id_etablissement: Option<String>,
    pub type_licence: String,
    pub duree: String,
}

impl SyncLicenceEncryptedRequest {
    pub fn decrypt(&self, key: &[u8]) -> Result<SyncLicenceRequest, Box<dyn std::error::Error>> {
        let (licence_key, _) = SmartEncryption::decrypt_smart(&self.licence_key, key)?;
        let licence_key = String::from_utf8(licence_key)?;
        
        let (statut, _) = SmartEncryption::decrypt_smart(&self.statut, key)?;
        let statut = String::from_utf8(statut)?;
        
        let date_expiration = if let Some(ref d) = self.date_expiration {
            let (dec, _) = SmartEncryption::decrypt_smart(d, key)?;
            Some(String::from_utf8(dec)?)
        } else { None };
        
        let id_etablissement = if let Some(ref d) = self.id_etablissement {
            let (dec, _) = SmartEncryption::decrypt_smart(d, key)?;
            Some(String::from_utf8(dec)?)
        } else { None };
        
        let (type_licence, _) = SmartEncryption::decrypt_smart(&self.type_licence, key)?;
        let type_licence = String::from_utf8(type_licence)?;
        
        let (duree, _) = SmartEncryption::decrypt_smart(&self.duree, key)?;
        let duree = String::from_utf8(duree)?;
        
        Ok(SyncLicenceRequest {
            licence_key,
            statut,
            date_expiration,
            id_etablissement,
            type_licence,
            duree,
        })
    }
}

// ================================================================
// REQUÊTE POUR LA VALIDATION DE CHALLENGE
// ================================================================

#[derive(Debug, Deserialize)]
pub struct ValidateChallengeRequest {
    pub challenge: String,
    pub licence_key: String,
    pub device_id: String,
}

// ================================================================
// RÉPONSES
// ================================================================

#[derive(Debug, Serialize)]
pub struct LicenceStatusResponse {
    pub statut: String,
    pub date_expiration: Option<String>,
    pub jours_restants: Option<i64>,
    pub est_actif: bool,
    pub est_suspendu: bool,
    pub est_expire: bool,
    pub est_en_grace_period: bool,
    pub grace_period_restante: Option<i64>,
    pub message: String,
    pub plan: Option<String>,
    pub duree: Option<String>,
    pub activations_utilisees: Option<i32>,
}

// ================================================================
// ENDPOINTS
// ================================================================

/// ✅ Vérifier le statut d'une licence
pub async fn get_statut(
    path: web::Path<String>,
    pool: web::Data<PgPool>,
    _key_manager: web::Data<CryptoKeyManager>,
) -> impl Responder {
    let licence_key = path.into_inner();
    
    info!("🔍 Vérification statut licence: {}", licence_key);
    
    let row = sqlx::query(
        r#"
        SELECT 
            l.licence_id,
            l.licence_key,
            l.id_etablissement,
            l.statut,
            l.date_expiration,
            l.duree,
            l.activations_utilisees,
            l.type_licence,
            COALESCE(c.grace_period_days, 7) as grace_period
        FROM licences l
        LEFT JOIN configuration_paiement c ON c.id_etablissement = l.id_etablissement
        WHERE l.licence_key = $1
        "#
    )
    .bind(&licence_key)
    .fetch_optional(&**pool)
    .await;

    match row {
        Ok(Some(row)) => {
            let statut: String = row.get("statut");
            let date_expiration: chrono::DateTime<chrono::Utc> = row.get("date_expiration");
            let type_licence: Option<String> = row.get("type_licence");
            
            let now = Utc::now();
            let jours_restants = (date_expiration - now).num_days();
            let est_expire = jours_restants < 0;
            
            let statut_final = if est_expire {
                "EXPIRED"
            } else {
                &statut
            };
            
            let plan = type_licence.clone().unwrap_or_else(|| "EDUCATION".to_string());
            
            HttpResponse::Ok().json(json!({
                "success": true,
                "data": {
                    "statut": statut_final,
                    "date_expiration": date_expiration.to_rfc3339(),
                    "jours_restants": jours_restants,
                    "est_actif": statut_final == "ACTIVE" && jours_restants > 0,
                    "est_suspendu": statut == "SUSPENDED",
                    "est_expire": statut_final == "EXPIRED",
                    "est_en_grace_period": false,
                    "grace_period_restante": None::<i64>,
                    "plan": plan,
                    "duree": row.get::<Option<String>, _>("duree"),
                    "activations_utilisees": row.get::<Option<i32>, _>("activations_utilisees"),
                    "message": match statut_final {
                        "ACTIVE" => format!("✅ Licence active - {} jours restants", jours_restants),
                        "EXPIRED" => "❌ Licence expirée".to_string(),
                        "SUSPENDED" => "⛔ Licence suspendue".to_string(),
                        _ => "Statut inconnu".to_string(),
                    }
                }
            }))
        }
        Ok(None) => {
            HttpResponse::NotFound().json(json!({
                "success": false,
                "error": "Licence non trouvée"
            }))
        }
        Err(e) => {
            error!("❌ Erreur vérification licence: {}", e);
            HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }))
        }
    }
}

/// ✅ Activer une licence (activation d'appareil) AVEC SÉCURITÉS + IP RESTRICT + CIDR
pub async fn activer(
    req: web::Json<ActiverLicenceRequest>,
    req_http: HttpRequest,
    pool: web::Data<PgPool>,
    _key_manager: web::Data<CryptoKeyManager>,
) -> impl Responder {
    info!("🔑 Activation licence: {}", req.licence_key);
    
    // 1. Récupérer la licence avec TOUS les champs
    let row = sqlx::query(
        r#"
        SELECT 
            licence_id, statut, date_expiration, activations_utilisees,
            hw_lock, two_fa, secret_2fa, ip_restrict, fingerprint, sec_score,
            type_licence
        FROM licences
        WHERE licence_key = $1
        "#
    )
    .bind(&req.licence_key)
    .fetch_optional(&**pool)
    .await;

    let (licence_id, statut, date_expiration, activations_utilisees,
         hw_lock, two_fa, secret_2fa, ip_restrict, stored_fingerprint, sec_score, type_licence) = match row {
        Ok(Some(r)) => {
            (
                r.get::<String, _>("licence_id"),
                r.get::<String, _>("statut"),
                r.get::<chrono::DateTime<chrono::Utc>, _>("date_expiration"),
                r.get::<i32, _>("activations_utilisees"),
                r.get::<i32, _>("hw_lock"),
                r.get::<i32, _>("two_fa"),
                r.get::<Option<String>, _>("secret_2fa"),
                r.get::<i32, _>("ip_restrict"),
                r.get::<Option<String>, _>("fingerprint"),
                r.get::<i32, _>("sec_score"),
                r.get::<Option<String>, _>("type_licence"),
            )
        }
        Ok(None) => {
            return HttpResponse::NotFound().json(json!({
                "success": false,
                "error": "Licence non trouvée"
            }))
        }
        Err(e) => {
            error!("❌ Erreur vérification licence: {}", e);
            return HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }))
        }
    };

    // 2. Vérifier que la licence est active
    if statut != "ACTIVE" {
        return HttpResponse::BadRequest().json(json!({
            "success": false,
            "error": format!("Licence non active (statut: {})", statut)
        }))
    }

    // 3. Vérifier que la licence n'est pas expirée
    if date_expiration < Utc::now() {
        return HttpResponse::BadRequest().json(json!({
            "success": false,
            "error": "Licence expirée"
        }))
    }

    // ================================================================
    // ✅ 4. VÉRIFICATIONS DE SÉCURITÉ
    // ================================================================

    // ✅ 4a. HW LOCK - Vérifier le fingerprint
    if hw_lock == 1 {
        let device_fingerprint = &req.appareil_info.identifiant_unique;
        
        if let Some(ref stored_fp) = stored_fingerprint {
            if !stored_fp.is_empty() && stored_fp != device_fingerprint {
                warn!("⛔ HW Lock échec: fingerprint mismatch");
                return HttpResponse::Forbidden().json(json!({
                    "success": false,
                    "error": "HW Lock - Appareil non autorisé"
                }));
            }
        }
        info!("✅ HW Lock vérifié avec succès");
    }

    // ✅ 4b. 2FA - Vérification TOTP
    if two_fa == 1 {
        let secret = match secret_2fa {
            Some(s) => s,
            None => {
                error!("❌ 2FA activée mais pas de secret configuré");
                return HttpResponse::InternalServerError().json(json!({
                    "success": false,
                    "error": "Erreur de configuration 2FA"
                }));
            }
        };

        let code = match &req.appareil_info.code_totp {
            Some(c) => c,
            None => {
                warn!("⛔ Code TOTP manquant pour la 2FA");
                return HttpResponse::BadRequest().json(json!({
                    "success": false,
                    "error": "Code 2FA requis"
                }));
            }
        };

        match verify_totp(&secret, code) {
            Ok(true) => {
                info!("✅ Code TOTP valide");
            }
            Ok(false) => {
                warn!("⛔ Code TOTP invalide");
                return HttpResponse::Unauthorized().json(json!({
                    "success": false,
                    "error": "Code 2FA invalide"
                }));
            }
            Err(e) => {
                error!("❌ Erreur vérification TOTP: {}", e);
                return HttpResponse::InternalServerError().json(json!({
                    "success": false,
                    "error": "Erreur de vérification 2FA"
                }));
            }
        }
    }

    // ✅ 4c. IP RESTRICT - Vérifier l'IP du client (AVEC SUPPORT CIDR)
    if ip_restrict == 1 {
        let client_ip = req_http
            .connection_info()
            .realip_remote_addr()
            .unwrap_or("0.0.0.0")
            .to_string();
        
        info!("🌐 IP Restrict activée - Vérification IP: {}", client_ip);
        
        let allowed_entries: Vec<String> = sqlx::query_scalar(
            r#"
            SELECT ip_address FROM licence_allowed_ips
            WHERE licence_id = $1
            "#
        )
        .bind(&licence_id)
        .fetch_all(&**pool)
        .await
        .unwrap_or_default();
        
        let is_allowed = is_ip_allowed(&client_ip, &allowed_entries);
        
        if !is_allowed {
            warn!("⛔ IP non autorisée: {} pour licence {}", client_ip, req.licence_key);
            return HttpResponse::Forbidden().json(json!({
                "success": false,
                "error": "IP non autorisée - Contactez l'administrateur"
            }));
        }
        
        info!("✅ IP autorisée: {}", client_ip);
    }

    // 5. Créer l'activation
    let activation_id = Uuid::new_v4();
    let now = Utc::now();

    let result = sqlx::query(
        r#"
        INSERT INTO activations_appareils (
            activation_id, licence_id, id_etablissement,
            nom_appareil, identifiant_unique, adresse_mac,
            statut, date_activation, date_derniere_verification,
            metadata
        ) VALUES ($1, $2, $3, $4, $5, $6, 'ACTIVE', $7, $8, $9)
        "#
    )
    .bind(activation_id)
    .bind(&licence_id)
    .bind(&req.appareil_info.licence_key)
    .bind(&req.appareil_info.nom_appareil)
    .bind(&req.appareil_info.identifiant_unique)
    .bind(&req.appareil_info.adresse_mac)
    .bind(now)
    .bind(now)
    .bind(&req.appareil_info.metadata)
    .execute(&**pool)
    .await;

    match result {
        Ok(_) => {
            // 6. Incrémenter le compteur
            let _ = sqlx::query(
                r#"
                UPDATE licences
                SET activations_utilisees = activations_utilisees + 1,
                    updated_at = NOW()
                WHERE licence_id = $1
                "#
            )
            .bind(&licence_id)
            .execute(&**pool)
            .await;

            // 7. Si HW Lock activé et pas de fingerprint, stocker le fingerprint
            if hw_lock == 1 && stored_fingerprint.is_none() {
                let _ = sqlx::query(
                    r#"
                    UPDATE licences
                    SET fingerprint = $1,
                        updated_at = NOW()
                    WHERE licence_id = $2
                    "#
                )
                .bind(&req.appareil_info.identifiant_unique)
                .bind(&licence_id)
                .execute(&**pool)
                .await;
                info!("🔒 HW Lock: fingerprint enregistré");
            }

            let plan = type_licence.clone().unwrap_or_else(|| "EDUCATION".to_string());
            let is_trial = plan == "TRIAL" || plan == "Basic";
            
            info!("✅ Appareil activé: {}", req.appareil_info.nom_appareil);
            info!("✅ Plan: {}", plan);

            HttpResponse::Ok().json(json!({
                "success": true,
                "message": "Activation réussie",
                "activation_id": activation_id.to_string(),
                "licence_details": {
                    "plan": plan,
                    "expires_at": date_expiration.to_rfc3339(),
                    "days_remaining": (date_expiration - Utc::now()).num_days(),
                    "max_installations": 5,
                    "used_installations": (activations_utilisees + 1) as u32,
                    "is_trial": is_trial,
                    "sec_score": sec_score,
                    "hw_lock": hw_lock == 1,
                    "two_fa": two_fa == 1,
                    "ip_restrict": ip_restrict == 1,
                }
            }))
        }
        Err(e) => {
            error!("❌ Erreur activation: {}", e);
            HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }))
        }
    }
}

// ================================================================
// FONCTION DE VÉRIFICATION TOTP
// ================================================================

pub fn verify_totp(secret: &str, code: &str) -> Result<bool, Box<dyn std::error::Error>> {
    use totp_rs::{TOTP, Algorithm, Secret};
    
    let secret_bytes = Secret::Encoded(secret.to_string()).to_bytes()?;
    
    let totp = TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        secret_bytes,
    )?;

    Ok(totp.check_current(code)?)
}

// ================================================================
// ENDPOINTS POUR LA SYNCHRONISATION
// ================================================================

/// ✅ Mettre à jour le statut d'une licence (appelé par Surya)
pub async fn update_licence_status(
    req: web::Json<UpdateLicenceStatusRequest>,
    pool: web::Data<PgPool>,
) -> impl Responder {
    info!("📝 Mise à jour statut licence: {} -> {}", req.licence_key, req.statut);
    
    let exists = match sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM licences WHERE licence_key = $1)"
    )
    .bind(&req.licence_key)
    .fetch_one(&**pool)
    .await {
        Ok(exists) => exists,
        Err(e) => {
            error!("❌ Erreur vérification licence: {}", e);
            return HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }));
        }
    };

    if !exists {
        return HttpResponse::NotFound().json(json!({
            "success": false,
            "error": "Licence non trouvée"
        }));
    }

    let now = Utc::now().to_rfc3339();
    
    let result = if let Some(date_expiration) = &req.date_expiration {
        sqlx::query(
            r#"
            UPDATE licences
            SET statut = $1,
                date_expiration = $2,
                updated_at = $3,
                synced = 1,
                sync_date = $4
            WHERE licence_key = $5
            "#
        )
        .bind(&req.statut)
        .bind(date_expiration)
        .bind(&now)
        .bind(&now)
        .bind(&req.licence_key)
        .execute(&**pool)
        .await
    } else {
        sqlx::query(
            r#"
            UPDATE licences
            SET statut = $1,
                updated_at = $2,
                synced = 1,
                sync_date = $3
            WHERE licence_key = $4
            "#
        )
        .bind(&req.statut)
        .bind(&now)
        .bind(&now)
        .bind(&req.licence_key)
        .execute(&**pool)
        .await
    };

    match result {
        Ok(_) => {
            let _ = sqlx::query(
                r#"
                INSERT INTO evenements_licence (
                    id_etablissement, licence_id, type_event, message, source
                ) 
                SELECT 
                    id_etablissement, licence_id, 'REACTIVATION', 
                    $1, 'API_SURYA'
                FROM licences
                WHERE licence_key = $2
                "#
            )
            .bind(format!("Statut changé vers {}", req.statut))
            .bind(&req.licence_key)
            .execute(&**pool)
            .await;

            info!("✅ Statut licence mis à jour: {}", req.licence_key);
            
            HttpResponse::Ok().json(json!({
                "success": true,
                "message": "Statut mis à jour avec succès",
                "licence_key": req.licence_key,
                "statut": req.statut
            }))
        }
        Err(e) => {
            error!("❌ Erreur mise à jour statut: {}", e);
            HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }))
        }
    }
}

/// ✅ Synchroniser une licence complète (Surya → Stardust) - CHIFFRÉ
pub async fn sync_licence(
    req: web::Json<SyncLicenceEncryptedRequest>,
    pool: web::Data<PgPool>,
    key_manager: web::Data<CryptoKeyManager>,
) -> impl Responder {
    info!("📥 Synchronisation licence chiffrée depuis Surya");
    
    // ✅ 1. Déchiffrer les données
    let key = key_manager.get_current_key();
    let decrypted = match req.decrypt(&key.key) {
        Ok(d) => d,
        Err(e) => {
            error!("❌ Erreur déchiffrement licence: {}", e);
            return HttpResponse::BadRequest().json(json!({
                "success": false,
                "error": format!("Erreur déchiffrement: {}", e)
            }));
        }
    };
    
    let licence_key = decrypted.licence_key;
    let statut = decrypted.statut;
    let date_expiration = decrypted.date_expiration;
    let id_etablissement = decrypted.id_etablissement;
    let type_licence = decrypted.type_licence;
    let duree = decrypted.duree;

    let exists = match sqlx::query_scalar::<_, bool>(
        "SELECT EXISTS(SELECT 1 FROM licences WHERE licence_key = $1)"
    )
    .bind(&licence_key)
    .fetch_one(&**pool)
    .await {
        Ok(exists) => exists,
        Err(e) => {
            error!("❌ Erreur vérification licence: {}", e);
            return HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }));
        }
    };

    let now = Utc::now().to_rfc3339();

    if exists {
        let mut query = String::from(
            "UPDATE licences SET statut = $1, updated_at = $2, synced = 1, sync_date = $3"
        );
        let mut params: Vec<String> = vec![statut.clone(), now.clone(), now.clone()];
        let mut param_count = 4;

        if let Some(exp) = date_expiration {
            query.push_str(&format!(", date_expiration = ${}", param_count));
            params.push(exp);
            param_count += 1;
        }

        if let Some(etab) = id_etablissement {
            query.push_str(&format!(", id_etablissement = ${}", param_count));
            params.push(etab);
            param_count += 1;
        }

        query.push_str(&format!(", type_licence = ${}", param_count));
        params.push(type_licence);
        param_count += 1;

        query.push_str(&format!(", duree = ${}", param_count));
        params.push(duree);

        query.push_str(&format!(" WHERE licence_key = ${}", param_count + 1));
        params.push(licence_key.clone());

        let mut query_builder = sqlx::query(&query);
        for param in params {
            query_builder = query_builder.bind(param);
        }

        if let Err(e) = query_builder.execute(&**pool).await {
            error!("❌ Erreur mise à jour licence: {}", e);
            return HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }));
        }
    } else {
        if let Err(e) = sqlx::query(
            r#"
            INSERT INTO licences (
                licence_id, licence_key, id_etablissement,
                type_licence, statut, date_expiration,
                activations_max, activations_utilisees,
                duree,
                created_at, updated_at, synced, sync_date
            ) VALUES (gen_random_uuid(), $1, $2, $3, $4, $5, 5, 0, $6, $7, $8, 1, $9)
            "#
        )
        .bind(&licence_key)
        .bind(id_etablissement.unwrap_or_else(|| "unknown".to_string()))
        .bind(&type_licence)
        .bind(&statut)
        .bind(date_expiration.unwrap_or_else(|| Utc::now().to_rfc3339()))
        .bind(&duree)
        .bind(&now)
        .bind(&now)
        .bind(&now)
        .execute(&**pool)
        .await {
            error!("❌ Erreur insertion licence: {}", e);
            return HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }));
        }
    }

    info!("✅ Licence synchronisée (chiffrée): {}", licence_key);
    
    HttpResponse::Ok().json(json!({
        "success": true,
        "message": "Licence synchronisée",
        "licence_key": licence_key
    }))
}

// ================================================================
// VALIDATION DE CHALLENGE AVEC TTL (5 minutes) - CORRIGÉ
// ================================================================

/// ✅ Valide un challenge avec TTL (5 minutes) + source
pub async fn validate_challenge(
    req: web::Json<ValidateChallengeRequest>,
    pool: web::Data<PgPool>,
) -> impl Responder {
    info!("🔍 Validation challenge: {}", req.challenge);
    
    // 1. Vérifier si le challenge existe déjà
    let row = sqlx::query(
        r#"
        SELECT expires_at FROM used_challenges WHERE challenge = $1
        "#
    )
    .bind(&req.challenge)
    .fetch_optional(&**pool)
    .await;
    
    match row {
        Ok(Some(row)) => {
            let expires_at: chrono::DateTime<chrono::Utc> = row.get("expires_at");
            
            if expires_at > Utc::now() {
                let remaining = (expires_at - Utc::now()).num_seconds();
                warn!("⛔ Challenge déjà utilisé (expire dans {}s)", remaining);
                return HttpResponse::BadRequest().json(json!({
                    "valid": false,
                    "message": format!("Challenge déjà utilisé (expire dans {}s)", remaining)
                }));
            }
            
            info!("🔄 Challenge expiré, suppression: {}", req.challenge);
            let _ = sqlx::query(
                "DELETE FROM used_challenges WHERE challenge = $1"
            )
            .bind(&req.challenge)
            .execute(&**pool)
            .await;
        }
        Ok(None) => {
            info!("✅ Challenge n'existe pas, validation possible");
        }
        Err(e) => {
            error!("❌ Erreur vérification challenge: {}", e);
            return HttpResponse::InternalServerError().json(json!({
                "valid": false,
                "error": format!("Erreur: {}", e)
            }));
        }
    }
    
    // ✅ 2. Récupérer le licence_id (UUID) à partir de la licence_key (TEXT)
    // On utilise le cast SQL pour éviter les problèmes de type
    let licence_id: Option<Uuid> = match sqlx::query_scalar(
        "SELECT licence_id FROM licences WHERE licence_key = $1"
    )
    .bind(&req.licence_key)
    .fetch_optional(&**pool)
    .await {
        Ok(Some(uuid)) => {
            info!("✅ Licence trouvée: {} -> {}", req.licence_key, uuid);
            Some(uuid)
        }
        Ok(None) => {
            error!("❌ Licence non trouvée: {}", req.licence_key);
            return HttpResponse::NotFound().json(json!({
                "valid": false,
                "error": format!("Licence non trouvée: {}", req.licence_key)
            }));
        }
        Err(e) => {
            error!("❌ Erreur recherche licence: {}", e);
            return HttpResponse::InternalServerError().json(json!({
                "valid": false,
                "error": format!("Erreur: {}", e)
            }));
        }
    };

    let expires_at = Utc::now() + Duration::minutes(5);
    
    // ✅ 3. Insérer avec le licence_id (UUID) et non la licence_key (TEXT)
    match sqlx::query(
        r#"
        INSERT INTO used_challenges (challenge, licence_id, device_id, expires_at, source)
        VALUES ($1, $2, $3, $4, 'surya')
        "#
    )
    .bind(&req.challenge)
    .bind(&licence_id)  // ✅ UUID, pas String
    .bind(&req.device_id)
    .bind(expires_at)
    .execute(&**pool)
    .await {
        Ok(_) => {
            info!("✅ Challenge validé et marqué utilisé (expire dans 5 min): {}", req.challenge);
            HttpResponse::Ok().json(json!({
                "valid": true,
                "message": "Challenge validé avec succès",
                "expires_at": expires_at.to_rfc3339()
            }))
        }
        Err(e) => {
            error!("❌ Erreur insertion challenge: {}", e);
            HttpResponse::InternalServerError().json(json!({
                "valid": false,
                "error": format!("Erreur: {}", e)
            }))
        }
    }
}