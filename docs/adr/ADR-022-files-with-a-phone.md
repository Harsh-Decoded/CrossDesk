# ADR-022: Files between a phone and the computer that it controls

Status: Accepted (2026-12-23, by the owner with the answer to Q-015, part 2)

## Context

ADR-020 lets people copy files on one computer and paste them on another. The owner wants phones to be covered too. A phone has no Ctrl+C for files, and apps on Android and iOS cannot put a promise of files on the clipboard that another device fills later.

Until now a phone could send no files at all. A file that arrived on an Android phone went into a private folder of the app, where nobody finds it.

## Problem

- How does somebody say on a phone which files to paste, and where?
- Where do files from the computer go?
- Android and iOS stop apps that nobody sees, and the list of files is another app.

## Considered alternatives

- "Send a file" on phones: the file lands in the download folder of the computer, not in the folder that is open. That is not what the owner asked for.
- The share menu of the phone, with CrossDesk as a target. It is useful, but it begins outside of a session. It can come later on top of this.
- Buttons in the session, with the messages of ADR-020 underneath.

## Decision

Buttons take the place of the keys. For the computer nothing is different: it sees a visitor that copies and pastes files.

- **To the computer:** the person chooses files in the phone's own list of files. That is the copy: the computer gets the names and sizes and puts the promise on its clipboard. "Paste" presses Ctrl+V there. So the files go wherever the computer can paste them.
- **To the phone:** somebody copies files on the computer. The phone shows how many there are. "Save" is the paste: only then contents travel.
- **Where saved files go:** Downloads, folder CrossDesk (Android, through MediaStore), or the folder of the app in Files (iPhone). On Android also the files of "Send a file". Files that older versions received are moved there once.
- **What decides is in the core.** `cdrp-application::copied_files::save` saves a list, `cdrp-app::phone` holds the lines that the person sees, `cdrp-presentation::phone_files` has its words. The apps draw the lines and implement two small interfaces of `cdrp-ffi`: `ChosenContents` reads a chosen file, `PhoneDownloads` writes a received one.
- **While the list of files is open** on Android, a foreground service of the type `shortService` keeps the visit alive, for about three minutes. It needs no new permission. iOS shows its list inside the app.

No new message and no new right: the rules of ADR-020 hold, and the phone needs control, clipboard and files, with "Share the clipboard" on.

## Consequences

- The app must stay open while files travel. The line says so.
- "3 files copied" also appears when somebody copies files only for use on the computer itself. CrossDesk cannot know what the person plans.
- Folders go only from the computer to the phone. The lists of files of both systems offer files, not folders.
- A phone that is being controlled does not take part. Nobody can paste into it: what an app on it accepts is for that app to decide.
- Saved files stay on an Android phone when the app is uninstalled, because somebody saved them on purpose. iOS deletes the folder together with the app.
- A deleted file, or one that is longer or shorter than it was, is noticed when it is read: the line says so, and nothing half stays on the phone. A chosen file with new contents of the same length is not noticed.
- The end of the visit lets go of everything: chosen files are closed, also while the page about the end is still open.

## Security implications

- The names of a list are checked by the core (ADR-020) before a folder or a file is made from them. The apps get single safe names, never paths.
- Nothing is replaced: a name that exists gets a number.
- Other apps do not see a file on Android before it is complete.
- On Android, saved files lie in a shared folder, as with a browser. Apps with access to all files can read them.
- The notice of the short service names the computer, as the notices of a shared phone do.
- No file name and no place goes into a log.
