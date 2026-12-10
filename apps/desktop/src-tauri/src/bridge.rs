//! Adapters that connect application ports to the Tauri UI (events, channels, dialogs).

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, RwLock};

use async_trait::async_trait;
use cdrp_application::ports::{
    ConsentDecision, ConsentPrompt, ConsentRequest, DownloadStore, HostEvent, HostObserver,
    IncomingFile, StorageError, VideoSink, ViewerEvent, ViewerObserver,
};
use cdrp_application::viewer::ViewerSession;
use cdrp_domain::EncodedFrame;
use cdrp_domain::transfer::SafeFileName;
use cdrp_media::{CodecLibrary, H264Decoder};
use cdrp_storage::FolderDownloadStore;
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Emitter};
use tauri_plugin_notification::NotificationExt;
use tokio::sync::oneshot;

use crate::dto::{
    ConsentAnswerDto, ConsentRequestDto, HostEventDto, HostSessionDto, PeerDto, TransferDto,
    ViewerEventDto,
};
use crate::windows::reveal_main_window;

pub const EVENT_HOST: &str = "host-event";
pub const EVENT_CONSENT: &str = "consent-request";
/// A request nobody waits for any more (the viewer left, or nobody answered in time).
pub const EVENT_CONSENT_CLOSED: &str = "consent-closed";
pub const EVENT_NEARBY: &str = "nearby-changed";

/// Forwards host events to the UI and makes live sessions impossible to miss.
pub struct UiHostObserver {
    pub app: AppHandle,
}

impl HostObserver for UiHostObserver {
    fn on_host_event(&self, event: HostEvent) {
        let dto = match event {
            HostEvent::SessionStarted {
                session_id,
                viewer,
                method,
                permissions,
            } => {
                reveal_main_window(&self.app);
                let _ = self
                    .app
                    .notification()
                    .builder()
                    .title("Remote session started")
                    .body(format!("{} can now see this screen.", viewer.name))
                    .show();
                HostEventDto::SessionStarted {
                    session: HostSessionDto {
                        session_id: session_id.to_string(),
                        viewer: PeerDto::from(&viewer),
                        method: method.into(),
                        permissions: permissions.into(),
                        address: String::new(),
                    },
                }
            }
            HostEvent::SessionEnded { session_id, reason } => HostEventDto::SessionEnded {
                session_id: session_id.to_string(),
                reason: reason.describe(),
            },
            HostEvent::PermissionsChanged {
                session_id,
                permissions,
            } => HostEventDto::PermissionsChanged {
                session_id: session_id.to_string(),
                permissions: permissions.into(),
            },
            HostEvent::AuthenticationFailed { address } => HostEventDto::AuthenticationFailed {
                address: address.ip().to_string(),
            },
            HostEvent::Transfer(update) => HostEventDto::Transfer {
                transfer: TransferDto::from(&update),
            },
        };
        if let Err(error) = self.app.emit(EVENT_HOST, dto) {
            tracing::warn!(%error, "could not emit host event");
        }
    }
}

/// Asks the person at this computer whether a viewer may connect.
pub struct UiConsentPrompt {
    pub app: AppHandle,
    pending: Mutex<HashMap<String, oneshot::Sender<ConsentDecision>>>,
}

impl UiConsentPrompt {
    pub fn new(app: AppHandle) -> Self {
        Self {
            app,
            pending: Mutex::new(HashMap::new()),
        }
    }

    /// Delivers the user's answer. Returns `false` if the request already expired.
    pub fn answer(&self, request_id: &str, answer: ConsentAnswerDto) -> bool {
        let sender = self
            .pending
            .lock()
            .ok()
            .and_then(|mut pending| pending.remove(request_id));
        let decision = if answer.allow {
            ConsentDecision::Accept {
                permissions: answer.permissions.into(),
                trust_device: answer.trust_device,
            }
        } else {
            ConsentDecision::Deny
        };
        sender.is_some_and(|sender| sender.send(decision).is_ok())
    }
}

/// A prompt on screen. If the host stops waiting before it is answered (the viewer left, or
/// the time ran out), dropping this closes the prompt on the page.
struct OpenPrompt<'a> {
    prompt: &'a UiConsentPrompt,
    request_id: String,
}

impl Drop for OpenPrompt<'_> {
    fn drop(&mut self) {
        // An answered request was already removed by `answer`.
        let unanswered = self
            .prompt
            .pending
            .lock()
            .ok()
            .and_then(|mut pending| pending.remove(&self.request_id))
            .is_some();
        if unanswered {
            let _ = self.prompt.app.emit(EVENT_CONSENT_CLOSED, &self.request_id);
        }
    }
}

#[async_trait]
impl ConsentPrompt for UiConsentPrompt {
    async fn ask(&self, request: ConsentRequest) -> ConsentDecision {
        let request_id = uuid::Uuid::new_v4().to_string();
        let (sender, receiver) = oneshot::channel();
        if let Ok(mut pending) = self.pending.lock() {
            pending.insert(request_id.clone(), sender);
        }
        let open = OpenPrompt {
            prompt: self,
            request_id: request_id.clone(),
        };
        reveal_main_window(&self.app);
        let dto = ConsentRequestDto::new(request_id, &request);
        if self.app.emit(EVENT_CONSENT, dto).is_err() {
            return ConsentDecision::Deny;
        }
        let decision = receiver.await.unwrap_or(ConsentDecision::Deny);
        drop(open);
        decision
    }
}

pub type ViewerSessions = Arc<Mutex<HashMap<String, ViewerSession>>>;

/// Sends one viewer session's events to the UI through its own channel.
pub struct UiViewerObserver {
    pub events: Channel<ViewerEventDto>,
    pub sessions: ViewerSessions,
}

impl ViewerObserver for UiViewerObserver {
    fn on_viewer_event(&self, event: ViewerEvent) {
        let dto = match event {
            ViewerEvent::Connected { .. } => return,
            ViewerEvent::AwaitingApproval { short_auth_code } => {
                ViewerEventDto::AwaitingApproval { short_auth_code }
            }
            ViewerEvent::PermissionsChanged { permissions } => ViewerEventDto::PermissionsChanged {
                permissions: permissions.into(),
            },
            ViewerEvent::ClipboardReceived => ViewerEventDto::ClipboardReceived,
            ViewerEvent::Disconnected { reason } => {
                if let Ok(mut sessions) = self.sessions.lock() {
                    sessions.retain(|_, session| session.is_active());
                }
                ViewerEventDto::Disconnected {
                    reason: reason.describe(),
                }
            }
            ViewerEvent::Transfer(update) => ViewerEventDto::Transfer {
                transfer: TransferDto::from(&update),
            },
        };
        let _ = self.events.send(dto);
    }
}

const FRAME_HEADER_BYTES: usize = 20;
const KIND_H264: u8 = 0;
const KIND_RGBA: u8 = 1;

/// Binary frame message: 20-byte header, then H.264 (Annex-B) or RGBA pixels.
///
/// Header (little endian): kind u8, keyframe u8, 2 reserved, width u32, height u32,
/// timestamp_us u64.
fn frame_message(
    kind: u8,
    keyframe: bool,
    width: u32,
    height: u32,
    timestamp: u64,
    payload: &[u8],
) -> Vec<u8> {
    let mut message = Vec::with_capacity(FRAME_HEADER_BYTES + payload.len());
    message.extend_from_slice(&[kind, u8::from(keyframe), 0, 0]);
    message.extend_from_slice(&width.to_le_bytes());
    message.extend_from_slice(&height.to_le_bytes());
    message.extend_from_slice(&timestamp.to_le_bytes());
    message.extend_from_slice(payload);
    message
}

/// Streams video to the webview. Decodes in Rust when the webview has no H.264 decoder.
pub struct UiVideoSink {
    frames: Channel<InvokeResponseBody>,
    decoder: Option<Mutex<H264Decoder>>,
}

impl UiVideoSink {
    pub fn new(
        frames: Channel<InvokeResponseBody>,
        decode_in_core: bool,
        codec: &CodecLibrary,
    ) -> Self {
        let decoder = decode_in_core
            .then(|| H264Decoder::new(codec).ok())
            .flatten()
            .map(Mutex::new);
        Self { frames, decoder }
    }
}

impl VideoSink for UiVideoSink {
    fn on_frame(&self, frame: EncodedFrame) {
        let message = match &self.decoder {
            None => frame_message(
                KIND_H264,
                frame.keyframe,
                frame.width,
                frame.height,
                frame.timestamp_us,
                &frame.data,
            ),
            Some(decoder) => {
                let decoded = decoder
                    .lock()
                    .ok()
                    .and_then(|mut decoder| decoder.decode(&frame.data).ok().flatten());
                let Some(image) = decoded else { return };
                frame_message(
                    KIND_RGBA,
                    true,
                    image.width,
                    image.height,
                    frame.timestamp_us,
                    &image.rgba,
                )
            }
        };
        let _ = self.frames.send(InvokeResponseBody::Raw(message));
    }
}

/// Download folder that can change at runtime from Settings.
pub struct ChangeableDownloads {
    folder: RwLock<PathBuf>,
}

impl ChangeableDownloads {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder: RwLock::new(folder),
        }
    }

    pub fn set(&self, folder: PathBuf) {
        if let Ok(mut current) = self.folder.write() {
            *current = folder;
        }
    }

    pub fn get(&self) -> PathBuf {
        self.folder.read().map(|f| f.clone()).unwrap_or_default()
    }
}

#[async_trait]
impl DownloadStore for ChangeableDownloads {
    async fn begin(&self, name: &SafeFileName) -> Result<Box<dyn IncomingFile>, StorageError> {
        FolderDownloadStore::new(self.get()).begin(name).await
    }
}

/// Lets the UI list nearby hosts.
pub fn emit_nearby(app: &AppHandle, devices: Vec<crate::dto::NearbyDto>) {
    let _ = app.emit(EVENT_NEARBY, devices);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_header_layout() {
        let message = frame_message(KIND_H264, true, 1920, 1080, 7, &[9, 9]);
        assert_eq!(message.len(), FRAME_HEADER_BYTES + 2);
        assert_eq!(message[0], KIND_H264);
        assert_eq!(message[1], 1);
        assert_eq!(u32::from_le_bytes(message[4..8].try_into().unwrap()), 1920);
        assert_eq!(u32::from_le_bytes(message[8..12].try_into().unwrap()), 1080);
        assert_eq!(u64::from_le_bytes(message[12..20].try_into().unwrap()), 7);
        assert_eq!(&message[20..], &[9, 9]);
    }
}
