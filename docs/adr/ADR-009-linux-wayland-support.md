# ADR-009: Linux Wayland support through XDG portals

Status: Accepted

## Context

Ubuntu 24.04 defaults to Wayland, where apps cannot read the screen or inject input directly.

## Problem

X11 APIs do not work for native Wayland sessions.

## Considered alternatives

- Require X11 sessions.
- Compositor-specific protocols (wlroots, KWin).
- XDG Desktop Portal: ScreenCast + RemoteDesktop.

## Decision

On Wayland, CrossDesk opens one RemoteDesktop portal session with screen sharing (via ashpd), reads frames from PipeWire, injects input through the portal, and stores the restore token so later starts need no dialog until the user revokes it. X11 sessions use GetImage + XTEST. Clipboard uses wlr-data-control where available and falls back to XWayland. The WebKitGTK DMA-BUF renderer is disabled on NVIDIA to avoid blank windows.

## Consequences

Works on GNOME 46+ and KDE Plasma 6 without root. The first start shows a system dialog. GNOME does not offer data-control, so clipboard sync there relies on XWayland.

## Security implications

The compositor, not CrossDesk, decides what may be shared; the user sees the system's own sharing indicator.
