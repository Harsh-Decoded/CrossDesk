//! Keys that are pressed together on the other device, such as Ctrl Alt Del.

use cdrp_application::viewer::ViewerSession;
use cdrp_domain::input::InputError;
use cdrp_domain::{InputEvent, KeyCode};

use crate::{AppError, AppResult};

/// Presses the keys of an entry of the menu "Keys", or a button of a phone.
pub fn press_keys(session: &ViewerSession, codes: &[u16]) -> AppResult<()> {
    let events = press_together(codes).map_err(|error| AppError::invalid(&error.to_string()))?;
    for event in events {
        session.send_input(event);
    }
    Ok(())
}

/// Down in this order, up the other way round.
fn press_together(codes: &[u16]) -> Result<Vec<InputEvent>, InputError> {
    let keys = codes
        .iter()
        .map(|code| KeyCode::new(u32::from(*code)))
        .collect::<Result<Vec<_>, _>>()?;
    let key = |code: &KeyCode, pressed| InputEvent::Key {
        code: *code,
        pressed,
    };
    let down = keys.iter().map(|code| key(code, true));
    let up = keys.iter().rev().map(|code| key(code, false));
    Ok(down.chain(up).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_pressed_together_go_up_in_the_other_order() {
        let pressed: Vec<(u16, bool)> = press_together(&[29, 46])
            .unwrap()
            .into_iter()
            .map(|event| match event {
                InputEvent::Key { code, pressed } => (code.evdev(), pressed),
                other => panic!("not a key: {other:?}"),
            })
            .collect();
        assert_eq!(pressed, [(29, true), (46, true), (46, false), (29, false)]);
        assert!(press_together(&[0]).is_err());
    }
}
