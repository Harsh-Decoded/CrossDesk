# Progress

Last updated: 2026-12-10 (session 4)

## State
- v1.0.0: the user said it was released, but on 2026-12-10 GitHub still showed v1.0.0, v1.1.0 and v1.2.0 as drafts (no tags). Drafts built from branch `ccr-bd8d6ff8-74hs3e`: 1.1.0 and 1.2.0 (2026-12-05, CI green on every platform incl. iOS). App version in the files is 1.3.1 (bumped 2026-12-10 for round 2; draft not built yet). The 1.3.0 draft was built on 2026-12-10 (Windows installers grew by 1–2 MB: the service now carries networking). Signing secrets are in GitHub (updater key, Android keystore).
- Repository (2026-12-05): made **public** temporarily because Actions jobs were blocked by a GitHub billing/spending limit; the user may make it private again. `main` is one empty commit (2f13152, no shared history, user's request); all code is on the work branch (see Session 4). Since 2026-12-10 the default branch is that work branch (the user switched it), so Release shows in the Actions tab.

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
- Docs: `docs/` (architecture, CDRP spec, security, threat model, standards, contributing, testing, quality gates, dependency policy, release, DoD, ADR-001..013), README, LICENSE.

## Next
1. User starts Release 1.3.1 (Actions → Release → Run workflow, version `1.3.1`) and tests round 2 (see "Session 4, round 2" below): cancel during "Allow?" and during the GNOME dialog on every host, then reconnect with the password; uninstall on Windows (tick box) and `apt purge cross-desk`. Earlier list, for reference: lock screen and UAC prompt during a session, cancel-then-reconnect on Android, first connect to Ubuntu.
2. User tests connecting before sign-in on a real Windows PC (ADR-013, built in session 4, never run on Windows): install, set an unattended password, turn on Settings → "Let people connect before anyone signs in" and "Start CrossDesk when I sign in", sign out, connect from the phone. If it fails, ask for `service.log` (in the SYSTEM profile: `C:\Windows\System32\config\systemprofile\AppData\Roaming\CrossDesk\CrossDesk\data\sign-in\`, path not verified).
3. Bring the code into `main` and switch releases on (ask before pushing to `main`).
4. SonarQube: user runs self-hosted Community Build 26.12; CI is written for SonarQube Cloud (`sonar.organization`, no `SONAR_HOST_URL`). Adapt only if the user wants it.
5. Google Play prep (docs/RELEASE_PROCESS.md): disclosure dialog, declarations, privacy policy.
6. ADR-012 is a document only; not implemented.

Skipped by the user for now (2026-12-10): iOS TestFlight (no Apple Developer account), external penetration test, lawyer review of LICENSE.

Session 4 (2026-12-10):
- User confirmed: 1.2.0 tested and works on Windows 10 + Android; Wayland works. The repo is made public only while CI runs.
- Work branch is now `claude/youthful-heisenberg-4i8do9` (the old work branch merged into it; it also contains the empty `main` commit).
- Lock screen showed no picture: the app verified the agent with OpenProcess on the SYSTEM process, which a normal user is denied, so every agent request failed silently. Now the agent sets SYSTEM as the pipe owner (`O:SY`) and the app checks the owner (`token::owner_is_local_system`). Agent failures are logged as warnings. Folder check ignores letter case.
- Leftover session (Android → Ubuntu): a cancelled connect kept running; when it failed later it reset the screen of the newer live session without ending it, so the session stayed alive with no window and a reconnect made a second one. Android `ViewerViewModel` and iOS `AppModel` now number each attempt and ignore answers and events from older ones; a new connect ends the previous session. Not built locally (no Android SDK or Xcode in the container): check CI. Desktop was not affected (one window per session).
- Connecting before sign-in on Windows (ADR-013): new crate `crates/crossdesk-service` (service, agent and `--sign-in-host` in one program; moved out of `cdrp-platform`). Setting `sign_in_access` (off by default), switch in desktop Settings (Windows only). The app sends copies of settings, device key and trusted devices to the agent (`AgentRequest::SignInAccess`), which stores them in the SYSTEM profile. The service starts the host while nobody is signed in; it exits at sign-in. Installers add a firewall rule for the service. Password/trusted devices only; no clipboard or files.
- 1.3.0 tested by the user (2026-12-10): lock screen + UAC prompt worked; connect before sign-in worked; cancel-then-reconnect worked except a stale "Allow" question (see round 2).
- Session 4, round 2 (after the user's 1.3.0 test):
  - Viewer Cancel now closes the connection: `ViewerService::connect(.., &CancellationToken)`, FFI `ConnectAttempt` (Android/iOS cancel it in `disconnect()`), desktop cancels when the session window closes (`SessionWindows::start_connecting`).
  - Host opens the screen (`open_screen`) before registering/announcing the session, racing `connection.closed()`; `VideoSourceFactory::create(&CancellationToken)`; Wayland portal closes its session (dismisses GNOME's dialog) when cancelled; the shared `PortalHub` no longer opens a dialog for a viewer who already left. Refusing the screen reads as `ConsentDenied` on the viewer (Goodbye before SessionStarted).
  - Host Allow prompt closes when its request ends: desktop event `consent-closed` (React dropped its own 55 s timer); FFI `ConsentHandler::dismiss(id)`, `FfiConsentRequest.id`; Android `ConsentBroker` also clears its notification.
  - Viewer waits 30 s for `SessionStarted` again (user's choice; the host now closes its dialogs when the viewer gives up).
  - Uninstall: NSIS POSTUNINSTALL removes the service's SYSTEM-profile folder always and `%APPDATA%\CrossDesk` when "Delete the application data" is ticked (Tauri's own tick box only removed `com.crossdesk.desktop`); MSI removes the service folder always and user data with `DELETEAPPDATA=1`; deb postrm purge removes every user's CrossDesk data; Android backup/transfer rules exclude all domains. Debian package name is `cross-desk`.
- Dependency audit: serde_json 1.0.157 and serde 1.0.230 (three RUSTSEC advisories, yanked serde).
- Android viewer → Ubuntu Wayland stuck at "Connecting" once: the viewer waited 30 s for `SessionStarted`, but the host opens capture first and GNOME's share dialog can take longer the first time. Viewer now waits 150 s (`SESSION_START_TIMEOUT`).

## Known gaps
- Internet use: no rendezvous/relay yet (YAGNI in blueprint). Device ID only resolves LAN-discovered or saved devices. ADR-012 (uncommitted, 2026-12-05): keep native UIs, move text/logic/tokens into the core.
- Windows secure-desktop agent: first real test (1.2.0) failed on the lock screen; fix untested on real Windows. Ctrl+Alt+Del cannot be sent (needs SendSAS).
- Connecting before sign-in exists only on Windows and is untested on real hardware. Signing in ends the session (the viewer reconnects to the user's app).
- The host shows "session started" before its screen capture is open.
- Wayland portal path untested (no portal in container).
- Auto-update and attestations do not work while the repo is private (make it public or host releases elsewhere).
- Windows installers not Authenticode-signed (user chose to skip for now).
- X11 capture uses GetImage (no MIT-SHM).
- GitHub Action refs use major tags, not commit SHAs.
