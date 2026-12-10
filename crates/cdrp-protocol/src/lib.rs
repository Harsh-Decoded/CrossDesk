//! CDRP (CrossDesk Remote Protocol) wire format.
//!
//! * [`pb`] — generated protobuf messages.
//! * [`StreamKind`] — the tag byte that opens every QUIC stream.
//! * [`framing`] — length-prefixed message framing with strict size limits.
//! * [`convert`] — safe conversion between wire messages and domain types.

pub mod convert;
pub mod framing;
mod stream;

pub use framing::{FrameError, read_message, write_message};
pub use stream::StreamKind;

/// Generated protobuf types for `cdrp.v1`.
#[allow(clippy::all, clippy::pedantic, missing_debug_implementations)]
pub mod pb {
    include!(concat!(env!("OUT_DIR"), "/cdrp.v1.rs"));
}

/// QUIC ALPN identifier. Peers that do not speak CDRP v1 fail the TLS handshake.
pub const ALPN: &[u8] = b"cdrp/1";

/// Default UDP port a host listens on.
pub const DEFAULT_PORT: u16 = 46_464;

/// mDNS service type used for LAN discovery.
pub const MDNS_SERVICE_TYPE: &str = "_cdrp._udp.local.";
