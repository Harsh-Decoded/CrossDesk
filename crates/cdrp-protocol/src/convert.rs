//! Conversions between wire messages and domain types.
//!
//! Everything coming from the wire is validated here, so the rest of the code only
//! ever sees valid domain values.

use cdrp_domain::copied_files::{CopiedEntry, EntryKind};
use cdrp_domain::input::InputError;
use cdrp_domain::{
    AuthMethod, CloseReason, EncodedFrame, InputEvent, KeyCode, MonitorInfo, MouseButton,
    NormalizedPoint, Platform, SoundProblem,
};
use thiserror::Error;

use crate::pb;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ConvertError {
    #[error("required field `{0}` is missing")]
    Missing(&'static str),
    #[error("invalid input event: {0}")]
    Input(#[from] InputError),
    #[error("unknown enum value for `{0}`")]
    UnknownEnum(&'static str),
}

pub fn platform_to_wire(platform: Platform) -> pb::Platform {
    match platform {
        Platform::Windows => pb::Platform::Windows,
        Platform::Linux => pb::Platform::Linux,
        Platform::Android => pb::Platform::Android,
        Platform::Ios => pb::Platform::Ios,
        Platform::Unknown => pb::Platform::Unspecified,
    }
}

pub fn platform_from_wire(platform: pb::Platform) -> Platform {
    match platform {
        pb::Platform::Windows => Platform::Windows,
        pb::Platform::Linux => Platform::Linux,
        pb::Platform::Android => Platform::Android,
        pb::Platform::Ios => Platform::Ios,
        pb::Platform::Unspecified => Platform::Unknown,
    }
}

pub fn auth_method_to_wire(method: AuthMethod) -> pb::AuthMethod {
    match method {
        AuthMethod::TrustedDevice => pb::AuthMethod::TrustedDevice,
        AuthMethod::Password => pb::AuthMethod::Password,
        AuthMethod::Attended => pb::AuthMethod::Attended,
    }
}

pub fn auth_method_from_wire(method: pb::AuthMethod) -> Result<AuthMethod, ConvertError> {
    match method {
        pb::AuthMethod::TrustedDevice => Ok(AuthMethod::TrustedDevice),
        pb::AuthMethod::Password => Ok(AuthMethod::Password),
        pb::AuthMethod::Attended => Ok(AuthMethod::Attended),
        pb::AuthMethod::Unspecified => Err(ConvertError::UnknownEnum("auth_method")),
    }
}

pub fn close_reason_to_wire(reason: CloseReason) -> pb::CloseReason {
    match reason {
        CloseReason::ViewerDisconnected => pb::CloseReason::ViewerDisconnected,
        CloseReason::HostDisconnected => pb::CloseReason::HostDisconnected,
        CloseReason::AuthenticationFailed => pb::CloseReason::AuthenticationFailed,
        CloseReason::ConsentDenied => pb::CloseReason::ConsentDenied,
        CloseReason::ConsentTimedOut => pb::CloseReason::ConsentTimedOut,
        CloseReason::DeviceRevoked => pb::CloseReason::DeviceRevoked,
        CloseReason::ProtocolViolation => pb::CloseReason::ProtocolViolation,
        CloseReason::VersionMismatch => pb::CloseReason::VersionMismatch,
        CloseReason::NetworkLost => pb::CloseReason::NetworkLost,
        CloseReason::TooManyAttempts => pb::CloseReason::TooManyAttempts,
        CloseReason::ScreenUnavailable => pb::CloseReason::ScreenUnavailable,
        CloseReason::Busy => pb::CloseReason::Busy,
    }
}

pub fn close_reason_from_wire(reason: pb::CloseReason) -> CloseReason {
    match reason {
        pb::CloseReason::ViewerDisconnected => CloseReason::ViewerDisconnected,
        pb::CloseReason::HostDisconnected | pb::CloseReason::Unspecified => {
            CloseReason::HostDisconnected
        }
        pb::CloseReason::AuthenticationFailed => CloseReason::AuthenticationFailed,
        pb::CloseReason::ConsentDenied => CloseReason::ConsentDenied,
        pb::CloseReason::ConsentTimedOut => CloseReason::ConsentTimedOut,
        pb::CloseReason::DeviceRevoked => CloseReason::DeviceRevoked,
        pb::CloseReason::ProtocolViolation => CloseReason::ProtocolViolation,
        pb::CloseReason::VersionMismatch => CloseReason::VersionMismatch,
        pb::CloseReason::NetworkLost => CloseReason::NetworkLost,
        pb::CloseReason::TooManyAttempts => CloseReason::TooManyAttempts,
        pb::CloseReason::ScreenUnavailable => CloseReason::ScreenUnavailable,
        pb::CloseReason::Busy => CloseReason::Busy,
    }
}

/// The number of an entry on the wire: 1 for the first one.
pub fn entry_number(place: usize) -> u32 {
    u32::try_from(place).map_or(u32::MAX, |place| place.saturating_add(1))
}

/// The place in the list, or `None` for the number 0.
pub fn entry_place(number: u32) -> Option<usize> {
    usize::try_from(number.checked_sub(1)?).ok()
}

pub fn copied_entry_to_wire(entry: &CopiedEntry) -> pb::CopiedEntry {
    let (is_folder, size) = match entry.kind {
        EntryKind::Folder => (true, 0),
        EntryKind::File { size } => (false, size),
    };
    pb::CopiedEntry {
        name: entry.name.clone(),
        folder: entry.folder.map_or(0, entry_number),
        is_folder,
        size,
        modified: entry.modified.unwrap_or(0),
    }
}

/// `CopiedList::new` checks the whole list.
pub fn copied_entry_from_wire(entry: pb::CopiedEntry) -> CopiedEntry {
    CopiedEntry {
        name: entry.name,
        folder: entry_place(entry.folder),
        kind: if entry.is_folder {
            EntryKind::Folder
        } else {
            EntryKind::File { size: entry.size }
        },
        modified: Some(entry.modified).filter(|seconds| *seconds != 0),
    }
}

fn mouse_button_to_wire(button: MouseButton) -> pb::MouseButton {
    match button {
        MouseButton::Left => pb::MouseButton::Left,
        MouseButton::Right => pb::MouseButton::Right,
        MouseButton::Middle => pb::MouseButton::Middle,
        MouseButton::Back => pb::MouseButton::Back,
        MouseButton::Forward => pb::MouseButton::Forward,
    }
}

fn mouse_button_from_wire(button: pb::MouseButton) -> Result<MouseButton, ConvertError> {
    match button {
        pb::MouseButton::Left => Ok(MouseButton::Left),
        pb::MouseButton::Right => Ok(MouseButton::Right),
        pb::MouseButton::Middle => Ok(MouseButton::Middle),
        pb::MouseButton::Back => Ok(MouseButton::Back),
        pb::MouseButton::Forward => Ok(MouseButton::Forward),
        pb::MouseButton::Unspecified => Err(ConvertError::UnknownEnum("mouse_button")),
    }
}

pub fn input_to_wire(event: &InputEvent) -> pb::InputMessage {
    use pb::input_message::Event;
    let event = match event {
        InputEvent::MouseMove(point) => Event::MouseMove(pb::MouseMove {
            x: point.x(),
            y: point.y(),
        }),
        InputEvent::MouseButton { button, pressed } => Event::MouseButton(pb::MouseButtonEvent {
            button: mouse_button_to_wire(*button).into(),
            pressed: *pressed,
        }),
        InputEvent::MouseWheel { dx, dy } => Event::Wheel(pb::MouseWheel { dx: *dx, dy: *dy }),
        InputEvent::Key { code, pressed } => Event::Key(pb::KeyEvent {
            code: u32::from(code.evdev()),
            pressed: *pressed,
        }),
        InputEvent::Text(text) => Event::Text(pb::TextInput { text: text.clone() }),
    };
    pb::InputMessage { event: Some(event) }
}

pub fn input_from_wire(message: pb::InputMessage) -> Result<InputEvent, ConvertError> {
    use pb::input_message::Event;
    match message.event.ok_or(ConvertError::Missing("event"))? {
        Event::MouseMove(moved) => Ok(InputEvent::MouseMove(NormalizedPoint::new(
            moved.x, moved.y,
        )?)),
        Event::MouseButton(click) => Ok(InputEvent::MouseButton {
            button: mouse_button_from_wire(click.button())?,
            pressed: click.pressed,
        }),
        Event::Wheel(wheel) => Ok(InputEvent::wheel(wheel.dx, wheel.dy)?),
        Event::Key(key) => Ok(InputEvent::Key {
            code: KeyCode::new(key.code)?,
            pressed: key.pressed,
        }),
        Event::Text(text) => Ok(InputEvent::text(&text.text)?),
    }
}

pub fn monitor_to_wire(monitor: &MonitorInfo) -> pb::Monitor {
    pb::Monitor {
        id: monitor.id,
        name: monitor.name.clone(),
        width: monitor.width,
        height: monitor.height,
        primary: monitor.primary,
    }
}

pub fn monitor_from_wire(monitor: pb::Monitor) -> MonitorInfo {
    const MAX_NAME_CHARS: usize = 64;
    MonitorInfo {
        x: 0,
        y: 0,
        id: monitor.id,
        name: monitor
            .name
            .chars()
            .filter(|c| !c.is_control())
            .take(MAX_NAME_CHARS)
            .collect(),
        width: monitor.width,
        height: monitor.height,
        primary: monitor.primary,
    }
}

pub fn frame_to_wire(frame: &EncodedFrame, sequence: u64) -> pb::VideoFrame {
    pb::VideoFrame {
        sequence,
        timestamp_us: frame.timestamp_us,
        keyframe: frame.keyframe,
        width: frame.width,
        height: frame.height,
        data: frame.data.clone(),
    }
}

pub fn frame_from_wire(frame: pb::VideoFrame) -> EncodedFrame {
    EncodedFrame {
        data: frame.data,
        keyframe: frame.keyframe,
        width: frame.width,
        height: frame.height,
        timestamp_us: frame.timestamp_us,
    }
}

pub fn sound_to_wire(samples: &[i16]) -> pb::SoundPacket {
    pb::SoundPacket {
        format: pb::SoundFormat::Pcm48kStereo.into(),
        data: samples.iter().flat_map(|it| it.to_le_bytes()).collect(),
    }
}

pub fn sound_from_wire(packet: &pb::SoundPacket) -> Result<Vec<i16>, ConvertError> {
    if packet.format() != pb::SoundFormat::Pcm48kStereo {
        return Err(ConvertError::UnknownEnum("sound_format"));
    }
    // What is left of a cut sample is of no use.
    let (samples, _) = packet.data.as_chunks();
    let samples = samples.iter().copied().map(i16::from_le_bytes);
    Ok(samples.collect())
}

/// `None` means that there is sound, as soon as something plays.
pub fn sound_problem_to_wire(problem: Option<SoundProblem>) -> pb::SoundProblem {
    match problem {
        None => pb::SoundProblem::None,
        Some(SoundProblem::NoOutput) => pb::SoundProblem::NoOutput,
        Some(SoundProblem::OtherDirection) => pb::SoundProblem::OtherDirection,
        Some(SoundProblem::NotRecorded) => pb::SoundProblem::NotRecorded,
        Some(SoundProblem::SlowNetwork) => pb::SoundProblem::SlowNetwork,
    }
}

/// A newer host can have a reason that this version does not know.
pub fn sound_problem_from_wire(status: &pb::SoundStatus) -> Option<SoundProblem> {
    match pb::SoundProblem::try_from(status.problem) {
        Ok(pb::SoundProblem::None) => None,
        Ok(pb::SoundProblem::NoOutput) => Some(SoundProblem::NoOutput),
        Ok(pb::SoundProblem::OtherDirection) => Some(SoundProblem::OtherDirection),
        Ok(pb::SoundProblem::SlowNetwork) => Some(SoundProblem::SlowNetwork),
        Ok(pb::SoundProblem::NotRecorded) | Err(_) => Some(SoundProblem::NotRecorded),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn round_trip(event: InputEvent) -> InputEvent {
        input_from_wire(input_to_wire(&event)).unwrap()
    }

    #[test]
    fn input_events_round_trip() {
        let events = [
            InputEvent::MouseMove(NormalizedPoint::new(0.25, 0.75).unwrap()),
            InputEvent::MouseButton {
                button: MouseButton::Right,
                pressed: true,
            },
            InputEvent::wheel(0, -2).unwrap(),
            InputEvent::Key {
                code: KeyCode::new(30).unwrap(),
                pressed: false,
            },
            InputEvent::text("hi").unwrap(),
        ];
        for event in events {
            assert_eq!(round_trip(event.clone()), event);
        }
    }

    #[test]
    fn rejects_out_of_range_pointer() {
        let message = pb::InputMessage {
            event: Some(pb::input_message::Event::MouseMove(pb::MouseMove {
                x: 5.0,
                y: 0.0,
            })),
        };
        assert!(input_from_wire(message).is_err());
    }

    #[test]
    fn rejects_empty_and_unknown_events() {
        assert_eq!(
            input_from_wire(pb::InputMessage { event: None }),
            Err(ConvertError::Missing("event"))
        );
        let unknown_button = pb::InputMessage {
            event: Some(pb::input_message::Event::MouseButton(
                pb::MouseButtonEvent {
                    button: 99,
                    pressed: true,
                },
            )),
        };
        assert!(input_from_wire(unknown_button).is_err());
    }

    #[test]
    fn platform_and_reason_round_trip() {
        for platform in [
            Platform::Windows,
            Platform::Linux,
            Platform::Android,
            Platform::Ios,
        ] {
            assert_eq!(platform_from_wire(platform_to_wire(platform)), platform);
        }
        for reason in [CloseReason::DeviceRevoked, CloseReason::Busy] {
            assert_eq!(close_reason_from_wire(close_reason_to_wire(reason)), reason);
        }
    }

    #[test]
    fn monitor_names_are_sanitized() {
        let monitor = monitor_from_wire(pb::Monitor {
            id: 1,
            name: format!("bad\u{1b}{}", "x".repeat(100)),
            width: 10,
            height: 10,
            primary: true,
        });
        assert!(!monitor.name.contains('\u{1b}'));
        assert_eq!(monitor.name.chars().count(), 64);
    }

    #[test]
    fn sound_round_trips() {
        let samples = [0, 1, -1, i16::MAX, i16::MIN, 300];
        assert_eq!(sound_from_wire(&sound_to_wire(&samples)).unwrap(), samples);
    }

    #[test]
    fn odd_sound_does_no_harm() {
        let cut = pb::SoundPacket {
            data: vec![1, 0, 7],
            ..sound_to_wire(&[])
        };
        assert_eq!(sound_from_wire(&cut).unwrap(), [1]);
        for format in [0, 99] {
            let unknown = pb::SoundPacket {
                format,
                data: vec![1; 4],
            };
            assert!(sound_from_wire(&unknown).is_err());
        }
    }

    #[test]
    fn sound_problems_round_trip() {
        let read = |problem| sound_problem_from_wire(&pb::SoundStatus { problem });
        for problem in [
            None,
            Some(SoundProblem::NoOutput),
            Some(SoundProblem::OtherDirection),
            Some(SoundProblem::NotRecorded),
            Some(SoundProblem::SlowNetwork),
        ] {
            assert_eq!(read(sound_problem_to_wire(problem).into()), problem);
        }
        assert_eq!(read(99), Some(SoundProblem::NotRecorded));
    }

    #[test]
    fn auth_method_unspecified_is_rejected() {
        assert!(auth_method_from_wire(pb::AuthMethod::Unspecified).is_err());
        assert_eq!(
            auth_method_from_wire(auth_method_to_wire(AuthMethod::Password)),
            Ok(AuthMethod::Password)
        );
    }

    #[test]
    fn copied_entries_round_trip() {
        let folder = CopiedEntry {
            name: "Plans".to_owned(),
            folder: None,
            kind: EntryKind::Folder,
            modified: None,
        };
        let file = CopiedEntry {
            name: "Größe.pdf".to_owned(),
            folder: Some(0),
            kind: EntryKind::File { size: u64::MAX },
            modified: Some(1_700_000_000),
        };
        for entry in [folder, file] {
            let wire = copied_entry_to_wire(&entry);
            assert_eq!(copied_entry_from_wire(wire), entry);
        }
        assert_eq!((entry_number(0), entry_place(1)), (1, Some(0)));
        assert_eq!(entry_place(0), None);
    }
}
