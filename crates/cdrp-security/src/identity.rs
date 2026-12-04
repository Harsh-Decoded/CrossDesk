//! Device identity: one Ed25519 key per installation.
//!
//! The SHA-256 of the public key (SubjectPublicKeyInfo) is the device fingerprint.
//! The TLS certificate is self-signed and can be regenerated at any time; trust is
//! always pinned to the key, never to the certificate.

use cdrp_domain::DeviceFingerprint;
use rcgen::{CertificateParams, KeyPair, PKCS_ED25519, PublicKeyData};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zeroize::Zeroizing;

const CERT_SUBJECT: &str = "crossdesk.device";

#[derive(Debug, Error)]
pub enum IdentityError {
    #[error("could not create key or certificate: {0}")]
    Generate(#[from] rcgen::Error),
    #[error("peer certificate is not valid X.509")]
    InvalidCertificate,
}

/// Private key + certificate of this device.
pub struct DeviceIdentity {
    private_key_pkcs8: Zeroizing<Vec<u8>>,
    certificate_der: Vec<u8>,
    fingerprint: DeviceFingerprint,
}

impl std::fmt::Debug for DeviceIdentity {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviceIdentity")
            .field("fingerprint", &self.fingerprint)
            .finish_non_exhaustive()
    }
}

impl DeviceIdentity {
    /// Creates a brand-new identity for a fresh installation.
    pub fn generate() -> Result<Self, IdentityError> {
        let key_pair = KeyPair::generate_for(&PKCS_ED25519)?;
        Self::from_key_pair(&key_pair)
    }

    /// Loads an identity from a stored PKCS#8 private key.
    pub fn from_pkcs8(private_key_pkcs8: &[u8]) -> Result<Self, IdentityError> {
        let key_pair = KeyPair::try_from(private_key_pkcs8)?;
        Self::from_key_pair(&key_pair)
    }

    fn from_key_pair(key_pair: &KeyPair) -> Result<Self, IdentityError> {
        let params = CertificateParams::new(vec![CERT_SUBJECT.to_owned()])?;
        let certificate = params.self_signed(key_pair)?;
        Ok(Self {
            private_key_pkcs8: Zeroizing::new(key_pair.serialize_der()),
            certificate_der: certificate.der().to_vec(),
            fingerprint: fingerprint_from_public_key(&key_pair.subject_public_key_info()),
        })
    }

    pub fn fingerprint(&self) -> DeviceFingerprint {
        self.fingerprint
    }

    pub fn certificate_der(&self) -> &[u8] {
        &self.certificate_der
    }

    /// Secret key bytes. Only for writing to secure storage and building the TLS config.
    pub fn private_key_pkcs8(&self) -> &[u8] {
        &self.private_key_pkcs8
    }
}

fn fingerprint_from_public_key(spki_der: &[u8]) -> DeviceFingerprint {
    DeviceFingerprint::from_bytes(Sha256::digest(spki_der).into())
}

/// Computes the device fingerprint of a peer from its TLS certificate.
pub fn fingerprint_from_certificate(
    certificate_der: &[u8],
) -> Result<DeviceFingerprint, IdentityError> {
    let (_, certificate) = x509_parser::parse_x509_certificate(certificate_der)
        .map_err(|_| IdentityError::InvalidCertificate)?;
    Ok(fingerprint_from_public_key(certificate.public_key().raw))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn new_identities_are_unique() {
        let first = DeviceIdentity::generate().unwrap();
        let second = DeviceIdentity::generate().unwrap();
        assert_ne!(first.fingerprint(), second.fingerprint());
    }

    #[test]
    fn reloading_key_keeps_fingerprint() {
        let original = DeviceIdentity::generate().unwrap();
        let reloaded = DeviceIdentity::from_pkcs8(original.private_key_pkcs8()).unwrap();
        assert_eq!(original.fingerprint(), reloaded.fingerprint());
    }

    #[test]
    fn certificate_fingerprint_matches_key_fingerprint() {
        let identity = DeviceIdentity::generate().unwrap();
        let from_cert = fingerprint_from_certificate(identity.certificate_der()).unwrap();
        assert_eq!(from_cert, identity.fingerprint());
    }

    #[test]
    fn garbage_certificate_is_rejected() {
        assert!(fingerprint_from_certificate(b"not a cert").is_err());
    }

    #[test]
    fn corrupt_key_is_rejected() {
        assert!(DeviceIdentity::from_pkcs8(b"broken").is_err());
    }

    #[test]
    fn debug_output_hides_private_key() {
        let identity = DeviceIdentity::generate().unwrap();
        let text = format!("{identity:?}");
        assert!(text.contains("fingerprint"));
        assert!(!text.contains("private"));
    }
}
