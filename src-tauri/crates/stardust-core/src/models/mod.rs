// src/models/mod.rs

pub mod licence;
pub mod abonnement;
pub mod offre ;
pub mod etablissement;
pub mod recovery;
pub mod plan_codes;
pub mod user;

pub use licence::*;
pub use abonnement::*;
pub use offre::*;
pub use etablissement::*;
pub use recovery::*;
pub use user::*;