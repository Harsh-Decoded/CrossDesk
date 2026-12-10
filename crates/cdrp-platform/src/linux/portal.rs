//! Wayland: one XDG RemoteDesktop portal session gives us both screen streams
//! (PipeWire) and input injection, behind a single user consent dialog.
//!
//! The portal API is async (D-Bus), so it runs on its own thread with a small
//! Tokio runtime. Other code talks to it through channels.

use std::os::fd::OwnedFd;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, mpsc as std_mpsc};
use std::time::Duration;

use ashpd::desktop::remote_desktop::{
    Axis, DeviceType, KeyState, NotifyKeyboardKeycodeOptions, NotifyKeyboardKeysymOptions,
    NotifyPointerAxisDiscreteOptions, NotifyPointerButtonOptions,
    NotifyPointerMotionAbsoluteOptions, RemoteDesktop, SelectDevicesOptions, StartOptions,
};
use ashpd::desktop::screencast::{
    CursorMode, OpenPipeWireRemoteOptions, Screencast, SelectSourcesOptions, SourceType,
};
use ashpd::desktop::{CreateSessionOptions, PersistMode, Session};
use cdrp_application::CancellationToken;
use cdrp_application::ports::{InputInjector, MediaError, SystemError};
use cdrp_domain::{InputEvent, MonitorInfo, MouseButton};
use tokio::sync::mpsc;

const CONSENT_TIMEOUT: Duration = Duration::from_secs(120);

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
}

enum Command {
    Input(InputEvent, PortalStream),
    Close,
}

pub(crate) struct PortalSession {
    pub streams: Vec<PortalStream>,
    pipewire_fd: OwnedFd,
    commands: mpsc::UnboundedSender<Command>,
}

impl std::fmt::Debug for PortalSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PortalSession")
            .field("streams", &self.streams)
            .finish_non_exhaustive()
    }
}

type Ready = Result<(Vec<PortalStream>, OwnedFd), MediaError>;

impl PortalSession {
    /// Opens a portal session. Blocks until the user answers the screen-sharing dialog
    /// (or returns at once when a saved restore token is still valid). When `cancel` fires
    /// first, the dialog is closed and [`MediaError::Cancelled`] is returned.
    fn open(token_path: PathBuf, cancel: &CancellationToken) -> Result<Self, MediaError> {
        let (ready_tx, ready_rx) = std_mpsc::channel::<Ready>();
        let (commands, command_rx) = mpsc::unbounded_channel();
        // Fires with `cancel`, and also when nobody answers the dialog in time.
        let stop = cancel.child_token();
        let portal_stop = stop.clone();
        std::thread::Builder::new()
            .name("cdrp-portal".to_owned())
            .spawn(move || {
                let runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build();
                match runtime {
                    Ok(runtime) => {
                        runtime.block_on(run(token_path, portal_stop, ready_tx, command_rx));
                    }
                    Err(error) => {
                        let _ = ready_tx.send(Err(MediaError::Other(error.to_string())));
                    }
                }
            })
            .map_err(|error| MediaError::Other(error.to_string()))?;

        let (streams, pipewire_fd) = ready_rx.recv_timeout(CONSENT_TIMEOUT).map_err(|_| {
            stop.cancel();
            MediaError::PermissionDenied
        })??;
        Ok(Self {
            streams,
            pipewire_fd,
            commands,
        })
    }

    /// A fresh copy of the PipeWire connection for one capture stream.
    pub fn pipewire_fd(&self) -> Result<OwnedFd, MediaError> {
        self.pipewire_fd
            .try_clone()
            .map_err(|error| MediaError::Other(error.to_string()))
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

fn portal_error(error: ashpd::Error) -> MediaError {
    match error {
        ashpd::Error::Response(_) => MediaError::PermissionDenied,
        other => MediaError::CaptureUnavailable(other.to_string()),
    }
}

async fn run(
    token_path: PathBuf,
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
    let shared = tokio::select! {
        shared = ask_to_share(&remote, &screencast, &session, &token_path) => shared,
        () = cancel.cancelled() => Err(MediaError::Cancelled),
    };
    let (streams, fd) = match shared {
        Ok(shared) => shared,
        Err(error) => {
            // Closing the session also closes its dialog on the desktop (portal Session.Close).
            let _ = session.close().await;
            let _ = ready.send(Err(error));
            return;
        }
    };
    if ready.send(Ok((streams, fd))).is_err() {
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
) -> Result<(Vec<PortalStream>, OwnedFd), MediaError> {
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
                .set_cursor_mode(CursorMode::EMBEDDED)
                .set_sources(SourceType::MONITOR)
                .set_multiple(true),
        )
        .await
        .map_err(portal_error)?;

    let selected = remote
        .start(session, None, StartOptions::default())
        .await
        .map_err(portal_error)?
        .response()
        .map_err(portal_error)?;
    if let Some(new_token) = selected.restore_token() {
        save_token(token_path, new_token);
    }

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
            }
        })
        .collect::<Vec<_>>();
    if streams.is_empty() {
        return Err(MediaError::PermissionDenied);
    }
    let fd = screencast
        .open_pipe_wire_remote(session, OpenPipeWireRemoteOptions::default())
        .await
        .map_err(portal_error)?;
    Ok((streams, fd))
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
}

impl PortalHub {
    pub fn new(token_path: PathBuf) -> Self {
        Self {
            token_path,
            current: Mutex::new(None),
        }
    }

    /// Reuses the running portal session or opens a new one. Opening waits for the person
    /// at this computer to choose a screen; `cancel` stops that wait and closes the dialog.
    pub fn session(&self, cancel: &CancellationToken) -> Result<Arc<PortalSession>, MediaError> {
        let mut current = self
            .current
            .lock()
            .map_err(|_| MediaError::Other("portal lock poisoned".to_owned()))?;
        if let Some(session) = current.as_ref() {
            return Ok(Arc::clone(session));
        }
        // Waiting for the lock can take long while another viewer's dialog is open.
        if cancel.is_cancelled() {
            return Err(MediaError::Cancelled);
        }
        let session = Arc::new(PortalSession::open(self.token_path.clone(), cancel)?);
        *current = Some(Arc::clone(&session));
        Ok(session)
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
