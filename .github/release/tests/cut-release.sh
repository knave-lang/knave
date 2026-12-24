#!/usr/bin/env bash

a_failed_version_change_cuts_no_tag() {
  SET_VERSION_FAILS=true expect_refusal 'the stub refuses' cut "$released"
  ! git rev-parse --verify --quiet "$TAG" > /dev/null || fail "a tag was cut"
}

a_failed_staging_of_the_version_cuts_no_tag() {
  make_git_report_failure_of '*--update'
  ! PATH=$scratch/failing:$PATH cut "$released" 2> /dev/null || fail "the release was cut"
  ! git rev-parse --verify --quiet "$TAG" > /dev/null || fail "a tag was cut"
}

a_version_change_in_another_file_is_refused() {
  AFTER_SET_VERSION='sed -i s/older/changed/ "$(git worktree list --porcelain | sed -n "s/^worktree //p" | tail -n 1)/older.txt"' \
    expect_refusal "set-version changed 'Cargo.lock Cargo.toml older.txt' instead of 'Cargo.lock Cargo.toml'" cut "$released"
}

the_output_of_a_version_change_stays_out_of_the_release() {
  AFTER_SET_VERSION='echo "a line of output"' cut "$released" 2> /dev/null
  expect_only_the_version_changed "$released" "$TAG"
}

a_release_of_the_version_that_the_commit_carries_is_refused() {
  release "$newer"
  expect_refusal "$(git rev-parse "$TAG") already carries the version of $TAG" cut "$(git rev-parse "$TAG")"
}

the_release_commit_carries_the_identity_of_the_bot() {
  cut "$released"
  expect_committer_of_the_bot "$TAG"
}
