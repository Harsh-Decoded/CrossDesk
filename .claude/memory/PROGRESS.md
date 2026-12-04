# Progress

Last updated: 2026-12-04

## Done
- Rust workspace, 10 crates. `cargo test --workspace` green (146 tests), clippy clean on Linux; platform crate clippy-clean for `x86_64-pc-windows-gnu`.
  - `cdrp-domain` — ids, permissions, session state machine, auth throttle, password policy, input, clipboard, transfer rules.
  - `cdrp-protocol` — `proto/cdrp.proto`, stream tags, length-prefixed framing with size caps, wire<->domain conversion.
  - `cdrp-security` — Ed25519 device identity (fingerprint = SHA-256 of SPKI), Argon2id verifier, SPAKE2 + TLS-exporter channel binding, 6-digit SAS.
  - `cdrp-transport` — quinn + rustls (aws-lc-rs, TLS 1.3 only, PQ key exchange), mutual TLS with key-possession verifier.
  - `cdrp-application` — ports, HostService (admission: trusted/password/attended, throttling, permissions, revocation), ViewerService, file transfer, clipboard sync, capture->encode pipeline. 15 end-to-end QUIC tests.
  - `cdrp-storage` — settings, identity key file (0600), trust store, saved hosts (pinning), downloads (.part + rename), JSONL audit log.
  - `cdrp-discovery` — mDNS advertise/browse.
  - `cdrp-media` — OpenH264 encoder/decoder, test pattern.
  - `cdrp-platform` — keymaps, clipboard (arboard), Linux X11 (verified under Xvfb) + Wayland portal/PipeWire, Windows WGC + SendInput.

## Next
1. Desktop app: `apps/desktop` (Tauri 2 + React). Add to workspace members.
2. `cdrp-ffi` (UniFFI) + Android app + iOS viewer.
3. CI/CD workflows, sonar, deny.toml, docs/ folder, ADRs.

## Known gaps
- Windows secure desktop (UAC/login screen) needs a SYSTEM service — not built.
- OpenH264 built from source is not patent-licensed; ship Cisco binary or HW encoders.
- X11 capture uses GetImage (no MIT-SHM).
- Wayland portal path compiled but untested (no portal in CI container).
