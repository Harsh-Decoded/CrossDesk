//! A malicious peer's SPAKE2 message and confirmation MAC must fail cleanly.
#![no_main]

use cdrp_security::{PakeRole, PakeSession};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let (message, mac) = data.split_at(data.len() / 2);
    for role in [PakeRole::Viewer, PakeRole::Host] {
        let (session, _) = PakeSession::start(role, b"secret derived from the password");
        if let Ok(key) = session.finish(message) {
            assert!(key.verify_peer(b"channel binding", mac).is_err() || mac.len() == 32);
        }
    }
});
