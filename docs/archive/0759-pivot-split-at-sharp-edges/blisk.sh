#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# blisk.sh NAME BIN on|off : regenerate (G-code) and simulate the blisk case.
S=${WORK:-$PWD}   # holds runs/blisk (the project), bins/ (worker) and out/
NAME=$1; BIN=$2; MODE=$3
FLAG=""; [ "$MODE" = on ] && FLAG=--thorough-gouge-check
D=$S/out/$NAME-$MODE
rm -rf $D; mkdir -p $D
cp -r $S/runs/blisk $D/project
cp $S/bins/openchuck-step-worker "$(dirname $BIN)/" 2>/dev/null
start=$(date +%s.%N)
$BIN --threads 4 regenerate $D/project --post linuxcnc --tool-numbers keep --out $D/gcode \
  --acknowledge-partial-path --acknowledge-collision-warnings $FLAG > $D/regenerate.log 2>&1
echo "regenerate rc=$? $(echo "$(date +%s.%N) - $start" | bc) s lines=$(cat $D/gcode/*.ngc 2>/dev/null | wc -l)" > $D/summary.txt
start=$(date +%s.%N)
$BIN --threads 4 simulate $D/project --cell 0.05 $FLAG > $D/simulate.log 2>&1
echo "simulate rc=$? $(echo "$(date +%s.%N) - $start" | bc) s" >> $D/summary.txt
cat $D/summary.txt
