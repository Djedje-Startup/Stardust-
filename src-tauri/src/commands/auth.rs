// src/commands/auth.rs
//! Authentification et gestion des comptes admin Stardust (local, SQLite).
//!
//! Modèle de rôles :
//!   - superadmin    : accès total, seul rôle habilité à gérer les comptes.
//!   - admin         : clés d'activation (gestion), établissements/offres/
//!                     abonnements (lecture), dashboard.
//!   - receptionniste: dashboard (lecture), réactivation d'abonnement.
//!
//! ⚠️ Portée volontairement limitée : ces commandes vérifient le rôle de
//! l'utilisateur agissant (`acting_user_id`) en le relisant en base à chaque
//! appel — ce qui protège les actions d'administration des comptes
//! (création, blocage, changement de rôle). Les commandes métier existantes
//! (licences, abonnements, paiements, sync...) ne sont PAS transformées en
//! commandes "authentifiées" par ce chantier : c'est une application
//! desktop mono-poste où le frontend applique déjà le filtrage par rôle
//! (menus/actions visibles selon le rôle) ; blinder chaque commande côté
//! serveur serait un chantier de durcissement séparé, plus large.

use log::{error, info, warn};
use serde_json::{json, Value};
use sqlx::{Row, SqlitePool};
use tauri::command;

use crate::models::user::*;
use crate::utils::password::{generate_temp_password, hash_password, verify_password};

const DEFAULT_SUPERADMIN_EMAIL: &str = "ngapiclaudebaptiste@gmail.com";
const DEFAULT_SUPERADMIN_TEMP_PASSWORD: &str = "Stardust@Super2026!";

/// Crée le compte superadmin par défaut si la table `admin_users` est vide.
/// Appelé une fois au démarrage, après les migrations SQLite.
pub async fn ensure_default_superadmin(pool: &SqlitePool) {
    let count: i64 = match sqlx::query_scalar("SELECT COUNT(*) FROM admin_users")
        .fetch_one(pool)
        .await
    {
        Ok(c) => c,
        Err(e) => {
            error!("❌ Impossible de vérifier admin_users: {}", e);
            return;
        }
    };

    if count > 0 {
        return;
    }

    let hash = hash_password(DEFAULT_SUPERADMIN_TEMP_PASSWORD);
    let now = chrono::Utc::now().to_rfc3339();

    let result = sqlx::query(
        r#"
        INSERT INTO admin_users (
            name, email, password_hash, role, status,
            must_change_password, created_at, is_immutable, synced
        ) VALUES (?, ?, ?, 'superadmin', 'active', 1, ?, 1, 0)
        "#,
    )
    .bind("Super Admin")
    .bind(DEFAULT_SUPERADMIN_EMAIL)
    .bind(&hash)
    .bind(&now)
    .execute(pool)
    .await;

    match result {
        Ok(_) => {
            info!("✅ Compte superadmin par défaut créé ({})", DEFAULT_SUPERADMIN_EMAIL);
            warn!(
                "🔐 Identifiants superadmin par défaut — email: {} / mot de passe temporaire: {} (réinitialisation obligatoire à la première connexion)",
                DEFAULT_SUPERADMIN_EMAIL, DEFAULT_SUPERADMIN_TEMP_PASSWORD
            );
        }
        Err(e) => error!("❌ Échec création du superadmin par défaut: {}", e),
    }
}

async fn fetch_role(pool: &SqlitePool, user_id: i64) -> Result<Option<(String, String)>, String> {
    let row = sqlx::query("SELECT role, status FROM admin_users WHERE id = ?")
        .bind(user_id)
        .fetch_optional(pool)
        .await
        .map_err(|e| e.to_string())?;

    Ok(row.map(|r| (r.get::<String, _>("role"), r.get::<String, _>("status"))))
}

/// Vérifie que l'utilisateur agissant existe, est actif, et a le rôle superadmin.
async fn require_superadmin(pool: &SqlitePool, acting_user_id: i64) -> Result<(), String> {
    match fetch_role(pool, acting_user_id).await? {
        Some((role, status)) if role == ROLE_SUPERADMIN && status == "active" => Ok(()),
        Some(_) => Err("Action réservée au superadmin.".to_string()),
        None => Err("Utilisateur agissant introuvable.".to_string()),
    }
}

// ================================================================
// LOGIN / MOT DE PASSE
// ================================================================

#[command]
pub async fn login(request: LoginRequest, pool: tauri::State<'_, SqlitePool>) -> Result<Value, String> {
    let email = request.email.trim().to_lowercase();

    let row = sqlx::query(
        "SELECT id, name, email, password_hash, role, status, must_change_password, created_at, last_login, is_immutable \
         FROM admin_users WHERE lower(email) = ?",
    )
    .bind(&email)
    .fetch_optional(pool.inner())
    .await
    .map_err(|e| e.to_string())?;

    let row = match row {
        Some(r) => r,
        None => {
            return Ok(json!({ "success": false, "error": "Email ou mot de passe incorrect." }));
        }
    };

    let password_hash: String = row.get("password_hash");
    if !verify_password(&request.password, &password_hash) {
        return Ok(json!({ "success": false, "error": "Email ou mot de passe incorrect." }));
    }

    let status: String = row.get("status");
    if status == "suspended" {
        return Ok(json!({
            "success": false,
            "error": "Ce compte a été bloqué. Contactez un superadmin."
        }));
    }

    let user_id: i64 = row.get("id");
    let now = chrono::Utc::now().to_rfc3339();
    sqlx::query("UPDATE admin_users SET last_login = ?, status = 'active' WHERE id = ?")
        .bind(&now)
        .bind(user_id)
        .execute(pool.inner())
        .await
        .map_err(|e| e.to_string())?;

    info!("🔑 Connexion réussie: {} ({})", row.get::<String, _>("email"), row.get::<String, _>("role"));

    Ok(json!({
        "success": true,
        "user": {
            "id": user_id,
            "name": row.get::<String, _>("name"),
            "email": row.get::<String, _>("email"),
            "role": row.get::<String, _>("role"),
            "status": "active",
            "must_change_password": row.get::<i64, _>("must_change_password") == 1,
            "is_immutable": row.get::<i64, _>("is_immutable") == 1,
        }
    }))
}

#[command]
pub async fn change_password(
    request: ChangePasswordRequest,
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    let row = sqlx::query("SELECT password_hash FROM admin_users WHERE id = ?")
        .bind(request.user_id)
        .fetch_optional(pool.inner())
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Utilisateur introuvable.".to_string())?;

    let current_hash: String = row.get("password_hash");
    if !verify_password(&request.current_password, &current_hash) {
        return Ok(json!({ "success": false, "error": "Mot de passe actuel incorrect." }));
    }

    if request.new_password.len() < 8 {
        return Ok(json!({
            "success": false,
            "error": "Le nouveau mot de passe doit contenir au moins 8 caractères."
        }));
    }

    let new_hash = hash_password(&request.new_password);
    sqlx::query("UPDATE admin_users SET password_hash = ?, must_change_password = 0 WHERE id = ?")
        .bind(&new_hash)
        .bind(request.user_id)
        .execute(pool.inner())
        .await
        .map_err(|e| e.to_string())?;

    info!("🔐 Mot de passe changé pour l'utilisateur #{}", request.user_id);

    Ok(json!({ "success": true, "message": "Mot de passe mis à jour." }))
}

// ================================================================
// GESTION DES COMPTES (superadmin uniquement)
// ================================================================

#[command]
pub async fn list_users(acting_user_id: i64, pool: tauri::State<'_, SqlitePool>) -> Result<Value, String> {
    require_superadmin(pool.inner(), acting_user_id).await?;

    let users = sqlx::query_as::<_, UserSafe>(
        "SELECT id, name, email, role, status, must_change_password, created_at, last_login, is_immutable \
         FROM admin_users ORDER BY created_at ASC",
    )
    .fetch_all(pool.inner())
    .await
    .map_err(|e| e.to_string())?;

    Ok(json!({ "success": true, "data": users }))
}

#[command]
pub async fn create_user(
    request: CreateUserRequest,
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    require_superadmin(pool.inner(), request.acting_user_id).await?;

    if !is_valid_role(&request.role) {
        return Ok(json!({ "success": false, "error": "Rôle invalide." }));
    }

    let name = request.name.trim();
    let email = request.email.trim().to_lowercase();
    if name.is_empty() || email.is_empty() {
        return Ok(json!({ "success": false, "error": "Nom et email sont obligatoires." }));
    }

    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admin_users WHERE lower(email) = ?")
        .bind(&email)
        .fetch_one(pool.inner())
        .await
        .map_err(|e| e.to_string())?;
    if exists > 0 {
        return Ok(json!({ "success": false, "error": "Un compte existe déjà avec cet email." }));
    }

    let temp_password = generate_temp_password();
    let hash = hash_password(&temp_password);
    let now = chrono::Utc::now().to_rfc3339();

    sqlx::query(
        r#"
        INSERT INTO admin_users (
            name, email, password_hash, role, status,
            must_change_password, created_at, is_immutable, created_by, synced
        ) VALUES (?, ?, ?, ?, 'active', 1, ?, 0, ?, 0)
        "#,
    )
    .bind(name)
    .bind(&email)
    .bind(&hash)
    .bind(&request.role)
    .bind(&now)
    .bind(request.acting_user_id)
    .execute(pool.inner())
    .await
    .map_err(|e| e.to_string())?;

    info!("👤 Nouveau compte créé: {} ({}) par #{}", email, request.role, request.acting_user_id);

    Ok(json!({
        "success": true,
        "message": "Utilisateur créé.",
        "temp_password": temp_password
    }))
}

#[command]
pub async fn set_user_status(
    request: SetUserStatusRequest,
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    require_superadmin(pool.inner(), request.acting_user_id).await?;

    if request.status != "active" && request.status != "suspended" {
        return Ok(json!({ "success": false, "error": "Statut invalide." }));
    }

    let target = sqlx::query("SELECT is_immutable FROM admin_users WHERE id = ?")
        .bind(request.target_user_id)
        .fetch_optional(pool.inner())
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Utilisateur introuvable.".to_string())?;

    if target.get::<i64, _>("is_immutable") == 1 && request.status == "suspended" {
        return Ok(json!({
            "success": false,
            "error": "Ce compte superadmin par défaut ne peut pas être bloqué."
        }));
    }

    sqlx::query("UPDATE admin_users SET status = ? WHERE id = ?")
        .bind(&request.status)
        .bind(request.target_user_id)
        .execute(pool.inner())
        .await
        .map_err(|e| e.to_string())?;

    info!(
        "🚦 Statut de l'utilisateur #{} changé en '{}' par #{}",
        request.target_user_id, request.status, request.acting_user_id
    );

    Ok(json!({ "success": true, "message": "Statut mis à jour." }))
}

#[command]
pub async fn update_user_role(
    request: UpdateUserRoleRequest,
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    require_superadmin(pool.inner(), request.acting_user_id).await?;

    if !is_valid_role(&request.role) {
        return Ok(json!({ "success": false, "error": "Rôle invalide." }));
    }

    let target = sqlx::query("SELECT is_immutable FROM admin_users WHERE id = ?")
        .bind(request.target_user_id)
        .fetch_optional(pool.inner())
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Utilisateur introuvable.".to_string())?;

    if target.get::<i64, _>("is_immutable") == 1 && request.role != ROLE_SUPERADMIN {
        return Ok(json!({
            "success": false,
            "error": "Le rôle du superadmin par défaut ne peut pas être changé."
        }));
    }

    sqlx::query("UPDATE admin_users SET role = ? WHERE id = ?")
        .bind(&request.role)
        .bind(request.target_user_id)
        .execute(pool.inner())
        .await
        .map_err(|e| e.to_string())?;

    Ok(json!({ "success": true, "message": "Rôle mis à jour." }))
}

#[command]
pub async fn reset_user_password(
    request: ResetUserPasswordRequest,
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    require_superadmin(pool.inner(), request.acting_user_id).await?;

    let exists: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM admin_users WHERE id = ?")
        .bind(request.target_user_id)
        .fetch_one(pool.inner())
        .await
        .map_err(|e| e.to_string())?;
    if exists == 0 {
        return Ok(json!({ "success": false, "error": "Utilisateur introuvable." }));
    }

    let temp_password = generate_temp_password();
    let hash = hash_password(&temp_password);

    sqlx::query("UPDATE admin_users SET password_hash = ?, must_change_password = 1 WHERE id = ?")
        .bind(&hash)
        .bind(request.target_user_id)
        .execute(pool.inner())
        .await
        .map_err(|e| e.to_string())?;

    info!(
        "🔁 Mot de passe réinitialisé pour l'utilisateur #{} par #{}",
        request.target_user_id, request.acting_user_id
    );

    Ok(json!({
        "success": true,
        "message": "Mot de passe réinitialisé.",
        "temp_password": temp_password
    }))
}
