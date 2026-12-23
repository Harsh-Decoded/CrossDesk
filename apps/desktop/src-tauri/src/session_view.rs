//! Sends the picture and the news of one session to its window.

use std::sync::Mutex;

use cdrp_app::{SessionNews, SessionScreen};
use cdrp_application::ports::VideoSink;
use cdrp_domain::EncodedFrame;
use cdrp_media::{CodecLibrary, H264Decoder};
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::goodbyes::Goodbye;

const HEADER_BYTES: usize = 20;
const KIND_H264: u8 = 0;
const KIND_RGBA: u8 = 1;

/// Binary frame message: 20-byte header, then H.264 (Annex-B) or RGBA pixels.
///
/// Header (little endian): kind u8, keyframe u8, 2 reserved, width u32, height u32,
/// timestamp_us u64.
struct Picture<'a> {
    kind: u8,
    keyframe: bool,
    width: u32,
    height: u32,
    timestamp_us: u64,
    data: &'a [u8],
}

impl Picture<'_> {
    fn message(&self) -> Vec<u8> {
        let mut message = Vec::with_capacity(HEADER_BYTES + self.data.len());
        message.extend_from_slice(&[self.kind, u8::from(self.keyframe), 0, 0]);
        message.extend_from_slice(&self.width.to_le_bytes());
        message.extend_from_slice(&self.height.to_le_bytes());
        message.extend_from_slice(&self.timestamp_us.to_le_bytes());
        message.extend_from_slice(self.data);
        message
    }
}

pub struct SessionView {
    news: Channel<SessionNews>,
    pictures: Channel<InvokeResponseBody>,
    /// Decodes here when the page has no H.264 decoder.
    decoder: Option<Mutex<H264Decoder>>,
    /// The core lets go of this view only after its goodbye to the other device.
    _goodbye: Goodbye,
}

impl SessionView {
    pub fn new(
        news: Channel<SessionNews>,
        pictures: Channel<InvokeResponseBody>,
        decode_in_core: bool,
        codec: &CodecLibrary,
        goodbye: Goodbye,
    ) -> Self {
        let decoder = decode_in_core
            .then(|| {
                H264Decoder::new(codec)
                    .inspect_err(|error| tracing::warn!(%error, "no video decoder"))
                    .ok()
            })
            .flatten()
            .map(Mutex::new);
        Self {
            news,
            pictures,
            decoder,
            _goodbye: goodbye,
        }
    }

    fn message(&self, frame: &EncodedFrame) -> Option<Vec<u8>> {
        let Some(decoder) = &self.decoder else {
            let picture = Picture {
                kind: KIND_H264,
                keyframe: frame.keyframe,
                width: frame.width,
                height: frame.height,
                timestamp_us: frame.timestamp_us,
                data: &frame.data,
            };
            return Some(picture.message());
        };
        let image = decoder.lock().ok()?.decode(&frame.data).ok()??;
        let picture = Picture {
            kind: KIND_RGBA,
            keyframe: true,
            width: image.width,
            height: image.height,
            timestamp_us: frame.timestamp_us,
            data: &image.rgba,
        };
        Some(picture.message())
    }
}

impl VideoSink for SessionView {
    fn on_frame(&self, frame: EncodedFrame) {
        if let Some(message) = self.message(&frame) {
            let _ = self.pictures.send(InvokeResponseBody::Raw(message));
        }
    }
}

impl SessionScreen for SessionView {
    fn on_news(&self, news: SessionNews) {
        let _ = self.news.send(news);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_header_layout() {
        let picture = Picture {
            kind: KIND_H264,
            keyframe: true,
            width: 1920,
            height: 1080,
            timestamp_us: 7,
            data: &[9, 9],
        };
        let message = picture.message();
        assert_eq!(message.len(), HEADER_BYTES + 2);
        assert_eq!(message[0], KIND_H264);
        assert_eq!(message[1], 1);
        assert_eq!(u32::from_le_bytes(message[4..8].try_into().unwrap()), 1920);
        assert_eq!(u32::from_le_bytes(message[8..12].try_into().unwrap()), 1080);
        assert_eq!(u64::from_le_bytes(message[12..20].try_into().unwrap()), 7);
        assert_eq!(&message[20..], &[9, 9]);
    }
}
