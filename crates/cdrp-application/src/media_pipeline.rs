//! Turns a [`ScreenCapture`] and a [`VideoEncoder`] into a [`VideoSource`] with frame pacing.

use std::time::{Duration, Instant};

use cdrp_domain::{EncodedFrame, MonitorInfo, VideoSettings};

use crate::ports::{MediaError, RawFrame, ScreenCapture, VideoEncoder, VideoSource};

pub struct CaptureEncodeSource {
    capture: Box<dyn ScreenCapture>,
    encoder: Box<dyn VideoEncoder>,
    settings: VideoSettings,
    last_frame: Option<RawFrame>,
    force_keyframe: bool,
    next_due: Instant,
    started_at: Instant,
}

impl std::fmt::Debug for CaptureEncodeSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CaptureEncodeSource")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

impl CaptureEncodeSource {
    pub fn new(capture: Box<dyn ScreenCapture>, encoder: Box<dyn VideoEncoder>) -> Self {
        let now = Instant::now();
        Self {
            capture,
            encoder,
            settings: VideoSettings::default(),
            last_frame: None,
            force_keyframe: true,
            next_due: now,
            started_at: now,
        }
    }

    fn frame_interval(&self) -> Duration {
        Duration::from_secs(1) / self.settings.max_fps()
    }

    fn wait_until_due(&mut self) {
        let now = Instant::now();
        if let Some(remaining) = self.next_due.checked_duration_since(now) {
            std::thread::sleep(remaining);
        }
        self.next_due = (self.next_due + self.frame_interval()).max(Instant::now());
    }
}

impl VideoSource for CaptureEncodeSource {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        self.capture.monitors()
    }

    fn start(&mut self, monitor_id: u32, settings: VideoSettings) -> Result<(), MediaError> {
        self.capture.stop();
        self.capture.start(monitor_id)?;
        self.encoder.reconfigure(settings)?;
        self.settings = settings;
        self.last_frame = None;
        self.force_keyframe = true;
        Ok(())
    }

    fn next_frame(&mut self) -> Result<Option<EncodedFrame>, MediaError> {
        self.wait_until_due();
        if let Some(fresh) = self.capture.next_frame(self.frame_interval())? {
            self.last_frame = Some(fresh);
        } else if !self.force_keyframe {
            return Ok(None);
        }
        let Some(frame) = self.last_frame.as_ref() else {
            return Ok(None);
        };
        let timestamp_us = u64::try_from(self.started_at.elapsed().as_micros()).unwrap_or(u64::MAX);
        let encoded = self
            .encoder
            .encode(frame, timestamp_us, self.force_keyframe)?;
        if encoded.as_ref().is_some_and(|f| f.keyframe) {
            self.force_keyframe = false;
        }
        Ok(encoded)
    }

    fn request_keyframe(&mut self) {
        self.force_keyframe = true;
    }

    fn update_settings(&mut self, settings: VideoSettings) -> Result<(), MediaError> {
        self.encoder.reconfigure(settings)?;
        self.settings = settings;
        self.force_keyframe = true;
        Ok(())
    }

    fn stop(&mut self) {
        self.capture.stop();
    }

    fn can_hide_pointer(&self) -> bool {
        self.capture.can_hide_pointer()
    }

    fn show_pointer(&mut self, shown: bool) -> Result<(), MediaError> {
        self.capture.show_pointer(shown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    struct FakeCapture {
        frames: Vec<Option<RawFrame>>,
    }

    impl ScreenCapture for FakeCapture {
        fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
            Ok(vec![])
        }
        fn start(&mut self, _monitor_id: u32) -> Result<(), MediaError> {
            Ok(())
        }
        fn next_frame(&mut self, _timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
            Ok(if self.frames.is_empty() {
                None
            } else {
                self.frames.remove(0)
            })
        }
        fn stop(&mut self) {}
    }

    #[derive(Clone, Default)]
    struct FakeEncoder {
        keyframe_requests: Arc<Mutex<Vec<bool>>>,
    }

    impl VideoEncoder for FakeEncoder {
        fn encode(
            &mut self,
            frame: &RawFrame,
            timestamp_us: u64,
            force_keyframe: bool,
        ) -> Result<Option<EncodedFrame>, MediaError> {
            self.keyframe_requests.lock().unwrap().push(force_keyframe);
            Ok(Some(EncodedFrame {
                data: vec![1],
                keyframe: force_keyframe,
                width: frame.width,
                height: frame.height,
                timestamp_us,
            }))
        }
        fn reconfigure(&mut self, _settings: VideoSettings) -> Result<(), MediaError> {
            Ok(())
        }
    }

    fn raw() -> RawFrame {
        RawFrame {
            width: 2,
            height: 2,
            stride: 8,
            bgra: vec![0; 16],
        }
    }

    fn source(frames: Vec<Option<RawFrame>>, encoder: FakeEncoder) -> CaptureEncodeSource {
        let mut source =
            CaptureEncodeSource::new(Box::new(FakeCapture { frames }), Box::new(encoder));
        source
            .start(0, VideoSettings::new(60, 1000).unwrap())
            .unwrap();
        source
    }

    #[test]
    fn first_frame_is_a_keyframe_then_deltas() {
        let encoder = FakeEncoder::default();
        let mut source = source(vec![Some(raw()), Some(raw())], encoder.clone());
        assert!(source.next_frame().unwrap().unwrap().keyframe);
        assert!(!source.next_frame().unwrap().unwrap().keyframe);
        assert_eq!(
            *encoder.keyframe_requests.lock().unwrap(),
            vec![true, false]
        );
    }

    #[test]
    fn unchanged_screen_sends_nothing() {
        let mut source = source(vec![Some(raw()), None], FakeEncoder::default());
        source.next_frame().unwrap();
        assert!(source.next_frame().unwrap().is_none());
    }

    #[test]
    fn keyframe_request_reencodes_last_image() {
        let mut source = source(vec![Some(raw()), None], FakeEncoder::default());
        source.next_frame().unwrap();
        source.request_keyframe();
        assert!(source.next_frame().unwrap().unwrap().keyframe);
    }

    #[test]
    fn nothing_to_encode_before_first_capture() {
        let mut source = source(vec![None], FakeEncoder::default());
        assert!(source.next_frame().unwrap().is_none());
    }
}
