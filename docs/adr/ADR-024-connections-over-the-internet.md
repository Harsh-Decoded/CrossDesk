# ADR-024: Connections over the internet through our own relay

Status: Proposed (2026-12-24). Accepted when the owner merges it. It is a plan: nothing of it is built, and each stage is approved on its own before it is built.

What a person sees, the rules with their numbers, and the stages are in `.agent/briefs/CD-025_RELAY.txt`, called "the brief" here. This record says how it works inside and why.

## Context

CrossDesk finds and connects devices in the local network only (KI-01). ADR-003 left "a TCP fallback or relay" to a later record, and the threat model has it out of scope. The owner now wants connections over the internet for an enterprise-grade product: as easy as today, very hard to break into, fast, on a small server, and without over-engineering.

## Problem

- Two devices behind home routers cannot reach each other. Something that both can reach has to help.
- A device ID is the first 60 bits of a hash of the device's key. It names a key but cannot be turned back into one.
- A stranger anywhere can now knock at a device. In the local network wrong tries are counted by IP address. Behind a relay the shared device sees none, and a new device key costs an attacker nothing.
- Many devices depend on the relay. It must not be able to read or change anything, and must be cheap to run.
- A company must be able to use a relay of its own without a different app.

## Considered alternatives

| Way | Why not |
| --- | --- |
| A VPN such as Tailscale, or opening a port in the router | Needs setting up on both sides. An open port shows the device to the whole internet. |
| coturn (TURN), with WebRTC or our own hole punching | A second transport with its own encryption beside CDRP, much own code, and a server in C with 20 published weaknesses in 2026. |
| The servers of RustDesk or NetBird | AGPL, which this project does not allow. |
| libp2p | Its relay is made for short helping connections (128 KiB, 2 minutes). |
| MASQUE, the standard for relaying QUIC | The right idea, but in Rust it is still experimental. |
| Our own relay protocol from scratch | Hole punching and moving between paths are hard to get right. No gain at the start. |
| **iroh**, a Rust library for this task (MIT or Apache-2.0) | **Chosen.** |

Why iroh: it speaks QUIC and takes our Ed25519 device key as its identity, so device IDs and trusted devices stay valid. It offers the exported key material that our password check is bound to. It looks for a direct path by itself and uses the relay until it has one. Its relay is a library that we can build into our own program.

What speaks against it: it uses `noq`, a copy of quinn that gets quinn's fixes later (about two months in one case); it is young (1.0 in June 2026), made by a small company, with a new version every few weeks; no independent security audit was found; its relay forwards over TCP only (measured below).

The ready-made `iroh-relay` program is not enough: it cannot find a device by its ID, does not tell its access check the address of a visitor, does not limit new connections yet, and is open to everybody unless its settings say otherwise.

For finding a device, a central directory with accounts was left out. It needs a database, a registration and a sign-in, all for a question that the relay can answer from memory. A link or QR code with the whole key would need another way to send it.

## Decision

### The parts

```
 visitor's app                    relay (ours or a company's)                 shared device
 ┌──────────────────┐   TLS 443   ┌──────────────────────────────┐   TLS 443  ┌──────────────────┐
 │ quinn: local     │             │ finds a device by its ID     │            │ quinn: local     │
 │ iroh:  internet  ├────────────►│ passes sealed packets on     │◄───────────┤ iroh:  internet  │
 └────────┬─────────┘             └──────────────────────────────┘            └────────▲─────────┘
          └───────────── direct path, as soon as the visitor is signed in ─────────────┘
```

- The local network keeps today's way (quinn) and is always tried first. It works without any server.
- The internet way is a second adapter in `cdrp-transport` for the ports `Dialer`, `Listener` and `PeerConnection`.
- The ports speak of an IP address today. They get three small types instead: `DeviceKey` (the whole public key), `Route` (`Local` or `Internet`) and `Origin` (who is counted: an address or a key). No type of iroh leaves the adapter.
- Picture, sound, files, clipboard, input and permissions stay as they are. What is new above the ports is the sign-in over the internet and the step from the sign-in to the session (below).
- `crossdesk-relay` is a new, small program in this repository, with `iroh-relay` as a library and without changes to it. It has no database, no accounts and no web page. What it knows is in memory and gone after a restart.

### How a device is found

1. An app that can be reached over the internet keeps one connection to its relay. It proves its key there (relay protocol version 3, which binds the proof to this relay). An app that only visits connects when it needs to.
2. The relay calculates the ID from the proven key and remembers `ID -> key` as long as the connection lasts. An app cannot claim an ID, it can only prove a key. If two keys had the same ID, the first one keeps it.
3. A visitor sends the ID and its own key to the relay, over HTTPS on the same port. It gets the key of the device and a **pass**, or "not found". A relay with a key of its own asks for that here, too.
4. The visitor's app calculates the ID again from the answer. A relay that lies is noticed there. The same check is made in the local network, where a device with another key is passed over.
5. A device that was saved with its whole key is asked first without look-up and pass. If it does not know the visitor (any more), it says so. That is not counted, and the app gets a pass and tries again by itself.

The address of the relay always comes from the app's own settings, never from the other device, a link or the relay.

### The pass: one attacker cannot be many

New device keys are free, so the shared device alone cannot tell one attacker with 34 keys from 34 people. Only the relay sees where they come from. So it signs a short note for each look-up: "this visitor may knock at this device until 10 minutes from now". The shared device lets a new device try only with such a pass, and one pass is good for 3 wrong tries.

- The relay counts passes for each network: for how many different devices, and how many for the same one (rule 19 of the brief). It tells the shared device nothing about the visitor's address.
- A network is one IPv4 address or an IPv6 /64. A /48 gets five times the number for different devices and twice the number for the same one.
- The key that signs passes is made at each start of the relay. Devices fetch it over their own connection to the relay, together with the time of the relay, so that a wrong clock on a device does not matter. Nothing is stored.
- Shared devices do not report visitors to the relay. Three free keys would be enough to get an innocent person blocked.

### Signing in: no address and no name before it

iroh starts looking for a direct path at once. In a test on one machine, a stranger who only knew the ID had a path to an IP address of the shared device within a second, before any PIN. So each app uses two endpoints:

- **The sign-in endpoint** has the device key and speaks only through the relay. It stays connected while the device can be reached.
- **The session endpoint** has a key made for this one visit. It is started when the visitor is let in, and looks for the direct path.

The messages, in their order:

| | From | What |
| --- | --- | --- |
| 1 | visitor | versions, the pass, and how it wants in: trusted, PIN or password |
| 2 | shared device | the same to every new device with a good pass: a salt and the first message of SPAKE2. Without a pass only "get one first" |
| 3 | visitor | its message of SPAKE2 and its proof |
| 4 | shared device | its own proof, or "not right" and the time to wait |
| 5 | both | second step, if it is on and the visitor is new: the question for the code, and the code |
| 6 | shared device | with a PIN: "asking now", then the answer of the person |
| 7 | shared device | its name and system, what is allowed, and the key of its session endpoint, once that is connected |
| 8 | visitor | the key of its own session endpoint |

- A trusted device goes from 1 to 7, because the connection has proved its key.
- Each session endpoint takes one connection, from the expected key only, for a few seconds. The session is still listed under the device key, so taking the trust away ends it.
- The visitor's app opens no session before the shared device has proved the PIN or password, too. SPAKE2 is the one of today, bound to this connection. A PIN needs no slow hash, because it is never stored.
- While an old PIN is good for its last minute, the shared device runs SPAKE2 twice, once for each PIN and each with its own random numbers. It always runs it twice, so that nobody can tell. A right try ends both PINs.
- The shared device always has something to check a password against. Without a password it is made of random bytes, new each time a password is removed, and wrong tries are counted all the same.
- The second step follows RFC 6238. One step of 30 s before and after is accepted, and each step only once.
- There is no "ask, then Allow" without a PIN over the internet.

These messages get their names and field numbers in `docs/CDRP_PROTOCOL_SPEC.md` in stage 1, before any code, because they are the hardest part to change later. Two endpoints need only public functions of iroh, and the change took about 0.25 s in a test on one machine, but 3 s when UDP 7842 of the relay did not answer. Stage 3 has to shorten the second case, or the goal with UDP blocked is missed. If iroh later lets us switch off the search until the sign-in, one endpoint is enough.

### Limits at the shared device

- Known devices are recognised first, before a place is given or anything is counted, and have their own places. A new device gets a place only after it has shown a good pass.
- A try counts as soon as the shared device answers it (message 2). If the proof is right, it is taken back.
- The counters over 24 hours are stored, so that a restart does not empty them. A stored time that lies in the future counts as now. The life of a PIN runs on a clock that goes on during sleep.

Chances: somebody who tries PINs all day at the highest pace of rule 14, which takes almost 3,000 networks, meets one with a chance of about 1 in 10,000, and then a person still has to press Allow. 100 tries a day at a password of 12 or more characters, with the 100,000 most common ones refused, meet about 3 in 100 of the passwords that people choose themselves, after a whole year (calculated from a published list of leaked passwords). A suggested password is not met at all. The second step is for those who want more.

### Before anyone signs in to Windows

The setting of ADR-013 stays, and stays off at first. If it is on, internet access is on, and an administrator of the computer has opened it to the internet, the sign-in screen host also signs people in over the internet: trusted devices and the permanent password, with the second step if it is on (the owner's decision, Q-033).

- The app hands it copies of what it needs, as today, now also the relay, the known devices, whether the password is good for the internet, and the secret of the second step.
- Only one program may be connected to the relay with a device key. The service closes its sign-in endpoint first, and the app opens its own only after the service has said so.
- The administrator's yes belongs to one device key. With the copies of another Windows user the sign-in screen stays in the local network until an administrator says yes again.
- The service reads what an administrator has set for the relay by itself, and not from the app of a user.
- It keeps counters of its own, on the disk. So a password can be tried 200 times a day instead of 100 on such a computer. A common counter would need a way back from the app of a user into the service, which is worth more to an attacker.
- It is a program with SYSTEM rights that hears strangers from the internet. So it is a stage of its own, and the penetration test looks at it by name.

### Changing the relay

- The order is: administrator, then the person, then the brand folder, then built in. A place that sets the relay sets address and key together. If something from an administrator is there but cannot be read, internet access stays off.
- Administrator: a policy in the registry on Windows, a file of root in `/etc/crossdesk` on Linux, the managed settings of Android and iOS.
- The setting is a list of addresses from the start. For our server it holds two names in two different domains. The app uses one at a time and takes the next if it does not answer. With a second server later, it asks each address for an ID and connects through the one that knows it. So that needs no new app.
- The app builds its endpoints anew after a change. It always checks the certificate, with the list of the operating system, so that companies with their own authority work. On Android that takes a part in Kotlin and an entry in the manifest.

### The relay program

- One settings file. An unknown word, a missing file or a wrong value stops the start.
- It accepts connections itself, counts them by network before the expensive TLS handshake (at first 300 new ones a minute), and hands them to the library. One key has at most 3 connections, and a fourth replaces the oldest.
- It runs in a container without root rights, with a read-only file system, on the network of its host, because it needs the real addresses. With automatic certificates it keeps one small folder for them, and until it has its first certificate it answers nothing but the check for it.
- It asks for the congestion control BBR on every connection and warns at the start if the system does not have it.
- It is built so that a panic ends one connection and not the program, unlike the apps.
- Everybody may use ours. There is no key in our app, because a key in a public app is no secret.

### Slow and bad lines

- The direct path uses BBR instead of CUBIC, and so does the TCP of the relay.
- The picture follows the line: the host lowers the data rate when pictures wait, down to about 1 Mbit/s if it has to, and raises it again. Today it does not (KI-29).

## Goals

These numbers are checked in the stages. They are goals, not results.

| What | Goal |
| --- | --- |
| First picture, trusted device, 100 ms there and back, also with UDP blocked | within 3 s |
| What the relay adds to the delay of a picture, line without loss | at most 10 ms (median) |
| Input through the relay with 1 % loss, 40 ms there and back | 95 of 100 within 100 ms |
| Picture through the relay, any line of the table below | 95 of 100 within 500 ms, smaller if it has to be |
| One server with 2 cores and 4 GB | 50 sessions of 8 Mbit/s at once, 5,000 idle devices |
| Restart of the relay | sessions go on if it is back within 10 s |
| Local network | nothing slower than before |

Other makers publish little that can be compared. TeamViewer asks for 4 cores and 8 GB for 100 connections on a router of one's own. We did not measure other products, so this record does not say that CrossDesk is faster. Stage 11 compares it with two of them on the same line.

## Measured so far

On 2026-12-24 with programs written for it, on one machine, never on a real internet line. Programs and results are in the project files, not in this repository.

- The relay needs about 35 % of one 2.6 GHz core for 400 Mbit/s, that is 50 sessions of 8 Mbit/s, and 13 MB of memory. From about 510 Mbit/s on, packets were lost. Plan with 250 Mbit/s for each core.
- 5,000 idle devices need about 185 MB and next to no processor time.
- When the relay was away for 2 s, a session answered again after 4.5 s, and after 10 s it was 16.7 s. If a relay is gone for good, the change to another one takes 45 to 48 s, and sessions that run through it end after 30 s. So a second server helps new connections, not running ones.

Picture on bad lines: a line of 50 Mbit/s, a picture of 8 Mbit/s with 30 pictures a second. The numbers say how late a picture is complete, in the middle and for the slowest 5 of 100. Encoding and drawing are not in it. The relay lies half-way without a detour, its TCP uses BBR, and the TCP of the devices uses CUBIC. The two relay columns are the middle of three runs (without loss: one run), the direct ones are single runs.

| There and back, loss | Direct, CUBIC (what the apps use today) | Direct, BBR | Relay, the visitor's line is bad | Relay, the shared device's line is bad |
| --- | --- | --- | --- | --- |
| 40 ms, none | 26 and 28 ms | 26 and 26 ms | 29 and 32 ms | the same |
| 40 ms, 1 % | 3.1 and 3.7 **s** | 38 and 77 ms | 44 and 73 ms | 1.9 and 2.4 **s** |
| 100 ms, 1 % | 6.6 and 7.9 **s** | 90 and 171 ms | 74 and 126 ms | 4.7 and 5.5 **s** |
| 100 ms, 3 % | 11 and 15 **s** | 156 and 238 ms | 107 and 157 ms | 7.3 and 8.6 **s** |

- CUBIC takes every lost packet for a full line and slows down. With BBR the direct path carries the picture, and the relay does the same towards the visitor.
- `noq` calls its BBR experimental. Stage 2 looks for faults in it, such as taking the line away from others.
- On the way through the relay, BBR between the devices as well did not help at 50 Mbit/s. With a bad line at the shared device it was sometimes worse (9.7 instead of 7.3 s at 100 ms and 3 %), and at 10 Mbit/s too (165 instead of 65 ms). So CUBIC stays there if the library lets us choose for each path.
- Input is much less late than the picture, because it travels against it: 95 of 100 within 41 ms at 40 ms and 1 % loss, on both relay columns.
- On a line of 6 Mbit/s, less than the picture needs, every way was 1.6 to 2.0 s late.

**The weak place is the last column:** from the shared device to the relay, the operating system of that device decides how its TCP behaves, and an app cannot count on BBR there. It matters when that line loses packets and there is no direct path. A smaller picture helps: with 3 Mbit/s it was 44 and 212 ms late at 40 ms and 1 %, and with 1.5 Mbit/s 90 and 272 ms at 100 ms and 1 % (single runs). So the picture has to follow the line down to that size (stage 8). At 100 ms and 3 % the line carried only about 1.2 Mbit/s, so there it has to get smaller still, which was not measured.

If the goal is missed on real lines even so, the relay gets a way over UDP beside TCP, as other products have. It would be offered to the makers of iroh first. It is not built before it is shown to be needed.

## Consequences

- CrossDesk depends on a server for the internet way. If it is down, the local network goes on working, and nobody can connect over the internet. Sessions on a direct path should go on, which stage 3 checks.
- Every app holds two QUIC libraries, which both need security updates, and grows: the desktop app by 81 to 87 packages, the phone apps by 144 to 154. `cargo deny` also sees three packages for browsers with the licence "Unlicense", which we never build: `deny.toml` then names the systems that we build for.
- iroh's own settings are not enough. Its default features are switched off, because one of them opens ports in the router. On Android it needs the app's context before it starts and must be told when the network changes.
- Our server has running costs without a limit for users. A provider that charges for traffic would be a risk.
- Versions from before the first release with the internet way can only be reached in the local network.
- An app that can be reached keeps a connection open. What that costs a phone's battery has to be measured.
- Saved devices hold a hash of the key today, not the key. The app adds the key at the next connection in the local network, or asks the relay once.
- People behind one shared address, such as a mobile network or a large office, share the limits for look-ups. The relay counts how often it says no, so that the numbers can be set right. A company can raise them on its own relay.
- One server is one point of failure. This is the owner's choice for the start (Q-029).
- If iroh stops or turns out badly, the adapter, the relay program and the step between the endpoints change. Device IDs, trust, passwords and the messages stay.

This record is looked at again if real lines miss the goals, if iroh has a serious weakness that is not mended within a month, or if a standard relay for QUIC becomes usable in Rust.

## Security implications

- **What the relay knows:** which keys and internet addresses are connected, who talks to whom, when and how much. It cannot see or change content, secret keys, PINs or passwords, and cannot let anybody in. This goes into the privacy notice.
- **A relay in the hands of an attacker** can refuse service, collect the above, learn the ID of every connected device, and hand out passes without limit. The limits of the shared device still hold then.
- **Knowing an ID** is enough to see whether that device is connected now. Everybody who was once in the same local network knows it, because devices announce it there. It lets nobody in.
- **Many networks:** somebody with at least four of them can close the password way of a device each day, and with some hundreds hold up its PIN way. Known devices still get in.
- **Flooding:** the relay passes packets from any connected key to any other. Somebody who knows a device's key can flood its sign-in endpoint and so hold up new sign-ins, trusted devices included. Running sessions have other keys that nobody else knows. The operator can see and cut off such a connection.
- **Other programs** can use our relay for their own traffic, because it has no accounts. The remedy is the same.
- **Scams by phone**, where the victim reads the PIN aloud and presses Allow, are not solved by cryptography. The lock of rule 16 closes the ways inside the app only. Whoever has the control can still install programs or change files.
- **A stolen trusted device** can now come in from anywhere. It is removed on the shared device or from another trusted device, and that ends its running session. After an update the app shows the list before internet access is switched on.
- **After the sign-in** both sides learn each other's internet and home addresses, because the direct path needs them.
- **60 bits are short.** With much computing power somebody can make a second key for one ID. Then a first visitor can be led to the wrong device, which can test one guess of the password, or two of the PIN, for each visit. Saved devices are safe, because their whole key is known.
- **12 characters** are fewer than the 15 that NIST SP 800-63B-4 asks for if a password is the only proof. The owner chose 12 with a list of refused passwords, the limit of 100 and the optional second step. We do not claim to follow that document.
- **Old relay protocols** before version 3 are refused on both sides. With them, one relay could replay the sign-in of a device at another one.
- **No other servers:** the app does not use the servers of iroh's makers and publishes nothing to them. A test checks that it talks to nobody but the relay of its settings.
- **Weaknesses of iroh** are not listed in the RustSec database that CI checks. The GitHub advisories of iroh and noq have to be followed as well, and read by a person before stage 2.
- What strangers can send is fuzzed (stage 4), the threat model is written anew in stage 1, and an independent penetration test comes before the first release with the internet way.
