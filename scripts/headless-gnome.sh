#!/usr/bin/env bash
# Runs a command inside a headless GNOME Wayland session, with PipeWire, the desktop portals
# and the accessibility bus. Used to test the Wayland screen-sharing portal without a screen, and
# sound without a sound card.
#
#   scripts/headless-gnome.sh cargo test -p cdrp-platform --test wayland_portal -- --ignored
#
# Needs: gnome-shell, xdg-desktop-portal-gnome, pipewire, wireplumber, at-spi2-core,
# python3-pyatspi (see docs/TESTING_STRATEGY.md).
set -euo pipefail

# GNOME Shell needs a system bus. Desktops have one; containers may not, or may keep the
# socket of a bus that died with an earlier run.
if ! dbus-send --system --print-reply --dest=org.freedesktop.DBus /org/freedesktop/DBus \
  org.freedesktop.DBus.GetId >/dev/null 2>&1; then
  mkdir -p /run/dbus
  rm -f /run/dbus/system_bus_socket /run/dbus/pid
  dbus-uuidgen --ensure=/etc/machine-id
  dbus-daemon --system --fork
fi

if [ "${CROSSDESK_IN_HEADLESS_GNOME:-}" != "1" ]; then
  runtime="$(mktemp -d)"
  chmod 700 "$runtime"
  export XDG_RUNTIME_DIR="$runtime" CROSSDESK_IN_HEADLESS_GNOME=1
  exec dbus-run-session -- "$0" "$@"
fi

export XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland WAYLAND_DISPLAY=wayland-0
# Services the bus starts later (the portals) must see these too, as in a real session.
dbus-update-activation-environment XDG_CURRENT_DESKTOP XDG_SESSION_TYPE WAYLAND_DISPLAY \
  XDG_RUNTIME_DIR
log="$XDG_RUNTIME_DIR/session.log"
pids=()
cleanup() {
  for pid in "${pids[@]}"; do kill "$pid" 2>/dev/null || true; done
}
trap cleanup EXIT

start() {
  "$@" >>"$log" 2>&1 &
  pids+=("$!")
}

wait_for_name() {
  for _ in $(seq 100); do
    if gdbus call --session --dest org.freedesktop.DBus --object-path /org/freedesktop/DBus \
      --method org.freedesktop.DBus.NameHasOwner "$1" 2>/dev/null | grep -q true; then
      return 0
    fi
    sleep 0.2
  done
  echo "headless GNOME did not start ($1 missing). Log:" >&2
  tail -n 40 "$log" >&2
  return 1
}

wait_for_file() {
  for _ in $(seq 100); do
    [ -e "$1" ] && return 0
    sleep 0.1
  done
  echo "$1 did not appear. Log:" >&2
  tail -n 40 "$log" >&2
  return 1
}

start /usr/libexec/at-spi-bus-launcher --launch-immediately
start pipewire
# WirePlumber links screen streams to their readers; it gives up if PipeWire is not up yet.
# Its Bluetooth monitors need logind, which containers lack: switch them off.
wait_for_file "$XDG_RUNTIME_DIR/pipewire-0"
wireplumber_config="$XDG_RUNTIME_DIR/config/wireplumber/bluetooth.lua.d"
mkdir -p "$wireplumber_config"
printf 'bluez_monitor.enabled = false\nbluez_midi_monitor.enabled = false\n' \
  >"$wireplumber_config/60-headless.lua"
# It remembers volumes and the standard output in ~/.local/state: tests must not change those of
# the person who runs them.
start env XDG_CONFIG_HOME="$XDG_RUNTIME_DIR/config" XDG_STATE_HOME="$XDG_RUNTIME_DIR/state" \
  wireplumber
start gnome-shell --headless --wayland --no-x11 \
  --virtual-monitor 1280x800 --virtual-monitor 1024x768
wait_for_name org.gnome.Mutter.ScreenCast
wait_for_name org.gnome.Shell

"$@"
