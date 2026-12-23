use cdrp_application::ports::MediaError;
use cdrp_domain::EncodedFrame;
use openh264::decoder::{Decoder, DecoderConfig};
use openh264::formats::YUVSource;

use crate::codec::CodecLibrary;

/// One decoded picture, 4 bytes per pixel in RGBA order.
#[derive(Clone)]
pub struct DecodedImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for DecodedImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "DecodedImage({}x{})", self.width, self.height)
    }
}

pub struct H264Decoder {
    decoder: Decoder,
    /// A frame was broken, so every frame before the next keyframe is too.
    waits_for_keyframe: bool,
}

impl std::fmt::Debug for H264Decoder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("H264Decoder").finish_non_exhaustive()
    }
}

impl H264Decoder {
    pub fn new(codec: &CodecLibrary) -> Result<Self, MediaError> {
        let decoder = Decoder::with_api_config(codec.api()?, DecoderConfig::new())
            .map_err(|error| MediaError::Encoder(error.to_string()))?;
        Ok(Self {
            decoder,
            waits_for_keyframe: false,
        })
    }

    /// `Ok(None)` while there is nothing to show. After an error, only a keyframe helps: the caller
    /// has to ask for one.
    pub fn decode(&mut self, frame: &EncodedFrame) -> Result<Option<DecodedImage>, MediaError> {
        if self.waits_for_keyframe && !frame.keyframe {
            return Ok(None);
        }
        let decoded = self
            .decoder
            .decode(&frame.data)
            .map_err(|error| MediaError::Encoder(error.to_string()));
        self.waits_for_keyframe = decoded.is_err();
        let Some(yuv) = decoded? else {
            return Ok(None);
        };
        let (width, height) = yuv.dimensions();
        let mut rgba = vec![0u8; width * height * 4];
        yuv.write_rgba8(&mut rgba);
        Ok(Some(DecodedImage {
            width: u32::try_from(width).unwrap_or(u32::MAX),
            height: u32::try_from(height).unwrap_or(u32::MAX),
            rgba,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::OpenH264Encoder;
    use cdrp_application::ports::{RawFrame, VideoEncoder};
    use cdrp_domain::VideoSettings;

    #[test]
    fn a_broken_frame_is_told_once_and_healed_by_a_keyframe() {
        let codec = CodecLibrary::built_in();
        let mut encoder = OpenH264Encoder::new(&codec, VideoSettings::default()).unwrap();
        let mut decoder = H264Decoder::new(&codec).unwrap();
        let mut frame = |number: usize, keyframe: bool| {
            // Only the first rows change: for a new picture, the encoder makes a keyframe itself.
            let bgra = (0..64 * 64 * 4).map(|i| {
                let seed = if i < 64 * 16 * 4 { number } else { 1 };
                (i * seed % 251) as u8
            });
            let screen = RawFrame {
                width: 64,
                height: 64,
                stride: 64 * 4,
                bgra: bgra.collect(),
            };
            let frame = encoder.encode(&screen, 0, keyframe).unwrap().unwrap();
            assert_eq!(frame.keyframe, keyframe);
            frame
        };

        assert!(decoder.decode(&frame(1, true)).unwrap().is_some());
        let mut broken = frame(2, false);
        broken.data.truncate(broken.data.len() / 2);
        assert!(decoder.decode(&broken).is_err());
        // The decoder would fail for this one too, and each error asks for another keyframe.
        assert!(decoder.decode(&frame(3, false)).unwrap().is_none());
        assert!(decoder.decode(&frame(4, true)).unwrap().is_some());
        assert!(decoder.decode(&frame(5, false)).unwrap().is_some());
    }
}
