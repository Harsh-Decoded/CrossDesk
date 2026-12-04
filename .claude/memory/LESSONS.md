# Lessons learned

- Workspace members listed before their folders exist break every cargo command. Use `members = ["crates/*"]` or create crates first.
- `rustls::crypto::ring::default_provider` is deprecated (no post-quantum). Use aws-lc-rs (needs cmake + nasm; mingw for Windows cross builds).
- rcgen 0.14: use `KeyPair::try_from(pkcs8)` and the `PublicKeyData` trait for `subject_public_key_info()`.
- x11rb `sync()` lives in `x11rb::wrapper::ConnectionExt`.
- Blocking adapter calls (portal consent, capture start) must run in `spawn_blocking`, never on an async task.
- Closing a QUIC connection right after writing drops unsent data: finish the stream and wait briefly for the peer to close.
- Test support modules are not `#[test]` code: add `#![allow(clippy::unwrap_used, ...)]` at the top.
- Adding a field to a domain struct: grep every `Struct {` literal, including test helpers.
