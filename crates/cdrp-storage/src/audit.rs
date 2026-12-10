//! Append-only audit log in JSON Lines format, rotated at 1 MiB.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use cdrp_application::ports::{AuditEvent, AuditLog};
use cdrp_domain::{Permission, PermissionSet};
use serde::{Deserialize, Serialize};

const MAX_LOG_BYTES: u64 = 1024 * 1024;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AuditRecord {
    pub unix_time: u64,
    pub kind: String,
    /// Short device ID (never a secret).
    pub device: Option<String>,
    pub detail: String,
}

impl AuditRecord {
    /// Short heading for the activity list.
    pub fn title(&self) -> &'static str {
        match self.kind.as_str() {
            "session_started" => "Session started",
            "session_ended" => "Session ended",
            "screen_not_shared" => "Signed in, screen not shared",
            "authentication_failed" => "Failed sign-in",
            "device_trusted" => "Device trusted",
            "device_revoked" => "Access removed",
            "file_received" => "File received",
            "settings_changed" => "Settings changed",
            _ => "Other",
        }
    }

    fn from_event(event: &AuditEvent, unix_time: u64) -> Self {
        let (kind, device, detail) = match event {
            AuditEvent::SessionStarted {
                viewer,
                viewer_name,
                address,
                method,
                permissions,
            } => (
                "session_started",
                Some(viewer.device_id().to_string()),
                format!(
                    "{viewer_name} from {address}, {}. Allowed: {}",
                    method.describe(),
                    describe_permissions(*permissions)
                ),
            ),
            AuditEvent::SessionEnded { viewer, reason } => (
                "session_ended",
                Some(viewer.device_id().to_string()),
                reason.describe().to_owned(),
            ),
            AuditEvent::ScreenNotShared {
                viewer,
                viewer_name,
                address,
                method,
                reason,
            } => (
                "screen_not_shared",
                Some(viewer.device_id().to_string()),
                format!(
                    "{viewer_name} from {address}, {}. {}",
                    method.describe(),
                    reason.describe()
                ),
            ),
            AuditEvent::AuthenticationFailed { address, method } => (
                "authentication_failed",
                None,
                format!("{address}, {}", method.describe()),
            ),
            AuditEvent::DeviceTrusted { device } => (
                "device_trusted",
                Some(device.device_id().to_string()),
                String::new(),
            ),
            AuditEvent::DeviceRevoked { device } => (
                "device_revoked",
                Some(device.device_id().to_string()),
                String::new(),
            ),
            AuditEvent::FileReceived { viewer, bytes } => (
                "file_received",
                Some(viewer.device_id().to_string()),
                format!("{bytes} bytes"),
            ),
            AuditEvent::SettingsChanged { what } => ("settings_changed", None, what.clone()),
        };
        Self {
            unix_time,
            kind: kind.to_owned(),
            device,
            detail,
        }
    }
}

#[derive(Debug)]
pub struct JsonlAuditLog {
    path: PathBuf,
    lock: Mutex<()>,
}

impl JsonlAuditLog {
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    /// Newest records first.
    pub fn recent(&self, limit: usize) -> Vec<AuditRecord> {
        let Ok(file) = fs::File::open(&self.path) else {
            return Vec::new();
        };
        let mut records: Vec<AuditRecord> = BufReader::new(file)
            .lines()
            .map_while(Result::ok)
            .filter_map(|line| serde_json::from_str(&line).ok())
            .collect();
        records.reverse();
        records.truncate(limit);
        records
    }

    fn append(&self, record: &AuditRecord) -> std::io::Result<()> {
        let _guard = self.lock.lock();
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent)?;
        }
        if fs::metadata(&self.path).map(|m| m.len()).unwrap_or(0) > MAX_LOG_BYTES {
            fs::rename(&self.path, self.path.with_extension("log.1"))?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)?;
        let line = serde_json::to_string(record).map_err(std::io::Error::other)?;
        writeln!(file, "{line}")
    }
}

impl AuditLog for JsonlAuditLog {
    fn record(&self, event: AuditEvent) {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        if let Err(error) = self.append(&AuditRecord::from_event(&event, now)) {
            tracing::warn!(%error, "could not write audit log");
        }
    }
}

fn describe_permissions(permissions: PermissionSet) -> String {
    let names: Vec<&str> = [
        (Permission::ViewScreen, "see the screen"),
        (Permission::ControlInput, "control"),
        (Permission::Clipboard, "clipboard"),
        (Permission::FileTransfer, "files"),
    ]
    .into_iter()
    .filter(|(permission, _)| permissions.allows(*permission))
    .map(|(_, name)| name)
    .collect();
    names.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::{AuthMethod, CloseReason, DeviceFingerprint};

    #[test]
    fn records_are_appended_and_read_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let log = JsonlAuditLog::new(dir.path().join("audit.log"));
        log.record(AuditEvent::AuthenticationFailed {
            address: "1.2.3.4:5".to_owned(),
            method: AuthMethod::Password,
        });
        log.record(AuditEvent::DeviceTrusted {
            device: DeviceFingerprint::from_bytes([3; 32]),
        });
        let records = log.recent(10);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].kind, "device_trusted");
        assert_eq!(records[1].kind, "authentication_failed");
    }

    #[test]
    fn a_screen_that_was_not_shared_reads_plainly() {
        let dir = tempfile::tempdir().unwrap();
        let log = JsonlAuditLog::new(dir.path().join("audit.log"));
        log.record(AuditEvent::ScreenNotShared {
            viewer: DeviceFingerprint::from_bytes([4; 32]),
            viewer_name: "Pixel".to_owned(),
            address: "192.168.1.40:50000".to_owned(),
            method: AuthMethod::Password,
            reason: CloseReason::ConsentDenied,
        });
        let record = log.recent(1).remove(0);
        assert_eq!(record.title(), "Signed in, screen not shared");
        assert_eq!(
            record.detail,
            "Pixel from 192.168.1.40:50000, with the password. The person at the other device declined."
        );
    }

    #[test]
    fn records_read_like_plain_sentences() {
        let dir = tempfile::tempdir().unwrap();
        let log = JsonlAuditLog::new(dir.path().join("audit.log"));
        log.record(AuditEvent::SessionEnded {
            viewer: DeviceFingerprint::from_bytes([3; 32]),
            reason: CloseReason::HostDisconnected,
        });
        let record = log.recent(1).remove(0);
        assert_eq!(record.title(), "Session ended");
        assert_eq!(record.detail, "The other device ended the session.");
    }

    #[test]
    fn log_rotates_when_large() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.log");
        fs::write(&path, vec![b'x'; (MAX_LOG_BYTES + 1) as usize]).unwrap();
        let log = JsonlAuditLog::new(path.clone());
        log.record(AuditEvent::SettingsChanged { what: "x".into() });
        assert!(path.with_extension("log.1").exists());
        assert_eq!(log.recent(10).len(), 1);
    }
}
