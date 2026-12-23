//! Other devices: seen on the network, connected to before, or let in without asking.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use cdrp_application::ports::{AuditEvent, AuditLog, StorageError, TrustStore};
use cdrp_discovery::{DiscoveredDevice, DiscoveryEvent};
use cdrp_domain::{DeviceFingerprint, TrustedDevice};
use cdrp_presentation::{DeviceBook, NearbyDevice, SavedDevice, Target};
use cdrp_storage::AppSettings;

use crate::error::{AppError, AppResult};
use crate::settings::NOT_SAVED;
use crate::{App, AppListener};

/// Devices that announce themselves on the network now.
#[derive(Debug)]
pub(crate) struct Nearby {
    own: DeviceFingerprint,
    search: Mutex<Search>,
}

#[derive(Debug, Default)]
struct Search {
    /// Goes up with every search, so that late news of an earlier one can be told apart.
    number: u32,
    /// Android can open a new page before it closes the old one. The search goes on until nobody
    /// watches any more.
    watchers: u32,
    /// By the name of their announcement.
    devices: HashMap<String, DiscoveredDevice>,
}

impl Search {
    /// Returns `false` if nothing is different now.
    fn update(&mut self, event: DiscoveryEvent) -> bool {
        match event {
            DiscoveryEvent::Found(device) => {
                let before = self.devices.insert(device.instance.clone(), device.clone());
                before != Some(device)
            }
            DiscoveryEvent::Lost { instance } => self.devices.remove(&instance).is_some(),
        }
    }
}

impl Nearby {
    pub fn new(own: DeviceFingerprint) -> Self {
        Self {
            own,
            search: Mutex::default(),
        }
    }

    /// Returns `false` if nothing is different now.
    fn update(&self, event: DiscoveryEvent) -> bool {
        !self.is_own(&event) && self.search().update(event)
    }

    /// The same for what the search with this `number` tells, unless it is over.
    fn update_from(&self, number: u32, event: DiscoveryEvent) -> bool {
        let mut search = self.search();
        search.number == number && !self.is_own(&event) && search.update(event)
    }

    fn is_own(&self, event: &DiscoveryEvent) -> bool {
        matches!(event, DiscoveryEvent::Found(device) if device.fingerprint == Some(self.own))
    }

    /// The number of the search to start now, or `None` if one is running.
    fn watch(&self) -> Option<u32> {
        let mut search = self.search();
        search.watchers += 1;
        (search.watchers == 1).then_some(search.number)
    }

    /// Returns `false` if somebody else still watches. Otherwise the search is over, and nobody
    /// will tell when one of its devices leaves. So they do not count as near any more.
    fn unwatch(&self) -> bool {
        let mut search = self.search();
        search.watchers = search.watchers.saturating_sub(1);
        let is_over = search.watchers == 0;
        if is_over {
            search.number += 1;
            search.devices.clear();
        }
        is_over
    }

    fn search(&self) -> MutexGuard<'_, Search> {
        self.search.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn list(&self) -> Vec<NearbyDevice> {
        self.search()
            .devices
            .values()
            .map(|device| NearbyDevice {
                name: device.name.clone(),
                fingerprint: device.fingerprint,
                platform: device.platform,
                addresses: device.addresses.clone(),
            })
            .collect()
    }
}

impl App {
    /// Looks for other devices until [`Self::stop_browsing`] was called as often as this.
    pub fn browse(&self) {
        let Some(discovery) = &self.discovery else {
            return;
        };
        let Some(number) = self.nearby.watch() else {
            return;
        };
        let nearby = Arc::clone(&self.nearby);
        let listener: Arc<dyn AppListener> = Arc::clone(&self.listener);
        let started = discovery.browse(move |event| {
            if nearby.update_from(number, event) {
                listener.changed();
            }
        });
        if let Err(error) = started {
            tracing::warn!(%error, "devices on the network cannot be found");
            self.nearby.unwatch();
        }
    }

    pub fn stop_browsing(&self) {
        if !self.nearby.unwatch() {
            return;
        }
        if let Some(discovery) = &self.discovery {
            discovery.stop_browsing();
        }
        self.listener.changed();
    }

    /// For systems that look for devices themselves, like iOS.
    pub fn report_nearby(&self, event: DiscoveryEvent) {
        if self.nearby.update(event) {
            self.listener.changed();
        }
    }

    pub(crate) fn device_book(&self) -> DeviceBook {
        let settings = self.settings();
        DeviceBook {
            nearby: self.nearby.list(),
            saved: self
                .saved
                .list()
                .into_iter()
                .map(SavedDevice::from)
                .collect(),
            trusted: self.trusted_devices_now(&settings),
            usual_port: settings.port,
        }
    }

    /// With what they may really do, as far as the settings allow it to anybody.
    fn trusted_devices_now(&self, settings: &AppSettings) -> Vec<TrustedDevice> {
        let shared = settings.host_policy().permission_cap();
        let mut trusted = self.trusted_devices();
        for device in &mut trusted {
            device.permissions = device.permissions.intersect(shared);
        }
        trusted
    }

    /// Finds the device for a typed ID, name or address, or for the ID of a listed device.
    pub fn find(&self, text: &str) -> AppResult<Target> {
        if text.trim().is_empty() {
            return Err(AppError::invalid("Type an ID, a name or an address."));
        }
        Ok(self.device_book().find(text))
    }

    /// Takes the device out of the saved ones. While it is near, it is still listed.
    pub fn forget(&self, device_id: &str) -> AppResult<()> {
        let saved = self.saved.list();
        let Some(host) = saved
            .iter()
            .find(|host| host.fingerprint.device_id().as_str() == device_id)
        else {
            return Ok(());
        };
        self.saved.remove(&host.fingerprint).map_err(not_saved)?;
        self.listener.changed();
        Ok(())
    }

    /// The device is no longer let in without asking. Ends its sessions.
    pub fn make_ask(&self, device_id: &str) -> AppResult<()> {
        let trusted = self.trusted_devices();
        let Some(device) = trusted
            .into_iter()
            .map(|trusted| trusted.device)
            .find(|device| device.fingerprint.device_id().as_str() == device_id)
        else {
            return Ok(());
        };
        match self.host() {
            Some(host) => {
                host.revoke_device(&device.fingerprint).map_err(not_saved)?;
            }
            None => {
                self.trust.remove(&device.fingerprint).map_err(not_saved)?;
                self.audit.record(AuditEvent::DeviceRevoked {
                    device: device.fingerprint,
                    name: device.name.to_string(),
                });
            }
        }
        let changing = self.settings.changing();
        let told = self.use_at_sign_in();
        drop(changing);
        self.listener.changed();
        told
    }
}

fn not_saved(error: StorageError) -> AppError {
    AppError::failed(NOT_SAVED, error)
}

#[cfg(test)]
mod tests {
    use cdrp_domain::Platform;

    use super::*;

    fn nearby() -> Nearby {
        Nearby::new(DeviceFingerprint::from_bytes([1; 32]))
    }

    fn found(number: u8) -> DiscoveryEvent {
        DiscoveryEvent::Found(DiscoveredDevice {
            instance: format!("device {number}"),
            name: format!("Device {number}"),
            fingerprint: Some(DeviceFingerprint::from_bytes([number; 32])),
            platform: Platform::Linux,
            addresses: Vec::new(),
        })
    }

    #[test]
    fn this_device_and_old_news_change_nothing() {
        let nearby = nearby();
        assert!(!nearby.update(found(1)), "this device itself");
        assert!(nearby.update(found(2)));
        assert!(!nearby.update(found(2)), "known already");
        let instance = "device 2".to_owned();
        assert!(nearby.update(DiscoveryEvent::Lost { instance }));
        assert!(nearby.list().is_empty());
    }

    #[test]
    fn a_search_that_is_over_leaves_no_devices_behind() {
        let nearby = nearby();
        let first = nearby.watch().unwrap();
        assert!(nearby.update_from(first, found(2)));

        assert!(nearby.unwatch());
        assert!(nearby.list().is_empty());

        // It tells the last things late.
        assert!(!nearby.update_from(first, found(3)));
        let second = nearby.watch().unwrap();
        assert!(!nearby.update_from(first, found(3)));
        assert!(nearby.update_from(second, found(4)));
        assert_eq!(nearby.list().len(), 1);
    }

    #[test]
    fn a_new_page_keeps_the_search_when_the_old_one_closes() {
        let nearby = nearby();
        let search = nearby.watch().unwrap();
        assert!(nearby.update_from(search, found(2)));
        assert_eq!(nearby.watch(), None, "it is running already");

        assert!(!nearby.unwatch());
        assert!(nearby.update_from(search, found(3)));
        assert_eq!(nearby.list().len(), 2);
    }
}
