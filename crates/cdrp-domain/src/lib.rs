//! CrossDesk domain model.
//!
//! Pure business rules: device identity, permissions, session lifecycle,
//! authentication throttling, input events, clipboard and file-transfer rules.
//! This crate has no I/O and no platform code.

pub mod auth;
pub mod clipboard;
pub mod copied_files;
pub mod device;
pub mod ids;
pub mod input;
pub mod names;
pub mod password_policy;
pub mod permissions;
pub mod session;
pub mod sound;
pub mod transfer;
pub mod video;

pub use auth::{AuthMethod, AuthThrottle};
pub use device::{DeviceInfo, DeviceName, Platform, TrustedDevice};
pub use ids::{DeviceFingerprint, DeviceId, SessionId, TransferId};
pub use input::{InputEvent, KeyCode, MouseButton, NormalizedPoint};
pub use permissions::{Permission, PermissionSet};
pub use session::{CloseReason, SessionEvent, SessionState, SessionStateMachine};
pub use sound::SoundProblem;
pub use video::{EncodedFrame, MonitorInfo, VideoSettings};

/// Protocol version spoken by this build.
pub const PROTOCOL_VERSION: u32 = 1;
