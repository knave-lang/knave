#!/usr/bin/env bash
set -uo pipefail

readonly PUSH_ATTEMPTS=10
readonly LONGEST_WAIT_SECONDS=10
readonly ORIGIN_NOTES=refs/notes/origin-bench

main() {
  for _ in $(seq "$PUSH_ATTEMPTS"); do
    git push origin "$NOTES" && return
    sleep "$((RANDOM % LONGEST_WAIT_SECONDS + 1))"
    merge_origin_notes
  done
  echo "::error::could not push $NOTES in $PUSH_ATTEMPTS attempts"
  return 1
}

merge_origin_notes() {
  git fetch --no-tags origin "+$NOTES:$ORIGIN_NOTES" &&
    git notes --ref="$NOTES" merge --strategy=ours "$ORIGIN_NOTES"
}

main
