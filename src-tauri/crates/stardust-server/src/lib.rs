//! stardust-server — couche HTTP de Stardust (actix-web en B1, Axum en B2).

pub mod api;

// Les modules de la logique restent adressables par `crate::…` depuis `api`.
pub use stardust_core::{crypto, database, models, payment, services, sync, utils};
