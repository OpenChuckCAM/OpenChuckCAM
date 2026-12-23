# SPDX-License-Identifier: AGPL-3.0-or-later
set -eu
repo=$1 cli=$2 out=$3
lib=$repo/crates/openchuck-project/defaults/z1
mkdir -p "$out"
schema=$(sed -n 's/^pub const SCHEMA: i64 = \([0-9]*\);/\1/p' "$repo/crates/openchuck-project/src/file.rs")
operation() { cat > "$1/operations/0000000$2-0000-4000-8000-000000000000.toml" <<END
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
new='allow_single_point_plunge = true
ramp_steeper_near_axis = true
limit_tool_load = true'
project() { # name model stock held
 for v in axial helical simul; do for e in plunge ramp; do
    p=$out/$1-$v-$e
    "$cli" new "$p" --name "$1" > /dev/null
    "$cli" import "$p" "$2" > /dev/null
    model=models/$(ls "$p/models")
    "$cli" transform "$p" "$model" centre > /dev/null
    "$cli" machine "$p" makera-z1 > /dev/null
    "$cli" setup "$p" --new "Setup 1" --part "$model" --stock "$3" --held-start "$4" --material Hardwood > /dev/null
    "$cli" tool "$p" "Z1 O-flute 3.175x25" --add --library "$lib" --number 104 > /dev/null
    "$cli" tool "$p" "Z1 ball 3.175x22" --add --library "$lib" --number 204 > /dev/null
    mkdir -p "$p/operations"
    operation "$p" 1 V Rough rotary_roughing 104 "stepdown = 1.0
stepover = 2.2225
stock_to_leave = 0.3
entry = \"$e\"
$new"
    case $v in
    axial) operation "$p" 2 W Axial axial_finishing 204 "link_height = \"low\"
entry = \"$e\"
$new";;
    helical) operation "$p" 2 W Helical helical_finishing 204 "link_height = \"low\"
pass_order = \"by_region\"
ring_step = \"blended\"
finish_to_a_point = true
exact_contact = true
entry = \"$e\"
$new";;
    simul) operation "$p" 2 W Simultaneous simultaneous_finishing 204 "link_height = \"low\"
pass_order = \"by_region\"
finish_to_a_point = true
entry = \"$e\"
$new";;
    esac
 done; done
}
project baluster "$repo/testdata/examples/baluster/baluster.stl" cylinder=24,63,-1 8
project blisk "$repo/testdata/stl/blisk.stl" cylinder=42,60,-9 8
project crankshaft "$repo/testdata/stl/crankshaft.stl" cylinder=38,46,-4 6
project blisk-step "$repo/testdata/step/valid/blisk.step" cylinder=42,60,-9 8
project crankshaft-step "$repo/testdata/step/valid/crankshaft.step" cylinder=38,46,-4 6
