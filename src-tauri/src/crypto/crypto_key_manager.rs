// src/crypto/crypto_key_manager.rs - CORRIGÉ : la clé dérive réellement de MASTER_PASSWORD

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use uuid::Uuid;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct CryptoKey {
    pub id: Uuid,
    pub key: [u8; 32],
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub version: u32,
}

#[derive(Clone)]
pub struct CryptoKeyManager {
    keys: HashMap<Uuid, CryptoKey>,
    current_key_id: Uuid,
}

impl CryptoKeyManager {
    pub fn new(master_password: &str) -> Self {
        // ✅ La clé de chiffrement utilisée EST directement dérivée du mot de passe.
        //    C'est ce qui garantit que la même MASTER_PASSWORD redonne la même
        //    clé à chaque démarrage, et donc que les données chiffrées lors
        //    d'une session précédente restent déchiffrables.
        let derived_key = Self::derive_master_key(master_password);

        // ✅ ID déterministe basé sur le mot de passe (pas aléatoire), calculé
        //    via SHA-256 (pas besoin de la feature "v5" du crate uuid).
        let current_key_id = Self::derive_key_id(master_password);

        let current_key = CryptoKey {
            id: current_key_id,
            key: derived_key,
            created_at: chrono::Utc::now(),
            version: 3,
        };

        let mut keys = HashMap::new();
        keys.insert(current_key.id, current_key);

        Self {
            keys,
            current_key_id,
        }
    }

    fn derive_master_key(password: &str) -> [u8; 32] {
        use sha2::{Digest, Sha256};

        let mut hasher = Sha256::new();
        hasher.update(password.as_bytes());
        hasher.update(b"::MASTER_SALT::");
        hasher.update(password.as_bytes());

        let result = hasher.finalize();
        let mut key = [0u8; 32];
        key.copy_from_slice(&result[..32]);
        key
    }

    /// ✅ Dérive un UUID déterministe à partir du mot de passe, sans dépendre
    ///    de la feature "v5" du crate uuid : on prend les 16 premiers octets
    ///    d'un hash SHA-256 distinct (salt différent de derive_master_key).
    fn derive_key_id(password: &str) -> Uuid {
        use sha2::{Digest, Sha256};

        let mut hasher = Sha256::new();
        hasher.update(b"::KEY_ID_SALT::");
        hasher.update(password.as_bytes());

        let result = hasher.finalize();
        let mut bytes = [0u8; 16];
        bytes.copy_from_slice(&result[..16]);
        Uuid::from_bytes(bytes)
    }

    pub fn get_current_key(&self) -> &CryptoKey {
        self.keys.get(&self.current_key_id).unwrap()
    }

    /// ⚠️ La rotation de clé change réellement le contenu chiffré : toute donnée
    /// déjà chiffrée avec l'ancienne clé devient illisible après rotation, sauf à
    /// la déchiffrer avec l'ancienne clé puis la rechiffrer avec la nouvelle.
    /// Cette fonction reste disponible mais doit être utilisée avec précaution
    /// et accompagnée d'une migration explicite des données existantes.
    pub fn rotate_key(&mut self, new_master_password: &str) -> Uuid {
        let derived_key = Self::derive_master_key(new_master_password);
        let new_id = Self::derive_key_id(new_master_password);

        let new_key = CryptoKey {
            id: new_id,
            key: derived_key,
            created_at: chrono::Utc::now(),
            version: 3,
        };

        self.keys.insert(new_id, new_key);
        self.current_key_id = new_id;
        new_id
    }

    pub fn get_key(&self, id: &Uuid) -> Option<&CryptoKey> {
        self.keys.get(id)
    }
}