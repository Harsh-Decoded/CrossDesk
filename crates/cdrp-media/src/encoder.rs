use cdrp_application::ports::{MediaError, RawFrame, VideoEncoder};
use cdrp_domain::{EncodedFrame, VideoSettings};
use openh264::OpenH264API;
use openh264::encoder::{
    BitRate, Encoder, EncoderConfig, FrameRate, FrameType, RateControlMode, UsageType,
};
use openh264::formats::{BgraSliceU8, YUVBuffer};

use crate::frame::packed_even_bgra;

/// Software H.264 encoder tuned for screen content.
//
// shortcut: OpenH264 built from source is not covered by Cisco's patent licence; ship
// Cisco's binary or OS hardware encoders (Media Foundation / VAAPI) for commercial releases.
pub struct OpenH264Encoder {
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

fn build(settings: VideoSettings) -> Result<Encoder, MediaError> {
    let config = EncoderConfig::new()
        .usage_type(UsageType::ScreenContentRealTime)
        .rate_control_mode(RateControlMode::Bitrate)
        .bitrate(BitRate::from_bps(
            settings.bitrate_kbps().saturating_mul(1000),
        ))
        .max_frame_rate(FrameRate::from_hz(settings.max_fps() as f32))
        .skip_frames(false);
    Encoder::with_api_config(OpenH264API::from_source(), config).map_err(encoder_error)
}

impl OpenH264Encoder {
    pub fn new(settings: VideoSettings) -> Result<Self, MediaError> {
        Ok(Self {
            encoder: build(settings)?,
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
            self.encoder = build(settings)?;
            self.settings = settings;
        }
        Ok(())
    }
}
