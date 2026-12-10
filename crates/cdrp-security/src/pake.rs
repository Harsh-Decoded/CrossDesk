//! SPAKE2 password authentication bound to the TLS channel.
//!
//! Flow (both sides already share a QUIC/TLS connection):
//! 1. Each side starts SPAKE2 with the Argon2id secret and sends its message.
//! 2. Each side finishes SPAKE2 and gets a shared key. Wrong password = different keys.
//! 3. Each side sends `HMAC(key, role || tls_exporter)`. The TLS exporter value is
//!    unique per connection, so a man-in-the-middle relaying messages between two
//!    different TLS sessions fails this check.

use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use spake2::{Ed25519Group, Identity, Password, Spake2};
use subtle::ConstantTimeEq;
use thiserror::Error;
use zeroize::Zeroizing;

type HmacSha256 = Hmac<Sha256>;

const VIEWER_ID: &[u8] = b"cdrp-viewer";
const HOST_ID: &[u8] = b"cdrp-host";
const CONFIRM_LABEL: &[u8] = b"cdrp-pake-confirm-v1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PakeRole {
    Viewer,
    Host,
}

impl PakeRole {
    const fn tag(self) -> u8 {
        match self {
            PakeRole::Viewer => 1,
            PakeRole::Host => 2,
        }
    }

    const fn peer(self) -> Self {
        match self {
            PakeRole::Viewer => PakeRole::Host,
            PakeRole::Host => PakeRole::Viewer,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PakeError {
    #[error("peer sent an invalid SPAKE2 message")]
    BadMessage,
    #[error("password confirmation failed")]
    ConfirmationFailed,
}

/// First half of a SPAKE2 run.
pub struct PakeSession {
    role: PakeRole,
    state: Spake2<Ed25519Group>,
}

impl std::fmt::Debug for PakeSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PakeSession")
            .field("role", &self.role)
            .finish_non_exhaustive()
    }
}

impl PakeSession {
    /// Starts SPAKE2. Returns the session and the message to send to the peer.
    pub fn start(role: PakeRole, secret: &[u8]) -> (Self, Vec<u8>) {
        let password = Password::new(secret);
        let viewer = Identity::new(VIEWER_ID);
        let host = Identity::new(HOST_ID);
        let (state, outbound) = match role {
            PakeRole::Viewer => Spake2::<Ed25519Group>::start_a(&password, &viewer, &host),
            PakeRole::Host => Spake2::<Ed25519Group>::start_b(&password, &viewer, &host),
        };
        (Self { role, state }, outbound)
    }

    /// Finishes SPAKE2 with the peer's message.
    pub fn finish(self, peer_message: &[u8]) -> Result<SharedKey, PakeError> {
        let key = self
            .state
            .finish(peer_message)
            .map_err(|_| PakeError::BadMessage)?;
        Ok(SharedKey {
            role: self.role,
            key: Zeroizing::new(key),
        })
    }
}

/// Key both sides hold after SPAKE2. Only used to prove the password.
pub struct SharedKey {
    role: PakeRole,
    key: Zeroizing<Vec<u8>>,
}

impl std::fmt::Debug for SharedKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SharedKey").finish_non_exhaustive()
    }
}

impl SharedKey {
    /// MAC this side sends to prove it knows the password.
    pub fn confirmation(&self, channel_binding: &[u8]) -> Vec<u8> {
        mac(&self.key, self.role, channel_binding)
    }

    /// Checks the MAC the peer sent, in constant time.
    pub fn verify_peer(&self, channel_binding: &[u8], peer_mac: &[u8]) -> Result<(), PakeError> {
        let expected = mac(&self.key, self.role.peer(), channel_binding);
        if expected.ct_eq(peer_mac).into() {
            Ok(())
        } else {
            Err(PakeError::ConfirmationFailed)
        }
    }
}

fn mac(key: &[u8], role: PakeRole, channel_binding: &[u8]) -> Vec<u8> {
    // HMAC accepts keys of any length, so this cannot fail.
    let Ok(mut hmac) = HmacSha256::new_from_slice(key) else {
        return Vec::new();
    };
    hmac.update(CONFIRM_LABEL);
    hmac.update(&[role.tag()]);
    hmac.update(channel_binding);
    hmac.finalize().into_bytes().to_vec()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(viewer_secret: &[u8], host_secret: &[u8]) -> (SharedKey, SharedKey) {
        let (viewer, viewer_msg) = PakeSession::start(PakeRole::Viewer, viewer_secret);
        let (host, host_msg) = PakeSession::start(PakeRole::Host, host_secret);
        (
            viewer.finish(&host_msg).unwrap(),
            host.finish(&viewer_msg).unwrap(),
        )
    }

    #[test]
    fn same_secret_and_channel_confirms_both_ways() {
        let (viewer, host) = run(b"secret", b"secret");
        let binding = b"channel";
        assert!(
            host.verify_peer(binding, &viewer.confirmation(binding))
                .is_ok()
        );
        assert!(
            viewer
                .verify_peer(binding, &host.confirmation(binding))
                .is_ok()
        );
    }

    #[test]
    fn wrong_secret_fails_confirmation() {
        let (viewer, host) = run(b"guess", b"secret");
        let binding = b"channel";
        assert_eq!(
            host.verify_peer(binding, &viewer.confirmation(binding)),
            Err(PakeError::ConfirmationFailed)
        );
    }

    #[test]
    fn different_channels_fail_confirmation() {
        let (viewer, host) = run(b"secret", b"secret");
        assert!(
            host.verify_peer(b"host-tls", &viewer.confirmation(b"viewer-tls"))
                .is_err()
        );
    }

    #[test]
    fn reflected_mac_is_rejected() {
        let (_, host) = run(b"secret", b"secret");
        let binding = b"channel";
        let reflected = host.confirmation(binding);
        assert!(host.verify_peer(binding, &reflected).is_err());
    }

    #[test]
    fn garbage_message_is_rejected() {
        let (viewer, _) = PakeSession::start(PakeRole::Viewer, b"secret");
        assert_eq!(viewer.finish(b"junk").unwrap_err(), PakeError::BadMessage);
    }
}
