#!/usr/bin/env bash
set -euo pipefail

source .github/testing/sandbox.sh
source .github/testing/expectations.sh

readonly HERE=.github/macos
readonly FIXTURES=$HERE/fixtures
readonly RETRY_CALL='gh workflow run macos-retry.yml --ref main -f run_id=7'
readonly ISSUE_NUMBER=1100

export GITHUB_STEP_SUMMARY=$scratch/summary STATUSES=$scratch/statuses RUNS=$scratch/runs.json
export GITHUB_RUN_ID=7 GITHUB_SHA=$COMMIT_UNDER_TEST ISSUE_TITLE='macOS checks'

main() {
  a_pass_is_summarized
  a_shortage_below_the_limit_is_summarized_as_a_retry
  a_shortage_at_the_limit_is_told_apart_from_a_failure
  a_failed_check_is_summarized
  a_timeout_beside_a_shortage_is_summarized_as_a_failure
  a_report_of_a_dispatched_run_leaves_the_issue
  a_shortage_below_the_limit_requests_a_retry
  a_shortage_at_the_limit_requests_no_retry
  a_pass_or_a_failed_check_requests_no_retry
  a_scheduled_failure_creates_the_issue
  a_scheduled_failure_comments_on_the_open_issue
  a_scheduled_failure_reopens_the_closed_issue
  a_failed_reopen_fails_the_report
  a_scheduled_pass_closes_the_open_issue
  a_scheduled_pass_leaves_a_closed_issue
  a_scheduled_pass_needs_no_issue
  a_scheduled_shortage_leaves_the_issue
  a_run_with_no_macos_job_is_an_error
  a_retry_waits_for_the_run_to_complete
  a_release_needs_a_passing_run
  echo "every test of $HERE passed"
}

a_pass_is_summarized() {
  report $FIXTURES/passed.json workflow_dispatch 1
  expect_summary '`cargo (macos-latest)` passed.'
  expect_summary '`flake (macos-latest)` passed.'
  expect_no_summary 'ubuntu-latest'
}

a_shortage_below_the_limit_is_summarized_as_a_retry() {
  report $FIXTURES/one-no-mac.json workflow_dispatch 2
  expect_summary '`cargo (macos-latest)` never ran, because GitHub assigned no Mac.'
  expect_summary 'tries again, up to 3 attempts'
}

a_shortage_at_the_limit_is_told_apart_from_a_failure() {
  report $FIXTURES/no-mac.json workflow_dispatch 3
  expect_summary 'got no Mac in 3 attempts and does not try again'
  expect_summary 'gh workflow run macos.yml --ref main'
  expect_no_summary 'failed on a Mac'
}

a_failed_check_is_summarized() {
  report $FIXTURES/failed-check.json workflow_dispatch 1
  expect_summary '`cargo (macos-latest)` failed on a Mac, with conclusion `failure`.'
  expect_no_summary 'assigned no Mac'
}

a_timeout_beside_a_shortage_is_summarized_as_a_failure() {
  report $FIXTURES/timeout-and-no-mac.json workflow_dispatch 1
  expect_summary '`cargo (macos-latest)` failed on a Mac, with conclusion `cancelled`.'
  expect_summary '`flake (macos-latest)` never ran'
}

a_report_of_a_dispatched_run_leaves_the_issue() {
  every_issue_is open
  report $FIXTURES/failed-check.json workflow_dispatch 1
  expect_no_call 'gh'
}

a_shortage_below_the_limit_requests_a_retry() {
  request_retry $FIXTURES/one-no-mac.json 2
  expect_call "$RETRY_CALL"
  request_retry $FIXTURES/timeout-and-no-mac.json 1
  expect_call "$RETRY_CALL"
}

a_shortage_at_the_limit_requests_no_retry() {
  request_retry $FIXTURES/no-mac.json 3
  expect_no_call 'gh'
}

a_pass_or_a_failed_check_requests_no_retry() {
  request_retry $FIXTURES/passed.json 1
  expect_no_call 'gh'
  request_retry $FIXTURES/failed-check.json 1
  expect_no_call 'gh'
}

a_scheduled_failure_creates_the_issue() {
  no_issue_exists
  report $FIXTURES/failed-check.json schedule 1
  expect_call 'gh issue create --title macOS checks --body The macOS checks failed'
}

a_scheduled_failure_comments_on_the_open_issue() {
  every_issue_is open
  report $FIXTURES/failed-check.json schedule 1
  expect_call "gh issue comment $ISSUE_NUMBER --body The macOS checks failed"
  expect_no_call 'gh issue reopen'
  expect_no_call 'gh issue create'
}

a_scheduled_failure_reopens_the_closed_issue() {
  every_issue_is closed
  report $FIXTURES/failed-check.json schedule 1
  expect_call "gh issue comment $ISSUE_NUMBER --body The macOS checks failed"
  expect_call "gh issue reopen $ISSUE_NUMBER"
}

a_failed_reopen_fails_the_report() {
  every_issue_is closed
  if REFUSED_CALL='issue reopen' report $FIXTURES/failed-check.json schedule 1 2> /dev/null; then
    fail "the report passed although the reopen failed"
  fi
}

a_scheduled_pass_closes_the_open_issue() {
  every_issue_is open
  report $FIXTURES/passed.json schedule 1
  expect_call "gh issue close $ISSUE_NUMBER --comment The macOS checks passed"
}

a_scheduled_pass_leaves_a_closed_issue() {
  every_issue_is closed
  report $FIXTURES/passed.json schedule 1
  expect_no_call 'gh'
}

a_scheduled_pass_needs_no_issue() {
  no_issue_exists
  report $FIXTURES/passed.json schedule 1
  expect_no_call 'gh'
}

a_scheduled_shortage_leaves_the_issue() {
  every_issue_is open
  report $FIXTURES/no-mac.json schedule 3
  expect_no_call 'gh'
}

a_run_with_no_macos_job_is_an_error() {
  local jobs=$scratch/no-macos-job.json
  jq '.jobs |= map(select(.labels != ["macos-latest"]))' "$FIXTURES/passed.json" > "$jobs"
  every_issue_is open
  if report "$jobs" schedule 1 2> /dev/null; then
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
  : > "$GITHUB_STEP_SUMMARY"
  GITHUB_EVENT_NAME=$2 run_on_jobs "$1" "$3" report.sh
}

request_retry() {
  run_on_jobs "$1" "$2" request-retry.sh
}

run_on_jobs() {
  : > "$CALLS"
  JOBS=$1 GITHUB_RUN_ATTEMPT=$2 bash "$HERE/$3"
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

main
