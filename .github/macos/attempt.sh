#!/usr/bin/env bash

readonly MAXIMUM_ATTEMPTS=3

macos_results() {
  local results
  results=$(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100" --jq '
    .jobs[]
    | select(.labels | index("macos-latest"))
    | (if .conclusion == "success" then "passed" elif .runner_id == 0 then "no-mac" else "failed" end) as $result
    | [$result, .name, .conclusion] | @tsv')
  if [[ -z $results ]]; then
    echo "::error::GitHub lists no job on macos-latest in attempt $GITHUB_RUN_ATTEMPT of run $GITHUB_RUN_ID" >&2
    return 1
  fi
  echo "$results"
}

some_job_got_no_mac() {
  grep -q '^no-mac' <<< "$1"
}

attempts_remain() {
  ((GITHUB_RUN_ATTEMPT < MAXIMUM_ATTEMPTS))
}
