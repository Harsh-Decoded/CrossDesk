//! CrossDesk security primitives.
//!
//! * [`identity`] — per-device Ed25519 key and self-signed TLS certificate.
//! * [`password`] — Argon2id password verifier stored on the host.
//! * [`pake`] — SPAKE2 password authentication bound to the TLS channel.
//! * [`sas`] — short code both users compare to detect a man-in-the-middle.

pub mod identity;
pub mod pake;
pub mod password;
pub mod sas;

pub use identity::{DeviceIdentity, IdentityError, fingerprint_from_certificate};
pub use pake::{PakeError, PakeRole, PakeSession, SharedKey};
pub use password::{Argon2Settings, PasswordError, PasswordVerifier, derive_pake_secret};
pub use sas::short_auth_code;

/// TLS exporter label used to bind SPAKE2 confirmation to one QUIC connection.
pub const EXPORTER_LABEL_PAKE: &[u8] = b"EXPORTER-CDRP-PAKE-BINDING";
/// TLS exporter label used to derive the short authentication code.
pub const EXPORTER_LABEL_SAS: &[u8] = b"EXPORTER-CDRP-SAS";
/// Length of exported keying material.
pub const EXPORTER_LEN: usize = 32;
