#!/usr/bin/env bash

only_a_whole_release_title_names_a_release_commit() {
  local title
  source "$HERE/release-subject.sh"
  is_release_subject 'Release v10.20.30' || fail "Release v10.20.30 is no release title"
  for title in 'Undo Release v0.2.1' 'Release v0.2.1 again' 'Release v0.2' 'Release v0x2.1' 'Release v0.2x1' \
    'Release v.2.1' 'Release v0..1' 'Release v0.2.' 'Merge v0.2.1 into main'; do
    ! is_release_subject "$title" || fail "$title is a release title"
  done
}
