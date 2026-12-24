//! Drives two apps the way their screens do.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::atomic::Ordering;
use std::sync::{Arc, Barrier};
use std::thread;
use std::time::Duration;

use cdrp_app::{Answer, AppError, Change, ConnectFailure, NewPassword, SessionNews, send_file};
use cdrp_discovery::{DiscoveredDevice, DiscoveryEvent};
use cdrp_domain::{Permission, Platform};
use cdrp_presentation::{Access, Brand, FileAction, NoteKind, Purpose, Right, Rights, Theme};
use support::{ALL_RIGHTS, Device, PASSWORD, Setup, eventually, free_port};
use zeroize::Zeroizing;

fn password() -> Option<NewPassword> {
    Some(NewPassword {
        password: Zeroizing::new(PASSWORD.to_owned()),
        rights: ALL_RIGHTS,
    })
}

fn why(failure: ConnectFailure) -> NoteKind {
    match failure {
        ConnectFailure::Note(note) => note.kind,
        ConnectFailure::Cancelled => panic!("cancelled"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn someone_asks_and_is_let_in_with_fewer_rights() {
    let desk = Device::new("Front desk PC");
    let phone = Device::new("Priya's Pixel");
    desk.app.set_access(Access::Ask, None).unwrap();

    let allow = Answer {
        allow: true,
        rights: Rights {
            files: false,
            ..ALL_RIGHTS
        },
        always: false,
    };
    let address = desk.address();
    let ((connected, screen), ask) =
        tokio::join!(phone.connect(&address, None), desk.answer(allow));
    let connected = connected.unwrap();

    assert_eq!(ask.name, "Priya's Pixel");
    match screen.news.lock().unwrap().first() {
        Some(SessionNews::Waiting(note)) => assert_eq!(note.code.as_ref(), Some(&ask.code)),
        other => panic!("both people must see the same code, but there was {other:?}"),
    }
    assert_eq!(connected.remote.name, "Front desk PC");
    assert!(connected.remote.rights.control && !connected.remote.rights.files);

    let overview = desk.overview();
    assert!(overview.ask.is_none(), "the question was answered");
    assert_eq!(overview.people.title, "1 connected");
    assert_eq!(
        *desk.told.connected.lock().unwrap(),
        ["Priya's Pixel is connected"]
    );
    let saved = phone.overview().devices.saved;
    assert_eq!(saved.first().unwrap().id, desk.app.device_id());

    let person = overview.people.persons.first().unwrap();
    desk.app
        .allow(&person.session_id, Right::Control, false)
        .unwrap();
    // A session that ends at once may not tell this any more.
    eventually(|| screen.news.lock().unwrap().len() == 2).await;
    desk.app.end_person(&person.session_id).unwrap();
    eventually(|| screen.news.lock().unwrap().len() == 3).await;
    let news = screen.news.lock().unwrap().clone();
    let only_watch = Rights {
        control: false,
        ..connected.remote.rights
    };
    assert_eq!(news.get(1), Some(&SessionNews::Rights(only_watch)));
    match news.get(2) {
        Some(SessionNews::Ended(note)) => assert_eq!(note.kind, NoteKind::EndedThere),
        other => panic!("{other:?}"),
    }
    eventually(|| desk.overview().people.persons.is_empty()).await;
    assert_eq!(
        desk.app.end_person(&person.session_id),
        Err(AppError::SessionOver)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn two_rights_that_are_switched_at_the_same_time_both_change() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let (connected, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    let _visit = connected.unwrap();
    eventually(|| !desk.app.people().persons.is_empty()).await;
    let session = desk.app.people().persons.remove(0).session_id;

    let together = Barrier::new(2);
    let switch = |right, on| {
        together.wait();
        desk.app.allow(&session, right, on).unwrap();
    };
    for on in [false, true].repeat(100) {
        thread::scope(|scope| {
            scope.spawn(|| switch(Right::Control, on));
            scope.spawn(|| switch(Right::Files, on));
        });
        let both = Rights {
            control: on,
            files: on,
            ..ALL_RIGHTS
        };
        assert_eq!(desk.app.people().persons.remove(0).rights, both);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_right_that_the_settings_switch_off_can_only_be_taken() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let (connected, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    let _visit = connected.unwrap();
    eventually(|| !desk.app.people().persons.is_empty()).await;
    let session = desk.app.people().persons.remove(0).session_id;

    desk.app.change(Change::ShareClipboard(false)).unwrap();
    let refused = desk.app.allow(&session, Right::Clipboard, true);
    let why = "This is switched off in the settings, for everyone.";
    assert_eq!(refused, Err(AppError::Invalid(why.to_owned())));
    assert!(!desk.app.people().persons.remove(0).rights.clipboard);
    desk.app.allow(&session, Right::Clipboard, false).unwrap();
    desk.app.allow(&session, Right::Files, true).unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_is_always_let_in_is_not_asked_about_until_that_is_taken_back() {
    let desk = Device::new("Front desk PC");
    let phone = Device::new("Priya's Pixel");
    desk.app.set_access(Access::Ask, None).unwrap();
    let address = desk.address();

    let always = Answer {
        allow: true,
        rights: ALL_RIGHTS,
        always: true,
    };
    let ((first, _), _) = tokio::join!(phone.connect(&address, None), desk.answer(always));
    first.unwrap().session.disconnect();
    // Found by its ID now, and nobody is asked.
    let (second, screen) = phone.connect(&desk.app.device_id(), None).await;
    assert!(second.is_ok() && desk.told.asks.lock().unwrap().len() == 1);

    let trusted = desk.overview().devices.trusted;
    desk.app.make_ask(&trusted.first().unwrap().id).unwrap();
    assert!(desk.overview().devices.trusted.is_empty());
    eventually(|| !screen.news.lock().unwrap().is_empty()).await;
    match screen.news.lock().unwrap().first() {
        Some(SessionNews::Ended(note)) => assert_eq!(note.kind, NoteKind::Removed),
        other => panic!("{other:?}"),
    }

    let decline = Answer {
        allow: false,
        ..always
    };
    let ((third, _), _) = tokio::join!(phone.connect(&address, None), desk.answer(decline));
    assert_eq!(why(third.unwrap_err()), NoteKind::Declined);
}

#[tokio::test(flavor = "multi_thread")]
async fn the_password_is_asked_only_when_it_is_needed() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    let address = desk.address();
    assert_eq!(
        desk.app.set_access(Access::OnlyPassword, None),
        Err(AppError::Invalid("Choose a password first.".to_owned()))
    );
    desk.app
        .set_access(Access::OnlyPassword, password())
        .unwrap();
    let overview = desk.overview();
    assert_eq!(overview.access.choice, Access::OnlyPassword);
    assert_eq!(overview.devices.none_trusted, "Everyone needs the password");

    let (nothing_typed, _) = laptop.connect(&address, None).await;
    assert_eq!(why(nothing_typed.unwrap_err()), NoteKind::NeedsPassword);
    let (wrong, _) = laptop.connect(&address, Some("not this one")).await;
    assert_eq!(why(wrong.unwrap_err()), NoteKind::WrongPassword);
    let (right, _) = laptop.connect(&address, Some(PASSWORD)).await;
    assert!(right.is_ok());

    desk.app.set_access(Access::Ask, None).unwrap();
    let overview = desk.overview();
    assert!(!overview.access.password_set, "it must not let anyone in");
    assert_eq!(overview.access.password_text, "None is set yet");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_hidden_mouse_pointer_stays_hidden_in_later_sessions() {
    let desk = Device::new("Front desk PC");
    desk.app
        .set_access(Access::OnlyPassword, password())
        .unwrap();
    let laptop = Device::new("Ana's laptop");
    let is_shown = || desk.pointer.load(Ordering::SeqCst);

    let (first, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    let first = first.unwrap();
    assert_eq!(first.remote.shows_pointer, Some(true));
    laptop.app.show_pointer(&first.session, false);
    eventually(|| !is_shown()).await;
    eventually(|| !laptop.app.settings().show_other_pointer).await;
    first.session.disconnect();

    let folder = laptop.folder;
    let laptop = Device::with(
        "Ana's laptop",
        Setup {
            folder,
            ..Setup::default()
        },
    );
    let (second, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    let second = second.unwrap();
    assert_eq!(second.remote.shows_pointer, Some(false));
    eventually(|| !is_shown()).await;
    laptop.app.show_pointer(&second.session, true);
    eventually(is_shown).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_last_of_several_quick_choices_about_the_pointer_is_remembered() {
    let desk = Device::new("Front desk PC");
    desk.app
        .set_access(Access::OnlyPassword, password())
        .unwrap();
    let laptop = Device::new("Ana's laptop");
    let (connected, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    let session = connected.unwrap().session;
    for round in 0..31 {
        laptop.app.show_pointer(&session, round % 2 == 1);
    }
    laptop.app.change(Change::ShareClipboard(false)).unwrap();
    let is_remembered = || {
        let settings = laptop.app.settings();
        !settings.show_other_pointer && !settings.clipboard_enabled
    };
    eventually(is_remembered).await;
    // The choices that are saved after that must not bring an earlier one back.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(is_remembered());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_setting_changed_while_a_password_is_made_stays_changed() {
    let desk = Device::new("Front desk PC");
    std::thread::scope(|scope| {
        let choosing = scope.spawn(|| desk.app.set_access(Access::OnlyPassword, password()));
        // Making the password takes about a tenth of a second.
        std::thread::sleep(Duration::from_millis(20));
        desk.app.change(Change::ShareFiles(false)).unwrap();
        choosing.join().unwrap().unwrap();
    });
    let overview = desk.overview();
    assert!(overview.access.password_set);
    assert!(!overview.settings.share_files);
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_can_connect_until_someone_may() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    assert!(!desk.app.is_reachable());
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let (session, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    session.unwrap();

    desk.app.set_access(Access::Nobody, None).unwrap();
    let overview = desk.overview();
    assert_eq!(overview.access.choice, Access::Nobody);
    assert_eq!(overview.devices.none_trusted, "Nobody can connect");
    eventually(|| desk.overview().people.persons.is_empty()).await;
    assert!(desk.overview().access.password_set, "it is kept for later");

    desk.app.resume_sharing();
    assert!(!desk.app.is_reachable(), "nobody may connect");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_port_that_is_taken_changes_nothing() {
    let desk = Device::new("Front desk PC");
    let other = Device::new("Ana's laptop");
    for device in [&desk, &other] {
        device.app.set_access(Access::Ask, None).unwrap();
    }
    let taken = Change::Port(other.port.to_string());
    let problem = desk.app.change(taken).unwrap_err().to_string();
    assert!(problem.contains("Another program uses port"), "{problem}");
    assert_eq!(desk.overview().settings.port, desk.port);
    assert!(desk.app.is_reachable());

    let free = free_port();
    desk.app.change(Change::Port(free.to_string())).unwrap();
    assert!(desk.app.is_reachable());
    assert_eq!(
        desk.overview().here.addresses,
        [format!("192.168.1.24:{free}")]
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_are_checked_kept_and_logged_once() {
    let desk = Device::new("Front desk PC");
    for wrong in [
        Change::DeviceName("  ".to_owned()),
        Change::Port("80".to_owned()),
        Change::Port("a lot".to_owned()),
    ] {
        assert!(matches!(
            desk.app.change(wrong),
            Err(AppError::Invalid(message)) if message.starts_with("Use ")
        ));
    }
    desk.app
        .change(Change::DeviceName("Reception".to_owned()))
        .unwrap();
    desk.app.change(Change::Theme(Theme::Dark)).unwrap();
    desk.app.change(Change::ShareFiles(false)).unwrap();
    desk.app.change(Change::ShareFiles(false)).unwrap();
    desk.app.set_access(Access::Ask, None).unwrap();

    let overview = desk.overview();
    assert_eq!(overview.here.name, "Reception");
    assert_eq!(overview.settings.theme, Theme::Dark);
    assert!(!overview.settings.share_files);
    assert_eq!(
        overview.activity.rows.len(),
        3,
        "{:?}",
        overview.activity.rows
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn files_go_both_ways_and_can_be_shown() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    desk.app
        .set_access(Access::OnlyPassword, password())
        .unwrap();
    let (session, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    let session = session.unwrap().session;
    let plan = laptop.folder.path().join("floor-plan.pdf");
    std::fs::write(&plan, b"not really a plan").unwrap();

    send_file(&session, &plan).await.unwrap();
    eventually(|| {
        let files = desk.overview().files;
        files
            .first()
            .is_some_and(|file| file.action == FileAction::Show)
    })
    .await;
    let received = desk.overview().files.remove(0);
    let path = desk.app.received_file(&received.id).unwrap();
    assert_eq!(std::fs::read(path).unwrap(), b"not really a plan");
    let sent = laptop.overview().files.remove(0);
    assert_eq!(
        (sent.note.as_str(), sent.action),
        ("17 bytes, sent", FileAction::Close)
    );
    assert!(laptop.app.received_file(&sent.id).is_none());

    let person = desk.overview().people.persons.remove(0).session_id;
    desk.app.send_to_person(&person, &plan).await.unwrap();
    assert_eq!(desk.overview().files.len(), 2);
    desk.app.close_file(&received.id);
    assert_eq!(desk.overview().files.len(), 1);
    assert_eq!(
        desk.app
            .send_to_person(&person, &desk.folder.path().join("no such file"))
            .await,
        Err(AppError::Failed("This file cannot be opened.".to_owned()))
    );

    session.disconnect();
    eventually(|| desk.overview().files.is_empty()).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn saved_devices_can_be_forgotten() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    desk.app
        .set_access(Access::OnlyPassword, password())
        .unwrap();
    let (session, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    session.unwrap();

    let id = desk.app.device_id();
    assert_eq!(laptop.overview().devices.saved.len(), 1);
    laptop.app.forget(&id).unwrap();
    laptop.app.forget(&id).unwrap();
    assert!(laptop.overview().devices.saved.is_empty());
    assert!(laptop.app.find(" ").is_err());
}

#[tokio::test(flavor = "multi_thread")]
async fn an_app_only_does_what_its_brand_is_for() {
    let brand = |purpose| Brand {
        purpose,
        ..Brand::default()
    };
    let viewer = Device::with_brand("Helper", brand(Purpose::Connect));
    assert!(viewer.app.set_access(Access::Ask, None).is_err());
    assert!(!viewer.app.is_reachable());

    let helped = Device::with_brand("Customer", brand(Purpose::Help));
    helped.app.set_access(Access::Ask, None).unwrap();
    let (session, _) = helped.connect(&helped.address(), None).await;
    assert_eq!(session.unwrap_err(), ConnectFailure::Cancelled);
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_is_near_once_the_app_has_stopped_looking() {
    let phone = Device::new("Priya's Pixel");
    phone.app.browse();
    phone
        .app
        .report_nearby(DiscoveryEvent::Found(DiscoveredDevice {
            instance: "till".to_owned(),
            name: "Till".to_owned(),
            fingerprint: None,
            platform: Platform::Windows,
            addresses: vec!["192.168.1.40:46464".parse().unwrap()],
        }));
    let is_listed = || {
        let near = phone.overview().devices.near;
        near.iter().any(|device| device.name == "Till")
    };
    assert!(is_listed());
    phone.app.stop_browsing();
    assert!(!is_listed(), "it can leave now without anybody telling");
}

#[tokio::test(flavor = "multi_thread")]
async fn while_nobody_can_tap_here_everybody_watches_and_keeps_the_rights() {
    let phone = Device::new("Priya's Pixel");
    let laptop = Device::new("Ana's laptop");
    phone
        .app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let changes = || phone.told.changes.load(Ordering::Relaxed);
    let before = changes();
    phone.app.set_can_be_controlled(false);
    assert_eq!(changes(), before + 1, "the pages draw it again");
    phone.app.set_can_be_controlled(false);
    assert_eq!(changes(), before + 1, "nothing is new");

    let (connected, _) = laptop.connect(&phone.address(), Some(PASSWORD)).await;
    let _visit = connected.unwrap();
    eventually(|| !phone.overview().people.persons.is_empty()).await;

    let people = phone.overview().people;
    assert_eq!(people.summary, "1 watches");
    assert_eq!(people, phone.app.people());
    let person = people.persons.first().unwrap();
    assert!(!person.controls);
    assert_eq!(person.rights, ALL_RIGHTS);

    phone.app.set_can_be_controlled(true);
    assert_eq!(phone.overview().people.summary, "1 controls");
}

#[tokio::test(flavor = "multi_thread")]
async fn who_connects_hears_the_other_device_until_that_is_not_shared_any_more() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let (connected, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    let connected = connected.unwrap();
    assert!(connected.remote.rights.hear);
    eventually(|| laptop.told.heard.swap(false, Ordering::Relaxed)).await;

    desk.app.change(Change::ShareSound(false)).unwrap();
    assert!(!desk.overview().settings.share_sound);
    eventually(|| !connected.session.permissions().allows(Permission::Sound)).await;
    let person = desk.app.people().persons.remove(0);
    assert!(!person.rights.hear && person.can_hear);
    let refused = desk.app.allow(&person.session_id, Right::Hear, true);
    let why = "This is switched off in the settings, for everyone.";
    assert_eq!(refused, Err(AppError::Invalid(why.to_owned())));

    desk.app.change(Change::ShareSound(true)).unwrap();
    desk.app
        .allow(&person.session_id, Right::Hear, true)
        .unwrap();
    laptop.told.heard.store(false, Ordering::Relaxed);
    eventually(|| laptop.told.heard.load(Ordering::Relaxed)).await;
}

/// The page has no tick for it then, on every device.
#[tokio::test(flavor = "multi_thread")]
async fn a_password_made_while_the_sound_is_not_shared_never_lets_anyone_hear() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    desk.app.change(Change::ShareSound(false)).unwrap();
    desk.app
        .set_access(Access::OnlyPassword, password())
        .unwrap();
    assert!(!desk.overview().access.password_rights.hear);

    desk.app.change(Change::ShareSound(true)).unwrap();
    let (connected, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    assert!(!connected.unwrap().remote.rights.hear);
}

#[tokio::test(flavor = "multi_thread")]
async fn what_others_may_do_leaves_out_what_the_settings_switch_off() {
    let desk = Device::new("Front desk PC");
    let phone = Device::new("Priya's Pixel");
    desk.app
        .set_access(Access::AskOrPassword, password())
        .unwrap();
    let always = Answer {
        allow: true,
        rights: ALL_RIGHTS,
        always: true,
    };
    let address = desk.address();
    let ((connected, _), _) = tokio::join!(phone.connect(&address, None), desk.answer(always));
    connected.unwrap();
    let texts = || {
        let overview = desk.overview();
        let trusted = overview.devices.trusted.first().unwrap().may.clone();
        (overview.access.password_text, trusted)
    };
    let all = texts();
    assert_eq!(
        all.0,
        "With it they see, hear, control, share the clipboard and send files"
    );
    assert_eq!(all.1, "See, hear, control, clipboard and files");

    desk.app.change(Change::ShareSound(false)).unwrap();
    assert_eq!(
        texts().0,
        "With it they see, control, share the clipboard and send files"
    );
    assert_eq!(texts().1, "See, control, clipboard and files");
    // Only the words change: the ticks come back with the switch.
    desk.app.change(Change::ShareSound(true)).unwrap();
    assert_eq!(texts(), all);
}

/// Each would play what it hears, record that and send it back.
#[tokio::test(flavor = "multi_thread")]
async fn two_devices_that_show_each_other_do_not_hear_each_other() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    for device in [&desk, &laptop] {
        device
            .app
            .set_access(Access::OnlyPassword, password())
            .unwrap();
    }
    let (there, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    let there = there.unwrap().session;
    eventually(|| laptop.told.heard.load(Ordering::Relaxed)).await;

    let (back, screen) = desk.connect(&laptop.address(), Some(PASSWORD)).await;
    let _back = back.unwrap();
    let why = "You hear Ana's laptop only while it does not hear you".to_owned();
    let no_sound = SessionNews::NoSound(Some(why));
    eventually(|| screen.news.lock().unwrap().contains(&no_sound)).await;
    assert!(!desk.told.heard.load(Ordering::Relaxed));

    there.set_sound(false);
    eventually(|| desk.told.heard.load(Ordering::Relaxed)).await;
    let heard = SessionNews::NoSound(None);
    assert_eq!(screen.news.lock().unwrap().last(), Some(&heard));
    laptop.told.heard.store(false, Ordering::Relaxed);
    there.set_sound(true);
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!laptop.told.heard.load(Ordering::Relaxed));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_cannot_record_its_sound_hears_the_other_one() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    for device in [&desk, &laptop] {
        device
            .app
            .set_access(Access::OnlyPassword, password())
            .unwrap();
    }
    laptop.told.cannot_record.store(true, Ordering::Relaxed);
    let (_there, _) = desk.connect(&laptop.address(), Some(PASSWORD)).await;
    let (_back, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    eventually(|| laptop.told.heard.load(Ordering::Relaxed)).await;

    // The same the other way round, because each device also decides by its key.
    laptop.told.cannot_record.store(false, Ordering::Relaxed);
    desk.told.cannot_record.store(true, Ordering::Relaxed);
    eventually(|| desk.told.heard.load(Ordering::Relaxed)).await;

    // Both work again. Still only one of them hears the other.
    desk.told.cannot_record.store(false, Ordering::Relaxed);
    tokio::time::sleep(Duration::from_secs(7)).await;
    for device in [&desk, &laptop] {
        device.told.heard.store(false, Ordering::Relaxed);
    }
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert!(!laptop.told.heard.load(Ordering::Relaxed));
    assert!(desk.told.heard.load(Ordering::Relaxed));
}

/// Then both begin to send at the same moment, and the one with the larger key has to stop.
#[tokio::test(flavor = "multi_thread")]
async fn two_devices_that_can_record_again_at_once_do_not_hear_each_other() {
    let desk = Device::new("Front desk PC");
    let laptop = Device::new("Ana's laptop");
    for device in [&desk, &laptop] {
        device.told.cannot_record.store(true, Ordering::Relaxed);
        device
            .app
            .set_access(Access::OnlyPassword, password())
            .unwrap();
    }
    let (_there, at_the_desk) = desk.connect(&laptop.address(), Some(PASSWORD)).await;
    let (_back, at_the_laptop) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
    for screen in [&at_the_desk, &at_the_laptop] {
        let no_sound = |news: &_| matches!(news, SessionNews::NoSound(Some(_)));
        eventually(|| screen.news.lock().unwrap().iter().any(no_sound)).await;
    }

    let together = Arc::new(Barrier::new(2));
    for device in [&desk, &laptop] {
        *device.told.records_with.lock().unwrap() = Some(together.clone());
        device.told.cannot_record.store(false, Ordering::Relaxed);
    }
    let who_hears =
        || [&desk, &laptop].map(|device| device.told.heard.swap(false, Ordering::Relaxed));
    eventually(|| who_hears() != [false, false]).await;
    // Until the sound that was on its way has arrived.
    tokio::time::sleep(Duration::from_millis(500)).await;
    who_hears();
    tokio::time::sleep(Duration::from_millis(500)).await;
    let [desk_hears, laptop_hears] = who_hears();
    assert_ne!(desk_hears, laptop_hears);
}
