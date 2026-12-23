//! Wayland: one XDG RemoteDesktop portal session gives us both screen streams
//! (PipeWire) and input injection, behind a single user consent dialog.
//!
//! The portal API is async (D-Bus), so it runs on one long-lived Tokio runtime
//! ([`portal_runtime`]). Other code talks to it through channels.

use std::collections::HashMap;
use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, mpsc as std_mpsc};
use std::time::Duration;

use ashpd::desktop::remote_desktop::{
    Axis, DeviceType, KeyState, NotifyKeyboardKeycodeOptions, NotifyKeyboardKeysymOptions,
    NotifyPointerAxisDiscreteOptions, NotifyPointerButtonOptions,
    NotifyPointerMotionAbsoluteOptions, RemoteDesktop, SelectDevicesOptions, SelectedDevices,
};
use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
};
use ashpd::desktop::{CreateSessionOptions, PersistMode, Response, ResponseError, Session};
use ashpd::zbus;
use ashpd::zbus::export::futures_core::Stream;
use cdrp_application::CancellationToken;
use cdrp_application::ports::{InputInjector, MediaError, SystemError};
use cdrp_domain::{InputEvent, MonitorInfo, MouseButton};
use tokio::sync::mpsc;

use super::live_screen::LastShape;
use super::pipewire_capture::SharedScreen;

const CONSENT_TIMEOUT: Duration = Duration::from_secs(120);
/// For what the desktop does without asking anyone.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(5);
const PORTAL_DESTINATION: &str = "org.freedesktop.portal.Desktop";
const REQUEST_INTERFACE: &str = "org.freedesktop.portal.Request";

// evdev pointer button codes.
const BTN_LEFT: i32 = 0x110;
const BTN_RIGHT: i32 = 0x111;
const BTN_MIDDLE: i32 = 0x112;
const BTN_SIDE: i32 = 0x113;
const BTN_EXTRA: i32 = 0x114;

/// One shared monitor offered by the portal.
#[derive(Debug, Clone)]
pub(crate) struct PortalStream {
    pub node_id: u32,
    pub info: MonitorInfo,
    pub screen: Arc<SharedScreen>,
}

enum Command {
    Input(InputEvent, PortalStream),
    ConnectPipeWire(std_mpsc::Sender<Result<OwnedFd, MediaError>>),
    Close,
}

/// Where the desktop puts its mouse pointer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pointer {
    /// The desktop draws it.
    InPicture,
    /// The desktop tells where it is and what it looks like, and we draw it for each viewer who
    /// wants to see it. Known fault of GNOME before version 50.5: then the picture of a window
    /// that fills the screen can stand still.
    Apart,
}

pub(crate) struct PortalSession {
    pub streams: Vec<PortalStream>,
    pointer: Pointer,
    /// [`PortalHub::take_pointer_out`] can do it, and nobody has to be asked for that.
    pub can_hide_pointer: bool,
    commands: mpsc::UnboundedSender<Command>,
}

impl std::fmt::Debug for PortalSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PortalSession")
            .field("streams", &self.streams)
            .finish_non_exhaustive()
    }
}

/// What the person at this computer shares.
struct Shared {
    streams: Vec<PortalStream>,
    can_hide_pointer: bool,
}

type Ready = Result<Shared, MediaError>;

impl PortalSession {
    /// Opens a portal session. Blocks until the user answers the screen-sharing dialog
    /// (or returns at once when a saved restore token is still valid). When `cancel` fires
    /// first, or after `patience`, the dialog is closed.
    fn open(
        token_path: PathBuf,
        pointer: Pointer,
        patience: Duration,
        cancel: &CancellationToken,
    ) -> Result<Self, MediaError> {
        let (ready_tx, ready_rx) = std_mpsc::channel::<Ready>();
        let (commands, command_rx) = mpsc::unbounded_channel();
        // Fires with `cancel`, and also when nobody answers the dialog in time.
        let stop = cancel.child_token();
        portal_runtime()?.spawn(run(token_path, pointer, stop.clone(), ready_tx, command_rx));

        let shared = ready_rx.recv_timeout(patience).map_err(|_| {
            stop.cancel();
            MediaError::PermissionDenied
        })??;
        Ok(Self {
            streams: shared.streams,
            pointer,
            can_hide_pointer: shared.can_hide_pointer,
            commands,
        })
    }

    pub fn monitors(&self) -> impl Iterator<Item = &MonitorInfo> {
        self.streams.iter().map(|stream| &stream.info)
    }

    /// A new PipeWire connection for one capture stream. Two streams on copies of the same
    /// connection take each other's messages, and the older one stands still.
    pub fn connect_pipewire(&self) -> Result<OwnedFd, MediaError> {
        let (reply, answer) = std_mpsc::channel();
        let closed = || MediaError::CaptureUnavailable("portal session closed".to_owned());
        self.commands
            .send(Command::ConnectPipeWire(reply))
            .map_err(|_| closed())?;
        answer.recv_timeout(ANSWER_TIMEOUT).map_err(|_| closed())?
    }

    fn send_input(&self, event: InputEvent, stream: PortalStream) -> Result<(), SystemError> {
        self.commands
            .send(Command::Input(event, stream))
            .map_err(|_| SystemError::Other("portal session closed".to_owned()))
    }
}

impl Drop for PortalSession {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Close);
    }
}

/// Where all portal work runs. ashpd keeps one D-Bus connection for the whole process, and
/// that connection works only while the runtime that opened it runs. With a runtime per
/// portal session, the connection died with the first session and every later request hung.
fn portal_runtime() -> Result<&'static tokio::runtime::Runtime, MediaError> {
    static RUNTIME: OnceLock<tokio::runtime::Runtime> = OnceLock::new();
    if let Some(runtime) = RUNTIME.get() {
        return Ok(runtime);
    }
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .thread_name("cdrp-portal")
        .enable_all()
        .build()
        .map_err(|error| MediaError::Other(error.to_string()))?;
    Ok(RUNTIME.get_or_init(|| runtime))
}

fn portal_error(error: ashpd::Error) -> MediaError {
    match error {
        ashpd::Error::Response(_) => MediaError::PermissionDenied,
        other => MediaError::CaptureUnavailable(other.to_string()),
    }
}

async fn run(
    token_path: PathBuf,
    pointer: Pointer,
    cancel: CancellationToken,
    ready: std_mpsc::Sender<Ready>,
    mut commands: mpsc::UnboundedReceiver<Command>,
) {
    let (remote, screencast, session) = match create_session().await {
        Ok(created) => created,
        Err(error) => {
            let _ = ready.send(Err(error));
            return;
        }
    };
    let shared = ask_to_share(
        &remote,
        &screencast,
        &session,
        &token_path,
        pointer,
        &cancel,
    )
    .await;
    let is_shared = shared.is_ok();
    if ready.send(shared).is_err() || !is_shared {
        let _ = session.close().await;
        return;
    }
    while let Some(command) = commands.recv().await {
        match command {
            Command::Input(event, stream) => {
                if let Err(error) = inject(&remote, &session, &event, &stream).await {
                    tracing::debug!(%error, "portal input failed");
                }
            }
            Command::ConnectPipeWire(reply) => {
                let options = OpenPipeWireRemoteOptions::default();
                let connection = screencast.open_pipe_wire_remote(&session, options).await;
                let _ = reply.send(connection.map_err(portal_error));
            }
            Command::Close => break,
        }
    }
    let _ = session.close().await;
}

async fn create_session() -> Result<(RemoteDesktop, Screencast, Session<RemoteDesktop>), MediaError>
{
    let remote = RemoteDesktop::new().await.map_err(portal_error)?;
    let screencast = Screencast::new().await.map_err(portal_error)?;
    let session = remote
        .create_session(CreateSessionOptions::default())
        .await
        .map_err(portal_error)?;
    Ok((remote, screencast, session))
}

/// Asks the person at this computer which screens to share and whether to allow input.
/// Waits for their answer, unless a saved restore token lets the portal skip the question.
async fn ask_to_share(
    remote: &RemoteDesktop,
    screencast: &Screencast,
    session: &Session<RemoteDesktop>,
    token_path: &PathBuf,
    pointer: Pointer,
    cancel: &CancellationToken,
) -> Result<Shared, MediaError> {
    let token = std::fs::read_to_string(token_path).ok();
    remote
        .select_devices(
            session,
            SelectDevicesOptions::default()
                .set_devices(DeviceType::KEYBOARD | DeviceType::POINTER)
                .set_persist_mode(PersistMode::ExplicitlyRevoked)
                .set_restore_token(token.as_deref()),
        )
        .await
        .map_err(portal_error)?;
    screencast
        .select_sources(
            session,
            SelectSourcesOptions::default()
                .set_cursor_mode(match pointer {
                    Pointer::InPicture => CursorMode::EMBEDDED,
                    Pointer::Apart => CursorMode::METADATA,
                })
                .set_sources(SourceType::MONITOR)
                .set_multiple(true),
        )
        .await
        .map_err(portal_error)?;

    let selected = start(remote, session, cancel).await?;
    if let Some(new_token) = selected.restore_token() {
        save_token(token_path, new_token);
    }

    let pointer_shape = LastShape::default();
    let streams = selected
        .streams()
        .iter()
        .enumerate()
        .map(|(index, stream)| {
            let (x, y) = stream.position().unwrap_or((0, 0));
            let (width, height) = stream.size().unwrap_or((0, 0));
            PortalStream {
                node_id: stream.pipe_wire_node_id(),
                info: MonitorInfo {
                    id: u32::try_from(index).unwrap_or(u32::MAX),
                    name: format!("Screen {}", index + 1),
                    x,
                    y,
                    width: u32::try_from(width).unwrap_or(0),
                    height: u32::try_from(height).unwrap_or(0),
                    primary: index == 0,
                },
                screen: Arc::new(SharedScreen::new(Arc::clone(&pointer_shape))),
            }
        })
        .collect::<Vec<_>>();
    if streams.is_empty() {
        return Err(MediaError::PermissionDenied);
    }
    let can_ask_again_silently = selected.restore_token().is_some();
    Ok(Shared {
        streams,
        can_hide_pointer: can_ask_again_silently && can_tell_pointer(screencast).await,
    })
}

/// The desktop can tell where the pointer is instead of drawing it into the picture.
async fn can_tell_pointer(screencast: &Screencast) -> bool {
    match screencast.available_cursor_modes().await {
        Ok(modes) => modes.contains(CursorMode::METADATA),
        Err(error) => {
            tracing::debug!(%error, "the desktop does not say how it can show the pointer");
            false
        }
    }
}

/// The portal's `Start`, which shows the "Remote Desktop" dialog, then waits for the answer.
///
/// ashpd picks the request's token itself and returns only after the answer, so it cannot
/// take the dialog away again. Here the token is ours: when `cancel` fires, the request is
/// closed (portal `Request.Close`), which closes the dialog. Closing the session instead
/// leaves GNOME's dialog on screen.
async fn start(
    remote: &RemoteDesktop,
    session: &Session<RemoteDesktop>,
    cancel: &CancellationToken,
) -> Result<SelectedDevices, MediaError> {
    if cancel.is_cancelled() {
        return Err(MediaError::Cancelled);
    }
    let connection = remote.connection();
    let token = next_request_token();
    let request = zbus::Proxy::new(
        connection,
        PORTAL_DESTINATION,
        request_path(connection, &token)?,
        REQUEST_INTERFACE,
    )
    .await
    .map_err(dbus_error)?;
    // Listen before asking, so a quick answer (a saved restore token) is not missed.
    let mut responses = request
        .receive_signal("Response")
        .await
        .map_err(dbus_error)?;
    let options = HashMap::from([("handle_token", zbus::Variant::from(token.as_str()))]);
    remote
        .call_method("Start", &(session, "", options))
        .await
        .map_err(dbus_error)?;

    let answer = tokio::select! {
        answer = next_message(&mut responses) => answer,
        () = cancel.cancelled() => {
            if let Err(error) = request.call_method("Close", &()).await {
                tracing::debug!(%error, "could not close the screen-sharing request");
            }
            return Err(MediaError::Cancelled);
        }
    };
    let message = answer.ok_or_else(|| dbus_error("the portal did not answer"))?;
    let response: Response<SelectedDevices> = message.body().deserialize().map_err(dbus_error)?;
    match response {
        Response::Ok(selected) => Ok(selected),
        Response::Err(ResponseError::Cancelled) => Err(MediaError::PermissionDenied),
        Response::Err(ResponseError::Other) => Err(dbus_error("the desktop could not share it")),
    }
}

/// `/org/freedesktop/portal/desktop/request/SENDER/TOKEN`, the path the portal gives a request.
fn request_path(connection: &zbus::Connection, token: &str) -> Result<String, MediaError> {
    let sender = connection
        .unique_name()
        .ok_or_else(|| dbus_error("no D-Bus name"))?;
    let sender = sender.trim_start_matches(':').replace('.', "_");
    Ok(format!(
        "/org/freedesktop/portal/desktop/request/{sender}/{token}"
    ))
}

/// Request tokens only need to be unique on this process's D-Bus connection.
fn next_request_token() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    format!("crossdesk_start_{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

async fn next_message(responses: &mut zbus::proxy::SignalStream<'_>) -> Option<zbus::Message> {
    std::future::poll_fn(|context| Pin::new(&mut *responses).poll_next(context)).await
}

fn dbus_error(error: impl std::fmt::Display) -> MediaError {
    MediaError::CaptureUnavailable(format!("screen sharing: {error}"))
}

fn save_token(path: &PathBuf, token: &str) {
    let result = std::fs::write(path, token).and_then(|()| {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))
    });
    if let Err(error) = result {
        tracing::warn!(%error, "could not save portal restore token");
    }
}

async fn inject(
    remote: &RemoteDesktop,
    session: &Session<RemoteDesktop>,
    event: &InputEvent,
    stream: &PortalStream,
) -> Result<(), ashpd::Error> {
    let state = |pressed: bool| {
        if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        }
    };
    match event {
        InputEvent::MouseMove(point) => {
            let x = f64::from(point.x()) * f64::from(stream.info.width);
            let y = f64::from(point.y()) * f64::from(stream.info.height);
            remote
                .notify_pointer_motion_absolute(
                    session,
                    stream.node_id,
                    x,
                    y,
                    NotifyPointerMotionAbsoluteOptions::default(),
                )
                .await
        }
        InputEvent::MouseButton { button, pressed } => {
            let code = match button {
                MouseButton::Left => BTN_LEFT,
                MouseButton::Right => BTN_RIGHT,
                MouseButton::Middle => BTN_MIDDLE,
                MouseButton::Back => BTN_SIDE,
                MouseButton::Forward => BTN_EXTRA,
            };
            remote
                .notify_pointer_button(
                    session,
                    code,
                    state(*pressed),
                    NotifyPointerButtonOptions::default(),
                )
                .await
        }
        InputEvent::MouseWheel { dx, dy } => {
            for (axis, steps) in [(Axis::Vertical, *dy), (Axis::Horizontal, *dx)] {
                if steps != 0 {
                    remote
                        .notify_pointer_axis_discrete(
                            session,
                            axis,
                            steps,
                            NotifyPointerAxisDiscreteOptions::default(),
                        )
                        .await?;
                }
            }
            Ok(())
        }
        InputEvent::Key { code, pressed } => {
            remote
                .notify_keyboard_keycode(
                    session,
                    i32::from(code.evdev()),
                    state(*pressed),
                    NotifyKeyboardKeycodeOptions::default(),
                )
                .await
        }
        InputEvent::Text(text) => {
            for character in text.chars() {
                let keysym = unicode_keysym(character);
                for pressed in [true, false] {
                    remote
                        .notify_keyboard_keysym(
                            session,
                            keysym,
                            state(pressed),
                            NotifyKeyboardKeysymOptions::default(),
                        )
                        .await?;
                }
            }
            Ok(())
        }
    }
}

/// X11/XKB keysym for a Unicode character.
pub(crate) fn unicode_keysym(character: char) -> i32 {
    let code = character as i32;
    if (0x20..=0x7e).contains(&code) || (0xa0..=0xff).contains(&code) {
        code
    } else {
        0x0100_0000 | code
    }
}

/// Shares the active portal session between screen capture and input injection.
#[derive(Debug)]
pub(crate) struct PortalHub {
    token_path: PathBuf,
    current: Mutex<Option<Arc<PortalSession>>>,
    /// Held during [`Self::take_pointer_out`], because a restore token works only once.
    replacing: Mutex<()>,
}

impl PortalHub {
    pub fn new(token_path: PathBuf) -> Self {
        Self {
            token_path,
            current: Mutex::new(None),
            replacing: Mutex::default(),
        }
    }

    /// Reuses the running portal session or opens a new one. Opening waits for the person
    /// at this computer to choose a screen; `cancel` stops that wait and closes the dialog.
    pub fn session(&self, cancel: &CancellationToken) -> Result<Arc<PortalSession>, MediaError> {
        let mut current = self.current.lock().map_err(poisoned)?;
        if let Some(session) = current.as_ref() {
            return Ok(Arc::clone(session));
        }
        // Waiting for the lock can take long while another viewer's dialog is open.
        if cancel.is_cancelled() {
            return Err(MediaError::Cancelled);
        }
        let session = Arc::new(PortalSession::open(
            self.token_path.clone(),
            Pointer::InPicture,
            CONSENT_TIMEOUT,
            cancel,
        )?);
        *current = Some(Arc::clone(&session));
        Ok(session)
    }

    /// Lets the desktop tell the pointer apart from the picture. It decides that only when a
    /// portal session begins, so a new one takes the place of `session`. The person at this
    /// computer is not asked again. All viewers go on in the new one: see [`Self::newer_than`].
    pub fn take_pointer_out(&self, session: &Arc<PortalSession>) -> Result<(), MediaError> {
        let _one_at_a_time = self.replacing.lock().map_err(poisoned)?;
        let newest = self.newer_than(session);
        let session = newest.as_ref().unwrap_or(session);
        if session.pointer == Pointer::Apart {
            return Ok(());
        }
        let new = PortalSession::open(
            self.token_path.clone(),
            Pointer::Apart,
            ANSWER_TIMEOUT,
            &CancellationToken::new(),
        )?;
        if !new.monitors().eq(session.monitors()) {
            let reason = "the desktop shares other screens now";
            return Err(MediaError::CaptureUnavailable(reason.to_owned()));
        }
        let mut current = self.current.lock().map_err(poisoned)?;
        *current = Some(Arc::new(new));
        tracing::info!("the desktop tells the pointer apart from the picture now");
        Ok(())
    }

    /// The session that took the place of `mine`.
    pub fn newer_than(&self, mine: &Arc<PortalSession>) -> Option<Arc<PortalSession>> {
        let mut current = self.current.lock().ok()?;
        // Nothing is left when those who went on in the new one are gone already.
        let newest = current.get_or_insert_with(|| Arc::clone(mine));
        (!Arc::ptr_eq(newest, mine)).then(|| Arc::clone(newest))
    }

    /// Closes the portal session when the last capture stops.
    pub fn release(&self, session: &Arc<PortalSession>) {
        if let Ok(mut current) = self.current.lock() {
            let is_current = current.as_ref().is_some_and(|c| Arc::ptr_eq(c, session));
            // The hub and the caller hold the only references: nobody else is capturing.
            if is_current && Arc::strong_count(session) <= 2 {
                *current = None;
            }
        }
    }

    fn active(&self) -> Option<Arc<PortalSession>> {
        self.current.lock().ok().and_then(|current| current.clone())
    }
}

fn poisoned<T>(_: PoisonError<T>) -> MediaError {
    MediaError::Other("portal lock poisoned".to_owned())
}

/// Input injector that routes events into the active portal session.
#[derive(Debug)]
pub(crate) struct PortalInput {
    pub hub: Arc<PortalHub>,
}

impl InputInjector for PortalInput {
    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
        let session = self
            .hub
            .active()
            .ok_or_else(|| SystemError::Other("no active portal session".to_owned()))?;
        let stream = session
            .streams
            .iter()
            .find(|stream| stream.info.id == monitor.id)
            .or_else(|| session.streams.first())
            .cloned()
            .ok_or_else(|| SystemError::Other("portal session has no streams".to_owned()))?;
        session.send_input(event.clone(), stream)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keysyms_for_latin1_and_unicode() {
        assert_eq!(unicode_keysym('a'), 0x61);
        assert_eq!(unicode_keysym('é'), 0xe9);
        assert_eq!(unicode_keysym('€'), 0x0100_20ac);
        assert_eq!(unicode_keysym('\u{0}'), 0x0100_0000);
    }
}
