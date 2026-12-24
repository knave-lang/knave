#!/usr/bin/env bash
set -euo pipefail

source .github/testing/sandbox.sh
source .github/testing/expectations.sh

readonly HERE=.github/agent-jobs
readonly WATCH_REQUEST='agent-job-slot-watch.yml/dispatches -f ref=main'
readonly FIXTURES=$HERE/fixtures
readonly RECORDED_WATCHES=$FIXTURES/watches.json

export DEFAULT_BRANCH=main CHOICE=first GITHUB_OUTPUT=$scratch/output SECONDS_BETWEEN_READS=0
export ACTIVE_GROUPS=$scratch/active-groups.json WATCHES=$scratch/watches.json LAST_SLOT=7
export WATCH_RUN=9 WATCH_JOBS=$FIXTURES/watch-jobs.json WATCH_STARTS=$scratch/watch-starts GROUP_REFUSALS=$scratch/group-refusals

main() {
  : > "$GROUP_REFUSALS"
  the_only_free_slot_is_chosen
  the_last_free_slot_closes_the_gate
  one_of_several_free_slots_is_chosen_and_the_gate_stays_open
  a_full_pool_gives_no_slot_to_a_first_choice_and_closes_the_gate
  a_full_pool_gives_a_busy_slot_to_the_last_choice
  a_failed_read_of_the_slots_is_read_again
  a_choice_that_cannot_read_the_slots_fails
  a_choice_that_cannot_read_the_watches_fails
  a_choice_waits_until_the_watch_is_at_the_gate
  a_watch_that_never_arrives_leaves_a_warning_and_a_slot
  a_refused_watch_leaves_a_warning_and_a_slot
  every_open_watch_ends_before_the_choice
  a_watch_that_does_not_end_leaves_a_warning_and_a_slot
  the_last_job_has_joined_when_its_slot_is_active
  a_last_job_that_never_joins_is_awaited_up_to_the_last_read
  an_unknown_command_is_refused
  echo "every test of $HERE passed"
}

the_only_free_slot_is_chosen() {
  active_slots_are 0 1 2 3 4 5 6 8 9
  choose
  expect_slot 7
}

the_last_free_slot_closes_the_gate() {
  active_slots_are 0 1 2 3 4 5 6 8 9
  choose
  expect_call "$WATCH_REQUEST -f inputs[last-slot]=7 -f inputs[other-slots]=[0,1,2,3,4,5,6,8,9]"
}

one_of_several_free_slots_is_chosen_and_the_gate_stays_open() {
  active_slots_are 0 1 2 3 4 5 6 9
  choose
  expect_slot '[78]'
  expect_no_call "$WATCH_REQUEST"
}

a_full_pool_gives_no_slot_to_a_first_choice_and_closes_the_gate() {
  active_slots_are 0 1 2 3 4 5 6 7 8 9
  choose
  expect_slot ''
  expect_call "$WATCH_REQUEST"
}

a_full_pool_gives_a_busy_slot_to_the_last_choice() {
  active_slots_are 0 1 2 3 4 5 6 7 8 9
  CHOICE=last choose
  expect_slot '[0-9]'
  expect_call "$WATCH_REQUEST"
}

a_failed_read_of_the_slots_is_read_again() {
  active_slots_are 0 1 2 3 4 5 6 8 9
  printf 'refuse\nrefuse\n' > "$GROUP_REFUSALS"
  choose 2> /dev/null
  expect_slot 7
}

a_choice_that_cannot_read_the_slots_fails() {
  active_slots_are 0 1 2
  expect_failed_choice 'api --paginate' 'GitHub did not list the concurrency groups in 5 reads'
}

a_choice_that_cannot_read_the_watches_fails() {
  active_slots_are 0 1 2
  expect_failed_choice "api repos/$GITHUB_REPOSITORY/actions/workflows" 'the stub refuses'
}

a_choice_waits_until_the_watch_is_at_the_gate() {
  active_slots_are 0 1 2 3 4 5 6 7 8
  choose false false true
  [[ $(grep -c 'read watch' "$CALLS") == 3 ]] || fail "the calls were: $(cat "$CALLS")"
}

a_watch_that_never_arrives_leaves_a_warning_and_a_slot() {
  active_slots_are 0 1 2 3 4 5 6 7 8
  choose $(yes false | head -n 40)
  expect_warning 'No watch reached the gate'
  expect_slot 9
}

a_refused_watch_leaves_a_warning_and_a_slot() {
  active_slots_are 0 1 2 3 4 5 6 7 8
  REFUSED_CALL='api --method POST' choose 2> /dev/null
  expect_warning 'No watch reached the gate'
  expect_slot 9
}

every_open_watch_ends_before_the_choice() {
  active_slots_are 0 1 2
  cp "$RECORDED_WATCHES" "$WATCHES"
  choose
  [[ $(grep 'run cancel' "$CALLS") == "$(open_watches | sed 's/^/gh run cancel /')" ]] || fail "the calls were: $(cat "$CALLS")"
  [[ $(tail -n 1 "$CALLS") == 'gh read groups' ]] || fail "the calls were: $(cat "$CALLS")"
}

a_watch_that_does_not_end_leaves_a_warning_and_a_slot() {
  active_slots_are 0 1 2 3 4 5 6 7
  cp "$RECORDED_WATCHES" "$WATCHES"
  REFUSED_CALL='run cancel' choose 2> /dev/null
  expect_warning 'The watch .* did not end'
  expect_slot '[89]'
}

the_last_job_has_joined_when_its_slot_is_active() {
  active_slots_are 7
  expect_awaited_for 1
}

a_last_job_that_never_joins_is_awaited_up_to_the_last_read() {
  active_slots_are 0 1 2
  expect_awaited_for 15
}

an_unknown_command_is_refused() {
  if bash "$HERE/slots.sh" settle 2> /dev/null; then
    fail "an unknown command was accepted"
  fi
}

open_watches() {
  jq -r '.workflow_runs[] | select(.status != "completed") | .id' "$RECORDED_WATCHES"
}

active_slots_are() {
  no_watch_is_open
  jq '(.concurrency_groups | map(.group_name == "agent-job-slot-2") | index(true)) as $slot
    | .concurrency_groups[$slot] as $group
    | del(.concurrency_groups[$slot])
    | .concurrency_groups += [$ARGS.positional[] | . as $number | $group | .group_name = "agent-job-slot-\($number)"]' \
    "$FIXTURES/concurrency-groups.json" --args "$@" > "$ACTIVE_GROUPS"
}

choose() {
  : > "$CALLS"
  : > "$GITHUB_OUTPUT"
  printf '%s\n' "${@:-true}" > "$WATCH_STARTS"
  bash "$HERE/slots.sh" choose > "$scratch/log"
}

no_watch_is_open() {
  echo '{"workflow_runs": []}' > "$WATCHES"
}

expect_failed_choice() {
  if REFUSED_CALL=$1 choose 2> "$scratch/errors"; then
    fail "the choice passed although GitHub refused: $1"
  fi
  grep -q "$2" "$scratch/errors" || fail "the errors were: $(cat "$scratch/errors")"
}

expect_slot() {
  grep -qx "slot=$1" "$GITHUB_OUTPUT" || fail "the output was: $(cat "$GITHUB_OUTPUT")"
}

expect_warning() {
  grep -q "^::warning::$1" "$scratch/log" || fail "the log was: $(cat "$scratch/log")"
}

expect_awaited_for() {
  : > "$CALLS"
  bash "$HERE/slots.sh" await-last-job > "$scratch/log"
  [[ $(grep -c 'read groups' "$CALLS") == "$1" ]] || fail "the calls were: $(cat "$CALLS")"
}

main
