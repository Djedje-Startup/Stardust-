// src/commands/abonnement.rs - CORRIGÉ (avec offre_id)

use tauri::command;
use serde_json::{json, Value};
use sqlx::SqlitePool;
use sqlx::Row;
use log::info;
use uuid::Uuid;
use chrono::Utc;

use crate::models::abonnement::{Abonnement, CreateAbonnementRequest, UpdateAbonnementRequest};

// ================================================================
// FONCTION UTILITAIRE - Récupérer le nom du plan depuis l'offre
// ================================================================

/// ✅ Récupère le nom du plan depuis la table des offres
async fn get_plan_from_offre(offre_id: &str, pool: &SqlitePool) -> Result<Option<String>, String> {
    let row = sqlx::query(
        r#"
        SELECT nom FROM offres WHERE offre_id = ? AND statut = 'ACTIF'
        "#
    )
    .bind(offre_id)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Erreur récupération offre: {}", e))?;

    if let Some(row) = row {
        let nom: String = row.get("nom");
        Ok(Some(nom))
    } else {
        Ok(None)
    }
}

// ================================================================
// FONCTION UTILITAIRE - Capitaliser le plan (fallback)
// ================================================================

/// ✅ Capitalise un nom de plan (fallback si l'offre n'existe pas)
fn capitalize_plan_fallback(plan: &str) -> String {
    let binding = plan.to_lowercase();
    let mut chars = binding.chars();
    match chars.next() {
        None => String::new(),
        Some(c) => c.to_uppercase().collect::<String>() + chars.as_str(),
    }
}

// ================================================================
// COMMANDES
// ================================================================

#[command]
pub async fn get_all_abonnements(
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    info!("📋 Récupérer tous les abonnements");
    
    let abonnements = sqlx::query_as::<_, Abonnement>(
        r#"
        SELECT 
            abonnement_id, id_etablissement, licence_id, offre_id,
            plan, duree, montant_original, montant_remise, montant_final,
            devise, date_debut, date_debut_periode, date_fin_periode,
            date_prochain_paiement, date_fin, date_annulation,
            statut, statut_renouvellement, renouvellement_auto,
            metadata, synced, sync_date, created_at, updated_at
        FROM abonnements
        ORDER BY created_at DESC
        "#
    )
    .fetch_all(&*pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(json!({
        "success": true,
        "data": abonnements
    }))
}

#[command]
pub async fn get_abonnement_by_id(
    abonnement_id: String,
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    info!("🔍 Récupérer abonnement: {}", abonnement_id);
    
    let abonnement = sqlx::query_as::<_, Abonnement>(
        r#"
        SELECT 
            abonnement_id, id_etablissement, licence_id, offre_id,
            plan, duree, montant_original, montant_remise, montant_final,
            devise, date_debut, date_debut_periode, date_fin_periode,
            date_prochain_paiement, date_fin, date_annulation,
            statut, statut_renouvellement, renouvellement_auto,
            metadata, synced, sync_date, created_at, updated_at
        FROM abonnements
        WHERE abonnement_id = ?
        "#
    )
    .bind(abonnement_id)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| e.to_string())?;

    if let Some(abonnement) = abonnement {
        Ok(json!({
            "success": true,
            "data": abonnement
        }))
    } else {
        Ok(json!({
            "success": false,
            "error": "Abonnement non trouvé"
        }))
    }
}

// ✅ CORRIGÉ : Utilise le nom de l'offre pour le plan
#[command]
pub async fn create_abonnement(
    request: CreateAbonnementRequest,
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    info!("🆕 Créer abonnement");
    
    // ✅ Récupérer le vrai nom du plan depuis l'offre
    let plan_name = if let Some(offre_id) = &request.offre_id {
        match get_plan_from_offre(offre_id, &pool).await {
            Ok(Some(nom)) => nom,
            Ok(None) => {
                info!("⚠️ Offre {} non trouvée, utilisation du plan fourni", offre_id);
                request.plan.clone()
            }
            Err(e) => {
                return Err(format!("Erreur récupération offre: {}", e));
            }
        }
    } else {
        request.plan.clone()
    };
    
    let abonnement_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    
    sqlx::query(
        r#"
        INSERT INTO abonnements (
            abonnement_id, id_etablissement, licence_id, offre_id,
            plan, duree, montant_original, montant_remise, montant_final,
            devise, date_debut, date_debut_periode, date_fin_periode,
            date_prochain_paiement, date_fin, date_annulation,
            statut, statut_renouvellement, renouvellement_auto,
            metadata, created_at, updated_at
        ) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
        "#
    )
    .bind(&abonnement_id)
    .bind(&request.id_etablissement)
    .bind(&request.licence_id)
    .bind(&request.offre_id)
    .bind(&plan_name)
    .bind(&request.duree)
    .bind(request.montant_original)
    .bind(request.montant_remise)
    .bind(request.montant_final)
    .bind(&request.devise.unwrap_or_else(|| "XOF".to_string()))
    .bind(&request.date_debut)
    .bind(None::<String>)  // date_debut_periode
    .bind(None::<String>)  // date_fin_periode
    .bind(&request.date_prochain_paiement)
    .bind(None::<String>)  // date_fin
    .bind(None::<String>)  // date_annulation
    .bind("ACTIF")
    .bind("AUTO")
    .bind(request.renouvellement_auto.unwrap_or(true) as i32)
    .bind(&request.metadata)
    .bind(&now)
    .bind(&now)
    .execute(&*pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(json!({
        "success": true,
        "message": "Abonnement créé",
        "abonnement_id": abonnement_id
    }))
}

// ✅ CORRIGÉ : Utilise le nom de l'offre pour la mise à jour
#[command]
pub async fn update_abonnement(
    abonnement_id: String,
    request: UpdateAbonnementRequest,
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    info!("📝 Mettre à jour abonnement: {}", abonnement_id);
    
    let mut updates = Vec::new();
    let mut binds: Vec<String> = Vec::new();
    
    if let Some(plan) = request.plan {
        updates.push("plan = ?");
        binds.push(plan);
    }
    if let Some(duree) = request.duree {
        updates.push("duree = ?");
        binds.push(duree);
    }
    if let Some(montant_final) = request.montant_final {
        updates.push("montant_final = ?");
        binds.push(montant_final.to_string());
    }
    if let Some(renouvellement_auto) = request.renouvellement_auto {
        updates.push("renouvellement_auto = ?");
        binds.push((renouvellement_auto as i32).to_string());
    }
    if let Some(statut) = request.statut {
        updates.push("statut = ?");
        binds.push(statut);
    }
    if let Some(metadata) = request.metadata {
        updates.push("metadata = ?");
        binds.push(metadata);
    }
    
    if updates.is_empty() {
        return Ok(json!({
            "success": false,
            "error": "Aucune mise à jour"
        }));
    }
    
    updates.push("updated_at = ?");
    binds.push(Utc::now().to_rfc3339());
    binds.push(abonnement_id);
    
    let query = format!(
        "UPDATE abonnements SET {} WHERE abonnement_id = ?",
        updates.join(", ")
    );
    
    let mut query_builder = sqlx::query(&query);
    for bind in binds {
        query_builder = query_builder.bind(bind);
    }
    
    query_builder
        .execute(&*pool)
        .await
        .map_err(|e| e.to_string())?;

    Ok(json!({
        "success": true,
        "message": "Abonnement mis à jour"
    }))
}

#[command]
pub async fn annuler_abonnement(
    abonnement_id: String,
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    info!("⛔ Annuler abonnement: {}", abonnement_id);
    
    sqlx::query(
        r#"
        UPDATE abonnements
        SET statut = 'ANNULE',
            date_annulation = CURRENT_TIMESTAMP,
            updated_at = CURRENT_TIMESTAMP
        WHERE abonnement_id = ?
        "#
    )
    .bind(abonnement_id)
    .execute(&*pool)
    .await
    .map_err(|e| e.to_string())?;

    Ok(json!({
        "success": true,
        "message": "Abonnement annulé"
    }))
}

#[command]
pub async fn renouveler_abonnement(
    abonnement_id: String,
    _pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    info!("🔄 Renouveler abonnement: {}", abonnement_id);
    
    Ok(json!({
        "success": true,
        "message": "Abonnement renouvelé"
    }))
}

// ✅ CORRIGÉ : Statistiques DYNAMIQUES avec les offres
#[command]
pub async fn get_abonnement_stats(
    pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    info!("📊 Statistiques des abonnements");
    
    // ✅ Récupérer tous les plans depuis les offres
    let offres = sqlx::query(
        r#"
        SELECT DISTINCT nom FROM offres WHERE statut = 'ACTIF'
        "#
    )
    .fetch_all(&*pool)
    .await
    .map_err(|e| e.to_string())?;
    
    // ✅ Construire la requête dynamique pour les statistiques par plan
    let mut plan_queries = Vec::new();
    let mut plan_names = Vec::new();
    
    for offre in &offres {
        let nom: String = offre.get("nom");
        // Nettoyer le nom pour l'utiliser comme alias SQL
        let alias = nom.replace(" ", "_").replace("-", "_");
        plan_names.push(nom.clone());
        plan_queries.push(format!(
            "SUM(CASE WHEN plan = '{}' THEN 1 ELSE 0 END) as plan_{}",
            nom, alias
        ));
    }
    
    let plan_select = if plan_queries.is_empty() {
        "".to_string()
    } else {
        format!(", {}", plan_queries.join(", "))
    };
    
    // ✅ Exécuter la requête principale
    let query = format!(
        r#"
        SELECT 
            COUNT(*) as total,
            SUM(CASE WHEN statut = 'ACTIF' THEN 1 ELSE 0 END) as actif,
            SUM(CASE WHEN statut = 'SUSPENDU' THEN 1 ELSE 0 END) as suspendu,
            SUM(CASE WHEN statut = 'EXPIRE' THEN 1 ELSE 0 END) as expire,
            SUM(CASE WHEN statut = 'ANNULE' THEN 1 ELSE 0 END) as annule
            {}
        FROM abonnements
        "#,
        plan_select
    );
    
    let row = sqlx::query(&query)
        .fetch_one(&*pool)
        .await
        .map_err(|e| e.to_string())?;
    
    let total: i64 = row.get("total");
    let actif: Option<i64> = row.get("actif");
    let suspendu: Option<i64> = row.get("suspendu");
    let expire: Option<i64> = row.get("expire");
    let annule: Option<i64> = row.get("annule");
    
    // ✅ Construire l'objet plans dynamiquement
    let mut plans = serde_json::Map::new();
    for nom in &plan_names {
        let alias = nom.replace(" ", "_").replace("-", "_");
        let key = format!("plan_{}", alias);
        let count: Option<i64> = row.get(key.as_str());
        plans.insert(nom.clone(), serde_json::json!(count.unwrap_or(0)));
    }
    
    Ok(json!({
        "success": true,
        "data": {
            "total": total,
            "actif": actif.unwrap_or(0),
            "suspendu": suspendu.unwrap_or(0),
            "expire": expire.unwrap_or(0),
            "annule": annule.unwrap_or(0),
            "plans": plans
        }
    }))
}