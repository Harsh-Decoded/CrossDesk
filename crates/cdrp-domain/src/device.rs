//! Devices known to CrossDesk.

use std::fmt;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{DeviceFingerprint, PermissionSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Platform {
    Windows,
    Linux,
    Android,
    Ios,
    Unknown,
}

impl Platform {
    /// Platform this binary was built for.
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Platform::Windows
        } else if cfg!(target_os = "android") {
            Platform::Android
        } else if cfg!(target_os = "ios") {
            Platform::Ios
        } else if cfg!(target_os = "linux") {
            Platform::Linux
        } else {
            Platform::Unknown
        }
    }

    pub const fn as_str(self) -> &'static str {
        match self {
            Platform::Windows => "windows",
            Platform::Linux => "linux",
            Platform::Android => "android",
            Platform::Ios => "ios",
            Platform::Unknown => "unknown",
        }
    }

    pub fn parse(value: &str) -> Self {
        match value {
            "windows" => Platform::Windows,
            "linux" => Platform::Linux,
            "android" => Platform::Android,
            "ios" => Platform::Ios,
            _ => Platform::Unknown,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum DeviceNameError {
    #[error("device name must not be empty")]
    Empty,
    #[error("device name must be at most {max} characters")]
    TooLong { max: usize },
    #[error("device name must not contain control characters")]
    ControlCharacter,
}

/// A validated, user-visible device name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct DeviceName(String);

impl DeviceName {
    pub const MAX_CHARS: usize = 64;

    pub fn new(value: &str) -> Result<Self, DeviceNameError> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err(DeviceNameError::Empty);
        }
        if trimmed.chars().count() > Self::MAX_CHARS {
            return Err(DeviceNameError::TooLong {
                max: Self::MAX_CHARS,
            });
        }
        if trimmed.chars().any(char::is_control) {
            return Err(DeviceNameError::ControlCharacter);
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// Accepts any peer-supplied name, replacing it with a safe default if invalid.
    pub fn sanitize_or_default(value: &str) -> Self {
        Self::new(value).unwrap_or_else(|_| Self("Unknown device".to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl TryFrom<String> for DeviceName {
    type Error = DeviceNameError;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(&value)
    }
}

impl From<DeviceName> for String {
    fn from(name: DeviceName) -> Self {
        name.0
    }
}

impl fmt::Display for DeviceName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Identity and description of one device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub fingerprint: DeviceFingerprint,
    pub name: DeviceName,
    pub platform: Platform,
}

/// A viewer the host owner enrolled for unattended access.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrustedDevice {
    pub device: DeviceInfo,
    pub permissions: PermissionSet,
    pub added_at_unix: u64,
    pub last_seen_unix: Option<u64>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn name_is_trimmed() {
        assert_eq!(
            DeviceName::new("  Office PC ").unwrap().as_str(),
            "Office PC"
        );
    }

    #[test]
    fn empty_name_is_rejected() {
        assert_eq!(DeviceName::new("   "), Err(DeviceNameError::Empty));
    }

    #[test]
    fn long_name_is_rejected() {
        let long = "x".repeat(DeviceName::MAX_CHARS + 1);
        assert!(matches!(
            DeviceName::new(&long),
            Err(DeviceNameError::TooLong { .. })
        ));
    }

    #[test]
    fn control_characters_are_rejected() {
        assert_eq!(
            DeviceName::new("evil\u{1b}[31m"),
            Err(DeviceNameError::ControlCharacter)
        );
    }

    #[test]
    fn bad_peer_name_falls_back_to_default() {
        assert_eq!(
            DeviceName::sanitize_or_default("").as_str(),
            "Unknown device"
        );
    }

    #[test]
    fn platform_round_trips() {
        for platform in [
            Platform::Windows,
            Platform::Linux,
            Platform::Android,
            Platform::Ios,
        ] {
            assert_eq!(Platform::parse(platform.as_str()), platform);
        }
    }
}
