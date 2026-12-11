//! Permissions côté serveur (djecore-administration) : `(module, action)` sur
//! une portée ; refus par défaut ; revérifiées à chaque requête.

use super::erreur::{ErreurApi, Resultat};
use super::principal::Principal;
use super::Etat;
use sqlx::PgConnection;
use stardust_contrat::erreur::CodeErreur;
use super::sync::Registre;
use uuid::Uuid;

/// Permissions déclarées par le noyau. Exiger une paire absente d'ici est une
/// faute de programmation : erreur, jamais un refus silencieux.
pub const PERMISSIONS_NOYAU: &[(&str, &str)] = &[
    ("noyau.appareils", "enroler"),
    ("noyau.appareils", "revoquer"),
    ("noyau.roles", "gerer"),
    ("noyau.fichiers", "deposer"),
    ("noyau.fichiers", "lire"),
];

#[derive(Debug, Clone, Copy)]
pub enum Portee {
    Organisation,
    Site(Uuid),
    Unite(Uuid),
}

pub async fn fixer_organisation(c: &mut PgConnection, org: Uuid) -> Resultat<()> {
    sqlx::query("SELECT set_config('djecore.organisation_id', $1, true)").bind(org.to_string()).execute(c).await?;
    Ok(())
}

/// Vrai si la personne a la permission. Une attribution à la portée
/// `organisation` couvre tout ; une attribution sur une unité ne vaut que pour elle.
pub async fn a_permission(
    c: &mut PgConnection,
    registre: &Registre,
    org: Uuid,
    personne: Uuid,
    module: &str,
    action: &str,
    portee: Portee,
) -> Resultat<bool> {
    if !PERMISSIONS_NOYAU.contains(&(module, action)) && !registre.permission_declaree(module, action) {
        return Err(ErreurApi::interne(format!("permission non déclarée : {module}:{action}")));
    }
    let (genre, id) = match portee {
        Portee::Organisation => ("organisation", None),
        Portee::Site(s) => ("site", Some(s)),
        Portee::Unite(u) => ("unite", Some(u)),
    };
    fixer_organisation(c, org).await?;
    Ok(sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM noyau.attribution a
                          JOIN noyau.role_permission rp ON rp.role_id = a.role_id AND rp.organisation_id = a.organisation_id
                         WHERE a.organisation_id = $1 AND a.personne_id = $2 AND rp.module = $3 AND rp.action = $4
                           AND (a.portee = 'organisation' OR (a.portee = $5 AND a.portee_id = $6)))",
    )
    .bind(org)
    .bind(personne)
    .bind(module)
    .bind(action)
    .bind(genre)
    .bind(id)
    .fetch_one(c)
    .await?)
}

/// Exige la permission pour un utilisateur d'organisation : `403` dans sa
/// propre organisation ; un principal sans organisation ne voit rien (`404`).
pub async fn exiger(etat: &Etat, p: &Principal, module: &str, action: &str, portee: Portee) -> Resultat<Uuid> {
    let Some(org) = p.organisation_id else { return Err(ErreurApi::introuvable()) };
    let mut tx = etat.pool.begin().await?;
    let ok = a_permission(&mut tx, &etat.cfg.registre, org, p.personne_id, module, action, portee).await?;
    tx.commit().await?;
    if !ok {
        return Err(ErreurApi::new(CodeErreur::PermissionRefusee, "Vous n'avez pas la permission de faire cette action."));
    }
    Ok(org)
}

/// Permissions effectives (affichage seulement).
pub async fn effectives(c: &mut PgConnection, org: Uuid, personne: Uuid) -> Resultat<Vec<String>> {
    fixer_organisation(c, org).await?;
    Ok(sqlx::query_scalar(
        "SELECT DISTINCT rp.module || ':' || rp.action FROM noyau.attribution a
           JOIN noyau.role_permission rp ON rp.role_id = a.role_id AND rp.organisation_id = a.organisation_id
          WHERE a.organisation_id = $1 AND a.personne_id = $2 ORDER BY 1",
    )
    .bind(org)
    .bind(personne)
    .fetch_all(c)
    .await?)
}

/// Un compte d'organisation sans rôle ne se connecte pas.
pub async fn a_un_role(c: &mut PgConnection, org: Uuid, personne: Uuid) -> Resultat<bool> {
    fixer_organisation(c, org).await?;
    Ok(sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM noyau.attribution WHERE organisation_id = $1 AND personne_id = $2)")
        .bind(org)
        .bind(personne)
        .fetch_one(c)
        .await?)
}

/// Rôle « Administrateur » de l'organisation : toutes les permissions
/// déclarées (noyau + registre des entités), explicitement — pas de joker —,
/// attribué au premier compte.
pub async fn provisionner_administrateur(c: &mut PgConnection, registre: &Registre, org: Uuid, personne: Uuid) -> Resultat<()> {
    fixer_organisation(c, org).await?;
    let role = Uuid::now_v7();
    sqlx::query("INSERT INTO noyau.role (id, organisation_id, nom) VALUES ($1, $2, 'Administrateur')")
        .bind(role).bind(org).execute(&mut *c).await?;
    let mut paires: std::collections::BTreeSet<(String, String)> =
        PERMISSIONS_NOYAU.iter().map(|(m, a)| (m.to_string(), a.to_string())).collect();
    for e in registre.entites() {
        for p in [&e.lecture, &e.ecriture] {
            paires.insert((p.module.clone(), p.action.clone()));
        }
    }
    for (module, action) in paires {
        sqlx::query("INSERT INTO noyau.role_permission (role_id, organisation_id, module, action) VALUES ($1, $2, $3, $4)")
            .bind(role).bind(org).bind(module).bind(action).execute(&mut *c).await?;
    }
    sqlx::query("INSERT INTO noyau.attribution (id, organisation_id, personne_id, role_id, portee) VALUES ($1, $2, $3, $4, 'organisation')")
        .bind(Uuid::now_v7()).bind(org).bind(personne).bind(role).execute(&mut *c).await?;
    Ok(())
}
