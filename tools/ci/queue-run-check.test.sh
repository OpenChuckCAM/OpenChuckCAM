#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Runs queue-run-check.sh against a fake `gh` that serves the payloads in
# testdata/queue-run-check/ (see its README.md for which are recorded), and checks its output and
# exit status: the recorded case, and one case per check that must fail.
# Usage: tools/ci/queue-run-check.test.sh   (needs bash and jq)
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
data=$here/testdata/queue-run-check
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin"

queue=49649000001 pull=49638373017 push=49649420245
commit=17a8c723d1735add5c8f1f1eb62f5a82d2af55ad
head=e79e2df26a4ee4b72f7029c25ce6c3d6c326333e

# The fake `gh api <path> [--jq filter]`: answers from the files in $FAKE, applies the filter with jq.
cat > "$work/bin/gh" <<'F'
#!/usr/bin/env bash
path=$2; shift 2
filter=.
while [ $# -gt 0 ]; do [ "$1" = --jq ] && filter=$2; shift; done
case "$path" in ${FAKE_FAIL:-//}) exit 1 ;; esac
runs() { jq '{workflow_runs: [.]}' "$FAKE/$1"; }
case "$path" in
  repos/o/r/actions/runs/$QUEUE) out=$(cat "$FAKE/merge-group-run.json") ;;
  repos/o/r/actions/runs/$QUEUE/jobs*page=1) out=$(cat "$FAKE/merge-group-jobs.json") ;;
  repos/o/r/actions/runs/$PULL) out=$(cat "$FAKE/pull-request-run.json") ;;
  repos/o/r/actions/runs/$PULL/jobs*page=1) out=$(cat "$FAKE/pull-request-jobs.json") ;;
  repos/o/r/actions/runs/$PUSH/jobs\?filter=latest\&per_page=100) out=$(cat "$FAKE/push-jobs.json") ;;
  repos/o/r/actions/jobs/152917772327/logs) cat "$FAKE/push-changes.log"; exit 0 ;;
  repos/o/r/pulls/1281) out=$(cat "$FAKE/pull-request.json") ;;
  repos/o/r/actions/workflows/ci.yml/runs\?event=pull_request\&head_sha=$HEAD\&*) out=$(runs pull-request-run.json) ;;
  repos/o/r/actions/workflows/ci.yml/runs\?event=push\&head_sha=$COMMIT\&*) out=$(runs push-run.json) ;;
  repos/o/r/actions/workflows/cla.yml/runs\?event=merge_group\&head_sha=$COMMIT\&*) out=$(runs cla-run.json) ;;
  repos/o/r/compare/$COMMIT...main) out="{\"status\":\"${FAKE_COMPARE:-identical}\"}" ;;
  *) echo "fake gh: no answer for $path" >&2; exit 1 ;;
esac
jq -r "$filter" <<<"$out"
F
chmod +x "$work/bin/gh"

fail=0
# call [VAR=value ...] -- ARGS: runs the script on a copy of the payloads; output in $work/log.
call() {
  (
    export REPO=o/r PATH="$work/bin:$PATH" FAKE=$work/data QUEUE=$queue PULL=$pull PUSH=$push COMMIT=$commit HEAD=$head
    while [ "$1" != -- ]; do export "$1"; shift; done; shift
    bash "$here/queue-run-check.sh" "$@" > "$work/log" 2>&1
  )
}
# fresh: the payloads as they are in the repository.
fresh() { rm -rf "$work/data"; cp -r "$data" "$work/data"; }
# edit FILE FILTER: changes one payload with jq.
edit() { jq "$2" "$work/data/$1" > "$work/tmp.json" && mv "$work/tmp.json" "$work/data/$1"; }
# want NAME STATUS TEXT: the last call ended with STATUS and printed a line with TEXT.
want() {
  local got=$?
  if [ "$got" = "$2" ] && grep -qF -- "$3" "$work/log"; then echo "ok   $1 -> exit $got"
  else echo "FAIL $1: wanted exit $2 and '$3', got exit $got and:"; cat "$work/log"; fail=1; fi
}
job() { printf '(.jobs[] | select(.name == "%s") | .conclusion) = "%s"' "$1" "$2"; }

# The payloads as they are: every check passes and the whole output is the expected file.
fresh; call -- "$queue"
want "queue run like the pull request run" 0 "Every check passed."
if diff -u "$data/expected.txt" "$work/log" > "$work/diff"; then echo "ok   the output is testdata/queue-run-check/expected.txt"
else echo "FAIL the output is not expected.txt"; cat "$work/diff"; fail=1; fi
fresh; call -- "$queue" "$pull"
want "pull request run given by id" 0 "Every check passed."
diff -q "$data/expected.txt" "$work/log" > /dev/null || { echo "FAIL the output with both ids differs"; fail=1; }

# docs/releasing.md, "Merge queue", shows the checks of that output: every line of them is there.
while IFS= read -r line; do
  grep -qxF -- "$line" "$here/../../docs/releasing.md" || { echo "FAIL docs/releasing.md lacks the expected line: $line"; fail=1; }
done < <(grep -E '^(ok  |note|Every) ' "$data/expected.txt")
[ "$fail" = 0 ] && echo "ok   docs/releasing.md shows the expected checks"

# One case per check.
fresh; edit merge-group-run.json '.event = "pull_request"'; call -- "$queue" "$pull"
want "not a merge queue run" 1 "FAIL the run's event is merge_group (it is pull_request)"
fresh; edit merge-group-run.json '.status = "in_progress" | .conclusion = null'; call -- "$queue"
want "queue run still running" 1 "FAIL the run is completed (it is in_progress)"
fresh; edit pull-request-run.json '.event = "push"'; call -- "$queue" "$pull"
want "second run is not a pull request run" 1 "FAIL the pull request run's event is pull_request"
fresh; edit merge-group-jobs.json "$(job "Detect changes" failure)"; call -- "$queue"
want "Detect changes failed" 1 "FAIL Detect changes succeeded on the queue commit"
fresh; edit merge-group-jobs.json "$(job "CI required checks" failure)"; call -- "$queue"
want "CI required checks failed" 1 "FAIL CI required checks succeeded on the queue commit"
fresh; edit merge-group-jobs.json 'del(.jobs[] | select(.name == "CI required checks"))'; call -- "$queue"
want "CI required checks did not report" 1 "CI required checks (queue run: absent, pull request run: ran)"
fresh; edit merge-group-jobs.json "$(job "Windows / Tests (windows-latest, share 3 of 8)" cancelled)"; call -- "$queue"
want "a queue job was cancelled" 1 "FAIL cancelled in the queue run: Windows / Tests (windows-latest, share 3 of 8)"
# The draft condition, or a filter taken against the wrong base, would skip heavy jobs.
fresh; edit merge-group-jobs.json "$(job "Gate 3 (LinuxCNC simulator) (share 1 of 5)" skipped)"; call -- "$queue"
want "a heavy job skipped in the queue run" 1 "Gate 3 (LinuxCNC simulator) (share 1 of 5) (queue run: skipped, pull request run: ran)"
fresh; edit merge-group-jobs.json "$(job "User guide" skipped)"; call -- "$queue"
want "the user guide check skipped in the queue run" 1 "User guide (queue run: skipped, pull request run: ran)"
fresh; edit pull-request-jobs.json "$(job "User guide" skipped)"; call -- "$queue"
want "a job ran only in the queue run" 1 "User guide (queue run: ran, pull request run: skipped)"
fresh; edit cla-run.json '.conclusion = "failure"'; call -- "$queue"
want "CLA signatures failed on the queue commit" 1 "FAIL CLA signatures reported on the queue commit"
fresh; edit cla-run.json '.status = "queued" | .conclusion = null'; call -- "$queue"
want "CLA signatures did not report" 1 "FAIL CLA signatures reported on the queue commit (run null: null)"

# The notes after the merge never fail the check.
fresh; call FAKE_COMPARE=diverged -- "$queue"
want "queue commit not on main" 0 "note the queue commit is not on main"
fresh; edit push-run.json '.status = "in_progress" | .conclusion = null'; call -- "$queue"
want "no push run yet" 0 "note no completed push run of the queue commit on main"
# The push run's mode is read from the log of its Detect changes job, not from which jobs ran.
fresh; sed -i 's/ mode: light$/ mode: full/' "$work/data/push-changes.log"; call -- "$queue"
want "full push run" 0 "on main (failure): full"
# A Markdown-only merge: the run is full, and no build job ran. It is not reported as light.
fresh; sed -i 's/ mode: light$/ mode: full/' "$work/data/push-changes.log"
edit push-jobs.json '(.jobs[] | select(.name | test("^(Ubuntu|macOS) / |^Each library"))) .conclusion = "skipped"'; call -- "$queue"
want "full push run with no code job due" 0 "on main (failure): full"
grep -q "): light" "$work/log" && { echo "FAIL a full push run with no build job is reported as light"; fail=1; }
fresh; call "FAKE_FAIL=repos/o/r/actions/jobs/*/logs" -- "$queue"
want "push run log unreadable" 0 "on main (failure): mode unknown"
fresh; grep -v ' mode: light$' "$data/push-changes.log" > "$work/data/push-changes.log"; call -- "$queue"
want "push run log names no mode" 0 "on main (failure): mode unknown"
fresh; echo "2026-12-15T21:16:39.0000000Z mode: full" >> "$work/data/push-changes.log"; call -- "$queue"
want "push run log names two modes" 0 "on main (failure): mode unknown"
fresh; edit push-jobs.json 'del(.jobs[] | select(.name == "Detect changes"))'; call -- "$queue"
want "push run has no Detect changes job" 0 "on main (failure): mode unknown"
fresh; call "FAKE_FAIL=repos/o/r/compare/*" -- "$queue"
want "compare unreadable" 0 "note whether the queue commit is on main could not be read"

# What cannot be read ends with status 2, never with a pass.
fresh; call "FAKE_FAIL=repos/o/r/actions/runs/$queue" -- "$queue"
want "queue run unreadable" 2 "cannot check: run $queue is not readable"
fresh; call "FAKE_FAIL=repos/o/r/actions/runs/$queue/jobs*" -- "$queue"
want "queue jobs unreadable" 2 "cannot check: the jobs of run $queue are not readable"
fresh; call "FAKE_FAIL=repos/o/r/actions/workflows/cla.yml/runs*" -- "$queue"
want "CLA runs unreadable" 2 "cannot check: the CLA runs of the queue commit are not readable"
fresh; call "FAKE_FAIL=repos/o/r/pulls/*" -- "$queue"
want "pull request unreadable" 2 "cannot check: pull request #1281 is not readable"
fresh; edit pull-request-run.json '.status = "in_progress"'; call -- "$queue"
want "no pull request run to compare with" 2 "cannot check: no completed pull request run of head $head"
fresh; edit merge-group-run.json '.head_branch = "main"'; call -- "$queue"
want "branch names no pull request" 2 "names no pull request; give the pull request run id"
fresh; call -- ""
want "no run id" 2 "usage:"
fresh; call -- 12x
want "run id is not a number" 2 "usage:"
exit $fail
