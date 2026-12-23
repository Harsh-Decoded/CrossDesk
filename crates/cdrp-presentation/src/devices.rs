//! Devices this one knows: seen on the network, connected to before, or let in without asking.

use std::net::{IpAddr, SocketAddr};

use cdrp_domain::{DeviceFingerprint, DeviceId, Platform, TrustedDevice};
use serde::Serialize;

use crate::time::{LocalClock, Moment};
use crate::words::{Access, all_rights, system_name};

/// A device that announces itself on the network. Nothing about it is proven.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NearbyDevice {
    pub name: String,
    pub fingerprint: Option<DeviceFingerprint>,
    pub platform: Platform,
    /// The best one first.
    pub addresses: Vec<SocketAddr>,
}

/// A device this one connected to before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedDevice {
    pub name: String,
    pub address: String,
    pub fingerprint: DeviceFingerprint,
    pub platform: Platform,
    pub last_connected_unix: u64,
}

/// Everything known about other devices.
#[derive(Debug, Clone, Default)]
pub struct DeviceBook {
    pub nearby: Vec<NearbyDevice>,
    pub saved: Vec<SavedDevice>,
    pub trusted: Vec<TrustedDevice>,
    /// The port that is not shown behind an address, because it is the usual one.
    pub usual_port: u16,
}

/// One other device, in the list and on its own page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    /// Its ID, or its address if it did not tell its ID. Connecting to this text finds it.
    pub id: String,
    pub name: String,
    /// "windows", "linux", "android", "ios" or "unknown", for the picture.
    pub platform: String,
    /// "Windows"
    pub system: String,
    pub address: String,
    /// It is on the network now.
    pub near: bool,
    pub saved: bool,
    /// It is let in without asking.
    pub trusted: bool,
    /// When this device last connected to it, for a list: "08:40", or empty.
    pub when: String,
    /// The same for its page: "Today at 08:40", or "Never".
    pub last: String,
    /// "Windows, on your network now"
    pub about: String,
    /// What happens when it connects to this device.
    pub rule: String,
    /// What it may do when it is let in without asking: "See, control and files".
    pub may: String,
    /// "Last here today at 09:14", for a device that is let in without asking.
    pub last_visit: String,
    /// What typing in the field is compared with, in small letters.
    pub search: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeviceList {
    /// On the network now.
    pub near: Vec<Device>,
    /// Connected to before, not on the network now.
    pub saved: Vec<Device>,
    /// Let in without asking.
    pub trusted: Vec<Device>,
    /// The same in a few words: names, "4 devices" or "Nobody".
    pub trusted_summary: String,
    /// What stands in the list while it is empty: "Everyone is asked".
    pub none_trusted: String,
}

/// What a typed text or a chosen device stands for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Target {
    /// A known device. Whoever answers at the address must prove to be this one.
    Known {
        /// The [`Device::id`].
        id: String,
        name: String,
        platform: Platform,
        address: String,
        fingerprint: Option<DeviceFingerprint>,
    },
    /// This name does not say for sure which device is meant: the person has to choose one of
    /// these IDs.
    Several(Vec<String>),
    /// Not a known device, so it must be an address. A device may have been there before: see
    /// [`DeviceBook::saved_at`].
    Address(String),
}

/// One device, with everything the three sources know about it.
struct Entry<'a> {
    fingerprint: Option<DeviceFingerprint>,
    nearby: Option<&'a NearbyDevice>,
    saved: Option<&'a SavedDevice>,
    trusted: Option<&'a TrustedDevice>,
}

impl Entry<'_> {
    /// The newest name first: what the device calls itself now.
    fn name(&self) -> String {
        let nearby = self.nearby.map(|device| device.name.clone());
        let saved = self.saved.map(|device| device.name.clone());
        let trusted = self.trusted.map(|trusted| trusted.device.name.to_string());
        nearby.or(saved).or(trusted).unwrap_or_default()
    }

    fn platform(&self) -> Platform {
        let nearby = self.nearby.map(|device| device.platform);
        let saved = self.saved.map(|device| device.platform);
        let trusted = self.trusted.map(|trusted| trusted.device.platform);
        nearby.or(saved).or(trusted).unwrap_or(Platform::Unknown)
    }

    /// Where it is now, or where it was the last time.
    fn address(&self) -> Option<String> {
        self.nearby
            .and_then(|device| device.addresses.first())
            .map(ToString::to_string)
            .or_else(|| self.saved.map(|device| device.address.clone()))
    }

    fn id(&self) -> String {
        match self.fingerprint {
            Some(fingerprint) => fingerprint.device_id().to_string(),
            None => self.address().unwrap_or_default(),
        }
    }

    fn device(&self, clock: &dyn LocalClock, usual_port: u16, access: Access) -> Device {
        let id = self.id();
        let name = self.name();
        let system = system_name(self.platform());
        let address = self
            .address()
            .map(|address| address_text(&address, Some(usual_port)))
            .unwrap_or_default();
        let near = self.nearby.is_some();
        let last = self
            .saved
            .map(|device| Moment::new(clock, device.last_connected_unix));
        let last_visit = self.trusted.map(|trusted| match trusted.last_seen_unix {
            Some(time) => format!("Last here {}", Moment::new(clock, time).in_sentence()),
            None => "Never used".to_owned(),
        });
        Device {
            search: format!("{name}\n{id}\n{}\n{address}", plain_id(&id)).to_lowercase(),
            id,
            name,
            platform: self.platform().as_str().to_owned(),
            system: system.to_owned(),
            address,
            near,
            saved: self.saved.is_some(),
            trusted: self.trusted.is_some(),
            when: last.as_ref().map(Moment::in_list).unwrap_or_default(),
            last: last
                .as_ref()
                .map_or_else(|| "Never".to_owned(), Moment::on_page),
            about: format!(
                "{system}, {}",
                if near {
                    "on your network now"
                } else {
                    "not on your network"
                }
            ),
            rule: self.rule(access).to_owned(),
            may: self
                .trusted
                .map(|trusted| all_rights(trusted.permissions))
                .unwrap_or_default(),
            last_visit: last_visit.unwrap_or_default(),
        }
    }

    /// What happens when it connects to this device. `access` is who can connect at all.
    fn rule(&self, access: Access) -> &'static str {
        if self.trusted.is_some() && access.hosting() {
            "Let in without asking"
        } else {
            access.rule_for_a_device()
        }
    }
}

impl DeviceBook {
    fn entries(&self) -> Vec<Entry<'_>> {
        let mut entries: Vec<Entry<'_>> = Vec::new();
        for device in &self.nearby {
            // One device can announce itself on several networks.
            let known = device.fingerprint.is_some()
                && entries
                    .iter()
                    .any(|entry| entry.fingerprint == device.fingerprint);
            if !known {
                entries.push(Entry {
                    fingerprint: device.fingerprint,
                    nearby: Some(device),
                    saved: None,
                    trusted: None,
                });
            }
        }
        for device in &self.saved {
            entry_of(&mut entries, device.fingerprint).saved = Some(device);
        }
        for trusted in &self.trusted {
            entry_of(&mut entries, trusted.device.fingerprint).trusted = Some(trusted);
        }
        entries
    }

    /// `access` says who can connect to this device now.
    pub(crate) fn list(&self, clock: &dyn LocalClock, access: Access) -> DeviceList {
        let entries = self.entries();
        let devices = |wanted: &dyn Fn(&Entry<'_>) -> bool| -> Vec<Device> {
            let mut devices: Vec<Device> = entries
                .iter()
                .filter(|entry| wanted(entry))
                .map(|entry| entry.device(clock, self.usual_port, access))
                .collect();
            devices.sort_by_cached_key(|device| (device.name.to_lowercase(), device.id.clone()));
            devices
        };
        let trusted = devices(&|entry| entry.trusted.is_some());
        let trusted_summary = match trusted.as_slice() {
            [] => "Nobody".to_owned(),
            [one] => one.name.clone(),
            [one, two] => format!("{}, {}", one.name, two.name),
            more => format!("{} devices", more.len()),
        };
        DeviceList {
            near: devices(&|entry| entry.nearby.is_some()),
            saved: devices(&|entry| entry.nearby.is_none() && entry.saved.is_some()),
            trusted,
            trusted_summary,
            none_trusted: access.rule_for_everyone().to_owned(),
        }
    }

    /// Finds the device for a typed ID, name or address, or for the `id` of a [`Device`].
    ///
    /// A device chooses its own name. So a name that looks like an address or an ID must never
    /// catch somebody who typed the address or the ID of another device.
    pub fn find(&self, text: &str) -> Target {
        let text = text.trim();
        let entries = self.entries();
        let reachable = || entries.iter().filter(|entry| entry.address().is_some());
        let not_known = || Target::Address(text.to_owned());

        if is_address(text) {
            let expected = self.saved_at(text).map(|device| device.fingerprint);
            let is_there = |entry: &&Entry<'_>| {
                let address = entry.address();
                address.is_some_and(|address| self.same_address(&address, text))
                    && (expected.is_none() || entry.fingerprint == expected)
            };
            return reachable().find(is_there).map_or_else(not_known, known);
        }
        let typed_id = DeviceId::from_typed(text);
        let by_id = reachable().find(|entry| {
            let id = entry.fingerprint.map(|known| known.device_id());
            id.is_some() && id == typed_id
        });
        if let Some(entry) = by_id {
            return known(entry);
        }
        let name = text.to_lowercase();
        let by_name: Vec<&Entry<'_>> = reachable()
            .filter(|entry| entry.name().to_lowercase() == name)
            .collect();
        match by_name.as_slice() {
            [] => not_known(),
            [entry] if typed_id.is_none() => known(entry),
            unsure => Target::Several(unsure.iter().map(|entry| entry.id()).collect()),
        }
    }

    /// The device that was the last one to prove that it is at this address. It decides who must
    /// answer there, because any other device can announce itself with the same address.
    pub fn saved_at(&self, address: &str) -> Option<&SavedDevice> {
        self.saved
            .iter()
            .filter(|device| self.same_address(&device.address, address))
            .max_by_key(|device| device.last_connected_unix)
    }

    /// The name of the device with this ID, if it is known.
    pub(crate) fn name_of(&self, device_id: &str) -> Option<String> {
        self.entries()
            .iter()
            .find(|entry| entry.id() == device_id)
            .map(Entry::name)
    }

    /// The same place can be written in several ways: "192.168.1.5", "192.168.1.5:46464" and
    /// "[::ffff:192.168.1.5]:46464".
    fn same_address(&self, one: &str, other: &str) -> bool {
        match (self.place(one), self.place(other)) {
            (Some(one), Some(other)) => one == other,
            _ => one == other,
        }
    }

    fn place(&self, address: &str) -> Option<(IpAddr, u16)> {
        let with_port = address.parse::<SocketAddr>();
        let (ip, port) = match with_port {
            Ok(socket) => (socket.ip(), socket.port()),
            Err(_) => (address.parse().ok()?, self.usual_port),
        };
        Some((ip.to_canonical(), port))
    }
}

fn entry_of<'a, 'b>(
    entries: &'b mut Vec<Entry<'a>>,
    fingerprint: DeviceFingerprint,
) -> &'b mut Entry<'a> {
    let place = entries
        .iter()
        .position(|entry| entry.fingerprint == Some(fingerprint))
        .unwrap_or(entries.len());
    if place == entries.len() {
        entries.push(Entry {
            fingerprint: Some(fingerprint),
            nearby: None,
            saved: None,
            trusted: None,
        });
    }
    #[allow(clippy::indexing_slicing)] // pushed above if it was not there
    &mut entries[place]
}

fn known(entry: &Entry<'_>) -> Target {
    Target::Known {
        id: entry.id(),
        name: entry.name(),
        platform: entry.platform(),
        address: entry.address().unwrap_or_default(),
        fingerprint: entry.fingerprint,
    }
}

/// "k7qm 2xad-4ftr" and "K7QM-2XAD-4FTR" are the same ID.
fn plain_id(text: &str) -> String {
    text.chars()
        .filter(char::is_ascii_alphanumeric)
        .map(|c| c.to_ascii_uppercase())
        .collect()
}

/// "192.168.1.5", "fe80::1", or anything with a port behind it.
fn is_address(text: &str) -> bool {
    let has_port = || {
        text.rsplit_once(':').is_some_and(|(host, port)| {
            !host.is_empty() && !host.contains(char::is_whitespace) && port.parse::<u16>().is_ok()
        })
    };
    text.parse::<IpAddr>().is_ok() || has_port()
}

/// An address as people write it: without the port if that is the usual one, or if it says
/// nothing (`None`), like the port a visitor comes from.
pub(crate) fn address_text(address: &str, usual_port: Option<u16>) -> String {
    match address.parse::<SocketAddr>() {
        Ok(socket) if usual_port.is_none_or(|port| port == socket.port()) => {
            socket.ip().to_canonical().to_string()
        }
        _ => address.to_owned(),
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::time::tests::{NOW, StoppedClock};
    use cdrp_domain::{DeviceInfo, DeviceName, Permission, PermissionSet};

    const PORT: u16 = 46464;

    pub(crate) fn fingerprint(number: u8) -> DeviceFingerprint {
        DeviceFingerprint::from_bytes([number; 32])
    }

    fn id(number: u8) -> String {
        fingerprint(number).device_id().to_string()
    }

    fn nearby(number: u8, name: &str) -> NearbyDevice {
        NearbyDevice {
            name: name.to_owned(),
            fingerprint: Some(fingerprint(number)),
            platform: Platform::Windows,
            addresses: vec![SocketAddr::from(([192, 168, 1, number], PORT))],
        }
    }

    fn saved(number: u8, name: &str) -> SavedDevice {
        SavedDevice {
            name: name.to_owned(),
            address: format!("10.0.0.{number}:{PORT}"),
            fingerprint: fingerprint(number),
            platform: Platform::Linux,
            last_connected_unix: NOW - 125 * 60,
        }
    }

    pub(crate) fn trusted(number: u8, name: &str) -> TrustedDevice {
        TrustedDevice {
            device: DeviceInfo {
                fingerprint: fingerprint(number),
                name: DeviceName::new(name).unwrap(),
                platform: Platform::Android,
            },
            permissions: PermissionSet::view_only().with(Permission::ControlInput),
            added_at_unix: NOW,
            last_seen_unix: None,
        }
    }

    fn book() -> DeviceBook {
        DeviceBook {
            nearby: vec![nearby(1, "Front desk PC"), nearby(2, "Studio")],
            saved: vec![saved(1, "Old name"), saved(3, "Home office")],
            trusted: vec![trusted(3, "Home office"), trusted(4, "Pixel")],
            usual_port: PORT,
        }
    }

    fn names(devices: &[Device]) -> Vec<&str> {
        devices.iter().map(|device| device.name.as_str()).collect()
    }

    #[test]
    fn a_device_is_listed_once_with_all_that_is_known() {
        let list = book().list(&StoppedClock(NOW), Access::Ask);
        assert_eq!(names(&list.near), ["Front desk PC", "Studio"]);
        assert_eq!(names(&list.saved), ["Home office"]);
        assert_eq!(names(&list.trusted), ["Home office", "Pixel"]);
        assert_eq!(list.trusted_summary, "Home office, Pixel");

        let front = &list.near[0];
        assert!(front.saved && !front.trusted);
        assert_eq!(front.address, "192.168.1.1");
        assert_eq!(front.when, "08:40");
        assert_eq!(front.last, "Today at 08:40");
        assert_eq!(front.about, "Windows, on your network now");
        assert_eq!(front.rule, "Asks you each time");

        let studio = &list.near[1];
        assert!(!studio.saved);
        assert_eq!((studio.when.as_str(), studio.last.as_str()), ("", "Never"));

        let home = &list.saved[0];
        assert_eq!(home.about, "Linux, not on your network");
        assert_eq!(home.rule, "Let in without asking");
        assert_eq!(home.may, "See and control");
        assert_eq!(home.last_visit, "Never used");
    }

    #[test]
    fn nobody_is_said_to_be_asked_when_nobody_is() {
        let said = |access| {
            let list = book().list(&StoppedClock(NOW), access);
            let [front, home] = [&list.near[0], &list.saved[0]].map(|device| device.rule.clone());
            [front, home, list.none_trusted]
        };
        let asked = [
            "Asks you each time",
            "Let in without asking",
            "Everyone is asked",
        ];
        assert_eq!(said(Access::Ask), asked);
        assert_eq!(said(Access::AskOrPassword), asked);
        assert_eq!(
            said(Access::OnlyPassword),
            [
                "Needs the password",
                "Let in without asking",
                "Everyone needs the password"
            ]
        );
        assert_eq!(
            said(Access::Nobody),
            ["Cannot connect", "Cannot connect", "Nobody can connect"]
        );
    }

    #[test]
    fn typing_finds_names_ids_and_addresses() {
        let mut list = book().list(&StoppedClock(NOW), Access::Ask);
        let front = list.near.remove(0);
        let typed = |text: &str| front.search.contains(&text.to_lowercase());
        assert!(typed("desk") && typed("192.168"));
        assert!(typed(&id(1)) && typed(&id(1).replace('-', "")));
        assert!(!typed("studio"));
    }

    fn known_name(target: Target) -> String {
        match target {
            Target::Known {
                name, fingerprint, ..
            } => {
                assert!(fingerprint.is_some());
                name
            }
            other => panic!("not a known device: {other:?}"),
        }
    }

    #[test]
    fn a_device_is_found_by_id_name_or_address() {
        let book = book();
        let loose_id = id(3).to_lowercase().replace('-', " ");
        assert_eq!(known_name(book.find(&loose_id)), "Home office");
        assert_eq!(known_name(book.find("  front DESK pc ")), "Front desk PC");
        assert_eq!(known_name(book.find("192.168.1.2")), "Studio");
        assert_eq!(known_name(book.find("10.0.0.3:46464")), "Home office");
        assert_eq!(known_name(book.find("::ffff:10.0.0.3")), "Home office");
        assert_eq!(
            book.find("10.0.0.3:5000"),
            Target::Address("10.0.0.3:5000".to_owned())
        );
    }

    fn nearby_at(number: u8, name: &str, address: &str) -> NearbyDevice {
        NearbyDevice {
            addresses: vec![address.parse().unwrap()],
            ..nearby(number, name)
        }
    }

    #[test]
    fn a_saved_device_must_answer_at_its_address_whoever_else_says_to_be_there() {
        let mut book = book();
        book.nearby
            .push(nearby_at(6, "Home office", "10.0.0.3:46464"));
        let Target::Known { id: found, .. } = book.find("10.0.0.3") else {
            panic!("not found");
        };
        assert_eq!(found, id(3));

        // Once the other one has proven to be there, it is the one to expect.
        book.saved.push(SavedDevice {
            address: "10.0.0.3:46464".to_owned(),
            last_connected_unix: NOW,
            ..saved(6, "Home office")
        });
        let Target::Known { id: found, .. } = book.find("10.0.0.3") else {
            panic!("not found");
        };
        assert_eq!(found, id(6));
    }

    #[test]
    fn the_old_address_of_a_device_that_moved_still_belongs_to_it() {
        // "Front desk PC" is at 192.168.1.1 now, and another device has its old address.
        let mut book = book();
        book.nearby.push(nearby_at(6, "Till", "10.0.0.1:46464"));
        assert_eq!(
            book.find("10.0.0.1"),
            Target::Address("10.0.0.1".to_owned())
        );
        let before = book.saved_at("[::ffff:10.0.0.1]:46464").unwrap();
        assert_eq!(before.fingerprint, fingerprint(1));
        assert_eq!(known_name(book.find(&id(1))), "Front desk PC");
        assert_eq!(known_name(book.find("Front desk PC")), "Front desk PC");
    }

    #[test]
    fn the_address_of_now_is_better_than_the_saved_one() {
        let Target::Known { address, .. } = book().find(&id(1)) else {
            panic!("not found");
        };
        assert_eq!(address, "192.168.1.1:46464");
    }

    #[test]
    fn two_devices_with_one_name_are_both_offered() {
        let mut book = book();
        book.saved.push(saved(5, "studio"));
        assert_eq!(book.find("Studio"), Target::Several(vec![id(2), id(5)]));
        assert_eq!(known_name(book.find(&id(5))), "studio");
    }

    #[test]
    fn a_name_cannot_catch_a_typed_address() {
        let mut book = book();
        for name in ["10.0.0.3:46464", "10.0.0.3", "office-pc.lan:5000"] {
            book.nearby.push(nearby(6, name));
        }
        assert_eq!(known_name(book.find("10.0.0.3:46464")), "Home office");
        assert_eq!(known_name(book.find("10.0.0.3")), "Home office");
        assert_eq!(
            book.find("office-pc.lan:5000"),
            Target::Address("office-pc.lan:5000".to_owned())
        );
    }

    #[test]
    fn a_name_that_looks_like_an_id_has_to_be_chosen() {
        let mut book = book();
        book.nearby.push(nearby(6, &id(9)));
        assert_eq!(book.find(&id(9)), Target::Several(vec![id(6)]));
        // The real one is there too, so its ID says which device is meant.
        book.nearby.push(nearby(9, "Office PC"));
        assert_eq!(known_name(book.find(&id(9))), "Office PC");
    }

    #[test]
    fn anything_else_is_an_address() {
        let address = |text: &str| Target::Address(text.to_owned());
        assert_eq!(book().find("office.example"), address("office.example"));
        // Let in without asking, but nobody knows where it is.
        assert_eq!(book().find("Pixel"), address("Pixel"));
        assert_eq!(DeviceBook::default().find(""), address(""));
    }

    #[test]
    fn an_address_has_its_port_only_if_it_is_unusual() {
        assert_eq!(address_text("192.168.1.5:46464", Some(PORT)), "192.168.1.5");
        assert_eq!(
            address_text("192.168.1.5:5000", Some(PORT)),
            "192.168.1.5:5000"
        );
        assert_eq!(address_text("[::ffff:10.0.0.7]:5000", None), "10.0.0.7");
        assert_eq!(address_text("[fe80::1]:46464", Some(PORT)), "fe80::1");
        assert_eq!(address_text("office.example", Some(PORT)), "office.example");
    }
}
