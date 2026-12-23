# ADR-015: What the screens say, and a company's brand, live in the core

Status: Accepted (2026-12-23, by the owner with the answer to Q-010)

## Context

ADR-012 decided that everything that is not layout belongs in the core. Until now it did not happen: words, times, colours and rules were written three times, and the name CrossDesk was typed in more than 80 files. The approved design (`docs/design/DESIGN.md`) needs one set of words and colours on every system, and any company must be able to put its own brand on the apps.

## Problem

- Where do words, times, colours and the lists of the screens live, so that four apps show the same?
- Where do the steps live that every app needs around the use cases: settings, known devices, connecting, being asked, files?
- How does an app get a brand, without a way for other programs to give it a false name?

## Considered alternatives

- Put all of it into `cdrp-application`. It would mix the use cases of the protocol with sentences and colours, and the SYSTEM service on Windows would carry them too.
- Put it into `cdrp-ffi` and let the desktop use that crate. The desktop would then speak through types made for Kotlin and Swift.
- Two new crates between the use cases and the apps.

For the brand: a build per company, a file inside the installed app, or a file that the user can change in the settings.

## Decision

Two crates.

- `cdrp-presentation` is pure: no files, no network, no clock of its own. It reads the brand, works out the colour roles for light and dark, and turns facts into what a screen shows: people, devices, activity, messages, notices, the tray menu. Apps hand in the time and the files of the brand folder.
- `cdrp-app` is what the desktop and the phones have in common above the use cases: one `App` per program, with the settings, the known devices, connecting, sharing this device, and files. After each change the app asks for one `Overview` and draws it.

The Tauri backend and `cdrp-ffi` are thin layers over `cdrp-app`. They only do what one system can do: windows, tray, capture, phone callbacks.

A brand is a folder with `brand.json`, a logo and fonts. The apps read it only from a place that needs administrator rights, or that belongs to the app package:

| System | Folder |
| --- | --- |
| Windows | `brand` beside the program |
| Linux | `/etc/crossdesk/brand` |
| Android | inside the app, from `apps/android/app/src/main/assets/brand` when it is built |
| iOS | inside the app, from `apps/ios/Brand` when it is built |

The environment variable `CROSSDESK_BRAND` names another folder, to try a brand on a computer. A brand file with a mistake is not used: the app starts with CrossDesk's own brand and writes the reason to the log.

Connecting before anyone signs in to Windows (ADR-013) follows the same rule. Until now the desktop app had to remember to send its files to the service. Now `App` does it after every change that matters. It notes in the settings that the service has copies (`sign_in_copies`), has them deleted as soon as nobody may come in this way any more, and tries again after the next change and at the next start if the service did not answer. The switch now needs a password, as in the design: settings of 1.3.2 that have it without one are switched off.

## Consequences

- A sentence, colour or rule changes in one place and is tested once.
- The colours are worked out by the same rules as in the design source. A test compares 1,206 brands (`crates/cdrp-presentation/tests`).
- A new screen starts in `cdrp-presentation`, then needs one view per system.
- The app name of the system, its icon, installer, app ID, signing and update address are not part of a brand. They need one build per company.
- The apps speak English only, as before. Another language would replace `words.rs`, `notes.rs` and their neighbours, not the screens.

## Security implications

- The name and the logo decide whom people trust, so the folder must not be writable for other programs of the same user. Whoever sets `CROSSDESK_BRAND` for the app can already start any program as that user.
- The brand file is untrusted input: sizes, lengths, file names and colours are checked, the logo is read as shapes and never as a web page, and fonts are handed to the system.
- `cdrp-presentation` receives no passwords, clipboard text or file contents, so it cannot show or log them.
- Permission checks on the host stay in `cdrp-application`. Nothing in the new crates can grant more.
