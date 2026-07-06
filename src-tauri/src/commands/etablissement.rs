// src/commands/etablissement.rs - AVEC LOGS DÉTAILLÉS (CORRIGÉ - champs CHECK en clair)

use tauri::command;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use sqlx::Row;
use log::{info, error, warn};
use crate::crypto::CryptoKeyManager;

use crate::models::etablissement::{Etablissement, EtablissementEncrypted};

// ================================================================
// CONSTANTES POUR LA VALIDATION
// ================================================================

const VALID_TYPE_ETABLISSEMENT: [&str; 3] = ["PUBLIC", "PRIVE", "MIXTE"];
const VALID_STATUT_JURIDIQUE: [&str; 5] = ["SARL", "SA", "ASSOCIATION", "GIE", "AUTRE"];
const VALID_STATUT: [&str; 3] = ["ACTIF", "INACTIF", "EN_ATTENTE"];

/// ✅ Valide les données d'un établissement
fn validate_etablissement(etab: &Etablissement) -> Result<(), String> {
    if !VALID_TYPE_ETABLISSEMENT.contains(&etab.type_etablissement.as_str()) {
        return Err(format!(
            "type_etablissement '{}' invalide. Valeurs acceptées: {:?}",
            etab.type_etablissement, VALID_TYPE_ETABLISSEMENT
        ));
    }
    
    if !VALID_STATUT_JURIDIQUE.contains(&etab.statut_juridique.as_str()) {
        return Err(format!(
            "statut_juridique '{}' invalide. Valeurs acceptées: {:?}",
            etab.statut_juridique, VALID_STATUT_JURIDIQUE
        ));
    }
    
    if !VALID_STATUT.contains(&etab.statut.as_str()) {
        return Err(format!(
            "statut '{}' invalide. Valeurs acceptées: {:?}",
            etab.statut, VALID_STATUT
        ));
    }
    
    Ok(())
}

/// ✅ Normalise les valeurs pour correspondre aux CHECK constraints
fn normalize_etablissement(mut etab: Etablissement) -> Etablissement {
    // Mettre en majuscules
    etab.type_etablissement = etab.type_etablissement.to_uppercase();
    etab.statut_juridique = etab.statut_juridique.to_uppercase();
    etab.statut = etab.statut.to_uppercase();
    
    // Vérifier et corriger si nécessaire
    if !VALID_TYPE_ETABLISSEMENT.contains(&etab.type_etablissement.as_str()) {
        warn!("⚠️ type_etablissement '{}' corrigé en 'PRIVE'", etab.type_etablissement);
        etab.type_etablissement = "PRIVE".to_string();
    }
    
    if !VALID_STATUT_JURIDIQUE.contains(&etab.statut_juridique.as_str()) {
        warn!("⚠️ statut_juridique '{}' corrigé en 'AUTRE'", etab.statut_juridique);
        etab.statut_juridique = "AUTRE".to_string();
    }
    
    if !VALID_STATUT.contains(&etab.statut.as_str()) {
        warn!("⚠️ statut '{}' corrigé en 'ACTIF'", etab.statut);
        etab.statut = "ACTIF".to_string();
    }
    
    etab
}

// ================================================================
// COMMANDE - Récupérer tous les établissements
// ================================================================

#[command]
pub async fn get_all_etablissements(
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("📋 Récupérer tous les établissements (Stardust)");
    
    let rows = sqlx::query(
        r#"
        SELECT 
            id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
            registre_commerciale, type_etablissement, statut_juridique,
            pays, region, ville, commune, quartier, adresse, code_postal,
            telephone_principal, telephone_secondaire, email, site_web,
            annee_scolaire_debut, annee_scolaire_fin, statut,
            date_creation, date_modification, synced, sync_date
        FROM Etablissement
        ORDER BY date_creation DESC
        "#
    )
    .fetch_all(&*pool)
    .await
    .map_err(|e| {
        error!("❌ Erreur récupération établissements: {}", e);
        e.to_string()
    })?;

    let key = key_manager.get_current_key();
    let mut etablissements = Vec::new();

    for row in rows {
        // ✅ Lecture correcte : champs CHECK en clair (String), autres en Vec<u8> (BLOB)
        let encrypted = EtablissementEncrypted {
            id_etablissement: row.get("id_etablissement"),
            // ✅ Champs chiffrés : Vec<u8> (BLOB)
            nom: row.get("nom"),
            sigle: row.get("sigle"),
            numero_agrement: row.get("numero_agrement"),
            numero_fiscal: row.get("numero_fiscal"),
            registre_commerciale: row.get("registre_commerciale"),
            // ✅ EN CLAIR - String (CHECK constraints)
            type_etablissement: row.get("type_etablissement"),
            statut_juridique: row.get("statut_juridique"),
            // ✅ Champs chiffrés : Vec<u8> (BLOB)
            pays: row.get("pays"),
            region: row.get("region"),
            ville: row.get("ville"),
            commune: row.get("commune"),
            quartier: row.get("quartier"),
            adresse: row.get("adresse"),
            code_postal: row.get("code_postal"),
            telephone_principal: row.get("telephone_principal"),
            telephone_secondaire: row.get("telephone_secondaire"),
            email: row.get("email"),
            site_web: row.get("site_web"),
            annee_scolaire_debut: row.get("annee_scolaire_debut"),
            annee_scolaire_fin: row.get("annee_scolaire_fin"),
            // ✅ EN CLAIR - String (CHECK constraints)
            statut: row.get("statut"),
            // ✅ Champs chiffrés : Vec<u8> (BLOB)
            date_creation: row.get("date_creation"),
            date_modification: row.get("date_modification"),
            // ✅ En clair
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
        };

        // ✅ Déchiffrer
        match encrypted.decrypt(&key.key) {
            Ok(etab) => {
                etablissements.push(json!({
                    "id_etablissement": etab.id_etablissement,
                    "nom": etab.nom,
                    "sigle": etab.sigle,
                    "type_etablissement": etab.type_etablissement,
                    "statut": etab.statut,
                    "pays": etab.pays,
                    "region": etab.region,
                    "ville": etab.ville,
                    "quartier": etab.quartier,
                    "telephone_principal": etab.telephone_principal,
                    "email": etab.email,
                    "date_creation": etab.date_creation,
                    "synced": etab.synced,
                    "sync_date": etab.sync_date,
                }));
            }
            Err(e) => {
                error!("❌ Erreur déchiffrement établissement {}: {}", 
                    row.get::<String, _>("id_etablissement"), e);
                // Continuer avec les autres
            }
        }
    }

    info!("✅ {} établissements récupérés", etablissements.len());
    
    Ok(json!({
        "success": true,
        "data": etablissements
    }))
}

// ================================================================
// COMMANDE - Force sync
// ================================================================

#[command]
pub async fn force_sync_etablissements(
    _pool: tauri::State<'_, SqlitePool>,
    _key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("🔄 Force sync des établissements (Stardust)");
    
    // TODO: Implémenter la sync forcée
    Ok(json!({
        "success": true,
        "message": "Synchronisation forcée lancée (à implémenter)"
    }))
}

// ================================================================
// FONCTION UTILITAIRE - Créer un établissement avec validation
// ================================================================

/// ✅ Crée un Etablissement avec des valeurs par défaut valides
pub fn create_valid_etablissement(
    id_etablissement: String,
    nom: String,
) -> Etablissement {
    let now = chrono::Utc::now().to_rfc3339();
    
    Etablissement {
        id_etablissement,
        nom,
        sigle: None,
        numero_agrement: format!("AGR-{}", uuid::Uuid::new_v4().simple()),
        numero_fiscal: format!("FISC-{}", uuid::Uuid::new_v4().simple()),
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
        date_creation: now,
        date_modification: None,
        synced: 0,
        sync_date: None,
    }
}

// ================================================================
// FONCTION UTILITAIRE - Normaliser un EtablissementInfo
// ================================================================

/// ✅ Normalise un EtablissementInfo pour qu'il soit valide
pub fn normalize_etablissement_info(
    mut info: crate::models::etablissement::EtablissementInfo,
) -> crate::models::etablissement::EtablissementInfo {
    info.type_etablissement = info.type_etablissement.to_uppercase();
    info.statut_juridique = info.statut_juridique.to_uppercase();
    info.statut = info.statut.to_uppercase();
    
    if !VALID_TYPE_ETABLISSEMENT.contains(&info.type_etablissement.as_str()) {
        info.type_etablissement = "PRIVE".to_string();
    }
    
    if !VALID_STATUT_JURIDIQUE.contains(&info.statut_juridique.as_str()) {
        info.statut_juridique = "AUTRE".to_string();
    }
    
    if !VALID_STATUT.contains(&info.statut.as_str()) {
        info.statut = "ACTIF".to_string();
    }
    
    info
}