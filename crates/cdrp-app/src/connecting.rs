//! This device sees and controls another one.

use std::net::SocketAddr;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use cdrp_application::CancellationToken;
use cdrp_application::ports::{TransportError, VideoSink, ViewerEvent, ViewerObserver};
use cdrp_application::viewer::{
    ConnectError, ConnectRequest, ViewerCredentials, ViewerOutputs, ViewerSession,
};
use cdrp_domain::{CloseReason, DeviceFingerprint, PermissionSet, SessionId};
use cdrp_presentation::{Note, NoteKind, Presenter, RemoteScreen, Rights, Side, Target};
use cdrp_storage::{AppSettings, SavedHost};
use cdrp_transport::resolve_addresses;
use serde::Serialize;
use zeroize::Zeroizing;

use crate::App;
use crate::files::Files;
use crate::phone::{PhoneClipboard, SessionFiles};

/// What happens in a session, for the window or page that shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum SessionNews {
    /// Someone at the other device is being asked.
    Waiting(Note),
    /// The person there changed what may be done.
    Rights(Rights),
    /// Text came from the clipboard of the other device.
    ClipboardReceived,
    /// Why nothing of the other device is heard, although it is on. Nothing if it can be heard.
    NoSound(Option<String>),
    Ended(Note),
}

/// Shows one session: its picture and its news.
pub trait SessionScreen: VideoSink {
    fn on_news(&self, news: SessionNews);
}

/// A session that just started.
#[derive(Debug)]
pub struct Connected {
    pub session: ViewerSession,
    pub remote: RemoteScreen,
    /// Only on phones: files that are copied and pasted with buttons.
    pub files: Option<SessionFiles>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum ConnectFailure {
    /// The person at this device, or a newer attempt, stopped it.
    Cancelled,
    /// Boxed because it is much larger than the other case.
    Note(Box<Note>),
}

/// The device to connect to.
struct Destination {
    name: String,
    address: String,
    /// Whoever answers must prove to be this device.
    fingerprint: Option<DeviceFingerprint>,
}

impl App {
    /// What to show while [`Self::connect`] is running.
    pub fn connecting_note(&self, target: &str) -> Note {
        let name = self.destination(target).name;
        self.presenter.note(NoteKind::Connecting, &name, None)
    }

    /// Connects to a device: `target` is the ID of a listed one, or an address.
    ///
    /// Without a password, the person there is asked, unless this device may come in without
    /// asking. After `cancel` fires, `screen` hears nothing more, also not from a session that
    /// started.
    pub async fn connect(
        &self,
        target: &str,
        password: Option<Zeroizing<String>>,
        screen: Arc<dyn SessionScreen>,
        cancel: &CancellationToken,
    ) -> Result<Connected, ConnectFailure> {
        if !self.presenter.brand().purpose.can_connect() {
            return Err(ConnectFailure::Cancelled);
        }
        let mut destination = self.destination(target);
        let typed_password = password.is_some();
        let is_known = destination.fingerprint.is_some();
        let found = self.locate(&mut destination, cancel).await;
        let phone = self.phone_clipboard();
        let reporter = Arc::new(Reporter {
            presenter: Arc::clone(&self.presenter),
            files: Arc::clone(&self.files),
            phone: phone.clone(),
            screen,
            cancel: cancel.clone(),
            device: Mutex::new(destination.name.clone()),
            started: Mutex::default(),
            has_password: AtomicBool::new(true),
        });
        let credentials = password.map_or(ViewerCredentials::Attended, ViewerCredentials::Password);
        let result = match found {
            Ok(address) => {
                let request = ConnectRequest {
                    address,
                    expected_host: destination.fingerprint,
                    credentials,
                    requested_permissions: PermissionSet::all(),
                };
                self.try_connect(request, Arc::clone(&reporter), cancel)
                    .await
            }
            Err(error) => Err(error),
        };
        match result {
            Ok(session) => {
                let shows_pointer = self.settings().show_other_pointer;
                session.show_pointer(shows_pointer);
                Ok(Connected {
                    remote: self.presenter.session(
                        session.host(),
                        session.monitors(),
                        session.permissions(),
                        session.can_hide_pointer().then_some(shows_pointer),
                    ),
                    files: phone.map(|phone| SessionFiles::new(session.clone(), phone)),
                    session,
                })
            }
            Err(error) => {
                tracing::info!(%error, "could not connect");
                Err(match NoteKind::of_connect_error(&error, typed_password) {
                    None => ConnectFailure::Cancelled,
                    Some(kind) => {
                        let mut note = reporter.refused(kind);
                        // Behind a typed address, the screen does not know what to forget.
                        note.can_forget &= is_known;
                        ConnectFailure::Note(Box::new(note))
                    }
                })
            }
        }
    }

    /// Shows the mouse pointer of the other computer in this session, or hides it. Later sessions
    /// start with the same choice. Never waits: it is saved in the background.
    pub fn show_pointer(&self, session: &ViewerSession, shown: bool) {
        session.show_pointer(shown);
        let settings = Arc::clone(&self.settings);
        let session = session.clone();
        self.runtime.spawn_blocking(move || {
            let _changing = settings.changing();
            let saved = settings.save(AppSettings {
                // Not `shown`, because a later choice can be saved before this one.
                show_other_pointer: session.shows_pointer(),
                ..settings.now()
            });
            if let Err(error) = saved {
                tracing::warn!(%error, "the choice of the mouse pointer is not remembered");
            }
        });
    }

    /// The address to connect to.
    ///
    /// A typed address or host name can lead to where a saved device was. Then it must be that
    /// device, or the person has to know.
    async fn locate(
        &self,
        destination: &mut Destination,
        cancel: &CancellationToken,
    ) -> Result<SocketAddr, ConnectError> {
        let addresses = tokio::select! {
            found = resolve_addresses(&destination.address, self.settings().port) => found,
            () = cancel.cancelled() => return Err(ConnectError::Cancelled),
        };
        if destination.fingerprint.is_none() {
            let book = self.device_book();
            for address in &addresses {
                if let Some(device) = book.saved_at(&address.to_string()) {
                    destination.name = device.name.clone();
                    destination.fingerprint = Some(device.fingerprint);
                    return Ok(*address);
                }
            }
        }
        let nobody =
            || TransportError::Connect(format!("nobody is called {}", destination.address));
        Ok(*addresses.first().ok_or_else(nobody)?)
    }

    async fn try_connect(
        &self,
        request: ConnectRequest,
        reporter: Arc<Reporter>,
        cancel: &CancellationToken,
    ) -> Result<ViewerSession, ConnectError> {
        let address = request.address;
        let viewer = match &reporter.phone {
            Some(phone) => self
                .viewer
                .with_clipboards(Some(phone.clone()), Some(phone.ports())),
            None => self.viewer.clone(),
        };
        let outputs = ViewerOutputs {
            events: reporter.clone(),
            video: reporter,
        };
        let session = viewer.connect(request, outputs, cancel).await?;
        let host = session.host();
        let saved = self.saved.upsert(SavedHost {
            name: host.name.to_string(),
            address: address.to_string(),
            fingerprint: host.fingerprint,
            platform: host.platform,
            last_connected_unix: unix_now(),
        });
        if let Err(error) = saved {
            tracing::warn!(%error, "the device could not be saved");
        }
        self.listener.changed();
        Ok(session)
    }

    /// A new one for every session: on a phone, copied files belong to the session on the screen.
    fn phone_clipboard(&self) -> Option<Arc<PhoneClipboard>> {
        let text = self.clipboard.as_ref().filter(|_| self.is_phone)?;
        Some(PhoneClipboard::new(
            Arc::clone(&self.presenter),
            Arc::clone(&self.files),
            Arc::clone(text),
            Arc::clone(&self.received),
            self.runtime.clone(),
        ))
    }

    fn destination(&self, target: &str) -> Destination {
        match self.device_book().find(target) {
            Target::Known {
                name,
                address,
                fingerprint,
                ..
            } => Destination {
                name,
                address,
                fingerprint,
            },
            // Several devices have this name, and the person did not choose one of them.
            Target::Several(_) | Target::Address(_) => Destination {
                name: target.trim().to_owned(),
                address: target.trim().to_owned(),
                fingerprint: None,
            },
        }
    }
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|time| time.as_secs())
        .unwrap_or(0)
}

/// Turns the events of one connection into news for its screen.
struct Reporter {
    presenter: Arc<Presenter>,
    files: Arc<Files>,
    phone: Option<Arc<PhoneClipboard>>,
    screen: Arc<dyn SessionScreen>,
    cancel: CancellationToken,
    /// What the other device is called: first by this one, then by itself.
    device: Mutex<String>,
    /// Which session it became, and when.
    started: Mutex<Option<(SessionId, Instant)>>,
    /// The other device has a password, or did not say.
    has_password: AtomicBool,
}

impl Reporter {
    fn device(&self) -> String {
        match self.device.lock() {
            Ok(name) => name.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    fn session(&self) -> Option<SessionId> {
        let started = self.started.lock().ok()?;
        started.map(|(session, _)| session)
    }

    /// Why it did not become a session.
    fn refused(&self, kind: NoteKind) -> Note {
        let has_password = self.has_password.load(Ordering::Relaxed);
        self.presenter
            .refused_note(kind, &self.device(), has_password)
    }

    fn end(&self, reason: CloseReason) -> Note {
        let started = self.started.lock().ok().and_then(|started| *started);
        if let Some((session, _)) = started {
            self.files.forget_session(session);
        }
        let kind = NoteKind::of_end(reason);
        let has_lost_files = self
            .phone
            .as_ref()
            .is_some_and(|phone| phone.session_ended());
        if kind == NoteKind::Lost && has_lost_files {
            return self.presenter.lost_with_files_note(&self.device());
        }
        let seconds = started.map(|(_, since)| since.elapsed().as_secs());
        self.presenter.note(kind, &self.device(), seconds)
    }
}

impl VideoSink for Reporter {
    fn on_frame(&self, frame: cdrp_domain::EncodedFrame) {
        if !self.cancel.is_cancelled() {
            self.screen.on_frame(frame);
        }
    }
}

impl ViewerObserver for Reporter {
    fn on_viewer_event(&self, event: ViewerEvent) {
        let news = match event {
            ViewerEvent::Connected {
                session_id,
                host,
                permissions,
                ..
            } => {
                if let (Ok(mut device), Ok(mut started)) = (self.device.lock(), self.started.lock())
                {
                    *device = host.name.to_string();
                    *started = Some((session_id, Instant::now()));
                }
                self.files.session_started(session_id);
                if let Some(phone) = &self.phone {
                    phone.session_started(session_id, self.device(), permissions);
                }
                return;
            }
            ViewerEvent::Transfer(update) => {
                let has_line = |phone: &Arc<PhoneClipboard>| phone.update(&update);
                if !self.phone.as_ref().is_some_and(has_line) {
                    self.files.update(&update, Side::Viewer);
                }
                return;
            }
            ViewerEvent::AwaitingApproval {
                short_auth_code,
                has_password,
            } => {
                self.has_password.store(has_password, Ordering::Relaxed);
                let device = self.device();
                let note = self
                    .presenter
                    .waiting_note(&device, short_auth_code, has_password);
                SessionNews::Waiting(note)
            }
            ViewerEvent::PermissionsChanged { permissions } => {
                if let Some(phone) = &self.phone {
                    phone.allow(permissions);
                }
                SessionNews::Rights(permissions.into())
            }
            ViewerEvent::ClipboardReceived => SessionNews::ClipboardReceived,
            ViewerEvent::PasteProblem(problem) => {
                if let Some(session) = self.session() {
                    self.files.paste_problem(problem, session, &self.device());
                }
                return;
            }
            ViewerEvent::SoundChanged { problem } => {
                let why = problem.map(|it| self.presenter.no_sound(it, &self.device()));
                SessionNews::NoSound(why)
            }
            ViewerEvent::Disconnected { reason } => SessionNews::Ended(self.end(reason)),
        };
        if !self.cancel.is_cancelled() {
            self.screen.on_news(news);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use async_trait::async_trait;
    use cdrp_application::ports::{
        ClipboardPort, CopiedFileError, CopiedFileReader, CopiedFiles, FileClipboardPort,
        SystemError, TransferState, TransferUpdate,
    };
    use cdrp_domain::copied_files::{CopiedEntry, CopiedList, EntryKind};
    use cdrp_domain::transfer::TransferDirection;
    use cdrp_domain::{DeviceInfo, DeviceName, EncodedFrame, Permission, Platform, TransferId};
    use cdrp_presentation::{Brand, FileRow, LocalClock, LocalTime};
    use cdrp_storage::FolderDownloadStore;

    use super::*;
    use crate::AppListener;

    /// The phone, as far as a session needs it here.
    #[derive(Default)]
    struct Phone {
        last_news: Mutex<Option<SessionNews>>,
    }

    impl LocalClock for Phone {
        fn now(&self) -> u64 {
            0
        }
        fn local(&self, _: u64) -> LocalTime {
            unreachable!("nothing here has a time")
        }
    }

    impl ClipboardPort for Phone {
        fn read_text(&self) -> Result<Option<String>, SystemError> {
            Ok(None)
        }
        fn write_text(&self, _: &str) -> Result<(), SystemError> {
            Ok(())
        }
    }

    impl AppListener for Phone {
        fn changed(&self) {}
        fn file(&self, _: &FileRow) {}
    }

    impl VideoSink for Phone {
        fn on_frame(&self, _: EncodedFrame) {}
    }

    impl SessionScreen for Phone {
        fn on_news(&self, news: SessionNews) {
            *self.last_news.lock().unwrap() = Some(news);
        }
    }

    /// A phone that is connected to a computer.
    struct Visit {
        phone: Arc<Phone>,
        clipboard: Arc<PhoneClipboard>,
        reporter: Reporter,
        session_id: SessionId,
        _runtime: tokio::runtime::Runtime,
        _folder: tempfile::TempDir,
    }

    impl Visit {
        fn start() -> Self {
            let runtime = tokio::runtime::Runtime::new().unwrap();
            let folder = tempfile::tempdir().unwrap();
            let phone = Arc::new(Phone::default());
            let presenter = Presenter::new(Brand::default(), Platform::Android, phone.clone());
            let presenter = Arc::new(presenter);
            let files = Arc::new(Files::new(presenter.clone(), phone.clone()));
            let clipboard = PhoneClipboard::new(
                presenter.clone(),
                files.clone(),
                phone.clone(),
                Arc::new(FolderDownloadStore::new(folder.path().to_path_buf())),
                runtime.handle().clone(),
            );
            let reporter = Reporter {
                presenter,
                files,
                phone: Some(clipboard.clone()),
                screen: phone.clone(),
                cancel: CancellationToken::new(),
                device: Mutex::default(),
                started: Mutex::default(),
                has_password: AtomicBool::new(true),
            };
            let session_id = SessionId::new();
            reporter.on_viewer_event(ViewerEvent::Connected {
                session_id,
                host: DeviceInfo {
                    fingerprint: DeviceFingerprint::from_bytes([7; 32]),
                    name: DeviceName::new("Front desk PC").unwrap(),
                    platform: Platform::Windows,
                },
                monitors: Vec::new(),
                active_monitor: 0,
                permissions: PermissionSet::all(),
            });
            Self {
                phone,
                clipboard,
                reporter,
                session_id,
                _runtime: runtime,
                _folder: folder,
            }
        }

        /// The only line of files, as soon as nothing is on its way.
        fn line_at_rest(&self) -> FileRow {
            for _ in 0..500 {
                let line = self.reporter.files.list().remove(0);
                if !line.busy {
                    return line;
                }
                std::thread::sleep(Duration::from_millis(10));
            }
            panic!("the files are still on their way");
        }
    }

    /// A film on the computer that arrives only when it is too late.
    struct Film {
        list: CopiedList,
        is_taken_back: CancellationToken,
    }

    #[async_trait]
    impl CopiedFiles for Film {
        fn list(&self) -> &CopiedList {
            &self.list
        }
        async fn open(
            &self,
            _: usize,
            _: u64,
        ) -> Result<Box<dyn CopiedFileReader>, CopiedFileError> {
            self.is_taken_back.cancelled().await;
            Err(CopiedFileError::Stopped)
        }
        fn is_over(&self) -> bool {
            self.is_taken_back.is_cancelled()
        }
    }

    /// What the page says when the connection drops while a chosen photo is in this state.
    fn note_when_lost(state: TransferState) -> String {
        let visit = Visit::start();
        let reporter = &visit.reporter;
        let copied_here = visit.clipboard.choose_a_photo();
        reporter.on_viewer_event(ViewerEvent::Transfer(TransferUpdate {
            session_id: visit.session_id,
            transfer_id: TransferId::new(),
            file_name: "gate.jpg".to_owned(),
            pasted_with: Some(0),
            copied_here,
            direction: TransferDirection::Upload,
            bytes_done: 5,
            bytes_total: 5,
            state,
            detail: None,
        }));
        let reason = CloseReason::NetworkLost;
        reporter.on_viewer_event(ViewerEvent::Disconnected { reason });
        assert_eq!(visit.clipboard.choose_a_photo(), None, "the visit is over");
        match visit.phone.last_news.lock().unwrap().take() {
            Some(SessionNews::Ended(note)) => note.text,
            other => panic!("not the end: {other:?}"),
        }
    }

    #[test]
    fn the_page_says_when_files_were_lost_with_the_connection() {
        let with_files = "Not all files arrived. Keep CrossDesk open until they are there.";
        assert_eq!(note_when_lost(TransferState::InProgress), with_files);
        assert_ne!(note_when_lost(TransferState::Completed), with_files);
    }

    #[test]
    fn a_lost_right_is_named_also_when_its_news_comes_after_the_files_have_stopped() {
        let visit = Visit::start();
        let is_taken_back = CancellationToken::new();
        let film = CopiedEntry {
            name: "film.mkv".to_owned(),
            folder: None,
            kind: EntryKind::File { size: 5 },
            modified: None,
        };
        let film = Film {
            list: CopiedList::new(vec![film]).unwrap(),
            is_taken_back: is_taken_back.clone(),
        };
        let offered = visit.clipboard.offer(Arc::new(film)).unwrap();
        visit.clipboard.tap_save();

        offered.withdraw();
        is_taken_back.cancel();
        std::thread::sleep(Duration::from_millis(50));
        let permissions = PermissionSet::all().without(Permission::FileTransfer);
        let news = ViewerEvent::PermissionsChanged { permissions };
        visit.reporter.on_viewer_event(news);
        assert_eq!(
            visit.line_at_rest().note,
            "Front desk PC does not allow files. Someone there can change that."
        );
    }
}
