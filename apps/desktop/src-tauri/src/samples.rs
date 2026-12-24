//! Sample data for the pages, made by the same code as the real data. The pages use it in their
//! tests and in a browser without the core, so a change of the data here fails their tests too.
//!
//! After a wanted change: `CROSSDESK_UPDATE_SAMPLES=1 cargo test -p crossdesk-desktop samples`

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use cdrp_app::{AccessState, Overview, SettingsState, ThisDevice};
use cdrp_application::host::ActiveSessionInfo;
use cdrp_application::ports::{
    AuditKind, AuditRecord, ChangedSetting, ConsentRequest, TransferState, TransferUpdate,
};
use cdrp_domain::transfer::TransferDirection;
use cdrp_domain::{
    AuthMethod, DeviceFingerprint, DeviceInfo, DeviceName, MonitorInfo, Permission, PermissionSet,
    Platform, SessionId, SoundProblem, TransferId, TrustedDevice,
};
use cdrp_presentation::{
    Access, Brand, DeviceBook, LocalClock, LocalTime, Look, NearbyDevice, NoteKind, Presenter,
    SavedDevice, Side, Theme, Words, password_rights,
};
use cdrp_storage::BrandFolder;
use serde::Serialize;
use uuid::Uuid;

const FILE: &str = "../src/api/samples.json";
const BRANDS: &str = "../../../docs/brands";

/// 1 December 2026, 00:00 UTC. All samples happen in that month.
const DECEMBER: u64 = 1_796_083_200;
const DAY: u64 = 24 * 60 * 60;

/// A time in December 2026.
const fn at(day: u64, hour: u64, minute: u64) -> u64 {
    DECEMBER + (day - 1) * DAY + hour * 60 * 60 + minute * 60
}

/// It is always Tuesday 22 December 2026, 10:42.
struct SampleClock;

impl LocalClock for SampleClock {
    fn now(&self) -> u64 {
        at(22, 10, 42)
    }

    fn local(&self, unix_time: u64) -> LocalTime {
        let seconds = unix_time - DECEMBER;
        let part = |value: u64| u8::try_from(value).unwrap();
        LocalTime {
            year: 2026,
            month: 12,
            day: part(seconds / DAY + 1),
            hour: part(seconds / 3600 % 24),
            minute: part(seconds / 60 % 60),
        }
    }
}

/// The devices of the design, by the number that makes their ID.
struct Sample {
    number: u8,
    name: &'static str,
    platform: Platform,
    address: &'static str,
    near: bool,
    last_connected: Option<u64>,
    may: Option<&'static [Permission]>,
}

const HEAR_CONTROL_AND_FILES: &[Permission] = &[
    Permission::Sound,
    Permission::ControlInput,
    Permission::FileTransfer,
];
const HEAR_CONTROL_AND_CLIPBOARD: &[Permission] = &[
    Permission::Sound,
    Permission::ControlInput,
    Permission::Clipboard,
];
/// The visits from before the app could share its sound.
const CONTROL_AND_CLIPBOARD: &[Permission] = &[Permission::ControlInput, Permission::Clipboard];

const FRONT: Sample = Sample {
    number: 1,
    name: "Front desk PC",
    platform: Platform::Windows,
    address: "192.168.1.31:46464",
    near: true,
    last_connected: Some(at(22, 8, 40)),
    may: None,
};
const ROOM: Sample = Sample {
    number: 2,
    name: "Meeting room",
    platform: Platform::Windows,
    address: "192.168.1.40:46464",
    near: true,
    last_connected: Some(at(21, 15, 22)),
    may: None,
};
const PACK: Sample = Sample {
    number: 3,
    name: "Packing bench",
    platform: Platform::Linux,
    address: "192.168.1.63:46464",
    near: true,
    last_connected: Some(at(16, 11, 5)),
    may: None,
};
const PIXEL: Sample = Sample {
    number: 4,
    name: "Priya’s Pixel",
    platform: Platform::Android,
    address: "192.168.1.52:46464",
    near: true,
    last_connected: None,
    may: None,
};
const HOME: Sample = Sample {
    number: 5,
    name: "Home office",
    platform: Platform::Windows,
    address: "203.0.113.24:46464",
    near: false,
    last_connected: Some(at(21, 19, 10)),
    may: Some(HEAR_CONTROL_AND_FILES),
};
const ANA: Sample = Sample {
    number: 6,
    name: "Ana’s laptop",
    platform: Platform::Linux,
    address: "192.168.1.77:46464",
    near: false,
    last_connected: Some(at(9, 14, 30)),
    may: Some(HEAR_CONTROL_AND_CLIPBOARD),
};
const TILL: Sample = Sample {
    number: 7,
    name: "Warehouse till",
    platform: Platform::Windows,
    address: "203.0.113.90:46464",
    near: false,
    last_connected: Some(at(18, 8, 2)),
    may: None,
};
const KARIM: Sample = Sample {
    number: 8,
    name: "Karim’s PC",
    platform: Platform::Windows,
    address: "203.0.113.131:46464",
    near: false,
    last_connected: Some(at(4, 10, 15)),
    may: None,
};
const ALL: [Sample; 8] = [FRONT, ROOM, PACK, PIXEL, HOME, ANA, TILL, KARIM];

fn rights(allowed: &[Permission]) -> PermissionSet {
    allowed
        .iter()
        .fold(PermissionSet::view_only(), |set, one| set.with(*one))
}

fn number(number: u8) -> Uuid {
    Uuid::from_bytes([number; 16])
}

impl Sample {
    fn fingerprint(&self) -> DeviceFingerprint {
        DeviceFingerprint::from_bytes([self.number; 32])
    }

    fn id(&self) -> String {
        self.fingerprint().device_id().to_string()
    }

    fn info(&self) -> DeviceInfo {
        DeviceInfo {
            fingerprint: self.fingerprint(),
            name: DeviceName::new(self.name).unwrap(),
            platform: self.platform,
        }
    }

    fn connected(&self, method: AuthMethod, may: &[Permission], since: u64) -> ActiveSessionInfo {
        ActiveSessionInfo {
            session_id: SessionId::from_uuid(Uuid::from_u64_pair(self.number.into(), since)),
            viewer: self.info(),
            method,
            permissions: rights(may),
            requested: PermissionSet::all(),
            address: self.address.to_owned(),
            started_unix: since,
        }
    }
}

fn book(devices: &[Sample]) -> DeviceBook {
    DeviceBook {
        nearby: devices
            .iter()
            .filter(|device| device.near)
            .map(|device| NearbyDevice {
                name: device.name.to_owned(),
                fingerprint: Some(device.fingerprint()),
                platform: device.platform,
                addresses: vec![device.address.parse().unwrap()],
            })
            .collect(),
        saved: devices
            .iter()
            .filter_map(|device| {
                Some(SavedDevice {
                    name: device.name.to_owned(),
                    address: device.address.to_owned(),
                    fingerprint: device.fingerprint(),
                    platform: device.platform,
                    last_connected_unix: device.last_connected?,
                })
            })
            .collect(),
        trusted: devices
            .iter()
            .filter_map(|device| {
                Some(TrustedDevice {
                    device: device.info(),
                    permissions: rights(device.may?),
                    added_at_unix: at(2, 10, 12),
                    last_seen_unix: (device.number == ANA.number).then_some(at(22, 9, 41)),
                })
            })
            .collect(),
        usual_port: 46464,
    }
}

/// The people of the design, in the order in which they came.
fn sessions(count: usize) -> Vec<ActiveSessionInfo> {
    let trusted = AuthMethod::TrustedDevice;
    let allowed = AuthMethod::Attended;
    let mut sessions = vec![
        ANA.connected(trusted, HEAR_CONTROL_AND_CLIPBOARD, at(22, 9, 14)),
        FRONT.connected(allowed, &[], at(22, 10, 2)),
        PIXEL.connected(allowed, &[Permission::Sound], at(22, 10, 20)),
        HOME.connected(
            trusted,
            &[Permission::Sound, Permission::ControlInput],
            at(22, 10, 31),
        ),
    ];
    sessions.truncate(count);
    sessions
}

/// Instead of minutes: this visit has not ended yet.
const STILL_THERE: u64 = 0;

/// Builds the lines of the activity log, oldest first.
#[derive(Default)]
struct Log {
    records: Vec<AuditRecord>,
}

impl Log {
    fn visit(self, session: &ActiveSessionInfo, minutes: u64) -> Self {
        let line = |kind, time| AuditRecord {
            device: Some(session.viewer.fingerprint.device_id().to_string()),
            name: Some(session.viewer.name.to_string()),
            address: Some(session.address.clone()),
            session: Some(session.session_id),
            method: Some(session.method),
            permissions: Some(session.permissions),
            ..AuditRecord::new(kind, time)
        };
        let start = session.started_unix;
        let log = self.line(line(AuditKind::SessionStarted, start));
        if minutes == STILL_THERE {
            return log;
        }
        log.line(line(AuditKind::SessionEnded, start + minutes * 60))
    }

    fn line(mut self, record: AuditRecord) -> Self {
        self.records.push(record);
        self
    }
}

fn log(connected: &[ActiveSessionInfo]) -> Vec<AuditRecord> {
    let ana = |start| ANA.connected(AuthMethod::TrustedDevice, CONTROL_AND_CLIPBOARD, start);
    let watches = |device: &Sample, start| device.connected(AuthMethod::Attended, &[], start);
    let front = FRONT.connected(
        AuthMethod::Attended,
        &[Permission::ControlInput],
        at(21, 11, 20),
    );
    let mut log = Log::default()
        .line(AuditRecord {
            device: Some(ANA.id()),
            name: Some(ANA.name.to_owned()),
            ..AuditRecord::new(AuditKind::DeviceTrusted, at(2, 10, 12))
        })
        .visit(&ana(at(10, 11, 31)), 18)
        .visit(&watches(&ROOM, at(11, 16, 20)), 6)
        .line(AuditRecord {
            setting: Some(ChangedSetting::Access),
            ..AuditRecord::new(AuditKind::SettingsChanged, at(14, 13, 55))
        })
        .visit(&ana(at(14, 14, 12)), 41)
        .visit(&watches(&FRONT, at(15, 9, 5)), 9)
        .visit(&ana(at(16, 13, 30)), 22)
        .visit(&watches(&KARIM, at(17, 10, 41)), 12)
        .visit(&ana(at(18, 16, 3)), 65)
        .visit(&front, 4)
        .line(AuditRecord {
            device: Some(FRONT.id()),
            name: Some(FRONT.name.to_owned()),
            bytes: Some(84_000),
            ..AuditRecord::new(AuditKind::FileReceived, at(21, 11, 22))
        })
        .line(AuditRecord {
            address: Some("203.0.113.77".to_owned()),
            method: Some(AuthMethod::Password),
            ..AuditRecord::new(AuditKind::AuthenticationFailed, at(21, 17, 52))
        });
    if connected.is_empty() {
        let trusted = AuthMethod::TrustedDevice;
        let today = ANA.connected(trusted, HEAR_CONTROL_AND_CLIPBOARD, at(22, 9, 14));
        log = log.visit(&today, 27);
    }
    for session in connected {
        log = log.visit(session, STILL_THERE);
    }
    log.records.reverse();
    log.records
}

fn transfers() -> [TransferUpdate; 2] {
    let update = |id, name: &str, done, total, state, detail: Option<&str>| TransferUpdate {
        session_id: sessions(1)[0].session_id,
        transfer_id: TransferId::from_uuid(number(id)),
        file_name: name.to_owned(),
        pasted_with: None,
        copied_here: None,
        direction: TransferDirection::Upload,
        bytes_done: done,
        bytes_total: total,
        state,
        detail: detail.map(str::to_owned),
    };
    [
        update(
            1,
            "site-photos.zip",
            31_000_000,
            48_000_000,
            TransferState::InProgress,
            None,
        ),
        update(
            2,
            "price-list.xlsx",
            84_000,
            84_000,
            TransferState::Completed,
            Some("/home/sam/Downloads/price-list.xlsx"),
        ),
    ]
}

/// A sample overview: who is there, and what else is going on.
#[derive(Clone, Copy, Default)]
struct Scene {
    people: usize,
    files: bool,
    asks: bool,
    first_start: bool,
    no_screen: bool,
}

fn overview(presenter: &Presenter, scene: Scene) -> Overview {
    let mut sessions = sessions(scene.people);
    if scene.files {
        for session in &mut sessions {
            session.permissions = PermissionSet::all();
        }
    }
    let book = if scene.first_start {
        book(&[Sample {
            last_connected: None,
            ..ROOM
        }])
    } else {
        book(&ALL)
    };
    let log = if scene.first_start {
        Vec::new()
    } else {
        log(&sessions)
    };
    let ask = ConsentRequest {
        id: "ask-1".to_owned(),
        viewer: KARIM.info(),
        address: KARIM.address.parse().unwrap(),
        requested: PermissionSet::all(),
        most: PermissionSet::all(),
        short_auth_code: "418 902".to_owned(),
    };
    let mut files: Vec<_> = transfers()
        .iter()
        .map(|update| presenter.file(update, Side::Host))
        .collect();
    files.retain(|_| scene.files);
    let access = if scene.no_screen {
        Access::Nobody
    } else {
        Access::Ask
    };
    Overview {
        here: ThisDevice {
            id: DeviceFingerprint::from_bytes([24; 32])
                .device_id()
                .to_string(),
            name: "Studio workstation".to_owned(),
            platform: Platform::Linux.as_str().to_owned(),
            about: presenter.about_here(),
            addresses: vec!["192.168.1.24:46464".to_owned()],
        },
        access: AccessState {
            choice: access,
            password_set: false,
            password_text: password_rights(PermissionSet::usual(), false),
            password_rights: PermissionSet::usual().into(),
            sign_in_access: false,
            problem: scene.no_screen.then(|| presenter.no_screen_notice()),
        },
        ask: scene.asks.then(|| presenter.ask(&ask)),
        people: presenter.people(&sessions, true),
        devices: presenter.devices(&book, access),
        files,
        activity: presenter.activity(&log, &sessions, &book),
        settings: SettingsState {
            share_clipboard: true,
            share_files: true,
            share_sound: true,
            download_folder: "/home/sam/Downloads".to_owned(),
            port: 46464,
            theme: Theme::System,
            start_at_sign_in: true,
        },
    }
}

#[derive(Serialize)]
struct BrandSample {
    look: Look,
    words: Words,
}

fn brands() -> BTreeMap<String, BrandSample> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join(BRANDS);
    let companies = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .map(|path| {
            let slug = path.file_name().unwrap().to_str().unwrap().to_owned();
            (slug, Brand::load(&BrandFolder::new(path)).unwrap())
        });
    std::iter::once(("crossdesk".to_owned(), Brand::default()))
        .chain(companies)
        .map(|(slug, brand)| {
            let words = Words::new(&brand, Platform::Linux);
            let look = Look::from(&brand);
            (slug, BrandSample { look, words })
        })
        .collect()
}

fn samples() -> serde_json::Value {
    let presenter = Presenter::new(Brand::default(), Platform::Linux, Arc::new(SampleClock));
    let scenes = [
        ("alone", Scene::default()),
        (
            "one",
            Scene {
                people: 1,
                ..Scene::default()
            },
        ),
        (
            "two",
            Scene {
                people: 2,
                ..Scene::default()
            },
        ),
        (
            "four",
            Scene {
                people: 4,
                ..Scene::default()
            },
        ),
        (
            "files",
            Scene {
                people: 1,
                files: true,
                ..Scene::default()
            },
        ),
        (
            "asked",
            Scene {
                asks: true,
                ..Scene::default()
            },
        ),
        (
            "firstStart",
            Scene {
                first_start: true,
                ..Scene::default()
            },
        ),
        (
            "noScreen",
            Scene {
                no_screen: true,
                ..Scene::default()
            },
        ),
    ];
    let overviews: BTreeMap<_, _> = scenes
        .into_iter()
        .map(|(name, scene)| (name, overview(&presenter, scene)))
        .collect();

    let mut notes: Vec<_> = [
        NoteKind::Connecting,
        NoteKind::NoDecoder,
        NoteKind::NoAnswer,
        NoteKind::Declined,
        NoteKind::NeedsPassword,
        NoteKind::WrongPassword,
        NoteKind::NoPassword,
        NoteKind::NoWayIn,
        NoteKind::TooManyTries,
        NoteKind::Busy,
        NoteKind::Unreachable,
        NoteKind::NoScreen,
        NoteKind::Version,
        NoteKind::Removed,
        NoteKind::Different,
        NoteKind::NotProven,
        NoteKind::Failed,
        NoteKind::EndedHere,
        NoteKind::EndedThere,
        NoteKind::Lost,
    ]
    .into_iter()
    .map(|kind| presenter.note(kind, FRONT.name, Some(27 * 60)))
    .collect();
    notes.insert(
        1,
        presenter.waiting_note(FRONT.name, "418 902".to_owned(), true),
    );

    let monitor = |id, width, height| MonitorInfo {
        id,
        name: format!("DP-{id}"),
        width,
        height,
        x: 0,
        y: 0,
        primary: id == 1,
    };
    let two_screens = [monitor(1, 1920, 1080), monitor(2, 1280, 1024)];
    serde_json::json!({
        "brands": brands(),
        "overviews": overviews,
        "notes": notes,
        "remotes": {
            "computer": presenter.session(
                &FRONT.info(),
                &two_screens,
                PermissionSet::all(),
                Some(true),
            ),
            "watching": presenter.session(
                &FRONT.info(),
                &two_screens,
                PermissionSet::view_only(),
                Some(true),
            ),
            "phone": presenter.session(
                &PIXEL.info(),
                &[monitor(1, 1080, 2400)],
                PermissionSet::all(),
                None,
            ),
        },
        "noSound": presenter.no_sound(SoundProblem::NoOutput, FRONT.name),
    })
}

#[test]
fn the_pages_are_tested_with_the_data_of_this_version() {
    let file = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(FILE);
    let made = serde_json::to_string_pretty(&samples()).unwrap() + "\n";
    if std::env::var_os("CROSSDESK_UPDATE_SAMPLES").is_some() {
        std::fs::write(&file, &made).unwrap();
    }
    let kept = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(
        kept == made,
        "the data for the pages changed: see the first lines of samples.rs"
    );
}
