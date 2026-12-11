// // src/database/remote/repositories/etablissement.rs - CORRIGÉ POUR LES TYPES MIXTES

// use sqlx::{PgPool, Row, Executor, Postgres};
// use crate::models::etablissement::{Etablissement, EtablissementEncrypted};
// use crate::crypto::CryptoKeyManager;
// use anyhow::Result;
// use log::{info, error, warn};
// use uuid::Uuid;
// use crate::crypto::SmartEncryption;

// // ================================================================
// // FONCTION HELPER - Déchiffrer une colonne BYTEA ou utiliser TEXT directement
// // ================================================================

// /// ✅ Essaye de déchiffrer une colonne BYTEA, ou utilise TEXT directement
// fn decrypt_or_use_text(row: &sqlx::postgres::PgRow, column: &str, key: &[u8]) -> String {
//     // ✅ Essayer de lire comme BYTEA (Vec<u8>) - données chiffrées
//     if let Ok(data) = row.try_get::<Vec<u8>, _>(column) {
//         // Essayer de déchiffrer
//         match SmartEncryption::decrypt_smart(&data, key) {
//             Ok((decrypted, _)) => {
//                 return String::from_utf8(decrypted).unwrap_or_default();
//             }
//             Err(e) => {
//                 warn!("⚠️ Erreur déchiffrement colonne {}: {}, utilisation brute", column, e);
//                 return String::from_utf8(data).unwrap_or_default();
//             }
//         }
//     }
    
//     // ✅ Sinon, lire comme TEXT (String) - données en clair
//     if let Ok(text) = row.try_get::<String, _>(column) {
//         // Essayer de déchiffrer (au cas où le texte serait du JSON chiffré)
//         match SmartEncryption::decrypt_smart(text.as_bytes(), key) {
//             Ok((decrypted, _)) => {
//                 return String::from_utf8(decrypted).unwrap_or(text);
//             }
//             Err(_) => {
//                 return text;
//             }
//         }
//     }
    
//     String::new()
// }

// /// ✅ Fonction helper pour les colonnes Option
// fn decrypt_or_use_text_option(row: &sqlx::postgres::PgRow, column: &str, key: &[u8]) -> Option<String> {
//     // Essayer de lire comme BYTEA Option
//     if let Ok(Some(data)) = row.try_get::<Option<Vec<u8>>, _>(column) {
//         match SmartEncryption::decrypt_smart(&data, key) {
//             Ok((decrypted, _)) => {
//                 return Some(String::from_utf8(decrypted).unwrap_or_default());
//             }
//             Err(e) => {
//                 warn!("⚠️ Erreur déchiffrement colonne {}: {}", column, e);
//                 return Some(String::from_utf8(data).unwrap_or_default());
//             }
//         }
//     }
    
//     // Sinon, lire comme TEXT Option
//     if let Ok(Some(text)) = row.try_get::<Option<String>, _>(column) {
//         // Essayer de déchiffrer
//         match SmartEncryption::decrypt_smart(text.as_bytes(), key) {
//             Ok((decrypted, _)) => {
//                 return Some(String::from_utf8(decrypted).unwrap_or(text));
//             }
//             Err(_) => {
//                 return Some(text);
//             }
//         }
//     }
    
//     None
// }

// // ================================================================
// // GET - Récupération des établissements (AVEC DÉCHIFFREMENT)
// // ================================================================

// /// ✅ Récupère tous les établissements depuis PostgreSQL
// pub async fn get_all(
//     pool: &PgPool,
//     key_manager: &CryptoKeyManager,
// ) -> Result<Vec<Etablissement>> {
//     let rows = sqlx::query(
//         r#"
//         SELECT 
//             id_etablissement::TEXT as id_etablissement,
//             nom, sigle, numero_agrement, numero_fiscal,
//             registre_commerciale, type_etablissement, statut_juridique,
//             pays, region, ville, commune, quartier, adresse, code_postal,
//             telephone_principal, telephone_secondaire, email, site_web,
//             annee_scolaire_debut, annee_scolaire_fin, statut,
//             date_creation, date_modification, synced, sync_date
//         FROM Etablissement
//         ORDER BY date_creation DESC
//         "#
//     )
//     .fetch_all(pool)
//     .await?;

//     let key = key_manager.get_current_key();
//     let mut etablissements = Vec::new();

//     for row in rows {
//         // ✅ Lire l'ID comme String (CAST déjà fait)
//         let id_etablissement: String = row.get("id_etablissement");
        
//         // ✅ Déchiffrer chaque colonne (BYTEA ou TEXT)
//         let nom = decrypt_or_use_text(&row, "nom", &key.key);
//         let sigle = decrypt_or_use_text_option(&row, "sigle", &key.key);
//         let numero_agrement = decrypt_or_use_text(&row, "numero_agrement", &key.key);
//         let numero_fiscal = decrypt_or_use_text(&row, "numero_fiscal", &key.key);
//         let registre_commerciale = decrypt_or_use_text_option(&row, "registre_commerciale", &key.key);
//         let type_etablissement = decrypt_or_use_text(&row, "type_etablissement", &key.key);
//         let statut_juridique = decrypt_or_use_text(&row, "statut_juridique", &key.key);
//         let pays = decrypt_or_use_text(&row, "pays", &key.key);
//         let region = decrypt_or_use_text(&row, "region", &key.key);
//         let ville = decrypt_or_use_text(&row, "ville", &key.key);
//         let commune = decrypt_or_use_text_option(&row, "commune", &key.key);
//         let quartier = decrypt_or_use_text_option(&row, "quartier", &key.key);
//         let adresse = decrypt_or_use_text(&row, "adresse", &key.key);
//         let code_postal = decrypt_or_use_text_option(&row, "code_postal", &key.key);
//         let telephone_principal = decrypt_or_use_text(&row, "telephone_principal", &key.key);
//         let telephone_secondaire = decrypt_or_use_text_option(&row, "telephone_secondaire", &key.key);
//         let email = decrypt_or_use_text_option(&row, "email", &key.key);
//         let site_web = decrypt_or_use_text_option(&row, "site_web", &key.key);
//         let annee_scolaire_debut = decrypt_or_use_text(&row, "annee_scolaire_debut", &key.key);
//         let annee_scolaire_fin = decrypt_or_use_text(&row, "annee_scolaire_fin", &key.key);
//         let statut = decrypt_or_use_text(&row, "statut", &key.key);
//         let date_creation = decrypt_or_use_text(&row, "date_creation", &key.key);
//         let date_modification = decrypt_or_use_text_option(&row, "date_modification", &key.key);
//         let synced: i32 = row.get("synced");
//         let sync_date: Option<String> = row.get("sync_date");

//         let etab = Etablissement {
//             id_etablissement,
//             nom,
//             sigle,
//             numero_agrement,
//             numero_fiscal,
//             registre_commerciale,
//             type_etablissement,
//             statut_juridique,
//             pays,
//             region,
//             ville,
//             commune,
//             quartier,
//             adresse,
//             code_postal,
//             telephone_principal,
//             telephone_secondaire,
//             email,
//             site_web,
//             annee_scolaire_debut,
//             annee_scolaire_fin,
//             statut,
//             date_creation,
//             date_modification,
//             synced: synced as i64,
//             sync_date,
//         };
        
//         etablissements.push(etab);
//     }

//     info!("📥 {} établissements récupérés depuis PostgreSQL", etablissements.len());
//     Ok(etablissements)
// }

// /// ✅ Récupère un établissement par son ID
// pub async fn get_by_id(
//     pool: &PgPool,
//     id: &str,
//     key_manager: &CryptoKeyManager,
// ) -> Result<Option<Etablissement>> {
//     let row = sqlx::query(
//         r#"
//         SELECT 
//             id_etablissement::TEXT as id_etablissement,
//             nom, sigle, numero_agrement, numero_fiscal,
//             registre_commerciale, type_etablissement, statut_juridique,
//             pays, region, ville, commune, quartier, adresse, code_postal,
//             telephone_principal, telephone_secondaire, email, site_web,
//             annee_scolaire_debut, annee_scolaire_fin, statut,
//             date_creation, date_modification, synced, sync_date
//         FROM Etablissement
//         WHERE id_etablissement = $1
//         "#
//     )
//     .bind(id)
//     .fetch_optional(pool)
//     .await?;

//     if let Some(row) = row {
//         let key = key_manager.get_current_key();
//         let id_etablissement: String = row.get("id_etablissement");
        
//         // ✅ Déchiffrer chaque colonne
//         let nom = decrypt_or_use_text(&row, "nom", &key.key);
//         let sigle = decrypt_or_use_text_option(&row, "sigle", &key.key);
//         let numero_agrement = decrypt_or_use_text(&row, "numero_agrement", &key.key);
//         let numero_fiscal = decrypt_or_use_text(&row, "numero_fiscal", &key.key);
//         let registre_commerciale = decrypt_or_use_text_option(&row, "registre_commerciale", &key.key);
//         let type_etablissement = decrypt_or_use_text(&row, "type_etablissement", &key.key);
//         let statut_juridique = decrypt_or_use_text(&row, "statut_juridique", &key.key);
//         let pays = decrypt_or_use_text(&row, "pays", &key.key);
//         let region = decrypt_or_use_text(&row, "region", &key.key);
//         let ville = decrypt_or_use_text(&row, "ville", &key.key);
//         let commune = decrypt_or_use_text_option(&row, "commune", &key.key);
//         let quartier = decrypt_or_use_text_option(&row, "quartier", &key.key);
//         let adresse = decrypt_or_use_text(&row, "adresse", &key.key);
//         let code_postal = decrypt_or_use_text_option(&row, "code_postal", &key.key);
//         let telephone_principal = decrypt_or_use_text(&row, "telephone_principal", &key.key);
//         let telephone_secondaire = decrypt_or_use_text_option(&row, "telephone_secondaire", &key.key);
//         let email = decrypt_or_use_text_option(&row, "email", &key.key);
//         let site_web = decrypt_or_use_text_option(&row, "site_web", &key.key);
//         let annee_scolaire_debut = decrypt_or_use_text(&row, "annee_scolaire_debut", &key.key);
//         let annee_scolaire_fin = decrypt_or_use_text(&row, "annee_scolaire_fin", &key.key);
//         let statut = decrypt_or_use_text(&row, "statut", &key.key);
//         let date_creation = decrypt_or_use_text(&row, "date_creation", &key.key);
//         let date_modification = decrypt_or_use_text_option(&row, "date_modification", &key.key);
//         let synced: i32 = row.get("synced");
//         let sync_date: Option<String> = row.get("sync_date");

//         let etab = Etablissement {
//             id_etablissement,
//             nom,
//             sigle,
//             numero_agrement,
//             numero_fiscal,
//             registre_commerciale,
//             type_etablissement,
//             statut_juridique,
//             pays,
//             region,
//             ville,
//             commune,
//             quartier,
//             adresse,
//             code_postal,
//             telephone_principal,
//             telephone_secondaire,
//             email,
//             site_web,
//             annee_scolaire_debut,
//             annee_scolaire_fin,
//             statut,
//             date_creation,
//             date_modification,
//             synced: synced as i64,
//             sync_date,
//         };
        
//         Ok(Some(etab))
//     } else {
//         Ok(None)
//     }
// }

// // ================================================================
// // UPSERT - Insertion/Mise à jour (AVEC CHIFFREMENT)
// // ================================================================

// /// ✅ Insère ou met à jour un établissement dans PostgreSQL (AVEC CHIFFREMENT)
// pub async fn upsert<'a, E>(
//     executor: E,
//     etab: &Etablissement,
//     key_manager: &CryptoKeyManager,
// ) -> Result<()>
// where
//     E: Executor<'a, Database = Postgres>,
// {
//     let id_uuid = match Uuid::parse_str(&etab.id_etablissement) {
//         Ok(uuid) => uuid,
//         Err(_) => {
//             let new_id = Uuid::new_v4();
//             warn!("🆔 ID invalide '{}', remplacement par {}", etab.id_etablissement, new_id);
//             new_id
//         }
//     };
    
//     let created_at = chrono::DateTime::parse_from_rfc3339(&etab.date_creation)
//         .map(|dt| dt.with_timezone(&chrono::Utc))
//         .unwrap_or_else(|_| chrono::Utc::now());
    
//     let updated_at = etab.date_modification.as_ref()
//         .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
//         .map(|dt| dt.with_timezone(&chrono::Utc));
    
//     let sync_date = etab.sync_date.as_ref()
//         .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
//         .map(|dt| dt.with_timezone(&chrono::Utc));
    
//     let key = key_manager.get_current_key();
//     let encrypted = etab.encrypt(&key.key)?;
    
//     info!("📝 Upsert établissement (chiffré): {} ({})", etab.nom, id_uuid);
    
//     let result = sqlx::query(
//         r#"
//         INSERT INTO Etablissement (
//             id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
//             registre_commerciale, type_etablissement, statut_juridique,
//             pays, region, ville, commune, quartier, adresse, code_postal,
//             telephone_principal, telephone_secondaire, email, site_web,
//             annee_scolaire_debut, annee_scolaire_fin, statut,
//             date_creation, date_modification, synced, sync_date
//         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26)
//         ON CONFLICT (id_etablissement) DO UPDATE SET
//             nom = EXCLUDED.nom,
//             sigle = EXCLUDED.sigle,
//             numero_agrement = EXCLUDED.numero_agrement,
//             numero_fiscal = EXCLUDED.numero_fiscal,
//             registre_commerciale = EXCLUDED.registre_commerciale,
//             type_etablissement = EXCLUDED.type_etablissement,
//             statut_juridique = EXCLUDED.statut_juridique,
//             pays = EXCLUDED.pays,
//             region = EXCLUDED.region,
//             ville = EXCLUDED.ville,
//             commune = EXCLUDED.commune,
//             quartier = EXCLUDED.quartier,
//             adresse = EXCLUDED.adresse,
//             code_postal = EXCLUDED.code_postal,
//             telephone_principal = EXCLUDED.telephone_principal,
//             telephone_secondaire = EXCLUDED.telephone_secondaire,
//             email = EXCLUDED.email,
//             site_web = EXCLUDED.site_web,
//             annee_scolaire_debut = EXCLUDED.annee_scolaire_debut,
//             annee_scolaire_fin = EXCLUDED.annee_scolaire_fin,
//             statut = EXCLUDED.statut,
//             date_modification = EXCLUDED.date_modification,
//             synced = EXCLUDED.synced,
//             sync_date = EXCLUDED.sync_date
//         "#
//     )
//     .bind(id_uuid)
//     .bind(&encrypted.nom)
//     .bind(&encrypted.sigle)
//     .bind(&encrypted.numero_agrement)
//     .bind(&encrypted.numero_fiscal)
//     .bind(&encrypted.registre_commerciale)
//     .bind(&encrypted.type_etablissement)
//     .bind(&encrypted.statut_juridique)
//     .bind(&encrypted.pays)
//     .bind(&encrypted.region)
//     .bind(&encrypted.ville)
//     .bind(&encrypted.commune)
//     .bind(&encrypted.quartier)
//     .bind(&encrypted.adresse)
//     .bind(&encrypted.code_postal)
//     .bind(&encrypted.telephone_principal)
//     .bind(&encrypted.telephone_secondaire)
//     .bind(&encrypted.email)
//     .bind(&encrypted.site_web)
//     .bind(&encrypted.annee_scolaire_debut)
//     .bind(&encrypted.annee_scolaire_fin)
//     .bind(&encrypted.statut)
//     .bind(created_at)
//     .bind(updated_at)
//     .bind(1)
//     .bind(sync_date)
//     .execute(executor)
//     .await;

//     match result {
//         Ok(_) => {
//             info!("✅ Établissement synchronisé vers PostgreSQL (chiffré): {} ({})", etab.nom, id_uuid);
//             Ok(())
//         }
//         Err(e) => {
//             error!("❌ Erreur upsert établissement {}: {}", id_uuid, e);
//             Err(e.into())
//         }
//     }
// }

// /// ✅ Version simplifiée pour PgPool (AVEC CHIFFREMENT)
// pub async fn upsert_simple(
//     pool: &PgPool,
//     etab: &Etablissement,
//     key_manager: &CryptoKeyManager,
// ) -> Result<()> {
//     upsert(pool, etab, key_manager).await
// }

// /// ✅ Insère ou met à jour plusieurs établissements en batch (AVEC CHIFFREMENT)
// pub async fn upsert_batch(
//     pool: &PgPool,
//     etablissements: &[Etablissement],
//     key_manager: &CryptoKeyManager,
// ) -> Result<usize> {
//     if etablissements.is_empty() {
//         return Ok(0);
//     }

//     info!("📤 Upsert batch de {} établissements (chiffré)", etablissements.len());
    
//     let mut tx = pool.begin().await?;
//     let mut success_count = 0;
//     let mut errors = Vec::new();

//     for etab in etablissements {
//         match upsert(&mut *tx, etab, key_manager).await {
//             Ok(_) => success_count += 1,
//             Err(e) => {
//                 error!("❌ Erreur upsert {}: {}", etab.nom, e);
//                 errors.push(format!("{}: {}", etab.nom, e));
//             }
//         }
//     }

//     if !errors.is_empty() {
//         error!("❌ Erreurs batch: {:?}", errors);
//     }

//     tx.commit().await?;
    
//     info!("✅ {} établissements upsertés avec succès", success_count);
//     Ok(success_count)
// }

// // ================================================================
// // GET - Récupération des établissements modifiés
// // ================================================================

// /// ✅ Récupère les établissements modifiés depuis une date
// pub async fn get_updated_since(
//     pool: &PgPool,
//     since: &str,
//     key_manager: &CryptoKeyManager,
// ) -> Result<Vec<Etablissement>> {
//     let rows = sqlx::query(
//         r#"
//         SELECT 
//             id_etablissement::TEXT as id_etablissement,
//             nom, sigle, numero_agrement, numero_fiscal,
//             registre_commerciale, type_etablissement, statut_juridique,
//             pays, region, ville, commune, quartier, adresse, code_postal,
//             telephone_principal, telephone_secondaire, email, site_web,
//             annee_scolaire_debut, annee_scolaire_fin, statut,
//             date_creation, date_modification, synced, sync_date
//         FROM Etablissement
//         WHERE date_modification > $1 OR sync_date > $1
//         ORDER BY date_modification DESC
//         "#
//     )
//     .bind(since)
//     .fetch_all(pool)
//     .await?;

//     let key = key_manager.get_current_key();
//     let mut etablissements = Vec::new();

//     for row in rows {
//         let id_etablissement: String = row.get("id_etablissement");
        
//         // ✅ Déchiffrer chaque colonne
//         let nom = decrypt_or_use_text(&row, "nom", &key.key);
//         let sigle = decrypt_or_use_text_option(&row, "sigle", &key.key);
//         let numero_agrement = decrypt_or_use_text(&row, "numero_agrement", &key.key);
//         let numero_fiscal = decrypt_or_use_text(&row, "numero_fiscal", &key.key);
//         let registre_commerciale = decrypt_or_use_text_option(&row, "registre_commerciale", &key.key);
//         let type_etablissement = decrypt_or_use_text(&row, "type_etablissement", &key.key);
//         let statut_juridique = decrypt_or_use_text(&row, "statut_juridique", &key.key);
//         let pays = decrypt_or_use_text(&row, "pays", &key.key);
//         let region = decrypt_or_use_text(&row, "region", &key.key);
//         let ville = decrypt_or_use_text(&row, "ville", &key.key);
//         let commune = decrypt_or_use_text_option(&row, "commune", &key.key);
//         let quartier = decrypt_or_use_text_option(&row, "quartier", &key.key);
//         let adresse = decrypt_or_use_text(&row, "adresse", &key.key);
//         let code_postal = decrypt_or_use_text_option(&row, "code_postal", &key.key);
//         let telephone_principal = decrypt_or_use_text(&row, "telephone_principal", &key.key);
//         let telephone_secondaire = decrypt_or_use_text_option(&row, "telephone_secondaire", &key.key);
//         let email = decrypt_or_use_text_option(&row, "email", &key.key);
//         let site_web = decrypt_or_use_text_option(&row, "site_web", &key.key);
//         let annee_scolaire_debut = decrypt_or_use_text(&row, "annee_scolaire_debut", &key.key);
//         let annee_scolaire_fin = decrypt_or_use_text(&row, "annee_scolaire_fin", &key.key);
//         let statut = decrypt_or_use_text(&row, "statut", &key.key);
//         let date_creation = decrypt_or_use_text(&row, "date_creation", &key.key);
//         let date_modification = decrypt_or_use_text_option(&row, "date_modification", &key.key);
//         let synced: i32 = row.get("synced");
//         let sync_date: Option<String> = row.get("sync_date");

//         let etab = Etablissement {
//             id_etablissement,
//             nom,
//             sigle,
//             numero_agrement,
//             numero_fiscal,
//             registre_commerciale,
//             type_etablissement,
//             statut_juridique,
//             pays,
//             region,
//             ville,
//             commune,
//             quartier,
//             adresse,
//             code_postal,
//             telephone_principal,
//             telephone_secondaire,
//             email,
//             site_web,
//             annee_scolaire_debut,
//             annee_scolaire_fin,
//             statut,
//             date_creation,
//             date_modification,
//             synced: synced as i64,
//             sync_date,
//         };
        
//         etablissements.push(etab);
//     }

//     info!("📥 {} établissements modifiés depuis {}", etablissements.len(), since);
//     Ok(etablissements)
// }

// // ================================================================
// // UTILITAIRES
// // ================================================================

// pub async fn exists(pool: &PgPool, id: &str) -> Result<bool> {
//     let count: i64 = sqlx::query_scalar(
//         "SELECT COUNT(*) FROM Etablissement WHERE id_etablissement = $1"
//     )
//     .bind(id)
//     .fetch_one(pool)
//     .await?;
    
//     Ok(count > 0)
// }

// pub async fn soft_delete(pool: &PgPool, id: &str) -> Result<bool> {
//     let result = sqlx::query(
//         r#"
//         UPDATE Etablissement 
//         SET statut = 'INACTIF', date_modification = CURRENT_TIMESTAMP 
//         WHERE id_etablissement = $1
//         "#
//     )
//     .bind(id)
//     .execute(pool)
//     .await?;
    
//     Ok(result.rows_affected() > 0)
// }

// src/database/remote/repositories/etablissement.rs - VERSION CORRIGÉE

use sqlx::{PgPool, Row, Executor, Postgres};
use crate::models::etablissement::Etablissement;
use crate::crypto::CryptoKeyManager;
use anyhow::Result;
use log::{info, error, warn};
use uuid::Uuid;
use crate::crypto::SmartEncryption;

// ================================================================
// FONCTION HELPER - Déchiffrer une colonne BYTEA ou utiliser TEXT directement
// ================================================================

/// Déchiffre une colonne BYTEA, ou lit la colonne TEXT en clair si la
/// colonne n'est pas du type BYTEA.
/// ⚠️ Une erreur de déchiffrement est PROPAGÉE (jamais masquée) : l'ancien
/// comportement retombait silencieusement sur les octets chiffrés bruts
/// convertis en "texte", ce qui affichait des données illisibles dans l'UI
/// sans jamais signaler d'erreur claire — un bug "endormi" indétectable en
/// usage normal (mauvaise clé de chiffrement, donnée corrompue...).
fn decrypt_or_use_text(row: &sqlx::postgres::PgRow, column: &str, key: &[u8]) -> Result<String> {
    // ✅ Essayer de lire comme BYTEA (Vec<u8>) - données chiffrées
    if let Ok(data) = row.try_get::<Vec<u8>, _>(column) {
        return match SmartEncryption::decrypt_smart(&data, key) {
            Ok((decrypted, _)) => String::from_utf8(decrypted)
                .map_err(|e| anyhow::anyhow!("Colonne {} : sortie déchiffrée non-UTF8: {}", column, e)),
            Err(e) => {
                error!("❌ Échec déchiffrement colonne {} (clé invalide ou donnée corrompue): {}", column, e);
                Err(anyhow::anyhow!("Échec déchiffrement colonne {}: {}", column, e))
            }
        };
    }

    // ✅ Sinon, lire comme TEXT (String) - données en clair
    if let Ok(text) = row.try_get::<String, _>(column) {
        // Essayer de déchiffrer (au cas où le texte serait du JSON chiffré)
        return match SmartEncryption::decrypt_smart(text.as_bytes(), key) {
            Ok((decrypted, _)) => Ok(String::from_utf8(decrypted).unwrap_or(text)),
            Err(_) => Ok(text),
        };
    }

    Ok(String::new())
}

/// Variante `Option<String>` de `decrypt_or_use_text` — mêmes garanties.
fn decrypt_or_use_text_option(row: &sqlx::postgres::PgRow, column: &str, key: &[u8]) -> Result<Option<String>> {
    if let Ok(Some(data)) = row.try_get::<Option<Vec<u8>>, _>(column) {
        return match SmartEncryption::decrypt_smart(&data, key) {
            Ok((decrypted, _)) => String::from_utf8(decrypted)
                .map(Some)
                .map_err(|e| anyhow::anyhow!("Colonne {} : sortie déchiffrée non-UTF8: {}", column, e)),
            Err(e) => {
                error!("❌ Échec déchiffrement colonne {} (clé invalide ou donnée corrompue): {}", column, e);
                Err(anyhow::anyhow!("Échec déchiffrement colonne {}: {}", column, e))
            }
        };
    }

    if let Ok(Some(text)) = row.try_get::<Option<String>, _>(column) {
        return match SmartEncryption::decrypt_smart(text.as_bytes(), key) {
            Ok((decrypted, _)) => Ok(Some(String::from_utf8(decrypted).unwrap_or(text))),
            Err(_) => Ok(Some(text)),
        };
    }

    Ok(None)
}

// ================================================================
// GET - Récupération des établissements (AVEC DÉCHIFFREMENT)
// ================================================================

/// ✅ Récupère tous les établissements depuis PostgreSQL
pub async fn get_all(
    pool: &PgPool,
    key_manager: &CryptoKeyManager,
) -> Result<Vec<Etablissement>> {
    let rows = sqlx::query(
        r#"
        SELECT 
            id_etablissement::TEXT as id_etablissement,
            nom, sigle, numero_agrement, numero_fiscal,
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
        // ✅ Lire l'ID comme String (CAST déjà fait)
        let id_etablissement: String = row.get("id_etablissement");
        
        // ✅ Déchiffrer chaque colonne (BYTEA ou TEXT)
        let nom = decrypt_or_use_text(&row, "nom", &key.key)?;
        let sigle = decrypt_or_use_text_option(&row, "sigle", &key.key)?;
        let numero_agrement = decrypt_or_use_text(&row, "numero_agrement", &key.key)?;
        let numero_fiscal = decrypt_or_use_text(&row, "numero_fiscal", &key.key)?;
        let registre_commerciale = decrypt_or_use_text_option(&row, "registre_commerciale", &key.key)?;
        let type_etablissement = decrypt_or_use_text(&row, "type_etablissement", &key.key)?;
        let statut_juridique = decrypt_or_use_text(&row, "statut_juridique", &key.key)?;
        let pays = decrypt_or_use_text(&row, "pays", &key.key)?;
        let region = decrypt_or_use_text(&row, "region", &key.key)?;
        let ville = decrypt_or_use_text(&row, "ville", &key.key)?;
        let commune = decrypt_or_use_text_option(&row, "commune", &key.key)?;
        let quartier = decrypt_or_use_text_option(&row, "quartier", &key.key)?;
        let adresse = decrypt_or_use_text(&row, "adresse", &key.key)?;
        let code_postal = decrypt_or_use_text_option(&row, "code_postal", &key.key)?;
        let telephone_principal = decrypt_or_use_text(&row, "telephone_principal", &key.key)?;
        let telephone_secondaire = decrypt_or_use_text_option(&row, "telephone_secondaire", &key.key)?;
        let email = decrypt_or_use_text_option(&row, "email", &key.key)?;
        let site_web = decrypt_or_use_text_option(&row, "site_web", &key.key)?;
        let annee_scolaire_debut = decrypt_or_use_text(&row, "annee_scolaire_debut", &key.key)?;
        let annee_scolaire_fin = decrypt_or_use_text(&row, "annee_scolaire_fin", &key.key)?;
        let statut = decrypt_or_use_text(&row, "statut", &key.key)?;
        let date_creation = decrypt_or_use_text(&row, "date_creation", &key.key)?;
        let date_modification = decrypt_or_use_text_option(&row, "date_modification", &key.key)?;
        let synced: i32 = row.get("synced");
        let sync_date: Option<String> = row.get("sync_date");

        let etab = Etablissement {
            id_etablissement,
            nom,
            sigle,
            numero_agrement,
            numero_fiscal,
            registre_commerciale,
            type_etablissement,
            statut_juridique,
            pays,
            region,
            ville,
            commune,
            quartier,
            adresse,
            code_postal,
            telephone_principal,
            telephone_secondaire,
            email,
            site_web,
            annee_scolaire_debut,
            annee_scolaire_fin,
            statut,
            date_creation,
            date_modification,
            synced: synced as i64,
            sync_date,
        };
        
        etablissements.push(etab);
    }

    info!("📥 {} établissements récupérés depuis PostgreSQL", etablissements.len());
    Ok(etablissements)
}

/// ✅ Récupère un établissement par son ID
pub async fn get_by_id(
    pool: &PgPool,
    id: &str,
    key_manager: &CryptoKeyManager,
) -> Result<Option<Etablissement>> {
    let row = sqlx::query(
        r#"
        SELECT 
            id_etablissement::TEXT as id_etablissement,
            nom, sigle, numero_agrement, numero_fiscal,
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
        let id_etablissement: String = row.get("id_etablissement");
        
        // ✅ Déchiffrer chaque colonne
        let nom = decrypt_or_use_text(&row, "nom", &key.key)?;
        let sigle = decrypt_or_use_text_option(&row, "sigle", &key.key)?;
        let numero_agrement = decrypt_or_use_text(&row, "numero_agrement", &key.key)?;
        let numero_fiscal = decrypt_or_use_text(&row, "numero_fiscal", &key.key)?;
        let registre_commerciale = decrypt_or_use_text_option(&row, "registre_commerciale", &key.key)?;
        let type_etablissement = decrypt_or_use_text(&row, "type_etablissement", &key.key)?;
        let statut_juridique = decrypt_or_use_text(&row, "statut_juridique", &key.key)?;
        let pays = decrypt_or_use_text(&row, "pays", &key.key)?;
        let region = decrypt_or_use_text(&row, "region", &key.key)?;
        let ville = decrypt_or_use_text(&row, "ville", &key.key)?;
        let commune = decrypt_or_use_text_option(&row, "commune", &key.key)?;
        let quartier = decrypt_or_use_text_option(&row, "quartier", &key.key)?;
        let adresse = decrypt_or_use_text(&row, "adresse", &key.key)?;
        let code_postal = decrypt_or_use_text_option(&row, "code_postal", &key.key)?;
        let telephone_principal = decrypt_or_use_text(&row, "telephone_principal", &key.key)?;
        let telephone_secondaire = decrypt_or_use_text_option(&row, "telephone_secondaire", &key.key)?;
        let email = decrypt_or_use_text_option(&row, "email", &key.key)?;
        let site_web = decrypt_or_use_text_option(&row, "site_web", &key.key)?;
        let annee_scolaire_debut = decrypt_or_use_text(&row, "annee_scolaire_debut", &key.key)?;
        let annee_scolaire_fin = decrypt_or_use_text(&row, "annee_scolaire_fin", &key.key)?;
        let statut = decrypt_or_use_text(&row, "statut", &key.key)?;
        let date_creation = decrypt_or_use_text(&row, "date_creation", &key.key)?;
        let date_modification = decrypt_or_use_text_option(&row, "date_modification", &key.key)?;
        let synced: i32 = row.get("synced");
        let sync_date: Option<String> = row.get("sync_date");

        let etab = Etablissement {
            id_etablissement,
            nom,
            sigle,
            numero_agrement,
            numero_fiscal,
            registre_commerciale,
            type_etablissement,
            statut_juridique,
            pays,
            region,
            ville,
            commune,
            quartier,
            adresse,
            code_postal,
            telephone_principal,
            telephone_secondaire,
            email,
            site_web,
            annee_scolaire_debut,
            annee_scolaire_fin,
            statut,
            date_creation,
            date_modification,
            synced: synced as i64,
            sync_date,
        };
        
        Ok(Some(etab))
    } else {
        Ok(None)
    }
}

// ================================================================
// UPSERT - Insertion/Mise à jour (AVEC CHIFFREMENT)
// ================================================================

/// ✅ Insère ou met à jour un établissement dans PostgreSQL (AVEC CHIFFREMENT)
pub async fn upsert<'a, E>(
    executor: E,
    etab: &Etablissement,
    key_manager: &CryptoKeyManager,
) -> Result<()>
where
    E: Executor<'a, Database = Postgres>,
{
    let id_uuid = match Uuid::parse_str(&etab.id_etablissement) {
        Ok(uuid) => uuid,
        Err(_) => {
            let new_id = Uuid::new_v4();
            warn!("🆔 ID invalide '{}', remplacement par {}", etab.id_etablissement, new_id);
            new_id
        }
    };
    
    // ⚠️ Ces conversions ne sont plus utilisées pour les colonnes BYTEA
    // On les garde uniquement pour sync_date (qui est TIMESTAMPTZ)
    let sync_date = etab.sync_date.as_ref()
        .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
        .map(|dt| dt.with_timezone(&chrono::Utc));
    
    let key = key_manager.get_current_key();
    let encrypted = etab.encrypt(&key.key)?;

    // ✅ Index aveugles (blind index) : permettent une recherche par égalité
    // exacte sur numero_agrement/email malgré leur chiffrement (voir
    // crypto/blind_index.rs — corrige recovery_service.rs qui comparait une
    // valeur en clair à du BYTEA chiffré, ce qui ne matchait jamais).
    let numero_agrement_bidx = crate::crypto::compute_blind_index(&etab.numero_agrement, &key.key);
    let email_bidx = etab.email.as_ref().map(|e| crate::crypto::compute_blind_index(e, &key.key));

    info!("📝 Upsert établissement (chiffré): {} ({})", etab.nom, id_uuid);

    let result = sqlx::query(
        r#"
        INSERT INTO Etablissement (
            id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
            registre_commerciale, type_etablissement, statut_juridique,
            pays, region, ville, commune, quartier, adresse, code_postal,
            telephone_principal, telephone_secondaire, email, site_web,
            annee_scolaire_debut, annee_scolaire_fin, statut,
            date_creation, date_modification, synced, sync_date,
            numero_agrement_bidx, email_bidx
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27, $28)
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
            sync_date = EXCLUDED.sync_date,
            numero_agrement_bidx = EXCLUDED.numero_agrement_bidx,
            email_bidx = EXCLUDED.email_bidx
        "#
    )
    .bind(id_uuid)                                    // $1 - UUID
    .bind(&encrypted.nom)                             // $2 - Vec<u8>
    .bind(&encrypted.sigle)                           // $3 - Option<Vec<u8>>
    .bind(&encrypted.numero_agrement)                 // $4 - Vec<u8>
    .bind(&encrypted.numero_fiscal)                   // $5 - Vec<u8>
    .bind(&encrypted.registre_commerciale)            // $6 - Option<Vec<u8>>
    .bind(&encrypted.type_etablissement)              // $7 - String (EN CLAIR)
    .bind(&encrypted.statut_juridique)                // $8 - String (EN CLAIR)
    .bind(&encrypted.pays)                            // $9 - Vec<u8>
    .bind(&encrypted.region)                          // $10 - Vec<u8>
    .bind(&encrypted.ville)                           // $11 - Vec<u8>
    .bind(&encrypted.commune)                         // $12 - Option<Vec<u8>>
    .bind(&encrypted.quartier)                        // $13 - Option<Vec<u8>>
    .bind(&encrypted.adresse)                         // $14 - Vec<u8>
    .bind(&encrypted.code_postal)                     // $15 - Option<Vec<u8>>
    .bind(&encrypted.telephone_principal)             // $16 - Vec<u8>
    .bind(&encrypted.telephone_secondaire)            // $17 - Option<Vec<u8>>
    .bind(&encrypted.email)                           // $18 - Option<Vec<u8>>
    .bind(&encrypted.site_web)                        // $19 - Option<Vec<u8>>
    .bind(&encrypted.annee_scolaire_debut)            // $20 - Vec<u8>
    .bind(&encrypted.annee_scolaire_fin)              // $21 - Vec<u8>
    .bind(&encrypted.statut)                          // $22 - String (EN CLAIR)
    .bind(&encrypted.date_creation)                   // ✅ $23 - Vec<u8> (CHIFFRÉ)
    .bind(&encrypted.date_modification)               // ✅ $24 - Option<Vec<u8>> (CHIFFRÉ)
    .bind(1)                                          // $25 - Integer
    .bind(sync_date)                                  // $26 - Option<DateTime<Utc>> (EN CLAIR - TIMESTAMPTZ)
    .bind(numero_agrement_bidx)                       // $27 - Vec<u8> (blind index)
    .bind(email_bidx)                                 // $28 - Option<Vec<u8>> (blind index)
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
// GET - Récupération des établissements modifiés
// ================================================================

/// ✅ Récupère les établissements modifiés depuis une date
pub async fn get_updated_since(
    pool: &PgPool,
    since: &str,
    key_manager: &CryptoKeyManager,
) -> Result<Vec<Etablissement>> {
    let rows = sqlx::query(
        r#"
        SELECT 
            id_etablissement::TEXT as id_etablissement,
            nom, sigle, numero_agrement, numero_fiscal,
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
        let id_etablissement: String = row.get("id_etablissement");
        
        // ✅ Déchiffrer chaque colonne
        let nom = decrypt_or_use_text(&row, "nom", &key.key)?;
        let sigle = decrypt_or_use_text_option(&row, "sigle", &key.key)?;
        let numero_agrement = decrypt_or_use_text(&row, "numero_agrement", &key.key)?;
        let numero_fiscal = decrypt_or_use_text(&row, "numero_fiscal", &key.key)?;
        let registre_commerciale = decrypt_or_use_text_option(&row, "registre_commerciale", &key.key)?;
        let type_etablissement = decrypt_or_use_text(&row, "type_etablissement", &key.key)?;
        let statut_juridique = decrypt_or_use_text(&row, "statut_juridique", &key.key)?;
        let pays = decrypt_or_use_text(&row, "pays", &key.key)?;
        let region = decrypt_or_use_text(&row, "region", &key.key)?;
        let ville = decrypt_or_use_text(&row, "ville", &key.key)?;
        let commune = decrypt_or_use_text_option(&row, "commune", &key.key)?;
        let quartier = decrypt_or_use_text_option(&row, "quartier", &key.key)?;
        let adresse = decrypt_or_use_text(&row, "adresse", &key.key)?;
        let code_postal = decrypt_or_use_text_option(&row, "code_postal", &key.key)?;
        let telephone_principal = decrypt_or_use_text(&row, "telephone_principal", &key.key)?;
        let telephone_secondaire = decrypt_or_use_text_option(&row, "telephone_secondaire", &key.key)?;
        let email = decrypt_or_use_text_option(&row, "email", &key.key)?;
        let site_web = decrypt_or_use_text_option(&row, "site_web", &key.key)?;
        let annee_scolaire_debut = decrypt_or_use_text(&row, "annee_scolaire_debut", &key.key)?;
        let annee_scolaire_fin = decrypt_or_use_text(&row, "annee_scolaire_fin", &key.key)?;
        let statut = decrypt_or_use_text(&row, "statut", &key.key)?;
        let date_creation = decrypt_or_use_text(&row, "date_creation", &key.key)?;
        let date_modification = decrypt_or_use_text_option(&row, "date_modification", &key.key)?;
        let synced: i32 = row.get("synced");
        let sync_date: Option<String> = row.get("sync_date");

        let etab = Etablissement {
            id_etablissement,
            nom,
            sigle,
            numero_agrement,
            numero_fiscal,
            registre_commerciale,
            type_etablissement,
            statut_juridique,
            pays,
            region,
            ville,
            commune,
            quartier,
            adresse,
            code_postal,
            telephone_principal,
            telephone_secondaire,
            email,
            site_web,
            annee_scolaire_debut,
            annee_scolaire_fin,
            statut,
            date_creation,
            date_modification,
            synced: synced as i64,
            sync_date,
        };
        
        etablissements.push(etab);
    }

    info!("📥 {} établissements modifiés depuis {}", etablissements.len(), since);
    Ok(etablissements)
}

// ================================================================
// UTILITAIRES
// ================================================================

pub async fn exists(pool: &PgPool, id: &str) -> Result<bool> {
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM Etablissement WHERE id_etablissement = $1"
    )
    .bind(id)
    .fetch_one(pool)
    .await?;
    
    Ok(count > 0)
}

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
