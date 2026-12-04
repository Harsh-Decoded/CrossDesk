//! Remote input events in a platform-neutral form.

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum InputError {
    #[error("pointer coordinates must be finite and within 0.0..=1.0")]
    CoordinateOutOfRange,
    #[error("key code {0} is outside the supported range")]
    UnknownKeyCode(u32),
    #[error("text input must be 1..={max} characters", max = InputEvent::MAX_TEXT_CHARS)]
    InvalidText,
    #[error("wheel delta is out of range")]
    WheelOutOfRange,
}

/// A pointer position relative to the shared monitor: `(0,0)` is top-left, `(1,1)` bottom-right.
///
/// Normalized coordinates let viewer and host use different resolutions.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NormalizedPoint {
    x: f32,
    y: f32,
}

impl NormalizedPoint {
    pub fn new(x: f32, y: f32) -> Result<Self, InputError> {
        let valid = |value: f32| value.is_finite() && (0.0..=1.0).contains(&value);
        if valid(x) && valid(y) {
            Ok(Self { x, y })
        } else {
            Err(InputError::CoordinateOutOfRange)
        }
    }

    pub const fn x(self) -> f32 {
        self.x
    }

    pub const fn y(self) -> f32 {
        self.y
    }

    /// Converts to a pixel position on a screen of the given size.
    pub fn to_pixels(self, width: u32, height: u32) -> (i32, i32) {
        let max_x = width.saturating_sub(1) as f32;
        let max_y = height.saturating_sub(1) as f32;
        (
            (self.x * max_x).round() as i32,
            (self.y * max_y).round() as i32,
        )
    }
}

/// Physical key as a Linux evdev code (e.g. `KEY_A = 30`). Layout independent.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KeyCode(u16);

impl KeyCode {
    const MAX: u32 = 0x2ff;

    pub fn new(code: u32) -> Result<Self, InputError> {
        if code == 0 || code > Self::MAX {
            return Err(InputError::UnknownKeyCode(code));
        }
        u16::try_from(code)
            .map(Self)
            .map_err(|_| InputError::UnknownKeyCode(code))
    }

    pub const fn evdev(self) -> u16 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

/// One remote input event. `Debug` hides typed text and key codes: they may be passwords.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
pub enum InputEvent {
    MouseMove(NormalizedPoint),
    MouseButton {
        button: MouseButton,
        pressed: bool,
    },
    /// Scroll in "lines". Positive `dy` scrolls down, positive `dx` scrolls right.
    MouseWheel {
        dx: i32,
        dy: i32,
    },
    Key {
        code: KeyCode,
        pressed: bool,
    },
    /// Unicode text from soft keyboards and IMEs.
    Text(String),
}

impl std::fmt::Debug for InputEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MouseMove(point) => f.debug_tuple("MouseMove").field(point).finish(),
            Self::MouseButton { button, pressed } => f
                .debug_struct("MouseButton")
                .field("button", button)
                .field("pressed", pressed)
                .finish(),
            Self::MouseWheel { dx, dy } => f
                .debug_struct("MouseWheel")
                .field("dx", dx)
                .field("dy", dy)
                .finish(),
            Self::Key { pressed, .. } => f
                .debug_struct("Key")
                .field("pressed", pressed)
                .finish_non_exhaustive(),
            Self::Text(text) => write!(f, "Text({} chars)", text.chars().count()),
        }
    }
}

impl InputEvent {
    pub const MAX_TEXT_CHARS: usize = 256;
    pub const MAX_WHEEL_LINES: i32 = 100;

    pub fn text(value: &str) -> Result<Self, InputError> {
        let count = value.chars().count();
        if count == 0 || count > Self::MAX_TEXT_CHARS || value.chars().any(char::is_control) {
            return Err(InputError::InvalidText);
        }
        Ok(Self::Text(value.to_owned()))
    }

    pub fn wheel(dx: i32, dy: i32) -> Result<Self, InputError> {
        let range = -Self::MAX_WHEEL_LINES..=Self::MAX_WHEEL_LINES;
        if range.contains(&dx) && range.contains(&dy) {
            Ok(Self::MouseWheel { dx, dy })
        } else {
            Err(InputError::WheelOutOfRange)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn point_accepts_edges() {
        assert!(NormalizedPoint::new(0.0, 1.0).is_ok());
    }

    #[test]
    fn point_rejects_out_of_range_and_nan() {
        assert!(NormalizedPoint::new(-0.1, 0.5).is_err());
        assert!(NormalizedPoint::new(0.5, 1.1).is_err());
        assert!(NormalizedPoint::new(f32::NAN, 0.5).is_err());
        assert!(NormalizedPoint::new(f32::INFINITY, 0.5).is_err());
    }

    #[test]
    fn point_maps_to_pixels() {
        let point = NormalizedPoint::new(1.0, 0.5).unwrap();
        assert_eq!(point.to_pixels(1920, 1081), (1919, 540));
        assert_eq!(
            NormalizedPoint::new(0.0, 0.0).unwrap().to_pixels(0, 0),
            (0, 0)
        );
    }

    #[test]
    fn key_code_range_is_checked() {
        assert!(KeyCode::new(30).is_ok());
        assert!(KeyCode::new(0).is_err());
        assert!(KeyCode::new(0x300).is_err());
    }

    #[test]
    fn text_is_validated() {
        assert!(InputEvent::text("héllo").is_ok());
        assert!(InputEvent::text("").is_err());
        assert!(InputEvent::text("a\u{7}").is_err());
        assert!(InputEvent::text(&"a".repeat(257)).is_err());
    }

    #[test]
    fn wheel_is_bounded() {
        assert!(InputEvent::wheel(0, -3).is_ok());
        assert!(InputEvent::wheel(0, 1000).is_err());
    }

    #[test]
    fn debug_output_hides_what_was_typed() {
        let text = format!("{:?}", InputEvent::text("hunter2").unwrap());
        assert!(!text.contains("hunter2"));
        let key = InputEvent::Key {
            code: KeyCode::new(30).unwrap(),
            pressed: true,
        };
        assert!(!format!("{key:?}").contains("30"));
    }
}
