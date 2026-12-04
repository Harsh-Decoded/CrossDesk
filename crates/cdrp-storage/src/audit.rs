//! Append-only audit log in JSON Lines format, rotated at 1 MiB.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use cdrp_application::ports::{AuditEvent, AuditLog};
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
                    "{viewer_name} from {address} via {method:?}, permissions {:#06b}",
                    permissions.bits()
                ),
            ),
            AuditEvent::SessionEnded { viewer, reason } => (
                "session_ended",
                Some(viewer.device_id().to_string()),
                format!("{reason:?}"),
            ),
            AuditEvent::AuthenticationFailed { address, method } => (
                "authentication_failed",
                None,
                format!("{address} via {method:?}"),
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

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::{AuthMethod, DeviceFingerprint};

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
