# Testing strategy

## Pyramid

| Level | What | Where | Runs in CI |
| --- | --- | --- | --- |
| Unit | Domain rules, framing, crypto helpers, everything a screen says (`cdrp-presentation`), key maps, geometry, UI helpers | `#[cfg(test)]` modules, `*.test.ts`, `apps/android/app/src/test`, `apps/ios/CrossDeskTests` | Yes |
| Integration | Real QUIC sessions between two in-process peers: every auth method, permission changes, revocation, throttling, host pinning, clipboard and files, keys that are down when control ends, cancelling (the host's question closes), settings that change during a question, another device at a saved address, the sign-in screen of Windows, a host that stops listening, what a host tells about its ways in and what counts as a failed try, a right to come in that ends while somebody signs in, a peer that reads nothing or opens unknown streams, sound (the right to hear, the switch, two listeners, no sound output, devices that show each other, versions without sound), the mouse pointer of the host (each viewer hides it for itself, who only watches sees it, a host that cannot or will not hide it, an older host), what both screens show meanwhile, copying files on one side and pasting them on the other, saving copied files on a phone, the line of files on a phone from the first tap to the end of the visit, a slow or full phone, one connection per phone app, several viewers of one phone | `crates/cdrp-application/tests/` (`session_flow.rs`, `held_input.rs`, `door_flow.rs`, `ways_in.rs`, `still_welcome.rs`, `odd_peers.rs`, `pointer_flow.rs`, `copied_files.rs`, `save_copied_files.rs`, `sound_flow.rs`), `crates/cdrp-app/tests/` (`app_flow.rs`, `ending_flow.rs`, `identity_flow.rs`, `sign_in_flow.rs`, `phone_files.rs`), `crates/cdrp-ffi/tests/` (`ffi_flow.rs`, `copied_files.rs`) | Yes |
| Colours | The core gives 1,206 brands the colours in a stored list (`colors.txt`), which was written from the design source | `crates/cdrp-presentation/tests/colors.rs` | Yes |
| Design | The stored list still fits the design source (`brand.js`), and the checks of the design itself | `docs/design/check/all.sh` | No. By hand after every change in `docs/design/src` |
| Adapter (Linux) | X11 capture and input under Xvfb; copied files on a real clipboard and in real mounts (needs `/dev/fuse` and `fusermount3`); the lock screen with a stand-in for logind (needs `dbus-daemon`) | `cdrp-platform` ignored unit tests (`xvfb-run cargo test -p cdrp-platform --lib -- --ignored`) | Yes |
| Adapter (Windows) | Copied files on the real clipboard, read by a second program as the Explorer does it, and which change of the clipboard is a new copy | `crates/cdrp-platform/tests/windows_clipboard/` | Yes |
| Windows service | A visitor clicks beside Task Manager and on it, on a screen scaled to 150 %, through the real service; without the service normal windows still work | `crates/crossdesk-service/tests/admin_windows`, as administrator: `cargo test -p crossdesk-service --test admin_windows -- --ignored --test-threads=1` | Yes (Windows job) |
| Adapter | Recording and playing sound with a real PipeWire and with WASAPI | `crates/cdrp-platform/tests/pipewire_sound.rs`, `wasapi_sound.rs` | PipeWire: yes (Scenarios job). WASAPI: only what needs no output, because GitHub's Windows has no loudspeakers. The rest by hand, see below |
| Wayland portal | The real GNOME screen-sharing portal: the dialog closes when the viewer gives up, the next request shows one dialog and shares, declining, a second viewer is not asked again, two viewers at once of whom one hides the mouse pointer, two viewers on two screens, the sharing ends with the last viewer | `crates/cdrp-platform/tests/wayland_portal.rs` in a headless GNOME | Yes (Scenarios job) |
| Scenarios | The real desktop app as host and a phone-like viewer (`crates/cdrp-ffi/examples/phone.rs`): cancel at "Allow?", cancel at the GNOME dialog, declining in either place, password, allow, ending the session on the host; the screen is checked through the accessibility bus | `scripts/desktop-host-scenarios.sh` in a headless GNOME | Yes (Scenarios job) |
| Fuzz | Wire decoding, untrusted text, SPAKE2 peer messages | `fuzz/` (cargo-fuzz, nightly) | Weekly, 10 min per target |
| Network (opt-in) | Real download and use of Cisco's OpenH264 | `cargo test -p cdrp-media -- --ignored` | No (needs internet) |
| Agent protocol | Messages between the app and the Windows SYSTEM agent | `cdrp-platform` unit tests | Yes |
| UI | React screens against sample data that the real backend writes (`src/api/samples.json`) | `apps/desktop/src/**/*.test.tsx` | Yes |
| End-to-end manual | Real devices, see checklist below | — | Before each release |

## Headless GNOME

`scripts/headless-gnome.sh` runs a command in a GNOME Wayland session with two screens that exist only in memory, with PipeWire, the desktop portals and the accessibility bus. `scripts/portal-dialog.py` and `scripts/crossdesk-ui.py` look at and press the dialogs the way a person would. On Ubuntu 24.04:

```bash
sudo apt-get install -y gnome-shell xdg-desktop-portal-gnome pipewire wireplumber at-spi2-core python3-pyatspi
scripts/headless-gnome.sh cargo test -p cdrp-platform --test wayland_portal -- --ignored
scripts/headless-gnome.sh cargo test -p cdrp-platform --test pipewire_sound -- --ignored
(cd apps/desktop && pnpm build) && cargo build -p crossdesk-desktop --features tauri/custom-protocol
cargo build -p cdrp-ffi --example phone
scripts/headless-gnome.sh scripts/desktop-host-scenarios.sh
```

If `python3` has no Atspi bindings, point `CROSSDESK_PYTHON` at a Python that has them (in the cloud container: `/usr/bin/python3.12`). The phone-like viewer stays open after Cancel, as the app does: a viewer that quits at once may never send its QUIC close, and the host then waits for the 30 s idle timeout.

`pipewire_sound` makes its own outputs and microphones that exist only in memory, and records and plays a tone with them. CI runs it in the Scenarios job. Run it by hand too before you push a change in `crates/cdrp-platform/src/linux/sound`.

## Sound on Windows

No computer of ours in CI has loudspeakers. On a Windows PC that is not muted, with nothing else playing:

```bash
cargo test -p cdrp-platform --test wasapi_sound -- --ignored --nocapture
```

It plays a tone for three seconds, records it, and says how loud it was heard. Run it again while the PC is muted, to see whether a muted PC is still heard.

## Rules

- Every bug fix starts with a failing test.
- Security rules get negative tests (wrong password, revoked device, missing permission, oversized message).
- Tests do not depend on timing where avoidable; when they must, they use generous timeouts.
- A test that fails now and then is a finding: repeat it (20 rounds or more, with temporary logs) until the cause is known.
- Coverage target: 80 % of new code (Sonar quality gate). Domain and security crates aim for 90 %.

## Release checklist (manual)

Run on real machines with the release build.

**Every system**
- [ ] A visit: the device appears under "Connected now" at once, on every page; the tray icon (computer) or the lasting notice (Android) shows the number; the main window does not come to the front
- [ ] As a visitor, open, move, minimise and close windows on a computer, and scroll on a phone: text and colours are clean at once, and nothing turns soft and sharp again. The same after another quality was chosen on a shared phone
- [ ] Someone asks: the window comes to the front, Enter and Escape do not allow, the codes match on both screens
- [ ] End one person from the list, from the tray menu and from the phone's notice; "End all" with two people
- [ ] Connect to a device by its name; with two devices of the same name both are shown first
- [ ] Cancel a large file on either side: both stop, no half file stays, the session goes on
- [ ] Control a Windows computer (10 from version 2004, or 11) and Ubuntu on Wayland, from a computer and from a phone: View (on phones More) → hide the other mouse pointer. It is gone at once, only your own is left, and it stays away after choosing another screen, after the lock screen, and in the next session. A second person who is connected still sees it. Show it again
- [ ] Take control away from a person who hides the pointer: they see it again and get no choice. No choice either for a phone, for Linux with X11 and for a computer with CrossDesk 1.4.0
- [ ] Light, dark and "like the system"; text of the system at its largest size; a screen reader says who asks and who is connected
- [ ] Update over 1.4.0: devices, password, settings (also the theme "Dark") and the old activity are still there
- [ ] A brand from `docs/brands` in the brand folder: name, logo, colours and tray symbol are the company's, and "connected" is still amber

**Sound** (play a video, or a test tone, on the shared device)
- [ ] Connect to Windows and to Ubuntu from the other computer: the sound is there at once, without cracks, and on a fast network it fits the lips in a video. After half an hour it still does
- [ ] "Sound" off: silence here, the shared computer goes on playing. On again, several times in a row: it comes back each time
- [ ] At the shared computer: take "Hear what this computer plays" away on the visitor's page, give it back, then switch "Share the sound" off in the settings. The visitor's "Sound" goes and comes with it, and picture and control go on
- [ ] Mute the shared computer: on Ubuntu the visitor still hears it. On Windows nobody has tried it yet, so note what happens, also at a low volume (ADR-021)
- [ ] Nothing that is said beside the shared computer is ever heard, also with a headset as its output
- [ ] Plug headphones in and out on both sides, and change the output in the settings of the system: the sound follows
- [ ] A Windows PC without any output (all disabled in the sound settings): "No sound" with the reason; enable one again: "Sound" is back
- [ ] The keys louder, quieter and mute act on the computer whose keys they are, also on Windows and with a keyboard that has them as extra buttons
- [ ] The volume mixer of Windows and the sound settings of Ubuntu show CrossDesk with a name that a person understands. A call on Windows does not make the other computer quieter
- [ ] Windows, with two users: connect to the first one and hear a video there. Then "Switch user", and play something as the second one: the visitor hears nothing of it. Back to the first user: the sound is back
- [ ] Windows: the sound during a UAC question, on the lock screen, and with a player that takes the sound card for itself (exclusive mode): it may stop, but it comes back by itself
- [ ] A very slow network (weak Wi-Fi at the edge of its range): the picture goes on, and "No sound" says that the network is too slow
- [ ] Two computers that show each other: one hears, the other says why it does not
- [ ] A device that was let in without asking before 1.5.0, and an old password: no "Sound" until it is allowed again

**Sound on phones** (Android 10, 11, one newer, and 17; iPhone; ADR-023). Nobody has tried it on a phone yet
- [ ] Android, Settings → "Share the sound": Android asks about audio or the microphone. "No": the switch goes back, the page says why, and its button opens the settings of the app. Allow it there and come back: the switch is on
- [ ] Then connect from a computer and play a video on the phone (a browser, a music app, a game): it is heard, without cracks, and fits the lips. Speak beside the phone: nothing of it is heard
- [ ] An app that refuses (Netflix), a phone call and the ringtone: the visitor hears nothing, and the session goes on
- [ ] Android 11: open other apps while the sound is shared. Is it still heard?
- [ ] "Only this time" in Android's question (Android 11 and newer): switch sharing off, because while the screen is shared the permission stays. Use other apps for some minutes, then open CrossDesk again: "Share the sound" is off and the page says why
- [ ] Android 17: switch on "Share the sound", then turn sharing on: note whether the question for the screen has a switch for the sound. If so, switch it off there and note what the visitor hears. The same in the other order, with sharing on already
- [ ] Android, the question of a visitor and the window for a password: the tick for hearing is there only while "Share the sound" is on
- [ ] A phone that listens to a computer: More → "Sound" off and on, several times. The volume keys change it. Headphones and a Bluetooth speaker: the sound follows when they come. When they go, the loudspeaker stays quiet and "Sound" is off, also if the other device is quiet at that moment or CrossDesk is not in front (an iPhone notices it when the other device plays again). Change from one pair of Bluetooth headphones to another: the sound goes on. Android 10, while somebody hears this phone: pull the headphones out, and the loudspeaker is quiet after a second
- [ ] A phone that listens with headphones: "Sound" off, put the headphones away, "Sound" on: it plays in the loudspeaker at the first touch. On an iPhone, pick the loudspeaker in the Control Centre while the headphones stay connected: the sound goes on, also after a pause
- [ ] A call comes in while the phone listens: silence during the call, and the sound is back by itself after it. The same with an alarm, with Siri or the Google Assistant, with a call that is declined, on an iPhone with one that is answered in headphones while the sound came out of the loudspeaker, with a call during which the other device is quiet for more than 5 s, and when CrossDesk is opened during a call
- [ ] Android: start music from the notifications while CrossDesk stays in front: "Sound" goes off. Start music in another app and come back: "Sound" is still on, and the music stops when the other device plays
- [ ] iPhone: start music from the Control Centre: "Sound" goes off. The same if you then lock the phone at once. Music that played before the session goes on after it
- [ ] Leave the app, or lock the phone: silence at once. Come back: the sound is there again
- [ ] An iPhone with its switch on silent: the other device is heard, as in a video app
- [ ] The delay on a phone, with a video that shows somebody speaking. With Bluetooth headphones it is larger: note how much
- [ ] A phone and a computer that show each other: one hears, the other says why it does not

**Windows 10 and 11**
- [ ] The title bar: Close is red under the mouse. The button beside it shows two windows and says "Restore" while the window is maximised: with the button, a double click on the bar, Win+Up, and dragging the window to the top edge. The same in a session window
- [ ] Close the main window, move the mouse away, and open it from the tray: Close is not red
- [ ] Maximise a session window, minimise it, end the session on the other computer, and open the window again: the button still says "Restore"
- [ ] Dark mode, with the Tab key and with a click into a field: the ring around fields, lists, buttons and switches is white, never black
- [ ] A right click opens a menu only in text fields. F5, Ctrl+R, Ctrl+P, Ctrl+F and Ctrl+S do nothing in the main window; in a session they reach the other computer
- [ ] Attended connect from Linux, Android and iOS; codes match on both screens
- [ ] Unattended password; wrong password three times triggers lockout
- [ ] Mouse, keyboard (including Ctrl+Alt+arrow keys), clipboard both ways, file both ways
- [ ] Copy and paste in the Explorer, from and to a second Windows PC: three files and a folder with files in folders. Names, contents and times are right, the line in the session window moves, and it goes away at the end
- [ ] The same with a file of 5 GB while somebody uses the mouse in the picture, and with a folder of 10,000 small files. Cancel in the Explorer, and Cancel in the session window
- [ ] Paste a file whose name exists already: the Explorer asks. Paste onto the desktop, and into a mail program: files arrive, or the program says that it cannot
- [ ] Copy a file that lies in OneDrive and is not on this PC yet, a shortcut, and a folder that holds a junction (`mklink /J`): the first two are pasted, the junction is left out
- [ ] Copy files, then end the session: "Paste" in the Explorer is grey, or pasting says that the files are gone. The Explorer does not hang
- [ ] From a Windows PC with a German keyboard layout, control a Linux computer and a Windows computer with the same layout: AltGr+Q types @ and AltGr+E types €, also in a password field; Ctrl with the left Alt key and an arrow key still works. Only a real PC shows which keys Windows sends for AltGr
- [ ] Multiple monitors, switch monitor, DPI 150 %
- [ ] Revoke a trusted device during a session: session ends, next attempt refused
- [ ] `CrossDeskService` is installed and running after install (Services app), removed after uninstall
- [ ] During a session, trigger a UAC prompt on the host: the viewer sees it and can click **Yes**
- [ ] Open Task Manager on the host: the visitor can use it, and every other window while it is in front. The same with the screen of the host scaled to 125 % or 150 %, and there also a UAC prompt and the lock screen: the picture is complete and clicks land where the pointer is
- [ ] Lock the host (Win+L): the viewer sees the lock screen and can sign in
- [ ] Keys → Lock: the host locks. After signing in again, typing E writes an e and does not open the Explorer. From a Linux computer, Win+Ctrl+L does not lock it
- [ ] Who can connect → a choice with a password, in its window "Connect before anyone signs in to Windows" ticked, and Settings → "Start when I sign in" on: sign out, connect with the password, see the sign-in screen and sign in; the session ends and a new connection reaches the desktop
- [ ] Same after a restart of the PC, before anyone signs in
- [ ] With that switch off, nothing answers while nobody is signed in. The same after "Anyone I allow" or "Nobody" was chosen: the old password does not work at the sign-in screen any more
- [ ] At the sign-in screen an attended request (no password, device not trusted) is refused; a removed trusted device is refused
- [ ] First host start downloads the Cisco codec; the end of Settings credits Cisco
- [ ] Uninstall with `-setup.exe` and "Delete the application data" ticked: `%APPDATA%\CrossDesk` and `C:\Windows\System32\config\systemprofile\AppData\Roaming\CrossDesk` are gone; `Downloads\CrossDesk` is kept. Unticked: only the service's folder is gone
- [ ] Update over an installed version: settings, trusted devices and "connect before sign-in" survive
- [ ] Install an update while a phone controls this computer and this computer controls another one. The other computer reads within a second or two that the session ended, not that the network dropped. The phone too on Linux; on Windows it stays connected until Windows allowed the installer, and then reads that the connection was lost. With Quit in the tray both read that it ended
- [ ] Windows: say No when Windows asks about the update. CrossDesk starts again, and others can connect again. Do the same as a visitor who controls the computer: the question of Windows can be seen and answered from there

**Windows and Android hosts** (the Ubuntu host is covered by the Scenarios job)
- [ ] Connect without a password, then press Cancel while the host shows "Allow?": the host's prompt (and its Android notification) closes at once
- [ ] After that, connect with the password: one session only; nothing stale is left to answer

**Ubuntu 24.04 — GNOME Wayland and KDE Plasma Wayland**
- [ ] First host start shows the portal dialog for screen and input; choosing "remember" skips it on the next start
- [ ] Declining the portal dialog: the viewer reads "declined" instead of a protocol error
- [ ] `sudo apt purge cross-desk` removes `~/.local/share/crossdesk` and the autostart entry; `~/Downloads/CrossDesk` is kept
- [ ] Capture follows the chosen monitor; the mouse pointer is visible with its right shape: over the empty desktop, over text, over the edge of a window, and with a large pointer set in the accessibility settings
- [ ] Two people at once see the screen; when one leaves, the picture of the other goes on. The same with two monitors, each person on another one
- [ ] Hide the other mouse pointer and show it again: GNOME asks nothing, the picture goes on at once, and the pointer has its right shape
- [ ] A video that fills the screen, with the pointer hidden by the viewer and without: does the picture stand still (KI-33)? Also connect while the video runs
- [ ] Untick "Remember This Selection" in GNOME's dialog: the viewer gets no choice for the pointer, everything else works
- [ ] Remote input through the RemoteDesktop portal: typing, clicks, scrolling
- [ ] Clipboard with a Wayland-native app and with an XWayland app
- [ ] Copy and paste files between this computer and a Windows PC, both ways, with the file manager of the system
- [ ] KDE Plasma with X11: the same with Dolphin, which has never been tried. Copy files, close Dolphin, then let somebody connect: they get nothing. KDE Plasma with Wayland: Ctrl+V in the picture says "Studio cannot take pasted files", and text still works
- [ ] Copy files from the desktop icons of Ubuntu, not only from the file manager, and paste onto the desktop
- [ ] With an Ubuntu newer than 24.04: pasting works. Its rules for programs (AppArmor) may stop `fusermount3`; the log of CrossDesk says so then
- [ ] Lock the screen of the computer with the files (Super+L) and paste on the other: nothing arrives, and it works again after unlocking
- [ ] Copy files, end the session, sign out and in again: no folder of CrossDesk is left in `mount`
- [ ] Revoking the permission in system settings makes the next host start ask again

**Ubuntu 24.04 — X11 session**
- [ ] Capture and XTEST input

**Android 10 and 15**
- [ ] Who can connect → "Anyone I allow": Android asks to share the screen; saying no goes back to "Nobody"; the lasting notice names the person who is connected
- [ ] Android 14 or newer: that question offers only the whole screen, not a single app
- [ ] Android 13 or newer, refuse the notices when Android asks: "Who can connect" says "Notices are off". "Allow notices" asks once more, and after a second no it opens the settings of the app. Allowed there, the line is gone after coming back. The same after only "Screen sharing" was switched off in those settings
- [ ] Android 14 or newer: allow the sharing, wait ten minutes, then connect for the first time: the picture is there. End the session, wait again, connect again
- [ ] Scroll a list on the phone from the touchpad of a laptop, also a little sideways: nothing is tapped. Turn the phone sideways: scrolling and clicking on the black border beside it does nothing
- [ ] Android 15 or newer: lock the phone while it is shared. Newer versions of Android stop the sharing then: everybody is disconnected and the notice says so
- [ ] Two to four people at once: all see the screen, and when one leaves the others still do. One more joins while the phone has not moved for five seconds in a full-screen app: the picture comes too (KI-32)
- [ ] Stop sharing in Android's own status bar: everybody is disconnected and the notice says so
- [ ] Restart the phone: it is back at "Nobody"
- [ ] Accessibility input: tap, long press, drag, typing
- [ ] Tap the smallest things at all four edges, also below the camera cutout and in the bar with "Back"; the same after the shared phone was turned to each side
- [ ] Take "tap and type" away, or end the session, while the visitor holds the mouse button in the middle of a drag: nothing is tapped or moved on the phone
- [ ] Type a password of eight characters from a computer into the sign-in of an app, a web page and Android's Wi-Fi settings: it is right, also with Backspace, and again after a wrong one. A field that already holds something stays as it is
- [ ] Enter from a computer: Android 10 starts a new line in a field with several lines; from Android 11 on it searches, sends or goes on
- [ ] Android 10 or 11: an app that shows itself over others (a screen dimmer, a chat bubble) lies over "wants to connect": "Allow" does nothing and the question says why; without that app it works. Android 12 or newer: the other app is hidden while the question is open and comes back after it. A small video window (picture in picture) over the question stays, and "Allow" does nothing until it is closed
- [ ] The question can be answered with TalkBack, and while a notice of Android slides in from above
- [ ] Viewer: hardware decode, gestures, soft and hardware keyboard
- [ ] Viewer: "Back" during a session, also as a swipe from the edge of the picture: the app goes to the background and the session is still there after opening it again. With a sheet open, only the sheet closes
- [ ] Viewer: watch without touching the phone for longer than the time after which its screen goes dark. It stays on while there is a picture, and goes dark as always on every other page
- [ ] Viewer, "More", "Paste files from this phone…": choose three files, open a folder in the picture, "Paste": the files are in that folder, with their dates, and the line goes away. The same onto the desktop, and into a mail program
- [ ] The same with one file of 1 GB, with a file in Google Drive that is not on the phone yet, and with a file that gets deleted before "Paste": the line names the file
- [ ] Choose a large file in Google Drive, and right after it one on the phone: the line is about the one on the phone, and stays so
- [ ] Copy a folder with 1,000 small files on the computer and save it: note how long it takes. Every file is written to the storage before the next one
- [ ] TalkBack says when files start, when they are there, and a problem each time, but not every percent
- [ ] The list of files of Android stays open for two minutes: the session is still there afterwards. After four minutes too, or the page says that the connection was lost, but the app does not close. Android 10, 14 and 15 or newer
- [ ] Copy files and a folder on the computer: "Save" puts them into Downloads, folder CrossDesk, with the folders in them. "Show" opens that folder, also on a Samsung phone. Save them again: "plan (2).pdf", nothing is replaced
- [ ] While files are on their way, in both directions: "Cancel"; leave the app for ten seconds; lock the phone for a minute. Complete files stay, no half file is in Downloads, and the line or the page says that not all files arrived
- [ ] Send a file from a computer to this phone, with "Send a file", also while the phone is being controlled: it is in Downloads, folder CrossDesk. After an update from 1.4.0, files that were received earlier are there too
- [ ] Uninstall the app: the files in Downloads stay
- [ ] Viewer with a real keyboard: arrows, Home, End, Page up and down, Delete, Ctrl+C, Ctrl+V and Alt+F do on the computer what they say; letters, punctuation and @ arrive once
- [ ] The same while someone asks to connect to this phone: hold Ctrl when the question opens; on the computer Ctrl is up, and after the answer the real keyboard goes on typing
- [ ] Viewer with the keyboard of the phone: suggestions, swiping over the letters, emoji, Backspace held down, and another script such as Japanese

**iOS 16 and latest**
- [ ] Local network permission prompt, Bonjour discovery
- [ ] Refuse the local network: once iOS has its answer, not before, the home page says "This iPhone may not look for others" (on an iPad "This iPad …"). "Open settings" opens the page of the app; allow it there and come back: the line is gone and devices appear
- [ ] Viewer: video, gestures, keyboard, iPad hardware keyboard
- [ ] The pages on a small iPhone, a large iPhone and an iPad: upright, sideways, dark, with the largest text; VoiceOver reads them and says when control is taken away
- [ ] Copy text elsewhere, then use the app: iOS asks to paste only while a session shares the clipboard
- [ ] Leave the app during a session and come back: the picture moves on
- [ ] Watch for longer than the phone's auto-lock time without touching it: the screen stays on and the session goes on. On the home page, and after the session, the phone locks itself as usual
- [ ] Receive a file and end the session at once, without "Show": it is in the Files app under On My iPhone → CrossDesk, opens there and can be deleted there. "Show" still offers the share sheet
- [ ] Update over a version that kept received files inside the app: they are in the Files app now, and nothing else is in that folder. After a restore from a backup the phone has another ID and no received files
- [ ] "More", "Paste files from this phone…": choose three files, open a folder in the picture, "Paste": the files are in that folder and the line goes away. The same with a file in iCloud that is not on the phone yet, and with one of 1 GB
- [ ] Copy files and a folder on the computer: "Save" puts them into the Files app, folder CrossDesk. "Show" offers the share sheet, also on an iPad
- [ ] While files are on their way, in both directions: "Cancel"; leave the app for ten seconds; lock the phone for a minute. No half file is in the Files app, and the line or the page says that not all files arrived
- [ ] Settings, About shows the version of the release

**Network**
- [ ] Wi-Fi to Ethernet, 5 % packet loss (`tc netem`): video recovers with a keyframe
