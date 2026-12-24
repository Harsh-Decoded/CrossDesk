//! A running viewer session: shows video, sends input, syncs clipboard, moves files.

use std::sync::Arc;

use cdrp_domain::copied_files::NameRules;
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    CloseReason, DeviceInfo, InputEvent, MonitorInfo, Permission, PermissionSet, SessionId,
    TransferId, VideoSettings,
};
use cdrp_protocol::convert::{close_reason_from_wire, frame_from_wire, input_to_wire};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio::task::coop::consume_budget;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::connect::Established;
use super::paste_check::{PasteCheck, PasteKeys};
use super::sound::{SoundListener, ViewerSound};
use crate::clipboard_sync::{ClipboardSync, file_work};
use crate::control::{ControlReader, ControlWriter, GOODBYE_TIME, WriterTask};
use crate::copied_files::{FileSetup, Giver};
use crate::error::SessionError;
use crate::incoming::IncomingStreams;
use crate::ports::{
    ByteReceiver, ClipboardPort, CopiedFilesPorts, DownloadStore, IncomingStream, OutgoingFile,
    PasteProblem, PeerConnection, VideoSink, ViewerEvent, ViewerObserver,
};
use crate::transfer::{RunningTransfers, TransferContext, UpdateFn, receive_file, send_file};

const INPUT_QUEUE: usize = 1024;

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

impl Shared {
    fn giver(&self) -> Option<&Arc<Giver>> {
        self.clipboard.as_ref()?.giver()
    }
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
    /// `None` when the host cannot leave its mouse pointer out of the picture.
    pointer_tx: Option<watch::Sender<bool>>,
    clipboard: Option<ClipboardSync>,
    paste_check: Option<PasteCheck>,
    sound: Option<SoundListener>,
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
    pub copied_files: Option<CopiedFilesPorts>,
    pub sound: Option<ViewerSound>,
    pub downloads: Arc<dyn DownloadStore>,
}

impl ViewerSession {
    pub(crate) fn start(parts: SessionParts) -> Self {
        let SessionParts {
            connection,
            established,
            outputs,
            clipboard,
            copied_files,
            sound,
            downloads,
        } = parts;
        let Established {
            host,
            session_id,
            monitors,
            active_monitor,
            can_hide_pointer,
            permissions,
            copied_files: there,
            reader,
            writer,
        } = established;

        let cancel = CancellationToken::new();
        let (control_tx, control_rx) = mpsc::channel::<Body>(64);
        let (input_tx, input_rx) = mpsc::channel::<InputEvent>(INPUT_QUEUE);
        let (permissions_tx, permissions_rx) = watch::channel(permissions);
        let (pointer_tx, pointer_rx) = watch::channel(true);
        let sound = sound.map(|sound| {
            let events = Arc::clone(&outputs.events);
            SoundListener::new(sound, host.fingerprint, permissions_rx.clone(), events)
        });
        let short_auth_code = connection.short_auth_code().unwrap_or_default();
        let transfers = Arc::new(RunningTransfers::default());
        let pastes = TaskTracker::new();
        let not_given = Arc::clone(&outputs.events);
        let file_clipboard = copied_files
            .as_ref()
            .map(|ports| Arc::clone(&ports.clipboard));
        let files = copied_files.map(|ports| FileSetup {
            ports,
            there: there.unwrap_or_default(),
            rules_there: NameRules::of(host.platform),
            is_host: false,
            connection: Arc::clone(&connection),
            session_id,
            over: cancel.clone(),
            running: Arc::clone(&transfers),
            on_update: tell_transfers(&outputs.events),
            // The viewer has no activity log.
            on_pasted: Arc::new(|_| {}),
            on_not_given: Arc::new(move |why| {
                not_given.on_viewer_event(ViewerEvent::PasteProblem(why));
            }),
            control: control_tx.clone(),
            tasks: pastes.clone(),
        });
        let clipboard =
            clipboard.map(|port| ClipboardSync::new(port, permissions_rx.clone(), files));

        let paste_check = file_clipboard.zip(clipboard.clone());
        let paste_check = paste_check.map(|(clipboard, sync)| PasteCheck {
            clipboard,
            sync,
            permissions: permissions_rx.clone(),
            host: host.platform,
            there,
            events: Arc::clone(&outputs.events),
        });

        let shared = Arc::new(Shared {
            connection: Arc::clone(&connection),
            session_id,
            host: host.clone(),
            monitors: monitors.clone(),
            short_auth_code,
            permissions: permissions_rx.clone(),
            control_tx: control_tx.clone(),
            input_tx,
            pointer_tx: can_hide_pointer.then_some(pointer_tx),
            clipboard: clipboard.clone(),
            paste_check: paste_check.clone(),
            sound: sound.clone(),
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

        let runtime = Runtime {
            connection,
            session_id,
            outputs,
            downloads,
            permissions: permissions_rx,
            pointer: pointer_rx,
            clipboard,
            paste_check,
            sound,
            transfers,
            pastes,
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

    /// Whether the host can leave its own mouse pointer out of the picture.
    pub fn can_hide_pointer(&self) -> bool {
        self.shared.pointer_tx.is_some()
    }

    /// Shows the mouse pointer of the host in the picture, as at the start, or hides it. Who only
    /// watches sees it anyway.
    pub fn show_pointer(&self, shown: bool) {
        if let Some(pointer) = &self.shared.pointer_tx {
            pointer.send_replace(shown);
        }
    }

    /// What was chosen last with [`Self::show_pointer`].
    pub fn shows_pointer(&self) -> bool {
        let chosen = self.shared.pointer_tx.as_ref();
        chosen.is_none_or(|pointer| *pointer.borrow())
    }

    pub fn set_clipboard_sync(&self, enabled: bool) {
        if let Some(sync) = &self.shared.clipboard {
            sync.switch(enabled);
        }
    }

    /// Hears the host or not. While it is off, the host sends nothing. A session starts without
    /// sound, because only the app knows whether its person can see the session yet.
    pub fn set_sound(&self, on: bool) {
        if let Some(sound) = &self.shared.sound {
            sound.switch(on);
        }
    }

    /// Tells whether the person is in the window of this session. Files that they copy are offered
    /// to the host only when they come here afterwards.
    pub fn set_in_use(&self, in_use: bool) {
        if let Some(giver) = self.shared.giver() {
            giver.set_in_use(in_use);
        }
    }

    /// Files were copied here just now. Without this, the host hears it a moment later.
    pub fn look_at_clipboard(&self) {
        if let Some(giver) = self.shared.giver() {
            giver.look_now();
        }
    }

    /// Why files that are copied here now could not be pasted at the host.
    pub fn why_no_paste(&self) -> Option<PasteProblem> {
        self.shared.paste_check.as_ref()?.why_no_files()
    }

    pub async fn send_file(&self, file: OutgoingFile) -> Result<(), SessionError> {
        let context = TransferContext {
            session_id: self.shared.session_id,
            direction: TransferDirection::Upload,
            permissions: self.shared.permissions.clone(),
            running: Arc::clone(&self.shared.transfers),
            on_update: tell_transfers(&self.shared.events),
        };
        send_file(self.shared.connection.as_ref(), file, &context)
            .await
            .result
    }

    /// Stops a file that is coming in or going out. Returns `false` if it is already over.
    pub fn stop_transfer(&self, transfer_id: &TransferId) -> bool {
        self.shared.transfers.stop(transfer_id)
    }

    /// Ends the session. The screen hears so at once, the host with a goodbye.
    pub fn disconnect(&self) {
        self.shared.cancel.cancel();
    }

    fn send_control(&self, body: Body) {
        if self.shared.control_tx.try_send(body).is_err() {
            tracing::debug!("control queue full or closed");
        }
    }
}

fn tell_transfers(events: &Arc<dyn ViewerObserver>) -> UpdateFn {
    let events = Arc::clone(events);
    Arc::new(move |update| events.on_viewer_event(ViewerEvent::Transfer(update)))
}

struct Runtime {
    connection: Arc<dyn PeerConnection>,
    session_id: SessionId,
    outputs: ViewerOutputs,
    downloads: Arc<dyn DownloadStore>,
    permissions: watch::Receiver<PermissionSet>,
    /// Whether this person wants to see the mouse pointer of the host.
    pointer: watch::Receiver<bool>,
    clipboard: Option<ClipboardSync>,
    paste_check: Option<PasteCheck>,
    sound: Option<SoundListener>,
    transfers: Arc<RunningTransfers>,
    pastes: TaskTracker,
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
        let mut tasks = JoinSet::new();
        let writing = WriterTask::start(writer, None, outgoing);
        tasks.spawn(send_input(
            Arc::clone(&self.connection),
            input_rx,
            self.paste_check.clone(),
            self.cancel.clone(),
        ));
        tasks.spawn(self.accept_streams());
        tasks.spawn(tell_pointer(
            self.pointer.clone(),
            self.permissions.clone(),
            control_tx.clone(),
            self.cancel.clone(),
        ));
        if let Some(sync) = self.clipboard.clone() {
            tasks.spawn(sync.watch_local(control_tx.clone(), self.cancel.clone()));
        }
        if let Some(sound) = self.sound.clone() {
            tasks.spawn(sound.ask(control_tx.clone(), self.cancel.clone()));
        }

        let reason = self.wait_for_end(reader, &permissions_tx, control_tx).await;
        self.cancel.cancel();
        // The person sees it now. What follows takes a while when the host does not answer.
        self.outputs
            .events
            .on_viewer_event(ViewerEvent::Disconnected { reason });
        if reason == CloseReason::ViewerDisconnected && writing.say_goodbye(reason).await {
            // Give the host time to read it: closing at once can drop it.
            let _ = tokio::time::timeout(GOODBYE_TIME, self.connection.closed()).await;
        }
        self.connection.close(reason);
        while tasks.join_next().await.is_some() {}
        self.pastes.close();
        self.pastes.wait().await;
    }

    /// Whatever ends a session is awaited beside the work for the host, so that nothing in that
    /// work can hold it up.
    async fn wait_for_end(
        &self,
        reader: ControlReader,
        permissions_tx: &watch::Sender<PermissionSet>,
        outgoing: mpsc::Sender<Body>,
    ) -> CloseReason {
        let reason = tokio::select! {
            biased;
            () = self.cancel.cancelled() => CloseReason::ViewerDisconnected,
            // The last message says why, and can arrive together with the end.
            reason = self.read_control(reader, permissions_tx) => reason,
            // The host takes no messages any more.
            () = outgoing.closed() => CloseReason::NetworkLost,
            () = self.connection.closed() => CloseReason::NetworkLost,
        };
        match reason {
            // A host that could not say goodbye gives the reason with the end of the connection.
            CloseReason::NetworkLost => self.connection.closed_by_peer().unwrap_or(reason),
            _ => reason,
        }
    }

    async fn read_control(
        &self,
        mut reader: ControlReader,
        permissions_tx: &watch::Sender<PermissionSet>,
    ) -> CloseReason {
        loop {
            // A host that never stops talking must not keep the others from getting a word in.
            consume_budget().await;
            let body = match reader.next().await {
                Ok(Some(body)) => body,
                Ok(None) => return CloseReason::HostDisconnected,
                Err(error) => return error.close_reason(),
            };
            match body {
                Body::Clipboard(update) => self.apply_clipboard(update).await,
                Body::PasteStopped(stopped) => {
                    if let Some(sync) = &self.clipboard {
                        sync.paste_stopped(stopped);
                    }
                }
                Body::PermissionsUpdate(update) => {
                    let permissions = PermissionSet::from_bits_truncate(update.permissions);
                    permissions_tx.send_replace(permissions);
                    self.outputs
                        .events
                        .on_viewer_event(ViewerEvent::PermissionsChanged { permissions });
                }
                Body::SoundStatus(status) => {
                    if let Some(sound) = &self.sound {
                        sound.host_says(&status);
                    }
                }
                Body::Goodbye(goodbye) => return close_reason_from_wire(goodbye.reason()),
                Body::Ping(_) | Body::Pong(_) => {}
                _ => return CloseReason::ProtocolViolation,
            }
        }
    }

    async fn apply_clipboard(&self, update: pb::ClipboardUpdate) {
        if let Some(sync) = &self.clipboard
            && sync.apply_remote(update).await
        {
            self.outputs
                .events
                .on_viewer_event(ViewerEvent::ClipboardReceived);
        }
    }

    fn accept_streams(&self) -> impl Future<Output = ()> + Send + 'static {
        let cancel = self.cancel.clone();
        let mut streams = IncomingStreams::new(Arc::clone(&self.connection));
        let video = Arc::clone(&self.outputs.video);
        let context = TransferContext {
            session_id: self.session_id,
            direction: TransferDirection::Download,
            permissions: self.permissions.clone(),
            running: Arc::clone(&self.transfers),
            on_update: tell_transfers(&self.outputs.events),
        };
        let downloads = Arc::clone(&self.downloads);
        let clipboard = self.clipboard.clone();
        let sound = self.sound.clone();
        async move {
            let mut children = JoinSet::new();
            while let Some(Some(incoming)) = cancel.run_until_cancelled(streams.next()).await {
                // A paste can have thousands of files.
                while children.try_join_next().is_some() {}
                match incoming {
                    IncomingStream::Unidirectional {
                        kind: StreamKind::Video,
                        recv,
                    } => {
                        children.spawn(receive_video(recv, Arc::clone(&video)));
                    }
                    IncomingStream::Unidirectional {
                        kind: StreamKind::Sound,
                        recv,
                    } if sound.is_some() => {
                        if let Some(sound) = sound.clone() {
                            children.spawn(sound.receive(recv));
                        }
                    }
                    IncomingStream::Bidirectional {
                        kind: StreamKind::File,
                        send,
                        recv,
                    } => {
                        let downloads = Arc::clone(&downloads);
                        let context = context.clone();
                        children.spawn(async move {
                            let _ = receive_file(send, recv, downloads.as_ref(), &context).await;
                        });
                    }
                    other => match file_work(clipboard.as_ref(), other) {
                        Ok(work) => {
                            children.spawn(work);
                        }
                        Err(other) => streams.ignore(&other),
                    },
                }
            }
            // Nothing new comes in, but what runs goes on until the session is over.
            cancel.cancelled().await;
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

/// Tells the host each time when its mouse pointer has to appear in the picture or disappear from
/// it. Who may not control anything always sees it: it shows what the person there points at.
async fn tell_pointer(
    mut wanted: watch::Receiver<bool>,
    mut permissions: watch::Receiver<PermissionSet>,
    outgoing: mpsc::Sender<Body>,
    cancel: CancellationToken,
) {
    let telling = async {
        // Every session starts like this.
        let mut is_shown = true;
        loop {
            let controls = permissions
                .borrow_and_update()
                .allows(Permission::ControlInput);
            let shown = *wanted.borrow_and_update() || !controls;
            if shown != is_shown {
                let message = Body::ShowPointer(pb::ShowPointer { shown });
                if outgoing.send(message).await.is_err() {
                    return;
                }
                is_shown = shown;
            }
            let changed = tokio::select! {
                changed = wanted.changed() => changed,
                changed = permissions.changed() => changed,
            };
            if changed.is_err() {
                return;
            }
        }
    };
    cancel.run_until_cancelled(telling).await;
}

/// Ends with the session, also when the host does not take the event that is on its way.
async fn send_input(
    connection: Arc<dyn PeerConnection>,
    mut events: mpsc::Receiver<InputEvent>,
    paste_check: Option<PasteCheck>,
    cancel: CancellationToken,
) {
    let mut keys = PasteKeys::default();
    let mut checking = JoinSet::new();
    let sending = async {
        let mut send = connection.open_unidirectional(StreamKind::Input).await?;
        let max = StreamKind::Input.max_message_bytes();
        while let Some(event) = events.recv().await {
            write_message(&mut send, &input_to_wire(&event), max).await?;
            if keys.is_paste(&event)
                && let Some(check) = paste_check.clone()
            {
                checking = JoinSet::new();
                checking.spawn(check.run());
            }
        }
        Ok::<(), SessionError>(())
    };
    if let Some(Err(error)) = cancel.run_until_cancelled(sending).await {
        tracing::warn!(%error, "cannot send input any more");
    }
}
