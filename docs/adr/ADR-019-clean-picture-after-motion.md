# ADR-019: A clean picture after motion

Status: Proposed (2026-12-23; accepted when the owner merges it)

## Context

A shared screen is still most of the time, and a still screen sends nothing. So the last picture of a change stays on the viewer's screen, with all its faults.

## Problem

- **Computers.** While a window opened or moved, OpenH264 saved data with coarse pictures (quantiser up to 35). After the motion, blurred text and tinted patches stayed until the same place changed again. Measured on a drawn 1920x1080 desktop, after a window that fades in: 312 of 8,160 blocks clearly wrong with "Balanced", 513 with "Smooth".
- **Phones.** The encoder made a keyframe every 60 frames. A keyframe describes the whole screen anew with the same data rate, so the picture turns softer and then sharper again: every two seconds, and every half second on a 120 Hz phone that counts pictures instead of time. This was simulated with another encoder (x264), not measured on a phone.

## Considered alternatives

- Send the last picture again until it is clean. The picture then sharpens visibly for up to half a second.
- Quantiser 18 to 28 or 20 to 30: hardly better to look at, 40 % more work, and the full data rate all the time.
- Quantiser 26 to 30: 140 blocks stay wrong.

## Decision

- Computers encode with a quantiser of 26 to 28 in every quality (`COARSENESS` in `cdrp-media`).
- A phone makes a keyframe only when somebody needs one, and draws no more pictures a second than the chosen quality has.
- Every viewer that loses a frame asks for a keyframe. This was missing where the desktop app decodes in Rust.

## Consequences

At most 18 blocks are wrong after the same fade, and none in a real X11 session. An animation needs 10 to 60 % more data per picture, a noisy video on the whole screen about three times as much. On a network that is too slow for that (25 Mbit/s with such a video), the picture comes up to 0.6 s late instead of being blurred. The three qualities now differ mostly in the number of pictures a second.

A change of the quality that also changes the number of pictures starts the encoder of a phone again.

## Security implications

None.
