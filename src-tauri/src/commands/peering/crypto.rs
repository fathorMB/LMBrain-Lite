//! Pairing keys and request signatures (#97, #98).
//!
//! Pairing: each side makes an ephemeral X25519 key. The shared key is the
//! SHA-256 of the Diffie-Hellman secret, the PIN of 6 digits that the
//! operator types, and the two public keys. A passive observer of the LAN
//! cannot get the key, because it does not have the Diffie-Hellman secret.
//!
//! Requests and responses: HMAC-SHA256 of the method, the path, the time and
//! the SHA-256 of the body, with the shared key.

use hmac::{Hmac, Mac};
use rand_core::{OsRng, RngCore};
use sha2::{Digest, Sha256};
use x25519_dalek::{EphemeralSecret, PublicKey};

type HmacSha256 = Hmac<Sha256>;

/// A request or a response older or newer than this is refused.
pub const MAX_CLOCK_SKEW_SECS: u64 = 60;

pub fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub fn from_hex(text: &str) -> Option<Vec<u8>> {
    let text = text.trim();
    if text.len() % 2 != 0 {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(text.get(index..index + 2)?, 16).ok())
        .collect()
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    to_hex(&Sha256::digest(bytes))
}

/// A PIN of 6 digits, from the random source of the operating system.
pub fn new_pin() -> String {
    format!("{:06}", OsRng.next_u32() % 1_000_000)
}

/// An ephemeral key pair: the secret and the public key as hex.
pub fn new_key_pair() -> (EphemeralSecret, String) {
    let secret = EphemeralSecret::random_from_rng(OsRng);
    let public = PublicKey::from(&secret);
    (secret, to_hex(public.as_bytes()))
}

/// The Diffie-Hellman secret with the public key of the other side.
pub fn agree(secret: EphemeralSecret, their_public_hex: &str) -> Result<[u8; 32], String> {
    let bytes: [u8; 32] = from_hex(their_public_hex)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or("the public key is not valid")?;
    let shared = secret.diffie_hellman(&PublicKey::from(bytes));
    if !shared.was_contributory() {
        return Err("the public key is not valid".into());
    }
    Ok(*shared.as_bytes())
}

/// The shared key of a pairing. `initiator_public` and `responder_public` are
/// in a fixed order, so the two sides get the same key.
pub fn pairing_key(
    shared: &[u8; 32],
    pin: &str,
    initiator_public: &str,
    responder_public: &str,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(b"lmbrain-lite-pair-v1");
    hasher.update(shared);
    hasher.update(pin.trim().as_bytes());
    hasher.update(initiator_public.as_bytes());
    hasher.update(responder_public.as_bytes());
    hasher.finalize().into()
}

pub fn mac(key: &[u8], message: &str) -> String {
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(message.as_bytes());
    to_hex(&mac.finalize().into_bytes())
}

/// Compare a MAC in constant time.
pub fn verify_mac(key: &[u8], message: &str, expected_hex: &str) -> bool {
    let Some(expected) = from_hex(expected_hex) else {
        return false;
    };
    let mut mac = HmacSha256::new_from_slice(key).expect("HMAC takes a key of any length");
    mac.update(message.as_bytes());
    mac.verify_slice(&expected).is_ok()
}

/// The text that a request signature covers.
pub fn request_message(method: &str, path: &str, time: u64, body: &[u8]) -> String {
    format!("request\n{method}\n{path}\n{time}\n{}", sha256_hex(body))
}

/// The text that a response signature covers.
pub fn response_message(path: &str, time: u64, body: &[u8]) -> String {
    format!("response\n{path}\n{time}\n{}", sha256_hex(body))
}

/// The proof of each side at the end of a pairing.
pub fn pairing_proof(key: &[u8], role: &str, initiator: &str, responder: &str) -> String {
    mac(
        key,
        &format!("pair-proof\n{role}\n{initiator}\n{responder}"),
    )
}

pub fn time_is_fresh(time: u64, now: u64) -> bool {
    time.abs_diff(now) <= MAX_CLOCK_SKEW_SECS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_two_sides_get_the_same_key_only_with_the_same_pin() {
        let (secret_a, public_a) = new_key_pair();
        let (secret_b, public_b) = new_key_pair();
        let shared_a = agree(secret_a, &public_b).unwrap();
        let shared_b = agree(secret_b, &public_a).unwrap();
        assert_eq!(shared_a, shared_b);
        let key_a = pairing_key(&shared_a, "123456", &public_a, &public_b);
        let key_b = pairing_key(&shared_b, "123456", &public_a, &public_b);
        assert_eq!(key_a, key_b);
        let wrong = pairing_key(&shared_b, "123457", &public_a, &public_b);
        assert_ne!(key_a, wrong);
        let proof = pairing_proof(&key_a, "initiator", "studio", "laptop");
        assert!(verify_mac(
            &key_b,
            "pair-proof\ninitiator\nstudio\nlaptop",
            &proof
        ));
        assert!(!verify_mac(
            &wrong,
            "pair-proof\ninitiator\nstudio\nlaptop",
            &proof
        ));
    }

    #[test]
    fn signatures_cover_the_body_and_the_time() {
        let key = [7u8; 32];
        let message = request_message("GET", "/v1/snapshot", 100, b"");
        let signature = mac(&key, &message);
        assert!(verify_mac(&key, &message, &signature));
        assert!(!verify_mac(
            &key,
            &request_message("GET", "/v1/snapshot", 101, b""),
            &signature
        ));
        assert!(!verify_mac(&key, &message, "zz"));
        assert!(time_is_fresh(100, 150));
        assert!(!time_is_fresh(100, 200));
    }

    #[test]
    fn pins_have_six_digits_and_hex_round_trips() {
        let pin = new_pin();
        assert_eq!(pin.len(), 6);
        assert!(pin.chars().all(|c| c.is_ascii_digit()));
        assert_eq!(from_hex(&to_hex(&[0, 255, 16])), Some(vec![0, 255, 16]));
        assert_eq!(from_hex("abc"), None);
        assert!(agree(new_key_pair().0, "00").is_err());
    }
}
