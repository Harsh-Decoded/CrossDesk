//! CrossDesk desktop app (Windows and Linux).

mod commands;
mod error;
mod goodbyes;
mod input;
mod listeners;
mod network;
#[cfg(test)]
mod samples;
mod session_view;
mod sign_in_service;
mod start;
mod state;
#[cfg(test)]
mod test_devices;
mod tray;
mod tray_icon;
mod updates;
mod watchdog;
mod windows;

use std::path::Path;

use cdrp_media::CodecLibrary;
use tauri::{AppHandle, Manager, RunEvent, Window, WindowEvent};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::filter::Directive;

use crate::commands::{main_window, session_window};
use crate::state::AppState;
use crate::updates::Updates;
use crate::watchdog::Watchdog;
use crate::windows::{MAIN_WINDOW, reveal_main_window};

/// Added by the system when the app starts at sign-in.
const STARTED_AT_SIGN_IN_ARG: &str = "--minimized";
/// `crossdesk-desktop --fetch-codec <folder>`: run by the installers.
const FETCH_CODEC_ARG: &str = "--fetch-codec";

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

fn setup(app: &AppHandle) -> tauri::Result<()> {
    let presenter = start::presenter();
    let company = presenter.brand().name.clone();
    app.manage(presenter.clone());
    app.manage(Watchdog::start(app.clone()));
    app.manage(Updates::default());

    let (changes, receiver) = listeners::changes();
    let started_at_sign_in = std::env::args().any(|arg| arg == STARTED_AT_SIGN_IN_ARG);
    let is_open = match AppState::open(app, presenter.clone(), changes.clone()) {
        Ok(state) => {
            app.manage(state);
            tray::setup(app)?;
            listeners::show_changes(app.clone(), receiver);
            updates::look_every_day(app.clone(), changes);
            if cfg!(target_os = "windows") {
                state::wait_for_port(app);
            }
            true
        }
        // The window opens and says so.
        Err(error) => {
            tracing::error!(error, "the app could not start");
            false
        }
    };

    if let Some(window) = app.get_webview_window(MAIN_WINDOW) {
        window.set_title(&company)?;
        if is_open && started_at_sign_in {
            listeners::show_notice(app, &presenter.running_notice());
        } else {
            window.show()?;
        }
    }
    Ok(())
}

fn on_window_event(window: &Window, event: &WindowEvent) {
    let app = window.app_handle();
    // Not there if the app could not start. Then closing its window ends it.
    let state = app.try_state::<AppState>();
    match event {
        // Others can still connect while the main window is closed. The tray opens it again.
        WindowEvent::CloseRequested { api, .. }
            if window.label() == MAIN_WINDOW && state.is_some() =>
        {
            api.prevent_close();
            let _ = window.hide();
        }
        WindowEvent::Focused(is_focused) => {
            if let Some(state) = state {
                state.windows.focused(window.label(), *is_focused);
            }
        }
        WindowEvent::Destroyed => {
            app.state::<std::sync::Arc<Watchdog>>()
                .forget(window.label());
            if let Some(state) = state {
                state.windows.close(window.label());
            }
        }
        _ => {}
    }
}

/// `Exit` comes for every way to end the app, except for an update on Windows: see `updates.rs`.
fn on_run_event(app: &AppHandle, event: RunEvent) {
    if let RunEvent::Exit = event
        && let Some(state) = app.try_state::<AppState>()
    {
        state.quit();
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

fn log_filter() -> EnvFilter {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into());
    // In more detail, the file system for copied files writes down their names.
    match "fuser=info".parse::<Directive>() {
        Ok(without_names) => filter.add_directive(without_names),
        Err(_) => filter,
    }
}

pub fn run() {
    #[cfg(target_os = "linux")]
    apply_wayland_workarounds();

    tracing_subscriber::fmt()
        .with_env_filter(log_filter())
        .init();

    let args: Vec<String> = std::env::args().collect();
    if let Some(position) = args.iter().position(|arg| arg == FETCH_CODEC_ARG) {
        let folder = args.get(position + 1).map(Path::new);
        fetch_codec(folder.unwrap_or_else(|| Path::new("codecs")));
    }

    let app = tauri::Builder::default()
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
        .setup(|app| Ok(setup(app.handle())?))
        .on_window_event(on_window_event)
        .invoke_handler(tauri::generate_handler![
            start::get_start,
            start::get_font,
            commands::ui_heartbeat,
            commands::show_file,
            commands::close_file,
            main_window::get_overview,
            main_window::open_session,
            main_window::forget_device,
            main_window::make_ask,
            main_window::answer_ask,
            main_window::allow_person,
            main_window::end_person,
            main_window::end_everyone,
            main_window::send_file_to_person,
            main_window::stop_file,
            main_window::check_password,
            main_window::set_access,
            main_window::change_setting,
            main_window::open_privacy,
            session_window::session_target,
            session_window::connect,
            session_window::disconnect,
            session_window::send_input,
            session_window::press_keys,
            session_window::set_quality,
            session_window::select_screen,
            session_window::show_pointer,
            session_window::request_keyframe,
            session_window::share_clipboard,
            session_window::hear_sound,
            session_window::send_file_to_device,
            session_window::stop_session_file,
            updates::check_for_update,
            updates::install_update,
        ])
        .build(tauri::generate_context!());

    match app {
        Ok(app) => app.run(on_run_event),
        Err(error) => {
            tracing::error!(%error, "the app failed to start");
            std::process::exit(1);
        }
    }
}
