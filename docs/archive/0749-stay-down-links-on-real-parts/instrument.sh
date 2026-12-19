#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Adds the measurement counters to a scratch checkout (issue #1215):
#   sh instrument.sh CHECKOUT
# It wraps `stay_down_link` of crates/openchuck-path/src/assemble.rs and adds
# the example `link_measure` to openchuck-app. Nothing it changes alters a
# toolpath. Never applied to a branch that is merged.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
cd "$1"
f=crates/openchuck-path/src/assemble.rs
grep -q stay_down_link_measured "$f" && { echo "already instrumented"; exit 0; }
n=$(grep -n '^fn stay_down_link($' "$f" | cut -d: -f1)
[ -n "$n" ] || { echo "stay_down_link not found"; exit 1; }
{ head -n $((n - 1)) "$f"; cat "$here/wrapper.rs"; echo 'fn stay_down_link_measured('; tail -n +$((n + 1)) "$f"; } > "$f.new"
mv "$f.new" "$f"
awk -f "$here/reasons.awk" "$f" > "$f.new"
mv "$f.new" "$f"
cp "$here/link_stats.rs" crates/openchuck-path/src/link_stats.rs
sed -i 's/^pub mod adaptive;$/pub mod adaptive;\n#[allow(missing_docs, clippy::all, clippy::pedantic)]\npub mod link_stats;/' crates/openchuck-path/src/lib.rs
cp "$here/link_measure.rs" crates/openchuck-app/examples/link_measure.rs
