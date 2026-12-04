//! CrossDesk desktop app (Windows and Linux).

mod bridge;
mod commands;
mod dto;
mod error;
mod state;
mod updates;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, WindowEvent};

use crate::bridge::reveal_main_window;
use crate::state::AppState;

/// Set to `1` to share a synthetic test pattern instead of the real screen.
const TEST_PATTERN_ENV: &str = "CROSSDESK_TEST_PATTERN";

fn setup_tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "Open CrossDesk", true, None::<&str>)?;
    let end = MenuItem::with_id(app, "end", "End all remote sessions", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&open, &end, &quit])?;
    let mut tray = TrayIconBuilder::with_id("main")
        .tooltip("CrossDesk")
        .menu(&menu)
        .on_menu_event(|app, event| match event.id.as_ref() {
            "open" => reveal_main_window(app),
            "end" => app.state::<AppState>().host.end_all_sessions(),
            "quit" => {
                app.state::<AppState>().stop_hosting();
                app.exit(0);
            }
            _ => {}
        });
    if let Some(icon) = app.default_window_icon() {
        tray = tray.icon(icon.clone());
    }
    tray.build(app)?;
    Ok(())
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

    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            reveal_main_window(app);
        }))
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            Some(vec!["--minimized"]),
        ))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .setup(|app| {
            let test_pattern = std::env::var(TEST_PATTERN_ENV).is_ok_and(|v| v == "1");
            let state = AppState::initialize(app.handle(), test_pattern)?;
            if state.settings().hosting_enabled
                && let Err(error) = state.start_hosting()
            {
                tracing::warn!(%error, "hosting did not start");
            }
            app.manage(state);
            setup_tray(app.handle())?;
            if std::env::args().any(|arg| arg == "--minimized")
                && let Some(window) = app.get_webview_window("main")
            {
                window.hide()?;
            }
            Ok(())
        })
        .on_window_event(|window, event| {
            // Closing the window keeps CrossDesk reachable from the tray.
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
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
            updates::check_for_update,
            updates::install_update,
        ])
        .run(tauri::generate_context!());

    if let Err(error) = result {
        tracing::error!(%error, "CrossDesk failed to start");
        std::process::exit(1);
    }
}
