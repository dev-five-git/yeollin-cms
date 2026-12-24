//! Opaque refresh-token generation and storage hashing.

use sha2::{Digest, Sha256};
use yeollin_plugin::yeollin_auth::{hash_password, AuthError};

/// Number of random bytes behind a refresh token.
const REFRESH_TOKEN_BYTES: usize = 32;

fn to_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    bytes.iter().fold(String::new(), |mut out, byte| {
        let _ = write!(out, "{byte:02x}");
        out
    })
}

/// Mint a refresh token.
///
/// Deliberately opaque rather than a JWT: the server must be able to revoke a
/// refresh token, which a self-contained signed token cannot express.
pub fn generate_refresh_token() -> String {
    to_hex(&rand::random::<[u8; REFRESH_TOKEN_BYTES]>())
}

/// Mint the id that ties the tokens of one sign-in together.
pub fn generate_session_family() -> String {
    to_hex(&rand::random::<[u8; 16]>())
}

/// Characters of a temporary password, without the easily confused 0, 1, l, o.
/// 32 symbols keep the draw from a random byte uniform.
const TEMPORARY_PASSWORD_ALPHABET: &[u8; 32] = b"23456789abcdefghijkmnpqrstuvwxyz";

/// Mint a password that a person types once, for example `k7dm-2xqe-9rtb-hw4n`.
pub fn generate_temporary_password() -> String {
    rand::random::<[u8; 16]>()
        .chunks(4)
        .map(|group| {
            group
                .iter()
                .map(|byte| char::from(TEMPORARY_PASSWORD_ALPHABET[usize::from(byte % 32)]))
                .collect::<String>()
        })
        .collect::<Vec<_>>()
        .join("-")
}

/// How long a temporary password can be used for.
const TEMPORARY_PASSWORD_DAYS: i64 = 7;

/// Lets someone in once, to choose a password of their own.
pub struct TemporaryPassword {
    /// Shown once and never stored.
    pub password: String,
    pub hash: String,
    pub expires_at: chrono::DateTime<chrono::Utc>,
}

impl TemporaryPassword {
    /// Hashing takes a while, so do this before a transaction starts.
    pub fn generate() -> Result<Self, AuthError> {
        let password = generate_temporary_password();
        Ok(Self {
            hash: hash_password(&password)?,
            password,
            expires_at: chrono::Utc::now() + chrono::Duration::days(TEMPORARY_PASSWORD_DAYS),
        })
    }
}

/// Hash a refresh token for storage and lookup.
///
/// SHA-256 rather than Argon2: the input is 256 bits of uniform randomness, so
/// there is nothing to brute-force, and lookup requires a deterministic digest.
/// A database leak still exposes no usable token.
pub fn hash_refresh_token(token: &str) -> String {
    to_hex(&Sha256::digest(token.as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_unpredictable_and_hex() {
        let first = generate_refresh_token();
        let second = generate_refresh_token();

        assert_eq!(first.len(), REFRESH_TOKEN_BYTES * 2);
        assert_ne!(first, second);
        assert!(first.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn hashing_is_deterministic_and_hides_the_token() {
        let token = generate_refresh_token();

        assert_eq!(hash_refresh_token(&token), hash_refresh_token(&token));
        assert_ne!(hash_refresh_token(&token), token);
        assert_eq!(hash_refresh_token(&token).len(), 64);
    }

    #[test]
    fn distinct_tokens_hash_differently() {
        assert_ne!(hash_refresh_token("a"), hash_refresh_token("b"));
    }
}
