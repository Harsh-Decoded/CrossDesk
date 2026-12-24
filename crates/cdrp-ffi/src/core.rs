//! `CrossDeskCore`: the one object a mobile app keeps while it runs. Composition root for mobile.

use std::net::IpAddr;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cdrp_app::{Answer, App, AppConfig, Change, FileClipboard, HostPorts, NewPassword, Overview};
use cdrp_application::ports::{ClipboardPort, DownloadStore, SoundPlayer};
use cdrp_discovery::DiscoveryEvent;
use cdrp_presentation::{Access, FileRow, Note, Right, Rights, Theme};
use cdrp_storage::{AppPaths, hand_over_received_files, move_received_files};
use tokio::runtime::Runtime;
use zeroize::Zeroizing;

use crate::appearance::Appearance;
use crate::callbacks::{
    AppListener, ClipboardBridge, ForeignClipboard, ForeignHostScreen, ForeignInput,
    ForeignListener, ForeignSessionScreen, FrameSourceFactory, HostScreen, InputSink,
    SessionScreen,
};
use crate::ensure_platform_thread;
use crate::error::FfiError;
use crate::files::{DownloadPlace, ForeignDownloads};
use crate::shared_screen::SharedScreen;
use crate::sound::{PhonePlayer, PhoneRecorder, SoundOutput, SoundSource};
use crate::types::{Announcement, Found};
use crate::viewer::{Connection, RemoteSession, Viewing};

#[derive(uniffi::Object)]
pub struct CrossDeskCore {
    // Dropped before the runtime, because its connections run there.
    app: App,
    viewing: Viewing,
    runtime: Runtime,
}

impl std::fmt::Debug for CrossDeskCore {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CrossDeskCore")
            .field("app", &self.app)
            .finish_non_exhaustive()
    }
}

#[uniffi::export]
impl CrossDeskCore {
    /// Opens (or creates) everything this phone keeps in `data_dir`. If that fails, the message
    /// is the one of `Appearance.cannotStart`, and the reason is in the log.
    ///
    /// Received files go into `data_dir` too, unless `download_place` names a place where the
    /// person finds them. Files that are already in `data_dir` move there.
    ///
    /// Without a `sound_output`, other devices are never heard.
    #[uniffi::constructor(default(download_place = None))]
    pub fn new(
        data_dir: String,
        device_name: String,
        clipboard: Option<Arc<dyn ClipboardBridge>>,
        sound_output: Option<Arc<dyn SoundOutput>>,
        appearance: Arc<Appearance>,
        listener: Arc<dyn AppListener>,
        download_place: Option<DownloadPlace>,
    ) -> Result<Arc<Self>, FfiError> {
        let cannot_start = || FfiError::Failed(appearance.cannot_start());
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .inspect_err(|error| tracing::warn!(%error, "no threads for the core"))
            .map_err(|_| cannot_start())?;
        let (folder, downloads) = match download_place {
            Some(DownloadPlace::Folder { path }) => (Some(path), None),
            Some(DownloadPlace::Phone { downloads }) => (None, Some(downloads)),
            None => (None, None),
        };
        let paths = app_paths(&data_dir, folder);
        let downloads = downloads
            .map(|downloads| Arc::new(ForeignDownloads(downloads)) as Arc<dyn DownloadStore>);
        if let Some(downloads) = downloads.clone() {
            let old = paths.default_downloads.clone();
            runtime.spawn(async move { hand_over_received_files(&old, downloads.as_ref()).await });
        }
        let app = App::open(AppConfig {
            paths,
            presenter: appearance.presenter(),
            clipboard: clipboard
                .map(|clipboard| Arc::new(ForeignClipboard(clipboard)) as Arc<dyn ClipboardPort>),
            file_clipboard: FileClipboard::Phone,
            downloads,
            sound_player: sound_output
                .map(|output| Arc::new(PhonePlayer::new(output)) as Arc<dyn SoundPlayer>),
            device_name: Some(device_name),
            sign_in_service: None,
            listener: Arc::new(ForeignListener {
                listener,
                core: runtime.handle().clone(),
            }),
            runtime: runtime.handle().clone(),
        })
        .map_err(|_| cannot_start())?;
        Ok(Arc::new(Self {
            app,
            viewing: Viewing::default(),
            runtime,
        }))
    }

    /// Everything the pages show. `addresses` are the ones of this phone, the best one first,
    /// as the system writes them; what is not an IP address is left out.
    pub fn overview(&self, addresses: Vec<String>) -> Overview {
        let addresses: Vec<IpAddr> = addresses
            .iter()
            .filter_map(|address| address.parse().ok())
            .collect();
        self.app.overview(&addresses)
    }

    // ------------------------------------------------------------ other devices

    /// Looks for devices on the network until [`Self::stop_browsing`] was called as often as this
    /// (Android). Then no device counts as near any more.
    pub fn browse(&self) {
        self.app.browse();
    }

    pub fn stop_browsing(&self) {
        self.app.stop_browsing();
    }

    /// The phone itself saw a device (iOS, which does not let apps look on their own).
    pub fn found(&self, announcement: Announcement) {
        self.app
            .report_nearby(DiscoveryEvent::Found(announcement.into()));
    }

    pub fn lost(&self, instance: String) {
        self.app.report_nearby(DiscoveryEvent::Lost { instance });
    }

    /// Finds the device for a typed ID, name or address.
    pub fn find(&self, text: String) -> Result<Found, FfiError> {
        Ok(self.app.find(&text)?.into())
    }

    /// Takes the device out of the saved ones. While it is near, it is still listed.
    pub fn forget(&self, device_id: String) -> Result<(), FfiError> {
        Ok(self.app.forget(&device_id)?)
    }

    /// The device is no longer let in without asking. Ends its sessions.
    pub fn make_ask(&self, device_id: String) -> Result<(), FfiError> {
        Ok(self.app.make_ask(&device_id)?)
    }

    // ------------------------------------------------------------ this phone at another device

    /// What to show while [`Self::connect`] is running.
    pub fn connecting_note(&self, target: String) -> Note {
        self.app.connecting_note(&target)
    }

    /// Connects to a device: `target` is the ID of a listed one, or an address. Without a
    /// password, the person there is asked. Blocks until the session starts or fails; call it
    /// from a background thread.
    ///
    /// One connection at a time: this first ends the connection being made and the session
    /// being shown. A connection that is replaced, or stopped with [`Self::disconnect`], ends
    /// as `Cancelled` and tells its screen nothing more.
    pub fn connect(
        &self,
        target: String,
        password: Option<String>,
        screen: Arc<dyn SessionScreen>,
    ) -> Result<Connection, FfiError> {
        let password = password
            .map(Zeroizing::new)
            .filter(|password| !password.is_empty());
        // Refuse before ending the session being shown.
        ensure_platform_thread()?;
        let attempt = self.viewing.begin();
        let screen = Arc::new(ForeignSessionScreen(screen));
        let connecting = self.app.connect(&target, password, screen, &attempt);
        let result = self
            .runtime
            .block_on(connecting)
            .map(|connected| RemoteSession::new(connected, self.runtime.handle().clone()));
        Ok(self.viewing.finish(&attempt, result))
    }

    /// Ends the connection being made, or the session being shown. The other device closes any
    /// question it still shows ("Allow?", "Share screen?"), and the screen hears nothing more.
    pub fn disconnect(&self) {
        self.viewing.stop();
    }

    /// Shows the mouse pointer of the other computer in this session, or hides it. Later sessions
    /// start with the same choice.
    pub fn show_pointer(&self, session: Arc<RemoteSession>, shown: bool) {
        self.app.show_pointer(session.connection(), shown);
    }

    /// Whether the app is on the screen. While it is not, the phone does not play the sound of the
    /// other device. The switch "Sound" stays as it is.
    pub fn set_visible(&self, visible: bool) {
        self.viewing.set_visible(visible);
    }

    // ------------------------------------------------------------ settings

    /// Lets others hear what this phone plays (Android), as far as each of them may.
    pub fn share_sound(&self, on: bool) -> Result<(), FfiError> {
        Ok(self.app.change(Change::ShareSound(on))?)
    }

    pub fn share_clipboard(&self, on: bool) -> Result<(), FfiError> {
        Ok(self.app.change(Change::ShareClipboard(on))?)
    }

    pub fn share_files(&self, on: bool) -> Result<(), FfiError> {
        Ok(self.app.change(Change::ShareFiles(on))?)
    }

    /// `text` is the port as it was typed.
    pub fn use_port(&self, text: String) -> Result<(), FfiError> {
        Ok(self.app.change(Change::Port(text))?)
    }

    pub fn use_theme(&self, theme: Theme) -> Result<(), FfiError> {
        Ok(self.app.change(Change::Theme(theme))?)
    }

    // ------------------------------------------------------------ others at this phone (Android)

    /// Hands in what is needed to share this screen. Nobody can connect before
    /// [`Self::set_access`]. This ends what was shared before.
    pub fn share_with(
        &self,
        video: Arc<dyn FrameSourceFactory>,
        input: Arc<dyn InputSink>,
        sound: Arc<dyn SoundSource>,
        screen: Arc<dyn HostScreen>,
    ) {
        self.app.share_with(HostPorts {
            video: Arc::new(SharedScreen::new(video)),
            input: Arc::new(ForeignInput(input)),
            sound: Some(Arc::new(PhoneRecorder(sound))),
            screen: Arc::new(ForeignHostScreen(screen)),
        });
    }

    /// Chooses who can connect. With a new password, `rights` are what people who have it may
    /// do; without one they are not used. Slow with a password, on purpose: call it from a
    /// background thread.
    pub fn set_access(
        &self,
        access: Access,
        password: Option<String>,
        rights: Rights,
    ) -> Result<(), FfiError> {
        let password = password.map(|password| NewPassword {
            password: Zeroizing::new(password),
            rights,
        });
        ensure_platform_thread()?;
        Ok(self.app.set_access(access, password)?)
    }

    /// Nobody can connect any more, until [`Self::share_with`]. The settings stay as they are.
    pub fn stop_sharing(&self) {
        self.app.stop_sharing();
    }

    pub fn is_reachable(&self) -> bool {
        self.app.is_reachable()
    }

    /// Whether others can really tap and type here now: Android decides that in its Accessibility
    /// settings. The rights of the people stay as they are, only what the pages and the lasting
    /// notice say changes.
    pub fn set_can_be_controlled(&self, can: bool) {
        self.app.set_can_be_controlled(can);
    }

    /// Answers an `Ask`. Too late, nothing happens: the other device was already told.
    pub fn answer(&self, ask_id: String, answer: Answer) {
        self.app.answer(&ask_id, answer);
    }

    pub fn end_person(&self, session_id: String) -> Result<(), FfiError> {
        Ok(self.app.end_person(&session_id)?)
    }

    pub fn end_everyone(&self) {
        self.app.end_everyone();
    }

    /// Turns one right of a connected person on or off, at once and only for this session. The
    /// other rights stay as they are.
    pub fn allow(&self, session_id: String, right: Right, on: bool) -> Result<(), FfiError> {
        Ok(self.app.allow(&session_id, right, on)?)
    }

    /// Stops a file to or from a person who is connected to this phone. For a file of the
    /// session this phone is shown, there is `RemoteSession.stopFile`.
    pub fn stop_file(&self, file_id: String) {
        self.app.stop_file(&file_id);
    }

    /// The lines about files of one session, for a page that opens. Later ones come as news.
    pub fn files_of(&self, session_id: String) -> Vec<FileRow> {
        self.app.files_of(&session_id)
    }

    /// Takes the line of a file that is no longer on its way off the screen. Chosen files that
    /// nobody pasted yet can then not be pasted any more.
    pub fn close_file(&self, file_id: String) {
        let session = self.viewing.session();
        if !session.is_some_and(|session| session.close_file(&file_id)) {
            self.app.close_file(&file_id);
        }
    }
}

fn app_paths(data_dir: &str, download_folder: Option<String>) -> AppPaths {
    let paths = AppPaths::in_folder(Path::new(data_dir));
    let Some(folder) = download_folder.map(PathBuf::from) else {
        return paths;
    };
    move_received_files(&paths.default_downloads, &folder);
    AppPaths {
        default_downloads: folder,
        ..paths
    }
}
