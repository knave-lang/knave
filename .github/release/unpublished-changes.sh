#!/usr/bin/env bash
source .github/release/version-tree.sh

unpublished_changes() {
  local tree
  tree=$(tree_at_version "$1" "$PUBLISHED")
  git diff-tree --name-only "$PUBLISHED" "$tree"
}
