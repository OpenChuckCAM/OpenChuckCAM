# 0762: STEP parts: the exact flat-end drop rests on an edge its rim lies on, a refinement stopped at its limits is reported, a cancel stops a refinement, and the ray cull allows for the solve's tolerance (OP-12, UI-09, IMP-02, NFR-06, NFR-07; issues #1203, #1204, #1205, #1217)

- **Status:** Accepted by the project owner on 2026-12-14, relayed by the coordinator (decision 0049).
- **Date:** 14 Dec 2026.
- **Issues:** [#1203](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1203) (a flat end's rim lying exactly on a part edge drops onto nothing or the far side), [#1204](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1204) (refinement stopped at its caps is used for placement without saying so), [#1205](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1205) (a cancel during refinement waits for it to finish), [#1217](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1217) (the solver tolerance in the hull slab padding).
- **Requirements:** OP-12 (no cut into the model beyond the tolerance), UI-09 (a long job can be cancelled), IMP-02 (exact STEP faces), NFR-06 and GC-07 (determinism), NFR-07 (no crash, a clear answer), NFR-12 (the user verifies the G-code). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [0338](0338-exact-outline-drops-not-adopted.md), the rim's slack (item: a part within 0.0001 mm of the rim may be passed over): see item 1.
- **Builds on:** [0729](0729-continuous-seed-and-whole-tool-clearance.md) (the refined tessellation, Q-O2 placement, the O2 trace, OI-2298, OI-2315, OI-2328), [0277](0277-exact-ball-drops.md) (the branch and bound; the hull cells and the ray cull of issue #1014).
- **Open items:** closes OI-2298, OI-2315 and OI-2328. None added. No project schema number, no library version change (the library API gains items only).

## Context

1. **Rim ties (#1203, OI-2298).** The exact drop of a tool outline (decision 0338) may pass over a part that reaches the tool only within `RIM_SLACK` (0.0001 mm) of its rim, so a face grazing the rim far up the line does not keep the search to its budget. Where the rim lies on an edge of the part, with the tool beside the face that ends there (a shoulder, or the end of the part), the edge is where the tool first touches the part and it lies in that band: the drop passed over it and slid on past the face. The O2 trace of decision 0729 met this on the public blisk: at tip X 79.490233 the drop found nothing (the edge 1.4e-6 mm inside the rim) and fell back to the import's tessellation; at X 79.490186 it found the far side of the part, 18.7 mm lower (the edge 4.8e-5 mm inside). Measured again on this branch's base: the first pose `None`, the second offset −8.9999 against the edge at +9.6818.
2. **Caps (#1204, OI-2328).** The refined tessellation stops at `MAX_ROUNDS` (24), `MAX_TRIANGLES` (4,000,000) or `MIN_SIDE`. Where a triangle is then still over the target, placement on it is less accurate than the third of the tolerance the guide states, and nothing said so. `contact_accuracy` already allows for the error reached in the sets (issue #1116); the gap proof takes each triangle's own error and is not affected.
3. **Cancel (#1205, OI-2315).** The lazy refinement did not see the job's cancel flag: a cancel waited for it, tens of seconds on `blisk.step`. (The lock is no longer held through it since issue #1161; the latency remained.)
4. **Ray cull (#1217).** `Bound::ray_span` padded each slab by `1e-9 (1 + size)`, `size` from the cell's box and the ray's origin, while the grid solve accepts a residual up to `1e-10 + 1e-12 scale`, `scale` the whole face's size. On a face 100,000 mm across with a 0.01 mm knot span, a ray 7e-8 mm beside the small cell was culled though the solve takes it as a crossing.

## Decision

1. **The rim pass (amends 0338's rim slack).** After the outline drop's search over the faces (`BrepSurface::drop_outline`), a second pass searches the faces' boundaries (their trim loops' images) out to the rim itself, widened by rounding (`Outline::reach`), for a contact above the best found (`Search::rim_pass`, `ExactFace::outline_rim`). On the finest piece of a boundary it also offers the piece's point nearest the tool's axis (golden section), so an edge that only touches the rim, tangent to it, is found where no midpoint lies. Face interiors keep the slack, so a face grazing the rim costs no more than before; a boundary is a 1-D search. The pass only raises the answer, and only to a real contact (a point on a face within the rim, to rounding): a finest piece whose point nearest the axis lies beyond the tool's reach holds no contact, so its bound is not kept, so the drop stays within `DROP_TOLERANCE` of the highest contact and never above it. Ball drops (decision 0277) are unchanged.

   ```mermaid
   flowchart TD
     A[Faces in order of their bound] --> B[Branch and bound over each face:<br/>parts within RIM_SLACK of the rim passed over]
     B --> C{Rim pass:<br/>a face's bound out to the rim above the best?}
     C -- yes --> D[Search its boundary out to the rim;<br/>on the finest piece offer the point nearest the axis]
     D --> C
     C -- no --> E[The best contact, raised to any bound left unresolved]
   ```

   ![A flat end whose rim lies on a shoulder's edge: it rests on the edge, where before it slid past](0762-step-rim-ties-refinement-caps-cancel-and-ray-cull.svg)

2. **The shortfall is reported (#1204).** `SurfaceSource` gains a provided method, `placement_shortfall` (`None` by default; `CompositeSurface` forwards it), and the type `PlacementShortfall { target, reached }`. A `BrepSurface` with a refined placement answers from the error its placement mesh reached, which it keeps when it first gets that mesh (not only in the base's cache of refinements, which keeps the last four targets and may drop the placement's for the gap queries' targets), `Some` when that error is over the target, and builds nothing to answer. Simultaneous finishing, the one strategy that asks for a refined placement, adds an information note after its drops (topic *Tessellation*): "the part's faces were refined to within R mm, not the T mm asked, before refining reached its limits: in places the tool rests up to R mm from the exact faces, and the gouge check allows for that". The placement is kept (the alternative, falling back to the import's tessellation, would be less accurate still). The user guide says so under the Thorough gouge check.
3. **Cancel (#1205).** `refine::refine` takes the job's cancel flag and returns `None` once it is set: checked before the work starts (so a cancelled job asking again starts no work), at each round, before each batch of 2,048 splits, and once more after the last measure and the finish. `BrepSurface::with_cancel` carries the flag; `refined_for` keeps nothing when the refinement is cancelled, so the next job over the same base builds the whole mesh. The application sets it on the part's surfaces, on the exact face sets of a job, and on the boundary, avoid, check, watched and neighbour surfaces of an operation's limits (`operation.rs`, `selection.rs`). The queries that needed the refinement answer on the import's tessellation for the cancelled job, which discards them.
4. **Ray cull padding (#1217).** `HullTree::meets_ray` and `Bound::ray_span` take the solve's tolerance (`ExactFace::ray_tolerance`, `1e-10 + 1e-12 scale`) and add it to every slab's padding.

## Alternatives considered

- **Drop the rim slack (search every part out to the rim).** Rejected: the slack exists for faces grazing the rim far up the line, which keep the search to its budget (decision 0338); the boundary pass finds the edge ties without paying that on face interiors.
- **Treat an exact-drop `None` as "the tool misses the part" instead of falling back to the import's tessellation.** Not enough: at the second blisk pose the drop found the far side, not nothing.
- **Fall back to the import's tessellation where refinement stops short (#1204).** Rejected: the import's triangles are further from the faces than the refined ones; the issue allows reporting the error reached instead.
- **A warning, not a note, for the shortfall.** A note: the path is made and proven by the check as before (each triangle's own error is taken off), so only the stated placement accuracy changes.

## Consequences

- A flat end, tapered ball or other outline with an exact drop (axial finishing and pencil clean-up, Exact STEP surface contact on) rests on an edge its rim lies on instead of sliding past it. Programs of such operations change only near such edges (see *Verification*). Simultaneous finishing drops only ball ends on the exact faces; with the Thorough gouge check on, its flat ends rest on the refined tessellation (decision 0729, Q-O2), as before.
- The rim pass costs a second, boundary-only pass per outline drop; see *Verification* for its measured cost.
- A refinement that stops short is said in a note; a cancel during refinement is seen within a batch of splits.
- The ray cull keeps a near miss the solve accepts; ray results on the examples are unchanged.

## Verification

Environment: a 4-core Linux container, Rust 1.97.0, `cargo nextest`; the branch based on `main` at ee327ab. The STEP worker built with `cargo build -p openchuck-import --features kernel --bins`.

**Tests, by issue** (written from the issues; those marked *seen failing* were run on the base first and failed as the issue describes):

| Issue | Test | Result |
| --- | --- | --- |
| #1217 | `brep::tests::req_imp_02_the_ray_cull_keeps_a_near_miss_the_solve_accepts_on_a_large_face` (a 100,000 mm plane, a 0.01 mm knot span, a ray 7e-8 mm beside the cell) | Seen failing (culled); passes. |
| #1203 | `integration brep_drop::req_op_12_a_flat_end_whose_rim_lies_on_a_part_edge_rests_on_the_edge` (the shouldered shaft: rims on the shoulder's edge and both end edges, at five angles; the exact drop within `DROP_TOLERANCE` of the edge; the exact, refined and import placements checked by the independent contact checker of `openchuck-testkit`) | Seen failing (7.99999 mm, the far side, against the edge at 12); passes. |
| #1203 | `integration brep_drop::req_op_12_the_rim_pass_never_rests_a_flat_end_on_a_wall_beyond_its_rim` (a flat end of radius 1.5 down Z on a plane at z = 0, a wall at x = 1.5 + 5e-12 from z = 10 to 11, beyond the tool's reach) | Seen failing (the drop at 11.000000000027, on the wall's bound); passes. |
| #1203 | `openchuck-app` `step_accuracy::req_op_12_an_exact_flat_end_drop_rests_on_the_edge_its_rim_lies_on` (`--features kernel-tests`; the public `blisk.step`, the two poses of the O2 trace) | Seen failing (`None`, and −8.9999 against +9.6818); passes in 16.7 s: offsets 8.999929 (import 8.997391) and 9.681829 (import 9.681829), both clear of the faces by the checker. |
| #1204 | `brep::tests::req_op_12_a_placement_refinement_stopped_at_its_caps_says_how_close_it_came`; `integration simultaneous_thorough::req_op_12_a_refinement_stopped_short_of_its_target_is_reported` | Pass. Written with the code, not seen failing first (the method did not exist). |
| #1204 | `brep::tests::req_op_12_a_placement_shortfall_outlives_its_refinement_in_the_cache` (another surface over the same base refines to four other targets, dropping the placement's refinement from the cache; the shortfall is still reported and asking starts no round) | Seen failing (the shortfall lost with the cache entry); passes. |
| #1205 | `brep::tests::req_ui_09_a_cancel_during_a_refinement_stops_it_and_keeps_nothing` (a cancel at round 1: the refinement stops after that round, nothing is kept, a cancelled re-ask starts no round, and a later job builds the same mesh as an uncancelled one) | Pass. Written with the code, not seen failing first (the parameter did not exist). |
| #1205 | `openchuck-app` `operation::limits_cancel::req_ui_09_a_cancel_stops_the_refinement_of_every_limit_set` (swarf limits on the shouldered shaft: a gap query on the avoid, check, watched and neighbour surfaces of a cancelled job reads the unrefined tessellation, of an uncancelled one the refined) | Seen failing with the flag left off those surfaces; passes. |
| #1205 | `brep::tests::req_ui_09_a_cancel_during_the_last_measure_keeps_nothing` (a cancel once the refinement has measured and finished: nothing given, nothing kept; with no cancel flag the refinement is kept) | Seen failing with the last check left out; passes. |

**Suites.** `cargo nextest run -p openchuck-path`: all 1,388 tests pass. `cargo nextest run -p openchuck-app`: all 1,171 pass (1 skipped; the kernel test above run on its own).

**Coverage** (`cargo llvm-cov nextest --profile coverage -p openchuck-path`, the new tests and the refinement tests): of the lines this change adds to `openchuck-path`, those not reached are the guard for a non-finite boundary point in the axis search (NFR-07), the cancel checks before a batch and before measuring (the test cancels at a round's start), and the one-line default and forward of `placement_shortfall` on `SurfaceSource` and `CompositeSurface`. `cargo clippy --workspace --all-targets`, `cargo fmt --all`, `cargo xtask deps`, `licences`, `records` and `trace` (107 of 107 P1) pass.

**Cost of the rim pass.** 400 exact flat-end drops across the blisk (release build): 76 to 84 ms with or without the pass, about 0.2 ms a drop, the same answers summed; within noise.

**Whole jobs on the public blisk** (release CLI, `regenerate --post linuxcnc`, a 3 mm flat end, Exact STEP surface contact on; `main` at ee327ab against this branch):

- Simultaneous finishing (exact contact applies to ball ends only there): byte-identical programs (84,138 lines), 81 s and 83 s.
- Axial finishing (the exact outline drop): 212 s and 218 s. 153,714 lines against 153,728; with the feed words removed, 132 places differ, all where the tool's rim meets the blade edges (Z 19.74 to 20.00), by a few micrometres or one sample added or moved by the adaptive spacing; elsewhere only feed rates differ, by a few per cent, as the moves near them changed. Both runs stopped at the adaptive work limit with the same partial-path warning (2,763 places), as on `main`.

**Not verified.** A cancel during refinement in a whole application job (the limits' surfaces are tested in `operation.rs`; the part's surfaces and the selection's face sets are covered by the path tests only); the refinement caps on a real part (the test sets the triangle cap to 0; the examples refine to their targets). The axial program's changed places were not compared against a simulation.
