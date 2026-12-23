#!/usr/bin/env bash
source .github/release/refuse.sh

readonly VERSION_FILES=$'Cargo.lock\nCargo.toml'

versioned_tree() {
  local commit=$1 workspace
  workspace=$(mktemp -d)
  git worktree add --quiet --detach "$workspace" "$commit"
  set_version "$workspace"
  git -C "$workspace" add --update
  git -C "$workspace" write-tree
  git worktree remove --force "$workspace"
}

set_version() {
  local workspace=$1 changed
  nix develop .#ci -c cargo xtask set-version --workspace "$workspace" "${TAG#v}" >&2
  changed=$(git -C "$workspace" diff --name-only | sort)
  if [[ $changed != "$VERSION_FILES" ]]; then
    refuse "set-version changed '${changed//$'\n'/ }' instead of Cargo.lock and Cargo.toml"
  fi
}
