//! Serveur Stardust v1 (Axum) — spécification `docs/STARDUST_SERVER_SPEC.md`.
//!
//! Le serveur se connecte en `stardust_app` : non propriétaire, sans
//! `BYPASSRLS`, sans `DELETE`. Les tables `sync.*` sont cloisonnées par RLS ;
//! l'organisation vient TOUJOURS du jeton, jamais du corps de la requête.

pub mod appareil;
pub mod auth;
pub mod crypto;
pub mod erreur;
pub mod essais;
pub mod fichier;
pub mod licence;
pub mod permission;
pub mod principal;
pub mod recuperation;
pub mod scellement;
pub mod sync;

use axum::extract::{DefaultBodyLimit, FromRequest, Request};
use axum::routing::{delete, get, post};
use axum::{async_trait, Json, Router};
use crypto::Signataire;
use erreur::ErreurApi;
use serde::de::DeserializeOwned;
use sqlx::PgPool;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Émetteur des jetons d'accès.
pub const EMETTEUR: &str = "stardust";

/// Configuration du serveur. Aucun secret n'a de valeur par défaut.
pub struct Config {
    /// URL publique (schéma + hôte), pour vérifier `htu` des preuves DPoP.
    pub url_publique: String,
    pub cle_jetons: Signataire,
    pub cle_licences: Signataire,
    pub cle_hmac_licences: Vec<u8>,
    /// Clé AES-256 du chiffrement au repos (secrets TOTP, fichiers).
    pub cle_chiffrement: Vec<u8>,
    /// Clé maîtresse (KEK, AES-256) : chiffre les clés de données des
    /// organisations (D-18, voir `scellement`). Distincte de `cle_chiffrement`.
    pub cle_kek: Vec<u8>,
    pub registre: sync::Registre,
    pub limites: Limites,
    /// Dossier des fichiers chiffrés.
    pub dossier_fichiers: std::path::PathBuf,
    /// Fournisseur d'envoi des codes de récupération.
    pub expediteur: Arc<dyn recuperation::Expediteur>,
}

/// Plafond : au plus `max` requêtes par `fenetre` secondes.
#[derive(Debug, Clone, Copy)]
pub struct Limite {
    pub max: usize,
    pub fenetre: i64,
}

/// Limitation de débit (spécification 5.6). `None` = pas de plafond.
#[derive(Debug, Clone, Default)]
pub struct Limites {
    pub connexion_compte: Option<Limite>,
    pub connexion_ip: Option<Limite>,
    pub activation_ip: Option<Limite>,
    pub activation_cle: Option<Limite>,
}

impl Limites {
    /// Valeurs de la spécification 5.6.
    pub fn production() -> Self {
        Self {
            connexion_compte: Some(Limite { max: 5, fenetre: 60 }),
            connexion_ip: Some(Limite { max: 30, fenetre: 60 }),
            activation_ip: Some(Limite { max: 5, fenetre: 3600 }),
            activation_cle: Some(Limite { max: 10, fenetre: 86_400 }),
        }
    }
}

pub struct Etat {
    pub pool: PgPool,
    pub cfg: Config,
    /// Identifiants de preuves DPoP déjà vus (anti-rejeu), avec leur `iat`.
    jti_vus: Mutex<HashMap<String, i64>>,
    /// Horodatages récents par (règle, clé), pour la limitation de débit.
    compteurs: Mutex<HashMap<String, std::collections::VecDeque<i64>>>,
}

impl Etat {
    pub fn new(pool: PgPool, cfg: Config) -> Arc<Self> {
        Arc::new(Self { pool, cfg, jti_vus: Mutex::new(HashMap::new()), compteurs: Mutex::new(HashMap::new()) })
    }

    /// Faux si la preuve a déjà été présentée (rejeu).
    pub(crate) fn consommer_jti(&self, cle: String, iat: i64, maintenant: i64) -> bool {
        let mut vus = self.jti_vus.lock().unwrap_or_else(|e| e.into_inner());
        vus.retain(|_, &mut t| t >= maintenant - 2 * crypto::FENETRE_DPOP);
        vus.insert(cle, iat).is_none()
    }

    /// Compte une requête pour (`regle`, `cle`) ; au-delà du plafond, `429`
    /// avec `Retry-After`. Mémoire du processus : avec plusieurs instances, le
    /// plafond s'applique par instance (à reporter dans PostgreSQL ou au proxy).
    pub(crate) fn limiter(&self, regle: &str, cle: &str, limite: Option<Limite>) -> erreur::Resultat<()> {
        let Some(l) = limite else { return Ok(()) };
        let t = principal::maintenant();
        let mut c = self.compteurs.lock().unwrap_or_else(|e| e.into_inner());
        if c.len() > 100_000 {
            c.retain(|_, v| v.back().is_some_and(|&d| d > t - 86_400));
        }
        let file = c.entry(format!("{regle}:{cle}")).or_default();
        while file.front().is_some_and(|&d| d <= t - l.fenetre) {
            file.pop_front();
        }
        if file.len() >= l.max {
            let mut e = ErreurApi::new(stardust_contrat::erreur::CodeErreur::TropDeRequetes, "Trop de tentatives. Réessayez plus tard.");
            e.reessayer_dans = Some((file.front().copied().unwrap_or(t) + l.fenetre - t).max(1) as u64);
            return Err(e);
        }
        file.push_back(t);
        Ok(())
    }

    /// Lit la configuration dans l'environnement ; refuse de démarrer s'il manque un secret.
    pub fn config_depuis_env() -> Result<Config, String> {
        fn secret(nom: &str) -> Result<Vec<u8>, String> {
            let v = std::env::var(nom).map_err(|_| format!("variable {nom} absente"))?;
            crypto::de_b64(v.trim()).ok_or_else(|| format!("variable {nom} : base64url attendu"))
        }
        let cle_hmac_licences = secret("STARDUST_CLE_HMAC_LICENCES")?;
        let cle_chiffrement = secret("STARDUST_CLE_CHIFFREMENT")?;
        if cle_chiffrement.len() != 32 {
            return Err("STARDUST_CLE_CHIFFREMENT : 32 octets exactement".into());
        }
        if cle_hmac_licences.len() < 32 {
            return Err("STARDUST_CLE_HMAC_LICENCES : 32 octets au moins".into());
        }
        let cle_kek = secret("STARDUST_KEK")?;
        if cle_kek.len() != 32 {
            return Err("STARDUST_KEK : 32 octets exactement".into());
        }
        if cle_kek == cle_chiffrement {
            return Err("STARDUST_KEK doit différer de STARDUST_CLE_CHIFFREMENT (une clé, un usage)".into());
        }
        let registre = match std::env::var("STARDUST_REGISTRE_ENTITES") {
            Ok(chemin) => sync::Registre::depuis_json(
                &std::fs::read_to_string(&chemin).map_err(|e| format!("registre {chemin} : {e}"))?,
            )?,
            Err(_) => {
                // Sans registre, toute opération de synchronisation est refusée
                // (« entité non synchronisable ») : le dire dès le démarrage.
                log::warn!("STARDUST_REGISTRE_ENTITES absente : registre vide, aucune entité ne sera synchronisée");
                sync::Registre::default()
            }
        };
        Ok(Config {
            url_publique: std::env::var("STARDUST_URL_PUBLIQUE").map_err(|_| "variable STARDUST_URL_PUBLIQUE absente")?,
            cle_jetons: Signataire::depuis_pkcs8(&secret("STARDUST_CLE_JETONS")?)?,
            cle_licences: Signataire::depuis_pkcs8(&secret("STARDUST_CLE_LICENCES")?)?,
            cle_hmac_licences,
            cle_chiffrement,
            cle_kek,
            registre,
            limites: Limites::production(),
            dossier_fichiers: std::env::var("STARDUST_DOSSIER_FICHIERS").map_err(|_| "variable STARDUST_DOSSIER_FICHIERS absente")?.into(),
            // Aucun fournisseur choisi pour l'instant (décision du propriétaire, D-14).
            expediteur: Arc::new(recuperation::ExpediteurAbsent),
        })
    }
}

/// Corps JSON : un corps mal formé ou portant un champ inconnu rend `400 requete_invalide`.
pub struct Corps<T>(pub T);

#[async_trait]
impl<T: DeserializeOwned, S: Send + Sync> FromRequest<S> for Corps<T> {
    type Rejection = ErreurApi;
    async fn from_request(req: Request, etat: &S) -> Result<Self, ErreurApi> {
        match Json::<T>::from_request(req, etat).await {
            Ok(Json(v)) => Ok(Corps(v)),
            Err(r) => Err(ErreurApi::invalide(r.body_text())),
        }
    }
}

/// Table des routes et de leur accès (spécification 5.5). `routeur` n'expose
/// que ces routes ; le test `toute_route_est_declaree` vérifie la concordance.
pub const ROUTES: &[(&str, &str, &str)] = &[
    ("GET", "/sante", "publique"),
    ("GET", "/.well-known/jwks.json", "publique"),
    ("POST", "/api/v1/auth/connexion", "avant_session"),
    ("POST", "/api/v1/auth/2fa", "avant_session"),
    ("POST", "/api/v1/auth/rafraichir", "avant_session"),
    ("POST", "/api/v1/auth/deconnexion", "utilisateur"),
    ("GET", "/api/v1/auth/moi", "utilisateur"),
    ("POST", "/api/v1/recuperation/demarrer", "avant_session"),
    ("POST", "/api/v1/recuperation/verifier", "avant_session"),
    ("POST", "/api/v1/recuperation/terminer", "avant_session"),
    ("POST", "/api/v1/licences/activer", "avant_session"),
    ("POST", "/api/v1/licences/administrateur", "preuve_appareil"),
    ("POST", "/api/v1/licences/jeton", "appareil"),
    ("GET", "/api/v1/licences/revocations", "appareil"),
    ("GET", "/api/v1/appareils", "noyau.appareils:enroler ou noyau.appareils:revoquer"),
    ("POST", "/api/v1/appareils/enroler", "noyau.appareils:enroler"),
    ("POST", "/api/v1/appareils/statut", "preuve_appareil"),
    ("DELETE", "/api/v1/appareils/:id", "noyau.appareils:revoquer"),
    ("GET", "/api/v1/offres/publiques", "publique"),
    ("POST", "/api/v1/admin/licences", "plateforme"),
    ("GET", "/api/v1/sync/etat", "appareil"),
    ("POST", "/api/v1/sync/pousser", "appareil"),
    ("GET", "/api/v1/sync/tirer", "appareil"),
    ("GET", "/api/v1/sync/amorcage", "appareil"),
    ("POST", "/api/v1/fichiers", "noyau.fichiers:deposer"),
    ("GET", "/api/v1/fichiers/:empreinte", "noyau.fichiers:lire"),
];

pub fn routeur(etat: Arc<Etat>) -> Router {
    let api = Router::new()
        .route("/auth/connexion", post(auth::connexion))
        .route("/auth/2fa", post(auth::deux_facteurs))
        .route("/auth/rafraichir", post(auth::rafraichir))
        .route("/auth/deconnexion", post(auth::deconnexion))
        .route("/auth/moi", get(auth::moi))
        .route("/recuperation/demarrer", post(recuperation::demarrer))
        .route("/recuperation/verifier", post(recuperation::verifier))
        .route("/recuperation/terminer", post(recuperation::terminer))
        .route("/licences/activer", post(licence::activer))
        .route("/licences/administrateur", post(licence::premier_administrateur))
        .route("/licences/jeton", post(licence::renouveler))
        .route("/licences/revocations", get(appareil::revocations))
        .route("/appareils", get(appareil::lister))
        .route("/appareils/enroler", post(appareil::enroler))
        .route("/appareils/statut", post(appareil::statut))
        .route("/appareils/:id", delete(appareil::revoquer))
        .route("/offres/publiques", get(appareil::offres_publiques))
        .route("/admin/licences", post(licence::creer))
        .route("/sync/etat", get(sync::etat))
        .route("/sync/pousser", post(sync::pousser).layer(DefaultBodyLimit::max(8 << 20)))
        .route("/sync/tirer", get(sync::tirer))
        .route("/sync/amorcage", get(sync::amorcage))
        .route("/fichiers", post(fichier::deposer).layer(DefaultBodyLimit::max(8 << 20)))
        .route("/fichiers/:empreinte", get(fichier::lire))
        .layer(DefaultBodyLimit::max(1 << 20));
    // Aucune couche CORS : aucune origine navigateur n'est admise (échec fermé, 5.6).
    Router::new()
        .route("/sante", get(|| async { "ok" }))
        .route("/.well-known/jwks.json", get(auth::jwks))
        .nest(stardust_contrat::PREFIXE_V1, api)
        .with_state(etat)
}

#[cfg(test)]
mod tests {
    #[test]
    fn toute_route_est_declaree() {
        let source = include_str!("mod.rs").replace("\r\n", "\n");
        let debut = source.find("pub fn routeur").unwrap();
        let corps = &source[debut..source[debut..].find("\n}\n").unwrap() + debut];
        let mut exposees = 0;
        for ligne in corps.lines().filter(|l| l.contains(".route(\"")) {
            exposees += 1;
            let chemin = ligne.split('"').nth(1).unwrap();
            assert!(
                super::ROUTES.iter().any(|(_, c, _)| c.ends_with(chemin)),
                "route {chemin} exposée sans déclaration d'accès"
            );
        }
        assert_eq!(exposees, super::ROUTES.len(), "ROUTES et routeur divergent");
    }
}
