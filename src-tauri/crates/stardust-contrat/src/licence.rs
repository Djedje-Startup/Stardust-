//! Licences à usage unique (spécification 8).

use crate::auth::Jetons;
use serde::{Deserialize, Serialize};

/// Appareil qui s'active. La clé publique Ed25519 est générée SUR l'appareil.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AppareilActivation {
    /// Clé publique Ed25519, base64url sans remplissage (32 octets).
    pub cle_publique: String,
    /// Empreinte matérielle calculée en Rust côté client (base64url, 32 octets).
    pub empreinte_materielle: String,
    pub nom: String,
}

/// Organisation créée par l'activation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OrganisationActivation {
    pub nom: String,
}

/// Premier administrateur de l'organisation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AdministrateurActivation {
    pub email: String,
    pub mot_de_passe: String,
    pub nom: String,
}

/// `POST /licences/activer`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandeActivation {
    pub cle: String,
    pub appareil: AppareilActivation,
    pub organisation: OrganisationActivation,
    /// Absent : l'organisation est créée sans compte ; son premier
    /// administrateur est créé ensuite depuis CE poste
    /// (`POST /licences/administrateur`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub administrateur: Option<AdministrateurActivation>,
}

/// Réponse d'activation.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReponseActivation {
    pub organisation_id: String,
    pub appareil_id: String,
    /// Jeton de licence signé (JWS EdDSA), vérifiable hors ligne.
    pub jeton_licence: String,
    /// Vrai si l'appareil était déjà activé avec cette clé (réactivation idempotente).
    pub reactivation: bool,
    /// Jetons de session du premier administrateur (absents en réactivation
    /// et quand l'activation ne crée pas d'administrateur).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub jetons: Option<Jetons>,
}

/// Réclamations du jeton de licence (spécification 8.4).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReclamationsLicence {
    pub licence_id: String,
    pub organisation_id: String,
    pub appareil_id: String,
    /// Empreinte (SHA-256, base64url) de la clé publique de l'appareil.
    pub jkt: String,
    pub empreinte_materielle: String,
    /// Offre commerciale de la licence (fixe les fonctions accessibles hors
    /// ligne). Absente des jetons émis avant le 2026-12-12 : chaîne vide.
    #[serde(default)]
    pub offre: String,
    pub modules: Vec<String>,
    pub emis_le: i64,
    pub expire_le: i64,
    pub revalider_avant: i64,
    pub version: u32,
}

/// `POST /admin/licences` (administration plateforme).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DemandeCreationLicence {
    pub offre: String,
    pub modules: Vec<String>,
    pub appareils_max: i32,
    /// Durée de validité en jours.
    pub duree_jours: i32,
}

/// Réponse : la clé en clair n'est rendue **qu'une seule fois**.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LicenceCreee {
    pub licence_id: String,
    pub cle: String,
    pub cle_suffixe: String,
    pub expire_le: String,
}

/// Format des clés de licence (spécification 8.1) : 25 caractères base32
/// Crockford groupés par 5, plus un caractère de contrôle. Partagé par le
/// serveur (génération) et DjeDje (détection locale d'une faute de frappe).
pub mod cle {
    /// Alphabet Crockford (sans I, L, O, U).
    pub const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

    fn valeur(c: char) -> Option<u8> {
        let c = match c.to_ascii_uppercase() {
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        ALPHABET.iter().position(|&a| a as char == c).map(|p| p as u8)
    }

    /// Caractère de contrôle : somme pondérée modulo 32 (détecte toute
    /// substitution d'un caractère et toute inversion de deux voisins).
    pub fn controle(valeurs: &[u8]) -> char {
        let s: u32 = valeurs.iter().enumerate().map(|(i, &v)| (i as u32 + 1) * v as u32).sum();
        ALPHABET[(s % 32) as usize] as char
    }

    /// Met en forme 25 valeurs (0..32) : `XXXXX-XXXXX-XXXXX-XXXXX-XXXXX-C`.
    pub fn formater(valeurs: &[u8; 25]) -> String {
        let mut s = String::with_capacity(31);
        for (i, &v) in valeurs.iter().enumerate() {
            if i > 0 && i % 5 == 0 {
                s.push('-');
            }
            s.push(ALPHABET[(v % 32) as usize] as char);
        }
        s.push('-');
        s.push(controle(valeurs));
        s
    }

    /// Forme canonique (26 caractères, sans séparateurs) si la clé est bien
    /// formée et que son caractère de contrôle est juste ; sinon `None`.
    pub fn normaliser(saisie: &str) -> Option<String> {
        let mut valeurs = Vec::with_capacity(26);
        for c in saisie.chars().filter(|c| !matches!(c, '-' | ' ')) {
            valeurs.push(valeur(c)?);
        }
        if valeurs.len() != 26 {
            return None;
        }
        let (corps, ctl) = valeurs.split_at(25);
        if ALPHABET[ctl[0] as usize] as char != controle(corps) {
            return None;
        }
        Some(valeurs.iter().map(|&v| ALPHABET[v as usize] as char).collect())
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn une_cle_formatee_se_normalise_et_une_faute_est_detectee() {
            let v: [u8; 25] = core::array::from_fn(|i| (i * 7 % 32) as u8);
            let cle = formater(&v);
            assert_eq!(cle.len(), 31);
            let canon = normaliser(&cle).expect("clé valide");
            assert_eq!(normaliser(&cle.to_lowercase()), Some(canon));
            // une substitution
            let mut faute: Vec<char> = cle.chars().collect();
            faute[0] = if faute[0] == '0' { '1' } else { '0' };
            assert!(normaliser(&faute.iter().collect::<String>()).is_none());
            // une inversion de deux voisins différents
            let mut inv: Vec<char> = cle.chars().collect();
            inv.swap(1, 2);
            assert!(inv[1] == inv[2] || normaliser(&inv.iter().collect::<String>()).is_none());
        }
    }
}

/// `POST /appareils/enroler` : réponse (le corps est un [`AppareilActivation`]).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReponseEnrolement {
    pub appareil_id: String,
    pub jeton_licence: String,
}

/// Un poste de l'organisation, tel que `GET /appareils` le montre : ni clé,
/// ni empreinte matérielle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PosteOrganisation {
    pub appareil_id: String,
    pub nom: String,
    /// RFC 3339.
    pub enrole_le: String,
    /// RFC 3339 ; absent tant que le poste n'est pas retiré.
    pub revoque_le: Option<String>,
}

/// Réponse de `GET /appareils` : les postes de l'organisation du demandeur,
/// actifs d'abord, puis du plus récent au plus ancien.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListePostes {
    pub elements: Vec<PosteOrganisation>,
    /// Postes actifs comptés dans la limite de la licence en cours (tous les
    /// postes actifs de l'organisation s'il n'y en a pas).
    pub actifs: i64,
    /// Limite de postes de la licence en cours ; absente sans licence valide.
    pub appareils_max: Option<i32>,
}

/// Réponse de `POST /licences/jeton`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct JetonLicence {
    pub jeton_licence: String,
}

/// Réclamations de la liste de révocation signée (spécification 8.5).
/// `serie` ne décroît jamais : un client refuse une série inférieure à la dernière vue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListeRevocations {
    pub organisation_id: String,
    pub serie: i64,
    pub appareils: Vec<String>,
    pub licences: Vec<String>,
    pub emis_le: i64,
}

/// `GET /licences/revocations`
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReponseRevocations {
    pub liste: String,
}

/// Type JWS du statut signé d'un poste.
pub const TYP_STATUT_APPAREIL: &str = "statut-appareil+jwt";

/// Réclamations du statut signé d'un poste (spécification 8.5). Signé par la
/// clé des licences : un poste révoqué, ou dont la licence est révoquée, qui
/// n'a plus de session (toutes refusées), l'apprend quand même et coupe
/// l'accès hors ligne sans attendre l'échéance de revalidation. Une révocation
/// n'est jamais annulée : rejouer un statut « révoqué » ne nuit qu'au poste
/// déjà révoqué.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StatutAppareil {
    pub appareil_id: String,
    pub organisation_id: String,
    /// Empreinte de la clé du poste (celle de la preuve DPoP).
    pub jkt: String,
    pub revoque: bool,
    pub emis_le: i64,
}

/// `POST /appareils/statut` — preuve du poste seule (DPoP), sans jeton.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReponseStatutAppareil {
    pub statut: String,
}

/// Montant : chaîne décimale + devise ISO 4217 (spécification 6).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Montant {
    pub valeur: String,
    pub devise: String,
}

/// Une offre publique (`GET /offres/publiques`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Offre {
    pub code: String,
    pub nom: String,
    pub modules: Vec<String>,
    pub appareils_max: i32,
    pub prix: Montant,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ListeOffres {
    pub elements: Vec<Offre>,
}
