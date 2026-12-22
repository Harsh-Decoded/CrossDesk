# Contributing

## Setup

| Part | Needs |
| --- | --- |
| Rust core | Rust stable (`rustup show` reads `rust-toolchain.toml`), CMake, NASM on Windows |
| Linux desktop | `sudo ./scripts/install-linux-deps.sh` (Ubuntu 24.04) |
| Desktop UI | Node 22 and pnpm 10 |
| Android | JDK 21, Android SDK platform 37.2, NDK 28.2.13676358, `cargo install cargo-ndk` |
| Fuzzing | `rustup toolchain install nightly`, `cargo install cargo-fuzz` |
| iOS | macOS, Xcode 16+, `brew install xcodegen swiftlint` |

## Everyday commands

```bash
cargo fmt --all
```

```bash
cargo clippy --workspace --all-targets -- -D warnings
```

```bash
cargo test --workspace
```

```bash
cd apps/desktop && pnpm install && pnpm lint && pnpm format:check && pnpm typecheck && pnpm test
```

```bash
cd apps/desktop && pnpm tauri dev
```

Set `CROSSDESK_TEST_PATTERN=1` to share a moving test picture instead of the real screen. The first host start downloads Cisco's H.264 codec, so it needs internet access once.

Check the Windows code from Linux (needs `rustup target add x86_64-pc-windows-gnu` and MinGW; the desktop backend needs `apps/desktop/dist`, so run `pnpm build` there first):

```bash
cargo clippy --target x86_64-pc-windows-gnu -p cdrp-platform -p cdrp-media -p crossdesk-service -p crossdesk-desktop --all-targets -- -D warnings
```

Fuzz the network parsers:

```bash
cd fuzz && cargo +nightly fuzz run -O --target x86_64-unknown-linux-gnu wire_messages -- -max_total_time=60
```

Run the host scenarios against a real GNOME desktop without a screen (the Wayland portal, and the desktop app as host): see [Headless GNOME](TESTING_STRATEGY.md#headless-gnome).

Android: open `apps/android` in Android Studio, or run `./gradlew assembleDebug`. Gradle builds the Rust core and Kotlin bindings for you.

iOS: `cd apps/ios && ./scripts/build-core.sh && xcodegen generate && open CrossDesk.xcodeproj`.

## Workflow

1. Branch from `main`: `feat/<topic>` or `fix/<topic>`. Never push to `main`.
2. Keep pull requests small and focused. Fill in the PR template.
3. CI must be green and one reviewer must approve. Security-sensitive crates (`cdrp-security`, `cdrp-transport`, host admission) need a second reviewer.
4. Record significant technical decisions as an ADR in `docs/adr/`.
5. Follow [CODING_STANDARDS.md](CODING_STANDARDS.md) and the [Definition of Done](DEFINITION_OF_DONE.md).
