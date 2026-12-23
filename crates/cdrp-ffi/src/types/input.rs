//! Mouse, keyboard and touch, in both directions.

use cdrp_domain::{InputEvent, MouseButton};

use crate::error::FfiError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum FfiMouseButton {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

impl From<FfiMouseButton> for MouseButton {
    fn from(button: FfiMouseButton) -> Self {
        match button {
            FfiMouseButton::Left => MouseButton::Left,
            FfiMouseButton::Right => MouseButton::Right,
            FfiMouseButton::Middle => MouseButton::Middle,
            FfiMouseButton::Back => MouseButton::Back,
            FfiMouseButton::Forward => MouseButton::Forward,
        }
    }
}

impl From<MouseButton> for FfiMouseButton {
    fn from(button: MouseButton) -> Self {
        match button {
            MouseButton::Left => FfiMouseButton::Left,
            MouseButton::Right => FfiMouseButton::Right,
            MouseButton::Middle => FfiMouseButton::Middle,
            MouseButton::Back => FfiMouseButton::Back,
            MouseButton::Forward => FfiMouseButton::Forward,
        }
    }
}

/// Input as seen by a mobile host: pointer in 0..1, keys as evdev codes.
#[derive(Debug, Clone, uniffi::Enum)]
pub enum FfiInputEvent {
    Pointer {
        x: f32,
        y: f32,
    },
    Button {
        button: FfiMouseButton,
        pressed: bool,
    },
    Wheel {
        dx: i32,
        dy: i32,
    },
    Key {
        evdev: u32,
        pressed: bool,
    },
    Text {
        text: String,
    },
}

impl From<&InputEvent> for FfiInputEvent {
    fn from(event: &InputEvent) -> Self {
        match event {
            InputEvent::MouseMove(point) => Self::Pointer {
                x: point.x(),
                y: point.y(),
            },
            InputEvent::MouseButton { button, pressed } => Self::Button {
                button: (*button).into(),
                pressed: *pressed,
            },
            InputEvent::MouseWheel { dx, dy } => Self::Wheel { dx: *dx, dy: *dy },
            InputEvent::Key { code, pressed } => Self::Key {
                evdev: u32::from(code.evdev()),
                pressed: *pressed,
            },
            InputEvent::Text(text) => Self::Text { text: text.clone() },
        }
    }
}

impl TryFrom<FfiInputEvent> for InputEvent {
    type Error = FfiError;

    fn try_from(event: FfiInputEvent) -> Result<Self, Self::Error> {
        let invalid = |e: cdrp_domain::input::InputError| FfiError::Invalid(e.to_string());
        Ok(match event {
            FfiInputEvent::Pointer { x, y } => {
                InputEvent::MouseMove(cdrp_domain::NormalizedPoint::new(x, y).map_err(invalid)?)
            }
            FfiInputEvent::Button { button, pressed } => InputEvent::MouseButton {
                button: button.into(),
                pressed,
            },
            FfiInputEvent::Wheel { dx, dy } => InputEvent::wheel(dx, dy).map_err(invalid)?,
            FfiInputEvent::Key { evdev, pressed } => InputEvent::Key {
                code: cdrp_domain::KeyCode::new(evdev).map_err(invalid)?,
                pressed,
            },
            FfiInputEvent::Text { text } => InputEvent::text(&text).map_err(invalid)?,
        })
    }
}
