// src/utils/password.rs
//! Hachage et vérification des mots de passe des comptes admin Stardust
//! (table `admin_users`). PBKDF2-HMAC-SHA256 — même primitive que
//! `crypto::advanced_crypto` (déjà dans les dépendances, pas de nouvelle
//! crate nécessaire), avec un sel aléatoire par mot de passe.
//!
//! Format de stockage : "pbkdf2$<iterations>$<sel_b64>$<hash_b64>"

use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use rand::rngs::OsRng;
use sha2::Sha256;

const ITERATIONS: u32 = 210_000;
const SALT_LEN: usize = 16;
const HASH_LEN: usize = 32;

pub fn hash_password(password: &str) -> String {
    let mut salt = [0u8; SALT_LEN];
    OsRng.fill_bytes(&mut salt);

    let mut hash = [0u8; HASH_LEN];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, ITERATIONS, &mut hash);

    format!(
        "pbkdf2${}${}${}",
        ITERATIONS,
        B64.encode(salt),
        B64.encode(hash)
    )
}

pub fn verify_password(password: &str, stored: &str) -> bool {
    let parts: Vec<&str> = stored.split('$').collect();
    if parts.len() != 4 || parts[0] != "pbkdf2" {
        return false;
    }

    let iterations: u32 = match parts[1].parse() {
        Ok(v) => v,
        Err(_) => return false,
    };
    let salt = match B64.decode(parts[2]) {
        Ok(v) => v,
        Err(_) => return false,
    };
    let expected_hash = match B64.decode(parts[3]) {
        Ok(v) => v,
        Err(_) => return false,
    };

    let mut computed = vec![0u8; expected_hash.len()];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), &salt, iterations, &mut computed);

    // Comparaison en temps constant pour éviter les attaques par timing.
    subtle_compare(&computed, &expected_hash)
}

/// Comparaison en temps constant (évite d'ajouter la crate `subtle` pour
/// une seule comparaison).
fn subtle_compare(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Génère un mot de passe temporaire lisible (majuscules, minuscules,
/// chiffres, un symbole) — utilisé pour les comptes créés par le
/// superadmin et lors d'une réinitialisation.
pub fn generate_temp_password() -> String {
    use rand::seq::SliceRandom;

    const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
    const LOWER: &[u8] = b"abcdefghijkmnpqrstuvwxyz";
    const DIGITS: &[u8] = b"23456789";
    const SYMBOLS: &[u8] = b"!@#$%*";

    let mut rng = rand::thread_rng();
    let mut chars: Vec<u8> = Vec::with_capacity(12);

    chars.push(*UPPER.choose(&mut rng).unwrap());
    chars.push(*LOWER.choose(&mut rng).unwrap());
    chars.push(*DIGITS.choose(&mut rng).unwrap());
    chars.push(*SYMBOLS.choose(&mut rng).unwrap());

    let all: Vec<u8> = [UPPER, LOWER, DIGITS].concat();
    for _ in 0..6 {
        chars.push(*all.choose(&mut rng).unwrap());
    }

    chars.shuffle(&mut rng);
    String::from_utf8(chars).unwrap()
}
