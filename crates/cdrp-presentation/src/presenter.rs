//! The one door to this crate for an app: it knows the brand, the kind of device and the clock.

use std::sync::Arc;

use cdrp_application::host::ActiveSessionInfo;
use cdrp_application::ports::{AuditRecord, ConsentRequest, PasteProblem, TransferUpdate};
use cdrp_domain::{
    DeviceInfo, MonitorInfo, Permission, PermissionSet, Platform, SessionId, SoundProblem,
};
use serde::Serialize;

use crate::activity::{ActivityLog, ActivitySources};
use crate::brand::Brand;
use crate::devices::{DeviceBook, DeviceList, address_text};
use crate::look::Look;
use crate::notes::{Note, NoteKind, NoteNames};
use crate::notices::{AndroidHints, Notice, TrayMenu};
use crate::people::{People, Person};
use crate::phone_files::{PhoneFiles, PhoneFilesState};
use crate::remote::{RemoteScreen, Right, Rights};
use crate::time::LocalClock;
use crate::transfers::{FileRow, Side};
use crate::words::{Access, Words, kind_of, no_sound, system_name};

/// Someone wants to connect to this device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Ask {
    pub id: String,
    pub name: String,
    /// "windows", "linux", "android" or "ios", for the picture.
    pub platform: String,
    /// "Karim's PC wants to connect"
    pub title: String,
    /// "Windows, XV4B-7MEJ-QR3S, 203.0.113.131"
    pub about: String,
    /// "418 902"
    pub code: String,
    pub code_hint: String,
    /// What is ticked at first. The person can tick more.
    pub rights: Rights,
    /// There is a tick for hearing this device. Not for an older version of the app, and not while
    /// the sound is not shared at all.
    pub can_hear: bool,
}

pub struct Presenter {
    brand: Brand,
    here: Platform,
    clock: Arc<dyn LocalClock>,
}

impl std::fmt::Debug for Presenter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Presenter")
            .field("brand", &self.brand.name)
            .field("here", &self.here)
            .finish_non_exhaustive()
    }
}

impl Presenter {
    pub fn new(brand: Brand, here: Platform, clock: Arc<dyn LocalClock>) -> Self {
        Self { brand, here, clock }
    }

    pub fn brand(&self) -> &Brand {
        &self.brand
    }

    pub fn look(&self) -> Look {
        let look = Look::from(&self.brand);
        Look {
            // Apple does not allow an app that lets others control an iPhone.
            can_be_seen: look.can_be_seen && self.here != Platform::Ios,
            ..look
        }
    }

    pub fn words(&self) -> Words {
        Words::new(&self.brand, self.here)
    }

    /// "This computer, Linux"
    pub fn about_here(&self) -> String {
        format!("This {}, {}", kind_of(self.here), system_name(self.here))
    }

    // ------------------------------------------------------------ others at this device

    pub fn ask(&self, request: &ConsentRequest) -> Ask {
        let name = request.viewer.name.to_string();
        let can_hear = request
            .requested
            .intersect(request.most)
            .allows(Permission::Sound);
        let ticked = request.requested.intersect(PermissionSet::usual());
        Ask {
            id: request.id.clone(),
            platform: request.viewer.platform.as_str().to_owned(),
            title: format!("{name} wants to connect"),
            about: format!(
                "{}, {}, {}",
                system_name(request.viewer.platform),
                request.viewer.fingerprint.device_id(),
                address_text(&request.address.to_string(), None)
            ),
            code: request.short_auth_code.clone(),
            code_hint: "They must see this same code. If not, decline.".to_owned(),
            rights: Rights::from(ticked).with(Right::Hear, can_hear),
            can_hear,
            name,
        }
    }

    /// `can_be_controlled` says whether others can use the mouse and keyboard of this device now.
    pub fn people(&self, sessions: &[ActiveSessionInfo], can_be_controlled: bool) -> People {
        People::new(sessions, self.clock.as_ref(), can_be_controlled)
    }

    pub fn person(&self, session: &ActiveSessionInfo, can_be_controlled: bool) -> Person {
        Person::new(session, self.clock.as_ref(), can_be_controlled)
    }

    /// `records` with the newest first, as the log is read.
    pub fn activity(
        &self,
        records: &[AuditRecord],
        sessions: &[ActiveSessionInfo],
        devices: &DeviceBook,
    ) -> ActivityLog {
        let live: Vec<SessionId> = sessions.iter().map(|session| session.session_id).collect();
        ActivityLog::new(
            records,
            &ActivitySources {
                clock: self.clock.as_ref(),
                live: &live,
                name_of: &|id| devices.name_of(id),
            },
        )
    }

    // ------------------------------------------------------------ this device at others

    /// `access` says who can connect to this device now.
    pub fn devices(&self, book: &DeviceBook, access: Access) -> DeviceList {
        book.list(self.clock.as_ref(), access)
    }

    /// `connected_seconds` is how long the session lasted, if there was one.
    pub fn note(&self, kind: NoteKind, device: &str, connected_seconds: Option<u64>) -> Note {
        let names = NoteNames {
            device,
            company: &self.brand.name,
            here: kind_of(self.here),
        };
        kind.note(names, connected_seconds)
    }

    /// A session of this phone that ended because the network dropped, before all files were there.
    pub fn lost_with_files_note(&self, device: &str) -> Note {
        Note {
            text: format!(
                "Not all files arrived. Keep {} open until they are there.",
                self.brand.name
            ),
            ..self.note(NoteKind::Lost, device, None)
        }
    }

    /// Someone at the other device is being asked, and must see this same code. The password is
    /// only offered as another way in if that device has one.
    pub fn waiting_note(&self, device: &str, code: String, has_password: bool) -> Note {
        let note = self.note(NoteKind::Waiting, device, None);
        Note {
            code: Some(code),
            password: note.password.filter(|_| has_password),
            ..note
        }
    }

    /// Why there is no session. `has_password` as in [`Self::waiting_note`].
    pub fn refused_note(&self, kind: NoteKind, device: &str, has_password: bool) -> Note {
        let note = self.note(kind, device, None);
        let offers_password = has_password || kind != NoteKind::NoAnswer;
        Note {
            password: note.password.filter(|_| offers_password),
            ..note
        }
    }

    pub fn session(
        &self,
        host: &DeviceInfo,
        monitors: &[MonitorInfo],
        permissions: PermissionSet,
        shows_pointer: Option<bool>,
    ) -> RemoteScreen {
        RemoteScreen::new(host, monitors, permissions, shows_pointer, self.here)
    }

    /// Why nothing of `device` is heard: "Studio has no sound output".
    pub fn no_sound(&self, problem: SoundProblem, device: &str) -> String {
        no_sound(problem, device)
    }

    pub fn file(&self, update: &TransferUpdate, side: Side) -> FileRow {
        FileRow::new(update, side, &self.brand, self.here)
    }

    /// Files that a person on this phone copies or pastes, while they are not on their way.
    pub fn phone_files(&self, files: PhoneFiles<'_>, state: PhoneFilesState) -> FileRow {
        FileRow::on_phone(files, state, &self.brand, self.here)
    }

    /// Why files were not pasted on `device`, or cannot be pasted here.
    pub fn paste_problem(
        &self,
        problem: PasteProblem,
        session: SessionId,
        device: &str,
    ) -> FileRow {
        FileRow::paste_problem(problem, session, device, &self.brand, self.here)
    }

    // ------------------------------------------------------------ outside the app

    pub fn tray_menu(&self, own_id: Option<&str>, people: &People) -> TrayMenu {
        TrayMenu::new(&self.brand, own_id, people)
    }

    pub fn someone_asks_notice(&self, name: &str) -> Notice {
        Notice::someone_asks(&self.brand, name)
    }

    pub fn connected_notice(&self, person: &Person) -> Notice {
        Notice::connected(person)
    }

    pub fn no_screen_notice(&self) -> Notice {
        Notice::no_screen(self.here)
    }

    pub fn port_taken_notice(&self, port: u16) -> Notice {
        Notice::port_taken(self.here, port)
    }

    pub fn running_notice(&self) -> Notice {
        Notice::running(&self.brand)
    }

    pub fn lasting_notice(&self, people: &People) -> Notice {
        Notice::lasting(&self.brand, people)
    }

    pub fn stopped_by_android_notice(&self) -> Notice {
        Notice::stopped_by_android(&self.brand)
    }

    pub fn choosing_files_notice(&self, device: &str) -> Notice {
        Notice::choosing_files(device)
    }

    pub fn android_hints(&self) -> AndroidHints {
        AndroidHints::new(&self.brand)
    }

    pub fn network_refused_notice(&self, device: &str) -> Notice {
        Notice::network_refused(&self.brand, device)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::time::LocalTime;
    use cdrp_domain::{DeviceFingerprint, DeviceName};

    struct NoClock;

    impl LocalClock for NoClock {
        fn now(&self) -> u64 {
            0
        }
        fn local(&self, _: u64) -> LocalTime {
            unreachable!("no time is shown here")
        }
    }

    #[test]
    fn an_iphone_can_connect_to_others_but_not_be_seen() {
        let look = |here| Presenter::new(Brand::default(), here, Arc::new(NoClock)).look();
        assert!(look(Platform::Ios).can_connect);
        assert!(!look(Platform::Ios).can_be_seen);
        assert!(look(Platform::Android).can_be_seen);
    }

    #[test]
    fn hearing_is_ticked_only_where_it_can_be_offered() {
        let presenter = Presenter::new(Brand::default(), Platform::Linux, Arc::new(NoClock));
        let ask = |requested, most| {
            presenter.ask(&ConsentRequest {
                id: "1".to_owned(),
                viewer: DeviceInfo {
                    fingerprint: DeviceFingerprint::from_bytes([1; 32]),
                    name: DeviceName::new("Studio").unwrap(),
                    platform: Platform::Windows,
                },
                address: "192.168.1.77:5000".parse().unwrap(),
                requested,
                most,
                short_auth_code: "418 902".to_owned(),
            })
        };
        let all = PermissionSet::all();
        let silent = all.without(Permission::Sound);
        let offered = ask(all, all);
        assert!(offered.can_hear && offered.rights.hear && offered.rights.control);
        for not_offered in [ask(silent, all), ask(all, silent)] {
            assert!(!not_offered.can_hear && !not_offered.rights.hear);
            assert!(not_offered.rights.control && not_offered.rights.clipboard);
        }
    }

    #[test]
    fn it_is_said_why_nothing_is_heard() {
        let presenter = Presenter::new(Brand::default(), Platform::Linux, Arc::new(NoClock));
        let why = |problem| presenter.no_sound(problem, "Studio");
        assert_eq!(why(SoundProblem::NoOutput), "Studio has no sound output");
        assert_eq!(
            why(SoundProblem::OtherDirection),
            "You hear Studio only while it does not hear you"
        );
        assert_eq!(
            why(SoundProblem::NotRecorded),
            "The sound of Studio cannot be recorded"
        );
        assert_eq!(
            why(SoundProblem::SlowNetwork),
            "The network is too slow for sound now"
        );
    }

    #[test]
    fn the_password_is_only_offered_where_there_is_one() {
        let presenter = Presenter::new(Brand::default(), Platform::Linux, Arc::new(NoClock));
        let offer = |has_password| {
            let code = "418 902".to_owned();
            presenter
                .waiting_note("Studio", code, has_password)
                .password
        };
        assert_eq!(offer(true).as_deref(), Some("Or type its password"));
        assert_eq!(offer(false), None);
    }

    #[test]
    fn nobody_answered_a_device_without_a_password() {
        let presenter = Presenter::new(Brand::default(), Platform::Linux, Arc::new(NoClock));
        let refused = |kind, has_password| presenter.refused_note(kind, "Studio", has_password);
        let note = refused(NoteKind::NoAnswer, false);
        assert_eq!(note.password, None);
        assert_eq!(note.again.as_deref(), Some("Ask again"));
        assert!(refused(NoteKind::NoAnswer, true).password.is_some());
        // It has one now, or the question would be another one.
        assert!(refused(NoteKind::WrongPassword, false).password.is_some());
    }
}
