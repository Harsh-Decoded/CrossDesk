# CrossDesk

See and control your own Windows, Linux and Android devices from any of them, or from an iPhone or iPad, over your local network. No accounts, no cloud.

- **Fast**: QUIC transport, hardware H.264 where available, input never waits behind video.
- **Private by design**: device keys instead of accounts, passwords never leave the device (SPAKE2), every session visible on the shared screen.
- **Everything included**: attended and unattended access, multiple monitors, clipboard, file transfer, trusted devices, audit log, signed updates.

| Platform | Share this device | Control others |
| --- | --- | --- |
| Windows 10 1903+ | Yes | Yes |
| Ubuntu 24.04+ (Wayland and X11) | Yes | Yes |
| Android 10+ | Yes | Yes |
| iOS / iPadOS 16+ | — | Yes |

## Install

Download the installer for your system from the repository's **Releases** page: `.msi` or `-setup.exe` for Windows, `.deb` or `.AppImage` for Ubuntu, `.apk` for Android. iPhone and iPad builds go through TestFlight. Releases are built by the Release workflow ([docs/RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md)).

## Repository

```
crates/            Rust core (domain, protocol, security, transport, sessions, adapters)
apps/desktop/      Windows and Linux app (Tauri 2 + React)
apps/android/      Android app (Kotlin + Jetpack Compose)
apps/ios/          iPhone and iPad app (Swift + SwiftUI)
docs/              Architecture, protocol spec, security, ADRs, processes
.github/           CI, release and dependency automation
```

## Quick start

```bash
sudo ./scripts/install-linux-deps.sh
```

```bash
cargo test --workspace
```

```bash
cd apps/desktop && pnpm install && pnpm tauri dev
```

CrossDesk uses the OpenH264 Video Codec provided by Cisco Systems, Inc., downloaded from Cisco on first use.

Android, iOS and release builds: see [docs/CONTRIBUTING.md](docs/CONTRIBUTING.md) and [docs/RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md).

## Documentation

[Architecture](docs/ARCHITECTURE.md) · [CDRP protocol](docs/CDRP_PROTOCOL_SPEC.md) · [Security](docs/SECURITY.md) · [Threat model](docs/THREAT_MODEL.md) · [Coding standards](docs/CODING_STANDARDS.md) · [Testing](docs/TESTING_STRATEGY.md) · [Quality gates](docs/QUALITY_GATES.md) · [Dependencies](docs/DEPENDENCY_POLICY.md) · [Releases](docs/RELEASE_PROCESS.md) · [Definition of Done](docs/DEFINITION_OF_DONE.md) · [ADRs](docs/adr/)

## Licence

Proprietary, all rights reserved. See [LICENSE](LICENSE). The code base uses only permissively licensed dependencies so it can be open-sourced later.
