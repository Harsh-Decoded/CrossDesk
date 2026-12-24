//! What a visitor does through the app. The app is a normal program with a window of its own.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use cdrp_application::ports::InputInjector;
use cdrp_domain::{InputEvent, MonitorInfo, MouseButton, NormalizedPoint};
use cdrp_platform::{CodecLibrary, PlatformConfig, host_adapters, save_sign_in_access};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DispatchMessageW, GetForegroundWindow, GetSystemMetrics, GetWindowTextW, MSG,
    PM_REMOVE, PeekMessageW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOWNOACTIVATE, SetForegroundWindow,
    ShowWindow, WS_EX_TOPMOST, WS_POPUP,
};
use windows::core::w;

use crate::computer::{place_to_click, see_real_pixels, task_manager, wait_until};

pub fn controls_task_manager() -> Result<(), String> {
    see_real_pixels();
    let visitor = Visitor::new();
    let task_manager = task_manager().ok_or("Task Manager is not open")?;
    // Far from the corner, so that a click at the wrong scale misses it.
    let app = open_window(1500);
    visitor.click(app)?;
    wait_until_in_front(app, "a click beside Task Manager did nothing")?;
    visitor.click(task_manager)?;
    wait_until_in_front(task_manager, "a click on Task Manager did nothing")?;
    visitor.click(app)?;
    wait_until_in_front(app, "Task Manager was in front, and a click did nothing")?;

    // The agent has one connection for everything: input must not keep out the settings.
    save_sign_in_access(None)
}

pub fn controls_normal_windows() -> Result<(), String> {
    see_real_pixels();
    let (first, second) = (open_window(0), open_window(400));
    // SAFETY: plain Win32 call. The test that started this program allowed it.
    let _ = unsafe { SetForegroundWindow(first) };
    wait_until_in_front(first, "the first window was not in front at the start")?;
    Visitor::new().click(second)?;
    wait_until_in_front(second, "a click did nothing")
}

struct Visitor {
    input: Arc<dyn InputInjector>,
    screen: MonitorInfo,
}

impl Visitor {
    fn new() -> Self {
        let adapters = host_adapters(&PlatformConfig {
            data_dir: PathBuf::new(),
            test_pattern: false,
            codec: CodecLibrary::cisco(Path::new(""), None),
        });
        // SAFETY: GetSystemMetrics has no preconditions.
        let side = |side| u32::try_from(unsafe { GetSystemMetrics(side) }).unwrap();
        Self {
            input: adapters.input,
            screen: MonitorInfo {
                id: 0,
                name: String::new(),
                x: 0,
                y: 0,
                width: side(SM_CXSCREEN),
                height: side(SM_CYSCREEN),
                primary: true,
            },
        }
    }

    fn click(&self, window: HWND) -> Result<(), String> {
        let place = place_to_click(window);
        let x = place.x as f32 / self.screen.width as f32;
        let y = place.y as f32 / self.screen.height as f32;
        let point = NormalizedPoint::new(x, y).map_err(|error| error.to_string())?;
        let button = |pressed| InputEvent::MouseButton {
            button: MouseButton::Left,
            pressed,
        };
        for event in [InputEvent::MouseMove(point), button(true), button(false)] {
            let done = self.input.inject(&event, &self.screen);
            done.map_err(|error| error.to_string())?;
        }
        Ok(())
    }
}

/// Opens the window of the app without bringing it to the front. It has no title bar, because a
/// click there could move it.
fn open_window(left: i32) -> HWND {
    // SAFETY: plain Win32 calls. The window lives until this program ends.
    unsafe {
        let window = CreateWindowExW(
            WS_EX_TOPMOST,
            w!("EDIT"),
            w!("The app"),
            WS_POPUP,
            left,
            0,
            300,
            200,
            None,
            None,
            None,
            None,
        )
        .unwrap();
        let _ = ShowWindow(window, SW_SHOWNOACTIVATE);
        window
    }
}

fn wait_until_in_front(window: HWND, otherwise: &str) -> Result<(), String> {
    let is_in_front = || {
        // SAFETY: plain Win32 calls; the message outlives them.
        unsafe {
            // A window whose messages nobody reads cannot come to the front.
            let mut message = MSG::default();
            while PeekMessageW(&raw mut message, None, 0, 0, PM_REMOVE).as_bool() {
                DispatchMessageW(&raw const message);
            }
            GetForegroundWindow() == window
        }
    };
    wait_until(is_in_front, otherwise).map_err(|error| format!("{error}. In front: {}", in_front()))
}

fn in_front() -> String {
    let mut title = [0; 100];
    // SAFETY: the buffer outlives the call.
    let length = unsafe { GetWindowTextW(GetForegroundWindow(), &mut title) };
    String::from_utf16_lossy(title.get(..length as usize).unwrap_or_default())
}
