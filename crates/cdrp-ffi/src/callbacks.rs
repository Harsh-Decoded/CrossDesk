//! Interfaces implemented in Kotlin or Swift, and the Rust adapters that turn them
//! into application ports.

use std::sync::Arc;

use async_trait::async_trait;
use cdrp_application::CancellationToken;
use cdrp_application::ports::{
    ClipboardPort, ConsentDecision, ConsentPrompt, ConsentRequest, HostEvent, HostObserver,
    InputInjector, MediaError, SystemError, VideoSink, VideoSource, VideoSourceFactory,
    ViewerEvent, ViewerObserver,
};
use cdrp_domain::{EncodedFrame, InputEvent, MonitorInfo, VideoSettings};

use crate::error::FfiError;
use crate::types::{
    FfiConsentDecision, FfiConsentRequest, FfiFrame, FfiHostEvent, FfiInputEvent, FfiMonitor,
    FfiPeer, FfiTransfer, FfiViewerEvent,
};

// ---------- viewer side ----------

#[uniffi::export(with_foreign)]
pub trait ViewerListener: Send + Sync {
    /// H.264 Annex-B access unit to decode (MediaCodec / VideoToolbox).
    fn on_frame(&self, frame: FfiFrame);
    fn on_event(&self, event: FfiViewerEvent);
}

/// Passes one connection's frames and events to the app, until that connection is stopped
/// or replaced: after that the app hears nothing more from it.
pub(crate) struct ViewerBridge {
    listener: Arc<dyn ViewerListener>,
    attempt: CancellationToken,
}

impl ViewerBridge {
    pub fn new(listener: Arc<dyn ViewerListener>, attempt: CancellationToken) -> Self {
        Self { listener, attempt }
    }

    fn is_current(&self) -> bool {
        !self.attempt.is_cancelled()
    }
}

impl VideoSink for ViewerBridge {
    fn on_frame(&self, frame: EncodedFrame) {
        if self.is_current() {
            self.listener.on_frame(frame.into());
        }
    }
}

impl ViewerObserver for ViewerBridge {
    fn on_viewer_event(&self, event: ViewerEvent) {
        if !self.is_current() {
            return;
        }
        let event = match event {
            ViewerEvent::Connected { .. } => return,
            ViewerEvent::AwaitingApproval { short_auth_code } => {
                FfiViewerEvent::AwaitingApproval { short_auth_code }
            }
            ViewerEvent::PermissionsChanged { permissions } => FfiViewerEvent::PermissionsChanged {
                permissions: permissions.into(),
            },
            ViewerEvent::ClipboardReceived => FfiViewerEvent::ClipboardReceived,
            ViewerEvent::Disconnected { reason } => FfiViewerEvent::Disconnected {
                reason: reason.describe().to_owned(),
            },
            ViewerEvent::Transfer(update) => FfiViewerEvent::Transfer {
                transfer: FfiTransfer::from(&update),
            },
        };
        self.listener.on_event(event);
    }
}

// ---------- host side (Android) ----------

/// Screen frames already encoded by the platform (MediaProjection + MediaCodec).
#[uniffi::export(with_foreign)]
pub trait FrameSource: Send + Sync {
    fn monitors(&self) -> Vec<FfiMonitor>;
    fn start(&self, monitor_id: u32, max_fps: u32, bitrate_kbps: u32) -> Result<(), FfiError>;
    /// Waits up to one frame interval. `None` means nothing new.
    fn next_frame(&self) -> Option<FfiFrame>;
    fn request_keyframe(&self);
    fn update_settings(&self, max_fps: u32, bitrate_kbps: u32);
    fn stop(&self);
}

#[uniffi::export(with_foreign)]
pub trait FrameSourceFactory: Send + Sync {
    fn create(&self) -> Result<Arc<dyn FrameSource>, FfiError>;
}

#[uniffi::export(with_foreign)]
pub trait InputSink: Send + Sync {
    fn inject(
        &self,
        event: FfiInputEvent,
        screen_width: u32,
        screen_height: u32,
    ) -> Result<(), FfiError>;
}

#[uniffi::export(with_foreign)]
pub trait ClipboardBridge: Send + Sync {
    fn read_text(&self) -> Option<String>;
    fn write_text(&self, text: String);
}

#[uniffi::export(with_foreign)]
pub trait ConsentHandler: Send + Sync {
    /// Blocks until the person at the phone answers (Rust calls it off the async threads).
    fn ask(&self, request: FfiConsentRequest) -> FfiConsentDecision;
    /// The request ended without an answer (the viewer left, or nobody answered in time):
    /// close its prompt and let `ask` return.
    fn dismiss(&self, request_id: String);
}

#[uniffi::export(with_foreign)]
pub trait HostListener: Send + Sync {
    fn on_event(&self, event: FfiHostEvent);
}

fn media(error: FfiError) -> MediaError {
    MediaError::CaptureUnavailable(error.to_string())
}

struct ForeignVideoSource(Arc<dyn FrameSource>);

impl VideoSource for ForeignVideoSource {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        Ok(self
            .0
            .monitors()
            .into_iter()
            .map(MonitorInfo::from)
            .collect())
    }

    fn start(&mut self, monitor_id: u32, settings: VideoSettings) -> Result<(), MediaError> {
        self.0
            .start(monitor_id, settings.max_fps(), settings.bitrate_kbps())
            .map_err(media)
    }

    fn next_frame(&mut self) -> Result<Option<EncodedFrame>, MediaError> {
        Ok(self.0.next_frame().map(EncodedFrame::from))
    }

    fn request_keyframe(&mut self) {
        self.0.request_keyframe();
    }

    fn update_settings(&mut self, settings: VideoSettings) -> Result<(), MediaError> {
        self.0
            .update_settings(settings.max_fps(), settings.bitrate_kbps());
        Ok(())
    }

    fn stop(&mut self) {
        self.0.stop();
    }
}

pub(crate) struct ForeignVideoFactory(pub Arc<dyn FrameSourceFactory>);

impl VideoSourceFactory for ForeignVideoFactory {
    /// Android opens capture at once (it asked for permission when sharing was turned on).
    fn create(&self, _cancel: &CancellationToken) -> Result<Box<dyn VideoSource>, MediaError> {
        let source = self.0.create().map_err(media)?;
        Ok(Box::new(ForeignVideoSource(source)))
    }
}

pub(crate) struct ForeignInput(pub Arc<dyn InputSink>);

impl InputInjector for ForeignInput {
    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
        self.0
            .inject(FfiInputEvent::from(event), monitor.width, monitor.height)
            .map_err(|error| SystemError::Other(error.to_string()))
    }
}

pub(crate) struct ForeignClipboard(pub Arc<dyn ClipboardBridge>);

impl ClipboardPort for ForeignClipboard {
    fn read_text(&self) -> Result<Option<String>, SystemError> {
        Ok(self.0.read_text())
    }

    fn write_text(&self, text: &str) -> Result<(), SystemError> {
        self.0.write_text(text.to_owned());
        Ok(())
    }
}

pub(crate) struct ForeignConsent(pub Arc<dyn ConsentHandler>);

#[async_trait]
impl ConsentPrompt for ForeignConsent {
    async fn ask(&self, request: ConsentRequest) -> ConsentDecision {
        let handler = Arc::clone(&self.0);
        let request = FfiConsentRequest {
            id: request.id,
            viewer: FfiPeer::from(&request.viewer),
            address: request.address.ip().to_string(),
            requested: request.requested.into(),
            short_auth_code: request.short_auth_code,
        };
        let answer = tokio::task::spawn_blocking(move || handler.ask(request)).await;
        match answer {
            Ok(decision) if decision.allow => ConsentDecision::Accept {
                permissions: decision.permissions.into(),
                trust_device: decision.trust_device,
            },
            _ => ConsentDecision::Deny,
        }
    }

    fn dismiss(&self, id: &str) {
        self.0.dismiss(id.to_owned());
    }
}

pub(crate) struct ForeignHostObserver(pub Arc<dyn HostListener>);

impl HostObserver for ForeignHostObserver {
    fn on_host_event(&self, event: HostEvent) {
        let event = match event {
            HostEvent::SessionStarted {
                session_id,
                viewer,
                permissions,
                ..
            } => FfiHostEvent::SessionStarted {
                session_id: session_id.to_string(),
                viewer: FfiPeer::from(&viewer),
                permissions: permissions.into(),
            },
            HostEvent::SessionEnded { session_id, reason } => FfiHostEvent::SessionEnded {
                session_id: session_id.to_string(),
                reason: reason.describe().to_owned(),
            },
            HostEvent::PermissionsChanged {
                session_id,
                permissions,
            } => FfiHostEvent::PermissionsChanged {
                session_id: session_id.to_string(),
                permissions: permissions.into(),
            },
            HostEvent::AuthenticationFailed { address } => FfiHostEvent::AuthenticationFailed {
                address: address.ip().to_string(),
            },
            HostEvent::Transfer(update) => FfiHostEvent::Transfer {
                transfer: FfiTransfer::from(&update),
            },
        };
        self.0.on_event(event);
    }
}
