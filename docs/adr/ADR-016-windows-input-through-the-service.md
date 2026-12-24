# ADR-016: Remote input on Windows goes through the service

Status: Accepted (2026-12-23, by the owner with the answer to Q-016)

## Context

While Task Manager was in front on a Windows host, the visitor could not control anything, not even move the pointer.

Task Manager runs as administrator, the CrossDesk app as a normal program. Windows (User Interface Privilege Isolation) lets no program send input to a program with more rights. Tried on Windows Server 2025 with the real Task Manager:

- While a window of an administrator program is in front, all input of a normal program is dropped, wherever the pointer is.
- While a normal window is in front, clicks on a window of an administrator program that lies behind it are dropped.
- `SendInput` reports success every time, so the app cannot notice it.

ADR-011 already has a helper that may reach every window: the SYSTEM agent of `CrossDeskService`. The app used it for input only while the lock screen or a UAC prompt was showing.

## Considered alternatives

- Send input through the agent only while a window of an administrator program is in front or below the pointer. The app must then look at both windows before every event, and a case that it misses is the same fault again.
- Run the app as administrator. ADR-011 rejects this: file dialogs and a webview do not belong into a process with those rights.
- `uiAccess="true"` in the app's manifest. Windows accepts it only from a signed program, and the app is not signed (CD-012).

## Decision

The app sends all remote input to the agent, which calls `SendInput`. If the agent cannot be reached, the app calls `SendInput` itself, and normal windows can still be controlled.

- Everything in the app shares one connection to the agent, because the agent answers one at a time.
- The app waits at most 5 seconds for a reply, so that an agent that hangs does not end all control. It does not send an event again when only the reply is missing: a click or a key twice is worse than one that is lost. Only letting go of a key or button is done again.
- A connection that nobody uses for 10 seconds is closed. The service cannot start a new agent while the app still has the pipe of the old one.
- `crossdesk-service.exe` asks Windows for the real pixels of the screen (per-monitor DPI awareness). Without that, Windows told it smaller numbers on a scaled screen (125 %, 150 %), and it clicked beside the target.

Pictures stay as they are: Windows Graphics Capture in the app shows windows of administrator programs too.

## Consequences

- A visitor can use Task Manager and every other window of an administrator program.
- An event takes about 0.5 ms instead of 0.02 ms (median of 2,000 pointer moves, the longest took 2 ms).
- Without the service (stopped, or the app runs in a Windows Remote Desktop session, where there is no agent) these windows still cannot be controlled.

## Security implications

- Whoever may control the computer can now use windows of administrator programs that are already open. Before, a visitor could only answer UAC prompts and use the lock screen. The host still checks the session's permission before any input reaches the agent, and "watch only" stays watch only.
- The agent does not accept anything new, and from nobody new: the same requests, only from programs in its own folder (ADR-011).
