// src/crypto/smart.rs - VERSION CORRIGÉE AVEC anyhow::Result

use serde::{Deserialize, Serialize};
use super::advanced_crypto::{EncryptedData, encrypt_data, decrypt_data};
use anyhow::{Result, anyhow};

// ================================================================
// ENUMS
// ================================================================

#[derive(Debug, Clone, PartialEq)]
pub enum DataSensitivity {
    Public,      // Pas de chiffrement
    Sensitive,   // Chiffrement standard (AES-256-GCM)
    Critical,    // Chiffrement standard (AES-256-GCM) - meme niveau que Sensitive
}

#[derive(Debug, Clone)]
pub enum EncryptionLevel {
    None,
    Standard,
}

// ================================================================
// SMART ENCRYPTION
// ================================================================

pub struct SmartEncryption;

impl SmartEncryption {
    /// Classifie les donnees selon leur sensibilite
    pub fn classify_data(data_type: &str, content: &str) -> DataSensitivity {
        match data_type {
            // DONNEES CRITIQUES
            "student_photo" | "grades" | "medical_records" | "bank_info" 
            | "government_id" | "disciplinary_records" | "fingerprint" 
            | "signature" | "password_hash" => DataSensitivity::Critical,
            
            // DONNEES SENSIBLES  
            "email" | "phone" | "address" | "parent_contact" 
            | "birth_date" | "health_info" | "identity_card" 
            | "social_security" | "bank_account" => DataSensitivity::Sensitive,
            
            // DONNEES PUBLIQUES
            "name" | "class_level" | "hobbies" | "subjects"
            | "schedule" | "cafeteria_menu" | "teacher_name" 
            | "classroom" | "school_name" | "logo" => DataSensitivity::Public,
            
            _ => {
                // Detection automatique basee sur le contenu
                if Self::contains_sensitive_info(content) {
                    DataSensitivity::Sensitive
                } else {
                    DataSensitivity::Public
                }
            }
        }
    }
    
    fn contains_sensitive_info(content: &str) -> bool {
        let sensitive_keywords = [
            "note", "grade", "medical", "allergy", "treatment",
            "bank", "account", "password", "secret", "confidential",
            "identifiant", "matricule", "cin", "passport", "visa"
        ];
        
        sensitive_keywords.iter().any(|&keyword| 
            content.to_lowercase().contains(keyword)
        )
    }
    
    /// Chiffre intelligemment les donnees selon leur sensibilite
    pub fn encrypt_smart(
        data: &[u8], 
        sensitivity: DataSensitivity,
        key: &[u8]
    ) -> Result<Vec<u8>> {
        match sensitivity {
            DataSensitivity::Public => {
                // Pas de chiffrement, marqueur PUBLIC:
                let mut result = Vec::with_capacity(7 + data.len());
                result.extend_from_slice(b"PUBLIC:");
                result.extend_from_slice(data);
                Ok(result)
            }
            
            DataSensitivity::Sensitive | DataSensitivity::Critical => {
                // AES-256-GCM standard pour les deux niveaux
                let encrypted = encrypt_data(data, key)?;
                let serialized = serde_json::to_vec(&encrypted)?;
                Ok(serialized)
            }
        }
    }
    
    /// Dechiffre intelligemment les donnees
    pub fn decrypt_smart(
        encrypted_data: &[u8],
        key: &[u8]
    ) -> Result<(Vec<u8>, EncryptionLevel)> {
        // 1. Verifier si c'est des donnees publiques
        if encrypted_data.starts_with(b"PUBLIC:") {
            let original_data = &encrypted_data[7..];
            return Ok((original_data.to_vec(), EncryptionLevel::None));
        }
        
        // 2. Essayer de dechiffrer comme EncryptedData
        if let Ok(standard_encrypted) = serde_json::from_slice::<EncryptedData>(encrypted_data) {
            let decrypted = decrypt_data(&standard_encrypted, key)?;
            return Ok((decrypted, EncryptionLevel::Standard));
        }
        
        // 3. Format inconnu
        Err(anyhow!("Impossible de dechiffrer - format inconnu"))
    }
    
    /// Calcule les statistiques de taille
    pub fn get_size_stats(encrypted_data: &[u8]) -> (usize, Option<f64>) {
        let encrypted_size = encrypted_data.len();
        
        if encrypted_data.starts_with(b"PUBLIC:") {
            let original_size = encrypted_size - 7;
            let overhead = (encrypted_size as f64 / original_size as f64) - 1.0;
            (original_size, Some(overhead))
        } else {
            // Estimation approximative
            let original_size = encrypted_size.saturating_sub(50);
            (original_size, None)
        }
    }
}

// ================================================================
// TESTS
// ================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::crypto::advanced_crypto::generate_secure_key;

    #[test]
    fn test_public_data() {
        let key = generate_secure_key();
        let data = b"Student Name";
        
        let encrypted = SmartEncryption::encrypt_smart(
            data,
            DataSensitivity::Public,
            &key
        ).unwrap();
        
        assert!(encrypted.starts_with(b"PUBLIC:"));
        
        let (decrypted, level) = SmartEncryption::decrypt_smart(&encrypted, &key).unwrap();
        assert_eq!(data, decrypted.as_slice());
        assert!(matches!(level, EncryptionLevel::None));
    }

    #[test]
    fn test_sensitive_data() {
        let key = generate_secure_key();
        let data = b"note_eleve=15/20";
        
        let encrypted = SmartEncryption::encrypt_smart(
            data,
            DataSensitivity::Sensitive,
            &key
        ).unwrap();
        
        assert!(!encrypted.starts_with(b"PUBLIC:"));
        
        let (decrypted, level) = SmartEncryption::decrypt_smart(&encrypted, &key).unwrap();
        assert_eq!(data, decrypted.as_slice());
        assert!(matches!(level, EncryptionLevel::Standard));
    }

    #[test]
    fn test_classification() {
        let sensitivity = SmartEncryption::classify_data("grades", "15/20");
        assert!(matches!(sensitivity, DataSensitivity::Critical));
        
        let sensitivity = SmartEncryption::classify_data("email", "test@school.com");
        assert!(matches!(sensitivity, DataSensitivity::Sensitive));
        
        let sensitivity = SmartEncryption::classify_data("name", "Jean Dupont");
        assert!(matches!(sensitivity, DataSensitivity::Public));
    }

    #[test]
    fn test_encrypt_smart_with_different_sensitivity() {
        let key = generate_secure_key();
        
        // Test Public
        let public_data = b"Public Info";
        let encrypted_public = SmartEncryption::encrypt_smart(
            public_data,
            DataSensitivity::Public,
            &key
        ).unwrap();
        assert!(encrypted_public.starts_with(b"PUBLIC:"));
        
        // Test Sensitive
        let sensitive_data = b"Sensitive Info";
        let encrypted_sensitive = SmartEncryption::encrypt_smart(
            sensitive_data,
            DataSensitivity::Sensitive,
            &key
        ).unwrap();
        assert!(!encrypted_sensitive.starts_with(b"PUBLIC:"));
        
        // Test Critical
        let critical_data = b"Critical Info";
        let encrypted_critical = SmartEncryption::encrypt_smart(
            critical_data,
            DataSensitivity::Critical,
            &key
        ).unwrap();
        assert!(!encrypted_critical.starts_with(b"PUBLIC:"));
    }

    #[test]
    fn test_decrypt_smart_public() {
        let key = generate_secure_key();
        let original = b"Hello World";
        let encrypted = SmartEncryption::encrypt_smart(
            original,
            DataSensitivity::Public,
            &key
        ).unwrap();
        
        let (decrypted, level) = SmartEncryption::decrypt_smart(&encrypted, &key).unwrap();
        assert_eq!(original, decrypted.as_slice());
        assert!(matches!(level, EncryptionLevel::None));
    }

    #[test]
    fn test_decrypt_smart_sensitive() {
        let key = generate_secure_key();
        let original = b"Secret Data";
        let encrypted = SmartEncryption::encrypt_smart(
            original,
            DataSensitivity::Sensitive,
            &key
        ).unwrap();
        
        let (decrypted, level) = SmartEncryption::decrypt_smart(&encrypted, &key).unwrap();
        assert_eq!(original, decrypted.as_slice());
        assert!(matches!(level, EncryptionLevel::Standard));
    }

    #[test]
    fn test_decrypt_smart_wrong_key() {
        let key1 = generate_secure_key();
        let key2 = generate_secure_key();
        let original = b"Secret Data";
        
        let encrypted = SmartEncryption::encrypt_smart(
            original,
            DataSensitivity::Sensitive,
            &key1
        ).unwrap();
        
        let result = SmartEncryption::decrypt_smart(&encrypted, &key2);
        assert!(result.is_err());
    }

    #[test]
    fn test_get_size_stats() {
        let key = generate_secure_key();
        let data = b"Hello World";
        
        let encrypted = SmartEncryption::encrypt_smart(
            data,
            DataSensitivity::Public,
            &key
        ).unwrap();
        
        let (original_size, overhead) = SmartEncryption::get_size_stats(&encrypted);
        assert_eq!(original_size, data.len());
        assert!(overhead.is_some());
    }

    #[test]
    fn test_contains_sensitive_info() {
        assert!(SmartEncryption::contains_sensitive_info("This is a note"));
        assert!(SmartEncryption::contains_sensitive_info("My grade is 15/20"));
        assert!(SmartEncryption::contains_sensitive_info("Medical record"));
        assert!(SmartEncryption::contains_sensitive_info("Bank account"));
        assert!(SmartEncryption::contains_sensitive_info("Password: 12345"));
        assert!(!SmartEncryption::contains_sensitive_info("Hello World"));
        assert!(!SmartEncryption::contains_sensitive_info("School name"));
    }

    #[test]
    fn test_encrypt_smart_empty_data() {
        let key = generate_secure_key();
        let data = b"";
        
        let encrypted = SmartEncryption::encrypt_smart(
            data,
            DataSensitivity::Public,
            &key
        ).unwrap();
        
        assert!(encrypted.starts_with(b"PUBLIC:"));
        assert_eq!(encrypted.len(), 7);
        
        let (decrypted, level) = SmartEncryption::decrypt_smart(&encrypted, &key).unwrap();
        assert_eq!(data, decrypted.as_slice());
        assert!(matches!(level, EncryptionLevel::None));
    }

    #[test]
    fn test_encrypt_smart_large_data() {
        let key = generate_secure_key();
        let data = b"This is a longer piece of data that should be encrypted properly with AES-256-GCM. It contains enough characters to test the encryption thoroughly.";
        
        let encrypted = SmartEncryption::encrypt_smart(
            data,
            DataSensitivity::Sensitive,
            &key
        ).unwrap();
        
        assert!(!encrypted.starts_with(b"PUBLIC:"));
        
        let (decrypted, level) = SmartEncryption::decrypt_smart(&encrypted, &key).unwrap();
        assert_eq!(data, decrypted.as_slice());
        assert!(matches!(level, EncryptionLevel::Standard));
    }
}