//! Another device answers where a known one was.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use cdrp_app::{Change, ConnectFailure, NewPassword};
use cdrp_presentation::{Access, Note, NoteKind};
use support::{ALL_RIGHTS, Device, PASSWORD, eventually};
use zeroize::Zeroizing;

fn with_password(name: &str) -> Device {
    let device = Device::new(name);
    let password = NewPassword {
        password: Zeroizing::new(PASSWORD.to_owned()),
        rights: ALL_RIGHTS,
    };
    device
        .app
        .set_access(Access::OnlyPassword, Some(password))
        .unwrap();
    device
}

/// "Front desk PC" was reached at `target`. Now "Someone else" answers there.
async fn after_the_device_was_exchanged(target: impl Fn(u16) -> String) -> (Note, Device) {
    let laptop = Device::new("Ana's laptop");
    let desk = with_password("Front desk PC");
    let port = desk.port;
    let (first, _) = laptop.connect(&target(port), Some(PASSWORD)).await;
    first.unwrap().session.disconnect();
    drop(desk);

    let other = with_password("Someone else");
    eventually(|| other.app.change(Change::Port(port.to_string())).is_ok()).await;
    let (second, _) = laptop.connect(&target(port), Some(PASSWORD)).await;
    match second.unwrap_err() {
        ConnectFailure::Note(note) => (*note, laptop),
        ConnectFailure::Cancelled => panic!("cancelled"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_typed_address_leads_to_the_saved_device_or_to_a_warning() {
    let (note, _) = after_the_device_was_exchanged(|port| format!("127.0.0.1:{port}")).await;
    assert_eq!(note.kind, NoteKind::Different);
    assert_eq!(note.title, "This may not be Front desk PC");
    assert!(note.can_forget);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_name_leads_to_the_saved_device_or_to_a_warning() {
    let (note, laptop) = after_the_device_was_exchanged(|port| format!("localhost:{port}")).await;
    assert_eq!(note.kind, NoteKind::Different);
    assert_eq!(note.title, "This may not be Front desk PC");
    assert!(!note.can_forget, "the page only knows the host name");
    let saved = laptop.overview().devices.saved;
    assert_eq!(saved.len(), 1, "the other device is not saved");
}
