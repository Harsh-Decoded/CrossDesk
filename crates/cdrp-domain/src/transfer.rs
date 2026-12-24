//! File-transfer rules: safe names and progress bookkeeping.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::names::readable;

/// Largest file a peer may offer (16 GiB).
pub const MAX_FILE_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const MAX_NAME_BYTES: usize = 200;
/// Longer ones are no extension, only a dot in the name.
const MAX_EXTENSION_BYTES: usize = 20;
pub(crate) const WINDOWS_RESERVED: [&str; 22] = [
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];
/// What Windows allows in no name.
pub(crate) const FORBIDDEN_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];

#[derive(Debug, Error, PartialEq, Eq)]
pub enum FileNameError {
    #[error("file name is empty")]
    Empty,
    #[error("file name is too long")]
    TooLong,
    #[error("file name is reserved by the operating system")]
    Reserved,
}

/// A file name that is safe to create inside the download folder on every OS.
///
/// Any directory part sent by the peer is dropped, so `../../etc/passwd` becomes `passwd`. So is
/// everything hidden, which could show `fdp.exe` as `exe.pdf`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SafeFileName(String);

impl SafeFileName {
    pub fn sanitize(raw: &str) -> Result<Self, FileNameError> {
        let cleaned = cleaned(raw);
        let trimmed = trimmed(&cleaned);
        if trimmed.is_empty() {
            return Err(FileNameError::Empty);
        }
        if trimmed.len() > MAX_NAME_BYTES {
            return Err(FileNameError::TooLong);
        }
        let stem = trimmed
            .split('.')
            .next()
            .unwrap_or_default()
            .to_ascii_uppercase();
        if WINDOWS_RESERVED.contains(&stem.as_str()) {
            return Err(FileNameError::Reserved);
        }
        Ok(Self(trimmed.to_owned()))
    }

    /// The closest name that is allowed, for a file that must not get lost because of its name.
    pub fn closest(raw: &str) -> Self {
        Self::sanitize(raw).unwrap_or_else(|_| {
            // It was empty, reserved or too long.
            let mut name = format!("_{}", trimmed(&cleaned(raw)));
            let extension = match name.rfind('.') {
                Some(dot) if name.len() - dot <= MAX_EXTENSION_BYTES => name.split_off(dot),
                _ => String::new(),
            };
            while name.len() + extension.len() > MAX_NAME_BYTES {
                name.pop();
            }
            Self(name + &extension)
        })
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Name for the n-th duplicate: `report.pdf` -> `report (2).pdf`.
    pub fn numbered(&self, n: u32) -> String {
        match self.0.rsplit_once('.') {
            Some((stem, ext)) if !stem.is_empty() => format!("{stem} ({n}).{ext}"),
            _ => self.numbered_folder(n),
        }
    }

    /// The same for a folder, which has no extension: `Plans 1.2` -> `Plans 1.2 (2)`.
    pub fn numbered_folder(&self, n: u32) -> String {
        format!("{} ({n})", self.0)
    }
}

/// Without the path, and without what no name can have.
fn cleaned(raw: &str) -> String {
    let last_part = raw.rsplit(['/', '\\']).next().unwrap_or_default();
    let mut name = readable(last_part);
    name.retain(|c| !FORBIDDEN_CHARS.contains(&c));
    name
}

/// Windows drops dots and spaces at the end. A dot at the start would hide the file.
fn trimmed(name: &str) -> &str {
    name.trim()
        .trim_end_matches(['.', ' '])
        .trim_start_matches('.')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TransferDirection {
    /// Viewer sends a file to the host.
    Upload,
    /// Host sends a file to the viewer.
    Download,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TransferError {
    #[error("file is larger than the {MAX_FILE_BYTES} byte limit")]
    TooLarge,
    #[error("peer sent more data than it announced")]
    Overflow,
    #[error("transfer ended early: {received} of {expected} bytes")]
    Incomplete { received: u64, expected: u64 },
}

/// Counts bytes of one incoming file and refuses anything past the announced size.
#[derive(Debug, Clone)]
pub struct TransferProgress {
    expected: u64,
    received: u64,
}

impl TransferProgress {
    pub fn new(expected: u64) -> Result<Self, TransferError> {
        if expected > MAX_FILE_BYTES {
            return Err(TransferError::TooLarge);
        }
        Ok(Self {
            expected,
            received: 0,
        })
    }

    pub fn add(&mut self, chunk_len: usize) -> Result<(), TransferError> {
        let next = self
            .received
            .checked_add(chunk_len as u64)
            .ok_or(TransferError::Overflow)?;
        if next > self.expected {
            return Err(TransferError::Overflow);
        }
        self.received = next;
        Ok(())
    }

    pub fn finish(&self) -> Result<(), TransferError> {
        if self.received == self.expected {
            Ok(())
        } else {
            Err(TransferError::Incomplete {
                received: self.received,
                expected: self.expected,
            })
        }
    }

    pub const fn received(&self) -> u64 {
        self.received
    }

    pub const fn expected(&self) -> u64 {
        self.expected
    }

    /// Progress from 0.0 to 1.0.
    pub fn fraction(&self) -> f64 {
        if self.expected == 0 {
            1.0
        } else {
            self.received as f64 / self.expected as f64
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn strips_directories() {
        assert_eq!(
            SafeFileName::sanitize("../../etc/passwd").unwrap().as_str(),
            "passwd"
        );
        assert_eq!(
            SafeFileName::sanitize("C:\\Windows\\system32\\evil.dll")
                .unwrap()
                .as_str(),
            "evil.dll"
        );
    }

    #[test]
    fn rejects_dot_names() {
        assert_eq!(SafeFileName::sanitize(".."), Err(FileNameError::Empty));
        assert_eq!(SafeFileName::sanitize("dir/"), Err(FileNameError::Empty));
    }

    #[test]
    fn removes_leading_dots_to_avoid_hidden_files() {
        assert_eq!(
            SafeFileName::sanitize(".bashrc").unwrap().as_str(),
            "bashrc"
        );
    }

    #[test]
    fn rejects_windows_reserved_names() {
        assert_eq!(
            SafeFileName::sanitize("con.txt"),
            Err(FileNameError::Reserved)
        );
        assert_eq!(SafeFileName::sanitize("LPT1"), Err(FileNameError::Reserved));
    }

    #[test]
    fn every_name_has_a_closest_one() {
        let closest = |raw: &str| SafeFileName::closest(raw).as_str().to_owned();
        assert_eq!(closest("a?b.txt"), "ab.txt");
        assert_eq!(closest("con.txt"), "_con.txt");
        assert_eq!(closest(".."), "_");
        let long = closest(&format!("{}.pdf", "é".repeat(300)));
        assert!(long.starts_with("_éé") && long.ends_with("é.pdf"));
        assert!(long.len() > MAX_NAME_BYTES - 2 && long.len() <= MAX_NAME_BYTES);
        let no_extension = closest(&format!("a.{}", "b".repeat(300)));
        assert_eq!(no_extension.len(), MAX_NAME_BYTES);
    }

    #[test]
    fn removes_forbidden_and_control_characters() {
        let name = SafeFileName::sanitize("re<po>rt\u{0}?.pdf").unwrap();
        assert_eq!(name.as_str(), "report.pdf");
    }

    #[test]
    fn shows_the_real_end_of_a_name() {
        let name = SafeFileName::sanitize("invoice\u{202e}fdp.exe").unwrap();
        assert_eq!(name.as_str(), "invoicefdp.exe");
        assert_eq!(
            SafeFileName::sanitize("co\u{200b}n.txt"),
            Err(FileNameError::Reserved)
        );
        assert_eq!(
            SafeFileName::sanitize("\u{3164}"),
            Err(FileNameError::Empty)
        );
    }

    #[test]
    fn rejects_overlong_names() {
        let long = format!("{}.txt", "a".repeat(300));
        assert_eq!(SafeFileName::sanitize(&long), Err(FileNameError::TooLong));
    }

    #[test]
    fn numbers_duplicates() {
        let name = SafeFileName::sanitize("report.pdf").unwrap();
        assert_eq!(name.numbered(2), "report (2).pdf");
        let plain = SafeFileName::sanitize("README").unwrap();
        assert_eq!(plain.numbered(3), "README (3)");
    }

    #[test]
    fn progress_rejects_overflow() {
        let mut progress = TransferProgress::new(10).unwrap();
        progress.add(6).unwrap();
        assert_eq!(progress.add(5), Err(TransferError::Overflow));
    }

    #[test]
    fn progress_detects_incomplete_files() {
        let mut progress = TransferProgress::new(10).unwrap();
        progress.add(4).unwrap();
        assert!(matches!(
            progress.finish(),
            Err(TransferError::Incomplete { .. })
        ));
        progress.add(6).unwrap();
        assert_eq!(progress.finish(), Ok(()));
        assert!((progress.fraction() - 1.0).abs() < f64::EPSILON);
    }

    #[test]
    fn rejects_huge_files() {
        assert_eq!(
            TransferProgress::new(MAX_FILE_BYTES + 1).unwrap_err(),
            TransferError::TooLarge
        );
    }

    proptest! {
        #[test]
        fn sanitized_names_never_contain_separators(raw in ".{0,300}") {
            if let Ok(name) = SafeFileName::sanitize(&raw) {
                prop_assert!(!name.as_str().contains('/'));
                prop_assert!(!name.as_str().contains('\\'));
                prop_assert!(!name.as_str().starts_with('.'));
                prop_assert!(name.as_str() != "..");
            }
        }
    }
}
