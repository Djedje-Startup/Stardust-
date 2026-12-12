//! D-18 : chiffrement au repos des valeurs sensibles reçues des postes.
//!
//! Chaque poste chiffre ses colonnes sensibles avec SA clé locale (rangée
//! dans le trousseau du système) : aucune clé n'est partagée entre postes.
//! Il les déchiffre donc avant l'envoi ; elles voyagent en clair, dans TLS,
//! sous la forme `{"$sensible": "<base64>"}`.
//!
//! Le serveur ne les garde jamais en clair : à la réception, chacune devient
//! `{"$scelle": "<base64>"}`, chiffrée (AES-256-GCM) par la clé de données
//! (DEK) de l'organisation. La DEK est elle-même chiffrée par la clé
//! maîtresse du serveur (KEK, `STARDUST_KEK`), qui ne quitte jamais le
//! serveur ; une base volée ne livre aucune valeur sensible.
//!
//! Données additionnelles authentifiées : organisation, entité, identifiant
//! et colonne. Une valeur scellée recopiée dans une autre ligne, une autre
//! colonne ou une autre organisation ne se déchiffre pas.
//!
//! `$scelle` ne sort jamais du serveur : la descente rend `$sensible`, que
//! le poste rechiffre avec sa propre clé.

use super::crypto;
use base64::engine::general_purpose::STANDARD as B64;
use base64::Engine as _;
use serde_json::{Map, Value};
use sqlx::PgConnection;
use uuid::Uuid;

/// Valeur sensible en clair (base64), entre le poste et le serveur.
pub const CLE_SENSIBLE: &str = "$sensible";
/// Valeur sensible chiffrée par la DEK de l'organisation, au repos seulement.
pub const CLE_SCELLE: &str = "$scelle";

fn aad_dek(org: Uuid) -> Vec<u8> {
    format!("stardust/dek/{org}").into_bytes()
}

fn aad_valeur(org: Uuid, entite: &str, entite_id: Uuid, colonne: &str) -> Vec<u8> {
    format!("stardust/valeur/{org}/{entite}/{entite_id}/{colonne}").into_bytes()
}

/// `{"<marque>": "<base64>"}` → la chaîne base64.
fn marquee<'a>(v: &'a Value, marque: &str) -> Option<&'a str> {
    let o = v.as_object()?;
    if o.len() == 1 {
        o.get(marque)?.as_str()
    } else {
        None
    }
}

fn marquer(marque: &str, octets: &[u8]) -> Value {
    let mut m = Map::new();
    m.insert(marque.into(), Value::String(B64.encode(octets)));
    Value::Object(m)
}

/// Vrai si une colonne de `donnees` porte la marque.
pub fn contient(donnees: &Value, marque: &str) -> bool {
    donnees.as_object().is_some_and(|o| o.values().any(|v| marquee(v, marque).is_some()))
}

/// Clé de données de l'organisation. Créée (aléatoire, chiffrée par la KEK)
/// si `creer` et qu'elle n'existe pas encore. Erreur si la KEK ne l'ouvre pas.
pub async fn cle_donnees(kek: &[u8], c: &mut PgConnection, org: Uuid, creer: bool) -> Result<Option<[u8; 32]>, sqlx::Error> {
    let lire = |chiffree: Vec<u8>| -> Result<[u8; 32], sqlx::Error> {
        crypto::dechiffrer_aad(kek, &chiffree, &aad_dek(org))
            .and_then(|d| <[u8; 32]>::try_from(d.as_slice()).ok())
            .ok_or_else(|| sqlx::Error::Protocol(format!("clé de données de l'organisation {org} illisible avec STARDUST_KEK")))
    };
    let existante: Option<Vec<u8>> = sqlx::query_scalar("SELECT dek_chiffree FROM sync.cle_organisation WHERE organisation_id = $1")
        .bind(org)
        .fetch_optional(&mut *c)
        .await?;
    if let Some(chiffree) = existante {
        return lire(chiffree).map(Some);
    }
    if !creer {
        return Ok(None);
    }
    let dek = crypto::aleatoire::<32>();
    sqlx::query("INSERT INTO sync.cle_organisation (organisation_id, dek_chiffree) VALUES ($1, $2) ON CONFLICT DO NOTHING")
        .bind(org)
        .bind(crypto::chiffrer_aad(kek, &dek, &aad_dek(org)))
        .execute(&mut *c)
        .await?;
    // Relue : en cas de création concurrente, c'est la première écrite qui vaut.
    let chiffree: Vec<u8> = sqlx::query_scalar("SELECT dek_chiffree FROM sync.cle_organisation WHERE organisation_id = $1")
        .bind(org)
        .fetch_one(&mut *c)
        .await?;
    lire(chiffree).map(Some)
}

/// `$sensible` → `$scelle`, colonne par colonne. Erreur si une valeur
/// `$sensible` n'est pas du base64 valide.
pub fn sceller(dek: &[u8; 32], org: Uuid, entite: &str, entite_id: Uuid, donnees: &mut Value) -> Result<(), String> {
    let Some(o) = donnees.as_object_mut() else { return Ok(()) };
    for (colonne, v) in o.iter_mut() {
        if let Some(b) = marquee(v, CLE_SENSIBLE) {
            let clair = B64.decode(b).map_err(|_| format!("Valeur sensible invalide pour {colonne}."))?;
            *v = marquer(CLE_SCELLE, &crypto::chiffrer_aad(dek, &clair, &aad_valeur(org, entite, entite_id, colonne)));
        }
    }
    Ok(())
}

/// `$scelle` → `$sensible`, colonne par colonne. Erreur si une valeur ne
/// s'ouvre pas dans son contexte (autre ligne, colonne ou organisation).
pub fn ouvrir(dek: &[u8; 32], org: Uuid, entite: &str, entite_id: Uuid, donnees: &mut Value) -> Result<(), String> {
    let Some(o) = donnees.as_object_mut() else { return Ok(()) };
    for (colonne, v) in o.iter_mut() {
        if let Some(b) = marquee(v, CLE_SCELLE) {
            let chiffre = B64.decode(b).map_err(|_| format!("{entite}.{colonne} : valeur scellée illisible"))?;
            let clair = crypto::dechiffrer_aad(dek, &chiffre, &aad_valeur(org, entite, entite_id, colonne))
                .ok_or_else(|| format!("{entite}.{colonne} : valeur scellée hors de son contexte"))?;
            *v = marquer(CLE_SENSIBLE, &clair);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn une_valeur_sensible_n_est_jamais_gardee_en_clair_et_ne_s_ouvre_que_dans_son_contexte() {
        let dek = crypto::aleatoire::<32>();
        let (org, id) = (Uuid::now_v7(), Uuid::now_v7());
        let clair = B64.encode("ada@exemple.org");
        let origine = json!({ "id": "a1", "nom": "Ada", "email": { "$sensible": clair }, "photo": { "$octets": "AAEC" } });

        let mut d = origine.clone();
        sceller(&dek, org, "Personne", id, &mut d).unwrap();
        assert!(!d.to_string().contains(&clair), "le clair ne reste pas au repos");
        assert!(!d.to_string().contains("ada@"), "le clair ne reste pas au repos");
        assert!(contient(&d, CLE_SCELLE) && !contient(&d, CLE_SENSIBLE));
        assert_eq!(d["photo"], origine["photo"], "les octets ordinaires ne changent pas");
        assert_eq!(d["nom"], origine["nom"]);

        let mut retour = d.clone();
        ouvrir(&dek, org, "Personne", id, &mut retour).unwrap();
        assert_eq!(retour, origine);

        // Hors contexte : autre organisation, autre ligne, autre colonne, autre clé.
        assert!(ouvrir(&dek, Uuid::now_v7(), "Personne", id, &mut d.clone()).is_err());
        assert!(ouvrir(&dek, org, "Personne", Uuid::now_v7(), &mut d.clone()).is_err());
        let mut deplacee = d.clone();
        deplacee["nom"] = deplacee["email"].clone();
        assert!(ouvrir(&dek, org, "Personne", id, &mut deplacee).is_err());
        assert!(ouvrir(&crypto::aleatoire::<32>(), org, "Personne", id, &mut d.clone()).is_err());

        // Base64 invalide refusé à la réception.
        assert!(sceller(&dek, org, "Personne", id, &mut json!({ "email": { "$sensible": "%%%" } })).is_err());
    }
}
