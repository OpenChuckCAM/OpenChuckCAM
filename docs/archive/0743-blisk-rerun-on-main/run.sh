#!/bin/bash
# SPDX-License-Identifier: AGPL-3.0-or-later
# The reruns of 17 Dec 2026 (decisions 0743 and 0744, Verification). Run from the repository root
# after `cargo build --release --locked -p openchuck-import --features kernel --bins` and
# `cargo build --release --locked -p openchuck-cli` (the worker lands beside the CLI).
set -u
W=${WORK:-/tmp/rerun}; BIN=$PWD/target/release/openchuck-cli
ACK="--post linuxcnc --tool-numbers keep --acknowledge-partial-path --acknowledge-collision-warnings"
rm -rf "$W"; mkdir -p "$W"
# Issue #917 and the owner's release condition: blisk-start with one Simultaneous finishing
# operation (3 mm ball, defaults, saved without the Thorough gouge check; `on` adds the flag).
cp -r testdata/examples/blisk-start/blisk-project "$W/blisk"; mkdir -p "$W/blisk/operations"
sed 's/^schema = 27/schema = 31/' docs/archive/0729-se2-handover/cases/step_ball/operations/*.toml \
  > "$W/blisk/operations/c0ffee00-0000-4000-8000-000000000003.toml"
for mode in on off; do
  flag=""; [ "$mode" = on ] && flag=--thorough-gouge-check
  cp -r "$W/blisk" "$W/blisk-$mode"
  $BIN --threads 4 regenerate "$W/blisk-$mode" $ACK --out "$W/blisk-$mode-gcode" $flag > "$W/blisk-$mode-regenerate.log" 2>&1
  $BIN --threads 4 simulate "$W/blisk-$mode" --cell 0.05 $flag > "$W/blisk-$mode-simulate.log" 2>&1
done
# Issue #862's steps: the face_flow project on face 15, then face 0, at a stepover of 1.0 mm.
for f in 15 0; do
  cp -r testdata/projects/face_flow "$W/ff$f"
  sed -i "s/^faces = \[8\]/faces = [$f]/" "$W/ff$f"/selections/*.toml
  sed -i 's/^stepover = 1.5/stepover = 1.0/' "$W/ff$f"/operations/*.toml
  $BIN --threads 4 regenerate "$W/ff$f" $ACK --out "$W/ff$f-gcode" > "$W/ff$f-regenerate.log" 2>&1
  $BIN --threads 4 simulate "$W/ff$f" --cell 0.05 > "$W/ff$f-simulate.log" 2>&1
done
