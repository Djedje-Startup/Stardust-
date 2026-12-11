//! stardust-server — couche HTTP de Stardust (actix-web en B1, Axum en B2).

pub mod api;
/// Serveur v1 (Axum, contrat `stardust-contrat`) — B2.
pub mod v1;

// Les modules de la logique restent adressables par `crate::…` depuis `api`.
pub use stardust_core::{crypto, database, models, payment, services, sync, utils};
