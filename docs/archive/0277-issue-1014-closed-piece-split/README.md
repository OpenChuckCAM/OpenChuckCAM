# Issue #1014: the exact drop on a B-spline piece that closes on itself

Cited by the follow-up section of [decision 0277](../../decisions/0277-exact-ball-drops.md). Produced by lane SE-PERF on 29 Nov 2026 in a cloud container (4 cores, release builds, each run alone), from `main` at `e24ea63` with the counting patch below, and the same build with the split rule of the fix behind a switch. The part is the propeller of issue #801 ("Propeller tips" alone, 3 mm ball, Exact STEP surface contact on); the file is the reporter's and is not in the repository. Not a verification of generated G-code (NFR-12).

| File | What it is |
| --- | --- |
| `plan.md` | The profile and the plan sent to the coordinator: four causes, the candidate changes, the tests, what was not measured. |
| `counting-build.diff` | The counting patch against `e24ea63` (counters in `BrepSurface::drop_ball` and `brep/drop.rs`, printed every minute; the switch `OPENCHUCK_SPLIT`). Never merged. |
| `subby-main-first-counters.txt` | `main`'s rule: the last print before the run was stopped (drops, time, cells, cap hits, per face). |
| `subby-main-cell-classes.txt` | `main`'s rule: the cells looked at by class (on a crease, crossing a trim edge, without a normal cone) and the unresolved cells. |
| `subby-main-deepest-cells.txt` | `main`'s rule: sample cells that reached the last of the 40 halvings: the whole ring, with no width the other way. |
| `subby-fix-counters-at-1724s.txt` | The fix's rule: the last print, at 1,724 s, in refinement, when the run was stopped. |
| `subby-fix-edge-and-cone-counters.txt` | The fix's rule: the trim-edge search's counters and why cells have no cone (first minute). |
| `step-ball-counters.txt` | The repository's STEP test part with a 3 mm ball, for comparison. |
| `step-ball-identity.txt` | That part's program under `main`'s rule, the fix's rule and control polygons throughout: lines and hash (the first time includes another job). |
| `subby-fix-simulate-0.1mm.txt` | Simulate at a 0.1 mm cell of the propeller case with the fix (`main` at `f6b9a5b` with it, a plain build), exact contact on: the summary lines. The time includes generating the path again. |
| `subby-shank-check-trace.txt` | A print added to `shank_clashes` (counting build, the fix's rule): for the first calls, whether each profile has an exact drop and the body's offset less the ball's, in bins, with sample poses. |
| `subby-times.txt` | Generation times of the propeller case, 1 hour limit (`rc=124` is the limit); the last two lines are the fix's run (115 minute limit) and its Simulate. |

The counters print lines starting `DS`: `bucket phaseP subS` is the caller (phase 1 finding the faces across the axis, 2 seeding, 3 refinement; sub 1 `Plan::node`, 2 `Plan::shank_at`), `looked` counts hull cells and trim-edge pieces, `raised` drops that ran out of budget, `repeats` drops on a line and radius already dropped on, bit for bit.
