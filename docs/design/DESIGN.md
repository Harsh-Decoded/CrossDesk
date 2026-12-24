# CrossDesk design: instructions for AI agents

This file tells you how to keep, change and extend the CrossDesk design without breaking it. Read all of it before you touch a screen, a colour, a word on a screen, or the brand. It is written for any AI agent and for people.

- **The design** is a clickable canvas with every screen: <https://claude.ai/artifact/A7Cy9K2wfadQcSEtgsmV6y> (private to the owner).
- **Its source** is this folder. The canvas is built from it, so a change starts here.
- **The apps** are built from this design. The owner approved it on 2026-12-22 and asked for it in the apps on 2026-12-23. A change is finished only when the canvas and the apps show the same: section 9 says where each thing lives in the apps.

| Folder | What is in it |
| --- | --- |
| `src/` | The screens `desktop`, `session`, `phone`, `tray` and `brand_page`: the `.py` file says how it looks, the `.js` file what it does. Their parts (`parts.py`), the brand and colour rules (`brand.js`), the words they share (`words.js`), sample data (`data.js`), the list of all screens (`boards.py`) and the build (`make.py`) |
| `check/` | The automatic checks. `check/all.sh` runs them all in about 20 seconds |
| `build/` | The finished screens and pictures. Made by the build, not in git |

Whose word counts, in this order:

1. The owner's newest message.
2. Section 2 of this file. If the owner asks for something against it, explain the risk in one sentence and ask first.
3. The rest of this file.
4. Your own taste. It never overrules 1 to 3.

When the owner decides something that lasts (how things look, sound or behave), write it into this file in the same piece of work. A single new feature is not such a decision.

## 1. What the owner decided

Do not undo these, and do not ask about them again.

- Minimal, driven by real data, easy to use without instructions.
- Few borders. Things are separated by space, text size and soft fills.
- It must look like finished software, not like a poster and not like something an AI made (section 8 has the list of signs).
- It feels native to people who use Mac, Windows or Linux. But there is **one design for every system**, not one version per system.
- A running session is shown calmly. No coloured bar, no large alert.
- Connected people are **not** shown in the title bar, because several can be connected at once. They are normal rows in the list.
- Any company can put its brand on it, at any time, with small changes. No screen may depend on one font, one colour or one logo.
- Layout and colour follow what Apple, Google, Microsoft and Meta do in their products. From UltraViewer and VNC it keeps what people know: your ID and the field to connect are on the first screen.

## 2. Rules that protect people

These are the same in every brand, language and version.

1. **Who is connected is always visible.** On a computer: the group "Connected now" at the top of the list, and the tray icon, which turns into the amber screen with the number of people. On a phone: a line at the bottom of every page, a small amber screen with the number at the top during a session, and a lasting notice outside the app. Calm is fine, hidden is not.
2. **Ending a session is always one step away**: "End" beside each person, "End all" when there are several, in the tray menu, and in the phone's lasting notice.
3. **Amber means one thing: a person is connected to this device.** It is never used for anything else and a brand cannot change it. Words always say the same beside it; only the small number during a session on a phone stands alone, and a tap on it names the people. On a frame that is itself yellow or orange the picture is turned round: a dark screen with an amber sign.
4. **Asking for permission is never softened.** The dialog names the device, its system, ID and address, shows the code and says to decline if the codes differ. "Decline" and "Allow" have the same size. Pressing Enter must not allow by accident, so the first focus is on the title. An answer in the first half second does not count, because a click or a tap can be on its way to what was there before. Closing it means decline.
5. **Seeing the screen cannot be switched off during a session**, so it is shown as "Always", not as a switch that lies.
6. **Never claim what the app cannot know.** A saved device that is not on the network is grey. It is not "offline": it may be switched on somewhere else.
7. **Never show or log** passwords, clipboard text or file contents, and never keep or log the sound of a device.
8. **If the other device is not the one that was saved**, say so plainly and do not offer to continue.
9. **Licence lines stay.** On computers the About section always has the exact line "OpenH264 Video Codec provided by Cisco Systems, Inc.". While an app still uses Lucide icons, "Icons from Lucide (ISC licence)." stays too.

## 3. How it looks

### Layout

- **Computer:** a frame (title bar 44 high, device list 240 to 288 wide) and one page beside it with a rounded top left corner. The list shows, from top to bottom: the field to connect, Connected now, This computer, On your network, Saved; at the bottom an update that is ready, help and Settings. Window 1120 by 740, never smaller than 900 by 520: below that the rows break. The content of a page is at most 760 wide and in the middle, so in a wide window both sides have the same space.
- **Phone:** the same things, one page at a time. Lists are blocks on a tinted page. Sheets slide up from below.
- **Phone held sideways, and tablets:** the same pages, at most 600 wide, in the middle. During a session the tools move to the right side, so a wide screen gets the full height.
- **Session:** the other screen gets all the space. One toolbar, every tool with an icon **and** a word. Window 1280 by 800, never smaller than 800 by 420: there the tools of a computer still fit on one line below the name. Below a width of 900 that line is as wide as the window. In full screen on a computer it slides in from the top edge.
- **Zoom:** with 200 % zoom the smallest windows have the room of 450 by 260 and 400 by 210. Below a width of 600 the device list gets narrower, names go on a second line, and the tools of a session keep the word and lose the icon. The title bar always stays, and everything can be reached.
- **Before and after a session:** one message in the middle: what happens, and one next step.

### Surfaces

There are four levels, each a little different in brightness: frame, page, group, control. Rows that belong together share one soft block and have a gap of 2 pixels between them. No outlines and no lines. Only things that float (menus, dialogs, notices) have a shadow.

### Colours are roles

Never write a colour into a screen. Write what it is for. `src/brand.js` works out every role from the company's colours and makes sure it can be read.

| Role on the page | For |
| --- | --- |
| `c.sheet`, `c.page` | The page on a computer, dialogs and sheets; the page on a phone |
| `c.group`, `c.card` | A block of rows on `c.sheet`; a block of rows on a phone's page |
| `c.button` | Quiet buttons and choices |
| `c.ink`, `c.muted`, `c.pageMuted` | Text; second lines and values; the same on a phone's page |
| `c.fill` with `c.onFill` | The one strong button, ticks |
| `c.link` | Text that opens something |
| `c.lit` with `c.onLit` | Devices on the network, switches that are on, bars of a chart |
| `c.unlit`, `c.track`, `c.rest` | Devices not seen now; switches that are off; empty days and progress |
| `c.live` with `c.onLive` | A connected person. Always amber |
| `c.danger` | Removing something, and problems. Not for ending a session |
| `c.f.close` with `c.f.onClose` | The button that closes the window, while the pointer is on it. Always the red of Windows, in every brand |

A text field differs from what it lies on: `c.group` on a page of the computer, in a dialog or a sheet, `c.sheet` inside a block, `c.card` on a phone's page.

The frame can have any colour, even a dark one on a light page, so it has its own set: `c.f.bg`, `c.f.ink`, `c.f.muted`, `c.f.picked` (selected row), `c.f.field`, `c.f.main`, `c.f.lit`, `c.f.live` and so on. On the frame use only `c.f.…`, on the page never. One exception: a phone's page has the colour of the frame unless that is dark, so pictures directly on it take `onPage` in `phone.js`.

### Text

| | Computer | Phone |
| --- | --- | --- |
| Normal text | 14 on 20 | 16 on 22 |
| Second line, caption | 12 on 16 | 14 on 20 |
| Word below an icon | | 12 on 16 |
| Title of a section | 15 on 20, bold | 14 on 20, bold |
| Title of a page, a dialog or a message | 20 on 26, bold | 20 on 26, bold |
| Your own ID | 24 on 32, bold | 20 on 26, bold |
| The code to compare | 24 on 32, bold | 28 on 36, bold |

No other sizes, and two weights only: 400 and 600. The text font is the one each system already uses, unless the company has its own. Titles, IDs and codes use the heading font. Numbers in columns line up (`tabular-nums`).

### Sizes

- Computer: rows 46 to 48 high, up to 64 with a large value; buttons 32, in the list 28; nothing to click is lower than 24.
- Phone: rows 56 to 68 high; buttons 48, in a row 44; nothing to tap is lower than 44. Everything must also fit on a phone of 360 by 640.
- Heights are minimums (`min-height`), so a larger font makes things grow instead of cutting them.
- Space: 2 between rows of a group, 8 between buttons, 16 at the side of a row, 24 between sections (18 on a phone).
- Corners come from the brand: `b.corner` for buttons, fields and list rows, `b.outer` for groups, menus and dialogs. On a phone `round`.

### Pictures

- The small screen is the main sign of this app. Its colour says the state: brand colour is on your network, grey is not seen now, amber is connected. Its inner sign says the system. The words beside it say the same.
- Other icons are thin lines on a grid of 20. An icon stands alone only where everybody knows it: close, back, Settings on a phone.
- No decoration: no emoji, gradients, illustrations or coloured dots.

### Data

- Show only what the app knows (section 5). No scores, no greetings, no invented numbers.
- One chart: minutes connected per day. One colour, thin bars, a caption with the unit and the longest day, no legend, no grid. The table below holds the same facts. Pointing at a bar changes the caption.
- A new chart needs a question it answers. Choose its form first and its colour last.

### Behaviour

- One click or Enter on a device opens its page; a double click connects. Typing in the field filters the list. Enter there connects to what was typed. (The canvas does not show the double click.)
- A password is asked for only when it is needed: after nobody answered, or while waiting.
- Settings work at once. In the app a text field saves when you leave it. There is no Save button except for a password.
- Cancel changes nothing: a choice that led to a question goes back to what it was.
- If something cannot be saved, the control goes back to its old state and one line in `c.danger` below it says so: "This could not be saved. Try again."
- A forgotten device stays in the list only while it is on the network, and then it is like new.
- "Sound" is among the tools of a session only while the person may hear the other device. It is on at first. If there is nothing to hear, "No sound" stands in its place: words, not a button, because nobody here can change it. Pointing at it says why. On a phone the row "Sound" stays in "More", with "None" at its end and the reason below it.
- An answer appears where the action was: "Copy" turns into "Copied". No messages that fly in and vanish.
- Someone who **asks** brings the window to the front. Someone who **is connected** does not: a notice and the tray icon are enough.
- Escape closes a menu or dialog.
- The title bar works like that of the system: Close turns red under the pointer, and while the window is maximised the button beside it shows two windows and is called "Restore".
- A right click opens a menu only in a text field, with cut, copy and paste. The web view has a menu and keys of its own (reload, print, save, find), which have no place in an app. The canvas does not show this.
- What has the keyboard has a ring, 2 wide, and its colour is ours: `c.ink` on a page, `c.f.ink` on the frame, `c.f.fieldInk` on the field to connect. Left to the system it can be black in dark mode. It is inside the edge of rows, fields and tools, and around buttons, tick boxes and switches, which have a colour of their own. Two things have none: the picture of the other device, which has the keyboard for the whole session, and a title or dialog that is only read out when it appears. The canvas shows the ring of the browser.
- Nothing moves by itself, except the bar while connecting.

## 4. Words

- Say what happens, in the shortest normal sentence. Sentence case. British spelling.
- One name for one thing, everywhere:

| Say | Not |
| --- | --- |
| Connect | start a session, remote in |
| End session, End, End all (the device that is seen) | kick, terminate, stop hosting |
| Disconnect (the person who controls) | close, exit |
| Controls, Watches; Only watching (on the watcher's side) | full access, view only |
| Let in without asking; Make it ask | trusted device; revoke, ask again |
| Who can connect; with a password | attended and unattended access |
| Sound; Hear what this computer plays; Share the sound | audio, system audio, loopback |
| On your network; Saved | online, offline, nearby, remembered |
| This computer, This phone | local host |
| Forget this device | delete |

- Never on a screen: host, viewer, peer, fingerprint, handshake, protocol, token.
- A problem has a title (what happened) and one line (what to do). It does not apologise and does not blame.
- A second line exists only if it tells something new. Delete lines that explain the obvious.
- Three dots at the end of a button mean that a question or another window follows: "Forget this device…".
- Time in a list: "08:40" today, "Mon" this week, "16 Dec" before that. In the log: "Today 09:14", "Yesterday 17:52", "18 Dec 16:03". Alone on a page, in full: "Today at 08:40", "Monday at 15:22", "18 December at 08:02".
- Use the name of a device. Use its address only when there is no name.
- The app is called `{{ b.company }}`, never "CrossDesk", also in sentences.

Sentences that more than one screen shows are written once: in `src/words.js`, or at the top of `src/parts.py`.

Notices drawn by the system:

| When | Title | Text | Button |
| --- | --- | --- | --- |
| Someone asks | Karim's PC wants to connect | Open *company* to allow or decline. | |
| Computer: someone connected | Ana's laptop is connected | It can use the mouse and keyboard, and hear this computer. *or* It can use the mouse and keyboard. *or* It can watch and hear. *or* It can only watch. | |
| Computer: started at sign-in | *Company* is running | It started when you signed in. Open it from the tray. | |
| Phone: others can reach it (stays) | Others can reach this phone | Open *company* to change who can connect. | Turn off |
| Phone: someone is connected (stays) | Ana's laptop is connected *or* 3 connected | It can tap, type and hear. *or* It can tap and type. *or* It can watch and hear. *or* It can only watch. *or* 1 controls, 2 watch | End session *or* End all |
| Phone: the list of files is open during a session (goes with it) | Connected to Studio | Choose the files to paste there. | |
| Phone: Android stopped it | Nobody can connect any more | Android stopped sharing this screen. Open *company* to turn it on again. | |

Some messages have no screen on the canvas:

| When | What it says |
| --- | --- |
| No network | The row of the own address: "No network" |
| The app cannot start | "*Company* could not start. Open it again. If this keeps happening, install it again." |
| Connecting to a device that asks nobody, without a password | "Studio needs its password" and "Nobody is asked there. Only the password lets you in.", with the field for the password |
| A password was typed for a device that has none | "Studio has no password" and "Someone there has to let you in.", with "Ask to connect" |
| Nobody is asked there and no password is set | "Studio lets nobody new in" and "It has no password, and nobody is asked there. Someone there has to change who can connect.", with "Try again" |
| Four people are connected there, or somebody else is asking | "Studio is busy" and "Someone else is asking there, or too many people are connected. Try again in a moment.", with "Try again" |
| Waiting for someone at a device that has no password | As on the canvas, without "Or type its password" |
| The app has no video codec and cannot get it | "The picture cannot be shown" and "The video part of *Company* is missing on this computer. Connect it to the internet once, then try again.", with "Try again" and "Close" |
| Another program uses the port | "Others cannot connect" and "Another program uses port 46464. Choose another port in the settings." On a phone: "Another app uses port 46464. Close it and try again." |
| Switching the sound, the clipboard or files on for a connected person while the settings switch it off | The switch goes back, and below it "This is switched off in the settings, for everyone." |
| Why there is "No sound" | "Studio has no sound output", as on the canvas. If the two devices show each other: "You hear Studio only while it does not hear you". If recording fails: "The sound of Studio cannot be recorded". If the network cannot carry it: "The network is too slow for sound now" |
| The session starts while a password is being typed | "Click the picture to type there", a button on the picture. The keyboard stays here until then, so that the password does not go to the other computer |
| Android does not show the notices of the app, but others can connect | On "Who can connect": "Notices are off" and "Outside this app, nothing shows who is connected or who asks.", with "Allow notices" |
| Android: another app lies over the question of a visitor | In the question: "Another app covers this question" and "Close it first, then answer." The buttons do nothing until then |
| iPhone: iOS does not let the app look for devices | On the first page: "This iPhone may not look for others" and "Allow the local network for *Company* in the settings of the iPhone.", with "Open settings". On an iPad it says "iPad" |
| A paste of copied files is on its way | The line of a file, with the first name and the rest: "Plans and 2 more". It goes away by itself when everything has arrived |
| A paste did not finish | "Not everything arrived. Copy and paste it again." |
| Ctrl+V in the picture, but the files cannot go there | One line, "Files were not pasted", and why: "Studio does not allow files. Someone there can change that.", "“Clipboard” is off in this window. Switch it on and copy them again.", "Studio has an older *Company*. Use “Send a file”, or update it there.", "A phone cannot take pasted files. Use “Send a file”.", "Studio cannot take pasted files. Use “Send a file”.", "Studio does not share its clipboard. Someone there can change that.", "Studio does not let you control it. Someone there can change that.", "Copy them again: only files copied during the visit are shared." or "Links cannot be copied. Copy the files." The line goes away when a paste works |
| More than 10,000 files were copied | "Too many files at once" and "Copy at most 10,000, or put them into one ZIP file." |
| The folders have too long names for Windows on the other side | "Folder names are too long" and "Windows has no room for them. Put the files into one ZIP file." |
| Something in a copied folder cannot be opened | "Not everything can be read" and "Something in the folder cannot be opened. Copy only what can." |
| A paste in the activity log | "Files received, 12 files, 48 MB" or "Files sent, 12 files, 48 MB", without names |
| Phone: the row in "More" for files | "Paste files from this phone…". Only while the person controls a computer |
| Phone: files are chosen | "3 files are ready" and "Open a folder on Studio, then tap Paste.", with "Paste". With one file: "1 file is ready" |
| Phone: files were copied on the computer | "3 files copied" and "On Studio, 48 MB", with "Save" |
| Phone: files are on their way | The name of the first and the rest, "contract.pdf and 2 more", then "Sending, 12 of 48 MB" or "Coming in, 12 of 48 MB", with "Cancel". Below it: "Keep *Company* open until this is done." |
| Phone: files have arrived | "48 MB, saved in Downloads, folder *Company*", on an iPhone "in Files, folder *Company*", with "Show" |
| Phone: files cannot go to the computer | "Files were not pasted" and why, as in the picture on a computer. Other words than there: "Switch on “Share the clipboard” first." and "Studio has an older *Company*. Update it there first." |
| Phone: files stopped on the way | "Not all files arrived", with one file "The file did not arrive". Why, with "Paste" or "Save" if another try can help: "Keep *Company* open until they are there.", "It was stopped on Studio.", "Studio did not take all of them." (somebody skipped a file there), "Studio does not give them now. Unlock it, then tap Save again.", "A file was changed on Studio. Tap Save again.", "site-walk.mp4 cannot be read. Choose the files again." or "… Copy the files again." Where the text says "tap Save again" and there is no button any more, because something else was copied on the computer, it says "copy the files again" |
| Phone: no room | "Files were not saved" and "They need 1.4 GB. Only 620 MB are free here. Make room first." If it only shows while saving: "This phone cannot save more. Make room, then tap Save again." |
| Phone: the connection was lost while files were on their way | Below the text of the page: "Not all files arrived. Keep *Company* open until they are there." |

On a phone, the lines about files cover at most the lower half of the picture, so that the folder for them stays visible. If they need more room, they scroll.

## 5. The screens and their data

`src/boards.py` lists every screen with the state it shows. Each app has all its states inside, so a screen is only an app plus some values.

| App | Screens |
| --- | --- |
| `desktop` (Main) | This computer; another computer; first start; finding; cannot be shared; someone asks; one, several, and files during a visit; let in without asking; password; forget; activity; settings |
| `session` | All 16 messages before and after a session; live; view, keys, files; only watching; no sound; a phone; full screen |
| `phone` | The same for Android, on pages and sheets, and a session held sideways. For iPhone without ID, visitors and activity, because an iPhone cannot be shared |
| `tray` | What the system shows while the app is closed: tray menu and notice on a computer, the notices on a phone |
| `brand_page` | Where a company sets its brand and sees the result |

Not every state has its own board. The switches in the canvas's panel show the rest: "state" (session window) and "screen" (phone) go through all messages, "people" from 0 to 4 visitors, and every screen has "brand" and "dark".

Where the shown facts come from: the core makes one `Overview` (`crates/cdrp-app/src/overview.rs`), and every page draws a part of it.

| On the screen | In the `Overview` |
| --- | --- |
| Own ID, name, system, address | `here`. With several addresses, one row each. On a phone the address is in Settings |
| On your network | `devices.near` |
| Saved, last time you connected | `devices.saved`: saved devices that are not on the network now |
| Let in without asking | `devices.trusted`, with what each may do and when it was last here; `devices.none_trusted` while there is none |
| Connected now (4 at most) | `people` |
| Visits, chart, activity | `activity`, from the last 1,000 entries of the log. A visit is a "Session started" and the "Session ended" of the same session. Entries from before 1.4.0 do not name the session: there it is the next end of the same device. The log only covers visits **to** this device |
| Files | `files` |
| During a session | Not in the `Overview`: `RemoteScreen` and `SessionNews` |

"Who can connect" is one choice made of three settings:

| Choice | Hosting | People may ask | Password set |
| --- | --- | --- | --- |
| Anyone I allow | on | yes | no |
| Anyone I allow, or with a password | on | yes | yes |
| Only with a password | on | no | yes |
| Nobody | off | | |

Hosting on, nobody may ask and no password set is possible in old settings: show "Only with a password" and say in the password row that none is set yet.

On Android every choice but "Nobody" makes Android ask its own question. If the person says no, the choice goes back to "Nobody" and the page says so. The same happens without a question after a restart of the phone, or when Android stops the sharing.

The messages before and after a session (`NOTES` in `src/words.js`) and their reasons in the core: `noanswer` ConsentTimedOut, `declined` ConsentDenied, `password` AuthenticationFailed, `toomany` TooManyAttempts, `unreachable` Unreachable, `noscreen` ScreenUnavailable, `version` VersionMismatch, `removed` DeviceRevoked, `different` HostIdentityChanged, `notproven` HostNotVerified, `failed` ProtocolViolation, `ended` ended here, `endedthere` HostDisconnected, `lost` NetworkLost. Not on the canvas (section 4): Busy, and what the viewer finds out by itself, NoPassword, NoWayIn and NoDecoder.

## 6. The brand of a company

A company fills in one small file. Only the name is required.

```json
{
  "name": "Fennick Logistics",
  "logo": "fennick.svg",
  "color": "#F06A1D",
  "frame": "#1E2B33",
  "corners": 2,
  "font": "Barlow",
  "headingFont": "Barlow Condensed",
  "help": "Depot IT, 0113 496 0021",
  "privacy": "fennick.example/privacy",
  "can": "both"
}
```

| Value | Without it | Notes |
| --- | --- | --- |
| `logo` | The name alone | A one-colour symbol shown beside the name, or a wide logo that replaces both. The tray shows the symbol; without one, a plain small screen. An SVG file of filled paths: lines and other shapes must be converted to paths first, and the log says so |
| `color` | CrossDesk's | Any colour, also very light or very dark |
| `frame` | `light` | `light`, `grey`, `color` (the main colour) or any colour |
| `corners` | 6 | 0 to 16 |
| `font`, `headingFont` | Each system's own | The company needs the licence for its font |
| `help` | Not shown | One line |
| `privacy` | Not shown | The address of a web page. Without `https://` it is added |
| `can` | `both` | `connect`: only connect to others, so nothing about visitors is shown. `help`: only get help, so there is no field and no list of devices |

What every brand shares: section 2, the layout and the words.

- **To change how CrossDesk itself looks,** change its entry in `COMPANIES` in `src/brand.js`. Nothing else.
- **Never solve a brand problem in a screen.** If a colour looks wrong, improve the rule in `src/brand.js`, so that every company gets the better result.
- **Orange, gold and yellow** brands get other colours for their device screens (`looksLikeLive`), so that amber still stands apart.
- **To try a company:** use the brand page on the canvas. To keep it, add it to `COMPANIES` in `src/brand.js`, its name to `BRANDS` and a new font to `FONTS` in `src/parts.py`. If the check then says that `Brand` is too high for its frame, raise the last number in `src/brand_page.py`.
- **The five example companies are invented** and extreme on purpose: a dark frame, a serif font, square corners, a very light colour, a very long name. Keep them for the checks. Do not put a real company's logo there without its permission.
- **To add a new brand value:** give it a default that keeps every brand as it is, add it to `brandOf`, to the brand page and its file, to the table above, and to one example company.
- **Where the apps read it:** a folder with `brand.json`, the logo and the fonts. On Windows the folder `brand` beside the program, on Linux `/etc/crossdesk/brand`; both need administrator rights, so no other program can give the app a false name. In a phone app it is put in when the app is built, from `apps/android/app/src/main/assets/brand` or `apps/ios/Brand`. To try one on a computer, start the app with the environment variable `CROSSDESK_BRAND` set to the folder, for example `docs/brands/fennick`.
- **Fonts in that folder** are called like the font: `Barlow.ttf` if one file has every weight, otherwise `Barlow-400.ttf` and `Barlow-600.ttf` (`.otf` works too). Without files the font must be installed on the computer.
- **A mistake in the brand file** never stops the app: it starts with CrossDesk's own brand and writes the reason to its log.
- **What a brand file cannot change:** what the system shows outside the app. The app's name, icon, installer, app ID, signing and update address need one build per company.
- The symbol on the screens is a one-colour version of the current CrossDesk icon. The icon files of the apps are unchanged.

## 7. How to change the design

| The owner wants | Change |
| --- | --- |
| Another look for CrossDesk itself, or a company's brand | Section 6. No screen changes |
| Other words | The text in `src/`, everywhere it says the same, and the table in section 4 |
| Everything calmer, larger or closer together | The shared styles and parts in `src/parts.py` and at the top of `src/phone.py`, and the sizes in section 3. Not screen by screen |
| A new fact, button or screen | "A new kind of data" and "A new screen" below |
| A screen less | Its line in `BOARDS` and its name in `PAGES`; take its file off the canvas |
| "This looks bad", without a reason | Look at the picture, compare it with section 1 and the list of signs in section 8, say in one sentence what you think is meant, change it, and show before and after |
| The design in the real app | Section 9 |

1. **Understand.** Read the owner's message again. Change what was asked, everywhere it applies, and nothing else. Do not ask what this file already answers. If you find another mistake on the way, fix it when it breaks section 2 or is on the screen you are changing; otherwise only tell the owner.
2. **Look for hand edits.** The owner can edit the canvas directly. Ask for its live version (`get_artifact`). If it is the one noted below, nobody did. If it is another one, compare. The number can also change without an edit, and then the comparison prints nothing. Save the canvas's files (`list_files`, then `read_file` with `paths`) into a folder, and compare them with the last commit:

   ```bash
   sent=$(mktemp -d) && git archive HEAD docs/design | tar -x -C "$sent"
   python3 "$sent/docs/design/src/make.py"
   diff -r FOLDER_WITH_THE_CANVAS_FILES "$sent/docs/design/build"
   ```

   What differs in more than spaces, order or quotes is the owner's: put it into `src/` first. Never overwrite it.
3. **Change the source.** Use the parts in `src/parts.py` and `src/phone.py` before you write new HTML. If a pattern or a sentence appears a second time, make it a part. `$name` is filled in by the build, `{{ name }}` by the screen's `.js` file. An element can use `onClick`, `onChange`, `onSubmit`, `onMouseEnter` and `onMouseLeave`.
4. **Format and check.** The last command must end with "All checks passed."

   ```bash
   black -q -l 100 docs/design
   npx --yes prettier@3 --print-width 100 --write "docs/design/{src,check}/*.js"
   docs/design/check/all.sh
   ```

5. **Look** at every screen you changed, in every brand, light and dark. This puts them into `docs/design/build/pictures/` (every build empties that folder):

   ```bash
   node docs/design/check/render.js Computer --brands
   ```

   Then go through section 8.
6. **Update the canvas** (below) and look at it there. The checks use a simple stand-in for the program that shows the canvas, so they are not the last word.
7. **Write it down.** Update this file when a rule, a screen, a word or a brand value changed, and `.agent/memory/PROGRESS_LOG.txt`. Commit with a Conventional Commit such as `docs(design): …`. Do not commit `build/`.
8. **Tell the owner** what changed on the screens in plain words, show pictures, and name what is not checked or not possible yet.

**A new screen:** first ask whether a row or a state of an existing page is enough. If not: add the state to the app (`.py` for how it looks, `.js` for its values), one line to `BOARDS` and its name to `PAGES` in `src/boards.py`, and its steps to `check/clicks.js`. Do computer, Android and iPhone together. If one is left out, say why in a comment beside the line in `BOARDS`.

**A new kind of data:** first find where the app gets it, and add it to the table in section 5. If the app does not have it, draw it only when the owner asked for it, and tell the owner that the app has to learn it first.

**Updating the canvas with Claude's artifact tools:** the slug is `49c0160a-48ec-4d2c-a56a-bda5c37a42ea`. Never create a second canvas. **On it now: version `1798064375-1f3c`, built from the sources in this commit.** Write the new version here each time and commit the sources in the same piece of work, so that the canvas and the last commit always show the same. To update it, get the current version with `get_artifact`, then call `publish_files` once with `mode: "patch"`, that `base_version`, and every changed file of `build/` as `project/<file name>`, `canvas.json` included. Files of removed screens go into `remove`. If it is refused because it "would undo recent changes": when the live version is still the one you sent last, those lines are your own, so send it again with `!` after the version. Otherwise somebody else changed the files: read them again and go back to step 2. To see the canvas as the owner does, use the `artifact-emulator` skill. The canvas stays private; only the owner shares it.

## 8. The checks

| Command | Finds |
| --- | --- |
| `check/rules.py` | In the sources: fixed colours, fonts, text sizes, weights or company names; lines; capital letters; hidden focus; a company or font that is not listed |
| `check/contrast.js` | Pairs of colour roles that cannot be told apart, in 1,206 brands, light and dark |
| `check/render.js` | On the finished screens: text that cannot be read, is cut or does not fit; buttons that are too small; fields that cannot be seen; missing values; technical words; the wrong company name. With `--brands` in every brand (and for a company that gave only its name), light and dark. With `--small` in the smallest window and on a small phone, with `--long` also with names of 64 characters |
| `check/clicks.js` | The same after every click of about 50 small stories, and buttons, choices and fields that do not do what they should. Change its steps when you change what a screen does |

They cannot see whether something is beautiful, clear or true. They also do not test a screen reader, text made larger in the system, or a language other than English. Nobody has tested these three yet.

If a check fails, fix the design. Do not loosen the check, and do not add an exception, without the owner's yes.

By eye, for every screen you changed:

- [ ] Is it clear within a few seconds what this is and what to do?
- [ ] Is there exactly one strong button, and is it the most likely next step?
- [ ] Could a line of text, an icon, a box or a colour go without losing anything? Then remove it.
- [ ] Is every fact real, and does the same thing have the same name everywhere?
- [ ] Is "Connected now" easy to see and still calm, with one person and with four?
- [ ] Does it work in dark mode, with a dark frame, and with a long company name?
- [ ] Can it be used with the keyboard alone, and does every field have a name?
- [ ] On a phone: does it also work held sideways?

Signs of AI-made design. If you see one, redo it:

- purple or blue gradients, cream paper with a serif font, near-black with one neon colour
- everything in cards with the same corners and shadow; coloured bars at the side of a card
- small capitals above titles, dots or arrows between words, "Label: slogan" headings
- pills and badges everywhere, dots that blink, icons beside every word
- giant numbers without a reason, texts that praise the product, invented statistics
- the same weight for everything, so nothing leads the eye

## 9. The design in the apps

ADR-012 and ADR-015 say how: every system keeps its native screens, and everything that is not layout lives once in the core. Look for the thing you want to change here:

| What | Design | Core | Desktop | Android, iOS |
| --- | --- | --- | --- | --- |
| Brand file and its defaults | `brandOf` in `src/brand.js` | `cdrp-presentation/src/brand.rs`, `logo.rs` | `src/look/` | the folder `look` or `Look` of the app |
| Colour roles | `colorsOf` in `src/brand.js` | `roles.rs`, `color.rs` | CSS variables, set by `applyLook.ts` | the same folder |
| Words, messages, notices, times | `src/words.js`, `src/parts.py`, `src/tray.js` | `words.rs`, `notes.rs`, `notices.rs`, `time.rs` | headings and buttons of one page only | the same |
| Lists of people, devices, activity and files | `src/data.js` | `people.rs`, `devices.rs`, `activity.rs`, `transfers.rs` | `src/features/main` | one folder for each page |
| Who can connect, settings, connecting | the `.js` file of the app | `crates/cdrp-app` | | |
| Pages and sizes | `src/desktop.py`, `src/session.py`, `src/phone.py` | | `apps/desktop/src` | `apps/android`, `apps/ios` |
| Tray and system notices | `src/tray.py` | `notices.rs` | `src-tauri/src/tray.rs`, `listeners.rs` | the lasting notice on Android |

To change something in the apps:

1. Change the design first (section 7), so that the owner can see it before it is built.
2. **A colour rule:** change `src/brand.js` and `roles.rs` in the same way, then run `node docs/design/check/core_colors.js --write` and `cargo test -p cdrp-presentation`. The first writes the colours of the 1,206 brands of `check/contrast.js` into a list, the second compares the core with that list. CI runs only the second, so without the first nobody notices a change of `src/brand.js`.
3. **Words, times, lists, rules:** change the core with a test. Then every app has it.
4. **Layout:** change it on every system in the same piece of work, or say why one is left out.
5. The desktop pages can be looked at without the app: `pnpm dev` in `apps/desktop` shows them in a browser with sample data that the real backend wrote. Compare them with the pictures of `check/render.js`. `docs/TESTING_STRATEGY.md` lists the other tests.
6. Keep the rules of `.agent/instructions/02_PROJECT_ADDENDUM_CROSSDESK.txt`: domain without I/O, permission checks on the host, no secrets in logs.

What differs between the canvas and the apps, on purpose:

- "Other mouse pointer" in the menu "View" and in "More" is there for every computer on the canvas. The apps show it only when the other computer can hide its pointer (ADR-018), so not for Linux with X11 or for CrossDesk 1.4.0 and older.
- Asking for permission and the page of a connected person have one more entry at the end, "Send and receive files", because the app has always had that right. It is not ticked by default.
- The canvas always says "Asks you each time" on the page of a device, and "Everyone is asked" while no device is let in without asking. The apps say what the choice "Who can connect" really means: "Needs the password" and "Everyone needs the password" with "Only with a password", "Cannot connect" and "Nobody can connect" with "Nobody".
- The picture `Session-Keys` still shows "Security screen, Ctrl Alt Del" for a Windows computer. The apps offer it only for Linux, because Windows ignores Ctrl Alt Del from a program.
- On a phone others can tap only while the accessibility service of the app is on. While it is off, everybody who is connected is shown as watching, whatever they were allowed. The page of a person who may tap then has the block "Others can only watch" of the page "Who can connect" below its switches, which the canvas does not show there.

Not drawn, because the app cannot do it: a phone that sends a file to a visitor, being connected to an iPhone, a button inside a notice on a computer. "Connect before anyone signs in" exists only on Windows, so only Windows shows it.

## 10. Where it comes from

Read these again when a new kind of screen is needed, and look at real products before you invent something.

- Windows: [typography](https://learn.microsoft.com/en-us/windows/apps/design/signature-experiences/typography), [list and details](https://learn.microsoft.com/en-us/windows/apps/develop/ui/controls/list-details), [settings pages](https://learn.microsoft.com/en-us/windows/apps/design/app-settings/guidelines-for-app-settings)
- Apple: [branding](https://developer.apple.com/design/human-interface-guidelines/branding), [colour](https://developer.apple.com/design/human-interface-guidelines/color), [typography](https://developer.apple.com/design/human-interface-guidelines/typography)
- GNOME: [boxed lists](https://developer.gnome.org/hig/patterns/containers/boxed-lists.html), [sidebars](https://developer.gnome.org/hig/patterns/nav/sidebars.html)
- Google: [colour roles](https://developer.android.com/design/ui/mobile/guides/styles/color), [Google Account redesign](https://9to5google.com/2025/07/16/google-account-expressive-redesign/)
- Accessibility: [size of targets, WCAG 2.2](https://www.w3.org/WAI/WCAG22/Understanding/target-size-minimum.html)
- Remote desktop apps: [UltraViewer](https://www.ultraviewer.net/EN/200000124-ultraviewer-remote-desktop-software-5-important-features.html), [UltraVNC viewer](https://uvnc.com/docs/ultravnc-viewer/71-ultravnc-viewer-gui.html), [VNC Viewer](https://magazine.raspberrypi.com/articles/vnc-raspberry-pi), [AnyDesk custom clients](https://support.anydesk.com/docs/create-custom-client)
- [Signs of AI-made design](https://supercharge.design/blog/60-signs-of-ai-slop-in-ui-design)
