# Threat model

Method: STRIDE per trust boundary. Scope: CrossDesk 1.x on a local network.

## Assets

Screen contents, what the device plays (with it the voices of others in a call), keyboard and mouse control, clipboard text, transferred files, device private keys, unattended password verifier, trust store, audit log.

## Trust boundaries

1. Network between viewer and host (untrusted LAN).
2. Host process and the person sitting at the host.
3. App process and other local users or apps.
4. Update and release pipeline.

## Threats and mitigations

| STRIDE | Threat | Mitigation | Residual risk |
| --- | --- | --- | --- |
| Spoofing | Attacker pretends to be a trusted viewer | mTLS proves key possession; trust keyed by key fingerprint | Stolen private key from the viewer's disk |
| Spoofing | Attacker pretends to be a saved host | Viewer pins the saved fingerprint and refuses a different key | First connection is trust-on-first-use; attended mode uses the 6-digit code |
| Spoofing | Machine in the middle during first contact | SAS code from the TLS exporter, PAKE bound to the TLS exporter | Person ignores a code mismatch |
| Spoofing | A changed brand folder, or another one through `CROSSDESK_BRAND`, gives the app a false name or logo | The folder needs administrator rights on a computer and is part of the app on a phone; the brand file is checked, and its logo is read as shapes, never as a web page (ADR-015) | Whoever sets `CROSSDESK_BRAND` for the app can already start any program as that user |
| Tampering | Modified frames, input or files in transit | TLS 1.3 AEAD; files verified with SHA-256 | — |
| Tampering | On an Android phone, another app lies over the question "wants to connect" and hides who asks, or gets the finger to land on "Allow" | While the question is open, touches that Android marks as covered do nothing and the question says why. From Android 12 on, Android also hides the windows of other apps for that time | An app that the person let into Android's Accessibility settings is trusted by Android: it can read the question and press "Allow" by itself |
| Tampering | Malicious update | Signed updater packages; signing key only in CI secrets | Compromised CI secrets |
| Repudiation | Viewer denies having connected | Audit log of sessions, auth failures, revocations, transfers | Local admin can edit the log |
| Information disclosure | Offline password guessing from traffic | SPAKE2 reveals nothing testable offline | — |
| Information disclosure | Secrets in logs or crash reports | Redacted `Debug`, review rule, no secrets in `tracing` fields | Developer mistakes; covered by review checklist |
| Information disclosure | Clipboard or files leaking without consent | Separate permission bits, host switches, per-session toggles | — |
| Information disclosure | A changed program on the other side fetches copied files that nobody pasted | Only files copied during the session are offered, to sides with the control, clipboard and file permissions; the viewer offers them only to the window that the person goes into; the controlled computer writes into its activity log what was read | Whoever has these permissions can read what is copied, as with text. The visitor's computer keeps no log of files that left it |
| Information disclosure | Somebody hears more than the person agreed to: a room through the microphone, or a call | Its own permission bit, shown when somebody asks, in the notice and on the page of the visitor; a host switch; only the output is recorded, never an input, and the adapter checks what the system gave it; off at first on an Android phone; no permission for devices and passwords from before 1.5.0 | What a call plays is heard too. Muting the device does not stop it, and the settings say so |
| Information disclosure | Silent observation | Everybody who is connected is shown all the time: on a computer at the top of the list, with an amber tray icon and a notification; on Android with a line on every page and a lasting notification. A brand cannot change this | Host user not looking at the screen |
| Denial of service | Password brute force | Per-IP throttle with exponential lockout | Many source IPs on the same LAN |
| Denial of service | Flood of consent prompts or half-open sign-ins | One prompt at a time, declines throttled, max 8 pending sign-ins, max 32 handshakes side by side with 10 s each | A LAN attacker can keep the host busy; the host can stop sharing |
| Elevation of privilege | A remote attacker sends malformed data to the Windows sign-in screen host, which runs as SYSTEM | Off by default; runs only while nobody is signed in; memory-safe, fuzzed parsers; password attempts throttled; no clipboard, file transfer or sound (ADR-013) | A flaw in the QUIC, TLS or codec libraries would run as SYSTEM |
| Elevation of privilege | Local malware uses the Windows SYSTEM agent to click UAC "Yes" | Agent serves only programs installed next to it in Program Files; pipe ACL limits it to SYSTEM and the signed-in user | Malware already running as the user could inject code into the CrossDesk process |
| Elevation of privilege | A visitor uses a window of an administrator program that is open on a Windows host | Only with the permission to control, checked before every event; the person at the host sees who is connected and can end the session in one step (ADR-016) | Whoever is allowed to control the computer has the rights of the programs that are open on it |
| Denial of service | Oversized or malformed messages | Per-stream size caps, timeouts, protobuf validation | UDP flood at the network layer |
| Elevation of privilege | Viewer exceeds granted permissions | Host checks permissions on every message; permission changes apply instantly | — |
| Elevation of privilege | Path traversal through file names | Names sanitized, writes confined to the download folder via `.part` + rename. Lists of copied files carry no paths, and a list with a name such as `..` is refused | — |
| Tampering | A hostile computer offers copied files that do harm when they are pasted: names that mislead, links out of the folder, sizes that are not true, a paste that never ends | Names are cleaned, links cannot be expressed in a list, a file that ends early or too late fails, 30 s of silence end it, and the lines on the screen say from whom the files come | Whoever pastes a program and starts it trusts the other computer. Windows does not get the mark "from another computer" |
| Elevation of privilege | Webview script injection | Strict CSP, no remote content, typed commands with validated input | — |

## Out of scope for 1.x

Internet relay and NAT traversal (planned in [ADR-024](adr/ADR-024-connections-over-the-internet.md), nothing is built), enterprise directory integration, protection against a fully compromised host OS.
