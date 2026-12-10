//! Tauri commands: the only entry points the UI can call. Every input is validated here.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use cdrp_application::CancellationToken;
use cdrp_application::viewer::{ConnectRequest, ViewerCredentials, ViewerOutputs, ViewerSession};
use cdrp_domain::password_policy::validate_access_password;
use cdrp_domain::{DeviceName, InputEvent, PermissionSet, SessionId, VideoSettings};
use cdrp_security::PasswordVerifier;
use cdrp_storage::{SavedHost, open_outgoing_file};
use tauri::ipc::{Channel, InvokeResponseBody};
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_autostart::ManagerExt;
use zeroize::Zeroizing;

use crate::bridge::{UiVideoSink, UiViewerObserver};
use crate::dto::{
    AuditRecordDto, AuthMethodDto, ConnectDto, ConsentAnswerDto, HostSessionDto, InputDto,
    MonitorDto, NearbyDto, OverviewDto, PeerDto, PermissionsDto, QualityDto, SavedHostDto,
    SettingsDto, TrustedDeviceDto, ViewerEventDto, ViewerSessionDto, platform_name,
};
use crate::error::{CommandError, CommandResult};
use crate::network::reachable_addresses;
use crate::state::AppState;
use crate::tray;
use crate::watchdog::Watchdog;

const MIN_PORT: u16 = 1024;
const AUDIT_LIMIT_MAX: usize = 1000;

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[tauri::command]
pub fn get_overview(state: State<'_, AppState>) -> OverviewDto {
    let settings = state.settings();
    OverviewDto {
        device_id: state.fingerprint.device_id().to_string(),
        fingerprint: state.fingerprint.to_hex(),
        device_name: settings.device_name.clone(),
        platform: platform_name(),
        port: settings.port,
        addresses: reachable_addresses()
            .iter()
            .map(ToString::to_string)
            .collect(),
        hosting: state.is_hosting(),
        unattended_enabled: settings.unattended_password.is_some(),
        warning: state.host_warning.clone(),
    }
}

#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, AppState>) -> SettingsDto {
    let mut settings = SettingsDto::from_settings(&state.settings(), &state.downloads.get());
    // Show what the system will really do at sign-in, not only what was saved.
    if let Ok(enabled) = app.autolaunch().is_enabled() {
        settings.launch_at_startup = enabled;
    }
    settings
}

fn apply_launch_at_startup(app: &AppHandle, enabled: bool) -> CommandResult<()> {
    let autostart = app.autolaunch();
    if autostart.is_enabled().ok() == Some(enabled) {
        return Ok(());
    }
    let result = if enabled {
        autostart.enable()
    } else {
        autostart.disable()
    };
    result.map_err(|error| {
        CommandError::Failed(format!("Could not change starting at sign-in: {error}"))
    })
}

#[tauri::command]
pub fn save_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    settings: SettingsDto,
) -> CommandResult<()> {
    let name = DeviceName::new(&settings.device_name)
        .map_err(|e| CommandError::Invalid(format!("Device name: {e}")))?;
    if settings.port < MIN_PORT {
        return Err(CommandError::Invalid(format!(
            "Port must be between {MIN_PORT} and 65535."
        )));
    }
    let folder = PathBuf::from(settings.download_folder.trim());
    if !folder.is_absolute() {
        return Err(CommandError::Invalid(
            "Download folder must be a full path.".to_owned(),
        ));
    }

    apply_launch_at_startup(&app, settings.launch_at_startup)?;

    let mut updated = state.settings();
    let port_changed = updated.port != settings.port;
    updated.device_name = name.as_str().to_owned();
    updated.port = settings.port;
    updated.allow_attended = settings.allow_attended;
    updated.unattended_permissions = settings.unattended_permissions.into();
    updated.clipboard_enabled = settings.clipboard_enabled;
    updated.file_transfer_enabled = settings.file_transfer_enabled;
    updated.download_folder = Some(folder.clone());
    updated.launch_at_startup = settings.launch_at_startup;
    updated.sign_in_access = settings.sign_in_access && cfg!(target_os = "windows");
    state.store_settings(updated)?;
    state.downloads.set(folder);

    if port_changed && state.is_hosting() {
        state.stop_hosting();
        state.start_hosting()?;
    }
    tray::refresh(&app);
    Ok(())
}

#[tauri::command]
pub async fn set_unattended_password(
    state: State<'_, AppState>,
    password: String,
) -> CommandResult<()> {
    let password = Zeroizing::new(password);
    validate_access_password(&password).map_err(|e| CommandError::Invalid(e.to_string()))?;
    let verifier =
        tauri::async_runtime::spawn_blocking(move || PasswordVerifier::create(&password))
            .await
            .map_err(CommandError::failed)?
            .map_err(CommandError::failed)?;
    let mut settings = state.settings();
    settings.unattended_password = Some(verifier);
    state.store_settings(settings)
}

#[tauri::command]
pub fn clear_unattended_password(state: State<'_, AppState>) -> CommandResult<()> {
    let mut settings = state.settings();
    settings.unattended_password = None;
    state.store_settings(settings)
}

#[tauri::command]
pub fn set_hosting(app: AppHandle, state: State<'_, AppState>, enabled: bool) -> CommandResult<()> {
    let mut settings = state.settings();
    settings.hosting_enabled = enabled;
    state.store_settings(settings)?;
    let result = if enabled {
        state.start_hosting()
    } else {
        state.stop_hosting();
        Ok(())
    };
    tray::refresh(&app);
    result
}

#[tauri::command]
pub fn list_nearby(state: State<'_, AppState>) -> Vec<NearbyDto> {
    state
        .nearby
        .lock()
        .map(|devices| devices.values().map(NearbyDto::from).collect())
        .unwrap_or_default()
}

#[tauri::command]
pub fn list_saved_hosts(state: State<'_, AppState>) -> Vec<SavedHostDto> {
    state
        .saved_hosts
        .list()
        .iter()
        .map(SavedHostDto::from)
        .collect()
}

#[tauri::command]
pub fn forget_saved_host(state: State<'_, AppState>, fingerprint: String) -> CommandResult<()> {
    let fingerprint = fingerprint
        .parse()
        .map_err(|_| CommandError::Invalid("Unknown device.".to_owned()))?;
    state
        .saved_hosts
        .remove(&fingerprint)
        .map_err(CommandError::failed)
}

fn credentials(request: &ConnectDto) -> CommandResult<ViewerCredentials> {
    Ok(match request.method {
        AuthMethodDto::Attended => ViewerCredentials::Attended,
        AuthMethodDto::TrustedDevice => ViewerCredentials::TrustedDevice,
        AuthMethodDto::Password => {
            let password = request
                .password
                .clone()
                .filter(|p| !p.is_empty())
                .ok_or_else(|| CommandError::Invalid("Enter the password.".to_owned()))?;
            ViewerCredentials::Password(password)
        }
    })
}

/// Opens a new window for a remote session. The window connects by itself.
#[tauri::command]
pub async fn open_session(
    app: AppHandle,
    state: State<'_, AppState>,
    request: ConnectDto,
) -> CommandResult<()> {
    if request.address.trim().is_empty() {
        return Err(CommandError::Invalid(
            "Enter an address or a device ID.".to_owned(),
        ));
    }
    credentials(&request)?;
    state
        .session_windows
        .open(&app, request)
        .map_err(CommandError::failed)
}

/// The address the calling session window is connecting to.
#[tauri::command]
pub fn session_target(window: WebviewWindow, state: State<'_, AppState>) -> Option<String> {
    state.session_windows.pending_address(window.label())
}

/// Connects the calling session window to the device it was opened for.
#[tauri::command]
pub async fn connect(
    window: WebviewWindow,
    state: State<'_, AppState>,
    decode_in_core: bool,
    events: Channel<ViewerEventDto>,
    frames: Channel<InvokeResponseBody>,
) -> CommandResult<ViewerSessionDto> {
    let request = state
        .session_windows
        .take_pending(window.label())
        .ok_or_else(|| {
            CommandError::Invalid("This window has nothing to connect to.".to_owned())
        })?;
    // Registered before anything waits, so closing the window at any moment cancels.
    let cancel = state.session_windows.start_connecting(window.label());
    let outputs = ViewerOutputs {
        events: Arc::new(UiViewerObserver {
            events,
            sessions: Arc::clone(&state.viewer_sessions),
        }),
        video: Arc::new(UiVideoSink::new(frames, decode_in_core, &state.codec)),
    };
    let connected = connect_to(&state, &request, outputs, &cancel).await;
    state.session_windows.finish_connecting(window.label());
    let (session, address) = connected?;

    if request.remember {
        let host = session.host();
        let saved = SavedHost {
            name: host.name.as_str().to_owned(),
            address: address.to_string(),
            fingerprint: host.fingerprint,
            platform: host.platform,
            last_connected_unix: unix_now(),
        };
        if let Err(error) = state.saved_hosts.upsert(saved) {
            tracing::warn!(%error, "could not save host");
        }
    }

    let dto = ViewerSessionDto {
        session_id: session.session_id().to_string(),
        host: PeerDto::from(session.host()),
        monitors: session.monitors().iter().map(MonitorDto::from).collect(),
        permissions: session.permissions().into(),
        short_auth_code: session.short_auth_code().to_owned(),
    };
    if let Ok(mut sessions) = state.viewer_sessions.lock() {
        sessions.insert(dto.session_id.clone(), session);
    }
    state
        .session_windows
        .attach(window.label(), dto.session_id.clone());
    // The window may have been closed while we were connecting.
    if window
        .app_handle()
        .get_webview_window(window.label())
        .is_none()
    {
        state.session_windows.detach(window.label());
        state.disconnect_viewer(&dto.session_id);
        return Err(CommandError::NoSession);
    }
    Ok(dto)
}

/// Finds the device the window was opened for and connects to it, until `cancel` fires.
async fn connect_to(
    state: &AppState,
    request: &ConnectDto,
    outputs: ViewerOutputs,
    cancel: &CancellationToken,
) -> CommandResult<(ViewerSession, SocketAddr)> {
    let target = state.resolve_target(request.address.trim());
    let address = cdrp_transport::resolve_address(&target, state.settings().port)
        .await
        .map_err(|e| CommandError::Invalid(e.to_string()))?;
    let expected_host = state
        .saved_hosts
        .list()
        .into_iter()
        .find(|host| host.address == address.to_string())
        .map(|host| host.fingerprint);
    let connect_request = ConnectRequest {
        address,
        expected_host,
        credentials: credentials(request)?,
        requested_permissions: PermissionSet::all(),
    };
    let session = state
        .viewer
        .connect(connect_request, outputs, cancel)
        .await
        .map_err(CommandError::failed)?;
    Ok((session, address))
}

fn viewer_session(state: &AppState, session_id: &str) -> CommandResult<ViewerSession> {
    state
        .viewer_sessions
        .lock()
        .ok()
        .and_then(|sessions| sessions.get(session_id).cloned())
        .ok_or(CommandError::NoSession)
}

#[tauri::command]
pub fn send_input(
    state: State<'_, AppState>,
    session_id: String,
    input: InputDto,
) -> CommandResult<()> {
    let event = InputEvent::try_from(input)?;
    viewer_session(&state, &session_id)?.send_input(event);
    Ok(())
}

#[tauri::command]
pub fn set_quality(
    state: State<'_, AppState>,
    session_id: String,
    quality: QualityDto,
) -> CommandResult<()> {
    viewer_session(&state, &session_id)?.set_quality(VideoSettings::from(quality));
    Ok(())
}

#[tauri::command]
pub fn select_monitor(
    state: State<'_, AppState>,
    session_id: String,
    monitor_id: u32,
) -> CommandResult<()> {
    viewer_session(&state, &session_id)?.select_monitor(monitor_id);
    Ok(())
}

#[tauri::command]
pub fn request_keyframe(state: State<'_, AppState>, session_id: String) -> CommandResult<()> {
    viewer_session(&state, &session_id)?.request_keyframe();
    Ok(())
}

#[tauri::command]
pub fn set_clipboard_sync(
    state: State<'_, AppState>,
    session_id: String,
    enabled: bool,
) -> CommandResult<()> {
    viewer_session(&state, &session_id)?.set_clipboard_sync(enabled);
    Ok(())
}

#[tauri::command]
pub fn disconnect(state: State<'_, AppState>, session_id: String) -> CommandResult<()> {
    state
        .disconnect_viewer(&session_id)
        .then_some(())
        .ok_or(CommandError::NoSession)
}

/// Pages call this every second; see [`Watchdog`].
#[tauri::command]
pub fn ui_heartbeat(window: WebviewWindow, watchdog: State<'_, std::sync::Arc<Watchdog>>) {
    watchdog.beat(&window);
}

async fn outgoing(path: &str) -> CommandResult<cdrp_application::ports::OutgoingFile> {
    open_outgoing_file(Path::new(path))
        .await
        .map_err(|e| CommandError::Invalid(format!("Cannot open the file: {e}")))
}

#[tauri::command]
pub async fn send_file_to_host(
    state: State<'_, AppState>,
    session_id: String,
    path: String,
) -> CommandResult<()> {
    let session = viewer_session(&state, &session_id)?;
    let file = outgoing(&path).await?;
    session.send_file(file).await.map_err(CommandError::failed)
}

fn parse_session_id(value: &str) -> CommandResult<SessionId> {
    uuid::Uuid::parse_str(value)
        .map(SessionId::from_uuid)
        .map_err(|_| CommandError::NoSession)
}

#[tauri::command]
pub fn host_sessions(state: State<'_, AppState>) -> Vec<HostSessionDto> {
    state
        .host
        .sessions()
        .iter()
        .map(HostSessionDto::from)
        .collect()
}

#[tauri::command]
pub fn end_host_session(state: State<'_, AppState>, session_id: String) -> CommandResult<()> {
    let id = parse_session_id(&session_id)?;
    state
        .host
        .end_session(&id)
        .then_some(())
        .ok_or(CommandError::NoSession)
}

#[tauri::command]
pub fn end_all_host_sessions(state: State<'_, AppState>) {
    state.host.end_all_sessions();
}

#[tauri::command]
pub fn set_host_session_permissions(
    state: State<'_, AppState>,
    session_id: String,
    permissions: PermissionsDto,
) -> CommandResult<()> {
    let id = parse_session_id(&session_id)?;
    state
        .host
        .set_session_permissions(&id, permissions.into())
        .then_some(())
        .ok_or(CommandError::NoSession)
}

#[tauri::command]
pub async fn send_file_to_viewer(
    state: State<'_, AppState>,
    session_id: String,
    path: String,
) -> CommandResult<()> {
    let id = parse_session_id(&session_id)?;
    let file = outgoing(&path).await?;
    state
        .host
        .send_file(&id, file)
        .await
        .map_err(CommandError::failed)
}

#[tauri::command]
pub fn answer_consent(
    state: State<'_, AppState>,
    request_id: String,
    answer: ConsentAnswerDto,
) -> CommandResult<()> {
    state
        .consent
        .answer(&request_id, answer)
        .then_some(())
        .ok_or_else(|| CommandError::Invalid("This request has expired.".to_owned()))
}

#[tauri::command]
pub fn trusted_devices(state: State<'_, AppState>) -> Vec<TrustedDeviceDto> {
    state
        .host
        .trusted_devices()
        .iter()
        .map(TrustedDeviceDto::from)
        .collect()
}

#[tauri::command]
pub fn revoke_device(state: State<'_, AppState>, fingerprint: String) -> CommandResult<()> {
    let fingerprint = fingerprint
        .parse()
        .map_err(|_| CommandError::Invalid("Unknown device.".to_owned()))?;
    state
        .host
        .revoke_device(&fingerprint)
        .map_err(CommandError::failed)?;
    state.refresh_sign_in_access();
    Ok(())
}

#[tauri::command]
pub fn audit_log(state: State<'_, AppState>, limit: usize) -> Vec<AuditRecordDto> {
    state
        .audit
        .recent(limit.min(AUDIT_LIMIT_MAX))
        .into_iter()
        .map(AuditRecordDto::from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_is_required_for_password_login() {
        let request: ConnectDto = serde_json::from_str(
            r#"{"address":"a","method":"password","password":"","remember":false}"#,
        )
        .unwrap();
        assert!(credentials(&request).is_err());
    }
}
