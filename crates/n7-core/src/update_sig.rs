//! Signatures for app updates. Release builds are signed in CI with an Ed25519 key kept
//! in the repository's Actions secrets; the app only installs a download whose signature
//! verifies against this public key.

use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};

/// Public half of the release signing key (hex). OpenSSH form:
/// ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAIFc/fPMt83s84K2JyKFVT8tfuChRR/eWX4VJZpjmxnh9 n7-update-signing
pub const UPDATE_PUBLIC_KEY: &str = "573f7cf32df37b3ce0ad89c8a1554fcb5fb8285147f7965f85496698e6c6787d";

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
    let seed = seed_from(seed_hex)?;
    Ok(hex(&SigningKey::from_bytes(&seed).sign(data).to_bytes()))
}

/// Verifies a hex signature over `data` against a hex public key.
pub fn verify(public_hex: &str, data: &[u8], sig_hex: &str) -> bool {
    let (Some(pk), Some(sig)) = (unhex(public_hex), unhex(sig_hex)) else { return false };
    let (Ok(pk), Ok(sig)) = (<[u8; 32]>::try_from(pk), <[u8; 64]>::try_from(sig)) else { return false };
    let Ok(vk) = VerifyingKey::from_bytes(&pk) else { return false };
    vk.verify(data, &Signature::from_bytes(&sig)).is_ok()
}

const NOT_A_KEY: &str = "signing key must be 64 hex characters or an unencrypted OpenSSH Ed25519 private key";

fn unbase64(s: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in s.bytes().filter(|c| !c.is_ascii_whitespace()) {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            _ => return None,
        } as u32;
        acc = (acc << 6) | v;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

/// Reads length-prefixed fields of the SSH wire format.
struct Ssh<'a>(&'a [u8]);
impl<'a> Ssh<'a> {
    fn u32(&mut self) -> Option<u32> {
        let (h, t) = (self.0.get(..4)?, self.0.get(4..)?);
        self.0 = t;
        Some(u32::from_be_bytes(h.try_into().ok()?))
    }
    fn bytes(&mut self) -> Option<&'a [u8]> {
        let n = self.u32()? as usize;
        let (h, t) = (self.0.get(..n)?, self.0.get(n..)?);
        self.0 = t;
        Some(h)
    }
}

/// Seed from an unencrypted `-----BEGIN OPENSSH PRIVATE KEY-----` Ed25519 key
/// (as made by ssh-keygen or Bitwarden's SSH key generator).
fn seed_from_openssh(pem: &str) -> Option<[u8; 32]> {
    let body: String = pem.lines().filter(|l| !l.starts_with("-----")).collect();
    let raw = unbase64(&body)?;
    let mut r = Ssh(raw.strip_prefix(b"openssh-key-v1\0")?);
    if r.bytes()? != b"none" || r.bytes()? != b"none" {
        return None; // passphrase-protected keys are not supported
    }
    r.bytes()?; // kdf options
    if r.u32()? != 1 {
        return None;
    }
    r.bytes()?; // public key blob
    let mut p = Ssh(r.bytes()?);
    if p.u32()? != p.u32()? || p.bytes()? != b"ssh-ed25519" {
        return None;
    }
    let public = p.bytes()?;
    let private = p.bytes()?; // 32-byte seed followed by the public key
    if private.len() != 64 || &private[32..] != public {
        return None;
    }
    private[..32].try_into().ok()
}

fn seed_from(secret: &str) -> Result<[u8; 32], String> {
    let t = secret.trim();
    if t.starts_with("-----BEGIN OPENSSH PRIVATE KEY-----") {
        return seed_from_openssh(t).ok_or_else(|| NOT_A_KEY.to_string());
    }
    unhex(t).and_then(|v| v.try_into().ok()).ok_or_else(|| NOT_A_KEY.to_string())
}

/// Hex public key from an `ssh-ed25519 AAAA... comment` line, or from 64 hex characters.
pub fn public_hex(line: &str) -> Option<String> {
    let t = line.trim();
    if unhex(t).map(|v| v.len()) == Some(32) {
        return Some(t.to_lowercase());
    }
    let mut parts = t.split_whitespace();
    if parts.next()? != "ssh-ed25519" {
        return None;
    }
    let blob = unbase64(parts.next()?)?;
    let mut r = Ssh(&blob);
    if r.bytes()? != b"ssh-ed25519" {
        return None;
    }
    let k = r.bytes()?;
    (k.len() == 32).then(|| hex(k))
}

/// Makes a new signing key from 32 random bytes. Returns (seed_hex, public_hex).
pub fn generate(random: [u8; 32]) -> (String, String) {
    let sk = SigningKey::from_bytes(&random);
    (hex(&random), hex(&sk.verifying_key().to_bytes()))
}

/// Public key hex for a seed (used by CI to check the secret matches the embedded key).
pub fn public_key(seed_hex: &str) -> Result<String, String> {
    let seed = seed_from(seed_hex)?;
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

    // Throwaway key made with `ssh-keygen -t ed25519 -N ""` for this test only.
    const TEST_OPENSSH: &str = include_str!("../tests/fixtures/test_ed25519");
    const TEST_PUB: &str = include_str!("../tests/fixtures/test_ed25519.pub");

    #[test]
    fn openssh_private_key_signs() {
        let pk = public_hex(TEST_PUB).unwrap();
        assert_eq!(public_key(TEST_OPENSSH).unwrap(), pk);
        let sig = sign(TEST_OPENSSH, b"N7").unwrap();
        assert!(verify(&pk, b"N7", &sig));
        assert!(public_key("-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\n").is_err());
    }
}
