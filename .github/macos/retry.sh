#!/usr/bin/env bash
set -euo pipefail

main() {
  until run_completed; do
    sleep "$SECONDS_BETWEEN_READS"
  done
  gh run rerun "$RUN_ID" --failed
}

run_completed() {
  [[ $(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$RUN_ID" --jq .status) == completed ]]
}

main
