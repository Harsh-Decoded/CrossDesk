# Progress

Last updated: 2026-12-05 (session 3)

## State
- v1.0.0 released (user confirmed). Drafts built from branch `ccr-bd8d6ff8-74hs3e`: 1.1.0 and 1.2.0 (2026-12-05, CI green on every platform incl. iOS). App version in the files is 1.2.0. Signing secrets are in GitHub (updater key, Android keystore).
- Repository (2026-12-05): made **public** temporarily because Actions jobs were blocked by a GitHub billing/spending limit; the user may make it private again. `main` is one empty commit (2f13152, no shared history, user's request); all code is on `ccr-bd8d6ff8-74hs3e` (and the older `claude/quirky-planck-0896kr`). Default branch is `main`, so Release is hidden in Actions until the default is switched to the work branch.

Work on branch `ccr-bd8d6ff8-74hs3e` since 1.0.0 (round 1–2 from the user's first real test, Windows 10 PC + Android phone):
- Host announces session end before capture cleanup (live banner stayed after disconnect).
- Android viewer: MediaCodec callback mode (black screen when the Windows screen was still), TextureView, Mouse/Touch input modes, pinch zoom, cursor follow, extra keys bar (sticky Ctrl/Alt/Shift/Win, F1–F12...), shortcuts menu, Backspace fix, bottom tabs (replaced in round 3), dark mode, connect by device ID, versionCode = GITHUB_RUN_NUMBER.
- Desktop: one window per session, own title bar + heartbeat watchdog (system title bar returns if the page hangs), icon toolbar (lucide-react) floating in full screen, light/dark/system theme, sidebar, connect by device ID, tray tooltip/menu with ID and all IPs, picture no longer overflows for tall screens.
- Installers fetch Cisco OpenH264 (`crossdesk-desktop --fetch-codec <dir>`; NSIS, MSI, deb postinst); app falls back to first-use download.
- iOS: same input modes, keys bar, toolbar, dark mode, Settings tab, device ID from Bonjour TXT `fp` (new FFI `device_id_for_fingerprint`). Only CI can build iOS.
- Round 3 (after testing 1.1.0), root causes fixed:
  - Black picture on a Windows 10 PC: WGC refused the border option. Only supported options are used now, GDI takes over if WGC fails (`FallbackCapture`), and a session whose video fails ends with a reason instead of staying black.
  - Stale desktop switch/banner: fields inside tagged serde enums were snake_case (`rename_all_fields`).
  - Clipboard sent while sharing was off (guard now remembers text copied while off); Android host hardcoded clipboard on (now `hostConfig()`).
  - Autostart: settings auto-save and show the real OS state and errors; a notification says CrossDesk started at sign-in.
  - Same pages everywhere: Home (this device + connect + recent 5), Devices (network, remembered, trusted), Activity (desktop + Android), Settings. Connect = optional password (password → password sign-in, else ask; trusted devices get in at once). Unattended access is a switch. One amber banner + Manage (per-person control/clipboard switches).
  - Phone hosts: viewers show Back/Home/Recent apps and phone actions (evdev 158/172/580/444/152/116/99); the Android host maps them to global actions.
  - Android session: safe-drawing insets (status bar shows while the keyboard is open; camera cutout), keyboard button follows the IME, clipboard switch, day/night window theme.
  - Readable reasons and activity records from the core (`CloseReason::describe`, `AuditRecord::title`); FFI `host_config`, `save_host_config`, `audit_log`.
  - Android code: `HostViewModel` (host settings, password, trusted, sessions, activity), screens `HomeScreen`, `DevicesScreen`, `ActivityScreen`, `SettingsScreen`, `PasswordDialog`, `HostUi` (banner, Manage sheet, consent), `session/PhoneNavBar`. iOS: `DevicesView`, `DeviceRow.swift`, phone nav bar in `SessionView`.
  - Manage list closes when everyone has left (desktop + Android), so it does not reopen for the next person.
  - Mobile apps do not ship OpenH264, so their About has no Cisco line (desktop keeps it).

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
1. User tests the 1.2.0 draft on Windows 10 + Android: picture from the PC on the phone, phone buttons from the PC, clipboard off, autostart, keyboard/status bar in the Android session. Then publish, and bring the code into `main` (push, after asking).
2. User fixes GitHub billing (CI will not run while the repo is private otherwise).
3. Test the Windows service on a real PC: UAC prompt and lock screen during a session.
4. User runs the Wayland checklist (GNOME + KDE) from docs/TESTING_STRATEGY.md.
5. iOS: archive in Xcode → TestFlight (needs Apple Developer account).
6. SonarQube Cloud account + SONAR_TOKEN.
7. External penetration test before general availability; lawyer reviews LICENSE.

## Known gaps
- Internet use: no rendezvous/relay yet (YAGNI in blueprint). Device ID only resolves LAN-discovered or saved devices. ADR-012 (uncommitted, 2026-12-05): keep native UIs, move text/logic/tokens into the core.
- Windows secure-desktop agent never run on real Windows.
- Wayland portal path untested (no portal in container).
- Auto-update and attestations do not work while the repo is private (make it public or host releases elsewhere).
- Windows installers not Authenticode-signed (user chose to skip for now).
- X11 capture uses GetImage (no MIT-SHM).
- GitHub Action refs use major tags, not commit SHAs.
