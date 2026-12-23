#!/usr/bin/env bash
source .github/release/refuse.sh

readonly VERSION_FILES=$'Cargo.lock\nCargo.toml'

tree_with_new_version() {
  local commit=$1 tag=$2 tree changed
  tree=$(tree_at_version "$commit" "$tag")
  changed=$(git diff --name-only "$commit" "$tree")
  if [[ -z $changed ]]; then
    refuse "$commit already carries the version of $tag"
  fi
  if [[ $changed != "$VERSION_FILES" ]]; then
    refuse "set-version changed '${changed//$'\n'/ }' instead of '${VERSION_FILES//$'\n'/ }'"
  fi
  echo "$tree"
}

tree_at_version() {
  local commit=$1 tag=$2 workspace
  workspace=$(mktemp -d)
  git worktree add --quiet --detach "$workspace" "$commit"
  nix develop .#ci -c cargo xtask set-version --workspace "$workspace" "${tag#v}" >&2
  git -C "$workspace" add --update
  git -C "$workspace" write-tree
  git worktree remove --force "$workspace"
}
