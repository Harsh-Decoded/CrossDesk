# ADR-018: The mouse pointer is drawn by the host, for each viewer that wants to see it

Status: Accepted (2026-12-23, by the owner with the answer to Q-013)

## Context

In a session two arrows are on the screen: the viewer's own, and the one in the picture of the other computer, which follows a moment later. The owner wants to be able to hide the second one. Until now the pointer was a fixed part of the picture on Windows and Wayland.

## Problem

- Who leaves the pointer out, the host or the viewer?
- Several viewers can look at one computer, and each chooses for itself.
- Hosts up to 1.4.0 end the session when they get a control message that they do not know.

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
- **Windows:** Windows Graphics Capture takes the choice only at the start of a capture, so the capture starts again. It exists since Windows 10 version 2004. If the start fails, GDI takes over, whose picture never has a pointer.
- **Wayland:** the portal is asked for the pointer as metadata. The PipeWire thread keeps the newest picture, place and shape, and each viewer's thread draws the pointer into its own copy, or not (`linux/live_screen.rs`, `linux/pointer.rs`). If the desktop offers no metadata, it draws the pointer into the picture as before, and there is no choice.
- **One PipeWire stream for each shared screen**, used by all its viewers. With one stream for each viewer, GNOME 46 sent no more pictures to anybody as soon as a second one was there. The shape of the pointer also comes only once, so a later viewer needs what an earlier one was told.

## Consequences

- Moving the pointer on Wayland no longer makes GNOME record the whole screen again. The host copies the last picture for each viewer instead.
- An empty pointer shape means that an app hides it. GNOME without a real monitor also starts with an empty shape; until the first real one, CrossDesk draws a plain arrow.
- X11 has no pointer in the picture at all, as before (KI-28).
- The shape of the viewer's own arrow stays an arrow. If it should follow the other computer one day, the second alternative above is the way, and the Wayland adapter already has the data.

## Security implications

- No new access: a viewer can only take the pointer out of its own picture. The host logs the change with the session ID, without an audit entry.
- The pointer's picture comes from the desktop. Its size and format are checked before it is read, and drawing cuts it off at the edges.
