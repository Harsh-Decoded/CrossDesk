use cdrp_application::ports::{MediaError, RawFrame, VideoEncoder};
use cdrp_domain::{EncodedFrame, VideoSettings};
use openh264::encoder::{
    BitRate, Encoder, EncoderConfig, FrameRate, FrameType, QpRange, RateControlMode, UsageType,
};
use openh264::formats::{BgraSliceU8, YUVBuffer};

use crate::codec::CodecLibrary;
use crate::frame::packed_even_bgra;

/// How coarse a picture may get, in the steps of H.264: 0 is perfect, 51 is the worst.
///
/// Nothing is sent while a screen is still, so whatever is wrong in the last picture stays there. The
/// codec's own limit of 35 left blurred text and tinted patches when windows opened or moved. Finer
/// than 26 needs much more data and looks the same (ADR-019).
const COARSENESS: QpRange = QpRange::new(26, 28);

/// Software H.264 encoder tuned for screen content.
pub struct OpenH264Encoder {
    codec: CodecLibrary,
    encoder: Encoder,
    settings: VideoSettings,
}

impl std::fmt::Debug for OpenH264Encoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("OpenH264Encoder")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

fn encoder_error(error: impl std::fmt::Display) -> MediaError {
    MediaError::Encoder(error.to_string())
}

fn build(codec: &CodecLibrary, settings: VideoSettings) -> Result<Encoder, MediaError> {
    let config = EncoderConfig::new()
        .usage_type(UsageType::ScreenContentRealTime)
        .rate_control_mode(RateControlMode::Bitrate)
        .bitrate(BitRate::from_bps(
            settings.bitrate_kbps().saturating_mul(1000),
        ))
        .max_frame_rate(FrameRate::from_hz(settings.max_fps() as f32))
        .skip_frames(false)
        .qp(COARSENESS);
    Encoder::with_api_config(codec.api()?, config).map_err(encoder_error)
}

impl OpenH264Encoder {
    pub fn new(codec: &CodecLibrary, settings: VideoSettings) -> Result<Self, MediaError> {
        Ok(Self {
            codec: codec.clone(),
            encoder: build(codec, settings)?,
            settings,
        })
    }
}

impl VideoEncoder for OpenH264Encoder {
    fn encode(
        &mut self,
        frame: &RawFrame,
        timestamp_us: u64,
        force_keyframe: bool,
    ) -> Result<Option<EncodedFrame>, MediaError> {
        let Some((bgra, width, height)) = packed_even_bgra(frame) else {
            return Ok(None);
        };
        let yuv = YUVBuffer::from_bgra8_source(BgraSliceU8::new(&bgra, (width, height)));
        if force_keyframe {
            self.encoder.force_intra_frame();
        }
        let bitstream = self.encoder.encode(&yuv).map_err(encoder_error)?;
        let frame_type = bitstream.frame_type();
        if matches!(frame_type, FrameType::Skip | FrameType::Invalid) {
            return Ok(None);
        }
        let data = bitstream.to_vec();
        if data.is_empty() {
            return Ok(None);
        }
        Ok(Some(EncodedFrame {
            data,
            keyframe: matches!(frame_type, FrameType::IDR | FrameType::I),
            width: u32::try_from(width).unwrap_or(u32::MAX),
            height: u32::try_from(height).unwrap_or(u32::MAX),
            timestamp_us,
        }))
    }

    fn reconfigure(&mut self, settings: VideoSettings) -> Result<(), MediaError> {
        if settings != self.settings {
            self.encoder = build(&self.codec, settings)?;
            self.settings = settings;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{DecodedImage, H264Decoder};

    const WIDTH: usize = 640;
    const HEIGHT: usize = 368;
    /// H.264 works on squares of this many pixels.
    const BLOCK: usize = 16;

    /// A window with lines of text that fades in over a wallpaper. `shown` goes from 0 to 8.
    fn window_fading_in(shown: usize) -> RawFrame {
        let mut bgra = Vec::with_capacity(WIDTH * HEIGHT * 4);
        for y in 0..HEIGHT {
            for x in 0..WIDTH {
                let wallpaper = [120 + y / 8, 40 + (x * y) % 23, 60 + x / 8];
                let is_text = y % 20 < 10 && (x / 3 + y / 20) % 3 == 0;
                let window = if is_text { [30; 3] } else { [246; 3] };
                let in_window = (80..560).contains(&x) && (48..320).contains(&y);
                let shown = if in_window { shown } else { 0 };
                let mix = |channel: usize| {
                    (window[channel] * shown + wallpaper[channel] * (8 - shown)) / 8
                };
                bgra.extend([mix(0) as u8, mix(1) as u8, mix(2) as u8, 255]);
            }
        }
        RawFrame {
            width: WIDTH as u32,
            height: HEIGHT as u32,
            stride: WIDTH * 4,
            bgra,
        }
    }

    /// How far the worst block is from the real screen, as the mean of its colours (0 to 255).
    fn worst_block(seen: &DecodedImage, screen: &RawFrame) -> usize {
        let mut errors = vec![0; (WIDTH / BLOCK) * (HEIGHT / BLOCK)];
        let seen = seen.rgba.as_chunks::<4>().0;
        let screen = screen.bgra.as_chunks::<4>().0;
        for (index, ([r, g, b, _], [blue, green, red, _])) in seen.iter().zip(screen).enumerate() {
            let (x, y) = (index % WIDTH, index / WIDTH);
            let error = r.abs_diff(*red) as usize
                + g.abs_diff(*green) as usize
                + b.abs_diff(*blue) as usize;
            errors[y / BLOCK * (WIDTH / BLOCK) + x / BLOCK] += error;
        }
        errors.into_iter().max().unwrap() / (3 * BLOCK * BLOCK)
    }

    #[test]
    fn a_window_that_opened_leaves_no_traces() {
        let codec = CodecLibrary::built_in();
        // Little data for many pictures: what a large screen gets with the usual settings.
        let settings = VideoSettings::clamped(60, 250);
        let mut encoder = OpenH264Encoder::new(&codec, settings).unwrap();
        let mut decoder = H264Decoder::new(&codec).unwrap();
        let mut worst = Vec::new();
        for shown in 0..=8 {
            let screen = window_fading_in(shown);
            let frame = encoder.encode(&screen, 0, false).unwrap().unwrap();
            let seen = decoder.decode(&frame).unwrap().unwrap();
            worst.push(worst_block(&seen, &screen));
        }
        // With the codec's own limit this is up to 10.
        assert!(worst.iter().all(|error| *error <= 7), "{worst:?}");
    }
}
