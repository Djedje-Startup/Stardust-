// src/crypto/advanced_crypto.rs - VERSION CORRIGÉE AVEC anyhow::Result

use serde::{Deserialize, Serialize};
use base64::{Engine as _, engine::general_purpose::STANDARD as base64_engine};
use rand::{RngCore, rngs::OsRng};
use aes_gcm::{Aes256Gcm, KeyInit, Nonce};
use aes_gcm::aead::Aead;
use anyhow::{Result, anyhow};

// ================================================================
// STRUCTURE DE DONNÉES CHIFFRÉES - FORMAT COMPACT
// ================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EncryptedData {
    pub data: String,      // Données chiffrées (Base64)
    pub nonce: String,     // Nonce 12 octets (Base64)
    pub version: u32,      // Version du format (3)
}

// ================================================================
// GÉNÉRATION DE CLÉ
// ================================================================

/// Génère une clé sécurisée de 32 octets (AES-256)
pub fn generate_secure_key() -> [u8; 32] {
    let mut key = [0u8; 32];
    OsRng.fill_bytes(&mut key);
    key
}

/// Génère une clé de 64 octets (pour compatibilité avec l'ancien code)
pub fn generate_secure_key_64() -> [u8; 64] {
    let mut key = [0u8; 64];
    OsRng.fill_bytes(&mut key);
    key
}

// ================================================================
// CHIFFREMENT - AES-256-GCM (STANDARD NIST)
// ================================================================

pub fn encrypt_data(data: &[u8], key: &[u8]) -> Result<EncryptedData> {
    if key.len() < 32 {
        return Err(anyhow!("La cle doit faire au moins 32 octets (AES-256)"));
    }

    let mut nonce_bytes = [0u8; 12];
    OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);

    let cipher = Aes256Gcm::new_from_slice(&key[..32])
        .map_err(|e| anyhow!("Erreur creation cipher AES-GCM: {}", e))?;

    let encrypted_data = cipher.encrypt(nonce, data)
        .map_err(|e| anyhow!("Erreur chiffrement AES-GCM: {}", e))?;

    Ok(EncryptedData {
        data: base64_engine.encode(&encrypted_data),
        nonce: base64_engine.encode(nonce_bytes),
        version: 3,
    })
}

// ================================================================
// DÉCHIFFREMENT - AES-256-GCM
// ================================================================

pub fn decrypt_data(encrypted: &EncryptedData, key: &[u8]) -> Result<Vec<u8>> {
    if key.len() < 32 {
        return Err(anyhow!("La cle doit faire au moins 32 octets (AES-256)"));
    }

    let encrypted_data = base64_engine.decode(&encrypted.data)?;
    let nonce_bytes = base64_engine.decode(&encrypted.nonce)?;

    if nonce_bytes.len() != 12 {
        return Err(anyhow!("Nonce invalide - doit faire 12 octets"));
    }

    let nonce = Nonce::from_slice(&nonce_bytes);

    let cipher = Aes256Gcm::new_from_slice(&key[..32])
        .map_err(|e| anyhow!("Erreur creation cipher AES-GCM: {}", e))?;

    let decrypted = cipher.decrypt(nonce, encrypted_data.as_ref())
        .map_err(|e| anyhow!("Erreur dechiffrement AES-GCM: {}", e))?;

    Ok(decrypted)
}

// ================================================================
// VARIANTE AVEC DÉRIVATION DE CLÉ (PBKDF2)
// ================================================================

use pbkdf2::pbkdf2_hmac;
use sha2::Sha256;

pub fn derive_key_from_password(password: &str, salt: &[u8]) -> [u8; 32] {
    let mut key = [0u8; 32];
    pbkdf2_hmac::<Sha256>(password.as_bytes(), salt, 100_000, &mut key);
    key
}

pub fn generate_salt() -> [u8; 32] {
    let mut salt = [0u8; 32];
    OsRng.fill_bytes(&mut salt);
    salt
}

pub fn encrypt_data_with_password(
    data: &[u8],
    password: &str,
    salt: &[u8],
) -> Result<EncryptedData> {
    let key = derive_key_from_password(password, salt);
    encrypt_data(data, &key)
}

pub fn decrypt_data_with_password(
    encrypted: &EncryptedData,
    password: &str,
    salt: &[u8],
) -> Result<Vec<u8>> {
    let key = derive_key_from_password(password, salt);
    decrypt_data(encrypted, &key)
}

// ================================================================
// TESTS
// ================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encrypt_decrypt() {
        let key = generate_secure_key();
        let data = b"Hello, World! This is a test message.";

        let encrypted = encrypt_data(data, &key).unwrap();
        let decrypted = decrypt_data(&encrypted, &key).unwrap();

        assert_eq!(data, decrypted.as_slice());
    }

    #[test]
    fn test_encrypt_decrypt_with_password() {
        let password = "MonSuperMotDePasse";
        let salt = generate_salt();
        let data = b"Sensitive data to protect.";

        let encrypted = encrypt_data_with_password(data, password, &salt).unwrap();
        let decrypted = decrypt_data_with_password(&encrypted, password, &salt).unwrap();

        assert_eq!(data, decrypted.as_slice());
    }

    #[test]
    fn test_wrong_key_fails() {
        let key1 = generate_secure_key();
        let key2 = generate_secure_key();
        let data = b"Test data";

        let encrypted = encrypt_data(data, &key1).unwrap();
        let result = decrypt_data(&encrypted, &key2);

        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_key_length() {
        let key = [0u8; 16];
        let data = b"Test data";

        let result = encrypt_data(data, &key);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("32 octets"));
    }

    #[test]
    fn test_invalid_nonce() {
        let key = generate_secure_key();
        let data = b"Test data";

        let encrypted = encrypt_data(data, &key).unwrap();
        
        let mut corrupted = encrypted.clone();
        corrupted.nonce = base64_engine.encode(b"short");

        let result = decrypt_data(&corrupted, &key);
        assert!(result.is_err());
        assert!(result.unwrap_err().to_string().contains("12 octets"));
    }

    #[test]
    fn test_corrupted_data_fails() {
        let key = generate_secure_key();
        let data = b"Test data";

        let encrypted = encrypt_data(data, &key).unwrap();
        
        let mut corrupted = encrypted;
        corrupted.data = base64_engine.encode(b"corrupted data");

        let result = decrypt_data(&corrupted, &key);
        assert!(result.is_err());
    }
}