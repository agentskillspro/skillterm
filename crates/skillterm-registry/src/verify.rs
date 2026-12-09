//! Ed25519 verification of AgentSkillsPro bundle signatures.
//!
//! The server signs the UTF-8 bytes of
//! `asp-bundle-v1\n{slug}\n{version}\n{sha256}` (single LF separators, no
//! trailing newline, sha256 as 64 lowercase hex characters) and publishes its
//! public keys at `/.well-known/asp-pubkey.json`.
//!
//! Bundles signed before the rename to AgentSkillsPro use the
//! [`LEGACY_BUNDLE_DOMAIN`] prefix instead; [`verify_bundle`] accepts both.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use ed25519_dalek::{Signature, Verifier, VerifyingKey};
use serde::{Deserialize, Serialize};

use crate::error::RegistryError;

/// The published key document.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct KeyDocument {
    /// Current key first, then previous keys still accepted.
    pub keys: Vec<PublicKey>,
}

/// One published key.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct PublicKey {
    /// Identifier referenced by signatures.
    pub key_id: String,
    /// Always `ed25519`.
    pub alg: String,
    /// Standard base64 of the 32-byte public key.
    pub public_key: String,
    /// `current` or `previous`.
    #[serde(default)]
    pub status: String,
}

/// Domain-separation prefix of the current bundle signature format.
pub const BUNDLE_DOMAIN: &str = "asp-bundle-v1";
/// Prefix used by servers that predate the AgentSkillsPro rename.
pub const LEGACY_BUNDLE_DOMAIN: &str = "csp-bundle-v1"; // legacy: pre-rename signatures

/// The exact bytes the server signs for a bundle.
pub fn bundle_message(slug: &str, version: &str, sha256: &str) -> Vec<u8> {
    bundle_message_with(BUNDLE_DOMAIN, slug, version, sha256)
}

/// The signed bytes for a bundle under a given domain prefix.
pub fn bundle_message_with(domain: &str, slug: &str, version: &str, sha256: &str) -> Vec<u8> {
    format!(
        "{domain}\n{slug}\n{version}\n{}",
        sha256
            .trim()
            .trim_start_matches("sha256:")
            .to_ascii_lowercase()
    )
    .into_bytes()
}

/// Verify a bundle signature, accepting both the current
/// [`BUNDLE_DOMAIN`] and the [`LEGACY_BUNDLE_DOMAIN`] message formats.
pub fn verify_bundle(
    doc: &KeyDocument,
    key_id: &str,
    slug: &str,
    version: &str,
    sha256: &str,
    signature_b64: &str,
) -> Result<(), RegistryError> {
    let current = bundle_message(slug, version, sha256);
    match verify(doc, key_id, &current, signature_b64) {
        Ok(()) => Ok(()),
        Err(first) => {
            let legacy = bundle_message_with(LEGACY_BUNDLE_DOMAIN, slug, version, sha256);
            verify(doc, key_id, &legacy, signature_b64).map_err(|_| first)
        }
    }
}

/// Verify `signature_b64` over `message` with the key named `key_id` in `doc`.
pub fn verify(
    doc: &KeyDocument,
    key_id: &str,
    message: &[u8],
    signature_b64: &str,
) -> Result<(), RegistryError> {
    let key = doc
        .keys
        .iter()
        .find(|k| k.key_id == key_id)
        .ok_or_else(|| RegistryError::Signature(format!("unknown signing key '{key_id}'")))?;
    if !key.alg.eq_ignore_ascii_case("ed25519") {
        return Err(RegistryError::Signature(format!(
            "unsupported algorithm '{}'",
            key.alg
        )));
    }
    let key_bytes: [u8; 32] = STANDARD
        .decode(key.public_key.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| RegistryError::Signature(format!("malformed public key '{key_id}'")))?;
    let vk = VerifyingKey::from_bytes(&key_bytes)
        .map_err(|_| RegistryError::Signature(format!("invalid public key '{key_id}'")))?;
    let sig_bytes: [u8; 64] = STANDARD
        .decode(signature_b64.trim())
        .ok()
        .and_then(|b| b.try_into().ok())
        .ok_or_else(|| RegistryError::Signature("malformed signature".into()))?;
    vk.verify(message, &Signature::from_bytes(&sig_bytes))
        .map_err(|_| RegistryError::Signature("signature does not match the bundle".into()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ed25519_dalek::{Signer, SigningKey};

    fn keypair() -> (SigningKey, KeyDocument) {
        let sk = SigningKey::generate(&mut rand::rngs::OsRng);
        let doc = KeyDocument {
            keys: vec![PublicKey {
                key_id: "k1".into(),
                alg: "ed25519".into(),
                public_key: STANDARD.encode(sk.verifying_key().as_bytes()),
                status: "current".into(),
            }],
        };
        (sk, doc)
    }

    #[test]
    fn message_format_matches_server() {
        assert_eq!(
            bundle_message("jq", "1.0.0", "sha256:ABCD"),
            b"asp-bundle-v1\njq\n1.0.0\nabcd".to_vec()
        );
        assert_eq!(
            bundle_message_with(LEGACY_BUNDLE_DOMAIN, "jq", "1.0.0", "sha256:ABCD"),
            b"csp-bundle-v1\njq\n1.0.0\nabcd".to_vec() // legacy: pre-rename format
        );
    }

    #[test]
    fn verify_bundle_accepts_current_and_legacy_domains() {
        let (sk, doc) = keypair();
        let sha = "b".repeat(64);
        for domain in [BUNDLE_DOMAIN, LEGACY_BUNDLE_DOMAIN] {
            let msg = bundle_message_with(domain, "jq", "1.0.0", &sha);
            let sig = STANDARD.encode(sk.sign(&msg).to_bytes());
            assert!(
                verify_bundle(&doc, "k1", "jq", "1.0.0", &sha, &sig).is_ok(),
                "{domain} signature should verify"
            );
            // Either format still binds slug, version and digest.
            assert!(verify_bundle(&doc, "k1", "jq", "1.0.1", &sha, &sig).is_err());
            assert!(verify_bundle(&doc, "k1", "jq", "1.0.0", &"c".repeat(64), &sig).is_err());
        }
    }

    #[test]
    fn verify_bundle_rejects_other_domains() {
        let (sk, doc) = keypair();
        let sha = "b".repeat(64);
        let msg = bundle_message_with("xyz-bundle-v1", "jq", "1.0.0", &sha);
        let sig = STANDARD.encode(sk.sign(&msg).to_bytes());
        let err = verify_bundle(&doc, "k1", "jq", "1.0.0", &sha, &sig).unwrap_err();
        assert!(err.to_string().contains("does not match"));
        // Unknown keys are reported as such, not masked by the legacy retry.
        assert!(
            verify_bundle(&doc, "k9", "jq", "1.0.0", &sha, &sig)
                .unwrap_err()
                .to_string()
                .contains("unknown")
        );
    }

    #[test]
    fn verifies_and_rejects() {
        let (sk, doc) = keypair();
        let msg = bundle_message("jq", "1.0.0", &"a".repeat(64));
        let sig = STANDARD.encode(sk.sign(&msg).to_bytes());
        assert!(verify(&doc, "k1", &msg, &sig).is_ok());
        let tampered = bundle_message("jq", "1.0.1", &"a".repeat(64));
        assert!(verify(&doc, "k1", &tampered, &sig).is_err());
        assert!(
            verify(&doc, "k2", &msg, &sig)
                .unwrap_err()
                .to_string()
                .contains("unknown")
        );
        assert!(verify(&doc, "k1", &msg, "!!").is_err());
    }
}
