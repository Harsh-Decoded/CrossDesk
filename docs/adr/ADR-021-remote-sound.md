# ADR-021: Hearing a device: uncompressed sound, a permission of its own, one direction

Status: Accepted (2026-12-23, by the owner with the answer to Q-017)

## Context

A video that plays on the other device can be seen but not heard. The owner wants to hear it on every device that can connect. Versions up to 1.4.0 have no sound at all, end a session on a control message that they do not know, and 1.3.2 loses its picture on a stream that it does not know.

## Problem

- In which form does the sound travel?
- Who decides who may hear a device?
- How does the sound stay free of gaps and close to the picture, although networks stall and two sound cards never run at exactly the same speed?
- What happens when two devices show each other? Each would play what it hears, record that and send it back, louder and louder.
- How do old and new versions work together?

## Considered alternatives

Form of the sound:

- Opus needs a tenth of the data. It is a new library written in C for every system, with a licence, updates and 20 ms or more of its own delay. CrossDesk works in the local network, where the picture already takes 8 to 26 Mbit/s (ADR-019).
- AAC with the encoders of each system: no new library, but another one on each system, with a larger delay.
- Uncompressed: 1.6 Mbit/s for each listener, no library, no delay.

Who decides:

- Hearing comes with seeing. A call or music in the background is more than a person expects to give away with the picture.
- A permission of its own, like the clipboard.

Two devices that show each other:

- Take what the app plays out of its own recording. Windows can do that from Windows 10 2004 on, Android from its rules for apps, PipeWire not in one step.
- Only one of the two hears the other.

Recording on Linux: the sound part of the ScreenCast portal does not exist, and PulseAudio would be a new library. PipeWire is there already for the picture.

## Decision

- Sound is sent as 48 kHz stereo with 16 bits, in packets of 10 ms, on a stream of its own. The packet names its format, so Opus can follow when CrossDesk leaves the local network.
- `Permission::Sound` is a bit of its own. It is ticked for new requests on computers. Devices and passwords that were allowed before do not get it by themselves. The setting "Share the sound" switches it off for everybody. The host keeps what the viewer's app asked for at the start, and never grants more in that session.
- Only what the device plays is recorded, never a microphone. On Windows only outputs are ever opened. PipeWire can connect a recording to a microphone, for example when somebody does so in a mixer, and does not say so. The adapter looks at the links itself and gives sound on only while all of them come from an output.
- A device records once for everybody who listens, and only while somebody listens. It goes on for half a second after the last one left, so that switching the sound off and on again starts nothing anew.
- `SoundBuffer` in `cdrp-application` evens out the network and the clocks for every system: it holds 60 ms, up to 200 ms after gaps, changes the speed by 0.5 % at most, and leaves out what comes too late. The adapters only record and play.
- While nothing plays, nothing is sent, and after 5 s the viewer gives its loudspeaker back.
- `SoundPartners` in `cdrp-application` knows whom this device hears and who hears it. Between two devices one direction has sound: whoever was first. If both ask at once, the smaller fingerprint sends, so both decide alike without asking each other.
- The viewer asks for sound only after the host granted the permission, which an old host never does. The host opens the stream only after the viewer asked, which an old viewer never does. The protocol version stays 1.
- Sound never harms a session. If it cannot be recorded or played, it is tried again every 5 s, and picture and control go on.
- Sound, picture and control take turns on the network. Sound that goes first was tried: below 1.7 Mbit/s no picture came any more. A network that is too slow for sound is noticed by the viewer after 5 to 15 s. It then does without sound for a minute, twice as long after each new try, and says why.
- When the sound ends, what still waits in QUIC is thrown away. Up to 6 s of it would leave the computer otherwise, also after the permission was taken away.
- On Windows a recording has the sound of all users of the computer. So the adapter records only while its own user is the one at the screen, and looks every second.

## Consequences

- No new dependency. The crate `windows` gets more features.
- Muting the shared device does not stop the sound on Linux, because it is recorded before the volume (measured). On Windows that depends on the sound driver and was not tried yet: on some computers muting may silence the visitor too. The settings say that muting is no protection. Where it works, the shared device can be muted and heard only here.
- The shared device goes on playing aloud.
- On Linux the recording waits for one block of PipeWire, 21 to 43 ms. A wish for shorter blocks would change the rhythm for every app on that computer, and an app whose rhythm changes twice within 100 ms can go silent.
- On a network that is too slow for the picture (ADR-019) the sound comes before the picture. It is not held back, because a long delay of the sound would be worse.
- Measured with a picture that wants all it can get: the sound has no gaps from 4 Mbit/s on, and pauses at 2.5 Mbit/s and below.
- If a device cannot record its sound, and it and another device show each other, neither hears the other one.
- A circle of three devices that hear each other is not noticed.
- Sound in a call that runs on the shared computer is heard too, also the own voice coming back.
- The keys louder, quieter and mute act on the own computer now. Before, they were sent to the other one.
- The activity log shows every change of the permissions during a visit, not only of this one.
- Phones follow in a second step: they already understand the permission and offer nothing yet.

## Security implications

- What a device plays can be private: a call, a message read aloud. So hearing it is asked for by name, shown in the notice and on the page of the visitor, and can be taken away during the session. The host looks at the permission again for each packet.
- Sound is never written to a file or a log. The log only says when it started and stopped, and why.
- Before anyone signs in to Windows there is no sound: the host of the sign-in screen has no recorder and its policy switches the permission off.
- A packet from the other side is untrusted input: its size is limited, an unknown format is left out, and the buffer never holds more than its limit.
