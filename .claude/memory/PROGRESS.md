# Progress

Last updated: 2026-12-22 (session 5: new design, approved)

## State
- v1.0.0: the user said it was released, but on 2026-12-10 GitHub still showed v1.0.0, v1.1.0 and v1.2.0 as drafts (no tags). Drafts built from branch `ccr-bd8d6ff8-74hs3e`: 1.1.0 and 1.2.0 (2026-12-05, CI green on every platform incl. iOS). App version in the files is 1.3.2: its draft was built on 2026-12-11 from `32d6941` (Release run 48731088309, 12 assets; CI green on every job there). The 1.3.1 draft was built and tested by the user on 2026-12-10. The 1.3.0 draft was built on 2026-12-10 (Windows installers grew by 1–2 MB: the service now carries networking). Signing secrets are in GitHub (updater key, Android keystore).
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

Session 5 (2026-12-22), new design, **design only: the user asked for no app code changes**:
- The user wanted a new design: minimal, driven by real data, few borders, not AI-looking, native feel (Mac, Windows and Linux only as a reference, one design for all), a calm running session with several people in the list instead of the title bar, and any company's brand with small changes.
- Result: 70 screens for desktop, session window, tray, Android (also held sideways) and iPhone, in light and dark, with a brand page and five invented example companies. Canvas: https://claude.ai/artifact/A7Cy9K2wfadQcSEtgsmV6y (private to the user). Source, checks and the instruction for agents: `docs/design/` (start with `DESIGN.md`; `check/all.sh` runs every check).
- The user **approved the design on 2026-12-22, but does not want it built yet**. CI was green on every platform for its commit. When the user asks for it: take the design into the apps in the order of DESIGN.md section 9 (brand file and colour roles in the core first, as ADR-012 says). That section also lists what the core still lacks for it.

## Done
- Rust workspace: domain, protocol, security, transport, application, storage, discovery, media, platform, ffi + desktop backend. 198 tests (plus 6 ignored ones that need X11, GNOME or internet), clippy clean (Linux + `x86_64-pc-windows-gnu`), `cargo deny check` green.
- Desktop (Tauri 2 + React 19): tray, consent dialog, live banner, sessions, trusted devices, activity log, settings, signed updater (public key set), About credits Cisco.
- Codec: Cisco OpenH264 downloaded on first use and hash-checked (`cdrp-media::CodecLibrary`); tests use the `test-codec` feature. Real download verified (`cargo test -p cdrp-media -- --ignored`).
- Windows secure desktop: `CrossDeskService` (LocalSystem) + SYSTEM agent over a named pipe (ADR-011). Agent serves only programs installed next to it; app checks the pipe server is LocalSystem. NSIS + MSI register the service.
- Transport: explicit dual-stack sockets (Windows IPv6 sockets are v6-only by default).
- Android (Compose): viewer + MediaProjection host. Builds locally (debug + signed release), detekt/ktlint/unit tests pass. compileSdk 37.2, JDK 21.
- iOS (SwiftUI): viewer only, NWBrowser discovery. Builds and tests on the CI macOS runner.
- Security review: pending sign-ins capped (8), one consent prompt at a time, declines throttled, typed text hidden from Debug. cargo-fuzz targets in `fuzz/` (about 20 M runs, no crashes), weekly fuzz workflow (it never built in CI until the 2026-12-22 fix, see Session 4).
- CI/CD: `ci.yml` (all platforms, cargo-deny, pnpm audit, gitleaks, SonarQube Cloud when SONAR_TOKEN set, Scenarios job in a headless GNOME), `release.yml` (tag push or Actions tab → draft release), `fuzz.yml`, Dependabot. `scripts/ci-step.sh` turns failures into readable check annotations.
- Docs: `docs/` (architecture, CDRP spec, security, threat model, standards, contributing, testing, quality gates, dependency policy, release, DoD, ADR-001..013), README, LICENSE.

## Next
1. User tests the 1.3.2 draft (built 2026-12-11) for round 3 (docs/TESTING_STRATEGY.md, "Windows and Android hosts" and the Ubuntu list): cancel at "Allow?" on Windows and Android hosts (in 1.3.1 it closed the prompt only on Linux; fixed in the core, never run on real Windows or Android), cancel during GNOME's dialog, password connect several times in a row, cancel then reconnect at once (one session only). The Ubuntu host scenarios also run in the Scenarios CI job. A prompt that stays open after the viewer app was swiped away or lost its network is the 30 s idle timeout, not a bug.
2. Eight Dependabot PRs target the work branch (#18 gitleaks-action 3, #19 setup-node 7, #22 if-addrs 0.16, #23 sonarqube-scan-action 9, #24 ktlint plugin 15, #25 Gradle wrapper 9.9.4, #26 Rust group, #27 desktop web group): all mergeable; CI green on all but #19, whose only failure was the iOS runner without simulators (re-run requested 2026-12-22). Merging is the user's call; #22 and #26 both change `Cargo.lock`, so Dependabot rebases the second.
3. Tested and working (user, 2026-12-10): lock screen + UAC prompt (1.3.0), connect before sign-in (1.3.0), uninstall tick box on Windows and `apt purge cross-desk` (1.3.1).
4. Bring the code into `main` and switch releases on (ask before pushing to `main`).
5. SonarQube: user runs self-hosted Community Build 26.12; CI is written for SonarQube Cloud (`sonar.organization`, no `SONAR_HOST_URL`). Adapt only if the user wants it.
6. Google Play prep (docs/RELEASE_PROCESS.md): disclosure dialog, declarations, privacy policy.
7. ADR-012 is a document only; not implemented.

Skipped by the user for now (2026-12-10): iOS TestFlight (no Apple Developer account), external penetration test, lawyer review of LICENSE.

Session 4 (2026-12-10):
- User confirmed: 1.2.0 tested and works on Windows 10 + Android; Wayland works. The repo is made public only while CI runs.
- Work branch is now `claude/youthful-heisenberg-4i8do9` (the old work branch merged into it; it also contains the empty `main` commit).
- Lock screen showed no picture: the app verified the agent with OpenProcess on the SYSTEM process, which a normal user is denied, so every agent request failed silently. Now the agent sets SYSTEM as the pipe owner (`O:SY`) and the app checks the owner (`token::owner_is_local_system`). Agent failures are logged as warnings. Folder check ignores letter case.
- Leftover session (Android → Ubuntu): a cancelled connect kept running; when it failed later it reset the screen of the newer live session without ending it, so the session stayed alive with no window and a reconnect made a second one. Android `ViewerViewModel` and iOS `AppModel` now number each attempt and ignore answers and events from older ones; a new connect ends the previous session. Not built locally (no Android SDK or Xcode in the container): check CI. Desktop was not affected (one window per session). (Replaced in round 3: the rule now lives in `cdrp-ffi` `Viewing`.)
- Connecting before sign-in on Windows (ADR-013): new crate `crates/crossdesk-service` (service, agent and `--sign-in-host` in one program; moved out of `cdrp-platform`). Setting `sign_in_access` (off by default), switch in desktop Settings (Windows only). The app sends copies of settings, device key and trusted devices to the agent (`AgentRequest::SignInAccess`), which stores them in the SYSTEM profile. The service starts the host while nobody is signed in; it exits at sign-in. Installers add a firewall rule for the service. Password/trusted devices only; no clipboard or files.
- 1.3.0 tested by the user (2026-12-10): lock screen + UAC prompt worked; connect before sign-in worked; cancel-then-reconnect worked except a stale "Allow" question (see round 2).
- Session 4, round 2 (after the user's 1.3.0 test):
  - Viewer Cancel now closes the connection: `ViewerService::connect(.., &CancellationToken)`, FFI `ConnectAttempt` (Android/iOS cancel it in `disconnect()`; removed in round 3), desktop cancels when the session window closes (`SessionWindows::start_connecting`).
  - Host opens the screen (`open_screen`) before registering/announcing the session, racing `connection.closed()`; `VideoSourceFactory::create(&CancellationToken)`; Wayland portal closed its session when cancelled (that left GNOME's dialog open; round 3 closes the portal request instead); the shared `PortalHub` no longer opens a dialog for a viewer who already left. Refusing the screen reads as `ConsentDenied` on the viewer (Goodbye before SessionStarted).
  - Host Allow prompt closes when its request ends: desktop event `consent-closed` (React dropped its own 55 s timer); FFI `ConsentHandler::dismiss(id)`, `FfiConsentRequest.id`; Android `ConsentBroker` also clears its notification.
  - Viewer waits 30 s for `SessionStarted` again (user's choice; the host now closes its dialogs when the viewer gives up).
  - Uninstall: NSIS POSTUNINSTALL removes the service's SYSTEM-profile folder always and `%APPDATA%\CrossDesk` when "Delete the application data" is ticked (Tauri's own tick box only removed `com.crossdesk.desktop`); MSI removes the service folder always and user data with `DELETEAPPDATA=1`; deb postrm purge removes every user's CrossDesk data; Android backup/transfer rules exclude all domains. Debian package name is `cross-desk`.
- Session 4, round 3 (after the user's 1.3.1 test; user rules: test every scenario in the container before delivering, business logic common in the core, platform code thin, no quick fixes; code review at the end):
  - Root causes found with a real headless GNOME 46 (same as the user's Ubuntu 24.04), reproduced with the 1.3.1 code first:
    - GNOME's "Remote Desktop" dialog belongs to the portal *Request*: `Session.Close` leaves it on screen, `Request.Close` closes it. ashpd hides the request token and returns only after the answer, so `portal.rs::start` makes the `Start` call itself with its own token and closes that request on cancel.
    - ashpd keeps one process-wide D-Bus connection that dies with the runtime that opened it. The adapter made a runtime per portal session, so after the first session ended every later portal request hung (the user's "password connect not working / HostDisconnected"). All portal work now runs on one long-lived runtime (`portal_runtime`).
  - Core: `ConsentPrompt::dismiss(id)` (the application calls it when the viewer leaves or the consent times out; `ConsentRequest.id` made in the core) replaced the drop guards in the desktop and FFI adapters. `ViewerService::connect` never returns a session for a cancelled attempt. New `CloseReason::ScreenUnavailable` (wire value 11; old apps read it as host disconnected); rejections read `CloseReason::describe` text instead of `HostDisconnected`.
  - Phones: one connection at a time lives in `cdrp-ffi` (`Viewing`): `connect` ends the one before, `CrossDeskCore::disconnect` ends the attempt or the session, a stopped attempt's listener hears nothing, `FfiError::Cancelled` for replaced/stopped attempts. Android `ViewerViewModel` and iOS `AppModel` lost their attempt counters (UI only). `ConnectAttempt` and `RemoteSession.disconnect` were removed from the FFI.
  - Test rig: `scripts/headless-gnome.sh` (GNOME Shell headless + PipeWire + portals + accessibility bus), `scripts/portal-dialog.py` and `scripts/crossdesk-ui.py` (read and press dialogs via AT-SPI), `crates/cdrp-platform/tests/wayland_portal.rs` (4 ignored tests), `crates/cdrp-ffi/examples/phone.rs` (phone-like viewer), `scripts/desktop-host-scenarios.sh` (6 scenarios against the real desktop app). New CI job "Scenarios (headless GNOME)" runs both. FFI scenario tests cover phone→phone, desktop→phone and replacing an attempt.
  - Code review (xhigh, 7 findings, all fixed): Android dismiss-before-ask race (`ConsentBroker.dismissedEarly`); React queue removed requests by position (now by id); desktop cancel token registered after awaits (`start_connecting` before `connect_to`); app bind racing the exiting sign-in host at Windows sign-in (startup retries 5 × 1 s); no audit when a login's screen was not shared (`AuditEvent::ScreenNotShared`); MAX_SESSIONS re-checked before registering; FFI `connect` checks the thread before ending the current session.
  - First CI run of round 3 failed: the X11 step's `-- --ignored` also ran the Wayland tests (now `--lib`), and iOS `readableMessage` missed `FfiError.Cancelled` (fixed).
  - A 1-in-10 scenario flake was the test phone quitting right after Cancel, before quinn sent the QUIC close (the host then waits for the 30 s idle timeout). `examples/phone.rs` now stays open until its input closes, as the apps do; 30/30 loop rounds and 3 full runs passed afterwards.
- 2026-12-22: the weekly Fuzz workflow failed on 2026-12-14 and 2026-12-21 before fuzzing anything: install-action has no `cargo-fuzz` and falls back to cargo-binstall, which installs the musl build; that cargo-fuzz builds for musl by default, and the sanitizers refuse musl's static libc. Reproduced here with a musl-built cargo-fuzz 0.13.2, then fixed with `--target x86_64-unknown-linux-gnu` (all three targets fuzzed, no crashes). `fuzz/Cargo.lock` still had our crates at 1.0.0 (separate workspace); RELEASE_PROCESS now refreshes it. First CI proof: the next weekly run (Monday) or a manual start of Fuzz in the Actions tab.
- Dependency audit: serde_json 1.0.157 and serde 1.0.230 (three RUSTSEC advisories, yanked serde).
- Android viewer → Ubuntu Wayland stuck at "Connecting" once: the viewer waited 30 s for `SessionStarted`, but the host opens capture first and GNOME's share dialog can take longer the first time. The viewer waited 150 s for a while (`SESSION_START_TIMEOUT`); back to 30 s in round 2 at the user's request.

## Known gaps
- Internet use: no rendezvous/relay yet (YAGNI in blueprint). Device ID only resolves LAN-discovered or saved devices. ADR-012 (uncommitted, 2026-12-05): keep native UIs, move text/logic/tokens into the core.
- Windows secure desktop: lock screen and UAC prompt work (user test of 1.3.0). Ctrl+Alt+Del cannot be sent (needs SendSAS).
- Connecting before sign-in exists only on Windows (works, user test of 1.3.0). Signing in ends the session (the viewer reconnects to the user's app).
- Wayland portal tested on GNOME only (headless GNOME 46 in CI, the user's Ubuntu 24.04); KDE Plasma's portal is untested.
- A viewer that disappears without closing (app killed, network lost) keeps the host's prompt or GNOME dialog open until the 30 s QUIC idle timeout.
- Kotlin and Swift changes are compiled first by CI: this session's container had no Android SDK and no Xcode.
- Auto-update and attestations do not work while the repo is private (make it public or host releases elsewhere).
- Windows installers not Authenticode-signed (user chose to skip for now).
- X11 capture uses GetImage (no MIT-SHM).
- GitHub Action refs use major tags, not commit SHAs.
