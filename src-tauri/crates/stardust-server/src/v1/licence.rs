//! Licences à usage unique (spécification 8).

use super::auth::{auditer, hacher, normaliser_email, ouvrir_session, valider_mot_de_passe, Identite};
use super::crypto;
use super::erreur::{ErreurApi, Resultat};
use super::principal::{maintenant, preuve_optionnelle, Principal, PrincipalAppareil};
use super::{Corps, Etat};
use axum::extract::{OriginalUri, State};
use axum::http::{HeaderMap, Method, StatusCode};
use axum::Json;
use chrono::{DateTime, Utc};
use serde_json::json;
use stardust_contrat::auth::{Audience, TypePrincipal};
use stardust_contrat::erreur::CodeErreur;
use stardust_contrat::licence::*;
use std::sync::Arc;
use uuid::Uuid;

/// Délai maximal avant revalidation obligatoire du jeton de licence.
pub const REVALIDER_JOURS: i64 = 30;
pub const VERSION_JETON: u32 = 1;

fn suffixe(cle_normalisee: &str) -> String {
    cle_normalisee[cle_normalisee.len() - 4..].to_string()
}

/// licence, organisation, appareil, jkt, offre, modules, expiration.
type LigneReactivation = (Uuid, Uuid, Uuid, String, String, Vec<String>, DateTime<Utc>);

/// Ce que la licence accorde : signé dans le jeton de chaque appareil.
pub struct Droits {
    pub offre: String,
    pub modules: Vec<String>,
    pub expire_le: DateTime<Utc>,
}

/// Signe le jeton de licence d'un appareil.
pub fn jeton_licence(etat: &Etat, licence_id: Uuid, org: Uuid, appareil_id: Uuid, jkt: &str, empreinte_materielle: &[u8], droits: Droits) -> String {
    let Droits { offre, modules, expire_le } = droits;
    let t = maintenant();
    let expire = expire_le.timestamp();
    etat.cfg.cle_licences.signer(
        "licence+jwt",
        &ReclamationsLicence {
            licence_id: licence_id.to_string(),
            organisation_id: org.to_string(),
            appareil_id: appareil_id.to_string(),
            jkt: jkt.to_string(),
            empreinte_materielle: crypto::b64(empreinte_materielle),
            offre,
            modules,
            emis_le: t,
            expire_le: expire,
            revalider_avant: (t + REVALIDER_JOURS * 86_400).min(expire),
            version: VERSION_JETON,
        },
    )
}

fn module_valide(m: &str) -> bool {
    !m.is_empty() && m.len() <= 64 && m.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.')
}

/// `POST /admin/licences` — administrateur plateforme seulement. La clé en clair
/// n'est rendue qu'ici, une seule fois ; la base n'en garde que le HMAC.
pub async fn creer(State(etat): State<Arc<Etat>>, p: Principal, Corps(d): Corps<DemandeCreationLicence>) -> Resultat<(StatusCode, Json<LicenceCreee>)> {
    if p.typ != TypePrincipal::Plateforme || p.aud != Audience::Admin {
        return Err(ErreurApi::introuvable());
    }
    if d.modules.is_empty() || !d.modules.iter().all(|m| module_valide(m)) || d.offre.trim().is_empty()
        || !(1..=1000).contains(&d.appareils_max) || !(1..=3650).contains(&d.duree_jours)
    {
        return Err(ErreurApi::new(CodeErreur::Validation, "Offre, modules, nombre d'appareils ou durée invalides."));
    }
    let valeurs: [u8; 25] = crypto::aleatoire::<25>().map(|o| o % 32);
    let cle = cle::formater(&valeurs);
    let canon = cle::normaliser(&cle).ok_or_else(|| ErreurApi::interne("clé générée invalide"))?;
    let id = Uuid::now_v7();
    let mut tx = etat.pool.begin().await?;
    let expire_le: DateTime<Utc> = sqlx::query_scalar(
        "INSERT INTO plateforme.licence (id, cle_empreinte, cle_suffixe, offre, modules, appareils_max, expire_le, cree_par)
         VALUES ($1, $2, $3, $4, $5, $6, now() + make_interval(days => $7), $8) RETURNING expire_le",
    )
    .bind(id)
    .bind(crypto::empreinte_cle_licence(&etat.cfg.cle_hmac_licences, &canon))
    .bind(suffixe(&canon))
    .bind(d.offre.trim())
    .bind(&d.modules)
    .bind(d.appareils_max)
    .bind(d.duree_jours)
    .bind(p.personne_id)
    .fetch_one(&mut *tx)
    .await?;
    auditer(&mut tx, None, &p.personne_id.to_string(), "licence.creation", json!({ "licence_id": id, "cle_suffixe": suffixe(&canon) })).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(LicenceCreee { licence_id: id.to_string(), cle_suffixe: suffixe(&canon), cle, expire_le: expire_le.to_rfc3339() })))
}

/// `POST /licences/activer` — une seule transaction (spécification 8.3).
pub async fn activer(
    State(etat): State<Arc<Etat>>,
    ip: Option<axum::extract::ConnectInfo<std::net::SocketAddr>>,
    entetes: HeaderMap,
    methode: Method,
    uri: OriginalUri,
    Corps(d): Corps<DemandeActivation>,
) -> Resultat<(StatusCode, Json<ReponseActivation>)> {
    etat.limiter("activation_ip", &super::auth::ip_de(&ip), etat.cfg.limites.activation_ip)?;
    // Preuve de possession : la preuve DPoP doit être signée par la clé annoncée.
    let preuve_invalide = || ErreurApi::new(CodeErreur::PreuveAppareilInvalide, "Preuve d'appareil invalide.");
    let preuve = preuve_optionnelle(&etat, &entetes, &methode, &uri)?.ok_or_else(preuve_invalide)?;
    if crypto::de_b64(&d.appareil.cle_publique).as_deref() != Some(preuve.cle_publique.as_slice()) {
        return Err(preuve_invalide());
    }
    let empreinte_materielle = crypto::de_b64(&d.appareil.empreinte_materielle)
        .filter(|e| e.len() == 32)
        .ok_or_else(|| ErreurApi::invalide("Empreinte matérielle invalide."))?;
    let nom_appareil = d.appareil.nom.trim();
    let nom_org = d.organisation.nom.trim();
    let admin = d.administrateur.as_ref().map(AdministrateurValide::depuis).transpose()?;
    if [nom_appareil, nom_org].iter().any(|n| !nom_valide(n)) {
        return Err(ErreurApi::new(CodeErreur::Validation, "Noms obligatoires (200 caractères au plus)."));
    }
    let Some(canon) = cle::normaliser(&d.cle) else { return Err(ErreurApi::licence()) };
    let empreinte_cle = crypto::empreinte_cle_licence(&etat.cfg.cle_hmac_licences, &canon);
    etat.limiter("activation_cle", &crypto::b64(&empreinte_cle), etat.cfg.limites.activation_cle)?;

    let hache = match &d.administrateur {
        Some(a) => Some(hacher(a.mot_de_passe.clone()).await?),
        None => None,
    };
    let jkt = preuve.jkt.clone();

    let mut tx = etat.pool.begin().await?;
    // L'organisation est créée d'abord (la licence y fait référence) ; si la clé
    // n'est pas consommable, la transaction est annulée et l'organisation avec.
    let org = Uuid::now_v7();
    sqlx::query("INSERT INTO plateforme.organisation (id, nom) VALUES ($1, $2)")
        .bind(org)
        .bind(nom_org)
        .execute(&mut *tx)
        .await?;
    // 1. Consommer la clé : une instruction, atomique (verrou de ligne).
    let consommee: Option<(Uuid, String, Vec<String>, DateTime<Utc>)> = sqlx::query_as(
        "UPDATE plateforme.licence
            SET utilisee_le = now(), organisation_id = $2, row_version = row_version + 1
          WHERE cle_empreinte = $1 AND utilisee_le IS NULL AND revoquee_le IS NULL AND expire_le > now()
      RETURNING id, offre, modules, expire_le",
    )
    .bind(&empreinte_cle)
    .bind(org)
    .fetch_optional(&mut *tx)
    .await?;

    let Some((licence_id, offre, modules, expire_le)) = consommee else {
        tx.rollback().await?;
        return reactiver_ou_refuser(&etat, &empreinte_cle, &canon, &preuve.cle_publique, &empreinte_materielle).await;
    };

    // 2. Provisionner l'organisation (compteur de synchronisation, sous RLS).
    sqlx::query("SELECT set_config('djecore.organisation_id', $1, true)")
        .bind(org.to_string())
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO sync.compteur (organisation_id) VALUES ($1)").bind(org).execute(&mut *tx).await?;
    let personne_id = match (&admin, &hache) {
        (Some(a), Some(h)) => Some(creer_administrateur(&mut tx, etat.as_ref(), org, a, h).await?),
        _ => None,
    };
    // 3. Enregistrer l'appareil.
    let appareil_id = Uuid::now_v7();
    let r = sqlx::query(
        "INSERT INTO plateforme.appareil (id, organisation_id, licence_id, cle_publique, jkt, empreinte_materielle, nom)
         VALUES ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(appareil_id)
    .bind(org)
    .bind(licence_id)
    .bind(&preuve.cle_publique)
    .bind(&jkt)
    .bind(&empreinte_materielle)
    .bind(nom_appareil)
    .execute(&mut *tx)
    .await;
    if let Err(sqlx::Error::Database(e)) = &r {
        if e.is_unique_violation() {
            // Clé d'appareil déjà enrôlée ailleurs : refus, rien n'est consommé.
            tx.rollback().await?;
            return Err(ErreurApi::licence());
        }
    }
    r?;
    // 4. Audit (4 derniers caractères de la clé au plus).
    let acteur = personne_id.unwrap_or(appareil_id).to_string();
    auditer(&mut tx, Some(org), &acteur, "licence.activation",
        json!({ "licence_id": licence_id, "appareil_id": appareil_id, "cle_suffixe": suffixe(&canon), "administrateur": personne_id.is_some() })).await?;
    let jetons = match personne_id {
        Some(personne_id) => {
            let id = Identite { personne_id, organisation_id: Some(org), typ: TypePrincipal::Utilisateur, aud: Audience::Djedje, version_perm: 1 };
            Some(ouvrir_session(&mut tx, &etat, &id, Some(jkt.clone())).await?)
        }
        None => None,
    };
    tx.commit().await?;

    let jeton = jeton_licence(&etat, licence_id, org, appareil_id, &jkt, &empreinte_materielle, Droits { offre, modules, expire_le });
    Ok((StatusCode::CREATED, Json(ReponseActivation {
        organisation_id: org.to_string(),
        appareil_id: appareil_id.to_string(),
        jeton_licence: jeton,
        reactivation: false,
        jetons,
    })))
}

fn nom_valide(n: &str) -> bool {
    !n.is_empty() && n.chars().count() <= 200
}

/// Administrateur saisi, contrôlé avant toute écriture.
struct AdministrateurValide {
    email: String,
    nom: String,
}

impl AdministrateurValide {
    fn depuis(a: &AdministrateurActivation) -> Resultat<Self> {
        let nom = a.nom.trim();
        if !nom_valide(nom) {
            return Err(ErreurApi::new(CodeErreur::Validation, "Noms obligatoires (200 caractères au plus)."));
        }
        let email = normaliser_email(&a.email)?;
        valider_mot_de_passe(&a.mot_de_passe)?;
        Ok(Self { email, nom: nom.to_string() })
    }
}

/// Crée l'administrateur d'une organisation (personne + rôle Administrateur).
async fn creer_administrateur(c: &mut sqlx::PgConnection, etat: &Etat, org: Uuid, a: &AdministrateurValide, hache: &str) -> Resultat<Uuid> {
    let personne_id = Uuid::now_v7();
    let r = sqlx::query(
        "INSERT INTO plateforme.personne (id, organisation_id, typ, email, hache_mdp, nom)
         VALUES ($1, $2, 'utilisateur', $3, $4, $5)",
    )
    .bind(personne_id)
    .bind(org)
    .bind(&a.email)
    .bind(hache)
    .bind(&a.nom)
    .execute(&mut *c)
    .await;
    if let Err(sqlx::Error::Database(e)) = &r {
        if e.is_unique_violation() {
            // La transaction de l'appelant est abandonnée avec cette erreur.
            return Err(ErreurApi::new(CodeErreur::Validation, "Cette adresse e-mail est déjà utilisée."));
        }
    }
    r?;
    super::permission::provisionner_administrateur(c, &etat.cfg.registre, org, personne_id).await?;
    Ok(personne_id)
}

/// `POST /licences/administrateur` — premier administrateur d'une
/// organisation activée sans compte. Seul un appareil ACTIF de
/// l'organisation (preuve DPoP de sa clé) peut le créer, une seule fois :
/// dès qu'un utilisateur existe, la route est fermée pour l'organisation.
/// Réponse : jetons de session liés à ce poste.
pub async fn premier_administrateur(
    State(etat): State<Arc<Etat>>,
    ip: Option<axum::extract::ConnectInfo<std::net::SocketAddr>>,
    entetes: HeaderMap,
    methode: Method,
    uri: OriginalUri,
    Corps(d): Corps<AdministrateurActivation>,
) -> Resultat<(StatusCode, Json<stardust_contrat::auth::Jetons>)> {
    etat.limiter("premier_administrateur_ip", &super::auth::ip_de(&ip), etat.cfg.limites.activation_ip)?;
    let invalide = || ErreurApi::new(CodeErreur::PreuveAppareilInvalide, "Preuve d'appareil invalide.");
    let preuve = preuve_optionnelle(&etat, &entetes, &methode, &uri)?.ok_or_else(invalide)?;
    let admin = AdministrateurValide::depuis(&d)?;
    let ligne: Option<(Uuid, Uuid)> = sqlx::query_as(
        "SELECT a.id, a.organisation_id FROM plateforme.appareil a
           JOIN plateforme.licence l ON l.id = a.licence_id
          WHERE a.jkt = $1 AND a.revoque_le IS NULL AND l.revoquee_le IS NULL AND l.expire_le > now()",
    )
    .bind(&preuve.jkt)
    .fetch_optional(&etat.pool)
    .await?;
    let (appareil_id, org) = ligne.ok_or_else(invalide)?;
    let hache = hacher(d.mot_de_passe.clone()).await?;

    let mut tx = etat.pool.begin().await?;
    // Une demande à la fois par organisation (verrou de transaction).
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))").bind(org.to_string()).execute(&mut *tx).await?;
    let deja: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM plateforme.personne WHERE organisation_id = $1 AND typ = 'utilisateur')")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;
    if deja {
        return Err(ErreurApi::new(CodeErreur::PermissionRefusee, "Cette organisation a déjà un administrateur : connectez-vous avec son compte."));
    }
    let personne_id = creer_administrateur(&mut tx, etat.as_ref(), org, &admin, &hache).await?;
    auditer(&mut tx, Some(org), &personne_id.to_string(), "licence.premier_administrateur", json!({ "appareil_id": appareil_id })).await?;
    let id = Identite { personne_id, organisation_id: Some(org), typ: TypePrincipal::Utilisateur, aud: Audience::Djedje, version_perm: 1 };
    let jetons = ouvrir_session(&mut tx, &etat, &id, Some(preuve.jkt.clone())).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(jetons)))
}

/// Clé non consommable : réactivation idempotente du MÊME appareil (même clé
/// publique, même empreinte matérielle), sinon `409 licence_indisponible`
/// — même réponse pour clé inexistante, utilisée, expirée ou révoquée.
async fn reactiver_ou_refuser(
    etat: &Etat,
    empreinte_cle: &[u8],
    canon: &str,
    cle_publique: &[u8],
    empreinte_materielle: &[u8],
) -> Resultat<(StatusCode, Json<ReponseActivation>)> {
    let ligne: Option<LigneReactivation> = sqlx::query_as(
        "SELECT l.id, a.organisation_id, a.id, a.jkt, l.offre, l.modules, l.expire_le
           FROM plateforme.licence l JOIN plateforme.appareil a ON a.licence_id = l.id
          WHERE l.cle_empreinte = $1 AND a.cle_publique = $2 AND a.empreinte_materielle = $3
            AND a.revoque_le IS NULL AND l.revoquee_le IS NULL AND l.expire_le > now()",
    )
    .bind(empreinte_cle)
    .bind(cle_publique)
    .bind(empreinte_materielle)
    .fetch_optional(&etat.pool)
    .await?;
    let mut c = etat.pool.acquire().await?;
    match ligne {
        Some((licence_id, org, appareil_id, jkt, offre, modules, expire_le)) => {
            auditer(&mut c, Some(org), &appareil_id.to_string(), "licence.reactivation", json!({ "licence_id": licence_id })).await?;
            let jeton = jeton_licence(etat, licence_id, org, appareil_id, &jkt, empreinte_materielle, Droits { offre, modules, expire_le });
            Ok((StatusCode::OK, Json(ReponseActivation {
                organisation_id: org.to_string(),
                appareil_id: appareil_id.to_string(),
                jeton_licence: jeton,
                reactivation: true,
                jetons: None,
            })))
        }
        None => {
            auditer(&mut c, None, "anonyme", "licence.activation_refusee", json!({ "cle_suffixe": suffixe(canon) })).await?;
            Err(ErreurApi::licence())
        }
    }
}

/// `POST /licences/jeton` — renouvelle le jeton de licence de l'appareil appelant.
pub async fn renouveler(State(etat): State<Arc<Etat>>, a: PrincipalAppareil) -> Resultat<Json<JetonLicence>> {
    let (jkt, empreinte, offre, modules, expire_le): (String, Vec<u8>, String, Vec<String>, DateTime<Utc>) = sqlx::query_as(
        "SELECT a.jkt, a.empreinte_materielle, l.offre, l.modules, l.expire_le
           FROM plateforme.appareil a JOIN plateforme.licence l ON l.id = a.licence_id
          WHERE a.id = $1 AND a.organisation_id = $2",
    )
    .bind(a.appareil_id)
    .bind(a.organisation_id)
    .fetch_one(&etat.pool)
    .await?;
    let jeton = jeton_licence(&etat, a.licence_id, a.organisation_id, a.appareil_id, &jkt, &empreinte, Droits { offre, modules, expire_le });
    Ok(Json(JetonLicence { jeton_licence: jeton }))
}
