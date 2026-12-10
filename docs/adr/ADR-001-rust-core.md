# ADR-001: Rust shared core

Status: Accepted

## Context

Remote desktop needs the same networking, security and session rules on Windows, Linux, Android and iOS.

## Problem

Duplicating protocol and security logic per platform multiplies bugs and audit effort.

## Considered alternatives

- C++ core: fast, but memory-unsafe parsing of network input.
- Go core: easy, but large runtime and weak mobile embedding.
- Kotlin Multiplatform: good on Android, immature for desktop capture and iOS performance.
- Rust core.

## Decision

One Rust workspace holds the domain, protocol, security, transport, storage and session logic, organized as Clean/Hexagonal layers. Platform code reaches it through Tauri commands (desktop) or UniFFI (mobile).

## Consequences

One implementation to test and audit. Native shells stay thin. Team needs Rust skills; mobile builds need cross-compilation (cargo-ndk, XCFramework).

## Security implications

Memory safety for all network parsing. `unsafe_code` is denied in CrossDesk crates.
