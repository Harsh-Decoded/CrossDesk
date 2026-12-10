//! Clipboard sharing rules.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use thiserror::Error;

pub const MAX_CLIPBOARD_BYTES: usize = 1024 * 1024;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ClipboardError {
    #[error("clipboard text is empty")]
    Empty,
    #[error("clipboard text exceeds {MAX_CLIPBOARD_BYTES} bytes")]
    TooLarge,
}

/// Clipboard text ready to send. Line endings are normalized to `\n` on the wire.
#[derive(Clone, PartialEq, Eq)]
pub struct ClipboardText(String);

impl ClipboardText {
    pub fn new(value: &str) -> Result<Self, ClipboardError> {
        if value.is_empty() {
            return Err(ClipboardError::Empty);
        }
        if value.len() > MAX_CLIPBOARD_BYTES {
            return Err(ClipboardError::TooLarge);
        }
        Ok(Self(value.replace("\r\n", "\n")))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn into_string(self) -> String {
        self.0
    }

    /// Text with the line endings the local OS expects.
    pub fn to_native(&self) -> String {
        if cfg!(windows) {
            self.0.replace('\n', "\r\n")
        } else {
            self.0.clone()
        }
    }
}

// Clipboard content is private: never print it.
impl std::fmt::Debug for ClipboardText {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ClipboardText({} bytes)", self.0.len())
    }
}

/// Stops sync loops: text we just received must not be echoed back as a "local change".
#[derive(Debug, Default)]
pub struct ClipboardLoopGuard {
    last_seen: Option<u64>,
}

impl ClipboardLoopGuard {
    pub fn new() -> Self {
        Self::default()
    }

    /// Call after writing remote text into the local clipboard.
    pub fn remember_applied(&mut self, text: &ClipboardText) {
        self.last_seen = Some(Self::fingerprint(text.as_str()));
    }

    /// Returns `true` when local clipboard text is new and should be sent to the peer.
    pub fn should_send(&mut self, local: &ClipboardText) -> bool {
        let fingerprint = Self::fingerprint(local.as_str());
        if self.last_seen == Some(fingerprint) {
            return false;
        }
        self.last_seen = Some(fingerprint);
        true
    }

    fn fingerprint(text: &str) -> u64 {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        hasher.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_windows_line_endings() {
        let text = ClipboardText::new("a\r\nb").unwrap();
        assert_eq!(text.as_str(), "a\nb");
    }

    #[test]
    fn rejects_empty_and_huge_text() {
        assert_eq!(ClipboardText::new(""), Err(ClipboardError::Empty));
        let huge = "x".repeat(MAX_CLIPBOARD_BYTES + 1);
        assert_eq!(ClipboardText::new(&huge), Err(ClipboardError::TooLarge));
    }

    #[test]
    fn debug_output_hides_content() {
        let text = ClipboardText::new("secret").unwrap();
        assert!(!format!("{text:?}").contains("secret"));
    }

    #[test]
    fn guard_blocks_echo_of_applied_text() {
        let mut guard = ClipboardLoopGuard::new();
        let remote = ClipboardText::new("from peer").unwrap();
        guard.remember_applied(&remote);
        assert!(!guard.should_send(&remote));
    }

    #[test]
    fn guard_sends_each_new_local_change_once() {
        let mut guard = ClipboardLoopGuard::new();
        let local = ClipboardText::new("typed here").unwrap();
        assert!(guard.should_send(&local));
        assert!(!guard.should_send(&local));
        assert!(guard.should_send(&ClipboardText::new("changed").unwrap()));
    }
}
