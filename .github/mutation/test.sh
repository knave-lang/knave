#!/usr/bin/env bash
set -euo pipefail
source .github/testing/sandbox.sh
source .github/testing/expectations.sh

readonly NIGHTLY_TITLE='Nightly mutants'
readonly NIGHTLY_NUMBER=599
readonly BACKFILL_TITLE='Mutants backfill'
readonly BACKFILL_NUMBER=800
readonly SKIPPED_SLICE='aaa bbb 2026-12-01'
readonly SURVIVOR='src/lib.rs:1:2: replace main with ()'

export BASE=aaa HEAD_COMMIT=$COMMIT_UNDER_TEST MUTANTS=mutants
ln -s "$PWD/.github" "$scratch/.github"
cd "$scratch"

main() {
  an_open_item_leaves_an_open_nightly_issue
  an_open_item_reopens_a_closed_nightly_issue
  a_failed_reopen_fails_the_nightly_report
  a_clean_night_closes_an_open_nightly_issue
  a_clean_night_leaves_a_closed_nightly_issue
  a_failed_close_fails_the_nightly_report
  a_first_clean_night_closes_the_issue_it_creates
  a_first_open_item_leaves_the_issue_it_creates
  a_survivor_leaves_an_open_backfill_issue
  a_survivor_reopens_a_closed_backfill_issue
  a_failed_reopen_fails_the_backfill_report
  a_first_slice_comments_on_the_issue_it_creates
  the_last_tested_commit_comes_from_the_nightly_issue
  echo "every test of .github/mutation passed"
}

an_open_item_leaves_an_open_nightly_issue() {
  every_issue_is open
  SKIPPED=$SKIPPED_SLICE nightly_report
  expect_call "gh issue edit $NIGHTLY_NUMBER"
  expect_no_call 'gh issue reopen'
  expect_no_call 'gh issue close'
}

an_open_item_reopens_a_closed_nightly_issue() {
  every_issue_is closed
  SKIPPED=$SKIPPED_SLICE nightly_report
  expect_call "gh issue reopen $NIGHTLY_NUMBER"
}

a_failed_reopen_fails_the_nightly_report() {
  every_issue_is closed
  if SKIPPED=$SKIPPED_SLICE REFUSED_CALL='issue reopen' nightly_report 2> /dev/null; then
    fail "the report passed although the reopen failed"
  fi
}

a_clean_night_closes_an_open_nightly_issue() {
  every_issue_is open
  nightly_report
  expect_call "gh issue close $NIGHTLY_NUMBER"
}

a_clean_night_leaves_a_closed_nightly_issue() {
  every_issue_is closed
  nightly_report
  expect_no_call 'gh issue close'
  expect_no_call 'gh issue reopen'
}

a_failed_close_fails_the_nightly_report() {
  every_issue_is open
  if REFUSED_CALL='issue close' nightly_report 2> /dev/null; then
    fail "the report passed although the close failed"
  fi
}

a_first_clean_night_closes_the_issue_it_creates() {
  no_issue_exists
  nightly_report
  expect_call "gh issue create --title $NIGHTLY_TITLE"
  expect_call "gh issue close $CREATED_ISSUE_NUMBER"
}

a_first_open_item_leaves_the_issue_it_creates() {
  no_issue_exists
  SKIPPED=$SKIPPED_SLICE nightly_report
  expect_call "gh issue create --title $NIGHTLY_TITLE"
  expect_no_call 'gh issue close'
}

a_survivor_leaves_an_open_backfill_issue() {
  every_issue_is open
  backfill_report
  expect_call "gh issue comment $BACKFILL_NUMBER"
  expect_no_call 'gh issue reopen'
}

a_survivor_reopens_a_closed_backfill_issue() {
  every_issue_is closed
  backfill_report
  expect_call "gh issue reopen $BACKFILL_NUMBER"
}

a_failed_reopen_fails_the_backfill_report() {
  every_issue_is closed
  if REFUSED_CALL='issue reopen' backfill_report 2> /dev/null; then
    fail "the report passed although the reopen failed"
  fi
}

a_first_slice_comments_on_the_issue_it_creates() {
  no_issue_exists
  backfill_report
  expect_call "gh issue create --title $BACKFILL_TITLE"
  expect_call "gh issue comment $CREATED_ISSUE_NUMBER"
}

the_last_tested_commit_comes_from_the_nightly_issue() {
  local tested
  jq --arg title "$NIGHTLY_TITLE" --arg commit "$COMMIT_UNDER_TEST" \
    'map(select(.title == $title).body = "<!-- tested: \($commit) -->")' "$RECORDED_ISSUES" > "$ISSUES"
  tested=$(
    source .github/issues/issue.sh
    source .github/mutation/tested-commit.sh
    ISSUE_TITLE=$NIGHTLY_TITLE last_tested_commit
  )
  [[ $tested == "$COMMIT_UNDER_TEST" ]] || fail "the tested commit reads: $tested"
}

nightly_report() {
  : > "$CALLS"
  rm -rf results
  ISSUE_TITLE=$NIGHTLY_TITLE SHARD_COUNT=0 bash .github/mutation/report.sh
}

backfill_report() {
  : > "$CALLS"
  mkdir -p results/mutants-shard-0
  printf '%s\tmissed\n' "$SURVIVOR" > results/mutants-shard-0/results.tsv
  touch results/mutants-shard-0/complete
  ISSUE_TITLE=$BACKFILL_TITLE SHARD_COUNT=1 CHANGED_SOURCES=1 bash .github/mutation/report-backfill.sh
}

main
