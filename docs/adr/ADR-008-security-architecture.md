# ADR-008: Security architecture

Status: Accepted

## Context

Remote control is a high-value target. Requirements 1–10 in SECURITY.md must hold by design.

## Problem

Passwords and long-lived secrets are frequently stolen; CA infrastructure is overkill for personal devices.

## Considered alternatives

- Accounts + cloud auth.
- Certificates from a private CA.
- Self-sovereign device keys + PAKE + consent.

## Decision

Each device owns an Ed25519 key; identity is the key fingerprint, proven by mutual TLS. Unattended access uses an Argon2id verifier with SPAKE2 bound to the TLS exporter. Attended access needs a click after comparing a 6-digit code. Trust store entries carry per-device permissions; revocation closes sessions immediately. Per-IP throttling, audit log, visible session indicators.

## Consequences

No server, no accounts. Losing the data folder means re-pairing devices.

## Security implications

This ADR defines the security model; the threat model lists residual risks.
