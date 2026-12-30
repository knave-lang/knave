#!/usr/bin/env bash

crates_that_crates_io_knows_pass() {
  crates_io_answers knave-expand 200
  crates_io_answers knave 200
  require_known knave-expand knave || fail "known crates were refused"
}

a_crate_that_crates_io_does_not_know_is_refused_with_the_steps_of_the_owner() {
  crates_io_answers knave-expand 200
  crates_io_answers knave-added 404
  crates_io_answers knave 200
  expect_refusal 'crates.io knows no version of knave-added. ' require_known knave-expand knave-added knave
  [[ $refusal == *'Publish an empty version 0.0.1 of the crate by hand.'* ]] || fail "the refusal reads: $refusal"
  [[ $refusal == *"$GITHUB_REPOSITORY, the workflow release.yml and the environment crates-io as the trusted publisher"* ]] ||
    fail "the refusal reads: $refusal"
}

each_crate_that_crates_io_does_not_know_is_named() {
  crates_io_answers knave-added 404
  crates_io_answers knave-other 404
  expect_refusal 'no version of knave-added, knave-other. ' require_known knave-added knave-other
}

an_answer_that_settles_nothing_stops_the_release() {
  crates_io_answers knave-added 404
  crates_io_answers knave 503
  expect_refusal 'crates.io answered 503 for knave' require_known knave-added knave
  [[ $refusal != *'no version of'* ]] || fail "the refusal reads: $refusal"
}

an_unreachable_registry_stops_the_release() {
  expect_refusal 'could not reach crates.io for knave' require_known knave
}
