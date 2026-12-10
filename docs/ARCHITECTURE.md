# Architecture

CrossDesk is one Rust core shared by every app, plus thin native shells and operating-system adapters.

```
 apps/desktop (Tauri + React)   apps/android (Compose)   apps/ios (SwiftUI)
          │  Tauri commands            │  UniFFI (Kotlin)      │  UniFFI (Swift)
          ▼                            ▼                       ▼
 ┌──────────────────────────────────────────────────────────────────────┐
 │ cdrp-ffi (mobile facade)                                             │
 │ cdrp-application  ── use cases: HostService, ViewerService          │
 │        │ talks only through port traits (ports/*.rs)                │
 │ cdrp-domain       ── pure rules: ids, permissions, session, input    │
 └──────────────────────────────────────────────────────────────────────┘
          ▲ implemented by adapters
 cdrp-transport (QUIC/mTLS)  cdrp-security (identity, Argon2id, SPAKE2, SAS)
 cdrp-protocol (protobuf + framing)  cdrp-storage (JSON files, audit log)
 cdrp-discovery (mDNS)  cdrp-media (Cisco OpenH264)  cdrp-platform (capture, input, clipboard,
                                                   Windows SYSTEM service + agent)
```

## Layers

| Layer | Crate | Rule |
| --- | --- | --- |
| Domain | `cdrp-domain` | No I/O, no async, no external services. Validates every value it creates. |
| Application | `cdrp-application` | Orchestrates sessions. Depends on the domain and on port traits only. |
| Adapters | `cdrp-transport`, `cdrp-security`, `cdrp-storage`, `cdrp-discovery`, `cdrp-media`, `cdrp-platform` | Implement ports. Know about libraries and the OS. |
| Composition roots | `apps/desktop/src-tauri`, `cdrp-ffi` | Build adapters and hand them to the services. |
| UI | React, Compose, SwiftUI | Show state and forward user actions. No business rules. |

## Ports

| Port | Purpose | Adapters |
| --- | --- | --- |
| `Dialer`, `Listener`, `PeerConnection` | QUIC connections with a verified peer key | `cdrp-transport` |
| `VideoSourceFactory`, `VideoSource` | Encoded frames of one monitor | Capture + Cisco OpenH264, fetched by the installer or on first use (desktop), MediaProjection + MediaCodec (Android) |
| `InputInjector` | Inject mouse, keys and text | SendInput, XTEST, RemoteDesktop portal, Android accessibility |
| `ClipboardPort` | Read and write clipboard text | arboard, Android and iOS bridges |
| `TrustStore` | Enrolled devices and their permissions | `JsonTrustStore` |
| `DownloadStore` | Where received files are written | `FolderDownloadStore` |
| `AuditLog` | Security events | `JsonlAuditLog` |
| `ConsentPrompt` | Ask the person at the host | Desktop dialog, Android dialog |
| `HostObserver`, `ViewerObserver`, `VideoSink` | Push events and frames to the UI | Tauri channels, UniFFI callbacks |

## Session flow

1. The viewer dials the host over QUIC. Both sides present self-signed Ed25519 certificates; the fingerprint of the public key is the device identity.
2. The viewer opens the control stream and sends `Hello`. The host decides how to authenticate: trusted device, password (SPAKE2) or attended consent.
3. On success the host sends `AuthResult`, opens the screen (racing the viewer leaving), then sends `SessionStarted` with the granted `PermissionSet` and announces the session.
4. The host opens the video stream. The viewer opens the input stream. Either side opens file streams.
5. Every host handler checks the session's live `PermissionSet` before it acts. Permissions can change mid-session.
6. The host UI shows every live session (amber banner, tray, Android notification) and can end any of them.

## Platform matrix

| Platform | Host | Viewer | Capture | Input |
| --- | --- | --- | --- | --- |
| Windows 10 1903+ | Yes | Yes | Windows Graphics Capture, GDI if it fails; GDI through the SYSTEM agent on the secure desktop; the sign-in screen host while nobody is signed in (ADR-013) | SendInput (agent on the secure desktop) |
| Ubuntu 24.04+ X11 | Yes | Yes | X11 GetImage | XTEST |
| Ubuntu 24.04+ Wayland | Yes | Yes | ScreenCast portal + PipeWire | RemoteDesktop portal |
| Android 10+ | Yes | Yes | MediaProjection + MediaCodec | Accessibility service |
| iOS 16+ | No (Apple does not allow it) | Yes | — | — |

## Threading

- One Tokio runtime per process. Blocking OS calls (capture start, portal dialogs, consent on mobile) run in `spawn_blocking`.
- Capture and encoding run on a dedicated thread per session that keeps only the newest frame, so slow networks drop frames instead of adding delay.
