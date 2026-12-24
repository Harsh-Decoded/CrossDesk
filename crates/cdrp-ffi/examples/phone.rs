//! Acts like the phone apps from a terminal, for scenario tests on a desktop. It drives
//! `CrossDeskCore` exactly as Android and iOS do.
//!
//!   phone prepare-host <data folder> <password>   gives a host its unattended password
//!   phone connect <address> [password]            connects like the Connect button
//!
//! While connected it prints what the app would show, one line each: `awaiting <code>`,
//! `live`, `picture`, `ended <title>`, `failed <title>`, `cancelled`, and for each line about
//! files `file <name> | <note> | <button>`, or `file gone`. It stays open, like the app, until
//! standard input closes, and reads these buttons from there: `cancel` (Cancel and Disconnect),
//! `offer <path>` (chooses a file), `paste` and `save`. Saved files go to `$PHONE_DOWNLOADS`.
#![allow(clippy::print_stdout)]

use std::error::Error;
use std::fs::File;
use std::io::{BufRead, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use cdrp_app::SessionNews;
use cdrp_presentation::{FileRow, LocalTime};
use cdrp_security::PasswordVerifier;
use cdrp_storage::{AppPaths, SettingsStore};
use crossdesk_ffi::{
    AppListener, Appearance, ChosenContents, ChosenFile, ClipboardBridge, Connection,
    CrossDeskCore, DownloadPlace, FfiFrame, PhoneClock, PhoneFiles, RemoteSession, SessionScreen,
};

/// Prints what the phone app would show.
#[derive(Default)]
struct Screen {
    saw_picture: AtomicBool,
}

impl SessionScreen for Screen {
    fn on_frame(&self, _frame: FfiFrame) {
        if !self.saw_picture.swap(true, Ordering::SeqCst) {
            println!("picture");
        }
    }

    fn on_news(&self, news: SessionNews) {
        match news {
            SessionNews::Waiting(note) => println!("awaiting {}", note.code.unwrap_or_default()),
            SessionNews::Ended(note) => println!("ended {}", note.title),
            SessionNews::Rights(_) | SessionNews::ClipboardReceived | SessionNews::NoSound(_) => {}
        }
    }
}

/// The parts of a phone that these scenarios do not need.
struct PlainPhone;

impl PhoneFiles for PlainPhone {
    fn read(&self, _file_name: String) -> Option<Vec<u8>> {
        None
    }
}

impl PhoneClock for PlainPhone {
    fn now(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_secs())
            .unwrap_or(0)
    }

    /// No scenario looks at a time.
    fn local(&self, _unix_time: u64) -> LocalTime {
        LocalTime {
            year: 2026,
            month: 1,
            day: 1,
            hour: 0,
            minute: 0,
        }
    }
}

impl ClipboardBridge for PlainPhone {
    fn read_text(&self) -> Option<String> {
        None
    }
    fn write_text(&self, _text: String) {}
}

impl AppListener for PlainPhone {
    fn changed(&self) {}

    fn file(&self, row: FileRow) {
        if row.over {
            println!("file gone");
        } else {
            println!("file {} | {} | {}", row.name, row.note, row.action_label);
        }
    }
}

/// A file on this computer that counts as one of the phone.
struct ChosenHere(File);

impl ChosenContents for ChosenHere {
    fn read(&self, start: u64, length: u32) -> Option<Vec<u8>> {
        let mut file = &self.0;
        file.seek(SeekFrom::Start(start)).ok()?;
        let mut bytes = Vec::new();
        file.take(length.into()).read_to_end(&mut bytes).ok()?;
        Some(bytes)
    }

    fn let_go(&self) {
        println!("file let go");
    }
}

fn choose(path: &Path) -> std::io::Result<ChosenFile> {
    let file = File::open(path)?;
    Ok(ChosenFile {
        name: path.file_name().unwrap_or_default().display().to_string(),
        size: file.metadata()?.len(),
        modified: None,
        contents: Arc::new(ChosenHere(file)),
    })
}

/// Presses a button of the session.
fn press(button: &str, session: &RemoteSession) {
    match button.split_once(' ').unwrap_or((button, "")) {
        ("offer", path) => match choose(Path::new(path)) {
            Ok(file) if session.can_offer_files() => session.offer_files(vec![file]),
            Ok(_) => {}
            Err(error) => println!("no file: {error}"),
        },
        ("paste", _) => session.paste_files(),
        ("save", _) => session.save_files(None),
        _ => println!("no such button"),
    }
}

/// Writes the settings a host finds when it starts.
fn prepare_host(folder: &str, password: &str) -> Result<(), Box<dyn Error>> {
    let store = SettingsStore::new(AppPaths::in_folder(Path::new(folder)).settings_file());
    let mut settings = store.load()?;
    settings.device_name = "Host".to_owned();
    settings.unattended_password = Some(PasswordVerifier::create(password)?);
    store.save(&settings)?;
    Ok(())
}

fn connect(address: &str, password: Option<&str>) -> Result<(), Box<dyn Error>> {
    let folder = tempfile::tempdir()?;
    let phone = CrossDeskCore::new(
        folder.path().display().to_string(),
        "Phone".to_owned(),
        Some(Arc::new(PlainPhone)),
        None,
        Appearance::new(Arc::new(PlainPhone), Arc::new(PlainPhone)),
        Arc::new(PlainPhone),
        std::env::var("PHONE_DOWNLOADS")
            .ok()
            .map(|path| DownloadPlace::Folder { path }),
    )?;
    let buttons = Arc::clone(&phone);
    let shown = Arc::new(OnceLock::<Arc<RemoteSession>>::new());
    let session = Arc::clone(&shown);
    let input = std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            match (line.trim(), session.get()) {
                ("cancel", _) => buttons.disconnect(),
                (button, Some(session)) => press(button, session),
                _ => println!("no session yet"),
            }
        }
    });

    let screen = Arc::new(Screen::default());
    match phone.connect(address.to_owned(), password.map(str::to_owned), screen)? {
        Connection::Started { session } => {
            let _ = shown.set(Arc::clone(&session));
            println!("live");
            while session.is_active() {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        Connection::Refused { note } => println!("failed {}", note.title),
        Connection::Cancelled => println!("cancelled"),
    }
    // The app stays open after Cancel. Quitting at once could stop the connection before
    // its goodbye reaches the host, and the host would only notice after the idle timeout.
    let _ = input.join();
    Ok(())
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>()[..] {
        ["prepare-host", folder, password] => prepare_host(folder, password),
        ["connect", address] => connect(address, None),
        ["connect", address, password] => connect(address, Some(password)),
        _ => Err(
            "usage: phone prepare-host <folder> <password> | connect <address> [password]".into(),
        ),
    }
}
