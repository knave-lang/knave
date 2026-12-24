#!/usr/bin/env bash
set -euo pipefail
source .github/release/testing/repository.sh

main() {
  local part=$1 functions_before tests test
  functions_before=$(declare -F)
  source "$part"
  tests=$(tests_written_in "$part")
  [[ -n $tests ]] || fail "$part holds no test"
  [[ $(sort <<< "$tests") == "$(functions_since "$functions_before")" ]] ||
    fail "$part defines a test twice, a test that this run does not see, or a helper of another file"
  for test in $tests; do
    echo "$test"
    (
      start_repository
      "$test"
    )
  done
}

tests_written_in() {
  sed -n 's/^\([a-z_]*\)() {$/\1/p' "$1"
}

functions_since() {
  comm -13 <(sort <<< "$1") <(declare -F | sort) | sed 's/^declare -f //'
}

main "$1"
