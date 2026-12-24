# Security policy

## Reporting a vulnerability

Report privately through GitHub: **Security → Report a vulnerability** on the repository. Do not open a public issue. Target: first answer within 3 working days, fix for critical issues within 14 days.

## Security requirements and how they are met

| # | Requirement | Implementation |
| --- | --- | --- |
| 1 | Device identity is cryptographically verifiable | Ed25519 key per device; mutual TLS 1.3 proves possession; identity = SHA-256 of the public key (`cdrp-security::identity`, `cdrp-transport::tls`). Saved hosts are pinned to their fingerprint. |
| 2 | Passwords are never stored in plaintext | The host stores only an Argon2id verifier (64 MiB, 3 passes). The password never crosses the network: SPAKE2 proves knowledge of it (`cdrp-security::password`, `pake`). |
| 3 | Session keys are unique | Every session is a new QUIC/TLS 1.3 handshake with ephemeral (EC)DHE, hybrid post-quantum where available. PAKE keys are bound to that handshake through a TLS exporter. |
| 4 | Every session has explicit authorization | One of: enrolled device, unattended password, or a person clicking Allow after comparing a 6-digit code. Nothing else opens a session (`host::admission`). |
| 5 | File transfers have independent permissions | `FileTransfer` is its own permission bit, plus a host-wide switch. Files that are sent land only in the download folder with sanitized names and SHA-256 checks. On an iPhone the Files app shows that folder, so settings and keys never lie in it. On Android it is Downloads, folder CrossDesk, which apps with access to all files can read. Files that are copied and pasted land where the person at that computer, or the one who controls it, pastes them, or in the download folder of a phone, and need the control, clipboard and file transfer permissions together (ADR-020, ADR-022). |
| 6 | Clipboard access is configurable | `Clipboard` permission bit, a host-wide switch and a per-session switch in the viewer. Text up to 1 MiB, and the names of copied files if files are allowed too. |
| 7 | Device revocation invalidates future sessions | Revoking removes the device from the trust store and closes its live sessions with `DEVICE_REVOKED`. A device that is signing in at that moment stays out, and so does whoever is signing in with a password that was changed or removed. |
| 8 | Remote sessions are visible to the host user | Desktop: "Connected now" at the top of the list, an amber tray icon with the number of people, and a notification. Android: a line at the bottom of every page and a lasting notification; while Android does not show notifications of the app, "Who can connect" says so. Every session can be ended from there in one step, whatever the viewer does or does not answer. A brand cannot change this (docs/design/DESIGN.md, section 2). |
| 9 | Updates are cryptographically signed | Tauri updater verifies a minisign signature against the public key compiled into the app; Android builds are signed with the release key; release artifacts carry build provenance once the repository is public. The downloaded Cisco codec is loaded only if its SHA-256 matches a known Cisco release. |
| 10 | No sensitive information in logs | Passwords, keys, PAKE material, clipboard text, file contents and sound are never logged. Secret types use `Zeroizing` and redact `Debug`. The audit log records only events, with the name, ID and address of the other device, how it got in, what it was allowed to do, also when that changes during a session, and sizes, never the names, of files. |
| 11 | Hearing a device needs its own permission | `Sound` permission bit, a host-wide switch and a per-session switch in the viewer. The host looks at the permission again for each packet, and throws away what still waits for the network when it is taken away. Only what the device plays is recorded, never a microphone or another input, also when the system offers one in its place. Devices and passwords that were allowed before 1.5.0 do not get the permission by themselves. On an Android phone "Share the sound" is off until the person switches it on and allows it in Android's question, and Android can take that back at any time (ADR-023). Nobody can hear the sign-in screen of Windows, nor another user of the same Windows computer after "Switch user". |

## Other controls

- Brute-force protection: per-IP throttle, 3 free attempts then exponential lockout up to 15 minutes. Declined or ignored consent requests count too.
- Flood protection: at most 32 devices may be in the TLS handshake at once, each for 10 seconds at most, 8 viewers may be signing in, and 4 sessions may run; only one consent prompt is shown at a time.
- Copied files (ADR-020): only what is copied during a session is offered. The viewer offers it only to the computer whose window the person goes into afterwards, and files that came from another device are never passed on. The other side gets names and sizes, never paths, and can ask only for entries of the list. Links are left out, and a file that was exchanged after copying is refused.
- A list of copied files from the other side is untrusted: its size, names and folders are checked before anything reaches the clipboard, and on Linux the folder that shows the files belongs to this user only and is read-only, without links, programs that gain rights, or devices.
- Names of devices and files lose hidden characters and marks that turn the direction of the text before anybody sees them (`cdrp-domain::names`), so a name cannot look empty or show `exe` as something else.
- Typed text and key codes are hidden from `Debug` output so they cannot reach logs by accident.
- Android: a password that a visitor types on the phone is kept in memory, because Android shows nothing but dots there. It is forgotten when another field gets the focus, when nobody may type any more and when the accessibility service stops. Android does not say that a field has lost the focus, so after a sign-in it can stay until then.
- Every host message handler checks the session's live permission set before acting.
- Android: while someone asks to connect, no other app can lie over the question. Touches on a covered question do nothing (`FLAG_WINDOW_IS_OBSCURED`, `FLAG_WINDOW_IS_PARTIALLY_OBSCURED`), and from Android 12 on the windows of other apps are hidden (`setHideOverlayWindows`). The keyboard, the bars of Android and screen readers go on working.
- All network input is size-limited per stream and validated before use; a malformed control message ends the session, malformed data on another stream ends that stream.
- `unsafe_code` is denied workspace-wide. The only exceptions are individual Windows API calls in `cdrp-platform`, each marked with `#[allow(unsafe_code)]` and a `SAFETY` comment. No `unwrap`/`expect` in production code.
- Data files are written atomically with owner-only permissions (0600 on Unix).
- Desktop webview runs with a strict Content Security Policy and only the commands it needs.

## Known limitations

- "Copied files are sent only when somebody pastes" is how CrossDesk behaves on both sides, not a protection. A changed program on the other side can fetch the files that were offered to it without a paste. What limits it: the three permissions, and only files copied during the session. The controlled computer writes into its activity log what left it. The visitor's computer keeps no such list: there, only the line of the running paste shows it.

- Windows: the secure desktop (UAC prompts, lock screen) is reached through a SYSTEM agent (ADR-011). The first test on a real PC found a bug on the lock screen; the fix has not been retested there yet.
- Windows: all remote input goes through that agent, so whoever may control the computer can also use windows of programs that run as administrator, such as Task Manager (ADR-016).
- Windows: connecting before anyone signs in is off by default. When the owner switches it on, a SYSTEM process accepts viewers while nobody is signed in, with the unattended password or a trusted device only, and without clipboard, file transfer or sound (ADR-013). It has not yet been run on a real Windows machine.
- A stolen host verifier allows impersonating a viewer to that host (inherent to balanced PAKE). Protect the data folder.
- An internal review and fuzzing (protocol decoding, untrusted text, SPAKE2 peer messages; about 20 million runs, no crashes) have been done. An independent penetration test is still required before general availability.
