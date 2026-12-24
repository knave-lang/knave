#!/usr/bin/env bash

a_release_of_the_head_puts_its_commit_on_main() {
  release "$newer"
  [[ $(remote_head) == "$(git rev-parse "$TAG")" ]] || fail "main is not at the release commit"
  [[ $(git log -1 --format='%P %s' "$TAG") == "$newer Release $TAG" ]] || fail "the release commit reads: $(git log -1 --format='%P %s' "$TAG")"
  expect_output 'pushed=true'
}

a_release_behind_main_holds_nothing_that_merged_later() {
  release "$released"
  expect_only_the_version_changed "$released" "$(git -C "$REMOTE" rev-parse "$TAG")"
  expect_output 'pushed=true'
}

a_release_behind_main_brings_only_the_version_to_main() {
  release "$released"
  expect_only_the_version_changed "$newer" "$(remote_head)"
  [[ $(git log -1 --format='%P %s' "$(remote_head)") == "$newer $(git rev-parse "$TAG") Merge $TAG into main" ]] ||
    fail "the head of main reads: $(git log -1 --format='%P %s' "$(remote_head)")"
}

a_merge_during_the_push_keeps_the_version_and_the_merge() {
  local late
  cut "$released"
  AFTER_SET_VERSION="$(command_that_moves_main_once)" push "$released" 2> /dev/null
  late=$(cat "$scratch/late")
  expect_only_the_version_changed "$late" "$(remote_head)"
  [[ $(git rev-parse "$(remote_head)^1") == "$late" ]] || fail "main lost the late merge"
  expect_output 'pushed=true'
}

a_main_that_moves_at_each_push_gets_no_tag() {
  cut "$released"
  AFTER_SET_VERSION="$(command_that_moves_main)" expect_refusal 'main moved during each of 5 pushes' push "$released"
  [[ $(git -C "$REMOTE" rev-list --count "$newer..main") -eq 5 ]] || fail "the push did not run five times"
  expect_no_release
}

a_push_refused_for_another_reason_is_not_repeated() {
  cut "$released"
  printf '#!/bin/sh\necho attempt >> "%s"\nexit 1\n' "$scratch/attempts" > "$REMOTE/hooks/pre-receive"
  chmod +x "$REMOTE/hooks/pre-receive"
  expect_refusal "although main stayed at $newer" push "$released"
  [[ $(wc -l < "$scratch/attempts") -eq 1 ]] || fail "the push was repeated"
  expect_no_release
}

a_push_that_lands_and_reports_a_failure_is_a_release() {
  cut "$released"
  make_git_report_failure_of 'push*'
  PATH=$scratch/failing:$PATH push "$released" 2> /dev/null
  expect_only_the_version_changed "$newer" "$(remote_head)"
  expect_output 'pushed=true'
}

a_failed_read_of_the_remote_tag_stops_the_release() {
  cut "$released"
  make_git_report_failure_of 'push*|ls-remote*'
  PATH=$scratch/failing:$PATH expect_refusal "$TAG may be on the remote" push "$released"
  [[ $refusal == *"name the commit $released."* ]] || fail "the refusal reads: $refusal"
  ! grep -q pushed "$GITHUB_OUTPUT" || fail "the output says that the release was pushed"
}

a_remote_tag_of_another_commit_is_no_release() {
  cut "$released"
  git -C "$REMOTE" tag "$TAG" "$older"
  expect_refusal "although main stayed at $newer" push "$released"
  ! grep -q pushed "$GITHUB_OUTPUT" || fail "the output says that the release was pushed"
}

a_failed_read_of_main_pushes_nothing() {
  cut "$released"
  make_git_report_failure_of 'fetch*'
  ! PATH=$scratch/failing:$PATH push "$released" 2> /dev/null || fail "the push went on"
  expect_no_release
}

a_release_leaves_no_worktree() {
  release "$released"
  [[ $(git worktree list | wc -l) -eq 1 ]] || fail "the worktrees are: $(git worktree list)"
}

a_failed_version_change_of_main_pushes_nothing() {
  cut "$released"
  SET_VERSION_FAILS=true expect_refusal 'the stub refuses' push "$released"
  [[ $(remote_head) == "$newer" ]] || fail "main moved"
  expect_no_release
}

a_main_that_carries_the_version_gets_no_merge() {
  cut "$released"
  git checkout --quiet --detach "$newer"
  git checkout --quiet "$TAG" -- Cargo.toml Cargo.lock
  git commit --quiet -m 'Set the version by hand'
  git push --quiet origin HEAD:main
  expect_refusal "$(remote_head) already carries the version of $TAG" push "$released"
  expect_no_release
}

a_merge_into_main_carries_the_identity_of_the_bot() {
  release "$released"
  expect_committer_of_the_bot "$(remote_head)"
}
