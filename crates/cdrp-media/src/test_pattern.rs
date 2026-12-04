use std::time::{Duration, Instant};

use cdrp_application::ports::{MediaError, RawFrame, ScreenCapture};
use cdrp_domain::MonitorInfo;

/// A fake screen with a moving bar. Used for demos, tests and headless machines.
#[derive(Debug)]
pub struct TestPatternCapture {
    width: u32,
    height: u32,
    started: Option<Instant>,
}

impl TestPatternCapture {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            started: None,
        }
    }

    fn render(&self, elapsed: Duration) -> RawFrame {
        let width = self.width as usize;
        let height = self.height as usize;
        let bar = (elapsed.as_millis() as usize / 8) % width.max(1);
        let mut bgra = vec![0u8; width * height * 4];
        for (index, pixel) in bgra.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let x = index % width;
            let y = index / width;
            let on_bar = x.abs_diff(bar) < 24;
            let blue = if on_bar {
                255
            } else {
                (x * 255 / width.max(1)) as u8
            };
            let green = (y * 255 / height.max(1)) as u8;
            *pixel = [blue, green, 64, 255];
        }
        RawFrame {
            width: self.width,
            height: self.height,
            stride: width * 4,
            bgra,
        }
    }
}

impl ScreenCapture for TestPatternCapture {
    fn monitors(&self) -> Result<Vec<MonitorInfo>, MediaError> {
        Ok(vec![MonitorInfo {
            x: 0,
            y: 0,
            id: 0,
            name: "Test pattern".to_owned(),
            width: self.width,
            height: self.height,
            primary: true,
        }])
    }

    fn start(&mut self, monitor_id: u32) -> Result<(), MediaError> {
        if monitor_id != 0 {
            return Err(MediaError::UnknownMonitor(monitor_id));
        }
        self.started = Some(Instant::now());
        Ok(())
    }

    fn next_frame(&mut self, _timeout: Duration) -> Result<Option<RawFrame>, MediaError> {
        let started = self
            .started
            .ok_or_else(|| MediaError::Other("not started".to_owned()))?;
        Ok(Some(self.render(started.elapsed())))
    }

    fn stop(&mut self) {
        self.started = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CodecLibrary, H264Decoder, OpenH264Encoder};
    use cdrp_application::ports::VideoEncoder;
    use cdrp_domain::VideoSettings;

    #[test]
    fn encode_decode_round_trip() {
        let mut capture = TestPatternCapture::new(320, 240);
        capture.start(0).unwrap();
        let codec = CodecLibrary::built_in();
        let mut encoder = OpenH264Encoder::new(&codec, VideoSettings::default()).unwrap();
        let mut decoder = H264Decoder::new(&codec).unwrap();

        let first = capture.next_frame(Duration::ZERO).unwrap().unwrap();
        let encoded = encoder.encode(&first, 0, true).unwrap().unwrap();
        assert!(encoded.keyframe);
        assert_eq!((encoded.width, encoded.height), (320, 240));
        assert_eq!(&encoded.data[..3], &[0, 0, 0][..]);

        let image = decoder.decode(&encoded.data).unwrap().unwrap();
        assert_eq!((image.width, image.height), (320, 240));
        assert_eq!(image.rgba.len(), 320 * 240 * 4);

        std::thread::sleep(Duration::from_millis(30));
        let second = capture.next_frame(Duration::ZERO).unwrap().unwrap();
        let delta = encoder.encode(&second, 33_000, false).unwrap().unwrap();
        assert!(!delta.keyframe);
        assert!(decoder.decode(&delta.data).unwrap().is_some());
    }

    #[test]
    fn unknown_monitor_is_rejected() {
        let mut capture = TestPatternCapture::new(4, 4);
        assert!(capture.start(3).is_err());
        assert!(capture.next_frame(Duration::ZERO).is_err());
    }
}
