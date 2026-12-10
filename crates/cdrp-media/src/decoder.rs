use cdrp_application::ports::MediaError;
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
        Ok(Self { decoder })
    }

    /// Decodes one Annex-B access unit. `Ok(None)` while the decoder waits for more data.
    pub fn decode(&mut self, annex_b: &[u8]) -> Result<Option<DecodedImage>, MediaError> {
        let decoded = self
            .decoder
            .decode(annex_b)
            .map_err(|error| MediaError::Encoder(error.to_string()))?;
        let Some(yuv) = decoded else {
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
