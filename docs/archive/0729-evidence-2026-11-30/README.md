# Lane SIMUL-EDGE: evidence of plan step 2 and the exit item 2 measurement (30 Nov 2026)

Raw evidence for [decision 0729](../../decisions/0729-continuous-seed-and-whole-tool-clearance.md) (named SIMUL-EDGE-1 on its branch until release; the record is in pull request #926) and plan step 2 (pull request #1088). It was first kept on the branch `claude/lane-simul-edge-evidence-2026-11-30` (`c558d6f5`), so that it was not lost with the lane's container (the coordinator's instruction of 30 Nov 2026), and folded into #926 on 1 Dec 2026. The record's *Verification (plan step 2: O2 and O3)* cites it. Nothing here is built or run by the workspace.

All runs used the lane's container: 4 threads, Intel Xeon at 2.30 GHz, release build, the public part `testdata/step/valid/blisk.step` (form d: STEP, exact contacts where the strategy takes them), and a 3 mm flat end mill at the scratch operation's defaults (tolerance 0.01 mm). Each patch applies to step 2's commit `89c040ee` (branch `claude/lane-simul-edge-step2-placement`) and was never committed there.

## Files

| File | What it is | Produced by |
| --- | --- | --- |
| `step2-verification.md` | The draft of plan step 2's Verification as written on 30 Nov 2026: the tests, whole-job times, Simulate, the checker at every kept move (exit item 2), the replay, and coverage. The record's *Verification (plan step 2: O2 and O3)* carries it, brought up to date. | Written by the lane; figures from the runs below and from the timing runs listed in it |
| `exit2-harness.patch` | Adds the scratch operations `sim_flat` (check off) and `sim_flat_on` (check on) to the `step_accuracy` example, so its M2 measure (decision 0211) runs on the application's path. | — |
| `exit2.txt` | Output of `step_accuracy --only m2 --ops sim_flat,sim_flat_on --parts blisk --forms d --threads all` with that patch: off 1,158,020 stations, deepest cut 0.0898 mm (proven at most 0.0903); on 1,165,820 stations, deepest 0.0107 mm (proven at most 0.0110); 0.0001 mm at the poses in both. | `89c040ee` with `exit2-harness.patch` |
| `exit2-raw.txt` | The same measure, check on only, rerun with every station written to a table (see *Not kept*): 1,168,596 stations, the same deepest figures. The station count differs from `exit2.txt`'s because this run's scratch harness also wrote the table; the cause was not traced. | `89c040ee` with `exit2-harness.patch` and the table writer |
| `deep_stations.txt` | The 15 stations that table shows the checker cannot prove within 0.01 mm: station number, point of the move (q1 or q2), position, tool axis, and the checker's interval. | Filtered from the raw table |
| `scratch-measure-c.patch` | A scratch test that asks the tier B gap query at those stations (list in `DEEP`). It asks **without** the check's acceptance, so it counts the points beside convex edges that the convex-neighbour rule leaves out. Its result (10 of 15 deeper) was the first reading the record's Verification corrects; it is kept to show that mistake, not as a result. | `89c040ee` with the patch |
| `walltrace.patch` | Logs each move the assembler merges at walls (`OC_WALLTRACE`), to rule out that path for the 15 moves. None of the 10,670 merges logged was within 0.05 mm of them. | `89c040ee` with the patch |
| `movetrace.patch`, `movetrace2.patch` | Log each move the Thorough gouge check keeps, with its verdict, depth and splits left (`OC_MOVETRACE`); the second adds the tool axis. All 15 moves were kept by `refine_from` with the verdict proven, none at its split limit. | `89c040ee` with the patch |
| `deep_moves.txt`, `deep_moves_ax.txt` | The 15 moves matched from the move trace: their end poses, and (second file) with the tool axis. | Matched from the trace output |
| `scratch-replay.patch` | A scratch unit test that replays the 15 moves through the move check on the placed part (`REPLAY` names the folder holding `blisk_placed.json`, the placed part saved by the run), asking at each move's worst pose both without (`pose plain`) and with (`pose accept`) the check's acceptance. | `89c040ee` with the patch |
| `replay.txt` | Its output. With the acceptance, 11 of the 15 worst poses are proven within the tolerance (lower bounds −0.0064 to −0.0098 mm), 4 are undecided (lower bounds −0.0102 to −0.0117 mm, intervals reaching above zero), and none is shown deeper. | `89c040ee` with the patch |

## Not kept

- **The raw M2 table**, `m2-d-sim_flat_on.tsv`, 171 MB, 1,168,605 lines (a header and one row a station of `exit2-raw.txt`'s run, at `89c040ee`): the station, point of the move, position, tool axis and the checker's interval at each. Its findings are `deep_stations.txt` (every station not proven within 0.01 mm) and the summary rows in `exit2-raw.txt`. It can be made again with `exit2-harness.patch` and a writer of the M2 rows.
- **The trace logs**: the move trace's 30 MB and the wall trace's 1 MB of standard error. What they showed is in `deep_moves*.txt` and in the rows above.
- **`blisk_placed.json`** (1.3 MB), the placed part the replay reads. The line that wrote it was a one-off edit and is not kept; `scratch-measure-c.patch` shows how the same placed part is made (`transform_brep` with `brep_placement`), and serialising that gives the file again.

Refs #914, #710.
