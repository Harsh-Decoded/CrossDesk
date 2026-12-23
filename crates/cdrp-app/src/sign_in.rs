//! Windows: others can also connect before anyone signs in (ADR-013).
//!
//! The service that shares the sign-in screen works from its own copies of the files of this
//! device. So it has to hear about every change here, above all when nobody may come in any more.

use std::io;

use cdrp_application::ports::{AuditEvent, AuditLog, ChangedSetting};
use cdrp_storage::{AppPaths, AppSettings};

use crate::App;
use crate::error::{AppError, AppResult};
use crate::settings::CHOOSE_PASSWORD;

const NOT_CHANGED: &str = "Connecting before anyone signs in could not be changed. Try again.";

/// The service that shares the sign-in screen.
pub trait SignInService: Send + Sync {
    /// Lets people in with new copies of these files.
    fn copy(&self, files: &AppPaths) -> io::Result<()>;
    /// Deletes the copies, so that nobody can connect before sign-in.
    fn delete_copies(&self) -> io::Result<()>;
}

impl App {
    pub(crate) fn change_sign_in_access(&self, on: bool) -> AppResult<()> {
        let old = self.settings();
        if old.sign_in_access == on {
            return Ok(());
        }
        if on && old.unattended_password.is_none() {
            return Err(AppError::invalid(CHOOSE_PASSWORD));
        }
        self.settings.save(AppSettings {
            sign_in_access: on,
            ..old
        })?;
        if let Err(error) = self.tell_sign_in_service() {
            // What the screen says must stay true.
            self.settings.save(AppSettings {
                sign_in_access: !on,
                ..self.settings()
            })?;
            return Err(AppError::failed(NOT_CHANGED, error));
        }
        self.audit.record(AuditEvent::SettingsChanged {
            setting: ChangedSetting::SignInAccess,
        });
        Ok(())
    }

    /// Call after any other setting changed, and when the app starts.
    pub(crate) fn refresh_sign_in_service(&self) {
        if let Err(error) = self.tell_sign_in_service() {
            tracing::warn!(%error, "the sign-in screen still uses the earlier settings");
        }
    }

    /// Call after somebody lost or got the right to connect: then the person has to know if the
    /// service did not hear about it.
    pub(crate) fn use_at_sign_in(&self) -> AppResult<()> {
        self.tell_sign_in_service().map_err(|error| {
            let company = &self.presenter.brand().name;
            let message = format!(
                "The sign-in screen still uses what was chosen before. Open {company} again to \
                 try once more."
            );
            AppError::failed(&message, error)
        })
    }

    fn tell_sign_in_service(&self) -> io::Result<()> {
        let settings = self.settings();
        let lets_in = settings.sign_in_access
            && settings.hosting_enabled
            && self.presenter.brand().purpose.can_be_seen();
        if !lets_in && !settings.sign_in_copies {
            return Ok(());
        }
        let service = self
            .sign_in_service
            .as_ref()
            .ok_or(io::ErrorKind::Unsupported)?;
        if lets_in {
            // Noted first: copies that nobody knows about would never be deleted.
            self.note_sign_in_copies(true)?;
            service.copy(&self.paths)
        } else {
            service.delete_copies()?;
            self.note_sign_in_copies(false)
        }
    }

    fn note_sign_in_copies(&self, there: bool) -> io::Result<()> {
        let settings = self.settings();
        if settings.sign_in_copies == there {
            return Ok(());
        }
        let noted = AppSettings {
            sign_in_copies: there,
            ..settings
        };
        self.settings
            .save(noted)
            .map(drop)
            .map_err(io::Error::other)
    }
}
