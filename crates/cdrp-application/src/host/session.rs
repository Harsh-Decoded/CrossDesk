//! A running host session: streams video, applies input, syncs clipboard, receives files.

use std::sync::Arc;
use std::sync::mpsc as std_mpsc;

use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    CloseReason, EncodedFrame, InputEvent, MonitorInfo, Permission, PermissionSet, SessionId,
    VideoSettings,
};
use cdrp_protocol::convert::{
    close_reason_to_wire, frame_to_wire, input_from_wire, monitor_to_wire,
};
use cdrp_protocol::pb::control_message::Body;
use cdrp_protocol::{StreamKind, pb, read_message, write_message};
use tokio::io::AsyncWriteExt;
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;
use tokio_util::sync::CancellationToken;

use super::HostContext;
use crate::clipboard_sync::ClipboardSync;
use crate::control::{ControlReader, ControlWriter, run_writer};
use crate::ports::{
    AuditEvent, ByteReceiver, ByteSender, HostEvent, IncomingStream, InputInjector, MediaError,
    PeerConnection, VideoSource,
};
use crate::transfer::{TransferContext, receive_file};

const MAX_INVALID_INPUT: u32 = 100;
/// Capture threads can be slow to stop; the session is already over for the user by then.
const CLEANUP_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

enum VideoCommand {
    Keyframe,
    SelectMonitor(u32),
    Quality(VideoSettings),
}

/// Everything one running session needs.
pub(crate) struct HostSession {
    pub context: Arc<HostContext>,
    pub connection: Arc<dyn PeerConnection>,
    pub session_id: SessionId,
    pub viewer: cdrp_domain::DeviceInfo,
    pub permissions: watch::Receiver<PermissionSet>,
    pub close_requests: watch::Receiver<Option<CloseReason>>,
}

impl HostSession {
    pub(crate) async fn run(
        self,
        reader: ControlReader,
        mut writer: ControlWriter,
        screen: SharedScreen,
    ) -> CloseReason {
        let SharedScreen {
            source,
            monitors,
            first: first_monitor,
        } = screen;

        let started = pb::SessionStarted {
            session_id: self.session_id.as_uuid().as_bytes().to_vec(),
            monitors: monitors.iter().map(monitor_to_wire).collect(),
            active_monitor: first_monitor.id,
            permissions: self.permissions.borrow().bits(),
        };
        if writer.send(Body::SessionStarted(started)).await.is_err() {
            return self.announce_end(CloseReason::NetworkLost);
        }

        let cancel = CancellationToken::new();
        let (outgoing_tx, outgoing_rx) = mpsc::channel::<Body>(64);
        let (video_tx, video_rx) = std_mpsc::channel::<VideoCommand>();
        let (monitor_tx, monitor_rx) = watch::channel(first_monitor.clone());

        let video_failed = CancellationToken::new();
        let mut tasks = JoinSet::new();
        tasks.spawn(run_writer(writer, outgoing_rx, cancel.clone()));
        tasks.spawn(stream_video(
            Arc::clone(&self.connection),
            source,
            first_monitor,
            video_rx,
            VideoStop {
                session_over: cancel.clone(),
                failed: video_failed.clone(),
            },
        ));
        tasks.spawn(
            self.clone_parts()
                .accept_streams(monitor_rx, cancel.clone()),
        );
        tasks.spawn(forward_permission_changes(
            self.permissions.clone(),
            outgoing_tx.clone(),
            Arc::clone(&self.context),
            self.session_id,
            cancel.clone(),
        ));
        let clipboard = self.context.deps.clipboard.clone().map(ClipboardSync::new);
        if let Some(sync) = clipboard.clone() {
            let permissions = self.permissions.clone();
            tasks.spawn(sync.watch_local(
                outgoing_tx.clone(),
                move || permissions.borrow().allows(Permission::Clipboard),
                cancel.clone(),
            ));
        }

        let control = ControlLoop {
            permissions: self.permissions.clone(),
            clipboard,
            monitors,
            monitor_tx,
            video_tx,
            outgoing_tx: outgoing_tx.clone(),
        };
        let reason = self.wait_for_end(reader, control, &video_failed).await;
        // Tell the user first: stopping capture can take a while.
        self.announce_end(reason);

        let goodbye = pb::Goodbye {
            reason: close_reason_to_wire(reason).into(),
        };
        let _ = outgoing_tx.send(Body::Goodbye(goodbye)).await;
        drop(outgoing_tx);
        cancel.cancel();
        let all_stopped = async { while tasks.join_next().await.is_some() {} };
        if tokio::time::timeout(CLEANUP_TIMEOUT, all_stopped)
            .await
            .is_err()
        {
            tracing::warn!("session tasks did not stop in time");
            tasks.abort_all();
        }
        reason
    }

    /// Removes the session from the live list, logs it and tells the UI.
    fn announce_end(&self, reason: CloseReason) -> CloseReason {
        self.context.registry.remove(&self.session_id);
        self.context.deps.audit.record(AuditEvent::SessionEnded {
            viewer: self.viewer.fingerprint,
            reason,
        });
        self.context
            .deps
            .observer
            .on_host_event(HostEvent::SessionEnded {
                session_id: self.session_id,
                reason,
            });
        reason
    }

    async fn wait_for_end(
        &self,
        mut reader: ControlReader,
        mut control: ControlLoop,
        video_failed: &CancellationToken,
    ) -> CloseReason {
        let mut close_requests = self.close_requests.clone();
        loop {
            tokio::select! {
                // A session without a picture is useless; the viewer must not wait on a black screen.
                () = video_failed.cancelled() => return CloseReason::HostDisconnected,
                message = reader.next() => match message {
                    Ok(Some(body)) => {
                        if let Some(reason) = control.handle(body).await {
                            return reason;
                        }
                    }
                    Ok(None) => return CloseReason::ViewerDisconnected,
                    Err(error) => return error.close_reason(),
                },
                changed = close_requests.changed() => {
                    let requested = *close_requests.borrow();
                    match (changed, requested) {
                        (Ok(()), Some(reason)) => return reason,
                        (Err(_), _) => return CloseReason::HostDisconnected,
                        _ => {}
                    }
                }
                () = self.connection.closed() => return CloseReason::NetworkLost,
            }
        }
    }

    fn clone_parts(&self) -> StreamAcceptor {
        StreamAcceptor {
            context: Arc::clone(&self.context),
            connection: Arc::clone(&self.connection),
            session_id: self.session_id,
            viewer: self.viewer.fingerprint,
            permissions: self.permissions.clone(),
        }
    }
}

/// The screen a session shares, opened before the session is announced.
pub(crate) struct SharedScreen {
    source: Box<dyn VideoSource>,
    monitors: Vec<MonitorInfo>,
    first: MonitorInfo,
}

/// Opens the screen to share. This can take a while: on Wayland the person at the host is
/// asked which screen to share. If the viewer leaves first, the platform is told to stop
/// waiting, which closes that question.
pub(crate) async fn open_screen(
    context: &HostContext,
    connection: &dyn PeerConnection,
) -> Result<SharedScreen, CloseReason> {
    let video = Arc::clone(&context.deps.video);
    let cancel = CancellationToken::new();
    let stop = cancel.clone();
    let mut opening = tokio::task::spawn_blocking(move || video.create(&stop));
    let opened = tokio::select! {
        opened = &mut opening => opened
            .map_err(|error| MediaError::Other(error.to_string()))
            .and_then(|result| result),
        () = connection.closed() => {
            cancel.cancel();
            return Err(CloseReason::ViewerDisconnected);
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

pub(crate) async fn close_with_goodbye(
    mut writer: ControlWriter,
    reason: CloseReason,
) -> CloseReason {
    let goodbye = pb::Goodbye {
        reason: close_reason_to_wire(reason).into(),
    };
    let _ = writer.send(Body::Goodbye(goodbye)).await;
    writer.finish().await;
    reason
}

/// Handles control messages from the viewer.
struct ControlLoop {
    permissions: watch::Receiver<PermissionSet>,
    clipboard: Option<ClipboardSync>,
    monitors: Vec<MonitorInfo>,
    monitor_tx: watch::Sender<MonitorInfo>,
    video_tx: std_mpsc::Sender<VideoCommand>,
    outgoing_tx: mpsc::Sender<Body>,
}

impl ControlLoop {
    /// Returns a close reason when the session must end.
    async fn handle(&mut self, body: Body) -> Option<CloseReason> {
        match body {
            Body::Clipboard(update) => {
                let allowed = self.permissions.borrow().allows(Permission::Clipboard);
                if let (true, Some(sync)) = (allowed, &self.clipboard) {
                    sync.apply_remote(update.text).await;
                }
            }
            Body::SelectMonitor(select) => {
                let found = self.monitors.iter().find(|m| m.id == select.monitor_id);
                if let Some(monitor) = found {
                    self.monitor_tx.send_replace(monitor.clone());
                    let _ = self.video_tx.send(VideoCommand::SelectMonitor(monitor.id));
                }
            }
            Body::VideoQuality(quality) => {
                let settings = VideoSettings::clamped(quality.max_fps, quality.bitrate_kbps);
                let _ = self.video_tx.send(VideoCommand::Quality(settings));
            }
            Body::RequestKeyframe(_) => {
                let _ = self.video_tx.send(VideoCommand::Keyframe);
            }
            Body::Ping(ping) => {
                let _ = self
                    .outgoing_tx
                    .send(Body::Pong(pb::Pong { nonce: ping.nonce }))
                    .await;
            }
            Body::Pong(_) => {}
            Body::Goodbye(_) => return Some(CloseReason::ViewerDisconnected),
            _ => return Some(CloseReason::ProtocolViolation),
        }
        None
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
    let mut send = match connection.open_unidirectional(StreamKind::Video).await {
        Ok(send) => send,
        Err(error) => {
            tracing::warn!(%error, "cannot open video stream");
            stop.failed.cancel();
            return;
        }
    };
    let (frame_tx, mut frame_rx) = mpsc::channel::<EncodedFrame>(2);
    let worker =
        tokio::task::spawn_blocking(move || capture_loop(source, &monitor, &commands, &frame_tx));

    let mut sequence: u64 = 0;
    loop {
        let frame = tokio::select! {
            () = stop.session_over.cancelled() => break,
            frame = frame_rx.recv() => frame,
        };
        let Some(frame) = frame else { break };
        sequence += 1;
        let message = frame_to_wire(&frame, sequence);
        let max = StreamKind::Video.max_message_bytes();
        if write_message(&mut send, &message, max).await.is_err() {
            break;
        }
    }
    drop(frame_rx);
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
struct StreamAcceptor {
    context: Arc<HostContext>,
    connection: Arc<dyn PeerConnection>,
    session_id: SessionId,
    viewer: cdrp_domain::DeviceFingerprint,
    permissions: watch::Receiver<PermissionSet>,
}

impl StreamAcceptor {
    async fn accept_streams(
        self,
        monitor: watch::Receiver<MonitorInfo>,
        cancel: CancellationToken,
    ) {
        let mut input_started = false;
        let mut children = JoinSet::new();
        loop {
            let incoming = tokio::select! {
                () = cancel.cancelled() => break,
                incoming = self.connection.accept_stream() => incoming,
            };
            match incoming {
                Ok(IncomingStream::Unidirectional {
                    kind: StreamKind::Input,
                    recv,
                }) if !input_started => {
                    input_started = true;
                    children.spawn(receive_input(
                        recv,
                        Arc::clone(&self.context.deps.input),
                        self.permissions.clone(),
                        monitor.clone(),
                        cancel.clone(),
                    ));
                }
                Ok(IncomingStream::Bidirectional {
                    kind: StreamKind::File,
                    send,
                    recv,
                }) => {
                    children.spawn(self.clone().receive_upload(send, recv));
                }
                Ok(other) => tracing::debug!(?other, "ignoring unexpected stream"),
                Err(_) => break,
            }
        }
        children.abort_all();
    }

    async fn receive_upload(self, send: ByteSender, recv: ByteReceiver) {
        let allowed = self.permissions.borrow().allows(Permission::FileTransfer);
        let observer = Arc::clone(&self.context.deps.observer);
        let context = TransferContext {
            session_id: self.session_id,
            direction: TransferDirection::Upload,
            on_update: Arc::new(move |update| observer.on_host_event(HostEvent::Transfer(update))),
        };
        let downloads = Arc::clone(&self.context.deps.downloads);
        if let Ok(bytes) = receive_file(send, recv, allowed, downloads.as_ref(), &context).await {
            self.context.deps.audit.record(AuditEvent::FileReceived {
                viewer: self.viewer,
                bytes,
            });
        }
    }
}

async fn receive_input(
    mut recv: ByteReceiver,
    injector: Arc<dyn InputInjector>,
    permissions: watch::Receiver<PermissionSet>,
    monitor: watch::Receiver<MonitorInfo>,
    cancel: CancellationToken,
) {
    let (event_tx, mut event_rx) = mpsc::channel::<(InputEvent, MonitorInfo)>(512);
    let worker = tokio::task::spawn_blocking(move || {
        while let Some((event, monitor)) = event_rx.blocking_recv() {
            if let Err(error) = injector.inject(&event, &monitor) {
                tracing::debug!(%error, "input injection failed");
            }
        }
    });

    let max = StreamKind::Input.max_message_bytes();
    let mut invalid = 0u32;
    loop {
        let message = tokio::select! {
            () = cancel.cancelled() => break,
            message = read_message::<_, pb::InputMessage>(&mut recv, max) => message,
        };
        let Ok(Some(message)) = message else { break };
        if !permissions.borrow().allows(Permission::ControlInput) {
            continue;
        }
        match input_from_wire(message) {
            Ok(event) => {
                let target = monitor.borrow().clone();
                if event_tx.send((event, target)).await.is_err() {
                    break;
                }
            }
            Err(_) => {
                invalid += 1;
                if invalid > MAX_INVALID_INPUT {
                    tracing::warn!("too many invalid input events, ignoring input stream");
                    break;
                }
            }
        }
    }
    drop(event_tx);
    let _ = worker.await;
}

async fn forward_permission_changes(
    mut permissions: watch::Receiver<PermissionSet>,
    outgoing: mpsc::Sender<Body>,
    context: Arc<HostContext>,
    session_id: SessionId,
    cancel: CancellationToken,
) {
    loop {
        tokio::select! {
            () = cancel.cancelled() => return,
            changed = permissions.changed() => if changed.is_err() { return },
        }
        let current = *permissions.borrow_and_update();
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
        context
            .deps
            .observer
            .on_host_event(HostEvent::PermissionsChanged {
                session_id,
                permissions: current,
            });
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
