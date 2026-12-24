# CrossDesk

See and control your own Windows, Linux and Android devices from any of them, or from an iPhone or iPad, over your local network. No accounts, no cloud.

- **Fast**: QUIC transport, hardware H.264 where available, input never waits behind video.
- **Private by design**: device keys instead of accounts, passwords never leave the device (SPAKE2), every session visible on the shared screen.
- **Everything included**: attended and unattended access, multiple monitors, sound, clipboard, file transfer, trusted devices, audit log, signed updates.
- **Your own brand**: a company puts its name, logo, colours and fonts on the app with one small file ([docs/design/DESIGN.md](docs/design/DESIGN.md), section 6).

| Platform | Share this device | Control others |
| --- | --- | --- |
| Windows 10 1903+ | Yes | Yes |
| Ubuntu 24.04+ (Wayland and X11) | Yes | Yes |
| Android 10+ | Yes | Yes |
| iOS / iPadOS 16+ | — | Yes |

## Install

Download the installer for your system from the repository's **Releases** page: `.msi` or `-setup.exe` for Windows, `.deb` or `.AppImage` for Ubuntu, `.apk` for Android. iPhone and iPad builds go through TestFlight. Releases are built by the Release workflow ([docs/RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md)).

The Windows and Ubuntu installers also fetch the video codec from Cisco (see below), so CrossDesk works offline afterwards.

**Android says "App not installed"**: an older CrossDesk signed with a different key (for example a debug build) is still installed. Uninstall it, then install the new `.apk`. If Google Play Protect warns about an unknown app, choose **More details → Install anyway**: CrossDesk asks for Accessibility access to let you control the phone, which Play Protect flags for apps from outside the Play Store.

## Uninstall

Updates never delete anything. On Windows and Ubuntu, files you received stay in `Downloads/CrossDesk`.

- **Windows, `-setup.exe`**: tick **Delete the application data** in the uninstaller to also remove your settings, device key, trusted devices and activity log. The copies kept by the CrossDesk service for the sign-in screen are always removed.
- **Windows, `.msi`**: an uninstall from Settings has no options, so your data stays; the service's copies are always removed. To remove your data as well: `msiexec /x CrossDesk_<version>_x64_en-US.msi DELETEAPPDATA=1`.
- **Ubuntu, `.deb`**: `sudo apt remove cross-desk` keeps settings for a reinstall. `sudo apt purge cross-desk` removes everything CrossDesk saved, for every user on the computer.
- **Ubuntu, AppImage**: delete the file, then `~/.local/share/crossdesk`.
- **Android and iOS**: uninstalling removes all of CrossDesk's data. Nothing is kept in backups, so a reinstall starts fresh. On Android, files you received stay in Downloads, folder CrossDesk. On an iPhone or iPad they go with the app: save the ones you need elsewhere first. You find them in the Files app, under On My iPhone (or iPad) → CrossDesk.

## Repository

```
crates/            Rust core (domain, protocol, security, transport, sessions, adapters)
apps/desktop/      Windows and Linux app (Tauri 2 + React)
apps/android/      Android app (Kotlin + Jetpack Compose)
apps/ios/          iPhone and iPad app (Swift + SwiftUI)
docs/              Architecture, protocol spec, security, ADRs, processes
.github/           CI, release and dependency automation
.agent/            Instructions and memory for AI agents (start at AGENTS.md)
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

CrossDesk uses the OpenH264 Video Codec provided by Cisco Systems, Inc. Cisco's licence only covers copies downloaded from Cisco, so the installers fetch it during installation; the app fetches it on first use if that did not work (AppImage, no internet while installing).

Android, iOS and release builds: see [docs/CONTRIBUTING.md](docs/CONTRIBUTING.md) and [docs/RELEASE_PROCESS.md](docs/RELEASE_PROCESS.md).

## Documentation

[Architecture](docs/ARCHITECTURE.md) · [CDRP protocol](docs/CDRP_PROTOCOL_SPEC.md) · [Security](docs/SECURITY.md) · [Threat model](docs/THREAT_MODEL.md) · [Coding standards](docs/CODING_STANDARDS.md) · [Testing](docs/TESTING_STRATEGY.md) · [Quality gates](docs/QUALITY_GATES.md) · [Dependencies](docs/DEPENDENCY_POLICY.md) · [Releases](docs/RELEASE_PROCESS.md) · [Definition of Done](docs/DEFINITION_OF_DONE.md) · [Design](docs/design/DESIGN.md) · [ADRs](docs/adr/)

## Licence

Proprietary, all rights reserved. See [LICENSE](LICENSE). The code base uses only permissively licensed dependencies so it can be open-sourced later.
