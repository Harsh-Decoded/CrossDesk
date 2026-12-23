//! The Wayland screen-sharing portal against a real desktop: the dialog a person answers,
//! and what happens when the viewer gives up while it is open. Needs a GNOME session, so the
//! tests are ignored by default:
//!
//!   scripts/headless-gnome.sh cargo test -p cdrp-platform --test wayland_portal -- --ignored
//!
//! `CROSSDESK_PYTHON` names a Python with the Atspi bindings if `python3` has none.
#![cfg(target_os = "linux")]
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::process::Command;
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use cdrp_application::CancellationToken;
use cdrp_application::ports::{MediaError, VideoSource, VideoSourceFactory};
use cdrp_domain::{InputEvent, NormalizedPoint, VideoSettings};
use cdrp_media::{DecodedImage, H264Decoder};
use cdrp_platform::{CodecLibrary, HostAdapters, PlatformConfig, host_adapters};

/// Dialogs of two tests would mix: run one at a time.
static ONE_DIALOG_AT_A_TIME: Mutex<()> = Mutex::new(());

/// A failed test must not block the others, so a poisoned lock is still a lock.
fn one_dialog_at_a_time() -> std::sync::MutexGuard<'static, ()> {
    ONE_DIALOG_AT_A_TIME
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Answers or counts the dialogs through the accessibility bus, as a person would see them.
fn dialog(command: &str, argument: &str) -> String {
    let python = std::env::var("CROSSDESK_PYTHON").unwrap_or_else(|_| "python3".to_owned());
    let script = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../scripts/portal-dialog.py"
    );
    let output = Command::new(python)
        .args([script, command, argument])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "portal-dialog.py {command} {argument}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

fn wayland_adapters(folder: &tempfile::TempDir) -> HostAdapters {
    let adapters = host_adapters(&PlatformConfig {
        data_dir: folder.path().to_path_buf(),
        test_pattern: false,
        codec: CodecLibrary::built_in(),
    });
    assert!(adapters.warning.is_none(), "{:?}", adapters.warning);
    adapters
}

fn wayland_video(folder: &tempfile::TempDir) -> Arc<dyn VideoSourceFactory> {
    wayland_adapters(folder).video
}

type Opening = JoinHandle<Result<Box<dyn VideoSource>, MediaError>>;

/// Opens the screen on a thread, as the host does, and waits for exactly one dialog.
fn open_screen(video: &Arc<dyn VideoSourceFactory>, cancel: &CancellationToken) -> Opening {
    let (video, cancel) = (Arc::clone(video), cancel.clone());
    let opening = std::thread::spawn(move || video.create(&cancel));
    let deadline = Instant::now() + Duration::from_secs(10);
    while dialog("count", "") != "1" {
        if opening.is_finished() {
            let ended = opening.join().unwrap().map(|_| "a screen");
            panic!("opening ended before any dialog showed: {ended:?}");
        }
        assert!(
            Instant::now() < deadline,
            "no screen-sharing dialog appeared"
        );
        std::thread::sleep(Duration::from_millis(100));
    }
    opening
}

/// The viewer gives up while the dialog is open: the dialog must go, at once.
fn give_up(opening: Opening, cancel: &CancellationToken) {
    let gave_up = Instant::now();
    cancel.cancel();
    assert!(matches!(
        opening.join().unwrap(),
        Err(MediaError::Cancelled)
    ));
    assert!(gave_up.elapsed() < Duration::from_secs(3));
    dialog("wait-count", "0");
}

#[test]
#[ignore = "needs a GNOME session: scripts/headless-gnome.sh"]
fn giving_up_closes_the_screen_sharing_dialog() {
    let _one = one_dialog_at_a_time();
    let folder = tempfile::tempdir().unwrap();
    let video = wayland_video(&folder);
    let cancel = CancellationToken::new();

    let opening = open_screen(&video, &cancel);
    give_up(opening, &cancel);
}

#[test]
#[ignore = "needs a GNOME session: scripts/headless-gnome.sh"]
fn after_giving_up_the_next_request_shows_one_dialog_and_shares_the_screen() {
    let _one = one_dialog_at_a_time();
    let folder = tempfile::tempdir().unwrap();
    let video = wayland_video(&folder);
    let cancelled = CancellationToken::new();
    give_up(open_screen(&video, &cancelled), &cancelled);

    // A new viewer: exactly one dialog, and sharing works once the person allows it.
    let opening = open_screen(&video, &CancellationToken::new());
    dialog("share", "");
    let mut source = opening.join().unwrap().unwrap();
    let monitor = source.monitors().unwrap().remove(0);
    source.start(monitor.id, VideoSettings::default()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let frame = loop {
        if let Some(frame) = source.next_frame().unwrap() {
            break frame;
        }
        assert!(
            Instant::now() < deadline,
            "no picture from the shared screen"
        );
    };
    assert!(frame.keyframe);
    source.stop();
}

#[test]
#[ignore = "needs a GNOME session: scripts/headless-gnome.sh"]
fn declining_reads_as_permission_denied() {
    let _one = one_dialog_at_a_time();
    let folder = tempfile::tempdir().unwrap();
    let video = wayland_video(&folder);

    let opening = open_screen(&video, &CancellationToken::new());
    dialog("press", "Cancel");
    assert!(matches!(
        opening.join().unwrap(),
        Err(MediaError::PermissionDenied)
    ));
    dialog("wait-count", "0");
}

/// Waits for the shared screen's first picture.
fn first_picture(source: &mut Box<dyn VideoSource>) {
    let monitor = source.monitors().unwrap().remove(0);
    source.start(monitor.id, VideoSettings::default()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    while source.next_frame().unwrap().is_none() {
        assert!(
            Instant::now() < deadline,
            "no picture from the shared screen"
        );
    }
}

#[test]
#[ignore = "needs a GNOME session: scripts/headless-gnome.sh"]
fn the_next_viewer_after_one_left_gets_the_screen_without_being_asked_again() {
    let _one = one_dialog_at_a_time();
    let folder = tempfile::tempdir().unwrap();
    let video = wayland_video(&folder);

    let opening = open_screen(&video, &CancellationToken::new());
    dialog("share", "");
    let mut first = opening.join().unwrap().unwrap();
    first_picture(&mut first);
    first.stop();
    drop(first);

    // The saved permission (restore token) lets the portal skip the dialog.
    let mut second = video.create(&CancellationToken::new()).unwrap();
    assert_eq!(dialog("count", ""), "0");
    first_picture(&mut second);
    second.stop();
}

/// What one viewer of the shared screen sees.
struct Viewer {
    source: Box<dyn VideoSource>,
    decoder: H264Decoder,
    picture: Option<DecodedImage>,
}

impl Viewer {
    fn new(source: Box<dyn VideoSource>) -> Self {
        let mut viewer = Self {
            source,
            decoder: H264Decoder::new(&CodecLibrary::built_in()).unwrap(),
            picture: None,
        };
        viewer.choose_screen(0);
        viewer
    }

    fn choose_screen(&mut self, screen: u32) {
        let settings = VideoSettings::default();
        self.source.start(screen, settings).unwrap();
        self.picture = None;
    }

    fn look(&mut self) {
        if let Some(frame) = self.source.next_frame().unwrap()
            && let Some(picture) = self.decoder.decode(&frame.data).unwrap()
        {
            self.picture = Some(picture);
        }
    }
}

/// A place on the screen, from 0 to 1.
type Place = (f32, f32);

/// Where the pictures of the two viewers differ.
fn differences(one: &DecodedImage, other: &DecodedImage) -> Vec<Place> {
    assert_eq!((one.width, one.height), (other.width, other.height));
    let is_other = |(a, b): (&[u8], &[u8])| a.iter().zip(b).any(|(a, b)| a.abs_diff(*b) > 80);
    let pixels = one.rgba.chunks(4).zip(other.rgba.chunks(4));
    let different = pixels.enumerate().filter(|(_, pair)| is_other(*pair));
    different
        .map(|(index, _)| {
            let (x, y) = (index as u32 % one.width, index as u32 / one.width);
            (x as f32 / one.width as f32, y as f32 / one.height as f32)
        })
        .collect()
}

/// Waits until the pictures of the two viewers differ near `place` and nowhere else, or not at
/// all when there is no place.
fn wait_for_difference(one: &mut Viewer, other: &mut Viewer, place: Option<Place>) {
    let is_near = |(x, y): &Place| {
        place.is_some_and(|place| (x - place.0).abs() < 0.05 && (y - place.1).abs() < 0.05)
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    loop {
        one.look();
        other.look();
        if let (Some(one), Some(other)) = (&one.picture, &other.picture) {
            let found = differences(one, other);
            if found.iter().all(is_near) && found.is_empty() == place.is_none() {
                return;
            }
        }
        let pictures = (&one.picture, &other.picture);
        assert!(Instant::now() < deadline, "{place:?}: {pictures:?}");
    }
}

#[test]
#[ignore = "needs a GNOME session: scripts/headless-gnome.sh"]
fn each_viewer_hides_the_mouse_pointer_for_itself() {
    let _one = one_dialog_at_a_time();
    let folder = tempfile::tempdir().unwrap();
    let HostAdapters { video, input, .. } = wayland_adapters(&folder);
    let opening = open_screen(&video, &CancellationToken::new());
    dialog("allow-input", "");
    dialog("share", "");
    let mut first = Viewer::new(opening.join().unwrap().unwrap());
    let mut second = Viewer::new(video.create(&CancellationToken::new()).unwrap());
    assert!(first.source.can_hide_pointer() && second.source.can_hide_pointer());

    let monitors = first.source.monitors().unwrap();
    let point_at = |screen: usize, (x, y): Place| {
        let event = InputEvent::MouseMove(NormalizedPoint::new(x, y).unwrap());
        input.inject(&event, &monitors[screen]).unwrap();
    };

    point_at(0, (0.3, 0.6));
    wait_for_difference(&mut first, &mut second, None);
    second.source.show_pointer(false).unwrap();
    assert_eq!(dialog("count", ""), "0", "nobody is asked again");
    wait_for_difference(&mut first, &mut second, Some((0.3, 0.6)));
    point_at(0, (0.6, 0.4));
    wait_for_difference(&mut first, &mut second, Some((0.6, 0.4)));
    second.source.show_pointer(true).unwrap();
    wait_for_difference(&mut first, &mut second, None);

    // The choice stays on the other screen, where the desktop does not tell the shape again.
    second.source.show_pointer(false).unwrap();
    first.choose_screen(1);
    second.choose_screen(1);
    point_at(1, (0.4, 0.5));
    wait_for_difference(&mut first, &mut second, Some((0.4, 0.5)));
}

#[test]
#[ignore = "needs a GNOME session: scripts/headless-gnome.sh"]
fn the_screen_is_no_longer_shared_after_someone_hid_the_pointer_and_left() {
    let _one = one_dialog_at_a_time();
    let folder = tempfile::tempdir().unwrap();
    let HostAdapters { video, input, .. } = wayland_adapters(&folder);
    let opening = open_screen(&video, &CancellationToken::new());
    dialog("share", "");
    let mut viewer = Viewer::new(opening.join().unwrap().unwrap());
    let monitor = viewer.source.monitors().unwrap().remove(0);
    let event = InputEvent::MouseMove(NormalizedPoint::new(0.5, 0.5).unwrap());
    assert!(input.inject(&event, &monitor).is_ok());
    viewer.source.show_pointer(false).unwrap();
    assert!(input.inject(&event, &monitor).is_ok());
    drop(viewer);
    assert!(input.inject(&event, &monitor).is_err());
}

#[test]
#[ignore = "needs a GNOME session: scripts/headless-gnome.sh"]
fn each_viewer_sees_the_screen_it_chose_until_it_leaves() {
    let _one = one_dialog_at_a_time();
    let folder = tempfile::tempdir().unwrap();
    let HostAdapters { video, input, .. } = wayland_adapters(&folder);
    let opening = open_screen(&video, &CancellationToken::new());
    dialog("allow-input", "");
    dialog("share", "");
    let mut first = Viewer::new(opening.join().unwrap().unwrap());
    let mut second = Viewer::new(video.create(&CancellationToken::new()).unwrap());
    let monitors = first.source.monitors().unwrap();
    // The pointer is in the picture, so the picture changes when it moves.
    let sees_the_pointer_move = |viewer: &mut Viewer, screen: usize| {
        viewer.picture = None;
        let deadline = Instant::now() + Duration::from_secs(10);
        for step in 1.. {
            let place = NormalizedPoint::new(0.01 * (step % 90) as f32, 0.5).unwrap();
            let event = InputEvent::MouseMove(place);
            input.inject(&event, &monitors[screen]).unwrap();
            viewer.look();
            if viewer.picture.is_some() {
                return;
            }
            assert!(Instant::now() < deadline, "no picture of screen {screen}");
        }
    };
    sees_the_pointer_move(&mut first, 0);
    sees_the_pointer_move(&mut second, 0);
    second.choose_screen(1);
    sees_the_pointer_move(&mut second, 1);
    sees_the_pointer_move(&mut first, 0);
    second.choose_screen(0);
    sees_the_pointer_move(&mut second, 0);
    drop(second);
    sees_the_pointer_move(&mut first, 0);
}
