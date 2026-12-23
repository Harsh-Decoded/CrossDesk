//! Other devices: seen on the network, connected to before, or let in without asking.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use cdrp_application::ports::{AuditEvent, AuditLog, StorageError, TrustStore};
use cdrp_discovery::{DiscoveredDevice, DiscoveryEvent};
use cdrp_domain::DeviceFingerprint;
use cdrp_presentation::{DeviceBook, NearbyDevice, SavedDevice, Target};

use crate::error::{AppError, AppResult};
use crate::settings::NOT_SAVED;
use crate::{App, AppListener};

/// Devices that announce themselves on the network now.
#[derive(Debug)]
pub(crate) struct Nearby {
    own: DeviceFingerprint,
    /// By the name of their announcement.
    devices: Mutex<HashMap<String, DiscoveredDevice>>,
}

impl Nearby {
    pub fn new(own: DeviceFingerprint) -> Self {
        Self {
            own,
            devices: Mutex::default(),
        }
    }

    /// Returns `false` if nothing is different now.
    fn update(&self, event: DiscoveryEvent) -> bool {
        let Ok(mut devices) = self.devices.lock() else {
            return false;
        };
        match event {
            DiscoveryEvent::Found(device) if device.fingerprint == Some(self.own) => false,
            DiscoveryEvent::Found(device) => {
                let before = devices.insert(device.instance.clone(), device.clone());
                before != Some(device)
            }
            DiscoveryEvent::Lost { instance } => devices.remove(&instance).is_some(),
        }
    }

    fn list(&self) -> Vec<NearbyDevice> {
        let Ok(devices) = self.devices.lock() else {
            return Vec::new();
        };
        devices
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
    /// Looks for other devices until [`Self::stop_browsing`].
    pub fn browse(&self) {
        let Some(discovery) = &self.discovery else {
            return;
        };
        let nearby = Arc::clone(&self.nearby);
        let listener: Arc<dyn AppListener> = Arc::clone(&self.listener);
        let started = discovery.browse(move |event| {
            if nearby.update(event) {
                listener.changed();
            }
        });
        if let Err(error) = started {
            tracing::warn!(%error, "devices on the network cannot be found");
        }
    }

    pub fn stop_browsing(&self) {
        if let Some(discovery) = &self.discovery {
            discovery.stop_browsing();
        }
    }

    /// For systems that look for devices themselves, like iOS.
    pub fn report_nearby(&self, event: DiscoveryEvent) {
        if self.nearby.update(event) {
            self.listener.changed();
        }
    }

    pub(crate) fn device_book(&self) -> DeviceBook {
        DeviceBook {
            nearby: self.nearby.list(),
            saved: self
                .saved
                .list()
                .into_iter()
                .map(SavedDevice::from)
                .collect(),
            trusted: self.trusted_devices(),
            usual_port: self.settings().port,
        }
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
        let changing = self.changing();
        let told = self.use_at_sign_in();
        drop(changing);
        self.listener.changed();
        told
    }
}

fn not_saved(error: StorageError) -> AppError {
    AppError::failed(NOT_SAVED, error)
}
