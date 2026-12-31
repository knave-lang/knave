#!/usr/bin/env bash
source .github/testing/sandbox.sh
source .github/testing/expectations.sh

readonly HERE=.github/release
readonly CHECKOUT=$PWD
readonly NEWER_HINT='Newer commits of main hold more'
readonly PASSED='[{"conclusion":"success","status":"completed"}]'
readonly FAILED='[{"conclusion":"failure","status":"completed"}]'
readonly QUEUED='[{"conclusion":"","status":"queued"}]'

export REMOTE=$scratch/remote.git RUNS PULLS PULL_REQUESTS=$scratch/pulls.json
export GITHUB_OUTPUT=$scratch/output GITHUB_STEP_SUMMARY=$scratch/summary
export CRATES_IO_API=https://crates.io/api/v1/crates CRATES_IO_USER_AGENT=tester CRATES_IO_ANSWERS
export GIT_CONFIG_GLOBAL=$scratch/gitconfig GIT_CONFIG_SYSTEM=/dev/null

git config --global user.useConfigOnly true

git() {
  GIT_AUTHOR_NAME=tester GIT_AUTHOR_EMAIL=tester@example.com \
    GIT_COMMITTER_NAME=tester GIT_COMMITTER_EMAIL=tester@example.com command git "$@"
}

release_twice_behind_main() {
  release "$released"
  release_as v0.2.1 "$newer"
}

release_as() {
  TAG=$1
  release "$2"
}

change_on_main() {
  local file=$1 edit=$2
  git fetch --quiet origin
  git checkout --quiet --detach origin/main
  sed -i "$edit" "$file"
  git commit --quiet --all -m "Change $file"
  git push --quiet origin HEAD:main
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
  RUNS=$repository.runs PULLS=$repository.pulls CRATES_IO_ANSWERS=$repository.answers
  mkdir -p "$RUNS/ci" "$RUNS/macos" "$PULLS" "$CRATES_IO_ANSWERS"
  : > "$GITHUB_OUTPUT"
  TAG=v0.2.0
  export TAG
  git init --quiet --bare --initial-branch main "$REMOTE"
  git clone --quiet "$REMOTE" "$repository" 2> /dev/null
  cd "$repository"
  git switch --quiet --orphan main
  ln -s "$CHECKOUT/.github" .github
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
  cp "$CHECKOUT/Cargo.toml" "$CHECKOUT/Cargo.lock" .
  set_version 0.1.0
}

set_version() {
  nix develop .#ci -c cargo xtask set-version --workspace "$PWD" "$1"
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
    record_pull_request "$(remote_head)" "$number" "$subject" "$label"
  fi
}

record_pull_request() {
  jq -n --argjson number "$2" --arg title "$3" --arg label "${4:-}" \
    '[{number: $number, title: $title, labels: (if $label == "" then [] else [{name: $label}] end)}]' \
    > "$PULLS/$1.json"
}

command_that_moves_main_once() {
  echo "[[ -e $scratch/late ]] || { $(command_that_moves_main); }"
}

command_that_moves_main() {
  echo "git -C $REMOTE rev-parse main > $scratch/late
    late=\$(git -C $REMOTE -c user.name=tester -c user.email=tester@example.com commit-tree main^{tree} -p main -m 'Late merge')
    git -C $REMOTE update-ref refs/heads/main \$late
    echo \$late > $scratch/late"
}

make_git_report_failure_of() {
  mkdir -p "$scratch/failing"
  printf '#!/bin/sh\n"%s" "$@" || exit\ncase "$*" in %s) exit 1 ;; esac\n' "$(type -P git)" "$1" > "$scratch/failing/git"
  chmod +x "$scratch/failing/git"
}

runs_are() {
  echo "$3" > "$RUNS/$1/$2.json"
}

commit_passes() {
  runs_are ci "$1" "$PASSED"
  runs_are macos "$1" "$PASSED"
}

crates_io_answers() {
  echo "$2" > "$CRATES_IO_ANSWERS/$1"
}

require_known() {
  CRATES=$* bash "$HERE/require-known-crates.sh"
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
  forget_the_identity
  COMMIT=$1 bash "$HERE/cut-release.sh"
}

push() {
  forget_the_identity
  COMMIT=$1 bash "$HERE/push-release.sh"
}

forget_the_identity() {
  git config --remove-section user 2> /dev/null || true
}

remote_head() {
  git -C "$REMOTE" rev-parse main
}

expect_output() {
  [[ $(tail -n 1 "$GITHUB_OUTPUT") == "$1" ]] || fail "the output ends with: $(tail -n 1 "$GITHUB_OUTPUT")"
}

expect_only_the_version_changed() {
  local before=$1 after=$2 changed
  git fetch --quiet origin
  [[ $(git diff --name-only "$before" "$after") == $'Cargo.lock\nCargo.toml' ]] ||
    fail "the changed files are: $(git diff --name-only "$before" "$after")"
  changed=$(git diff --unified=0 "$before" "$after" | grep '^[-+][^-+]')
  [[ $changed == "$(version_change_from_to 0.1.0 "${TAG#v}")" ]] || fail "the changed lines are: $changed"
}

version_change_from_to() {
  printf -- '-version = "%s"\n+version = "%s"\n' "$1" "$2" "$1" "$2" "$1" "$2" "$1" "$2" "=$1" "=$2" "=$1" "=$2" "=$1" "=$2"
}

expect_committer_of_the_bot() {
  [[ $(git log -1 --format='%an, %cn' "$1") == 'github-actions[bot], github-actions[bot]' ]] ||
    fail "the author and the committer are: $(git log -1 --format='%an, %cn' "$1")"
}

expect_no_hint() {
  [[ $refusal != *"$NEWER_HINT"* ]] || fail "the refusal reads: $refusal"
}

expect_no_release() {
  ! git -C "$REMOTE" rev-parse --verify --quiet "$TAG" > /dev/null || fail "the remote holds $TAG"
  ! grep -q pushed "$GITHUB_OUTPUT" || fail "the output says that the release was pushed"
}

expect_refusal() {
  local reason=$1
  shift
  if refusal=$("$@" 2>&1); then
    fail "no refusal although $reason"
  fi
  [[ $refusal == *"$reason"* ]] || fail "the refusal reads: $refusal"
}
