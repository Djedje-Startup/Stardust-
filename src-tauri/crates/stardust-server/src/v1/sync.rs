//! Protocole de synchronisation (spécification 9). Toutes les requêtes passent
//! par une transaction où `djecore.organisation_id` = organisation DU JETON ;
//! la RLS forcée de `sync.*` interdit tout le reste.

use super::auth::auditer;
use super::erreur::{ErreurApi, Resultat};
use super::principal::PrincipalAppareil;
use super::{Corps, Etat};
use axum::extract::{Query, State};
use axum::Json;
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::{PgConnection, Postgres, Transaction};
use stardust_contrat::erreur::CodeErreur;
use stardust_contrat::sync::*;
use stardust_contrat::VERSION_PROTOCOLE;
use std::collections::HashMap;
use std::sync::Arc;
use uuid::Uuid;

/// Règle de conflit d'une entité (9.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RegleConflit {
    ServeurGagne,
    LocalGagne,
    Comptable,
}

impl RegleConflit {
    fn nom(self) -> &'static str {
        match self {
            Self::ServeurGagne => "serveur_gagne",
            Self::LocalGagne => "local_gagne",
            Self::Comptable => "comptable",
        }
    }
}

/// Registre des entités synchronisables (9.4). Une entité absente est refusée.
#[derive(Debug, Default, Clone)]
pub struct Registre(HashMap<String, RegleConflit>);

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EntreeRegistre {
    nom: String,
    regle: RegleConflit,
}

impl Registre {
    pub fn depuis_json(texte: &str) -> Result<Self, String> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Fichier {
            entites: Vec<EntreeRegistre>,
        }
        let f: Fichier = serde_json::from_str(texte).map_err(|e| format!("registre des entités : {e}"))?;
        Ok(Self(f.entites.into_iter().map(|e| (e.nom, e.regle)).collect()))
    }
    pub fn declarer(mut self, nom: &str, regle: RegleConflit) -> Self {
        self.0.insert(nom.to_string(), regle);
        self
    }
    fn regle(&self, nom: &str) -> Option<RegleConflit> {
        self.0.get(nom).copied()
    }
}

async fn transaction_org(etat: &Etat, org: Uuid) -> Resultat<Transaction<'static, Postgres>> {
    let mut tx = etat.pool.begin().await?;
    sqlx::query("SELECT set_config('djecore.organisation_id', $1, true)")
        .bind(org.to_string())
        .execute(&mut *tx)
        .await?;
    Ok(tx)
}

/// Clés par lesquelles une donnée peut prétendre appartenir à une organisation.
const CLES_ORGANISATION: &[&str] = &["organisation_id", "id_organisation", "id_etablissement"];

fn organisation_incoherente(donnees: &Value, org: Uuid) -> bool {
    CLES_ORGANISATION.iter().any(|k| match donnees.get(*k) {
        None | Some(Value::Null) => false,
        Some(Value::String(s)) => Uuid::parse_str(s).ok() != Some(org),
        Some(_) => true,
    })
}

/// `GET /sync/etat`
pub async fn etat(State(etat): State<Arc<Etat>>, a: PrincipalAppareil) -> Resultat<Json<EtatSync>> {
    let mut tx = transaction_org(&etat, a.organisation_id).await?;
    let v: Option<i64> = sqlx::query_scalar("SELECT version FROM sync.compteur WHERE organisation_id = $1")
        .bind(a.organisation_id)
        .fetch_optional(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(Json(EtatSync { version_serveur: v.unwrap_or(0) }))
}

/// `POST /sync/pousser` — une transaction ; versions attribuées sous verrou
/// du compteur de l'organisation (un tirage ne saute jamais une modification).
pub async fn pousser(State(etat): State<Arc<Etat>>, a: PrincipalAppareil, Corps(d): Corps<DemandePousser>) -> Resultat<Json<ReponsePousser>> {
    if d.protocole + 1 < VERSION_PROTOCOLE {
        return Err(ErreurApi::new(CodeErreur::MiseAJourRequise, "Mettez à jour le logiciel pour synchroniser."));
    }
    if d.protocole > VERSION_PROTOCOLE {
        return Err(ErreurApi::invalide("Version de protocole inconnue."));
    }
    if d.operations.len() > OPERATIONS_MAX_PAR_LOT {
        return Err(ErreurApi::invalide("Trop d'opérations dans le lot (500 au plus)."));
    }
    let org = a.organisation_id;
    let mut tx = transaction_org(&etat, org).await?;
    sqlx::query("INSERT INTO sync.compteur (organisation_id) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(org)
        .execute(&mut *tx)
        .await?;
    let mut version: i64 = sqlx::query_scalar("SELECT version FROM sync.compteur WHERE organisation_id = $1 FOR UPDATE")
        .bind(org)
        .fetch_one(&mut *tx)
        .await?;

    let mut resultats = Vec::with_capacity(d.operations.len());
    for op in &d.operations {
        sqlx::query("SAVEPOINT op").execute(&mut *tx).await?;
        match appliquer(&etat, &mut tx, org, &a, op, &mut version).await {
            Ok(r) => {
                sqlx::query("RELEASE SAVEPOINT op").execute(&mut *tx).await?;
                resultats.push(r);
            }
            Err(e) => {
                log::error!("sync : opération en échec : {e}");
                sqlx::query("ROLLBACK TO SAVEPOINT op").execute(&mut *tx).await?;
                resultats.push(ResultatOperation::Rejete {
                    op_id: op.op_id.clone(),
                    code: "erreur_interne".into(),
                    detail: "L'opération n'a pas pu être enregistrée ; elle sera renvoyée.".into(),
                });
            }
        }
    }
    sqlx::query("UPDATE sync.compteur SET version = $2 WHERE organisation_id = $1")
        .bind(org)
        .bind(version)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    // Le client ne marque une opération envoyée qu'à réception de ce résultat.
    Ok(Json(ReponsePousser { resultats }))
}

fn rejet(op: &Operation, code: &str, detail: &str) -> ResultatOperation {
    ResultatOperation::Rejete { op_id: op.op_id.clone(), code: code.into(), detail: detail.into() }
}

async fn appliquer(
    etat: &Etat,
    c: &mut PgConnection,
    org: Uuid,
    a: &PrincipalAppareil,
    op: &Operation,
    version: &mut i64,
) -> Result<ResultatOperation, sqlx::Error> {
    let (Ok(op_id), Ok(entite_id)) = (Uuid::parse_str(&op.op_id), Uuid::parse_str(&op.entite_id)) else {
        return Ok(rejet(op, "requete_invalide", "Identifiant d'opération ou d'entité invalide."));
    };
    // 1. Idempotence.
    let deja: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM sync.operation_recue WHERE organisation_id = $1 AND op_id = $2)")
        .bind(org)
        .bind(op_id)
        .fetch_one(&mut *c)
        .await?;
    if deja {
        return Ok(ResultatOperation::DejaApplique { op_id: op.op_id.clone() });
    }
    // 2. Entité déclarée.
    let Some(regle) = etat.cfg.registre.regle(&op.entite) else {
        return Ok(rejet(op, "entite_inconnue", "Entité non synchronisable."));
    };
    // 3. Organisation : celle du jeton, jamais celle des données.
    if organisation_incoherente(&op.donnees, org) {
        auditer(c, Some(org), &a.principal.personne_id.to_string(), "sync.organisation_incoherente",
            json!({ "appareil_id": a.appareil_id, "entite": op.entite, "op_id": op.op_id })).await.map_err(|_| sqlx::Error::PoolClosed)?;
        return Ok(rejet(op, "organisation_incoherente", "Donnée d'une autre organisation."));
    }
    if !op.donnees.is_object() {
        return Ok(rejet(op, "requete_invalide", "Les données doivent être un objet."));
    }
    // 4. Conflit : la version connue du client doit être la version courante.
    let courant: Option<(i64, Value)> = sqlx::query_as(
        "SELECT version_serveur, donnees FROM sync.donnees WHERE organisation_id = $1 AND entite = $2 AND entite_id = $3 FOR UPDATE",
    )
    .bind(org)
    .bind(&op.entite)
    .bind(entite_id)
    .fetch_optional(&mut *c)
    .await?;
    if let Some((v, donnees_serveur)) = &courant {
        if *v != op.version_serveur_connue {
            // Jamais résolu en silence (9.5) : le client tranche selon la règle.
            return Ok(ResultatOperation::Conflit {
                op_id: op.op_id.clone(),
                version_serveur: *v,
                donnees_serveur: donnees_serveur.clone(),
                regle: regle.nom().into(),
            });
        }
    }
    // 5. Écriture et nouvelle version.
    *version += 1;
    let supprime = op.operation == NatureOperation::Suppression;
    let donnees = match (&courant, supprime) {
        (Some((_, d)), true) => d.clone(), // suppression logique : on garde le dernier état
        _ => op.donnees.clone(),
    };
    sqlx::query(
        "INSERT INTO sync.donnees (organisation_id, entite, entite_id, version_serveur, row_version, supprime, donnees)
         VALUES ($1, $2, $3, $4, $5, $6, $7)
         ON CONFLICT (organisation_id, entite, entite_id) DO UPDATE
            SET version_serveur = EXCLUDED.version_serveur, row_version = EXCLUDED.row_version,
                supprime = EXCLUDED.supprime, donnees = EXCLUDED.donnees, modifie_le = now()",
    )
    .bind(org)
    .bind(&op.entite)
    .bind(entite_id)
    .bind(*version)
    .bind(op.row_version)
    .bind(supprime)
    .bind(&donnees)
    .execute(&mut *c)
    .await?;
    let r = ResultatOperation::Applique { op_id: op.op_id.clone(), version_serveur: *version };
    sqlx::query("INSERT INTO sync.operation_recue (organisation_id, op_id, resultat) VALUES ($1, $2, $3)")
        .bind(org)
        .bind(op_id)
        .bind(serde_json::to_value(&r).unwrap_or(Value::Null))
        .execute(&mut *c)
        .await?;
    Ok(r)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamsTirer {
    #[serde(default)]
    pub depuis: i64,
    pub limite: Option<i64>,
}

/// `GET /sync/tirer?depuis=<curseur>&limite=<n>` — ordre de `version_serveur`.
pub async fn tirer(State(etat): State<Arc<Etat>>, a: PrincipalAppareil, Query(p): Query<ParamsTirer>) -> Resultat<Json<ReponseTirer>> {
    let limite = p.limite.unwrap_or(500).clamp(1, 500);
    let mut tx = transaction_org(&etat, a.organisation_id).await?;
    let lignes: Vec<(String, Uuid, i64, bool, Value)> = sqlx::query_as(
        "SELECT entite, entite_id, version_serveur, supprime, donnees FROM sync.donnees
          WHERE organisation_id = $1 AND version_serveur > $2 ORDER BY version_serveur LIMIT $3",
    )
    .bind(a.organisation_id)
    .bind(p.depuis.max(0))
    .bind(limite + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let encore = lignes.len() as i64 > limite;
    let elements: Vec<Changement> = lignes
        .into_iter()
        .take(limite as usize)
        .map(|(entite, id, v, supprime, donnees)| Changement { entite, entite_id: id.to_string(), version_serveur: v, supprime, donnees })
        .collect();
    let curseur_suivant = elements.last().map(|c| c.version_serveur).unwrap_or(p.depuis.max(0));
    Ok(Json(ReponseTirer { elements, curseur_suivant, encore }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn une_donnee_d_une_autre_organisation_est_detectee() {
        let org = Uuid::now_v7();
        assert!(!organisation_incoherente(&json!({ "nom": "x" }), org));
        assert!(!organisation_incoherente(&json!({ "id_etablissement": org.to_string() }), org));
        assert!(organisation_incoherente(&json!({ "id_etablissement": Uuid::now_v7().to_string() }), org));
        assert!(organisation_incoherente(&json!({ "organisation_id": 12 }), org));
    }
}
