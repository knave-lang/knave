#!/usr/bin/env bash

a_release_lists_the_pull_requests_up_to_its_commit() {
  list "$released" v0.1.0
  [[ $(jq -c 'map(.number)' "$PULL_REQUESTS") == '[1,2]' ]] || fail "the list holds: $(cat "$PULL_REQUESTS")"
  expect_output 'labels=release:minor'
}

the_next_release_lists_the_pull_requests_after_it() {
  release "$released"
  merge_pull_request 'Add latest' latest.txt 4
  list "$(remote_head)" "$TAG"
  [[ $(jq -c 'map(.number)' "$PULL_REQUESTS") == '[3,4]' ]] || fail "the list holds: $(cat "$PULL_REQUESTS")"
}

a_commit_of_a_merged_branch_adds_no_pull_request() {
  record_pull_request "$(git rev-parse "$released^2")" 9 'Add stray'
  list "$released" v0.1.0
  [[ $(jq -c 'map(.number)' "$PULL_REQUESTS") == '[1,2]' ]] || fail "the list holds: $(cat "$PULL_REQUESTS")"
}

a_pull_request_of_several_commits_is_listed_once() {
  record_pull_request "$older" 2 'Add released' release:minor
  record_pull_request "$newer" 3 'Add newer' release:minor
  list "$newer" v0.1.0
  [[ $(jq -c 'map(.number)' "$PULL_REQUESTS") == '[2,3]' ]] || fail "the list holds: $(cat "$PULL_REQUESTS")"
  expect_output 'labels=release:minor'
}

a_failed_read_of_a_pull_request_stops_the_list() {
  REFUSED_CALL="api repos/$GITHUB_REPOSITORY/commits/$older/pulls" expect_refusal 'the stub refuses' list "$released" v0.1.0
}
