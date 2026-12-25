//! Secrets that the server needs again, such as the password of a server for mails.
//!
//! The database only has them encrypted, with AES-256-GCM. The key is derived from the signing
//! key of the server, which is not in the database, so a leaked database or backup is not
//! enough to read them. Neither is the server itself once it has another signing key: people
//! then have to enter them again.

use std::{fmt, sync::Arc};

use aes_gcm::{
    aead::{Aead, Payload},
    Aes256Gcm, KeyInit, Nonce,
};
use data_encoding::BASE64;
use hmac::{Hmac, Mac};
use sha2::Sha256;

/// What every sealed text begins with.
const MARK: &str = "sealed:v1:";
const NONCE_BYTES: usize = 12;

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SealError {
    #[error("the application has no signing key to store secrets with")]
    NoKey,
    #[error("the secret was stored with another signing key, or is damaged")]
    Unreadable,
}

/// Encrypts secrets for the database, and reads them again.
#[derive(Clone, Default)]
pub struct Seal(Option<Arc<Aes256Gcm>>);

impl fmt::Debug for Seal {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Seal")
    }
}

impl Seal {
    pub fn new(signing_key: &str) -> Self {
        let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(signing_key.as_bytes())
            .expect("HMAC accepts a key of any length");
        // Keeps the key apart from everything else that comes from the signing key.
        mac.update(b"yeollin/sealed|v1");
        Self(Some(Arc::new(Aes256Gcm::new(&mac.finalize().into_bytes()))))
    }

    fn cipher(&self) -> Result<&Aes256Gcm, SealError> {
        self.0.as_deref().ok_or(SealError::NoKey)
    }

    /// The secret as the database may have it. It can only be read for the same place, so
    /// nobody can move it to where it would be sent to them. Nothing stays nothing.
    pub fn seal(&self, place: &str, secret: &str) -> Result<String, SealError> {
        if secret.is_empty() {
            return Ok(String::new());
        }
        let nonce = rand::random::<[u8; NONCE_BYTES]>();
        let payload = Payload { msg: secret.as_bytes(), aad: place.as_bytes() };
        let sealed = self
            .cipher()?
            .encrypt(&Nonce::from(nonce), payload)
            .map_err(|_| SealError::Unreadable)?;
        Ok(format!("{MARK}{}", BASE64.encode(&[nonce.as_slice(), &sealed].concat())))
    }

    /// The secret itself. One that an earlier version has stored is still as it was.
    pub fn open(&self, place: &str, stored: &str) -> Result<String, SealError> {
        let Some(text) = stored.strip_prefix(MARK) else {
            return Ok(stored.to_string());
        };
        let bytes = BASE64.decode(text.as_bytes()).map_err(|_| SealError::Unreadable)?;
        let (nonce, sealed) =
            bytes.split_first_chunk::<NONCE_BYTES>().ok_or(SealError::Unreadable)?;
        let payload = Payload { msg: sealed, aad: place.as_bytes() };
        let secret = self
            .cipher()?
            .decrypt(&Nonce::from(*nonce), payload)
            .map_err(|_| SealError::Unreadable)?;
        String::from_utf8(secret).map_err(|_| SealError::Unreadable)
    }

    /// Whether nobody can read this without the key.
    pub fn is_sealed(stored: &str) -> bool {
        stored.is_empty() || stored.starts_with(MARK)
    }
}

#[cfg(test)]
mod tests {
    use rstest::rstest;

    use super::*;

    const KEY: &str = "0123456789abcdef0123456789abcdef";
    const OTHER: &str = "fedcba9876543210fedcba9876543210";

    #[rstest]
    #[case::as_it_was(KEY, "mail", Ok("비밀 password"))]
    #[case::another_key(OTHER, "mail", Err(SealError::Unreadable))]
    #[case::another_place(KEY, "webhook", Err(SealError::Unreadable))]
    fn only_its_key_and_place_open_a_secret(
        #[case] key: &str,
        #[case] place: &str,
        #[case] expected: Result<&str, SealError>,
    ) {
        let stored = Seal::new(KEY).seal("mail", "비밀 password").unwrap();
        assert!(Seal::is_sealed(&stored) && !stored.contains("password"), "{stored}");
        assert_eq!(Seal::new(key).open(place, &stored), expected.map(str::to_string));
    }

    #[test]
    fn the_same_secret_never_looks_the_same() {
        let seal = Seal::new(KEY);
        assert_ne!(seal.seal("mail", "password"), seal.seal("mail", "password"));
    }

    #[rstest]
    #[case::earlier_version("password", Ok("password"))]
    #[case::nothing("", Ok(""))]
    #[case::cut_off("sealed:v1:AAAA", Err(SealError::Unreadable))]
    #[case::not_ours("sealed:v1:?", Err(SealError::Unreadable))]
    fn what_else_may_be_stored(#[case] stored: &str, #[case] expected: Result<&str, SealError>) {
        assert_eq!(Seal::new(KEY).open("mail", stored), expected.map(str::to_string));
    }

    #[test]
    fn nothing_is_stored_readable_for_want_of_a_key() {
        assert_eq!(Seal::default().seal("mail", "password"), Err(SealError::NoKey));
        assert_eq!(Seal::default().seal("mail", ""), Ok(String::new()));
    }
}
