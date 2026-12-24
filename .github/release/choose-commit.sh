#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit
source .github/macos/start-command.sh
source .github/release/release-subject.sh
source .github/release/passing-runs.sh
source .github/release/refuse.sh
source .github/release/unpublished-changes.sh

readonly START_HINT="To run the macOS checks, which take only the head of main, run: $START_COMMAND"

main() {
  local commit
  if [[ -n $NAMED_COMMIT ]]; then
    commit=$(named_passing_commit)
  else
    commit=$(newest_passing_commit)
  fi
  require_unpublished_changes "$commit"
  echo "commit=$commit" >> "$GITHUB_OUTPUT"
  echo "Releases commit $commit: $(git log -1 --format=%s "$commit")" >> "$GITHUB_STEP_SUMMARY"
}

named_passing_commit() {
  local commit unmet
  commit=$(commit_of_main "$NAMED_COMMIT")
  if is_release_commit "$commit"; then
    refuse "$commit is a release commit, and CI checks nothing on one. Name the commit that it released."
  fi
  unmet=$(unmet_checks "$commit")
  if [[ -n $unmet ]]; then
    refuse "$(reason_not_to_release "$commit" "$unmet")"
  fi
  echo "$commit"
}

commit_of_main() {
  local commits
  [[ $1 =~ ^[0-9a-f]{7,40}$ ]] || refuse "'$1' is no commit hash of 7 to 40 characters."
  commits=$(git rev-list --first-parent origin/main)
  grep "^$1" <<< "$commits" || refuse "$1 is not a commit that a push put on main."
}

newest_passing_commit() {
  local commits commit unmet
  commits=$(git rev-list --first-parent "$LATEST..origin/main")
  for commit in $commits; do
    if is_release_commit "$commit"; then
      continue
    fi
    unmet=$(unmet_checks "$commit")
    if [[ -z $unmet ]]; then
      echo "$commit"
      return
    fi
  done
  refuse "No commit of main since $LATEST passed both CI and the macOS checks. $START_HINT"
}

require_unpublished_changes() {
  local commit=$1 changes hint
  if git merge-base --is-ancestor "$commit" "$PUBLISHED"; then
    refuse "$commit holds nothing since $PUBLISHED."
  fi
  changes=$(unpublished_changes "$commit")
  if [[ -z $changes ]]; then
    hint=$(hint_at_newer_changes)
    refuse "$commit holds the same files as $PUBLISHED, apart from the version.$hint"
  fi
}

hint_at_newer_changes() {
  local head changes unmet
  head=$(git rev-parse origin/main)
  if is_release_commit "$head"; then
    return
  fi
  changes=$(unpublished_changes "$head")
  unmet=$(unmet_checks "$head")
  if [[ -n $changes && -n $unmet ]]; then
    echo " Newer commits of main hold more, but $(reason_not_to_release "$head" "$unmet")"
  fi
}

reason_not_to_release() {
  echo "$1 is not ready to release: ${2//$'\n'/ } $START_HINT"
}

is_release_commit() {
  is_release_subject "$(git log -1 --format=%s "$1")"
}

main
