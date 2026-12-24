//! A running host session: streams video, applies input, syncs clipboard, receives files.

use std::sync::Arc;
use std::sync::mpsc as std_mpsc;
use std::time::Duration;

use cdrp_domain::copied_files::NameRules;
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    CloseReason, EncodedFrame, MonitorInfo, PermissionSet, SessionId, VideoSettings,
};
use cdrp_protocol::convert::{frame_to_wire, monitor_to_wire};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, write_message};
use tokio::io::AsyncWriteExt;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio::task::coop::consume_budget;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::HostContext;
use super::input::receive_input;
use super::sound::SoundSender;
use super::visit::Visit;
use crate::clipboard_sync::{ClipboardSync, file_work};
use crate::control::{ControlReader, ControlWriter, WriterTask};
use crate::copied_files::{FileSetup, Pasted, support};
use crate::incoming::IncomingStreams;
use crate::ports::{
    AuditEvent, ByteReceiver, ByteSender, HostEvent, IncomingStream, MediaError, PeerConnection,
    VideoSource,
};
use crate::transfer::receive_file;

/// Capture threads can be slow to stop; the session is already over for the user by then.
const CLEANUP_TIMEOUT: Duration = Duration::from_secs(5);
/// Messages to the viewer that may wait to be sent.
const OUTGOING_QUEUE: usize = 64;
/// Commands of the viewer that may wait until the capture has time for them.
const VIDEO_COMMANDS: usize = 256;

enum VideoCommand {
    Keyframe,
    SelectMonitor(u32),
    Quality(VideoSettings),
    ShowPointer(bool),
}

/// Everything one running session needs.
pub(crate) struct HostSession {
    pub context: Arc<HostContext>,
    pub connection: Arc<dyn PeerConnection>,
    pub session_id: SessionId,
    pub viewer: cdrp_domain::DeviceInfo,
    pub permissions: watch::Receiver<PermissionSet>,
    /// What the viewer can do with copied files.
    pub copied_files: pb::CopiedFilesSupport,
    pub close_requests: watch::Receiver<Option<CloseReason>>,
    /// See [`Visit::closing`].
    pub closing: CancellationToken,
}

impl HostSession {
    /// Runs until one side ends it. A person here can always do that, whatever the viewer does or
    /// does not read.
    pub(crate) async fn run(
        self,
        reader: &mut ControlReader,
        writer: ControlWriter,
        screen: SharedScreen,
    ) -> CloseReason {
        let SharedScreen {
            source,
            monitors,
            first: first_monitor,
            can_hide_pointer,
        } = screen;
        let started = pb::SessionStarted {
            session_id: self.session_id.as_uuid().as_bytes().to_vec(),
            monitors: monitors.iter().map(monitor_to_wire).collect(),
            active_monitor: first_monitor.id,
            permissions: self.permissions.borrow().bits(),
            can_hide_pointer,
            copied_files: Some(support(self.context.deps.copied_files.as_ref())),
        };
        let (outgoing, queue) = mpsc::channel(OUTGOING_QUEUE);
        // There is room for the first message.
        let _ = outgoing.try_send(Body::SessionStarted(started));
        let writing = WriterTask::start(writer, queue);

        let session_over = CancellationToken::new();
        let video_failed = CancellationToken::new();
        let (video_tx, video_rx) = std_mpsc::sync_channel(VIDEO_COMMANDS);
        let (monitor_tx, monitor_rx) = watch::channel(first_monitor.clone());
        let pastes = TaskTracker::new();
        let clipboard = self.clipboard(&outgoing, &session_over, &pastes);
        let mut tasks = JoinSet::new();
        tasks.spawn(stream_video(
            Arc::clone(&self.connection),
            source,
            first_monitor,
            video_rx,
            VideoStop {
                session_over: session_over.clone(),
                failed: video_failed.clone(),
            },
        ));
        tasks.spawn(self.clone_parts().accept_streams(
            monitor_rx,
            clipboard.clone(),
            session_over.clone(),
        ));
        tasks.spawn(
            self.clone_parts()
                .forward_permission_changes(outgoing.clone(), session_over.clone()),
        );
        let (sound_tx, sound_rx) = watch::channel(false);
        if let Some(source) = self.context.sound.clone() {
            let sender = SoundSender::new(
                source,
                Arc::clone(&self.connection),
                (self.session_id, self.viewer.fingerprint),
                (self.permissions.clone(), sound_rx),
                outgoing.clone(),
            );
            tasks.spawn(sender.run(session_over.clone()));
        }
        if let Some(sync) = clipboard.clone() {
            tasks.spawn(sync.watch_local(outgoing.clone(), session_over.clone()));
        }

        let control = ControlLoop {
            session_id: self.session_id,
            clipboard,
            monitors,
            monitor_tx,
            video_tx,
            sound_tx,
            outgoing,
        };
        let reason = self.wait_for_end(reader, control, &video_failed).await;
        // Tell the user first: the goodbye and stopping capture can take a while.
        self.announce_end(reason);
        session_over.cancel();
        if !writing.say_goodbye(reason).await {
            self.connection.close(reason);
        }
        stop_all(tasks, pastes).await;
        reason
    }

    fn clipboard(
        &self,
        outgoing: &mpsc::Sender<Body>,
        session_over: &CancellationToken,
        pastes: &TaskTracker,
    ) -> Option<ClipboardSync> {
        let deps = &self.context.deps;
        let transfers = self.context.transfer_context(
            self.session_id,
            TransferDirection::Upload,
            self.permissions.clone(),
        );
        let context = Arc::clone(&self.context);
        let viewer = self.viewer.clone();
        let files = deps.copied_files.clone().map(|ports| FileSetup {
            ports,
            there: self.copied_files,
            rules_there: NameRules::of(self.viewer.platform),
            is_host: true,
            connection: Arc::clone(&self.connection),
            session_id: self.session_id,
            over: session_over.clone(),
            running: transfers.running,
            on_update: transfers.on_update,
            on_pasted: Arc::new(move |pasted: Pasted| {
                context.record_files(&viewer, pasted.direction, pasted.files, pasted.bytes);
            }),
            // The visitor sees nothing of what happens on this screen's own computer, and the
            // person here did not copy anything.
            on_not_given: Arc::new(|_| {}),
            control: outgoing.clone(),
            tasks: pastes.clone(),
        });
        let port = deps.clipboard.clone()?;
        Some(ClipboardSync::new(port, self.permissions.clone(), files))
    }

    /// Removes the session from the live list, logs it and tells the UI.
    fn announce_end(&self, reason: CloseReason) {
        self.context.registry.remove(&self.session_id);
        self.context.deps.audit.record(AuditEvent::SessionEnded {
            session_id: self.session_id,
            viewer: self.viewer.fingerprint,
            viewer_name: self.viewer.name.to_string(),
            reason,
        });
        self.context
            .deps
            .observer
            .on_host_event(HostEvent::SessionEnded {
                session_id: self.session_id,
                reason,
            });
    }

    /// Whatever ends a session is awaited beside the work for the viewer, so that nothing in that
    /// work can hold it up.
    async fn wait_for_end(
        &self,
        reader: &mut ControlReader,
        control: ControlLoop,
        video_failed: &CancellationToken,
    ) -> CloseReason {
        let outgoing = control.outgoing.clone();
        let reason = tokio::select! {
            biased;
            // A session without a picture is useless; the viewer must not wait on a black screen.
            () = video_failed.cancelled() => CloseReason::HostDisconnected,
            () = self.closing.cancelled() => CloseReason::HostDisconnected,
            reason = requested_end(self.close_requests.clone()) => reason,
            reason = control.run(reader) => reason,
            // The viewer takes no messages any more.
            () = outgoing.closed() => CloseReason::NetworkLost,
            () = self.connection.closed() => CloseReason::NetworkLost,
        };
        match reason {
            CloseReason::NetworkLost if self.connection.closed_by_peer().is_some() => {
                CloseReason::ViewerDisconnected
            }
            other => other,
        }
    }

    fn clone_parts(&self) -> SessionInfo {
        SessionInfo {
            context: Arc::clone(&self.context),
            connection: Arc::clone(&self.connection),
            session_id: self.session_id,
            viewer: self.viewer.clone(),
            permissions: self.permissions.clone(),
        }
    }
}

/// The screen a session shares, opened before the session is announced.
pub(crate) struct SharedScreen {
    source: Box<dyn VideoSource>,
    monitors: Vec<MonitorInfo>,
    first: MonitorInfo,
    can_hide_pointer: bool,
}

/// Opens the screen to share. This can take a while: on Wayland the person at the host is
/// asked which screen to share. If the viewer leaves first, or nobody may be here any more, the
/// platform is told to stop waiting, which closes that question.
pub(super) async fn open_screen(visit: &Visit) -> Result<SharedScreen, CloseReason> {
    let video = Arc::clone(&visit.context.deps.video);
    let cancel = CancellationToken::new();
    let stop = cancel.clone();
    let mut opening = tokio::task::spawn_blocking(move || video.create(&stop));
    let opened = tokio::select! {
        opened = &mut opening => opened
            .map_err(|error| MediaError::Other(error.to_string()))
            .and_then(|result| result),
        () = visit.connection.closed() => {
            cancel.cancel();
            return Err(CloseReason::ViewerDisconnected);
        }
        () = visit.closing.cancelled() => {
            cancel.cancel();
            return Err(CloseReason::HostDisconnected);
        }
    };
    let source = match opened {
        Ok(source) => source,
        // The person at the host chose not to share the screen.
        Err(MediaError::PermissionDenied) => return Err(CloseReason::ConsentDenied),
        Err(error) => {
            tracing::error!(%error, "cannot start screen capture");
            return Err(CloseReason::ScreenUnavailable);
        }
    };
    let monitors = source.monitors().unwrap_or_default();
    let Some(first) = pick_primary(&monitors) else {
        tracing::error!("no monitor available to share");
        return Err(CloseReason::ScreenUnavailable);
    };
    Ok(SharedScreen {
        can_hide_pointer: source.can_hide_pointer(),
        source,
        monitors,
        first,
    })
}

fn pick_primary(monitors: &[MonitorInfo]) -> Option<MonitorInfo> {
    monitors
        .iter()
        .find(|monitor| monitor.primary)
        .or_else(|| monitors.first())
        .cloned()
}

/// Resolves when a person at the host ends the session, and tells the reason.
async fn requested_end(mut requests: watch::Receiver<Option<CloseReason>>) -> CloseReason {
    let request = requests.wait_for(Option::is_some).await;
    let reason = request.ok().and_then(|reason| *reason);
    reason.unwrap_or(CloseReason::HostDisconnected)
}

async fn stop_all(mut tasks: JoinSet<()>, pastes: TaskTracker) {
    pastes.close();
    let all_stopped = async {
        while tasks.join_next().await.is_some() {}
        pastes.wait().await;
    };
    let in_time = tokio::time::timeout(CLEANUP_TIMEOUT, all_stopped).await;
    if in_time.is_err() {
        tracing::warn!("session tasks did not stop in time");
        tasks.abort_all();
    }
}

/// Handles control messages from the viewer.
struct ControlLoop {
    session_id: SessionId,
    clipboard: Option<ClipboardSync>,
    monitors: Vec<MonitorInfo>,
    monitor_tx: watch::Sender<MonitorInfo>,
    video_tx: std_mpsc::SyncSender<VideoCommand>,
    /// Whether the viewer wants sound. What it may have is looked at where the sound is sent.
    sound_tx: watch::Sender<bool>,
    outgoing: mpsc::Sender<Body>,
}

impl ControlLoop {
    /// Does what the viewer says until it leaves or says something that makes no sense.
    async fn run(self, reader: &mut ControlReader) -> CloseReason {
        loop {
            // A viewer that never stops talking must not keep the others from getting a word in.
            consume_budget().await;
            let reason = match reader.next().await {
                Ok(Some(body)) => self.handle(body).await,
                Ok(None) => Some(CloseReason::ViewerDisconnected),
                Err(error) => Some(error.close_reason()),
            };
            if let Some(reason) = reason {
                return reason;
            }
        }
    }

    /// Returns a close reason when the session must end.
    async fn handle(&self, body: Body) -> Option<CloseReason> {
        match body {
            Body::Clipboard(update) => {
                if let Some(sync) = &self.clipboard {
                    sync.apply_remote(update).await;
                }
                None
            }
            Body::PasteStopped(stopped) => {
                if let Some(sync) = &self.clipboard {
                    sync.paste_stopped(stopped);
                }
                None
            }
            Body::SelectMonitor(select) => {
                let monitor = self.monitors.iter().find(|m| m.id == select.monitor_id)?;
                self.monitor_tx.send_replace(monitor.clone());
                self.command_video(VideoCommand::SelectMonitor(monitor.id))
            }
            Body::VideoQuality(quality) => {
                let settings = VideoSettings::clamped(quality.max_fps, quality.bitrate_kbps);
                self.command_video(VideoCommand::Quality(settings))
            }
            Body::RequestKeyframe(_) => self.command_video(VideoCommand::Keyframe),
            // Changes only what this viewer sees, so it needs no right.
            Body::ShowPointer(pb::ShowPointer { shown }) => {
                tracing::info!(session_id = %self.session_id, shown, "pointer visibility changed");
                self.command_video(VideoCommand::ShowPointer(shown))
            }
            Body::SoundSwitch(switch) => {
                self.sound_tx.send_replace(switch.on);
                None
            }
            Body::Ping(ping) => {
                // A viewer that does not read its answers gets no more of them.
                let _ = self
                    .outgoing
                    .try_send(Body::Pong(pb::Pong { nonce: ping.nonce }));
                None
            }
            Body::Pong(_) => None,
            Body::Goodbye(_) => Some(CloseReason::ViewerDisconnected),
            _ => Some(CloseReason::ProtocolViolation),
        }
    }

    /// Nobody chooses screens so fast that the queue gets full.
    fn command_video(&self, command: VideoCommand) -> Option<CloseReason> {
        match self.video_tx.try_send(command) {
            Err(std_mpsc::TrySendError::Full(_)) => Some(CloseReason::ProtocolViolation),
            // A capture that ended says so itself.
            Ok(()) | Err(std_mpsc::TrySendError::Disconnected(_)) => None,
        }
    }
}

/// How the video task learns that the session is over, and tells that capture failed.
struct VideoStop {
    session_over: CancellationToken,
    failed: CancellationToken,
}

async fn stream_video(
    connection: Arc<dyn PeerConnection>,
    source: Box<dyn VideoSource>,
    monitor: MonitorInfo,
    commands: std_mpsc::Receiver<VideoCommand>,
    stop: VideoStop,
) {
    let opening = connection.open_unidirectional(StreamKind::Video);
    let mut send = match stop.session_over.run_until_cancelled(opening).await {
        Some(Ok(send)) => send,
        Some(Err(error)) => {
            tracing::warn!(%error, "cannot open video stream");
            stop.failed.cancel();
            return;
        }
        None => return,
    };
    let (frame_tx, frame_rx) = mpsc::channel::<EncodedFrame>(2);
    let worker =
        tokio::task::spawn_blocking(move || capture_loop(source, &monitor, &commands, &frame_tx));

    // Also ends when the viewer does not take the frame that is on its way.
    let sending = send_frames(&mut send, frame_rx);
    stop.session_over.run_until_cancelled(sending).await;
    let _ = send.shutdown().await;
    match worker.await {
        Ok(Err(error)) => {
            tracing::warn!(%error, "screen capture stopped");
            stop.failed.cancel();
        }
        Err(error) => {
            tracing::warn!(%error, "screen capture thread failed");
            stop.failed.cancel();
        }
        Ok(Ok(())) => {}
    }
}

/// Ends when there are no more frames, or nobody takes them.
async fn send_frames(send: &mut ByteSender, mut frames: mpsc::Receiver<EncodedFrame>) {
    let max = StreamKind::Video.max_message_bytes();
    let mut sequence: u64 = 0;
    while let Some(frame) = frames.recv().await {
        sequence += 1;
        let message = frame_to_wire(&frame, sequence);
        if write_message(send, &message, max).await.is_err() {
            return;
        }
    }
}

/// Runs on a blocking thread. Ends when the frame receiver is dropped.
fn capture_loop(
    mut source: Box<dyn VideoSource>,
    monitor: &MonitorInfo,
    commands: &std_mpsc::Receiver<VideoCommand>,
    frames: &mpsc::Sender<EncodedFrame>,
) -> Result<(), MediaError> {
    let mut settings = VideoSettings::default();
    source.start(monitor.id, settings)?;
    let result = loop {
        loop {
            match commands.try_recv() {
                Ok(VideoCommand::Keyframe) => source.request_keyframe(),
                Ok(VideoCommand::Quality(new_settings)) => {
                    settings = new_settings;
                    source.update_settings(settings)?;
                }
                Ok(VideoCommand::SelectMonitor(id)) => source.start(id, settings)?,
                Ok(VideoCommand::ShowPointer(shown)) => {
                    if let Err(error) = source.show_pointer(shown) {
                        tracing::warn!(%error, shown, "the pointer stays as it is");
                    }
                }
                Err(std_mpsc::TryRecvError::Empty) => break,
                Err(std_mpsc::TryRecvError::Disconnected) => {
                    source.stop();
                    return Ok(());
                }
            }
        }
        match source.next_frame() {
            Ok(Some(frame)) => {
                if frames.blocking_send(frame).is_err() {
                    break Ok(());
                }
            }
            Ok(None) => {}
            Err(error) => break Err(error),
        }
    };
    source.stop();
    result
}

#[derive(Clone)]
struct SessionInfo {
    context: Arc<HostContext>,
    connection: Arc<dyn PeerConnection>,
    session_id: SessionId,
    viewer: cdrp_domain::DeviceInfo,
    permissions: watch::Receiver<PermissionSet>,
}

impl SessionInfo {
    async fn accept_streams(
        self,
        monitor: watch::Receiver<MonitorInfo>,
        clipboard: Option<ClipboardSync>,
        cancel: CancellationToken,
    ) {
        let mut input_started = false;
        let mut children = JoinSet::new();
        let mut streams = IncomingStreams::new(Arc::clone(&self.connection));
        while let Some(Some(incoming)) = cancel.run_until_cancelled(streams.next()).await {
            // A paste can have thousands of files.
            while children.try_join_next().is_some() {}
            match incoming {
                IncomingStream::Unidirectional {
                    kind: StreamKind::Input,
                    recv,
                } if !input_started => {
                    input_started = true;
                    children.spawn(receive_input(
                        recv,
                        Arc::clone(&self.context.deps.input),
                        self.permissions.clone(),
                        monitor.clone(),
                        cancel.clone(),
                    ));
                }
                IncomingStream::Bidirectional {
                    kind: StreamKind::File,
                    send,
                    recv,
                } => {
                    let upload = self.clone().receive_upload(send, recv);
                    let cancel = cancel.clone();
                    children.spawn(async move {
                        cancel.run_until_cancelled(upload).await;
                    });
                }
                other => match file_work(clipboard.as_ref(), other) {
                    Ok(work) => {
                        let cancel = cancel.clone();
                        children.spawn(async move {
                            cancel.run_until_cancelled(work).await;
                        });
                    }
                    Err(other) => streams.ignore(&other),
                },
            }
        }
        // They end by themselves, and leave no key down and no half file behind.
        while children.join_next().await.is_some() {}
    }

    /// Tells the UI, the activity log and the viewer about every change of the rights, until the
    /// session is over.
    async fn forward_permission_changes(
        self,
        outgoing: mpsc::Sender<Body>,
        session_over: CancellationToken,
    ) {
        let mut permissions = self.permissions.clone();
        let forwarding = async {
            while permissions.changed().await.is_ok() {
                let current = *permissions.borrow_and_update();
                // The person here does not wait for a viewer that does not read.
                self.note_permissions(current);
                let update = pb::PermissionsUpdate {
                    permissions: current.bits(),
                };
                if outgoing
                    .send(Body::PermissionsUpdate(update))
                    .await
                    .is_err()
                {
                    return;
                }
            }
        };
        session_over.run_until_cancelled(forwarding).await;
    }

    fn note_permissions(&self, permissions: PermissionSet) {
        let deps = &self.context.deps;
        deps.audit.record(AuditEvent::PermissionsChanged {
            session_id: self.session_id,
            viewer: self.viewer.fingerprint,
            viewer_name: self.viewer.name.to_string(),
            permissions,
        });
        deps.observer.on_host_event(HostEvent::PermissionsChanged {
            session_id: self.session_id,
            permissions,
        });
    }

    async fn receive_upload(self, send: ByteSender, recv: ByteReceiver) {
        let context = self.context.transfer_context(
            self.session_id,
            TransferDirection::Upload,
            self.permissions.clone(),
        );
        let downloads = Arc::clone(&self.context.deps.downloads);
        if let Ok(bytes) = receive_file(send, recv, downloads.as_ref(), &context).await {
            self.context
                .record_files(&self.viewer, TransferDirection::Upload, 1, bytes);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn monitor(id: u32, primary: bool) -> MonitorInfo {
        MonitorInfo {
            id,
            name: format!("m{id}"),
            x: 0,
            y: 0,
            width: 100,
            height: 100,
            primary,
        }
    }

    #[test]
    fn picks_primary_monitor_first() {
        let monitors = [monitor(1, false), monitor(2, true)];
        assert_eq!(pick_primary(&monitors).map(|m| m.id), Some(2));
    }

    #[test]
    fn falls_back_to_first_monitor() {
        let monitors = [monitor(5, false), monitor(6, false)];
        assert_eq!(pick_primary(&monitors).map(|m| m.id), Some(5));
        assert!(pick_primary(&[]).is_none());
    }
}
