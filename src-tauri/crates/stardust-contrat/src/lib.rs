//! Contrat d'API v1 de Stardust — **source unique** des types échangés entre le
//! serveur et ses clients (DjeDje, `stardust-app`, site, Zenith).
//!
//! Règles (spécification, section 6) :
//! - noms de champs en `snake_case` français ;
//! - tout champ inconnu est refusé (`deny_unknown_fields`) ;
//! - les erreurs suivent RFC 9457 (`application/problem+json`) avec un `code` stable.
//!
//! Ce crate ne contient **aucune logique** : il ne dépend que de `serde`.

pub mod auth;
pub mod erreur;
pub mod licence;
pub mod mot_de_passe;
pub mod sync;

/// Préfixe de toutes les routes de la version 1.
pub const PREFIXE_V1: &str = "/api/v1";

/// Version courante du protocole DjeDje ↔ Stardust (en-tête `Djedje-Protocole`).
/// Le serveur sert `n` et `n - 1`.
pub const VERSION_PROTOCOLE: u32 = 1;
