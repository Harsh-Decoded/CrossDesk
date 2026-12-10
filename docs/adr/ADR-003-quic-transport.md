# ADR-003: QUIC transport with Quinn

Status: Accepted

## Context

Remote desktop is latency-sensitive and runs on lossy Wi-Fi.

## Problem

TCP head-of-line blocking stalls input and video after a single lost packet; TLS over TCP adds round trips.

## Considered alternatives

- TCP + TLS 1.3.
- Raw UDP with custom crypto.
- QUIC via Quinn.

## Decision

Use QUIC (Quinn) with rustls and the aws-lc-rs provider, ALPN `cdrp/1`, UDP port 46464, keep-alive 5 s and idle timeout 30 s.

## Consequences

Independent streams, fast handshakes, connection migration. Some corporate networks block UDP; a TCP fallback or relay would be a later ADR.

## Security implications

TLS 1.3 is mandatory inside QUIC. aws-lc-rs provides well-audited primitives (with an optional FIPS build) and hybrid post-quantum key exchange.
