# ADR-010: Unattended access

Status: Accepted

## Context

People want to reach their own machines when nobody is sitting at them.

## Problem

Unattended access removes the human check, so the credential must be strong and abuse visible.

## Considered alternatives

- Off entirely.
- Static password compared on the host.
- Password-authenticated key exchange plus trusted devices.

## Decision

Unattended access is off until the host sets a password (8–128 characters). The host stores only an Argon2id verifier; viewers prove the password with SPAKE2. A host-wide permission cap limits what unattended sessions may do. Devices can be enrolled during an attended session to connect later without a password. Every session shows the live banner and appears in the audit log.

## Consequences

Convenient remote access without a cloud service. A weak password remains the weakest link, mitigated by throttling and the policy minimum.

## Security implications

Throttling, audit, visibility and instant revocation limit the damage of a leaked password.
