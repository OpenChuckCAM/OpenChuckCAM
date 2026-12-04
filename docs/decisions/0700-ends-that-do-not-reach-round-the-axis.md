# 0700: Ends that do not reach round the rotary axis are faced in arcs, with a Cutting direction (OP-04, OP-09, OP-21, OP-25, SET-09, GC-16, NFR-07, NFR-12, GC-07; issue #834; lane PATH-QUALITY)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049), on the owner's instruction "Mark the already merged decision records as accepted". It was proposed by lane PATH-QUALITY on 27 Nov 2026. It records the owner's answers on issue #834, relayed by the coordinator (decision 0049): build "B-improved", "the arcs join should be based on the climb / conventional / meander options" (J1, with climb the default), no note for the arcs at tabbed ends, "only count it as tabbed if the tab meets the face", the tab cases (a) to (c) below approved with the coordinator's five conditions, and WORKHOLD-TABS in its own lane. Only the project owner accepts this record (decision 0049).
- **Date:** 27 Nov 2026.
- **Issue:** #834 (a free end that does not reach round the rotary axis is skipped with no word).
- **Requirements:** OP-04 and OP-09 (finishing, end faces), OP-21 (tabs), OP-25 (cutting direction), OP-11 (entry), SET-09 (held regions), GC-16 (acknowledgement before writing), NFR-07, NFR-12, GC-07 and NFR-06 (determinism).
- **Amends:** accepted [decision 0344](0344-finishing-stepdown-and-free-ends.md) items 4, 5, 8 and 9 (as set out under *Decision*). Builds on [0297](0297-helix-strategies-turn-at-faces-across-the-axis.md) (the turn at a face across the axis, unchanged), [0213](0213-requirement-proposal-cutting-direction.md) (climb and conventional made by the feed direction with the spindle on `M3`), [0538](0538-a-possible-collision-is-a-warning-to-acknowledge.md) (a possible collision is a warning to acknowledge) and [0695](0695-finishing-edges-points-and-ramps.md) (one rule for ramp entries).
- **Related lane:** WORKHOLD-TABS (issue #963) gives the setup-level warning about a tab that does not meet the part. It is separate from this record and is not built here; the operation-level warnings of case (c) below are this record's.
- **Open items:** none added. It depends on no open item. OI-1393 (a check of whether a cut-free piece is joined to anything) stays open and applies to the arcs as it does to the rings.

Numbering: decision 0700, the next free number across `main` and the unmerged branches on 27 Nov 2026, given by the coordinator. No project schema number is needed: the new setting is stored in the operation's free parameter map, as decisions 0390, 0543 and 0545 did. No open item number was needed (OI-2271 was offered and not taken).

## Context

Decision 0344 faces a free end (an end of the part with nothing past it) with one whole turn of A in each layer, down to the rotary axis. It finds a free end only where, on every line of A, the drop finds the part on one side of an X and nothing on the other. An end that does not reach round the axis, such as the end of a pin whose axis is off the rotary axis or a crankshaft's web, has lines of A that miss it, so it was not found, and it was skipped with no word (#834). Its stock was left as the earlier operations left it.

Probes on public and synthetic parts (a pin 15 mm across with its axis 10 mm off the rotary axis, the CrankShaft STEP model) showed:

- With no tab, the end was skipped silently.
- With a tab on the axis that meets the end face (radius 4 mm against the end's nearest point at 2.5 mm), decision 0297's turn at the face across the axis already faces it down to the tab.
- With a tab that misses the face (radius 2 mm), 0297's turn faces it down to the tab and cuts the part free of the tab, with no warning.
- A Facing operation with Shape End faces such an end (2268.3 mm³ removed on the CrankShaft), with notes only.

## Decision

1. **Finding the end (amends 0344 item 4).** A free end may now be found where some lines of A miss it, as long as:
   - no line that misses it finds the part within reach of the face (so the part does not carry on past it on those angles), and
   - its face is square to the rotary axis: the edge measured along each line that finds it, with a thin probe, spreads by no more than one sample step. An end that leans is not faced (item 5).
   An end found on every line, within one sample as before, is a *round* end and is faced as 0344 says, byte for byte. Grazing lines see the edge of an off-axis end up to one tool radius later than square-on lines, so for an end not found on every line the lines are matched within one tool radius (plus a sample) of each other.
2. **The arcs (B-improved; amends 0344 item 5).** An end that does not reach round the axis is faced in nested, layered arcs down to its nearest point to the axis (the owner's "a whole turn where the arcs cover nearly a turn" is item 2's last point):
   - Where the face is at each angle is found with a thin probe (a flat end 0.02 mm across) one tool radius past the face, on the part alone, at a degree apart or finer whatever the largest angle step, so an end the face search found between two steps is found here too.
   - The nearest radius at each angle is the inner edge of the material that line meets first, from a ray down the line: a hole in the end, or a lug on the other side of the axis, is not taken for material at the axis.
   - An end found by the face search where no angle then finds its face is not skipped silently: a warning says it is not faced and names a Facing operation.
   - A Stepdown so small that the layers beside an end would be more than 5,000,000 points is refused, naming the Stepdown, as the passes over the part are; this applies to the whole turns at a round end too. For arcs, each layer counts its turn's points and the sampled angles it walks (at least 360), which also bounds the points the arcs' ends add.
   - Layers are at whole Stepdowns, as 0344's, from the highest below the stock beside the end to the last above the end's nearest point. Each angle is cut in each layer at or above its own lowest layer, so each layer's arc lies within the arc above it.
   - Each arc runs over the angles where the face is at that layer, widened by one sample at each end; an end in two pieces (two lugs) takes an arc over each.
   - Where the face is found at every sampled angle in a layer, a whole turn is cut there instead of an arc. Because each arc is widened by one sample at each end, a gap of one or two samples is cut over as well, so arcs that cover nearly a turn are cut as one.
   - The tool stands beside the face as for 0344's turn, a tenth of the tolerance clear of it.
3. **Cutting direction (J1).** Helical finishing, axial finishing and rest machining have a new setting under Face free ends, **Cutting direction**, with Meander, Climb and Conventional, **Climb by default**:
   - It acts only on the arcs. Meander alternates their direction; Climb and Conventional cut every arc the same way relative to the end face and the spindle (`M3`), by the feed direction, as decision 0213 says.
   - Whole turns, 0344's rings at round ends, keep the strategy's own direction, so every round end is cut as before and no golden program changes.
   - A saved operation without the setting takes the default, Climb. It affects only ends that were skipped before, so a saved project's program changes only where an end is now faced.
4. **Entry.** Each arc is its own pass, so the shared services make its entry and link, as for 0344's rings (decision 0695's one rule). Measured on the arcs alone: Plunge, Lead and Ramp (3°) enter them; Helix is refused, as it is at whole turns. The main passes over an off-axis part already refuse Lead, Helix and Ramp at their defaults, with or without the arcs; that is not changed here.
5. **An end that still cannot be faced.** An end found on some lines whose face is not square to the axis (it leans) is not faced, and a **warning** says so and what to do: "the end face at X … has nothing beyond it but is not faced: it is not square to the rotary axis, so the tool cannot turn beside it, and it keeps what earlier operations left. Face it with a Facing operation, and check the path before you run it". Where the end is the one opposite the setup's only held end, it says "a Facing operation, Shape End". An end a turn already faces (0297) is not warned.
6. **Tabs (the coordinator's cases, approved).**
   - **(a) A tab meets the end face.** The end is left to 0297's existing turn, which faces it down to the tab, unchanged. No arcs and no new note.
   - **(b) No tab.** The end gets the arcs (item 2) and decision 0344's two Part cut free warnings (item 7).
   - **(c) A tab past the end that does not meet the face.** 0297's turn is unchanged; it faces the end down to the tab, which cuts the part free of the tab. Only the Part cut free warnings are added: the stock past it, where nothing grips that stock, and the part itself, where nothing in the setup holds the part on its other side. The part's warning is a possible collision to acknowledge before the files are written (decision 0538). These warnings are given whether or not Face free ends is on, as the turn is 0297's.
   - Whether a tab meets the face is read just inside the face (past the turn's clearance), along each line, from the material a ray down the line meets: a tab inside a hole in the end, or one the part comes near only further in, does not meet it.
   - A held region holds the part only if no other cut lies between them: another such turn, or a ring or arcs at a free end. The same applies to the rings' part-side warning.
   - **This is a visible change for saved projects** with such a tab: such a project made again gives the warning, and writing its files then waits for the acknowledgement (on the command line, `--acknowledge-collision-warnings`).
7. **Warnings (amends 0344 item 8).** The two Part cut free warnings are given for the arcs as for the rings, with "in arcs down to … mm from the rotary axis" for "down to the rotary axis" and "beside the whole face, in arcs" for "a ring". A round end's wording is unchanged.
8. **Notes (amends 0344 item 9).** An end faced in arcs says so: "the end face at X … has nothing beyond it and does not reach round the rotary axis (its nearest point is … mm from it): the tool goes down beside it in N layers of … mm to … mm from the axis, in arcs over the angles where the face is". There is no note for an end of case (a) or (c). A round end's note is unchanged.
9. **Generated G-code stays the user's to verify** before it is run on a machine (NFR-12). Nothing here says a path is safe.

## Alternatives considered

- **A whole turn at every off-axis end** (the first option B): it cuts air over most of the turn and, on a crankshaft, cuts into the webs either side. Rejected for B-improved's arcs.
- **One direction for every arc, with no setting.** The owner chose J1: the arcs follow climb, conventional or meander.
- **A note for the arcs at a tabbed end.** The owner chose none (case (a) is 0297's turn, unchanged).
- **A Lead entry special to the arcs** (an earlier provisional build, "L2"). Measurement showed the arcs take Lead as whole turns do; the refusals came from the main passes, so it was removed.

## Consequences

- **Library.** The `openchuck-path` output changes where an end does not reach round the axis (it is now faced, or warned) and where a tab misses an end (warnings). There is no public API change: the new setting is a parameter and the new types are crate-private. Under decision 0048 the library family takes its own minor version, provisional **0.74.0** (by merge order).
- **Saved projects and goldens.** No golden program and no shipped example changes. A saved project changes only where an end was skipped before (now faced, or warned), or where a tab misses an end (case (c), which asks for acknowledgement at writing).
- **Determinism.** The ends, arcs and warnings depend only on the part, the stock, the tool and the parameters, not on the thread count (GC-07, NFR-06). Tested at 1, 2 and N threads.

## Open points

- Decision 0297's turn at a face across the axis is a single full-depth turn; it is not layered by this record (cases (a) and (c) keep it as it is).
- The setup-level warning about a tab that does not meet the part is lane WORKHOLD-TABS (#963).
- Option C, facing such an end by circling its own centre (or along its edge), with a facing strategy on a selected face, is kept for later in #962 (milestone Future).

## Verification

Written from issue #834 and the owner's answers before the code; each was seen failing first on `main` `b99af9b8` (the end skipped with no word, no warning for the tab case).

`openchuck-path`, `tests/helical_faces.rs`:

- `req_op_04_req_op_09_an_end_that_does_not_reach_round_the_axis_is_faced_to_its_lowest_radius` (helical, axial and rest: what is left is within the tolerance, the lowest layer is 2.0 mm from the axis, no whole turn).
- `req_op_04_an_off_axis_end_that_the_first_line_of_a_misses_is_found` (the pin at 0°, 45°, 180° and 300°).
- `req_op_04_req_set_09_an_off_axis_end_is_named_and_its_cut_free_warnings_given`.
- `req_op_25_the_arcs_follow_the_cutting_direction` (the face on the cutter's climb side at both ends; the default is Climb).
- `req_op_04_each_layer_s_arc_lies_within_the_arc_above_it`.
- `req_op_04_an_end_in_two_pieces_takes_an_arc_over_each`.
- `req_nfr_06_req_gc_07_off_axis_end_arcs_are_identical_at_1_2_and_n_threads`.
- `req_op_04_req_nfr_12_an_end_that_cannot_be_faced_is_warned_and_named_with_facing` (a leaning end; Shape End where the far end is the only one held).
- `req_op_11_the_arcs_take_the_operations_entry_as_whole_turns_do` (Plunge, Lead and Ramp face the end; Helix is refused).
- `req_nfr_12_an_off_axis_end_on_the_setups_own_stock_is_faced_and_said`.
- `req_set_09_an_off_axis_end_with_the_part_held_beyond_it_keeps_only_the_stock_warning`.
- `req_op_04_the_crankshafts_ends_are_faced` (the public CrankShaft model).
- `req_op_21_an_off_axis_end_whose_tab_meets_it_is_faced_down_to_the_tab_as_before` (case (a)).
- `req_set_09_req_op_21_an_end_whose_tab_misses_it_is_warned_as_cut_free` (case (c)).

`openchuck-app`, `tests/off_axis_ends.rs` (case (c) in a saved project):

- `req_set_09_req_gc_16_a_saved_project_whose_tab_misses_an_end_asks_for_acknowledgement`: a project saved with no Cutting direction, opened again and made, lists the tab's possible collision; writing is refused until it is acknowledged, then writes.
- `req_set_09_the_tab_warning_is_given_with_face_free_ends_off`.

Both app tests were seen failing with the case (c) warnings switched off, and passing with them.

**Results** on the draft head, from `main` `b99af9b8` (0.73.0), version 0.74.0 provisional, in this container (Linux, Rust 1.97.0):

- `cargo test --release --locked -p openchuck-path`: 153 unit, 939 integration and 1 doc test pass.
- `-p openchuck-app`: 317 unit (1 ignored) and 636 integration tests pass.
- `cargo fmt --all`, `cargo clippy --workspace --all-targets --locked`, `cargo check --locked` in `fuzz/`, and `cargo xtask deps` (with messages and topics), `licences`, `records` and `trace` pass, as does `changelog check-pr`.
- `cargo-semver-checks` and `cargo-nextest` are not installed here; CI runs them. Each new test was timed uninstrumented with the dev-profile test binary: the 14 path tests take 1.3 s to 8.8 s each, and the two app tests about 2 s each in release. None is long-running.

**Coverage** (`openchuck-path`, the 14 new path tests alone, instrumented): of the changed lines, `faces.rs` runs 172 of 180 and `finishing.rs` 295 of 332; the one-line caller changes in `helical.rs`, `axial.rs` and `rest.rs` are run. The lines not reached in that run are:

- the round-end turn and its note, which the existing free-end tests run (not part of the instrumented set), with the ring wording of `faced_words` and `cut_words`;
- the whole turn inside `arcs` where the face is found at every sampled angle in a layer (item 2): on an end that does not reach round the axis some angles miss the face, so the synthetic and CrankShaft cases do not reach it; it is kept so that such a layer is not cut as one arc of 360° with an overlap;
- defensive branches (NFR-07): an empty or unbounded surface, a candidate with no line near it, a line whose section is not found, no sampled angle finding the face, a stock of no known X extent, and the cancellation check.


### CodeRabbit's review of `77621ec1` (pull request #968)

Six Major findings were checked against the code and are valid; each is fixed in the release push, with a test written first and seen failing on `77621ec1`:

- **A hole in the end** (`faces.rs`): the tab check took the span between the outermost material for the part's section, so a tab inside a tube's hole met it. `req_set_09_req_op_21_a_tab_inside_the_hole_of_an_end_does_not_meet_it` (a tube of radius 4 to 8, a tab of radius 2: warned; of radius 5: not).
- **The tab checked at the face** (`faces.rs`): the part was read a tool radius inside the face. `req_set_09_req_op_21_a_tab_is_checked_against_the_end_at_its_face` (a pin 2.5 mm from the axis at its face and 1.5 mm from it 1 mm in).
- **Opposite lugs** (`finishing.rs`, `arcs`): a lug across the axis was taken for material at the axis, so the arcs went down to it. `req_op_04_an_end_in_two_pieces_takes_an_arc_over_each` now asserts the last layer at 2 mm (it was 0).
- **A held region past another cut** (`finishing.rs`): `req_set_09_a_held_region_past_another_cut_does_not_hold_the_part` (tabs missing both ends, held past each: both of the part's warnings to acknowledge; held directly past the other end: only the stock's).
- **An end between coarse angle steps** (`finishing.rs`, `arcs`): `req_op_04_req_nfr_07_a_small_end_between_coarse_angle_steps_is_faced` (a pin 6 mm across at 22.5 degrees, largest angle step 45 degrees).
- **A tiny Stepdown** (`finishing.rs`): `req_nfr_07_a_stepdown_that_would_make_too_many_points_is_refused`, for an end off the axis and a round one; both refused in under 2 s (dev profile), where it ran for over a minute before. Cancellation is not added: the free ends take no job context, and the limit bounds the work.

Two Minor findings (the Meander test checks only that both directions occur, not that consecutive arcs alternate; the nesting test compares arc widths, not containment) and one Trivial one (the app test's temporary folder) are answered on the pull request and ticketed to the coordinator.

### CodeRabbit's re-review of `3ac848bd`, and the lane's second push

The re-review raised one new finding, a Minor, and it is valid: the ray that reads the material along a line started at the largest Y or Z of the part's bounds, so along a diagonal through an off-axis end it could start inside the part, and the arcs then went down to the axis at those angles. It now starts at the radial extent of the bounds (`finishing::radial_reach`, used by the arcs and by the tab check). Test first, seen failing on `3ac848bd`: `req_op_04_an_end_on_a_diagonal_is_faced_to_its_nearest_point` (a pin at 45 degrees, its far rim 17.5 mm from the axis against a largest Y or Z of 14.6 mm, is faced to 2 mm, not the axis).

This is the lane's second push on #968, made because the finding is a correctness fault in this record's own new code (a gouge, not a style point); the coordinator allowed it on that ground. CodeRabbit also kept the Stepdown-limit thread open: at a coarse angle step a layer of arcs walks every sampled angle and can add points at each arc's ends, which the first limit did not count. The limit now counts them; test first, seen failing on `3ac848bd` (the path was made): `req_nfr_07_the_point_limit_beside_an_end_counts_the_arcs_own_work` (about 50,000 layers at 45 degrees is refused, naming the Stepdown). Cancellation is still not added, for the reason given above.

Since a push was made anyway, the three test findings of ticket #970 ride it: the Meander test checks that each arc cuts one way and consecutive arcs alternate; the nesting test checks that every angle a layer cuts is cut by the layer above, modulo a turn and arc by arc, for one pin and for two lugs; and the app test owns its temporary folder before any setup.

Not done: no air or wood cut. Generated G-code remains the user's to verify before it is run on a machine (NFR-12).

## Verification (review findings of #968, issue #971)

Two sev3 findings from CodeRabbit's second review of #968 (lane PATH-QUALITY), both edge cases with no gouge, fixed in the lane's small pull request with #967. No new decision number was needed (coordinator, 27 Nov 2026).

**What changed:**
- **A lip near the face** (`finishing.rs`, `arcs`). The end's nearest point to the axis is read at five planes, from 0.05 mm inside the face to a tool radius in, in quarters, and the nearest is taken. Before, it was read only a tool radius in.
  - So an end that comes nearer the axis at its face than further in (a lip) is faced down to the lip, where its last layer stopped short and left stock beside the face with no word.
  - The angles where the face is are the union over the planes.
  - The tool stands beside the face, so reading further in can only add depth outside the part.
  - Ends of one section along X are faced as before.
- **A hand-placed tab that overlaps the part** (`faces.rs`, the loose-end check). Whether a tab meets an end is read against the part alone, through a new `SurfaceSource::cast_ray_on_part`, the ray analogue of `drop_on_part`.
  - Its default is `cast_ray`; `CompositeSurface` answers it from the part.
  - A tab that overlaps the part along X no longer adds its material to the part's section, so the Part cut free warnings, the part's one a possible collision to acknowledge, are no longer lost.
  - The arcs read the part alone too, as their drop already did.
- **A doc comment.** The doc comment of `occupied` had slipped onto `radial_reach`; it is moved back.

**How it was verified.** Tests were written first, and each failed before its fix:
- `helical_faces::req_op_04_req_op_09_an_end_with_a_lip_is_faced_down_to_the_lip`: the pin with a lip 0.5 mm long of radius 8, 2 mm from the axis at its face, on a pin of radius 7.5 (2.5 mm), at a Stepdown of 0.5.
  - Before the fix, the last layer was at 2.5.
  - Now it is at 2.0, and the lip's face keeps no more than the tolerance and is not cut into.
- `helical_faces::req_set_09_req_op_21_a_hand_placed_tab_overlapping_the_part_is_still_checked_against_its_end`: a tab of radius 2 from X −4.5 to 0.5, over the pin's end at X 0.
  - With the composite read, no warning was given.
  - Now both warnings are given, one to acknowledge.

**Results:**
- `cargo test --release --locked -p openchuck-path`: 155 unit, 949 integration and 1 doc test pass.
- `-p openchuck-app`: 318 unit (1 ignored) and 636 integration tests pass. No shipped example or golden test changes.
- These are from `main` `7947ed78`, in this lane's cloud container.

**Not verified:** nothing was cut or air-cut. A lip thinner than a quarter of the tool radius, between two planes, can still be read short, by up to that plane's spacing.

**Open items:** none raised or closed.

Not done: no air or wood cut. Generated G-code remains the user's to verify before it is run on a machine (NFR-12).

## Verification (review finding of #986, issue #1011)

**Status of this addendum:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane PATH-QUALITY.

A sev3 finding from CodeRabbit's review of #986 (lane PATH-QUALITY), fixed in its own small pull request. No new decision number was needed.

**The finding.** The end's nearest point is read at five planes. At each plane, the thin probe's drop gives `near`, and the first material the ray along the tool's line meets below it gives the inner edge. Where the probe met the part but the ray found no interval under `near` (a boundary within the probe's footprint of the plane), the inner edge fell back to 0. That sample then took the last layer down to the rotary axis without a ray to show material there. The fallback came with #968; #986's extra planes made the case a little more likely.

**The fix.** In that case the probe's drop is the plane's inner edge, so nothing is faced below where the part was met. Where the ray finds material, nothing changes, including material that goes on across the axis (still 0). It also covers CodeRabbit's later point: a tool radius below 0.04 mm puts the quarter plane within the probe's half-width of the face.

**Test** (written first, seen failing on the old code):
- `helical_faces::req_op_04_req_nfr_07_a_free_end_is_not_faced_to_the_axis_without_ray_evidence`.
- Setup: the pin at 90° on a surface whose part-only rays meet nothing (`RayBlind`), while the probe still drops onto it.
- Before: the end was faced to the axis ("0 below 2.5").
- Now: the end is still faced, down to 7.5 mm (where the probe met the pin), never below the pin's nearest point of 2.5 mm.

**Results** (release, on `main` `f6b9a5bf`, in this lane's cloud container):
- `openchuck-path`: 164 unit and 959 integration tests pass.
- `openchuck-app`: 324 unit (1 ignored) and 672 integration tests pass.
- With `--features kernel-tests`, the STEP binaries pass.
- `openchuck-cli`: 7, 35 and 50 pass.
- No shipped example or golden test changes.

**Not verified:** nothing was cut or air-cut.

**Open items:** none raised or closed.

Generated G-code remains the user's to verify before it is run on a machine (NFR-12).

## Addendum 2: an end the probe alone meets is never faced to the axis (issue #1083)

**Status of this addendum:** Accepted by the project owner on 30 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane PATH-QUALITY.

**The owner's answer** (issue #1083, item 1; option B): "Keep the grid rule for no-ray ends but never reach 0 without a ray: a no-ray end cuts no lower than one Stepdown below the probe's drop, the same as drops of a Stepdown or more already do; for a drop under one Stepdown the last layer is one Stepdown above the axis. A ray-supported end keeps the grid rule unchanged."

**The case.** The addendum above makes the probe's drop the inner edge of a plane where no ray finds material under it. The last layer then follows this record's grid rule: the first whole Stepdown at or below the lowest radius. Where that drop is less than one Stepdown above the axis, the rule's whole Stepdown is 0, so the end was faced to the axis without a ray to show material there: the case the addendum above set out to stop. CodeRabbit found it on #1063.

**The rule.**
- At each angle, a sample says whether the probe alone found it (no ray under the drop).
- A sample a ray supports keeps the grid rule.
- A sample the probe alone found takes the grid rule's layer, but at least one Stepdown above the axis.
- The end's last layer is the lowest of its samples' layers.
- The Free ends note says "the probe meets it ... mm from it" where the probe alone found the end's nearest sample, and "its nearest point is ... mm from it" where a ray measured it (issue #1083, item 2).

**Test** (written first, seen failing on the old code):
- `helical_faces::req_op_04_req_nfr_07_a_free_end_met_only_by_the_probe_stays_a_stepdown_off_the_axis`.
- Setup: the pin at 90° on the `RayBlind` surface, at a Stepdown of 8 mm, above the probe's drop.
- Before: the last layer was the axis (0.000), and the note said "its nearest point is".
- Now: the last layer is 8.000 mm, one Stepdown above the axis, and the note says "the probe meets it".
- The addendum above's test, at a Stepdown of 0.5 mm, is unchanged.

**Library.** The `openchuck-path` output changes in this rare case: the last layer and the note's wording. There is no public API change.

Generated G-code remains the user's to verify before it is run on a machine (NFR-12).

## Verification (review Minor of #1084, issue #1099)

Accepted by the project owner on 3 Dec 2026, relayed by the coordinator (decision 0049).

CodeRabbit's review of #1084 (comment 4747910282): at one angle, each plane's sample was reduced to the nearest, whatever found it. A probe-only sample nearer the axis then hid a ray-measured sample further out at the same angle, and Addendum 2 held the angle a whole Stepdown up although the ray-measured sample let it be faced deeper. It never cut too deep; it left stock.

- **The change.** At each angle, the sample that sets the last layer is the one whose layer (this record's grid rule, with Addendum 2's Stepdown for a probe-only sample) is lowest; where two give the same layer, the nearer is kept, as before. The Free ends note still names the nearest sample over all the planes and angles, and says whether the probe alone found it. No rule of this record or of Addendum 2 changes; only which of an angle's samples applies them.
- **Tests, written first and seen failing on the old choice.** `finishing::tests::req_op_04_req_nfr_07_a_nearer_probe_only_sample_does_not_hold_up_a_ray_measured_angle`: a probe-only 2 mm and a ray-measured 3 mm at one angle, at a Stepdown of 8 mm, give layer 0 (before: the probe-only sample, held at 8 mm), and the note's nearest stays the probe's 2 mm. `finishing::tests::req_op_04_the_sample_of_an_angle_is_the_nearer_one_where_the_layers_agree`: equal layers keep the nearer sample; probe-only samples alone keep Addendum 2's Stepdown; an angle no plane finds has none.
- **Library.** The `openchuck-path` output can change in this rare case: an angle is faced a Stepdown deeper, to where a ray shows material. There is no public API change.

Generated G-code remains the user's to verify before it is run on a machine (NFR-12).
