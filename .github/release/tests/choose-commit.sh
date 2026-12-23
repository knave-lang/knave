#!/usr/bin/env bash

the_newest_commit_that_passed_both_checks_is_chosen() {
  commit_passes "$older"
  commit_passes "$released"
  runs_are ci "$newer" "$PASSED"
  runs_are macos "$newer" "$QUEUED"
  choose ''
  expect_output "commit=$released"
}

a_release_commit_is_never_chosen() {
  commit_passes "$released"
  merge_pull_request 'Release v0.2.1' release.txt
  commit_passes "$(remote_head)"
  choose ''
  expect_output "commit=$released"
}

a_commit_of_a_merged_branch_is_never_chosen() {
  commit_passes "$(git rev-parse "$newer^2")"
  expect_refusal 'No commit of main since v0.1.0 passed both' choose ''
}

a_commit_that_the_latest_tag_holds_is_chosen_only_by_name() {
  commit_passes "$released"
  release "$released"
  expect_refusal "No commit of main since $TAG passed both" choose '' "$TAG"
  choose "$released" "$TAG"
  expect_output "commit=$released"
}

a_release_needs_a_commit_that_passed_both_checks() {
  runs_are macos "$newer" "$PASSED"
  runs_are ci "$newer" "$FAILED"
  runs_are ci "$released" "$PASSED"
  expect_refusal 'No commit of main since v0.1.0 passed both' choose ''
}

a_commit_that_passed_before_a_newer_run_is_chosen() {
  runs_are ci "$newer" "$PASSED"
  runs_are macos "$newer" "$(jq -c -s add <<< "$QUEUED$PASSED")"
  choose ''
  expect_output "commit=$newer"
}

a_failed_read_of_the_runs_stops_the_choice() {
  commit_passes "$released"
  REFUSED_CALL="run list --workflow macos.yml --commit $newer" expect_refusal 'the stub refuses' choose ''
}

a_named_commit_is_chosen_over_a_newer_one() {
  commit_passes "$older"
  commit_passes "$newer"
  choose "$older"
  expect_output "commit=$older"
  choose "${older::9}"
  expect_output "commit=$older"
}

a_named_commit_without_both_passes_is_refused() {
  runs_are ci "$released" "$PASSED"
  expect_refusal 'the macOS checks did not pass: no run exists' choose "$released"
  runs_are macos "$released" "$QUEUED"
  expect_refusal 'the macOS checks did not pass: the newest run is queued' choose "$released"
  runs_are macos "$released" "$PASSED"
  runs_are ci "$released" "$FAILED"
  expect_refusal 'CI did not pass: the newest run ended with failure' choose "$released"
}

a_named_commit_off_main_is_refused() {
  local stray
  stray=$(git commit-tree "$released^{tree}" -p "$released" -m 'Stray work')
  commit_passes "$stray"
  expect_refusal 'is not a commit that a push put on main' choose "$stray"
}

a_named_commit_of_a_merged_branch_is_refused() {
  local branch_commit
  branch_commit=$(git rev-parse "$released^2")
  commit_passes "$branch_commit"
  expect_refusal 'is not a commit that a push put on main' choose "$branch_commit"
}

a_named_release_commit_is_refused() {
  local release
  merge_pull_request 'Release v0.2.1' release.txt
  release=$(remote_head)
  commit_passes "$release"
  expect_refusal 'is a release commit' choose "$release"
}

a_name_that_is_no_hash_is_refused() {
  local name
  commit_passes "$newer"
  for name in main "${newer::6}" "${newer}0" "x$newer" "${newer::12}x"; do
    expect_refusal "'$name' is no commit hash" choose "$name"
  done
  expect_refusal 'is not a commit that a push put on main' choose "${newer:5:20}"
}
