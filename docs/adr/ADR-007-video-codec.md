# ADR-007: H.264 for video

Status: Accepted

## Context

Every platform must encode or decode in real time with low latency, ideally in hardware.

## Problem

Newer codecs are not universally hardware-accelerated on our minimum OS versions.

## Considered alternatives

- VP8/VP9.
- AV1.
- HEVC.
- H.264 Constrained Baseline.

## Decision

H.264 Constrained Baseline, Annex-B, no B-frames. Desktop encodes with Cisco's prebuilt OpenH264, downloaded from Cisco by the installer (fallback: on first use) and hash-checked before loading; Android uses MediaCodec; viewers decode with WebCodecs, MediaCodec or VideoToolbox.

## Consequences

Universal hardware support. Cisco covers H.264 royalties for its binary; installing (or, failing that, the first desktop session) needs internet access once (see DEPENDENCY_POLICY).

## Security implications

Decoders process untrusted input: frames are size-capped and decoded by platform codecs or a sandboxed webview.
