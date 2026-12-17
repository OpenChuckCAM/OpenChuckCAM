#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# The first-run checks of the merge queue (decision 0764; docs/releasing.md, "Merge queue"). Given
# the id of a `ci.yml` run that the queue started (event `merge_group`), prints which jobs ran and
# which were skipped beside the run of the same pull request's head, and checks what the workflow
# was written to do: the queue run is a ready pull request run on the queue commit, never cancelled,
# with `CI required checks` and `CLA signatures` reporting on that commit. It also says whether
# `main` was moved to the queue commit and whether the push run there was light. Read-only.
#
# Usage: tools/ci/queue-run-check.sh QUEUE-RUN-ID [PULL-REQUEST-RUN-ID]
#   REPO=owner/name (default OpenChuckCAM/OpenChuckCAM); needs bash, jq and an authenticated `gh`.
#   Without the second id, the newest completed pull request run of the queued pull request's head
#   is taken; give the id when the queue commit holds more than one pull request.
# Exit status: 0 when every check passes, 1 when one fails, 2 when something a check needs could
# not be read (a run, its jobs, the pull request or the CLA runs). The notes after the merge never
# change the status: what they cannot read they say.
# `tools/ci/queue-run-check.test.sh` runs this script against a fake `gh` and recorded payloads.
set -uo pipefail

REPO=${REPO:-OpenChuckCAM/OpenChuckCAM}
queue=${1:-}
pull=${2:-}
case "$queue$pull" in
  "" | *[!0-9]*) echo "usage: $0 QUEUE-RUN-ID [PULL-REQUEST-RUN-ID]" >&2; exit 2 ;;
esac
[ -n "$queue" ] || { echo "usage: $0 QUEUE-RUN-ID [PULL-REQUEST-RUN-ID]" >&2; exit 2; }
die() { echo "cannot check: $*" >&2; exit 2; }

# run_of ID: the fields of a run that are used here.
run_of() { gh api "repos/$REPO/actions/runs/$1" --jq '{id, event, status, conclusion, head_branch, head_sha}'; }
# jobs_of ID: the run's jobs as {name: conclusion}; a job with no conclusion yet shows its status.
jobs_of() {
  local page=1 got all='{}'
  while [ "$page" -le 10 ]; do
    got=$(gh api "repos/$REPO/actions/runs/$1/jobs?filter=latest&per_page=100&page=$page" \
      --jq '{n: (.jobs | length), j: ([.jobs[] | {(.name): (.conclusion // .status)}] | add // {})}') || return 1
    all=$(jq -c --argjson a "$all" '$a + .j' <<<"$got") || return 1
    [ "$(jq '.n' <<<"$got")" = 100 ] || break
    page=$((page + 1))
  done
  echo "$all"
}
# newest EVENT WORKFLOW COMMIT: "id conclusion" of the newest completed run, "null null" for none.
newest() {
  gh api "repos/$REPO/actions/workflows/$2/runs?event=$1&head_sha=$3&per_page=10" \
    --jq '[.workflow_runs[] | select(.status == "completed")] | sort_by(.created_at) | reverse | .[0] | "\(.id) \(.conclusion)"'
}

q=$(run_of "$queue") || die "run $queue is not readable in $REPO"
event=$(jq -r .event <<<"$q") status=$(jq -r .status <<<"$q") conclusion=$(jq -r .conclusion <<<"$q")
branch=$(jq -r .head_branch <<<"$q") commit=$(jq -r .head_sha <<<"$q")
echo "Queue run $queue: event $event, $status, conclusion $conclusion"
echo "  queue branch  $branch"
echo "  queue commit  $commit"

# The queue names its branch gh-readonly-queue/<target>/pr-<number>-<sha it was built on>.
number="" built_on=""
if [[ $branch =~ ^gh-readonly-queue/(.+)/pr-([0-9]+)-([0-9a-f]{40})$ ]]; then
  number=${BASH_REMATCH[2]} built_on=${BASH_REMATCH[3]}
  echo "  built on      ${BASH_REMATCH[1]} at $built_on"
  echo "  pull request  #$number"
fi

if [ -z "$pull" ]; then
  [ -n "$number" ] || die "the branch '$branch' names no pull request; give the pull request run id"
  head=$(gh api "repos/$REPO/pulls/$number" --jq .head.sha) || die "pull request #$number is not readable"
  found=$(newest pull_request ci.yml "$head") || die "the runs of head $head are not readable"
  pull=${found%% *}
  [ "$pull" != null ] || die "no completed pull request run of head $head"
fi
p=$(run_of "$pull") || die "run $pull is not readable in $REPO"
echo "Pull request run $pull: event $(jq -r .event <<<"$p"), $(jq -r .status <<<"$p"), conclusion $(jq -r .conclusion <<<"$p")"
echo "  head commit   $(jq -r .head_sha <<<"$p")"

qjobs=$(jobs_of "$queue") || die "the jobs of run $queue are not readable"
pjobs=$(jobs_of "$pull") || die "the jobs of run $pull are not readable"
echo
# One row per job name of either run, in name order; `-` where a run has no such job.
rows=$(jq -r -n --argjson q "$qjobs" --argjson p "$pjobs" \
  '(($q | keys) + ($p | keys) | unique)[] | [., ($q[.] // "-"), ($p[.] // "-")] | join("\u001f")')
printf '%-11s %-13s %s\n' "Queue run" "Pull request" "Job"
while IFS=$'\x1f' read -r name a b; do
  [ -n "$name" ] && printf '%-11s %-13s %s\n' "$a" "$b" "$name"
done <<<"$rows"

fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
info() { echo "note $1"; }
# check TEXT CONDITION...: runs the condition, prints the line.
check() { local text=$1; shift; if "$@"; then ok "$text"; else bad "$text"; fi; }
job_is() { [ "$(jq -r --arg n "$1" '.[$n] // "-"' <<<"$qjobs")" = "$2" ]; }

echo
check "the run's event is merge_group (it is $event)" [ "$event" = merge_group ]
check "the run is completed (it is $status)" [ "$status" = completed ]
check "the pull request run's event is pull_request" [ "$(jq -r .event <<<"$p")" = pull_request ]
check "Detect changes succeeded on the queue commit" job_is "Detect changes" success
check "CI required checks succeeded on the queue commit" job_is "CI required checks" success
cancelled=$(jq -r '[to_entries[] | select(.value == "cancelled") | .key] | join("; ")' <<<"$qjobs")
if [ -z "$cancelled" ]; then ok "no job of the queue run was cancelled"; else bad "cancelled in the queue run: $cancelled"; fi
# Ran, skipped or absent: a queue run is due exactly where the ready pull request run was.
differ=$(jq -r -n --argjson q "$qjobs" --argjson p "$pjobs" '
  def state: if . == null then "absent" elif . == "skipped" then "skipped" else "ran" end;
  [(($q | keys) + ($p | keys) | unique)[] | select(($q[.] | state) != ($p[.] | state))
    | "\(.) (queue run: \($q[.] | state), pull request run: \($p[.] | state))"] | join("; ")')
ran=$(jq '[.[] | select(. != "skipped")] | length' <<<"$qjobs")
skipped=$(jq '[.[] | select(. == "skipped")] | length' <<<"$qjobs")
if [ -z "$differ" ]; then
  ok "the queue run ran and skipped the same jobs as the pull request run ($ran ran, $skipped skipped)"
else
  bad "not the same jobs as the pull request run: $differ"
fi
if cla=$(newest merge_group cla.yml "$commit"); then
  check "CLA signatures reported on the queue commit (run ${cla%% *}: ${cla#* })" [ "${cla#* }" = success ]
else
  die "the CLA runs of the queue commit are not readable"
fi

# After the merge: `main` is moved to the queue commit itself, and the push run there is light
# when the queue run tested that tree and code jobs were due (tools/ci/main-run-mode.sh). Notes, not checks: an entry
# that was removed from the queue, or has not merged yet, has neither.
case "$(gh api "repos/$REPO/compare/$commit...main" --jq .status 2>/dev/null)" in
  identical | ahead) info "the queue commit is on main: main was moved to it, not to a new commit" ;;
  behind | diverged) info "the queue commit is not on main (not merged yet, removed from the queue, or merged as another commit)" ;;
  *) info "whether the queue commit is on main could not be read" ;;
esac
push=$(newest push ci.yml "$commit" 2>/dev/null) || push="null null"
if [ "${push%% *}" = null ]; then
  info "no completed push run of the queue commit on main (main may have moved past it in one push)"
else
  # The mode is what tools/ci/main-run-mode.sh printed in the run's `Detect changes` job ("mode:
  # light" or "mode: full"). It is read from that job's log, never guessed from which jobs ran: a
  # full run with no code job due (a Markdown-only merge) runs no build either. A log that cannot
  # be read, or does not say exactly one mode, is unknown.
  mode=unknown
  if job=$(gh api "repos/$REPO/actions/runs/${push%% *}/jobs?filter=latest&per_page=100" \
      --jq '[.jobs[] | select(.name == "Detect changes") | .id] | if length == 1 then .[0] else empty end' 2>/dev/null) \
    && [ -n "$job" ] && log=$(gh api "repos/$REPO/actions/jobs/$job/logs" 2>/dev/null); then
    said=$(tr -d '\r' <<<"$log" | grep -a -oE '^[^ ]+ mode: (light|full)$' | sed 's/^.* mode: //' | sort -u)
    case "$said" in light | full) mode=$said ;; esac
  fi
  case "$mode" in
    light) info "push run ${push%% *} of the queue commit on main (${push#* }): light" ;;
    full) info "push run ${push%% *} of the queue commit on main (${push#* }): full" ;;
    *) info "push run ${push%% *} of the queue commit on main (${push#* }): mode unknown, the log of its Detect changes job could not be read" ;;
  esac
fi

echo
if [ "$fail" = 0 ]; then echo "Every check passed."; else echo "A check failed."; fi
exit $fail
