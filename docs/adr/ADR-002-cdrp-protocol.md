# ADR-002: CDRP, a versioned protobuf protocol over QUIC streams

Status: Accepted

## Context

Viewer and host exchange control messages, input, video and files with different latency and reliability needs.

## Problem

A single ordered byte stream makes input wait behind video and files.

## Considered alternatives

- Reuse RDP or VNC: heavy, legacy, weaker auth.
- WebRTC data channels: built for browsers, complex signalling.
- Custom protocol: Protocol Buffers on typed QUIC streams.

## Decision

CDRP v1: one QUIC stream per purpose (control, input, video, file), each starting with a tag byte and carrying length-prefixed protobuf messages with per-stream size caps. The schema lives in `cdrp.proto`; see `docs/CDRP_PROTOCOL_SPEC.md`.

## Consequences

Input never waits for video. Adding optional fields keeps compatibility. We own the spec and must document it carefully.

## Security implications

Size caps, timeouts and strict decoding close the connection on malformed input.
