#!/usr/bin/env bash
set -uo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/../release/release-subject.sh"

readonly BASELINE_COUNTS=target/bench/baseline.tsv
readonly BASE_SOURCE=target/bench/base-source
readonly REUSED_NOTES=refs/notes/reused-bench

main() {
  local base=$1 parent origin
  mkdir -p "$(dirname "$BASE_SOURCE")"
  parent=$(git rev-parse "$base^1")
  if origin=$(recall_and_print_origin "$base"); then
    report_recalled "$origin"
  elif is_release "$base" && origin=$(recall_and_print_origin "$parent"); then
    report_recalled "$origin of ${parent::7}, the parent of the release commit ${base::7}"
  else
    report_unrecalled
  fi
}

recall_and_print_origin() {
  if recall_from "$NOTES" "$1"; then
    echo "the history"
  elif note_merged_pull_request_counts "$1" && recall_from "$REUSED_NOTES" "$1"; then
    echo "the merged pull request"
  else
    return 1
  fi
}

recall_from() {
  nix develop .#ci -c cargo xtask bench recall --notes-ref "$1" "$2" --save "$BASELINE_COUNTS" >&2
}

note_merged_pull_request_counts() {
  local commit=$1 head run download
  head=$(merged_pull_request_head "$commit") && [ -n "$head" ] || return 1
  download=$(mktemp -d)
  for run in $(ci_runs_of "$head"); do
    if download_counts "$run" "$commit" "$download"; then
      git_as_bot notes --ref="$REUSED_NOTES" add -f -F "$download/candidate.tsv" "$commit"
      return
    fi
  done
  return 1
}

merged_pull_request_head() {
  gh api "repos/$GITHUB_REPOSITORY/commits/$1/pulls" --jq "
    [.[] | select(.merged_at != null
                  and .merge_commit_sha == \"$1\"
                  and .head.repo.full_name == env.GITHUB_REPOSITORY)
         | .head.sha] | first // empty"
}

ci_runs_of() {
  gh api --method GET "repos/$GITHUB_REPOSITORY/actions/workflows/ci.yml/runs" \
    -f head_sha="$1" -f event=pull_request \
    --jq '.workflow_runs[] | select(.head_repository.full_name == env.GITHUB_REPOSITORY) | .id'
}

download_counts() {
  local run=$1 commit=$2 directory=$3 tree
  tree=$(git rev-parse "$commit^{tree}")
  gh run download "$run" --repo "$GITHUB_REPOSITORY" --name "$TREE_COUNTS-$tree" --dir "$directory"
}

git_as_bot() {
  git -c user.name='github-actions[bot]' -c user.email='41898282+github-actions[bot]@users.noreply.github.com' "$@"
}

is_release() {
  is_release_subject "$(git log -1 --format=%s "$1")"
}

report_recalled() {
  echo "$1" > "$BASE_SOURCE"
  echo "recalled=true" >> "$GITHUB_OUTPUT"
  echo "::notice title=Base counts found::The base counts come from $1."
}

report_unrecalled() {
  echo "a new measurement" > "$BASE_SOURCE"
  echo "recalled=false" >> "$GITHUB_OUTPUT"
  echo "::notice title=Base counts missing::No saved counts are usable, so the job measures the base."
}

main "$@"
