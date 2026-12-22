#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit

readonly CHECKS_WORKFLOW=.github/workflows/ci.yml

main() {
  local merge tree head run
  merge=$(merged_tree_and_head)
  if [[ -z $merge ]]; then
    record_full_run "$PUSHED_COMMIT is no merge commit of two parents."
    return
  fi
  read -r tree head <<< "$merge"
  run=$(passing_run_that_tested "$tree" "$head")
  if [[ -n $run ]]; then
    record_repeat "pull request run $run passed on tree $tree of $PUSHED_COMMIT."
  else
    record_full_run "no passing pull request run of $head tested tree $tree of $PUSHED_COMMIT."
  fi
}

merged_tree_and_head() {
  gh api "repos/$GITHUB_REPOSITORY/git/commits/$PUSHED_COMMIT" \
    --jq 'select(.parents | length == 2) | "\(.tree.sha) \(.parents[1].sha)"'
}

passing_run_that_tested() {
  local tree=$1 head=$2 runs run
  runs=$(runs_that_recorded "$tree" "$head")
  for run in $runs; do
    if is_passing_pull_request_run "$run"; then
      echo "$run"
      return
    fi
  done
}

runs_that_recorded() {
  local tree=$1 head=$2
  gh api --method GET "repos/$GITHUB_REPOSITORY/actions/artifacts" \
    -f name="$TESTED_TREE_PREFIX$tree" -f per_page=100 \
    --jq ".artifacts[].workflow_run
          | select(.head_sha == \"$head\" and .head_repository_id == .repository_id)
          | .id"
}

is_passing_pull_request_run() {
  local run=$1 verdict
  verdict=$(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$run" \
    --jq "[.event, .path, .status, .conclusion] == [\"pull_request\", \"$CHECKS_WORKFLOW\", \"completed\", \"success\"]")
  [[ $verdict == true ]]
}

record_repeat() {
  local reason=$1
  echo "Skip the repeated checks: $reason"
  write_output repeated=true
}

record_full_run() {
  local reason=$1
  echo "Run every check: $reason"
  write_output repeated=false
}

write_output() {
  echo "$1" >> "$GITHUB_OUTPUT"
}

main
