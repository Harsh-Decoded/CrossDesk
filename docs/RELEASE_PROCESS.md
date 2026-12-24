# Release process

## Versioning

Semantic Versioning. One version for the whole product, set in `Cargo.toml` (`workspace.package.version`), `apps/desktop/package.json`, `apps/desktop/src-tauri/tauri.conf.json`, `apps/android/app/build.gradle.kts` and `apps/ios/project.yml`.

## One-time setup

### Desktop update signing key

The key pair exists: its public half is in `apps/desktop/src-tauri/tauri.conf.json` → `plugins.updater.pubkey`. Store the private key and its password as repository secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`, and keep an offline backup: losing it means installed apps can never update again.

To replace the key (for example after a leak), generate a new pair, put the new public key in the config and ship one release signed with the old key first:

```bash
cd apps/desktop && pnpm tauri signer generate -w ~/.tauri/crossdesk.key
```

### Android signing key

A release keystore exists (alias `crossdesk`, EC P-256). Add its secrets below. To make a new one:

```bash
keytool -genkeypair -v -keystore crossdesk-release.jks -keyalg EC -groupname secp256r1 -validity 10000 -alias crossdesk
```

Add `ANDROID_KEYSTORE_BASE64` (the file, base64), `ANDROID_KEYSTORE_PASSWORD`, `ANDROID_KEY_ALIAS` and `ANDROID_KEY_PASSWORD` as secrets. Enrol in Play App Signing.

### Google Play review

The host uses an AccessibilityService (`RemoteControlService`) for remote input and MediaProjection for capture, so Play reviews it more strictly.

Already in place:
- `ScreenShareService` declares `foregroundServiceType="mediaProjection"` with `FOREGROUND_SERVICE_MEDIA_PROJECTION`.
- The accessibility service has a description of what it does; a notification shows during sessions; every session needs consent.
- Backups exclude device keys (`data_extraction_rules.xml`).

Needed before the first submission:
- **Prominent disclosure in the app.** Before opening Accessibility settings, show a dialog that says what the service does, what it accesses and that no data is collected, with Accept and Decline. A hint and a button are not enough (`AccessPage.kt`).
- **Accessibility API declaration** in Play Console (App content), with a short video of the disclosure, enabling the service and a remote session. Remote control is not an accessibility tool: do not set `isAccessibilityTool`.
- **Justify `canRetrieveWindowContent`.** It is used only to find the focused text field for typed text.
- **Foreground service declaration** for `mediaProjection`, with a video of starting screen sharing.
- **Data safety form** and a **privacy policy URL**. Say there that the sound of the phone goes to the connected device only, encrypted, and is never kept. A brand has its own address for it (`privacy` in `brand.json`).
- **The sound of the phone (`RECORD_AUDIO`).** It is used only for `AudioPlaybackCapture`, after the person switched on "Share the sound" (`SoundRecorder.kt`). The microphone is never opened, so there is no `FOREGROUND_SERVICE_MICROPHONE`. We found no declaration of its own for it; look again before the first submission. The rules for user data ask for an explanation in the app directly before Android's question, and for audio in the data safety form. Whether the words under "Share the sound" are enough is open.

Restricted settings (Android 13+): when the APK is installed from a browser or file manager, Android blocks turning on the accessibility service until the user allows it in App info → ⋮ → Allow restricted settings. Installs from Google Play are not restricted. An app cannot lift this itself; for sideloaded installs, explain the steps and open App info for the user.

### Windows code signing

SmartScreen warns about unsigned installers. Buy an OV/EV certificate or use Azure Trusted Signing and configure `bundle.windows.signCommand` in `tauri.conf.json`.

### iOS

Apple Developer Program membership, App Store Connect record `com.crossdesk.ios`, signing via Xcode automatic signing or Fastlane match. The Release workflow does not build iOS: archive in Xcode (`cd apps/ios && ./scripts/build-core.sh && xcodegen generate`, then Product → Archive) and send it to TestFlight.

The app uses `CallKit` only to know whether there is a call (`Speaker.swift`). Apps with `CallKit` were reported as refused in the App Store of China: look at Apple's rules before offering CrossDesk there.

### Private repository limits

While the repository is private:
- **Auto-update does not work.** Installed apps fetch `latest.json` from GitHub without signing in, which a private repository refuses. Make the repository public, or host the release files on a public server and change `plugins.updater.endpoints`.
- **Build attestations are skipped.** GitHub stores them only for public repositories or organization plans. The workflow turns them on automatically once the repository is public.
- **Actions minutes are billed.** If a payment fails or the spending limit is reached, every job fails within seconds with "recent account payments have failed or your spending limit needs to be increased". That is not a code failure: fix billing, or make the repository public (standard runners are free there), then re-run.

## Cutting a release

1. Set the same version in the five files above, then refresh both lockfiles: `cargo update -w` and `cargo update -w --manifest-path fuzz/Cargo.toml` (the fuzz targets are a workspace of their own).
2. Run the manual checklist in [TESTING_STRATEGY.md](TESTING_STRATEGY.md).
3. Start the Release workflow, either way:
   - GitHub → **Actions** → **Release** → **Run workflow**, choose the branch `main`, enter the version (for example `1.2.3`). The workflow makes a draft release; publishing it creates the tag (step 5). GitHub lists only workflows that exist on the **default branch**, which is `main`.
   - Or push a tag from your computer: `git tag v1.2.3 && git push origin v1.2.3`.

   The workflow stops at once if the version does not match the app.
4. It builds Windows (MSI and NSIS, both with `crossdesk-service.exe`) and Linux (deb, AppImage) packages, signs the updater bundles, writes `latest.json`, builds a signed Android APK and AAB, and attaches an SPDX SBOM (plus build-provenance attestations on a public repository), all into a **draft** release.
5. Check the draft, then **Publish**. Publishing creates the tag if the workflow was started from the Actions tab. Installed desktop apps find the update through `latest.json`.
6. Upload the AAB to Google Play and the iOS archive to App Store Connect.

If a run fails after the draft was created, delete the draft before running again so files are not mixed.

## Release history

| Version | Date | Notes |
| --- | --- | --- |
| 1.0.0 | 2026-12-04 | First release (draft built; Windows, Linux, Android). |
| 1.1.0 | 2026-12-05 | Session windows, input modes for phones, codec fetched at install (draft built). |
| 1.2.0 | 2026-12-05 | Picture on Windows 10, clipboard off really off, autostart, same pages on every app, phone buttons (draft built). |
| 1.3.0 | 2026-12-10 | Windows: connect before anyone signs in (ADR-013, off by default), lock screen picture. Phones: a cancelled connect no longer leaves a session open. First connect to Ubuntu Wayland no longer times out. Dependency security updates (draft built). |
| 1.3.1 | 2026-12-10 | Cancel really disconnects, and the host closes its "Allow?" prompt and GNOME's screen-sharing dialog; sessions start only once the screen is shared; 30 s wait again. Uninstall removes all CrossDesk data (Windows tick box, `apt purge`, no Android backups) (draft built). |
| 1.3.2 | 2026-12-10 | Cancel closes the host's "Allow?" prompt on every host (Windows, Linux, Android) and GNOME's screen-sharing dialog; connecting with the password to Ubuntu works again after a cancelled or ended session; the phone apps keep one connection at a time; plain-words reasons when the host declines or cannot share its screen (draft built). |
| 1.4.0 | 2026-12-23 | The new design in every app, with one set of words and colours from the core. A company can put its own brand on the apps. New: connect to a name; "since" and "End" beside each connected person, "End all"; amber tray icon with the number of people; the main window stays in the background when a visit starts; activity with minutes per day; a file transfer can be stopped; a daily look for updates; light or dark; four people at once on one Android phone; ending sessions from the phone's lasting notice; picture quality on phones. Changed: connecting before anyone signs in to Windows needs a password now, and is switched off for whoever had it without one; received files on an iPhone are in the Files app. Fixed: on Android 14 and newer nobody could connect if the first person came more than five minutes after sharing was turned on; taps on a phone that is held sideways landed beside the finger; a password that was removed still opened the sign-in screen of Windows; a session, a goodbye or quitting could hang when the other side did not answer; the arrow keys of a keyboard on Android; AltGr from a Windows keyboard; "Lock" on Windows; on Windows, another program that already uses the port was not noticed (draft built). |
| 1.5.0 | 2026-12-24 | What is new between two devices needs this version on both. New: copy files and folders on one computer and paste them on the other with the normal keys, between Windows and Linux computers in every combination, on Wayland only in desktops like GNOME (ADR-020); Android (and iPhone, which is in no release yet): paste files from the phone into the computer that you control, and save files that were copied there, with buttons (ADR-022); a line in the picture of a phone shows files on their way; hear what the other device plays, a computer or an Android phone, with "Sound" in the toolbar (on phones under More) to switch it off (ADR-021, ADR-023); hide the mouse pointer of the computer you control, for Windows (10 from version 2004) and Ubuntu with Wayland, there only if "Remember This Selection" stayed ticked in GNOME's dialog, and the choice is remembered (ADR-018); a "Restore" button while a window is maximised; files that leave the controlled computer, and changes of a visitor's permissions, are in the activity log. The shared device decides who may hear it, for each visitor and with "Share the sound" for everybody. That is on at first on computers. On an Android phone it is off at first, and Android asks to record audio when it is switched on; the microphone is never used. Devices and passwords from before must be allowed again for the sound. Files cross only with the right "Send and receive files", which is not ticked at first, as before. Changed: on Linux the package asks for `fuse3`; on Android, received files are in Downloads, folder CrossDesk, and stay there when the app is uninstalled, and files that older versions received are moved there once; the keys louder, quieter and mute act on the own computer; Close is red under the mouse; in a wide window, a page is in the middle of the space beside the list of devices; the smallest window is 900 by 520, for a session 800 by 420, and in a session window narrower than 900 the tools have a line of their own; no menu of the web view on a right click, except in text fields, and on Windows no reload or print with the keyboard; a picture that moves needs more data with "Balanced" and "Sharp text", a video on the whole screen about 26 instead of 10 Mbit/s, while "Smooth motion" still saves data by being less exact (ADR-019). Fixed: blurred text and tinted patches while windows open, move or fade on a shared computer, and a phone's picture that turned soft and sharp again and again; on Windows, nothing could be controlled while Task Manager or another administrator program was in front, which now works for everybody who may control the computer, as long as the CrossDesk service runs (ADR-016); at 125 % or 150 % screen scaling, clicks on the lock screen of Windows and on UAC prompts landed beside the target; on Ubuntu with Wayland, the picture froze as soon as a second person connected, and two people could not look at two screens; the ring around what has the keyboard could be black on a dark page or a dark frame; the bar that shows how far a file is could not be seen in the session window; on Linux, copied files sent their paths to the other side as text (KI-30) (draft built). |
| next | | Phones: when somebody at the computer takes the right to files away while files are on their way, the phone names that reason. Now and then it said that somebody had stopped them there. |

## Verifying a download

Public repository only (see above):

```bash
gh attestation verify CrossDesk_1.2.3_x64_en-US.msi --repo Harsh-Decoded/CrossDesk
```
