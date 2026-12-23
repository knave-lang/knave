#!/usr/bin/env bash
set -euo pipefail

readonly HERE=.github/macos
readonly FIXTURES=$HERE/fixtures
readonly COMMIT_UNDER_TEST=0000000000000000000000000000000000000001
readonly RETRY_CALL='gh workflow run macos-retry.yml --ref main -f run_id=7'
readonly OPEN_ISSUE_TITLE='Nightly mutants'
readonly OPEN_ISSUE_NUMBER=599

scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT
export PATH=$PWD/$HERE/stub:$PATH
export CALLS=$scratch/calls GITHUB_STEP_SUMMARY=$scratch/summary
export ISSUES=$FIXTURES/issues.json STATUSES=$scratch/statuses RUNS=$scratch/runs.json
export GITHUB_REPOSITORY=knave-lang/knave GITHUB_RUN_ID=7 GITHUB_SHA=$COMMIT_UNDER_TEST RUN_URL=https://example.com/7

main() {
  a_pass_is_summarized_and_calls_nothing
  a_shortage_is_retried_below_the_limit
  a_shortage_at_the_limit_is_told_apart_from_a_failure
  a_failed_check_is_not_retried
  a_timeout_beside_a_shortage_is_a_failure_and_a_retry
  a_scheduled_failure_creates_the_issue
  a_scheduled_failure_reopens_and_comments_on_the_issue
  a_scheduled_pass_closes_the_open_issue
  a_scheduled_pass_leaves_a_closed_issue
  a_scheduled_shortage_leaves_the_issue
  a_run_with_no_macos_job_is_an_error
  a_retry_waits_for_the_run_to_complete
  a_release_needs_a_passing_run
  echo "every test of $HERE passed"
}

a_pass_is_summarized_and_calls_nothing() {
  report passed workflow_dispatch 1
  expect_summary '`cargo (macos-latest)` passed.'
  expect_summary '`flake (macos-latest)` passed.'
  expect_no_summary 'ubuntu-latest'
  expect_no_call 'gh'
}

a_shortage_is_retried_below_the_limit() {
  report one-no-mac workflow_dispatch 2
  expect_summary '`cargo (macos-latest)` never ran, because GitHub assigned no Mac.'
  expect_summary 'tries again, up to 3 attempts'
  expect_call "$RETRY_CALL"
}

a_shortage_at_the_limit_is_told_apart_from_a_failure() {
  report no-mac workflow_dispatch 3
  expect_summary 'got no Mac in 3 attempts and does not try again'
  expect_no_summary 'failed on a Mac'
  expect_no_call 'gh'
}

a_failed_check_is_not_retried() {
  report failed-check workflow_dispatch 1
  expect_summary '`cargo (macos-latest)` failed on a Mac, with conclusion `failure`.'
  expect_no_summary 'assigned no Mac'
  expect_no_call 'gh'
}

a_timeout_beside_a_shortage_is_a_failure_and_a_retry() {
  report timeout-and-no-mac workflow_dispatch 1
  expect_summary '`cargo (macos-latest)` failed on a Mac, with conclusion `cancelled`.'
  expect_summary '`flake (macos-latest)` never ran'
  expect_call "$RETRY_CALL"
}

a_scheduled_failure_creates_the_issue() {
  report failed-check schedule 1
  expect_call 'gh issue create --title macOS checks --body The macOS checks failed'
}

a_scheduled_failure_reopens_and_comments_on_the_issue() {
  ISSUE_TITLE=$OPEN_ISSUE_TITLE report failed-check schedule 1
  expect_call "gh issue reopen $OPEN_ISSUE_NUMBER"
  expect_call "gh issue comment $OPEN_ISSUE_NUMBER --body The macOS checks failed"
  expect_no_call 'gh issue create'
}

a_scheduled_pass_closes_the_open_issue() {
  ISSUE_TITLE=$OPEN_ISSUE_TITLE report passed schedule 1
  expect_call "gh issue close $OPEN_ISSUE_NUMBER"
}

a_scheduled_pass_leaves_a_closed_issue() {
  jq 'map(.state = "closed")' "$FIXTURES/issues.json" > "$scratch/closed.json"
  ISSUES=$scratch/closed.json ISSUE_TITLE=$OPEN_ISSUE_TITLE report passed schedule 1
  expect_no_call 'gh'
}

a_scheduled_shortage_leaves_the_issue() {
  ISSUE_TITLE=$OPEN_ISSUE_TITLE report no-mac schedule 3
  expect_no_call 'gh'
}

a_run_with_no_macos_job_is_an_error() {
  jq '.jobs |= map(select(.labels != ["macos-latest"]))' "$FIXTURES/passed.json" > "$scratch/no-macos-job.json"
  : > "$CALLS"
  if JOBS=$scratch/no-macos-job.json GITHUB_EVENT_NAME=schedule GITHUB_RUN_ATTEMPT=1 ISSUE_TITLE=$OPEN_ISSUE_TITLE \
    bash "$HERE/report.sh" > /dev/null; then
    fail "a run with no macOS job was accepted"
  fi
  expect_no_call 'gh'
}

a_retry_waits_for_the_run_to_complete() {
  : > "$CALLS"
  printf 'in_progress\ncompleted\n' > "$STATUSES"
  RUN_ID=7 SECONDS_BETWEEN_READS=0 bash "$HERE/retry.sh"
  [[ $(cat "$CALLS") == $'gh read status\ngh read status\ngh run rerun 7 --failed' ]] || fail "the calls were: $(cat "$CALLS")"
}

a_release_needs_a_passing_run() {
  expect_refusal '[]' 'no run exists'
  expect_refusal '[{"conclusion":"","status":"queued"}]' 'the newest run is queued'
  expect_refusal '[{"conclusion":"failure","status":"completed"}]' 'the newest run ended with failure'
  echo '[{"conclusion":"","status":"pending"},{"conclusion":"success","status":"completed"}]' > "$RUNS"
  COMMIT=$COMMIT_UNDER_TEST bash "$HERE/require-passing-run.sh" || fail "a passing run was refused"
}

report() {
  : > "$CALLS"
  : > "$GITHUB_STEP_SUMMARY"
  JOBS=$FIXTURES/$1.json GITHUB_EVENT_NAME=$2 GITHUB_RUN_ATTEMPT=$3 ISSUE_TITLE=${ISSUE_TITLE:-macOS checks} \
    bash "$HERE/report.sh"
}

expect_refusal() {
  local runs=$1 reason=$2 message
  echo "$runs" > "$RUNS"
  if message=$(COMMIT=$COMMIT_UNDER_TEST bash "$HERE/require-passing-run.sh"); then
    fail "a commit was accepted although $reason"
  fi
  [[ $message == *"$reason"*'gh workflow run macos.yml --ref main'* ]] || fail "the refusal reads: $message"
}

expect_summary() {
  grep -qF -- "$1" "$GITHUB_STEP_SUMMARY" || fail "the summary lacks: $1"
}

expect_no_summary() {
  ! grep -qF -- "$1" "$GITHUB_STEP_SUMMARY" || fail "the summary holds: $1"
}

expect_call() {
  grep -qF -- "$1" "$CALLS" || fail "no call: $1"
}

expect_no_call() {
  ! grep -qF -- "$1" "$CALLS" || fail "an unexpected call: $(cat "$CALLS")"
}

fail() {
  echo "${FUNCNAME[2]}: $1" >&2
  exit 1
}

main
