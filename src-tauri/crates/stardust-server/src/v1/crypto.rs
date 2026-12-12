//! JWS EdDSA compact, preuves DPoP (RFC 9449), empreintes RFC 7638, HMAC des
//! clés de licence, jetons de rafraîchissement. Uniquement `ring` + `sha2`.

use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine as _;
use hmac::{Hmac, Mac};
use ring::rand::{SecureRandom, SystemRandom};
use ring::signature::{Ed25519KeyPair, KeyPair, UnparsedPublicKey, ED25519};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use stardust_contrat::auth::CleJwk;

pub fn b64(o: &[u8]) -> String {
    B64.encode(o)
}
pub fn de_b64(s: &str) -> Option<Vec<u8>> {
    B64.decode(s).ok()
}

pub fn aleatoire<const N: usize>() -> [u8; N] {
    let mut o = [0u8; N];
    SystemRandom::new().fill(&mut o).expect("générateur aléatoire du système indisponible");
    o
}

pub fn sha256(o: &[u8]) -> Vec<u8> {
    Sha256::digest(o).to_vec()
}

/// HMAC-SHA256 de la clé de licence normalisée (spécification 8.1).
pub fn empreinte_cle_licence(cle_hmac: &[u8], cle_normalisee: &str) -> Vec<u8> {
    let mut m = Hmac::<Sha256>::new_from_slice(cle_hmac).expect("HMAC accepte toute longueur");
    m.update(cle_normalisee.as_bytes());
    m.finalize().into_bytes().to_vec()
}

/// Empreinte RFC 7638 d'une clé publique Ed25519 (base64url).
pub fn jkt(cle_publique: &[u8]) -> String {
    let canon = format!(r#"{{"crv":"Ed25519","kty":"OKP","x":"{}"}}"#, b64(cle_publique));
    b64(&sha256(canon.as_bytes()))
}

/// Une clé de signature Ed25519 et son identifiant (`kid`).
pub struct Signataire {
    kid: String,
    paire: Ed25519KeyPair,
}

impl Signataire {
    pub fn depuis_pkcs8(der: &[u8]) -> Result<Self, String> {
        let paire = Ed25519KeyPair::from_pkcs8(der).map_err(|_| "clé PKCS#8 Ed25519 invalide".to_string())?;
        let kid = b64(&sha256(paire.public_key().as_ref())[..12]);
        Ok(Self { kid, paire })
    }

    /// Nouvelle clé (PKCS#8 DER) — pour `generer-cles` et les tests.
    pub fn nouvelle_pkcs8() -> Vec<u8> {
        Ed25519KeyPair::generate_pkcs8(&SystemRandom::new()).expect("génération Ed25519").as_ref().to_vec()
    }

    pub fn kid(&self) -> &str {
        &self.kid
    }
    pub fn publique(&self) -> &[u8] {
        self.paire.public_key().as_ref()
    }

    pub fn jwk(&self) -> CleJwk {
        CleJwk {
            kty: "OKP".into(),
            crv: "Ed25519".into(),
            kid: self.kid.clone(),
            x: b64(self.publique()),
            usage: "sig".into(),
            alg: "EdDSA".into(),
        }
    }

    pub fn signer<T: Serialize>(&self, typ: &str, reclamations: &T) -> String {
        let entete = serde_json::json!({ "alg": "EdDSA", "typ": typ, "kid": self.kid });
        signer_avec(&self.paire, &entete, reclamations)
    }
}

fn signer_avec<T: Serialize>(paire: &Ed25519KeyPair, entete: &serde_json::Value, corps: &T) -> String {
    let h = b64(serde_json::to_string(entete).expect("en-tête").as_bytes());
    let c = b64(serde_json::to_string(corps).expect("réclamations").as_bytes());
    let entree = format!("{h}.{c}");
    let sig = paire.sign(entree.as_bytes());
    format!("{entree}.{}", b64(sig.as_ref()))
}

#[derive(Deserialize)]
struct Entete {
    alg: String,
    typ: Option<String>,
    kid: Option<String>,
    jwk: Option<Jwk>,
}

#[derive(Deserialize)]
struct Jwk {
    kty: String,
    crv: String,
    x: String,
}

fn decouper(jws: &str) -> Option<(&str, &str, &str)> {
    let mut it = jws.split('.');
    let (h, c, s) = (it.next()?, it.next()?, it.next()?);
    if it.next().is_some() {
        return None;
    }
    Some((h, c, s))
}

/// Vérifie un JWS signé par `signataire` ; `typ` et `kid` doivent correspondre.
/// Ne contrôle PAS l'expiration : c'est le rôle de l'appelant.
pub fn verifier<T: DeserializeOwned>(jws: &str, signataire: &Signataire, typ: &str) -> Option<T> {
    let (h, c, s) = decouper(jws)?;
    let entete: Entete = serde_json::from_slice(&de_b64(h)?).ok()?;
    if entete.alg != "EdDSA" || entete.typ.as_deref() != Some(typ) || entete.kid.as_deref() != Some(signataire.kid()) {
        return None;
    }
    UnparsedPublicKey::new(&ED25519, signataire.publique())
        .verify(format!("{h}.{c}").as_bytes(), &de_b64(s)?)
        .ok()?;
    serde_json::from_slice(&de_b64(c)?).ok()
}

/// Réclamations d'une preuve DPoP.
#[derive(Debug, Serialize, Deserialize)]
pub struct ReclamationsDpop {
    pub htm: String,
    pub htu: String,
    pub iat: i64,
    pub jti: String,
}

/// Preuve DPoP vérifiée : clé publique de l'appareil et son empreinte.
#[derive(Debug, Clone)]
pub struct PreuveDpop {
    pub cle_publique: Vec<u8>,
    pub jkt: String,
    pub jti: String,
    pub iat: i64,
}

/// Fenêtre d'acceptation d'une preuve DPoP, en secondes.
pub const FENETRE_DPOP: i64 = 120;

/// Vérifie signature, méthode, URL et fraîcheur d'une preuve DPoP. Le rejeu
/// (`jti`) est contrôlé par l'appelant.
pub fn verifier_dpop(preuve: &str, methode: &str, url: &str, maintenant: i64) -> Option<PreuveDpop> {
    let (h, c, s) = decouper(preuve)?;
    let entete: Entete = serde_json::from_slice(&de_b64(h)?).ok()?;
    if entete.alg != "EdDSA" || entete.typ.as_deref() != Some("dpop+jwt") {
        return None;
    }
    let jwk = entete.jwk?;
    if jwk.kty != "OKP" || jwk.crv != "Ed25519" {
        return None;
    }
    let cle = de_b64(&jwk.x)?;
    if cle.len() != 32 {
        return None;
    }
    UnparsedPublicKey::new(&ED25519, &cle).verify(format!("{h}.{c}").as_bytes(), &de_b64(s)?).ok()?;
    let r: ReclamationsDpop = serde_json::from_slice(&de_b64(c)?).ok()?;
    if r.htm != methode || r.htu != url || (maintenant - r.iat).abs() > FENETRE_DPOP || r.jti.is_empty() || r.jti.len() > 64 {
        return None;
    }
    Some(PreuveDpop { jkt: jkt(&cle), cle_publique: cle, jti: r.jti, iat: r.iat })
}

/// Construit une preuve DPoP (utilisé par les clients et les tests).
pub fn creer_dpop(paire: &Ed25519KeyPair, methode: &str, url: &str, iat: i64) -> String {
    let entete = serde_json::json!({
        "alg": "EdDSA", "typ": "dpop+jwt",
        "jwk": { "kty": "OKP", "crv": "Ed25519", "x": b64(paire.public_key().as_ref()) }
    });
    let jti = b64(&aleatoire::<16>());
    signer_avec(paire, &entete, &ReclamationsDpop { htm: methode.into(), htu: url.into(), iat, jti })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn un_jeton_modifie_ou_signe_par_une_autre_cle_est_refuse() {
        let a = Signataire::depuis_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap();
        let b = Signataire::depuis_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap();
        let j = a.signer("at+jwt", &serde_json::json!({"sub": "x"}));
        assert!(verifier::<serde_json::Value>(&j, &a, "at+jwt").is_some());
        assert!(verifier::<serde_json::Value>(&j, &a, "licence+jwt").is_none());
        assert!(verifier::<serde_json::Value>(&b.signer("at+jwt", &serde_json::json!({"sub": "x"})), &a, "at+jwt").is_none());
        let (h, _, s) = decouper(&j).unwrap();
        let falsifie = format!("{h}.{}.{s}", b64(br#"{"sub":"y"}"#));
        assert!(verifier::<serde_json::Value>(&falsifie, &a, "at+jwt").is_none());
    }

    #[test]
    fn une_preuve_dpop_est_liee_a_la_methode_l_url_et_l_heure() {
        let p = Ed25519KeyPair::from_pkcs8(&Signataire::nouvelle_pkcs8()).unwrap();
        let d = creer_dpop(&p, "POST", "http://h/a", 1000);
        let v = verifier_dpop(&d, "POST", "http://h/a", 1010).expect("valide");
        assert_eq!(v.jkt, jkt(p.public_key().as_ref()));
        assert!(verifier_dpop(&d, "GET", "http://h/a", 1010).is_none());
        assert!(verifier_dpop(&d, "POST", "http://h/b", 1010).is_none());
        assert!(verifier_dpop(&d, "POST", "http://h/a", 1000 + FENETRE_DPOP + 1).is_none());
    }
}

// ---------------------------------------------------------------- TOTP (RFC 6238)

/// Durée d'un pas TOTP, en secondes.
pub const PAS_TOTP: i64 = 30;

/// Code TOTP à 6 chiffres (HMAC-SHA1, imposé par les applications d'authentification).
pub fn code_totp(secret: &[u8], pas: u64) -> u32 {
    let cle = ring::hmac::Key::new(ring::hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let h = ring::hmac::sign(&cle, &pas.to_be_bytes());
    let h = h.as_ref();
    let o = (h[19] & 0x0f) as usize;
    u32::from_be_bytes([h[o] & 0x7f, h[o + 1], h[o + 2], h[o + 3]]) % 1_000_000
}

/// Vérifie `code` sur les pas -1, 0, +1, en refusant tout pas déjà utilisé
/// (anti-rejeu). Rend le pas accepté.
pub fn verifier_totp(secret: &[u8], code: &str, maintenant: i64, dernier_pas: i64) -> Option<i64> {
    let code = code.trim();
    if code.len() != 6 || !code.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let mut accepte = None;
    for d in -1..=1 {
        let pas = maintenant / PAS_TOTP + d;
        let attendu = format!("{:06}", code_totp(secret, pas as u64));
        // comparaison à temps constant
        if egaux_temps_constant(attendu.as_bytes(), code.as_bytes()) && pas > dernier_pas {
            accepte = Some(pas);
        }
    }
    accepte
}

/// Égalité d'octets sans branchement dépendant du contenu.
pub fn egaux_temps_constant(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Adresse `otpauth://` à scanner dans une application d'authentification.
pub fn uri_totp(secret: &[u8], compte: &str) -> String {
    let s = base32::encode(base32::Alphabet::Rfc4648 { padding: false }, secret);
    format!("otpauth://totp/Stardust:{compte}?secret={s}&issuer=Stardust&digits=6&period=30")
}

// ---------------------------------------------------------------- chiffrement au repos

/// AES-256-GCM ; sortie = nonce (12 octets) ‖ chiffré.
pub fn chiffrer(cle: &[u8], clair: &[u8]) -> Vec<u8> {
    use aes_gcm::aead::{Aead, KeyInit};
    let c = aes_gcm::Aes256Gcm::new_from_slice(cle).expect("clé de 32 octets");
    let nonce = aleatoire::<12>();
    let mut sortie = nonce.to_vec();
    sortie.extend(c.encrypt(aes_gcm::Nonce::from_slice(&nonce), clair).expect("chiffrement"));
    sortie
}

pub fn dechiffrer(cle: &[u8], donnees: &[u8]) -> Option<Vec<u8>> {
    use aes_gcm::aead::{Aead, KeyInit};
    if donnees.len() < 12 {
        return None;
    }
    let c = aes_gcm::Aes256Gcm::new_from_slice(cle).ok()?;
    c.decrypt(aes_gcm::Nonce::from_slice(&donnees[..12]), &donnees[12..]).ok()
}

/// AES-256-GCM avec données additionnelles authentifiées (`aad`) : le chiffré
/// ne se déchiffre qu'avec le même contexte. Sortie = nonce (12 octets) ‖ chiffré.
pub fn chiffrer_aad(cle: &[u8], clair: &[u8], aad: &[u8]) -> Vec<u8> {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    let c = aes_gcm::Aes256Gcm::new_from_slice(cle).expect("clé de 32 octets");
    let nonce = aleatoire::<12>();
    let mut sortie = nonce.to_vec();
    sortie.extend(c.encrypt(aes_gcm::Nonce::from_slice(&nonce), Payload { msg: clair, aad }).expect("chiffrement"));
    sortie
}

pub fn dechiffrer_aad(cle: &[u8], donnees: &[u8], aad: &[u8]) -> Option<Vec<u8>> {
    use aes_gcm::aead::{Aead, KeyInit, Payload};
    if donnees.len() < 12 {
        return None;
    }
    let c = aes_gcm::Aes256Gcm::new_from_slice(cle).ok()?;
    c.decrypt(aes_gcm::Nonce::from_slice(&donnees[..12]), Payload { msg: &donnees[12..], aad }).ok()
}

#[cfg(test)]
mod tests_totp {
    use super::*;

    #[test]
    fn vecteur_rfc_6238_et_anti_rejeu() {
        // RFC 6238, annexe B : T = 59 s → 94287082 (8 chiffres) → 287082 (6 chiffres).
        assert_eq!(code_totp(b"12345678901234567890", 1), 287_082);
        assert_eq!(verifier_totp(b"12345678901234567890", "287082", 59, 0), Some(1));
        assert_eq!(verifier_totp(b"12345678901234567890", "287082", 59, 1), None, "pas déjà utilisé");
        assert_eq!(verifier_totp(b"12345678901234567890", "287083", 59, 0), None);
    }

    #[test]
    fn chiffrement_authentifie() {
        let k = aleatoire::<32>();
        let c = chiffrer(&k, b"secret");
        assert_eq!(dechiffrer(&k, &c).as_deref(), Some(&b"secret"[..]));
        let mut f = c.clone();
        *f.last_mut().unwrap() ^= 1;
        assert!(dechiffrer(&k, &f).is_none());
        assert!(dechiffrer(&aleatoire::<32>(), &c).is_none());
    }
}
