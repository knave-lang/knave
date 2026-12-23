#!/usr/bin/env bash

readonly RECORDED_ISSUES=$PWD/.github/issues/fixtures/issues.json

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export PATH=$PWD/.github/testing:$PATH
export CALLS=$scratch/calls ISSUES=$scratch/issues.json CREATED_ISSUE_NUMBER=1200
export COMMIT_UNDER_TEST=0000000000000000000000000000000000000001
export GITHUB_REPOSITORY=knave-lang/knave RUN_URL=https://example.com/7

every_issue_is() {
  jq --arg state "$1" 'map(.state = $state)' "$RECORDED_ISSUES" > "$ISSUES"
}

no_issue_exists() {
  echo '[]' > "$ISSUES"
}

expect_call() {
  grep -qF -- "$1" "$CALLS" || fail "no call: $1"
}

expect_no_call() {
  ! grep -qF -- "$1" "$CALLS" || fail "an unexpected call: $(cat "$CALLS")"
}

fail() {
  echo "$(failing_test "${FUNCNAME[@]:1}"): $1" >&2
  exit 1
}

failing_test() {
  while [[ $1 == expect_* ]]; do
    shift
  done
  echo "$1"
}
