//! Gel de la phase B1 (découpage sans changement de comportement).
//! Les listes ci-dessous ont été relevées AVANT le découpage (2026-12-11) :
//! les commandes Tauri enregistrées et les routes HTTP doivent rester
//! exactement les mêmes. Elles changeront en B2, avec le contrat v1 — ce
//! test sera alors remplacé par les tests de contrat.

use std::fs;
use std::path::Path;

const COMMANDES: &[&str] = &[
    "add_allowed_ip",
    "annuler_abonnement",
    "annuler_abonnement_agence",
    "annuler_paiement",
    "change_password",
    "changer_offre_abonnement_agence",
    "create_abonnement",
    "create_licence",
    "create_offre",
    "create_test_licence",
    "create_user",
    "delete_offre",
    "enregistrer_entree_caisse",
    "enregistrer_sortie_caisse",
    "export_licence_key",
    "force_sync_etablissements",
    "get_abonnement_by_id",
    "get_abonnement_stats",
    "get_all_abonnements",
    "get_all_etablissements",
    "get_all_licences",
    "get_all_offres",
    "get_allowed_ips",
    "get_app_status",
    "get_historique_paiements",
    "get_licence_by_id",
    "get_licence_stats",
    "get_mouvements_caisse",
    "get_offre_by_id",
    "get_offre_stats",
    "get_offres_publiques",
    "get_paiement_stats",
    "initier_paiement",
    "list_users",
    "login",
    "rattraper_abonnements_manquants",
    "reactivate_licence",
    "reactiver_abonnement_agence",
    "remove_allowed_ip",
    "renouveler_abonnement",
    "reset_user_password",
    "revoke_licence",
    "set_user_status",
    "suspend_licence",
    "suspendre_abonnement_agence",
    "update_abonnement",
    "update_licence",
    "update_offre",
    "update_user_role",
    "verifier_paiement",
    "webhook_airtel",
    "webhook_mtn",
];

const ROUTES: &[(&str, &str, &str)] = &[
    ("/auth/verify", "post", "auth::verify_api_key"),
    ("/etablissements/sync", "post", "etablissement::sync_etablissement"),
    ("/etablissements/{id}", "get", "etablissement::get_etablissement"),
    ("/health", "get", "health"),
    ("/licences/activer", "post", "licence::activer"),
    ("/licences/status", "put", "licence::update_licence_status"),
    ("/licences/statut/{key}", "get", "licence::get_statut"),
    ("/licences/sync", "post", "licence::sync_licence"),
    ("/licences/validate-challenge", "post", "licence::validate_challenge"),
    ("/offres/publiques", "get", "offre::get_publiques"),
    ("/offres/{id}", "get", "offre::get_by_id"),
    ("/paiements/initier", "post", "paiement::initier"),
    ("/paiements/verifier/{id}", "get", "paiement::verifier"),
    ("/recovery/complete", "post", "recovery::complete_recovery"),
    ("/recovery/init", "post", "recovery::init_recovery"),
    ("/recovery/verify", "post", "recovery::verify_recovery_otp"),
    ("/webhooks/airtel", "post", "webhook::airtel"),
    ("/webhooks/mtn", "post", "webhook::mtn"),
];

fn racine() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn les_commandes_tauri_enregistrees_sont_inchangees() {
    let lib = fs::read_to_string(racine().join("src/lib.rs")).unwrap();
    let debut = lib.find("generate_handler![").expect("generate_handler!") + "generate_handler![".len();
    let fin = debut + lib[debut..].find(']').unwrap();
    let sans_commentaires: String = lib[debut..fin]
        .lines()
        .map(|l| l.split("//").next().unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n");
    let mut vues: Vec<String> = sans_commentaires
        .split(',')
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .map(|s| s.rsplit("::").next().unwrap().to_string())
        .collect();
    vues.sort();
    let attendues: Vec<String> = COMMANDES.iter().map(|s| s.to_string()).collect();
    assert_eq!(vues, attendues);
}

#[test]
fn les_routes_http_sont_inchangees() {
    let dossier = racine().join("crates/stardust-server/src/api");
    let mut tout = String::new();
    for e in fs::read_dir(&dossier).unwrap().flatten() {
        tout.push_str(&fs::read_to_string(e.path()).unwrap());
    }
    let compact: String = tout.split_whitespace().collect();
    for (chemin, methode, gestionnaire) in ROUTES {
        let motif = format!(".route(\"{chemin}\",web::{methode}().to({gestionnaire}))");
        assert!(compact.contains(&motif), "route disparue ou modifiée : {methode} {chemin} -> {gestionnaire}");
    }
    assert_eq!(compact.matches(".route(").count(), ROUTES.len(), "nombre de routes modifié");
}

#[test]
fn le_coeur_ne_depend_ni_de_tauri_ni_d_un_framework_http() {
    let manifeste = fs::read_to_string(racine().join("crates/stardust-core/Cargo.toml")).unwrap();
    for interdit in ["tauri", "actix", "axum"] {
        assert!(
            !manifeste.lines().any(|l| l.trim_start().starts_with(interdit)),
            "stardust-core ne doit pas dépendre de {interdit}"
        );
    }
    let serveur = fs::read_to_string(racine().join("crates/stardust-server/Cargo.toml")).unwrap();
    assert!(!serveur.lines().any(|l| l.trim_start().starts_with("tauri")), "stardust-server ne doit pas dépendre de Tauri");
}
