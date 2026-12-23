//! Mouse and keyboard, as a page sends them. Every value is checked here.

use cdrp_domain::input::InputError;
use cdrp_domain::{InputEvent, KeyCode, MouseButton, NormalizedPoint};
use cdrp_platform::keymap::dom_code_to_evdev;
use serde::Deserialize;

use crate::error::CommandError;

#[derive(Debug, Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Button {
    Left,
    Right,
    Middle,
    Back,
    Forward,
}

impl From<Button> for MouseButton {
    fn from(button: Button) -> Self {
        match button {
            Button::Left => Self::Left,
            Button::Right => Self::Right,
            Button::Middle => Self::Middle,
            Button::Back => Self::Back,
            Button::Forward => Self::Forward,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PageInput {
    Move { x: f32, y: f32 },
    Button { button: Button, pressed: bool },
    Wheel { dx: i32, dy: i32 },
    Key { code: String, pressed: bool },
    Text { text: String },
}

impl TryFrom<PageInput> for InputEvent {
    type Error = CommandError;

    fn try_from(input: PageInput) -> Result<Self, Self::Error> {
        let checked = |event: Result<Self, InputError>| {
            event.map_err(|error| CommandError::new(&error.to_string()))
        };
        checked(match input {
            PageInput::Move { x, y } => NormalizedPoint::new(x, y).map(Self::MouseMove),
            PageInput::Button { button, pressed } => Ok(Self::MouseButton {
                button: button.into(),
                pressed,
            }),
            PageInput::Wheel { dx, dy } => Self::wheel(dx, dy),
            PageInput::Key { code, pressed } => {
                let evdev = dom_code_to_evdev(&code)
                    .ok_or_else(|| CommandError::new(&format!("unknown key {code}")))?;
                KeyCode::new(u32::from(evdev)).map(|code| Self::Key { code, pressed })
            }
            PageInput::Text { text } => Self::text(&text),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(json: &str) -> Result<InputEvent, CommandError> {
        serde_json::from_str::<PageInput>(json).unwrap().try_into()
    }

    #[test]
    fn input_is_checked() {
        assert!(read(r#"{"kind":"key","code":"KeyA","pressed":true}"#).is_ok());
        assert!(read(r#"{"kind":"key","code":"Nope","pressed":true}"#).is_err());
        assert!(read(r#"{"kind":"button","button":"left","pressed":true}"#).is_ok());
        assert!(read(r#"{"kind":"move","x":0.5,"y":1.0}"#).is_ok());
        assert!(read(r#"{"kind":"move","x":2.0,"y":0.0}"#).is_err());
    }
}
