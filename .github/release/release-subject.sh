#!/usr/bin/env bash

readonly RELEASE_SUBJECT='^Release v[0-9]+\.[0-9]+\.[0-9]+$'

is_release_subject() {
  [[ $1 =~ $RELEASE_SUBJECT ]]
}

release_subject() {
  echo "Release $1"
}
