# CDRP — CrossDesk Remote Protocol, version 1

Source of truth for messages: [`crates/cdrp-protocol/proto/cdrp.proto`](../crates/cdrp-protocol/proto/cdrp.proto).

## Transport

| Item | Value |
| --- | --- |
| Transport | QUIC v1 (RFC 9000) over UDP |
| TLS | TLS 1.3, mutual authentication, hybrid post-quantum key exchange (X25519MLKEM768) preferred |
| ALPN | `cdrp/1` |
| Default port | UDP 46464 |
| Discovery | mDNS / DNS-SD service `_cdrp._udp.local.`, TXT keys `name`, `os`, `fp` (fingerprint), `v` (protocol version) |

### Device identity

- Each device creates one Ed25519 key pair and a self-signed certificate on first start.
- **Fingerprint** = SHA-256 of the certificate's SubjectPublicKeyInfo.
- **Device ID** = the first 60 bits of the fingerprint in RFC 4648 base32, shown as `XXXX-XXXX-XXXX`.
- Certificate chains and names are not used. Each side checks the TLS handshake signature, then decides trust from the fingerprint.

## Streams

Each QUIC stream starts with one byte that names its kind. After it come messages, each a `u32` big-endian length followed by that many protobuf bytes.

| Tag | Stream | Direction | Opened by | Max message |
| --- | --- | --- | --- | --- |
| `0x01` | Control | Bidirectional | Viewer | 2 MiB |
| `0x02` | Input | Viewer → host | Viewer | 4 KiB |
| `0x03` | Video | Host → viewer | Host | 8 MiB |
| `0x04` | File | Bidirectional | Sender | 512 KiB |
| `0x05` | Sound | Host → viewer | Host | 64 KiB |

On the control stream, a message larger than the limit or a malformed protobuf ends the session with `PROTOCOL_VIOLATION`. On another stream it ends that stream. A stream with an unknown tag, or one that does not belong there, is ignored, so that a later version can add streams; after 100 of them that side accepts no more streams in this connection.

## Handshake

```
Viewer                                         Host
  │ Hello{version, name, platform, method, requested}
  │ ─────────────────────────────────────────────▶
  │ HelloAck{version, name, platform, password_params?, viewer_trusted, ways_in}
  │ ◀─────────────────────────────────────────────
  │        (one of the three methods below)
  │ AuthResult{granted, permissions, reason, retry_after_secs}
  │ ◀─────────────────────────────────────────────
  │ SessionStarted{session_id, monitors, active_monitor, permissions, can_hide_pointer}
  │ ◀─────────────────────────────────────────────
```

Timeouts: `Hello` 10 s, each PAKE step 30 s, consent 60 s on the host (the viewer waits up to 90 s), `SessionStarted` 30 s. A side that takes no control message for 30 s counts as gone.

Between `AuthResult` and `SessionStarted` the host opens its screen. On Wayland that asks the person at the host which screen to share. If they refuse, or the screen cannot be captured, the host sends `Goodbye{reason}` instead of `SessionStarted` (`CONSENT_DENIED` for a refusal), and the viewer reports that reason. Then the host looks again at why it let the viewer in: if the device was removed or the password changed meanwhile, it says `Goodbye` with `DEVICE_REVOKED` or `AUTHENTICATION_FAILED`. A session is announced on the host only after that.

A viewer that gives up (Cancel, or a timeout) closes the connection. The host then stops waiting at once: the core dismisses its consent question, and on Wayland the host withdraws its screen-sharing request (portal `Request.Close`; closing the portal session leaves GNOME's dialog on screen). A later attempt never meets a stale question.

`HelloAck.ways_in` tells a viewer that is not trusted whether a password is set and whether someone is asked. So the viewer offers only what can work, and a password typed for a host without one is not called wrong. Hosts before 1.4.0 do not send it; the viewer then offers both.

### Trusted device

The viewer's fingerprint is in the host's trust store. mTLS already proved the viewer holds the key. Permissions come from the stored entry.

### Password (unattended)

1. `HelloAck.password_params` carries the Argon2id salt and cost (64 MiB, 3 passes, 1 lane by default; the viewer refuses costs above its caps).
2. Both sides compute `w = Argon2id(password, salt)`. The host stores only `w`, never the password.
3. SPAKE2 (Ed25519 group, symmetric identities `cdrp-viewer` / `cdrp-host`): viewer sends `PakeMessage`, host answers with `PakeMessage`.
4. Key confirmation is bound to this TLS connection: `mac = HMAC-SHA256(K, label ‖ role ‖ TLS-Exporter("EXPORTER-CDRP-PAKE-BINDING"))`, compared in constant time. Viewer sends `PakeConfirm` first; the host verifies it and answers with its own.
5. A wrong password fails without revealing anything an attacker can test offline.

### Attended

1. The host shows a consent dialog with the viewer's name, device ID, address and requested permissions.
2. Both screens show a 6-digit code: the first 4 bytes of `TLS-Exporter("EXPORTER-CDRP-SAS")` as a big-endian number, `mod 1 000 000`, shown as `123 456`. Matching codes prove there is no machine in the middle.
3. The host person allows (optionally trimming permissions and trusting the device) or declines.

### Throttling

Wrong passwords, untrusted devices that say they are trusted, and requests that were declined or not answered are counted per IP address: 3 free attempts, then a lockout that doubles from 5 s up to 15 min. Coming without a password while nobody is asked, or with one while none is set, proves nothing wrong: it is refused with `AUTHENTICATION_FAILED`, but neither counted nor logged. During lockout the host answers `AuthResult{granted: false, reason: TOO_MANY_ATTEMPTS, retry_after_secs}`.

### Busy

At most 4 people are connected and 8 sign in at the same time, and only one question is open at the host. Whoever comes then learns `BUSY`, which is neither a failed attempt nor a refusal:

- Another question is open: `AuthResult{granted: false, reason: BUSY}`.
- Too many people: the host closes the connection with the close code of `BUSY` before it reads `Hello`, or sends `Goodbye{BUSY}` when the last place was taken while a screen was chosen.
- Too many TLS handshakes: QUIC refuses the connection (`CONNECTION_REFUSED`).

A host before 1.4.0 closes with the code of `HOST_DISCONNECTED` when it is full, and nothing else ends a connection that way before `HelloAck`. The viewer reads that as `BUSY` too.

### The close code

The application close code of the QUIC connection is the wire value of the `CloseReason`. It tells the reason when no message could: before the control stream exists, and when the other side reads no more. `0` stands for no reason.

## Permissions

`permissions` fields are bit sets:

| Bit | Permission |
| --- | --- |
| `1 << 0` | View screen (always set in a session) |
| `1 << 1` | Control mouse and keyboard |
| `1 << 2` | Clipboard |
| `1 << 3` | File transfer |
| `1 << 4` | Hear what the host plays (since 1.5.0) |

The host can change them during a session with `PermissionsUpdate`. The host drops any message the current set does not allow. It never grants more than the viewer asked for in `Hello`, also not later: whoever did not ask for a right does not know its messages. Unknown bits are ignored.

## Session messages

| Message | Sender | Meaning |
| --- | --- | --- |
| `SelectMonitor` | Viewer | Switch the captured monitor |
| `VideoQuality` | Viewer | Max FPS (1–60) and bitrate (250–50 000 kbps), clamped by the host. The bitrate is a wish: a computer sends what a clean picture needs, unless little is wished for (ADR-019) |
| `RequestKeyframe` | Viewer | Decoder lost sync |
| `ShowPointer` | Viewer | Whether this viewer's video has the mouse pointer in it. It has until told otherwise. Needs no permission. Sent only to a host that said `can_hide_pointer` in `SessionStarted`: hosts up to 1.4.0 end the session on a control message they do not know |
| `ClipboardUpdate` | Either | Text only, up to 1 MiB, both sides must allow clipboard. A clipboard is read only while that is so |
| `PermissionsUpdate` | Host | New permission set |
| `SoundSwitch` | Viewer | Whether the viewer wants to hear the host. Sent only after the host granted the permission |
| `SoundStatus` | Host | Why nothing can be heard, or that it can. The first answer when the viewer switches the sound on, and sent again after each change. A `SoundSwitch` that changes nothing gets no answer |
| `Ping` / `Pong` | Either | Application-level liveness check. QUIC keep-alives run every 5 s and 30 s of silence ends the connection |
| `Goodbye` | Either | Orderly close with a `CloseReason`. Whoever receives it closes the connection. The host sends it also before it stops listening. Nobody waits longer than 1 s to get it out: then the close code tells the reason |

## Input

`InputMessage` on the input stream. Pointer positions are normalized to 0…1 of the active monitor. Keys are Linux evdev codes (≤ 0x2FF), independent of keyboard layout; `TextInput` carries text from soft keyboards (max 256 characters). Wheel deltas are in lines (±100 max).

When the viewer may not control any more, or the session ends, the host lets go of the keys and buttons that this viewer still holds down.

## Video

`VideoFrame` on the video stream: H.264 Constrained Baseline, Annex-B, one access unit per message. Keyframes carry SPS and PPS. The host starts with a keyframe and sends another when asked.

## Sound

Since 1.5.0. `SoundPacket` on the sound stream: 10 ms of 48 kHz stereo, signed 16 bit little-endian, both channels in turn (1,920 bytes, 1.6 Mbit/s with everything around it). The packet names its format, so another one can follow. There is no codec: the network is local, and nothing has to be added to the licences.

1. The viewer asks for the permission in `Hello`. When it is granted, at once or later, the viewer sends `SoundSwitch{on: true}` if its person wants to hear the host.
2. The host answers with `SoundStatus`, opens a sound stream and sends what it plays. After half a second of silence it sends nothing until something plays again.
3. After `SoundSwitch{on: false}`, or when the permission is taken away, the host resets the stream, so that sound which still waits for the network never leaves. With no listener left it stops recording.
4. If two devices show each other, each would record what it plays, which is the sound of the other one, and send it back. So only one of them hears the other: whoever was first. The host does not send to a device that it hears; it answers `SoundStatus{OTHER_DIRECTION}` and starts when that ends. If both ask at the same moment, the one with the smaller fingerprint sends. If both send already, the other one stops and answers `SoundStatus{OTHER_DIRECTION}`.
5. A host that cannot record what it plays answers `SoundStatus{NOT_RECORDED}`, resets the stream and tries again every 5 s. Until it works, this direction does not count as taken, so the host may hear the viewer. When it works, the host sends a new `SoundStatus`. The viewer then sends `SoundSwitch{on: true}` once more, without an `off` before it.

A host up to 1.4.0 ends the session on a control message that it does not know, and a viewer up to 1.3.2 loses its picture on a stream that it does not know. Neither happens: an old host never grants the permission, so the viewer never asks, and without being asked the host sends nothing.

The viewer keeps about 60 ms of sound before it plays it, up to 200 ms after gaps, and plays a little faster or slower (0.5 % at most) to stay there, because the two sound cards do not run at exactly the same speed. Sound that comes too late is left out, so the delay does not grow. All streams of the host take turns (QUIC, same priority), so neither holds up the other: a large picture not the sound, and the sound not the picture.

A network that carries less than the sound and its share of the picture need cannot be helped by waiting. After three gaps, each less than 5 s after the one before although 200 ms wait, the viewer sends `SoundSwitch{on: false}` and shows "No sound" with the reason. It tries again after one minute, then after two, four and so on.

## Files

1. Sender opens a file stream and sends `FileOffer{transfer_id, file_name, size}` (max 16 GiB, name sanitized by the receiver).
2. Receiver answers `FileOfferReply`. A host never writes outside its download folder.
3. Sender streams `FileMessage.chunk` (≤ 256 KiB) and ends with `FileMessage.end{sha256}`.
4. Receiver writes to a `.part` file, checks size and SHA-256, renames, and answers `FileResult`. However a file ends without that, the `.part` file is removed.
5. Either side stops a file by ending early: the sender its stream, the receiver with a `FileResult`. Both do so when the file transfer permission is taken away.

## Versioning

`protocol_version` is `1`. A host that does not speak the viewer's version answers `VERSION_MISMATCH`. New optional protobuf fields and new close reasons do not change the version; changed meaning or removed fields do. An unknown close reason is read as `HOST_DISCONNECTED`.
