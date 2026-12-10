//! H.264 adapters.
//!
//! * [`CodecLibrary`] finds or downloads Cisco's OpenH264 library.
//! * [`OpenH264Encoder`] implements the [`VideoEncoder`](cdrp_application::ports::VideoEncoder) port.
//! * [`H264Decoder`] turns frames into RGBA for viewers without a hardware/WebCodecs decoder.
//! * [`TestPatternCapture`] is a synthetic screen for demos and tests.

mod codec;
mod decoder;
mod encoder;
mod frame;
mod test_pattern;

pub use codec::CodecLibrary;
pub use decoder::{DecodedImage, H264Decoder};
pub use encoder::OpenH264Encoder;
pub use test_pattern::TestPatternCapture;
