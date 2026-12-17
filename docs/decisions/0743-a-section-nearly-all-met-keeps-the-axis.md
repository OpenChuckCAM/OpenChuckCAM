# 0743: A station whose rays nearly all meet the part keeps the rotary axis (OP-26, OP-05, NFR-06, GC-07, NFR-12; issue #917; lane PATH-QUALITY)

- **Status:** Accepted by the project owner on 1 Dec 2026, relayed by the coordinator (decision 0049), as written. It was proposed by lane PATH-QUALITY on 28 Nov 2026. It records the owner's answer on issue #917 (OI-2234), "A with investigation of B", and the answers of 28 Nov 2026 to keep A as a guard after the importer fix (decision 0742, option B's F1), relayed by the coordinator (decision 0049).
- **Date:** 28 Nov 2026.
- **Issue:** #917 (STEP blisk: spurious off-axis zones in 0.05 mm strips).
- **Requirements:** OP-26 (off-axis sections), OP-05 (simultaneous finishing), NFR-06 and GC-07 (determinism), NFR-12.
- **Amends:** accepted [decision 0363](0363-simultaneous-finishing-off-axis-sections-walls-and-held-ends.md) item 3 ("A station where some [rays] meet the part and some do not has a section that does not surround the axis").
- **Open items:** OI-2303 (the simulation check of the owner's condition, before release) closed on 8 Dec 2026 (see Verification); OI-2331 (the default move check and sharp tips) closed by [decision 0752](0752-thorough-check-by-separation-on-by-default.md); OI-2339 (issue #1213: the areas left uncut with the Thorough gouge check, and the tips with it off) closed on 17 Dec 2026, by [decision 0759](0759-split-a-move-with-no-middle-at-a-pivot.md) and the rerun in Verification. OI-1431 (a section in separate pieces driven round its box middle) is unchanged.

Numbering: decision 0743, provisional (it was provisionally 0713, which main took; the coordinator gives the number at the release push). No project schema number is needed.

## Context

Simultaneous finishing finds where the part's section does not surround the rotary axis by casting 360 rays towards the axis at stations 0.1 mm apart (decision 0363 item 3). One ray in 360 that missed made a station off-axis, and the station was then driven round its box middle.

On the STEP blisk, a few rays at a station grazed the edge between two faces and missed: five at one station, one a blade, 72° apart. The station was taken off the axis, round a box middle 1.1 to 1.5 mm away (a five-blade section's box is not centred on the axis). The consequences:
- simultaneous finishing's spiral was split into pieces, with extra retracts;
- about 120 lines in each 0.05 mm strip went round the false centre;
- a note said the section does not surround the axis.

The STL blisk had none of this. The rays a hair to either side met the part.

The importer fix of decision 0742 narrows the cases but does not remove them. On the blisk, partial misses at 2 stations became 1 (5 rays, one a blade), and a retry 0.01° to either side met the part on all 5.

## Decision

1. **A ray that misses is tried again 0.01° either side** (`section::RETRY_ANGLE`) before it counts as a miss. That costs nothing where every ray meets the part, and three casts a missed ray where the section is off the axis.
2. **A station is off the axis only where more than 2% of its rays still miss** (`section::MOST_MISSED`, the owner's 98%). Otherwise it keeps the axis. A section that does not surround the axis misses far more: a pin beside the axis, most of a turn.
3. Everything else in decision 0363 item 3 is unchanged: the stations, the centre rounds and the snap to the axis.

## Alternatives and risks

- **A span rule** (the misses must cover a real angle) was the other half of the owner's option A. The 98% rule covers it: an off-axis feature large enough to matter misses far more than 7° of rays.
- **Risk:** a real feature off the axis that blocks no more than 2% of the rays (about 7°) at a station is now driven round the axis. The drive's own rays still meet the surface there.
- **Risk, the owner's condition:** removing the false strips once exposed a 2.0 mm overcut in the simulation at the shoulder rim. That came from decision 0695's weak move check (lane SIMUL-EDGE), which the strips hid. Before this change is released, a simulation of the blisk's simultaneous finish must show that the overcut does not return. That needs SIMUL-EDGE's rebuilt move check on `main`; see Verification.

## Verification

Tests were written first, each seen failing on the old code:
- `openchuck-path`, `section::tests` (unit), on a synthetic pentagon prism centred on the axis (its box middle 1.34 mm off it, as the blisk's):
  - `req_op_26_req_nfr_06_an_isolated_ray_that_grazes_an_edge_keeps_the_axis`: five rays 72° apart that miss keep the axis. Before, the station was taken 1.34 mm off it.
  - `req_op_26_a_section_nearly_all_met_keeps_the_axis`: a 3° gap that the retry cannot cross keeps the axis, and a 9° gap is still off it. The 3° case failed before.
  - `req_op_26_an_off_axis_section_is_still_found`: a pin off the axis keeps its own centre, unchanged.
- `openchuck-app` (kernel tests), `step_strategies::req_op_26_req_op_05_simultaneous_finishing_on_the_step_blisk_keeps_the_axis`: simultaneous finishing on the public STEP blisk, held either side of ten stations round X 48, on the whole part's station grid (10 s).
  - Before: "the part's section does not surround the rotary axis at X 47.973 to 48.023".
  - Now: no such note.

Still to do before release (OI-2303): the simulation check of the owner's condition above. Run on 3 Dec 2026 with SIMUL-EDGE's move check on `main` (#1057, #1088), the blisk-start project with one Simultaneous finishing operation (3 mm ball, defaults), `openchuck-cli simulate`, each tree with its own STEP worker:
- The shoulder-rim overcut does not return, on `main` or on this change, with either move check.
- With the Thorough gouge check, `main` and this change are identical: deepest overcut 0.051 mm, nothing flagged.
- With the default move check, the blade tips are cut deeper than on `main`: at a 0.1 mm cell 0.147 mm (106 samples beyond one cell) against 0.094 mm (none); at a 0.05 mm cell 0.152 mm (4,411 samples) against 0.094 mm (351). Both halves add to it (the importer's trims alone: 0.126 mm, 35 samples; the zone finder alone: 0.108 mm, 4 samples, at 0.1 mm). `main` itself already cuts the tips with the default check.
- The owner held this change until the default move check handles sharp tips (Q-OI2303 A, 3 Dec 2026, relayed by the coordinator): OI-2331, proposed for lane SIMUL-EDGE. OI-2303 stays open until then.

Rerun on 8 Dec 2026, after decision 0752 (the Thorough gouge check proves each move by separation and is on for new simultaneous operations; #1172) closed OI-2331. Same project and operation (`testdata/examples/blisk-start`, one Simultaneous finishing operation, 3 mm ball, defaults), `openchuck-cli simulate --cell 0.05`, release builds, each tree with its own STEP worker; `main` ece8717 against this change merged onto it (with decision 0744's face-flow change, #862). The default setting of a new operation is the check on; an operation saved without the setting keeps it off.

| Run | Deepest overcut | Samples beyond one cell | Areas left uncut | Moves | Simulation time |
| --- | --- | --- | --- | --- | --- |
| `main`, check on | 0.0294 mm | none | 6 | 101,127 | 817 s |
| this change, check on | 0.0291 mm | none | 34 | 101,944 | 735 s |
| `main`, check off | 0.0937 mm | 351 | none listed | 97,128 | 690 s |
| this change, check off | 0.1517 mm | 4,411 | none listed | 97,860 | 565 s |

- With the default setting of a new operation, the owner's condition is met: no shoulder-rim overcut and no deeper tip cut (0.029 mm on both trees, nothing beyond one cell).
- With the check off, the tips are cut deeper than on `main`, as on 3 Dec (0.152 mm against 0.094 mm; `main` is itself past one cell there).
- With the check on, this change leaves 34 areas uncut against 6 on `main`: about 9 mm² each, along the hub from X 20 to 41, each listed as "could not be shown to stay within the tolerance". The largest material left is about the same (2.68 mm against 2.68 mm).
- The owner released the change on these results (8 Dec 2026, relayed by the coordinator, decision 0049), and asked for the two differences to be investigated in 2027.1: OI-2339, issue #1213. OI-2303 is closed.

Rerun on `main` 3e5a03d on 17 Dec 2026, after this change (#1214), [decision 0759](0759-split-a-move-with-no-middle-at-a-pivot.md) (#1243) and the later simultaneous finishing and STEP contact changes (#1280, #1281) had merged. Same project and operation, `openchuck-cli regenerate` (LinuxCNC post) then `simulate --cell 0.05`, release build, 4 threads, 4-core container, the STEP worker beside the CLI. The run script and the summaries are in [`docs/archive/0743-blisk-rerun-on-main/`](../archive/0743-blisk-rerun-on-main/).

| Run | Deepest overcut | Samples beyond one cell | Areas left uncut | Hidden areas unreached | Moves | Simulation time |
| --- | --- | --- | --- | --- | --- | --- |
| check on | 0.0294 mm | none | 1 | 15 | 80,730 | 682 s |
| check off | 0.0294 mm | none | none listed | 15 | 79,701 | 362 s |

- **Issue #917 (the false off-axis strips):** no note that the part's section does not surround the rotary axis, with either setting (the issue's run listed four 0.05 mm strips, at X 41.17 to 66.01). The kernel test `step_strategies::req_op_26_req_op_05_simultaneous_finishing_on_the_step_blisk_keeps_the_axis` passes on this `main`.
- **The owner's release condition (the shoulder rim):** no shoulder-rim overcut and no deeper tip cut. The deepest overcut anywhere on the part is 0.0294 mm, at (67.960, 0.979, 16.109), within one cell, with the check on and with it off; the 2.0 mm overcut of 30 Nov would be far past it.
- **OI-2339 (issue #1213):** with the check on, 1 area is left uncut (34 on 8 Dec, 6 before #1107); with it off, the tips are cut 0.0294 mm deep (0.152 mm on 8 Dec). Both match decision 0759's run on `main` 1e30413, so OI-2339 is closed.
- **What stays:** the one area left uncut with the check on, at X 60.000 near A 9 (54.0 mm²), "could not be shown to stay within the tolerance ... no cut deeper than that was found"; it is on decision 0759's run too. The 15 hidden areas (the largest at X 21.1 to 24.1, about 12 mm² each) are listed as too narrow for the 3 mm ball or deeper than its flutes or shank allow, the same 15 as on decision 0759's run. The most material left is 2.59 mm at X 37.99, as before.

Not verified: no air or wood cut. Generated G-code remains the user's to verify before it is run on a machine (NFR-12).
