// src/commands/caisse.rs
//
// Module de caisse — entrées (paiements reçus physiquement à l'agence) et
// sorties (dépenses) simples, stockées localement (SQLite, table
// `caisse_mouvements`).
//
// ⚠️ RÈGLE ANTI-FRAUDE : `enregistrer_entree_caisse` est le SEUL chemin qui
// doit réactiver un abonnement expiré/suspendu depuis l'agence. Tant qu'un
// paiement n'a pas été enregistré ici, personne ne doit pouvoir remettre un
// abonnement à ACTIF — c'est ce qui empêche une réactivation "de complaisance"
// sans que le client ait réellement payé.

use tauri::command;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{SqlitePool, PgPool, Row};
use uuid::Uuid;
use chrono::Utc;
use log::{info, error, warn};

use crate::crypto::CryptoKeyManager;
use crate::database::connection::DjedjePool;
use crate::services::abonnement::AbonnementService;
use crate::commands::abonnement::resolve_djedje_abonnement_id;

#[derive(Debug, Deserialize)]
pub struct EnregistrerEntreeRequest {
    pub montant: i32,
    /// ESPECES | MTN_MONEY | AIRTELL_MONEY | ORANGE_MONEY | CARTE | WAVE | AUTRE
    pub moyen_paiement: String,
    pub id_etablissement: Option<String>,
    /// Abonnement LOCAL (SQLite) à réactiver automatiquement une fois le
    /// paiement enregistré. Laisser vide pour un simple encaissement sans
    /// réactivation (ex: acompte, régularisation).
    pub abonnement_id: Option<String>,
    pub description: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EnregistrerSortieRequest {
    pub montant: i32,
    pub motif: String,
    pub description: Option<String>,
}

/// ✅ ENTRÉE DE CAISSE — enregistre un paiement reçu physiquement à l'agence
/// et, si `abonnement_id` est fourni, réactive l'abonnement correspondant
/// (Djedje + cache local) une fois le paiement enregistré.
#[command]
pub async fn enregistrer_entree_caisse(
    request: EnregistrerEntreeRequest,
    sqlite_pool: tauri::State<'_, SqlitePool>,
    pool: tauri::State<'_, PgPool>,
    djedje_pool: tauri::State<'_, DjedjePool>,
    key_manager: tauri::State<'_, CryptoKeyManager>,
    sync_service: tauri::State<'_, std::sync::Arc<crate::sync::SyncService>>,
) -> Result<Value, String> {
    if request.montant <= 0 {
        return Ok(json!({ "success": false, "error": "Montant invalide" }));
    }

    let mouvement_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    let reactivation_demandee = request.abonnement_id.is_some();

    let mut reactivation_statut = "NON_APPLICABLE".to_string();
    let mut reactivation_erreur: Option<String> = None;

    if let Some(abonnement_id) = &request.abonnement_id {
        match resolve_djedje_abonnement_id(&sqlite_pool, &djedje_pool.inner().0, abonnement_id).await? {
            Some(djedje_id) => {
                let service = AbonnementService::new(
                    pool.inner().clone(),
                    djedje_pool.inner().0.clone(),
                    key_manager.inner().clone(),
                );

                match service.reactiver_abonnement(djedje_id, "stardust-caisse").await {
                    Ok((date_debut, date_prochain_paiement, date_fin)) => {
                        let maj = sqlx::query(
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
                        .execute(sqlite_pool.inner())
                        .await;

                        if let Err(e) = maj {
                            warn!("⚠️ Réactivation Djedje OK mais mise à jour locale échouée pour {}: {}", abonnement_id, e);
                        }

                        if let Err(e) = service
                            .enregistrer_evenement_paiement(djedje_id, request.montant, &mouvement_id, "stardust-caisse")
                            .await
                        {
                            warn!("⚠️ Événement PAIEMENT_REUSSI non journalisé côté Djedje: {}", e);
                        }

                        reactivation_statut = "REUSSIE".to_string();
                        sync_service.trigger();
                    }
                    Err(e) => {
                        error!("❌ Paiement encaissé mais réactivation échouée pour {}: {:?}", abonnement_id, e);
                        reactivation_statut = "ECHOUEE".to_string();
                        reactivation_erreur = Some(e.to_string());
                    }
                }
            }
            None => {
                reactivation_statut = "ECHOUEE".to_string();
                reactivation_erreur = Some(
                    "Abonnement non encore synchronisé avec Djedje — réactivation impossible pour l'instant".to_string(),
                );
            }
        }
    }

    sqlx::query(
        r#"
        INSERT INTO caisse_mouvements (
            mouvement_id, type_mouvement, montant, devise, moyen_paiement, motif,
            id_etablissement, abonnement_id, reactivation_demandee, reactivation_statut,
            reactivation_erreur, description, created_at
        ) VALUES (?, 'ENTREE', ?, 'XOF', ?, 'Paiement abonnement', ?, ?, ?, ?, ?, ?, ?)
        "#
    )
    .bind(&mouvement_id)
    .bind(request.montant)
    .bind(&request.moyen_paiement)
    .bind(&request.id_etablissement)
    .bind(&request.abonnement_id)
    .bind(reactivation_demandee as i32)
    .bind(&reactivation_statut)
    .bind(&reactivation_erreur)
    .bind(&request.description)
    .bind(&now)
    .execute(sqlite_pool.inner())
    .await
    .map_err(|e| e.to_string())?;

    info!("💰 Entrée caisse enregistrée: {} XOF ({})", request.montant, request.moyen_paiement);

    if reactivation_demandee && reactivation_statut == "ECHOUEE" {
        return Ok(json!({
            "success": false,
            "error": format!(
                "Paiement enregistré (mouvement {}) mais la réactivation a échoué : {}. Le paiement reste tracé ; réessayez la réactivation.",
                mouvement_id,
                reactivation_erreur.unwrap_or_default()
            ),
            "mouvement_id": mouvement_id,
        }));
    }

    Ok(json!({
        "success": true,
        "message": if reactivation_demandee { "Paiement enregistré et abonnement réactivé" } else { "Paiement enregistré" },
        "mouvement_id": mouvement_id,
    }))
}

/// ✅ SORTIE DE CAISSE — simple dépense/décaissement, sans lien avec les
/// abonnements.
#[command]
pub async fn enregistrer_sortie_caisse(
    request: EnregistrerSortieRequest,
    sqlite_pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    if request.montant <= 0 {
        return Ok(json!({ "success": false, "error": "Montant invalide" }));
    }

    let mouvement_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();

    sqlx::query(
        r#"
        INSERT INTO caisse_mouvements (
            mouvement_id, type_mouvement, montant, devise, motif, description, created_at
        ) VALUES (?, 'SORTIE', ?, 'XOF', ?, ?, ?)
        "#
    )
    .bind(&mouvement_id)
    .bind(request.montant)
    .bind(&request.motif)
    .bind(&request.description)
    .bind(&now)
    .execute(sqlite_pool.inner())
    .await
    .map_err(|e| e.to_string())?;

    info!("💸 Sortie caisse enregistrée: {} XOF ({})", request.montant, request.motif);

    Ok(json!({ "success": true, "message": "Sortie enregistrée", "mouvement_id": mouvement_id }))
}

/// ✅ Historique + solde de caisse (200 derniers mouvements).
#[command]
pub async fn get_mouvements_caisse(
    sqlite_pool: tauri::State<'_, SqlitePool>,
) -> Result<Value, String> {
    let rows = sqlx::query(
        r#"
        SELECT mouvement_id, type_mouvement, montant, devise, moyen_paiement, motif,
               id_etablissement, abonnement_id, reactivation_demandee, reactivation_statut,
               reactivation_erreur, description, created_at
        FROM caisse_mouvements
        ORDER BY created_at DESC
        LIMIT 200
        "#
    )
    .fetch_all(sqlite_pool.inner())
    .await
    .map_err(|e| e.to_string())?;

    let mut mouvements = Vec::new();
    let mut total_entrees: i64 = 0;
    let mut total_sorties: i64 = 0;

    for row in rows {
        let type_mouvement: String = row.get("type_mouvement");
        let montant: i32 = row.get("montant");

        if type_mouvement == "ENTREE" {
            total_entrees += montant as i64;
        } else {
            total_sorties += montant as i64;
        }

        mouvements.push(json!({
            "mouvement_id": row.get::<String, _>("mouvement_id"),
            "type_mouvement": type_mouvement,
            "montant": montant,
            "devise": row.get::<String, _>("devise"),
            "moyen_paiement": row.get::<Option<String>, _>("moyen_paiement"),
            "motif": row.get::<Option<String>, _>("motif"),
            "id_etablissement": row.get::<Option<String>, _>("id_etablissement"),
            "abonnement_id": row.get::<Option<String>, _>("abonnement_id"),
            "reactivation_demandee": row.get::<i32, _>("reactivation_demandee") == 1,
            "reactivation_statut": row.get::<String, _>("reactivation_statut"),
            "reactivation_erreur": row.get::<Option<String>, _>("reactivation_erreur"),
            "description": row.get::<Option<String>, _>("description"),
            "created_at": row.get::<String, _>("created_at"),
        }));
    }

    Ok(json!({
        "success": true,
        "data": mouvements,
        "stats": {
            "total_entrees": total_entrees,
            "total_sorties": total_sorties,
            "solde": total_entrees - total_sorties,
        }
    }))
}
