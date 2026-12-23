//! Append-only audit log in JSON Lines format, rotated at 1 MiB.

use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use cdrp_application::ports::{AuditEvent, AuditLog, AuditRecord};

const MAX_LOG_BYTES: u64 = 1024 * 1024;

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
        if let Err(error) = self.append(&AuditRecord::from_event(event, now)) {
            tracing::warn!(%error, "could not write audit log");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_application::ports::{AuditKind, ChangedSetting};
    use cdrp_domain::{AuthMethod, DeviceFingerprint, PermissionSet, SessionId};

    fn log(dir: &tempfile::TempDir) -> JsonlAuditLog {
        JsonlAuditLog::new(dir.path().join("audit.log"))
    }

    #[test]
    fn records_are_appended_and_read_newest_first() {
        let dir = tempfile::tempdir().unwrap();
        let log = log(&dir);
        log.record(AuditEvent::AuthenticationFailed {
            address: "1.2.3.4:5".to_owned(),
            method: AuthMethod::Password,
        });
        log.record(AuditEvent::DeviceTrusted {
            device: DeviceFingerprint::from_bytes([3; 32]),
            name: "Laptop".to_owned(),
        });
        let records = log.recent(10);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].kind, AuditKind::DeviceTrusted);
        assert_eq!(records[1].kind, AuditKind::AuthenticationFailed);
    }

    #[test]
    fn a_session_keeps_its_values() {
        let dir = tempfile::tempdir().unwrap();
        let log = log(&dir);
        let session_id = SessionId::new();
        log.record(AuditEvent::SessionStarted {
            session_id,
            viewer: DeviceFingerprint::from_bytes([4; 32]),
            viewer_name: "Pixel".to_owned(),
            address: "192.168.1.40:50000".to_owned(),
            method: AuthMethod::Password,
            permissions: PermissionSet::view_only(),
        });
        let record = log.recent(1).remove(0);
        assert_eq!(record.session, Some(session_id));
        assert_eq!(record.name.as_deref(), Some("Pixel"));
        assert_eq!(record.address.as_deref(), Some("192.168.1.40:50000"));
        assert_eq!(record.method, Some(AuthMethod::Password));
        assert_eq!(record.permissions, Some(PermissionSet::view_only()));
    }

    #[test]
    fn lines_of_older_and_newer_versions_can_be_read() {
        let dir = tempfile::tempdir().unwrap();
        let log = log(&dir);
        let lines = [
            r#"{"unix_time":5,"kind":"session_ended","device":"K7QM-2XAD-4FTR","detail":"The other device ended the session."}"#,
            r#"{"unix_time":6,"kind":"from_the_future","device":null,"detail":"","new":1}"#,
            "not a line",
        ];
        fs::write(&log.path, lines.join("\n")).unwrap();
        let records = log.recent(10);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].kind, AuditKind::Other);
        assert_eq!(records[1].kind, AuditKind::SessionEnded);
        assert_eq!(records[1].detail, "The other device ended the session.");
    }

    #[test]
    fn log_rotates_when_large() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("audit.log");
        fs::write(&path, vec![b'x'; (MAX_LOG_BYTES + 1) as usize]).unwrap();
        let log = JsonlAuditLog::new(path.clone());
        log.record(AuditEvent::SettingsChanged {
            setting: ChangedSetting::Access,
        });
        assert!(path.with_extension("log.1").exists());
        assert_eq!(log.recent(10).len(), 1);
    }
}
