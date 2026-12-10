# Testing strategy

## Pyramid

| Level | What | Where | Runs in CI |
| --- | --- | --- | --- |
| Unit | Domain rules, framing, crypto helpers, key maps, geometry, UI helpers | `#[cfg(test)]` modules, `*.test.ts`, `ViewerLogicTest.kt`, `ViewerLogicTests.swift` | Yes |
| Integration | Real QUIC sessions between two in-process peers: every auth method, permission changes, revocation, throttling, host pinning, clipboard and files | `crates/cdrp-application/tests/session_flow.rs`, `crates/cdrp-ffi/tests/ffi_flow.rs` | Yes |
| Adapter | X11 capture and input under Xvfb | `cdrp-platform` ignored tests (`xvfb-run cargo test -- --ignored`) | Yes |
| Fuzz | Wire decoding, untrusted text, SPAKE2 peer messages | `fuzz/` (cargo-fuzz, nightly) | Weekly, 10 min per target |
| Network (opt-in) | Real download and use of Cisco's OpenH264 | `cargo test -p cdrp-media -- --ignored` | No (needs internet) |
| Agent protocol | Messages between the app and the Windows SYSTEM agent | `cdrp-platform` unit tests | Yes |
| UI | React screens against the mock backend | `apps/desktop/src/**/*.test.tsx` | Yes |
| End-to-end manual | Real devices, see checklist below | — | Before each release |

## Rules

- Every bug fix starts with a failing test.
- Security rules get negative tests (wrong password, revoked device, missing permission, oversized message).
- Tests do not depend on timing where avoidable; when they must, they use generous timeouts.
- Coverage target: 80 % of new code (Sonar quality gate). Domain and security crates aim for 90 %.

## Release checklist (manual)

Run on real machines with the release build.

**Windows 10 and 11**
- [ ] Attended connect from Linux, Android and iOS; codes match on both screens
- [ ] Unattended password; wrong password three times triggers lockout
- [ ] Mouse, keyboard (including Ctrl+Alt+arrow keys), clipboard both ways, file both ways
- [ ] Multiple monitors, switch monitor, DPI 150 %
- [ ] Revoke a trusted device during a session: session ends, next attempt refused
- [ ] `CrossDeskService` is installed and running after install (Services app), removed after uninstall
- [ ] During a session, trigger a UAC prompt on the host: the viewer sees it and can click **Yes**
- [ ] Lock the host (Win+L): the viewer sees the lock screen and can sign in
- [ ] Settings → "Let people connect before anyone signs in" on, with an unattended password and "Start CrossDesk when I sign in": sign out, connect with the password, see the sign-in screen and sign in; the session ends and a new connection reaches the desktop
- [ ] Same after a restart of the PC, before anyone signs in
- [ ] With that switch off, nothing answers while nobody is signed in
- [ ] At the sign-in screen an attended request (no password, device not trusted) is refused; a removed trusted device is refused
- [ ] First host start downloads the Cisco codec; Settings → About credits Cisco

**Ubuntu 24.04 — GNOME Wayland and KDE Plasma Wayland**
- [ ] First host start shows the portal dialog for screen and input; choosing "remember" skips it on the next start
- [ ] Capture follows the chosen monitor; cursor visible
- [ ] Remote input through the RemoteDesktop portal: typing, clicks, scrolling
- [ ] Clipboard with a Wayland-native app and with an XWayland app
- [ ] Revoking the permission in system settings makes the next host start ask again

**Ubuntu 24.04 — X11 session**
- [ ] Capture and XTEST input

**Android 10 and 15**
- [ ] Share screen: consent dialog, live banner, notification names the viewer
- [ ] Accessibility input: tap, long press, drag, typing
- [ ] Viewer: hardware decode, gestures, soft and hardware keyboard

**iOS 16 and latest**
- [ ] Local network permission prompt, Bonjour discovery
- [ ] Viewer: video, gestures, keyboard, iPad hardware keyboard

**Network**
- [ ] Wi-Fi to Ethernet, 5 % packet loss (`tc netem`): video recovers with a keyframe
