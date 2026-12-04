# Testing strategy

## Pyramid

| Level | What | Where | Runs in CI |
| --- | --- | --- | --- |
| Unit | Domain rules, framing, crypto helpers, key maps, geometry, UI helpers | `#[cfg(test)]` modules, `*.test.ts`, `ViewerLogicTest.kt`, `ViewerLogicTests.swift` | Yes |
| Integration | Real QUIC sessions between two in-process peers: every auth method, permission changes, revocation, throttling, host pinning, clipboard and files | `crates/cdrp-application/tests/session_flow.rs`, `crates/cdrp-ffi/tests/ffi_flow.rs` | Yes |
| Adapter | X11 capture and input under Xvfb | `cdrp-platform` ignored tests (`xvfb-run cargo test -- --ignored`) | Yes |
| Fuzz | Wire decoding, untrusted text, SPAKE2 peer messages | `fuzz/` (cargo-fuzz, nightly) | Weekly, 10 min per target |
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
