# ADR-023: Sound on phones: Android records and plays, an iPhone plays

Status: Accepted (2026-12-23, by the owner with the answer to Q-017)

## Context

ADR-021 decided how sound travels and who may hear it, and built it for Windows and Linux. Phones follow here. An app cannot record what an iPhone plays, so an iPhone only plays.

## Problem

- Android has no permission for "what this phone plays". Its question is about the microphone, which CrossDesk never uses.
- On a phone one app at a time plays, and a call goes first.
- Nobody expects a phone in the pocket to go on playing the sound of another device.
- Calls into Android and iOS can fail at any time, and the core waits for them.

## Considered alternatives

Asking for Android's permission:

- When sharing is switched on. Everybody would have to answer a question about the microphone, also those who only want to show the screen.
- When "Share the sound" is switched on. The switch is off at first.

Playing on an iPhone:

- `AVAudioEngine`. Some of its calls end the app with an exception that Swift cannot catch, for example when it is started again during a call.
- `AudioQueue`: older and smaller. Every call returns an error code.

When the app is not in front:

- Go on playing. iOS wants a background mode for it, and Android a service that is always visible.
- Stop asking for sound, as if "Sound" were off.

## Decision

- The core decides when, the app only records and plays. `cdrp-ffi` has two traits for it, `SoundSource` and `SoundOutput`. Everything about rights, delay, gaps and two devices that show each other stays in `cdrp-application` (ADR-021).
- Android records with `AudioPlaybackCapture`, with the permission to share the screen that the person gave anyway. It takes the sound of media, games and apps that do not say what they play, and leaves CrossDesk itself out. No microphone is opened, so the type of the service stays `mediaProjection`.
- "Share the sound" is off on a phone until the person switches it on. Only then Android asks. After a "no" the switch stays off, and the settings say why and open the settings of Android. The app looks at the permission again each time it comes to the front, because Android can take it back without a word.
- New visitors may hear the phone, and a password can allow it, only while "Share the sound" is on. The core checks this, not the page.
- From Android 17 on an app also says that it wants the sound of the screen. CrossDesk does that when "Share the sound" is on. The documentation of Google promises a switch for it in the question; the source of Android 17 shows one only for the sound of a single app, and there recording works whatever was chosen. Not tried on a phone.
- A phone that listens plays like a video app: it asks for its turn, waits during a call, and gives the turn back 5 s after the last sound. If another app takes over for good, "Sound" goes off until the person switches it on again. An iPhone notices this only when CrossDesk is in front again.
- The same when the headphones are pulled out, also while the other device is quiet: what one person heard must not come out of the loudspeaker. While nothing plays, Android tells it at once, and an iPhone compares when the sound starts again. Whoever switches "Sound" on or starts a session wants to hear it, wherever it comes out.
- iOS may let an app play into a call. So the iPhone app asks `CallKit` whether there is one, and nothing else of `CallKit` is used.
- While the app is not in front, nothing is sent to it. A shared Android phone goes on sending.
- If one of two devices that show each other cannot record its sound, the other one may be heard now. Before, neither was (KI-31).

## Consequences

- No new library.
- Android's permission is called "Microphone" in its settings. The words in the app say that the microphone stays off.
- Each app on the phone decides whether it can be recorded. Netflix refuses, and calls and ringtones are never in the recording. Then the visitor hears nothing, and Android does not say why.
- Google Play counts what this permission gives as sensitive data, and Apple may refuse apps with `CallKit` in China (docs/RELEASE_PROCESS.md).
- Not tried on a real phone. Open questions are in docs/TESTING_STRATEGY.md, "Sound on phones".

## Security implications

- The rules of ADR-021 hold: a permission of its own, looked at again for each packet, and nothing in a file or a log.
- `RECORD_AUDIO` would also allow the microphone. The only recorder in the app is made with an `AudioPlaybackCaptureConfiguration`. Without a valid one it fails, and does not fall back to the microphone.
