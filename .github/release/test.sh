#!/usr/bin/env bash
set -euo pipefail
source .github/testing/sandbox.sh
source .github/testing/expectations.sh

readonly HERE=.github/release
readonly PASSED='[{"conclusion":"success","status":"completed"}]'
readonly FAILED='[{"conclusion":"failure","status":"completed"}]'
readonly QUEUED='[{"conclusion":"","status":"queued"}]'

export REMOTE=$scratch/remote.git RUNS PULLS PULL_REQUESTS=$scratch/pulls.json
export GITHUB_OUTPUT=$scratch/output GITHUB_STEP_SUMMARY=$scratch/summary
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
export GIT_AUTHOR_NAME=tester GIT_AUTHOR_EMAIL=tester@example.com
export GIT_COMMITTER_NAME=tester GIT_COMMITTER_EMAIL=tester@example.com

main() {
  local test
  ln -s "$PWD/.github" "$scratch/.github"
  for test in \
    the_newest_commit_that_passed_both_checks_is_chosen \
    a_release_commit_is_never_chosen \
    a_commit_of_a_merged_branch_is_never_chosen \
    a_commit_that_the_latest_tag_holds_is_chosen_only_by_name \
    a_release_needs_a_commit_that_passed_both_checks \
    a_failed_read_of_the_runs_stops_the_choice \
    a_named_commit_is_chosen_over_a_newer_one \
    a_named_commit_without_both_passes_is_refused \
    a_named_commit_off_main_is_refused \
    a_named_commit_of_a_merged_branch_is_refused \
    a_named_release_commit_is_refused \
    a_name_that_is_no_hash_is_refused \
    a_release_of_the_head_puts_its_commit_on_main \
    a_release_behind_main_holds_nothing_that_merged_later \
    a_release_behind_main_brings_only_the_version_to_main \
    a_merge_during_the_push_keeps_the_version_and_the_merge \
    a_main_that_moves_at_each_push_gets_no_tag \
    a_push_refused_for_another_reason_is_not_repeated \
    a_push_that_lands_and_reports_a_failure_is_a_release \
    a_failed_version_change_cuts_no_tag \
    a_failed_version_change_of_main_pushes_nothing \
    a_version_change_in_another_file_is_refused \
    a_release_lists_the_pull_requests_up_to_its_commit \
    the_next_release_lists_the_pull_requests_after_it \
    a_failed_read_of_a_pull_request_stops_the_list \
    a_commit_with_nothing_since_the_last_release_is_refused \
    a_version_merge_with_nothing_unpublished_is_not_chosen \
    a_version_merge_with_nothing_unpublished_is_refused_by_name \
    an_older_version_merge_with_nothing_unpublished_is_refused \
    a_dispatch_after_a_retry_with_nothing_new_is_refused \
    a_reverted_change_after_an_unpublished_version_is_refused \
    a_version_merge_above_an_unpublished_pull_request_is_chosen \
    a_version_merge_after_an_unpublished_version_is_chosen \
    a_retry_of_an_unpublished_version_is_chosen \
    a_change_of_a_dependency_alone_is_chosen; do
    echo "$test"
    start_repository
    "$test"
  done
  echo "every test of $HERE passed"
}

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
  commit_passes "$released"
  commit_passes "$(git rev-parse "$newer^2")"
  choose ''
  expect_output "commit=$released"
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
  commit_passes "$newer"
  expect_refusal 'is no commit hash' choose main
}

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
  AFTER_SET_VERSION="$(moving_main_once)" push "$released" 2> /dev/null
  late=$(cat "$scratch/late")
  expect_only_the_version_changed "$late" "$(remote_head)"
  [[ $(git rev-parse "$(remote_head)^1") == "$late" ]] || fail "main lost the late merge"
  expect_output 'pushed=true'
}

a_main_that_moves_at_each_push_gets_no_tag() {
  cut "$released"
  AFTER_SET_VERSION="$(moving_main)" expect_refusal 'main moved during each of 5 pushes' push "$released"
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
  printf '#!/bin/sh\n"%s" "$@"\n[ "$1" != push ]\n' "$(command -v git)" > "$scratch/git"
  chmod +x "$scratch/git"
  PATH=$scratch:$PATH push "$released" 2> /dev/null
  rm "$scratch/git"
  expect_only_the_version_changed "$newer" "$(remote_head)"
  expect_output 'pushed=true'
}

a_failed_version_change_cuts_no_tag() {
  SET_VERSION_FAILS=true expect_refusal 'the stub refuses' cut "$released"
  ! git rev-parse --verify --quiet "$TAG" > /dev/null || fail "a tag was cut"
}

a_failed_version_change_of_main_pushes_nothing() {
  cut "$released"
  SET_VERSION_FAILS=true expect_refusal 'the stub refuses' push "$released"
  [[ $(remote_head) == "$newer" ]] || fail "main moved"
  expect_no_release
}

a_version_change_in_another_file_is_refused() {
  AFTER_SET_VERSION='sed -i s/older/changed/ "$(git worktree list --porcelain | sed -n "s/^worktree //p" | tail -n 1)/older.txt"' \
    expect_refusal "set-version changed 'Cargo.lock Cargo.toml older.txt'" cut "$released"
}

a_release_lists_the_pull_requests_up_to_its_commit() {
  list "$released" v0.1.0
  [[ $(jq -c 'map(.number)' "$PULL_REQUESTS") == '[1,2]' ]] || fail "the list holds: $(cat "$PULL_REQUESTS")"
  expect_output 'labels=release:minor'
}

the_next_release_lists_the_pull_requests_after_it() {
  release "$released"
  merge_pull_request 'Add latest' latest.txt 4
  list "$(remote_head)" "$TAG"
  [[ $(jq -c 'map(.number)' "$PULL_REQUESTS") == '[3,4]' ]] || fail "the list holds: $(cat "$PULL_REQUESTS")"
}

a_failed_read_of_a_pull_request_stops_the_list() {
  REFUSED_CALL="api repos/$GITHUB_REPOSITORY/commits/$older/pulls" expect_refusal 'the stub refuses' list "$released" v0.1.0
}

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
  expect_refusal "$(remote_head) is not ready to release: CI did not pass" choose '' v0.2.1 v0.2.1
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

a_change_of_a_dependency_alone_is_chosen() {
  release "$newer"
  git fetch --quiet origin
  git checkout --quiet --detach origin/main
  printf '\n[[package]]\nname = "helper"\nversion = "0.2.0"\n' >> Cargo.lock
  git commit --quiet --all -m 'Add a dependency'
  git push --quiet origin HEAD:main
  commit_passes "$(remote_head)"
  choose '' v0.2.0 v0.2.0
  expect_output "commit=$(remote_head)"
}

release_twice_behind_main() {
  release "$released"
  release_as v0.2.1 "$newer"
}

release_as() {
  TAG=$1
  release "$2"
}

revert_file() {
  git fetch --quiet origin
  git checkout --quiet --detach origin/main
  git rm --quiet "$1"
  git commit --quiet -m "Revert $1"
  git push --quiet origin HEAD:main
}

start_repository() {
  local repository
  repository=$(mktemp -d "$scratch/repository.XXXX")
  rm -rf "$REMOTE" "$scratch/late" "$scratch/attempts"
  RUNS=$repository.runs PULLS=$repository.pulls
  mkdir -p "$RUNS/ci" "$RUNS/macos" "$PULLS"
  : > "$GITHUB_OUTPUT"
  TAG=v0.2.0
  export TAG
  git init --quiet --bare --initial-branch main "$REMOTE"
  git clone --quiet "$REMOTE" "$repository" 2> /dev/null
  cd "$repository"
  git switch --quiet --orphan main
  ln -s "$scratch/.github" .github
  echo .github > .git/info/exclude
  write_version_files
  git add . && git commit --quiet -m 'Release v0.1.0'
  git tag v0.1.0
  git push --quiet origin main
  merge_pull_request 'Add older' older.txt 1
  older=$(remote_head)
  merge_pull_request 'Add released' released.txt 2 release:minor
  released=$(remote_head)
  merge_pull_request 'Add newer' newer.txt 3
  newer=$(remote_head)
}

write_version_files() {
  printf '[workspace.package]\nversion = "0.1.0"\n' > Cargo.toml
  printf '[[package]]\nname = "knave"\nversion = "0.1.0"\n' > Cargo.lock
}

merge_pull_request() {
  local subject=$1 file=$2 number=${3:-} label=${4:-}
  git fetch --quiet origin
  git checkout --quiet --detach origin/main
  echo "$subject" > "$file"
  git add "$file"
  git commit --quiet -m "$subject, on its branch"
  git push --quiet origin "$(git commit-tree 'HEAD^{tree}' -p origin/main -p HEAD -m "$subject"):refs/heads/main"
  if [[ -n $number ]]; then
    record_pull_request "$number" "$subject" "$label"
  fi
}

record_pull_request() {
  jq -n --argjson number "$1" --arg title "$2" --arg label "$3" \
    '[{number: $number, title: $title, labels: (if $label == "" then [] else [{name: $label}] end)}]' \
    > "$PULLS/$(remote_head).json"
}

moving_main_once() {
  echo "[[ -e $scratch/late ]] || { $(moving_main); }"
}

moving_main() {
  echo "git -C $REMOTE rev-parse main > $scratch/late
    late=\$(git -C $REMOTE commit-tree main^{tree} -p main -m 'Late merge')
    git -C $REMOTE update-ref refs/heads/main \$late
    echo \$late > $scratch/late"
}

runs_are() {
  echo "$3" > "$RUNS/$1/$2.json"
}

commit_passes() {
  runs_are ci "$1" "$PASSED"
  runs_are macos "$1" "$PASSED"
}

choose() {
  NAMED_COMMIT=$1 LATEST=${2:-v0.1.0} PUBLISHED=${3:-v0.1.0} bash "$HERE/choose-commit.sh"
}

list() {
  COMMIT=$1 PUBLISHED=$2 bash "$HERE/list-pull-requests.sh"
}

release() {
  cut "$1"
  push "$1" 2> /dev/null
  git fetch --quiet origin
}

cut() {
  COMMIT=$1 bash "$HERE/cut-release.sh"
}

push() {
  COMMIT=$1 bash "$HERE/push-release.sh"
}

remote_head() {
  git -C "$REMOTE" rev-parse main
}

expect_output() {
  [[ $(tail -n 1 "$GITHUB_OUTPUT") == "$1" ]] || fail "the output ends with: $(tail -n 1 "$GITHUB_OUTPUT")"
}

expect_only_the_version_changed() {
  local before=$1 after=$2
  git fetch --quiet origin
  [[ $(git diff --name-only "$before" "$after") == $'Cargo.lock\nCargo.toml' ]] ||
    fail "the changed files are: $(git diff --name-only "$before" "$after")"
  [[ $(git show "$after:Cargo.toml" "$after:Cargo.lock" | grep -c "^version = \"${TAG#v}\"") -eq 2 ]] ||
    fail "a version file lacks ${TAG#v}"
}

expect_no_release() {
  ! git -C "$REMOTE" rev-parse --verify --quiet "$TAG" > /dev/null || fail "the remote holds $TAG"
  ! grep -q pushed "$GITHUB_OUTPUT" || fail "the output says that the release was pushed"
}

expect_refusal() {
  local reason=$1 message
  shift
  if message=$("$@" 2>&1); then
    fail "no refusal although $reason"
  fi
  [[ $message == *"$reason"* ]] || fail "the refusal reads: $message"
}

main
