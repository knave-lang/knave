#!/usr/bin/env bash

a_commit_with_nothing_since_the_last_release_is_refused() {
  release "$released"
  commit_passes "$older"
  expect_refusal "$older holds nothing since $TAG" choose "$older" "$TAG" "$TAG"
}

a_version_merge_with_nothing_unpublished_is_not_chosen() {
  local version_merge
  release_twice_behind_main
  version_merge=$(remote_head)
  commit_passes "$version_merge"
  expect_refusal "$version_merge holds the same files as v0.2.1" choose '' v0.2.1 v0.2.1
  merge_pull_request 'Add latest' latest.txt 4
  expect_refusal "$version_merge holds the same files as v0.2.1" choose '' v0.2.1 v0.2.1
  expect_refusal "$NEWER_HINT, but $(remote_head) is not ready to release: CI did not pass" choose '' v0.2.1 v0.2.1
  expect_refusal 'gh workflow run macos.yml --ref main' choose '' v0.2.1 v0.2.1
}

a_version_merge_with_nothing_unpublished_is_refused_by_name() {
  release_twice_behind_main
  commit_passes "$(remote_head)"
  expect_refusal 'holds the same files as v0.2.1' choose "$(remote_head)" v0.2.1 v0.2.1
}

an_older_version_merge_with_nothing_unpublished_is_refused() {
  local version_merge
  release "$released"
  version_merge=$(remote_head)
  release_as v0.2.1 "$newer"
  commit_passes "$version_merge"
  expect_refusal "$version_merge holds the same files as v0.2.1" choose '' v0.2.1 v0.2.1
  expect_no_hint
}

a_refusal_below_a_release_commit_gives_no_hint() {
  local version_merge
  release_twice_behind_main
  version_merge=$(remote_head)
  commit_passes "$version_merge"
  merge_pull_request 'Release v0.2.2' latest.txt
  expect_refusal "$version_merge holds the same files as v0.2.1" choose "$version_merge" v0.2.2 v0.2.1
  expect_no_hint
}

a_refusal_below_a_commit_that_passed_gives_no_hint() {
  local version_merge
  release_twice_behind_main
  version_merge=$(remote_head)
  commit_passes "$version_merge"
  merge_pull_request 'Add latest' latest.txt 4
  commit_passes "$(remote_head)"
  expect_refusal "$version_merge holds the same files as v0.2.1" choose "$version_merge" v0.2.1 v0.2.1
  expect_no_hint
}

a_dispatch_after_a_retry_with_nothing_new_is_refused() {
  release "$newer"
  release_as v0.2.1 "$newer"
  commit_passes "$(remote_head)"
  expect_refusal 'holds the same files as v0.2.1' choose '' v0.2.1 v0.2.1
}

a_reverted_change_after_an_unpublished_version_is_refused() {
  release "$newer"
  merge_pull_request 'Add latest' latest.txt 4
  release_as v0.2.1 "$(remote_head)"
  revert_file latest.txt
  commit_passes "$(remote_head)"
  expect_refusal 'holds the same files as v0.2.0' choose '' v0.2.1 v0.2.0
}

a_version_merge_above_an_unpublished_pull_request_is_chosen() {
  release "$released"
  commit_passes "$(remote_head)"
  choose '' v0.2.0 v0.2.0
  expect_output "commit=$(remote_head)"
}

a_version_merge_after_an_unpublished_version_is_chosen() {
  release_twice_behind_main
  commit_passes "$(remote_head)"
  choose '' v0.2.1 v0.1.0
  expect_output "commit=$(remote_head)"
}

a_retry_of_an_unpublished_version_is_chosen() {
  commit_passes "$newer"
  release "$newer"
  choose "$newer" v0.2.0 v0.1.0
  expect_output "commit=$newer"
}

a_change_of_the_lock_file_alone_is_chosen() {
  release "$newer"
  change_on_main Cargo.lock '$a [[package]]\nname = "helper"\nversion = "0.2.0"'
  commit_passes "$(remote_head)"
  choose '' v0.2.0 v0.2.0
  expect_output "commit=$(remote_head)"
}

a_change_of_the_manifest_alone_is_chosen() {
  release "$newer"
  change_on_main Cargo.toml '$a # A comment'
  commit_passes "$(remote_head)"
  choose '' v0.2.0 v0.2.0
  expect_output "commit=$(remote_head)"
}

a_change_of_a_dependency_from_the_published_version_is_chosen() {
  change_on_main Cargo.lock '/^name = "knave-agree"$/,/^version = /s/^version = .*/version = "0.2.0"/'
  release "$(remote_head)"
  release_as v0.2.1 "$(remote_head)^"
  change_on_main Cargo.lock '/^name = "knave-agree"$/,/^version = /s/^version = .*/version = "0.2.1"/'
  commit_passes "$(remote_head)"
  choose '' v0.2.1 v0.2.0
  expect_output "commit=$(remote_head)"
}

a_commit_that_carries_the_published_version_is_compared() {
  release "$newer"
  merge_pull_request 'Add latest' latest.txt 4
  commit_passes "$(remote_head)"
  choose '' v0.2.0 v0.2.0
  expect_output "commit=$(remote_head)"
  revert_file latest.txt
  commit_passes "$(remote_head)"
  expect_refusal "$(remote_head) holds the same files as v0.2.0" choose '' v0.2.0 v0.2.0
}

a_failed_version_change_chooses_no_commit() {
  commit_passes "$newer"
  SET_VERSION_FAILS=true expect_refusal 'the stub refuses' choose ''
  ! grep -q commit= "$GITHUB_OUTPUT" || fail "the output names a commit"
}

a_choice_and_a_refusal_leave_the_repositories_as_they_were() {
  local references
  release_twice_behind_main
  references=$(git show-ref && git -C "$REMOTE" show-ref)
  commit_passes "$(remote_head)"
  expect_refusal 'holds the same files as v0.2.1' choose '' v0.2.1 v0.2.1
  choose '' v0.2.1 v0.1.0
  [[ $(git show-ref && git -C "$REMOTE" show-ref) == "$references" ]] || fail "the references are: $(git show-ref)"
  [[ $(git worktree list | wc -l) -eq 1 ]] || fail "the worktrees are: $(git worktree list)"
}
