//! Another device answers where a known one was.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

mod support;

use cdrp_app::{Change, ConnectFailure, Connected, NewPassword};
use cdrp_discovery::{DiscoveredDevice, DiscoveryEvent};
use cdrp_domain::Platform;
use cdrp_presentation::{Access, Note, NoteKind, Target};
use support::{ALL_RIGHTS, Device, PASSWORD, eventually, free_port};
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

async fn use_port(device: &Device, port: u16) {
    eventually(|| device.app.change(Change::Port(port.to_string())).is_ok()).await;
}

/// The network says that `device` is at `port` now.
fn announce(to: &Device, device: &Device, port: u16) {
    let name = device.overview().here.name;
    to.app
        .report_nearby(DiscoveryEvent::Found(DiscoveredDevice {
            instance: device.app.device_id(),
            name,
            fingerprint: Some(device.app.fingerprint()),
            platform: Platform::Linux,
            addresses: vec![([127, 0, 0, 1], port).into()],
        }));
}

/// The laptop was connected to "Front desk PC" at `old_port`. Then that one moved away, and
/// another device got its place.
struct Exchanged {
    laptop: Device,
    desk: Device,
    other: Device,
    old_port: u16,
}

impl Exchanged {
    async fn with_another_called(name: &str) -> Self {
        let laptop = Device::new("Ana's laptop");
        let desk = with_password("Front desk PC");
        let old_port = desk.port;
        let (first, _) = laptop.connect(&desk.address(), Some(PASSWORD)).await;
        first.unwrap().session.disconnect();

        use_port(&desk, free_port()).await;
        let other = with_password(name);
        use_port(&other, old_port).await;
        Self {
            laptop,
            desk,
            other,
            old_port,
        }
    }

    fn typed_address(&self) -> String {
        format!("127.0.0.1:{}", self.old_port)
    }

    fn announce_the_other(&self) {
        announce(&self.laptop, &self.other, self.old_port);
    }

    fn announce_the_desk(&self) {
        let new_port = self.desk.app.settings().port;
        announce(&self.laptop, &self.desk, new_port);
    }

    /// As the apps do it: first find out what the text means, then connect to that.
    async fn connect(&self, text: &str) -> Result<Connected, ConnectFailure> {
        let target = match self.laptop.app.find(text).unwrap() {
            Target::Known { id, .. } => id,
            Target::Address(address) => address,
            Target::Several(ids) => panic!("{text} can be one of {ids:?}"),
        };
        self.laptop.connect(&target, Some(PASSWORD)).await.0
    }

    async fn warning_for(&self, target: &str) -> Note {
        let note = match self.connect(target).await.unwrap_err() {
            ConnectFailure::Note(note) => *note,
            ConnectFailure::Cancelled => panic!("cancelled"),
        };
        assert_eq!(note.kind, NoteKind::Different, "{target}");
        assert_eq!(note.title, "This may not be Front desk PC");
        assert_eq!(self.saved(), [self.desk.app.device_id()]);
        note
    }

    fn saved(&self) -> Vec<String> {
        let devices = self.laptop.overview().devices;
        let listed = devices.near.into_iter().chain(devices.saved);
        listed
            .filter(|device| device.saved)
            .map(|device| device.id)
            .collect()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_typed_address_leads_to_the_saved_device_or_to_a_warning() {
    let exchanged = Exchanged::with_another_called("Someone else").await;
    let note = exchanged.warning_for(&exchanged.typed_address()).await;
    assert!(note.can_forget);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_host_name_leads_to_the_saved_device_or_to_a_warning() {
    let exchanged = Exchanged::with_another_called("Someone else").await;
    let note = exchanged
        .warning_for(&format!("localhost:{}", exchanged.old_port))
        .await;
    assert!(!note.can_forget, "the page only knows the host name");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_announces_itself_at_a_saved_address_is_still_another_one() {
    for name in ["Someone else", "Front desk PC"] {
        let exchanged = Exchanged::with_another_called(name).await;
        exchanged.announce_the_other();
        let note = exchanged.warning_for(&exchanged.typed_address()).await;
        assert!(note.can_forget);
        let host_name = format!("localhost:{}", exchanged.old_port);
        exchanged.warning_for(&host_name).await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_saved_device_that_moved_is_found_and_its_old_address_warns() {
    let exchanged = Exchanged::with_another_called("Someone else").await;
    exchanged.announce_the_other();
    exchanged.announce_the_desk();

    exchanged.warning_for(&exchanged.typed_address()).await;

    // Its row in the list connects to its ID.
    for target in [&exchanged.desk.app.device_id(), "Front desk PC"] {
        let connected = exchanged.connect(target).await.unwrap();
        assert_eq!(connected.remote.device_id, exchanged.desk.app.device_id());
        connected.session.disconnect();
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_device_that_was_chosen_by_its_id_may_have_a_saved_address() {
    let exchanged = Exchanged::with_another_called("Someone else").await;
    exchanged.announce_the_other();
    let other = exchanged.other.app.device_id();

    let connected = exchanged.connect(&other).await.unwrap();
    connected.session.disconnect();

    // Now it is the device that was last proven to be there.
    let connected = exchanged.connect(&exchanged.typed_address()).await.unwrap();
    assert_eq!(connected.remote.device_id, other);
}
