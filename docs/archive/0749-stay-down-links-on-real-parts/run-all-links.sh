#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# The supplementary runs (issue #1215): every link in reach is tried (no stop
# after four declined in a row), once at each build; then the amended check
# again, printing for each link declined for its stock how far the highest
# fine reading stands above the ends (the `excess` lines).
#   sh run-all-links.sh BEFORE AFTER PROJECTS...
set -eu
before=$1 after=$2
shift 2
export OPENCHUCK_LINK_PATIENCE=1000000
for p in "$@"; do
    "$before" before-all "$p" >> results-all-links.tsv
    "$after" after-all "$p" >> results-all-links.tsv
    OPENCHUCK_LINK_DETAIL=1 "$after" after-all-detail "$p" 2> "excess-$(basename "$p").txt" > /dev/null
done
