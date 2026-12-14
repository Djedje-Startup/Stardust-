//! Politique de mot de passe (D-007 du dépôt DjeDje, spécification 5.6) :
//! fonction pure, sans accès base. **Une seule règle** pour le serveur et tous
//! ses clients : le serveur refuse ce qu'elle refuse, et un client qui la
//! vérifie avant l'envoi affiche le même message.
//!
//! Ce qui protège réellement, c'est la **longueur** et le **refus des mots de
//! passe prévisibles** (courants, déguisés, suites de clavier, répétitions),
//! bien plus que des règles de composition qui produisent surtout
//! « Motdepasse1! ». La règle historique « au moins une lettre et un chiffre »
//! est gardée : elle ne coûte rien et n'affaiblit rien.
//!
//! L'appelant peut ajouter ses propres mots interdits (nom du produit, de
//! l'organisation…) : la règle ne connaît aucun secteur.

use std::fmt;

/// Longueur minimale, en caractères.
pub const LONGUEUR_MIN: usize = 12;
/// Longueur maximale : borne le coût du hachage (argon2) d'une saisie géante.
pub const LONGUEUR_MAX: usize = 128;
/// Caractères « utiles » minimaux, une fois retirées les suites et répétitions.
const UTILES_MIN: usize = 8;
/// Caractères distincts minimaux.
const DISTINCTS_MIN: usize = 5;

/// Mots de base les plus devinés (français et anglais), comparés après
/// retrait des chiffres et symboles en tête et en fin, des accents et des
/// substitutions usuelles (`@` → `a`, `0` → `o`…).
const MOTS_COURANTS: &[&str] = &[
    "password", "passwort", "motdepasse", "motdepass", "mdp", "azerty", "azertyuiop", "qwerty",
    "qwertyuiop", "qwertz", "admin", "administrateur", "administrator", "root", "superadmin",
    "utilisateur", "user", "login", "bienvenue", "welcome", "bonjour", "hello", "salut", "soleil",
    "sunshine", "iloveyou", "jetaime", "amour", "love", "monkey", "dragon", "football", "princess",
    "princesse", "master", "secret", "letmein", "changeme", "changezmoi", "test", "demo", "abc",
    "abcdef", "chouchou", "doudou", "loulou", "dieu", "jesus", "freedom", "liberte", "trustno",
    "starwars", "pokemon", "batman", "superman", "marseille", "paris", "kinshasa", "brazzaville",
    "abidjan", "dakar", "douala", "yaounde", "libreville", "lome", "cotonou",
];

/// Suites dont deux caractères voisins comptent comme une progression.
const SUITES: &[&str] = &[
    "abcdefghijklmnopqrstuvwxyz",
    "01234567890",
    "azertyuiop",
    "qsdfghjklm",
    "wxcvbn",
    "qwertyuiop",
    "asdfghjkl",
    "zxcvbnm",
];

/// Raison d'un refus. Le message est destiné à l'utilisateur.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Faiblesse {
    TropCourt,
    TropLong,
    SansLettreOuChiffre,
    Courant,
    Previsible,
}

impl fmt::Display for Faiblesse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Faiblesse::TropCourt => write!(f, "Le mot de passe doit contenir au moins {LONGUEUR_MIN} caractères"),
            Faiblesse::TropLong => write!(f, "Le mot de passe ne doit pas dépasser {LONGUEUR_MAX} caractères"),
            Faiblesse::SansLettreOuChiffre => {
                write!(f, "Le mot de passe doit contenir au moins une lettre et un chiffre")
            }
            Faiblesse::Courant => write!(
                f,
                "Ce mot de passe est trop courant : choisissez plutôt plusieurs mots ou une phrase"
            ),
            Faiblesse::Previsible => write!(
                f,
                "Ce mot de passe est trop prévisible (suite ou répétition de caractères)"
            ),
        }
    }
}

impl std::error::Error for Faiblesse {}

/// Évalue un nouveau mot de passe. `mots_interdits` : mots propres à
/// l'appelant (nom du produit, de l'organisation…), traités comme des mots
/// courants.
pub fn evaluer(mot_de_passe: &str, mots_interdits: &[&str]) -> Result<(), Faiblesse> {
    let n = mot_de_passe.chars().count();
    if n < LONGUEUR_MIN {
        return Err(Faiblesse::TropCourt);
    }
    if n > LONGUEUR_MAX {
        return Err(Faiblesse::TropLong);
    }
    let lettre = mot_de_passe.chars().any(char::is_alphabetic);
    let chiffre = mot_de_passe.chars().any(|c| c.is_ascii_digit());
    if !lettre || !chiffre {
        return Err(Faiblesse::SansLettreOuChiffre);
    }
    let coeur = coeur(mot_de_passe);
    let interdit = |m: &str| {
        let m = normaliser_mot(m);
        !m.is_empty() && repetition_de(&coeur, &m)
    };
    if MOTS_COURANTS.iter().any(|m| interdit(m)) || mots_interdits.iter().any(|m| interdit(m)) {
        return Err(Faiblesse::Courant);
    }
    if est_previsible(mot_de_passe) {
        return Err(Faiblesse::Previsible);
    }
    Ok(())
}

/// Minuscules sans accents.
fn sans_accents(c: char) -> char {
    match c {
        'à' | 'â' | 'ä' | 'á' | 'ã' => 'a',
        'é' | 'è' | 'ê' | 'ë' => 'e',
        'î' | 'ï' | 'í' => 'i',
        'ô' | 'ö' | 'ó' | 'õ' => 'o',
        'ù' | 'û' | 'ü' | 'ú' => 'u',
        'ç' => 'c',
        'ÿ' => 'y',
        'ñ' => 'n',
        autre => autre,
    }
}

fn normaliser_mot(m: &str) -> String {
    m.chars()
        .flat_map(char::to_lowercase)
        .map(sans_accents)
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Le « cœur » du mot de passe : sans chiffres ni symboles en tête et en
/// fin, en minuscules sans accents, substitutions usuelles défaites,
/// séparateurs retirés. `P@ssw0rd2026!` → `password`.
fn coeur(mot_de_passe: &str) -> String {
    let bas: Vec<char> = mot_de_passe
        .chars()
        .flat_map(char::to_lowercase)
        .map(sans_accents)
        .collect();
    let debut = bas.iter().position(|c| c.is_alphabetic()).unwrap_or(bas.len());
    let fin = bas.iter().rposition(|c| c.is_alphabetic()).map_or(debut, |i| i + 1);
    bas[debut..fin]
        .iter()
        .filter_map(|&c| match c {
            '@' | '4' => Some('a'),
            '3' => Some('e'),
            '1' | '!' => Some('i'),
            '0' => Some('o'),
            '$' | '5' => Some('s'),
            '7' => Some('t'),
            c if c.is_alphanumeric() => Some(c),
            _ => None, // séparateurs : espaces, tirets, points…
        })
        .collect()
}

/// Vrai si `coeur` n'est que `mot` répété (une fois ou plus).
fn repetition_de(coeur: &str, mot: &str) -> bool {
    !coeur.is_empty() && coeur.len().is_multiple_of(mot.len()) && coeur.as_bytes().chunks(mot.len()).all(|b| b == mot.as_bytes())
}

/// Deux caractères voisins dans une suite (alphabet, chiffres, rangée de
/// clavier), dans un sens ou dans l'autre.
fn progression(a: char, b: char) -> bool {
    SUITES.iter().any(|s| {
        let s: Vec<char> = s.chars().collect();
        s.windows(2).any(|w| (w[0] == a && w[1] == b) || (w[0] == b && w[1] == a))
    })
}

/// Suites et répétitions : on compte les caractères qui n'en prolongent pas
/// une, et les caractères distincts.
fn est_previsible(mot_de_passe: &str) -> bool {
    let bas: Vec<char> = mot_de_passe.chars().flat_map(char::to_lowercase).map(sans_accents).collect();
    let mut utiles = 0usize;
    for (i, &c) in bas.iter().enumerate() {
        let prolonge = i > 0 && (c == bas[i - 1] || progression(bas[i - 1], c));
        if !prolonge {
            utiles += 1;
        }
    }
    let mut distincts = bas.clone();
    distincts.sort_unstable();
    distincts.dedup();
    utiles < UTILES_MIN || distincts.len() < DISTINCTS_MIN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn longueur_et_composition() {
        assert_eq!(evaluer("Court1", &[]), Err(Faiblesse::TropCourt));
        assert_eq!(evaluer("Kinshasa7", &[]), Err(Faiblesse::TropCourt));
        assert_eq!(evaluer(&"Ab1".repeat(50), &[]), Err(Faiblesse::TropLong));
        assert_eq!(evaluer("pas de chiffre ici", &[]), Err(Faiblesse::SansLettreOuChiffre));
        assert_eq!(evaluer("123456789012345", &[]), Err(Faiblesse::SansLettreOuChiffre));
    }

    #[test]
    fn les_mots_de_passe_courants_meme_deguises_sont_refuses() {
        for courant in [
            "Motdepasse2026!",
            "P@ssw0rd12345",
            "Password12345",
            "azertyuiop123",
            "Azertyazerty1",
            "Administrateur1",
            "Bienvenue2026!",
            "2026-Mot-De-Passe",
            "Jétaime123456",
            "Kinshasa20262026",
        ] {
            assert_eq!(evaluer(courant, &[]), Err(Faiblesse::Courant), "{courant}");
        }
        assert_eq!(evaluer("Produit2026!!", &["produit"]), Err(Faiblesse::Courant));
    }

    #[test]
    fn les_suites_et_repetitions_sont_refusees() {
        for previsible in ["aaaaaaaaaaa1", "Abcdefgh1234", "qsdfghjklm12", "a1a1a1a1a1a1", "zxcvbnm98765"] {
            assert_eq!(evaluer(previsible, &[]), Err(Faiblesse::Previsible), "{previsible}");
        }
    }

    #[test]
    fn des_mots_de_passe_solides_sont_acceptes() {
        for solide in [
            "NouveauMotDePasse1!",
            "Kinshasa-Pointe7",
            "MaFille2010Jogue",
            "cheval batterie agrafe 7",
            "Brazza la verte 2026",
        ] {
            assert_eq!(evaluer(solide, &[]), Ok(()), "{solide}");
        }
    }
}
