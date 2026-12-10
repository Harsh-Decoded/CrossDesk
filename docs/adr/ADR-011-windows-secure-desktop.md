# ADR-011: Windows secure desktop through a SYSTEM agent

Status: Accepted

## Context

Windows shows the sign-in screen, the lock screen and UAC prompts on the secure desktop (`Winlogon`). Only SYSTEM can read or control it. A remote helper who triggers a UAC prompt otherwise sees a frozen picture and cannot click "Yes".

## Problem

The CrossDesk app runs as the signed-in user and must stay that way: a whole app running as SYSTEM (with file dialogs and a webview) would be an easy privilege escalation.

## Considered alternatives

- Run the whole app as SYSTEM.
- Ask people to turn off the UAC secure desktop (weakens their machine).
- A small SYSTEM agent that does only capture and input, used only while the secure desktop is showing.

## Decision

`crossdesk-service.exe` is installed as the LocalSystem service `CrossDeskService`. It keeps one agent (`crossdesk-service.exe --agent`) running as SYSTEM in the session that owns the screen, restarting it when the session or signed-in user changes. The agent follows the input desktop and serves two requests over the named pipe `\\.\pipe\crossdesk-agent-<session>`: one GDI screen picture of a monitor area, or one input event. The app keeps using Windows Graphics Capture and SendInput, and switches to the agent only while it cannot open the input desktop itself.

## Consequences

Remote helpers can approve UAC prompts and use the lock screen during a session. GDI capture is slower than Windows Graphics Capture, but it is only used for these short moments. The installers (NSIS and MSI) register, start, stop and remove the service.

## Security implications

- The agent only captures and injects input; it has no network access and no UI.
- The pipe accepts local clients only, and its ACL allows only SYSTEM and the user signed in to that session. The first pipe instance is created with `FILE_FLAG_FIRST_PIPE_INSTANCE` so another program cannot claim the name.
- The agent makes SYSTEM the owner of the pipe, and the app checks that owner before sending anything, because input typed on the sign-in screen may be a password. Only SYSTEM can create an object owned by SYSTEM. (The app cannot ask who the server process runs as: Windows denies a normal user any access to a SYSTEM process.)
- The agent serves only programs installed in its own folder (under Program Files, writable only by administrators). Otherwise any program the user runs could approve UAC prompts through it. Residual risk: malware already running as the user could inject code into the CrossDesk process.
- Session permissions are still checked by the host service before any input reaches the agent.
- Messages are size-limited and validated (`agent_protocol.rs`, unit tested).
