# Progress

Last updated: 2026-12-05

## State
v1.0.0 draft release exists on GitHub (Windows MSI + NSIS with `crossdesk-service.exe`, Linux deb + AppImage, signed Android APK + AAB, SBOM, `latest.json`). All CI jobs green on Linux, Windows, Android, iOS. Signing secrets are in GitHub (updater key, Android keystore).

## Done
- Rust workspace: domain, protocol, security, transport, application, storage, discovery, media, platform, ffi + desktop backend. 166 tests, clippy clean (Linux + `x86_64-pc-windows-gnu`), `cargo deny check` green.
- Desktop (Tauri 2 + React 19): tray, consent dialog, live banner, sessions, trusted devices, activity log, settings, signed updater (public key set), About credits Cisco.
- Codec: Cisco OpenH264 downloaded on first use and hash-checked (`cdrp-media::CodecLibrary`); tests use the `test-codec` feature. Real download verified (`cargo test -p cdrp-media -- --ignored`).
- Windows secure desktop: `CrossDeskService` (LocalSystem) + SYSTEM agent over a named pipe (ADR-011). Agent serves only programs installed next to it; app checks the pipe server is LocalSystem. NSIS + MSI register the service.
- Transport: explicit dual-stack sockets (Windows IPv6 sockets are v6-only by default).
- Android (Compose): viewer + MediaProjection host. Builds locally (debug + signed release), detekt/ktlint/unit tests pass. compileSdk 37.2, JDK 21.
- iOS (SwiftUI): viewer only, NWBrowser discovery. Builds and tests on the CI macOS runner.
- Security review: pending sign-ins capped (8), one consent prompt at a time, declines throttled, typed text hidden from Debug. cargo-fuzz targets in `fuzz/` (about 20 M runs, no crashes), weekly fuzz workflow.
- CI/CD: `ci.yml` (all platforms, cargo-deny, pnpm audit, gitleaks, SonarQube Cloud when SONAR_TOKEN set), `release.yml` (tag push or Actions tab → draft release), `fuzz.yml`, Dependabot. `scripts/ci-step.sh` turns failures into readable check annotations.
- Docs: `docs/` (architecture, CDRP spec, security, threat model, standards, contributing, testing, quality gates, dependency policy, release, DoD, ADR-001..011), README, LICENSE.

## Next
1. User publishes draft v1.0.0.
2. Test the Windows service on a real PC: UAC prompt and lock screen during a session.
3. User runs the Wayland checklist (GNOME + KDE) from docs/TESTING_STRATEGY.md.
4. iOS: archive in Xcode → TestFlight (needs Apple Developer account).
5. SonarQube Cloud account + SONAR_TOKEN.
6. External penetration test before general availability; lawyer reviews LICENSE.

## Known gaps
- Windows secure-desktop agent never run on real Windows.
- Wayland portal path untested (no portal in container).
- Auto-update and attestations do not work while the repo is private (make it public or host releases elsewhere).
- Windows installers not Authenticode-signed (user chose to skip for now).
- X11 capture uses GetImage (no MIT-SHM).
- GitHub Action refs use major tags, not commit SHAs.
