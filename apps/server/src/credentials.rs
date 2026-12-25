use crate::{Error, Result};
use argon2::{Argon2, PasswordHash, PasswordHasher, PasswordVerifier, password_hash::SaltString};
use axum::http::HeaderMap;
use sha2::{Digest, Sha256};
use tokio::sync::Semaphore;

pub fn digest(secret: &str) -> Result<Vec<u8>> {
    if secret.len() != 64 || !secret.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::Unauthorized);
    }
    Ok(Sha256::digest(secret.as_bytes()).to_vec())
}

pub fn bearer(headers: &HeaderMap) -> Result<Vec<u8>> {
    let mut auth = headers.get_all("authorization").iter();
    let secret = auth
        .next()
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.strip_prefix("Bearer "))
        .ok_or(Error::Unauthorized)?;
    if auth.next().is_some() {
        return Err(Error::Unauthorized);
    }
    digest(secret)
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Error::Unavailable)?;
    Ok(bytes)
}

pub fn issue() -> Result<(String, Vec<u8>)> {
    let secret = uuid::Uuid::from_bytes(random()?).simple().to_string()
        + &uuid::Uuid::from_bytes(random()?).simple().to_string();
    let hashed = digest(&secret)?;
    Ok((secret, hashed))
}

// Keep the permit in the blocking task, including after HTTP cancellation.
pub async fn password(input: String, verify: Option<String>) -> Result<String> {
    static SLOTS: Semaphore = Semaphore::const_new(2);
    if input.len() > 256 || input.chars().count() < 15 || input.trim().is_empty() {
        return Err(Error::Invalid);
    }
    let slot = SLOTS.try_acquire().map_err(|_| Error::Busy)?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        let engine = Argon2::default();
        if let Some(encoded) = verify {
            let hash = PasswordHash::new(&encoded).map_err(|_| Error::Unavailable)?;
            engine
                .verify_password(input.as_bytes(), &hash)
                .map_err(|_| Error::Unauthorized)?;
            Ok(encoded)
        } else {
            let salt = SaltString::encode_b64(&random::<16>()?).map_err(|_| Error::Unavailable)?;
            engine
                .hash_password(input.as_bytes(), &salt)
                .map(|v| v.to_string())
                .map_err(|_| Error::Unavailable)
        }
    })
    .await
    .map_err(|_| Error::Unavailable)?
}
