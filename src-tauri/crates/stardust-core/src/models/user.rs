// src/models/user.rs
//! Comptes admin Stardust (table `admin_users`, SQLite locale — pas de
//! synchronisation avec la base Djedje, ce module est propre à Stardust).

use serde::{Deserialize, Serialize};
use sqlx::FromRow;

pub const ROLE_SUPERADMIN: &str = "superadmin";
pub const ROLE_ADMIN: &str = "admin";
pub const ROLE_RECEPTIONNISTE: &str = "receptionniste";

pub fn is_valid_role(role: &str) -> bool {
    matches!(role, ROLE_SUPERADMIN | ROLE_ADMIN | ROLE_RECEPTIONNISTE)
}

/// Représentation d'un compte admin SANS le hash du mot de passe — c'est ce
/// type qui doit systématiquement transiter vers le frontend.
#[derive(Debug, Serialize, Clone, FromRow)]
pub struct UserSafe {
    pub id: i64,
    pub name: String,
    pub email: String,
    pub role: String,
    pub status: String,
    pub must_change_password: i64,
    pub created_at: String,
    pub last_login: Option<String>,
    pub is_immutable: i64,
}

#[derive(Debug, Deserialize)]
pub struct LoginRequest {
    pub email: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct ChangePasswordRequest {
    pub user_id: i64,
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateUserRequest {
    pub acting_user_id: i64,
    pub name: String,
    pub email: String,
    pub role: String,
}

#[derive(Debug, Deserialize)]
pub struct SetUserStatusRequest {
    pub acting_user_id: i64,
    pub target_user_id: i64,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateUserRoleRequest {
    pub acting_user_id: i64,
    pub target_user_id: i64,
    pub role: String,
}

#[derive(Debug, Deserialize)]
pub struct ResetUserPasswordRequest {
    pub acting_user_id: i64,
    pub target_user_id: i64,
}
