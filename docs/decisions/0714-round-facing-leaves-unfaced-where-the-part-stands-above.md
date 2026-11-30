# 0714: Round facing keeps the stock to leave from the part only, and leaves unfaced where the part stands above the finished radius (OP-24, SET-09, NFR-07, NFR-12, GC-07; issue #996; lane PATH-QUALITY)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049), on the owner's instruction "Mark the already merged decision records as accepted". It was proposed by lane PATH-QUALITY on 28 Nov 2026. It records the owner's answers on issue #996, relayed by the coordinator (decision 0049):
  - H1: Round's stock to leave is kept from the part, not from the held region;
  - O3, built as F: where the part with its stock to leave stands above the finished radius, Round leaves the face unfaced there and says so, instead of being refused;
  - the note's wording, the owner's answer C;
  - the answers on how Round goes past an unfaced stretch (item 4).

  One choice in it is the lane's, not the owner's: tabs keep the stock to leave (item 1). Only the project owner accepts this record (decision 0049).
- **Date:** 28 Nov 2026.
- **Issue:** #996 (Round facing of the Baluster example's round bar refused by Round's completion check). Builds on [decision 0713](0713-round-facing-turns-a-above-the-setup.md) (#880), in the same pull request.
- **Requirements:** OP-24 (Facing), SET-09 (held regions), NFR-07 (a clear message, naming what to change), NFR-12, GC-07 and NFR-06 (determinism).
- **Amends:**
  - accepted [decision 0161](0161-tools-keep-clear-of-the-gripped-length.md) item 4 ("the held region stays in the target"), for Round facing only: the held region stays in what Round's drops meet, but without the stock to leave round it;
  - accepted [decision 0685](0685-facing-beside-a-grip.md):
    - item 2, Round, for the stock to leave round the held region;
    - item 3 ("the completion proof covers the faced region"), for Round: its proof covers the faced region less the stretches item 2 below leaves unfaced;
    - item 6 ("Unchanged: ... Round over the whole stock with no margin"): Round beside a grip with a stock to leave, and Round where the part stands above the finished radius, now generate differently.
- **Open items:** none added. Issue #998 (the LinuxCNC post refuses Round facing of this bar in its written-motion timing) is separate and is given to another lane.

Numbering: decision 0714, assigned by the coordinator at the release push, in merge order. No project schema number is needed: nothing stored changes.

## Context

With decision 0713 the Baluster's round bar (Round, the Part extent) no longer met the rapid refusal. Round's completion check (`facing/validation/legacy.rs`) then refused it in two ways:
- "round has an unfinished axial/angular strip";
- "raised/off-axis Round composite-target completion is not checked".

The lane's investigation found two causes.

**H1, beside the grip.** Round's drops met the composite target, which is the part and the held region, with the tool grown by the stock to leave. With a stock to leave, the grown tool met the held region from the ring the tool turns beside the grip, where the whole tool is 0.5 mm clear of it (decision 0161). The ring was lifted off the face and dropped, and the check refused the strip that was left.

**O3, where the part stands above the finished radius.** On the Baluster, the part's beads stand up to 11.5 mm from the axis. With a Finished size of 22 and a stock to leave of 0.5 or 1, the part with its stock to leave stands above the finished radius over two stretches along X. Round's passes followed the part up over them. The check either found the face unfinished there or met cuts it could not prove.

## Decision

1. **The stock to leave is kept from the part and its tabs, not from the held region (H1).** In Round facing, a site's floor is the higher of two drops:
   - the tool grown by the stock to leave, dropped on the part and the tabs, plus the stock to leave;
   - the plain tool, dropped on the held regions.

   Rotary roughing and every other Facing shape are unchanged. The held region is still never cut: no part of the tool comes within 0.5 mm of it while it cuts (decision 0161 item 1). It is only the extra stock to leave round it that goes, since the keep-out already holds the tool clear of it.

   **Tabs keep the stock to leave.** That choice is the lane's, not the owner's. A tab is cut free later, and the stock to leave round it is what the later operation finishes, so it is kept as for the part.
2. **Round leaves a stretch unfaced where the part with its stock to leave stands above the finished radius (O3, built as F).**
   - **The stretches.** The description (`facing/description.rs`, `part_above`) works them out exactly from the part's triangles, as the X stretches where the part's distance from the axis, plus the stock to leave and the tolerance, is above the finished radius.
   - **Roughing.** Round's roughing does not cut at a site where the part with its stock to leave stands above the layer, at the site or between it and its neighbours. The pass breaks there instead of following the part. A run of a single site is dropped, so a stretch is crossed by one link and not by a plunge and a lift.
   - **The completion check.** Each stretch is widened by the stock to leave, one stepover, the interpolation reserve and 0.05 mm. The check requires the face finished on the faced region less those stretches. Within the tool's reach of a stretch (the finished radius plus the stock to leave plus 0.05 mm), it does not refuse a cut for being raised or off the axis. Where nothing is left to require, nothing is refused for it.
   - **Shared allowance.** A part that only touches the finished radius is not counted as standing above it: the description and the roughing share an allowance of 1e-6 mm for floating-point noise.
3. **The note (information, the owner's answer C).** For the operation's unfaced stretches:

   "round facing leaves {stretches} unfaced at the finished diameter of {D} mm: the part with its stock to leave stands up to {reach} mm from the rotary axis there, above the finished radius of {D/2} mm, so the tool does not cut there. To face it all, set Finished size to at least {size} mm, or lower Stock to leave."

   The size is twice the reach, rounded up to 0.01 mm. Where that size would be at or above the bar's own diameter, at which nothing is faced, no size is suggested, and the last sentence is "To face it all, lower Stock to leave." A size exactly equal to the bar's diameter names none.

   On the Baluster's 24 mm bar:
   - Size 22, stock to leave 1: "round facing leaves X 28.514 to 39.466 and X 44.976 to 63.682 unfaced at the finished diameter of 22.000 mm: the part with its stock to leave stands up to 12.000 mm from the rotary axis there, above the finished radius of 11.000 mm, so the tool does not cut there. To face it all, lower Stock to leave."
   - Size 22, stock to leave 0.5: "round facing leaves X 29.662 to 38.318 and X 47.937 to 61.044 unfaced at the finished diameter of 22.000 mm: the part with its stock to leave stands up to 11.500 mm from the rotary axis there, above the finished radius of 11.000 mm, so the tool does not cut there. To face it all, set Finished size to at least 23.000 mm, or lower Stock to leave."

   The library's text starts "Round facing leaves", as the owner approved it. The application shows it in the house form of notes (decision 0536 section 3), "Facing (operation '<name>'): round facing leaves ...", which lowers the first letter after the prefix; the examples above are as the application shows them.

   It claims nothing about the program being safe (NFR-12).
4. **How Round goes past an unfaced stretch (the owner's answers on the links).** One link per stretch and per layer, made by the assembler under decision 0713:
   - a rapid straight up, at fixed A, to the setup's enclosing radius plus the approach distance (on the Baluster's bar 16.971 + 1 = 17.971 mm);
   - one rapid along X, turning A only at that height;
   - a rapid straight down, then a plunge at the plunge feed.

   Three checks prove it, unchanged:
   - Facing's rapid check (`verify_rapid_clearance`, decision 0685);
   - the protected-geometry check;
   - the stock-to-leave check.

## Alternatives and risks

- **Refuse with a message naming the size**, the other half of O3, was not chosen: the owner chose to face what can be faced and say what is left.
- **Risk:** a stretch is widened by the stock to leave and one stepover on each side, so a little more is left unfaced than strictly stands above. The note gives the stretches that are left.
- **Risk:** the stretches come from the part's triangles. On a STEP part they are as close as its mesh, which Facing's own bounds already use.

## Verification

Tests were written first, each seen failing before the code. All are in release, through the Makera Z1 post; the LinuxCNC post waits on #998.

- `openchuck-path` unit tests, `facing::above_note_tests`:
  - `req_op_24_req_nfr_07_round_facing_names_the_size_that_faces_it_all`: reach 11.5 on a 24 mm bar names "at least 23.000 mm".
  - `req_op_24_req_nfr_07_round_facing_names_no_size_at_or_above_the_stock`: reach 12.0 (exactly the bar's diameter) and 12.5 name no size; with no bar radius known, the size is named.
- `openchuck-app`, `facing_approach` (the Baluster's round bar, from its public STL, with and without the start held):
  - `req_op_24_req_nfr_07_round_facing_to_{22|23_5}_with_{1_mm|0_5_mm|none}_to_leave_on_the_baluster_bar_generates` (six tests): each generates and posts. Where the part with its stock to leave stands above the finished radius, by the STL sampled every 0.01 mm, there is one note, and its stretches cover every such X. No fed move comes below the part's own surface under the tool plus the stock to leave, less 0.011 mm, by an exact clip of the part to the tool's footprint along its axis. Where nothing stands above, there is no note. The six took 123 s together in release (2 threads each, run in parallel).
  - `req_op_24_req_set_09_round_facing_beside_a_grip_keeps_its_ring_with_a_stock_to_leave` (H1): size 23.5, stock to leave 0.5, start held. The ring at the grip turns a whole turn at the tool's centre limit, X 27.078, and no fed move comes within 0.5 mm of the grip. Before, the ring was dropped and the check refused.
  - `req_gc_07_req_nfr_06_round_facing_with_unfaced_stretches_is_the_same_at_any_thread_count`: the toolpath is the same at 1, 2 and 8 threads.
- Every existing Round and Facing test passes unchanged. Suites in release on 25cf866f (with decision 0713's change):
  - `openchuck-path`: 162 unit and 955 integration tests pass;
  - `openchuck-app`: 318 unit (1 ignored) and 652 integration tests pass;
  - `openchuck-cli`: 7 unit, 35 cli and 50 e2e tests pass;
  - `openchuck-app --features kernel-tests`, the STEP binaries: step_accuracy 5, step_drilling 1, step_exact 2, step_pipeline 14, step_queries 2, step_selection 2 and step_strategies 15 pass.

Not verified:
- through the LinuxCNC post (#998);
- no air or wood cut.

Generated G-code remains the user's to verify before it is run on a machine (NFR-12).

## Verification (review findings of #1012, issue #1013)

**Status of this addendum:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane PATH-QUALITY.

Seven sev3 findings from CodeRabbit's review of #1012 (lane PATH-QUALITY), fixed in one small pull request. No new decision number was needed. None of them made the program cut into the part, the grip or the stock to leave.

**What changes:**
1. **The note names only what is left within the faced span.** The note's stretches were widened but not clipped or joined. They are now the same clipped, joined stretches the completion check leaves out (`unfaced_above`): from where facing starts, and as one where their widenings meet.
2. **A stock to leave at or past the finished radius keeps the part finite.** Before, the whole span was marked above with an infinite reach. Now each edge of the part is measured with its own reach, so the note names the part's own stretch and a size that faces it.
3. **The reach is measured within the faced span.** An edge's reach is taken at its ends clipped to the faced span (the distance is convex along an edge), not at its ends outside it. So the suggested size is no larger than needed.
4. **The stretches are taken from the span in one ordered sweep** (`less_above`), not by rebuilding every earlier piece for each stretch.
5. **The completion check reads each slab's cuts in one sweep** (`covers`), with one cursor for all the required spans, and the same refusal on a gap.
6. **The grip-ring test counts angles, not A travel.** It takes the union of the angles cut at the grip, so a move back over the same angles is not counted twice.
7. **The thread-count test also compares the posted bytes** through both built-in posts at 1, 2 and 8 threads, as well as the toolpaths.

**Tests** (written first; items 1 to 3 seen failing on the old code):
- `openchuck-path` unit tests, `facing::description::above_tests`:
  - `req_op_24_req_nfr_07_round_names_its_unfaced_stretches_within_the_faced_span`: before, the stretch was not clipped.
  - `req_op_24_req_nfr_07_a_stock_to_leave_at_or_past_the_finished_radius_keeps_the_part_finite`: both a stock to leave of 2.1 and of 2 on a finished radius of 2, the boundary CodeRabbit asked for. Before: "X 0 to 20, reach inf"; now X 0 to 10, reach 1 + the stock to leave.
  - `req_op_24_req_nfr_07_the_reach_is_measured_within_the_faced_span`: before 14, now 10.5.
  - `req_op_24_less_above_splits_round_each_stretch_and_joins_those_that_meet`: a guard for item 4; it passes before and after.
- `openchuck-path` unit tests, `facing::above_note_tests::req_op_24_req_nfr_07_round_facing_names_only_stretches_within_its_faced_span`: the note's text.
- `facing::validation::legacy::tests::req_op_24_req_nfr_07_one_sweep_finds_every_required_span_covered_or_not`: a guard for item 5.
- `openchuck-app`, `facing_approach`:
  - `req_op_24_the_angles_of_a_turn_are_counted_once` (item 6's helper);
  - the grip-ring test, now on angular coverage, through both posts;
  - the thread-count test, now with the posted bytes. It takes 110 s alone in release (19 s before), so it is listed as long-running in both profiles of `.config/nextest.toml`.

**Results** (release, on `main` `f6b9a5bf`, in this lane's cloud container):
- `openchuck-path`: 170 unit and 958 integration tests pass.
- `openchuck-app`: 324 unit (1 ignored) and 673 integration tests pass, including the 12 Baluster cases through both posts. Their notes are unchanged, because their stretches lie inside the faced span.
- With `--features kernel-tests`, the STEP binaries pass.
- `openchuck-cli`: 7, 35 and 50 pass.
- No shipped example or golden test changes.

**Open items:** none raised or closed.

Generated G-code remains the user's to verify before it is run on a machine (NFR-12).
