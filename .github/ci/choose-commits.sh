#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit

main() {
  local heads
  if ! heads=$(passing_heads); then
    echo "::warning::Cannot read the earlier runs of $JOB_NAME, so this run skips no commit."
    heads=""
  fi
  report_choice "$heads"
  write_choice "$heads"
}

passing_heads() {
  local runs run head unchecked passes heads=""
  runs=$(earlier_runs) || return
  for run in $runs; do
    head=${run#*:}
    unchecked=$(commits_beyond "$heads") || return
    if [[ $unchecked == *"$head"* ]]; then
      passes=$(passes_of_the_job_in "${run%:*}") || return
      heads+=${passes:+ $head}
    fi
  done
  echo "$heads"
}

earlier_runs() {
  gh api --paginate --method GET "repos/$GITHUB_REPOSITORY/actions/workflows/ci.yml/runs" \
    -f branch="$HEAD_BRANCH" -f event=pull_request -f per_page=100 \
    --jq ".workflow_runs[]
          | select(any(.pull_requests[]; .number == $PULL_REQUEST))
          | \"\(.id):\(.head_sha)\""
}

passes_of_the_job_in() {
  gh api --paginate --method GET "repos/$GITHUB_REPOSITORY/actions/runs/$1/jobs" \
    -f filter=all -f per_page=100 \
    --jq ".jobs[] | select(.name == \"$JOB_NAME\" and .conclusion == \"success\") | .id"
}

commits_beyond() {
  local heads=$1
  git rev-list --reverse HEAD^2 --not HEAD^1 $heads
}

report_choice() {
  local heads=$1 head all unchecked
  all=$(count_beyond "")
  unchecked=$(count_beyond "$heads")
  for head in $heads; do
    echo "An earlier run of $JOB_NAME passed on $head, which covers every commit it reaches."
  done
  echo "Skip $((all - unchecked)) commits and check $unchecked."
}

count_beyond() {
  local heads=$1
  git rev-list --count HEAD^2 --not HEAD^1 $heads
}

write_choice() {
  local commits
  commits=$(commits_beyond "$1")
  echo "commits=${commits//$'\n'/ }" >> "$GITHUB_OUTPUT"
}

main
