//! Unattended-access password handling.
//!
//! The host never stores the password. It stores an Argon2id hash (the "verifier")
//! plus the salt and cost settings. The viewer receives salt and settings, runs the
//! same Argon2id, and both sides feed the result into SPAKE2. The password itself
//! never crosses the network.

use argon2::{Algorithm, Argon2, Params, Version};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use zeroize::Zeroizing;

const SALT_BYTES: usize = 16;
const HASH_BYTES: usize = 32;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PasswordError {
    #[error("Argon2 settings from the host are outside safe limits")]
    UnsafeSettings,
    #[error("Argon2 hashing failed")]
    Hashing,
}

/// Argon2id cost settings. Sent by the host, checked by the viewer before use.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Argon2Settings {
    pub salt: Vec<u8>,
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Argon2Settings {
    /// OWASP-recommended Argon2id cost (stronger than the 19 MiB minimum).
    const DEFAULT_MEMORY_KIB: u32 = 64 * 1024;
    const DEFAULT_ITERATIONS: u32 = 3;
    const DEFAULT_PARALLELISM: u32 = 1;

    // Caps protect a viewer from a malicious host asking for huge work.
    const MAX_MEMORY_KIB: u32 = 256 * 1024;
    const MIN_MEMORY_KIB: u32 = 19 * 1024;
    const MAX_ITERATIONS: u32 = 10;
    const MAX_PARALLELISM: u32 = 4;

    fn new_random() -> Self {
        let mut salt = vec![0u8; SALT_BYTES];
        rand::fill(&mut salt);
        Self {
            salt,
            memory_kib: Self::DEFAULT_MEMORY_KIB,
            iterations: Self::DEFAULT_ITERATIONS,
            parallelism: Self::DEFAULT_PARALLELISM,
        }
    }

    pub fn validate(&self) -> Result<(), PasswordError> {
        let salt_ok = (SALT_BYTES..=64).contains(&self.salt.len());
        let memory_ok = (Self::MIN_MEMORY_KIB..=Self::MAX_MEMORY_KIB).contains(&self.memory_kib);
        let iterations_ok = (1..=Self::MAX_ITERATIONS).contains(&self.iterations);
        let parallelism_ok = (1..=Self::MAX_PARALLELISM).contains(&self.parallelism);
        if salt_ok && memory_ok && iterations_ok && parallelism_ok {
            Ok(())
        } else {
            Err(PasswordError::UnsafeSettings)
        }
    }
}

/// What the host stores instead of the password.
#[derive(Clone, Serialize, Deserialize)]
pub struct PasswordVerifier {
    settings: Argon2Settings,
    hash: Zeroizing<Vec<u8>>,
}

impl std::fmt::Debug for PasswordVerifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PasswordVerifier").finish_non_exhaustive()
    }
}

impl PasswordVerifier {
    /// Hashes a new password with a fresh random salt.
    pub fn create(password: &str) -> Result<Self, PasswordError> {
        let settings = Argon2Settings::new_random();
        let hash = derive_pake_secret(password, &settings)?;
        Ok(Self {
            settings,
            hash: Zeroizing::new(hash.to_vec()),
        })
    }

    /// Whether both were made when the same password was set. Each time gets its own salt.
    pub fn is_same_as(&self, other: &Self) -> bool {
        self.settings.salt == other.settings.salt
    }

    pub fn settings(&self) -> &Argon2Settings {
        &self.settings
    }

    /// Secret fed into SPAKE2 on the host side.
    pub fn pake_secret(&self) -> &[u8] {
        &self.hash
    }
}

/// Runs Argon2id over the password. Both viewer and host call this.
pub fn derive_pake_secret(
    password: &str,
    settings: &Argon2Settings,
) -> Result<Zeroizing<[u8; HASH_BYTES]>, PasswordError> {
    settings.validate()?;
    let params = Params::new(
        settings.memory_kib,
        settings.iterations,
        settings.parallelism,
        Some(HASH_BYTES),
    )
    .map_err(|_| PasswordError::UnsafeSettings)?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut output = Zeroizing::new([0u8; HASH_BYTES]);
    argon
        .hash_password_into(password.as_bytes(), &settings.salt, output.as_mut())
        .map_err(|_| PasswordError::Hashing)?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn viewer_and_host_derive_the_same_secret() {
        let verifier = PasswordVerifier::create("correct horse").unwrap();
        let viewer_secret = derive_pake_secret("correct horse", verifier.settings()).unwrap();
        assert_eq!(viewer_secret.as_slice(), verifier.pake_secret());
    }

    #[test]
    fn wrong_password_gives_different_secret() {
        let verifier = PasswordVerifier::create("correct horse").unwrap();
        let viewer_secret = derive_pake_secret("wrong horse", verifier.settings()).unwrap();
        assert_ne!(viewer_secret.as_slice(), verifier.pake_secret());
    }

    #[test]
    fn same_password_gets_unique_salt() {
        let first = PasswordVerifier::create("correct horse").unwrap();
        let second = PasswordVerifier::create("correct horse").unwrap();
        assert_ne!(first.settings().salt, second.settings().salt);
        assert!(!first.is_same_as(&second));
        assert_ne!(first.pake_secret(), second.pake_secret());
    }

    #[test]
    fn verifier_never_contains_plaintext() {
        let verifier = PasswordVerifier::create("plaintext-check").unwrap();
        let json = serde_json::to_string(&verifier).unwrap();
        assert!(!json.contains("plaintext-check"));
        assert!(!format!("{verifier:?}").contains("plaintext-check"));
    }

    #[test]
    fn rejects_abusive_host_settings() {
        let mut settings = Argon2Settings::new_random();
        settings.memory_kib = u32::MAX;
        assert_eq!(
            derive_pake_secret("x", &settings).unwrap_err(),
            PasswordError::UnsafeSettings
        );
        let mut weak = Argon2Settings::new_random();
        weak.memory_kib = 8;
        assert!(weak.validate().is_err());
        let mut no_salt = Argon2Settings::new_random();
        no_salt.salt.clear();
        assert!(no_salt.validate().is_err());
    }

    #[test]
    fn verifier_survives_serialization() {
        let verifier = PasswordVerifier::create("round trip").unwrap();
        let json = serde_json::to_string(&verifier).unwrap();
        let restored: PasswordVerifier = serde_json::from_str(&json).unwrap();
        assert_eq!(restored.pake_secret(), verifier.pake_secret());
        assert!(restored.is_same_as(&verifier));
    }
}
