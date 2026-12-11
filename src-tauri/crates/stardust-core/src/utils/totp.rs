//! Vérification TOTP (déplacée depuis api/licence.rs en B1, inchangée).

pub fn verify_totp(secret: &str, code: &str) -> Result<bool, Box<dyn std::error::Error>> {
    use totp_rs::{TOTP, Algorithm, Secret};
    
    let secret_bytes = Secret::Encoded(secret.to_string()).to_bytes()?;
    
    let totp = TOTP::new(
        Algorithm::SHA1,
        6,
        1,
        30,
        secret_bytes,
    )?;

    Ok(totp.check_current(code)?)
}
