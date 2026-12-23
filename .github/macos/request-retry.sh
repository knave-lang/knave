#!/usr/bin/env bash
set -euo pipefail
source .github/macos/attempt.sh

main() {
  local results
  results=$(macos_results)
  if some_job_got_no_mac "$results" && attempts_remain; then
    gh workflow run macos-retry.yml --ref main -f run_id="$GITHUB_RUN_ID"
  fi
}

main
