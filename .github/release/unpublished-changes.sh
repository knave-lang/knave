#!/usr/bin/env bash
source .github/release/version-commit.sh

unpublished_changes() {
  local tree
  tree=$(tree_at_version "$1" "${PUBLISHED#v}")
  git diff-tree --name-only "$PUBLISHED" "$tree"
}
