SE-PERF: plan for #1014 (exact STEP contact takes hours on the Subby propeller tips). Plan only: nothing built on a branch, brep.rs untouched outside a local counting worktree.

HOW MEASURED
A counting build of main (e24ea63) in a local worktree: counters in BrepSurface::drop_ball and brep/drop.rs (drops, time, cells and edge pieces looked at, cap hits, per face, per caller), printed every minute. Case: Subby "Propeller tips" alone (issue #801), 3 mm ball, exact contact on, 4 threads. Same build on the repository's STEP test part (step_ball) as the well-behaved baseline. The counting patch is saved (533 lines); it can go in the record's archive folder.

WHAT A DROP COSTS
- step_ball (baseline): 88 microseconds a drop, 34 cells a drop, no search ever hits its 4,096-cell cap, no drop is raised to a bound. 1.07 million drops in the run.
- Subby tips, main: 22.9 ms a drop (260 times the baseline), 4,006 cells and edge pieces a drop; of the first 11,767 drops 3,164 (27%) ran out of budget and were raised to the bound they stopped at. In 10 minutes the run was still in the first step (finding the faces across the axis, faces.rs), single-threaded, about half way.
- The time is in seven blade faces of the 374 B-spline faces searched: 5, 6, 262, 263, 264 and 446 (degree 6 x 11) and 447 (degree 14 x 5). They are RATIONAL (unequal weights), and the ones sampled (5, 6, 263, 264) are CLOSED round the blade section in one piece. Not the nine selected tip faces only: every drop searches whichever faces lie under the tool.

FOUR CAUSES, EACH MEASURED
1. The split rule never cuts a closed piece across (hull.rs, Net::longer_in_u). It compares corner-to-corner distances; on a piece that closes on itself those are 0 in the closed direction, so every cut goes the other way. Sample cells at the deepest level: still the full ring, 25.1 mm round, box 10.8 mm across, parameter width in the other direction 0 after 40 halvings, bound 0.72 mm above the best contact. So a search on such a face can never resolve: it burns the whole 4,096-cell budget and gives up. 596,249 of 600,657 unresolved cells were of this kind. This is also an accuracy defect on main: a raised drop puts the tool above the surface (material left, not a cut).
2. Every shank check repeats the seed's drop. Plan::shank_at calls shank_clashes, which drops the cutting profile again on the identical line Plan::node just dropped on: 228,907 of 228,908 seeding drops repeated bit for bit (line and radius). In refinement 37% of drops are repeats too (26,982 of 73,622). Overall 47% of all ball drops and 46% of their time.
3. The trim-edge search uses whole-patch derivative bounds (brep.rs speeds/bend, bound.rs). On these rational faces the bound on an edge segment's length is 148 times its real length (sum of bounds 213.8 km against 1.45 km of chords), and the bound on its bend about 15,000 times the real sag. So the ball that "holds" each segment holds half the blade, almost no segment is ruled out, and each drop searches about 242 edge segments. With cause 1 removed this is 74% of the drop time (1,731 of 2,332 CPU seconds). step_ball: 8.5 times, which it tolerates.
4. No tangent cull on rational patches (hull.rs, Net::normal_cone returns None when weights differ). All 2.56 million cells without a cone in the first minute were for that reason, none because the cone was too wide. 75% of the interior cells looked at (46.0 of 61.7 million) are such cells crossing a trim edge, which the cull exists to pass over.
Also measured, and NOT a cause: starting each search from the right answer (the ceiling for any warm start from a neighbouring seed) saves 36% of the cells; 35% from an answer 0.01 mm low. The cost is in proving, not in finding.

CANDIDATE CHANGES
A. Split rule: measure a direction by its boundary control polygons when the corner chord is under half that length, as today otherwise (4 lines in Net::longer_in_u; the stored tree, the closest-point, enclosure and outline searches share it). MEASURED on Subby (local switch): face-finding drops 22.9 -> 4.3 ms, cap hits 4,098 per 7,480 drops -> 95 per 12,301, raised drops 27% -> 2.5%, no cell reaches the deepest level. The run then gets through face finding (20,655 drops, 88 CPU s) and seeding and into refinement, where main did not leave face finding in 10 minutes. NOT enough alone: stopped at 1,724 s still refining (drops there 5.7 ms). Programs: on step_ball (exact contact on) the program is byte-identical under today's rule, this rule and the polygon rule used throughout (93,761 lines, one hash, same binary); no other STEP part and no golden file was run.
B. Do not repeat the seed's drop: pass node's contact to the shank check (or a small exact-key memo in the surface). Byte-identical by construction (same function, same argument). Expected: about 46% of the ball-drop time. Not prototyped. It is in simultaneous.rs/hidden.rs, SIMUL-EDGE's files: to be agreed with that lane first.
C. Local edge bounds: compute each trim segment's speed and bend bounds from the Bezier cells its parameter box crosses (the same formula of bound.rs on the cell's own net), not from the whole patch. Sound by the same argument. Expected: most of the 74% the edge search takes after A, say 2 to 3 times on what remains; NOT prototyped, so that is an estimate. Programs can change within the drop tolerance (0.0001 mm) on any STEP part with B-spline faces, because fewer pieces are evaluated; the golden programs of STEP parts may need regenerating.
D. A normal cone for rational patches. Needs a derivation and a proof test (sampled normals inside the cone); the highest risk, the least certain gain. Only if A to C leave it short.
E. Rejected: warm starts from neighbouring seeds (36% at best, and results would depend on call order: GC-07); raising or lowering the 4,096 budget (hides cause 1).
Order proposed: A (own pull request, with the test below), B, then C measured against the target; D only if needed.
Target to agree: OI-835's rule reads on this (generation within 2 times the tessellation baseline). Here that is 2 x 904 s. I cannot promise A to C reach it before C is prototyped.

TEST (written first, failing on main)
- A small part built in code (no STEP kernel needed, so it runs everywhere): one rational B-spline face closed in u in a single degree-6 piece (first and last control rows equal), degree 3 along, trimmed by a loop, weights unequal. The Subby file is the user's and is not put in the repository.
- Budget as work, not seconds, so CI cannot flake: ExactDrop already reports `looked` and `raised`. Over a fixed grid of tool lines: every drop within the drop tolerance at or above a brute-force sample (as req_op_12_exact_ball_drop_of_every_kind_is_at_or_above_brute_force does), none raised, and `looked` under a stated number per drop. On main it fails on both: drops are raised and each spends the full budget.
- For A, a tree test: every leaf of a closed piece is smaller than the piece in both directions.
- For B, a counting surface wrapper (as in the #1009 test): no line is dropped on twice for one seed; program byte-identical.
- For C: each segment's bound holds sampled image points (soundness) and is within a stated factor of the real length on the rational face (tightness).
- One timed end-to-end case in the nightly long profile if the owner wants a wall-clock guard.

SUBBY TIMINGS (generation alone, 4 threads, one job at a time)
- main, exact on: not finished at 1 h (2,067 MB)
- main, exact off: 904.2 s, 8,477 lines, 1,165 MB; Simulate 0.1 mm: deepest overcut 0.0457 mm, none beyond one cell
- main + #1009 + #1010, exact on: not finished at 1 h
- tier B (23fab1b), exact off: not finished at 1 h
- main + change A (counting build, about 10% slower), exact on: stopped by me at 1,724 s, in refinement

NOT MEASURED
- Any complete exact-on run, so no exact-on program, no Simulate of one, and no measured end-to-end gain.
- B, C and D are not prototyped; their gains are from the shares above.
- A flat end or other outline tool on this part (the outline drop has its own search with the same split rule and edge bounds).
- Other rational or closed faces in the test parts: step_ball has none (0 cells without a cone).
