# Progress

Last updated: 2026-12-04

## Done
- Rust workspace, 11 crates + desktop backend. `cargo test --workspace` green, clippy clean on Linux; platform crate clippy-clean for `x86_64-pc-windows-gnu`. `cargo deny check` green.
  - domain, protocol, security, transport, application (15 e2e QUIC tests), storage, discovery, media, platform (X11 verified under Xvfb; Wayland portal + PipeWire compiled), ffi (UniFFI, 2 tests).
- Desktop app `apps/desktop`: Tauri 2 + React 19. 28 commands, tray, consent dialog, live banner, sessions, trusted devices, activity log, settings, signed updater (pubkey empty until release key is generated). 16 Vitest tests, lint/typecheck/format clean. Runs headless under Xvfb.
- Android `apps/android`: Compose viewer (MediaCodec, gestures, keyboard) + MediaProjection host (foreground service, consent dialog, accessibility input). NOT compiled locally (SDK licence not accepted in container) — CI builds it.
- iOS `apps/ios`: SwiftUI viewer (AVSampleBufferDisplayLayer, NWBrowser Bonjour, gestures, keys), XcodeGen project, `scripts/build-core.sh`. NOT compiled locally (no macOS) — CI builds it.
- CI/CD: `.github/workflows/ci.yml` (Rust Linux+Windows, UI, bundles, Android, iOS, cargo-deny, pnpm audit, gitleaks, SonarQube Cloud), `release.yml` (tauri-action signed updater, Android signed APK/AAB, SBOM, provenance), dependabot, PR template, CODEOWNERS.
- Docs: `docs/` (architecture, protocol spec, security, threat model, standards, contributing, testing, quality gates, dependency policy, release, DoD, ADR-001..010), README, LICENSE.

## Next
1. Watch first CI run; fix Android/iOS compile errors (never compiled yet).
2. Generate updater key, set `plugins.updater.pubkey`; add Android keystore secrets; SONAR_TOKEN.
3. Windows SYSTEM service for secure desktop (UAC / sign-in screen).
4. Manual release checklist on real devices (docs/TESTING_STRATEGY.md), especially GNOME/KDE Wayland.
5. External penetration test.

## Known gaps
- Windows secure desktop needs a SYSTEM service — not built.
- OpenH264 built from source is not patent-licensed; ship Cisco binary or HW encoders.
- X11 capture uses GetImage (no MIT-SHM).
- Wayland portal path compiled but untested (no portal in container).
- Windows installers not Authenticode-signed (needs certificate).
- GitHub Action refs use major tags, not commit SHAs (could not resolve SHAs offline).
