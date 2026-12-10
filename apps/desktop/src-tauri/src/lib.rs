//! CrossDesk desktop app (Windows and Linux).

mod bridge;
mod commands;
mod dto;
mod error;
mod network;
mod state;
mod tray;
mod updates;
mod watchdog;
mod windows;

use std::path::Path;
use std::time::Duration;

use cdrp_media::CodecLibrary;
use tauri::{AppHandle, Manager, Window, WindowEvent};
use tauri_plugin_notification::NotificationExt;

use crate::error::CommandResult;
use crate::state::AppState;
use crate::watchdog::Watchdog;
use crate::windows::{MAIN_WINDOW, is_session_window, reveal_main_window};

/// Set to `1` to share a synthetic test pattern instead of the real screen.
const TEST_PATTERN_ENV: &str = "CROSSDESK_TEST_PATTERN";
/// Added by the system when CrossDesk starts at sign-in.
const STARTED_AT_SIGN_IN_ARG: &str = "--minimized";
/// `crossdesk-desktop --fetch-codec <folder>`: run by the installers.
const FETCH_CODEC_ARG: &str = "--fetch-codec";
/// About four seconds: the sign-in screen host needs about two to let go of the port.
const HOSTING_ATTEMPTS_AT_LAUNCH: u32 = 5;

/// Downloads Cisco's H.264 library into `folder` and exits. Never starts the app.
fn fetch_codec(folder: &Path) -> ! {
    match CodecLibrary::cisco(folder, None).ensure_ready() {
        Ok(()) => std::process::exit(0),
        Err(error) => {
            tracing::error!(%error, "could not fetch the video codec");
            std::process::exit(1)
        }
    }
}

/// At sign-in on Windows the sign-in screen host may hold the port a moment longer while it
/// ends its sessions (ADR-013), so a failed start is tried again for a few seconds there.
fn start_hosting_at_launch(state: &AppState) -> CommandResult<()> {
    let attempts = if cfg!(target_os = "windows") {
        HOSTING_ATTEMPTS_AT_LAUNCH
    } else {
        1
    };
    let mut started = state.start_hosting();
    for _ in 1..attempts {
        if started.is_ok() {
            break;
        }
        std::thread::sleep(Duration::from_secs(1));
        started = state.start_hosting();
    }
    started
}

/// Started at sign-in: stay in the tray, but say so, or it looks like nothing happened.
fn start_in_background(app: &AppHandle) -> tauri::Result<()> {
    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        window.hide()?;
    }
    let shown = app
        .notification()
        .builder()
        .title("CrossDesk is running")
        .body("It started when you signed in. Open it from the tray icon.")
        .show();
    if let Err(error) = shown {
        tracing::warn!(%error, "could not show the startup notice");
    }
    Ok(())
}

fn on_window_event(window: &Window, event: &WindowEvent) {
    match event {
        // Closing the main window keeps CrossDesk reachable from the tray.
        WindowEvent::CloseRequested { api, .. } if window.label() == MAIN_WINDOW => {
            api.prevent_close();
            let _ = window.hide();
        }
        WindowEvent::Destroyed => {
            let app = window.app_handle();
            app.state::<std::sync::Arc<Watchdog>>()
                .forget(window.label());
            if is_session_window(window.label()) {
                end_window_session(app, window.label());
            }
        }
        _ => {}
    }
}

fn end_window_session(app: &AppHandle, label: &str) {
    let state = app.state::<AppState>();
    if let Some(session_id) = state.session_windows.detach(label) {
        state.disconnect_viewer(&session_id);
    }
}

/// WebKitGTK's DMA-BUF renderer shows a blank window on Wayland with NVIDIA drivers.
#[cfg(target_os = "linux")]
fn apply_wayland_workarounds() {
    let wayland = std::env::var_os("WAYLAND_DISPLAY").is_some();
    let nvidia = std::path::Path::new("/proc/driver/nvidia").exists();
    let already_set = std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_some();
    if wayland && nvidia && !already_set {
        // SAFETY: called first thing in `run`, before any other thread exists.
        #[allow(unsafe_code)]
        unsafe {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
    }
}

pub fn run() {
    #[cfg(target_os = "linux")]
    apply_wayland_workarounds();

    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let args: Vec<String> = std::env::args().collect();
    if let Some(position) = args.iter().position(|arg| arg == FETCH_CODEC_ARG) {
        let folder = args.get(position + 1).map(Path::new);
        fetch_codec(folder.unwrap_or_else(|| Path::new("codecs")));
    }

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            reveal_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec![STARTED_AT_SIGN_IN_ARG]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let test_pattern = std::env::var(TEST_PATTERN_ENV).is_ok_and(|v| v == "1");
            let state = AppState::initialize(app.handle(), test_pattern)?;
            if state.settings().hosting_enabled
                && let Err(error) = start_hosting_at_launch(&state)
            {
                tracing::warn!(%error, "hosting did not start");
            }
            app.manage(state);
            app.manage(Watchdog::start(app.handle().clone()));
            tray::setup(app.handle())?;
            if std::env::args().any(|arg| arg == STARTED_AT_SIGN_IN_ARG) {
                start_in_background(app.handle())?;
            }
            Ok(())
        })
        .on_window_event(on_window_event)
        .invoke_handler(tauri::generate_handler![
            commands::get_overview,
            commands::get_settings,
            commands::save_settings,
            commands::set_unattended_password,
            commands::clear_unattended_password,
            commands::set_hosting,
            commands::list_nearby,
            commands::list_saved_hosts,
            commands::forget_saved_host,
            commands::open_session,
            commands::session_target,
            commands::connect,
            commands::send_input,
            commands::set_quality,
            commands::select_monitor,
            commands::request_keyframe,
            commands::set_clipboard_sync,
            commands::disconnect,
            commands::send_file_to_host,
            commands::host_sessions,
            commands::end_host_session,
            commands::end_all_host_sessions,
            commands::set_host_session_permissions,
            commands::send_file_to_viewer,
            commands::answer_consent,
            commands::trusted_devices,
            commands::revoke_device,
            commands::audit_log,
            commands::ui_heartbeat,
            updates::check_for_update,
            updates::install_update,
        ])
        .run(tauri::generate_context!());

    if let Err(error) = result {
        tracing::error!(%error, "CrossDesk failed to start");
        std::process::exit(1);
    }
}
