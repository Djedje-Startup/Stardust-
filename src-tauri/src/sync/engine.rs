
// // src/sync/engine.rs - VERSION CORRIGÉE COMPLÈTE (SOLUTION DÉFINITIVE)

// use sqlx::{SqlitePool, PgPool, Row, Executor, Postgres};
// use anyhow::Result;
// use log::{info, error, warn};
// use crate::database::local::repositories as LocalRepo;
// use crate::database::remote::repositories as RemoteRepo;
// use crate::crypto::CryptoKeyManager;
// use crate::crypto::SmartEncryption;        // ✅ AJOUTÉ
// use crate::crypto::DataSensitivity;        // ✅ AJOUTÉ
// use serde_json::Value as JsonValue;
// use chrono::{DateTime, Utc};
// use uuid::Uuid;

// pub struct SyncEngine {
//     local: SqlitePool,
//     remote: PgPool,
//     key_manager: CryptoKeyManager,
// }

// impl SyncEngine {
//     pub fn new(local: SqlitePool, remote: PgPool, key_manager: CryptoKeyManager) -> Self {
//         Self {
//             local,
//             remote,
//             key_manager,
//         }
//     }

//     // ================================================================
//     // FULL SYNC - COMPLET AVEC TOUTES LES TABLES
//     // ================================================================

//     pub async fn full_sync(&self) -> Result<(usize, usize)> {
//         info!("🔄 Synchronisation complète...");
        
//         let mut total_uploaded = 0;
//         let mut total_downloaded = 0;
        
//         // ✅ 1. Établissements
//         match self.sync_etablissements_local_to_remote().await {
//             Ok(count) => {
//                 total_uploaded += count;
//                 info!("✅ Établissements uploadés: {}", count);
//             }
//             Err(e) => {
//                 error!("❌ Erreur sync établissements local→remote: {}", e);
//             }
//         }
//         match self.sync_etablissements_remote_to_local().await {
//             Ok(count) => {
//                 total_downloaded += count;
//                 info!("✅ Établissements downloadés: {}", count);
//             }
//             Err(e) => {
//                 error!("❌ Erreur sync établissements remote→local: {}", e);
//             }
//         }

//         // ✅ 2. Offres
//         match self.sync_offres_remote_to_local().await {
//             Ok(count) => {
//                 total_downloaded += count;
//                 info!("✅ Offres downloadées: {}", count);
//             }
//             Err(e) => {
//                 error!("❌ Erreur sync offres remote→local: {}", e);
//             }
//         }

//         // ✅ 3. Activation Keys (table activation_keys)
//         match self.sync_licences_local_to_remote().await {
//             Ok(count) => {
//                 total_uploaded += count;
//                 info!("✅ Activation Keys uploadées: {}", count);
//             }
//             Err(e) => {
//                 error!("❌ Erreur sync activation_keys local→remote: {}", e);
//             }
//         }
//         match self.sync_licences_remote_to_local().await {
//             Ok(count) => {
//                 total_downloaded += count;
//                 info!("✅ Activation Keys downloadées: {}", count);
//             }
//             Err(e) => {
//                 error!("❌ Erreur sync activation_keys remote→local: {}", e);
//             }
//         }

//         // ✅ 4. Licences (table licences) - NOUVEAU
//         match self.sync_licences_table_local_to_remote().await {
//             Ok(count) => {
//                 total_uploaded += count;
//                 info!("✅ Licences (table) uploadées: {}", count);
//             }
//             Err(e) => {
//                 error!("❌ Erreur sync licences table local→remote: {}", e);
//             }
//         }

//         // ✅ 5. Abonnements (APRÈS les licences)
//         match self.sync_abonnements_local_to_remote().await {
//             Ok(count) => {
//                 total_uploaded += count;
//                 info!("✅ Abonnements uploadés: {}", count);
//             }
//             Err(e) => {
//                 error!("❌ Erreur sync abonnements local→remote: {}", e);
//             }
//         }
//         match self.sync_abonnements_remote_to_local().await {
//             Ok(count) => {
//                 total_downloaded += count;
//                 info!("✅ Abonnements downloadés: {}", count);
//             }
//             Err(e) => {
//                 error!("❌ Erreur sync abonnements remote→local: {}", e);
//             }
//         }

//         info!("✅ Sync complète: {} uploadés, {} downloadés", total_uploaded, total_downloaded);
//         Ok((total_uploaded, total_downloaded))
//     }

//     // ================================================================
//     // SYNC ÉTABLISSEMENTS - Local → Remote
//     // ================================================================

//     pub async fn sync_etablissements_local_to_remote(&self) -> Result<usize> {
//         info!("📤 Synchronisation établissements: SQLite → PostgreSQL");
        
//         let etablissements = LocalRepo::etablissement::get_unsynced(&self.local, &self.key_manager).await?;
        
//         if etablissements.is_empty() {
//             info!("📤 Aucun établissement à synchroniser");
//             return Ok(0);
//         }

//         info!("📤 {} établissements à synchroniser", etablissements.len());

//         let mut success_count = 0;
//         let mut errors = Vec::new();

//         let mut tx = self.remote.begin().await?;

//         for etab in &etablissements {
//             if etab.id_etablissement.is_empty() {
//                 let new_id = Uuid::new_v4().to_string();
//                 warn!("🆔 ID vide pour '{}', génération forcée", etab.nom);
                
//                 sqlx::query(
//                     r#"
//                     UPDATE Etablissement 
//                     SET id_etablissement = ?, sync_date = ? 
//                     WHERE id_etablissement = '' AND nom = ?
//                     "#
//                 )
//                 .bind(&new_id)
//                 .bind(chrono::Utc::now().to_rfc3339())
//                 .bind(&etab.nom)
//                 .execute(&self.local)
//                 .await?;
                
//                 let mut etab_corrige = etab.clone();
//                 etab_corrige.id_etablissement = new_id;
                
//                 match RemoteRepo::etablissement::upsert(&mut *tx, &etab_corrige, &self.key_manager).await {
//                     Ok(_) => {
//                         LocalRepo::etablissement::mark_synced(&self.local, &etab_corrige.id_etablissement).await?;
//                         success_count += 1;
//                         info!("✅ Établissement synchronisé après correction: {}", etab_corrige.nom);
//                     }
//                     Err(e) => {
//                         error!("❌ Erreur upsert {}: {}", etab_corrige.nom, e);
//                         errors.push(format!("{}: {}", etab_corrige.nom, e));
//                     }
//                 }
//                 continue;
//             }

//             match RemoteRepo::etablissement::upsert(&mut *tx, etab, &self.key_manager).await {
//                 Ok(_) => {
//                     LocalRepo::etablissement::mark_synced(&self.local, &etab.id_etablissement).await?;
//                     success_count += 1;
//                     info!("✅ Établissement synchronisé: {} ({})", etab.nom, etab.id_etablissement);
//                 }
//                 Err(e) => {
//                     error!("❌ Erreur upsert {}: {}", etab.nom, e);
//                     errors.push(format!("{}: {}", etab.nom, e));
//                 }
//             }
//         }

//         tx.commit().await?;

//         if !errors.is_empty() {
//             warn!("⚠️ {} erreurs lors de la sync", errors.len());
//         }

//         info!("✅ {} établissements synchronisés sur {}", success_count, etablissements.len());
//         Ok(success_count)
//     }

//     // ================================================================
//     // SYNC ÉTABLISSEMENTS - Remote → Local
//     // ================================================================

//     pub async fn sync_etablissements_remote_to_local(&self) -> Result<usize> {
//         info!("📥 Synchronisation établissements: PostgreSQL → SQLite");
        
//         let etablissements = RemoteRepo::etablissement::get_all(&self.remote, &self.key_manager).await?;
        
//         if etablissements.is_empty() {
//             info!("📥 Aucun établissement à synchroniser");
//             return Ok(0);
//         }

//         let mut count = 0;
//         for etab in &etablissements {
//             let exists = sqlx::query_scalar::<_, i64>(
//                 "SELECT 1 FROM Etablissement WHERE id_etablissement = ?"
//             )
//             .bind(&etab.id_etablissement)
//             .fetch_optional(&self.local)
//             .await?
//             .is_some();

//             if !exists {
//                 sqlx::query(
//                     r#"
//                     INSERT INTO Etablissement (
//                         id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
//                         registre_commerciale, type_etablissement, statut_juridique,
//                         pays, region, ville, commune, quartier, adresse, code_postal,
//                         telephone_principal, telephone_secondaire, email, site_web,
//                         annee_scolaire_debut, annee_scolaire_fin, statut,
//                         date_creation, date_modification, synced, sync_date
//                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
//                     "#
//                 )
//                 .bind(&etab.id_etablissement)
//                 .bind(&etab.nom)
//                 .bind(&etab.sigle)
//                 .bind(&etab.numero_agrement)
//                 .bind(&etab.numero_fiscal)
//                 .bind(&etab.registre_commerciale)
//                 .bind(&etab.type_etablissement)
//                 .bind(&etab.statut_juridique)
//                 .bind(&etab.pays)
//                 .bind(&etab.region)
//                 .bind(&etab.ville)
//                 .bind(&etab.commune)
//                 .bind(&etab.quartier)
//                 .bind(&etab.adresse)
//                 .bind(&etab.code_postal)
//                 .bind(&etab.telephone_principal)
//                 .bind(&etab.telephone_secondaire)
//                 .bind(&etab.email)
//                 .bind(&etab.site_web)
//                 .bind(&etab.annee_scolaire_debut)
//                 .bind(&etab.annee_scolaire_fin)
//                 .bind(&etab.statut)
//                 .bind(&etab.date_creation)
//                 .bind(&etab.date_modification)
//                 .bind(etab.synced)
//                 .bind(&etab.sync_date)
//                 .execute(&self.local)
//                 .await?;

//                 count += 1;
//                 info!("✅ Établissement importé: {} ({})", etab.nom, etab.id_etablissement);
//             }
//         }

//         info!("✅ {} établissements synchronisés", count);
//         Ok(count)
//     }

//     // ================================================================
//     // SYNC OFFRES - Remote → Local
//     // ================================================================

//     pub async fn sync_offres_remote_to_local(&self) -> Result<usize> {
//         info!("📥 Synchronisation offres: PostgreSQL → SQLite");
        
//         let remote_offres = sqlx::query(
//             r#"
//             SELECT 
//                 offre_id::TEXT, code, nom, description, statut, duree,
//                 prix, devise, prix_original, reduction_pourcentage,
//                 essai_gratuit, duree_essai_jours, fonctionnalites,
//                 renouvellement_automatique, grace_period_jours,
//                 icon, couleur, ordre_affichage, est_populaire, est_meilleur_rapport,
//                 nombre_abonnes, total_revenu, created_at, updated_at
//             FROM offres
//             WHERE statut = 'ACTIF'
//             "#
//         )
//         .fetch_all(&self.remote)
//         .await?;

//         if remote_offres.is_empty() {
//             info!("📥 Aucune offre à synchroniser");
//             return Ok(0);
//         }

//         info!("📥 {} offres à synchroniser", remote_offres.len());

//         let mut count = 0;
//         for record in remote_offres {
//             let offre_id: String = record.get("offre_id");
//             let code: String = record.get("code");
//             let nom: String = record.get("nom");
//             let description: Option<String> = record.get("description");
//             let statut: String = record.get("statut");
//             let duree: String = record.get("duree");
//             let prix: i32 = record.get("prix");
//             let devise: String = record.get("devise");
//             let prix_original: Option<i32> = record.get("prix_original");
//             let reduction_pourcentage: Option<i32> = record.get("reduction_pourcentage");
//             let essai_gratuit: bool = record.get("essai_gratuit");
//             let duree_essai_jours: Option<i32> = record.get("duree_essai_jours");
//             let fonctionnalites: JsonValue = record.get("fonctionnalites");
//             let renouvellement_automatique: bool = record.get("renouvellement_automatique");
//             let grace_period_jours: i32 = record.get("grace_period_jours");
//             let icon: Option<String> = record.get("icon");
//             let couleur: Option<String> = record.get("couleur");
//             let ordre_affichage: i32 = record.get("ordre_affichage");
//             let est_populaire: bool = record.get("est_populaire");
//             let est_meilleur_rapport: bool = record.get("est_meilleur_rapport");
//             let nombre_abonnes: i32 = record.get("nombre_abonnes");
//             let total_revenu: i32 = record.get("total_revenu");
            
//             let created_at: DateTime<Utc> = record.get("created_at");
//             let updated_at: DateTime<Utc> = record.get("updated_at");

//             let created_at_str = created_at.to_rfc3339();
//             let updated_at_str = updated_at.to_rfc3339();
//             let fonctionnalites_str = fonctionnalites.to_string();

//             let exists = sqlx::query_scalar::<_, i64>(
//                 "SELECT 1 FROM offres_cache WHERE offre_id = ?"
//             )
//             .bind(&offre_id)
//             .fetch_optional(&self.local)
//             .await?
//             .is_some();

//             if exists {
//                 sqlx::query(
//                     r#"
//                     UPDATE offres_cache SET
//                         code = ?, nom = ?, description = ?,
//                         statut = ?, duree = ?,
//                         prix = ?, devise = ?,
//                         prix_original = ?, reduction_pourcentage = ?,
//                         essai_gratuit = ?, duree_essai_jours = ?,
//                         fonctionnalites = ?,
//                         renouvellement_automatique = ?, grace_period_jours = ?,
//                         icon = ?, couleur = ?,
//                         ordre_affichage = ?, est_populaire = ?, est_meilleur_rapport = ?,
//                         nombre_abonnes = ?, total_revenu = ?,
//                         updated_at = ?
//                     WHERE offre_id = ?
//                     "#
//                 )
//                 .bind(&code)
//                 .bind(&nom)
//                 .bind(&description)
//                 .bind(&statut)
//                 .bind(&duree)
//                 .bind(prix)
//                 .bind(&devise)
//                 .bind(prix_original)
//                 .bind(reduction_pourcentage)
//                 .bind(essai_gratuit as i32)
//                 .bind(duree_essai_jours)
//                 .bind(&fonctionnalites_str)
//                 .bind(renouvellement_automatique as i32)
//                 .bind(grace_period_jours)
//                 .bind(&icon)
//                 .bind(&couleur)
//                 .bind(ordre_affichage)
//                 .bind(est_populaire as i32)
//                 .bind(est_meilleur_rapport as i32)
//                 .bind(nombre_abonnes)
//                 .bind(total_revenu)
//                 .bind(&updated_at_str)
//                 .bind(&offre_id)
//                 .execute(&self.local)
//                 .await?;
//             } else {
//                 sqlx::query(
//                     r#"
//                     INSERT INTO offres_cache (
//                         offre_id, code, nom, description, statut, duree,
//                         prix, devise, prix_original, reduction_pourcentage,
//                         essai_gratuit, duree_essai_jours, fonctionnalites,
//                         renouvellement_automatique, grace_period_jours,
//                         icon, couleur, ordre_affichage, est_populaire, est_meilleur_rapport,
//                         nombre_abonnes, total_revenu, created_at, updated_at
//                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
//                     "#
//                 )
//                 .bind(&offre_id)
//                 .bind(&code)
//                 .bind(&nom)
//                 .bind(&description)
//                 .bind(&statut)
//                 .bind(&duree)
//                 .bind(prix)
//                 .bind(&devise)
//                 .bind(prix_original)
//                 .bind(reduction_pourcentage)
//                 .bind(essai_gratuit as i32)
//                 .bind(duree_essai_jours)
//                 .bind(&fonctionnalites_str)
//                 .bind(renouvellement_automatique as i32)
//                 .bind(grace_period_jours)
//                 .bind(&icon)
//                 .bind(&couleur)
//                 .bind(ordre_affichage)
//                 .bind(est_populaire as i32)
//                 .bind(est_meilleur_rapport as i32)
//                 .bind(nombre_abonnes)
//                 .bind(total_revenu)
//                 .bind(&created_at_str)
//                 .bind(&updated_at_str)
//                 .execute(&self.local)
//                 .await?;
//             }

//             count += 1;
//             info!("✅ Offre synchronisée: {} ({})", nom, code);
//         }

//         info!("✅ {} offres synchronisées", count);
//         Ok(count)
//     }

//     // ================================================================
//     // SYNC LICENCES (activation_keys) - Local → Remote 
//     // ✅ CORRIGÉ : status est maintenant en clair (String)
//     // ✅ CORRIGÉ : created_at et expires_at utilisent encrypted (BYTEA)
//     // ✅ CORRIGÉ : vérification/création automatique de l'établissement (SOLUTION DÉFINITIVE)
//     // ================================================================

//     pub async fn sync_licences_local_to_remote(&self) -> Result<usize> {
//         info!("📤 Synchronisation activation_keys: SQLite → PostgreSQL");
        
//         let licences = LocalRepo::licence::get_unsynced(&self.local, &self.key_manager).await?;
        
//         if licences.is_empty() {
//             info!("📤 Aucune activation_key à synchroniser");
//             return Ok(0);
//         }

//         info!("📤 {} activation_keys à synchroniser", licences.len());

//         let mut tx = self.remote.begin().await?;

//         for licence in &licences {
//             // ✅ Utiliser licence.id_etablissement (DÉCHIFFRÉ) pour la clé étrangère
//             let id_etablissement_uuid: Option<Uuid> = licence.id_etablissement
//                 .as_ref()
//                 .and_then(|s| Uuid::parse_str(s).ok());

//             // ✅ VÉRIFIER QUE L'ÉTABLISSEMENT EXISTE (SOLUTION DÉFINITIVE)
//             if let Some(etab_uuid) = id_etablissement_uuid {
//                 let etab_exists: bool = sqlx::query_scalar(
//                     "SELECT EXISTS(SELECT 1 FROM Etablissement WHERE id_etablissement = $1)"
//                 )
//                 .bind(etab_uuid)
//                 .fetch_optional(&mut *tx)
//                 .await?
//                 .unwrap_or(false);

//                 if !etab_exists {
//                     warn!("⚠️ Établissement {} n'existe pas, création automatique", etab_uuid);
                    
//                     // ✅ Créer un établissement minimal avec chiffrement
//                     let now = chrono::Utc::now();
//                     let key = self.key_manager.get_current_key();
                    
//                     let nom = format!("Auto-{}", Uuid::new_v4().simple().to_string().chars().take(8).collect::<String>());
//                     let agrement = format!("AGR-{}", Uuid::new_v4().simple());
//                     let fiscal = format!("FISC-{}", Uuid::new_v4().simple());
                    
//                     let nom_encrypted = SmartEncryption::encrypt_smart(nom.as_bytes(), DataSensitivity::Sensitive, &key.key)?;
//                     let agrement_encrypted = SmartEncryption::encrypt_smart(agrement.as_bytes(), DataSensitivity::Sensitive, &key.key)?;
//                     let fiscal_encrypted = SmartEncryption::encrypt_smart(fiscal.as_bytes(), DataSensitivity::Sensitive, &key.key)?;
//                     let pays_encrypted = SmartEncryption::encrypt_smart("Côte d'Ivoire".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
//                     let region_encrypted = SmartEncryption::encrypt_smart("Abidjan".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
//                     let ville_encrypted = SmartEncryption::encrypt_smart("Abidjan".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
//                     let adresse_encrypted = SmartEncryption::encrypt_smart("N/A".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
//                     let telephone_encrypted = SmartEncryption::encrypt_smart("00000000".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
//                     let annee_debut_encrypted = SmartEncryption::encrypt_smart("2025".as_bytes(), DataSensitivity::Public, &key.key)?;
//                     let annee_fin_encrypted = SmartEncryption::encrypt_smart("2026".as_bytes(), DataSensitivity::Public, &key.key)?;
//                     let now_encrypted = SmartEncryption::encrypt_smart(now.to_rfc3339().as_bytes(), DataSensitivity::Public, &key.key)?;

//                     sqlx::query(
//                         r#"
//                         INSERT INTO Etablissement (
//                             id_etablissement, nom, numero_agrement, numero_fiscal,
//                             type_etablissement, statut_juridique, statut,
//                             pays, region, ville, adresse, telephone_principal,
//                             annee_scolaire_debut, annee_scolaire_fin, date_creation
//                         ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
//                         "#
//                     )
//                     .bind(etab_uuid)
//                     .bind(&nom_encrypted)
//                     .bind(&agrement_encrypted)
//                     .bind(&fiscal_encrypted)
//                     .bind("PRIVE")
//                     .bind("AUTRE")
//                     .bind("ACTIF")
//                     .bind(&pays_encrypted)
//                     .bind(&region_encrypted)
//                     .bind(&ville_encrypted)
//                     .bind(&adresse_encrypted)
//                     .bind(&telephone_encrypted)
//                     .bind(&annee_debut_encrypted)
//                     .bind(&annee_fin_encrypted)
//                     .bind(&now_encrypted)
//                     .execute(&mut *tx)
//                     .await?;
                    
//                     info!("✅ Établissement auto-créé: {}", etab_uuid);
//                 }
//             }

//             // ✅ Convertir sync_date en TIMESTAMPTZ (seule colonne en clair)
//             let sync_date = licence.sync_date.as_ref()
//                 .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
//                 .map(|dt| dt.with_timezone(&chrono::Utc));

//             // ✅ Récupérer les données chiffrées pour les champs sensibles
//             let key = self.key_manager.get_current_key();
//             let encrypted = licence.encrypt(&key.key)?;

//             // ✅ Insérer l'activation_key (la FK est maintenant satisfaite)
//             sqlx::query(
//                 r#"
//                 INSERT INTO activation_keys (
//                     id, key_text, school_name, plan, status,
//                     created_at, expires_at, uses,
//                     hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
//                     fingerprint, activation_method, revocations,
//                     key_hash, note, created_by, id_etablissement,
//                     synced, sync_date
//                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23)
//                 ON CONFLICT (id) DO UPDATE SET
//                     key_text = EXCLUDED.key_text,
//                     school_name = EXCLUDED.school_name,
//                     plan = EXCLUDED.plan,
//                     status = EXCLUDED.status,
//                     expires_at = EXCLUDED.expires_at,
//                     uses = EXCLUDED.uses,
//                     hw_lock = EXCLUDED.hw_lock,
//                     two_fa = EXCLUDED.two_fa,
//                     secret_2fa = EXCLUDED.secret_2fa,
//                     ip_restrict = EXCLUDED.ip_restrict,
//                     auto_revoke = EXCLUDED.auto_revoke,
//                     sec_score = EXCLUDED.sec_score,
//                     fingerprint = EXCLUDED.fingerprint,
//                     activation_method = EXCLUDED.activation_method,
//                     revocations = EXCLUDED.revocations,
//                     key_hash = EXCLUDED.key_hash,
//                     note = EXCLUDED.note,
//                     created_by = EXCLUDED.created_by,
//                     id_etablissement = EXCLUDED.id_etablissement,
//                     synced = EXCLUDED.synced,
//                     sync_date = EXCLUDED.sync_date
//                 "#
//             )
//             .bind(encrypted.id)                        // $1 - i64
//             .bind(&encrypted.key_text)                 // $2 - Vec<u8>
//             .bind(&encrypted.school_name)              // $3 - Vec<u8>
//             .bind(&encrypted.plan)                     // $4 - Vec<u8>
//             .bind(&encrypted.status)                   // $5 - String (EN CLAIR)
//             .bind(&encrypted.created_at)               // $6 - Vec<u8> (BYTEA)
//             .bind(&encrypted.expires_at)               // $7 - Vec<u8> (BYTEA)
//             .bind(encrypted.uses)                      // $8 - i64
//             .bind(encrypted.hw_lock)                   // $9 - i64
//             .bind(encrypted.two_fa)                    // $10 - i64
//             .bind(&encrypted.secret_2fa)               // $11 - Option<Vec<u8>>
//             .bind(encrypted.ip_restrict)               // $12 - i64
//             .bind(encrypted.auto_revoke)               // $13 - i64
//             .bind(encrypted.sec_score)                 // $14 - i64
//             .bind(&encrypted.fingerprint)              // $15 - Option<Vec<u8>>
//             .bind(&encrypted.activation_method)        // $16 - Vec<u8>
//             .bind(encrypted.revocations)               // $17 - i64
//             .bind(&encrypted.key_hash)                 // $18 - Vec<u8>
//             .bind(&encrypted.note)                     // $19 - Option<Vec<u8>>
//             .bind(&encrypted.created_by)               // $20 - Option<Vec<u8>>
//             .bind(id_etablissement_uuid)               // $21 - Option<Uuid>
//             .bind(encrypted.synced)                    // $22 - i64
//             .bind(sync_date)                           // $23 - Option<TIMESTAMPTZ>
//             .execute(&mut *tx)
//             .await?;

//             LocalRepo::licence::mark_synced(&self.local, licence.id).await?;
//         }

//         tx.commit().await?;

//         info!("✅ {} activation_keys synchronisées", licences.len());
//         Ok(licences.len())
//     }

//     // ================================================================
//     // SYNC LICENCES (activation_keys) - Remote → Local
//     // ================================================================

//     pub async fn sync_licences_remote_to_local(&self) -> Result<usize> {
//         info!("📥 Synchronisation activation_keys: PostgreSQL → SQLite");
        
//         let licences = RemoteRepo::licence::get_all(&self.remote, &self.key_manager).await?;
        
//         if licences.is_empty() {
//             info!("📥 Aucune activation_key à synchroniser");
//             return Ok(0);
//         }

//         let mut count = 0;
//         for licence in &licences {
//             let exists = sqlx::query_scalar::<_, i64>(
//                 "SELECT 1 FROM activation_keys WHERE id = ?"
//             )
//             .bind(licence.id)
//             .fetch_optional(&self.local)
//             .await?
//             .is_some();

//             if !exists {
//                 sqlx::query(
//                     r#"
//                     INSERT INTO activation_keys (
//                         id, key_text, school_name, plan, status,
//                         created_at, expires_at, uses,
//                         hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
//                         fingerprint, activation_method, revocations,
//                         key_hash, note, created_by, id_etablissement,
//                         synced, sync_date
//                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
//                     "#
//                 )
//                 .bind(licence.id)                           // i64
//                 .bind(&licence.key_text)                    // String
//                 .bind(&licence.school_name)                 // String
//                 .bind(&licence.plan)                        // String
//                 .bind(&licence.status)                      // String (EN CLAIR)
//                 .bind(&licence.created_at)                  // String
//                 .bind(&licence.expires_at)                  // String
//                 .bind(licence.uses)                         // i64
//                 .bind(licence.hw_lock)                      // i64
//                 .bind(licence.two_fa)                       // i64
//                 .bind(&licence.secret_2fa)                  // Option<String>
//                 .bind(licence.ip_restrict)                  // i64
//                 .bind(licence.auto_revoke)                  // i64
//                 .bind(licence.sec_score)                    // i64
//                 .bind(&licence.fingerprint)                 // Option<String>
//                 .bind(&licence.activation_method)           // String
//                 .bind(licence.revocations)                  // i64
//                 .bind(&licence.key_hash)                    // String
//                 .bind(&licence.note)                        // Option<String>
//                 .bind(&licence.created_by)                  // Option<String>
//                 .bind(&licence.id_etablissement)            // Option<String>
//                 .bind(licence.synced)                       // i64
//                 .bind(&licence.sync_date)                   // Option<String>
//                 .execute(&self.local)
//                 .await?;

//                 count += 1;
//                 info!("✅ Activation_key importée: {} ({})", licence.key_text, licence.school_name);
//             }
//         }

//         info!("✅ {} activation_keys synchronisées", count);
//         Ok(count)
//     }

//     // ================================================================
//     // SYNC LICENCES (TABLE licences) - Local → Remote
//     // ================================================================

//     pub async fn sync_licences_table_local_to_remote(&self) -> Result<usize> {
//         info!("📤 Synchronisation table licences: SQLite → PostgreSQL");
        
//         let licences = sqlx::query(
//             r#"
//             SELECT 
//                 licence_id, licence_key, id_etablissement,
//                 type_licence, statut, date_expiration,
//                 activations_max, activations_utilisees, duree,
//                 created_at, updated_at, synced, sync_date
//             FROM licences
//             WHERE synced = 0
//             "#
//         )
//         .fetch_all(&self.local)
//         .await?;

//         if licences.is_empty() {
//             info!("📤 Aucune licence (table licences) à synchroniser");
//             return Ok(0);
//         }

//         info!("📤 {} licences (table licences) à synchroniser", licences.len());

//         let mut tx = self.remote.begin().await?;
//         let mut count = 0;

//         for row in licences {
//             let licence_id: String = row.get("licence_id");
//             let licence_key: String = row.get("licence_key");
//             let id_etablissement: String = row.get("id_etablissement");
//             let type_licence: String = row.get("type_licence");
//             let statut: String = row.get("statut");
//             let date_expiration: String = row.get("date_expiration");
//             let activations_max: i32 = row.get("activations_max");
//             let activations_utilisees: i32 = row.get("activations_utilisees");
//             let duree: String = row.get("duree");
//             let created_at: String = row.get("created_at");
//             let updated_at: String = row.get("updated_at");
//             let synced: i32 = row.get("synced");
//             let sync_date: Option<String> = row.get("sync_date");

//             // ✅ Convertir en UUID
//             let licence_uuid = match Uuid::parse_str(&licence_id) {
//                 Ok(uuid) => uuid,
//                 Err(_) => {
//                     let new_id = Uuid::new_v4();
//                     warn!("🆔 licence_id invalide '{}', remplacement par {}", licence_id, new_id);
//                     new_id
//                 }
//             };

//             let etablissement_uuid = match Uuid::parse_str(&id_etablissement) {
//                 Ok(uuid) => uuid,
//                 Err(_) => {
//                     warn!("⚠️ id_etablissement invalide '{}', utilisation NULL", id_etablissement);
//                     Uuid::nil()
//                 }
//             };

//             // ✅ Convertir les dates
//             let expires_at = chrono::DateTime::parse_from_rfc3339(&date_expiration)
//                 .map(|dt| dt.with_timezone(&chrono::Utc))
//                 .unwrap_or_else(|_| chrono::Utc::now());
            
//             let created_at_dt = chrono::DateTime::parse_from_rfc3339(&created_at)
//                 .map(|dt| dt.with_timezone(&chrono::Utc))
//                 .unwrap_or_else(|_| chrono::Utc::now());
            
//             let updated_at_dt = chrono::DateTime::parse_from_rfc3339(&updated_at)
//                 .map(|dt| dt.with_timezone(&chrono::Utc))
//                 .unwrap_or_else(|_| chrono::Utc::now());

//             let sync_date_dt = sync_date
//                 .as_ref()
//                 .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
//                 .map(|dt| dt.with_timezone(&chrono::Utc));

//             let now = chrono::Utc::now();

//             // ✅ Vérifier si la licence existe déjà
//             let exists: bool = sqlx::query_scalar(
//                 "SELECT EXISTS(SELECT 1 FROM licences WHERE licence_id = $1)"
//             )
//             .bind(licence_uuid)
//             .fetch_optional(&mut *tx)
//             .await?
//             .unwrap_or(false);

//             if exists {
//                 // Mise à jour
//                 sqlx::query(
//                     r#"
//                     UPDATE licences SET
//                         licence_key = $1,
//                         id_etablissement = $2,
//                         type_licence = $3,
//                         statut = $4,
//                         date_expiration = $5,
//                         activations_max = $6,
//                         activations_utilisees = $7,
//                         duree = $8,
//                         updated_at = $9,
//                         synced = $10,
//                         sync_date = $11
//                     WHERE licence_id = $12
//                     "#
//                 )
//                 .bind(&licence_key)
//                 .bind(etablissement_uuid)
//                 .bind(&type_licence)
//                 .bind(&statut)
//                 .bind(expires_at)
//                 .bind(activations_max)
//                 .bind(activations_utilisees)
//                 .bind(&duree)
//                 .bind(updated_at_dt)
//                 .bind(synced)
//                 .bind(sync_date_dt)
//                 .bind(licence_uuid)
//                 .execute(&mut *tx)
//                 .await?;
//             } else {
//                 // Insertion
//                 sqlx::query(
//                     r#"
//                     INSERT INTO licences (
//                         licence_id, licence_key, id_etablissement,
//                         type_licence, statut, date_expiration,
//                         activations_max, activations_utilisees, duree,
//                         created_at, updated_at, synced, sync_date
//                     ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
//                     "#
//                 )
//                 .bind(licence_uuid)
//                 .bind(&licence_key)
//                 .bind(etablissement_uuid)
//                 .bind(&type_licence)
//                 .bind(&statut)
//                 .bind(expires_at)
//                 .bind(activations_max)
//                 .bind(activations_utilisees)
//                 .bind(&duree)
//                 .bind(created_at_dt)
//                 .bind(updated_at_dt)
//                 .bind(synced)
//                 .bind(sync_date_dt)
//                 .execute(&mut *tx)
//                 .await?;
//             }

//             // ✅ Marquer comme synchronisé dans SQLite
//             sqlx::query(
//                 r#"
//                 UPDATE licences
//                 SET synced = 1, sync_date = ?
//                 WHERE licence_id = ?
//                 "#
//             )
//             .bind(now.to_rfc3339())
//             .bind(&licence_id)
//             .execute(&self.local)
//             .await?;

//             count += 1;
//             info!("✅ Licence (table licences) synchronisée: {}", licence_key);
//         }

//         tx.commit().await?;
//         info!("✅ {} licences (table licences) synchronisées", count);
//         Ok(count)
//     }

//     // ================================================================
//     // SYNC ABONNEMENTS - Local → Remote 
//     // ================================================================

//     pub async fn sync_abonnements_local_to_remote(&self) -> Result<usize> {
//         info!("📤 Synchronisation abonnements: SQLite → PostgreSQL");
        
//         let abonnements = sqlx::query(
//             r#"
//             SELECT 
//                 abonnement_id, id_etablissement, licence_id, offre_id,
//                 plan, duree, montant_original, montant_remise, montant_final,
//                 devise, date_debut, date_debut_periode, date_fin_periode,
//                 date_prochain_paiement, date_fin, date_annulation,
//                 statut, statut_renouvellement, renouvellement_auto,
//                 metadata, created_at, updated_at
//             FROM abonnements
//             WHERE synced = 0
//             ORDER BY created_at ASC
//             "#
//         )
//         .fetch_all(&self.local)
//         .await?;

//         if abonnements.is_empty() {
//             info!("📤 Aucun abonnement à synchroniser");
//             return Ok(0);
//         }

//         info!("📤 {} abonnements à synchroniser", abonnements.len());

//         let mut count = 0;
//         let mut errors = Vec::new();

//         let mut tx = self.remote.begin().await?;

//         for record in abonnements {
//             // ✅ Convertir les IDs en UUID
//             let abonnement_id = match Uuid::parse_str(&record.get::<String, _>("abonnement_id")) {
//                 Ok(uuid) => uuid,
//                 Err(_) => Uuid::new_v4(),
//             };
            
//             let id_etablissement = match Uuid::parse_str(&record.get::<String, _>("id_etablissement")) {
//                 Ok(uuid) => uuid,
//                 Err(_) => {
//                     error!("❌ id_etablissement invalide, génération d'un nouveau");
//                     Uuid::new_v4()
//                 }
//             };
            
//             let licence_id = match Uuid::parse_str(&record.get::<String, _>("licence_id")) {
//                 Ok(uuid) => uuid,
//                 Err(_) => {
//                     error!("❌ licence_id invalide, génération d'un nouveau");
//                     Uuid::new_v4()
//                 }
//             };
            
//             let offre_id: Option<Uuid> = record.get::<Option<String>, _>("offre_id")
//                 .and_then(|s| Uuid::parse_str(&s).ok());

//             let plan: String = record.get("plan");
//             let duree: String = record.get("duree");
//             let montant_original: i32 = record.get("montant_original");
//             let montant_remise: i32 = record.get("montant_remise");
//             let montant_final: i32 = record.get("montant_final");
//             let devise: String = record.get("devise");
//             let statut: String = record.get("statut");
//             let statut_renouvellement: String = record.get("statut_renouvellement");
            
//             // ✅ Convertir renouvellement_auto en booléen
//             let renouvellement_auto_i32: i32 = record.get("renouvellement_auto");
//             let renouvellement_auto_bool = renouvellement_auto_i32 == 1;

//             let metadata: Option<String> = record.get("metadata");

//             // ✅ Convertir les dates en TIMESTAMPTZ
//             let date_debut = chrono::DateTime::parse_from_rfc3339(&record.get::<String, _>("date_debut"))
//                 .map(|dt| dt.with_timezone(&chrono::Utc))
//                 .unwrap_or_else(|_| chrono::Utc::now());
            
//             let date_debut_periode = record.get::<Option<String>, _>("date_debut_periode")
//                 .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
//                 .map(|dt| dt.with_timezone(&chrono::Utc));
            
//             let date_fin_periode = record.get::<Option<String>, _>("date_fin_periode")
//                 .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
//                 .map(|dt| dt.with_timezone(&chrono::Utc));
            
//             let date_prochain_paiement = record.get::<Option<String>, _>("date_prochain_paiement")
//                 .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
//                 .map(|dt| dt.with_timezone(&chrono::Utc));
            
//             let date_fin = record.get::<Option<String>, _>("date_fin")
//                 .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
//                 .map(|dt| dt.with_timezone(&chrono::Utc));
            
//             let date_annulation = record.get::<Option<String>, _>("date_annulation")
//                 .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
//                 .map(|dt| dt.with_timezone(&chrono::Utc));

//             let created_at = chrono::DateTime::parse_from_rfc3339(&record.get::<String, _>("created_at"))
//                 .map(|dt| dt.with_timezone(&chrono::Utc))
//                 .unwrap_or_else(|_| chrono::Utc::now());
            
//             let updated_at = chrono::DateTime::parse_from_rfc3339(&record.get::<String, _>("updated_at"))
//                 .map(|dt| dt.with_timezone(&chrono::Utc))
//                 .unwrap_or_else(|_| chrono::Utc::now());

//             let now = chrono::Utc::now();

//             // ✅ REQUÊTE CORRIGÉE AVEC CAST JSONB
//             let result = sqlx::query(
//                 r#"
//                 INSERT INTO abonnements (
//                     abonnement_id, id_etablissement, licence_id, offre_id,
//                     plan, duree, montant_original, montant_remise, montant_final,
//                     devise, date_debut, date_debut_periode, date_fin_periode,
//                     date_prochain_paiement, date_fin, date_annulation,
//                     statut, statut_renouvellement, renouvellement_auto,
//                     metadata, created_at, updated_at, synced, sync_date
//                 ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20::jsonb, $21, $22, 1, $23)
//                 ON CONFLICT (abonnement_id) DO UPDATE SET
//                     id_etablissement = EXCLUDED.id_etablissement,
//                     licence_id = EXCLUDED.licence_id,
//                     offre_id = EXCLUDED.offre_id,
//                     plan = EXCLUDED.plan,
//                     duree = EXCLUDED.duree,
//                     montant_original = EXCLUDED.montant_original,
//                     montant_remise = EXCLUDED.montant_remise,
//                     montant_final = EXCLUDED.montant_final,
//                     devise = EXCLUDED.devise,
//                     date_debut = EXCLUDED.date_debut,
//                     date_debut_periode = EXCLUDED.date_debut_periode,
//                     date_fin_periode = EXCLUDED.date_fin_periode,
//                     date_prochain_paiement = EXCLUDED.date_prochain_paiement,
//                     date_fin = EXCLUDED.date_fin,
//                     date_annulation = EXCLUDED.date_annulation,
//                     statut = EXCLUDED.statut,
//                     statut_renouvellement = EXCLUDED.statut_renouvellement,
//                     renouvellement_auto = EXCLUDED.renouvellement_auto,
//                     metadata = EXCLUDED.metadata,
//                     updated_at = EXCLUDED.updated_at,
//                     synced = EXCLUDED.synced,
//                     sync_date = EXCLUDED.sync_date
//                 "#
//             )
//             .bind(abonnement_id)                         // $1 - UUID
//             .bind(id_etablissement)                      // $2 - UUID
//             .bind(licence_id)                            // $3 - UUID
//             .bind(offre_id)                              // $4 - Option<UUID>
//             .bind(&plan)                                 // $5 - String
//             .bind(&duree)                                // $6 - String
//             .bind(montant_original)                      // $7 - i32
//             .bind(montant_remise)                        // $8 - i32
//             .bind(montant_final)                         // $9 - i32
//             .bind(&devise)                               // $10 - String
//             .bind(date_debut)                            // $11 - TIMESTAMPTZ
//             .bind(date_debut_periode)                    // $12 - Option<TIMESTAMPTZ>
//             .bind(date_fin_periode)                      // $13 - Option<TIMESTAMPTZ>
//             .bind(date_prochain_paiement)                // $14 - Option<TIMESTAMPTZ>
//             .bind(date_fin)                              // $15 - Option<TIMESTAMPTZ>
//             .bind(date_annulation)                       // $16 - Option<TIMESTAMPTZ>
//             .bind(&statut)                               // $17 - String
//             .bind(&statut_renouvellement)                // $18 - String
//             .bind(renouvellement_auto_bool)              // $19 - BOOLEAN (true/false)
//             .bind(&metadata)                             // $20 - Option<String> avec ::jsonb
//             .bind(created_at)                            // $21 - TIMESTAMPTZ
//             .bind(updated_at)                            // $22 - TIMESTAMPTZ
//             .bind(now)                                   // $23 - TIMESTAMPTZ (sync_date)
//             .execute(&mut *tx)
//             .await;

//             match result {
//                 Ok(_) => {
//                     sqlx::query(
//                         r#"
//                         UPDATE abonnements
//                         SET synced = 1, sync_date = ?
//                         WHERE abonnement_id = ?
//                         "#
//                     )
//                     .bind(now.to_rfc3339())
//                     .bind(&abonnement_id.to_string())
//                     .execute(&self.local)
//                     .await?;

//                     count += 1;
//                     info!("✅ Abonnement synchronisé: {} ({})", abonnement_id, plan);
//                 }
//                 Err(e) => {
//                     error!("❌ Erreur sync abonnement {}: {}", abonnement_id, e);
//                     errors.push(format!("{}: {}", abonnement_id, e));
//                 }
//             }
//         }

//         // ✅ Ne commit que si tout a réussi
//         if errors.is_empty() {
//             tx.commit().await?;
//         } else {
//             // ✅ Rollback en cas d'erreurs
//             tx.rollback().await?;
//             warn!("⚠️ {} erreurs lors de la sync des abonnements", errors.len());
//         }

//         info!("✅ {} abonnements synchronisés", count);
//         Ok(count)
//     }

//     // ================================================================
//     // SYNC ABONNEMENTS - Remote → Local
//     // ✅ CORRIGÉ : renouvellement_auto est un BOOLEAN en PostgreSQL
//     // ================================================================

//     pub async fn sync_abonnements_remote_to_local(&self) -> Result<usize> {
//         info!("📥 Synchronisation abonnements: PostgreSQL → SQLite");
        
//         let remote_abonnements = sqlx::query(
//             r#"
//             SELECT 
//                 abonnement_id::TEXT, id_etablissement::TEXT, licence_id::TEXT, offre_id::TEXT,
//                 plan, duree, montant_original, montant_remise, montant_final,
//                 devise, date_debut, date_debut_periode, date_fin_periode,
//                 date_prochain_paiement, date_fin, date_annulation,
//                 statut, statut_renouvellement, renouvellement_auto,
//                 metadata, created_at, updated_at
//             FROM abonnements
//             WHERE sync_date > COALESCE(
//                 (SELECT MAX(sync_date) FROM abonnements WHERE synced = 0),
//                 '1970-01-01'
//             )
//             "#
//         )
//         .fetch_all(&self.remote)
//         .await?;

//         if remote_abonnements.is_empty() {
//             info!("📥 Aucun abonnement à synchroniser");
//             return Ok(0);
//         }

//         info!("📥 {} abonnements à synchroniser", remote_abonnements.len());

//         let mut count = 0;
//         for record in remote_abonnements {
//             let abonnement_id: String = record.get("abonnement_id");
//             let id_etablissement: String = record.get("id_etablissement");
//             let licence_id: String = record.get("licence_id");
//             let offre_id: Option<String> = record.get("offre_id");
//             let plan: String = record.get("plan");
//             let duree: String = record.get("duree");
//             let montant_original: i32 = record.get("montant_original");
//             let montant_remise: i32 = record.get("montant_remise");
//             let montant_final: i32 = record.get("montant_final");
//             let devise: String = record.get("devise");
//             let statut: String = record.get("statut");
//             let statut_renouvellement: String = record.get("statut_renouvellement");
            
//             // ✅ CORRIGÉ : renouvellement_auto est un BOOLEAN en PostgreSQL
//             let renouvellement_auto: bool = record.get("renouvellement_auto");
            
//             let metadata: Option<String> = record.get("metadata");

//             // ✅ Convertir les dates en String pour SQLite
//             let date_debut: DateTime<Utc> = record.get("date_debut");
//             let date_debut_str = date_debut.to_rfc3339();
            
//             let date_debut_periode: Option<DateTime<Utc>> = record.get("date_debut_periode");
//             let date_debut_periode_str = date_debut_periode.map(|d| d.to_rfc3339());
            
//             let date_fin_periode: Option<DateTime<Utc>> = record.get("date_fin_periode");
//             let date_fin_periode_str = date_fin_periode.map(|d| d.to_rfc3339());
            
//             let date_prochain_paiement: Option<DateTime<Utc>> = record.get("date_prochain_paiement");
//             let date_prochain_paiement_str = date_prochain_paiement.map(|d| d.to_rfc3339());
            
//             let date_fin: Option<DateTime<Utc>> = record.get("date_fin");
//             let date_fin_str = date_fin.map(|d| d.to_rfc3339());
            
//             let date_annulation: Option<DateTime<Utc>> = record.get("date_annulation");
//             let date_annulation_str = date_annulation.map(|d| d.to_rfc3339());

//             let created_at: DateTime<Utc> = record.get("created_at");
//             let created_at_str = created_at.to_rfc3339();
            
//             let updated_at: DateTime<Utc> = record.get("updated_at");
//             let updated_at_str = updated_at.to_rfc3339();

//             let now = chrono::Utc::now().to_rfc3339();

//             let exists = sqlx::query_scalar::<_, i64>(
//                 "SELECT 1 FROM abonnements WHERE abonnement_id = ?"
//             )
//             .bind(&abonnement_id)
//             .fetch_optional(&self.local)
//             .await?
//             .is_some();

//             if exists {
//                 sqlx::query(
//                     r#"
//                     UPDATE abonnements SET
//                         id_etablissement = ?,
//                         licence_id = ?,
//                         offre_id = ?,
//                         plan = ?,
//                         duree = ?,
//                         montant_original = ?,
//                         montant_remise = ?,
//                         montant_final = ?,
//                         devise = ?,
//                         date_debut = ?,
//                         date_debut_periode = ?,
//                         date_fin_periode = ?,
//                         date_prochain_paiement = ?,
//                         date_fin = ?,
//                         date_annulation = ?,
//                         statut = ?,
//                         statut_renouvellement = ?,
//                         renouvellement_auto = ?,
//                         metadata = ?,
//                         updated_at = ?,
//                         synced = 1,
//                         sync_date = ?
//                     WHERE abonnement_id = ?
//                     "#
//                 )
//                 .bind(&id_etablissement)
//                 .bind(&licence_id)
//                 .bind(&offre_id)
//                 .bind(&plan)
//                 .bind(&duree)
//                 .bind(montant_original)
//                 .bind(montant_remise)
//                 .bind(montant_final)
//                 .bind(&devise)
//                 .bind(&date_debut_str)
//                 .bind(&date_debut_periode_str)
//                 .bind(&date_fin_periode_str)
//                 .bind(&date_prochain_paiement_str)
//                 .bind(&date_fin_str)
//                 .bind(&date_annulation_str)
//                 .bind(&statut)
//                 .bind(&statut_renouvellement)
//                 .bind(renouvellement_auto as i32)  // ✅ Conversion bool → i32 pour SQLite
//                 .bind(&metadata)
//                 .bind(&updated_at_str)
//                 .bind(&now)
//                 .bind(&abonnement_id)
//                 .execute(&self.local)
//                 .await?;
//             } else {
//                 sqlx::query(
//                     r#"
//                     INSERT INTO abonnements (
//                         abonnement_id, id_etablissement, licence_id, offre_id,
//                         plan, duree, montant_original, montant_remise, montant_final,
//                         devise, date_debut, date_debut_periode, date_fin_periode,
//                         date_prochain_paiement, date_fin, date_annulation,
//                         statut, statut_renouvellement, renouvellement_auto,
//                         metadata, created_at, updated_at, synced, sync_date
//                     ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
//                     "#
//                 )
//                 .bind(&abonnement_id)
//                 .bind(&id_etablissement)
//                 .bind(&licence_id)
//                 .bind(&offre_id)
//                 .bind(&plan)
//                 .bind(&duree)
//                 .bind(montant_original)
//                 .bind(montant_remise)
//                 .bind(montant_final)
//                 .bind(&devise)
//                 .bind(&date_debut_str)
//                 .bind(&date_debut_periode_str)
//                 .bind(&date_fin_periode_str)
//                 .bind(&date_prochain_paiement_str)
//                 .bind(&date_fin_str)
//                 .bind(&date_annulation_str)
//                 .bind(&statut)
//                 .bind(&statut_renouvellement)
//                 .bind(renouvellement_auto as i32)  // ✅ Conversion bool → i32 pour SQLite
//                 .bind(&metadata)
//                 .bind(&created_at_str)
//                 .bind(&updated_at_str)
//                 .bind(1)
//                 .bind(&now)
//                 .execute(&self.local)
//                 .await?;
//             }

//             count += 1;
//             info!("✅ Abonnement importé: {} ({})", abonnement_id, plan);
//         }

//         info!("✅ {} abonnements synchronisés", count);
//         Ok(count)
//     }

//     // ================================================================
//     // UTILITAIRES
//     // ================================================================

//     pub async fn get_pending_changes(&self) -> Result<usize> {
//         let licences: i64 = sqlx::query_scalar(
//             "SELECT COUNT(*) FROM activation_keys WHERE synced = 0"
//         )
//         .fetch_one(&self.local)
//         .await?;
        
//         let abonnements: i64 = sqlx::query_scalar(
//             "SELECT COUNT(*) FROM abonnements WHERE synced = 0"
//         )
//         .fetch_one(&self.local)
//         .await?;
        
//         let etablissements: i64 = sqlx::query_scalar(
//             "SELECT COUNT(*) FROM Etablissement WHERE synced = 0"
//         )
//         .fetch_one(&self.local)
//         .await?;
        
//         let total = (licences + abonnements + etablissements) as usize;
//         info!("📊 Modifications en attente: {} (activation_keys: {}, abonnements: {}, établissements: {})", 
//             total, licences, abonnements, etablissements);
        
//         Ok(total)
//     }
// }

// impl Clone for SyncEngine {
//     fn clone(&self) -> Self {
//         Self {
//             local: self.local.clone(),
//             remote: self.remote.clone(),
//             key_manager: self.key_manager.clone(),
//         }
//     }
// }


// src/sync/engine.rs - VERSION CORRIGÉE COMPLÈTE (SOLUTION DÉFINITIVE)

use sqlx::{SqlitePool, PgPool, Row};
use anyhow::Result;
use log::{info, error, warn};
use crate::database::local::repositories as LocalRepo;
use crate::database::remote::repositories as RemoteRepo;
use crate::crypto::CryptoKeyManager;
use crate::crypto::SmartEncryption;        // ✅ AJOUTÉ
use crate::crypto::DataSensitivity;        // ✅ AJOUTÉ
use serde_json::Value as JsonValue;
use chrono::{DateTime, Utc};
use uuid::Uuid;

pub struct SyncEngine {
    local: SqlitePool,
    remote: PgPool,
    key_manager: CryptoKeyManager,
}

impl SyncEngine {
    pub fn new(local: SqlitePool, remote: PgPool, key_manager: CryptoKeyManager) -> Self {
        Self {
            local,
            remote,
            key_manager,
        }
    }

    // ================================================================
    // FULL SYNC - COMPLET AVEC TOUTES LES TABLES
    // ================================================================

    pub async fn full_sync(&self) -> Result<(usize, usize)> {
        info!("🔄 Synchronisation complète...");
        
        let mut total_uploaded = 0;
        let mut total_downloaded = 0;
        
        // ✅ 1. Établissements
        match self.sync_etablissements_local_to_remote().await {
            Ok(count) => {
                total_uploaded += count;
                info!("✅ Établissements uploadés: {}", count);
            }
            Err(e) => {
                error!("❌ Erreur sync établissements local→remote: {}", e);
            }
        }
        match self.sync_etablissements_remote_to_local().await {
            Ok(count) => {
                total_downloaded += count;
                info!("✅ Établissements downloadés: {}", count);
            }
            Err(e) => {
                error!("❌ Erreur sync établissements remote→local: {}", e);
            }
        }

        // ✅ 2. Offres
        match self.sync_offres_remote_to_local().await {
            Ok(count) => {
                total_downloaded += count;
                info!("✅ Offres downloadées: {}", count);
            }
            Err(e) => {
                error!("❌ Erreur sync offres remote→local: {}", e);
            }
        }

        // ✅ 3. Activation Keys (table activation_keys)
        match self.sync_licences_local_to_remote().await {
            Ok(count) => {
                total_uploaded += count;
                info!("✅ Activation Keys uploadées: {}", count);
            }
            Err(e) => {
                error!("❌ Erreur sync activation_keys local→remote: {}", e);
            }
        }
        match self.sync_licences_remote_to_local().await {
            Ok(count) => {
                total_downloaded += count;
                info!("✅ Activation Keys downloadées: {}", count);
            }
            Err(e) => {
                error!("❌ Erreur sync activation_keys remote→local: {}", e);
            }
        }

        // ✅ 4. Licences (table licences) - NOUVEAU
        match self.sync_licences_table_local_to_remote().await {
            Ok(count) => {
                total_uploaded += count;
                info!("✅ Licences (table) uploadées: {}", count);
            }
            Err(e) => {
                error!("❌ Erreur sync licences table local→remote: {}", e);
            }
        }

        // ✅ 5. Abonnements (APRÈS les licences)
        match self.sync_abonnements_local_to_remote().await {
            Ok(count) => {
                total_uploaded += count;
                info!("✅ Abonnements uploadés: {}", count);
            }
            Err(e) => {
                error!("❌ Erreur sync abonnements local→remote: {}", e);
            }
        }
        match self.sync_abonnements_remote_to_local().await {
            Ok(count) => {
                total_downloaded += count;
                info!("✅ Abonnements downloadés: {}", count);
            }
            Err(e) => {
                error!("❌ Erreur sync abonnements remote→local: {}", e);
            }
        }

        info!("✅ Sync complète: {} uploadés, {} downloadés", total_uploaded, total_downloaded);
        Ok((total_uploaded, total_downloaded))
    }

    // ================================================================
    // SYNC ÉTABLISSEMENTS - Local → Remote
    // ================================================================

    pub async fn sync_etablissements_local_to_remote(&self) -> Result<usize> {
        info!("📤 Synchronisation établissements: SQLite → PostgreSQL");
        
        let etablissements = LocalRepo::etablissement::get_unsynced(&self.local, &self.key_manager).await?;
        
        if etablissements.is_empty() {
            info!("📤 Aucun établissement à synchroniser");
            return Ok(0);
        }

        info!("📤 {} établissements à synchroniser", etablissements.len());

        let mut success_count = 0;
        let mut errors = Vec::new();

        let mut tx = self.remote.begin().await?;

        for etab in &etablissements {
            if etab.id_etablissement.is_empty() {
                let new_id = Uuid::new_v4().to_string();
                warn!("🆔 ID vide pour '{}', génération forcée", etab.nom);
                
                sqlx::query(
                    r#"
                    UPDATE Etablissement 
                    SET id_etablissement = ?, sync_date = ? 
                    WHERE id_etablissement = '' AND nom = ?
                    "#
                )
                .bind(&new_id)
                .bind(chrono::Utc::now().to_rfc3339())
                .bind(&etab.nom)
                .execute(&self.local)
                .await?;
                
                let mut etab_corrige = etab.clone();
                etab_corrige.id_etablissement = new_id;
                
                match RemoteRepo::etablissement::upsert(&mut *tx, &etab_corrige, &self.key_manager).await {
                    Ok(_) => {
                        LocalRepo::etablissement::mark_synced(&self.local, &etab_corrige.id_etablissement).await?;
                        success_count += 1;
                        info!("✅ Établissement synchronisé après correction: {}", etab_corrige.nom);
                    }
                    Err(e) => {
                        error!("❌ Erreur upsert {}: {}", etab_corrige.nom, e);
                        errors.push(format!("{}: {}", etab_corrige.nom, e));
                    }
                }
                continue;
            }

            match RemoteRepo::etablissement::upsert(&mut *tx, etab, &self.key_manager).await {
                Ok(_) => {
                    LocalRepo::etablissement::mark_synced(&self.local, &etab.id_etablissement).await?;
                    success_count += 1;
                    info!("✅ Établissement synchronisé: {} ({})", etab.nom, etab.id_etablissement);
                }
                Err(e) => {
                    error!("❌ Erreur upsert {}: {}", etab.nom, e);
                    errors.push(format!("{}: {}", etab.nom, e));
                }
            }
        }

        tx.commit().await?;

        if !errors.is_empty() {
            warn!("⚠️ {} erreurs lors de la sync", errors.len());
        }

        info!("✅ {} établissements synchronisés sur {}", success_count, etablissements.len());
        Ok(success_count)
    }

    // ================================================================
    // SYNC ÉTABLISSEMENTS - Remote → Local
    // ================================================================

    pub async fn sync_etablissements_remote_to_local(&self) -> Result<usize> {
        info!("📥 Synchronisation établissements: PostgreSQL → SQLite");
        
        let etablissements = RemoteRepo::etablissement::get_all(&self.remote, &self.key_manager).await?;
        
        if etablissements.is_empty() {
            info!("📥 Aucun établissement à synchroniser");
            return Ok(0);
        }

        let mut count = 0;
        for etab in &etablissements {
            let exists = sqlx::query_scalar::<_, i64>(
                "SELECT 1 FROM Etablissement WHERE id_etablissement = ?"
            )
            .bind(&etab.id_etablissement)
            .fetch_optional(&self.local)
            .await?
            .is_some();

            if !exists {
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
                .bind(&etab.id_etablissement)
                .bind(&etab.nom)
                .bind(&etab.sigle)
                .bind(&etab.numero_agrement)
                .bind(&etab.numero_fiscal)
                .bind(&etab.registre_commerciale)
                .bind(&etab.type_etablissement)
                .bind(&etab.statut_juridique)
                .bind(&etab.pays)
                .bind(&etab.region)
                .bind(&etab.ville)
                .bind(&etab.commune)
                .bind(&etab.quartier)
                .bind(&etab.adresse)
                .bind(&etab.code_postal)
                .bind(&etab.telephone_principal)
                .bind(&etab.telephone_secondaire)
                .bind(&etab.email)
                .bind(&etab.site_web)
                .bind(&etab.annee_scolaire_debut)
                .bind(&etab.annee_scolaire_fin)
                .bind(&etab.statut)
                .bind(&etab.date_creation)
                .bind(&etab.date_modification)
                .bind(etab.synced)
                .bind(&etab.sync_date)
                .execute(&self.local)
                .await?;

                count += 1;
                info!("✅ Établissement importé: {} ({})", etab.nom, etab.id_etablissement);
            }
        }

        info!("✅ {} établissements synchronisés", count);
        Ok(count)
    }

    // ================================================================
    // SYNC OFFRES - Remote → Local
    // ================================================================

    pub async fn sync_offres_remote_to_local(&self) -> Result<usize> {
        info!("📥 Synchronisation offres: PostgreSQL → SQLite");
        
        let remote_offres = sqlx::query(
            r#"
            SELECT 
                offre_id::TEXT, code, nom, description, statut, duree,
                prix, devise, prix_original, reduction_pourcentage,
                essai_gratuit, duree_essai_jours, fonctionnalites,
                renouvellement_automatique, grace_period_jours,
                icon, couleur, ordre_affichage, est_populaire, est_meilleur_rapport,
                nombre_abonnes, total_revenu, created_at, updated_at
            FROM offres
            WHERE statut = 'ACTIF'
            "#
        )
        .fetch_all(&self.remote)
        .await?;

        if remote_offres.is_empty() {
            info!("📥 Aucune offre à synchroniser");
            return Ok(0);
        }

        info!("📥 {} offres à synchroniser", remote_offres.len());

        let mut count = 0;
        for record in remote_offres {
            let offre_id: String = record.get("offre_id");
            let code: String = record.get("code");
            let nom: String = record.get("nom");
            let description: Option<String> = record.get("description");
            let statut: String = record.get("statut");
            let duree: String = record.get("duree");
            let prix: i32 = record.get("prix");
            let devise: String = record.get("devise");
            let prix_original: Option<i32> = record.get("prix_original");
            let reduction_pourcentage: Option<i32> = record.get("reduction_pourcentage");
            let essai_gratuit: bool = record.get("essai_gratuit");
            let duree_essai_jours: Option<i32> = record.get("duree_essai_jours");
            let fonctionnalites: JsonValue = record.get("fonctionnalites");
            let renouvellement_automatique: bool = record.get("renouvellement_automatique");
            let grace_period_jours: i32 = record.get("grace_period_jours");
            let icon: Option<String> = record.get("icon");
            let couleur: Option<String> = record.get("couleur");
            let ordre_affichage: i32 = record.get("ordre_affichage");
            let est_populaire: bool = record.get("est_populaire");
            let est_meilleur_rapport: bool = record.get("est_meilleur_rapport");
            let nombre_abonnes: i32 = record.get("nombre_abonnes");
            let total_revenu: i32 = record.get("total_revenu");
            
            let created_at: DateTime<Utc> = record.get("created_at");
            let updated_at: DateTime<Utc> = record.get("updated_at");

            let created_at_str = created_at.to_rfc3339();
            let updated_at_str = updated_at.to_rfc3339();
            let fonctionnalites_str = fonctionnalites.to_string();

            let exists = sqlx::query_scalar::<_, i64>(
                "SELECT 1 FROM offres_cache WHERE offre_id = ?"
            )
            .bind(&offre_id)
            .fetch_optional(&self.local)
            .await?
            .is_some();

            if exists {
                sqlx::query(
                    r#"
                    UPDATE offres_cache SET
                        code = ?, nom = ?, description = ?,
                        statut = ?, duree = ?,
                        prix = ?, devise = ?,
                        prix_original = ?, reduction_pourcentage = ?,
                        essai_gratuit = ?, duree_essai_jours = ?,
                        fonctionnalites = ?,
                        renouvellement_automatique = ?, grace_period_jours = ?,
                        icon = ?, couleur = ?,
                        ordre_affichage = ?, est_populaire = ?, est_meilleur_rapport = ?,
                        nombre_abonnes = ?, total_revenu = ?,
                        updated_at = ?
                    WHERE offre_id = ?
                    "#
                )
                .bind(&code)
                .bind(&nom)
                .bind(&description)
                .bind(&statut)
                .bind(&duree)
                .bind(prix)
                .bind(&devise)
                .bind(prix_original)
                .bind(reduction_pourcentage)
                .bind(essai_gratuit as i32)
                .bind(duree_essai_jours)
                .bind(&fonctionnalites_str)
                .bind(renouvellement_automatique as i32)
                .bind(grace_period_jours)
                .bind(&icon)
                .bind(&couleur)
                .bind(ordre_affichage)
                .bind(est_populaire as i32)
                .bind(est_meilleur_rapport as i32)
                .bind(nombre_abonnes)
                .bind(total_revenu)
                .bind(&updated_at_str)
                .bind(&offre_id)
                .execute(&self.local)
                .await?;
            } else {
                sqlx::query(
                    r#"
                    INSERT INTO offres_cache (
                        offre_id, code, nom, description, statut, duree,
                        prix, devise, prix_original, reduction_pourcentage,
                        essai_gratuit, duree_essai_jours, fonctionnalites,
                        renouvellement_automatique, grace_period_jours,
                        icon, couleur, ordre_affichage, est_populaire, est_meilleur_rapport,
                        nombre_abonnes, total_revenu, created_at, updated_at
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    "#
                )
                .bind(&offre_id)
                .bind(&code)
                .bind(&nom)
                .bind(&description)
                .bind(&statut)
                .bind(&duree)
                .bind(prix)
                .bind(&devise)
                .bind(prix_original)
                .bind(reduction_pourcentage)
                .bind(essai_gratuit as i32)
                .bind(duree_essai_jours)
                .bind(&fonctionnalites_str)
                .bind(renouvellement_automatique as i32)
                .bind(grace_period_jours)
                .bind(&icon)
                .bind(&couleur)
                .bind(ordre_affichage)
                .bind(est_populaire as i32)
                .bind(est_meilleur_rapport as i32)
                .bind(nombre_abonnes)
                .bind(total_revenu)
                .bind(&created_at_str)
                .bind(&updated_at_str)
                .execute(&self.local)
                .await?;
            }

            count += 1;
            info!("✅ Offre synchronisée: {} ({})", nom, code);
        }

        info!("✅ {} offres synchronisées", count);
        Ok(count)
    }

    // ================================================================
    // SYNC LICENCES (activation_keys) - Local → Remote 
    // ================================================================

    pub async fn sync_licences_local_to_remote(&self) -> Result<usize> {
        info!("📤 Synchronisation activation_keys: SQLite → PostgreSQL");
        
        let licences = LocalRepo::licence::get_unsynced(&self.local, &self.key_manager).await?;
        
        if licences.is_empty() {
            info!("📤 Aucune activation_key à synchroniser");
            return Ok(0);
        }

        info!("📤 {} activation_keys à synchroniser", licences.len());

        let mut tx = self.remote.begin().await?;

        for licence in &licences {
            let id_etablissement_uuid: Option<Uuid> = licence.id_etablissement
                .as_ref()
                .and_then(|s| Uuid::parse_str(s).ok());

            if let Some(etab_uuid) = id_etablissement_uuid {
                let etab_exists: bool = sqlx::query_scalar(
                    "SELECT EXISTS(SELECT 1 FROM Etablissement WHERE id_etablissement = $1)"
                )
                .bind(etab_uuid)
                .fetch_optional(&mut *tx)
                .await?
                .unwrap_or(false);

                if !etab_exists {
                    warn!("⚠️ Établissement {} n'existe pas, création automatique", etab_uuid);
                    
                    let now = chrono::Utc::now();
                    let key = self.key_manager.get_current_key();
                    
                    let nom = format!("Auto-{}", Uuid::new_v4().simple().to_string().chars().take(8).collect::<String>());
                    let agrement = format!("AGR-{}", Uuid::new_v4().simple());
                    let fiscal = format!("FISC-{}", Uuid::new_v4().simple());
                    
                    let nom_encrypted = SmartEncryption::encrypt_smart(nom.as_bytes(), DataSensitivity::Sensitive, &key.key)?;
                    let agrement_encrypted = SmartEncryption::encrypt_smart(agrement.as_bytes(), DataSensitivity::Sensitive, &key.key)?;
                    let fiscal_encrypted = SmartEncryption::encrypt_smart(fiscal.as_bytes(), DataSensitivity::Sensitive, &key.key)?;
                    let pays_encrypted = SmartEncryption::encrypt_smart("Côte d'Ivoire".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
                    let region_encrypted = SmartEncryption::encrypt_smart("Abidjan".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
                    let ville_encrypted = SmartEncryption::encrypt_smart("Abidjan".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
                    let adresse_encrypted = SmartEncryption::encrypt_smart("N/A".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
                    let telephone_encrypted = SmartEncryption::encrypt_smart("00000000".as_bytes(), DataSensitivity::Sensitive, &key.key)?;
                    let annee_debut_encrypted = SmartEncryption::encrypt_smart("2025".as_bytes(), DataSensitivity::Public, &key.key)?;
                    let annee_fin_encrypted = SmartEncryption::encrypt_smart("2026".as_bytes(), DataSensitivity::Public, &key.key)?;
                    let now_encrypted = SmartEncryption::encrypt_smart(now.to_rfc3339().as_bytes(), DataSensitivity::Public, &key.key)?;

                    sqlx::query(
                        r#"
                        INSERT INTO Etablissement (
                            id_etablissement, nom, numero_agrement, numero_fiscal,
                            type_etablissement, statut_juridique, statut,
                            pays, region, ville, adresse, telephone_principal,
                            annee_scolaire_debut, annee_scolaire_fin, date_creation
                        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
                        "#
                    )
                    .bind(etab_uuid)
                    .bind(&nom_encrypted)
                    .bind(&agrement_encrypted)
                    .bind(&fiscal_encrypted)
                    .bind("PRIVE")
                    .bind("AUTRE")
                    .bind("ACTIF")
                    .bind(&pays_encrypted)
                    .bind(&region_encrypted)
                    .bind(&ville_encrypted)
                    .bind(&adresse_encrypted)
                    .bind(&telephone_encrypted)
                    .bind(&annee_debut_encrypted)
                    .bind(&annee_fin_encrypted)
                    .bind(&now_encrypted)
                    .execute(&mut *tx)
                    .await?;
                    
                    info!("✅ Établissement auto-créé: {}", etab_uuid);
                }
            }

            let sync_date = licence.sync_date.as_ref()
                .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc));

            let key = self.key_manager.get_current_key();
            let encrypted = licence.encrypt(&key.key)?;

            sqlx::query(
                r#"
                INSERT INTO activation_keys (
                    id, key_text, school_name, plan, status,
                    created_at, expires_at, uses,
                    hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
                    fingerprint, activation_method, revocations,
                    key_hash, note, created_by, id_etablissement,
                    synced, sync_date
                ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23)
                ON CONFLICT (id) DO UPDATE SET
                    key_text = EXCLUDED.key_text,
                    school_name = EXCLUDED.school_name,
                    plan = EXCLUDED.plan,
                    status = EXCLUDED.status,
                    expires_at = EXCLUDED.expires_at,
                    uses = EXCLUDED.uses,
                    hw_lock = EXCLUDED.hw_lock,
                    two_fa = EXCLUDED.two_fa,
                    secret_2fa = EXCLUDED.secret_2fa,
                    ip_restrict = EXCLUDED.ip_restrict,
                    auto_revoke = EXCLUDED.auto_revoke,
                    sec_score = EXCLUDED.sec_score,
                    fingerprint = EXCLUDED.fingerprint,
                    activation_method = EXCLUDED.activation_method,
                    revocations = EXCLUDED.revocations,
                    key_hash = EXCLUDED.key_hash,
                    note = EXCLUDED.note,
                    created_by = EXCLUDED.created_by,
                    id_etablissement = EXCLUDED.id_etablissement,
                    synced = EXCLUDED.synced,
                    sync_date = EXCLUDED.sync_date
                "#
            )
            .bind(encrypted.id)
            .bind(&encrypted.key_text)
            .bind(&encrypted.school_name)
            .bind(&encrypted.plan)
            .bind(&encrypted.status)
            .bind(&encrypted.created_at)
            .bind(&encrypted.expires_at)
            .bind(encrypted.uses)
            .bind(encrypted.hw_lock)
            .bind(encrypted.two_fa)
            .bind(&encrypted.secret_2fa)
            .bind(encrypted.ip_restrict)
            .bind(encrypted.auto_revoke)
            .bind(encrypted.sec_score)
            .bind(&encrypted.fingerprint)
            .bind(&encrypted.activation_method)
            .bind(encrypted.revocations)
            .bind(&encrypted.key_hash)
            .bind(&encrypted.note)
            .bind(&encrypted.created_by)
            .bind(id_etablissement_uuid)
            .bind(encrypted.synced)
            .bind(sync_date)
            .execute(&mut *tx)
            .await?;

            LocalRepo::licence::mark_synced(&self.local, licence.id).await?;
        }

        tx.commit().await?;

        info!("✅ {} activation_keys synchronisées", licences.len());
        Ok(licences.len())
    }

    // ================================================================
    // SYNC LICENCES (activation_keys) - Remote → Local
    // ================================================================

    pub async fn sync_licences_remote_to_local(&self) -> Result<usize> {
        info!("📥 Synchronisation activation_keys: PostgreSQL → SQLite");
        
        let licences = RemoteRepo::licence::get_all(&self.remote, &self.key_manager).await?;
        
        if licences.is_empty() {
            info!("📥 Aucune activation_key à synchroniser");
            return Ok(0);
        }

        let mut count = 0;
        for licence in &licences {
            let exists = sqlx::query_scalar::<_, i64>(
                "SELECT 1 FROM activation_keys WHERE id = ?"
            )
            .bind(licence.id)
            .fetch_optional(&self.local)
            .await?
            .is_some();

            if !exists {
                sqlx::query(
                    r#"
                    INSERT INTO activation_keys (
                        id, key_text, school_name, plan, status,
                        created_at, expires_at, uses,
                        hw_lock, two_fa, secret_2fa, ip_restrict, auto_revoke, sec_score,
                        fingerprint, activation_method, revocations,
                        key_hash, note, created_by, id_etablissement,
                        synced, sync_date
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    "#
                )
                .bind(licence.id)
                .bind(&licence.key_text)
                .bind(&licence.school_name)
                .bind(&licence.plan)
                .bind(&licence.status)
                .bind(&licence.created_at)
                .bind(&licence.expires_at)
                .bind(licence.uses)
                .bind(licence.hw_lock)
                .bind(licence.two_fa)
                .bind(&licence.secret_2fa)
                .bind(licence.ip_restrict)
                .bind(licence.auto_revoke)
                .bind(licence.sec_score)
                .bind(&licence.fingerprint)
                .bind(&licence.activation_method)
                .bind(licence.revocations)
                .bind(&licence.key_hash)
                .bind(&licence.note)
                .bind(&licence.created_by)
                .bind(&licence.id_etablissement)
                .bind(licence.synced)
                .bind(&licence.sync_date)
                .execute(&self.local)
                .await?;

                count += 1;
                info!("✅ Activation_key importée: {} ({})", licence.key_text, licence.school_name);
            }
        }

        info!("✅ {} activation_keys synchronisées", count);
        Ok(count)
    }

    // ================================================================
    // SYNC LICENCES (TABLE licences) - Local → Remote
    // ================================================================

    pub async fn sync_licences_table_local_to_remote(&self) -> Result<usize> {
        info!("📤 Synchronisation table licences: SQLite → PostgreSQL");
        
        let licences = sqlx::query(
            r#"
            SELECT 
                licence_id, licence_key, id_etablissement,
                type_licence, statut, date_expiration,
                activations_max, activations_utilisees, duree,
                created_at, updated_at, synced, sync_date
            FROM licences
            WHERE synced = 0
            "#
        )
        .fetch_all(&self.local)
        .await?;

        if licences.is_empty() {
            info!("📤 Aucune licence (table licences) à synchroniser");
            return Ok(0);
        }

        info!("📤 {} licences (table licences) à synchroniser", licences.len());

        let mut tx = self.remote.begin().await?;
        let mut count = 0;

        for row in licences {
            let licence_id: String = row.get("licence_id");
            let licence_key: String = row.get("licence_key");
            let id_etablissement: String = row.get("id_etablissement");
            let type_licence: String = row.get("type_licence");
            let statut: String = row.get("statut");
            let date_expiration: String = row.get("date_expiration");
            let activations_max: i32 = row.get("activations_max");
            let activations_utilisees: i32 = row.get("activations_utilisees");
            let duree: String = row.get("duree");
            let created_at: String = row.get("created_at");
            let updated_at: String = row.get("updated_at");
            let synced: i32 = row.get("synced");
            let sync_date: Option<String> = row.get("sync_date");

            let licence_uuid = match Uuid::parse_str(&licence_id) {
                Ok(uuid) => uuid,
                Err(_) => {
                    let new_id = Uuid::new_v4();
                    warn!("🆔 licence_id invalide '{}', remplacement par {}", licence_id, new_id);
                    new_id
                }
            };

            let etablissement_uuid = match Uuid::parse_str(&id_etablissement) {
                Ok(uuid) => uuid,
                Err(_) => {
                    warn!("⚠️ id_etablissement invalide '{}', utilisation NULL", id_etablissement);
                    Uuid::nil()
                }
            };

            let expires_at = chrono::DateTime::parse_from_rfc3339(&date_expiration)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .unwrap_or_else(|_| chrono::Utc::now());
            
            let created_at_dt = chrono::DateTime::parse_from_rfc3339(&created_at)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .unwrap_or_else(|_| chrono::Utc::now());
            
            let updated_at_dt = chrono::DateTime::parse_from_rfc3339(&updated_at)
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .unwrap_or_else(|_| chrono::Utc::now());

            let sync_date_dt = sync_date
                .as_ref()
                .and_then(|d| chrono::DateTime::parse_from_rfc3339(d).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc));

            let now = chrono::Utc::now();

            let exists: bool = sqlx::query_scalar(
                "SELECT EXISTS(SELECT 1 FROM licences WHERE licence_id = $1)"
            )
            .bind(licence_uuid)
            .fetch_optional(&mut *tx)
            .await?
            .unwrap_or(false);

            if exists {
                sqlx::query(
                    r#"
                    UPDATE licences SET
                        licence_key = $1,
                        id_etablissement = $2,
                        type_licence = $3,
                        statut = $4,
                        date_expiration = $5,
                        activations_max = $6,
                        activations_utilisees = $7,
                        duree = $8,
                        updated_at = $9,
                        synced = $10,
                        sync_date = $11
                    WHERE licence_id = $12
                    "#
                )
                .bind(&licence_key)
                .bind(etablissement_uuid)
                .bind(&type_licence)
                .bind(&statut)
                .bind(expires_at)
                .bind(activations_max)
                .bind(activations_utilisees)
                .bind(&duree)
                .bind(updated_at_dt)
                .bind(synced)
                .bind(sync_date_dt)
                .bind(licence_uuid)
                .execute(&mut *tx)
                .await?;
            } else {
                sqlx::query(
                    r#"
                    INSERT INTO licences (
                        licence_id, licence_key, id_etablissement,
                        type_licence, statut, date_expiration,
                        activations_max, activations_utilisees, duree,
                        created_at, updated_at, synced, sync_date
                    ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13)
                    "#
                )
                .bind(licence_uuid)
                .bind(&licence_key)
                .bind(etablissement_uuid)
                .bind(&type_licence)
                .bind(&statut)
                .bind(expires_at)
                .bind(activations_max)
                .bind(activations_utilisees)
                .bind(&duree)
                .bind(created_at_dt)
                .bind(updated_at_dt)
                .bind(synced)
                .bind(sync_date_dt)
                .execute(&mut *tx)
                .await?;
            }

            sqlx::query(
                r#"
                UPDATE licences
                SET synced = 1, sync_date = ?
                WHERE licence_id = ?
                "#
            )
            .bind(now.to_rfc3339())
            .bind(&licence_id)
            .execute(&self.local)
            .await?;

            count += 1;
            info!("✅ Licence (table licences) synchronisée: {}", licence_key);
        }

        tx.commit().await?;
        info!("✅ {} licences (table licences) synchronisées", count);
        Ok(count)
    }

    // ================================================================
    // SYNC ABONNEMENTS - Local → Remote 
    // ================================================================

    pub async fn sync_abonnements_local_to_remote(&self) -> Result<usize> {
        info!("📤 Synchronisation abonnements: SQLite → PostgreSQL");
        
        let abonnements = sqlx::query(
            r#"
            SELECT 
                abonnement_id, id_etablissement, licence_id, offre_id,
                plan, duree, montant_original, montant_remise, montant_final,
                devise, date_debut, date_debut_periode, date_fin_periode,
                date_prochain_paiement, date_fin, date_annulation,
                statut, statut_renouvellement, renouvellement_auto,
                metadata, created_at, updated_at
            FROM abonnements
            WHERE synced = 0
            ORDER BY created_at ASC
            "#
        )
        .fetch_all(&self.local)
        .await?;

        if abonnements.is_empty() {
            info!("📤 Aucun abonnement à synchroniser");
            return Ok(0);
        }

        info!("📤 {} abonnements à synchroniser", abonnements.len());

        let mut count = 0;
        let mut errors = Vec::new();

        let mut tx = self.remote.begin().await?;

        for record in abonnements {
            let abonnement_id = match Uuid::parse_str(&record.get::<String, _>("abonnement_id")) {
                Ok(uuid) => uuid,
                Err(_) => Uuid::new_v4(),
            };
            
            let id_etablissement = match Uuid::parse_str(&record.get::<String, _>("id_etablissement")) {
                Ok(uuid) => uuid,
                Err(_) => {
                    error!("❌ id_etablissement invalide, génération d'un nouveau");
                    Uuid::new_v4()
                }
            };
            
            let licence_id = match Uuid::parse_str(&record.get::<String, _>("licence_id")) {
                Ok(uuid) => uuid,
                Err(_) => {
                    error!("❌ licence_id invalide, génération d'un nouveau");
                    Uuid::new_v4()
                }
            };
            
            let offre_id: Option<Uuid> = record.get::<Option<String>, _>("offre_id")
                .and_then(|s| Uuid::parse_str(&s).ok());

            let plan: String = record.get("plan");
            let duree: String = record.get("duree");
            let montant_original: i32 = record.get("montant_original");
            let montant_remise: i32 = record.get("montant_remise");
            let montant_final: i32 = record.get("montant_final");
            let devise: String = record.get("devise");
            let statut: String = record.get("statut");
            let statut_renouvellement: String = record.get("statut_renouvellement");
            
            let renouvellement_auto_i32: i32 = record.get("renouvellement_auto");
            let renouvellement_auto_bool = renouvellement_auto_i32 == 1;

            let metadata: Option<String> = record.get("metadata");

            let date_debut = chrono::DateTime::parse_from_rfc3339(&record.get::<String, _>("date_debut"))
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .unwrap_or_else(|_| chrono::Utc::now());
            
            let date_debut_periode = record.get::<Option<String>, _>("date_debut_periode")
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc));
            
            let date_fin_periode = record.get::<Option<String>, _>("date_fin_periode")
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc));
            
            let date_prochain_paiement = record.get::<Option<String>, _>("date_prochain_paiement")
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc));
            
            let date_fin = record.get::<Option<String>, _>("date_fin")
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc));
            
            let date_annulation = record.get::<Option<String>, _>("date_annulation")
                .and_then(|s| chrono::DateTime::parse_from_rfc3339(&s).ok())
                .map(|dt| dt.with_timezone(&chrono::Utc));

            let created_at = chrono::DateTime::parse_from_rfc3339(&record.get::<String, _>("created_at"))
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .unwrap_or_else(|_| chrono::Utc::now());
            
            let updated_at = chrono::DateTime::parse_from_rfc3339(&record.get::<String, _>("updated_at"))
                .map(|dt| dt.with_timezone(&chrono::Utc))
                .unwrap_or_else(|_| chrono::Utc::now());

            let now = chrono::Utc::now();

            let result = sqlx::query(
                r#"
                INSERT INTO abonnements (
                    abonnement_id, id_etablissement, licence_id, offre_id,
                    plan, duree, montant_original, montant_remise, montant_final,
                    devise, date_debut, date_debut_periode, date_fin_periode,
                    date_prochain_paiement, date_fin, date_annulation,
                    statut, statut_renouvellement, renouvellement_auto,
                    metadata, created_at, updated_at, synced, sync_date
                ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20::jsonb, $21, $22, 1, $23)
                ON CONFLICT (abonnement_id) DO UPDATE SET
                    id_etablissement = EXCLUDED.id_etablissement,
                    licence_id = EXCLUDED.licence_id,
                    offre_id = EXCLUDED.offre_id,
                    plan = EXCLUDED.plan,
                    duree = EXCLUDED.duree,
                    montant_original = EXCLUDED.montant_original,
                    montant_remise = EXCLUDED.montant_remise,
                    montant_final = EXCLUDED.montant_final,
                    devise = EXCLUDED.devise,
                    date_debut = EXCLUDED.date_debut,
                    date_debut_periode = EXCLUDED.date_debut_periode,
                    date_fin_periode = EXCLUDED.date_fin_periode,
                    date_prochain_paiement = EXCLUDED.date_prochain_paiement,
                    date_fin = EXCLUDED.date_fin,
                    date_annulation = EXCLUDED.date_annulation,
                    statut = EXCLUDED.statut,
                    statut_renouvellement = EXCLUDED.statut_renouvellement,
                    renouvellement_auto = EXCLUDED.renouvellement_auto,
                    metadata = EXCLUDED.metadata,
                    updated_at = EXCLUDED.updated_at,
                    synced = EXCLUDED.synced,
                    sync_date = EXCLUDED.sync_date
                "#
            )
            .bind(abonnement_id)
            .bind(id_etablissement)
            .bind(licence_id)
            .bind(offre_id)
            .bind(&plan)
            .bind(&duree)
            .bind(montant_original)
            .bind(montant_remise)
            .bind(montant_final)
            .bind(&devise)
            .bind(date_debut)
            .bind(date_debut_periode)
            .bind(date_fin_periode)
            .bind(date_prochain_paiement)
            .bind(date_fin)
            .bind(date_annulation)
            .bind(&statut)
            .bind(&statut_renouvellement)
            .bind(renouvellement_auto_bool)
            .bind(&metadata)
            .bind(created_at)
            .bind(updated_at)
            .bind(now)
            .execute(&mut *tx)
            .await;

            match result {
                Ok(_) => {
                    sqlx::query(
                        r#"
                        UPDATE abonnements
                        SET synced = 1, sync_date = ?
                        WHERE abonnement_id = ?
                        "#
                    )
                    .bind(now.to_rfc3339())
                    .bind(&abonnement_id.to_string())
                    .execute(&self.local)
                    .await?;

                    count += 1;
                    info!("✅ Abonnement synchronisé: {} ({})", abonnement_id, plan);
                }
                Err(e) => {
                    error!("❌ Erreur sync abonnement {}: {}", abonnement_id, e);
                    errors.push(format!("{}: {}", abonnement_id, e));
                }
            }
        }

        if errors.is_empty() {
            tx.commit().await?;
        } else {
            tx.rollback().await?;
            warn!("⚠️ {} erreurs lors de la sync des abonnements", errors.len());
        }

        info!("✅ {} abonnements synchronisés", count);
        Ok(count)
    }

    // ================================================================
    // SYNC ABONNEMENTS - Remote → Local
    // ✅ CORRIGÉ : renouvellement_auto est un BOOLEAN en PostgreSQL
    // ✅ CORRIGÉ : metadata est un JSONB en PostgreSQL
    // ================================================================

    pub async fn sync_abonnements_remote_to_local(&self) -> Result<usize> {
        info!("📥 Synchronisation abonnements: PostgreSQL → SQLite");
        
        let remote_abonnements = sqlx::query(
            r#"
            SELECT 
                abonnement_id::TEXT, id_etablissement::TEXT, licence_id::TEXT, offre_id::TEXT,
                plan, duree, montant_original, montant_remise, montant_final,
                devise, date_debut, date_debut_periode, date_fin_periode,
                date_prochain_paiement, date_fin, date_annulation,
                statut, statut_renouvellement, renouvellement_auto,
                metadata, created_at, updated_at
            FROM abonnements
            WHERE sync_date > COALESCE(
                (SELECT MAX(sync_date) FROM abonnements WHERE synced = 0),
                '1970-01-01'
            )
            "#
        )
        .fetch_all(&self.remote)
        .await?;

        if remote_abonnements.is_empty() {
            info!("📥 Aucun abonnement à synchroniser");
            return Ok(0);
        }

        info!("📥 {} abonnements à synchroniser", remote_abonnements.len());

        let mut count = 0;
        for record in remote_abonnements {
            let abonnement_id: String = record.get("abonnement_id");
            let id_etablissement: String = record.get("id_etablissement");
            let licence_id: String = record.get("licence_id");
            let offre_id: Option<String> = record.get("offre_id");
            let plan: String = record.get("plan");
            let duree: String = record.get("duree");
            let montant_original: i32 = record.get("montant_original");
            let montant_remise: i32 = record.get("montant_remise");
            let montant_final: i32 = record.get("montant_final");
            let devise: String = record.get("devise");
            let statut: String = record.get("statut");
            let statut_renouvellement: String = record.get("statut_renouvellement");
            
            // ✅ CORRIGÉ : renouvellement_auto est un BOOLEAN en PostgreSQL
            let renouvellement_auto: bool = record.get("renouvellement_auto");
            
            // ✅ CORRIGÉ : metadata est un JSONB en PostgreSQL
            let metadata_json: serde_json::Value = record.get("metadata");
            let metadata = if metadata_json.is_null() {
                None
            } else {
                Some(metadata_json.to_string())
            };

            // Convertir les dates en String pour SQLite
            let date_debut: DateTime<Utc> = record.get("date_debut");
            let date_debut_str = date_debut.to_rfc3339();
            
            let date_debut_periode: Option<DateTime<Utc>> = record.get("date_debut_periode");
            let date_debut_periode_str = date_debut_periode.map(|d| d.to_rfc3339());
            
            let date_fin_periode: Option<DateTime<Utc>> = record.get("date_fin_periode");
            let date_fin_periode_str = date_fin_periode.map(|d| d.to_rfc3339());
            
            let date_prochain_paiement: Option<DateTime<Utc>> = record.get("date_prochain_paiement");
            let date_prochain_paiement_str = date_prochain_paiement.map(|d| d.to_rfc3339());
            
            let date_fin: Option<DateTime<Utc>> = record.get("date_fin");
            let date_fin_str = date_fin.map(|d| d.to_rfc3339());
            
            let date_annulation: Option<DateTime<Utc>> = record.get("date_annulation");
            let date_annulation_str = date_annulation.map(|d| d.to_rfc3339());

            let created_at: DateTime<Utc> = record.get("created_at");
            let created_at_str = created_at.to_rfc3339();
            
            let updated_at: DateTime<Utc> = record.get("updated_at");
            let updated_at_str = updated_at.to_rfc3339();

            let now = chrono::Utc::now().to_rfc3339();

            let exists = sqlx::query_scalar::<_, i64>(
                "SELECT 1 FROM abonnements WHERE abonnement_id = ?"
            )
            .bind(&abonnement_id)
            .fetch_optional(&self.local)
            .await?
            .is_some();

            if exists {
                sqlx::query(
                    r#"
                    UPDATE abonnements SET
                        id_etablissement = ?,
                        licence_id = ?,
                        offre_id = ?,
                        plan = ?,
                        duree = ?,
                        montant_original = ?,
                        montant_remise = ?,
                        montant_final = ?,
                        devise = ?,
                        date_debut = ?,
                        date_debut_periode = ?,
                        date_fin_periode = ?,
                        date_prochain_paiement = ?,
                        date_fin = ?,
                        date_annulation = ?,
                        statut = ?,
                        statut_renouvellement = ?,
                        renouvellement_auto = ?,
                        metadata = ?,
                        updated_at = ?,
                        synced = 1,
                        sync_date = ?
                    WHERE abonnement_id = ?
                    "#
                )
                .bind(&id_etablissement)
                .bind(&licence_id)
                .bind(&offre_id)
                .bind(&plan)
                .bind(&duree)
                .bind(montant_original)
                .bind(montant_remise)
                .bind(montant_final)
                .bind(&devise)
                .bind(&date_debut_str)
                .bind(&date_debut_periode_str)
                .bind(&date_fin_periode_str)
                .bind(&date_prochain_paiement_str)
                .bind(&date_fin_str)
                .bind(&date_annulation_str)
                .bind(&statut)
                .bind(&statut_renouvellement)
                .bind(renouvellement_auto as i32)  // ✅ Conversion bool → i32 pour SQLite
                .bind(&metadata)
                .bind(&updated_at_str)
                .bind(&now)
                .bind(&abonnement_id)
                .execute(&self.local)
                .await?;
            } else {
                sqlx::query(
                    r#"
                    INSERT INTO abonnements (
                        abonnement_id, id_etablissement, licence_id, offre_id,
                        plan, duree, montant_original, montant_remise, montant_final,
                        devise, date_debut, date_debut_periode, date_fin_periode,
                        date_prochain_paiement, date_fin, date_annulation,
                        statut, statut_renouvellement, renouvellement_auto,
                        metadata, created_at, updated_at, synced, sync_date
                    ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
                    "#
                )
                .bind(&abonnement_id)
                .bind(&id_etablissement)
                .bind(&licence_id)
                .bind(&offre_id)
                .bind(&plan)
                .bind(&duree)
                .bind(montant_original)
                .bind(montant_remise)
                .bind(montant_final)
                .bind(&devise)
                .bind(&date_debut_str)
                .bind(&date_debut_periode_str)
                .bind(&date_fin_periode_str)
                .bind(&date_prochain_paiement_str)
                .bind(&date_fin_str)
                .bind(&date_annulation_str)
                .bind(&statut)
                .bind(&statut_renouvellement)
                .bind(renouvellement_auto as i32)  // ✅ Conversion bool → i32 pour SQLite
                .bind(&metadata)
                .bind(&created_at_str)
                .bind(&updated_at_str)
                .bind(1)
                .bind(&now)
                .execute(&self.local)
                .await?;
            }

            count += 1;
            info!("✅ Abonnement importé: {} ({})", abonnement_id, plan);
        }

        info!("✅ {} abonnements synchronisés", count);
        Ok(count)
    }

    // ================================================================
    // ================================================================
    // UTILITAIRES
    // ================================================================

    pub async fn get_pending_changes(&self) -> Result<usize> {
        let licences: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM activation_keys WHERE synced = 0"
        )
        .fetch_one(&self.local)
        .await?;
        
        let abonnements: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM abonnements WHERE synced = 0"
        )
        .fetch_one(&self.local)
        .await?;
        
        let etablissements: i64 = sqlx::query_scalar(
            "SELECT COUNT(*) FROM Etablissement WHERE synced = 0"
        )
        .fetch_one(&self.local)
        .await?;
        
        let total = (licences + abonnements + etablissements) as usize;
        info!("📊 Modifications en attente: {} (activation_keys: {}, abonnements: {}, établissements: {})", 
            total, licences, abonnements, etablissements);
        
        Ok(total)
    }
}

impl Clone for SyncEngine {
    fn clone(&self) -> Self {
        Self {
            local: self.local.clone(),
            remote: self.remote.clone(),
            key_manager: self.key_manager.clone(),
        }
    }   
}