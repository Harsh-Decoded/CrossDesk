#!/usr/bin/env bash
# Plays the connection scenarios against the real desktop app as host, with a viewer that
# drives the core the way the phone apps do (crates/cdrp-ffi/examples/phone.rs). Checks the
# screen after each step through the accessibility bus, as a person would look at it.
#
# Build first, then run inside a headless GNOME session:
#   (cd apps/desktop && pnpm build)
#   cargo build -p crossdesk-desktop --features tauri/custom-protocol
#   cargo build -p cdrp-ffi --example phone
#   scripts/headless-gnome.sh scripts/desktop-host-scenarios.sh
#
# CROSSDESK_PYTHON names a Python with the Atspi bindings if python3 has none.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
python="${CROSSDESK_PYTHON:-python3}"
phone="$root/target/debug/examples/phone"
address=127.0.0.1:46464
password="long secret phrase"
HOME="$(mktemp -d)"
export HOME

ui() { "$python" "$root/scripts/crossdesk-ui.py" "$@"; }
portal() { "$python" "$root/scripts/portal-dialog.py" "$@"; }

# The phone: commands go in through a pipe, what its screen shows comes out in a file.
phone_pid=""
start_phone() {
  rm -f "$HOME/phone.in" "$HOME/phone.out"
  mkfifo "$HOME/phone.in"
  "$phone" connect "$address" "$@" <"$HOME/phone.in" >"$HOME/phone.out" 2>&1 &
  phone_pid=$!
  exec 3>"$HOME/phone.in"
}
press_cancel_on_phone() { echo cancel >&3; }
stop_phone() {
  exec 3>&-
  wait "$phone_pid" 2>/dev/null || true
}
phone_shows() {
  for _ in $(seq 200); do
    grep -q -E "$1" "$HOME/phone.out" 2>/dev/null && return 0
    sleep 0.1
  done
  echo "the phone never showed '$1'; it showed:" >&2
  cat "$HOME/phone.out" >&2
  return 1
}

# The question does not accept an answer in its first half second.
read_question() {
  ui wait-shown "wants to connect"
  sleep 1
}

passed=0
scenario() {
  echo "--- $1"
}
ok() {
  passed=$((passed + 1))
  echo "    ok"
}

"$phone" prepare-host "$HOME/.local/share/crossdesk" "$password"
"$root/target/debug/crossdesk-desktop" >"$HOME/app.log" 2>&1 &
app_pid=$!
finish() {
  local result=$?
  kill "$app_pid" 2>/dev/null || true
  [ -n "$phone_pid" ] && kill "$phone_pid" 2>/dev/null || true
  if [ "$result" -ne 0 ]; then
    echo "the log of the app ends with:" >&2
    tail -n 30 "$HOME/app.log" >&2
  fi
}
trap finish EXIT
ui wait-shown "Who can connect"

scenario "Cancel while the host asks 'Allow?': the question closes"
start_phone
phone_shows "^awaiting "
ui wait-shown "wants to connect"
press_cancel_on_phone
phone_shows "^cancelled$"
ui wait-gone "wants to connect"
stop_phone
ok

scenario "Cancel while GNOME asks which screen to share: the dialog closes, no session"
start_phone "$password"
portal wait-count 1
press_cancel_on_phone
phone_shows "^cancelled$"
portal wait-count 0
ui wait-gone "Connected now"
stop_phone
ok

scenario "Declining GNOME's dialog reads as declined on the phone"
start_phone "$password"
portal wait-count 1
portal press Cancel
phone_shows "^failed They said no$"
portal wait-count 0
stop_phone
ok

scenario "Password after all that: one dialog, Share, then the picture"
start_phone "$password"
portal wait-count 1
portal press Share
phone_shows "^live$"
phone_shows "^picture$"
ui wait-shown "Connected now"
press_cancel_on_phone
ui wait-gone "Connected now"
stop_phone
ok

scenario "The next connection is not asked again and gets the picture"
start_phone "$password"
phone_shows "^live$"
portal wait-count 0
phone_shows "^picture$"
press_cancel_on_phone
ui wait-gone "Connected now"
stop_phone
ok

scenario "Allow on the host, then the picture"
start_phone
phone_shows "^awaiting "
read_question
ui press "Allow"
phone_shows "^live$"
phone_shows "^picture$"
press_cancel_on_phone
ui wait-gone "Connected now"
stop_phone
ok

scenario "Decline on the host reads as declined on the phone"
start_phone
phone_shows "^awaiting "
read_question
ui press "Decline"
phone_shows "^failed They said no$"
ui wait-gone "wants to connect"
stop_phone
ok

scenario "End on the host: the phone sees that the session ended"
start_phone "$password"
phone_shows "^picture$"
ui press "End the session with Phone"
phone_shows "^ended Session ended$"
ui wait-gone "Connected now"
stop_phone
ok

echo "all $passed scenarios passed"
