//! Signatures for app updates. Release builds are signed in CI with an Ed25519 key kept
//! in the repository's Actions secrets; the app only installs a download whose signature
//! verifies against this public key.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

/// Public half of the release signing key (hex).
pub const UPDATE_PUBLIC_KEY: &str = "64baee58bf321e739e438371f26476594a128a4417993ec8b81687da020f1e0f";

fn unhex(s: &str) -> Option<Vec<u8>> {
    let s = s.trim();
    if s.len() % 2 != 0 {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok()).collect()
}

fn hex(b: &[u8]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Signs `data` with a hex-encoded 32-byte Ed25519 seed. Returns the hex signature.
pub fn sign(seed_hex: &str, data: &[u8]) -> Result<String, String> {
    let seed: [u8; 32] = unhex(seed_hex)
        .and_then(|v| v.try_into().ok())
        .ok_or("signing key must be 64 hex characters")?;
    Ok(hex(&SigningKey::from_bytes(&seed).sign(data).to_bytes()))
}

/// Verifies a hex signature over `data` against a hex public key.
pub fn verify(public_hex: &str, data: &[u8], sig_hex: &str) -> bool {
    let (Some(pk), Some(sig)) = (unhex(public_hex), unhex(sig_hex)) else { return false };
    let (Ok(pk), Ok(sig)) = (<[u8; 32]>::try_from(pk), <[u8; 64]>::try_from(sig)) else { return false };
    let Ok(vk) = VerifyingKey::from_bytes(&pk) else { return false };
    vk.verify(data, &Signature::from_bytes(&sig)).is_ok()
}

/// Makes a new signing key from 32 random bytes. Returns (seed_hex, public_hex).
pub fn generate(random: [u8; 32]) -> (String, String) {
    let sk = SigningKey::from_bytes(&random);
    (hex(&random), hex(&sk.verifying_key().to_bytes()))
}

/// Public key hex for a seed (used by CI to check the secret matches the embedded key).
pub fn public_key(seed_hex: &str) -> Result<String, String> {
    let seed: [u8; 32] = unhex(seed_hex)
        .and_then(|v| v.try_into().ok())
        .ok_or("signing key must be 64 hex characters")?;
    Ok(hex(SigningKey::from_bytes(&seed).verifying_key().as_bytes()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sign_verify_roundtrip() {
        let seed = "11".repeat(32);
        let pk = public_key(&seed).unwrap();
        let sig = sign(&seed, b"N7").unwrap();
        assert!(verify(&pk, b"N7", &sig));
        assert!(!verify(&pk, b"N8", &sig));
        assert!(!verify(UPDATE_PUBLIC_KEY, b"N7", &sig));
        assert!(!verify(&pk, b"N7", "zz"));
    }
}
