#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit
source .github/release/crates-io.sh
source .github/release/refuse.sh

main() {
  local unknown
  unknown=$(unknown_crates)
  if [[ -n $unknown ]]; then
    refuse "crates.io knows no version of ${unknown//$'\n'/, }. $(steps_of_the_owner)"
  fi
}

unknown_crates() {
  local crate status
  for crate in $CRATES; do
    status=$(crates_io_status "$crate")
    case $status in
      200) ;;
      404) echo "$crate" ;;
      *) refuse "crates.io answered $status for $crate" ;;
    esac
  done
}

steps_of_the_owner() {
  echo "For each crate named here, the project owner has to take two steps on crates.io:" \
    "1. Publish an empty version 0.0.1 of the crate by hand." \
    "2. Add the repository $GITHUB_REPOSITORY, the workflow release.yml and the environment crates-io" \
    "as the trusted publisher of the crate. Then dispatch the release again."
}

main
