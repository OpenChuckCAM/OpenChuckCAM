#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Which run is this, and which jobs are due (ci.yml, job `changes`; decision 0358, Option 4).
#
# A scheduled run is full and due everywhere. A push to `main` is light only when the pushed
# commit's git tree is the tree that a full, green run already tested (the `tested-tree` artifact of
# that run): the merge queue's run of the pushed commit (decision 0764), or the run of the merged
# pull request's head. Green means the run succeeded, or failed only because macOS
# jobs got no hosted runner and `CI required checks` waived them (decision 0745; decision 0757). Every failure, ambiguity or missing piece means full.
# Inputs are environment variables (the path-filter outputs and the repository); the result goes
# to $GITHUB_OUTPUT. `tools/ci/main-run-mode.test.sh` runs this script against a fake `gh`.
set -uo pipefail

: "${EVENT:?}" "${REPO:?}" "${SHA:?}" "${GITHUB_OUTPUT:?}"
tmp="${RUNNER_TEMP:-${TMPDIR:-/tmp}}"

# required_ok RUN: the run's `CI required checks` job succeeded. Any doubt (unreadable jobs, no
# such job, or more than one) is no.
required_ok() {
  local page=1 got found="[]"
  while [ "$page" -le 5 ]; do
    got=$(gh api "repos/$REPO/actions/runs/$1/jobs?filter=latest&per_page=100&page=$page" \
      --jq '{n: (.jobs | length), c: [.jobs[] | select(.name == "CI required checks") | .conclusion]}') || return 1
    found=$(jq -c --argjson a "$found" '$a + .c' <<<"$got") || return 1
    [ "$(jq '.n' <<<"$got")" = 100 ] || break
    page=$((page + 1))
  done
  [ "$found" = '["success"]' ]
}

# tree_tested EVENT COMMIT: the newest completed `ci.yml` run of EVENT on COMMIT was green and full,
# and the tree it tested is $tree. Prints why when it does not hold.
tree_tested() {
  local run conc art tested
  run=$(gh api "repos/$REPO/actions/workflows/ci.yml/runs?event=$1&head_sha=$2&per_page=10" \
    --jq '[.workflow_runs[] | select(.status == "completed")] | sort_by(.created_at) | reverse | .[0] | "\(.id) \(.conclusion)"') || return 1
  conc=${run#* }
  run=${run%% *}
  if [ "$conc" != success ]; then
    # Decision 0757, item 1: a run that failed only on waived macOS jobs (decision 0745) still passed
    # `CI required checks`, the single required status; any other conclusion means full.
    [ "$conc" = failure ] && required_ok "$run" \
      || { echo "newest completed $1 run $run of $2: $conc"; return 1; }
    echo "run $run concluded failure, but CI required checks passed (decision 0745 waiver)"
  fi
  art=$(gh api "repos/$REPO/actions/runs/$run/artifacts" \
    --jq '[.artifacts[] | select(.name == "tested-tree" and (.expired | not))] | .[0].id') || return 1
  { [ -n "$art" ] && [ "$art" != null ]; } || { echo "no tested-tree artifact on run $run"; return 1; }
  tested=$(gh api "repos/$REPO/actions/artifacts/$art/zip" > "$tmp/tested-tree.zip" \
    && unzip -p "$tmp/tested-tree.zip" tested-tree.txt) || return 1
  echo "pushed tree $tree; tested tree and flags of $1 run $run:"
  echo "$tested"
  grep -qx "tree=$tree" <<<"$tested" || { echo "the pushed tree is not the tested tree"; return 1; }
  grep -qx "full=true" <<<"$tested" || { echo "the $1 run was not a full run"; return 1; }
}

# The pushed commit is the merge of exactly one pull request, and the run of that pull request's
# head tested the pushed tree (the pull request was up to date with `main`).
pull_request_tested() {
  local prs n head
  prs=$(gh api "repos/$REPO/commits/$SHA/pulls" \
    --jq "[.[] | select(.merged_at != null and .merge_commit_sha == \"$SHA\" and .base.ref == \"main\")]") || return 1
  n=$(jq 'length' <<<"$prs") || return 1
  [ "$n" = 1 ] || { echo "pull requests merged as this commit: $n, not 1"; return 1; }
  head=$(jq -r '.[0].head.sha' <<<"$prs") || return 1
  [ -n "$head" ] && [ "$head" != null ] || { echo "no head sha"; return 1; }
  tree_tested pull_request "$head"
}

# Succeeds only when every condition of one of the two ways holds; prints why when it does not.
light_ok() {
  tree=$(gh api "repos/$REPO/git/commits/$SHA" --jq .tree.sha) || return 1
  [ -n "$tree" ] && [ "$tree" != null ] || { echo "no tree"; return 1; }
  # A merge by the queue (decision 0764): the queue ran `ci.yml` on the queue commit and then moved
  # `main` to that same commit, so the queue's run of the pushed commit tested the pushed tree.
  # Asked first: it is one call, and it answers nothing where no queue ran.
  echo "merge queue run of the pushed commit:"
  tree_tested merge_group "$SHA" && return 0
  echo "run of the merged pull request's head:"
  pull_request_tested
}

mode=full
if [ "$EVENT" = push ] && [ "${F_RUST:-}" = true ]; then
  if light_ok; then mode=light; fi
fi
echo "mode: $mode"

if [ "$EVENT" = schedule ]; then
  rust=true step=true gate3=true fuzz=false records=true any=true image=false
else
  rust=${F_RUST:-} step=${F_STEP:-} gate3=${F_GATE3:-} fuzz=${F_FUZZ:-}
  records=${F_RECORDS:-} any=${F_ANY:-} image=${F_IMAGE:-}
fi
others=$rust
libs=$rust

# The build and test layout (decision 0516, option C): one build job per system makes a nextest
# archive, and the test shares run from it. Windows first in every list. A pull request (or a
# merge-queue entry) builds on macOS, which compiles every target, but runs no macOS test shares
# and no macOS Each library alone: those run on every push to `main`, light or full, and on
# scheduled and manual runs (owner's choice of option C, 4 Nov 2026).
WIN_SHARDS=8 UBU_SHARDS=6 MAC_SHARDS=2
pre=false
if [ "$EVENT" = pull_request ] || [ "$EVENT" = merge_group ]; then pre=true; fi
# Each library alone (decision 0766): its shares per system. `tools/ci/library-share.sh` gives
# share 1 the long tests and deals the rest over the others, so a count here is at least 2.
LIB_WIN_SHARES=4 LIB_UBU_SHARES=3
# lib_legs OS N: the matrix entries of a system's shares 1..N, so no share can be left out.
lib_legs() {
  local k out=""
  for k in $(seq 1 "$2"); do out="$out${out:+,}{\"os\":\"$1\",\"share\":$k,\"shares\":$2}"; done
  printf '%s' "$out"
}
lib_pr="$(lib_legs windows-latest "$LIB_WIN_SHARES"),$(lib_legs ubuntu-latest "$LIB_UBU_SHARES")"
lib_mac=$(lib_legs macos-latest 1)
# list N: the share numbers 1..N as a JSON array ("[0]" for none, so a matrix is never empty).
list() { if [ "$1" -gt 0 ]; then printf '[%s]' "$(seq -s, 1 "$1")"; else printf '[0]'; fi; }
if [ "$mode" = light ]; then
  # The merged tree was tested on Windows and Ubuntu; macOS was only built, so it runs here.
  # Ubuntu is built (clippy, doctests, examples, and the build cache pull requests restore) but
  # its test shares are not run again (decision 0757, item 2).
  win="" ubu=0 mac=$MAC_SHARDS
  libs_matrix="{\"include\":[$lib_mac]}"
  others=false step=false gate3=false
elif [ "$pre" = true ]; then
  win=$WIN_SHARDS ubu=$UBU_SHARDS mac=0
  libs_matrix="{\"include\":[$lib_pr]}"
else
  win=$WIN_SHARDS ubu=$UBU_SHARDS mac=$MAC_SHARDS
  libs_matrix="{\"include\":[$lib_pr,$lib_mac]}"
fi
win_list="" ubu_list="" mac_list=""
[ -n "$win" ] && win_list=$(list "$win")
[ -n "$ubu" ] && ubu_list=$(list "$ubu")
[ -n "$mac" ] && mac_list=$(list "$mac")
{
  echo "mode=$mode"
  echo "win_shards=$win"
  echo "win_list=$win_list"
  echo "ubu_shards=$ubu"
  echo "ubu_list=$ubu_list"
  echo "mac_shards=$mac"
  echo "mac_list=$mac_list"
  echo "libs_matrix=$libs_matrix"
  echo "libs=$libs"
  echo "rust=$rust"
  echo "others=$others"
  echo "records=$records"
  echo "any=$any"
  echo "fuzz=$fuzz"
  echo "step=$step"
  echo "gate3=$gate3"
  echo "linuxcnc_image=$image"
} >> "$GITHUB_OUTPUT"
