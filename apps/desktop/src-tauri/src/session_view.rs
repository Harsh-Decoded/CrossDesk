//! Sends the picture and the news of one session to its window.

use std::sync::Mutex;
use std::time::Duration;

use cdrp_app::{CancellationToken, SessionNews, SessionScreen};
use cdrp_application::ports::{MediaError, VideoSink};
use cdrp_domain::EncodedFrame;
use cdrp_media::{CodecLibrary, DecodedImage, H264Decoder};
use tauri::ipc::{Channel, InvokeResponseBody};

use crate::goodbyes::Goodbye;

/// How long a window waits for a codec that is still on its way.
const LONGEST_DOWNLOAD: Duration = Duration::from_secs(30);

const HEADER_BYTES: usize = 20;
const KIND_H264: u8 = 0;
const KIND_RGBA: u8 = 1;
/// This frame could not be decoded. The page has to ask for a keyframe.
const KIND_BROKEN: u8 = 2;

/// Binary frame message: 20-byte header, then H.264 (Annex-B), RGBA pixels or nothing.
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

impl<'a> Picture<'a> {
    fn of(frame: &'a EncodedFrame) -> Self {
        Self {
            kind: KIND_H264,
            keyframe: frame.keyframe,
            width: frame.width,
            height: frame.height,
            timestamp_us: frame.timestamp_us,
            data: &frame.data,
        }
    }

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

/// Makes a decoder for a page that has none itself. If the codec is missing, because there was no
/// internet when the app fetched it, this fetches it now.
///
/// Returns `None` if that is not possible, or after `cancel` fires.
pub async fn decoder(codec: &CodecLibrary, cancel: &CancellationToken) -> Option<H264Decoder> {
    if let Ok(decoder) = H264Decoder::new(codec) {
        return Some(decoder);
    }
    let missing = codec.clone();
    // It goes on in the background when nobody waits any more, for the next try.
    let download = tokio::task::spawn_blocking(move || {
        if let Err(error) = missing.ensure_ready() {
            tracing::warn!(%error, "the picture cannot be shown without the video codec");
        }
    });
    tokio::select! {
        _ = tokio::time::timeout(LONGEST_DOWNLOAD, download) => {}
        () = cancel.cancelled() => return None,
    }
    H264Decoder::new(codec).ok()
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
        decoder: Option<H264Decoder>,
        goodbye: Goodbye,
    ) -> Self {
        Self {
            news,
            pictures,
            decoder: decoder.map(Mutex::new),
            _goodbye: goodbye,
        }
    }

    fn message(&self, frame: &EncodedFrame) -> Option<Vec<u8>> {
        let Some(decoder) = &self.decoder else {
            return Some(Picture::of(frame).message());
        };
        let decoded = decoder.lock().ok()?.decode(frame);
        decoded_message(frame, decoded)
    }
}

fn decoded_message(
    frame: &EncodedFrame,
    decoded: Result<Option<DecodedImage>, MediaError>,
) -> Option<Vec<u8>> {
    match decoded {
        Ok(None) => None,
        Ok(Some(image)) => {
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
        Err(error) => {
            tracing::debug!(%error, "a frame could not be decoded");
            let broken = Picture {
                kind: KIND_BROKEN,
                data: &[],
                ..Picture::of(frame)
            };
            Some(broken.message())
        }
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

    /// Its folder cannot be made, because a file has that name. So nothing is ever downloaded.
    fn codec_that_cannot_be_fetched() -> CodecLibrary {
        CodecLibrary::cisco(&std::env::current_exe().unwrap(), None)
    }

    #[tokio::test]
    async fn there_is_no_decoder_without_a_codec() {
        let codec = codec_that_cannot_be_fetched();
        let found = decoder(&codec, &CancellationToken::new()).await;
        assert!(found.is_none());
    }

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

    #[test]
    fn the_page_hears_of_a_frame_that_could_not_be_decoded() {
        let frame = EncodedFrame {
            keyframe: false,
            width: 1,
            height: 1,
            timestamp_us: 7,
            data: vec![9, 9],
        };
        let image = DecodedImage {
            width: 1,
            height: 1,
            rgba: vec![1, 2, 3, 4],
        };
        let shown = decoded_message(&frame, Ok(Some(image))).unwrap();
        assert_eq!(
            (shown[0], &shown[HEADER_BYTES..]),
            (KIND_RGBA, &[1, 2, 3, 4][..])
        );

        let error = MediaError::Encoder("half of it is missing".to_owned());
        let broken = decoded_message(&frame, Err(error)).unwrap();
        assert_eq!((broken[0], broken.len()), (KIND_BROKEN, HEADER_BYTES));

        assert!(decoded_message(&frame, Ok(None)).is_none());
    }
}
