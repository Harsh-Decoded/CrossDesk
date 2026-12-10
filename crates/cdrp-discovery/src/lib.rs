//! LAN discovery over mDNS / DNS-SD (`_cdrp._udp.local.`).
//!
//! Discovery results are hints for the UI only. They are not authenticated, so they are
//! never used to decide trust; the CDRP handshake does that.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr};
use std::sync::Mutex;

use cdrp_domain::{DeviceFingerprint, DeviceName, Platform};
use cdrp_protocol::MDNS_SERVICE_TYPE;
use mdns_sd::{ServiceDaemon, ServiceEvent, ServiceInfo};
use thiserror::Error;

const KEY_NAME: &str = "name";
const KEY_PLATFORM: &str = "os";
const KEY_FINGERPRINT: &str = "fp";
const KEY_VERSION: &str = "v";

#[derive(Debug, Error)]
#[error("mDNS error: {0}")]
pub struct DiscoveryError(String);

fn error(value: impl std::fmt::Display) -> DiscoveryError {
    DiscoveryError(value.to_string())
}

/// What this device announces on the LAN.
#[derive(Debug, Clone)]
pub struct Advertisement {
    pub fingerprint: DeviceFingerprint,
    pub name: DeviceName,
    pub platform: Platform,
    pub port: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiscoveredDevice {
    /// mDNS full name; stable key for add/remove events.
    pub instance: String,
    pub name: String,
    pub fingerprint: Option<DeviceFingerprint>,
    pub platform: Platform,
    pub addresses: Vec<SocketAddr>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiscoveryEvent {
    Found(DiscoveredDevice),
    Lost { instance: String },
}

pub struct LanDiscovery {
    daemon: ServiceDaemon,
    advertised: Mutex<Option<String>>,
}

impl std::fmt::Debug for LanDiscovery {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LanDiscovery").finish_non_exhaustive()
    }
}

impl LanDiscovery {
    pub fn new() -> Result<Self, DiscoveryError> {
        Ok(Self {
            daemon: ServiceDaemon::new().map_err(error)?,
            advertised: Mutex::new(None),
        })
    }

    /// Announces this device. Replaces any previous announcement.
    pub fn advertise(&self, advertisement: &Advertisement) -> Result<(), DiscoveryError> {
        self.stop_advertising();
        let instance = advertisement.fingerprint.device_id().to_string();
        let host_name = format!("{instance}.local.");
        let fingerprint = advertisement.fingerprint.to_hex();
        let properties: HashMap<String, String> = HashMap::from([
            (KEY_NAME.to_owned(), advertisement.name.as_str().to_owned()),
            (
                KEY_PLATFORM.to_owned(),
                advertisement.platform.as_str().to_owned(),
            ),
            (KEY_FINGERPRINT.to_owned(), fingerprint),
            (
                KEY_VERSION.to_owned(),
                cdrp_domain::PROTOCOL_VERSION.to_string(),
            ),
        ]);
        let info = ServiceInfo::new(
            MDNS_SERVICE_TYPE,
            &instance,
            &host_name,
            "",
            advertisement.port,
            properties,
        )
        .map_err(error)?
        .enable_addr_auto();
        let fullname = info.get_fullname().to_owned();
        self.daemon.register(info).map_err(error)?;
        if let Ok(mut advertised) = self.advertised.lock() {
            *advertised = Some(fullname);
        }
        Ok(())
    }

    pub fn stop_advertising(&self) {
        let previous = self.advertised.lock().ok().and_then(|mut a| a.take());
        if let Some(fullname) = previous {
            let _ = self.daemon.unregister(&fullname);
        }
    }

    /// Calls `on_event` from a background thread for every device found or lost.
    pub fn browse(
        &self,
        on_event: impl Fn(DiscoveryEvent) + Send + 'static,
    ) -> Result<(), DiscoveryError> {
        let receiver = self.daemon.browse(MDNS_SERVICE_TYPE).map_err(error)?;
        std::thread::Builder::new()
            .name("cdrp-mdns-browse".to_owned())
            .spawn(move || {
                while let Ok(event) = receiver.recv() {
                    match event {
                        ServiceEvent::ServiceResolved(service) => {
                            let addresses = service
                                .get_addresses()
                                .iter()
                                .map(|ip| ip.to_ip_addr())
                                .collect::<Vec<_>>();
                            let device = device_from_parts(
                                service.get_fullname(),
                                service.get_port(),
                                &addresses,
                                |key| service.get_property_val_str(key),
                            );
                            on_event(DiscoveryEvent::Found(device));
                        }
                        ServiceEvent::ServiceRemoved(_, fullname) => {
                            on_event(DiscoveryEvent::Lost { instance: fullname });
                        }
                        ServiceEvent::SearchStopped(_) => break,
                        _ => {}
                    }
                }
            })
            .map_err(error)?;
        Ok(())
    }

    pub fn stop_browsing(&self) {
        let _ = self.daemon.stop_browse(MDNS_SERVICE_TYPE);
    }
}

impl Drop for LanDiscovery {
    fn drop(&mut self) {
        self.stop_advertising();
        let _ = self.daemon.shutdown();
    }
}

/// Builds a device from raw mDNS data. Every field is untrusted and sanitized.
fn device_from_parts<'a>(
    fullname: &str,
    port: u16,
    addresses: &[IpAddr],
    property: impl Fn(&str) -> Option<&'a str>,
) -> DiscoveredDevice {
    let mut addresses: Vec<SocketAddr> = addresses
        .iter()
        .filter(|ip| !ip.is_unspecified())
        .map(|ip| SocketAddr::new(*ip, port))
        .collect();
    // IPv4 first: link-local IPv6 needs a scope ID that is easy to get wrong.
    addresses.sort_by_key(|address| !address.is_ipv4());
    DiscoveredDevice {
        instance: fullname.to_owned(),
        name: DeviceName::sanitize_or_default(property(KEY_NAME).unwrap_or_default())
            .as_str()
            .to_owned(),
        fingerprint: property(KEY_FINGERPRINT).and_then(|value| value.parse().ok()),
        platform: Platform::parse(property(KEY_PLATFORM).unwrap_or_default()),
        addresses,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_sanitizes_mdns_data() {
        let fingerprint = DeviceFingerprint::from_bytes([5; 32]).to_hex();
        let props: HashMap<&str, String> = HashMap::from([
            (KEY_NAME, "Office\u{1b}PC".to_owned()),
            (KEY_PLATFORM, "linux".to_owned()),
            (KEY_FINGERPRINT, fingerprint),
        ]);
        let addresses: Vec<IpAddr> = vec![
            "fe80::1".parse().unwrap(),
            "192.168.1.5".parse().unwrap(),
            "0.0.0.0".parse().unwrap(),
        ];
        let device = device_from_parts("x._cdrp._udp.local.", 46464, &addresses, |key| {
            props.get(key).map(String::as_str)
        });
        assert_eq!(device.name, "Unknown device");
        assert_eq!(device.platform, Platform::Linux);
        assert_eq!(
            device.fingerprint,
            Some(DeviceFingerprint::from_bytes([5; 32]))
        );
        assert_eq!(device.addresses.len(), 2);
        assert!(device.addresses[0].is_ipv4());
    }

    #[test]
    fn missing_fields_fall_back_safely() {
        let device = device_from_parts("y", 1, &[], |_| None);
        assert_eq!(device.platform, Platform::Unknown);
        assert!(device.fingerprint.is_none());
        assert!(device.addresses.is_empty());
    }
}
