//! Builds every part of the app once and connects them.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use cdrp_app::{App, AppConfig, FileClipboard, HostPorts};
use cdrp_platform::{CodecLibrary, PlatformConfig};
use cdrp_presentation::Presenter;
use cdrp_storage::AppPaths;
use tauri::{AppHandle, Manager};

use crate::listeners::{Changes, UiHostScreen, UiListener};
use crate::sign_in_service::sign_in_service;
use crate::windows::SessionWindows;

/// Set to `1` to share a synthetic test pattern instead of the real screen.
const TEST_PATTERN_ENV: &str = "CROSSDESK_TEST_PATTERN";
/// How often and how long to wait for the port. See [`AppState::resume_sharing`].
const PORT_ATTEMPTS: u32 = 5;
const PORT_WAIT: Duration = Duration::from_secs(1);

#[derive(Debug)]
pub struct AppState {
    pub app: App,
    pub codec: CodecLibrary,
    pub windows: SessionWindows,
}

impl AppState {
    pub fn open(
        handle: &AppHandle,
        presenter: Arc<Presenter>,
        changes: Changes,
    ) -> Result<Self, String> {
        let paths = AppPaths::for_current_user(&presenter.brand().name)
            .ok_or("the data folder of this user was not found")?;
        let codec = CodecLibrary::cisco(
            &paths.data_dir.join("codecs"),
            installed_codec_folder().as_deref(),
        );
        prepare_codec(codec.clone());
        let platform = cdrp_platform::host_adapters(&PlatformConfig {
            data_dir: paths.data_dir.clone(),
            test_pattern: std::env::var(TEST_PATTERN_ENV).is_ok_and(|value| value == "1"),
            codec: codec.clone(),
        });
        let runtime = tauri::async_runtime::handle().inner().clone();

        let app = App::open(AppConfig {
            paths,
            presenter,
            clipboard: platform.clipboard,
            file_clipboard: cdrp_platform::file_clipboard(runtime.clone())
                .map_or(FileClipboard::None, FileClipboard::System),
            downloads: None,
            sound_player: cdrp_platform::sound_player(),
            device_name: None,
            sign_in_service: sign_in_service(),
            listener: Arc::new(UiListener::new(handle.clone(), changes)),
            runtime,
        })
        .map_err(|error| error.to_string())?;

        if let Some(reason) = platform.warning {
            tracing::warn!(reason, "this screen cannot be shared");
            app.cannot_share();
        } else {
            app.share_with(HostPorts {
                video: platform.video,
                input: platform.input,
                sound: platform.sound,
                screen: Arc::new(UiHostScreen::new(handle.clone())),
            });
            app.resume_sharing();
        }
        app.browse();
        Ok(Self {
            app,
            codec,
            windows: SessionWindows::default(),
        })
    }

    /// Ends every session, in both directions, and returns when the other devices know it. Every
    /// way to end the app leads here. It takes a moment, and a second or two when nobody answers.
    pub fn quit(&self) {
        self.windows.quit();
        self.app.quit();
    }
}

/// At sign-in on Windows the sign-in screen host may hold the port a moment longer, while it ends
/// its sessions (ADR-013). So the port is tried again for a few seconds.
pub fn wait_for_port(handle: &AppHandle) {
    let handle = handle.clone();
    std::thread::spawn(move || {
        let state = handle.state::<AppState>();
        for _ in 1..PORT_ATTEMPTS {
            if state.app.is_reachable() {
                return;
            }
            std::thread::sleep(PORT_WAIT);
            state.app.resume_sharing();
        }
    });
}

/// Where the installer puts Cisco's H.264 library (see the NSIS, MSI and deb scripts).
fn installed_codec_folder() -> Option<PathBuf> {
    if cfg!(target_os = "windows") {
        let exe = std::env::current_exe().ok()?;
        Some(exe.parent()?.join("codecs"))
    } else {
        Some(PathBuf::from("/var/lib/crossdesk/codecs"))
    }
}

/// Makes sure Cisco's H.264 library is there, in the background, if the installer could not.
fn prepare_codec(codec: CodecLibrary) {
    std::thread::spawn(move || {
        if let Err(error) = codec.ensure_ready() {
            tracing::warn!(%error, "video codec not ready yet; will retry when sharing starts");
        }
    });
}
