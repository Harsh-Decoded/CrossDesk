# ADR-013: Connecting to a Windows PC before anyone signs in

Status: Accepted (compiles and is unit tested; not yet run on a real Windows PC)

## Context

The host runs inside the CrossDesk app of the signed-in user. After a restart, or after the user signs out, no app is running, so nobody can connect, even with the unattended password. The lock screen is different: the user is still signed in and ADR-011 already covers it.

## Problem

Something must accept viewers while no user is signed in. Only a SYSTEM process can show and control the sign-in screen. ADR-011 kept the network out of SYSTEM processes on purpose; this feature cannot.

## Considered alternatives

- Run the whole host as a SYSTEM service all the time. One code path, but every session, also the ordinary ones, would then pass through SYSTEM, and the clipboard and file transfer would run as SYSTEM.
- Put the host in the service and keep only the windows in the app. The largest change, and the same drawback.
- A separate, small host that runs as SYSTEM only while nobody is signed in, and is off unless the owner switches it on.

## Decision

The third option.

- `crossdesk-service.exe --sign-in-host` is the *sign-in screen host*. The service starts it in the session that owns the screen while nobody is signed in there, and only if the owner switched on "Let people connect before anyone signs in" (off by default).
- It works from copies of the app's `settings.json`, `device.key` and `trusted_devices.json`. It is therefore the same device to viewers (same device ID, no "identity changed" warning) and lets in the same people.
- The app hands these copies to the SYSTEM agent over the existing pipe (`AgentRequest::SignInAccess`). The agent checks them and stores them in the service account's own data folder, inside the SYSTEM profile, which only SYSTEM and administrators can open. The app sends fresh copies when it starts, when settings or the password change, and when a trusted device is removed.
- When someone signs in, the host ends its sessions with a goodbye and exits; the service stops it by force after 5 seconds if it has not. The signed-in user's app is the host from then on, so the viewer connects again.
- The program moved from `cdrp-platform` to its own crate, `crates/crossdesk-service`, because it is now a composition root (transport, storage, discovery) and no longer only an adapter.

## Consequences

- A helper can restart a PC, or reach it after a power cut, and sign in.
- Signing in ends the session; the viewer must connect again. For this the app must start at sign-in ("Start CrossDesk when I sign in").
- A device trusted during a session reaches the sign-in screen host only after the app starts again or its settings change.
- Sessions at the sign-in screen are recorded in the service's own activity log, not in the app's Activity page.
- The installers add an inbound firewall rule for `crossdesk-service.exe` (UDP, private and work networks, not public ones).
- The service writes `service.log` in its data folder, because none of this can show a window.
- Uninstalling (not updating) always removes the service's data folder, with its copy of the device key.

## Security implications

- A SYSTEM process now reads untrusted network data (QUIC, protobuf, SPAKE2). This is the main cost. It is limited by: off by default; running only while nobody is signed in; the same memory-safe, fuzzed parsers as the app; no `unsafe` outside the Windows adapters.
- Only the unattended password and trusted devices are accepted. There is nobody to answer a request, so attended requests are refused (`sign_in_policy`).
- Clipboard and file transfer are switched off: there is no user whose clipboard or files could be shared, and a SYSTEM process must not write files a remote person chose.
- Reaching the sign-in screen is not signing in. The viewer still needs a Windows account password, as someone at the keyboard would.
- The device key is copied to a second place. That folder is readable only by SYSTEM and administrators, who can already read every user's files.
- Any user of the PC who can run the installed app can switch the feature on for their own device identity and password. They gain what they would have sitting at the PC: the sign-in screen.
- Password attempts are throttled as in the app, but the throttle starts empty each time the host starts.
- Ctrl+Alt+Del cannot be sent yet (it needs `SendSAS`), so PCs that require it at sign-in cannot be signed in to remotely.
