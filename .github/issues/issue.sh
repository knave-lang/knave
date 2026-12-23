#!/usr/bin/env bash

readonly ISSUE_AUTHOR='github-actions[bot]'

issue_titled() {
  TITLE=$1 gh api --method GET "repos/$GITHUB_REPOSITORY/issues" \
    -f state=all -f creator="$ISSUE_AUTHOR" -f per_page=100 \
    --jq "[.[] | select(.title == env.TITLE and .user.login == \"$ISSUE_AUTHOR\" and (.pull_request | not))]
          | sort_by(.number) | first // empty"
}

create_issue() {
  gh issue create --title "$1" --body "$2" | jq -R '{number: (split("/") | last | tonumber), state: "open"}'
}

issue_number() {
  jq -r '.number // empty'
}

issue_body_text() {
  jq -r '.body // empty' | tr -d '\r'
}

reopen_if_closed() {
  if issue_has_state closed "$1"; then
    gh issue reopen "$(issue_number <<< "$1")"
  fi
}

close_if_open() {
  if issue_has_state open "$1"; then
    gh issue close "$(issue_number <<< "$1")" "${@:2}"
  fi
}

issue_has_state() {
  [[ $(jq -r '.state' <<< "$2") == "$1" ]]
}
