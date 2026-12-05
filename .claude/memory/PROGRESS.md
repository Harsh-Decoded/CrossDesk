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

- Round 2 (user answers): Android SDK licence accepted (user OK) -> Android builds locally (debug + signed release, detekt/ktlint/tests). CI fixed and readable (scripts/ci-step.sh puts error output into check annotations; read them with `gh api repos/.../check-runs/<id>/annotations`). iOS green in CI. Dependabot updates applied (rand 0.10, hmac 0.13, sha2 0.11, windows 0.101, TS 6, action bumps). Updater + Android keys generated (secrets handed to user, not in repo). Cisco OpenH264 downloaded at runtime (test-codec feature for tests). Windows SYSTEM service + agent for secure desktop (ADR-011). Security review fixes + cargo-fuzz targets (weekly workflow).

- v1.0.0 draft release built by the Release workflow (started from the Actions tab; this session cannot push tags). Contains Windows MSI/NSIS (with crossdesk-service.exe), Linux deb/AppImage, signed Android APK/AAB, SBOM, latest.json. Attestations skipped while the repo is private.

## Next
1. User adds GitHub secrets (updater key, Android keystore) and SONAR_TOKEN (needs SonarQube Cloud account).
2. Test Windows service/agent on real Windows 10/11 (UAC prompt, lock screen).
3. Manual release checklist on real devices (docs/TESTING_STRATEGY.md), especially GNOME/KDE Wayland — user will run it.
4. External penetration test before GA.

## Known gaps
- Windows secure-desktop agent compiled (windows-gnu clippy) but never run on Windows.
- X11 capture uses GetImage (no MIT-SHM).
- Wayland portal path compiled but untested (no portal in container).
- Windows installers not Authenticode-signed (user chose to skip for now).
- Auto-update cannot reach a private repo's releases: make the repo public or host releases elsewhere.
- GitHub Action refs use major tags, not commit SHAs.
