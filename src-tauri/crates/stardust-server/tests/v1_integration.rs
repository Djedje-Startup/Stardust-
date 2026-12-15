//! Tests du serveur v1 sur PostgreSQL RÉEL (base `stardust_dev`, rôle
//! `stardust_app`). Spécification 8.6 (licences), 5.2 (jetons), 9 (sync).
//! Chaque test crée ses propres données (identifiants uniques) : le rôle
//! applicatif n'a pas le droit de supprimer.

use axum::body::Body;
use axum::http::{Request, StatusCode};
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{json, Value};
use stardust_contrat::licence::cle;
use stardust_server::v1::crypto::{self, Signataire};
use stardust_server::v1::sync::{EntiteDeclaree, Registre, RegleConflit};
use stardust_server::v1::recuperation::ExpediteurMemoire;
use stardust_server::v1::{routeur, Config, Etat, Limites};
use std::sync::Arc;
use tower::ServiceExt;
use uuid::Uuid;

const URL: &str = "http://test";

async fn etat() -> Arc<Etat> {
    etat_avec(Limites::default()).await
}

async fn etat_avec(limites: Limites) -> Arc<Etat> {
    dotenv::from_path("../../.env").ok();
    // Base d'essai, jamais celle de développement (scripts/base_essais.sql).
    let url = stardust_server::v1::essais::base_essais().await;
    let pool = sqlx::postgres::PgPoolOptions::new().max_connections(30).connect(&url).await.expect("PostgreSQL");
    Etat::new(pool, Config {
        url_publique: URL.into(),
        cle_jetons: Signataire::depuis_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(),
        cle_licences: Signataire::depuis_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(),
        cle_hmac_licences: crypto::aleatoire::<32>().to_vec(),
        cle_chiffrement: crypto::aleatoire::<32>().to_vec(),
        cle_kek: crypto::aleatoire::<32>().to_vec(),
        limites,
        expediteur: Arc::new(ExpediteurMemoire::default()),
        registre: registre(),
        dossier_fichiers: std::env::temp_dir().join("stardust-v1-essais"),
    })
}

const LIRE_SAISIE: (&str, &str) = ("essai.saisie", "lire");
const ECRIRE_SAISIE: (&str, &str) = ("essai.saisie", "ecrire");
const LIRE_REF: (&str, &str) = ("essai.reference", "lire");

fn registre() -> Registre {
    let r = Registre::default()
        .declarer(EntiteDeclaree::new("essai.reference", RegleConflit::ServeurGagne, LIRE_REF, ("essai.reference", "ecrire")))
        .declarer(EntiteDeclaree::new("essai.saisie", RegleConflit::LocalGagne, LIRE_SAISIE, ECRIRE_SAISIE))
        .declarer(EntiteDeclaree::new("essai.detail", RegleConflit::LocalGagne, LIRE_SAISIE, ECRIRE_SAISIE).parent("id_saisie", "essai.saisie"));
    r.valider().unwrap();
    r
}

/// Insère une licence et rend sa clé en clair. `etat_cle` : "ok", "expiree", "revoquee".
async fn licence(e: &Etat, etat_cle: &str) -> String {
    let v: [u8; 25] = crypto::aleatoire::<25>().map(|o| o % 32);
    let cle = cle::formater(&v);
    let canon = cle::normaliser(&cle).unwrap();
    let (expire, revoquee) = match etat_cle {
        "expiree" => ("now() - interval '1 day'", "NULL"),
        "revoquee" => ("now() + interval '1 year'", "now()"),
        _ => ("now() + interval '1 year'", "NULL"),
    };
    sqlx::query(&format!(
        "INSERT INTO plateforme.licence (id, cle_empreinte, cle_suffixe, offre, modules, appareils_max, expire_le, revoquee_le)
         VALUES ($1, $2, $3, 'essai', ARRAY['noyau','module_a'], 3, {expire}, {revoquee})"
    ))
    .bind(Uuid::now_v7())
    .bind(crypto::empreinte_cle_licence(&e.cfg.cle_hmac_licences, &canon))
    .bind(&canon[22..])
    .execute(&e.pool)
    .await
    .unwrap();
    cle
}

struct Appareil {
    paire: Ed25519KeyPair,
    empreinte: [u8; 32],
}

impl Appareil {
    fn nouveau() -> Self {
        Self { paire: Ed25519KeyPair::from_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(), empreinte: crypto::aleatoire::<32>() }
    }
    fn dpop(&self, methode: &str, chemin: &str) -> String {
        crypto::creer_dpop(&self.paire, methode, &format!("{URL}{chemin}"), chrono::Utc::now().timestamp())
    }
    fn activation(&self, cle: &str, email: &str) -> Value {
        json!({
            "cle": cle,
            "appareil": { "cle_publique": crypto::b64(self.paire.public_key().as_ref()),
                          "empreinte_materielle": crypto::b64(&self.empreinte), "nom": "Poste 1" },
            "organisation": { "nom": format!("Organisation {email}") },
            "administrateur": { "email": email, "mot_de_passe": "une phrase de passe longue 7", "nom": "Admin" }
        })
    }
}

fn email() -> String {
    format!("essai-{}@exemple.test", Uuid::now_v7().simple())
}

async fn appel(e: &Arc<Etat>, methode: &str, chemin: &str, corps: Option<Value>, entetes: &[(&str, String)]) -> (StatusCode, Value) {
    let mut r = Request::builder().method(methode).uri(chemin);
    for (k, v) in entetes {
        r = r.header(*k, v);
    }
    let r = match corps {
        Some(c) => r.header("content-type", "application/json").body(Body::from(c.to_string())),
        None => r.body(Body::empty()),
    }
    .unwrap();
    let rep = routeur(e.clone()).oneshot(r).await.unwrap();
    let statut = rep.status();
    let octets = axum::body::to_bytes(rep.into_body(), 16 << 20).await.unwrap();
    (statut, serde_json::from_slice(&octets).unwrap_or(Value::Null))
}

async fn activer(e: &Arc<Etat>, a: &Appareil, cle: &str, email: &str) -> (StatusCode, Value) {
    let p = "/api/v1/licences/activer";
    appel(e, "POST", p, Some(a.activation(cle, email)), &[("dpop", a.dpop("POST", p))]).await
}

/// En-têtes d'un appel d'appareil (jeton lié + preuve).
fn d(a: &Appareil, jeton: &str, methode: &str, chemin: &str) -> Vec<(&'static str, String)> {
    let sans_requete = chemin.split('?').next().unwrap();
    vec![("authorization", format!("DPoP {jeton}")), ("dpop", a.dpop(methode, sans_requete))]
}

// ------------------------------------------------------------------ 8.6

/// Activation sans compte, puis premier administrateur créé depuis le poste
/// activé — et par lui seul, une seule fois.
#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn premier_administrateur_cree_une_seule_fois_par_le_poste_active() {
    let e = etat().await;
    let cle = licence(&e, "ok").await;
    let a = Appareil::nouveau();
    let mut corps = a.activation(&cle, &email());
    corps.as_object_mut().unwrap().remove("administrateur");
    let p = "/api/v1/licences/activer";
    let (s, r) = appel(&e, "POST", p, Some(corps), &[("dpop", a.dpop("POST", p))]).await;
    assert_eq!(s, StatusCode::CREATED, "{r}");
    assert!(r.get("jetons").is_none(), "aucune session sans administrateur");

    let route = "/api/v1/licences/administrateur";
    let admin = |courriel: &str| json!({ "email": courriel, "mot_de_passe": "une phrase de passe longue 7", "nom": "Directeur" });
    // sans preuve, ou preuve d'un appareil inconnu : refus
    let (s, r) = appel(&e, "POST", route, Some(admin(&email())), &[]).await;
    assert_eq!(r["code"], "preuve_appareil_invalide", "{s} {r}");
    let intrus = Appareil::nouveau();
    let (_, r) = appel(&e, "POST", route, Some(admin(&email())), &[("dpop", intrus.dpop("POST", route))]).await;
    assert_eq!(r["code"], "preuve_appareil_invalide");
    // mot de passe faible : refusé avant toute écriture, par la règle partagée
    // (D-007) : trop court, courant même déguisé, suite, nom du produit
    for mdp in ["court", "Motdepasse2026!", "P@ssw0rd12345", "azertyuiop123", "Stardust2026!!", "une phrase sans chiffre"] {
        let mut faible = admin(&email());
        faible["mot_de_passe"] = json!(mdp);
        let (s, r) = appel(&e, "POST", route, Some(faible), &[("dpop", a.dpop("POST", route))]).await;
        assert_eq!((s, r["code"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("validation")), "{mdp} : {r}");
    }

    // 40 demandes simultanées du poste activé : exactement une réussit
    let mut taches = Vec::new();
    let a = Arc::new(a);
    for _ in 0..40 {
        let (e, a, corps) = (e.clone(), a.clone(), admin(&email()));
        taches.push(tokio::spawn(async move { appel(&e, "POST", route, Some(corps), &[("dpop", a.dpop("POST", route))]).await }));
    }
    let mut jetons = None;
    let mut refus = 0;
    for t in taches {
        let (s, r) = t.await.unwrap();
        match s {
            StatusCode::CREATED => jetons = Some(r),
            _ => {
                assert_eq!(r["code"], "permission_refusee", "{s} {r}");
                refus += 1;
            }
        }
    }
    assert_eq!(refus, 39);
    let jeton = jetons.unwrap()["jeton_acces"].as_str().unwrap().to_string();
    // la session est liée au poste : renouvellement de licence accepté
    let (s, r) = appel(&e, "POST", "/api/v1/licences/jeton", None, &d(&a, &jeton, "POST", "/api/v1/licences/jeton")).await;
    assert_eq!(s, StatusCode::OK, "{r}");
}

#[tokio::test]
async fn premier_administrateur_refuse_si_l_organisation_en_a_deja_un() {
    let e = etat().await;
    let cle = licence(&e, "ok").await;
    let a = Appareil::nouveau();
    let (s, _) = activer(&e, &a, &cle, &email()).await;
    assert_eq!(s, StatusCode::CREATED);
    let route = "/api/v1/licences/administrateur";
    let corps = json!({ "email": email(), "mot_de_passe": "une phrase de passe longue 7", "nom": "Second" });
    let (s, r) = appel(&e, "POST", route, Some(corps), &[("dpop", a.dpop("POST", route))]).await;
    assert_eq!(s, StatusCode::FORBIDDEN, "{r}");
    assert_eq!(r["code"], "permission_refusee");
}

#[tokio::test]
async fn une_seconde_activation_est_refusee() {
    let e = etat().await;
    let cle = licence(&e, "ok").await;
    let (s, r) = activer(&e, &Appareil::nouveau(), &cle, &email()).await;
    assert_eq!(s, StatusCode::CREATED, "{r}");
    assert!(r["jetons"]["jeton_acces"].is_string());
    let (s, r) = activer(&e, &Appareil::nouveau(), &cle, &email()).await;
    assert_eq!(s, StatusCode::CONFLICT);
    assert_eq!(r["code"], "licence_indisponible");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 8)]
async fn cinquante_activations_simultanees_une_seule_reussit() {
    let e = etat().await;
    let cle = licence(&e, "ok").await;
    let marque = Uuid::now_v7().simple().to_string();
    let mut taches = Vec::new();
    for i in 0..50 {
        let (e, cle, courriel) = (e.clone(), cle.clone(), format!("c{i}-{marque}@exemple.test"));
        taches.push(tokio::spawn(async move { activer(&e, &Appareil::nouveau(), &cle, &courriel).await.0 }));
    }
    let mut statuts = Vec::new();
    for t in taches {
        statuts.push(t.await.unwrap());
    }
    assert_eq!(statuts.iter().filter(|s| **s == StatusCode::CREATED).count(), 1, "{statuts:?}");
    assert_eq!(statuts.iter().filter(|s| **s == StatusCode::CONFLICT).count(), 49, "{statuts:?}");
    // Jamais deux organisations : une seule personne et une seule organisation pour ce lot.
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM plateforme.personne WHERE email LIKE $1")
        .bind(format!("%-{marque}@exemple.test"))
        .fetch_one(&e.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM plateforme.organisation WHERE nom LIKE $1")
        .bind(format!("%-{marque}@exemple.test"))
        .fetch_one(&e.pool)
        .await
        .unwrap();
    assert_eq!(n, 1);
}

#[tokio::test]
async fn meme_reponse_pour_cle_inexistante_utilisee_expiree_revoquee() {
    let e = etat().await;
    let utilisee = licence(&e, "ok").await;
    assert_eq!(activer(&e, &Appareil::nouveau(), &utilisee, &email()).await.0, StatusCode::CREATED);
    let inexistante = cle::formater(&crypto::aleatoire::<25>().map(|o| o % 32));
    let mut reponses = Vec::new();
    for c in [inexistante, utilisee, licence(&e, "expiree").await, licence(&e, "revoquee").await, "pas-une-cle".into()] {
        let (s, mut r) = activer(&e, &Appareil::nouveau(), &c, &email()).await;
        r.as_object_mut().unwrap().remove("request_id");
        reponses.push((s, r));
    }
    for r in &reponses[1..] {
        assert_eq!(r, &reponses[0]);
    }
    assert_eq!(reponses[0].0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn reactivation_du_meme_appareil_idempotente_sans_consommation() {
    let e = etat().await;
    let cle = licence(&e, "ok").await;
    let a = Appareil::nouveau();
    let (s, r1) = activer(&e, &a, &cle, &email()).await;
    assert_eq!(s, StatusCode::CREATED);
    let (s, r2) = activer(&e, &a, &cle, &email()).await;
    assert_eq!(s, StatusCode::OK, "{r2}");
    assert_eq!(r2["reactivation"], true);
    assert_eq!(r2["organisation_id"], r1["organisation_id"]);
    assert_eq!(r2["appareil_id"], r1["appareil_id"]);
    assert!(r2.get("jetons").is_none(), "la réactivation n'ouvre pas de session");
    // Base locale supprimée ET clé d'appareil perdue = autre appareil : refusé.
    let autre = Appareil { paire: Ed25519KeyPair::from_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(), empreinte: a.empreinte };
    assert_eq!(activer(&e, &autre, &cle, &email()).await.0, StatusCode::CONFLICT);
}

#[tokio::test]
async fn l_activation_exige_la_preuve_de_la_cle_annoncee() {
    let e = etat().await;
    let cle = licence(&e, "ok").await;
    let (a, b) = (Appareil::nouveau(), Appareil::nouveau());
    let p = "/api/v1/licences/activer";
    // preuve absente
    let (s, r) = appel(&e, "POST", p, Some(a.activation(&cle, &email())), &[]).await;
    assert_eq!((s, r["code"].as_str()), (StatusCode::UNAUTHORIZED, Some("preuve_appareil_invalide")));
    // preuve signée par une autre clé que celle annoncée
    let (s, _) = appel(&e, "POST", p, Some(a.activation(&cle, &email())), &[("dpop", b.dpop("POST", p))]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    // preuve rejouée
    let preuve = a.dpop("POST", p);
    assert_eq!(appel(&e, "POST", p, Some(a.activation(&cle, &email())), &[("dpop", preuve.clone())]).await.0, StatusCode::CREATED);
    assert_eq!(appel(&e, "POST", p, Some(a.activation(&cle, &email())), &[("dpop", preuve)]).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn le_jeton_de_licence_est_signe_et_lie_a_l_appareil() {
    let e = etat().await;
    let cle = licence(&e, "ok").await;
    let a = Appareil::nouveau();
    let (_, r) = activer(&e, &a, &cle, &email()).await;
    let j: stardust_contrat::licence::ReclamationsLicence =
        crypto::verifier(r["jeton_licence"].as_str().unwrap(), &e.cfg.cle_licences, "licence+jwt").expect("signature valide");
    assert_eq!(j.jkt, crypto::jkt(a.paire.public_key().as_ref()));
    assert_eq!(j.modules, vec!["noyau", "module_a"]);
    assert_eq!(j.offre, "essai", "l'offre de la licence est signée dans le jeton");
    assert_eq!(j.organisation_id, r["organisation_id"].as_str().unwrap());
    // la clé des jetons d'accès ne le valide pas
    assert!(crypto::verifier::<Value>(r["jeton_licence"].as_str().unwrap(), &e.cfg.cle_jetons, "licence+jwt").is_none());
}

#[tokio::test]
async fn aucune_cle_en_clair_dans_la_base_ni_l_audit() {
    let e = etat().await;
    let cle_formatee = licence(&e, "ok").await;
    let canon = cle::normaliser(&cle_formatee).unwrap();
    activer(&e, &Appareil::nouveau(), &cle_formatee, &email()).await;
    activer(&e, &Appareil::nouveau(), &cle_formatee, &email()).await; // refus audité
    for motif in [&canon[..22], &cle_formatee[..17]] {
        let n: i64 = sqlx::query_scalar(
            "SELECT (SELECT count(*) FROM plateforme.audit WHERE detail::text LIKE '%' || $1 || '%')
                  + (SELECT count(*) FROM plateforme.licence WHERE cle_suffixe LIKE '%' || $1 || '%'
                                                             OR encode(cle_empreinte, 'escape') LIKE '%' || $1 || '%')",
        )
        .bind(motif)
        .fetch_one(&e.pool)
        .await
        .unwrap();
        assert_eq!(n, 0, "fragment de clé retrouvé en clair");
    }
}

// ------------------------------------------------------------------ 5.2 / 5.3

#[tokio::test]
async fn un_jeton_presente_par_un_autre_appareil_est_refuse() {
    let e = etat().await;
    let a = Appareil::nouveau();
    let (_, r) = activer(&e, &a, &licence(&e, "ok").await, &email()).await;
    let jeton = r["jetons"]["jeton_acces"].as_str().unwrap().to_string();
    let p = "/api/v1/sync/etat";
    assert_eq!(appel(&e, "GET", p, None, &d(&a, &jeton, "GET", p)).await.0, StatusCode::OK);
    let voleur = Appareil::nouveau();
    let (s, r) = appel(&e, "GET", p, None, &d(&voleur, &jeton, "GET", p)).await;
    assert_eq!((s, r["code"].as_str()), (StatusCode::UNAUTHORIZED, Some("preuve_appareil_invalide")));
    // sans preuve du tout
    assert_eq!(appel(&e, "GET", p, None, &[("authorization", format!("DPoP {jeton}"))]).await.0, StatusCode::UNAUTHORIZED);
    // jeton modifié
    let falsifie = format!("{}x", &jeton[..jeton.len() - 1]);
    assert_eq!(appel(&e, "GET", p, None, &d(&a, &falsifie, "GET", p)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn la_reutilisation_d_un_jeton_de_rafraichissement_revoque_la_session() {
    let e = etat().await;
    let a = Appareil::nouveau();
    let (_, r) = activer(&e, &a, &licence(&e, "ok").await, &email()).await;
    let r1 = r["jetons"]["jeton_rafraichissement"].as_str().unwrap().to_string();
    let p = "/api/v1/auth/rafraichir";
    let (s, r2) = appel(&e, "POST", p, Some(json!({ "jeton_rafraichissement": r1 })), &[]).await;
    assert_eq!(s, StatusCode::OK);
    // le nouveau jeton d'accès reste lié au même appareil
    let acces = r2["jeton_acces"].as_str().unwrap();
    let pe = "/api/v1/sync/etat";
    assert_eq!(appel(&e, "GET", pe, None, &d(&a, acces, "GET", pe)).await.0, StatusCode::OK);
    // rejouer r1 : refusé ET toute la session tombe (r2 compris)
    assert_eq!(appel(&e, "POST", p, Some(json!({ "jeton_rafraichissement": r1 })), &[]).await.0, StatusCode::UNAUTHORIZED);
    let r2b = r2["jeton_rafraichissement"].as_str().unwrap();
    assert_eq!(appel(&e, "POST", p, Some(json!({ "jeton_rafraichissement": r2b })), &[]).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(appel(&e, "GET", pe, None, &d(&a, acces, "GET", pe)).await.0, StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn connexion_verrouillage_progressif_et_message_unique() {
    let e = etat().await;
    let courriel = email();
    activer(&e, &Appareil::nouveau(), &licence(&e, "ok").await, &courriel).await;
    let p = "/api/v1/auth/connexion";
    let (s_inconnu, r_inconnu) = appel(&e, "POST", p, Some(json!({ "email": email(), "mot_de_passe": "x" })), &[]).await;
    let (s_faux, r_faux) = appel(&e, "POST", p, Some(json!({ "email": courriel, "mot_de_passe": "x" })), &[]).await;
    assert_eq!((s_inconnu, &r_inconnu["detail"]), (s_faux, &r_faux["detail"]), "pas d'énumération des comptes");
    // le bon mot de passe fonctionne avant le seuil
    let (s, _) = appel(&e, "POST", p, Some(json!({ "email": courriel, "mot_de_passe": "une phrase de passe longue 7" })), &[]).await;
    assert_eq!(s, StatusCode::OK);
    for _ in 0..5 {
        appel(&e, "POST", p, Some(json!({ "email": courriel, "mot_de_passe": "x" })), &[]).await;
    }
    let (s, r) = appel(&e, "POST", p, Some(json!({ "email": courriel, "mot_de_passe": "une phrase de passe longue 7" })), &[]).await;
    assert_eq!((s, r["code"].as_str()), (StatusCode::LOCKED, Some("compte_verrouille")));
}

#[tokio::test]
async fn un_champ_inconnu_est_refuse() {
    let e = etat().await;
    let corps = json!({ "email": "a@b.c", "mot_de_passe": "x", "organisation_id": "pirate" });
    let (s, r) = appel(&e, "POST", "/api/v1/auth/connexion", Some(corps), &[]).await;
    assert_eq!((s, r["code"].as_str()), (StatusCode::BAD_REQUEST, Some("requete_invalide")));
}

#[tokio::test]
async fn les_routes_d_administration_sont_invisibles_aux_organisations() {
    let e = etat().await;
    let (_, r) = activer(&e, &Appareil::nouveau(), &licence(&e, "ok").await, &email()).await;
    let jeton = r["jetons"]["jeton_acces"].as_str().unwrap();
    let corps = json!({ "offre": "x", "modules": ["noyau"], "appareils_max": 1, "duree_jours": 1 });
    let (s, _) = appel(&e, "POST", "/api/v1/admin/licences", Some(corps), &[("authorization", format!("Bearer {jeton}"))]).await;
    assert_eq!(s, StatusCode::NOT_FOUND);
}

// ------------------------------------------------------------------ 9

fn op(entite: &str, id: Uuid, connue: i64, donnees: Value) -> Value {
    json!({ "op_id": Uuid::now_v7().to_string(), "entite": entite, "entite_id": id.to_string(), "operation": "upsert",
            "row_version": 1, "version_serveur_connue": connue, "donnees": donnees, "cree_le": "2026-12-11T00:00:00Z" })
}

async fn pousser(e: &Arc<Etat>, jeton: &str, app: &Appareil, ops: Vec<Value>) -> (StatusCode, Value) {
    let pp = "/api/v1/sync/pousser";
    appel(e, "POST", pp, Some(json!({ "protocole": 1, "operations": ops })), &d(app, jeton, "POST", pp)).await
}

#[tokio::test]
async fn synchronisation_idempotente_ordonnee_et_cloisonnee() {
    let e = etat().await;
    let (a, b) = (Appareil::nouveau(), Appareil::nouveau());
    let (_, ra) = activer(&e, &a, &licence(&e, "ok").await, &email()).await;
    let (_, rb) = activer(&e, &b, &licence(&e, "ok").await, &email()).await;
    let ja = ra["jetons"]["jeton_acces"].as_str().unwrap().to_string();
    let jb = rb["jetons"]["jeton_acces"].as_str().unwrap().to_string();
    let org_a = ra["organisation_id"].as_str().unwrap();

    let id = Uuid::now_v7();
    let o1 = op("essai.saisie", id, 0, json!({ "valeur": 12, "id_etablissement": org_a }));
    let (s, r) = pousser(&e, &ja, &a, vec![o1.clone()]).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["resultats"][0]["statut"], "applique");
    let v1 = r["resultats"][0]["version_serveur"].as_i64().unwrap();
    // renvoi après coupure : absorbé par l'idempotence
    let (_, r) = pousser(&e, &ja, &a, vec![o1]).await;
    assert_eq!(r["resultats"][0]["statut"], "deja_applique");
    // version connue périmée : conflit remonté, jamais résolu en silence
    let (_, r) = pousser(&e, &ja, &a, vec![op("essai.saisie", id, 0, json!({ "valeur": 13 }))]).await;
    assert_eq!(r["resultats"][0]["statut"], "conflit");
    assert_eq!(r["resultats"][0]["donnees_serveur"]["valeur"], 12);
    assert_eq!(r["resultats"][0]["regle"], "local_gagne");
    // version connue à jour : appliquée
    let (_, r) = pousser(&e, &ja, &a, vec![op("essai.saisie", id, v1, json!({ "valeur": 14 }))]).await;
    assert_eq!(r["resultats"][0]["statut"], "applique");
    // entité non déclarée, donnée d'une autre organisation
    let (_, r) = pousser(&e, &ja, &a, vec![
        op("essai.inconnue", Uuid::now_v7(), 0, json!({})),
        op("essai.saisie", Uuid::now_v7(), 0, json!({ "id_etablissement": rb["organisation_id"] })),
    ]).await;
    assert_eq!(r["resultats"][0]["code"], "entite_inconnue");
    assert_eq!(r["resultats"][1]["code"], "organisation_incoherente");

    // tirage : A voit sa donnée à jour ; B ne voit rien de A
    let pt = "/api/v1/sync/tirer?depuis=0";
    let (_, r) = appel(&e, "GET", pt, None, &d(&a, &ja, "GET", pt)).await;
    assert_eq!(r["elements"].as_array().unwrap().len(), 1, "{r}");
    assert_eq!(r["elements"][0]["donnees"]["valeur"], 14);
    let (_, r) = appel(&e, "GET", pt, None, &d(&b, &jb, "GET", pt)).await;
    assert_eq!(r["elements"].as_array().unwrap().len(), 0, "fuite entre organisations");
    // le jeton de A présenté depuis l'appareil de B : refusé
    assert_eq!(pousser(&e, &ja, &b, vec![]).await.0, StatusCode::UNAUTHORIZED);
}

/// D-18 : une valeur sensible n'est jamais gardée en clair par le serveur ;
/// le poste la retrouve intacte (descente, amorçage, conflit) ; chaque
/// organisation a sa propre clé de données, chiffrée par la KEK.
#[tokio::test]
async fn les_valeurs_sensibles_sont_scellees_au_repos_et_rendues_au_poste() {
    use base64::Engine as _;
    let b64 = |t: &str| base64::engine::general_purpose::STANDARD.encode(t);
    let e = etat().await;
    let (a, b) = (Appareil::nouveau(), Appareil::nouveau());
    let (_, ra) = activer(&e, &a, &licence(&e, "ok").await, &email()).await;
    let (_, rb) = activer(&e, &b, &licence(&e, "ok").await, &email()).await;
    let (ja, jb) = (ra["jetons"]["jeton_acces"].as_str().unwrap().to_string(), rb["jetons"]["jeton_acces"].as_str().unwrap().to_string());
    let (org_a, org_b) = (ra["organisation_id"].as_str().unwrap().to_string(), rb["organisation_id"].as_str().unwrap().to_string());

    let clair = "ada.lovelace@exemple.org";
    let id = Uuid::now_v7();
    let donnees = json!({ "nom": "Ada", "courriel": { "$sensible": b64(clair) }, "photo": { "$octets": "AAEC" } });
    let (_, r) = pousser(&e, &ja, &a, vec![op("essai.saisie", id, 0, donnees.clone())]).await;
    assert_eq!(r["resultats"][0]["statut"], "applique", "{r}");
    let v1 = r["resultats"][0]["version_serveur"].as_i64().unwrap();
    pousser(&e, &jb, &b, vec![op("essai.saisie", Uuid::now_v7(), 0, json!({ "x": { "$sensible": b64("autre") } }))]).await;

    // Au repos : ni le clair ni son base64 ; une clé de données par organisation.
    let brut = |org: String, requete: &'static str| {
        let pool = e.pool.clone();
        async move {
            let mut tx = pool.begin().await.unwrap();
            sqlx::query("SELECT set_config('djecore.organisation_id', $1, true)").bind(&org).execute(&mut *tx).await.unwrap();
            let v: Vec<u8> = sqlx::query_scalar(requete).fetch_one(&mut *tx).await.unwrap();
            v
        }
    };
    let au_repos = String::from_utf8(brut(org_a.clone(), "SELECT convert_to(donnees::text, 'UTF8') FROM sync.donnees LIMIT 1").await).unwrap();
    assert!(au_repos.contains("$scelle") && !au_repos.contains("$sensible"), "{au_repos}");
    assert!(!au_repos.contains(clair) && !au_repos.contains(&b64(clair)), "valeur sensible en clair au repos");
    assert!(au_repos.contains("AAEC"), "les octets ordinaires restent tels quels");
    let (dek_a, dek_b) = (brut(org_a.clone(), "SELECT dek_chiffree FROM sync.cle_organisation").await, brut(org_b, "SELECT dek_chiffree FROM sync.cle_organisation").await);
    assert_eq!(dek_a.len(), 60);
    assert_ne!(dek_a, dek_b);
    assert!(!dek_a.windows(32).any(|w| w == e.cfg.cle_kek.as_slice()), "la KEK n'est jamais en base");

    // Descente et amorçage : la valeur revient intacte, `$scelle` ne sort jamais.
    let pt = "/api/v1/sync/tirer?depuis=0";
    let (_, r) = appel(&e, "GET", pt, None, &d(&a, &ja, "GET", pt)).await;
    assert_eq!(r["elements"][0]["donnees"], donnees, "{r}");
    let pa = "/api/v1/sync/amorcage?entite=essai.saisie";
    let (_, r) = appel(&e, "GET", pa, None, &d(&a, &ja, "GET", pa)).await;
    assert_eq!(r["elements"][0]["donnees"], donnees, "{r}");
    assert!(!r.to_string().contains("$scelle"));

    // Conflit : les données du serveur reviennent ouvertes.
    let (_, r) = pousser(&e, &ja, &a, vec![op("essai.saisie", id, 0, json!({ "nom": "Autre" }))]).await;
    assert_eq!(r["resultats"][0]["statut"], "conflit");
    assert_eq!(r["resultats"][0]["donnees_serveur"], donnees);
    // Suppression : le dernier état, scellé, est conservé et toujours lisible.
    let mut sup = op("essai.saisie", id, v1, json!({}));
    sup["operation"] = json!("suppression");
    let (_, r) = pousser(&e, &ja, &a, vec![sup]).await;
    assert_eq!(r["resultats"][0]["statut"], "applique", "{r}");
    let (_, r) = appel(&e, "GET", pt, None, &d(&a, &ja, "GET", pt)).await;
    assert_eq!(r["elements"][0]["donnees"], donnees);
    assert_eq!(r["elements"][0]["supprime"], true);
}

// ------------------------------------------------------------------ 5.1 / 5.6

async fn admin_plateforme(e: &Etat) -> (String, Vec<u8>) {
    let courriel = email();
    let secret = crypto::aleatoire::<20>().to_vec();
    let hache = stardust_server::v1::auth::hacher("une phrase de passe longue 7".into()).await.unwrap();
    sqlx::query("INSERT INTO plateforme.personne (id, typ, email, hache_mdp, nom, totp_secret_chiffre) VALUES ($1, 'plateforme', $2, $3, 'Agence', $4)")
        .bind(Uuid::now_v7()).bind(&courriel).bind(hache).bind(crypto::chiffrer(&e.cfg.cle_chiffrement, &secret))
        .execute(&e.pool).await.unwrap();
    (courriel, secret)
}

fn code(secret: &[u8], decalage: i64) -> String {
    let pas = chrono::Utc::now().timestamp() / crypto::PAS_TOTP + decalage;
    format!("{:06}", crypto::code_totp(secret, pas as u64))
}

#[tokio::test]
async fn la_plateforme_exige_un_second_facteur_non_rejouable() {
    let e = etat().await;
    let (courriel, secret) = admin_plateforme(&e).await;
    let p = "/api/v1/auth/connexion";
    let (s, r) = appel(&e, "POST", p, Some(json!({ "email": courriel, "mot_de_passe": "une phrase de passe longue 7" })), &[]).await;
    assert_eq!(s, StatusCode::ACCEPTED, "le mot de passe seul ne donne pas de jetons : {r}");
    assert!(r.get("jeton_acces").is_none());
    let defi = r["defi"].as_str().unwrap().to_string();
    // mauvais code
    let (s, _) = appel(&e, "POST", "/api/v1/auth/2fa", Some(json!({ "defi": defi, "code": "000000" })), &[]).await;
    assert_eq!(s, StatusCode::UNAUTHORIZED);
    // bon code
    let c = code(&secret, 0);
    let (s, r) = appel(&e, "POST", "/api/v1/auth/2fa", Some(json!({ "defi": defi, "code": c })), &[]).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let jeton = r["jeton_acces"].as_str().unwrap().to_string();
    // défi rejoué, et même code rejoué avec un nouveau défi : refusés
    assert_eq!(appel(&e, "POST", "/api/v1/auth/2fa", Some(json!({ "defi": defi, "code": c })), &[]).await.0, StatusCode::UNAUTHORIZED);
    let (_, r) = appel(&e, "POST", p, Some(json!({ "email": courriel, "mot_de_passe": "une phrase de passe longue 7" })), &[]).await;
    let defi2 = r["defi"].as_str().unwrap();
    assert_eq!(appel(&e, "POST", "/api/v1/auth/2fa", Some(json!({ "defi": defi2, "code": c })), &[]).await.0, StatusCode::UNAUTHORIZED);
    // le jeton obtenu permet de créer une licence ; la clé n'est rendue qu'une fois
    let corps = json!({ "offre": "essai", "modules": ["noyau"], "appareils_max": 2, "duree_jours": 30 });
    let (s, r) = appel(&e, "POST", "/api/v1/admin/licences", Some(corps), &[("authorization", format!("Bearer {jeton}"))]).await;
    assert_eq!(s, StatusCode::CREATED, "{r}");
    let cle_creee = r["cle"].as_str().unwrap();
    assert!(cle::normaliser(cle_creee).is_some());
    assert_eq!(activer(&e, &Appareil::nouveau(), cle_creee, &email()).await.0, StatusCode::CREATED);
}

#[tokio::test]
async fn un_administrateur_plateforme_ne_peut_exister_sans_second_facteur() {
    let e = etat().await;
    let r = sqlx::query("INSERT INTO plateforme.personne (id, typ, email, hache_mdp, nom) VALUES ($1, 'plateforme', $2, 'x', 'x')")
        .bind(Uuid::now_v7()).bind(email()).execute(&e.pool).await;
    assert!(r.is_err(), "contrainte plateforme_exige_2fa");
}

#[tokio::test]
async fn limitation_de_debit_connexion_et_activation() {
    let e = etat_avec(Limites::production()).await;
    let courriel = email();
    let p = "/api/v1/auth/connexion";
    let mut statuts = Vec::new();
    for _ in 0..6 {
        statuts.push(appel(&e, "POST", p, Some(json!({ "email": courriel, "mot_de_passe": "x" })), &[]).await.0);
    }
    assert_eq!(statuts[5], StatusCode::TOO_MANY_REQUESTS, "{statuts:?}");
    // activation : 5 par heure et par adresse
    let mut statuts = Vec::new();
    for _ in 0..6 {
        statuts.push(activer(&e, &Appareil::nouveau(), "pas-une-cle", &email()).await.0);
    }
    assert_eq!(statuts[..5].iter().filter(|s| **s == StatusCode::CONFLICT).count(), 5);
    assert_eq!(statuts[5], StatusCode::TOO_MANY_REQUESTS);
}

// ------------------------------------------------------------------ permissions, postes, offres

use stardust_server::v1::permission::{a_permission, Portee};

/// Crée dans `org` un compte (mot de passe connu) ; avec `role` = Some(permissions), lui
/// attribue un rôle portant ces permissions sur la portée donnée.
/// Rôle à attribuer : permissions, portée, identifiant de portée.
type RoleEssai<'a> = (&'a [(&'a str, &'a str)], &'a str, Option<Uuid>);

async fn compte(e: &Etat, org: &str, role: Option<RoleEssai<'_>>) -> (Uuid, String) {
    let org = Uuid::parse_str(org).unwrap();
    let (id, courriel) = (Uuid::now_v7(), email());
    let hache = stardust_server::v1::auth::hacher("une phrase de passe longue 7".into()).await.unwrap();
    let mut tx = e.pool.begin().await.unwrap();
    sqlx::query("SELECT set_config('djecore.organisation_id', $1, true)").bind(org.to_string()).execute(&mut *tx).await.unwrap();
    sqlx::query("INSERT INTO plateforme.personne (id, organisation_id, typ, email, hache_mdp, nom) VALUES ($1, $2, 'utilisateur', $3, $4, 'X')")
        .bind(id).bind(org).bind(&courriel).bind(hache).execute(&mut *tx).await.unwrap();
    if let Some((permissions, portee, portee_id)) = role {
        let r = Uuid::now_v7();
        sqlx::query("INSERT INTO noyau.role (id, organisation_id, nom) VALUES ($1, $2, $3)")
            .bind(r).bind(org).bind(r.to_string()).execute(&mut *tx).await.unwrap();
        for (m, a) in permissions {
            sqlx::query("INSERT INTO noyau.role_permission VALUES ($1, $2, $3, $4)")
                .bind(r).bind(org).bind(m).bind(a).execute(&mut *tx).await.unwrap();
        }
        sqlx::query("INSERT INTO noyau.attribution (id, organisation_id, personne_id, role_id, portee, portee_id) VALUES ($1, $2, $3, $4, $5, $6)")
            .bind(Uuid::now_v7()).bind(org).bind(id).bind(r).bind(portee).bind(portee_id).execute(&mut *tx).await.unwrap();
    }
    tx.commit().await.unwrap();
    (id, courriel)
}

async fn connecter(e: &Arc<Etat>, courriel: &str) -> (StatusCode, Value) {
    appel(e, "POST", "/api/v1/auth/connexion", Some(json!({ "email": courriel, "mot_de_passe": "une phrase de passe longue 7" })), &[]).await
}

#[tokio::test]
async fn un_compte_sans_role_ne_se_connecte_pas_et_sans_permission_est_refuse() {
    let e = etat().await;
    let (_, r) = activer(&e, &Appareil::nouveau(), &licence(&e, "ok").await, &email()).await;
    let org = r["organisation_id"].as_str().unwrap();
    let (_, sans_role) = compte(&e, org, None).await;
    assert_eq!(connecter(&e, &sans_role).await.0, StatusCode::UNAUTHORIZED);
    let (_, lecteur) = compte(&e, org, Some((&[], "organisation", None))).await;
    let (s, r) = connecter(&e, &lecteur).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let jeton = r["jeton_acces"].as_str().unwrap();
    let n = Appareil::nouveau();
    let p = "/api/v1/appareils/enroler";
    let corps = json!({ "cle_publique": crypto::b64(n.paire.public_key().as_ref()), "empreinte_materielle": crypto::b64(&n.empreinte), "nom": "P" });
    let (s, r) = appel(&e, "POST", p, Some(corps), &[("authorization", format!("Bearer {jeton}")), ("dpop", n.dpop("POST", p))]).await;
    assert_eq!((s, r["code"].as_str()), (StatusCode::FORBIDDEN, Some("permission_refusee")));
}

#[tokio::test]
async fn une_permission_sur_une_unite_ne_vaut_que_pour_elle() {
    let e = etat().await;
    let (_, r) = activer(&e, &Appareil::nouveau(), &licence(&e, "ok").await, &email()).await;
    let org = r["organisation_id"].as_str().unwrap();
    let (u, v) = (Uuid::now_v7(), Uuid::now_v7());
    let (personne, _) = compte(&e, org, Some((&[("noyau.appareils", "enroler")], "unite", Some(u)))).await;
    let org = Uuid::parse_str(org).unwrap();
    let mut tx = e.pool.begin().await.unwrap();
    assert!(a_permission(&mut tx, &e.cfg.registre, org, personne, "noyau.appareils", "enroler", Portee::Unite(u)).await.unwrap());
    assert!(!a_permission(&mut tx, &e.cfg.registre, org, personne, "noyau.appareils", "enroler", Portee::Unite(v)).await.unwrap());
    assert!(!a_permission(&mut tx, &e.cfg.registre, org, personne, "noyau.appareils", "enroler", Portee::Organisation).await.unwrap());
    assert!(!a_permission(&mut tx, &e.cfg.registre, org, personne, "noyau.appareils", "revoquer", Portee::Unite(u)).await.unwrap());
    // une permission non déclarée est une erreur, pas un refus silencieux
    assert!(a_permission(&mut tx, &e.cfg.registre, org, personne, "noyau.appareils", "pirater", Portee::Unite(u)).await.is_err());
    // la permission d'une autre organisation n'existe pas pour celle-ci
    assert!(!a_permission(&mut tx, &e.cfg.registre, Uuid::now_v7(), personne, "noyau.appareils", "enroler", Portee::Unite(u)).await.unwrap());
}

#[tokio::test]
async fn enrolement_dans_la_limite_puis_revocation() {
    let e = etat().await;
    let a = Appareil::nouveau();
    let (_, r) = activer(&e, &a, &licence(&e, "ok").await, &email()).await; // offre : 3 postes
    let jeton = r["jetons"]["jeton_acces"].as_str().unwrap().to_string();
    let (_, moi) = appel(&e, "GET", "/api/v1/auth/moi", None, &[("authorization", format!("Bearer {jeton}"))]).await;
    assert!(moi["permissions"].as_array().unwrap().iter().any(|p| p == "noyau.appareils:enroler"), "{moi}");
    let p = "/api/v1/appareils/enroler";
    let enroler = |n: &Appareil| {
        let corps = json!({ "cle_publique": crypto::b64(n.paire.public_key().as_ref()), "empreinte_materielle": crypto::b64(&n.empreinte), "nom": "P" });
        let h = vec![("authorization", format!("Bearer {jeton}")), ("dpop", n.dpop("POST", p))];
        let e = e.clone();
        async move { appel(&e, "POST", p, Some(corps), &h).await }
    };
    let (b, c, d4) = (Appareil::nouveau(), Appareil::nouveau(), Appareil::nouveau());
    let (s, rb) = enroler(&b).await;
    assert_eq!(s, StatusCode::CREATED, "{rb}");
    assert_eq!(enroler(&b).await.0, StatusCode::OK, "même poste : idempotent");
    assert_eq!(enroler(&c).await.0, StatusCode::CREATED);
    let (s, r) = enroler(&d4).await;
    assert_eq!((s, r["code"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("validation")), "plafond de 3 postes");

    // liste de révocation : série 0, signée
    let pr = "/api/v1/licences/revocations";
    let (_, r) = appel(&e, "GET", pr, None, &d(&a, &jeton, "GET", pr)).await;
    let l0: stardust_contrat::licence::ListeRevocations = crypto::verifier(r["liste"].as_str().unwrap(), &e.cfg.cle_licences, "revocations+jwt").unwrap();
    assert_eq!(l0.serie, 0);

    // une autre organisation ne peut pas révoquer ce poste (404, pas 403)
    let (_, autre) = activer(&e, &Appareil::nouveau(), &licence(&e, "ok").await, &email()).await;
    let ja = autre["jetons"]["jeton_acces"].as_str().unwrap();
    let chemin = format!("/api/v1/appareils/{}", rb["appareil_id"].as_str().unwrap());
    assert_eq!(appel(&e, "DELETE", &chemin, None, &[("authorization", format!("Bearer {ja}"))]).await.0, StatusCode::NOT_FOUND);
    // l'organisation le révoque ; la place se libère ; la série augmente
    assert_eq!(appel(&e, "DELETE", &chemin, None, &[("authorization", format!("Bearer {jeton}"))]).await.0, StatusCode::NO_CONTENT);
    assert_eq!(appel(&e, "DELETE", &chemin, None, &[("authorization", format!("Bearer {jeton}"))]).await.0, StatusCode::NOT_FOUND);
    assert_eq!(enroler(&d4).await.0, StatusCode::CREATED);
    let (_, r) = appel(&e, "GET", pr, None, &d(&a, &jeton, "GET", pr)).await;
    let l1: stardust_contrat::licence::ListeRevocations = crypto::verifier(r["liste"].as_str().unwrap(), &e.cfg.cle_licences, "revocations+jwt").unwrap();
    assert_eq!(l1.serie, 1);
    assert_eq!(l1.appareils, vec![rb["appareil_id"].as_str().unwrap().to_string()]);

    // statut signé (8.5), sur la seule preuve du poste : le poste révoqué
    // l'apprend sans session ; un poste actif aussi ; une clé inconnue, non.
    let ps = "/api/v1/appareils/statut";
    let statut = |n: &Appareil| {
        let h = vec![("dpop", n.dpop("POST", ps))];
        let e = e.clone();
        async move { appel(&e, "POST", ps, None, &h).await }
    };
    let lire = |r: &Value| -> stardust_contrat::licence::StatutAppareil {
        crypto::verifier(r["statut"].as_str().unwrap(), &e.cfg.cle_licences, stardust_contrat::licence::TYP_STATUT_APPAREIL).unwrap()
    };
    let (s, r) = statut(&b).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let sb = lire(&r);
    assert!(sb.revoque, "{sb:?}");
    assert_eq!(sb.appareil_id, rb["appareil_id"].as_str().unwrap());
    let (_, r) = statut(&c).await;
    assert!(!lire(&r).revoque, "poste actif");
    assert_eq!(statut(&Appareil::nouveau()).await.0, StatusCode::NOT_FOUND, "clé inconnue");
    assert_eq!(appel(&e, "POST", ps, None, &[]).await.1["code"], "preuve_appareil_invalide", "sans preuve");

    // révoquer le poste de l'administrateur coupe son accès à la requête suivante
    let chemin_a = format!("/api/v1/appareils/{}", r_appareil(&e, &a).await);
    assert_eq!(appel(&e, "DELETE", &chemin_a, None, &[("authorization", format!("Bearer {jeton}"))]).await.0, StatusCode::NO_CONTENT);
    assert_eq!(appel(&e, "GET", "/api/v1/sync/etat", None, &d(&a, &jeton, "GET", "/api/v1/sync/etat")).await.0, StatusCode::UNAUTHORIZED);
}

/// A3 (2026-12-12) : un PC qui a perdu son trousseau (nouvelle clé
/// d'appareil, même empreinte matérielle) est refusé tant que son ancien
/// poste est actif, puis accepté une fois l'ancien poste révoqué. Avant, la
/// contrainte d'unicité comptait aussi les postes révoqués : la machine était
/// bloquée pour toujours.
#[tokio::test]
async fn une_machine_dont_le_poste_est_revoque_peut_etre_enrolee_a_nouveau() {
    let e = etat().await;
    let a = Appareil::nouveau();
    let (_, r) = activer(&e, &a, &licence(&e, "ok").await, &email()).await; // offre : 3 postes
    let jeton = r["jetons"]["jeton_acces"].as_str().unwrap().to_string();
    let p = "/api/v1/appareils/enroler";
    let enroler = |n: &Appareil| {
        let corps = json!({ "cle_publique": crypto::b64(n.paire.public_key().as_ref()), "empreinte_materielle": crypto::b64(&n.empreinte), "nom": "P" });
        let h = vec![("authorization", format!("Bearer {jeton}")), ("dpop", n.dpop("POST", p))];
        let e = e.clone();
        async move { appel(&e, "POST", p, Some(corps), &h).await }
    };
    let ancien = Appareil::nouveau();
    let (s, ra) = enroler(&ancien).await;
    assert_eq!(s, StatusCode::CREATED, "{ra}");
    // Même machine, trousseau perdu : nouvelle clé, même empreinte.
    let meme_machine = Appareil { paire: Ed25519KeyPair::from_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(), empreinte: ancien.empreinte };
    let (s, r) = enroler(&meme_machine).await;
    assert_eq!((s, r["code"].as_str()), (StatusCode::UNPROCESSABLE_ENTITY, Some("validation")), "ancien poste encore actif : {r}");
    let chemin = format!("/api/v1/appareils/{}", ra["appareil_id"].as_str().unwrap());
    assert_eq!(appel(&e, "DELETE", &chemin, None, &[("authorization", format!("Bearer {jeton}"))]).await.0, StatusCode::NO_CONTENT);
    let (s, r) = enroler(&meme_machine).await;
    assert_eq!(s, StatusCode::CREATED, "ancien poste révoqué : la machine est enrôlée à nouveau ({r})");
    // Une troisième clé sur la même machine : refusée, le poste ré-enrôlé est actif.
    let troisieme = Appareil { paire: Ed25519KeyPair::from_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(), empreinte: ancien.empreinte };
    assert_eq!(enroler(&troisieme).await.0, StatusCode::UNPROCESSABLE_ENTITY, "un seul poste actif par machine et par licence");
}

/// `GET /appareils` : les postes de SON organisation seulement, actifs
/// d'abord, sans clé ni empreinte ; ouvert à qui peut enrôler ou retirer.
#[tokio::test]
async fn liste_des_postes_de_son_organisation_seulement() {
    let e = etat().await;
    let a = Appareil::nouveau();
    let (_, r) = activer(&e, &a, &licence(&e, "ok").await, &email()).await; // offre : 3 postes
    let org = r["organisation_id"].as_str().unwrap().to_string();
    let jeton = r["jetons"]["jeton_acces"].as_str().unwrap().to_string();
    let p = "/api/v1/appareils/enroler";
    let mut ids = Vec::new();
    for (n, nom) in [(Appareil::nouveau(), "Secrétariat"), (Appareil::nouveau(), "Comptabilité")] {
        let corps = json!({ "cle_publique": crypto::b64(n.paire.public_key().as_ref()), "empreinte_materielle": crypto::b64(&n.empreinte), "nom": nom });
        let (s, r) = appel(&e, "POST", p, Some(corps), &[("authorization", format!("Bearer {jeton}")), ("dpop", n.dpop("POST", p))]).await;
        assert_eq!(s, StatusCode::CREATED, "{r}");
        ids.push(r["appareil_id"].as_str().unwrap().to_string());
    }
    let retire = format!("/api/v1/appareils/{}", ids[0]);
    assert_eq!(appel(&e, "DELETE", &retire, None, &[("authorization", format!("Bearer {jeton}"))]).await.0, StatusCode::NO_CONTENT);

    let liste = "/api/v1/appareils";
    let (s, r) = appel(&e, "GET", liste, None, &[("authorization", format!("Bearer {jeton}"))]).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let l: stardust_contrat::licence::ListePostes = serde_json::from_value(r.clone()).unwrap();
    assert_eq!((l.actifs, l.appareils_max), (2, Some(3)), "le poste retiré libère sa place");
    assert_eq!(l.elements.len(), 3);
    assert!(l.elements[..2].iter().all(|x| x.revoque_le.is_none()), "actifs d'abord : {r}");
    assert_eq!((l.elements[2].appareil_id.as_str(), l.elements[2].nom.as_str()), (ids[0].as_str(), "Secrétariat"));
    assert!(l.elements[2].revoque_le.is_some());
    for poste in r["elements"].as_array().unwrap() {
        let mut champs: Vec<&str> = poste.as_object().unwrap().keys().map(String::as_str).collect();
        champs.sort();
        assert_eq!(champs, ["appareil_id", "enrole_le", "nom", "revoque_le"], "ni clé ni empreinte");
    }

    // Une autre organisation ne voit que son propre poste.
    let (_, autre) = activer(&e, &Appareil::nouveau(), &licence(&e, "ok").await, &email()).await;
    let ja = autre["jetons"]["jeton_acces"].as_str().unwrap();
    let (_, r) = appel(&e, "GET", liste, None, &[("authorization", format!("Bearer {ja}"))]).await;
    let la: stardust_contrat::licence::ListePostes = serde_json::from_value(r).unwrap();
    assert_eq!(la.elements.len(), 1);
    let id_a = r_appareil(&e, &a).await.to_string();
    assert!(la.elements.iter().all(|x| !ids.contains(&x.appareil_id) && x.appareil_id != id_a));

    // Qui peut seulement enrôler voit la liste ; sans permission de postes : 403 ; sans jeton : 401.
    let (_, enroleur) = compte(&e, &org, Some((&[("noyau.appareils", "enroler")], "organisation", None))).await;
    let (_, r) = connecter(&e, &enroleur).await;
    let je = r["jeton_acces"].as_str().unwrap();
    assert_eq!(appel(&e, "GET", liste, None, &[("authorization", format!("Bearer {je}"))]).await.0, StatusCode::OK);
    let (_, lecteur) = compte(&e, &org, Some((&[], "organisation", None))).await;
    let (_, r) = connecter(&e, &lecteur).await;
    let jl = r["jeton_acces"].as_str().unwrap();
    let (s, r) = appel(&e, "GET", liste, None, &[("authorization", format!("Bearer {jl}"))]).await;
    assert_eq!((s, r["code"].as_str()), (StatusCode::FORBIDDEN, Some("permission_refusee")));
    assert_eq!(appel(&e, "GET", liste, None, &[]).await.0, StatusCode::UNAUTHORIZED);
}

async fn r_appareil(e: &Etat, a: &Appareil) -> Uuid {
    sqlx::query_scalar("SELECT id FROM plateforme.appareil WHERE jkt = $1")
        .bind(crypto::jkt(a.paire.public_key().as_ref())).fetch_one(&e.pool).await.unwrap()
}

#[tokio::test]
async fn seules_les_offres_publiques_sont_listees() {
    let e = etat().await;
    let (publique, privee) = (format!("p{}", &Uuid::now_v7().simple().to_string()[..20]), format!("x{}", &Uuid::now_v7().simple().to_string()[..20]));
    for (code, vis) in [(&publique, true), (&privee, false)] {
        sqlx::query("INSERT INTO plateforme.offre VALUES ($1, 'Offre', ARRAY['noyau'], 2, 125000.00, 'XAF', $2)")
            .bind(code).bind(vis).execute(&e.pool).await.unwrap();
    }
    let (s, r) = appel(&e, "GET", "/api/v1/offres/publiques", None, &[]).await;
    assert_eq!(s, StatusCode::OK);
    let codes: Vec<&str> = r["elements"].as_array().unwrap().iter().map(|o| o["code"].as_str().unwrap()).collect();
    assert!(codes.contains(&publique.as_str()) && !codes.contains(&privee.as_str()));
    let o = r["elements"].as_array().unwrap().iter().find(|o| o["code"] == publique.as_str()).unwrap();
    assert_eq!(o["prix"], json!({ "valeur": "125000.00", "devise": "XAF" }));
}

// ------------------------------------------------------------------ 7.2

#[tokio::test]
async fn recuperation_de_compte_complete_et_sure() {
    let expediteur = Arc::new(ExpediteurMemoire::default());
    let base = etat().await;
    let e = Etat::new(base.pool.clone(), Config {
        url_publique: URL.into(),
        cle_jetons: Signataire::depuis_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(),
        cle_licences: Signataire::depuis_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(),
        cle_hmac_licences: crypto::aleatoire::<32>().to_vec(),
        cle_chiffrement: crypto::aleatoire::<32>().to_vec(),
        cle_kek: crypto::aleatoire::<32>().to_vec(),
        limites: Limites::default(),
        expediteur: expediteur.clone(),
        registre: Registre::default(),
        dossier_fichiers: std::env::temp_dir().join("stardust-v1-essais"),
    });
    let courriel = email();
    let (_, r) = activer(&e, &Appareil::nouveau(), &licence(&e, "ok").await, &courriel).await;
    let rafraichissement = r["jetons"]["jeton_rafraichissement"].as_str().unwrap().to_string();

    // même réponse, compte existant ou non ; un seul code envoyé
    let (s1, _) = appel(&e, "POST", "/api/v1/recuperation/demarrer", Some(json!({ "email": courriel })), &[]).await;
    let (s2, _) = appel(&e, "POST", "/api/v1/recuperation/demarrer", Some(json!({ "email": email() })), &[]).await;
    assert_eq!((s1, s2), (StatusCode::ACCEPTED, StatusCode::ACCEPTED));
    let code = { let v = expediteur.0.lock().unwrap(); assert_eq!(v.len(), 1); v[0].1.clone() };

    // mauvais code puis bon code
    let pv = "/api/v1/recuperation/verifier";
    assert_eq!(appel(&e, "POST", pv, Some(json!({ "email": courriel, "code": "999999x" })), &[]).await.0, StatusCode::UNAUTHORIZED);
    let (s, r) = appel(&e, "POST", pv, Some(json!({ "email": courriel, "code": code })), &[]).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    let jeton = r["jeton_recuperation"].as_str().unwrap().to_string();
    // le code ne sert qu'une fois
    assert_eq!(appel(&e, "POST", pv, Some(json!({ "email": courriel, "code": code })), &[]).await.0, StatusCode::UNAUTHORIZED);

    let pt = "/api/v1/recuperation/terminer";
    let (s, _) = appel(&e, "POST", pt, Some(json!({ "jeton_recuperation": jeton, "nouveau_mot_de_passe": "court" })), &[]).await;
    assert_eq!(s, StatusCode::UNPROCESSABLE_ENTITY);
    let nouveau = "un tout nouveau mot de passe 7";
    assert_eq!(appel(&e, "POST", pt, Some(json!({ "jeton_recuperation": jeton, "nouveau_mot_de_passe": nouveau })), &[]).await.0, StatusCode::NO_CONTENT);
    assert_eq!(appel(&e, "POST", pt, Some(json!({ "jeton_recuperation": jeton, "nouveau_mot_de_passe": nouveau })), &[]).await.0, StatusCode::UNAUTHORIZED, "jeton à usage unique");
    // anciennes sessions révoquées ; nouveau mot de passe actif, ancien refusé
    assert_eq!(appel(&e, "POST", "/api/v1/auth/rafraichir", Some(json!({ "jeton_rafraichissement": rafraichissement })), &[]).await.0, StatusCode::UNAUTHORIZED);
    assert_eq!(connecter(&e, &courriel).await.0, StatusCode::UNAUTHORIZED);
    let (s, _) = appel(&e, "POST", "/api/v1/auth/connexion", Some(json!({ "email": courriel, "mot_de_passe": nouveau })), &[]).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn un_compte_plateforme_ne_peut_pas_etre_recupere() {
    let expediteur = Arc::new(ExpediteurMemoire::default());
    let base = etat().await;
    let e = Etat::new(base.pool.clone(), Config {
        url_publique: URL.into(),
        cle_jetons: Signataire::depuis_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(),
        cle_licences: Signataire::depuis_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap(),
        cle_hmac_licences: crypto::aleatoire::<32>().to_vec(),
        cle_chiffrement: base.cfg.cle_chiffrement.clone(),
        cle_kek: base.cfg.cle_kek.clone(),
        limites: Limites::default(),
        expediteur: expediteur.clone(),
        registre: Registre::default(),
        dossier_fichiers: std::env::temp_dir().join("stardust-v1-essais"),
    });
    let (courriel, _) = admin_plateforme(&e).await;
    assert_eq!(appel(&e, "POST", "/api/v1/recuperation/demarrer", Some(json!({ "email": courriel })), &[]).await.0, StatusCode::ACCEPTED);
    assert!(expediteur.0.lock().unwrap().is_empty(), "aucun code pour un compte plateforme");
}

// ------------------------------------------------------------------ 9 (suite)

/// Compte de l'organisation connecté depuis le poste `a` (jeton lié au poste).
async fn compte_sur_poste(e: &Arc<Etat>, org: &str, a: &Appareil, permissions: &[(&str, &str)]) -> String {
    let (_, courriel) = compte(e, org, Some((permissions, "organisation", None))).await;
    let p = "/api/v1/auth/connexion";
    let (s, r) = appel(e, "POST", p, Some(json!({ "email": courriel, "mot_de_passe": "une phrase de passe longue 7" })), &[("dpop", a.dpop("POST", p))]).await;
    assert_eq!(s, StatusCode::OK, "{r}");
    r["jeton_acces"].as_str().unwrap().to_string()
}

#[tokio::test]
async fn un_enfant_sans_parent_est_differe_puis_applique() {
    let e = etat().await;
    let a = Appareil::nouveau();
    let (_, r) = activer(&e, &a, &licence(&e, "ok").await, &email()).await;
    let j = r["jetons"]["jeton_acces"].as_str().unwrap().to_string();
    let (parent, enfant) = (Uuid::now_v7(), Uuid::now_v7());
    let o_enfant = op("essai.detail", enfant, 0, json!({ "id_saisie": parent.to_string() }));
    let (_, r) = pousser(&e, &j, &a, vec![o_enfant.clone()]).await;
    assert_eq!(r["resultats"][0]["statut"], "differe", "{r}");
    assert_eq!(r["resultats"][0]["raison"], "parent_absent:essai.saisie");
    // le même lot, parent d'abord : tout passe (l'enfant différé n'a pas été enregistré)
    let (_, r) = pousser(&e, &j, &a, vec![op("essai.saisie", parent, 0, json!({})), o_enfant]).await;
    assert_eq!(r["resultats"][0]["statut"], "applique", "{r}");
    assert_eq!(r["resultats"][1]["statut"], "applique", "{r}");
}

#[tokio::test]
async fn la_descente_est_filtree_par_les_permissions_de_lecture() {
    let e = etat().await;
    let a = Appareil::nouveau();
    let (_, r) = activer(&e, &a, &licence(&e, "ok").await, &email()).await;
    let org = r["organisation_id"].as_str().unwrap().to_string();
    let j_admin = r["jetons"]["jeton_acces"].as_str().unwrap().to_string();
    let (s1, s2) = (Uuid::now_v7(), Uuid::now_v7());
    let (_, r) = pousser(&e, &j_admin, &a, vec![
        op("essai.saisie", s1, 0, json!({ "v": 1 })),
        op("essai.reference", s2, 0, json!({ "v": 2 })),
    ]).await;
    assert!(r["resultats"].as_array().unwrap().iter().all(|x| x["statut"] == "applique"), "{r}");

    // un compte qui ne lit que les références ne reçoit pas les saisies…
    let j_ref = compte_sur_poste(&e, &org, &a, &[LIRE_REF]).await;
    let pt = "/api/v1/sync/tirer?depuis=0";
    let (_, r) = appel(&e, "GET", pt, None, &d(&a, &j_ref, "GET", pt)).await;
    let entites: Vec<&str> = r["elements"].as_array().unwrap().iter().map(|c| c["entite"].as_str().unwrap()).collect();
    assert_eq!(entites, vec!["essai.reference"]);
    // …ni par l'amorçage, et ne peut pas en écrire
    let pa = "/api/v1/sync/amorcage?entite=essai.saisie";
    assert_eq!(appel(&e, "GET", pa, None, &d(&a, &j_ref, "GET", pa)).await.0, StatusCode::NOT_FOUND);
    let (_, r) = pousser(&e, &j_ref, &a, vec![op("essai.saisie", Uuid::now_v7(), 0, json!({}))]).await;
    assert_eq!(r["resultats"][0]["code"], "permission_refusee");
}

#[tokio::test]
async fn amorcage_pagine_puis_bascule_sur_le_curseur() {
    let e = etat().await;
    let a = Appareil::nouveau();
    let (_, r) = activer(&e, &a, &licence(&e, "ok").await, &email()).await;
    let j = r["jetons"]["jeton_acces"].as_str().unwrap().to_string();
    let ops: Vec<Value> = (0..5).map(|i| op("essai.saisie", Uuid::now_v7(), 0, json!({ "i": i }))).collect();
    pousser(&e, &j, &a, ops).await;
    let mut vus = 0;
    let mut curseur: Option<String> = None;
    let version = loop {
        let chemin = match &curseur {
            Some(c) => format!("/api/v1/sync/amorcage?entite=essai.saisie&limite=2&curseur={c}"),
            None => "/api/v1/sync/amorcage?entite=essai.saisie&limite=2".to_string(),
        };
        let (s, r) = appel(&e, "GET", &chemin, None, &d(&a, &j, "GET", &chemin)).await;
        assert_eq!(s, StatusCode::OK, "{r}");
        vus += r["elements"].as_array().unwrap().len();
        match r["curseur_suivant"].as_str() {
            Some(c) => curseur = Some(c.to_string()),
            None => break r["version_serveur"].as_i64().unwrap(),
        }
    };
    assert_eq!(vus, 5);
    // bascule : rien de nouveau depuis la version de référence
    let pt = format!("/api/v1/sync/tirer?depuis={version}");
    let (_, r) = appel(&e, "GET", &pt, None, &d(&a, &j, "GET", &pt)).await;
    assert_eq!(r["elements"].as_array().unwrap().len(), 0);
}

#[tokio::test]
async fn fichiers_chiffres_et_cloisonnes() {
    let e = etat().await;
    let (a, b) = (Appareil::nouveau(), Appareil::nouveau());
    let (_, ra) = activer(&e, &a, &licence(&e, "ok").await, &email()).await;
    let (_, rb) = activer(&e, &b, &licence(&e, "ok").await, &email()).await;
    let (ja, jb) = (ra["jetons"]["jeton_acces"].as_str().unwrap(), rb["jetons"]["jeton_acces"].as_str().unwrap());
    let contenu = format!("pièce jointe {}", Uuid::now_v7());
    let p = "/api/v1/fichiers";
    let mut h = d(&a, ja, "POST", p);
    h.push(("content-type", "application/octet-stream".into()));
    let rep = routeur(e.clone()).oneshot({
        let mut r = Request::builder().method("POST").uri(p);
        for (k, v) in &h { r = r.header(*k, v); }
        r.body(Body::from(contenu.clone())).unwrap()
    }).await.unwrap();
    assert_eq!(rep.status(), StatusCode::CREATED);
    let r: Value = serde_json::from_slice(&axum::body::to_bytes(rep.into_body(), 1 << 20).await.unwrap()).unwrap();
    let empreinte = r["empreinte"].as_str().unwrap().to_string();

    // au repos : chiffré (le clair n'apparaît pas sur le disque)
    let org = ra["organisation_id"].as_str().unwrap();
    let disque = std::fs::read(e.cfg.dossier_fichiers.join("org").join(org).join(&empreinte[..2]).join(&empreinte)).unwrap();
    assert!(!disque.windows(contenu.len()).any(|w| w == contenu.as_bytes()));

    // relu par A, à l'identique
    let pl = format!("/api/v1/fichiers/{empreinte}");
    let rep = routeur(e.clone()).oneshot({
        let mut r = Request::builder().method("GET").uri(&pl);
        for (k, v) in d(&a, ja, "GET", &pl) { r = r.header(k, v); }
        r.body(Body::empty()).unwrap()
    }).await.unwrap();
    assert_eq!(rep.status(), StatusCode::OK);
    assert_eq!(axum::body::to_bytes(rep.into_body(), 1 << 20).await.unwrap(), contenu.as_bytes());
    // introuvable pour B, et chemin piégé refusé
    assert_eq!(appel(&e, "GET", &pl, None, &d(&b, jb, "GET", &pl)).await.0, StatusCode::NOT_FOUND);
    let piege = "/api/v1/fichiers/..%2F..%2Fetc";
    assert_eq!(appel(&e, "GET", piege, None, &d(&a, ja, "GET", piege)).await.0, StatusCode::NOT_FOUND);
}
