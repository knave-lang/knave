#!/usr/bin/env bash
set -euo pipefail

readonly HERE=.github/release

main() {
  local part runs=() run failures=0
  for part in "$HERE"/tests/*.sh; do
    bash "$HERE/testing/run-part.sh" "$part" &
    runs+=("$!")
  done
  for run in "${runs[@]}"; do
    wait "$run" || failures=$((failures + 1))
  done
  if [[ $failures -gt 0 ]]; then
    echo "$failures parts of the tests of $HERE failed" >&2
    exit 1
  fi
  echo "every test of $HERE passed"
}

main
