#!/bin/sh
# SPDX-License-Identifier: AGPL-3.0-or-later
# Makes the five measured projects (issue #1215) with the command-line tool
# built at the commit before the fix, so both builds can open them:
#   sh make-projects.sh REPO CLI OUT
# REPO is a checkout (for the models and the Z1 tool library), CLI the
# openchuck-cli program, OUT a new folder. The STEP parts need
# OPENCHUCK_STEP_WORKER set to a worker built with the kernel.
# Each project: the part centred on the rotary axis, the Makera Z1, a hardwood
# cylinder held at its start, the Z1's 3.175 mm flat end mill (104) and ball
# end mill (204), and three operations: rotary roughing (stepdown 1, stepover
# 2.2225, 0.3 mm left), then axial finishing and helical finishing with the
# ball, both with Links between passes set to Stay low where clear.
set -eu
repo=$1 cli=$2 out=$3
lib=$repo/crates/openchuck-project/defaults/z1
mkdir -p "$out"
schema=$(sed -n 's/^pub const SCHEMA: i64 = \([0-9]*\);/\1/p' "$repo/crates/openchuck-project/src/file.rs")

operation() { # project number order name strategy tool parameters
    cat > "$1/operations/0000000$2-0000-4000-8000-000000000000.toml" <<END
schema = $schema
id = "0000000$2-0000-4000-8000-000000000000"
order = "$3"
name = "$4"
setup = "$(grep -h '^id' "$1"/setups/*.toml | cut -d'"' -f2)"
strategy = "$5"
tool = "c0de0001-0000-4000-8000-000000000$6"
selections = []

[parameters]
$7
END
}

project() { # name model stock held
    p=$out/$1
    "$cli" new "$p" --name "$1" > /dev/null
    "$cli" import "$p" "$2" > /dev/null
    model=models/$(ls "$p/models")
    "$cli" transform "$p" "$model" centre > /dev/null
    "$cli" machine "$p" makera-z1 > /dev/null
    "$cli" setup "$p" --new "Setup 1" --part "$model" --stock "$3" --held-start "$4" \
        --material Hardwood > /dev/null
    "$cli" tool "$p" "Z1 O-flute 3.175x25" --add --library "$lib" --number 104 > /dev/null
    "$cli" tool "$p" "Z1 ball 3.175x22" --add --library "$lib" --number 204 > /dev/null
    mkdir -p "$p/operations"
    operation "$p" 1 V Rough rotary_roughing 104 'stepdown = 1.0
stepover = 2.2225
stock_to_leave = 0.3'
    operation "$p" 2 W "Axial finish" axial_finishing 204 'link_height = "low"'
    operation "$p" 3 X "Helical finish" helical_finishing 204 'link_height = "low"'
}

project baluster-stl "$repo/testdata/examples/baluster/baluster.stl" cylinder=24,63,-1 8
project blisk-stl "$repo/testdata/stl/blisk.stl" cylinder=42,60,-9 8
project crankshaft-stl "$repo/testdata/stl/crankshaft.stl" cylinder=38,46,-4 6
project crankshaft-step "$repo/testdata/step/valid/crankshaft.step" cylinder=38,46,-4 6
project blisk-step "$repo/testdata/step/valid/blisk.step" cylinder=42,60,-9 8
