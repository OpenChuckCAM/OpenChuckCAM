# 0734: Automatic face flow on a face that closes round on itself rings its band, then cuts each piece beyond it on its own; a flat end keeps its centre on the face (OP-28, NFR-07, NFR-12, GC-07; issue #1029; lane PATH-QUALITY)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane PATH-QUALITY on 29 Nov 2026. It records the owner's answers on issue #1029, relayed by the coordinator (decision 0049):
  - Q-1029-A = A: rings where they go whole round, then each remaining piece on its own, along its long edge and back, one at a time in order round A. The coordinator confirmed that "not meandered" means the order of the pieces, not the passes within one.
  - Q-1029-B = C: on a strip narrower than the flat, one pass down its middle and an information note; elsewhere the first level is inset by the flat's radius on a convex open edge where the strip is wide enough.

  The coordinator's rulings of 29 Nov 2026: the convex test (item 2) is accepted; the strip's width is measured exactly across it (item 3); the upright flat end and the inset stay in the split, which the owner confirmed (Q-1029-D = A, *Limits*). The owner's answer Q-1029-C = A, relayed the same day, approves both notes as drafted, with the rules in item 3, and Q-1029-E = A names a band narrower than the flat end in Note 1's pattern.
- **Date:** 29 Nov 2026.
- **Issue:** #1029 (face flow, Automatic, on the blisk's outside face: a flat end's centre up to 1.58 mm beyond the face, and 282 runs).
- **Requirements:** OP-28 (face flow finishing), NFR-07, NFR-12, GC-07 and NFR-06 (determinism).
- **Amends:** accepted [decision 0686](0686-face-flow-stays-down-follows-outlines-and-drops-short-cuts.md) item 2 and "For the owner" (c): on a face that closes round on itself where its rings would break, Automatic no longer follows the whole outline (item 1 below).
- **Number:** 0734, reserved by the coordinator on 29 Nov 2026 (released back by WORDING-DOCS) and rechecked at the release push across `main` (61b2f777) and the unmerged branches. No project schema number is needed: nothing stored changes.
- **Open items:** none added.

## Context

Under decision 0686 item 2, Automatic took the outline on a face that closes round on itself where its rings would break. On the public blisk's face 1 (a band round the axis from X 10 to 20, with five blade tips running on from it to X 60) the outline's offsets ran round the band and the tips together. With a ball (stepover 1 mm, Stay down) that gave 10 runs that went back and forth between the tips. With a 3.175 mm flat end it gave 282 runs, and the flat end's centre was up to 1.58 mm beyond the face: on the 2.4 mm tips its first offset put the tool's middle past the edge, and smoothing A by tilting leaned the flat so that its rim, not its middle, sat on the pass.

## Decision

1. **The split (answer A).** Automatic on a face that closes round on itself, where some rings break (decision 0686's measure), and that has a band of rows going whole round it and pieces beyond the band:
   - **The band** is cut in rings, at the stepover or less across it, from its open edge (where the face ends along a whole ring) towards the pieces. Every ring runs the same way round (decision 0686 item 3); with Stay down they are joined as before.
   - **Each piece** beyond the band is cut on its own: its outline levels, evenly spaced from the edge up to its middle, each traced through the piece alone so that it runs out along one edge and back along the other, then one pass down its middle. With Stay down the passes of a piece are joined; the tool lifts between the band and the first piece and between pieces.
   - **The order:** the band first, then the pieces one after another round the rotary axis from where the band ends, never going back to a piece already cut.
   - A face with no band or nothing beyond it is cut along its outline as before. Along the guide and Follow the outline are unchanged.
2. **A flat end (answer C).** With a tool whose end is flat (a flat end mill, or a bull-nose's flat inside its corner):
   - the first ring or level is the flat's radius in from an edge where the face turns down, and on an edge where the next face rises the first pass stays on the edge, as before. An edge is convex (turns down) when the next face's mesh lies on or below this face's tangent plane within max(1 mm, the flat's diameter) of the edge; an edge no other face shares counts as convex (the coordinator's ruling);
   - a piece narrower than the flat end (its middle less than the flat's radius from its edges) is cut in one pass down its middle, with an information note (item 3); a band narrower than the flat end is cut in one ring where it is furthest from its edges, and named in Note 1's pattern (the owner's answer Q-1029-E = A);
   - A is not smoothed by tilting in the split: any lean puts a flat end's rim on the pass and its centre a flat's radius to the side (on the blisk's helical tips the default Maximum tilt of 5° leaned it by up to about 0.5°). The lead angle still applies.
3. **The notes (the owner's answer Q-1029-C = A: approved as drafted).** Both are information, not warnings: the cut is still checked against the part as before (OP-12, a gouge is still refused). Neither says the cut is safe (NFR-12). In the house form of notes, with no closing full stop (decision 0536).
   - **Note 1, a strip narrower than the flat end** (one line per strip): "face {f}: the strip between edges {e1} and {e2} ({X span} near A {a}) is {w} mm wide, narrower than the tool's flat end ({d} mm across), so it is cut in one pass down its middle, and the tool reaches {(d − w) / 2} mm past each side of it". Where the width varies, "is {w} to {w2} mm wide", from the narrowest to the widest, and the reach is at the narrowest. On the blisk with a 3.175 mm flat end: "face 1: the strip between edges 3 and 5 (X 20.000 to 59.750 near A 186) is 1.935 mm wide, narrower than the tool's flat end (3.175 mm across), so it is cut in one pass down its middle, and the tool reaches 0.620 mm past each side of it".
     - The width is measured exactly across the strip (the coordinator's ruling: a note prints no digit it cannot stand behind): at each point of the middle pass, the distances to the strip's two long edges added, where the nearest points are inside the edges and not at their ends. The two ends of the range are the least and the most of those, and one width is given where they round the same.
     - The X span is the tool tips' along the rotary axis, and A the middle point's, to the degree.
     - **A band** narrower than the flat end (the owner's answer Q-1029-E = A), one line for the band: "face {f}: the band between edges {edges} (X {x}, round the rotary axis) is {w} mm wide, narrower than the tool's flat end ({d} mm across), so it is cut in one ring down its middle, and the tool reaches {(d − w) / 2} mm past each side of it", with "is {w} to {w2} mm wide" where it varies. The edges are those its points lie nearest, on both sides of the ring; the width, at each point of the ring, the distance to the nearest edge on one side added to that on the other, where both nearest points are inside their edges. On the crown with a 2 mm band and a 3.175 mm flat end: "face 0: the band between edges 0, 2, 5, 6, 9, 10, 13, 14, 17, 18 (X 1.000, round the rotary axis) is 2.000 mm wide, narrower than the tool's flat end (3.175 mm across), so it is cut in one ring down its middle, and the tool reaches 0.587 mm past each side of it" (3.175 less 2, halved, is 0.5875 mm). Note 2 is not given for that ring.
   - **Note 2, the tool's centre beyond the face's edge** (one line per face, for every face-flow pattern): "face {f}: on {n} passes the tool's centre runs up to {dmax} mm beyond the face's edge ({X span} near A {a0} to {a1}); the tool still cuts the face with the part of its end that is over it, and past the edge it is over the neighbouring faces or the air".
     - A point counts where the tool's centre, taken to its nearest point on the face, is off it along the face by more than the operation's tolerance. The centre is the middle of a flat end (the tip, on the tool's axis); a ball's centre is taken to the part at its contact.
     - It is not given for passes that Note 1 covers.
     - On the blisk's face 1 with a 3.175 mm flat end and Follow the outline, the case of #1029, it names the passes along the tips' edges, up to about 1.58 mm. With Automatic, which keeps the flat end's centre on the face, and with a ball, it is not given.
   - **The face note** for the split, as the face notes of decision 0686: "face 1 closes round on itself, so it is cut in 11 rings round its band, then each of 5 pieces beyond the band on its own, along its edges and back, one after another round the rotary axis: 26 passes in all, up to 1.000 mm apart along the face".
4. **Shared changes, which also change Follow the outline on any face that closes round on itself** (the coordinator accepted both):
   1. **The seam.** A grid point, a pass point or a Stay down step that lies exactly on the seam a face closes round at could read as outside the face's trim, where the trim, built from the edges' parameter curves, stops a rounding short of the seam (the blisk's face 1). That broke every ring and every step across the seam, and made Follow the outline's offsets turn back along it. Such a point is now taken a hair (a billionth of the period) inside the seam. Test: `face_flow::req_op_28_following_the_outline_crosses_the_seam_and_never_runs_along_it`.
   2. **The Stay down step's allowance.** A step was refused where the tool's axis left the face's normal by more than the tilt band plus 1e-9°. The hair inside the seam puts the normal 3.6e-7° off, so with a Maximum tilt of 0 every step across the seam was refused. The allowance is now 1e-6°. Test: `face_flow::req_op_28_req_op_14_stay_down_joins_across_the_seam_with_no_tilt_allowed`.

   No golden or pinned output moves (Verification).

## Limits

- **The upright flat end, the inset and the one-pass narrow strip apply in the split only** (the owner's answer Q-1029-D = A, relayed 29 Nov 2026): plain Follow the outline, Along the guide and every other flat-end face-flow cut are unchanged; Note 2 reports where their centres run beyond an edge. The wider options, not chosen:
  - **B:** the inset and the one-pass narrow strip in Follow the outline too;
  - **C:** a flat end placed upright (or centre-first) in every face-flow cut, which changes which placements are refused as lifted for every flat-end face-flow cut.
- **A ball** has no flat end, so no inset (its first ring is on the open edge, and a tip's first level a quarter grid spacing in, as before), and its smoothing tilt is unchanged. Its passes are spaced by the same rule as before: the Stepover, or the Scallop height's spacing where that is smaller.
- A piece's middle pass is the middle of its points row by row across the face's rows; a piece that ran along the rows rather than out across them would get a poor middle pass. Pieces beyond a band run out across the rows.

## Alternatives and risks

- **Follow the whole outline**, decision 0686's behaviour, was what the issue reported.
- **Risk:** the convex test reads the next face's mesh, as close as its tessellation.

## Verification

Tests were written first and seen to fail on main 0e02cc10; all are in release.

- `openchuck-app`, `step_strategies` (kernel tests, the public blisk):
  - `req_op_28_automatic_rings_the_band_then_cuts_each_tip_on_its_own` (ball): no run mixes the band and a tip, the band comes first, each tip run stays on one tip, and the tips come in order round A at equal steps; the same toolpath twice. On main it failed with "run 0 spans 306.1 degrees at X 19". Now 6 runs (the band, then one per tip).
  - `req_op_28_req_nfr_07_a_flat_end_keeps_its_centre_on_the_face_and_names_a_narrower_strip` (3.175 mm flat end): every tool centre lies on face 1 (offset along the face at most 0.01 mm); the narrow-strip note is given five times; and every distance from the middle third of one long edge to the other lies within each note's width or range, to 0.0005 mm. On main, 6296 of 17192 centres were off face 1, up to 1.581 mm. Now 10 runs.
  - `req_op_28_face_flow_cuts_a_step_face_that_closes_round_on_itself_in_rings`, updated for item 1: the new face note, at most 6 runs, every contact on the face.
  - `req_op_28_req_nfr_07_a_note_names_the_tool_centre_beyond_the_face_edge` (Note 2): Follow the outline with the flat end gives it once, with a depth over 1 mm and no less than the centres' own offset measured in the test; Automatic with the flat end, and with a ball, do not.
  - All 17 tests of the binary pass.
- `openchuck-path` unit test `face_flow::outline::split::tests::req_op_28_the_flat_end_is_the_tools_flat_radius`.
- `openchuck-path` integration tests on a synthetic crown (a cylinder of radius 20 with a whole band and four tips, `face_flow::crown`): `req_op_28_automatic_rings_a_crowns_band_then_cuts_each_tip_on_its_own` (ball: one run for the band and one per tip, the tips a quarter turn on each time); `req_op_28_req_nfr_07_a_flat_end_cuts_a_crowns_narrow_tips_down_their_middle` (2 mm tips: four Note 1s, "is 2.000 mm wide ... reaches 0.588 mm", no Note 2, every centre on the face); `req_op_28_a_flat_end_insets_its_first_pass_on_a_crowns_wide_tips` (8 mm tips: no strip note, every centre at least the flat's radius in from the tips' sides); `req_op_28_a_flat_end_insets_from_a_convex_edge_and_not_from_a_rising_wall` (the band's first ring the flat's radius in from its open edge, X 1.5875, and with a 45-degree wall rising beyond that edge, the rings spaced from the edge itself, none at X 1.5875); `req_op_28_a_band_narrower_than_the_flat_end_is_one_ring_down_its_middle` (a 2 mm band: one ring, at X 1.0, and its band note, written first and seen to fail; a 4 mm band: no band note); `req_op_28_req_nfr_07_too_many_rings_round_a_band_are_refused` (a stepover of 0.0004 mm is refused, naming the stepover).
- `openchuck-path` integration tests for item 4, each seen to fail with its change taken out: `face_flow::req_op_28_following_the_outline_crosses_the_seam_and_never_runs_along_it` and `face_flow::req_op_28_req_op_14_stay_down_joins_across_the_seam_with_no_tilt_allowed` (a full cylinder with a hole, its trim a rounding short of the seam).
- Suites in release on the final change (local commit after e92d045d's base 0e02cc10): `openchuck-path` 1132 tests pass (1 skipped); `openchuck-app` 1008 pass (1 skipped); the golden, CLI and STEP tests (`reference_jobs`, `step_pipeline`, `step_strategies`, `openchuck-cli`'s `cli` and `e2e`, with the kernel) 124 pass, so the face-flow goldens for both posts are byte for byte as before. fmt, clippy, and `cargo xtask` records, trace, deps and licences pass.
- Coverage, on `openchuck-path`'s own face-flow tests: `face_flow.rs` 94.39% of lines, `face_flow/outline.rs` 95.78%, `face_flow/outline/split.rs` 93.61%. The blisk kernel tests in `openchuck-app`, which the nightly run counts, reach more of `split.rs` (the width given as a range, a strip along one edge). Left uncovered by `openchuck-path`'s tests: defensive branches for grid points or edges missing (NFR-07); a face that closes round in its second parameter rather than its first; a band open at its far end rather than its near one; a first ring that orients the other way; the filter for small loops round a bump in the distance; the refusal for more levels than the limit inside a piece (the band's refusal is tested).

### Changes after review (CodeRabbit on #1044)

Made in the pull request's one release push, within item 1 and item 2 as accepted; the coordinator was told of each, for the owner.

- **A piece that forks, or that one pass down its middle cannot reach.** A piece one of whose rows is in two parts (a tip that forks into two arms) has no one middle, and a narrow piece whose every point is not within the flat's radius (or, for a ball, half the stepover) of its middle pass (a short lug, wider round than it is long out from the band) is not a strip (to a spacing of the grid the pieces are found on, 0.25 mm at a 1 mm stepover). Neither is split now: the face is cut along its outline, as a face with no band is (item 1). Nor is a face split where a piece would get no pass of its own. An information note says why: "face N: a piece beyond its band forks in two, so one pass cannot run down its middle; the face follows its outline instead", or "face N: a piece beyond its band is too short out from it for one pass down its middle to reach all of it; the face follows its outline instead". Tests, each seen to fail before: `face_flow::req_op_28_a_tip_that_forks_has_both_its_arms_cut_to_the_stepover` (a crown tip 6 mm wide forking into two 2 mm arms: a point of an arm was 0.867 mm from every contact at a 1 mm stepover; now under 0.75 mm) and `face_flow::req_op_28_a_short_lug_beyond_the_band_is_cut_all_over` (a lug 6 mm round and 0.3 mm out: with the flat end its corners were 1.892 mm from the tool's centre and it was named as a 0.600 mm strip; now within the flat's radius, and not named).
- **The band's rings** are spaced by the most the rows are apart anywhere round the band, not their mean, so no two rings are more than the stepover apart at any place round it (item 1's "at the stepover or less across it").
- **A ball's narrow piece** gets no strip note (it has no flat end to be narrower than).
- **Note 2 for Along the guide.** Assembly dropped the notes of every face cut not along its outline, so an Along the guide cut's Note 2 was never given; every pattern's notes are now kept. No Along the guide case that runs a flat end's centre beyond an edge was found to test it on (an open quarter cylinder, each of its four edges as guide, Maximum tilt 0 and 30 degrees: none).
- **Refusals before work:** the band's ring count is checked against the pass limit before the rings are laid out, and a face that does not close round one way is passed over before its edges are read or its grid built.
- Tests strengthened: the blisk's tips are each a fifth of a turn on from the last; a wide crown tip must be cut at all; the walled band's rings from two spacings out are each required.

### Refinements after the re-review (#1076, pull request #1084)

Accepted by the project owner on 30 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane PATH-QUALITY at the owner's request (Q-0734-VERIF, answer A). This note is within items 1 to 3 as accepted, and does not change them.

- **Notes follow Shortest cut.** A strip's note (Note 1), and the note for the tool's centre beyond a face's edge (Note 2), are given only while what they are about still cuts after Shortest cut. Note 2 is measured on the points that are left. Test: `face_flow::req_op_28_a_strip_note_is_given_only_while_its_pass_still_cuts`, on the narrow-tip crown. It gives four notes with Shortest cut off and none at 11 mm, where the tips' passes are left out; before the change it gave four at 11 mm too. On the blisk, `req_op_28_req_nfr_07_a_note_names_the_tool_centre_beyond_the_face_edge` now checks Note 2's figure both ways against the centres measured on face 1 itself.
- **Rising walls read from the triangles** (item 2's convex rule). The next face is sampled over its mesh's triangles, no more than half the reach apart, not only at its vertices. So a wall meshed with points beyond the reach still reads as rising. Test: `face_flow::req_op_28_a_rising_wall_meshed_coarsely_is_still_a_rising_wall`, on the walled crown with its cone meshed in two boundary rows. Before the change, the band's first ring was the flat's radius in from the wall, at X 1.588.
- **The strip note only when narrower** (Note 1). A tip found narrow on the grid is named "narrower than the tool's flat end" only when its measured width is below the flat's diameter. Test: `face_flow::req_op_28_a_tip_just_wider_than_the_flat_end_is_not_named_narrower`, with a 3.25 mm tip and a 3.175 mm flat end. Before the change the note said "3.249 mm wide, narrower than the tool's flat end ... reaches 0.000 mm past each side".
- **Also in #1084.**
  - Unreached areas on two pieces are listed apart: `face_flow::tests::req_op_28_unreached_stretches_of_two_pieces_are_two_areas`.
  - A narrow piece's middle pass counts against the pass limit.
  - A piece's outline levels are traced from the cells touching it (same output).
  - Stronger tests: Stay down joins a run across the seam; a narrow tip is cut in one track down its middle; the blisk's band is cut before any tip.

Face flow cuts on one thread, so the thread count does not change its output (GC-07).

Not verified: no air or wood cut.

Generated G-code remains the user's to verify before it is run on a machine (NFR-12).

### The seam join test (review Minor of #1084, issue #1099)

Accepted by the project owner on 3 Dec 2026, relayed by the coordinator (decision 0049).

CodeRabbit's review of #1084 (comment 4747910290): `face_flow::req_op_28_req_op_14_stay_down_joins_across_the_seam_with_no_tilt_allowed` checked only that some run crosses the seam, which a pass going round the seam on its own does without any join. It now also generates the face without Stay down and asserts that Stay down joins passes (fewer runs) and that its runs cross the seam more often than the passes do on their own, so a join crosses it. Taking Stay down off in the test makes it fail ("Stay down joined no passes"). Test only; the program does not change.
