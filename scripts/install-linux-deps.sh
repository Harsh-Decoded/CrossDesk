#!/usr/bin/env bash
# System packages needed to build CrossDesk on Ubuntu 24.04 (core, PipeWire capture, pasted files, Tauri).
set -euo pipefail

apt-get update
apt-get install -y --no-install-recommends \
  build-essential clang libclang-dev cmake nasm pkg-config \
  libpipewire-0.3-dev libspa-0.2-dev \
  libwebkit2gtk-4.1-dev libayatana-appindicator3-dev librsvg2-dev libxdo-dev libssl-dev \
  fuse3 dbus-daemon xvfb
