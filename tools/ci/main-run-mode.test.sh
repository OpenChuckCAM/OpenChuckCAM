#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Runs main-run-mode.sh against a fake `gh` and checks the mode in each case (decision 0358,
# Option 4): light only when every condition holds, full for everything else, including errors.
# The tested tree comes from the merge queue's run of the pushed commit (run 8, decision 0764) or
# from the run of the merged pull request's head (run 7).
# Usage: tools/ci/main-run-mode.test.sh   (needs bash, jq and zip)
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin"

# The fake `gh api <path> [--jq filter]`: answers from variables, applies the filter with jq.
cat > "$work/bin/gh" <<'F'
#!/usr/bin/env bash
path=$2; shift 2
filter=.
while [ $# -gt 0 ]; do [ "$1" = --jq ] && filter=$2; shift; done
[ "${FAKE_FAIL:-}" = "$path" ] && exit 1
case "$path" in
  */commits/*/pulls) out=$FAKE_PRS ;;
  */git/commits/*) out="{\"tree\":{\"sha\":\"$FAKE_TREE\"}}" ;;
  */workflows/ci.yml/runs*event=merge_group*head_sha=$FAKE_SHA*) out=$FAKE_QUEUE_RUNS ;;
  */workflows/ci.yml/runs*event=pull_request*head_sha=$FAKE_HEAD*) out=$FAKE_RUNS ;;
  */actions/runs/8/artifacts) out=$FAKE_QUEUE_ARTIFACTS ;;
  */actions/runs/8/jobs*) out=$FAKE_QUEUE_JOBS ;;
  */actions/artifacts/10/zip) cat "$FAKE_QUEUE_ZIP"; exit 0 ;;
  */actions/runs/*/artifacts) out=$FAKE_ARTIFACTS ;;
  */actions/runs/*/jobs*) out=$FAKE_JOBS ;;
  */actions/artifacts/*/zip) cat "$FAKE_ZIP"; exit 0 ;;
  *) exit 1 ;;
esac
jq -r "$filter" <<<"$out"
F
chmod +x "$work/bin/gh"

sha=aaaa000000000000000000000000000000000001
head=bbbb000000000000000000000000000000000002
good_prs="[{\"merged_at\":\"2026-10-30T00:00:00Z\",\"merge_commit_sha\":\"$sha\",\"base\":{\"ref\":\"main\"},\"head\":{\"sha\":\"$head\"}}]"
good_runs='{"workflow_runs":[{"id":7,"status":"completed","conclusion":"success","created_at":"2026-10-30T01:00:00Z"}]}'
good_arts='{"artifacts":[{"id":9,"name":"tested-tree","expired":false}]}'
failed_runs='{"workflow_runs":[{"id":7,"status":"completed","conclusion":"failure","created_at":"2026-10-30T01:00:00Z"}]}'
# The jobs of a run whose only shortfall was macOS jobs no runner took (decision 0745).
waived_jobs='{"jobs":[{"name":"macOS / Build (macos-latest)","conclusion":"cancelled"},{"name":"CI required checks","conclusion":"success"}]}'
red_jobs='{"jobs":[{"name":"Ubuntu / Tests (ubuntu-latest, share 1 of 6)","conclusion":"failure"},{"name":"CI required checks","conclusion":"failure"}]}'
mkzip() { (cd "$work" && printf 'tree=%s\nfull=%s\n' "$1" "$2" > tested-tree.txt && rm -f "$3" && zip -q "$3" tested-tree.txt); }
mkzip tree1 true "$work/good.zip"
mkzip tree1 false "$work/notfull.zip"
mkzip tree2 true "$work/other.zip"
# The merge queue's run of the pushed commit (decision 0764). `queue_tree` is the tree of a queue
# commit: the pull request squashed on top of a newer `main`, so not the tree its own run tested.
no_runs='{"workflow_runs":[]}'
queue_runs='{"workflow_runs":[{"id":8,"status":"completed","conclusion":"success","created_at":"2026-10-30T02:00:00Z"}]}'
queue_failed='{"workflow_runs":[{"id":8,"status":"completed","conclusion":"failure","created_at":"2026-10-30T02:00:00Z"}]}'
queue_arts='{"artifacts":[{"id":10,"name":"tested-tree","expired":false}]}'
queue_tree=tree3
mkzip "$queue_tree" true "$work/queue.zip"
mkzip "$queue_tree" false "$work/queue-notfull.zip"
# A queue merge: the pushed commit is the queue commit, and the queue's run tested its tree.
queued=("FAKE_TREE=$queue_tree" "FAKE_QUEUE_RUNS=$queue_runs")

fail=0
# run NAME EXPECTED-MODE [VAR=value ...]
run() {
  local name=$1 want=$2 got out="$work/out"; shift 2
  : > "$out"
  (
    export EVENT=push REPO=o/r SHA=$sha F_RUST=true F_STEP=true F_GATE3=true F_FUZZ=false F_RECORDS=true F_ANY=true F_IMAGE=false
    export GITHUB_OUTPUT=$out RUNNER_TEMP=$work PATH="$work/bin:$PATH"
    export FAKE_PRS=$good_prs FAKE_TREE=tree1 FAKE_RUNS=$good_runs FAKE_ARTIFACTS=$good_arts FAKE_ZIP=$work/good.zip FAKE_JOBS=$waived_jobs
    export FAKE_SHA=$sha FAKE_HEAD=$head FAKE_QUEUE_RUNS=$no_runs FAKE_QUEUE_ARTIFACTS=$queue_arts FAKE_QUEUE_ZIP=$work/queue.zip FAKE_QUEUE_JOBS=$waived_jobs
    for kv in "$@"; do export "$kv"; done
    bash "$here/main-run-mode.sh" > "$work/log" 2>&1
  )
  got=$(sed -n 's/^mode=//p' "$out")
  if [ "$got" = "$want" ]; then echo "ok   $name -> $got"; else echo "FAIL $name: wanted $want, got '$got'"; cat "$work/log"; fail=1; fi
}

run "tree equal, full green run"            light
run "tree differs (merge result untested)"  full  FAKE_TREE=tree9
run "artifact says not a full run"          full  FAKE_ZIP="$work/notfull.zip"
run "artifact holds another tree"           full  FAKE_ZIP="$work/other.zip"
run "no artifact"                           full  'FAKE_ARTIFACTS={"artifacts":[]}'
run "artifact expired"                      full  'FAKE_ARTIFACTS={"artifacts":[{"id":9,"name":"tested-tree","expired":true}]}'
run "newest run failed"                     full  "FAKE_RUNS=$failed_runs" "FAKE_JOBS=$red_jobs"
run "run failed only on waived macOS jobs"  light "FAKE_RUNS=$failed_runs"
run "run failed, required job missing"      full  "FAKE_RUNS=$failed_runs" 'FAKE_JOBS={"jobs":[]}'
run "run failed, two required jobs"         full  "FAKE_RUNS=$failed_runs" 'FAKE_JOBS={"jobs":[{"name":"CI required checks","conclusion":"success"},{"name":"CI required checks","conclusion":"success"}]}'
run "run failed, jobs unreadable"           full  "FAKE_RUNS=$failed_runs" FAKE_FAIL="repos/o/r/actions/runs/7/jobs?filter=latest&per_page=100&page=1"
run "waived run, but no artifact"           full  "FAKE_RUNS=$failed_runs" 'FAKE_ARTIFACTS={"artifacts":[]}'
run "newest run cancelled"                  full  'FAKE_RUNS={"workflow_runs":[{"id":7,"status":"completed","conclusion":"cancelled","created_at":"2026-10-30T01:00:00Z"}]}'
run "no run for the head"                   full  'FAKE_RUNS={"workflow_runs":[]}'
run "direct push, no pull request"          full  'FAKE_PRS=[]'
run "two pull requests"                     full  "FAKE_PRS=[${good_prs:1:-1},${good_prs:1:-1}]"
run "pull request merged as another commit" full  "FAKE_PRS=${good_prs//$sha/cccc}"
run "API error on the pull request list"    full  "FAKE_FAIL=repos/o/r/commits/$sha/pulls"
run "API error on the tree"                 full  "FAKE_FAIL=repos/o/r/git/commits/$sha"
run "API error on the artifact download"    full  FAKE_ZIP=/nonexistent
# After a merge by the queue (decision 0764).
run "queue merge, the queue run tested the tree"  light "${queued[@]}"
run "queue merge and an up-to-date pull request"  light "FAKE_QUEUE_RUNS=$queue_runs" "FAKE_QUEUE_ZIP=$work/good.zip"
run "queue merge, no pull request found"          light "${queued[@]}" 'FAKE_PRS=[]'
run "squash merge outside the queue, tree differs" full "FAKE_TREE=$queue_tree"
run "queue run tested another tree"               full  "${queued[@]}" "FAKE_QUEUE_ZIP=$work/other.zip"
run "queue run was not a full run"                full  "${queued[@]}" "FAKE_QUEUE_ZIP=$work/queue-notfull.zip"
run "queue run failed"                            full  "${queued[@]}" "FAKE_QUEUE_RUNS=$queue_failed" "FAKE_QUEUE_JOBS=$red_jobs"
run "queue run failed only on waived macOS jobs"  light "${queued[@]}" "FAKE_QUEUE_RUNS=$queue_failed"
run "queue run has not finished"                  full  "${queued[@]}" 'FAKE_QUEUE_RUNS={"workflow_runs":[{"id":8,"status":"in_progress","conclusion":null,"created_at":"2026-10-30T02:00:00Z"}]}'
run "queue run cancelled"                         full  "${queued[@]}" 'FAKE_QUEUE_RUNS={"workflow_runs":[{"id":8,"status":"completed","conclusion":"cancelled","created_at":"2026-10-30T02:00:00Z"}]}'
run "queue run has no artifact"                   full  "${queued[@]}" 'FAKE_QUEUE_ARTIFACTS={"artifacts":[]}'
run "API error on the queue run list"             full  "${queued[@]}" "FAKE_FAIL=repos/o/r/actions/workflows/ci.yml/runs?event=merge_group&head_sha=$sha&per_page=10"
run "API error on the queue artifact download"    full  "${queued[@]}" FAKE_QUEUE_ZIP=/nonexistent
run "queue run of another commit is not used"     full  "${queued[@]}" FAKE_SHA=dddd
run "queue lookup fails, pull request tree equal" light "FAKE_FAIL=repos/o/r/actions/workflows/ci.yml/runs?event=merge_group&head_sha=$sha&per_page=10"
run "scheduled run is full"                 full  EVENT=schedule
run "docs-only push (code jobs not due)"    full  F_RUST=false

# Outputs of a light run and of a scheduled run.
out="$work/out"; : > "$out"
( export EVENT=push REPO=o/r SHA=$sha F_RUST=true F_STEP=true F_GATE3=true F_FUZZ=false F_RECORDS=true F_ANY=true F_IMAGE=false \
    GITHUB_OUTPUT=$out RUNNER_TEMP=$work PATH="$work/bin:$PATH" FAKE_PRS=$good_prs FAKE_TREE=tree1 FAKE_RUNS=$good_runs \
    FAKE_ARTIFACTS=$good_arts FAKE_ZIP=$work/good.zip FAKE_SHA=$sha FAKE_HEAD=$head FAKE_QUEUE_RUNS=$no_runs; bash "$here/main-run-mode.sh" > /dev/null )
line() { sed -n "s/^$1=//p" "$out"; }
# libs OS: the Each library alone shares of a system as [share, shares] pairs, in matrix order.
libs() { line libs_matrix | jq -c --arg os "$1" '[.include[] | select(.os == $os) | [.share, .shares]]'; }
grep -qx 'others=false' "$out" && grep -qx 'step=false' "$out" && grep -qx 'gate3=false' "$out" && grep -qx 'rust=true' "$out" \
  && [ -z "$(line win_shards)" ] && [ "$(line ubu_shards)" = 0 ] && [ "$(line ubu_list)" = '[0]' ] \
  && [ "$(line mac_shards)" = 2 ] \
  && [ "$(line mac_list)" = '[1,2]' ] && [ "$(libs macos-latest)" = '[[1,1]]' ] && [ "$(libs windows-latest)" = '[]' ] \
  && [ "$(libs ubuntu-latest)" = '[]' ] \
  && echo "ok   light run leaves out the other jobs and Windows, builds Ubuntu without its tests, and runs the macOS tests" \
  || { echo "FAIL light run outputs"; cat "$out"; fail=1; }
: > "$out"
( export EVENT=schedule REPO=o/r SHA=$sha GITHUB_OUTPUT=$out; bash "$here/main-run-mode.sh" > /dev/null )
grep -qx 'others=true' "$out" && grep -qx 'step=true' "$out" && grep -qx 'gate3=true' "$out" \
  && [ "$(line win_shards)" = 8 ] && [ "$(line win_list)" = '[1,2,3,4,5,6,7,8]' ] \
  && [ "$(line ubu_shards)" = 6 ] && [ "$(line ubu_list)" = '[1,2,3,4,5,6]' ] \
  && [ "$(line mac_shards)" = 2 ] && [ "$(libs macos-latest)" = '[[1,1]]' ] \
  && [ "$(libs windows-latest)" = '[[1,4],[2,4],[3,4],[4,4]]' ] && [ "$(libs ubuntu-latest)" = '[[1,3],[2,3],[3,3]]' ] \
  && [ "$(line libs_matrix | jq '.include | length')" = 8 ] \
  && echo "ok   scheduled run is due everywhere, macOS tests included" || { echo "FAIL scheduled outputs"; cat "$out"; fail=1; }
# A pull request: Windows and Ubuntu test shares, macOS built only (decision 0516, option C). Each
# library alone: every share 1..N of a system once, Windows 4 and Ubuntu 3 (decision 0766).
: > "$out"
( export EVENT=pull_request REPO=o/r SHA=$sha F_RUST=true F_STEP=true F_GATE3=true F_FUZZ=true F_RECORDS=true F_ANY=true \
    F_IMAGE=false GITHUB_OUTPUT=$out; bash "$here/main-run-mode.sh" > /dev/null )
grep -qx 'mode=full' "$out" && grep -qx 'others=true' "$out" && grep -qx 'libs=true' "$out" \
  && [ "$(line win_shards)" = 8 ] && [ "$(line ubu_shards)" = 6 ] \
  && [ "$(line mac_shards)" = 0 ] && [ "$(line mac_list)" = '[0]' ] \
  && [ "$(libs macos-latest)" = '[]' ] && [ "$(line libs_matrix | jq -r '.include[0].os')" = windows-latest ] \
  && [ "$(libs windows-latest)" = '[[1,4],[2,4],[3,4],[4,4]]' ] && [ "$(libs ubuntu-latest)" = '[[1,3],[2,3],[3,3]]' ] \
  && [ "$(line libs_matrix | jq '.include | length')" = 7 ] \
  && echo "ok   pull request runs the Windows and Ubuntu shares, Windows first, and builds macOS only" \
  || { echo "FAIL pull request outputs"; cat "$out"; fail=1; }
# A merge queue run is a ready pull request run: the same shares, never light (decision 0498).
: > "$out"
( export EVENT=merge_group REPO=o/r SHA=$sha F_RUST=true F_STEP=true F_GATE3=true F_FUZZ=true F_RECORDS=true F_ANY=true \
    F_IMAGE=false GITHUB_OUTPUT=$out; bash "$here/main-run-mode.sh" > /dev/null )
queue_out=$(cat "$out")
: > "$out"
( export EVENT=pull_request REPO=o/r SHA=$sha F_RUST=true F_STEP=true F_GATE3=true F_FUZZ=true F_RECORDS=true F_ANY=true \
    F_IMAGE=false GITHUB_OUTPUT=$out; bash "$here/main-run-mode.sh" > /dev/null )
[ -n "$queue_out" ] && [ "$queue_out" = "$(cat "$out")" ] && grep -qx 'mode=full' "$out" \
  && echo "ok   merge queue run has the outputs of a pull request run" \
  || { echo "FAIL merge queue outputs differ from a pull request's"; echo "$queue_out"; fail=1; }
exit $fail
