#!/usr/bin/env bash
set -euo pipefail
source .github/testing/sandbox.sh
source .github/testing/expectations.sh

readonly HERE=$PWD/.github/ci
readonly FIXTURES=$HERE/fixtures

export GITHUB_OUTPUT=$scratch/output PULL_REQUEST_RUNS=$scratch/runs.json RUN_JOBS=$scratch/jobs
export PULL_REQUEST=1026 HEAD_BRANCH=build-rm-4b34 JOB_NAME='commit builds (ubuntu-latest)'
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export GIT_AUTHOR_NAME=tester GIT_AUTHOR_EMAIL=tester@example.com
export GIT_COMMITTER_NAME=tester GIT_COMMITTER_EMAIL=tester@example.com

main() {
  local test
  for test in \
    a_first_run_checks_every_commit \
    a_passing_head_covers_the_commits_it_reaches \
    a_passing_head_at_the_tip_covers_every_commit \
    a_job_without_a_pass_covers_no_commit \
    a_run_of_another_pull_request_covers_no_commit \
    a_rewrite_keeps_only_the_commits_that_a_passing_head_reaches \
    a_rewrite_of_every_commit_is_checked_in_full \
    a_passing_head_within_another_is_left_out_of_the_log \
    passing_heads_on_two_sides_of_a_merge_both_cover \
    a_failed_read_of_the_runs_checks_every_commit \
    a_failed_read_of_the_jobs_checks_every_commit \
    a_failed_read_of_the_commits_fails_the_choice; do
    echo "$test"
    start_pull_request
    "$test"
  done
  echo "every test of .github/ci passed"
}

a_first_run_checks_every_commit() {
  choose
  expect_commits "$early $middle $late"
  expect_log 'Skip 0 commits and check 3.'
}

a_passing_head_covers_the_commits_it_reaches() {
  run_ended "$middle" passed-on-the-second-attempt
  choose
  expect_commits "$late"
  expect_log "passed on $middle, which covers"
  expect_log 'Skip 2 commits and check 1.'
}

a_passing_head_at_the_tip_covers_every_commit() {
  run_ended "$late" passed-on-the-second-attempt
  choose
  expect_commits ''
  expect_log 'Skip 3 commits and check 0.'
}

a_job_without_a_pass_covers_no_commit() {
  local ending
  for ending in failed cancelled timed-out skipped; do
    run_ended "$middle" "$ending"
  done
  choose
  expect_commits "$early $middle $late"
}

a_run_of_another_pull_request_covers_no_commit() {
  run_ended "$middle" passed-on-the-second-attempt
  PULL_REQUEST=1027 choose
  expect_commits "$early $middle $late"
}

a_rewrite_keeps_only_the_commits_that_a_passing_head_reaches() {
  local rewritten
  run_ended "$early" passed-on-the-second-attempt
  run_ended "$late" passed-on-the-second-attempt
  rewritten=$(commit_on "$early" 'Rewritten')
  merge_into_base "$rewritten"
  choose
  expect_commits "$rewritten"
  expect_log "passed on $early, which covers"
  expect_no_log "$late"
}

a_rewrite_of_every_commit_is_checked_in_full() {
  local rewritten
  run_ended "$late" passed-on-the-second-attempt
  rewritten=$(commit_on "$base" 'Rewritten')
  merge_into_base "$rewritten"
  choose
  expect_commits "$rewritten"
}

a_passing_head_within_another_is_left_out_of_the_log() {
  run_ended "$early" passed-on-the-second-attempt
  run_ended "$middle" passed-on-the-second-attempt
  choose
  expect_log "passed on $middle, which covers"
  expect_no_log "$early"
}

passing_heads_on_two_sides_of_a_merge_both_cover() {
  local side merge
  side=$(commit_on "$early" 'Side')
  merge=$(commit_on "$late" 'Merge' -p "$side")
  run_ended "$late" passed-on-the-second-attempt
  run_ended "$side" passed-on-the-second-attempt
  merge_into_base "$merge"
  choose
  expect_commits "$merge"
  expect_log "passed on $late, which covers"
  expect_log "passed on $side, which covers"
}

a_failed_read_of_the_runs_checks_every_commit() {
  run_ended "$middle" passed-on-the-second-attempt
  rm "$PULL_REQUEST_RUNS"
  choose
  expect_every_commit_after_a_failed_read
}

a_failed_read_of_the_jobs_checks_every_commit() {
  run_ended "$late" cancelled
  rm "$RUN_JOBS/$(run_count).json"
  run_ended "$middle" passed-on-the-second-attempt
  choose
  expect_every_commit_after_a_failed_read
}

a_failed_read_of_the_commits_fails_the_choice() {
  git checkout --quiet --detach "$base"
  if choose; then
    fail 'the choice passed although git could not list the commits'
  fi
}

start_pull_request() {
  local repository
  repository=$(mktemp -d "$scratch/repository.XXXX")
  cd "$repository"
  git init --quiet
  base=$(git commit-tree "$(git write-tree)" -m 'Base')
  early=$(commit_on "$base" 'Early')
  middle=$(commit_on "$early" 'Middle')
  late=$(commit_on "$middle" 'Late')
  merge_into_base "$late"
  rm -rf "$RUN_JOBS"
  mkdir "$RUN_JOBS"
  jq '.workflow_runs = []' "$FIXTURES/runs.json" > "$PULL_REQUEST_RUNS"
}

commit_on() {
  local parent=$1 subject=$2
  shift 2
  git commit-tree "$(git write-tree)" -p "$parent" "$@" -m "$subject"
}

merge_into_base() {
  git checkout --quiet --detach "$(commit_on "$base" 'Merge the pull request' -p "$1")"
}

run_ended() {
  local head=$1 ending=$2 id runs
  id=$(($(run_count) + 1))
  cp "$FIXTURES/$ending.json" "$RUN_JOBS/$id.json"
  runs=$(jq --argjson id "$id" --arg head "$head" --slurpfile recorded "$FIXTURES/runs.json" \
    '.workflow_runs |= [$recorded[0].workflow_runs[0] + {id: $id, head_sha: $head}] + .' "$PULL_REQUEST_RUNS")
  echo "$runs" > "$PULL_REQUEST_RUNS"
}

run_count() {
  jq '.workflow_runs | length' "$PULL_REQUEST_RUNS"
}

choose() {
  : > "$GITHUB_OUTPUT"
  bash "$HERE/choose-commits.sh" > "$scratch/log" 2> "$scratch/errors"
}

expect_every_commit_after_a_failed_read() {
  expect_commits "$early $middle $late"
  expect_log "::warning::Cannot read the earlier runs of $JOB_NAME"
  expect_log 'Skip 0 commits and check 3.'
}

expect_commits() {
  [[ $(< "$GITHUB_OUTPUT") == "commits=$1" ]] || fail "the output is: $(< "$GITHUB_OUTPUT")"
}

expect_log() {
  grep -qF -- "$1" "$scratch/log" || fail "the log reads: $(< "$scratch/log")"
}

expect_no_log() {
  ! grep -qF -- "$1" "$scratch/log" || fail "the log reads: $(< "$scratch/log")"
}

main
