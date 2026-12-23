//! The one-time key that guards first-run setup.
//!
//! A fresh install has no account, so the setup page must be reachable without
//! signing in. The key proves that whoever opens it can also read the server's
//! log or environment; without it, anyone who finds the address first could
//! claim the site.
//!
//! The key lives in memory only. A restart mints a new one, and the first
//! administrator removes it for good.

use std::sync::{LazyLock, Mutex};

use crate::token;

/// Lets an operator choose the key instead of reading it from the log.
pub const SETUP_KEY_VAR: &str = "YEOLLIN_SETUP_KEY";

/// Shortest key an operator may choose, separators excluded.
const MIN_KEY_LEN: usize = 12;

/// 32 symbols without the look-alikes 0/O and 1/I.
const ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

static KEY_HASH: LazyLock<Mutex<Option<String>>> = LazyLock::new(|| Mutex::new(None));

fn with_key<R>(f: impl FnOnce(&mut Option<String>) -> R) -> R {
    let mut guard = KEY_HASH
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    f(&mut guard)
}

/// Keys are compared without separators or case, since people retype them.
fn normalize(raw: &str) -> String {
    raw.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|character| character.to_ascii_uppercase())
        .collect()
}

fn hash(raw: &str) -> String {
    token::hash_refresh_token(&normalize(raw))
}

/// Mint a key such as `7F3K-92QX-LM4D` (60 random bits).
fn generate() -> String {
    let symbols: Vec<u8> = rand::random::<[u8; 12]>()
        .iter()
        .map(|byte| ALPHABET[usize::from(byte % 32)])
        .collect();
    symbols
        .chunks(4)
        .map(|chunk| String::from_utf8_lossy(chunk).into_owned())
        .collect::<Vec<_>>()
        .join("-")
}

/// Open setup and tell the operator how to get in.
pub fn open() -> anyhow::Result<()> {
    let key = match std::env::var(SETUP_KEY_VAR) {
        Ok(key) => {
            if normalize(&key).len() < MIN_KEY_LEN {
                anyhow::bail!(
                    "{SETUP_KEY_VAR} must contain at least {MIN_KEY_LEN} letters or digits"
                );
            }
            tracing::warn!("No administrator exists. Open /setup and enter {SETUP_KEY_VAR}.");
            key
        }
        Err(_) => {
            let key = generate();
            tracing::warn!(
                "No administrator exists. Open /setup and enter this one-time key: {key}"
            );
            key
        }
    };
    with_key(|slot| *slot = Some(hash(&key)));
    Ok(())
}

pub fn is_open() -> bool {
    with_key(|slot| slot.is_some())
}

pub fn accepts(key: &str) -> bool {
    let candidate = hash(key);
    with_key(|slot| slot.as_deref() == Some(candidate.as_str()))
}

/// A key taken out of circulation while the first account is being created.
///
/// Taking it is what makes setup single-use: of two simultaneous requests only
/// one can hold it. Dropping the claim without [`Claim::finish`] puts the key
/// back, so a failed attempt can be repeated.
pub struct Claim {
    hash: Option<String>,
}

pub fn claim(key: &str) -> Option<Claim> {
    let candidate = hash(key);
    with_key(|slot| {
        if slot.as_deref() != Some(candidate.as_str()) {
            return None;
        }
        Some(Claim { hash: slot.take() })
    })
}

impl Claim {
    pub fn finish(mut self) {
        self.hash = None;
    }
}

impl Drop for Claim {
    fn drop(&mut self) {
        if let Some(hash) = self.hash.take() {
            with_key(|slot| *slot = Some(hash));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_keys_are_grouped_and_unpredictable() {
        let key = generate();
        assert_eq!(key.len(), 14);
        assert_eq!(key.matches('-').count(), 2);
        assert_eq!(normalize(&key).len(), 12);
        assert_ne!(key, generate());
    }

    // One test, because the key is process-wide state.
    #[test]
    fn a_key_is_forgiving_to_type_and_works_once() {
        with_key(|slot| *slot = Some(hash("7F3K-92QX-LM4D")));

        assert!(accepts(" 7f3k 92qx lm4d "));
        assert!(!accepts("7F3K-92QX-LM4E"));
        assert!(claim("wrong").is_none());

        // A failed attempt gives the key back.
        let first = claim("7F3K-92QX-LM4D").expect("the key is available");
        assert!(claim("7F3K-92QX-LM4D").is_none(), "only one request may hold it");
        drop(first);
        assert!(is_open());

        claim("7F3K-92QX-LM4D").expect("the key came back").finish();
        assert!(!is_open());
        assert!(!accepts("7F3K-92QX-LM4D"));
    }
}
