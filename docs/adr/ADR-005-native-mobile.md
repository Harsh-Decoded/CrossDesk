# ADR-005: Native mobile apps over UniFFI

Status: Accepted

## Context

Android must host and view; iOS can only view. Both need hardware video decoding and platform input APIs.

## Problem

Cross-platform UI frameworks still need native code for MediaProjection, accessibility input and video layers.

## Considered alternatives

- Flutter.
- React Native.
- Kotlin Multiplatform UI.
- Native Kotlin/Compose and Swift/SwiftUI on a UniFFI-generated core.

## Decision

Native apps: Kotlin + Jetpack Compose and Swift + SwiftUI. `cdrp-ffi` exposes the core through UniFFI with foreign traits for capture, input, clipboard and consent.

## Consequences

Best platform integration and performance; two UI codebases to maintain.

## Security implications

Consent, notification and permission flows use the platform's own trusted UI.
