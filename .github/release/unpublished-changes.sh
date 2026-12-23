#!/usr/bin/env bash

unpublished_changes() {
  local commit=$1 version
  version=$(version_of "$commit")
  git diff-tree -r --name-only "$PUBLISHED" "$commit" -- . ':!Cargo.toml' ':!Cargo.lock'
  git diff-tree -p --unified=0 "$PUBLISHED" "$commit" -- Cargo.toml Cargo.lock |
    changed_lines |
    without_version_change "${PUBLISHED#v}" "$version"
}

version_of() {
  git show "$1:Cargo.toml" | awk -F '"' '
    /^\[/ { in_table = $0 == "[workspace.package]" }
    in_table && /^version = / { print $2 }'
}

changed_lines() {
  sed -e '/^[-+]/!d' -e '/^--- /d' -e '/^+++ /d'
}

without_version_change() {
  local before=${1//./\\.} after=${2//./\\.}
  sed -e "/^-version = \"=\{0,1\}$before\"\$/d" -e "/^+version = \"=\{0,1\}$after\"\$/d"
}
