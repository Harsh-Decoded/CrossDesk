//! Input injection with `SendInput`.
//!
//! Windows drops what a normal program sends to the secure desktop (UAC, lock screen) and to
//! windows of programs that run as administrator. So the SYSTEM agent does this for the app.

use cdrp_application::ports::{InputInjector, SystemError};
use cdrp_domain::{InputEvent, MonitorInfo, MouseButton};
use windows::Win32::System::Shutdown::LockWorkStation;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, INPUT, INPUT_0, INPUT_KEYBOARD, INPUT_MOUSE, KEYBD_EVENT_FLAGS, KEYBDINPUT,
    KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, KEYEVENTF_SCANCODE, KEYEVENTF_UNICODE,
    MOUSE_EVENT_FLAGS, MOUSEEVENTF_ABSOLUTE, MOUSEEVENTF_HWHEEL, MOUSEEVENTF_LEFTDOWN,
    MOUSEEVENTF_LEFTUP, MOUSEEVENTF_MIDDLEDOWN, MOUSEEVENTF_MIDDLEUP, MOUSEEVENTF_MOVE,
    MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP, MOUSEEVENTF_VIRTUALDESK, MOUSEEVENTF_WHEEL,
    MOUSEEVENTF_XDOWN, MOUSEEVENTF_XUP, MOUSEINPUT, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_LWIN,
    VK_MENU, VK_PAUSE, VK_RWIN, VK_SHIFT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

use crate::keymap::{EVDEV_L, EVDEV_LEFT_WIN, EVDEV_PAUSE, EVDEV_RIGHT_WIN, evdev_to_windows_scan};

const WHEEL_DELTA: i32 = 120;
const XBUTTON1: i32 = 1;
const XBUTTON2: i32 = 2;
const ABSOLUTE_MAX: i64 = 65_535;

#[derive(Debug, Default)]
pub(crate) struct WindowsInput;

fn mouse(dx: i32, dy: i32, data: i32, flags: MOUSE_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_MOUSE,
        Anonymous: INPUT_0 {
            mi: MOUSEINPUT {
                dx,
                dy,
                // The API stores signed wheel deltas in an unsigned field.
                mouseData: data as u32,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn key(virtual_key: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: virtual_key,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: 0,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<(), SystemError> {
    let size = i32::try_from(std::mem::size_of::<INPUT>()).unwrap_or(i32::MAX);
    // SAFETY: `inputs` is a valid slice of fully initialised INPUT structures.
    #[allow(unsafe_code)]
    let sent = unsafe { SendInput(inputs, size) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(SystemError::PermissionDenied)
    }
}

/// Converts a pixel on the virtual desktop to SendInput's 0..65535 range.
fn to_absolute(pixel: i32, origin: i32, size: i32) -> i32 {
    let span = i64::from(size.max(2) - 1);
    let value = (i64::from(pixel - origin) * ABSOLUTE_MAX) / span;
    i32::try_from(value.clamp(0, ABSOLUTE_MAX)).unwrap_or(0)
}

fn move_pointer(monitor: &MonitorInfo, x: i32, y: i32) -> Result<(), SystemError> {
    // SAFETY: GetSystemMetrics has no preconditions.
    #[allow(unsafe_code)]
    let (left, top, width, height) = unsafe {
        (
            GetSystemMetrics(SM_XVIRTUALSCREEN),
            GetSystemMetrics(SM_YVIRTUALSCREEN),
            GetSystemMetrics(SM_CXVIRTUALSCREEN),
            GetSystemMetrics(SM_CYVIRTUALSCREEN),
        )
    };
    let dx = to_absolute(monitor.x + x, left, width);
    let dy = to_absolute(monitor.y + y, top, height);
    send(&[mouse(
        dx,
        dy,
        0,
        MOUSEEVENTF_MOVE | MOUSEEVENTF_ABSOLUTE | MOUSEEVENTF_VIRTUALDESK,
    )])
}

fn button_flags(button: MouseButton, pressed: bool) -> (MOUSE_EVENT_FLAGS, i32) {
    match (button, pressed) {
        (MouseButton::Left, true) => (MOUSEEVENTF_LEFTDOWN, 0),
        (MouseButton::Left, false) => (MOUSEEVENTF_LEFTUP, 0),
        (MouseButton::Right, true) => (MOUSEEVENTF_RIGHTDOWN, 0),
        (MouseButton::Right, false) => (MOUSEEVENTF_RIGHTUP, 0),
        (MouseButton::Middle, true) => (MOUSEEVENTF_MIDDLEDOWN, 0),
        (MouseButton::Middle, false) => (MOUSEEVENTF_MIDDLEUP, 0),
        (MouseButton::Back, true) => (MOUSEEVENTF_XDOWN, XBUTTON1),
        (MouseButton::Back, false) => (MOUSEEVENTF_XUP, XBUTTON1),
        (MouseButton::Forward, true) => (MOUSEEVENTF_XDOWN, XBUTTON2),
        (MouseButton::Forward, false) => (MOUSEEVENTF_XUP, XBUTTON2),
    }
}

fn press_key(evdev: u16, pressed: bool) -> Result<(), SystemError> {
    if evdev == EVDEV_L && pressed && only_win_is_down() {
        return lock();
    }
    send(&[key_event(evdev, pressed)?])
}

/// With Ctrl, Shift or Alt, Win L is another shortcut.
fn only_win_is_down() -> bool {
    (is_down(VK_LWIN) || is_down(VK_RWIN))
        && ![VK_CONTROL, VK_SHIFT, VK_MENU].into_iter().any(is_down)
}

/// Win L. Windows can ignore it from a program, so this also asks Windows itself.
///
/// The keys are let go before: what the viewer lets go later reaches only the lock screen, and
/// here Win would stay down. L comes first, because Win alone opens the start menu.
fn lock() -> Result<(), SystemError> {
    send(&[
        key_event(EVDEV_L, true)?,
        key_event(EVDEV_L, false)?,
        key_event(EVDEV_LEFT_WIN, false)?,
        key_event(EVDEV_RIGHT_WIN, false)?,
    ])?;
    // SAFETY: LockWorkStation has no preconditions.
    #[allow(unsafe_code)]
    let locked = unsafe { LockWorkStation() };
    locked.map_err(|error| SystemError::Other(error.to_string()))
}

fn is_down(key: VIRTUAL_KEY) -> bool {
    // SAFETY: GetAsyncKeyState has no preconditions.
    #[allow(unsafe_code)]
    let state = unsafe { GetAsyncKeyState(i32::from(key.0)) };
    // The highest bit is the sign.
    state < 0
}

fn key_event(evdev: u16, pressed: bool) -> Result<INPUT, SystemError> {
    let up = if pressed {
        KEYBD_EVENT_FLAGS(0)
    } else {
        KEYEVENTF_KEYUP
    };
    if evdev == EVDEV_PAUSE {
        return Ok(key(VK_PAUSE, 0, up));
    }
    let scan = evdev_to_windows_scan(evdev)
        .ok_or_else(|| SystemError::Unsupported(format!("key {evdev} has no Windows scan code")))?;
    let mut flags = KEYEVENTF_SCANCODE | up;
    if scan.extended {
        flags |= KEYEVENTF_EXTENDEDKEY;
    }
    Ok(key(VIRTUAL_KEY(0), scan.code, flags))
}

fn type_text(text: &str) -> Result<(), SystemError> {
    let inputs: Vec<INPUT> = text
        .encode_utf16()
        .flat_map(|unit| {
            [
                key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE),
                key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP),
            ]
        })
        .collect();
    send(&inputs)
}

impl InputInjector for WindowsInput {
    fn inject(&self, event: &InputEvent, monitor: &MonitorInfo) -> Result<(), SystemError> {
        match event {
            InputEvent::MouseMove(point) => {
                let (x, y) = point.to_pixels(monitor.width, monitor.height);
                move_pointer(monitor, x, y)
            }
            InputEvent::MouseButton { button, pressed } => {
                let (flags, data) = button_flags(*button, *pressed);
                send(&[mouse(0, 0, data, flags)])
            }
            InputEvent::MouseWheel { dx, dy } => {
                if *dy != 0 {
                    send(&[mouse(0, 0, -dy * WHEEL_DELTA, MOUSEEVENTF_WHEEL)])?;
                }
                if *dx != 0 {
                    send(&[mouse(0, 0, dx * WHEEL_DELTA, MOUSEEVENTF_HWHEEL)])?;
                }
                Ok(())
            }
            InputEvent::Key { code, pressed } => press_key(code.evdev(), *pressed),
            InputEvent::Text(text) => type_text(text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_coordinates_cover_virtual_desktop() {
        assert_eq!(to_absolute(0, 0, 1920), 0);
        assert_eq!(to_absolute(1919, 0, 1920), 65_535);
        assert_eq!(to_absolute(-1920, -1920, 3840), 0);
        assert_eq!(to_absolute(5000, 0, 1920), 65_535);
    }
}
