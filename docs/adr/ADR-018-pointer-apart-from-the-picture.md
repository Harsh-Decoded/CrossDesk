# ADR-018: The mouse pointer is drawn by the host, for each viewer that wants to see it

Status: Accepted (2026-12-23, by the owner with the answer to Q-013)

## Context

In a session two arrows are on the screen: the viewer's own, and the one in the picture of the other computer, which follows a moment later. The owner wants to be able to hide the second one. Until now the pointer was a fixed part of the picture on Windows and Wayland.

## Problem

- Who leaves the pointer out, the host or the viewer?
- Several viewers can look at one computer, and each chooses for itself.
- Hosts up to 1.4.0 end the session when they get a control message that they do not know.
- On Wayland the desktop draws the pointer, or tells where it is and what it looks like (metadata). That is fixed for a whole portal session. With metadata, GNOME before version 50.5 can record nothing while a window fills the screen ([Ubuntu bug 2175542](http://www.mail-archive.com/desktop-bugs@lists.ubuntu.com/msg836322.html), [the same in RustDesk](https://github.com/rustdesk/rustdesk/issues/16313)). When the desktop draws the pointer, this happens only while the app in that window hides it.

## Considered alternatives

- The viewer hides it. It cannot: the pointer is part of the video.
- The host sends the pointer's place and shape beside the video, and every viewer draws it. This also makes it possible to give the viewer's own arrow the right shape. It needs a new stream, drawing code in three viewers, and a way to keep it in step with the video. Nobody asked for it yet.
- The host leaves it out, for the viewer that asks for it.

## Decision

The host leaves it out.

- `SessionStarted.can_hide_pointer` says that the host can do it. Only then does the viewer send `ShowPointer{shown}` and offer the choice. `protocol_version` stays 1.
- The choice belongs to one viewer and one session on the host. It needs no permission, because it only takes something out of the picture. The viewer remembers it in its settings (`show_other_pointer`) for every computer.
- Who may only watch always sees the pointer, because without it nobody can follow what the other person points at. The viewer's core decides that (`cdrp-application`, `viewer/session.rs`), so no app can forget it.
- The ports `ScreenCapture` and `VideoSource` have `can_hide_pointer` and `show_pointer`. Their defaults say "cannot", so an adapter without a pointer needs no code.
- **Windows:** Windows Graphics Capture takes the choice only at the start of a capture, so the capture starts again. It exists since Windows 10 version 2004. The new capture starts before the old one stops, so a failure changes nothing.
- **Wayland, as long as nobody hides the pointer:** the desktop draws it, as before. Nobody who does not use the choice gets the GNOME fault above more often.
- **Wayland, as soon as a viewer hides it:** a second portal session, with the pointer as metadata, takes the place of the first (`PortalHub::take_pointer_out`), and all viewers go on in it until the last one leaves. The person at the host is not asked again, because the restore token of the first one is used. So the host offers the choice only if the desktop knows metadata and gave a token (GNOME: "Remember This Selection", ticked by default). The PipeWire thread keeps the newest picture, place and shape, and each viewer's thread draws the pointer into its own copy, or not (`linux/live_screen.rs`, `linux/pointer.rs`).
- **One PipeWire stream for each shared screen**, used by all its viewers, because the desktop tells the shape of the pointer only once, and a later viewer needs what an earlier one was told. For the same reason all screens of a portal session have one newest shape together.
- **One PipeWire connection for each stream.** Copies of one connection (`dup`) take each other's messages: that froze the picture as soon as a second viewer came, up to 1.4.0.
- **If the pointer cannot be hidden** although the host said so, the picture goes on as it was, the host logs the reason, and the session stays.

## Consequences

- After somebody hid the pointer, a window that fills the screen of a GNOME before 50.5 can stand still for all viewers, until the last one leaves (KI-33). Taking the pictures as DMA-BUF instead of shared memory would avoid it. That needs a real graphics card to build and test, so it is a task of its own.
- While the pointer is metadata, the host copies the last picture for each viewer when only the pointer moves.
- An empty pointer shape means that an app hides it. GNOME without a real monitor also starts with an empty shape; until the first real one, CrossDesk draws a plain arrow.
- X11 has no pointer in the picture at all, as before. Neither has GDI, which takes over on Windows where Windows Graphics Capture cannot start (KI-28).
- The shape of the viewer's own arrow stays an arrow. If it should follow the other computer one day, the second alternative above is the way, and the Wayland adapter already has the data.

## Security implications

- No new access: a viewer can only take the pointer out of its own picture. The host logs the change with the session ID, without an audit entry.
- The second portal session shares the same screens as the first. If the desktop answers with others, it is closed again and the pointer stays.
- The pointer's picture comes from the desktop. Its size and format are checked before it is read, and drawing cuts it off at the edges.
