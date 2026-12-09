// src/commands/licence.rs - AVEC CHIFFREMENT ET NORMALISATION (CORRIGÉ - BUG DOUBLE ÉTABLISSEMENT FIXÉ)

use tauri::command;
use serde_json::{json, Value};
use sqlx::{SqlitePool, PgPool};
use sqlx::Row;
use chrono::{Utc, Duration};
use uuid::Uuid;
use log::{info, error, warn};

use crate::services::licence_service::LicenceService;
use crate::services::abonnement::AbonnementService;
use crate::database::connection::DjedjePool;
use crate::models::licence::*;
use crate::models::abonnement::Abonnement;
use crate::models::etablissement::{Etablissement, EtablissementInfo};
use crate::crypto::{CryptoKeyManager, SmartEncryption};

/// Résout l'`abonnement_id` distant (base PostgreSQL partagée avec Djedje) à
/// partir d'une `licence_key` locale. `None` si la licence/l'abonnement n'ont
/// pas encore été synchronisés côté remote (ex: licence créée hors-ligne).
pub(crate) async fn resolve_remote_abonnement_id(pg_pool: &PgPool, licence_key: &str) -> Option<Uuid> {
    sqlx::query_scalar::<_, Uuid>(
        r#"
        SELECT a.abonnement_id
        FROM abonnements a
        JOIN licences l ON l.licence_id = a.licence_id
        WHERE l.licence_key = $1
        "#
    )
    .bind(licence_key)
    .fetch_optional(pg_pool)
    .await
    .unwrap_or_else(|e| {
        warn!("⚠️ Impossible de résoudre l'abonnement distant pour {}: {}", licence_key, e);
        None
    })
}

// ================================================================
// FONCTION UTILITAIRE - Capitaliser le plan
// ================================================================

/// ✅ Capitalise le plan pour qu'il corresponde au catalogue local `offres`
/// (table PROPRE à Stardust — "Basic"/"Premium"/"Gold" — voir offre_exists
/// ci-dessous). ⚠️ NE PAS confondre avec les codes canoniques STANDARD/
/// PREMIUM/GOLDEN du contrat partagé avec Djedje (models::plan_codes) : ceux-
/// là ne concernent QUE l'écriture directe dans la base djedje (abonnements/
/// paiements_plan), pas ce catalogue local. Les normaliser ici cassait la
/// recherche d'offre (plus aucune correspondance trouvée => création de
/// licence silencieusement rejetée).
fn capitalize_plan(plan: &str) -> String {
    let lower = plan.to_lowercase();
    match lower.as_str() {
        "basic" => "Basic".to_string(),
        "premium" => "Premium".to_string(),
        "gold" => "Gold".to_string(),
        _ => {
            // ✅ Titre chaque mot (pas seulement le premier caractère) : un
            // plan comme "Gold Trimestriel" devenait "Gold trimestriel"
            // (un seul mot capitalisé) et ne correspondait alors plus, en
            // comparaison sensible à la casse, au nom réel de l'offre
            // ("Gold Trimestriel") — la création de licence échouait avec
            // "Plan non disponible" pour toute offre au nom composé
            // (Basic/Premium/Gold Trimestriel/Annuel/À vie).
            lower
                .split(' ')
                .map(|word| {
                    let mut chars = word.chars();
                    match chars.next() {
                        None => String::new(),
                        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
                    }
                })
                .collect::<Vec<_>>()
                .join(" ")
        }
    }
}

// ================================================================
// FONCTION UTILITAIRE - Vérifier qu'une offre existe
// ================================================================

/// ✅ Vérifie si une offre existe pour le plan donné
async fn offre_exists(pool: &SqlitePool, plan: &str) -> Result<bool, String> {
    // ✅ Comparaison insensible à la casse (COLLATE NOCASE) : filet de
    // sécurité en plus de la correction de `capitalize_plan` ci-dessus.
    let exists = sqlx::query_scalar::<_, i64>(
        r#"
        SELECT 1 FROM offres
        WHERE (nom = ? COLLATE NOCASE OR code = ? COLLATE NOCASE)
        AND statut = 'ACTIF'
        LIMIT 1
        "#
    )
    .bind(plan)
    .bind(plan)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Erreur vérification offre: {}", e))?
    .unwrap_or(0) == 1;

    Ok(exists)
}

// ================================================================
// FONCTION UTILITAIRE - Créer ou récupérer un établissement (AVEC NORMALISATION + CHIFFREMENT)
// ================================================================

/// ✅ Crée un établissement dans Stardust si il n'existe pas déjà (AVEC NORMALISATION + CHIFFREMENT)
async fn create_or_get_etablissement(
    pool: &SqlitePool,
    etablissement_info: &EtablissementInfo,
    key_manager: &tauri::State<'_, CryptoKeyManager>,
) -> Result<EtablissementInfo, String> {
    let exists = sqlx::query_scalar::<_, i64>(
        "SELECT 1 FROM Etablissement WHERE id_etablissement = ?"
    )
    .bind(&etablissement_info.id_etablissement)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Erreur vérification établissement: {}", e))?
    .unwrap_or(0) == 1;

    if exists {
        info!("✅ Établissement existe déjà dans Stardust: {}", etablissement_info.nom);
        return Ok(etablissement_info.clone());
    }

    info!("🏫 Création de l'établissement dans Stardust (CHIFFRÉ): {}", etablissement_info.nom);

    let now = Utc::now().to_rfc3339();
    
    // ✅ Normaliser les valeurs AVANT de créer l'établissement
    let type_etablissement = etablissement_info.type_etablissement.to_uppercase();
    let statut_juridique = etablissement_info.statut_juridique.to_uppercase();
    let statut = etablissement_info.statut.to_uppercase();
    
    // ✅ Forcer les valeurs valides pour la DB
    let type_etablissement = if ["PUBLIC", "PRIVE", "MIXTE"].contains(&type_etablissement.as_str()) {
        type_etablissement
    } else {
        "PRIVE".to_string()
    };
    
    let statut_juridique = if ["SARL", "SA", "ASSOCIATION", "GIE", "AUTRE"].contains(&statut_juridique.as_str()) {
        statut_juridique
    } else {
        "AUTRE".to_string()
    };
    
    let statut = if ["ACTIF", "INACTIF", "EN_ATTENTE"].contains(&statut.as_str()) {
        statut
    } else {
        "ACTIF".to_string()
    };
    
    // ✅ Créer l'établissement en clair AVEC les valeurs normalisées
    let etablissement_plain = Etablissement {
        id_etablissement: etablissement_info.id_etablissement.clone(),
        nom: etablissement_info.nom.clone(),
        sigle: etablissement_info.sigle.clone(),
        numero_agrement: etablissement_info.numero_agrement.clone(),
        numero_fiscal: etablissement_info.numero_fiscal.clone(),
        registre_commerciale: etablissement_info.registre_commerciale.clone(),
        type_etablissement: type_etablissement,      // ✅ Normalisé
        statut_juridique: statut_juridique,          // ✅ Normalisé
        pays: etablissement_info.pays.clone(),
        region: etablissement_info.region.clone(),
        ville: etablissement_info.ville.clone(),
        commune: etablissement_info.commune.clone(),
        quartier: etablissement_info.quartier.clone(),
        adresse: etablissement_info.adresse.clone(),
        code_postal: etablissement_info.code_postal.clone(),
        telephone_principal: etablissement_info.telephone_principal.clone(),
        telephone_secondaire: etablissement_info.telephone_secondaire.clone(),
        email: etablissement_info.email.clone(),
        site_web: etablissement_info.site_web.clone(),
        annee_scolaire_debut: etablissement_info.annee_scolaire_debut.clone(),
        annee_scolaire_fin: etablissement_info.annee_scolaire_fin.clone(),
        statut: statut,                              // ✅ Normalisé
        date_creation: now.clone(),
        date_modification: None,
        synced: 0,
        sync_date: None,
    };
    
    // ✅ Récupérer la clé de chiffrement
    let key = key_manager.get_current_key();
    
    // ✅ Chiffrer avant insertion
    let encrypted = etablissement_plain.encrypt(&key.key)
        .map_err(|e| format!("Erreur chiffrement établissement: {}", e))?;

    // ✅ Insérer les données chiffrées
    sqlx::query(
        r#"
        INSERT INTO Etablissement (
            id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
            registre_commerciale, type_etablissement, statut_juridique,
            pays, region, ville, commune, quartier, adresse, code_postal,
            telephone_principal, telephone_secondaire, email, site_web,
            annee_scolaire_debut, annee_scolaire_fin, statut,
            date_creation, date_modification, synced, sync_date
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#
    )
    .bind(&encrypted.id_etablissement)
    .bind(&encrypted.nom)
    .bind(&encrypted.sigle)
    .bind(&encrypted.numero_agrement)
    .bind(&encrypted.numero_fiscal)
    .bind(&encrypted.registre_commerciale)
    .bind(&encrypted.type_etablissement)    // ✅ EN CLAIR
    .bind(&encrypted.statut_juridique)      // ✅ EN CLAIR
    .bind(&encrypted.pays)
    .bind(&encrypted.region)
    .bind(&encrypted.ville)
    .bind(&encrypted.commune)
    .bind(&encrypted.quartier)
    .bind(&encrypted.adresse)
    .bind(&encrypted.code_postal)
    .bind(&encrypted.telephone_principal)
    .bind(&encrypted.telephone_secondaire)
    .bind(&encrypted.email)
    .bind(&encrypted.site_web)
    .bind(&encrypted.annee_scolaire_debut)
    .bind(&encrypted.annee_scolaire_fin)
    .bind(&encrypted.statut)                // ✅ EN CLAIR
    .bind(&encrypted.date_creation)
    .bind(&encrypted.date_modification)
    .bind(&encrypted.synced)
    .bind(&encrypted.sync_date)
    .execute(pool)
    .await
    .map_err(|e| format!("Erreur création établissement dans Stardust: {}", e))?;

    info!("✅ Établissement créé dans Stardust (CHIFFRÉ): {}", etablissement_info.nom);

    Ok(etablissement_info.clone())
}

// ================================================================
// FONCTION UTILITAIRE - Déchiffrer le nom de l'établissement
// (même logique que commands/abonnement.rs::decrypt_etablissement_nom)
// ================================================================

async fn decrypt_etablissement_nom(
    id_etablissement: &str,
    pool: &SqlitePool,
    key_manager: &CryptoKeyManager,
) -> Result<String, String> {
    let row = sqlx::query("SELECT nom FROM Etablissement WHERE id_etablissement = ?")
        .bind(id_etablissement)
        .fetch_optional(pool)
        .await
        .map_err(|e| format!("Erreur récupération établissement: {}", e))?;

    if let Some(row) = row {
        let nom_chiffre: Vec<u8> = row.get("nom");

        if nom_chiffre.is_empty() {
            return Ok(id_etablissement.to_string());
        }

        let key = key_manager.get_current_key();
        match SmartEncryption::decrypt_smart(&nom_chiffre, &key.key) {
            Ok((decrypted, _)) => String::from_utf8(decrypted)
                .map_err(|e| format!("Erreur conversion UTF-8: {}", e)),
            Err(e) => Err(format!("Erreur déchiffrement établissement: {}", e)),
        }
    } else {
        Err("Établissement introuvable".to_string())
    }
}

// ================================================================
// EXPORT - Générer le fichier .licpkg
// ================================================================

#[command]
pub async fn export_licence_key(
    licence_id: i64,
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("🔑 EXPORT CALLED with licence_id: {}", licence_id);
    
    let service = LicenceService::new(
        pool.inner().clone(),
        key_manager.inner().clone(),
    );
    
    match service.export_licence_key(licence_id).await {
        Ok(licence_file) => {
            info!("✅ EXPORT SUCCESS: {}", licence_file.licence_key);
            Ok(serde_json::to_value(&licence_file).unwrap())
        }
        Err(e) => {
            error!("❌ EXPORT ERROR: {:?}", e);
            Err(format!("{:?}", e))
        }
    }
}

// ================================================================
// CRUD - Gestion des licences
// ================================================================

#[command]
pub async fn get_all_licences(
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("📋 GET_ALL_LICENCES called");

    let service = LicenceService::new(
        pool.inner().clone(),
        key_manager.inner().clone(),
    );

    match service.get_all_licences().await {
        Ok(licences) => {
            info!("✅ GET_ALL_LICENCES: {} found", licences.len());

            // ✅ Enrichit chaque clé avec le nom (déchiffré) de son établissement —
            // sans ça, ActivationKey ne porte que id_etablissement (un UUID), que
            // le frontend n'affiche jamais tel quel.
            let mut enriched = Vec::with_capacity(licences.len());
            for licence in licences {
                let nom_etablissement = match &licence.id_etablissement {
                    Some(id) => decrypt_etablissement_nom(id, &pool, &key_manager).await.ok(),
                    None => None,
                };

                let mut value = serde_json::to_value(&licence).map_err(|e| e.to_string())?;
                if let Value::Object(ref mut map) = value {
                    map.insert(
                        "nom_etablissement".to_string(),
                        json!(nom_etablissement.unwrap_or_else(|| "Établissement inconnu".to_string())),
                    );
                }
                enriched.push(value);
            }

            Ok(Value::Array(enriched))
        }
        Err(e) => {
            error!("❌ GET_ALL_LICENCES ERROR: {:?}", e);
            Err(format!("{:?}", e))
        }
    }
}

#[command]
pub async fn get_licence_by_id(
    licence_id: i64,
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("🔍 GET_LICENCE_BY_ID called: {}", licence_id);
    
    let service = LicenceService::new(
        pool.inner().clone(),
        key_manager.inner().clone(),
    );
    
    match service.get_licence_by_id(licence_id).await {
        Ok(Some(licence)) => {
            info!("✅ LICENCE FOUND: {}", licence.key_text);
            Ok(serde_json::to_value(&licence).unwrap())
        }
        Ok(None) => {
            error!("❌ LICENCE NOT FOUND: {}", licence_id);
            Err("Licence non trouvée".to_string())
        }
        Err(e) => {
            error!("❌ GET_LICENCE_BY_ID ERROR: {:?}", e);
            Err(format!("{:?}", e))
        }
    }
}

// ================================================================
// CREATE LICENCE - CORRIGÉ (BUG DOUBLE ÉTABLISSEMENT FIXÉ)
// ================================================================

#[command]
pub async fn create_licence(
    data: CreateLicenceRequest,
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
    pg_pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
) -> Result<Value, String> {
    info!("🆕 CREATE_LICENCE called: {}", data.school_name);
    
    let mut data_upper = data;

    // ✅ Priorité à `offre_id` (envoyé par le frontend, clé primaire fiable)
    // pour résoudre le nom exact de l'offre — évite toute dépendance à une
    // correspondance textuelle sur `plan` (fragile : casse, espaces...).
    let offre_par_id = if let Some(offre_id) = data_upper.offre_id.clone() {
        sqlx::query("SELECT nom FROM offres WHERE offre_id = ? AND statut = 'ACTIF'")
            .bind(&offre_id)
            .fetch_optional(&*pool)
            .await
            .map_err(|e| e.to_string())?
            .map(|row| row.get::<String, _>("nom"))
    } else {
        None
    };

    let offre_disponible = if let Some(nom_offre) = offre_par_id {
        data_upper.plan = nom_offre;
        true
    } else {
        data_upper.plan = capitalize_plan(&data_upper.plan);
        offre_exists(&pool, &data_upper.plan).await?
    };

    if !offre_disponible {
        return Ok(json!({
            "success": false,
            "error": format!("Plan '{}' non disponible. Veuillez choisir un plan existant.", data_upper.plan)
        }));
    }

    let service = LicenceService::new(
        pool.inner().clone(),
        key_manager.inner().clone(),
    );
    
    let etablissement_info = data_upper.etablissement.clone().unwrap_or_else(|| {
        let id = data_upper.id_etablissement.clone().unwrap_or_else(|| Uuid::new_v4().to_string());
        EtablissementInfo {
            id_etablissement: id.clone(),
            nom: data_upper.school_name.clone(),
            sigle: None,
            numero_agrement: format!("AGR-{}", Uuid::new_v4().simple()),
            numero_fiscal: format!("FISC-{}", Uuid::new_v4().simple()),
            registre_commerciale: None,
            type_etablissement: "PRIVE".to_string(),
            statut_juridique: "AUTRE".to_string(),
            pays: "Côte d'Ivoire".to_string(),
            region: "Abidjan".to_string(),
            ville: "Abidjan".to_string(),
            commune: None,
            quartier: None,
            adresse: "N/A".to_string(),
            code_postal: None,
            telephone_principal: "00000000".to_string(),
            telephone_secondaire: None,
            email: None,
            site_web: None,
            annee_scolaire_debut: "2025".to_string(),
            annee_scolaire_fin: "2026".to_string(),
            statut: "ACTIF".to_string(),
        }
    });

    // ✅ Créer l'établissement AVEC normalisation + chiffrement
    let etablissement = create_or_get_etablissement(&pool, &etablissement_info, &key_manager).await?;

    // ✅ CORRECTION CRITIQUE : Mettre à jour data_upper.id_etablissement avec l'ID réel utilisé
    data_upper.id_etablissement = Some(etablissement.id_etablissement.clone());

    // ✅ Créer la licence avec le bon ID d'établissement
    let activation_key = match service.create_licence(data_upper).await {
        Ok(key) => {
            info!("✅ CLÉ D'ACTIVATION CREATED: {}", key.key_text);
            key
        }
        Err(e) => {
            error!("❌ CREATE_LICENCE ERROR: {:?}", e);
            return Err(format!("{:?}", e));
        }
    };

    let expires_at_str = activation_key.expires_at.clone();
    let key_text = activation_key.key_text.clone();
    let plan = activation_key.plan.clone();

    let duree = sqlx::query_scalar::<_, String>(
        r#"
        SELECT duree FROM offres
        WHERE nom = ? COLLATE NOCASE OR code = ? COLLATE NOCASE
        LIMIT 1
        "#
    )
    .bind(&plan)
    .bind(&plan)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| e.to_string())?
    .unwrap_or_else(|| "MENSUEL".to_string());

    let abonnement_row = sqlx::query(
        r#"
        SELECT 
            abonnement_id, id_etablissement, licence_id, offre_id,
            plan, duree, montant_original, montant_remise, montant_final,
            devise, date_debut, date_prochain_paiement, date_fin,
            date_annulation, statut, renouvellement_auto,
            grace_period_jours,
            metadata, synced, sync_date, created_at, updated_at
        FROM abonnements
        WHERE licence_id = (
            SELECT licence_id FROM licences WHERE licence_key = ?
        )
        "#
    )
    .bind(&key_text)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| e.to_string())?;

    let abonnement = if let Some(row) = abonnement_row {
        Abonnement {
            abonnement_id: row.get("abonnement_id"),
            id_etablissement: row.get("id_etablissement"),
            licence_id: row.get("licence_id"),
            offre_id: row.get("offre_id"),
            plan: row.get("plan"),
            duree: row.get("duree"),
            montant_original: row.get("montant_original"),
            montant_remise: row.get("montant_remise"),
            montant_final: row.get("montant_final"),
            devise: row.get("devise"),
            date_debut: row.get("date_debut"),
            date_debut_periode: None,
            date_fin_periode: None,
            date_prochain_paiement: row.get("date_prochain_paiement"),
            date_fin: row.get("date_fin"),
            date_annulation: row.get("date_annulation"),
            statut: row.get("statut"),
            statut_renouvellement: "AUTO".to_string(),
            renouvellement_auto: row.get("renouvellement_auto"),
            metadata: row.get("metadata"),
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        }
    } else {
        info!("⚠️ Abonnement non trouvé pour la licence: {}", key_text);
        Abonnement::default()
    };

    let licence_file = service.export_licence_key_with_etablissement(
        activation_key.id,
        &etablissement,
    ).await.map_err(|e| e.to_string())?;

    info!("✅ LICENCE EXPORTED with établissement: {}", etablissement.nom);
    sync_service.trigger();

    // ✅ Djedje ne fabrique jamais de ligne `abonnements` de son côté —
    // Stardust est seule autorité sur l'abonnement. Sans ce write direct
    // vers la base partagée, l'établissement reste "sans abonnement actif"
    // aux yeux de Djedje même après activation. N'écrit QUE dans
    // abonnements/evenements_licence (+ un upsert non-destructif de
    // licences pour satisfaire la FK) — ne touche pas à activation_keys/
    // licences locaux, déjà corrects.
    // ✅ Si cette écriture distante échoue, ce n'est PAS ignoré silencieusement
    // (voir `djedje_sync_error` dans la réponse plus bas) : avant ce
    // correctif, `create_licence` répondait toujours "success: true" même
    // quand l'abonnement n'avait jamais atteint Djedje — l'agence n'avait
    // alors aucun moyen de savoir qu'un établissement restait "sans
    // abonnement actif" côté Djedje. La licence locale reste valide dans
    // tous les cas ; `rattraper_abonnements_manquants` permet de relancer la
    // synchronisation une fois la cause corrigée (ex: nom en doublon).
    let mut djedje_sync_error: Option<String> = None;

    if let Ok(licence_uuid) = Uuid::parse_str(&abonnement.licence_id) {
        let plan_canonique = crate::models::plan_codes::normalize_plan(&abonnement.plan);
        let duree_canonique = crate::models::plan_codes::normalize_duree(&abonnement.duree);
        let date_expiration_licence = chrono::DateTime::parse_from_rfc3339(&expires_at_str)
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now());

        match (plan_canonique, duree_canonique) {
            (Some(plan_c), Some(duree_c)) => {
                let remote_service = AbonnementService::new(pg_pool.inner().clone(), djedje_pool.inner().0.clone(), key_manager.inner().clone());
                // ✅ Passe l'établissement complet (déjà connu localement) :
                // creer_abonnement_initial l'upsert côté Djedje si besoin
                // (satisfait la FK abonnements.id_etablissement).
                if let Err(e) = remote_service.creer_abonnement_initial(
                    &etablissement.to_etablissement(),
                    licence_uuid,
                    &key_text,
                    plan_c,
                    duree_c,
                    &abonnement.duree,
                    abonnement.montant_original,
                    abonnement.montant_remise,
                    abonnement.montant_final,
                    date_expiration_licence,
                    "stardust",
                ).await {
                    error!("❌ Création abonnement initial (Djedje) échouée pour licence {}: {:?}", key_text, e);
                    djedje_sync_error = Some(format!("{}", e));
                }
            }
            _ => {
                let msg = format!("Plan/durée non reconnus ('{}'/'{}')", abonnement.plan, abonnement.duree);
                error!("❌ {} — abonnement Djedje non créé pour {}", msg, key_text);
                djedje_sync_error = Some(msg);
            }
        }
    } else {
        let msg = "Identifiant de licence invalide".to_string();
        error!("❌ {} — abonnement Djedje non créé pour {}", msg, key_text);
        djedje_sync_error = Some(msg);
    }

    let jours = if let Ok(expiry) = chrono::DateTime::parse_from_rfc3339(&expires_at_str) {
        let expiry = expiry.with_timezone(&Utc);
        (expiry - Utc::now()).num_days()
    } else {
        0
    };

    let message = if let Some(ref err) = djedje_sync_error {
        format!(
            "Licence créée pour {}, MAIS l'abonnement n'a pas été synchronisé avec Djedje : {}. Utilisez \"Rattraper les abonnements manquants\" une fois la cause corrigée.",
            activation_key.school_name, err
        )
    } else {
        format!("Licence et abonnement créés pour {}", activation_key.school_name)
    };

    Ok(json!({
        "success": true,
        "activation_key": activation_key,
        "licence_id": abonnement.licence_id,
        "abonnement": abonnement,
        "licence_file": licence_file,
        "expires_at": expires_at_str,
        "days": jours,
        "plan": activation_key.plan,
        "duree": duree,
        "djedje_sync_error": djedje_sync_error,
        "message": message
    }))
}

// ================================================================
// UPDATE LICENCE
// ================================================================

#[command]
pub async fn update_licence(
    licence_id: i64,
    data: UpdateLicenceRequest,
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    info!("📝 UPDATE_LICENCE called: {}", licence_id);

    let service = LicenceService::new(
        pool.inner().clone(),
        key_manager.inner().clone(),
    );

    match service.update_licence(licence_id, data).await {
        Ok(licence) => {
            info!("✅ LICENCE UPDATED: {}", licence.key_text);
            sync_service.trigger();
            Ok(serde_json::to_value(&licence).unwrap())
        }
        Err(e) => {
            error!("❌ UPDATE_LICENCE ERROR: {:?}", e);
            Err(format!("{:?}", e))
        }
    }
}

// ================================================================
// REVOKE LICENCE
// ================================================================

#[command]
pub async fn revoke_licence(
    licence_id: i64,
    pool: tauri::State<'_, SqlitePool>,
    pg_pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    info!("⛔ REVOKE_LICENCE called: {}", licence_id);

    let service = LicenceService::new(
        pool.inner().clone(),
        key_manager.inner().clone(),
    );

    let licence = match service.revoke_licence(licence_id).await {
        Ok(licence) => {
            info!("✅ LICENCE REVOKED: {}", licence.key_text);
            licence
        }
        Err(e) => {
            error!("❌ REVOKE_LICENCE ERROR: {:?}", e);
            return Err(format!("{:?}", e));
        }
    };

    let _ = sqlx::query(
        r#"
        UPDATE abonnements
        SET statut = 'ANNULE',
            date_annulation = CURRENT_TIMESTAMP,
            updated_at = CURRENT_TIMESTAMP
        WHERE licence_id = (
            SELECT licence_id FROM licences WHERE licence_key = ?
        )
        "#
    )
    .bind(&licence.key_text)
    .execute(&*pool)
    .await
    .map_err(|e| {
        error!("❌ ABONNEMENT UPDATE ERROR: {:?}", e);
        e.to_string()
    })?;

    info!("✅ ABONNEMENT ANNULE pour licence: {}", licence.key_text);
    sync_service.trigger();

    // ✅ Propagation temps réel vers la base partagée avec Djedje (abonnements +
    // licences + evenements_licence dans une transaction) — sans quoi Djedje ne
    // verrait le changement qu'à la prochaine synchro locale→remote.
    if let Some(abonnement_id) = resolve_remote_abonnement_id(&djedje_pool.inner().0, &licence.key_text).await {
        let remote_service = AbonnementService::new(pg_pool.inner().clone(), djedje_pool.inner().0.clone(), key_manager.inner().clone());
        if let Err(e) = remote_service.desactiver_abonnement(abonnement_id, "ANNULE", "stardust").await {
            error!("❌ Propagation distante (révocation) échouée pour {}: {:?}", licence.key_text, e);
        }
    } else {
        warn!("⚠️ Aucun abonnement distant trouvé pour {} — pas de propagation temps réel", licence.key_text);
    }

    Ok(json!({
        "success": true,
        "licence": licence,
        "message": format!("Licence et abonnement révoqués pour {}", licence.school_name)
    }))
}

// ================================================================
// SUSPEND LICENCE
// ================================================================

#[command]
pub async fn suspend_licence(
    licence_id: i64,
    pool: tauri::State<'_, SqlitePool>,
    pg_pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    info!("⏸️ SUSPEND_LICENCE called: {}", licence_id);

    let service = LicenceService::new(
        pool.inner().clone(),
        key_manager.inner().clone(),
    );

    let licence = match service.suspend_licence(licence_id).await {
        Ok(licence) => {
            info!("✅ LICENCE SUSPENDED: {}", licence.key_text);
            licence
        }
        Err(e) => {
            error!("❌ SUSPEND_LICENCE ERROR: {:?}", e);
            return Err(format!("{:?}", e));
        }
    };

    let _ = sqlx::query(
        r#"
        UPDATE abonnements
        SET statut = 'SUSPENDU',
            updated_at = CURRENT_TIMESTAMP
        WHERE licence_id = (
            SELECT licence_id FROM licences WHERE licence_key = ?
        )
        "#
    )
    .bind(&licence.key_text)
    .execute(&*pool)
    .await
    .map_err(|e| {
        error!("❌ ABONNEMENT UPDATE ERROR: {:?}", e);
        e.to_string()
    })?;

    info!("✅ ABONNEMENT SUSPENDU pour licence: {}", licence.key_text);
    sync_service.trigger();

    // ✅ Propagation temps réel vers la base partagée avec Djedje.
    if let Some(abonnement_id) = resolve_remote_abonnement_id(&djedje_pool.inner().0, &licence.key_text).await {
        let remote_service = AbonnementService::new(pg_pool.inner().clone(), djedje_pool.inner().0.clone(), key_manager.inner().clone());
        if let Err(e) = remote_service.desactiver_abonnement(abonnement_id, "SUSPENDU", "stardust").await {
            error!("❌ Propagation distante (suspension) échouée pour {}: {:?}", licence.key_text, e);
        }
    } else {
        warn!("⚠️ Aucun abonnement distant trouvé pour {} — pas de propagation temps réel", licence.key_text);
    }

    Ok(json!({
        "success": true,
        "licence": licence,
        "message": format!("Licence et abonnement suspendus pour {}", licence.school_name)
    }))
}

// ================================================================
// REACTIVATE LICENCE
// ================================================================

#[command]
pub async fn reactivate_licence(
    licence_id: i64,
    pool: tauri::State<'_, SqlitePool>,
    pg_pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    info!("🔄 REACTIVATE_LICENCE called: {}", licence_id);

    let service = LicenceService::new(
        pool.inner().clone(),
        key_manager.inner().clone(),
    );

    let licence = match service.reactivate_licence(licence_id).await {
        Ok(licence) => {
            info!("✅ LICENCE REACTIVATED: {}", licence.key_text);
            licence
        }
        Err(e) => {
            error!("❌ REACTIVATE_LICENCE ERROR: {:?}", e);
            return Err(format!("{:?}", e));
        }
    };

    let _ = sqlx::query(
        r#"
        UPDATE abonnements
        SET statut = 'ACTIF',
            updated_at = CURRENT_TIMESTAMP
        WHERE licence_id = (
            SELECT licence_id FROM licences WHERE licence_key = ?
        )
        "#
    )
    .bind(&licence.key_text)
    .execute(&*pool)
    .await
    .map_err(|e| {
        error!("❌ ABONNEMENT UPDATE ERROR: {:?}", e);
        e.to_string()
    })?;

    info!("✅ ABONNEMENT REACTIVÉ pour licence: {}", licence.key_text);
    sync_service.trigger();

    // ✅ Propagation temps réel vers la base partagée avec Djedje : recalcule
    // date_debut/date_prochain_paiement/date_fin depuis la durée, repasse la
    // licence distante ACTIVE, journalise l'événement — le tout transactionnel.
    if let Some(abonnement_id) = resolve_remote_abonnement_id(&djedje_pool.inner().0, &licence.key_text).await {
        let remote_service = AbonnementService::new(pg_pool.inner().clone(), djedje_pool.inner().0.clone(), key_manager.inner().clone());
        if let Err(e) = remote_service.reactiver_abonnement(abonnement_id, "stardust").await {
            error!("❌ Propagation distante (réactivation) échouée pour {}: {:?}", licence.key_text, e);
        }
        // ✅ Le tuple (dates recalculées) n'est pas nécessaire ici : la ligne
        // locale a déjà été mise à jour ci-dessus au statut ACTIF sans
        // recalcul de dates (comportement historique de cette commande).
    } else {
        warn!("⚠️ Aucun abonnement distant trouvé pour {} — pas de propagation temps réel", licence.key_text);
    }

    Ok(json!({
        "success": true,
        "licence": licence,
        "message": format!("Licence et abonnement réactivés pour {}", licence.school_name)
    }))
}

// ================================================================
// LICENCE STATS
// ================================================================

#[command]
pub async fn get_licence_stats(
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("📊 GET_LICENCE_STATS called");
    
    let service = LicenceService::new(
        pool.inner().clone(),
        key_manager.inner().clone(),
    );
    
    match service.get_licence_stats().await {
        Ok(stats) => {
            info!("✅ STATS: total={}, active={}", stats.total, stats.active);
            Ok(serde_json::to_value(&stats).unwrap())
        }
        Err(e) => {
            error!("❌ GET_LICENCE_STATS ERROR: {:?}", e);
            Err(format!("{:?}", e))
        }
    }
}

// ================================================================
// COMMANDE DE TEST - SANS max_uses (CORRIGÉE)
// ================================================================

#[command]
pub async fn create_test_licence(
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("🧪 CREATE_TEST_LICENCE called");
    
    use sha3::{Digest, Sha3_256};
    
    let key_text = format!("SCO-2025-TEST-{}", Uuid::new_v4().simple().to_string().chars().take(8).collect::<String>());
    let key_hash = format!("sha256:{:x}", Sha3_256::digest(key_text.as_bytes()));
    let now = Utc::now().to_rfc3339();
    let expires = (Utc::now() + chrono::Duration::days(365)).to_rfc3339();
    let etablissement_id = Uuid::new_v4().to_string();

    // ✅ Créer la clé d'activation en clair (sans max_uses)
    let activation_key_plain = ActivationKey {
        id: 0,
        key_text: key_text.clone(),
        school_name: "École Test".to_string(),
        plan: "Premium".to_string(),
        status: "active".to_string(),
        created_at: now.clone(),
        expires_at: expires.clone(),
        uses: 0,
        hw_lock: 1,
        two_fa: 1,
        secret_2fa: None,
        ip_restrict: 1,
        auto_revoke: 0,
        sec_score: 100,
        fingerprint: Some("fp_test".to_string()),
        activation_method: "file".to_string(),
        revocations: 0,
        key_hash: key_hash.clone(),
        note: Some("Licence de test".to_string()),
        created_by: Some("admin".to_string()),
        id_etablissement: Some(etablissement_id.clone()),
        synced: 0,
        sync_date: None,
    };

    // ✅ Chiffrer avant insertion
    let key = key_manager.get_current_key();
    let encrypted_key = activation_key_plain.encrypt(&key.key)
        .map_err(|e| format!("Erreur chiffrement: {}", e))?;

    // ✅ INSERT CORRIGÉ - 18 colonnes = 18 valeurs
    let row = sqlx::query(
        r#"
        INSERT INTO activation_keys (
            key_text, school_name, plan, status,
            created_at, expires_at, uses,
            hw_lock, two_fa, ip_restrict, sec_score,
            fingerprint, activation_method, revocations,
            key_hash, note, created_by, id_etablissement
        ) VALUES (?, ?, ?, 'active', ?, ?, 0, ?, ?, ?, ?, ?, ?, 0, ?, ?, ?, ?)
        RETURNING 
            id, key_text, school_name, plan, status,
            created_at, expires_at, uses,
            hw_lock, two_fa, ip_restrict, sec_score,
            fingerprint, activation_method, revocations,
            key_hash, note, created_by, id_etablissement
        "#
    )
    .bind(&encrypted_key.key_text)              // 1 - key_text
    .bind(&encrypted_key.school_name)           // 2 - school_name
    .bind(&encrypted_key.plan)                  // 3 - plan
    .bind(&encrypted_key.created_at)            // 4 - created_at
    .bind(&encrypted_key.expires_at)            // 5 - expires_at
    .bind(0)                                    // 6 - uses
    .bind(encrypted_key.hw_lock)                // 7 - hw_lock
    .bind(encrypted_key.two_fa)                 // 8 - two_fa
    .bind(encrypted_key.ip_restrict)            // 9 - ip_restrict
    .bind(encrypted_key.sec_score)              // 10 - sec_score
    .bind(&encrypted_key.fingerprint)           // 11 - fingerprint
    .bind(&encrypted_key.activation_method)     // 12 - activation_method
    .bind(0)                                    // 13 - revocations
    .bind(&encrypted_key.key_hash)              // 14 - key_hash
    .bind(&encrypted_key.note)                  // 15 - note
    .bind(&encrypted_key.created_by)            // 16 - created_by
    .bind(&encrypted_key.id_etablissement)      // 17 - id_etablissement
    .fetch_one(&*pool.inner())
    .await
    .map_err(|e| {
        error!("❌ CREATE_TEST_LICENCE ERROR: {:?}", e);
        e.to_string()
    })?;

    let activation_key = ActivationKey {
        id: row.get("id"),
        key_text: row.get("key_text"),
        school_name: row.get("school_name"),
        plan: row.get("plan"),
        status: row.get("status"),
        created_at: row.get("created_at"),
        expires_at: row.get("expires_at"),
        uses: row.get("uses"),
        hw_lock: row.get("hw_lock"),
        two_fa: row.get("two_fa"),
        secret_2fa: row.get("secret_2fa"),
        ip_restrict: row.get("ip_restrict"),
        auto_revoke: row.get("auto_revoke"),
        sec_score: row.get("sec_score"),
        fingerprint: row.get("fingerprint"),
        activation_method: row.get("activation_method"),
        revocations: row.get("revocations"),
        key_hash: row.get("key_hash"),
        note: row.get("note"),
        created_by: row.get("created_by"),
        id_etablissement: row.get("id_etablissement"),
        synced: row.get("synced"),
        sync_date: row.get("sync_date"),
    };
    
    info!("✅ TEST ACTIVATION KEY CREATED: id={}, key={}", activation_key.id, activation_key.key_text);

    // ✅ Créer la licence dans la table licences
    let licence_uuid = Uuid::new_v4().to_string();
    let date_fin = Utc::now() + Duration::days(30);
    let date_fin_str = date_fin.to_rfc3339();

    let _ = sqlx::query(
        r#"
        INSERT INTO licences (
            licence_id, licence_key, id_etablissement, 
            type_licence, statut, date_expiration,
            activations_max, activations_utilisees, duree,
            created_at, updated_at
        ) VALUES (?, ?, ?, 'EDUCATION', 'ACTIVE', ?, 5, 0, 'MENSUEL', ?, ?)
        "#
    )
    .bind(&licence_uuid)
    .bind(&activation_key.key_text)
    .bind(&etablissement_id)
    .bind(&date_fin_str)
    .bind(&now)
    .bind(&now)
    .execute(&*pool.inner())
    .await
    .map_err(|e| {
        error!("❌ LICENCE INSERT ERROR: {:?}", e);
        e.to_string()
    })?;

    info!("✅ TEST LICENCE INSERTED: {}", licence_uuid);

    // ✅ Créer l'abonnement
    let abonnement_id = Uuid::new_v4().to_string();
    let montant = 25000;

    let _ = sqlx::query(
        r#"
        INSERT INTO abonnements (
            abonnement_id, id_etablissement, licence_id, 
            plan, duree, montant_original, montant_remise, montant_final,
            devise, date_debut, date_prochain_paiement, date_fin,
            statut, renouvellement_auto, metadata, created_at, updated_at
        ) VALUES (?, ?, ?, ?, 'MENSUEL', ?, 0, ?, 'XOF', ?, ?, ?, 'ACTIF', 1, ?, ?, ?)
        "#
    )
    .bind(&abonnement_id)
    .bind(&etablissement_id)
    .bind(&licence_uuid)
    .bind(&activation_key.plan)
    .bind(montant)
    .bind(montant)
    .bind(&now)
    .bind(&now)
    .bind(&date_fin_str)
    .bind(json!({
        "created_from": "test_licence_creation",
        "licence_key": activation_key.key_text,
    }).to_string())
    .bind(&now)
    .bind(&now)
    .execute(&*pool.inner())
    .await
    .map_err(|e| {
        error!("❌ TEST ABONNEMENT CREATE ERROR: {:?}", e);
        e.to_string()
    })?;

    info!("✅ TEST ABONNEMENT CREATED: {}", abonnement_id);
    
    Ok(json!({
        "success": true,
        "activation_key": activation_key,
        "licence_id": licence_uuid,
        "abonnement_id": abonnement_id,
        "expires_at": date_fin_str,
        "days": 30,
        "message": format!("Licence et abonnement de test créés pour {}", activation_key.school_name)
    }))
}