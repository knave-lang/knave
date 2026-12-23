#!/usr/bin/env bash
set -euo pipefail
source .github/macos/start-command.sh

main() {
  local runs
  runs=$(gh run list --workflow macos.yml --commit "$COMMIT" --limit 100 --json status,conclusion)
  if ! some_run_passed "$runs"; then
    echo "::error::The macOS checks did not pass on $COMMIT: $(newest_run "$runs"). Unless a run is under way, start one with: $START_COMMAND"
    exit 1
  fi
}

some_run_passed() {
  jq -e 'any(.conclusion == "success")' <<< "$1" > /dev/null
}

newest_run() {
  jq -r 'if . == [] then "no run exists"
    elif .[0].status == "completed" then "the newest run ended with \(.[0].conclusion)"
    else "the newest run is \(.[0].status)" end' <<< "$1"
}

main
