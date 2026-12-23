#!/usr/bin/env bash
source .github/release/refuse.sh

readonly VERSION_FILES=$'Cargo.lock\nCargo.toml'

versioned_tree() {
  local commit=$1 tree
  tree=$(tree_at_version "$commit" "$2")
  if [[ $tree == "$(git rev-parse "$commit^{tree}")" ]]; then
    refuse_version_change ''
  fi
  echo "$tree"
}

tree_at_version() {
  local commit=$1 version=$2 workspace
  workspace=$(mktemp -d)
  git worktree add --quiet --detach "$workspace" "$commit"
  set_version "$workspace" "$version"
  git -C "$workspace" add --update
  git -C "$workspace" write-tree
  git worktree remove --force "$workspace"
}

set_version() {
  local workspace=$1 version=$2 changed
  nix develop .#ci -c cargo xtask set-version --workspace "$workspace" "$version" >&2
  changed=$(git -C "$workspace" diff --name-only)
  if [[ -n $changed && $changed != "$VERSION_FILES" ]]; then
    refuse_version_change "$changed"
  fi
}

refuse_version_change() {
  refuse "set-version changed '${1//$'\n'/ }' instead of Cargo.lock and Cargo.toml"
}
