// src/database/local/repositories/etablissement.rs - AVEC CHIFFREMENT (CORRIGÉ)

use sqlx::{SqlitePool, Row};
use crate::models::etablissement::{Etablissement, EtablissementEncrypted};
use crate::crypto::CryptoKeyManager;
use anyhow::Result;
use log::{info, warn};
use uuid::Uuid;

// ================================================================
// GET - Récupération des établissements (AVEC DÉCHIFFREMENT)
// ================================================================

/// ✅ Récupère tous les établissements non synchronisés (AVEC DÉCHIFFREMENT)
pub async fn get_unsynced(
    pool: &SqlitePool,
    key_manager: &CryptoKeyManager,
) -> Result<Vec<Etablissement>> {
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
        WHERE synced = 0
        "#
    )
    .fetch_all(pool)
    .await?;

    let key = key_manager.get_current_key();
    let mut etablissements = Vec::new();

    for row in rows {
        // ✅ Lire les données chiffrées comme Vec<u8> (BLOB)
        let encrypted = EtablissementEncrypted {
            id_etablissement: row.get("id_etablissement"),
            nom: row.get("nom"),                    // ✅ Vec<u8> (BLOB)
            sigle: row.get("sigle"),                // ✅ Option<Vec<u8>> (BLOB)
            numero_agrement: row.get("numero_agrement"), // ✅ Vec<u8> (BLOB)
            numero_fiscal: row.get("numero_fiscal"), // ✅ Vec<u8> (BLOB)
            registre_commerciale: row.get("registre_commerciale"), // ✅ Option<Vec<u8>> (BLOB)
            type_etablissement: row.get("type_etablissement"), // ✅ Vec<u8> (BLOB)
            statut_juridique: row.get("statut_juridique"), // ✅ Vec<u8> (BLOB)
            pays: row.get("pays"),                  // ✅ Vec<u8> (BLOB)
            region: row.get("region"),              // ✅ Vec<u8> (BLOB)
            ville: row.get("ville"),                // ✅ Vec<u8> (BLOB)
            commune: row.get("commune"),            // ✅ Option<Vec<u8>> (BLOB)
            quartier: row.get("quartier"),          // ✅ Option<Vec<u8>> (BLOB)
            adresse: row.get("adresse"),            // ✅ Vec<u8> (BLOB)
            code_postal: row.get("code_postal"),    // ✅ Option<Vec<u8>> (BLOB)
            telephone_principal: row.get("telephone_principal"), // ✅ Vec<u8> (BLOB)
            telephone_secondaire: row.get("telephone_secondaire"), // ✅ Option<Vec<u8>> (BLOB)
            email: row.get("email"),                // ✅ Option<Vec<u8>> (BLOB)
            site_web: row.get("site_web"),          // ✅ Option<Vec<u8>> (BLOB)
            annee_scolaire_debut: row.get("annee_scolaire_debut"), // ✅ Vec<u8> (BLOB)
            annee_scolaire_fin: row.get("annee_scolaire_fin"), // ✅ Vec<u8> (BLOB)
            statut: row.get("statut"),              // ✅ Vec<u8> (BLOB)
            date_creation: row.get("date_creation"), // ✅ Vec<u8> (BLOB)
            date_modification: row.get("date_modification"), // ✅ Option<Vec<u8>> (BLOB)
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
        };

        // ✅ Déchiffrer
        match encrypted.decrypt(&key.key) {
            Ok(mut etab) => {
                // ✅ Générer un UUID si l'ID est vide
                if etab.id_etablissement.is_empty() {
                    let new_id = Uuid::new_v4().to_string();
                    warn!("🆔 ID d'établissement vide pour '{}', génération: {}", etab.nom, new_id);

                    let now = chrono::Utc::now().to_rfc3339();
                    sqlx::query(
                        r#"
                        UPDATE Etablissement 
                        SET id_etablissement = ?, sync_date = ? 
                        WHERE id_etablissement = '' AND nom = ?
                        "#
                    )
                    .bind(&new_id)
                    .bind(&now)
                    .bind(&etab.nom)
                    .execute(pool)
                    .await?;

                    etab.id_etablissement = new_id;
                    info!("✅ ID généré et mis à jour pour '{}'", etab.nom);
                }

                etablissements.push(etab);
            }
            Err(e) => {
                warn!("⚠️ Erreur déchiffrement établissement {}: {}", 
                    row.get::<String, _>("id_etablissement"), e);
            }
        }
    }

    info!("📤 {} établissements non synchronisés récupérés", etablissements.len());
    Ok(etablissements)
}

/// ✅ Récupère un établissement par son ID (AVEC DÉCHIFFREMENT)
pub async fn get_by_id(
    pool: &SqlitePool,
    id: &str,
    key_manager: &CryptoKeyManager,
) -> Result<Option<Etablissement>> {
    let row = sqlx::query(
        r#"
        SELECT 
            id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
            registre_commerciale, type_etablissement, statut_juridique,
            pays, region, ville, commune, quartier, adresse, code_postal,
            telephone_principal, telephone_secondaire, email, site_web,
            annee_scolaire_debut, annee_scolaire_fin, statut,
            date_creation, date_modification, synced, sync_date
        FROM Etablissement 
        WHERE id_etablissement = ?
        "#
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    if let Some(row) = row {
        let key = key_manager.get_current_key();
        // ✅ Lire les données chiffrées comme Vec<u8> (BLOB)
        let encrypted = EtablissementEncrypted {
            id_etablissement: row.get("id_etablissement"),
            nom: row.get("nom"),                    // ✅ Vec<u8> (BLOB)
            sigle: row.get("sigle"),                // ✅ Option<Vec<u8>> (BLOB)
            numero_agrement: row.get("numero_agrement"), // ✅ Vec<u8> (BLOB)
            numero_fiscal: row.get("numero_fiscal"), // ✅ Vec<u8> (BLOB)
            registre_commerciale: row.get("registre_commerciale"), // ✅ Option<Vec<u8>> (BLOB)
            type_etablissement: row.get("type_etablissement"), // ✅ Vec<u8> (BLOB)
            statut_juridique: row.get("statut_juridique"), // ✅ Vec<u8> (BLOB)
            pays: row.get("pays"),                  // ✅ Vec<u8> (BLOB)
            region: row.get("region"),              // ✅ Vec<u8> (BLOB)
            ville: row.get("ville"),                // ✅ Vec<u8> (BLOB)
            commune: row.get("commune"),            // ✅ Option<Vec<u8>> (BLOB)
            quartier: row.get("quartier"),          // ✅ Option<Vec<u8>> (BLOB)
            adresse: row.get("adresse"),            // ✅ Vec<u8> (BLOB)
            code_postal: row.get("code_postal"),    // ✅ Option<Vec<u8>> (BLOB)
            telephone_principal: row.get("telephone_principal"), // ✅ Vec<u8> (BLOB)
            telephone_secondaire: row.get("telephone_secondaire"), // ✅ Option<Vec<u8>> (BLOB)
            email: row.get("email"),                // ✅ Option<Vec<u8>> (BLOB)
            site_web: row.get("site_web"),          // ✅ Option<Vec<u8>> (BLOB)
            annee_scolaire_debut: row.get("annee_scolaire_debut"), // ✅ Vec<u8> (BLOB)
            annee_scolaire_fin: row.get("annee_scolaire_fin"), // ✅ Vec<u8> (BLOB)
            statut: row.get("statut"),              // ✅ Vec<u8> (BLOB)
            date_creation: row.get("date_creation"), // ✅ Vec<u8> (BLOB)
            date_modification: row.get("date_modification"), // ✅ Option<Vec<u8>> (BLOB)
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
        };

        let etab = encrypted.decrypt(&key.key)?;
        Ok(Some(etab))
    } else {
        Ok(None)
    }
}

// ================================================================
// UPSERT - Insertion/Mise à jour (AVEC CHIFFREMENT)
// ================================================================

/// ✅ Insère ou met à jour un établissement (AVEC CHIFFREMENT)
pub async fn upsert(
    pool: &SqlitePool,
    etab: &Etablissement,
    key_manager: &CryptoKeyManager,
) -> Result<()> {
    let _now = chrono::Utc::now().to_rfc3339();
    
    // ✅ Générer un ID si vide
    let id_etablissement = if etab.id_etablissement.is_empty() {
        let new_id = Uuid::new_v4().to_string();
        info!("🆔 ID généré pour upsert: {}", new_id);
        new_id
    } else {
        etab.id_etablissement.clone()
    };
    
    // ✅ Cloner avec l'ID corrigé
    let mut etab_clone = etab.clone();
    etab_clone.id_etablissement = id_etablissement.clone();
    
    // ✅ Chiffrer avant insertion
    let key = key_manager.get_current_key();
    let encrypted = etab_clone.encrypt(&key.key)?;
    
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
        ON CONFLICT (id_etablissement) DO UPDATE SET
            nom = EXCLUDED.nom,
            sigle = EXCLUDED.sigle,
            numero_agrement = EXCLUDED.numero_agrement,
            numero_fiscal = EXCLUDED.numero_fiscal,
            registre_commerciale = EXCLUDED.registre_commerciale,
            type_etablissement = EXCLUDED.type_etablissement,
            statut_juridique = EXCLUDED.statut_juridique,
            pays = EXCLUDED.pays,
            region = EXCLUDED.region,
            ville = EXCLUDED.ville,
            commune = EXCLUDED.commune,
            quartier = EXCLUDED.quartier,
            adresse = EXCLUDED.adresse,
            code_postal = EXCLUDED.code_postal,
            telephone_principal = EXCLUDED.telephone_principal,
            telephone_secondaire = EXCLUDED.telephone_secondaire,
            email = EXCLUDED.email,
            site_web = EXCLUDED.site_web,
            annee_scolaire_debut = EXCLUDED.annee_scolaire_debut,
            annee_scolaire_fin = EXCLUDED.annee_scolaire_fin,
            statut = EXCLUDED.statut,
            date_modification = EXCLUDED.date_modification,
            synced = EXCLUDED.synced,
            sync_date = EXCLUDED.sync_date
        "#
    )
    .bind(&encrypted.id_etablissement)
    .bind(&encrypted.nom)
    .bind(&encrypted.sigle)
    .bind(&encrypted.numero_agrement)
    .bind(&encrypted.numero_fiscal)
    .bind(&encrypted.registre_commerciale)
    .bind(&encrypted.type_etablissement)
    .bind(&encrypted.statut_juridique)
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
    .bind(&encrypted.statut)
    .bind(&encrypted.date_creation)
    .bind(&encrypted.date_modification)
    .bind(etab.synced)
    .bind(&etab.sync_date)
    .execute(pool)
    .await?;

    info!("✅ Établissement upserté (chiffré): {} ({})", etab.nom, id_etablissement);
    Ok(())
}

// ================================================================
// SYNC - Marqueurs de synchronisation
// ================================================================

/// ✅ Marque un établissement comme synchronisé
pub async fn mark_synced(pool: &SqlitePool, id: &str) -> Result<()> {
    let now = chrono::Utc::now().to_rfc3339();
    
    sqlx::query(
        r#"
        UPDATE Etablissement 
        SET synced = 1, sync_date = ? 
        WHERE id_etablissement = ?
        "#
    )
    .bind(&now)
    .bind(id)
    .execute(pool)
    .await?;

    info!("✅ Établissement marqué synchronisé: {}", id);
    Ok(())
}