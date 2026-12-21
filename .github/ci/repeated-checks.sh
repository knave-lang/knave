#!/usr/bin/env bash
set -euo pipefail

readonly CHECKS_WORKFLOW=.github/workflows/ci.yml

merge_commit() {
  gh api "repos/$GITHUB_REPOSITORY/git/commits/$PUSHED_COMMIT" \
    --jq 'select(.parents | length == 2) | "\(.tree.sha) \(.parents[1].sha)"'
}

runs_that_recorded() {
  gh api --method GET "repos/$GITHUB_REPOSITORY/actions/artifacts" \
    -f name="$TESTED_TREE_PREFIX$1" -f per_page=100 \
    --jq ".artifacts[].workflow_run
          | select(.head_sha == \"$2\" and .head_repository_id == .repository_id)
          | .id"
}

is_passing_pull_request_run() {
  local verdict
  verdict=$(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$1" \
    --jq "[.event, .path, .status, .conclusion] == [\"pull_request\", \"$CHECKS_WORKFLOW\", \"completed\", \"success\"]")
  [[ $verdict == true ]]
}

decide() {
  echo "$2"
  echo "repeated=$1" >> "$GITHUB_OUTPUT"
}

merge=$(merge_commit)
if [[ -z $merge ]]; then
  decide false "Run every check: $PUSHED_COMMIT is no merge commit of two parents."
  exit 0
fi
read -r tree head <<< "$merge"

runs=$(runs_that_recorded "$tree" "$head")
for run in $runs; do
  if is_passing_pull_request_run "$run"; then
    decide true "Skip the repeated checks: pull request run $run passed on tree $tree of $PUSHED_COMMIT."
    exit 0
  fi
done
decide false "Run every check: no passing pull request run of $head tested tree $tree of $PUSHED_COMMIT."
