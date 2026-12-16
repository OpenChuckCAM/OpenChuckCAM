#!/usr/bin/env bash
# SPDX-License-Identifier: AGPL-3.0-or-later
#
# Checks tools/ci/library-share.sh without building anything (decision 0766): with DRY_RUN=1 the
# script prints the commands of a share, and for every share count the shares together must run
# every test of every library crate exactly once: the long tests in share 1, the rest of
# openchuck-path dealt over the other shares by a filter that is the exact opposite of the long
# tests' filter, and the other three crates and every doc test in the last share. It also checks
# that each listed long test exists under its binary and module path (read from the sources), so
# a renamed or moved test cannot stay on the list unnoticed.
# Usage: tools/ci/library-share.test.sh   (needs bash and grep)
set -uo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
fail=0
ok() { echo "ok   $1"; }
bad() { echo "FAIL $1"; fail=1; }
# plan SHARE SHARES [LIST]: the commands of one share.
plan() { DRY_RUN=1 LONG_TESTS="${3:-$here/library-long-tests.txt}" bash "$here/library-share.sh" "$1" "$2"; }
# count PATTERN FILE: the lines of FILE that match.
count() { grep -c -E -- "$1" "$2" || true; }

# located BINARY TEST: the line names a test where nextest would list it, read from the sources
# (nothing is built here). `openchuck-path::integration MODULE::FN` is a function of
# tests/MODULE.rs, a module of tests/integration.rs. `openchuck-path M1::...::FN` is a function
# of the unit tests: of the file of the longest module path that has one (src/M1/M2.rs or
# src/M1/M2/mod.rs), the modules after it being written inside that file. Any other binary is
# refused, because this check cannot tell where its tests are.
crate="$root/crates/openchuck-path"
has_fn() { grep -q -E "^[[:space:]]*(pub(\([a-z]+\))? )?fn $1\(" "$2"; }
located() {
  local binary=$1 test=$2 fn=${2##*::} mods dir file inner m
  [ "$fn" != "$test" ] || return 1
  mods=${test%::*}
  case "$binary" in
    openchuck-path::integration)
      case "$mods" in *::*) return 1 ;; esac
      grep -q -E "^[[:space:]]*mod $mods;" "$crate/tests/integration.rs" && [ -f "$crate/tests/$mods.rs" ] && has_fn "$fn" "$crate/tests/$mods.rs" ;;
    openchuck-path)
      # Walk down the module path while a file exists; the rest must be inline modules there.
      dir="$crate/src" file="$crate/src/lib.rs" inner=$mods
      while [ -n "$inner" ]; do
        m=${inner%%::*}
        if [ -f "$dir/$m.rs" ]; then file="$dir/$m.rs"; elif [ -f "$dir/$m/mod.rs" ]; then file="$dir/$m/mod.rs"; else break; fi
        dir="$dir/$m"
        case "$inner" in *::*) inner=${inner#*::} ;; *) inner="" ;; esac
      done
      for m in ${inner//::/ }; do grep -q -E "^[[:space:]]*(pub(\([a-z]+\))? )?mod $m( |\{|$)" "$file" || return 1; done
      has_fn "$fn" "$file" ;;
    *) return 1 ;;
  esac
}

# The list: `BINARY-ID TEST` lines, each once, each a test that exists in openchuck-path under
# that binary and module path, so a renamed or misplaced test cannot stay on the list unnoticed.
list="$here/library-long-tests.txt"
entries=$(grep -v -E '^[[:space:]]*(#|$)' "$list")
n_long=$(printf '%s' "$entries" | grep -c . || true)
[ -z "$(printf '%s\n' "$entries" | sort | uniq -d)" ] && ok "no long test is listed twice" || bad "a long test is listed twice"
while read -r binary test extra; do
  [ -n "$binary" ] || continue
  if [ -n "$extra" ] || [ -z "$test" ]; then bad "not a BINARY-ID TEST line: $binary $test $extra"; continue; fi
  if located "$binary" "$test"; then
    ok "listed test exists: $binary $test"
  else
    bad "listed test not found under that binary and module in crates/openchuck-path (renamed, moved or removed?): $binary $test"
  fi
done <<<"$entries"
# The check itself: the right place passes, a wrong binary, module or name does not.
long_fn=req_nfr_06_req_gc_07_roughing_adaptive_spacing_is_identical_at_1_2_and_n_threads
unit_fn=req_nfr_06_the_same_work_gives_the_same_passes
located openchuck-path::integration "adaptive::$long_fn" && ok "finds an integration test in its module" || bad "an integration test in its module is not found"
located openchuck-path "adaptive::tests::$unit_fn" && ok "finds a unit test in its module" || bad "a unit test in its module is not found"
for wrong in "openchuck-path adaptive::$long_fn" "openchuck-path::integration walls::$long_fn" "openchuck-path::integration adaptive::tests::$long_fn" \
  "openchuck-path::integration nosuch::$long_fn" "openchuck-path::integration adaptive::${long_fn}_x" "openchuck-path::integration $long_fn" \
  "openchuck-path::other adaptive::$long_fn" "openchuck-path walls::tests::$unit_fn" "openchuck-path adaptive::other::$unit_fn" \
  "openchuck-path::integration adaptive::$unit_fn"; do
  # shellcheck disable=SC2086
  if located $wrong; then bad "accepted a test in the wrong place: $wrong"; else ok "refuses a test in the wrong place: ${wrong:0:70}"; fi
done

# check_layout NAME LIST LONG-COUNT: shares 1..N of every N from 1 to 5.
check_layout() {
  local name=$1 use=$2 long=$3 n k all want_parts got before
  for n in 1 2 3 4 5; do
    all="$work/all"; : > "$all"
    before=$fail fail=0
    for k in $(seq 1 "$n"); do
      plan "$k" "$n" "$use" > "$work/share" || { bad "$name: share $k of $n failed"; continue; }
      [ "$(count '^cargo nextest run .* -p openchuck-path( |$)' "$work/share")" -ge 1 ] \
        || bad "$name: share $k of $n runs no openchuck-path test"
      cat "$work/share" >> "$all"
      cp "$work/share" "$work/share-$k"
    done
    # openchuck-path: one run of the long tests (if any, and more than one share), and the rest
    # in parts 1..P of P, each once, behind the opposite filter.
    if [ "$n" = 1 ] || [ "$long" = 0 ]; then
      want_parts=$n
      [ "$(count 'openchuck-path .*-E ' "$all")" = 0 ] || bad "$name, $n shares: a filter where every test is dealt by count"
    else
      want_parts=$((n - 1))
      [ "$(count "^cargo nextest run .* -p openchuck-path -E '\(.*\)'\$" "$all")" = 1 ] || bad "$name, $n shares: the long tests do not run exactly once"
      [ "$(count 'partition' "$work/share-1")" = 0 ] || bad "$name, $n shares: share 1 also takes a part of the rest"
      got=$(sed -n "s/^cargo nextest run .* -p openchuck-path -E '\((.*)\)'\$/\1/p" "$all")
      [ "$(sed -n "s/^cargo nextest run .* -p openchuck-path -E 'not \((.*)\)' --partition count:1\/.*/\1/p" "$all")" = "$got" ] \
        || bad "$name, $n shares: the rest is not the exact opposite of the long tests"
      [ "$(printf '%s\n' "$got" | grep -o 'test(=' | wc -l)" = "$long" ] || bad "$name, $n shares: the filter does not name $long tests"
    fi
    for k in $(seq 1 "$want_parts"); do
      [ "$(count "^cargo nextest run .* -p openchuck-path .*--partition count:$k/$want_parts\$" "$all")" = 1 ] \
        || bad "$name, $n shares: part $k of $want_parts of openchuck-path does not run exactly once"
    done
    [ "$(count '^cargo nextest run .* -p openchuck-path .*--partition ' "$all")" = "$want_parts" ] \
      || bad "$name, $n shares: more parts than $want_parts"
    # The other crates and every doc test: once, in the last share.
    for crate in openchuck-types openchuck-post openchuck-gcode; do
      [ "$(count "^cargo nextest run .* -p $crate\$" "$all")" = 1 ] || bad "$name, $n shares: $crate tests do not run exactly once"
    done
    for crate in openchuck-path openchuck-types openchuck-post openchuck-gcode; do
      [ "$(count "^cargo test --locked --doc -p $crate\$" "$all")" = 1 ] || bad "$name, $n shares: $crate doc tests do not run exactly once"
      [ "$(count "^cargo test --locked --doc -p $crate\$" "$work/share-$n")" = 1 ] || bad "$name, $n shares: $crate doc tests are not in the last share"
    done
    [ "$(count 'no-tests=fail' "$all")" = "$(count '^cargo nextest run' "$all")" ] || bad "$name, $n shares: a run may pass with no test"
    [ "$fail" = 0 ] && ok "$name: $n share(s) run every crate's tests and doc tests exactly once"
    [ "$before" = 0 ] || fail=1
  done
}
check_layout "the committed list" "$list" "$n_long"
printf '# none\n' > "$work/empty.txt"
check_layout "an empty list" "$work/empty.txt" 0
printf 'openchuck-path::integration a::one\nopenchuck-path b::tests::two\n' > "$work/two.txt"
check_layout "a list of two binaries" "$work/two.txt" 2
plan 2 3 "$work/two.txt" > "$work/share"
grep -q -F -- "-E 'not ((binary_id(=openchuck-path::integration) & test(=a::one)) | (binary_id(=openchuck-path) & test(=b::tests::two)))' --partition count:1/2" "$work/share" \
  && ok "the filter names each test with its binary" || bad "the filter of a list of two binaries"

# Bad arguments and a bad list stop the share instead of running part of it.
for args in "0 2" "3 2" "x 2" "1 0" "1" ""; do
  # shellcheck disable=SC2086
  if DRY_RUN=1 bash "$here/library-share.sh" $args > /dev/null 2>&1; then bad "accepted the arguments '$args'"; else ok "refuses the arguments '$args'"; fi
done
printf 'openchuck-path::integration\n' > "$work/short.txt"
if plan 1 2 "$work/short.txt" > /dev/null 2>&1; then bad "accepted a line with no test name"; else ok "refuses a list line with no test name"; fi
printf "openchuck-path::integration a::b')\n" > "$work/quote.txt"
if plan 1 2 "$work/quote.txt" > /dev/null 2>&1; then bad "accepted a test name with a quote"; else ok "refuses a test name that is not a test path"; fi
if plan 1 2 "$work/missing.txt" > /dev/null 2>&1; then bad "accepted a missing list"; else ok "refuses a missing list"; fi
exit $fail
