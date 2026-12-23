#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit
source .github/release/refuse.sh

main() {
  local commits
  commits=$(git rev-list --reverse --first-parent "$PUBLISHED..$COMMIT")
  if [[ -z $commits ]]; then
    refuse "$COMMIT holds nothing since $PUBLISHED"
  fi
  pull_requests_of "$commits" | jq -s 'unique_by(.number)' > "$PULL_REQUESTS"
  echo "labels=$(jq -r '[.[].labels[]] | unique | join(" ")' "$PULL_REQUESTS")" >> "$GITHUB_OUTPUT"
}

pull_requests_of() {
  local commit
  for commit in $1; do
    gh api "repos/$GITHUB_REPOSITORY/commits/$commit/pulls" --jq '.[] | {number, title, labels: [.labels[].name]}'
  done
}

main
