//! A one-slot mailbox between a capture thread and the encoder thread.

use std::sync::{Condvar, Mutex};
use std::time::Duration;

use cdrp_application::ports::RawFrame;

/// Holds only the newest frame; older ones are dropped.
#[derive(Default)]
pub(crate) struct LatestFrame {
    slot: Mutex<Option<RawFrame>>,
    ready: Condvar,
}

impl LatestFrame {
    pub(crate) fn put(&self, frame: RawFrame) {
        if let Ok(mut slot) = self.slot.lock() {
            *slot = Some(frame);
            self.ready.notify_one();
        }
    }

    pub(crate) fn take(&self, timeout: Duration) -> Option<RawFrame> {
        let slot = self.slot.lock().ok()?;
        let (mut slot, _) = self
            .ready
            .wait_timeout_while(slot, timeout, |frame| frame.is_none())
            .ok()?;
        slot.take()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn latest_frame_times_out_when_empty() {
        let latest = LatestFrame::default();
        assert!(latest.take(Duration::from_millis(5)).is_none());
        latest.put(RawFrame {
            width: 1,
            height: 1,
            stride: 4,
            bgra: vec![1, 2, 3, 4],
        });
        assert!(latest.take(Duration::from_millis(5)).is_some());
        assert!(latest.take(Duration::from_millis(5)).is_none());
    }
}
