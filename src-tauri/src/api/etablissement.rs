// src/api/etablissement.rs - AVEC CHIFFREMENT (CORRIGÉ - champs CHECK en clair + UUID conversion + synced en i32)

use actix_web::{web, HttpResponse, Responder};
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::{PgPool, Row};
use log::{info, error};
use chrono::Utc;
use uuid::Uuid;  // ✅ AJOUTÉ
use crate::crypto::CryptoKeyManager;
use crate::models::etablissement::{Etablissement, EtablissementEncrypted};

// ================================================================
// REQUÊTE CHIFFRÉE POUR LA SYNC
// ================================================================

#[derive(Debug, Deserialize, Serialize, Clone)]
pub struct SyncEtablissementEncryptedRequest {
    pub id_etablissement: String,
    pub nom: Vec<u8>,
    pub sigle: Option<Vec<u8>>,
    pub numero_agrement: Vec<u8>,
    pub numero_fiscal: Vec<u8>,
    pub registre_commerciale: Option<Vec<u8>>,
    // ❌ EN CLAIR (CHECK constraints)
    pub type_etablissement: String,
    pub statut_juridique: String,
    pub pays: Vec<u8>,
    pub region: Vec<u8>,
    pub ville: Vec<u8>,
    pub commune: Option<Vec<u8>>,
    pub quartier: Option<Vec<u8>>,
    pub adresse: Vec<u8>,
    pub code_postal: Option<Vec<u8>>,
    pub telephone_principal: Vec<u8>,
    pub telephone_secondaire: Option<Vec<u8>>,
    pub email: Option<Vec<u8>>,
    pub site_web: Option<Vec<u8>>,
    pub annee_scolaire_debut: Vec<u8>,
    pub annee_scolaire_fin: Vec<u8>,
    // ❌ EN CLAIR (CHECK constraints)
    pub statut: String,
    pub date_creation: Vec<u8>,
    pub date_modification: Option<Vec<u8>>,
}

// ================================================================
// ENDPOINT - SYNC ÉTABLISSEMENT (CHIFFRÉ)
// ================================================================

/// ✅ Endpoint pour recevoir la synchronisation des établissements depuis Surya (CHIFFRÉ)
pub async fn sync_etablissement(
    req: web::Json<SyncEtablissementEncryptedRequest>,
    pg_pool: web::Data<PgPool>,
    key_manager: web::Data<CryptoKeyManager>,
) -> impl Responder {
    info!("📥 Synchronisation établissement depuis Surya: {}", req.id_etablissement);
    
    // ✅ 1. Déchiffrer les données
    let key = key_manager.get_current_key();
    let encrypted_data = EtablissementEncrypted {
        id_etablissement: req.id_etablissement.clone(),
        nom: req.nom.clone(),
        sigle: req.sigle.clone(),
        numero_agrement: req.numero_agrement.clone(),
        numero_fiscal: req.numero_fiscal.clone(),
        registre_commerciale: req.registre_commerciale.clone(),
        // ✅ EN CLAIR
        type_etablissement: req.type_etablissement.clone(),
        statut_juridique: req.statut_juridique.clone(),
        pays: req.pays.clone(),
        region: req.region.clone(),
        ville: req.ville.clone(),
        commune: req.commune.clone(),
        quartier: req.quartier.clone(),
        adresse: req.adresse.clone(),
        code_postal: req.code_postal.clone(),
        telephone_principal: req.telephone_principal.clone(),
        telephone_secondaire: req.telephone_secondaire.clone(),
        email: req.email.clone(),
        site_web: req.site_web.clone(),
        annee_scolaire_debut: req.annee_scolaire_debut.clone(),
        annee_scolaire_fin: req.annee_scolaire_fin.clone(),
        // ✅ EN CLAIR
        statut: req.statut.clone(),
        date_creation: req.date_creation.clone(),
        date_modification: req.date_modification.clone(),
        synced: 0,
        sync_date: None,
    };

    let decrypted = match encrypted_data.decrypt(&key.key) {
        Ok(d) => d,
        Err(e) => {
            error!("❌ Erreur déchiffrement: {}", e);
            return HttpResponse::BadRequest().json(json!({
                "success": false,
                "error": format!("Erreur déchiffrement: {}", e)
            }));
        }
    };
    
    let now = Utc::now().to_rfc3339();
    
    // ✅ 2. Stocker en base (données déchiffrées)
    let result = sqlx::query(
        r#"
        INSERT INTO Etablissement (
            id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
            registre_commerciale, type_etablissement, statut_juridique,
            pays, region, ville, commune, quartier, adresse, code_postal,
            telephone_principal, telephone_secondaire, email, site_web,
            annee_scolaire_debut, annee_scolaire_fin, statut,
            date_creation, date_modification, synced, sync_date
        ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27)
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
    .bind(&decrypted.id_etablissement)
    .bind(&decrypted.nom)
    .bind(&decrypted.sigle)
    .bind(&decrypted.numero_agrement)
    .bind(&decrypted.numero_fiscal)
    .bind(&decrypted.registre_commerciale)
    .bind(&decrypted.type_etablissement)
    .bind(&decrypted.statut_juridique)
    .bind(&decrypted.pays)
    .bind(&decrypted.region)
    .bind(&decrypted.ville)
    .bind(&decrypted.commune)
    .bind(&decrypted.quartier)
    .bind(&decrypted.adresse)
    .bind(&decrypted.code_postal)
    .bind(&decrypted.telephone_principal)
    .bind(&decrypted.telephone_secondaire)
    .bind(&decrypted.email)
    .bind(&decrypted.site_web)
    .bind(&decrypted.annee_scolaire_debut)
    .bind(&decrypted.annee_scolaire_fin)
    .bind(&decrypted.statut)
    .bind(&decrypted.date_creation)
    .bind(&decrypted.date_modification)
    .bind(1)  // synced = 1
    .bind(&now)  // sync_date
    .execute(&**pg_pool)
    .await;

    match result {
        Ok(_) => {
            info!("✅ Établissement synchronisé: {}", req.id_etablissement);
            HttpResponse::Ok().json(json!({
                "success": true,
                "message": "Établissement synchronisé avec succès",
                "id": req.id_etablissement
            }))
        }
        Err(e) => {
            error!("❌ Erreur synchronisation établissement: {}", e);
            HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }))
        }
    }
}

// ================================================================
// ENDPOINT - SYNC BATCH (CHIFFRÉ)
// ================================================================

/// ✅ Endpoint pour synchroniser plusieurs établissements en une fois (CHIFFRÉ)
pub async fn sync_etablissements_batch(
    req: web::Json<Vec<SyncEtablissementEncryptedRequest>>,
    pg_pool: web::Data<PgPool>,
    key_manager: web::Data<CryptoKeyManager>,
) -> impl Responder {
    info!("📥 Synchronisation batch de {} établissements", req.len());
    
    let key = key_manager.get_current_key();
    let mut success_count = 0;
    let mut errors = Vec::new();
    let mut decrypted_etabs = Vec::new();
    
    // ✅ 1. Déchiffrer tous les établissements
    for (idx, encrypted_req) in req.iter().enumerate() {
        let encrypted_data = EtablissementEncrypted {
            id_etablissement: encrypted_req.id_etablissement.clone(),
            nom: encrypted_req.nom.clone(),
            sigle: encrypted_req.sigle.clone(),
            numero_agrement: encrypted_req.numero_agrement.clone(),
            numero_fiscal: encrypted_req.numero_fiscal.clone(),
            registre_commerciale: encrypted_req.registre_commerciale.clone(),
            // ✅ EN CLAIR
            type_etablissement: encrypted_req.type_etablissement.clone(),
            statut_juridique: encrypted_req.statut_juridique.clone(),
            pays: encrypted_req.pays.clone(),
            region: encrypted_req.region.clone(),
            ville: encrypted_req.ville.clone(),
            commune: encrypted_req.commune.clone(),
            quartier: encrypted_req.quartier.clone(),
            adresse: encrypted_req.adresse.clone(),
            code_postal: encrypted_req.code_postal.clone(),
            telephone_principal: encrypted_req.telephone_principal.clone(),
            telephone_secondaire: encrypted_req.telephone_secondaire.clone(),
            email: encrypted_req.email.clone(),
            site_web: encrypted_req.site_web.clone(),
            annee_scolaire_debut: encrypted_req.annee_scolaire_debut.clone(),
            annee_scolaire_fin: encrypted_req.annee_scolaire_fin.clone(),
            // ✅ EN CLAIR
            statut: encrypted_req.statut.clone(),
            date_creation: encrypted_req.date_creation.clone(),
            date_modification: encrypted_req.date_modification.clone(),
            synced: 0,
            sync_date: None,
        };

        match encrypted_data.decrypt(&key.key) {
            Ok(decrypted) => {
                decrypted_etabs.push(decrypted);
            }
            Err(e) => {
                let err_msg = format!("Erreur déchiffrement établissement {}: {}", idx, e);
                error!("❌ {}", err_msg);
                errors.push(err_msg);
            }
        }
    }
    
    // ✅ 2. Stocker en base
    let now = Utc::now().to_rfc3339();
    
    for etab in decrypted_etabs {
        let result = sqlx::query(
            r#"
            INSERT INTO Etablissement (
                id_etablissement, nom, sigle, numero_agrement, numero_fiscal,
                registre_commerciale, type_etablissement, statut_juridique,
                pays, region, ville, commune, quartier, adresse, code_postal,
                telephone_principal, telephone_secondaire, email, site_web,
                annee_scolaire_debut, annee_scolaire_fin, statut,
                date_creation, date_modification, synced, sync_date
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17, $18, $19, $20, $21, $22, $23, $24, $25, $26, $27)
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
        .bind(1)
        .bind(&now)
        .execute(&**pg_pool)
        .await;

        match result {
            Ok(_) => success_count += 1,
            Err(e) => {
                errors.push(format!("{}: {}", etab.id_etablissement, e));
            }
        }
    }

    HttpResponse::Ok().json(json!({
        "success": true,
        "synchronized": success_count,
        "total": req.len(),
        "errors": errors
    }))
}

// ================================================================
// ENDPOINT - RÉCUPÉRER UN ÉTABLISSEMENT (DÉCHIFFRÉ)
// ================================================================

/// ✅ Récupère un établissement par son ID (pour Surya) - AVEC DÉCHIFFREMENT
pub async fn get_etablissement(
    path: web::Path<String>,
    pg_pool: web::Data<PgPool>,
    key_manager: web::Data<CryptoKeyManager>,
) -> impl Responder {
    let id_etablissement_str = path.into_inner();
    
    info!("🔍 Récupération établissement: {}", id_etablissement_str);
    
    // ✅ Convertir l'ID en UUID
    let id_uuid = match Uuid::parse_str(&id_etablissement_str) {
        Ok(uuid) => uuid,
        Err(e) => {
            error!("❌ ID invalide: {} - {}", id_etablissement_str, e);
            return HttpResponse::BadRequest().json(json!({
                "success": false,
                "error": format!("ID d'établissement invalide: {}", id_etablissement_str)
            }));
        }
    };
    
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
    .bind(id_uuid)  // ✅ UUID, pas String
    .fetch_optional(&**pg_pool)
    .await;

    match row {
        Ok(Some(row)) => {
            info!("✅ Établissement trouvé: {}", id_etablissement_str);
            
            // ✅ Lire id_etablissement comme Uuid et convertir en String
            let id_etablissement_uuid: Uuid = row.get("id_etablissement");
            let id_etablissement = id_etablissement_uuid.to_string();
            
            // ✅ 1. Récupérer les données de la base
            let encrypted = EtablissementEncrypted {
                id_etablissement,
                nom: row.get("nom"),
                sigle: row.get("sigle"),
                numero_agrement: row.get("numero_agrement"),
                numero_fiscal: row.get("numero_fiscal"),
                registre_commerciale: row.get("registre_commerciale"),
                // ✅ EN CLAIR
                type_etablissement: row.get("type_etablissement"),
                statut_juridique: row.get("statut_juridique"),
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
                // ✅ EN CLAIR
                statut: row.get("statut"),
                date_creation: row.get("date_creation"),
                date_modification: row.get("date_modification"),
                // ✅ CORRIGÉ : synced est un INTEGER (i32) en PostgreSQL
                synced: row.get::<i32, _>("synced") as i64,  // Conversion i32 → i64
                sync_date: row.get("sync_date"),
            };
            
            // ✅ 2. Déchiffrer avant de renvoyer
            let key = key_manager.get_current_key();
            let etab = match encrypted.decrypt(&key.key) {
                Ok(e) => e,
                Err(e) => {
                    error!("❌ Erreur déchiffrement: {}", e);
                    return HttpResponse::InternalServerError().json(json!({
                        "success": false,
                        "error": format!("Erreur déchiffrement: {}", e)
                    }));
                }
            };
            
            let etablissement_json = json!({
                "id_etablissement": etab.id_etablissement,
                "nom": etab.nom,
                "sigle": etab.sigle,
                "numero_agrement": etab.numero_agrement,
                "numero_fiscal": etab.numero_fiscal,
                "registre_commerciale": etab.registre_commerciale,
                "type_etablissement": etab.type_etablissement,
                "statut_juridique": etab.statut_juridique,
                "pays": etab.pays,
                "region": etab.region,
                "ville": etab.ville,
                "commune": etab.commune,
                "quartier": etab.quartier,
                "adresse": etab.adresse,
                "code_postal": etab.code_postal,
                "telephone_principal": etab.telephone_principal,
                "telephone_secondaire": etab.telephone_secondaire,
                "email": etab.email,
                "site_web": etab.site_web,
                "annee_scolaire_debut": etab.annee_scolaire_debut,
                "annee_scolaire_fin": etab.annee_scolaire_fin,
                "statut": etab.statut,
                "date_creation": etab.date_creation,
                "date_modification": etab.date_modification,
                "synced": etab.synced,
                "sync_date": etab.sync_date,
            });
            
            HttpResponse::Ok().json(json!({
                "success": true,
                "data": etablissement_json
            }))
        }
        Ok(None) => {
            info!("❌ Établissement non trouvé: {}", id_etablissement_str);
            HttpResponse::NotFound().json(json!({
                "success": false,
                "error": "Établissement non trouvé"
            }))
        }
        Err(e) => {
            error!("❌ Erreur récupération établissement: {}", e);
            HttpResponse::InternalServerError().json(json!({
                "success": false,
                "error": format!("Erreur: {}", e)
            }))
        }
    }
}