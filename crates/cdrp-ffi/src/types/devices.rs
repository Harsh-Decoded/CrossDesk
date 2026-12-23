//! Other devices: the lists, the ones a phone sees itself, and what a typed text stands for.

use std::net::{Ipv4Addr, SocketAddr};

use cdrp_discovery::DiscoveredDevice;
use cdrp_domain::{DeviceName, Platform};
use cdrp_presentation::{Device, DeviceList, Target};

#[uniffi::remote(Record)]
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

/// One other device, in the list and on its own page.
#[uniffi::remote(Record)]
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

/// A device that the phone itself saw on the network (Bonjour on iOS).
#[derive(Debug, Clone, uniffi::Record)]
pub struct Announcement {
    /// The name of the service. The same one is told when the device is lost.
    pub instance: String,
    /// The TXT value "name".
    pub name: String,
    /// The TXT value "os".
    pub platform: String,
    /// The TXT value "fp".
    pub fingerprint: Option<String>,
    /// "192.168.1.24:46464", the best one first.
    pub addresses: Vec<String>,
}

impl From<Announcement> for DiscoveredDevice {
    /// Everything in it comes from the network, so nothing is taken as it is.
    fn from(announcement: Announcement) -> Self {
        Self {
            name: DeviceName::sanitize_or_default(&announcement.name).to_string(),
            fingerprint: announcement
                .fingerprint
                .and_then(|fingerprint| fingerprint.parse().ok()),
            platform: Platform::parse(&announcement.platform),
            addresses: announcement
                .addresses
                .iter()
                .filter_map(|address| read_address(address))
                .collect(),
            instance: announcement.instance,
        }
    }
}

/// iOS can write the network card behind the address, as in "192.168.1.24%en0:46464". IPv4 does
/// not need it.
fn read_address(text: &str) -> Option<SocketAddr> {
    if let Ok(address) = text.parse() {
        return Some(address);
    }
    let (ip, card_and_port) = text.split_once('%')?;
    let (_, port) = card_and_port.rsplit_once(':')?;
    let ip: Ipv4Addr = ip.parse().ok()?;
    Some(SocketAddr::from((ip, port.parse().ok()?)))
}

/// What a typed ID, name or address stands for.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Enum)]
pub enum Found {
    /// Connect to `id`. A text that is not a known device is taken as an address, with
    /// "unknown" as its platform.
    One {
        id: String,
        name: String,
        platform: String,
    },
    /// Several devices have this name: the person has to choose one of them.
    Several { ids: Vec<String> },
}

impl From<Target> for Found {
    fn from(target: Target) -> Self {
        match target {
            Target::Known {
                id, name, platform, ..
            } => Self::One {
                id,
                name,
                platform: platform.as_str().to_owned(),
            },
            Target::Several(ids) => Self::Several { ids },
            Target::Address(text) => Self::One {
                id: text.clone(),
                name: text,
                platform: Platform::Unknown.as_str().to_owned(),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_device_from_the_network_is_cleaned_up() {
        let device = DiscoveredDevice::from(Announcement {
            instance: "K7QM".to_owned(),
            name: "Front\u{1b}desk".to_owned(),
            platform: "toaster".to_owned(),
            fingerprint: Some("not hex".to_owned()),
            addresses: [
                "192.168.1.24%en0:46464",
                "192.168.1.25:46464",
                "[2001:db8::7]:46464",
                "[fe80::1%en0]:46464",
                "192.168.1.24",
                "somewhere%",
            ]
            .map(str::to_owned)
            .to_vec(),
        });
        assert!(!device.name.contains('\u{1b}'));
        assert_eq!(device.platform, Platform::Unknown);
        assert_eq!(device.fingerprint, None);
        let addresses: Vec<String> = device.addresses.iter().map(ToString::to_string).collect();
        assert_eq!(
            addresses,
            [
                "192.168.1.24:46464",
                "192.168.1.25:46464",
                "[2001:db8::7]:46464"
            ]
        );
    }

    #[test]
    fn an_unknown_text_is_an_address() {
        assert_eq!(
            Found::from(Target::Address("192.168.1.24".to_owned())),
            Found::One {
                id: "192.168.1.24".to_owned(),
                name: "192.168.1.24".to_owned(),
                platform: "unknown".to_owned(),
            }
        );
    }
}
