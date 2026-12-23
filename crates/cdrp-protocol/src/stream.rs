/// First byte of every QUIC stream. Tells the receiver what the stream carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum StreamKind {
    /// Bidirectional, opened once by the viewer. Carries `ControlMessage`.
    Control = 0x01,
    /// Unidirectional, viewer to host. Carries `InputMessage`.
    Input = 0x02,
    /// Unidirectional, host to viewer. Carries `VideoFrame`.
    Video = 0x03,
    /// Bidirectional, opened by whoever sends a file. Carries one file.
    File = 0x04,
    /// Unidirectional, host to viewer. Carries `SoundPacket`. The host opens it only after the
    /// viewer asked for sound, because versions before 1.5.0 do not know it.
    Sound = 0x05,
    /// Unidirectional, opened by the side where files were copied. Carries `CopiedFileList`.
    CopiedFileList = 0x06,
    /// Bidirectional, opened by the side that pastes. Carries one file.
    CopiedFile = 0x07,
}

impl StreamKind {
    pub const fn tag(self) -> u8 {
        self as u8
    }

    pub const fn from_tag(tag: u8) -> Option<Self> {
        match tag {
            0x01 => Some(Self::Control),
            0x02 => Some(Self::Input),
            0x03 => Some(Self::Video),
            0x04 => Some(Self::File),
            0x05 => Some(Self::Sound),
            0x06 => Some(Self::CopiedFileList),
            0x07 => Some(Self::CopiedFile),
            _ => None,
        }
    }

    /// Largest single message accepted on this stream. Protects against memory exhaustion.
    pub const fn max_message_bytes(self) -> usize {
        match self {
            Self::Control => 2 * 1024 * 1024,
            Self::Input => 4 * 1024,
            Self::Video => 8 * 1024 * 1024,
            Self::File | Self::CopiedFileList | Self::CopiedFile => 512 * 1024,
            Self::Sound => 64 * 1024,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_round_trip() {
        for kind in [
            StreamKind::Control,
            StreamKind::Input,
            StreamKind::Video,
            StreamKind::File,
            StreamKind::Sound,
            StreamKind::CopiedFileList,
            StreamKind::CopiedFile,
        ] {
            assert_eq!(StreamKind::from_tag(kind.tag()), Some(kind));
        }
        assert_eq!(StreamKind::from_tag(0), None);
        assert_eq!(StreamKind::from_tag(0xff), None);
    }
}
