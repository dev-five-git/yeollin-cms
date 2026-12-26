//! One-time codes from an authenticator app (RFC 6238) and recovery codes.
//!
//! The database never holds a secret that an app could use. It keeps a random
//! nonce, and the secret is derived from it with the server's signing key, so a
//! leaked database or backup gives nobody a second factor. Changing
//! `JWT_SECRET` therefore disconnects every app; recovery codes keep working. A mark of the
//! key tells which apps that is about.

use data_encoding::BASE32_NOPAD;
use hmac::{Hmac, KeyInit, Mac};
use sha1::Sha1;
use sha2::Sha256;

const STEP_SECONDS: i64 = 30;
const SECRET_BYTES: usize = 20;
const NONCE_BYTES: usize = 16;

const RECOVERY_CODES: usize = 10;
const RECOVERY_CODE_CHARS: usize = 8;
/// Without 0, 1, I, and O, which are easy to misread. 32 symbols keep the draw
/// from a random byte uniform.
const RECOVERY_ALPHABET: &[u8; 32] = b"23456789ABCDEFGHJKLMNPQRSTUVWXYZ";

/// Start a connection between an account and an app.
pub fn new_nonce() -> String {
    BASE32_NOPAD.encode(&rand::random::<[u8; NONCE_BYTES]>())
}

/// Whether [`new_nonce`] could have made this.
pub fn is_nonce(text: &str) -> bool {
    BASE32_NOPAD
        .decode(text.as_bytes())
        .is_ok_and(|bytes| bytes.len() == NONCE_BYTES)
}

/// Secret shared with the app, as raw bytes.
pub fn secret(signing_key: &str, user_id: i32, nonce: &str) -> [u8; SECRET_BYTES] {
    let mut mac = Hmac::<Sha256>::new_from_slice(signing_key.as_bytes())
        .expect("HMAC accepts a key of any length");
    // The prefix keeps this apart from the tokens signed with the same key.
    mac.update(format!("yeollin/otp|{user_id}|{nonce}").as_bytes());

    let digest = mac.finalize().into_bytes();
    let mut secret = [0; SECRET_BYTES];
    secret.copy_from_slice(&digest[..SECRET_BYTES]);
    secret
}

/// Tells signing keys apart, and nothing about the secret. The same key always gives the same
/// mark for a connection.
pub fn key_mark(signing_key: &str, user_id: i32, nonce: &str) -> String {
    let mut mac = Hmac::<Sha256>::new_from_slice(signing_key.as_bytes())
        .expect("HMAC accepts a key of any length");
    mac.update(format!("yeollin/otp-key|{user_id}|{nonce}").as_bytes());
    BASE32_NOPAD.encode(&mac.finalize().into_bytes()[..NONCE_BYTES])
}

/// Secret in the form authenticator apps accept.
pub fn encode_secret(secret: &[u8]) -> String {
    BASE32_NOPAD.encode(secret)
}

/// Number of the 30-second step a moment falls into.
pub fn step_at(unix_seconds: i64) -> i64 {
    unix_seconds.div_euclid(STEP_SECONDS)
}

/// Six-digit code an app shows during a step.
pub fn code_at(secret: &[u8], step: i64) -> String {
    let mut mac =
        Hmac::<Sha1>::new_from_slice(secret).expect("HMAC accepts a key of any length");
    mac.update(&step.to_be_bytes());
    let digest = mac.finalize().into_bytes();

    let offset = usize::from(digest[19] & 0x0f);
    let word = u32::from_be_bytes([
        digest[offset] & 0x7f,
        digest[offset + 1],
        digest[offset + 2],
        digest[offset + 3],
    ]);
    format!("{:06}", word % 1_000_000)
}

/// Step whose code this is, allowing one step of clock drift either way.
pub fn matching_step(secret: &[u8], code: &str, unix_seconds: i64) -> Option<i64> {
    let code: String = code.chars().filter(|c| !c.is_whitespace()).collect();
    let now = step_at(unix_seconds);
    (now - 1..=now + 1).find(|step| code_at(secret, *step) == code)
}

/// Mint the codes shown once after two-step verification is turned on.
pub fn new_recovery_codes() -> Vec<String> {
    (0..RECOVERY_CODES)
        .map(|_| {
            rand::random::<[u8; RECOVERY_CODE_CHARS]>()
                .iter()
                .map(|byte| char::from(RECOVERY_ALPHABET[usize::from(byte % 32)]))
                .collect()
        })
        .collect()
}

/// Recovery code as it is shown, for example `7KQ2-M9PD`.
pub fn display_recovery_code(code: &str) -> String {
    let (left, right) = code.split_at(RECOVERY_CODE_CHARS / 2);
    format!("{left}-{right}")
}

/// Undo what people add while copying: separators, spaces, lower case.
pub fn normalize_recovery_code(raw: &str) -> Option<String> {
    let code: String = raw
        .chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect();
    (code.len() == RECOVERY_CODE_CHARS).then_some(code)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_nonce_is_taken_for_one() {
        assert!(is_nonce(&new_nonce()));
        for other in ["", "made-up", "MFRGG"] {
            assert!(!is_nonce(other), "{other}");
        }
    }

    #[test]
    fn codes_match_the_rfc_6238_test_vectors() {
        let secret = b"12345678901234567890";

        for (time, code) in [
            (59, "287082"),
            (1_111_111_109, "081804"),
            (1_234_567_890, "005924"),
            (20_000_000_000, "353130"),
        ] {
            assert_eq!(code_at(secret, step_at(time)), code, "at {time}");
        }
    }

    #[test]
    fn a_code_is_accepted_one_step_early_or_late_and_no_further() {
        let secret = b"12345678901234567890";
        let now = 1_234_567_890;
        let step = step_at(now);

        for drift in -1..=1 {
            let code = code_at(secret, step + drift);
            assert_eq!(matching_step(secret, &code, now), Some(step + drift));
        }
        for drift in [-2, 2] {
            let code = code_at(secret, step + drift);
            assert_eq!(matching_step(secret, &code, now), None);
        }
    }

    #[test]
    fn a_code_may_be_typed_the_way_the_app_groups_it() {
        let secret = b"12345678901234567890";
        assert!(matching_step(secret, "005 924", 1_234_567_890).is_some());
        assert!(matching_step(secret, "", 1_234_567_890).is_none());
    }

    #[test]
    fn a_secret_belongs_to_one_key_account_and_nonce() {
        let base = secret("key", 1, "nonce");
        assert_eq!(base, secret("key", 1, "nonce"));
        assert_ne!(base, secret("other", 1, "nonce"));
        assert_ne!(base, secret("key", 2, "nonce"));
        assert_ne!(base, secret("key", 1, "other"));
    }

    #[test]
    fn a_mark_tells_keys_apart_and_not_the_secret() {
        let mark = key_mark("key", 1, "nonce");
        assert_eq!(mark, key_mark("key", 1, "nonce"));
        assert_ne!(mark, key_mark("other", 1, "nonce"));
        assert!(!encode_secret(&secret("key", 1, "nonce")).starts_with(&mark));
    }

    #[test]
    fn recovery_codes_survive_being_retyped() {
        let codes = new_recovery_codes();
        assert_eq!(codes.len(), RECOVERY_CODES);

        for code in codes {
            let shown = display_recovery_code(&code);
            assert_eq!(shown.len(), RECOVERY_CODE_CHARS + 1);
            assert_eq!(
                normalize_recovery_code(&format!(" {} ", shown.to_lowercase())),
                Some(code)
            );
        }
        assert_eq!(normalize_recovery_code("7KQ2-M9P"), None);
    }
}
