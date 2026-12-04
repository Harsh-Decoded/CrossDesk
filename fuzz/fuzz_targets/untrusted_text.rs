//! Text that comes from a peer: file names, device names, clipboard and typed text.
#![no_main]

use cdrp_domain::clipboard::ClipboardText;
use cdrp_domain::transfer::SafeFileName;
use cdrp_domain::{DeviceName, InputEvent};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    if let Ok(name) = SafeFileName::sanitize(text) {
        let name = name.as_str();
        assert!(!name.is_empty());
        assert!(!name.contains(['/', '\\', ':', '\0']));
        assert!(name != "." && name != "..");
    }
    let device = DeviceName::sanitize_or_default(text);
    assert!(!device.as_str().is_empty());
    let _ = ClipboardText::new(text);
    let _ = InputEvent::text(text);
});
