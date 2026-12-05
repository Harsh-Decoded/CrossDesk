# Lessons learned

- Workspace members listed before their folders exist break every cargo command. Use `members = ["crates/*"]` or create crates first.
- `rustls::crypto::ring::default_provider` is deprecated (no post-quantum). Use aws-lc-rs (needs cmake + nasm; mingw for Windows cross builds).
- rcgen 0.14: use `KeyPair::try_from(pkcs8)` and the `PublicKeyData` trait for `subject_public_key_info()`.
- x11rb `sync()` lives in `x11rb::wrapper::ConnectionExt`.
- Blocking adapter calls (portal consent, capture start) must run in `spawn_blocking`, never on an async task.
- Closing a QUIC connection right after writing drops unsent data: finish the stream and wait briefly for the peer to close.
- Test support modules are not `#[test]` code: add `#![allow(clippy::unwrap_used, ...)]` at the top.
- Adding a field to a domain struct: grep every `Struct {` literal, including test helpers.
- Accepting the Android SDK licence is the user's decision: ask first (the user approved it on 2026-12-04). The environment setup script now installs the SDK.
- UniFFI Swift: flat errors become `case Invalid(message:)`; callback protocols are `AnyObject, Sendable` — use `@unchecked Sendable` classes in Swift 5 mode.
- UniFFI library mode works from a static `.a` too, so iOS bindings can be generated from the device build.
- iOS blocks raw multicast without a special entitlement: browse Bonjour with NWBrowser instead of the core's mdns-sd.
- Sending input from one coroutine/Task per event can reorder button down/up. `send_input` never blocks: call it directly, in order.
- Tauri updater with `createUpdaterArtifacts` needs the signing key at bundle time; CI check builds use `tauri build --no-bundle`.
- RUSTSEC-2026-0620 (curve25519-dalek AVX-512) does not affect 4.x on stable; ignored in deny.toml with a reason. Remove when spake2 moves to dalek 5.
- Verify numbers in docs against code before committing (bitrate min, timeouts, MAC layout were wrong in the first draft).
- CI logs are not readable through the proxy (Actions API blocked). Wrap steps with `scripts/ci-step.sh` so failures become check-run annotations.
- `rustup update` mid-build breaks running builds (missing targets for new toolchain); re-add targets after updating.
- CI uses the newest stable Rust: update local stable before trusting a clean clippy.
- `rustup show` no longer installs the toolchain; pushing cancels in-progress CI runs (concurrency) — wait for results first.
- AGP 9: add generated dirs with `sourceSets[...].kotlin.directories.add(path)`; Compose 2026 libs need compileSdk 37.2 (`compileSdk { version = release(37) { minorApiLevel = 2 } }`).
- Tauri externalBin must exist for any `cargo build` of the app on Windows: build.rs writes a placeholder.
- A SYSTEM helper that injects input is a UAC-bypass oracle unless it verifies who the client is.
- Disk allowance runs out with Android + Windows + release targets: delete target/<triple> dirs after use.

- Windows IPv6 sockets are IPv6-only by default: bind QUIC with socket2 and set_only_v6(false), or IPv4 peers cannot connect.
- This session cannot push tags or write GitHub API refs: releases start from the Actions tab (workflow_dispatch) and the workflow creates the tag.
