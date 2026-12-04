//! Messages between the CrossDesk app and the secure-desktop agent.
//!
//! The agent runs as SYSTEM in the user's session so it can see and control the sign-in
//! screen and UAC prompts, which a normal app cannot reach. The app asks it for one screen
//! picture or one input event at a time over a local named pipe.
//!
//! Each message is a `u32` little-endian length followed by that many bytes.

use std::io::{self, Read, Write};

use cdrp_application::ports::RawFrame;
use cdrp_domain::{InputEvent, MonitorInfo};
use cdrp_protocol::convert::{input_from_wire, input_to_wire};
use cdrp_protocol::pb;
use prost::Message;

/// Big enough for one 8K BGRA picture.
const MAX_MESSAGE_BYTES: usize = 140 * 1024 * 1024;
const MAX_SIDE: u32 = 16_384;
const RECT_BYTES: usize = 16;

const CAPTURE: u8 = 1;
const INPUT: u8 = 2;
const FRAME: u8 = 1;
const DONE: u8 = 2;
const FAILED: u8 = 3;

/// The screen area of one monitor, in virtual-desktop pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

impl From<&MonitorInfo> for ScreenRect {
    fn from(monitor: &MonitorInfo) -> Self {
        Self {
            x: monitor.x,
            y: monitor.y,
            width: monitor.width,
            height: monitor.height,
        }
    }
}

impl ScreenRect {
    pub fn to_monitor(self) -> MonitorInfo {
        MonitorInfo {
            id: 0,
            name: String::new(),
            x: self.x,
            y: self.y,
            width: self.width,
            height: self.height,
            primary: false,
        }
    }

    fn encode(self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.x.to_le_bytes());
        out.extend_from_slice(&self.y.to_le_bytes());
        out.extend_from_slice(&self.width.to_le_bytes());
        out.extend_from_slice(&self.height.to_le_bytes());
    }

    fn decode(bytes: &[u8]) -> Result<Self, AgentProtocolError> {
        let field = |index: usize| -> Result<[u8; 4], AgentProtocolError> {
            bytes
                .get(index * 4..index * 4 + 4)
                .and_then(|slice| slice.try_into().ok())
                .ok_or(AgentProtocolError::Malformed)
        };
        let rect = Self {
            x: i32::from_le_bytes(field(0)?),
            y: i32::from_le_bytes(field(1)?),
            width: u32::from_le_bytes(field(2)?),
            height: u32::from_le_bytes(field(3)?),
        };
        if rect.width == 0 || rect.height == 0 || rect.width > MAX_SIDE || rect.height > MAX_SIDE {
            return Err(AgentProtocolError::Malformed);
        }
        Ok(rect)
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum AgentProtocolError {
    #[error("malformed agent message")]
    Malformed,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AgentRequest {
    Capture(ScreenRect),
    Input {
        screen: ScreenRect,
        event: InputEvent,
    },
}

impl AgentRequest {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(1 + RECT_BYTES + 32);
        match self {
            Self::Capture(screen) => {
                out.push(CAPTURE);
                screen.encode(&mut out);
            }
            Self::Input { screen, event } => {
                out.push(INPUT);
                screen.encode(&mut out);
                out.extend_from_slice(&input_to_wire(event).encode_to_vec());
            }
        }
        out
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, AgentProtocolError> {
        let (kind, rest) = bytes.split_first().ok_or(AgentProtocolError::Malformed)?;
        let screen = ScreenRect::decode(rest)?;
        let body = rest.get(RECT_BYTES..).unwrap_or_default();
        match *kind {
            CAPTURE if body.is_empty() => Ok(Self::Capture(screen)),
            INPUT => {
                let message =
                    pb::InputMessage::decode(body).map_err(|_| AgentProtocolError::Malformed)?;
                let event = input_from_wire(message).map_err(|_| AgentProtocolError::Malformed)?;
                Ok(Self::Input { screen, event })
            }
            _ => Err(AgentProtocolError::Malformed),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentReply {
    /// A tightly packed BGRA picture (`stride == width * 4`).
    Frame {
        width: u32,
        height: u32,
        bgra: Vec<u8>,
    },
    Done,
    Failed(String),
}

impl AgentReply {
    pub fn encode(&self) -> Vec<u8> {
        match self {
            Self::Frame {
                width,
                height,
                bgra,
            } => {
                let mut out = Vec::with_capacity(9 + bgra.len());
                out.push(FRAME);
                out.extend_from_slice(&width.to_le_bytes());
                out.extend_from_slice(&height.to_le_bytes());
                out.extend_from_slice(bgra);
                out
            }
            Self::Done => vec![DONE],
            Self::Failed(reason) => {
                let mut out = vec![FAILED];
                out.extend_from_slice(reason.as_bytes());
                out
            }
        }
    }

    pub fn decode(bytes: &[u8]) -> Result<Self, AgentProtocolError> {
        let (kind, rest) = bytes.split_first().ok_or(AgentProtocolError::Malformed)?;
        match *kind {
            FRAME => {
                let size = |range: std::ops::Range<usize>| -> Result<u32, AgentProtocolError> {
                    rest.get(range)
                        .and_then(|slice| slice.try_into().ok())
                        .map(u32::from_le_bytes)
                        .ok_or(AgentProtocolError::Malformed)
                };
                let width = size(0..4)?;
                let height = size(4..8)?;
                let bgra = rest.get(8..).unwrap_or_default();
                let expected = (width as usize)
                    .checked_mul(height as usize)
                    .and_then(|pixels| pixels.checked_mul(4));
                if width > MAX_SIDE || height > MAX_SIDE || expected != Some(bgra.len()) {
                    return Err(AgentProtocolError::Malformed);
                }
                Ok(Self::Frame {
                    width,
                    height,
                    bgra: bgra.to_vec(),
                })
            }
            DONE if rest.is_empty() => Ok(Self::Done),
            FAILED => Ok(Self::Failed(String::from_utf8_lossy(rest).into_owned())),
            _ => Err(AgentProtocolError::Malformed),
        }
    }

    pub fn into_frame(self) -> Option<RawFrame> {
        match self {
            Self::Frame {
                width,
                height,
                bgra,
            } => Some(RawFrame {
                width,
                height,
                stride: width as usize * 4,
                bgra,
            }),
            _ => None,
        }
    }
}

pub fn write_message(writer: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    let length = u32::try_from(bytes.len())
        .ok()
        .filter(|&length| length as usize <= MAX_MESSAGE_BYTES)
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "agent message too large"))?;
    writer.write_all(&length.to_le_bytes())?;
    writer.write_all(bytes)?;
    writer.flush()
}

pub fn read_message(reader: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut length = [0u8; 4];
    reader.read_exact(&mut length)?;
    let length = u32::from_le_bytes(length) as usize;
    if length > MAX_MESSAGE_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "agent message too large",
        ));
    }
    let mut bytes = vec![0u8; length];
    reader.read_exact(&mut bytes)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use cdrp_domain::{MouseButton, NormalizedPoint};

    const SCREEN: ScreenRect = ScreenRect {
        x: -1920,
        y: 0,
        width: 1920,
        height: 1080,
    };

    #[test]
    fn requests_round_trip() {
        let requests = [
            AgentRequest::Capture(SCREEN),
            AgentRequest::Input {
                screen: SCREEN,
                event: InputEvent::MouseMove(NormalizedPoint::new(0.25, 0.75).unwrap()),
            },
            AgentRequest::Input {
                screen: SCREEN,
                event: InputEvent::MouseButton {
                    button: MouseButton::Right,
                    pressed: true,
                },
            },
        ];
        for request in requests {
            assert_eq!(AgentRequest::decode(&request.encode()).unwrap(), request);
        }
    }

    #[test]
    fn replies_round_trip() {
        let replies = [
            AgentReply::Frame {
                width: 2,
                height: 1,
                bgra: vec![1, 2, 3, 4, 5, 6, 7, 8],
            },
            AgentReply::Done,
            AgentReply::Failed("no input desktop".to_owned()),
        ];
        for reply in replies {
            assert_eq!(AgentReply::decode(&reply.encode()).unwrap(), reply);
        }
    }

    #[test]
    fn frame_reply_becomes_a_packed_raw_frame() {
        let frame = AgentReply::Frame {
            width: 2,
            height: 1,
            bgra: vec![0; 8],
        }
        .into_frame()
        .unwrap();
        assert_eq!((frame.width, frame.height, frame.stride), (2, 1, 8));
        assert!(AgentReply::Done.into_frame().is_none());
    }

    #[test]
    fn screen_rect_keeps_monitor_position() {
        let monitor = SCREEN.to_monitor();
        assert_eq!((monitor.x, monitor.width), (-1920, 1920));
        assert_eq!(ScreenRect::from(&monitor), SCREEN);
    }

    #[test]
    fn frame_with_wrong_size_is_rejected() {
        let mut bytes = AgentReply::Frame {
            width: 2,
            height: 2,
            bgra: vec![0; 16],
        }
        .encode();
        bytes.pop();
        assert_eq!(
            AgentReply::decode(&bytes),
            Err(AgentProtocolError::Malformed)
        );
    }

    #[test]
    fn empty_or_unknown_messages_are_rejected() {
        assert!(AgentRequest::decode(&[]).is_err());
        assert!(AgentRequest::decode(&[9; 17]).is_err());
        assert!(AgentReply::decode(&[]).is_err());
        let mut zero_size = vec![CAPTURE];
        zero_size.extend_from_slice(&[0; RECT_BYTES]);
        assert!(AgentRequest::decode(&zero_size).is_err());
    }

    #[test]
    fn framing_round_trips_and_caps_size() {
        let mut buffer = Vec::new();
        write_message(&mut buffer, b"hello").unwrap();
        assert_eq!(read_message(&mut buffer.as_slice()).unwrap(), b"hello");

        let huge = (MAX_MESSAGE_BYTES as u32 + 1).to_le_bytes();
        assert!(read_message(&mut huge.as_slice()).is_err());
    }
}
