//! stardust-core — logique de Stardust, déplacée depuis l'application en B1
//! sans changement de comportement (spécification 3.1). En B2 elle sera
//! branchée sur des traits d'accès aux données (plus de `sqlx` direct).

pub mod crypto;
pub mod database;
pub mod models;
pub mod payment;
pub mod services;
pub mod sync;
pub mod utils;
