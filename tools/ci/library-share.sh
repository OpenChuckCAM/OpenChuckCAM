#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Runs one share of the Each library alone job (ci.yml, job `libraries-alone`; decision 0766):
# every library-family crate is built and tested on its own, one `-p` at a time, and the shares of
# a system together run every test and every doc test exactly once.
#
# - Share 1 runs the long tests of openchuck-path named in `library-long-tests.txt`, and nothing
#   else, so no other test slows them: a share cannot be shorter than its longest test.
# - Shares 2 to N run the rest of openchuck-path, dealt by nextest's `count` partition into N - 1
#   parts. The rest is selected by the exact opposite of share 1's filter, so a test is in one
#   share whatever the list says.
# - The last share also runs the three small crates and every crate's doc tests (nextest runs none).
# - With one share, or an empty list, every share is a part by count and no filter is used.
#
# Usage: tools/ci/library-share.sh SHARE SHARES
#   DRY_RUN=1    print the commands instead of running them (tools/ci/library-share.test.sh)
#   LONG_TESTS   the list to read (default: library-long-tests.txt beside this script)
# This is a bash script, not an xtask command, because the job must not build the workspace's
# tools: it shows that the library crates build and pass alone.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
share=${1:-} shares=${2:-}
list=${LONG_TESTS:-$here/library-long-tests.txt}
die() { echo "::error title=Each library alone::$1" >&2; exit 1; }
case "$share$shares" in *[!0-9]* | "") die "usage: library-share.sh SHARE SHARES (got '$share' '$shares')" ;; esac
[ -n "$share" ] && [ -n "$shares" ] || die "usage: library-share.sh SHARE SHARES (got '$share' '$shares')"
[ "$share" -ge 1 ] && [ "$share" -le "$shares" ] || die "share $share is not one of 1 to $shares"
[ -r "$list" ] || die "cannot read the list of long tests: $list"

# The filter that selects the listed tests: (binary_id(=B) & test(=T)) | ...
# (a Windows checkout may give the list CRLF line ends).
long=""
while read -r binary test extra; do
  case "$binary" in "" | "#"*) continue ;; esac
  [ -n "$test" ] && [ -z "$extra" ] || die "$list: not a 'BINARY-ID TEST' line: $binary $test $extra"
  case "$binary$test" in *[!A-Za-z0-9_:-]*) die "$list: not a test binary and test path: $binary $test" ;; esac
  long="$long${long:+ | }(binary_id(=$binary) & test(=$test))"
done < <(tr -d '\r' < "$list")

# run COMMAND...: print the command, and run it unless DRY_RUN is set.
run() {
  echo "$*"
  [ -n "${DRY_RUN:-}" ] || eval "$*"
}
nextest="cargo nextest run --locked --no-fail-fast --no-tests=fail"

if [ "$shares" = 1 ] || [ -z "$long" ]; then
  run "$nextest -p openchuck-path --partition count:$share/$shares"
elif [ "$share" = 1 ]; then
  run "$nextest -p openchuck-path -E '($long)'"
else
  run "$nextest -p openchuck-path -E 'not ($long)' --partition count:$((share - 1))/$((shares - 1))"
fi
if [ "$share" = "$shares" ]; then
  run "cargo test --locked --doc -p openchuck-path"
  for crate in openchuck-types openchuck-post openchuck-gcode; do
    run "$nextest -p $crate"
    run "cargo test --locked --doc -p $crate"
  done
fi
