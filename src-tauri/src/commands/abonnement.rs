// src/commands/abonnement.rs - AVEC DÉCHIFFREMENT DU NOM DE L'ÉTABLISSEMENT

use tauri::command;
use serde_json::{json, Value};
use sqlx::{SqlitePool, PgPool};
use sqlx::Row;
use log::{info, error, warn};
use uuid::Uuid;
use chrono::Utc;

use crate::models::abonnement::{CreateAbonnementRequest, UpdateAbonnementRequest, AbonnementWithEtablissement};
use crate::crypto::CryptoKeyManager;
use crate::crypto::SmartEncryption;  // ✅ AJOUTÉ
use crate::services::abonnement::AbonnementService;
use crate::database::connection::DjedjePool;

// ================================================================
// FONCTION UTILITAIRE - Déchiffrer le nom de l'établissement
// ================================================================

/// ✅ Déchiffre le nom d'un établissement depuis la base
async fn decrypt_etablissement_nom(
    id_etablissement: &str,
    pool: &SqlitePool,
    key_manager: &CryptoKeyManager,
) -> Result<String, String> {
    // Récupérer l'établissement chiffré
    let row = sqlx::query(
        r#"
        SELECT nom FROM Etablissement WHERE id_etablissement = ?
        "#
    )
    .bind(id_etablissement)
    .fetch_optional(pool)
    .await
    .map_err(|e| format!("Erreur récupération établissement: {}", e))?;

    if let Some(row) = row {
        let nom_chiffre: Vec<u8> = row.get("nom");
        
        if nom_chiffre.is_empty() {
            return Ok(id_etablissement.to_string());
        }
        
        // ✅ Déchiffrer le nom
        let key = key_manager.get_current_key();
        match SmartEncryption::decrypt_smart(&nom_chiffre, &key.key) {
            Ok((decrypted, _)) => {
                match String::from_utf8(decrypted) {
                    Ok(nom) => Ok(nom),
                    Err(e) => {
                        warn!("⚠️ Erreur conversion UTF-8 pour l'établissement {}: {}", id_etablissement, e);
                        Ok(id_etablissement.to_string())
                    }
                }
            }
            Err(e) => {
                warn!("⚠️ Erreur déchiffrement pour l'établissement {}: {}", id_etablissement, e);
                Ok(id_etablissement.to_string())
            }
        }
    } else {
        Ok("Établissement inconnu".to_string())
    }
}

// ================================================================
// FONCTION UTILITAIRE - Récupérer le nom du plan depuis l'offre
// ================================================================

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
// COMMANDES
// ================================================================

/// ✅ Récupère tous les abonnements AVEC le nom de l'établissement déchiffré
#[command]
pub async fn get_all_abonnements(
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("📋 Récupérer tous les abonnements avec noms d'établissements");
    
    // ✅ Récupérer les abonnements avec l'ID de l'établissement
    let rows = sqlx::query(
        r#"
        SELECT 
            a.abonnement_id,
            a.id_etablissement,
            a.licence_id,
            a.offre_id,
            a.plan,
            a.duree,
            a.montant_original,
            a.montant_remise,
            a.montant_final,
            a.devise,
            a.date_debut,
            a.date_prochain_paiement,
            a.date_fin,
            a.date_annulation,
            a.date_debut_periode,
            a.date_fin_periode,
            a.statut_renouvellement,
            a.statut,
            a.renouvellement_auto,
            a.metadata,
            a.synced,
            a.sync_date,
            a.created_at,
            a.updated_at
        FROM abonnements a
        ORDER BY a.created_at DESC
        "#
    )
    .fetch_all(&*pool)
    .await
    .map_err(|e| {
        error!("❌ Erreur SQL: {}", e);
        e.to_string()
    })?;

    if rows.is_empty() {
        return Ok(json!({
            "success": true,
            "data": []
        }));
    }

    // ✅ Pour chaque abonnement, déchiffrer le nom de l'établissement
    let mut abonnements = Vec::new();
    for row in rows {
        let id_etablissement: String = row.get("id_etablissement");
        
        // ✅ Déchiffrer le nom de l'établissement
        let nom_etablissement = decrypt_etablissement_nom(
            &id_etablissement,
            &pool,
            &key_manager
        ).await?;

        // ✅ Construire l'objet avec le nom déchiffré
        abonnements.push(AbonnementWithEtablissement {
            abonnement_id: row.get("abonnement_id"),
            id_etablissement: id_etablissement,
            nom_etablissement: nom_etablissement,  // ✅ NOM DÉCHIFFRÉ
            licence_id: row.get("licence_id"),
            offre_id: row.get("offre_id"),
            plan: row.get("plan"),
            duree: row.get("duree"),
            montant_original: row.get("montant_original"),
            montant_remise: row.get("montant_remise"),
            montant_final: row.get("montant_final"),
            devise: row.get("devise"),
            date_debut: row.get("date_debut"),
            date_prochain_paiement: row.get("date_prochain_paiement"),
            date_fin: row.get("date_fin"),
            date_annulation: row.get("date_annulation"),
            date_debut_periode: row.get("date_debut_periode"),
            date_fin_periode: row.get("date_fin_periode"),
            statut_renouvellement: row.get("statut_renouvellement"),
            statut: row.get("statut"),
            renouvellement_auto: row.get("renouvellement_auto"),
            metadata: row.get("metadata"),
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        });
    }

    info!("✅ {} abonnements récupérés", abonnements.len());
    
    Ok(json!({
        "success": true,
        "data": abonnements
    }))
}

/// ✅ Récupère un abonnement par son ID AVEC le nom de l'établissement déchiffré
#[command]
pub async fn get_abonnement_by_id(
    abonnement_id: String,
    pool: tauri::State<'_, SqlitePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("🔍 Récupérer abonnement: {}", abonnement_id);
    
    let row = sqlx::query(
        r#"
        SELECT 
            a.abonnement_id,
            a.id_etablissement,
            a.licence_id,
            a.offre_id,
            a.plan,
            a.duree,
            a.montant_original,
            a.montant_remise,
            a.montant_final,
            a.devise,
            a.date_debut,
            a.date_prochain_paiement,
            a.date_fin,
            a.date_annulation,
            a.date_debut_periode,
            a.date_fin_periode,
            a.statut_renouvellement,
            a.statut,
            a.renouvellement_auto,
            a.metadata,
            a.synced,
            a.sync_date,
            a.created_at,
            a.updated_at
        FROM abonnements a
        WHERE a.abonnement_id = ?
        "#
    )
    .bind(&abonnement_id)
    .fetch_optional(&*pool)
    .await
    .map_err(|e| e.to_string())?;

    if let Some(row) = row {
        let id_etablissement: String = row.get("id_etablissement");
        
        // ✅ Déchiffrer le nom
        let nom_etablissement = decrypt_etablissement_nom(
            &id_etablissement,
            &pool,
            &key_manager
        ).await?;

        let abonnement = AbonnementWithEtablissement {
            abonnement_id: row.get("abonnement_id"),
            id_etablissement,
            nom_etablissement,  // ✅ NOM DÉCHIFFRÉ
            licence_id: row.get("licence_id"),
            offre_id: row.get("offre_id"),
            plan: row.get("plan"),
            duree: row.get("duree"),
            montant_original: row.get("montant_original"),
            montant_remise: row.get("montant_remise"),
            montant_final: row.get("montant_final"),
            devise: row.get("devise"),
            date_debut: row.get("date_debut"),
            date_prochain_paiement: row.get("date_prochain_paiement"),
            date_fin: row.get("date_fin"),
            date_annulation: row.get("date_annulation"),
            date_debut_periode: row.get("date_debut_periode"),
            date_fin_periode: row.get("date_fin_periode"),
            statut_renouvellement: row.get("statut_renouvellement"),
            statut: row.get("statut"),
            renouvellement_auto: row.get("renouvellement_auto"),
            metadata: row.get("metadata"),
            synced: row.get("synced"),
            sync_date: row.get("sync_date"),
            created_at: row.get("created_at"),
            updated_at: row.get("updated_at"),
        };
        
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
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    info!("🆕 Créer abonnement pour établissement: {}", request.id_etablissement);
    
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

    info!("✅ Abonnement créé: {}", abonnement_id);
    sync_service.trigger();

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
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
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
    sync_service.trigger();

    Ok(json!({
        "success": true,
        "message": "Abonnement mis à jour"
    }))
}

#[command]
pub async fn annuler_abonnement(
    abonnement_id: String,
    pool: tauri::State<'_, SqlitePool>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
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
    sync_service.trigger();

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

// ================================================================
// RÉACTIVATION / DÉSACTIVATION AGENCE — écrivent DIRECTEMENT dans la base
// PostgreSQL partagée avec Djedje (abonnements + licences + evenements_licence,
// dans une seule transaction), pour une propagation en temps réel sans
// redémarrage côté Djedje (qui relit cette base toutes les ~3 minutes, plus
// une reprise immédiate à la reconnexion).
//
// ⚠️ IMPORTANT : l'`abonnement_id` manipulé par la page Abonnements (et donc
// reçu ici depuis le frontend) est l'ID de la copie LOCALE (SQLite) de
// l'abonnement — PAS celui de la ligne `abonnements` côté base Djedje, qui a
// son propre UUID généré indépendamment (voir `creer_abonnement_initial`).
// Le seul identifiant stable et partagé entre les deux bases est
// `licence_id` -> `licence_key`. `resolve_djedje_abonnement_id` fait cette
// résolution avant tout appel à `AbonnementService`. Appeler ces commandes
// avec l'abonnement_id local tel quel côté Djedje (comme le faisait
// l'ancienne implémentation) échoue silencieusement ("Abonnement
// introuvable") car cet ID n'existe pas dans cette base — c'est la cause
// racine du bug "suspendre/réactiver ne modifie pas PostgreSQL (Djedje)".
// ================================================================

/// Résout l'abonnement_id côté base Djedje à partir de l'abonnement_id LOCAL
/// (SQLite), en passant par licence_id -> licence_key (identifiant stable
/// partagé entre les deux bases). `Ok(None)` si l'abonnement local n'existe
/// pas, si sa licence n'a pas encore été synchronisée côté Djedje, ou si
/// aucun abonnement distant ne correspond encore (ex: création en attente de
/// la prochaine synchro).
pub(crate) async fn resolve_djedje_abonnement_id(
    sqlite_pool: &SqlitePool,
    djedje_pool: &PgPool,
    local_abonnement_id: &str,
) -> Result<Option<Uuid>, String> {
    let row = sqlx::query("SELECT licence_id FROM abonnements WHERE abonnement_id = ?")
        .bind(local_abonnement_id)
        .fetch_optional(sqlite_pool)
        .await
        .map_err(|e| format!("Erreur lecture abonnement local: {}", e))?;

    let Some(row) = row else { return Ok(None) };
    let licence_id: String = row.get("licence_id");

    let licence_row = sqlx::query("SELECT licence_key FROM licences WHERE licence_id = ?")
        .bind(&licence_id)
        .fetch_optional(sqlite_pool)
        .await
        .map_err(|e| format!("Erreur lecture licence locale: {}", e))?;

    let Some(licence_row) = licence_row else { return Ok(None) };
    let licence_key: String = licence_row.get("licence_key");

    Ok(crate::commands::licence::resolve_remote_abonnement_id(djedje_pool, &licence_key).await)
}

const ERREUR_NON_SYNCHRONISE: &str =
    "Abonnement non encore synchronisé avec Djedje — réessayez dans quelques instants (après la prochaine synchronisation).";

/// ✅ Réactive un abonnement après paiement reçu à l'agence.
///
/// ⚠️ Ne PAS appeler cette commande directement depuis un bouton "Réactiver"
/// générique : la réactivation doit systématiquement passer par le module de
/// caisse (`commands::caisse::enregistrer_entree_caisse`) pour garantir
/// qu'aucun abonnement n'est réactivé sans qu'un paiement ait été enregistré.
/// Cette commande reste exposée pour les cas déjà couverts par une preuve de
/// paiement externe (ex: rattrapage manuel par un administrateur).
#[command]
pub async fn reactiver_abonnement_agence(
    abonnement_id: String,
    sqlite_pool: tauri::State<'_, SqlitePool>,
    pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    info!("🔄 Réactivation agence demandée pour l'abonnement: {}", abonnement_id);

    let djedje_id = resolve_djedje_abonnement_id(&sqlite_pool, &djedje_pool.inner().0, &abonnement_id)
        .await?
        .ok_or_else(|| ERREUR_NON_SYNCHRONISE.to_string())?;

    let service = AbonnementService::new(pool.inner().clone(), djedje_pool.inner().0.clone(), key_manager.inner().clone());
    let (date_debut, date_prochain_paiement, date_fin) = service
        .reactiver_abonnement(djedje_id, "stardust")
        .await
        .map_err(|e| {
            error!("❌ Erreur réactivation agence: {:?}", e);
            e.to_string()
        })?;

    maj_abonnement_local_reactivation(&sqlite_pool, &abonnement_id, date_debut, date_prochain_paiement, date_fin).await?;
    sync_service.trigger();

    Ok(json!({
        "success": true,
        "message": "Abonnement réactivé"
    }))
}

/// ✅ Suspend un abonnement depuis l'agence (paiement en retard, litige, etc.).
#[command]
pub async fn suspendre_abonnement_agence(
    abonnement_id: String,
    sqlite_pool: tauri::State<'_, SqlitePool>,
    pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    info!("⏸️ Suspension agence demandée pour l'abonnement: {}", abonnement_id);

    let djedje_id = resolve_djedje_abonnement_id(&sqlite_pool, &djedje_pool.inner().0, &abonnement_id)
        .await?
        .ok_or_else(|| ERREUR_NON_SYNCHRONISE.to_string())?;

    let service = AbonnementService::new(pool.inner().clone(), djedje_pool.inner().0.clone(), key_manager.inner().clone());
    service
        .desactiver_abonnement(djedje_id, "SUSPENDU", "stardust")
        .await
        .map_err(|e| {
            error!("❌ Erreur suspension agence: {:?}", e);
            e.to_string()
        })?;

    let now = Utc::now().to_rfc3339();
    sqlx::query("UPDATE abonnements SET statut = 'SUSPENDU', updated_at = ?, synced = 0 WHERE abonnement_id = ?")
        .bind(&now)
        .bind(&abonnement_id)
        .execute(sqlite_pool.inner())
        .await
        .map_err(|e| format!("Suspension distante réussie mais mise à jour locale échouée: {}", e))?;
    sync_service.trigger();

    Ok(json!({
        "success": true,
        "message": "Abonnement suspendu"
    }))
}

/// ✅ Annule/révoque définitivement un abonnement depuis l'agence.
#[command]
pub async fn annuler_abonnement_agence(
    abonnement_id: String,
    sqlite_pool: tauri::State<'_, SqlitePool>,
    pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    info!("⛔ Annulation agence demandée pour l'abonnement: {}", abonnement_id);

    let djedje_id = resolve_djedje_abonnement_id(&sqlite_pool, &djedje_pool.inner().0, &abonnement_id)
        .await?
        .ok_or_else(|| ERREUR_NON_SYNCHRONISE.to_string())?;

    let service = AbonnementService::new(pool.inner().clone(), djedje_pool.inner().0.clone(), key_manager.inner().clone());
    service
        .desactiver_abonnement(djedje_id, "ANNULE", "stardust")
        .await
        .map_err(|e| {
            error!("❌ Erreur annulation agence: {:?}", e);
            e.to_string()
        })?;

    let now = Utc::now().to_rfc3339();
    sqlx::query("UPDATE abonnements SET statut = 'ANNULE', date_annulation = ?, updated_at = ?, synced = 0 WHERE abonnement_id = ?")
        .bind(&now)
        .bind(&now)
        .bind(&abonnement_id)
        .execute(sqlite_pool.inner())
        .await
        .map_err(|e| format!("Annulation distante réussie mais mise à jour locale échouée: {}", e))?;
    sync_service.trigger();

    Ok(json!({
        "success": true,
        "message": "Abonnement annulé"
    }))
}

async fn maj_abonnement_local_reactivation(
    sqlite_pool: &SqlitePool,
    abonnement_id: &str,
    date_debut: chrono::DateTime<Utc>,
    date_prochain_paiement: Option<chrono::DateTime<Utc>>,
    date_fin: Option<chrono::DateTime<Utc>>,
) -> Result<(), String> {
    let now = Utc::now().to_rfc3339();
    sqlx::query(
        r#"
        UPDATE abonnements
        SET statut = 'ACTIF',
            date_debut = ?,
            date_prochain_paiement = ?,
            date_fin = ?,
            date_annulation = NULL,
            updated_at = ?,
            synced = 0
        WHERE abonnement_id = ?
        "#
    )
    .bind(date_debut.to_rfc3339())
    .bind(date_prochain_paiement.map(|d| d.to_rfc3339()))
    .bind(date_fin.map(|d| d.to_rfc3339()))
    .bind(&now)
    .bind(abonnement_id)
    .execute(sqlite_pool)
    .await
    .map_err(|e| format!("Réactivation distante réussie mais mise à jour locale échouée: {}", e))?;

    Ok(())
}

/// ✅ Montée (ou changement) de gamme : fait passer un abonnement vers une
/// offre différente du catalogue local (`offres`). Rejette explicitement
/// tout changement qui ne serait pas une montée de gamme (STANDARD ->
/// PREMIUM -> GOLDEN) — pour un changement libre, utiliser `update_abonnement`.
#[derive(Debug, serde::Deserialize)]
pub struct ChangerOffreAbonnementRequest {
    pub abonnement_id: String,
    pub nouvelle_offre_id: String,
}

#[command]
pub async fn changer_offre_abonnement_agence(
    request: ChangerOffreAbonnementRequest,
    sqlite_pool: tauri::State<'_, SqlitePool>,
    pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    info!(
        "⬆️ Montée de gamme demandée pour l'abonnement {} -> offre {}",
        request.abonnement_id, request.nouvelle_offre_id
    );

    let actuel = sqlx::query("SELECT plan, duree FROM abonnements WHERE abonnement_id = ?")
        .bind(&request.abonnement_id)
        .fetch_optional(sqlite_pool.inner())
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "Abonnement introuvable".to_string())?;
    let plan_actuel: String = actuel.get("plan");
    let duree_actuelle: String = actuel.get("duree");

    let offre = sqlx::query(
        "SELECT nom, duree, prix, prix_original FROM offres WHERE offre_id = ? AND statut = 'ACTIF'"
    )
    .bind(&request.nouvelle_offre_id)
    .fetch_optional(sqlite_pool.inner())
    .await
    .map_err(|e| e.to_string())?
    .ok_or_else(|| "Offre introuvable ou inactive".to_string())?;

    let nom_offre: String = offre.get("nom");
    let duree_offre: String = offre.get("duree");
    let prix: i32 = offre.get("prix");
    let prix_original: Option<i32> = offre.get("prix_original");

    fn rang_plan(plan: &str) -> i32 {
        match crate::models::plan_codes::normalize_plan(plan) {
            Some(p) if p == crate::models::plan_codes::STANDARD => 0,
            Some(p) if p == crate::models::plan_codes::PREMIUM => 1,
            Some(p) if p == crate::models::plan_codes::GOLDEN => 2,
            _ => -1,
        }
    }

    // ✅ Une "montée de gamme" couvre deux cas : passer à un plan supérieur
    // (STANDARD -> PREMIUM -> GOLDEN, quelle que soit la durée), OU rester
    // sur le même plan mais passer à un engagement plus long (ex: Golden
    // Mensuel -> Golden Trimestriel/Annuel). Avant ce correctif, seul le
    // premier cas était accepté : un simple changement de durée sur le même
    // plan était rejeté comme "pas une montée de gamme", alors que c'est
    // précisément ce que l'agence demande le plus souvent.
    fn rang_duree(duree: &str) -> i32 {
        match crate::models::plan_codes::normalize_duree(duree) {
            Some(d) if d == crate::models::plan_codes::MONTHLY => 0,
            Some(d) if d == crate::models::plan_codes::QUARTERLY => 1,
            Some(d) if d == crate::models::plan_codes::SEMESTER => 2,
            Some(d) if d == crate::models::plan_codes::YEARLY => 3,
            Some(d) if d == crate::models::plan_codes::LIFETIME => 4,
            _ => -1,
        }
    }

    let rang_plan_nouveau = rang_plan(&nom_offre);
    let rang_plan_actuel = rang_plan(&plan_actuel);
    let est_montee_gamme = rang_plan_nouveau > rang_plan_actuel
        || (rang_plan_nouveau == rang_plan_actuel && rang_duree(&duree_offre) > rang_duree(&duree_actuelle));

    if !est_montee_gamme {
        return Ok(json!({
            "success": false,
            "error": format!(
                "'{}' ({}) n'est ni un plan supérieur ni un engagement plus long que l'offre actuelle ('{}', {}).",
                nom_offre, duree_offre, plan_actuel, duree_actuelle
            )
        }));
    }

    let plan_c = crate::models::plan_codes::normalize_plan(&nom_offre)
        .ok_or_else(|| format!("Plan '{}' non reconnu par le contrat Djedje", nom_offre))?;
    let duree_c = crate::models::plan_codes::normalize_duree(&duree_offre)
        .ok_or_else(|| format!("Durée '{}' non reconnue par le contrat Djedje", duree_offre))?;

    let montant_original = prix_original.unwrap_or(prix);
    let montant_final = prix;
    let montant_remise = (montant_original - montant_final).max(0);

    let djedje_id = resolve_djedje_abonnement_id(&sqlite_pool, &djedje_pool.inner().0, &request.abonnement_id)
        .await?
        .ok_or_else(|| ERREUR_NON_SYNCHRONISE.to_string())?;

    let service = AbonnementService::new(pool.inner().clone(), djedje_pool.inner().0.clone(), key_manager.inner().clone());
    let (date_debut, date_prochain_paiement, date_fin) = service
        .changer_offre_abonnement(djedje_id, plan_c, duree_c, montant_original, montant_remise, montant_final, "stardust")
        .await
        .map_err(|e| {
            error!("❌ Erreur montée de gamme: {:?}", e);
            e.to_string()
        })?;

    let now = Utc::now().to_rfc3339();
    sqlx::query(
        r#"
        UPDATE abonnements
        SET plan = ?, offre_id = ?, duree = ?,
            montant_original = ?, montant_remise = ?, montant_final = ?,
            date_debut = ?, date_prochain_paiement = ?, date_fin = ?,
            updated_at = ?, synced = 0
        WHERE abonnement_id = ?
        "#
    )
    .bind(&nom_offre)
    .bind(&request.nouvelle_offre_id)
    .bind(&duree_offre)
    .bind(montant_original)
    .bind(montant_remise)
    .bind(montant_final)
    .bind(date_debut.to_rfc3339())
    .bind(date_prochain_paiement.map(|d| d.to_rfc3339()))
    .bind(date_fin.map(|d| d.to_rfc3339()))
    .bind(&now)
    .bind(&request.abonnement_id)
    .execute(sqlite_pool.inner())
    .await
    .map_err(|e| format!("Montée de gamme distante réussie mais mise à jour locale échouée: {}", e))?;

    sync_service.trigger();

    Ok(json!({
        "success": true,
        "message": format!("Abonnement passé à l'offre {}", nom_offre)
    }))
}

/// ✅ Rattrapage : crée les lignes `abonnements` manquantes côté Djedje pour
/// toutes les licences déjà actives (générées avant ce correctif). Idempotent
/// — se relancer sans risque, ne recrée jamais un abonnement déjà présent.
#[command]
pub async fn rattraper_abonnements_manquants(
    pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
) -> Result<Value, String> {
    info!("🔧 Rattrapage des abonnements manquants (Djedje) demandé");

    let service = AbonnementService::new(pool.inner().clone(), djedje_pool.inner().0.clone(), key_manager.inner().clone());
    let stats = service
        .rattraper_abonnements_manquants("stardust-rattrapage")
        .await
        .map_err(|e| {
            error!("❌ Rattrapage échoué: {:?}", e);
            e.to_string()
        })?;

    Ok(json!({
        "success": true,
        "stats": stats
    }))
}