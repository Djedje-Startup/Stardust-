// src/database/remote/repositories/etablissement.rs - AVEC CHIFFREMENT (CORRIGÉ)

use sqlx::{PgPool, Row, Executor, Postgres};
use crate::models::etablissement::{Etablissement, EtablissementEncrypted};
use crate::crypto::CryptoKeyManager;
use anyhow::Result;
use log::{info, error, warn};
use uuid::Uuid;

// ================================================================
// GET - Récupération des établissements (AVEC DÉCHIFFREMENT)
// ================================================================

/// ✅ Récupère tous les établissements depuis PostgreSQL (AVEC DÉCHIFFREMENT)
/// ✅ CORRIGÉ: Convertit UUID → String, TIMESTAMPTZ → String et déchiffre
pub async fn get_all(
    pool: &PgPool,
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
        ORDER BY date_creation DESC
        "#
    )
    .fetch_all(pool)
    .await?;

    let key = key_manager.get_current_key();
    let mut etablissements = Vec::new();

    for row in rows {
        // ✅ Lire les données chiffrées comme Vec<u8> (BYTEA)
        let encrypted = EtablissementEncrypted {
            id_etablissement: row.get("id_etablissement"),
            nom: row.get("nom"),                    // ✅ Vec<u8> (BYTEA)
            sigle: row.get("sigle"),                // ✅ Option<Vec<u8>> (BYTEA)
            numero_agrement: row.get("numero_agrement"), // ✅ Vec<u8> (BYTEA)
            numero_fiscal: row.get("numero_fiscal"), // ✅ Vec<u8> (BYTEA)
            registre_commerciale: row.get("registre_commerciale"), // ✅ Option<Vec<u8>> (BYTEA)
            type_etablissement: row.get("type_etablissement"), // ✅ Vec<u8> (BYTEA)
            statut_juridique: row.get("statut_juridique"), // ✅ Vec<u8> (BYTEA)
            pays: row.get("pays"),                  // ✅ Vec<u8> (BYTEA)
            region: row.get("region"),              // ✅ Vec<u8> (BYTEA)
            ville: row.get("ville"),                // ✅ Vec<u8> (BYTEA)
            commune: row.get("commune"),            // ✅ Option<Vec<u8>> (BYTEA)
            quartier: row.get("quartier"),          // ✅ Option<Vec<u8>> (BYTEA)
            adresse: row.get("adresse"),            // ✅ Vec<u8> (BYTEA)
            code_postal: row.get("code_postal"),    // ✅ Option<Vec<u8>> (BYTEA)
            telephone_principal: row.get("telephone_principal"), // ✅ Vec<u8> (BYTEA)
            telephone_secondaire: row.get("telephone_secondaire"), // ✅ Option<Vec<u8>> (BYTEA)
            email: row.get("email"),                // ✅ Option<Vec<u8>> (BYTEA)
            site_web: row.get("site_web"),          // ✅ Option<Vec<u8>> (BYTEA)
            annee_scolaire_debut: row.get("annee_scolaire_debut"), // ✅ Vec<u8> (BYTEA)
            annee_scolaire_fin: row.get("annee_scolaire_fin"), // ✅ Vec<u8> (BYTEA)
            statut: row.get("statut"),              // ✅ Vec<u8> (BYTEA)
            date_creation: row.get("date_creation"), // ✅ Vec<u8> (BYTEA)
            date_modification: row.get("date_modification"), // ✅ Option<Vec<u8>> (BYTEA)
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
        };

        // ✅ Déchiffrer
        match encrypted.decrypt(&key.key) {
            Ok(mut etab) => {
                // ✅ Convertir l'ID PostgreSQL (UUID) en String
                let id_uuid: Uuid = row.get("id_etablissement");
                etab.id_etablissement = id_uuid.to_string();
                
                // ✅ Convertir les dates TIMESTAMPTZ en String
                let date_creation: chrono::DateTime<chrono::Utc> = row.get("date_creation");
                etab.date_creation = date_creation.to_rfc3339();
                
                let date_modification: Option<chrono::DateTime<chrono::Utc>> = row.get("date_modification");
                etab.date_modification = date_modification.map(|d| d.to_rfc3339());
                
                let sync_date: Option<chrono::DateTime<chrono::Utc>> = row.get("sync_date");
                etab.sync_date = sync_date.map(|d| d.to_rfc3339());
                
                etablissements.push(etab);
            }
            Err(e) => {
                let id: String = row.get("id_etablissement");
                warn!("⚠️ Erreur déchiffrement établissement {}: {}", id, e);
            }
        }
    }

    info!("📥 {} établissements récupérés depuis PostgreSQL", etablissements.len());
    Ok(etablissements)
}

/// ✅ Récupère un établissement par son ID (AVEC DÉCHIFFREMENT)
/// ✅ CORRIGÉ: Convertit UUID → String, TIMESTAMPTZ → String et déchiffre
pub async fn get_by_id(
    pool: &PgPool,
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
        WHERE id_etablissement = $1
        "#
    )
    .bind(id)
    .fetch_optional(pool)
    .await?;

    if let Some(row) = row {
        let key = key_manager.get_current_key();
        // ✅ Lire les données chiffrées comme Vec<u8> (BYTEA)
        let encrypted = EtablissementEncrypted {
            id_etablissement: row.get("id_etablissement"),
            nom: row.get("nom"),                    // ✅ Vec<u8> (BYTEA)
            sigle: row.get("sigle"),                // ✅ Option<Vec<u8>> (BYTEA)
            numero_agrement: row.get("numero_agrement"), // ✅ Vec<u8> (BYTEA)
            numero_fiscal: row.get("numero_fiscal"), // ✅ Vec<u8> (BYTEA)
            registre_commerciale: row.get("registre_commerciale"), // ✅ Option<Vec<u8>> (BYTEA)
            type_etablissement: row.get("type_etablissement"), // ✅ Vec<u8> (BYTEA)
            statut_juridique: row.get("statut_juridique"), // ✅ Vec<u8> (BYTEA)
            pays: row.get("pays"),                  // ✅ Vec<u8> (BYTEA)
            region: row.get("region"),              // ✅ Vec<u8> (BYTEA)
            ville: row.get("ville"),                // ✅ Vec<u8> (BYTEA)
            commune: row.get("commune"),            // ✅ Option<Vec<u8>> (BYTEA)
            quartier: row.get("quartier"),          // ✅ Option<Vec<u8>> (BYTEA)
            adresse: row.get("adresse"),            // ✅ Vec<u8> (BYTEA)
            code_postal: row.get("code_postal"),    // ✅ Option<Vec<u8>> (BYTEA)
            telephone_principal: row.get("telephone_principal"), // ✅ Vec<u8> (BYTEA)
            telephone_secondaire: row.get("telephone_secondaire"), // ✅ Option<Vec<u8>> (BYTEA)
            email: row.get("email"),                // ✅ Option<Vec<u8>> (BYTEA)
            site_web: row.get("site_web"),          // ✅ Option<Vec<u8>> (BYTEA)
            annee_scolaire_debut: row.get("annee_scolaire_debut"), // ✅ Vec<u8> (BYTEA)
            annee_scolaire_fin: row.get("annee_scolaire_fin"), // ✅ Vec<u8> (BYTEA)
            statut: row.get("statut"),              // ✅ Vec<u8> (BYTEA)
            date_creation: row.get("date_creation"), // ✅ Vec<u8> (BYTEA)
            date_modification: row.get("date_modification"), // ✅ Option<Vec<u8>> (BYTEA)
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
        };

        // ✅ Déchiffrer
        match encrypted.decrypt(&key.key) {
            Ok(mut etab) => {
                // ✅ Convertir l'ID PostgreSQL (UUID) en String
                let id_uuid: Uuid = row.get("id_etablissement");
                etab.id_etablissement = id_uuid.to_string();
                
                // ✅ Convertir les dates TIMESTAMPTZ en String
                let date_creation: chrono::DateTime<chrono::Utc> = row.get("date_creation");
                etab.date_creation = date_creation.to_rfc3339();
                
                let date_modification: Option<chrono::DateTime<chrono::Utc>> = row.get("date_modification");
                etab.date_modification = date_modification.map(|d| d.to_rfc3339());
                
                let sync_date: Option<chrono::DateTime<chrono::Utc>> = row.get("sync_date");
                etab.sync_date = sync_date.map(|d| d.to_rfc3339());
                
                Ok(Some(etab))
            }
            Err(e) => {
                warn!("⚠️ Erreur déchiffrement établissement {}: {}", id, e);
                Ok(None)
            }
        }
    } else {
        Ok(None)
    }
}

// ================================================================
// UPSERT - Insertion/Mise à jour (AVEC CHIFFREMENT)
// ================================================================

/// ✅ Insère ou met à jour un établissement dans PostgreSQL (AVEC CHIFFREMENT)
/// ✅ CORRIGÉ: Convertit l'ID en UUID, dates en TIMESTAMPTZ et chiffre
pub async fn upsert<'a, E>(
    executor: E,
    etab: &Etablissement,
    key_manager: &CryptoKeyManager,
) -> Result<()>
where
    E: Executor<'a, Database = Postgres>,
{
    // ✅ Convertir l'ID en UUID
    let id_uuid = match Uuid::parse_str(&etab.id_etablissement) {
        Ok(uuid) => uuid,
        Err(_) => {
            let new_id = Uuid::new_v4();
            warn!("🆔 ID invalide '{}', remplacement par {}", etab.id_etablissement, new_id);
            new_id
        }
    };
    
    // ✅ Convertir les dates en TIMESTAMPTZ
    let created_at = chrono::DateTime::parse_from_rfc3339(&etab.date_creation)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now());
    
    let updated_at = etab.date_modification.as_ref()
        .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc));
    
    let sync_date = etab.sync_date.as_ref()
        .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc));
    
    // ✅ Chiffrer avant insertion
    let key = key_manager.get_current_key();
    let encrypted = etab.encrypt(&key.key)?;
    
    info!("📝 Upsert établissement (chiffré): {} ({})", etab.nom, id_uuid);
    
    let result = sqlx::query(
        r#"
        INSERT INTO Etablissement (
            id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
            registre_commerciale, type_etablissement, statut_juridique,
            pays, region, ville, commune, quartier, adresse, code_postal,
            telephone_principal, telephone_secondaire, email, site_web,
            annee_scolaire_debut, annee_scolaire_fin, statut,
            date_creation, date_modification, synced, sync_date
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26)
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
    .bind(id_uuid)  // ✅ UUID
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
    .bind(created_at)  // ✅ TIMESTAMPTZ
    .bind(updated_at)  // ✅ TIMESTAMPTZ
    .bind(1)  // synced
    .bind(sync_date)   // ✅ TIMESTAMPTZ
    .execute(executor)
    .await;

    match result {
        Ok(_) => {
            info!("✅ Établissement synchronisé vers PostgreSQL (chiffré): {} ({})", etab.nom, id_uuid);
            Ok(())
        }
        Err(e) => {
            error!("❌ Erreur upsert établissement {}: {}", id_uuid, e);
            Err(e.into())
        }
    }
}

/// ✅ Version simplifiée pour PgPool (AVEC CHIFFREMENT)
pub async fn upsert_simple(
    pool: &PgPool,
    etab: &Etablissement,
    key_manager: &CryptoKeyManager,
) -> Result<()> {
    upsert(pool, etab, key_manager).await
}

/// ✅ Insère ou met à jour plusieurs établissements en batch (AVEC CHIFFREMENT)
pub async fn upsert_batch(
    pool: &PgPool,
    etablissements: &[Etablissement],
    key_manager: &CryptoKeyManager,
) -> Result<usize> {
    if etablissements.is_empty() {
        return Ok(0);
    }

    info!("📤 Upsert batch de {} établissements (chiffré)", etablissements.len());
    
    let mut tx = pool.begin().await?;
    let mut success_count = 0;
    let mut errors = Vec::new();

    for etab in etablissements {
        match upsert(&mut *tx, etab, key_manager).await {
            Ok(_) => success_count += 1,
            Err(e) => {
                error!("❌ Erreur upsert {}: {}", etab.nom, e);
                errors.push(format!("{}: {}", etab.nom, e));
            }
        }
    }

    if !errors.is_empty() {
        error!("❌ Erreurs batch: {:?}", errors);
    }

    tx.commit().await?;
    
    info!("✅ {} établissements upsertés avec succès", success_count);
    Ok(success_count)
}

// ================================================================
// GET - Récupération des établissements modifiés (AVEC DÉCHIFFREMENT)
// ================================================================

/// ✅ Récupère les établissements modifiés depuis une date (AVEC DÉCHIFFREMENT)
/// ✅ CORRIGÉ: Convertit UUID → String, TIMESTAMPTZ → String et déchiffre
pub async fn get_updated_since(
    pool: &PgPool,
    since: &str,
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
        WHERE date_modification > $1 OR sync_date > $1
        ORDER BY date_modification DESC
        "#
    )
    .bind(since)
    .fetch_all(pool)
    .await?;

    let key = key_manager.get_current_key();
    let mut etablissements = Vec::new();

    for row in rows {
        // ✅ Lire les données chiffrées comme Vec<u8> (BYTEA)
        let encrypted = EtablissementEncrypted {
            id_etablissement: row.get("id_etablissement"),
            nom: row.get("nom"),                    // ✅ Vec<u8> (BYTEA)
            sigle: row.get("sigle"),                // ✅ Option<Vec<u8>> (BYTEA)
            numero_agrement: row.get("numero_agrement"), // ✅ Vec<u8> (BYTEA)
            numero_fiscal: row.get("numero_fiscal"), // ✅ Vec<u8> (BYTEA)
            registre_commerciale: row.get("registre_commerciale"), // ✅ Option<Vec<u8>> (BYTEA)
            type_etablissement: row.get("type_etablissement"), // ✅ Vec<u8> (BYTEA)
            statut_juridique: row.get("statut_juridique"), // ✅ Vec<u8> (BYTEA)
            pays: row.get("pays"),                  // ✅ Vec<u8> (BYTEA)
            region: row.get("region"),              // ✅ Vec<u8> (BYTEA)
            ville: row.get("ville"),                // ✅ Vec<u8> (BYTEA)
            commune: row.get("commune"),            // ✅ Option<Vec<u8>> (BYTEA)
            quartier: row.get("quartier"),          // ✅ Option<Vec<u8>> (BYTEA)
            adresse: row.get("adresse"),            // ✅ Vec<u8> (BYTEA)
            code_postal: row.get("code_postal"),    // ✅ Option<Vec<u8>> (BYTEA)
            telephone_principal: row.get("telephone_principal"), // ✅ Vec<u8> (BYTEA)
            telephone_secondaire: row.get("telephone_secondaire"), // ✅ Option<Vec<u8>> (BYTEA)
            email: row.get("email"),                // ✅ Option<Vec<u8>> (BYTEA)
            site_web: row.get("site_web"),          // ✅ Option<Vec<u8>> (BYTEA)
            annee_scolaire_debut: row.get("annee_scolaire_debut"), // ✅ Vec<u8> (BYTEA)
            annee_scolaire_fin: row.get("annee_scolaire_fin"), // ✅ Vec<u8> (BYTEA)
            statut: row.get("statut"),              // ✅ Vec<u8> (BYTEA)
            date_creation: row.get("date_creation"), // ✅ Vec<u8> (BYTEA)
            date_modification: row.get("date_modification"), // ✅ Option<Vec<u8>> (BYTEA)
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
        };

        match encrypted.decrypt(&key.key) {
            Ok(mut etab) => {
                let id_uuid: Uuid = row.get("id_etablissement");
                etab.id_etablissement = id_uuid.to_string();
                
                let date_creation: chrono::DateTime<chrono::Utc> = row.get("date_creation");
                etab.date_creation = date_creation.to_rfc3339();
                
                let date_modification: Option<chrono::DateTime<chrono::Utc>> = row.get("date_modification");
                etab.date_modification = date_modification.map(|d| d.to_rfc3339());
                
                let sync_date: Option<chrono::DateTime<chrono::Utc>> = row.get("sync_date");
                etab.sync_date = sync_date.map(|d| d.to_rfc3339());
                
                etablissements.push(etab);
            }
            Err(e) => {
                let id: String = row.get("id_etablissement");
                warn!("⚠️ Erreur déchiffrement établissement {}: {}", id, e);
            }
        }
    }

    info!("📥 {} établissements modifiés depuis {}", etablissements.len(), since);
    Ok(etablissements)
}

// ================================================================
// UTILITAIRES
// ================================================================

/// ✅ Vérifie si un établissement existe
pub async fn exists(pool: &PgPool, id: &str) -> Result<bool> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM Etablissement WHERE id_etablissement = $1"
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    
    Ok(count > 0)
}

/// ✅ Supprime un établissement (soft delete)
pub async fn soft_delete(pool: &PgPool, id: &str) -> Result<bool> {
    let result = sqlx::query(
        r#"
        UPDATE Etablissement 
        SET statut = 'INACTIF', date_modification = CURRENT_TIMESTAMP 
        WHERE id_etablissement = $1
        "#
    )
    .bind(id)
    .execute(pool)
    .await?;
    
    Ok(result.rows_affected() > 0)
}