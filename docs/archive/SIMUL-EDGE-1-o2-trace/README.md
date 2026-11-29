# SIMUL-EDGE-1: the O2 placement trace (raw evidence)

This is the raw evidence for the O2 placement question (Q-O2) of decision record SIMUL-EDGE-1, in its Verification section. The project owner answered A on 29 Nov 2026 (relayed by the coordinator): with the Thorough gouge check on, a flat end or bull nose on a STEP part rests on the refined tessellation.

**What was run.** The case is lane SIMUL-EDGE's `step_flat`:
- the public blisk (`testdata/step/valid/blisk.step`), centred on the rotary axis and moved 10 mm, with the setup's part offset of 17.990234375 mm;
- a 3 mm flat end, with `--thorough-gouge-check`;
- 4 threads, on an idle machine;
- the first 3,000 checked moves only.

The build was a scratch build of the SE-2 work branch at `351ebfb8f683219352e12b4ba9025adb8b15ac46`, with `instrumentation.patch` applied. That patch is never merged. Its `OC_PLACE` switch places drops one of three ways:
- `import`, on the import's tessellation (the behaviour before step 2);
- `exact`, the exact outline drop (option i);
- `refined`, the tessellation refined to 0.003125 mm (option ii).

Every 25th drop is compared with the exact drop. A sample more than 0.0035 mm from it is logged as an `O2TAIL` line.

## Files

| File | What it is |
| --- | --- |
| `run1-summary.txt` | The first run, all three placements. Its mean drop time for `refined` includes building the refined mesh. |
| `run2-summary.txt` | The second run, `refined` and `exact`, with the mesh built before any drop is timed. `secs` runs from the first checked move to the 3,000th. |
| `run2-refined-tails.txt` | The second run's `O2TAIL` and `O2MEAS` lines for `refined`. |
| `run2-exact-tails.txt` | The same for `exact`. Here `exact drop None` marks a drop where the exact drop found nothing and fell back to the import tessellation. |
| `instrumentation.patch` | The scratch instrumentation. |

## What it showed

Each finding is set out in the record's Verification section:
- **The deep samples** (down to −0.0193 mm along the drop line) are on drop lines that graze the face.
- **The +18.57 mm and +0.111 mm samples** are tangency ties at a shoulder's edge, at X 77.99.
- **The exact drop's failures at those ties** are what OI-2298 asks about.

The test `req_op_12_with_the_check_on_a_flat_end_rests_within_the_refinement_bound_of_the_exact_faces` in `crates/openchuck-app/tests/step_accuracy.rs` keeps the two tie poses and one grazing pose as regression cases.
