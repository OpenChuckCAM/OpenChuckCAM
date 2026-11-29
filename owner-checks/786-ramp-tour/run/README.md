# Command-line output behind the #786 pack

Made on 29 Nov 2026 with a release build of `main` at `80e87962` (0.79.0), with the STEP reader, Linux x86_64.

## Ramp against Plunge, one operation at a time

Each case is a copy of one of the pack's projects, holding only that operation, run twice: with **Entry** set to Ramp (`entry = "ramp"`) and with Plunge (`entry = "plunge"`). Nothing else changes between the two runs. The two STEP finishing cases on the crankshaft and the blisk start from the setup's whole stock, as decision 0695's survey did, so the figures compare with the record's.

```sh
openchuck-cli regenerate <case>-<entry> --post linuxcnc --tool-numbers keep --grouping operation --acknowledge-collision-warnings --out <case>-<entry>-out
openchuck-cli simulate <case>-<entry>
```

Files: `<case>-ramp.regen.txt`, `<case>-plunge.regen.txt`, `<case>-ramp.sim.txt` and `<case>-plunge.sim.txt`.

| Case | Project, operation |
| --- | --- |
| `baluster-rough` | `project-baluster`, 1 Rough (rotary roughing) |
| `blisk-faceflow-floor` | `project-blisk`, Face flow, hub floor (face 20) |
| `blisk-pencil` | `project-blisk`, Pencil, whole part |
| `blisk-sim-wall` | `project-blisk`, Simultaneous, blade wall (face 19) |
| `blisk-sim-floor` | `project-blisk`, Simultaneous, hub floor (face 20) |
| `blisk-swarf-wall` | `project-blisk`, Swarf, blade wall (face 19) |
| `crank-sim-spiral` | `project-crankshaft`, Simultaneous, spiral |
| `crank-helical-spiral` | helical finishing, spiral, ball T204, Ramp with both options on. It is not in the tour project: its ramped program has 2.68 million moves. The operation file was `0c0c0786-0000-4000-8000-000000000402.toml`, as the other operations, with `strategy = "helical_finishing"` |

The `crank-helical-spiral` runs end with "regen exit 1": the path is partial (adaptive spacing, 588 places, the same with Ramp and with Plunge), and the runs did not pass `--acknowledge-partial-path`, so no file was written. `simulate` ran on both.

## The tour projects as given

`tour-blisk.sim.txt` and `tour-crank.sim.txt` are `openchuck-cli simulate` on copies of `project-blisk` and `project-crankshaft`: every operation in order, roughing first.

Nothing here shows that any program is safe to run.
