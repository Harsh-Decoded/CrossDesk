#!/usr/bin/env bash
# Runs one CI command. When it fails, the error lines and the end of the output are also
# reported as GitHub annotations, so the cause shows up in the checks list.
set -uo pipefail

log="$(mktemp)"
"$@" 2>&1 | tee "$log"
status=${PIPESTATUS[0]}

annotate() {
  # Annotations are one line: strip colours and encode %, CR and LF.
  sed -E 's/\x1b\[[0-9;]*[A-Za-z]//g' | tr -d '\r' | awk 'BEGIN { ORS = "%0A" } { gsub(/%/, "%25"); print }'
}

if [ "$status" -ne 0 ]; then
  errors="$(grep -E -A 6 '(^error|^Error|^e: |^w: |FAILED|panicked|FAIL |: error|error:|✘|Warning: .*error)' "$log" | head -n 120 | annotate)"
  [ -n "$errors" ] && echo "::error title=$1 errors::$errors"
  echo "::error title=$1 output tail::$(tail -n 40 "$log" | annotate)"
fi
rm -f "$log"
exit "$status"
