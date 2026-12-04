//! Video stream values.

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// One H.264 access unit in Annex-B format.
#[derive(Clone, PartialEq, Eq)]
pub struct EncodedFrame {
    pub data: Vec<u8>,
    pub keyframe: bool,
    pub width: u32,
    pub height: u32,
    pub timestamp_us: u64,
}

impl std::fmt::Debug for EncodedFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("EncodedFrame")
            .field("bytes", &self.data.len())
            .field("keyframe", &self.keyframe)
            .field("width", &self.width)
            .field("height", &self.height)
            .field("timestamp_us", &self.timestamp_us)
            .finish()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MonitorInfo {
    pub id: u32,
    pub name: String,
    /// Top-left corner on the host's virtual desktop. Only meaningful on the host.
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum VideoSettingsError {
    #[error("frame rate must be between {min} and {max}", min = VideoSettings::MIN_FPS, max = VideoSettings::MAX_FPS)]
    FrameRate,
    #[error("bitrate must be between {min} and {max} kbps", min = VideoSettings::MIN_KBPS, max = VideoSettings::MAX_KBPS)]
    Bitrate,
}

/// Stream quality the viewer asks for. The host clamps it to its own limits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoSettings {
    max_fps: u32,
    bitrate_kbps: u32,
}

impl VideoSettings {
    pub const MIN_FPS: u32 = 1;
    pub const MAX_FPS: u32 = 60;
    pub const MIN_KBPS: u32 = 250;
    pub const MAX_KBPS: u32 = 50_000;

    pub fn new(max_fps: u32, bitrate_kbps: u32) -> Result<Self, VideoSettingsError> {
        if !(Self::MIN_FPS..=Self::MAX_FPS).contains(&max_fps) {
            return Err(VideoSettingsError::FrameRate);
        }
        if !(Self::MIN_KBPS..=Self::MAX_KBPS).contains(&bitrate_kbps) {
            return Err(VideoSettingsError::Bitrate);
        }
        Ok(Self {
            max_fps,
            bitrate_kbps,
        })
    }

    /// Clamps untrusted values into the valid range.
    pub fn clamped(max_fps: u32, bitrate_kbps: u32) -> Self {
        Self {
            max_fps: max_fps.clamp(Self::MIN_FPS, Self::MAX_FPS),
            bitrate_kbps: bitrate_kbps.clamp(Self::MIN_KBPS, Self::MAX_KBPS),
        }
    }

    pub const fn max_fps(self) -> u32 {
        self.max_fps
    }

    pub const fn bitrate_kbps(self) -> u32 {
        self.bitrate_kbps
    }
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            max_fps: 30,
            bitrate_kbps: 8_000,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_ranges() {
        assert!(VideoSettings::new(30, 4000).is_ok());
        assert_eq!(
            VideoSettings::new(0, 4000),
            Err(VideoSettingsError::FrameRate)
        );
        assert_eq!(VideoSettings::new(30, 1), Err(VideoSettingsError::Bitrate));
    }

    #[test]
    fn clamps_untrusted_values() {
        let settings = VideoSettings::clamped(1000, 0);
        assert_eq!(settings.max_fps(), VideoSettings::MAX_FPS);
        assert_eq!(settings.bitrate_kbps(), VideoSettings::MIN_KBPS);
    }
}
