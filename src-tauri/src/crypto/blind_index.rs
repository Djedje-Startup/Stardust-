// src/crypto/blind_index.rs
//
// Index aveugle (blind index) : permet une recherche par ÉGALITÉ exacte sur
// une colonne chiffrée, sans jamais stocker le clair en base. On calcule un
// HMAC-SHA256 déterministe (même entrée + même clé => toujours la même
// sortie) et on l'enregistre à côté de la valeur chiffrée, dans une colonne
// `<champ>_bidx`. Une requête `WHERE colonne_bidx = $1` peut alors retrouver
// la ligne sans jamais comparer du texte en clair à du BYTEA chiffré (ce qui
// ne matche JAMAIS, un chiffrement correct produisant un IV aléatoire à
// chaque appel — voir le bug corrigé dans recovery_service.rs).
//
// ⚠️ Un index aveugle est déterministe PAR NATURE : deux lignes avec la même
// valeur en clair ont le même bidx. C'est le compromis nécessaire pour
// permettre la recherche ; ne jamais l'utiliser sur une colonne à trop faible
// cardinalité si l'attaquant peut observer la table (analyse de fréquence).
// Ici : numéro d'agrément et email d'établissement, tous deux à cardinalité
// suffisamment élevée pour ce cas d'usage (recherche exacte d'un identifiant
// de récupération de compte).

use hmac::{Hmac, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

/// Normalise une valeur avant indexation : trim + minuscules, pour que la
/// recherche ne dépende pas de la casse ou d'espaces superflus saisis par
/// l'utilisateur.
fn normalize(value: &str) -> String {
    value.trim().to_lowercase()
}

/// Calcule l'index aveugle d'une valeur en clair pour une clé donnée.
/// Toujours le même résultat pour la même (valeur normalisée, clé).
pub fn compute_blind_index(value: &str, key: &[u8]) -> Vec<u8> {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC accepte une clé de toute taille");
    mac.update(normalize(value).as_bytes());
    mac.finalize().into_bytes().to_vec()
}
