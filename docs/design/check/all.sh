#!/bin/bash
# Builds the screens and runs every check. A change to the design is ready when this is clean.
#
#   docs/design/check/all.sh

cd "$(dirname "$0")/.." || exit 1
python3 src/make.py || exit 1

problems=0
# Runs the given commands at the same time and remembers when one of them fails.
together() {
  local pids=()
  for command in "$@"; do $command & pids+=($!); done
  for pid in "${pids[@]}"; do wait "$pid" || problems=1; done
}

together "python3 check/rules.py" "node check/contrast.js" "node check/core_colors.js" "node check/clicks.js" "node check/render.js"
together "node check/render.js --small" "node check/render.js --long"
together "node check/render.js --brands"
[ "$problems" -eq 0 ] && echo "All checks passed." || echo "There are problems, see above."
exit "$problems"
