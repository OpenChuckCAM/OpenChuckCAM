#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# The runs (issue #1215): each project at both builds, twice each, one after
# the other, on an otherwise idle machine.
#   sh run.sh BEFORE AFTER PROJECTS...
# BEFORE and AFTER are the `link_measure` programs built from the two
# instrumented checkouts (cargo build --release -p openchuck-app --example
# link_measure); PROJECTS the folders `make-projects.sh` wrote. Appends to
# results.tsv. The STEP parts need OPENCHUCK_STEP_WORKER.
set -eu
before=$1 after=$2
shift 2
for p in "$@"; do
    for run in 1 2; do
        "$before" "before-$run" "$p" >> results.tsv
        "$after" "after-$run" "$p" >> results.tsv
    done
done
