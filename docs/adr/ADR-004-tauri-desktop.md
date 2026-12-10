# ADR-004: Tauri 2 with React for the desktop app

Status: Accepted

## Context

Windows and Linux need a tray app with a modern, accessible UI and a small footprint.

## Problem

Electron ships a full browser per app; native toolkits double the UI work.

## Considered alternatives

- Electron.
- Qt.
- Native per OS (WinUI, GTK).
- Tauri 2 + React + TypeScript.

## Decision

Tauri 2 hosts a React UI in the system webview. Rust commands are the only bridge; video frames go through IPC channels and are decoded with WebCodecs, falling back to Rust decoding.

## Consequences

Small installers, one UI codebase, direct use of the Rust core. Webview differences (WebView2 vs WebKitGTK) need testing.

## Security implications

Strict CSP, no remote content, minimal capabilities, every command validates its input.
