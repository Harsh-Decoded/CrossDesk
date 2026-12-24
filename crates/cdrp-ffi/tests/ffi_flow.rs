//! Drives `CrossDeskCore`s the way the mobile apps do: phones that share their screen, and
//! phones that watch.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::channel;
use std::time::{Duration, Instant};

use cdrp_app::{Answer, CancellationToken, ConnectFailure, SessionNews};
use cdrp_domain::DeviceFingerprint;
use cdrp_presentation::{Access, FileAction, NoteKind, Quality, Right, Theme};
use crossdesk_ffi::*;
use support::{
    ALL_RIGHTS, Action, BrandFolder, Clock, Desktop, NoFiles, PASSWORD, Phone, Told, Watching,
    address, free_port, started, wait_until,
};

#[test]
fn phone_host_and_viewer_talk_through_the_ffi() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    let port = host.share(Access::OnlyPassword);

    let screen = Arc::new(Watching::default());
    let connection = viewer.connect(port, Some(PASSWORD), &screen);
    let session = started(connection);
    assert_eq!(session.remote().name, "Pixel");
    assert_eq!(session.remote().screens[0].label, "Screen 1, 1080 × 2400");
    wait_until(|| screen.frames.load(Ordering::SeqCst) >= 3);

    let press = FfiInputEvent::Button {
        button: FfiMouseButton::Left,
        pressed: true,
    };
    assert!(session.send_input(press).unwrap());
    wait_until(|| host.input.done.lock().unwrap().len() == 1);
    let people = host.overview().people;
    assert_eq!(people.persons[0].name, "iPad");
    assert_eq!(host.told.connected(), ["iPad is connected"]);
    assert_eq!(viewer.overview().devices.saved[0].name, "Pixel");

    let lasting = || {
        let people = host.overview().people;
        host.appearance.lasting_notice(people).text
    };
    assert_eq!(lasting(), "It can tap, type and hear.");
    host.core.set_can_be_controlled(false);
    assert_eq!(lasting(), "It can watch and hear.");
    host.core.set_can_be_controlled(true);

    let only_watch = people.persons[0].rights.with(Right::Control, false);
    let visit = people.persons[0].session_id.clone();
    let control = |on| host.core.allow(visit.clone(), Right::Control, on);
    control(false).unwrap();
    wait_until(|| session.remote().rights == only_watch);
    wait_until(|| screen.news() == [SessionNews::Rights(only_watch)]);
    // The press is over, but the phone must not carry it out.
    let released =
        |event: &FfiInputEvent| matches!(event, FfiInputEvent::Button { pressed: false, .. });
    wait_until(|| host.input.let_go.lock().unwrap().iter().any(released));
    assert_eq!(host.input.done.lock().unwrap().len(), 1);

    viewer.core.disconnect();
    wait_until(|| host.overview().people.persons.is_empty());
    assert!(!session.is_active());
    assert_eq!(
        host.core.end_person(visit),
        Err(FfiError::Failed("That session is over.".to_owned()))
    );

    // Nobody is asked there, and an empty password is none.
    match viewer.connect(port, Some(""), &screen) {
        Connection::Refused { note } => assert_eq!(note.kind, NoteKind::NeedsPassword),
        other => panic!("{other:?}"),
    }
    host.core.stop_sharing();
    assert!(!host.core.is_reachable());
}

#[test]
fn a_phone_hears_another_one_while_the_app_is_open_and_the_sound_is_on() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    let port = host.share(Access::OnlyPassword);
    let screen = Arc::new(Watching::default());
    let session = started(viewer.connect(port, Some(PASSWORD), &screen));
    assert!(session.remote().rights.hear);
    viewer.loudspeaker.hears_more();

    let is_silent = || {
        !host.music.is_recorded.load(Ordering::SeqCst)
            && !viewer.loudspeaker.is_open.load(Ordering::SeqCst)
    };
    session.set_sound(false);
    wait_until(is_silent);
    // Coming back to the app does not switch it on.
    viewer.core.set_visible(false);
    viewer.core.set_visible(true);
    std::thread::sleep(Duration::from_millis(300));
    assert!(is_silent());
    session.set_sound(true);
    viewer.loudspeaker.hears_more();

    viewer.core.set_visible(false);
    wait_until(is_silent);
    // A session that starts while the app is not on the screen takes the sound from no other app.
    let before = viewer.loudspeaker.started.load(Ordering::SeqCst);
    let a_while = Duration::from_millis(300);
    let is_slow: Action = Box::new(move || std::thread::sleep(a_while));
    *viewer.told.at_change.lock().unwrap() = Some(is_slow);
    let session = started(viewer.connect(port, Some(PASSWORD), &screen));
    std::thread::sleep(a_while);
    assert_eq!(viewer.loudspeaker.started.load(Ordering::SeqCst), before);
    viewer.core.set_visible(true);
    viewer.loudspeaker.hears_more();

    host.core.share_sound(false).unwrap();
    wait_until(is_silent);
    assert!(session.is_active() && !session.remote().rights.hear);
}

#[test]
fn a_phone_that_may_not_record_its_sound_is_still_seen() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    host.music.is_refused.store(true, Ordering::SeqCst);
    let port = host.share(Access::OnlyPassword);
    let screen = Arc::new(Watching::default());
    let session = started(viewer.connect(port, Some(PASSWORD), &screen));
    let why = "The sound of Pixel cannot be recorded".to_owned();
    let no_sound = SessionNews::NoSound(Some(why));
    wait_until(|| screen.news().contains(&no_sound));
    let seen = screen.frames.load(Ordering::SeqCst);
    wait_until(|| screen.frames.load(Ordering::SeqCst) > seen);
    assert!(session.is_active());
    let tries = [&host.music.started, &host.music.stopped].map(|it| it.load(Ordering::SeqCst));
    assert_eq!(tries[0], tries[1], "each try is ended");

    host.music.is_refused.store(false, Ordering::SeqCst);
    viewer.loudspeaker.hears_more();
    assert_eq!(screen.news().last(), Some(&SessionNews::NoSound(None)));
}

/// During a call on the phone that listens.
#[test]
fn the_sound_waits_while_something_else_has_the_loudspeakers() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    let port = host.share(Access::OnlyPassword);
    let screen = Arc::new(Watching::default());
    let _session = started(viewer.connect(port, Some(PASSWORD), &screen));
    let speaker = &viewer.loudspeaker;
    speaker.hears_more();

    speaker.is_taken.store(true, Ordering::SeqCst);
    let asked = speaker.asked.load(Ordering::SeqCst);
    std::thread::sleep(Duration::from_secs(1));
    let asked = speaker.asked.load(Ordering::SeqCst) - asked;
    assert!((1..=101).contains(&asked), "{asked} times in a second");
    speaker.is_taken.store(false, Ordering::SeqCst);
    speaker.hears_more();
    assert_eq!(screen.news(), [], "the network is not to blame");
}

#[test]
fn weak_passwords_are_rejected() {
    let phone = Phone::new("Pixel");
    phone.prepare(free_port());
    let short = "Use at least 8 characters.".to_owned();
    assert_eq!(
        phone
            .core
            .set_access(Access::OnlyPassword, Some("short".to_owned()), ALL_RIGHTS),
        Err(FfiError::Invalid(short.clone()))
    );
    assert!(!phone.overview().access.password_set);
    assert!(!phone.core.is_reachable());

    let problem = |password: &str, repeated: &str| {
        phone
            .appearance
            .password_problem(password.to_owned(), repeated.to_owned())
    };
    assert_eq!(problem("short", "short"), Some(short));
    assert_eq!(problem(PASSWORD, PASSWORD), None);
}

#[test]
fn cancelling_closes_the_hosts_question_and_silences_the_app() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    let port = host.share(Access::Ask);
    let screen = Arc::new(Watching::default());

    std::thread::scope(|scope| {
        let connecting = scope.spawn(|| viewer.connect(port, None, &screen));
        wait_until(|| host.overview().ask.is_some() && !screen.news().is_empty());
        let heard_before_cancel = screen.heard();
        viewer.core.disconnect();

        assert!(matches!(connecting.join().unwrap(), Connection::Cancelled));
        wait_until(|| host.overview().ask.is_none());
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(screen.heard(), heard_before_cancel);
    });
    assert!(host.overview().people.persons.is_empty());
}

#[test]
fn a_new_connection_replaces_the_one_waiting_for_an_answer() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    let port = host.share(Access::AskOrPassword);

    std::thread::scope(|scope| {
        let first = scope.spawn(|| viewer.connect(port, None, &Arc::default()));
        wait_until(|| host.overview().ask.is_some());
        let second = viewer.connect(port, Some(PASSWORD), &Arc::default());

        assert!(matches!(first.join().unwrap(), Connection::Cancelled));
        started(second);
    });
    wait_until(|| host.overview().ask.is_none());
    wait_until(|| host.overview().people.persons.len() == 1);
    viewer.core.disconnect();
    wait_until(|| host.overview().people.persons.is_empty());
}

#[test]
fn a_new_connection_ends_the_session_being_shown_and_silences_its_page() {
    let hosts = [Phone::new("Pixel"), Phone::new("Old phone")];
    let ports = [&hosts[0], &hosts[1]].map(|host| host.share(Access::OnlyPassword));
    let viewer = Phone::new("iPad");
    let old_page = Arc::new(Watching::default());
    let old_session = started(viewer.connect(ports[0], Some(PASSWORD), &old_page));
    wait_until(|| old_page.frames.load(Ordering::SeqCst) >= 1);

    let session = started(viewer.connect(ports[1], Some(PASSWORD), &Arc::default()));
    let heard = old_page.heard();
    assert!(!old_session.is_active());
    wait_until(|| hosts[0].overview().people.persons.is_empty());
    // The old session is really over when nobody holds its page any more.
    drop(old_session);
    wait_until(|| Arc::strong_count(&old_page) == 1);
    assert_eq!(old_page.heard(), heard);
    assert!(session.is_active());
}

#[test]
fn desktop_viewer_cancelling_closes_the_phones_question() {
    let host = Phone::new("Pixel");
    let port = host.share(Access::Ask);

    let desktop = Desktop::new();
    // Closing the session window cancels its connection this way.
    let cancel = CancellationToken::new();
    let result = std::thread::scope(|scope| {
        scope.spawn(|| {
            wait_until(|| host.overview().ask.is_some());
            cancel.cancel();
        });
        let screen = Arc::new(Watching::default());
        let address = address(port);
        let connecting = desktop.app.connect(&address, None, screen, &cancel);
        desktop.runtime.block_on(connecting)
    });

    assert_eq!(result.unwrap_err(), ConnectFailure::Cancelled);
    wait_until(|| host.overview().ask.is_none());
    assert!(host.overview().people.persons.is_empty());
}

#[test]
fn disconnect_stops_a_connection_still_being_made() {
    let viewer = Phone::new("iPad");
    let started = Instant::now();
    std::thread::scope(|scope| {
        // Nothing listens there: without Cancel this would wait for the network timeout.
        let connecting = scope.spawn(|| viewer.connect(free_port(), None, &Arc::default()));
        std::thread::sleep(Duration::from_millis(200));
        viewer.core.disconnect();
        assert!(matches!(connecting.join().unwrap(), Connection::Cancelled));
    });
    assert!(started.elapsed() < Duration::from_secs(2));
}

#[test]
fn someone_is_let_in_after_a_question() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    let port = host.share(Access::Ask);
    let screen = Arc::new(Watching::default());

    std::thread::scope(|scope| {
        let connecting = scope.spawn(|| viewer.connect(port, None, &screen));
        wait_until(|| !host.told.asks().is_empty());
        let ask = host.told.asks().remove(0);
        assert_eq!(ask.title, "iPad wants to connect");
        let answer = Answer {
            allow: true,
            rights: ALL_RIGHTS,
            always: true,
        };
        host.core.answer(ask.id, answer);
        let session = started(connecting.join().unwrap());
        assert_eq!(session.code(), ask.code);
        match screen.news().first() {
            Some(SessionNews::Waiting(note)) => assert_eq!(note.code, Some(ask.code)),
            other => panic!("{other:?}"),
        }
    });

    let trusted = host.overview().devices.trusted.remove(0);
    assert_eq!(trusted.name, "iPad");
    host.core.make_ask(trusted.id).unwrap();
    wait_until(|| screen.ended() == Some(NoteKind::Removed));
}

#[test]
fn who_ends_a_session_hears_how_long_it_was() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    let port = host.share(Access::OnlyPassword);
    let screen = Arc::new(Watching::default());
    let session = started(viewer.connect(port, Some(PASSWORD), &screen));

    session.end();
    wait_until(|| screen.ended() == Some(NoteKind::EndedHere));
    match screen.news().last() {
        Some(SessionNews::Ended(note)) => {
            assert!(note.text.starts_with("You were connected to Pixel for"));
        }
        other => panic!("{other:?}"),
    }
    wait_until(|| host.overview().people.persons.is_empty());
    assert!(!session.is_active());
}

#[test]
fn two_people_see_one_phone_and_one_leaves() {
    let host = Phone::new("Pixel");
    let port = host.share(Access::OnlyPassword);
    let viewers = [Phone::new("iPad"), Phone::new("Old phone")];
    let screens: [Arc<Watching>; 2] = Default::default();
    for (viewer, screen) in viewers.iter().zip(&screens) {
        started(viewer.connect(port, Some(PASSWORD), screen));
        wait_until(|| screen.frames.load(Ordering::SeqCst) >= 3);
    }
    assert_eq!(host.overview().people.title, "2 connected");
    assert_eq!(host.camera.created.load(Ordering::SeqCst), 1);
    assert!(
        screens
            .iter()
            .all(|screen| screen.began_with_keyframe.load(Ordering::SeqCst))
    );

    let [leaving, staying] = &viewers;
    leaving.core.disconnect();
    wait_until(|| host.overview().people.persons.len() == 1);
    let seen = screens[1].frames.load(Ordering::SeqCst);
    wait_until(|| screens[1].frames.load(Ordering::SeqCst) >= seen + 3);
    assert_eq!(host.camera.stopped.load(Ordering::SeqCst), 0);

    staying.core.disconnect();
    wait_until(|| host.camera.stopped.load(Ordering::SeqCst) == 1);
}

#[test]
fn a_file_can_be_stopped() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    let port = host.share(Access::OnlyPassword);
    let session = started(viewer.connect(port, Some(PASSWORD), &Arc::default()));

    // Large enough to be still on its way when Cancel is pressed.
    let film = viewer.folder.path().join("film.mp4");
    std::fs::File::create(&film)
        .unwrap()
        .set_len(2_000_000_000)
        .unwrap();
    std::thread::scope(|scope| {
        let sending = scope.spawn(|| session.send_file(film.display().to_string()));
        wait_until(|| !host.overview().files.is_empty());
        let row = viewer.overview().files.remove(0);
        assert_eq!((row.action, row.busy), (FileAction::Cancel, true));
        session.stop_file(row.id);
        assert_eq!(sending.join().unwrap(), Ok(()));
    });
    for phone in [&host, &viewer] {
        wait_until(|| phone.overview().files[0].note == "Stopped");
    }
    let row = host.overview().files.remove(0);
    host.core.close_file(row.id);
    assert!(host.overview().files.is_empty());
    assert!(host.received_files().is_empty(), "no half file stays");
    assert!(session.is_active(), "the session goes on");

    let missing = viewer.folder.path().join("no such file");
    assert_eq!(
        session.send_file(missing.display().to_string()),
        Err(FfiError::Failed("This file cannot be opened.".to_owned()))
    );
}

fn refused<T>(result: Result<T, FfiError>) -> bool {
    matches!(result, Err(FfiError::Invalid(why)) if why.contains("background thread"))
}

#[test]
fn a_call_that_takes_long_is_refused_inside_a_callback() {
    let phone = Phone::new("Pixel");
    let port = phone.share(Access::OnlyPassword);
    let viewer = Phone::new("iPad");
    let (answers, answer) = channel();
    let call_inside = || -> Action {
        let (core, answers) = (phone.core.clone(), answers.clone());
        Box::new(move || {
            let result = core.set_access(Access::Nobody, None, ALL_RIGHTS);
            answers.send(refused(result)).unwrap();
        })
    };

    // In the thread of this test, which only changes a setting.
    *phone.told.at_change.lock().unwrap() = Some(call_inside());
    phone.core.use_theme(Theme::Dark).unwrap();
    assert!(answer.try_recv().unwrap());
    // In the thread that takes the pictures.
    *phone.camera.at_start.lock().unwrap() = Some(call_inside());
    let session = started(viewer.connect(port, Some(PASSWORD), &Arc::default()));
    assert!(answer.recv().unwrap());

    // All other callbacks run on the threads of a runtime.
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _inside = runtime.enter();
    let screen = Arc::new(Watching::default());
    assert!(refused(viewer.core.connect(address(port), None, screen)));
    assert!(refused(session.send_file("film.mp4".to_owned())));
    assert!(
        session.is_active(),
        "the session on the screen is still there"
    );
}

#[test]
fn the_brand_comes_from_the_phone() {
    let brand = r##"{"name": "Oakfen Health", "color": "#7A3FF2", "logo": "oakfen.svg",
        "font": "Lexend", "help": "IT desk, 0113 496 0021"}"##;
    let logo = r#"<svg viewBox="0 0 10 10"><path d="M1 1h8v8z"/></svg>"#;
    let appearance = |brand: &str| {
        let folder = BrandFolder::default()
            .with("brand.json", brand)
            .with("oakfen.svg", logo)
            .with("Lexend.ttf", "a font");
        Appearance::new(Arc::new(folder), Arc::new(Clock))
    };

    let oakfen = appearance(brand);
    assert_eq!(oakfen.look().company, "Oakfen Health");
    assert_eq!(oakfen.look().light.fill.argb(), 0xff7a_3ff2);
    assert_eq!(oakfen.logo_shapes()[0].steps.len(), 4);
    assert_eq!(oakfen.fonts()[0].family, "Lexend");
    assert!(oakfen.words().company == "Oakfen Health");
    assert!(oakfen.cannot_start().starts_with("Oakfen Health could"));
    let notice = oakfen.lasting_notice(Default::default());
    assert_eq!(notice.action.as_deref(), Some("Turn off"));
    assert!(oakfen.stopped_by_android_notice().text.contains("Oakfen"));
    assert!(oakfen.android_hints().after_restart.contains("Oakfen"));

    // Without a logo there is nothing to draw, and a broken file never stops the app.
    assert!(appearance(r#"{"name": "A"}"#).logo_shapes().is_empty());
    assert_eq!(appearance("{").look().company, "CrossDesk");
    let own = Appearance::new(Arc::new(NoFiles), Arc::new(Clock));
    assert!(!own.logo_shapes().is_empty());
}

#[test]
fn a_device_that_the_phone_saw_itself_is_listed_and_found() {
    let phone = Phone::new("iPhone");
    let fingerprint = "ab".repeat(32);
    let known = fingerprint.parse::<DeviceFingerprint>().unwrap();
    let id = known.device_id().to_string();
    phone.core.found(Announcement {
        instance: "studio".to_owned(),
        name: "Studio".to_owned(),
        platform: "windows".to_owned(),
        fingerprint: Some(fingerprint),
        addresses: vec!["192.168.1.24:46464".to_owned()],
    });
    let near = phone.overview().devices.near;
    assert_eq!(
        (near[0].id.clone(), near[0].address.as_str()),
        (id.clone(), "192.168.1.24")
    );
    let one = Found::One {
        id: id.clone(),
        name: "Studio".to_owned(),
        platform: "windows".to_owned(),
    };
    assert_eq!(phone.core.find("studio".to_owned()), Ok(one));
    let note = phone.core.connecting_note(id.clone());
    assert_eq!(note.title, "Connecting to Studio");

    // Another one with the same name: the person has to choose.
    phone.core.found(Announcement {
        instance: "second".to_owned(),
        name: "Studio".to_owned(),
        platform: "linux".to_owned(),
        fingerprint: None,
        addresses: vec!["192.168.1.25:46464".to_owned()],
    });
    match phone.core.find("Studio".to_owned()).unwrap() {
        Found::Several { ids } => assert!(ids.len() == 2 && ids.contains(&id)),
        one => panic!("{one:?}"),
    }

    phone.core.lost("studio".to_owned());
    phone.core.lost("second".to_owned());
    assert!(phone.overview().devices.near.is_empty());
    assert!(phone.core.find("  ".to_owned()).is_err());
}

#[test]
fn an_app_that_cannot_start_says_what_to_do() {
    let appearance = Appearance::new(Arc::new(NoFiles), Arc::new(Clock));
    let folder = tempfile::tempdir().unwrap();
    let not_a_folder = folder.path().join("a file");
    std::fs::write(&not_a_folder, "").unwrap();
    let core = CrossDeskCore::new(
        not_a_folder.display().to_string(),
        "Pixel".to_owned(),
        None,
        None,
        appearance.clone(),
        Arc::new(Told::default()),
        None,
    );
    assert_eq!(
        core.err(),
        Some(FfiError::Failed(appearance.cannot_start()))
    );
}

/// An iPhone: its app Files shows one folder of the app, and nothing else of it.
#[test]
fn received_files_go_where_the_phone_shows_them() {
    let folder = tempfile::tempdir().unwrap();
    let (data, visible) = (folder.path().join("data"), folder.path().join("visible"));
    std::fs::create_dir_all(data.join("Downloads")).unwrap();
    std::fs::write(data.join("Downloads").join("plan.pdf"), "from 1.3.2").unwrap();
    let core = CrossDeskCore::new(
        data.display().to_string(),
        "iPhone".to_owned(),
        None,
        None,
        Appearance::new(Arc::new(NoFiles), Arc::new(Clock)),
        Arc::new(Told::default()),
        Some(DownloadPlace::Folder {
            path: visible.display().to_string(),
        }),
    )
    .unwrap();
    core.use_theme(Theme::Dark).unwrap();

    let shown = core.overview(Vec::new()).settings.download_folder;
    assert_eq!(shown, visible.display().to_string());
    let files = std::fs::read_dir(&visible).unwrap().flatten();
    let names: Vec<_> = files.map(|file| file.file_name()).collect();
    assert_eq!(names, ["plan.pdf"], "neither settings nor keys");
    assert!(data.join("settings.json").exists());
}

#[test]
fn settings_are_kept() {
    let phone = Phone::new("Pixel");
    phone.core.share_clipboard(false).unwrap();
    phone.core.share_files(false).unwrap();
    phone.core.use_theme(Theme::Dark).unwrap();
    phone.core.use_port("5000".to_owned()).unwrap();
    assert!(phone.core.use_port("80".to_owned()).is_err());

    let again = phone.restart();
    let overview = again.overview();
    let settings = &overview.settings;
    assert!(!settings.share_clipboard && !settings.share_files);
    assert_eq!((settings.theme, settings.port), (Theme::Dark, 5000));
    // The address with a network card in it is not one that others could type.
    assert_eq!(overview.here.addresses, ["192.168.1.24:5000"]);
    assert_eq!(overview.activity.rows[0].at, "Today 09:14");
}

#[test]
fn quality_reaches_the_screen_of_the_phone() {
    let host = Phone::new("Pixel");
    let viewer = Phone::new("iPad");
    let port = host.share(Access::OnlyPassword);
    let session = started(viewer.connect(port, Some(PASSWORD), &Arc::default()));
    assert_eq!(
        session.remote().shows_pointer,
        None,
        "a phone has no pointer"
    );
    session.set_quality(Quality::Sharp);
    wait_until(|| *host.camera.settings.lock().unwrap() == Some((24, 20_000)));
}

#[test]
fn the_pointer_of_a_computer_stays_hidden_after_the_app_was_closed() {
    let desktop = Desktop::new();
    let port = desktop.share();
    let is_shown = || desktop.pointer.load(Ordering::SeqCst);
    let visit = |phone: &Phone| started(phone.connect(port, Some(PASSWORD), &Arc::default()));

    let phone = Phone::new("Pixel");
    let session = visit(&phone);
    assert_eq!(session.remote().shows_pointer, Some(true));
    phone.core.show_pointer(session.clone(), false);
    wait_until(|| !is_shown());
    session.end();
    drop(session);

    let again = phone.restart();
    let session = visit(&again);
    assert_eq!(session.remote().shows_pointer, Some(false));
    wait_until(|| !is_shown());
    again.core.show_pointer(session, true);
    wait_until(is_shown);
}
