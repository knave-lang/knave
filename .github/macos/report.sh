#!/usr/bin/env bash
set -euo pipefail
source .github/mutation/issue.sh

readonly MAXIMUM_ATTEMPTS=3
readonly START_COMMAND='gh workflow run macos.yml --ref main'

main() {
  local results
  results=$(macos_results)
  if [[ -z $results ]]; then
    echo "::error::GitHub lists no job on macos-latest in attempt $GITHUB_RUN_ATTEMPT of run $GITHUB_RUN_ID"
    exit 1
  fi
  summary "$results" >> "$GITHUB_STEP_SUMMARY"
  if some_job_got_no_mac "$results" && attempts_remain; then
    gh workflow run macos-retry.yml --ref main -f run_id="$GITHUB_RUN_ID"
  fi
  if [[ $GITHUB_EVENT_NAME == schedule ]]; then
    record_in_issue "$results"
  fi
}

macos_results() {
  gh api "repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100" --jq '
    .jobs[]
    | select(.labels | index("macos-latest"))
    | (if .conclusion == "success" then "passed" elif .runner_id == 0 then "no-mac" else "failed" end) as $result
    | [$result, .name, .conclusion] | @tsv'
}

summary() {
  echo "## macOS checks on \`$GITHUB_SHA\`, attempt $GITHUB_RUN_ATTEMPT"
  echo
  result_lines "$1"
  if some_job_got_no_mac "$1"; then
    echo
    shortage_line
  fi
}

result_lines() {
  local result name conclusion
  while IFS=$'\t' read -r result name conclusion; do
    case $result in
      passed) echo "- \`$name\` passed." ;;
      no-mac) echo "- \`$name\` never ran, because GitHub assigned no Mac. No check failed in it." ;;
      failed) echo "- \`$name\` failed on a Mac, with conclusion \`$conclusion\`." ;;
    esac
  done <<< "$1"
}

shortage_line() {
  if attempts_remain; then
    echo "This run tries again, up to $MAXIMUM_ATTEMPTS attempts."
  else
    echo "This run got no Mac in $GITHUB_RUN_ATTEMPT attempts and does not try again. Start a new run with \`$START_COMMAND\`."
  fi
}

record_in_issue() {
  local issue
  issue=$(nightly_issue)
  if some_check_failed "$1"; then
    report_failure "$(issue_number <<< "$issue")" "$(failure_report "$1")"
  elif every_job_passed "$1" && is_open "$issue"; then
    gh issue close "$(issue_number <<< "$issue")" --comment "The macOS checks passed on \`$GITHUB_SHA\` in [this run]($RUN_URL)."
  fi
}

report_failure() {
  local number=$1 report=$2
  if [[ -z $number ]]; then
    gh issue create --title "$ISSUE_TITLE" --body "$report"
  else
    gh issue reopen "$number" 2> /dev/null || true
    gh issue comment "$number" --body "$report"
  fi
}

failure_report() {
  echo "The macOS checks failed on \`$GITHUB_SHA\` in [this run]($RUN_URL). Read the output with \`gh run view $GITHUB_RUN_ID --log-failed\`."
  echo
  result_lines "$1"
}

some_job_got_no_mac() {
  grep -q '^no-mac' <<< "$1"
}

some_check_failed() {
  grep -q '^failed' <<< "$1"
}

every_job_passed() {
  ! some_job_got_no_mac "$1" && ! some_check_failed "$1"
}

is_open() {
  [[ $(jq -r '.state' <<< "$1") == open ]]
}

attempts_remain() {
  ((GITHUB_RUN_ATTEMPT < MAXIMUM_ATTEMPTS))
}

main
