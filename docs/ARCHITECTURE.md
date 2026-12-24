# Architecture

CrossDesk is one Rust core shared by every app, plus thin native shells and operating-system adapters.

```
 apps/desktop (Tauri + React)   apps/android (Compose)   apps/ios (SwiftUI)
          │  Tauri commands            │  UniFFI (Kotlin)      │  UniFFI (Swift)
          ▼                            ▼                       ▼
 ┌──────────────────────────────────────────────────────────────────────┐
 │ cdrp-ffi (phones only: the same App, spoken through UniFFI)          │
 │ cdrp-app          ── App: settings, devices, connecting, sharing     │
 │ cdrp-presentation ── pure: brand, colours, words, what a screen says │
 │ cdrp-application  ── use cases: HostService, ViewerService          │
 │        │ talks only through port traits (ports/*.rs)                │
 │ cdrp-domain       ── pure rules: ids, permissions, session, input    │
 └──────────────────────────────────────────────────────────────────────┘
          ▲ implemented by adapters
 cdrp-transport (QUIC/mTLS)  cdrp-security (identity, Argon2id, SPAKE2, SAS)
 cdrp-protocol (protobuf + framing)  cdrp-storage (JSON files, audit log)
 cdrp-discovery (mDNS)  cdrp-media (Cisco OpenH264)  cdrp-platform (capture, input, clipboard,
                                                   sound, Windows SYSTEM service + agent)
```

## Layers

| Layer | Crate | Rule |
| --- | --- | --- |
| Domain | `cdrp-domain` | No I/O, no async, no external services. Validates every value it creates. |
| Application | `cdrp-application` | Orchestrates sessions. Depends on the domain and on port traits only. |
| Adapters | `cdrp-transport`, `cdrp-security`, `cdrp-storage`, `cdrp-discovery`, `cdrp-media`, `cdrp-platform` | Implement ports. Know about libraries and the OS. |
| Presentation | `cdrp-presentation` | Pure. Turns facts into what a screen shows: words, times, colours, lists, notices (ADR-015). |
| App | `cdrp-app` | What every app needs above the use cases: one `App` that gives the screens one `Overview`. |
| Composition roots | `apps/desktop/src-tauri`, `cdrp-ffi`, `crossdesk-service` | Build the adapters of one system and hand them over. |
| UI | React, Compose, SwiftUI | Draw the `Overview` and forward what the person does. No business rules. Rules, messages and shared words come from the core; only headings, labels and short texts of a page are written here. |

## Ports

| Port | Purpose | Adapters |
| --- | --- | --- |
| `Dialer`, `Listener`, `PeerConnection` | QUIC connections with a verified peer key | `cdrp-transport` |
| `VideoSourceFactory`, `VideoSource` | Encoded frames of one monitor | Capture + Cisco OpenH264, fetched by the installer or on first use (desktop), MediaProjection + MediaCodec (Android) |
| `InputInjector` | Inject mouse, keys and text | SendInput, XTEST, RemoteDesktop portal, Android accessibility |
| `ClipboardPort` | Read and write clipboard text | arboard, Android and iOS bridges |
| `FileClipboardPort` | Notice copied files, and offer the files of the other side to the programs here (ADR-020) | OLE clipboard (Windows), own X11 selection and FUSE folder (Linux). On a phone, buttons in the app take its place (`cdrp-app::phone`, ADR-022) |
| `LocalFilesPort` | List and read the files that were copied here | `LocalFiles` |
| `SoundRecorder` | What the device plays, never a microphone | PipeWire, WASAPI loopback, AudioPlaybackCapture (Android, through `SoundSource` in `cdrp-ffi`) |
| `SoundPlayer` | Play the sound of another device on the standard output | PipeWire, WASAPI, AudioTrack and AudioQueue (Android and iOS, through `SoundOutput` in `cdrp-ffi`) |
| `TrustStore` | Enrolled devices and their permissions | `JsonTrustStore` |
| `DownloadStore` | Where received files are written | `FolderDownloadStore`; on Android the list of downloads, through `PhoneDownloads` in `cdrp-ffi` |
| `AuditLog` | Security events | `JsonlAuditLog` |
| `ConsentPrompt` | Ask the person at the host; `dismiss` closes the question when the core stops waiting | Desktop dialog, Android dialog |
| `HostObserver`, `ViewerObserver`, `VideoSink` | Push events and frames | `cdrp-app`, which tells the apps through `AppListener`, `HostScreen` and `SessionScreen` |

## Session flow

1. The viewer dials the host over QUIC. Both sides present self-signed Ed25519 certificates; the fingerprint of the public key is the device identity.
2. The viewer opens the control stream and sends `Hello`. The host decides how to authenticate: trusted device, password (SPAKE2) or attended consent.
3. On success the host sends `AuthResult`, opens the screen (racing the viewer leaving), then sends `SessionStarted` with the granted `PermissionSet` and announces the session.
   A viewer that gives up closes the connection. The core then dismisses the consent question and cancels the screen opening, and the platform withdraws its own dialog (on Wayland the portal request). Nothing is left for the person at the host to answer.
4. The host opens the video stream. The viewer opens the input stream. Either side opens file streams.
   With the permission to hear, the viewer asks for sound and the host opens a sound stream (ADR-021).
5. Every host handler checks the session's live `PermissionSet` before it acts. Permissions can change mid-session.
6. The host shows every connected person all the time (list, amber tray icon with the number, Android notice) and can end any session in one step.

## Platform matrix

| Platform | Host | Viewer | Capture | Input |
| --- | --- | --- | --- | --- |
| Windows 10 1903+ | Yes | Yes | Windows Graphics Capture, GDI if it fails; GDI through the SYSTEM agent on the secure desktop; the sign-in screen host while nobody is signed in (ADR-013) | SendInput in the SYSTEM agent, which reaches every window (ADR-016); in the app itself if the service does not run |
| Ubuntu 24.04+ X11 | Yes | Yes | X11 GetImage | XTEST |
| Ubuntu 24.04+ Wayland | Yes | Yes | ScreenCast portal + PipeWire | RemoteDesktop portal |
| Android 10+ | Yes | Yes | MediaProjection + MediaCodec | Accessibility service |
| iOS 16+ | No (Apple does not allow it) | Yes | — | — |

## Threading

- One Tokio runtime per process. Blocking OS calls (capture start, portal dialogs, consent on mobile) run in `spawn_blocking`.
- Exception: the Wayland portal adapter keeps its own runtime for the life of the process. ashpd shares one D-Bus connection across the process, and that connection works only while the runtime that opened it runs.
- Phones keep one connection at a time. The rule lives in `cdrp-ffi` (`viewer.rs`): a new connection or `disconnect` ends the one before, and its screen hears nothing more. On the desktop each session window owns its connection and cancels it when closed.
- All viewers of a shared Wayland screen use one PipeWire stream (`linux/pipewire_capture.rs`), because the desktop tells the shape of the mouse pointer only once. Every stream has a PipeWire connection of its own. As long as nobody hides the pointer, the desktop draws it. After that the desktop tells it apart from the picture, and each viewer's thread draws it into its own copy, or leaves it out (ADR-018).
- Up to four people see one Android phone. The phone captures and encodes its screen once, and `cdrp-ffi` (`shared_screen.rs`) hands every frame to each of them.
- A device records its sound once, on one blocking thread, for everybody who listens (`host/recording.rs`). It goes on for half a second after the last listener left. Each viewer plays on a blocking thread that runs only while there is something to hear. The callbacks of the sound card take their data from `SoundBuffer`, which never waits for the network. On phones there are no such callbacks: the recording thread asks the app for what came since the last time, and the playing thread hands it 10 ms after 10 ms and waits until there is room (`cdrp-ffi/src/sound.rs`, ADR-023).
- Capture and encoding run on a dedicated thread per session that keeps only the newest frame, so a slow network gets fewer frames. The ones that are already encoded wait in the QUIC stream (up to 1.25 MB) and come late (ADR-019).
