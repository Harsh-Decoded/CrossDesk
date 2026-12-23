//! Screen capture, encoding and video display ports.

use std::time::Duration;

use cdrp_domain::{EncodedFrame, MonitorInfo, VideoSettings};
use thiserror::Error;

use crate::CancellationToken;

#[derive(Debug, Error)]
pub enum MediaError {
    #[error("screen capture is not available: {0}")]
    CaptureUnavailable(String),
    #[error("the user did not allow screen capture")]
    PermissionDenied,
    #[error("monitor {0} does not exist")]
    UnknownMonitor(u32),
    #[error("video encoder error: {0}")]
    Encoder(String),
    #[error("media error: {0}")]
    Other(String),
    #[error("stopped because the viewer left")]
    Cancelled,
}

/// One captured screen image, 4 bytes per pixel in BGRA order.
#[derive(Clone)]
pub struct RawFrame {
    pub width: u32,
    pub height: u32,
    /// Bytes per row; may be larger than `width * 4`.
    pub stride: usize,
    pub bgra: Vec<u8>,
}

impl std::fmt::Debug for RawFrame {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "RawFrame({}x{})", self.width, self.height)
    }
}

/// Grabs images of one monitor. Implemented per OS.
pub trait ScreenCapture: Send {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError>;
    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError>;
    /// Waits up to `timeout` for a new image. `Ok(None)` means the screen did not change.
    fn next_frame(&mut self, timeout: Duration) -> Result<Option<RawFrame>, MediaError>;
    fn stop(&mut self);
    /// Whether [`Self::show_pointer`] can leave the mouse pointer out of the images.
    fn can_hide_pointer(&self) -> bool {
        false
    }
    /// Draws the mouse pointer into the images, as at the start, or leaves it out. This stays so
    /// when another monitor is chosen. An error means that there will be no more images.
    fn show_pointer(&mut self, _shown: bool) -> Result<(), MediaError> {
        Ok(())
    }
}

/// Compresses raw frames to H.264.
pub trait VideoEncoder: Send {
    fn encode(
        &mut self,
        frame: &RawFrame,
        timestamp_us: u64,
        force_keyframe: bool,
    ) -> Result<Option<EncodedFrame>, MediaError>;
    fn reconfigure(&mut self, settings: VideoSettings) -> Result<(), MediaError>;
}

/// Produces encoded frames for one session. Desktop builds it from
/// [`ScreenCapture`] + [`VideoEncoder`]; Android supplies hardware-encoded frames directly.
pub trait VideoSource: Send {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError>;
    fn start(&mut self, monitor_id: u32, settings: VideoSettings) -> Result<(), MediaError>;
    /// Blocks until the next frame is due. `Ok(None)` means nothing new to send.
    fn next_frame(&mut self) -> Result<Option<EncodedFrame>, MediaError>;
    fn request_keyframe(&mut self);
    fn update_settings(&mut self, settings: VideoSettings) -> Result<(), MediaError>;
    fn stop(&mut self);
    /// See [`ScreenCapture::can_hide_pointer`].
    fn can_hide_pointer(&self) -> bool {
        false
    }
    /// See [`ScreenCapture::show_pointer`].
    fn show_pointer(&mut self, _shown: bool) -> Result<(), MediaError> {
        Ok(())
    }
}

/// Creates a fresh [`VideoSource`] for each session.
pub trait VideoSourceFactory: Send + Sync {
    /// May wait for the person at the host, who is asked which screen to share (Wayland).
    /// When `cancel` fires the viewer has left: stop waiting, close that question and return
    /// [`MediaError::Cancelled`].
    fn create(&self, cancel: &CancellationToken) -> Result<Box<dyn VideoSource>, MediaError>;
}

/// Receives decoded-or-not frames on the viewer side (UI decodes them).
pub trait VideoSink: Send + Sync {
    fn on_frame(&self, frame: EncodedFrame);
}
