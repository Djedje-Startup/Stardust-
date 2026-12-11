// src/crypto/mod.rs - STARDUST
// ✅ VERSION COMPLÈTE AVEC TOUS LES MODULES

pub mod advanced_crypto;
pub mod smart;
pub mod crypto_key_manager;
pub mod ed25519;
pub mod blind_index;


pub use advanced_crypto::{
    EncryptedData,
    encrypt_data,
    decrypt_data,
    generate_secure_key,
    generate_secure_key_64,
    derive_key_from_password,
    generate_salt,
    encrypt_data_with_password,
    decrypt_data_with_password,
};
pub use smart::{
    SmartEncryption,
    DataSensitivity,
    EncryptionLevel,
};
pub use crypto_key_manager::{
    CryptoKeyManager,
    CryptoKey,
};
pub use ed25519::LicenseSigner;
pub use blind_index::compute_blind_index;