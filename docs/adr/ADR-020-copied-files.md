# ADR-020: Files that are copied on one computer and pasted on the other

Status: Accepted (2026-12-23, by the owner with the answer to Q-015)

## Context

The owner wants to share files with the normal keyboard copy and paste. Until now a file needed the button "Send a file", went one at a time, and landed in the download folder. RealVNC does it between two Windows computers. CrossDesk does it with Windows and Linux on either side.

## Problem

- Somebody copies 20 GB and pastes them never, or an hour later, into a folder that only the file manager knows. So the contents cannot be sent when they are copied, and CrossDesk cannot write them itself.
- File managers wait a short time for an answer to a paste, and then give up.
- Files leave a computer, and names from another computer reach the file system of this one.

## Considered alternatives

- Fetch everything into a temporary folder first and then put the paths on the clipboard. It works on every system without new parts. But the person waits before the paste can begin, needs the space twice, and GNOME gives up after about 15 seconds.
- Catch Ctrl+V in the picture and send the files into the download folder. That is "Send a file" with another key: the files are not where they were pasted.
- Show the clipboard a promise, and fetch each file when the file manager reads it.

For Linux, the promise can be a folder in the file system (FUSE) or the drop protocol XDS, which only a few programs know.

## Decision

The clipboard holds a promise. The list of names goes to the other side when something is copied, the contents when the file manager reads them.

- **Windows:** a data object with `CFSTR_FILEDESCRIPTORW` and `CFSTR_FILECONTENTS`, which Microsoft documents for files that do not exist yet. Only parts of the `windows` crate that is in use already.
- **Linux:** a read-only folder for each list, only for this user, that shows the files of the other side. The clipboard gets the paths in it. GNOME's own remote desktop does the same. It needs the crate `fuser` (MIT) and the package `fuse3`, which Ubuntu's desktop has.
- **Phones** cannot do it with these ways. They are a part of their own (`.agent/briefs/CD-021_PART_2_PHONES.txt`).

What is the same on every system is in the core: which copy counts, who may have it, two files at a time in turns, 30 seconds of silence, stopping, progress and the log (`cdrp-application::copied_files`), and the rules for lists and names (`cdrp-domain::copied_files`). A system only watches its clipboard and shows the promise (`FileClipboardPort`), and reads local files (`LocalFilesPort`, `cdrp-storage`).

It needs the three rights that a visitor has already: control, clipboard and files. There is no new switch, because such a visitor can press "Send a file" on the controlled computer anyway.

Protocol: a side says in `Hello` and `SessionStarted` that it can give or take copied files. The protocol version stays 1, and nothing new is sent to a side that did not say so.

## Consequences

- Nothing is sent for files that nobody pastes, and nothing is stored twice.
- A paste that is running needs the connection until its end. It cannot be continued later: the file manager reports the file as failed.
- Cancel ends the paste, not the copy: the same files are offered again, so nobody has to copy them a second time.
- Nobody tells CrossDesk that a paste is over. It counts as over when all files arrived, or when nothing was read for 30 seconds. After something new was copied, a paste that is not complete may still go on for 10 minutes.
- A folder is copied whole or not at all. If something in it cannot be read, nothing is offered and the window says why, because nobody would notice a file that is missing after the paste.
- Programs that take files only as paths cannot take them on Windows, such as some mail programs. On Linux they can.
- On Linux without FUSE the feature is off, and everything else works. The log of the program says so.
- On Wayland it works in desktops that are built like GNOME. In others, such as KDE Plasma, it is off: a program there sees the clipboard only while it is in front, or needs a protocol of its own for files. With X11 it works in all of them.
- `libc` is now a direct dependency of `cdrp-storage`. It was in the build already.

## Security implications

- A list has names and the numbers of folders, never paths, so it cannot point out of itself. It is checked as a whole before the clipboard gets anything. Links and devices are left out where they are copied.
- Only what is copied during a session is offered. The viewer offers it only when the person goes into the window of that session, so another computer that is connected at the same time learns nothing. Files that came from another device are never passed on. A program that ends, or a clipboard manager that takes over its files, is not a new copy: files from before the session stay unknown to the visitor.
- GNOME offers copied files as text too, and keeps this text, the full paths, when the file manager is closed. The clipboard recognises it and never sends it.
- "Only when somebody pastes" is the behaviour of CrossDesk, not a protection: a changed program on the other side can read what was offered to it. The rights keep small what is offered, and the controlled computer writes each paste into its activity log. The visitor's computer does not: it has no log of what happens on the computers that it visits.
- A file is opened again for the paste, and must still be the same one, with the same size and time. So nobody can exchange it for a link to another file in the meantime.
- The folder on Linux is mounted read-only, without programs that gain rights, without devices, and is closed to other users.
- While the screen is locked, no new paste out of that computer starts.
