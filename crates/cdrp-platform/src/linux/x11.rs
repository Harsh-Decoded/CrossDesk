//! X11 sessions: capture with `GetImage`, input with the XTEST extension.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use cdrp_application::ports::{InputInjector, MediaError, RawFrame, ScreenCapture, SystemError};
use cdrp_domain::{InputEvent, MonitorInfo, MouseButton};
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::{
    BUTTON_PRESS_EVENT, BUTTON_RELEASE_EVENT, ConnectionExt as _, ImageFormat, KEY_PRESS_EVENT,
    KEY_RELEASE_EVENT, MOTION_NOTIFY_EVENT, Window,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use super::portal::unicode_keysym;

const EVDEV_TO_X11_OFFSET: u16 = 8;

fn media_error(error: impl std::fmt::Display) -> MediaError {
    MediaError::CaptureUnavailable(error.to_string())
}

pub(super) fn system_error(error: impl std::fmt::Display) -> SystemError {
    SystemError::Other(error.to_string())
}

pub(super) struct Display {
    pub connection: RustConnection,
    pub root: Window,
}

pub(super) fn connect() -> Result<Display, String> {
    let (connection, screen) = x11rb::connect(None).map_err(|e| e.to_string())?;
    let root = connection
        .setup()
        .roots
        .get(screen)
        .map(|s| s.root)
        .ok_or("no X11 screen")?;
    Ok(Display { connection, root })
}

fn list_monitors(display: &Display) -> Result<Vec<MonitorInfo>, MediaError> {
    let reply = display
        .connection
        .randr_get_monitors(display.root, true)
        .map_err(media_error)?
        .reply()
        .map_err(media_error)?;
    let monitors = reply
        .monitors
        .iter()
        .enumerate()
        .map(|(index, monitor)| {
            let name = display
                .connection
                .get_atom_name(monitor.name)
                .ok()
                .and_then(|cookie| cookie.reply().ok())
                .map(|reply| String::from_utf8_lossy(&reply.name).into_owned())
                .unwrap_or_else(|| format!("Screen {}", index + 1));
            MonitorInfo {
                id: u32::try_from(index).unwrap_or(u32::MAX),
                name,
                x: i32::from(monitor.x),
                y: i32::from(monitor.y),
                width: u32::from(monitor.width),
                height: u32::from(monitor.height),
                primary: monitor.primary,
            }
        })
        .collect();
    Ok(monitors)
}

/// Screen capture for X11 sessions.
//
// shortcut: plain GetImage copies through the socket (~10-20 ms at 1080p); switch to
// MIT-SHM when targeting high frame rates on X11.
pub(crate) struct X11Capture {
    display: Display,
    monitor: Option<MonitorInfo>,
    previous: Vec<u8>,
}

impl std::fmt::Debug for X11Capture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("X11Capture").finish_non_exhaustive()
    }
}

impl X11Capture {
    pub fn new() -> Result<Self, MediaError> {
        Ok(Self {
            display: connect().map_err(MediaError::CaptureUnavailable)?,
            monitor: None,
            previous: Vec::new(),
        })
    }
}

impl ScreenCapture for X11Capture {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        list_monitors(&self.display)
    }

    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
        let monitor = self
            .monitors()?
            .into_iter()
            .find(|m| m.id == monitor_id)
            .ok_or(MediaError::UnknownMonitor(monitor_id))?;
        self.monitor = Some(monitor);
        self.previous.clear();
        Ok(())
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
        let monitor = self
            .monitor
            .clone()
            .ok_or_else(|| MediaError::Other("capture not started".to_owned()))?;
        let started = Instant::now();
        let image = self
            .display
            .connection
            .get_image(
                ImageFormat::Z_PIXMAP,
                self.display.root,
                i16::try_from(monitor.x).map_err(media_error)?,
                i16::try_from(monitor.y).map_err(media_error)?,
                u16::try_from(monitor.width).map_err(media_error)?,
                u16::try_from(monitor.height).map_err(media_error)?,
                u32::MAX,
            )
            .map_err(media_error)?
            .reply()
            .map_err(media_error)?;
        if image.depth < 24 || image.data.len() < (monitor.width * monitor.height * 4) as usize {
            return Err(MediaError::CaptureUnavailable(
                "unsupported X11 visual".to_owned(),
            ));
        }
        if image.data == self.previous {
            // Unchanged screen: wait out the rest of the interval instead of busy looping.
            std::thread::sleep(timeout.saturating_sub(started.elapsed()));
            return Ok(None);
        }
        self.previous.clone_from(&image.data);
        Ok(Some(RawFrame {
            width: monitor.width,
            height: monitor.height,
            stride: monitor.width as usize * 4,
            bgra: image.data,
        }))
    }

    fn stop(&mut self) {
        self.monitor = None;
        self.previous = Vec::new();
    }
}

/// Input injection through XTEST.
pub(crate) struct X11Input {
    display: Mutex<Display>,
}

impl std::fmt::Debug for X11Input {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("X11Input").finish_non_exhaustive()
    }
}

impl X11Input {
    pub fn new() -> Result<Self, SystemError> {
        let display = connect().map_err(SystemError::Unsupported)?;
        display
            .connection
            .xtest_get_version(2, 2)
            .map_err(system_error)?
            .reply()
            .map_err(|_| SystemError::Unsupported("XTEST extension missing".to_owned()))?;
        Ok(Self {
            display: Mutex::new(display),
        })
    }
}

fn fake(display: &Display, kind: u8, detail: u8, x: i16, y: i16) -> Result<(), SystemError> {
    display
        .connection
        .xtest_fake_input(kind, detail, 0, display.root, x, y, 0)
        .map_err(system_error)?;
    Ok(())
}

fn button_number(button: MouseButton) -> u8 {
    match button {
        MouseButton::Left => 1,
        MouseButton::Middle => 2,
        MouseButton::Right => 3,
        MouseButton::Back => 8,
        MouseButton::Forward => 9,
    }
}

fn click(display: &Display, button: u8, times: i32) -> Result<(), SystemError> {
    for _ in 0..times.unsigned_abs() {
        fake(display, BUTTON_PRESS_EVENT, button, 0, 0)?;
        fake(display, BUTTON_RELEASE_EVENT, button, 0, 0)?;
    }
    Ok(())
}

/// Types one character by binding its keysym to an unused keycode for a moment.
fn type_character(display: &Display, character: char) -> Result<(), SystemError> {
    let setup = display.connection.setup();
    let (min, max) = (setup.min_keycode, setup.max_keycode);
    let mapping = display
        .connection
        .get_keyboard_mapping(min, max - min + 1)
        .map_err(system_error)?
        .reply()
        .map_err(system_error)?;
    let per = usize::from(mapping.keysyms_per_keycode.max(1));
    let spare = mapping
        .keysyms
        .chunks(per)
        .position(|syms| syms.iter().all(|s| *s == 0))
        .and_then(|index| u8::try_from(index).ok())
        .map(|index| min + index)
        .ok_or_else(|| SystemError::Other("no spare X11 keycode".to_owned()))?;

    let keysym = u32::try_from(unicode_keysym(character)).unwrap_or(0);
    let bound = vec![keysym; per];
    display
        .connection
        .change_keyboard_mapping(1, spare, mapping.keysyms_per_keycode, &bound)
        .map_err(system_error)?;
    display.connection.sync().map_err(system_error)?;
    // Give clients a moment to process MappingNotify before the key arrives.
    std::thread::sleep(Duration::from_millis(5));
    fake(display, KEY_PRESS_EVENT, spare, 0, 0)?;
    fake(display, KEY_RELEASE_EVENT, spare, 0, 0)?;
    display.connection.sync().map_err(system_error)?;
    let cleared = vec![0u32; per];
    display
        .connection
        .change_keyboard_mapping(1, spare, mapping.keysyms_per_keycode, &cleared)
        .map_err(system_error)?;
    Ok(())
}

impl InputInjector for X11Input {
    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
        let display = self.display.lock().map_err(system_error)?;
        match event {
            InputEvent::MouseMove(point) => {
                let (x, y) = point.to_pixels(monitor.width, monitor.height);
                let x = i16::try_from(monitor.x + x).map_err(system_error)?;
                let y = i16::try_from(monitor.y + y).map_err(system_error)?;
                fake(&display, MOTION_NOTIFY_EVENT, 0, x, y)?;
            }
            InputEvent::MouseButton { button, pressed } => {
                let kind = if *pressed {
                    BUTTON_PRESS_EVENT
                } else {
                    BUTTON_RELEASE_EVENT
                };
                fake(&display, kind, button_number(*button), 0, 0)?;
            }
            InputEvent::MouseWheel { dx, dy } => {
                click(&display, if *dy > 0 { 5 } else { 4 }, *dy)?;
                click(&display, if *dx > 0 { 7 } else { 6 }, *dx)?;
            }
            InputEvent::Key { code, pressed } => {
                let keycode = u8::try_from(code.evdev() + EVDEV_TO_X11_OFFSET)
                    .map_err(|_| SystemError::Unsupported("key not available on X11".to_owned()))?;
                let kind = if *pressed {
                    KEY_PRESS_EVENT
                } else {
                    KEY_RELEASE_EVENT
                };
                fake(&display, kind, keycode, 0, 0)?;
            }
            InputEvent::Text(text) => {
                for character in text.chars() {
                    type_character(&display, character)?;
                }
            }
        }
        display.connection.flush().map_err(system_error)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::NormalizedPoint;

    #[test]
    #[ignore = "needs an X server (run with xvfb-run)"]
    fn captures_screen_and_moves_pointer() {
        let mut capture = X11Capture::new().unwrap();
        let monitor = capture.monitors().unwrap().remove(0);
        capture.start(monitor.id).unwrap();
        let frame = capture
            .next_frame(Duration::from_millis(50))
            .unwrap()
            .unwrap();
        assert_eq!(frame.width, monitor.width);
        assert_eq!(
            frame.bgra.len(),
            (monitor.width * monitor.height * 4) as usize
        );

        let input = X11Input::new().unwrap();
        let point = NormalizedPoint::new(0.5, 0.25).unwrap();
        input
            .inject(&InputEvent::MouseMove(point), &monitor)
            .unwrap();
        let display = connect().unwrap();
        let pointer = display
            .connection
            .query_pointer(display.root)
            .unwrap()
            .reply()
            .unwrap();
        let (x, y) = point.to_pixels(monitor.width, monitor.height);
        assert_eq!(
            (i32::from(pointer.root_x), i32::from(pointer.root_y)),
            (x, y)
        );
        input
            .inject(&InputEvent::text("é").unwrap(), &monitor)
            .unwrap();
    }
}
