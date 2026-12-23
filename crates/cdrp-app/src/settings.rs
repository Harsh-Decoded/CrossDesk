//! Changing a setting: check it, keep it, use it at once, and write it into the activity log.

use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard, PoisonError};

use cdrp_application::ports::{AuditEvent, AuditLog, ChangedSetting};
use cdrp_domain::{DeviceName, Permission, PermissionSet};
use cdrp_presentation::{Access, Rights, Theme, password_problem};
use cdrp_security::PasswordVerifier;
use cdrp_storage::{AppSettings, SettingsStore};
use cdrp_transport::QuicListener;
use serde::Deserialize;
use zeroize::Zeroizing;

use crate::App;
use crate::error::{AppError, AppResult};

pub(crate) const NOT_SAVED: &str = "This could not be saved. Try again.";
pub(crate) const CHOOSE_PASSWORD: &str = "Choose a password first.";
const FIRST_PORT: u16 = 1024;

/// One setting and its new value.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", content = "value", rename_all = "camelCase")]
pub enum Change {
    DeviceName(String),
    ShareClipboard(bool),
    ShareFiles(bool),
    /// Others can be allowed to hear what this device plays.
    ShareSound(bool),
    DownloadFolder(PathBuf),
    /// As it was typed.
    Port(String),
    Theme(Theme),
    StartAtSignIn(bool),
    /// Windows: others can also connect before anyone signs in (ADR-013).
    SignInAccess(bool),
}

/// The password for this device, with what people who have it may do.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NewPassword {
    pub password: Zeroizing<String>,
    pub rights: Rights,
}

impl std::fmt::Debug for NewPassword {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewPassword")
            .field("rights", &self.rights)
            .finish_non_exhaustive()
    }
}

/// The settings of this device, here and in their file.
pub(crate) struct KeptSettings {
    store: SettingsStore,
    now: Mutex<AppSettings>,
    changing: Mutex<()>,
}

impl KeptSettings {
    pub fn new(store: SettingsStore, now: AppSettings) -> Self {
        Self {
            store,
            now: Mutex::new(now),
            changing: Mutex::default(),
        }
    }

    pub fn now(&self) -> AppSettings {
        match self.now.lock() {
            Ok(settings) => settings.clone(),
            Err(poisoned) => poisoned.into_inner().clone(),
        }
    }

    /// Hold this from reading the settings until the new ones are saved. Otherwise two changes at
    /// the same time undo each other.
    pub fn changing(&self) -> MutexGuard<'_, ()> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Saves new settings and returns the ones before. If they cannot be saved, the old ones stay.
    pub fn save(&self, new: AppSettings) -> AppResult<AppSettings> {
        self.store
            .save(&new)
            .map_err(|error| AppError::failed(NOT_SAVED, error))?;
        match self.now.lock() {
            Ok(mut settings) => Ok(std::mem::replace(&mut *settings, new)),
            Err(_) => Err(AppError::invalid(NOT_SAVED)),
        }
    }
}

impl App {
    /// Changes one setting. It works at once.
    pub fn change(&self, change: Change) -> AppResult<()> {
        let changing = self.settings.changing();
        self.change_one(change)?;
        drop(changing);
        self.listener.changed();
        Ok(())
    }

    fn change_one(&self, change: Change) -> AppResult<()> {
        let mut settings = self.settings();
        match change {
            Change::DeviceName(name) => settings.device_name = checked_name(&name)?,
            Change::ShareClipboard(on) => settings.clipboard_enabled = on,
            Change::ShareFiles(on) => settings.file_transfer_enabled = on,
            Change::ShareSound(on) => settings.sound_enabled = on,
            Change::DownloadFolder(folder) => settings.download_folder = Some(folder),
            Change::Port(port) => settings.port = checked_port(&port)?,
            Change::Theme(theme) => settings.theme = theme,
            Change::StartAtSignIn(on) => settings.launch_at_startup = on,
            Change::SignInAccess(on) => return self.change_sign_in_access(on),
        }
        let other_port = settings.port != self.settings().port;
        let new_door = if other_port && settings.hosting_enabled && self.host().is_some() {
            Some(self.bind(settings.port)?)
        } else {
            None
        };
        self.keep(settings, new_door)?;
        self.refresh_sign_in_service();
        Ok(())
    }

    /// Chooses who can connect. Slow with a new password, on purpose: making a password hard to
    /// guess takes time.
    ///
    /// This screen must be ready to be shared first, see [`App::share_with`].
    pub fn set_access(&self, access: Access, new: Option<NewPassword>) -> AppResult<()> {
        let new = new.map(checked_password).transpose()?;
        // After the slow part, so that other settings can be changed meanwhile.
        let changing = self.settings.changing();
        let kept = self.keep_access(access, new);
        drop(changing);
        self.listener.changed();
        kept
    }

    fn keep_access(
        &self,
        access: Access,
        new: Option<(PasswordVerifier, Rights)>,
    ) -> AppResult<()> {
        let mut settings = self.settings();
        if let Some((password, rights)) = new {
            settings.unattended_password = Some(password);
            settings.unattended_permissions = PermissionSet::from(rights);
            // Without the switch no app shows a tick for it, so nobody agreed to it.
            if !settings.sound_enabled {
                settings.unattended_permissions =
                    settings.unattended_permissions.without(Permission::Sound);
            }
        }
        if access.needs_password() && settings.unattended_password.is_none() {
            return Err(AppError::invalid(CHOOSE_PASSWORD));
        }
        settings.set_access(access);
        let new_door = if access.hosting() && !self.is_reachable() {
            Some(self.bind(settings.port)?)
        } else {
            None
        };
        self.keep(settings, new_door)?;
        self.use_at_sign_in()
    }

    /// Saves new settings, uses them, and writes into the activity log what is different.
    fn keep(&self, new: AppSettings, new_door: Option<QuicListener>) -> AppResult<()> {
        let choice_before = self.access();
        let old = self.settings.save(new.clone())?;

        if let Some(host) = self.host() {
            host.update_policy(new.host_policy());
        }
        if let Some(folder) = &new.download_folder {
            self.downloads.set(folder.clone());
        }
        let renamed = old.device_name != new.device_name;
        if renamed {
            self.viewer
                .rename(DeviceName::sanitize_or_default(&new.device_name));
        }
        if !new.hosting_enabled {
            self.close_door();
        } else if let Some(door) = new_door {
            self.open_door(door);
        } else if renamed && self.is_reachable() {
            self.announce();
        }

        let mut changes = old.host_policy().changes_to(&new.host_policy());
        if choice_before != self.access() && !changes.contains(&ChangedSetting::Access) {
            changes.push(ChangedSetting::Access);
        }
        if old.sign_in_access != new.sign_in_access {
            changes.push(ChangedSetting::SignInAccess);
        }
        for setting in changes {
            self.audit.record(AuditEvent::SettingsChanged { setting });
        }
        Ok(())
    }

    /// Who can connect now. Nobody can while this device cannot be reached, whatever was chosen.
    pub fn access(&self) -> Access {
        self.settings().access(self.is_reachable())
    }
}

fn checked_password(new: NewPassword) -> AppResult<(PasswordVerifier, Rights)> {
    if let Some(problem) = password_problem(&new.password, &new.password) {
        return Err(AppError::invalid(problem));
    }
    let verifier = PasswordVerifier::create(&new.password)
        .map_err(|error| AppError::failed(NOT_SAVED, error))?;
    Ok((verifier, new.rights))
}

fn checked_name(name: &str) -> AppResult<String> {
    DeviceName::new(name)
        .map(|name| name.to_string())
        .map_err(|_| {
            AppError::Invalid(format!(
                "Use 1 to {} letters for the name.",
                DeviceName::MAX_CHARS
            ))
        })
}

fn checked_port(port: &str) -> AppResult<u16> {
    port.trim()
        .parse()
        .ok()
        .filter(|port| *port >= FIRST_PORT)
        .ok_or_else(|| {
            AppError::Invalid(format!("Use a number from {FIRST_PORT} to {}.", u16::MAX))
        })
}
