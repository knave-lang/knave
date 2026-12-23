#!/usr/bin/env bash

expect_call() {
  grep -qF -- "$1" "$CALLS" || fail "no call: $1"
}

expect_no_call() {
  ! grep -qF -- "$1" "$CALLS" || fail "an unexpected call: $(cat "$CALLS")"
}

fail() {
  echo "$(failing_test "${FUNCNAME[@]:1}"): $1" >&2
  exit 1
}

failing_test() {
  while [[ $1 == expect_* ]]; do
    shift
  done
  echo "$1"
}
