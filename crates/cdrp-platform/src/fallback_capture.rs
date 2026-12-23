//! Switches to a second screen capture when the preferred one fails.

use std::time::Duration;

use cdrp_application::ports::{MediaError, RawFrame, ScreenCapture};
use cdrp_domain::MonitorInfo;

pub(crate) struct FallbackCapture {
    preferred: Box<dyn ScreenCapture>,
    fallback: Box<dyn ScreenCapture>,
    using_fallback: bool,
    monitor_id: Option<u32>,
}

impl std::fmt::Debug for FallbackCapture {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FallbackCapture")
            .field("using_fallback", &self.using_fallback)
            .finish_non_exhaustive()
    }
}

impl FallbackCapture {
    pub(crate) fn new(preferred: Box<dyn ScreenCapture>, fallback: Box<dyn ScreenCapture>) -> Self {
        Self {
            preferred,
            fallback,
            using_fallback: false,
            monitor_id: None,
        }
    }

    fn switch_to_fallback(&mut self, error: &MediaError) -> Result<(), MediaError> {
        tracing::warn!(%error, "preferred screen capture failed; using the fallback");
        self.preferred.stop();
        self.using_fallback = true;
        match self.monitor_id {
            Some(id) => self.fallback.start(id),
            None => Ok(()),
        }
    }

    fn active(&mut self) -> &mut dyn ScreenCapture {
        if self.using_fallback {
            self.fallback.as_mut()
        } else {
            self.preferred.as_mut()
        }
    }
}

impl ScreenCapture for FallbackCapture {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        if self.using_fallback {
            self.fallback.monitors()
        } else {
            self.preferred.monitors()
        }
    }

    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
        self.monitor_id = Some(monitor_id);
        if self.using_fallback {
            return self.fallback.start(monitor_id);
        }
        match self.preferred.start(monitor_id) {
            Ok(()) => Ok(()),
            Err(error) => self.switch_to_fallback(&error),
        }
    }

    fn next_frame(&mut self, timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
        match self.active().next_frame(timeout) {
            Err(error) if !self.using_fallback => {
                self.switch_to_fallback(&error)?;
                Ok(None)
            }
            result => result,
        }
    }

    fn stop(&mut self) {
        self.active().stop();
    }

    /// The fallback never draws the pointer, so there is nothing to choose then.
    fn can_hide_pointer(&self) -> bool {
        !self.using_fallback && self.preferred.can_hide_pointer()
    }

    fn show_pointer(&mut self, shown: bool) -> Result<(), MediaError> {
        if self.using_fallback {
            return Ok(());
        }
        match self.preferred.show_pointer(shown) {
            Ok(()) => Ok(()),
            Err(error) => self.switch_to_fallback(&error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Fake {
        fails: bool,
        /// It breaks when the pointer is hidden or shown.
        stuck_pointer: bool,
        started: Option<u32>,
    }

    impl Fake {
        fn boxed(fails: bool) -> Box<dyn ScreenCapture> {
            Box::new(Self {
                fails,
                stuck_pointer: false,
                started: None,
            })
        }
    }

    impl ScreenCapture for Fake {
        fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
            Ok(vec![])
        }
        fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
            if self.fails {
                return Err(MediaError::CaptureUnavailable("unsupported".into()));
            }
            self.started = Some(monitor_id);
            Ok(())
        }
        fn next_frame(&mut self, _timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
            if self.fails {
                return Err(MediaError::CaptureUnavailable("lost".into()));
            }
            Ok(self.started.map(|_| RawFrame {
                width: 1,
                height: 1,
                stride: 4,
                bgra: vec![0; 4],
            }))
        }
        fn stop(&mut self) {}
        fn can_hide_pointer(&self) -> bool {
            true
        }
        fn show_pointer(&mut self, _shown: bool) -> Result<(), MediaError> {
            if self.stuck_pointer {
                return Err(MediaError::CaptureUnavailable("lost".into()));
            }
            Ok(())
        }
    }

    #[test]
    fn uses_the_preferred_capture_when_it_works() {
        let mut capture = FallbackCapture::new(Fake::boxed(false), Fake::boxed(true));
        capture.start(3).unwrap();
        assert!(capture.next_frame(Duration::ZERO).unwrap().is_some());
        assert!(!capture.using_fallback);
    }

    #[test]
    fn falls_back_when_the_preferred_capture_cannot_start() {
        let mut capture = FallbackCapture::new(Fake::boxed(true), Fake::boxed(false));
        capture.start(3).unwrap();
        assert!(capture.using_fallback);
        assert!(capture.next_frame(Duration::ZERO).unwrap().is_some());
    }

    #[test]
    fn goes_on_with_the_fallback_when_the_pointer_cannot_be_hidden() {
        let preferred = Box::new(Fake {
            fails: false,
            stuck_pointer: true,
            started: None,
        });
        let mut capture = FallbackCapture::new(preferred, Fake::boxed(false));
        assert!(capture.can_hide_pointer());
        capture.start(3).unwrap();
        capture.show_pointer(false).unwrap();
        assert!(capture.using_fallback && !capture.can_hide_pointer());
        assert!(capture.next_frame(Duration::ZERO).unwrap().is_some());
    }

    #[test]
    fn reports_the_error_when_both_fail() {
        let mut capture = FallbackCapture::new(Fake::boxed(true), Fake::boxed(true));
        assert!(capture.start(3).is_err());
    }
}
