//! The picture of a screen, in both directions.

use cdrp_domain::{EncodedFrame, MonitorInfo};

#[derive(Debug, Clone, uniffi::Record)]
pub struct FfiMonitor {
    pub id: u32,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
}

impl From<FfiMonitor> for MonitorInfo {
    fn from(monitor: FfiMonitor) -> Self {
        Self {
            id: monitor.id,
            name: monitor.name,
            x: 0,
            y: 0,
            width: monitor.width,
            height: monitor.height,
            primary: monitor.primary,
        }
    }
}

/// One H.264 Annex-B access unit.
#[derive(Clone, uniffi::Record)]
pub struct FfiFrame {
    pub data: Vec<u8>,
    pub keyframe: bool,
    pub width: u32,
    pub height: u32,
    pub timestamp_us: u64,
}

impl std::fmt::Debug for FfiFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FfiFrame({} bytes)", self.data.len())
    }
}

impl From<EncodedFrame> for FfiFrame {
    fn from(frame: EncodedFrame) -> Self {
        Self {
            data: frame.data,
            keyframe: frame.keyframe,
            width: frame.width,
            height: frame.height,
            timestamp_us: frame.timestamp_us,
        }
    }
}

impl From<FfiFrame> for EncodedFrame {
    fn from(frame: FfiFrame) -> Self {
        Self {
            data: frame.data,
            keyframe: frame.keyframe,
            width: frame.width,
            height: frame.height,
            timestamp_us: frame.timestamp_us,
        }
    }
}
