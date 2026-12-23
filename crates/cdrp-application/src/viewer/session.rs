//! A running viewer session: shows video, sends input, syncs clipboard, moves files.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    CloseReason, DeviceInfo, InputEvent, MonitorInfo, Permission, PermissionSet, SessionId,
    TransferId, VideoSettings,
};
use cdrp_protocol::convert::{
    close_reason_from_wire, close_reason_to_wire, frame_from_wire, input_to_wire,
};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use tokio::io::AsyncWriteExt;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use super::connect::Established;
use crate::clipboard_sync::ClipboardSync;
use crate::control::{ControlReader, ControlWriter, run_writer};
use crate::error::SessionError;
use crate::ports::{
    ByteReceiver, ClipboardPort, DownloadStore, IncomingStream, OutgoingFile, PeerConnection,
    VideoSink, ViewerEvent, ViewerObserver,
};
use crate::transfer::{RunningTransfers, TransferContext, receive_file, send_file};

const INPUT_QUEUE: usize = 1024;
const GOODBYE_GRACE: std::time::Duration = std::time::Duration::from_secs(1);

/// What the session reports to and gets from the UI.
#[derive(Clone)]
pub struct ViewerOutputs {
    pub events: Arc<dyn ViewerObserver>,
    pub video: Arc<dyn VideoSink>,
}

impl std::fmt::Debug for ViewerOutputs {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewerOutputs").finish_non_exhaustive()
    }
}

/// Handle the UI uses to drive a connected session. Cheap to clone.
#[derive(Clone)]
pub struct ViewerSession {
    shared: Arc<Shared>,
}

struct Shared {
    connection: Arc<dyn PeerConnection>,
    session_id: SessionId,
    host: DeviceInfo,
    monitors: Vec<MonitorInfo>,
    short_auth_code: String,
    permissions: watch::Receiver<PermissionSet>,
    control_tx: mpsc::Sender<Body>,
    input_tx: mpsc::Sender<InputEvent>,
    clipboard_enabled: Arc<AtomicBool>,
    cancel: CancellationToken,
    events: Arc<dyn ViewerObserver>,
    transfers: Arc<RunningTransfers>,
}

impl std::fmt::Debug for ViewerSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ViewerSession")
            .field("session_id", &self.shared.session_id)
            .field("host", &self.shared.host)
            .finish_non_exhaustive()
    }
}

pub(crate) struct SessionParts {
    pub connection: Arc<dyn PeerConnection>,
    pub established: Established,
    pub outputs: ViewerOutputs,
    pub clipboard: Option<Arc<dyn ClipboardPort>>,
    pub downloads: Arc<dyn DownloadStore>,
}

impl ViewerSession {
    pub(crate) fn start(parts: SessionParts) -> Self {
        let SessionParts {
            connection,
            established,
            outputs,
            clipboard,
            downloads,
        } = parts;
        let Established {
            host,
            session_id,
            monitors,
            active_monitor,
            permissions,
            reader,
            writer,
        } = established;

        let cancel = CancellationToken::new();
        let (control_tx, control_rx) = mpsc::channel::<Body>(64);
        let (input_tx, input_rx) = mpsc::channel::<InputEvent>(INPUT_QUEUE);
        let (permissions_tx, permissions_rx) = watch::channel(permissions);
        let clipboard_enabled = Arc::new(AtomicBool::new(true));
        let short_auth_code = connection.short_auth_code().unwrap_or_default();
        let transfers = Arc::new(RunningTransfers::default());

        let shared = Arc::new(Shared {
            connection: Arc::clone(&connection),
            session_id,
            host: host.clone(),
            monitors: monitors.clone(),
            short_auth_code,
            permissions: permissions_rx.clone(),
            control_tx: control_tx.clone(),
            input_tx,
            clipboard_enabled: Arc::clone(&clipboard_enabled),
            cancel: cancel.clone(),
            events: Arc::clone(&outputs.events),
            transfers: Arc::clone(&transfers),
        });

        outputs.events.on_viewer_event(ViewerEvent::Connected {
            session_id,
            host,
            monitors,
            active_monitor,
            permissions,
        });

        let clipboard = clipboard.map(ClipboardSync::new);
        let runtime = Runtime {
            connection,
            session_id,
            outputs,
            downloads,
            permissions: permissions_rx,
            clipboard,
            clipboard_enabled,
            transfers,
            cancel,
        };
        tokio::spawn(runtime.run(
            reader,
            writer,
            control_rx,
            permissions_tx,
            control_tx,
            input_rx,
        ));
        Self { shared }
    }

    pub fn session_id(&self) -> SessionId {
        self.shared.session_id
    }

    pub fn host(&self) -> &DeviceInfo {
        &self.shared.host
    }

    pub fn monitors(&self) -> &[MonitorInfo] {
        &self.shared.monitors
    }

    pub fn short_auth_code(&self) -> &str {
        &self.shared.short_auth_code
    }

    pub fn permissions(&self) -> PermissionSet {
        *self.shared.permissions.borrow()
    }

    pub fn is_active(&self) -> bool {
        !self.shared.cancel.is_cancelled()
    }

    /// Queues one input event. Returns `false` if it was dropped (not permitted or closed).
    pub fn send_input(&self, event: InputEvent) -> bool {
        if !self.permissions().allows(Permission::ControlInput) {
            return false;
        }
        self.shared.input_tx.try_send(event).is_ok()
    }

    pub fn select_monitor(&self, monitor_id: u32) {
        self.send_control(Body::SelectMonitor(pb::SelectMonitor { monitor_id }));
    }

    pub fn set_quality(&self, settings: VideoSettings) {
        self.send_control(Body::VideoQuality(pb::VideoQuality {
            max_fps: settings.max_fps(),
            bitrate_kbps: settings.bitrate_kbps(),
        }));
    }

    pub fn request_keyframe(&self) {
        self.send_control(Body::RequestKeyframe(pb::RequestKeyframe {}));
    }

    pub fn set_clipboard_sync(&self, enabled: bool) {
        self.shared
            .clipboard_enabled
            .store(enabled, Ordering::Relaxed);
    }

    pub async fn send_file(&self, file: OutgoingFile) -> Result<(), SessionError> {
        if !self.permissions().allows(Permission::FileTransfer) {
            return Err(SessionError::NotPermitted);
        }
        let context = transfer_context(
            self.shared.session_id,
            TransferDirection::Upload,
            &self.shared.transfers,
            &self.shared.events,
        );
        send_file(self.shared.connection.as_ref(), file, &context).await
    }

    /// Stops a file that is coming in or going out. Returns `false` if it is already over.
    pub fn stop_transfer(&self, transfer_id: &TransferId) -> bool {
        self.shared.transfers.stop(transfer_id)
    }

    pub fn disconnect(&self) {
        let goodbye = pb::Goodbye {
            reason: close_reason_to_wire(CloseReason::ViewerDisconnected).into(),
        };
        self.send_control(Body::Goodbye(goodbye));
        self.shared.cancel.cancel();
    }

    fn send_control(&self, body: Body) {
        if self.shared.control_tx.try_send(body).is_err() {
            tracing::debug!("control queue full or closed");
        }
    }
}

fn transfer_context(
    session_id: SessionId,
    direction: TransferDirection,
    running: &Arc<RunningTransfers>,
    events: &Arc<dyn ViewerObserver>,
) -> TransferContext {
    let events = Arc::clone(events);
    TransferContext {
        session_id,
        direction,
        running: Arc::clone(running),
        on_update: Arc::new(move |update| events.on_viewer_event(ViewerEvent::Transfer(update))),
    }
}

struct Runtime {
    connection: Arc<dyn PeerConnection>,
    session_id: SessionId,
    outputs: ViewerOutputs,
    downloads: Arc<dyn DownloadStore>,
    permissions: watch::Receiver<PermissionSet>,
    clipboard: Option<ClipboardSync>,
    clipboard_enabled: Arc<AtomicBool>,
    transfers: Arc<RunningTransfers>,
    cancel: CancellationToken,
}

impl Runtime {
    async fn run(
        self,
        reader: ControlReader,
        writer: ControlWriter,
        outgoing: mpsc::Receiver<Body>,
        permissions_tx: watch::Sender<PermissionSet>,
        control_tx: mpsc::Sender<Body>,
        input_rx: mpsc::Receiver<InputEvent>,
    ) {
        let task_cancel = CancellationToken::new();
        let mut tasks = JoinSet::new();
        tasks.spawn(run_writer(writer, outgoing, task_cancel.clone()));
        tasks.spawn(send_input(
            Arc::clone(&self.connection),
            input_rx,
            task_cancel.clone(),
        ));
        tasks.spawn(self.accept_streams(task_cancel.clone()));
        if let Some(sync) = self.clipboard.clone() {
            let permissions = self.permissions.clone();
            let enabled = Arc::clone(&self.clipboard_enabled);
            tasks.spawn(sync.watch_local(
                control_tx.clone(),
                move || {
                    enabled.load(Ordering::Relaxed)
                        && permissions.borrow().allows(Permission::Clipboard)
                },
                task_cancel.clone(),
            ));
        }
        drop(control_tx);

        let reason = self.read_control(reader, &permissions_tx).await;
        self.cancel.cancel();
        task_cancel.cancel();
        while tasks.join_next().await.is_some() {}
        if reason == CloseReason::ViewerDisconnected {
            // Give the host time to read our Goodbye: closing at once can drop it.
            let _ = tokio::time::timeout(GOODBYE_GRACE, self.connection.closed()).await;
        }
        self.connection.close(reason);
        self.outputs
            .events
            .on_viewer_event(ViewerEvent::Disconnected { reason });
    }

    async fn read_control(
        &self,
        mut reader: ControlReader,
        permissions_tx: &watch::Sender<PermissionSet>,
    ) -> CloseReason {
        loop {
            let message = tokio::select! {
                () = self.cancel.cancelled() => return CloseReason::ViewerDisconnected,
                () = self.connection.closed() => return CloseReason::NetworkLost,
                message = reader.next() => message,
            };
            let body = match message {
                Ok(Some(body)) => body,
                Ok(None) => return CloseReason::HostDisconnected,
                Err(error) => return error.close_reason(),
            };
            match body {
                Body::Clipboard(update) => self.apply_clipboard(update.text).await,
                Body::PermissionsUpdate(update) => {
                    let permissions = PermissionSet::from_bits_truncate(update.permissions);
                    permissions_tx.send_replace(permissions);
                    self.outputs
                        .events
                        .on_viewer_event(ViewerEvent::PermissionsChanged { permissions });
                }
                Body::Goodbye(goodbye) => return close_reason_from_wire(goodbye.reason()),
                Body::Ping(_) | Body::Pong(_) => {}
                _ => return CloseReason::ProtocolViolation,
            }
        }
    }

    async fn apply_clipboard(&self, text: String) {
        let allowed = self.clipboard_enabled.load(Ordering::Relaxed)
            && self.permissions.borrow().allows(Permission::Clipboard);
        if let (true, Some(sync)) = (allowed, &self.clipboard) {
            sync.apply_remote(text).await;
            self.outputs
                .events
                .on_viewer_event(ViewerEvent::ClipboardReceived);
        }
    }

    fn accept_streams(
        &self,
        cancel: CancellationToken,
    ) -> impl Future<Output = ()> + Send + 'static {
        let connection = Arc::clone(&self.connection);
        let video = Arc::clone(&self.outputs.video);
        let context = transfer_context(
            self.session_id,
            TransferDirection::Download,
            &self.transfers,
            &self.outputs.events,
        );
        let downloads = Arc::clone(&self.downloads);
        let permissions = self.permissions.clone();
        async move {
            let mut children = JoinSet::new();
            loop {
                let incoming = tokio::select! {
                    () = cancel.cancelled() => break,
                    incoming = connection.accept_stream() => incoming,
                };
                match incoming {
                    Ok(IncomingStream::Unidirectional {
                        kind: StreamKind::Video,
                        recv,
                    }) => {
                        children.spawn(receive_video(recv, Arc::clone(&video)));
                    }
                    Ok(IncomingStream::Bidirectional {
                        kind: StreamKind::File,
                        send,
                        recv,
                    }) => {
                        let allowed = permissions.borrow().allows(Permission::FileTransfer);
                        let downloads = Arc::clone(&downloads);
                        let context = context.clone();
                        children.spawn(async move {
                            let _ = receive_file(send, recv, allowed, downloads.as_ref(), &context)
                                .await;
                        });
                    }
                    Ok(other) => tracing::debug!(?other, "ignoring unexpected stream"),
                    Err(_) => break,
                }
            }
            children.abort_all();
        }
    }
}

async fn receive_video(mut recv: ByteReceiver, sink: Arc<dyn VideoSink>) {
    let max = StreamKind::Video.max_message_bytes();
    while let Ok(Some(frame)) = read_message::<_, pb::VideoFrame>(&mut recv, max).await {
        sink.on_frame(frame_from_wire(frame));
    }
}

async fn send_input(
    connection: Arc<dyn PeerConnection>,
    mut events: mpsc::Receiver<InputEvent>,
    cancel: CancellationToken,
) {
    let mut send = match connection.open_unidirectional(StreamKind::Input).await {
        Ok(send) => send,
        Err(error) => {
            tracing::warn!(%error, "cannot open input stream");
            return;
        }
    };
    let max = StreamKind::Input.max_message_bytes();
    loop {
        let event = tokio::select! {
            () = cancel.cancelled() => break,
            event = events.recv() => event,
        };
        let Some(event) = event else { break };
        if write_message(&mut send, &input_to_wire(&event), max)
            .await
            .is_err()
        {
            break;
        }
    }
    let _ = send.shutdown().await;
}
