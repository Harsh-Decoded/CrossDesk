//! Key code tables. CDRP sends physical keys as Linux evdev codes.

/// Maps a browser `KeyboardEvent.code` (e.g. `"KeyA"`) to an evdev code.
pub fn dom_code_to_evdev(code: &str) -> Option<u16> {
    if let Some(letter) = code.strip_prefix("Key") {
        return letter_to_evdev(letter);
    }
    if let Some(digit) = code.strip_prefix("Digit") {
        return digit_to_evdev(digit);
    }
    if let Some(number) = code.strip_prefix('F').and_then(|n| n.parse::<u16>().ok()) {
        return function_key_to_evdev(number);
    }
    let evdev = match code {
        "Escape" => 1,
        "Minus" => 12,
        "Equal" => 13,
        "Backspace" => 14,
        "Tab" => 15,
        "BracketLeft" => 26,
        "BracketRight" => 27,
        "Enter" => 28,
        "ControlLeft" => 29,
        "Semicolon" => 39,
        "Quote" => 40,
        "Backquote" => 41,
        "ShiftLeft" => 42,
        "Backslash" => 43,
        "Comma" => 51,
        "Period" => 52,
        "Slash" => 53,
        "ShiftRight" => 54,
        "NumpadMultiply" => 55,
        "AltLeft" => 56,
        "Space" => 57,
        "CapsLock" => 58,
        "NumLock" => 69,
        "ScrollLock" => 70,
        "Numpad7" => 71,
        "Numpad8" => 72,
        "Numpad9" => 73,
        "NumpadSubtract" => 74,
        "Numpad4" => 75,
        "Numpad5" => 76,
        "Numpad6" => 77,
        "NumpadAdd" => 78,
        "Numpad1" => 79,
        "Numpad2" => 80,
        "Numpad3" => 81,
        "Numpad0" => 82,
        "NumpadDecimal" => 83,
        "IntlBackslash" => 86,
        "IntlRo" => 89,
        "Convert" => 92,
        "KanaMode" => 93,
        "NonConvert" => 94,
        "NumpadEnter" => 96,
        "ControlRight" => 97,
        "NumpadDivide" => 98,
        "PrintScreen" => 99,
        "AltRight" => 100,
        "Home" => 102,
        "ArrowUp" => 103,
        "PageUp" => 104,
        "ArrowLeft" => 105,
        "ArrowRight" => 106,
        "End" => 107,
        "ArrowDown" => 108,
        "PageDown" => 109,
        "Insert" => 110,
        "Delete" => 111,
        "AudioVolumeMute" => 113,
        "AudioVolumeDown" => 114,
        "AudioVolumeUp" => 115,
        "NumpadEqual" => 117,
        "Pause" => 119,
        "NumpadComma" => 121,
        "Lang1" => 122,
        "Lang2" => 123,
        "IntlYen" => 124,
        "MetaLeft" | "OSLeft" => 125,
        "MetaRight" | "OSRight" => 126,
        "ContextMenu" => 127,
        "MediaTrackNext" => 163,
        "MediaPlayPause" => 164,
        "MediaTrackPrevious" => 165,
        "MediaStop" => 166,
        "Power" => 116,
        "BrowserBack" => 158,
        "BrowserHome" => 172,
        // Phone buttons have no keyboard key, so these names are CrossDesk's own.
        "ScreenLock" => 152,
        "NotificationCenter" => 444,
        "AppSwitch" => 580,
        _ => return None,
    };
    Some(evdev)
}

fn letter_to_evdev(letter: &str) -> Option<u16> {
    // QWERTY rows in evdev order.
    const LETTERS: [(char, u16); 26] = [
        ('Q', 16),
        ('W', 17),
        ('E', 18),
        ('R', 19),
        ('T', 20),
        ('Y', 21),
        ('U', 22),
        ('I', 23),
        ('O', 24),
        ('P', 25),
        ('A', 30),
        ('S', 31),
        ('D', 32),
        ('F', 33),
        ('G', 34),
        ('H', 35),
        ('J', 36),
        ('K', 37),
        ('L', 38),
        ('Z', 44),
        ('X', 45),
        ('C', 46),
        ('V', 47),
        ('B', 48),
        ('N', 49),
        ('M', 50),
    ];
    let mut chars = letter.chars();
    let (Some(first), None) = (chars.next(), chars.next()) else {
        return None;
    };
    LETTERS
        .iter()
        .find(|(c, _)| *c == first)
        .map(|(_, code)| *code)
}

fn digit_to_evdev(digit: &str) -> Option<u16> {
    match digit.parse::<u16>().ok()? {
        0 => Some(11),
        n @ 1..=9 => Some(n + 1),
        _ => None,
    }
}

fn function_key_to_evdev(number: u16) -> Option<u16> {
    match number {
        1..=10 => Some(58 + number),
        11 => Some(87),
        12 => Some(88),
        13..=24 => Some(170 + number),
        _ => None,
    }
}

/// A Windows "set 1" scan code. `extended` means the key needs the E0 prefix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScanCode {
    pub code: u16,
    pub extended: bool,
}

/// Maps an evdev code to a Windows scan code.
///
/// evdev codes 1..=88 were derived from AT set 1, so they are the same numbers.
pub fn evdev_to_windows_scan(evdev: u16) -> Option<ScanCode> {
    let plain = |code| {
        Some(ScanCode {
            code,
            extended: false,
        })
    };
    let extended = |code| {
        Some(ScanCode {
            code,
            extended: true,
        })
    };
    match evdev {
        69 => extended(0x45),
        1..=88 => plain(evdev),
        96 => extended(0x1C),
        97 => extended(0x1D),
        98 => extended(0x35),
        99 => extended(0x37),
        100 => extended(0x38),
        102 => extended(0x47),
        103 => extended(0x48),
        104 => extended(0x49),
        105 => extended(0x4B),
        106 => extended(0x4D),
        107 => extended(0x4F),
        108 => extended(0x50),
        109 => extended(0x51),
        110 => extended(0x52),
        111 => extended(0x53),
        113 => extended(0x20),
        114 => extended(0x2E),
        115 => extended(0x30),
        117 => plain(0x59),
        121 => plain(0x7E),
        125 => extended(0x5B),
        126 => extended(0x5C),
        127 => extended(0x5D),
        163 => extended(0x19),
        164 => extended(0x22),
        165 => extended(0x10),
        166 => extended(0x24),
        183..=193 => plain(evdev - 183 + 0x64),
        194 => plain(0x76),
        _ => None,
    }
}

/// evdev code of the Pause key; Windows needs a virtual-key code for it.
pub const EVDEV_PAUSE: u16 = 119;
pub const EVDEV_L: u16 = 38;
pub const EVDEV_LEFT_WIN: u16 = 125;
pub const EVDEV_RIGHT_WIN: u16 = 126;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_letters_digits_and_function_keys() {
        assert_eq!(dom_code_to_evdev("KeyA"), Some(30));
        assert_eq!(dom_code_to_evdev("KeyZ"), Some(44));
        assert_eq!(dom_code_to_evdev("Digit1"), Some(2));
        assert_eq!(dom_code_to_evdev("Digit0"), Some(11));
        assert_eq!(dom_code_to_evdev("F1"), Some(59));
        assert_eq!(dom_code_to_evdev("F12"), Some(88));
        assert_eq!(dom_code_to_evdev("F13"), Some(183));
        assert_eq!(dom_code_to_evdev("F24"), Some(194));
    }

    #[test]
    fn maps_navigation_and_modifiers() {
        assert_eq!(dom_code_to_evdev("ArrowUp"), Some(103));
        assert_eq!(dom_code_to_evdev("ControlRight"), Some(97));
        assert_eq!(dom_code_to_evdev("MetaLeft"), Some(125));
    }

    #[test]
    fn maps_phone_buttons() {
        assert_eq!(dom_code_to_evdev("BrowserBack"), Some(158));
        assert_eq!(dom_code_to_evdev("BrowserHome"), Some(172));
        assert_eq!(dom_code_to_evdev("AppSwitch"), Some(580));
        assert_eq!(dom_code_to_evdev("NotificationCenter"), Some(444));
    }

    #[test]
    fn rejects_unknown_codes() {
        assert_eq!(dom_code_to_evdev("KeyAB"), None);
        assert_eq!(dom_code_to_evdev("Digit12"), None);
        assert_eq!(dom_code_to_evdev("F25"), None);
        assert_eq!(dom_code_to_evdev("Unidentified"), None);
    }

    #[test]
    fn windows_scan_codes() {
        assert_eq!(
            evdev_to_windows_scan(30),
            Some(ScanCode {
                code: 0x1E,
                extended: false
            })
        );
        assert_eq!(
            evdev_to_windows_scan(103),
            Some(ScanCode {
                code: 0x48,
                extended: true
            })
        );
        assert_eq!(
            evdev_to_windows_scan(194),
            Some(ScanCode {
                code: 0x76,
                extended: false
            })
        );
        assert_eq!(evdev_to_windows_scan(0x2ff), None);
    }

    #[test]
    fn every_dom_key_has_a_windows_scan_code_except_pause() {
        let codes = [
            "KeyQ",
            "Digit5",
            "F7",
            "Enter",
            "Space",
            "ArrowLeft",
            "NumpadEnter",
            "Delete",
            "PrintScreen",
            "ContextMenu",
            "MediaPlayPause",
        ];
        for code in codes {
            let evdev = dom_code_to_evdev(code).unwrap();
            assert!(evdev_to_windows_scan(evdev).is_some(), "{code}");
        }
        assert!(evdev_to_windows_scan(EVDEV_PAUSE).is_none());
    }
}
