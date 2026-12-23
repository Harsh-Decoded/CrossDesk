//! Length-prefixed framing: `u32` big-endian length, then that many protobuf bytes.

use prost::Message;
use thiserror::Error;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};

const LENGTH_PREFIX_BYTES: usize = 4;

#[derive(Debug, Error)]
pub enum FrameError {
    #[error("message of {size} bytes exceeds the {max} byte limit")]
    TooLarge { size: usize, max: usize },
    #[error("malformed protobuf message")]
    Decode(#[from] prost::DecodeError),
    #[error("stream ended in the middle of a message")]
    Truncated,
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
}

/// Encodes one message with its length prefix.
pub fn encode_frame<M: Message>(message: &M, max_bytes: usize) -> Result<Vec<u8>, FrameError> {
    let size = message.encoded_len();
    if size > max_bytes {
        return Err(FrameError::TooLarge {
            size,
            max: max_bytes,
        });
    }
    let length = u32::try_from(size).map_err(|_| FrameError::TooLarge {
        size,
        max: max_bytes,
    })?;
    let mut buffer = Vec::with_capacity(LENGTH_PREFIX_BYTES + size);
    buffer.extend_from_slice(&length.to_be_bytes());
    message
        .encode(&mut buffer)
        .map_err(|_| FrameError::TooLarge {
            size,
            max: max_bytes,
        })?;
    Ok(buffer)
}

/// Decodes one framed message from the start of `input`.
///
/// Returns the message and the number of bytes consumed. Used by tests and fuzzing.
pub fn decode_frame<M: Message + Default>(
    input: &[u8],
    max_bytes: usize,
) -> Result<(M, usize), FrameError> {
    let prefix: [u8; LENGTH_PREFIX_BYTES] = input
        .get(..LENGTH_PREFIX_BYTES)
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(FrameError::Truncated)?;
    let size = u32::from_be_bytes(prefix) as usize;
    if size > max_bytes {
        return Err(FrameError::TooLarge {
            size,
            max: max_bytes,
        });
    }
    let end = LENGTH_PREFIX_BYTES + size;
    let body = input
        .get(LENGTH_PREFIX_BYTES..end)
        .ok_or(FrameError::Truncated)?;
    Ok((M::decode(body)?, end))
}

pub async fn write_message<W, M>(
    writer: &mut W,
    message: &M,
    max_bytes: usize,
) -> Result<(), FrameError>
where
    W: AsyncWrite + Unpin,
    M: Message,
{
    let frame = encode_frame(message, max_bytes)?;
    writer.write_all(&frame).await?;
    Ok(())
}

/// Reads one message. Returns `Ok(None)` when the stream ends cleanly between messages.
pub async fn read_message<R, M>(reader: &mut R, max_bytes: usize) -> Result<Option<M>, FrameError>
where
    R: AsyncRead + Unpin,
    M: Message + Default,
{
    let mut prefix = [0u8; LENGTH_PREFIX_BYTES];
    match read_exact_or_eof(reader, &mut prefix).await? {
        ReadOutcome::Eof => return Ok(None),
        ReadOutcome::Partial => return Err(FrameError::Truncated),
        ReadOutcome::Full => {}
    }
    let size = u32::from_be_bytes(prefix) as usize;
    if size > max_bytes {
        return Err(FrameError::TooLarge {
            size,
            max: max_bytes,
        });
    }
    let mut body = vec![0u8; size];
    reader
        .read_exact(&mut body)
        .await
        .map_err(|error| match error.kind() {
            std::io::ErrorKind::UnexpectedEof => FrameError::Truncated,
            _ => FrameError::Io(error),
        })?;
    Ok(Some(M::decode(body.as_slice())?))
}

enum ReadOutcome {
    Full,
    Partial,
    Eof,
}

async fn read_exact_or_eof<R: AsyncRead + Unpin>(
    reader: &mut R,
    buffer: &mut [u8],
) -> Result<ReadOutcome, std::io::Error> {
    let mut filled = 0;
    while filled < buffer.len() {
        let Some(remaining) = buffer.get_mut(filled..) else {
            break;
        };
        let read = reader.read(remaining).await?;
        if read == 0 {
            return Ok(if filled == 0 {
                ReadOutcome::Eof
            } else {
                ReadOutcome::Partial
            });
        }
        filled += read;
    }
    Ok(ReadOutcome::Full)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pb;
    use proptest::prelude::*;

    fn hello() -> pb::ControlMessage {
        pb::ControlMessage {
            body: Some(pb::control_message::Body::Ping(pb::Ping { nonce: 42 })),
        }
    }

    #[test]
    fn encode_then_decode_returns_same_message() {
        let frame = encode_frame(&hello(), 1024).unwrap();
        let (decoded, used): (pb::ControlMessage, usize) = decode_frame(&frame, 1024).unwrap();
        assert_eq!(decoded, hello());
        assert_eq!(used, frame.len());
    }

    #[test]
    fn rejects_oversized_message_on_encode() {
        let message = pb::ClipboardUpdate {
            text: "x".repeat(100),
            copy: 1,
        };
        assert!(matches!(
            encode_frame(&message, 10),
            Err(FrameError::TooLarge { .. })
        ));
    }

    #[test]
    fn rejects_oversized_length_prefix_before_allocating() {
        let frame = u32::MAX.to_be_bytes();
        let result: Result<(pb::ControlMessage, usize), _> = decode_frame(&frame, 1024);
        assert!(matches!(result, Err(FrameError::TooLarge { .. })));
    }

    #[test]
    fn detects_truncated_frames() {
        let frame = encode_frame(&hello(), 1024).unwrap();
        let cut = &frame[..frame.len() - 1];
        let result: Result<(pb::ControlMessage, usize), _> = decode_frame(cut, 1024);
        assert!(matches!(result, Err(FrameError::Truncated)));
    }

    #[tokio::test]
    async fn async_round_trip_and_clean_eof() {
        let mut buffer = Vec::new();
        write_message(&mut buffer, &hello(), 1024).await.unwrap();
        write_message(&mut buffer, &hello(), 1024).await.unwrap();

        let mut reader = buffer.as_slice();
        let first: Option<pb::ControlMessage> = read_message(&mut reader, 1024).await.unwrap();
        let second: Option<pb::ControlMessage> = read_message(&mut reader, 1024).await.unwrap();
        let end: Option<pb::ControlMessage> = read_message(&mut reader, 1024).await.unwrap();
        assert_eq!(first, Some(hello()));
        assert_eq!(second, Some(hello()));
        assert_eq!(end, None);
    }

    #[tokio::test]
    async fn async_partial_prefix_is_truncated() {
        let mut reader: &[u8] = &[0, 0];
        let result: Result<Option<pb::ControlMessage>, _> = read_message(&mut reader, 1024).await;
        assert!(matches!(result, Err(FrameError::Truncated)));
    }

    proptest! {
        #[test]
        fn decoding_random_bytes_never_panics(bytes in proptest::collection::vec(any::<u8>(), 0..512)) {
            let _: Result<(pb::ControlMessage, usize), _> = decode_frame(&bytes, 256);
            let _: Result<(pb::InputMessage, usize), _> = decode_frame(&bytes, 256);
            let _: Result<(pb::VideoFrame, usize), _> = decode_frame(&bytes, 256);
        }
    }
}
