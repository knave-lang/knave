#!/usr/bin/env bash
set -euo pipefail
source .github/issues/issue.sh
source .github/macos/attempt.sh
source .github/macos/start-command.sh

main() {
  local results
  results=$(macos_results)
  summary "$results" >> "$GITHUB_STEP_SUMMARY"
  if [[ $GITHUB_EVENT_NAME == schedule ]]; then
    record_in_issue "$results"
  fi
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
  issue=$(issue_titled "$ISSUE_TITLE")
  if some_check_failed "$1"; then
    report_failure "$issue" "$(failure_report "$1")"
  elif every_job_passed "$1"; then
    close_if_open "$issue" --comment "The macOS checks passed on \`$GITHUB_SHA\` in [this run]($RUN_URL)."
  fi
}

report_failure() {
  local issue=$1 report=$2
  if [[ -z $issue ]]; then
    create_issue "$ISSUE_TITLE" "$report" > /dev/null
  else
    gh issue comment "$(issue_number <<< "$issue")" --body "$report"
    reopen_if_closed "$issue"
  fi
}

failure_report() {
  echo "The macOS checks failed on \`$GITHUB_SHA\` in [this run]($RUN_URL). Read the output with \`gh run view $GITHUB_RUN_ID --log-failed\`."
  echo
  result_lines "$1"
}

some_check_failed() {
  grep -q '^failed' <<< "$1"
}

every_job_passed() {
  ! some_job_got_no_mac "$1" && ! some_check_failed "$1"
}

main
