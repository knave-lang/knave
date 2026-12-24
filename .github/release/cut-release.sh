#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit
source .github/release/release-subject.sh
source .github/release/version-tree.sh

main() {
  local tree release
  bash .github/bot/configure-identity.sh
  tree=$(tree_with_new_version "$COMMIT" "$TAG")
  release=$(git commit-tree "$tree" -p "$COMMIT" -m "$(release_subject "$TAG")")
  git tag "$TAG" "$release"
}

main
