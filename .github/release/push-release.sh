#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit
source .github/release/refuse.sh
source .github/release/version-tree.sh

readonly MAXIMUM_ATTEMPTS=5

main() {
  local attempt head released_head
  bash .github/bot/configure-identity.sh
  for ((attempt = 1; attempt <= MAXIMUM_ATTEMPTS; attempt++)); do
    head=$(head_of_main)
    released_head=$(head_with_release "$head")
    if git push --atomic "$REMOTE" "$released_head:refs/heads/main" "refs/tags/$TAG" || remote_has_release; then
      echo "pushed=true" >> "$GITHUB_OUTPUT"
      return
    fi
    require_moved_main "$head"
  done
  refuse "main moved during each of $MAXIMUM_ATTEMPTS pushes of $TAG, dispatch the release again"
}

remote_has_release() {
  local remote_tag
  remote_tag=$(git ls-remote "$REMOTE" "refs/tags/$TAG" | cut -f1) ||
    refuse "the push of $TAG reported a failure and the read of its tag failed, so $TAG may be on the remote. To recover, dispatch the release again and name the commit $COMMIT."
  [[ $remote_tag == "$(git rev-parse "refs/tags/$TAG")" ]]
}

head_of_main() {
  git fetch --quiet "$REMOTE" refs/heads/main
  git rev-parse FETCH_HEAD
}

head_with_release() {
  local head=$1 tree
  if [[ $head == "$COMMIT" ]]; then
    git rev-parse "$TAG^{commit}"
  else
    tree=$(tree_with_new_version "$head" "$TAG")
    git commit-tree "$tree" -p "$head" -p "$TAG^{commit}" -m "Merge $TAG into main"
  fi
}

require_moved_main() {
  local head
  head=$(head_of_main)
  if [[ $head == "$1" ]]; then
    refuse "the push of $TAG failed although main stayed at $1"
  fi
}

main
