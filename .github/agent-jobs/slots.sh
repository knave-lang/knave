#!/usr/bin/env bash
set -euo pipefail
shopt -s inherit_errexit

readonly AGENT_JOB_SLOTS=10
readonly SLOT_GROUP=agent-job-slot-
readonly GROUP_READS=5
readonly GATE_READS=30
readonly LAST_JOB_READS=15

main() {
  case "$1" in
    choose) choose ;;
    await-last-job) await_last_job ;;
    *) echo "slots.sh takes choose or await-last-job, not $1" >&2 && exit 2 ;;
  esac
}

choose() {
  local free slot
  end_open_watches
  free=$(free_slots)
  slot=$(one_of "${free:-$(slots_of_last_resort)}")
  echo "slot=$slot" >> "$GITHUB_OUTPUT"
  if (($(wc -w <<< "$free") <= 1)); then
    close_gate "${slot:-0}"
  fi
}

end_open_watches() {
  local watches run
  watches=$(open_watches)
  for run in $watches; do
    gh run cancel "$run" || echo "::warning::The watch $run did not end, so it delays each slot it waits for."
  done
}

open_watches() {
  gh api "repos/$GITHUB_REPOSITORY/actions/workflows/agent-job-slot-watch.yml/runs?per_page=10" \
    --jq '.workflow_runs[] | select(.status != "completed") | .id'
}

slots_of_last_resort() {
  if [[ $CHOICE == last ]]; then every_slot; fi
}

one_of() {
  shuf -n 1 <<< "$1"
}

close_gate() {
  local watch
  if ! { watch=$(request_watch "$1") && reads_until "$GATE_READS" watch_reached_gate "$watch"; }; then
    echo "::warning::No watch reached the gate, so the next job may wait behind a busy slot."
  fi
}

request_watch() {
  gh api --method POST "repos/$GITHUB_REPOSITORY/actions/workflows/agent-job-slot-watch.yml/dispatches" \
    -f ref="$DEFAULT_BRANCH" -f "inputs[last-slot]=$1" -f "inputs[other-slots]=$(slots_except "$1")" \
    -F return_run_details=true --jq .workflow_run_id
}

watch_reached_gate() {
  local gate_jobs
  gate_jobs=$(gh api "repos/$GITHUB_REPOSITORY/actions/runs/$1/jobs?per_page=100" \
    --jq '[.jobs[] | select(.name | startswith("closed-gate"))] | length') && ((gate_jobs > 0))
}

slots_except() {
  every_slot | grep -vx "$1" | jq -cs .
}

await_last_job() {
  reads_until "$LAST_JOB_READS" last_job_has_joined || echo "No job joined slot $LAST_SLOT."
}

last_job_has_joined() {
  local active
  active=$(active_slots) && grep -qx "$LAST_SLOT" <<< "$active"
}

free_slots() {
  local active
  active=$(active_slots)
  comm -23 <(every_slot) <(echo "$active")
}

active_slots() {
  local groups
  for ((group_read = 1; group_read <= GROUP_READS; group_read++)); do
    if groups=$(active_groups); then
      sed -n "s/^$SLOT_GROUP//p" <<< "$groups" | sort
      return
    fi
    sleep "$SECONDS_BETWEEN_READS"
  done
  echo "::error::GitHub did not list the concurrency groups in $GROUP_READS reads." >&2
  return 1
}

active_groups() {
  gh api --paginate "repos/$GITHUB_REPOSITORY/actions/concurrency_groups?per_page=100" --jq '.concurrency_groups[].group_name'
}

every_slot() {
  seq 0 $((AGENT_JOB_SLOTS - 1))
}

reads_until() {
  local reads=$1 read
  shift
  for ((read = 0; read < reads; read++)); do
    if "$@"; then return; fi
    sleep "$SECONDS_BETWEEN_READS"
  done
  return 1
}

main "$@"
