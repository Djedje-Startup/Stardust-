// src/models/etablissement.rs - AVEC CHIFFREMENT (CORRIGÉ DÉFINITIVEMENT)
// ✅ CORRIGÉ : decrypt_or_raw ne fait plus l'hypothèse erronée "texte
//    imprimable = déjà en clair" (un JSON chiffré base64 EST du texte
//    ASCII imprimable, donc cette heuristique empêchait tout déchiffrement
//    réel). On tente toujours le vrai déchiffrement en premier.

use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use anyhow::{Result, anyhow};
use crate::crypto::{SmartEncryption, DataSensitivity};
use log::info;

#[derive(Debug, Serialize, Deserialize, Clone, FromRow)]
pub struct Etablissement {
    pub id_etablissement: String,
    pub nom: String,
    pub sigle: Option<String>,
    pub numero_agrement: String,
    pub numero_fiscal: String,
    pub registre_commerciale: Option<String>,
    pub type_etablissement: String,
    pub statut_juridique: String,
    pub pays: String,
    pub region: String,
    pub ville: String,
    pub commune: Option<String>,
    pub quartier: Option<String>,
    pub adresse: String,
    pub code_postal: Option<String>,
    pub telephone_principal: String,
    pub telephone_secondaire: Option<String>,
    pub email: Option<String>,
    pub site_web: Option<String>,
    pub annee_scolaire_debut: String,
    pub annee_scolaire_fin: String,
    pub statut: String,
    pub date_creation: String,
    pub date_modification: Option<String>,
    pub synced: i64,
    pub sync_date: Option<String>,
}

impl Etablissement {
    /// ✅ Génère un ID si vide
    pub fn ensure_id(&mut self) {
        if self.id_etablissement.is_empty() {
            self.id_etablissement = Uuid::new_v4().to_string();
        }
    }

    /// ✅ Vérifie si l'ID est valide
    pub fn has_valid_id(&self) -> bool {
        !self.id_etablissement.is_empty()
    }

    /// ✅ Retourne le nom d'affichage avec sigle
    pub fn display_name(&self) -> String {
        if let Some(sigle) = &self.sigle {
            format!("{} ({})", self.nom, sigle)
        } else {
            self.nom.clone()
        }
    }

    /// ✅ Formate le numéro de téléphone
    pub fn formatted_phone(&self) -> String {
        let phone = self.telephone_principal.trim();
        if phone.starts_with('+') {
            phone.to_string()
        } else if phone.starts_with('0') {
            format!("+225{}", &phone[1..])
        } else {
            format!("+225{}", phone)
        }
    }

    /// ✅ Vérifie si l'établissement est actif
    pub fn is_active(&self) -> bool {
        self.statut == "ACTIF"
    }

    /// ✅ Chiffre l'établissement pour stockage (champs CHECK en clair)
    pub fn encrypt(&self, key: &[u8]) -> Result<EtablissementEncrypted> {
        // ✅ Normaliser les valeurs AVANT stockage
        let type_etablissement = self.type_etablissement.to_uppercase();
        let statut_juridique = self.statut_juridique.to_uppercase();
        let statut = self.statut.to_uppercase();
        
        // ✅ Forcer les valeurs valides
        let type_etablissement = if ["PUBLIC", "PRIVE", "MIXTE"].contains(&type_etablissement.as_str()) {
            type_etablissement
        } else {
            "PRIVE".to_string()
        };
        
        let statut_juridique = if ["SARL", "SA", "ASSOCIATION", "GIE", "AUTRE"].contains(&statut_juridique.as_str()) {
            statut_juridique
        } else {
            "AUTRE".to_string()
        };
        
        let statut = if ["ACTIF", "INACTIF", "EN_ATTENTE"].contains(&statut.as_str()) {
            statut
        } else {
            "ACTIF".to_string()
        };
        
        info!("🔐 ENCRYPT - Valeurs normalisées (en clair):");
        info!("   type_etablissement: '{}'", type_etablissement);
        info!("   statut_juridique: '{}'", statut_juridique);
        info!("   statut: '{}'", statut);
        
        Ok(EtablissementEncrypted {
            id_etablissement: self.id_etablissement.clone(),
            // ✅ Champs chiffrés
            nom: SmartEncryption::encrypt_smart(self.nom.as_bytes(), DataSensitivity::Sensitive, key)?,
            sigle: self.sigle.as_ref()
                .map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key))
                .transpose()?,
            numero_agrement: SmartEncryption::encrypt_smart(self.numero_agrement.as_bytes(), DataSensitivity::Sensitive, key)?,
            numero_fiscal: SmartEncryption::encrypt_smart(self.numero_fiscal.as_bytes(), DataSensitivity::Sensitive, key)?,
            registre_commerciale: self.registre_commerciale.as_ref()
                .map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key))
                .transpose()?,
            // ❌ EN CLAIR (CHECK constraints)
            type_etablissement: type_etablissement,
            statut_juridique: statut_juridique,
            // ✅ Champs chiffrés
            pays: SmartEncryption::encrypt_smart(self.pays.as_bytes(), DataSensitivity::Sensitive, key)?,
            region: SmartEncryption::encrypt_smart(self.region.as_bytes(), DataSensitivity::Sensitive, key)?,
            ville: SmartEncryption::encrypt_smart(self.ville.as_bytes(), DataSensitivity::Sensitive, key)?,
            commune: self.commune.as_ref()
                .map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key))
                .transpose()?,
            quartier: self.quartier.as_ref()
                .map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key))
                .transpose()?,
            adresse: SmartEncryption::encrypt_smart(self.adresse.as_bytes(), DataSensitivity::Sensitive, key)?,
            code_postal: self.code_postal.as_ref()
                .map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key))
                .transpose()?,
            telephone_principal: SmartEncryption::encrypt_smart(self.telephone_principal.as_bytes(), DataSensitivity::Sensitive, key)?,
            telephone_secondaire: self.telephone_secondaire.as_ref()
                .map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key))
                .transpose()?,
            email: self.email.as_ref()
                .map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Sensitive, key))
                .transpose()?,
            site_web: self.site_web.as_ref()
                .map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Public, key))
                .transpose()?,
            annee_scolaire_debut: SmartEncryption::encrypt_smart(self.annee_scolaire_debut.as_bytes(), DataSensitivity::Public, key)?,
            annee_scolaire_fin: SmartEncryption::encrypt_smart(self.annee_scolaire_fin.as_bytes(), DataSensitivity::Public, key)?,
            // ❌ EN CLAIR (CHECK constraints)
            statut: statut,
            // ✅ Champs chiffrés
            date_creation: SmartEncryption::encrypt_smart(self.date_creation.as_bytes(), DataSensitivity::Public, key)?,
            date_modification: self.date_modification.as_ref()
                .map(|s| SmartEncryption::encrypt_smart(s.as_bytes(), DataSensitivity::Public, key))
                .transpose()?,
            synced: self.synced,
            sync_date: self.sync_date.clone(),
        })
    }
}

// ================================================================
// VERSION CHIFFRÉE POUR LE STOCKAGE
// ================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EtablissementEncrypted {
    // ✅ id_etablissement reste en clair (identifiant)
    pub id_etablissement: String,
    // ✅ Champs chiffrés
    pub nom: Vec<u8>,
    pub sigle: Option<Vec<u8>>,
    pub numero_agrement: Vec<u8>,
    pub numero_fiscal: Vec<u8>,
    pub registre_commerciale: Option<Vec<u8>>,
    // ❌ EN CLAIR (CHECK constraints)
    pub type_etablissement: String,
    pub statut_juridique: String,
    // ✅ Champs chiffrés
    pub pays: Vec<u8>,
    pub region: Vec<u8>,
    pub ville: Vec<u8>,
    pub commune: Option<Vec<u8>>,
    pub quartier: Option<Vec<u8>>,
    pub adresse: Vec<u8>,
    pub code_postal: Option<Vec<u8>>,
    pub telephone_principal: Vec<u8>,
    pub telephone_secondaire: Option<Vec<u8>>,
    pub email: Option<Vec<u8>>,
    pub site_web: Option<Vec<u8>>,
    pub annee_scolaire_debut: Vec<u8>,
    pub annee_scolaire_fin: Vec<u8>,
    // ❌ EN CLAIR (CHECK constraints)
    pub statut: String,
    // ✅ Champs chiffrés
    pub date_creation: Vec<u8>,
    pub date_modification: Option<Vec<u8>>,
    // ✅ Ces champs restent en clair (compteurs/dates)
    pub synced: i64,
    pub sync_date: Option<String>,
}

impl EtablissementEncrypted {
    /// ✅ CORRIGÉ : on tente TOUJOURS le vrai déchiffrement en premier.
    ///    On ne retombe sur les octets bruts qu'en cas d'échec réel de
    ///    SmartEncryption::decrypt_smart (ex: donnée historique déjà en
    ///    clair, ou format vraiment invalide) — jamais sur la base d'une
    ///    supposition "ça ressemble à du texte imprimable", qui matchait
    ///    à tort n'importe quel JSON chiffré (base64 + JSON = toujours
    ///    composé de caractères ASCII imprimables).
    /// ⚠️ Une erreur ici est PROPAGÉE (jamais masquée) : voir le commentaire
    /// équivalent dans models/licence.rs::decrypt_or_raw — retomber
    /// silencieusement sur les octets bruts en cas d'échec réel affichait
    /// des données illisibles sans jamais signaler d'erreur ("bug endormi").
    fn decrypt_or_raw(data: &[u8], key: &[u8]) -> Result<Vec<u8>> {
        if data.is_empty() {
            return Ok(Vec::new());
        }

        match SmartEncryption::decrypt_smart(data, key) {
            Ok((decrypted, _)) => Ok(decrypted),
            Err(e) => {
                log::error!("❌ Échec de déchiffrement établissement (clé invalide ou donnée corrompue): {}", e);
                Err(anyhow!("Échec de déchiffrement: {}", e))
            }
        }
    }

    /// ✅ Déchiffre l'établissement
    pub fn decrypt(&self, key: &[u8]) -> Result<Etablissement> {
        let nom_bytes = Self::decrypt_or_raw(&self.nom, key)?;
        let nom = String::from_utf8(nom_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour nom: {}", e))?;

        let sigle = if let Some(ref s) = self.sigle {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .map_err(|e| anyhow!("Erreur conversion UTF-8 pour sigle: {}", e))?)
        } else { None };

        let numero_agrement_bytes = Self::decrypt_or_raw(&self.numero_agrement, key)?;
        let numero_agrement = String::from_utf8(numero_agrement_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour numero_agrement: {}", e))?;

        let numero_fiscal_bytes = Self::decrypt_or_raw(&self.numero_fiscal, key)?;
        let numero_fiscal = String::from_utf8(numero_fiscal_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour numero_fiscal: {}", e))?;

        let registre_commerciale = if let Some(ref s) = self.registre_commerciale {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .map_err(|e| anyhow!("Erreur conversion UTF-8 pour registre_commerciale: {}", e))?)
        } else { None };

        // ✅ EN CLAIR
        let type_etablissement = self.type_etablissement.clone();
        let statut_juridique = self.statut_juridique.clone();

        let pays_bytes = Self::decrypt_or_raw(&self.pays, key)?;
        let pays = String::from_utf8(pays_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour pays: {}", e))?;

        let region_bytes = Self::decrypt_or_raw(&self.region, key)?;
        let region = String::from_utf8(region_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour region: {}", e))?;

        let ville_bytes = Self::decrypt_or_raw(&self.ville, key)?;
        let ville = String::from_utf8(ville_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour ville: {}", e))?;

        let commune = if let Some(ref s) = self.commune {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .map_err(|e| anyhow!("Erreur conversion UTF-8 pour commune: {}", e))?)
        } else { None };

        let quartier = if let Some(ref s) = self.quartier {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .map_err(|e| anyhow!("Erreur conversion UTF-8 pour quartier: {}", e))?)
        } else { None };

        let adresse_bytes = Self::decrypt_or_raw(&self.adresse, key)?;
        let adresse = String::from_utf8(adresse_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour adresse: {}", e))?;

        let code_postal = if let Some(ref s) = self.code_postal {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .map_err(|e| anyhow!("Erreur conversion UTF-8 pour code_postal: {}", e))?)
        } else { None };

        let telephone_principal_bytes = Self::decrypt_or_raw(&self.telephone_principal, key)?;
        let telephone_principal = String::from_utf8(telephone_principal_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour telephone_principal: {}", e))?;

        let telephone_secondaire = if let Some(ref s) = self.telephone_secondaire {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .map_err(|e| anyhow!("Erreur conversion UTF-8 pour telephone_secondaire: {}", e))?)
        } else { None };

        let email = if let Some(ref s) = self.email {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .map_err(|e| anyhow!("Erreur conversion UTF-8 pour email: {}", e))?)
        } else { None };

        let site_web = if let Some(ref s) = self.site_web {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .map_err(|e| anyhow!("Erreur conversion UTF-8 pour site_web: {}", e))?)
        } else { None };

        let annee_scolaire_debut_bytes = Self::decrypt_or_raw(&self.annee_scolaire_debut, key)?;
        let annee_scolaire_debut = String::from_utf8(annee_scolaire_debut_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour annee_scolaire_debut: {}", e))?;

        let annee_scolaire_fin_bytes = Self::decrypt_or_raw(&self.annee_scolaire_fin, key)?;
        let annee_scolaire_fin = String::from_utf8(annee_scolaire_fin_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour annee_scolaire_fin: {}", e))?;

        // ✅ EN CLAIR
        let statut = self.statut.clone();

        let date_creation_bytes = Self::decrypt_or_raw(&self.date_creation, key)?;
        let date_creation = String::from_utf8(date_creation_bytes)
            .map_err(|e| anyhow!("Erreur conversion UTF-8 pour date_creation: {}", e))?;

        let date_modification = if let Some(ref s) = self.date_modification {
            let dec = Self::decrypt_or_raw(s, key)?;
            Some(String::from_utf8(dec)
                .map_err(|e| anyhow!("Erreur conversion UTF-8 pour date_modification: {}", e))?)
        } else { None };

        Ok(Etablissement {
            id_etablissement: self.id_etablissement.clone(),
            nom,
            sigle,
            numero_agrement,
            numero_fiscal,
            registre_commerciale,
            type_etablissement,
            statut_juridique,
            pays,
            region,
            ville,
            commune,
            quartier,
            adresse,
            code_postal,
            telephone_principal,
            telephone_secondaire,
            email,
            site_web,
            annee_scolaire_debut,
            annee_scolaire_fin,
            statut,
            date_creation,
            date_modification,
            synced: self.synced,
            sync_date: self.sync_date.clone(),
        })
    }
}

// ================================================================
// EtablissementInfo - Version simplifiée pour les fichiers .licpkg
// ================================================================

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct EtablissementInfo {
    pub id_etablissement: String,
    pub nom: String,
    pub sigle: Option<String>,
    pub numero_agrement: String,
    pub numero_fiscal: String,
    pub registre_commerciale: Option<String>,
    pub type_etablissement: String,
    pub statut_juridique: String,
    pub pays: String,
    pub region: String,
    pub ville: String,
    pub commune: Option<String>,
    pub quartier: Option<String>,
    pub adresse: String,
    pub code_postal: Option<String>,
    pub telephone_principal: String,
    pub telephone_secondaire: Option<String>,
    pub email: Option<String>,
    pub site_web: Option<String>,
    pub annee_scolaire_debut: String,
    pub annee_scolaire_fin: String,
    pub statut: String,
}

impl EtablissementInfo {
    /// ✅ Convertit en Etablissement complet
    pub fn to_etablissement(&self) -> Etablissement {
        let now = chrono::Utc::now().to_rfc3339();
        
        Etablissement {
            id_etablissement: self.id_etablissement.clone(),
            nom: self.nom.clone(),
            sigle: self.sigle.clone(),
            numero_agrement: self.numero_agrement.clone(),
            numero_fiscal: self.numero_fiscal.clone(),
            registre_commerciale: self.registre_commerciale.clone(),
            type_etablissement: self.type_etablissement.clone(),
            statut_juridique: self.statut_juridique.clone(),
            pays: self.pays.clone(),
            region: self.region.clone(),
            ville: self.ville.clone(),
            commune: self.commune.clone(),
            quartier: self.quartier.clone(),
            adresse: self.adresse.clone(),
            code_postal: self.code_postal.clone(),
            telephone_principal: self.telephone_principal.clone(),
            telephone_secondaire: self.telephone_secondaire.clone(),
            email: self.email.clone(),
            site_web: self.site_web.clone(),
            annee_scolaire_debut: self.annee_scolaire_debut.clone(),
            annee_scolaire_fin: self.annee_scolaire_fin.clone(),
            statut: self.statut.clone(),
            date_creation: now,
            date_modification: None,
            synced: 0,
            sync_date: None,
        }
    }
    
    /// ✅ Assure que l'ID existe
    pub fn ensure_id(&mut self) {
        if self.id_etablissement.is_empty() {
            self.id_etablissement = Uuid::new_v4().to_string();
        }
    }
    
    /// ✅ Vérifie la validité des données
    pub fn is_valid(&self) -> bool {
        !self.nom.is_empty() 
            && !self.id_etablissement.is_empty()
            && !self.numero_agrement.is_empty()
            && !self.numero_fiscal.is_empty()
            && !self.telephone_principal.is_empty()
    }
}

// ================================================================
// TESTS
// ================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_etablissement_ensure_id() {
        let mut etab = Etablissement {
            id_etablissement: String::new(),
            nom: "Test".to_string(),
            sigle: None,
            numero_agrement: "AGR-123".to_string(),
            numero_fiscal: "FISC-123".to_string(),
            registre_commerciale: None,
            type_etablissement: "PRIVE".to_string(),
            statut_juridique: "SARL".to_string(),
            pays: "CI".to_string(),
            region: "Abidjan".to_string(),
            ville: "Abidjan".to_string(),
            commune: None,
            quartier: None,
            adresse: "123 Rue Test".to_string(),
            code_postal: None,
            telephone_principal: "07000000".to_string(),
            telephone_secondaire: None,
            email: None,
            site_web: None,
            annee_scolaire_debut: "2025".to_string(),
            annee_scolaire_fin: "2026".to_string(),
            statut: "ACTIF".to_string(),
            date_creation: chrono::Utc::now().to_rfc3339(),
            date_modification: None,
            synced: 0,
            sync_date: None,
        };
        
        assert!(!etab.has_valid_id());
        etab.ensure_id();
        assert!(etab.has_valid_id());
    }

    #[test]
    fn test_etablissement_display_name() {
        let etab = Etablissement {
            id_etablissement: "id-123".to_string(),
            nom: "École Test".to_string(),
            sigle: Some("ET".to_string()),
            numero_agrement: "AGR-123".to_string(),
            numero_fiscal: "FISC-123".to_string(),
            registre_commerciale: None,
            type_etablissement: "PRIVE".to_string(),
            statut_juridique: "SARL".to_string(),
            pays: "CI".to_string(),
            region: "Abidjan".to_string(),
            ville: "Abidjan".to_string(),
            commune: None,
            quartier: None,
            adresse: "123 Rue Test".to_string(),
            code_postal: None,
            telephone_principal: "07000000".to_string(),
            telephone_secondaire: None,
            email: None,
            site_web: None,
            annee_scolaire_debut: "2025".to_string(),
            annee_scolaire_fin: "2026".to_string(),
            statut: "ACTIF".to_string(),
            date_creation: chrono::Utc::now().to_rfc3339(),
            date_modification: None,
            synced: 0,
            sync_date: None,
        };
        
        assert_eq!(etab.display_name(), "École Test (ET)");
        
        let etab_no_sigle = Etablissement {
            sigle: None,
            ..etab
        };
        assert_eq!(etab_no_sigle.display_name(), "École Test");
    }

    #[test]
    fn test_etablissement_formatted_phone() {
        let mut etab = Etablissement {
            id_etablissement: "id-123".to_string(),
            nom: "Test".to_string(),
            sigle: None,
            numero_agrement: "AGR-123".to_string(),
            numero_fiscal: "FISC-123".to_string(),
            registre_commerciale: None,
            type_etablissement: "PRIVE".to_string(),
            statut_juridique: "SARL".to_string(),
            pays: "CI".to_string(),
            region: "Abidjan".to_string(),
            ville: "Abidjan".to_string(),
            commune: None,
            quartier: None,
            adresse: "123 Rue Test".to_string(),
            code_postal: None,
            telephone_principal: "07000000".to_string(),
            telephone_secondaire: None,
            email: None,
            site_web: None,
            annee_scolaire_debut: "2025".to_string(),
            annee_scolaire_fin: "2026".to_string(),
            statut: "ACTIF".to_string(),
            date_creation: chrono::Utc::now().to_rfc3339(),
            date_modification: None,
            synced: 0,
            sync_date: None,
        };
        
        assert_eq!(etab.formatted_phone(), "+2257000000");
        
        etab.telephone_principal = "+22570000000".to_string();
        assert_eq!(etab.formatted_phone(), "+22570000000");
    }

    #[test]
    fn test_etablissement_is_active() {
        let mut etab = Etablissement {
            id_etablissement: "id-123".to_string(),
            nom: "Test".to_string(),
            sigle: None,
            numero_agrement: "AGR-123".to_string(),
            numero_fiscal: "FISC-123".to_string(),
            registre_commerciale: None,
            type_etablissement: "PRIVE".to_string(),
            statut_juridique: "SARL".to_string(),
            pays: "CI".to_string(),
            region: "Abidjan".to_string(),
            ville: "Abidjan".to_string(),
            commune: None,
            quartier: None,
            adresse: "123 Rue Test".to_string(),
            code_postal: None,
            telephone_principal: "07000000".to_string(),
            telephone_secondaire: None,
            email: None,
            site_web: None,
            annee_scolaire_debut: "2025".to_string(),
            annee_scolaire_fin: "2026".to_string(),
            statut: "ACTIF".to_string(),
            date_creation: chrono::Utc::now().to_rfc3339(),
            date_modification: None,
            synced: 0,
            sync_date: None,
        };
        
        assert!(etab.is_active());
        
        etab.statut = "INACTIF".to_string();
        assert!(!etab.is_active());
    }
}