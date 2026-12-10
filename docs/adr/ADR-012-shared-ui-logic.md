# ADR-012: Native UIs, shared text and logic in the core

Status: Accepted

## Context

Home, Devices, Activity and Settings exist three times: React (desktop), Compose (Android) and SwiftUI (iOS). Every change to those pages is made three times.

## Problem

One Tauri 2 UI for every platform was considered to remove this duplication. It does not fit the session and host paths:

- The Android host (MediaProjection, accessibility input, foreground services, MediaCodec encoder) cannot run in a webview and would become Tauri plugins in Kotlin anyway.
- Video would go Rust → IPC → JavaScript → WebCodecs → canvas instead of zero-copy hardware surfaces (TextureView, AVSampleBufferDisplayLayer), adding latency.
- Soft keyboards in mobile webviews report many keys as "Unidentified", which breaks Backspace, modifiers and IME input.
- Consent and permission prompts would no longer use the platform's trusted UI (ADR-005).
- Webviews differ per OS (WebView2, WKWebView, WebKitGTK, Android System WebView), so one UI still needs testing on each.

## Considered alternatives

- One Tauri 2 + React UI on desktop and mobile.
- Tauri 2 on mobile with native plugins for capture, input and video.
- Keep native UIs and move text, rules and formatting into the Rust core.

## Decision

Keep native mobile UIs (ADR-005). Reduce duplication by moving everything that is not layout into the core:

- Wording, reasons and labels come from the core over FFI and Tauri commands (as `CloseReason::describe`, `AuditRecord::title`).
- Page state and rules (host config, trusted devices, activity, validation) are core functions; the UIs only display and forward input.
- Design tokens (colours, spacing, radii, type scale) live in one source file and are generated for CSS, Compose and SwiftUI.

Revisit Tauri on mobile only if the mobile apps become viewer-only and webviews offer low-latency video and reliable keyboard input.

## Consequences

Three layout codebases stay, but they get thinner. New screens start in the core: logic and text first, then three small views. Behaviour stays the same across platforms because one implementation decides it.

## Security implications

No change to trust boundaries. Strings shown in consent and permission prompts come from the core and must never include secrets.
