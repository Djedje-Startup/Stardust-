//! Protocole de synchronisation (spécification 9). Toutes les requêtes passent
//! par une transaction où `djecore.organisation_id` = organisation DU JETON ;
//! la RLS forcée de `sync.*` interdit tout le reste.

use super::auth::auditer;
use super::permission::{a_permission, Portee};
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

/// Permission `(module, action)` exigée pour lire ou écrire une entité.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Permission {
    pub module: String,
    pub action: String,
}

impl Permission {
    pub fn new(module: &str, action: &str) -> Self {
        Self { module: module.into(), action: action.into() }
    }
}

/// Lien vers une entité parente : `champ` de `donnees` porte l'identifiant du parent.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parent {
    pub champ: String,
    pub entite: String,
}

/// Type d'une colonne dans le contrat (D-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TypeColonne {
    Entier,
    Nombre,
    Booleen,
    Texte,
    Date,
    Octets,
    Libre,
}

/// Colonne déclarée : le serveur refuse tout champ hors de cette liste,
/// tout type faux, toute valeur hors de `valeurs`.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colonne {
    pub nom: String,
    #[serde(rename = "type")]
    pub type_: TypeColonne,
    pub obligatoire: bool,
    #[serde(default)]
    pub valeurs: Option<Vec<Value>>,
}

/// Taille maximale d'une ligne reçue (JSON sérialisé). Les fichiers passent
/// par `/fichiers`, jamais dans une ligne.
pub const TAILLE_MAX_LIGNE: usize = 256 * 1024;

fn type_conforme(t: TypeColonne, v: &Value) -> bool {
    match t {
        TypeColonne::Entier => v.is_i64() || v.is_u64(),
        TypeColonne::Nombre => v.is_number(),
        TypeColonne::Booleen => v.is_boolean() || matches!(v.as_i64(), Some(0 | 1)),
        TypeColonne::Texte => v.is_string(),
        TypeColonne::Date => v.is_string() || v.is_number(),
        TypeColonne::Octets => v.as_object().is_some_and(|o| {
            o.len() == 1 && o.get("$octets").and_then(Value::as_str).is_some_and(|b| {
                use base64::Engine as _;
                base64::engine::general_purpose::STANDARD.decode(b).is_ok()
            })
        }),
        // valeur simple, ou octets encodés ; jamais un tableau ni un objet quelconque
        TypeColonne::Libre => !v.is_array() && (!v.is_object() || type_conforme(TypeColonne::Octets, v)),
    }
}

/// Contrôle d'une ligne reçue contre la déclaration. `None` = conforme.
pub fn verifier_donnees(e: &EntiteDeclaree, donnees: &Value, suppression: bool) -> Option<String> {
    let Some(o) = donnees.as_object() else { return Some("Les données doivent être un objet.".into()) };
    if e.colonnes.is_empty() {
        return None; // entité déclarée sans schéma (tests du serveur)
    }
    if donnees.to_string().len() > TAILLE_MAX_LIGNE {
        return Some("Ligne trop volumineuse.".into());
    }
    for k in o.keys() {
        if !e.colonnes.iter().any(|c| &c.nom == k) {
            return Some(format!("Champ inconnu : {k}."));
        }
    }
    if suppression {
        return None; // seule la clé voyage
    }
    for c in &e.colonnes {
        match o.get(&c.nom) {
            None | Some(Value::Null) => {
                if c.obligatoire {
                    return Some(format!("Champ obligatoire absent : {}.", c.nom));
                }
            }
            Some(v) => {
                if !type_conforme(c.type_, v) {
                    return Some(format!("Type invalide pour {}.", c.nom));
                }
                if let Some(vals) = &c.valeurs {
                    let ok = vals.iter().any(|p| p == v || (p.as_i64().is_some() && p.as_i64() == v.as_bool().map(i64::from)));
                    if !ok {
                        return Some(format!("Valeur non permise pour {}.", c.nom));
                    }
                }
            }
        }
    }
    None
}

/// Déclaration d'une entité (9.4) : nom, règle de conflit, parents,
/// permissions de lecture et d'écriture.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EntiteDeclaree {
    pub nom: String,
    pub regle: RegleConflit,
    #[serde(default)]
    pub parents: Vec<Parent>,
    pub lecture: Permission,
    pub ecriture: Permission,
    /// D-17 : schéma des colonnes, contrôlé à la réception.
    #[serde(default)]
    pub colonnes: Vec<Colonne>,
}

impl EntiteDeclaree {
    pub fn new(nom: &str, regle: RegleConflit, lecture: (&str, &str), ecriture: (&str, &str)) -> Self {
        Self { nom: nom.into(), regle, parents: Vec::new(), lecture: Permission::new(lecture.0, lecture.1), ecriture: Permission::new(ecriture.0, ecriture.1), colonnes: Vec::new() }
    }
    pub fn parent(mut self, champ: &str, entite: &str) -> Self {
        self.parents.push(Parent { champ: champ.into(), entite: entite.into() });
        self
    }
}

/// Registre des entités synchronisables. Une entité absente est refusée ;
/// ajouter une entité ne touche pas au moteur.
#[derive(Debug, Default, Clone)]
pub struct Registre(HashMap<String, EntiteDeclaree>);

impl Registre {
    pub fn depuis_json(texte: &str) -> Result<Self, String> {
        // Champs d'information de premier niveau tolérés (genere_par, locales,
        // arcs retirés) ; chaque entité, elle, refuse tout champ inconnu.
        #[derive(Deserialize)]
        struct Fichier {
            entites: Vec<EntiteDeclaree>,
        }
        let f: Fichier = serde_json::from_str(texte).map_err(|e| format!("registre des entités : {e}"))?;
        let mut r = Self::default();
        for e in f.entites {
            r = r.declarer(e);
        }
        r.valider()?;
        Ok(r)
    }

    pub fn declarer(mut self, e: EntiteDeclaree) -> Self {
        self.0.insert(e.nom.clone(), e);
        self
    }

    /// Tout parent est déclaré et le graphe est sans cycle (ordre topologique possible).
    pub fn valider(&self) -> Result<(), String> {
        for e in self.0.values() {
            for p in &e.parents {
                if !self.0.contains_key(&p.entite) {
                    return Err(format!("registre : {} dépend de {}, non déclarée", e.nom, p.entite));
                }
            }
        }
        let mut etat: HashMap<&str, u8> = HashMap::new();
        fn visiter<'a>(r: &'a Registre, n: &'a str, etat: &mut HashMap<&'a str, u8>) -> Result<(), String> {
            match etat.get(n) {
                Some(2) => return Ok(()),
                Some(1) => return Err(format!("registre : cycle de dépendances autour de {n}")),
                _ => {}
            }
            etat.insert(n, 1);
            for p in &r.0[n].parents {
                visiter(r, &p.entite, etat)?;
            }
            etat.insert(n, 2);
            Ok(())
        }
        for n in self.0.keys() {
            visiter(self, n, &mut etat)?;
        }
        Ok(())
    }

    pub fn entite(&self, nom: &str) -> Option<&EntiteDeclaree> {
        self.0.get(nom)
    }

    pub fn entites(&self) -> impl Iterator<Item = &EntiteDeclaree> {
        self.0.values()
    }

    /// Vrai si la paire est déclarée par une entité du registre.
    pub fn permission_declaree(&self, module: &str, action: &str) -> bool {
        self.0.values().any(|e| [&e.lecture, &e.ecriture].iter().any(|p| p.module == module && p.action == action))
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
    let mut droits: HashMap<Permission, bool> = HashMap::new();
    for op in &d.operations {
        // Permission d'écriture de l'entité (calculée une fois par lot).
        if let Some(ent) = etat.cfg.registre.entite(&op.entite) {
            if !droits.contains_key(&ent.ecriture) {
                let ok = a_permission(&mut tx, &etat.cfg.registre, org, a.principal.personne_id, &ent.ecriture.module, &ent.ecriture.action, Portee::Organisation).await?;
                droits.insert(ent.ecriture.clone(), ok);
            }
            if !droits[&ent.ecriture] {
                resultats.push(rejet(op, "permission_refusee", "Vous n'avez pas la permission d'écrire ces données."));
                continue;
            }
        }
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
    let Some(declaree) = etat.cfg.registre.entite(&op.entite) else {
        return Ok(rejet(op, "entite_inconnue", "Entité non synchronisable."));
    };
    let regle = declaree.regle;
    // 3. Organisation : celle du jeton, jamais celle des données.
    if organisation_incoherente(&op.donnees, org) {
        auditer(c, Some(org), &a.principal.personne_id.to_string(), "sync.organisation_incoherente",
            json!({ "appareil_id": a.appareil_id, "entite": op.entite, "op_id": op.op_id })).await.map_err(|_| sqlx::Error::PoolClosed)?;
        return Ok(rejet(op, "organisation_incoherente", "Donnée d'une autre organisation."));
    }
    if let Some(raison) = verifier_donnees(declaree, &op.donnees, op.operation == NatureOperation::Suppression) {
        return Ok(rejet(op, "donnees_invalides", &raison));
    }
    // Parents : un enfant dont le parent n'est pas encore reçu est différé
    // (renvoyé au lot suivant, jamais perdu).
    if op.operation == NatureOperation::Upsert {
        for p in &declaree.parents {
            // Même dérivation que pour l'entité elle-même (contrat) : la valeur
            // de la clé du parent, UUID ou non.
            let id_parent = match op.donnees.get(&p.champ) {
                None | Some(Value::Null) => continue,
                Some(v @ (Value::String(_) | Value::Number(_))) => {
                    match Uuid::parse_str(&stardust_contrat::sync::identifiant_entite(&p.entite, std::slice::from_ref(v))) {
                        Ok(u) => u,
                        Err(_) => return Ok(rejet(op, "requete_invalide", "Identifiant de parent invalide.")),
                    }
                }
                Some(_) => return Ok(rejet(op, "requete_invalide", "Identifiant de parent invalide.")),
            };
            let present: bool = sqlx::query_scalar(
                "SELECT EXISTS (SELECT 1 FROM sync.donnees WHERE organisation_id = $1 AND entite = $2 AND entite_id = $3 AND NOT supprime)",
            )
            .bind(org)
            .bind(&p.entite)
            .bind(id_parent)
            .fetch_one(&mut *c)
            .await?;
            if !present {
                return Ok(ResultatOperation::Differe { op_id: op.op_id.clone(), raison: format!("parent_absent:{}", p.entite) });
            }
        }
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
    let lisibles = entites_lisibles(&etat, &mut tx, &a).await?;
    let lignes: Vec<(String, Uuid, i64, bool, Value)> = sqlx::query_as(
        "SELECT entite, entite_id, version_serveur, supprime, donnees FROM sync.donnees
          WHERE organisation_id = $1 AND version_serveur > $2 AND entite = ANY($4)
          ORDER BY version_serveur LIMIT $3",
    )
    .bind(a.organisation_id)
    .bind(p.depuis.max(0))
    .bind(limite + 1)
    .bind(&lisibles)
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

/// Entités que l'utilisateur a le droit de lire (filtrage de la descente).
async fn entites_lisibles(etat: &Etat, c: &mut PgConnection, a: &PrincipalAppareil) -> Resultat<Vec<String>> {
    let mut droits: HashMap<Permission, bool> = HashMap::new();
    let mut lisibles = Vec::new();
    for e in etat.cfg.registre.entites() {
        if !droits.contains_key(&e.lecture) {
            let ok = a_permission(&mut *c, &etat.cfg.registre, a.organisation_id, a.principal.personne_id, &e.lecture.module, &e.lecture.action, Portee::Organisation).await?;
            droits.insert(e.lecture.clone(), ok);
        }
        if droits[&e.lecture] {
            lisibles.push(e.nom.clone());
        }
    }
    Ok(lisibles)
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ParamsAmorcage {
    pub entite: String,
    pub curseur: Option<String>,
    pub limite: Option<i64>,
}

/// `GET /sync/amorcage?entite=<e>&curseur=<c>` — état courant d'une entité,
/// paginé par identifiant, suppressions comprises.
pub async fn amorcage(State(etat): State<Arc<Etat>>, a: PrincipalAppareil, Query(p): Query<ParamsAmorcage>) -> Resultat<Json<ReponseAmorcage>> {
    let limite = p.limite.unwrap_or(500).clamp(1, 500);
    let apres = match &p.curseur {
        Some(c) => Uuid::parse_str(c).map_err(|_| ErreurApi::invalide("Curseur invalide."))?,
        None => Uuid::nil(),
    };
    let mut tx = transaction_org(&etat, a.organisation_id).await?;
    if !entites_lisibles(&etat, &mut tx, &a).await?.contains(&p.entite) {
        return Err(ErreurApi::introuvable());
    }
    let version: i64 = sqlx::query_scalar("SELECT coalesce((SELECT version FROM sync.compteur WHERE organisation_id = $1), 0)")
        .bind(a.organisation_id)
        .fetch_one(&mut *tx)
        .await?;
    let lignes: Vec<(Uuid, i64, bool, Value)> = sqlx::query_as(
        "SELECT entite_id, version_serveur, supprime, donnees FROM sync.donnees
          WHERE organisation_id = $1 AND entite = $2 AND entite_id > $3 ORDER BY entite_id LIMIT $4",
    )
    .bind(a.organisation_id)
    .bind(&p.entite)
    .bind(apres)
    .bind(limite + 1)
    .fetch_all(&mut *tx)
    .await?;
    tx.commit().await?;
    let encore = lignes.len() as i64 > limite;
    let elements: Vec<Changement> = lignes
        .into_iter()
        .take(limite as usize)
        .map(|(id, v, supprime, donnees)| Changement { entite: p.entite.clone(), entite_id: id.to_string(), version_serveur: v, supprime, donnees })
        .collect();
    let curseur_suivant = if encore { elements.last().map(|c| c.entite_id.clone()) } else { None };
    Ok(Json(ReponseAmorcage { elements, curseur_suivant, version_serveur: version }))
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

    #[test]
    fn le_registre_refuse_un_parent_inconnu_et_un_cycle() {
        let l = ("m.x", "lire");
        let a = EntiteDeclaree::new("a", RegleConflit::LocalGagne, l, l);
        let b = EntiteDeclaree::new("b", RegleConflit::LocalGagne, l, l).parent("id_a", "a");
        assert!(Registre::default().declarer(a.clone()).declarer(b.clone()).valider().is_ok());
        assert!(Registre::default().declarer(b.clone()).valider().is_err(), "parent non déclaré");
        let a_cyclique = a.parent("id_b", "b");
        assert!(Registre::default().declarer(a_cyclique).declarer(b).valider().is_err(), "cycle");
    }
}

#[cfg(test)]
mod tests_registre_djedje {
    /// Le registre réellement généré par DjeDje se charge (contrat entre dépôts).
    #[test]
    fn le_registre_de_djedje_se_charge() {
        let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../../Djedje-Logiciel/Djedje-Logiciel/src-tauri/sync/registre_entites.json");
        let Ok(texte) = std::fs::read_to_string(chemin) else {
            eprintln!("registre DjeDje absent ({chemin}) : test ignoré");
            return;
        };
        let r = super::Registre::depuis_json(&texte).expect("registre DjeDje valide");
        assert!(r.entites().count() > 300);
        assert!(r.entites().all(|e| !e.colonnes.is_empty()), "toute entité DjeDje porte son schéma");
    }

    /// D-17 : un client modifié ne peut pas écrire une ligne incohérente.
    #[test]
    fn une_ligne_non_conforme_est_refusee() {
        use super::verifier_donnees;
        use serde_json::json;
        let chemin = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../../../Djedje-Logiciel/Djedje-Logiciel/src-tauri/sync/registre_entites.json");
        let Ok(texte) = std::fs::read_to_string(chemin) else { return };
        let r = super::Registre::depuis_json(&texte).unwrap();
        let salle = r.entites().find(|e| e.nom == "Salle").unwrap();
        let bonne = json!({ "id_salle": "s", "id_etablissement": "o", "id_campus": "c", "nom_salle": "A1", "capacite": 30,
            "type_salle": "COURS", "disponible": 1, "synced": 0, "acces_handicape": 0, "row_version": 2, "dimension": 12.5 });
        assert_eq!(verifier_donnees(salle, &bonne, false), None);
        let avec = |k: &str, v: serde_json::Value| { let mut b = bonne.clone(); b[k] = v; b };
        let sans = |k: &str| { let mut b = bonne.clone(); b.as_object_mut().unwrap().remove(k); b };
        for (cas, ligne) in [
            ("champ inconnu", avec("pirate", json!(1))),
            ("type faux", avec("capacite", json!("trente"))),
            ("nombre au lieu d'entier", avec("capacite", json!(30.5))),
            ("valeur hors liste", avec("type_salle", json!("PISCINE"))),
            ("obligatoire nul", avec("nom_salle", serde_json::Value::Null)),
            ("obligatoire absent", sans("id_campus")),
            ("tableau", avec("notes", json!(["x"]))),
            ("objet", avec("notes", json!({ "a": 1 }))),
            ("trop volumineux", avec("notes", json!("x".repeat(super::TAILLE_MAX_LIGNE)))),
        ] {
            assert!(verifier_donnees(salle, &ligne, false).is_some(), "accepté à tort : {cas}");
        }
        // suppression : seule la clé ; un champ inconnu reste refusé
        assert_eq!(verifier_donnees(salle, &json!({ "id_salle": "s" }), true), None);
        assert!(verifier_donnees(salle, &json!({ "pirate": "s" }), true).is_some());
        // octets : base64 valide exigé
        let etab = r.entites().find(|e| e.colonnes.iter().any(|c| c.type_ == super::TypeColonne::Octets)).unwrap();
        let col = etab.colonnes.iter().find(|c| c.type_ == super::TypeColonne::Octets).unwrap();
        assert!(super::type_conforme(col.type_, &json!({ "$octets": "AAEC" })));
        assert!(!super::type_conforme(col.type_, &json!({ "$octets": "%%%" })));
        assert!(!super::type_conforme(col.type_, &json!("AAEC")));
    }
}
