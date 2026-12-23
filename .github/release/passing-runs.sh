#!/usr/bin/env bash
source .github/macos/start-command.sh

unmet_checks() {
  local commit=$1 ci_runs macos_runs
  ci_runs=$(gh run list --workflow CI --event push --commit "$commit" --limit 100 --json status,conclusion)
  macos_runs=$(gh run list --workflow macos.yml --commit "$commit" --limit 100 --json status,conclusion)
  unmet_check 'CI' "$ci_runs"
  unmet_check 'the macOS checks' "$macos_runs"
}

unmet_check() {
  local name=$1 runs=$2
  if ! some_run_passed "$runs"; then
    echo "$name did not pass: $(newest_run "$runs")."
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
