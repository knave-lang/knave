#!/usr/bin/env bash
set -euo pipefail
source "$(dirname "${BASH_SOURCE[0]}")/release-subject.sh"

main() {
  local subject=${MESSAGE%%$'\n'*}
  if is_release_subject "$subject"; then
    echo "release=true" >> "$GITHUB_OUTPUT"
  else
    echo "release=false" >> "$GITHUB_OUTPUT"
  fi
}

main
