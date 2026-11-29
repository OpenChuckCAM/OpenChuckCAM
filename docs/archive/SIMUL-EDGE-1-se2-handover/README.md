# SIMUL-EDGE SE-2: hand-over note and timing cases

The work-in-progress state of SE-2 (the proven move check for simultaneous finishing, OP-12) on branch `claude/lane-simul-edge-se2-proven-check`, as of 27 Nov 2026. It is cited by decision record SIMUL-EDGE-1 (`docs/decisions/SIMUL-EDGE-1-continuous-seed-and-whole-tool-clearance.md`, on branch `docs/decision-SIMUL-EDGE-1-continuous-seed-and-clearance`; the record has no number yet). This folder is raw evidence and a working note, not a source of truth and not a verification of generated G-code (NFR-12).

Files:

- `README.md`: this note.
- `timed.sh`: the timing script.
- `cases/`: the project files of five of the six timing cases, without their models (see *How to run the six cases*).

## Where the work is

- **Code:** this branch. It sits on SE-1 (`250b6f05`, the content of PR #933), with the SE-2 commits after it. The temporary debug code (the `GSTAT` and `MDBG` counters, the `NOCHECK` switch) has been removed. The counters are no longer available, and `timed.sh` does not use them.
- **Record:** branch `docs/decision-SIMUL-EDGE-1-continuous-seed-and-clearance`, commits `eb8370b4`, `267dc823`, `180eb926`, `330bf17f`, `83359fff` and `2b99f409` on top of #926's head. They are for #926's next allowed push.
- **Owner's answers in force** (relayed, 27 Nov 2026; written into the record by `83359fff` and `2b99f409`):
  - **Q1 A:** the first sample spacing grows the tool by up to half the tolerance. A failed sample is rechecked finer, a quarter of the growth each time, three times (`CHECK_GROWTH` = 0.5, `CHECK_LEVELS` = 4 in `simultaneous.rs`).
  - **Q2 A:** the move check proves against the operation's tolerance. There is no separate check tolerance.
  - **Q3:** the clear-pose work (clearance jumps, the whole-stretch bound, reuse of triangles and clips along a move) goes to a new lane. It is not part of SE-2.

## What each piece does

### `crates/openchuck-path/src/gap.rs` (the tool-gap query)

- **Measure C:** the depth below each face, along its own normal, with the layer. A face counts tool points only down to `limit` below it.
- **Convex-neighbour rule** (the owner's option A). Below a face, a point counts only where it is also at least the acceptance below the planes of the faces that meet it at a convex edge or corner (`clips`). Above a face, clearance is counted without the clips. See `convex_neighbours`.
- **Moving queries** use the Lagrangian dual over the prism (`measure`, `multipliers`, `dual_over`), as in SE-1. The move check no longer uses them.
- **Single-pose queries** (`measure_single`):
  - Bound: planes touching the tool from below (`cheap_planes`), bounded at the piece's corners. Where that is short of the acceptance, the bound is taken over the polytope of the region and the plane (`polytope_bound`, `polytope_lowest`), which can show the region empty.
  - Real values: columns at the centre, at the corners and at the polytope's lowest corner, and the free lowest point.
- **Separation tests:**
  - `beside`: the sides, every corner neighbour's plane, and towards the tool's nearest point;
  - `below_layer`: leaning planes towards the layer's floor;
  - a side margin of 1e-7 mm (`SIDE_MARGIN`).
- **Search:** first in, first out among tied pieces. A capped search with nothing found answers "unproven" (a lower bound, with the upper bound infinite), never "no surface".
- **Wall filter** (`skip_walls_thinner_than`), with `MeshSurface::walls` and `wall_at`, used by the thin-wall classification.

### `crates/openchuck-path/src/refine.rs`

- Refines a STEP tessellation at load, by longest-edge bisection with the new points on the exact faces. An edge midpoint shared by two faces is projected onto both faces in turn.
- Refines until every triangle's error is at most a quarter of the query limit, with a cap of 4 million triangles.
- `BrepSurface::tool_gap` uses it when the largest measured error is over a quarter of the limit. The result is cached per target.

### `crates/openchuck-path/src/simultaneous.rs` (the move check)

- **Layer:** the layer is 1.25 × the tolerance (`LAYER`).
- **`check_motion`:** proves a move by single-pose checks of the tool grown by `CHECK_GROWTH` × tolerance (half, by Q1 A).
  - The samples are spaced so that no tool point moves more than twice the growth between them.
  - A failed sample is rechecked finer, with a quarter of the growth, for `CHECK_LEVELS` = 4 levels (the first check plus three rechecks).
- **Travel:** counts only the tool points within the part's reach of the rotary axis.
- **`thin_wall`:** classifies a failed move as a thin wall. It casts a ray through the wall, then makes a second query that leaves out the wall's triangles, so a real gouge still wins. Its areas get `UnreachedReason::ThinWall` and their own warning (topic "Thin walls").

### `crates/openchuck-testkit/src/contact.rs` (the independent checker)

- `Geometry::face_gap(tool, tip, axis, layer, inside, settings)`: the same measure, written separately.
- It finds convex neighbours pair by pair (`convex_planes`).
- It bounds pieces by tangent and leaning planes, and over the polytope's corners (`corners_least`) where there are clips.

## Tests to keep passing

`cargo-nextest` is not installed in this container, so these use `cargo test`:

```bash
cargo test -p openchuck-path --lib simultaneous::tests::req_op_12      # the 9 move-check unit tests
cargo test -p openchuck-path --test integration tool_gap::             # the 21 tool-gap tests
cargo test -p openchuck-path --test integration simultaneous_walls::   # the thin and thick tubes
cargo test -p openchuck-testkit --test contact                         # the 22 checker tests
```

- **The 9 move-check unit tests** in `simultaneous.rs` (`simultaneous::tests::`):
  - `req_op_12_the_move_check_finds_a_cut_deeper_than_its_layer` (the plunge);
  - `req_op_12_a_moving_tool_grazing_a_face_is_proven_clear_at_once`;
  - `req_op_12_the_crankshaft_pin_root_move_is_proven_clear`;
  - `req_op_12_a_grown_tool_grazing_the_crankshaft_web_is_settled_at_once`;
  - `req_op_12_a_flat_end_along_a_blisk_blade_is_settled_at_once`;
  - `req_op_12_a_flat_end_overhanging_the_blisk_rim_is_settled_at_once`;
  - `req_op_12_a_sample_the_coarse_growth_fails_is_proven_finer`;
  - `req_op_12_a_move_that_dips_between_its_ends_is_found`;
  - `req_op_12_a_move_the_check_proves_cuts_no_deeper_at_any_pose` (a property test against the checker along moves).
- **The 21 tests in `tests/tool_gap.rs`.**
- **Both property tests in `tests/tool_gap.rs`**, against the independent checker:
  - `tool_gap::req_op_12_tool_gap_agrees_with_the_independent_checker`;
  - `tool_gap::req_op_12_tool_gap_grazing_a_face_agrees_with_the_independent_checker`.
- **`tests/simultaneous_walls.rs`:**
  - the thin tube (0.004 mm wall, 96 facets): 98.2 s, listed as long in `.config/nextest.toml`;
  - the thick tube: 0.4 s.
- **`openchuck-testkit/tests/contact.rs`:** 22 tests, including the square-edge test.

## How to run the six cases

The models are the public test models, copied into each case's `models/` folder under the name its `project.toml` gives (the MD5 sums were checked against `testdata/`):

| Case | Project | Model to copy into `models/` |
| --- | --- | --- |
| `lobed` | `testdata/projects/lobed` (copy the whole folder) | not stored: generated by the tests (see the command below) |
| `crank_stl` | `cases/crank_stl` | `testdata/stl/crankshaft.stl` as `1e3aad73c0dd8ea5cbc114b6b2ae1cf6.stl` |
| `blisk_flat`, `blisk_ball` | `cases/blisk_flat`, `cases/blisk_ball` | `testdata/stl/blisk.stl` as `9fd8d40508a0e423dd17ef53b9f3b74f.stl` |
| `step_flat`, `step_ball` | `cases/step_flat`, `cases/step_ball` | `testdata/step/valid/blisk.step` as `blisk.step` |

```bash
cargo build --release -p openchuck-cli
# The STEP worker is built only with the kernel feature (the first build of
# the OpenCASCADE kernel takes 8 to 71 minutes):
cargo build --release -p openchuck-import --features kernel --bin openchuck-step-worker
W=$(mktemp -d); A=docs/archive/SIMUL-EDGE-1-se2-handover
mkdir -p $W/bins $W/runs
cp target/release/openchuck-cli target/release/openchuck-step-worker $W/bins/   # the STEP cases need the worker beside the CLI
cp -r testdata/projects/lobed $A/cases/* $W/runs/
# The lobed model is not stored: the tests generate it (sample_projects::write_stl
# of sample_projects::lobed() at 201 by 720, apps/openchuck-cli/tests/common/).
# Write it to $W/runs/lobed/models/part.stl, for example from a scratch test
# that calls those two functions.
for c in crank_stl; do mkdir -p $W/runs/$c/models; cp testdata/stl/crankshaft.stl $W/runs/$c/models/1e3aad73c0dd8ea5cbc114b6b2ae1cf6.stl; done
for c in blisk_flat blisk_ball; do mkdir -p $W/runs/$c/models; cp testdata/stl/blisk.stl $W/runs/$c/models/9fd8d40508a0e423dd17ef53b9f3b74f.stl; done
for c in step_flat step_ball; do mkdir -p $W/runs/$c/models; cp testdata/step/valid/blisk.step $W/runs/$c/models/blisk.step; done
RUNS=$W/runs $A/timed.sh $W/bins/openchuck-cli lobed crank_stl blisk_flat blisk_ball step_flat step_ball
```

- `timed.sh` runs `regenerate` with 4 threads and the LinuxCNC post. For each case it prints:
  - the wall time;
  - the program's peak RSS;
  - the STEP worker's peak RSS;
  - the number of G-code lines.
- Each case is limited to 1 h.
- **Expected line counts at growth half:**
  - `lobed`: 1,818 lines;
  - `crank_stl`: 20,506 lines.
  - Neither reports a gouge or a thin wall.

## Measured (release build, 4 threads, this container)

| Case | Old clamped check, 25 Nov (proved little) | Move check off | Growth a tenth | Growth half (Q1 A, the default now) |
| --- | --- | --- | --- | --- |
| `lobed` | 1.7 s | 2.0 s | 46.2 s | 25.1 s and 25.2 s (1,818 lines, 328 MB) |
| `crank_stl` | 1.7 s | 2.0 s | 678.6 s | 302.2 s and 309.2 s (20,506 lines, 47 MB) |
| `blisk_flat` | 7.8 s | not run | over 1 h; about 3 to 4 h from its rate | not run |
| `blisk_ball`, `step_flat`, `step_ball` | 40.7 s, 140 s, 168 s | not run | not run (held by the coordinator) | not run |

- **The numbers to beat** (growth half): `lobed` 25.1 s and `crank_stl` 302.2 s.
- Not measured under this method:
  - the blisk cases;
  - the STEP load step;
  - the refined mesh's memory.

## Cost model

- Samples per move = tool travel / (2 × growth).
  - Travel is 0.2 to 2.5 mm, mostly from turning about the rotary axis.
  - At a growth of half of 0.01 mm that is about 90 samples per move; at a tenth, about 430.
- Each sample is a single-pose query of about 0.3 ms, with about 3 pieces.
- So the cost is about proportional to travel / (growth × tolerance). No sound way is known to need fewer samples at a given growth. That is the clear-pose work of the new lane (Q3).

## Ideas for the new lane (Q3, not tried here)

1. **A cheap exact test for poses well clear of the surface,** skipping samples there.
   - The Euclidean distance from tool to mesh is 1-Lipschitz in tool displacement, unlike C.
   - So a sample whose tool is a distance c clear of every face proves every pose within a displacement of c − (layer + growth) of it, and the samples can jump that far.
   - Poses in contact still need full sampling.
2. **Bounding a whole stretch of a move before sampling.** Either of:
   - one grown-tool query with the growth equal to the stretch's whole travel, where the clearance allows it;
   - the exact motion bound (the dual over a moving query) with a small piece budget first, falling back to samples only where it is undecided.
3. **Reuse along a move:** neighbouring samples see the same triangles, so the candidate triangle set and the per-triangle clips could be reused.

## Not done before a pull request

- **Clippy fails** (`cargo clippy -p openchuck-path -p openchuck-testkit --all-targets`, 27 Nov 2026):
  - 62 "indexing may panic" errors, mostly in `refine.rs`, with some in `gap.rs`, `brep.rs` and `openchuck-testkit/src/contact.rs`;
  - warnings:
    - 11 uses of the disallowed `std::collections::HashMap` (the project uses `BTreeMap` for determinism, GC-07);
    - the unread field `Refined::faces`;
    - 3 complex types;
    - 2 collapsible `if`s;
    - one strict float comparison.
- **Not yet done:**
  - coverage;
  - `cargo xtask` checks;
  - the changelog;
  - the record's Verification section;
  - the version bump (provisional 0.74.0).

## Lane SE-PERF (27 and 28 Nov 2026): the move check made faster

Branch `claude/lane-se-perf`, from `906f49c` above. A performance lane only: the measure, the tolerance, the layer (1.25 × the tolerance), the convex-neighbour rule, the growths (`CHECK_GROWTH`, `CHECK_LEVELS`) and the sample positions are unchanged. This section is a working note, as the rest of this file is. Its evidence is in `se-perf/` beside this file. It is not a verification of generated G-code (NFR-12).

### Measured (release build, 4 threads, this container, each case run alone)

| Case | `906f49c` here | Now | G-code lines | Result |
| --- | --- | --- | --- | --- |
| `lobed` | 27.5 s | 3.2 s | 1,818 | byte-identical to `906f49c`'s output |
| `crank_stl` | 342.3 s | 7.2 s (11.9 s before 28 Nov's later commits) | 20,506 | byte-identical to `906f49c`'s output |
| `blisk_ball` | not run (hours) | 90.2 s (135.2 s before) | 129,975 | no gouge or thin wall reported |
| `blisk_flat` | not run (hours) | 1,017.5 s (3,579 s before) | 110,916 | 4 gouge areas reported; the program and the messages are the same as before the threading commits |
| `step_ball` | not run | 522.9 s | 95,222 | 163 gouge areas reported (see *The STEP gouge areas*) |
| `step_flat` | not run | did not finish within the 1 h limit | | |

- With the move check off, `lobed` and `crank_stl` took 2.0 s.
- `lobed` and `crank_stl` are byte-identical to `906f49c`'s output at 1, 2 and 8 threads (GC-07). `blisk_ball` gives the same program at 1, 4 and 8 threads.
- `blisk_ball`'s program was the same at every build of this lane that completed it. There is no `906f49c` output of a blisk case to compare with: they did not finish there.
- Not installed here: `cargo-nextest` (times are `cargo test`'s) and `cargo-llvm-cov` (no coverage figure).

### What was built

- **A stretch is bounded before it is sampled** (the owner's method 2). `check_motion` is given the move's motion. A stretch of samples is asked as one query: the tool grown as its samples' is, over the stretch's own motion (the shift and A's turn), answered from each face's own bounds alone (`GapQuery::within_pieces(0)`).
  - Proven, the stretch needs no sample: the grown tool is no deeper than the tolerance at every pose of it, which is more than its samples show.
  - Undecided, it is asked once more with the finest level's growth, which proves the tool itself at every pose as that level's samples would. Still undecided, it is halved, down to one sample. What is left is sampled exactly as before.
- **The bounds hold over a part of a move** (`gap.rs`, `Search::bound`, `Body::cheap_planes`). Each plane is fixed to the surface, with the least the tool reaches along it at any pose of the part (`Body::dual_over`). What the planes bound at one pose they bound over the part.
- **The bound over a turning part is tighter** (`Body::dual_over`). The turn and the shift are bounded as one motion, from a point of the tool on its axis (a ball end's centre), not as two worst cases. Before this a stretch proved about 4 samples; after it, a whole move on the lobed part.
- **A query with an acceptance is answered from the bounds first** (`Search::prove`): no piece is split and no real value looked for. The target is the accuracy above the acceptance, and the bounds are the search's own first bounds, so what it proves the search proves too.
- **A sample with a finer recheck splits at most 4,096 pieces** (`SAMPLE_PIECES`; accepted by the coordinator as inside the owner's rules, 27 Nov 2026).
  - *Why:* on the crankshaft, nine samples (the ball over the edge of the end face at X 0) ran to the search's cap of 200,000 pieces, 16 to 18 s each, about 147 s of the 342 s job on one thread. Each answered "unproven" and was then proven at the next finer level.
  - *The number:* no sample that was proven needed more than 128 pieces on the crankshaft or the lobed part, nor more than 4,096 on the blisks in the traces taken (the largest, twice, was between 2,049 and 4,096 on the ball-end blisk before the separating planes below were added; after them the largest seen was under 1,024). A sample cut short is rechecked finer.
  - *What it cannot change:* a sample cut short at the cap is unproven, never a pass, and is checked again finer. The last level (the finest growth) keeps the search's full cap, so what is reported as a gouge or a thin wall is decided as before.
- **Separating planes the single-pose bound lacked** (`Body::parted`; accepted by the coordinator, 27 Nov 2026).
  - *What was wrong:* where a tool passes a small piece of a face a few micrometres clear (a ball under it below the layer; a flat end's corner at the layer's floor, also inside the thin region a nearly level neighbour leaves a face to count), nothing counts, but only a plane leaning as the tool's own surface does parts them. The bound had none, so the piece was halved until the pieces ran out: unproven, 17 to 30 s a sample at the finest growth. On the blisks that was thousands of samples (the "hours").
  - *What is added:* the direction from points of the piece's column to the tool's nearest point, that direction laid square to the face, and the direction at the column's own nearest point to the tool, each asked of the face's prism above the layer's floor and of the clipped region.
  - *What it can change:* at the last level such a sample used to end as a reported gouge. It is now proven. So on a part with such places it removes gouge reports that came from the search running out of pieces, not from the measure. Each case has a test against the independent checker (`contact.rs`), seen failing first.
- **A failed move ends at its first failure** (`MoveCheck::span`): a failed sample is checked finer before the next is taken. The failure returned is the same one.
- **The test that the tool lies beside a piece** is made once, when the piece is measured, and a real tool point over the face answers it at once (`Body::over`). The answers do not change.
- **A face's bound counts at most 24 of its clips** (`Face::bounding`, `MOST_CLIPS`, commit `23a58c9`).
  - *What was wrong:* the bound over the corners of a face's clipped region (`polytope_lowest`) works in the fourth power of the number of planes. Where hundreds of faces meet at one corner (the pole of a sphere of revolution, 720 here) a face has that many clips, and one call did not end. This, not the cost of the stretch queries, is why `simultaneous::req_op_05_on_a_surface_of_revolution_the_path_is_the_helical_one` and `simultaneous::req_op_12_the_independent_checker_finds_no_gouge_on_the_reference_parts` ran past 40 minutes. They take 23 s and 69 s now, each alone.
  - *What it cannot change:* the bound takes the clips nearest the piece's centre. A region with clips left out holds the clipped region, so the bound is still proven, only looser. What the face counts (the measure) keeps every clip.
  - *Test:* `tool_gap::req_op_12_tool_gap_at_a_corner_where_hundreds_of_faces_meet_is_answered_and_agrees` (160 faces at one corner, against the independent checker): past 6 minutes without the cap, 10 s with it.
- **The intervals of a pass and the hidden surfaces' contours are tasks of their own** (commits `999c268` and `626503e`; threading only, nothing about when or how a move is retried).
  - *What was wrong:* a profile of `blisk_flat` (stack samples every 12 s) showed 1.37 of 4 cores in use: one thread alone in 140 of 201 samples. The intervals of a pass were refined in chunks of 64, and a pass between two blades has fewer; and the contours of the surfaces hidden from the drive (OP-20), about 2,450 of the job's 2,600 s, were taken one after another.
  - *What is done:* each interval is refined as its own task (`parallel::map_each_in_order`), and each hidden contour is cut as its own task with its own findings, taken in afterwards in the contours' order. Results do not depend on the thread count (NFR-06): `lobed` and `crank_stl` are byte-identical at 1, 2 and 8 threads, `blisk_ball` at 1 and 8, `blisk_flat` at 4 and 8.
  - *Times:* `blisk_flat` 3,284 s to 1,017.5 s (968 s asked for 8 threads on the same 4 cores), `blisk_ball` 118.2 s to 90.2 s, `crank_stl` 9.2 s to 7.2 s.
- **Planes that proved one face are tried on the next** (`Search::prove`, commit `27be1c8`). A plane the tool stays above holds whichever face it was found for, so the latest few that proved a face are tried on each face before anything is worked out for it. `crank_stl` 11.9 s to 9.2 s; `lobed` unchanged (3.1 s). Both programs are byte-identical to `906f49c`'s.
- **The counting surface of adaptive spacing passes the tool gap query on** (`adaptive.rs`, commit `4c4d499`). It did not, so every query took the trait's default (every triangle searched, their neighbours found afresh). `adaptive::req_op_05_req_op_04_simultaneous_axial_passes_are_added_until_the_allowed_excess_is_met` did not finish in an hour on `906f49c`; it takes 31 s.

### The gouge areas the blisks report (replayed through the independent checker)

- **`blisk_flat` (4 areas).** Of 10,532 failed samples logged before the retries, 28 were replayed (`se-perf/stl-flat-gouge-replay.txt`). The 10 deepest are real overcuts: the checker reads them at or beyond the layer. The other 18 are undecided by both: the product's bound is 0.0101 to 0.0125 mm and the checker runs out of 200,000 cells. **Withdrawn on 29 Nov 2026:** by brute force over the triangles the tool's corner is 0.0099 to 0.0100 mm below the surface at all 28 poses, so none of the 28 is an overcut beyond the tolerance (see *29 Nov 2026* below).
- **`step_ball` (163 areas).** Of 791 failed samples, none has a real tool point found deeper than 0.0099 mm. 20 were replayed (`se-perf/step-ball-gouge-replay.txt`): on the mesh alone, with no triangle error, the product proves all 20, and the checker reads all 20 within the tolerance. The reports come from the measure on an exact part, not from this lane's changes:
  - the bound of a face beside an almost level convex neighbour is the tool's depth below the face's own plane (0.0082 to 0.0087 mm in four traced samples, where the checker reads 0 to 0.0073 mm), and the triangle's error (OI-9974) is then taken off it;
  - three remedies were measured with switches, none built in (`se-perf/step-ball-remedies.txt`, `se-perf/step-ball-refinement-targets.txt`): refining to an eighth and a sixteenth of the layer (164 and 165 areas, 543 and 688 s, 280 and 481 MB); the fitter keeping a move only when its error is at most the tolerance less the stated accuracy (163 areas, 391 s); the bound not taking its shortcut in that band (166 areas);
  - at a sixteenth, two real overcuts (0.0124 and 0.0125 mm, the checker agreeing) are found that a quarter does not show.
  - The owner decided on 27 Nov 2026 that the measure on exact parts is redesigned in SE-2 (lane SIMUL-EDGE). The refinement target stays a quarter of the layer.
- The warning prints the tolerance as the depth when no deeper point was found ("cutting about 0.010 mm into it"). A draft wording that says so is with the coordinator.

### Found and not this lane's to fix (all on `906f49c`)

- `simultaneous::req_op_12_every_tool_profile_finishes_the_lobed_part_without_gouging` fails: the move check's grown tools cannot be built for a concave custom profile (`grow_profile`, `simultaneous.rs` line 857 at `906f49c`).
- `simultaneous::req_op_05_exact_faces_drive_the_path_with_their_own_normals` fails: on the exact cylinder of radius 12 the tool gap reads a 6 mm ball resting on the surface as cutting at the layer (lower −0.012614, upper −0.012386), so every move is left out. `906f49c` gives the same answer to the last digit for the same pose; the test did not finish there in 90 minutes.
- `cargo xtask` (the `messages` check): two "`{} areas`" strings in `simultaneous.rs` (25 and 26 Nov).
- `cargo clippy -p openchuck-path --all-targets`: 53 errors and 18 warnings, none on a line this lane changed.
- Refining a STEP tessellation runs on one thread (78 s at a quarter on the blisk, 373 s at a sixteenth): issue #990.

### Checks run on the final code (28 Nov 2026)

- `cargo fmt --all -- --check`: clean. `cargo xtask deps`, `licences`, `records`, `trace`: pass (105 of 105 P1 requirements have tests).
- `cargo test -p openchuck-path`: the library's 152 tests pass. Of the 896 integration tests, every module passes except `simultaneous`, which has the two inherited failures above; seven long tests of that module were still to be run one at a time when this was written (see the coordinator's log for their result).
- On head `23a58c9` (28 Nov 2026, later): the whole integration target of `openchuck-path` runs in 1,861 s under `cargo test --release`: 895 pass and 2 fail, the two inherited failures above. The 152 library tests pass. `cargo xtask licences`, `records`, `trace` pass; `deps` reports only the two inherited message counts in `simultaneous.rs`; clippy reports nothing in the lines this lane added.
- On head `626503e`: the integration target again 895 pass and 2 fail (the same two), in 1,836 s; the 152 library tests pass.
- New tests: 6 move-check unit tests and 2 tool-gap tests (one a property test against the independent checker), each written from the case it covers and seen failing first, except the first two stretch tests, which were confirmed to fail with the stretch pass disabled after they were written.
- The thin tube of `simultaneous_walls` takes 2 to 3 s (was 98.2 s) and is off the long list in `.config/nextest.toml`. Several tests of `simultaneous_hidden`, `simultaneous_off_axis` and `simultaneous_rings` take over a minute under `cargo test`; they were not timed alone here and the long list was not otherwise changed.

### Not done

- Method 1 (clearance jumps) was not built, by the coordinator's decision: at every pose of a finishing move the tool is in contact, so its clearance is about zero. The stretch bound is the directional form of the same idea.
- `blisk_flat` is 17 minutes, CPU-bound in the move checks of the hidden surfaces' contours: moves that fail and are split and retried by the refinement, which this lane did not change. `step_flat` was not timed again after the threading commits.
- Coverage, the changelog and the record's Verification section.

### SIMUL-EDGE's measure redesign, measured (28 Nov 2026)

Measured for lane SIMUL-EDGE on its branch `claude/lane-simul-edge-se2-proven-check`, STEP ball-end blisk (`step_ball`), release, alone. None of this is on `claude/lane-se-perf`.

| Head | Rule | Time | Peak | Lines | Gouge areas |
| --- | --- | --- | --- | --- | --- |
| `5ff04d6` | old (`OPENCHUCK_SE2_OLD=1`) | 534.8 s | 188 MB | 95,222 | 163 |
| `5ff04d6`, `30befac`, `a06f4b6` | new | not finished in 1 h | 490, 516, 225 MB | | |
| `8ad1fff` | new, 4 threads | 3,375.3 s | 261 MB | 94,794 | 170 |
| `8ad1fff` | new, 8 threads | 3,398.0 s | 356 MB | 94,794, byte-identical to 4 threads | 170 |

- On `8ad1fff` the local recheck ran 51,790 times, 8,000 thread-seconds in all (its own counters).
- **The 363 gouge reports of `8ad1fff` replayed through the independent checker** (`se-perf/new-rule-gouge-replay.txt`, poses in `se-perf/new-rule-gouge-poses.txt`, the tracing in `se-perf/new-rule-replay-tracing.diff`). Each pose (the grown tool as logged) was given to `contact.rs` `face_gap` (layer 0.0125, acceptance 0.01) on the triangles near the tool of the mesh refined to a sixteenth of the layer (largest error 0.00078 mm).
  - 183 are reported as found cuts (most at 0.0125 mm, the layer). The checker puts 165 of them within the tolerance, 5 up to 0.0008 mm past it, 12 undecided, and 1 as a cut at the layer (X 70.47, the real overcut found before at a sixteenth).
  - 180 are reported as unproven at about 0.0100 mm. The checker puts 177 within the tolerance and 3 up to 0.0008 mm past it.
  - 359 of the 363 are at the blade tips (radius 19 to 21), at the nearly square edge (86.6 to 87.8 degrees) between a blade's tip surface and its side. Where the tool only touches that edge the checker reads 0 and the new rule reads the layer's floor.
  - So the areas are not path-side overcuts (but for the one): they come from the measure at real edges under the new rule.
  - **Correction (later on 28 Nov):** the one "cut at the layer" (pose 288, X 70.47) is not a cut either. Evaluated directly (`se-perf/pose-288/`), the tip face counts 0.00974 mm and the side face 0.00821 mm. `contact.rs` read the layer because on the mesh a corner of the tip's triangle is 0.000065 mm above the side triangle's plane, so the pair is not convex and nothing clips the side face: the checker has the same blind spot at a curved real edge as the product had. On a mesh of an exact part it can confirm a pass, not a cut at a real edge; the 12 undecided and 8 just-past poses, and the two "real overcuts at a sixteenth" of 27 Nov, are most likely the same.
  - **With the checker's edge rule** (`Geometry::face_gap_at_edges`, commit `b16f0f6`; slack 0.001 mm, turn 20 degrees; `se-perf/new-rule-gouge-replay-edge-rule.txt`, test in `se-perf/edge-rule-replay-test.diff`): of the 363 poses, 345 are within the tolerance (pose 288 among them), 9 have a lower bound up to 0.0004 mm past it with the value at it (for example [-0.01003, -0.00997]), 9 are undecided within the checker's budget of 50,000 pieces (none with a real point found deeper than 0.0100), and none is a cut. By brute force (`se-perf/pose-288/other-21-poses.txt`) those 18 read between 0 and 0.0101 mm.

### SIMUL-EDGE's exact-edge branch, an attempt to break it (28 Nov 2026)

Branch `claude/lane-simul-edge-se2-exact-edges-wip` at `825f705`, at the coordinator's request.

- **Fuzz** (`se-perf/exact-edge-fuzz-test.diff`, a test against that branch, not in this tree): a ball of radius 0.5 to 3 mm at random leans near every edge of the shouldered shaft, 0.013 mm into the surface to 0.004 mm clear; the product's `BrepSurface::tool_gap` against `contact.rs` `face_gap` on a mesh of the exact shape made for the test (1,024 columns a turn, the fillet in 64 steps). 700 poses with the model's fillet in 4 steps and the same 700 with it in 16: each time 231 proven by the product, 410 failed, 59 with nothing within the layer. Poses the product proves while the checker finds a cut deeper than 0.0105 mm: 0. Poses the product fails while the checker proves no deeper than 0.0095 mm: 0.
- **Reading the code:** the upgrade's own test (no corner above the other's plane by more than the two bands together) passes at any angle once the triangles are as small as their bands, so then only the face-pair set guards it. That is enough while two faces of a pair meet only along their shared edges; it is not for two faces that share an outside edge and also touch at a separate point, or whose triangles the vertex weld joins across a sliver. Suggested: also require a shared vertex on the pair's shared edge. Not built by SIMUL-EDGE yet. Nothing thread-dependent was found.
- **A caution on clips in general** (found at pose 288): a clip uses a neighbour triangle's plane beyond that triangle; on a side face curving the concave way along the edge a neighbour further along reads a point shallower than it is (0.0098 against 0.0124 mm on the sixteenth mesh), and its band does not cover that.

### 29 Nov 2026: what the check is worth, measured with Simulate, and what followed

A working note, as the rest of this file. Each case was run alone, release, 4 threads, in this container. Not a verification of generated G-code (NFR-12).

- **Head `23fab1b` re-run.** `lobed` and `crank_stl` are byte-identical at 1, 2 and 8 threads, `blisk_ball` at 1 and 8, and `blisk_flat` at 8 gives the 4-thread program. The `openchuck-path` integration target: 896 pass and 2 fail, the two inherited failures above. `step_ball` 518.1 s, 95,222 lines, 163 areas. `step_flat` was not timed again.
- **Commit `357c65d`** (not described above): a search given a number of pieces stops as soon as a real tool point is below its acceptance, since the answer can then not be a pass. A failed sample stays failed and a proven one proven; the last level is unchanged.
- **Three tiers compared.** A is `main` (`e24ea63`: the middle and quarter tests of a move only). B is this branch (the proven check, old rule). With the proven check switched off, this branch gives `main`'s Simulate figures on `step_ball`.

  | Case | A: time | A: deepest overcut at a 0.1 mm cell | A: samples beyond one cell | B: time | B: deepest | B: beyond one cell |
  | --- | --- | --- | --- | --- | --- | --- |
  | `step_ball` | 257.3 s | 0.9069 mm | 109,680 of 4,044,878 | 518.1 s | 0.0508 mm | 0 |
  | `blisk_ball` | 63.7 s | 0.0581 mm | 0 | 81.0 s | 0.0556 mm | 0 |
  | `blisk_flat` | 13.3 s | 1.9884 mm | 360,422 | 865.5 s | 0.0522 mm | 0 |
  | `crank_stl` | 2.6 s | 0.0459 mm | 0 | 7.5 s | 0.0459 mm (the same program) | 0 |
  | `lobed` | 2.6 s | not simulated | | 3.2 s | not simulated | |

  At a 0.025 mm cell: `blisk_flat` on `main` 2.0310 mm (4,934,227 of 23,838,407 samples beyond one cell); `crank_stl` 0.0157 mm, none beyond. Tier B was not simulated at 0.025 mm. Simulate counts an overcut only beyond one cell.
- **So `main` cuts into two of the parts, and the proven check hides it at a high price.** Both cuts were traced to the refinement, not to the check, and fixed on branches of their own from `main`:
  - Issue #1009, branch `claude/lane-se-perf-1009-unraisable-jump` (decision 0363's follow-up): a move with no tool found at its middle was kept however far it travelled. `step_ball` then reads 0.0940 mm, none beyond one cell, in 238.8 s.
  - Issue #1010, branch `claude/lane-se-perf-1010-hidden-surface-jump`, stacked on the first: with a flat-bottomed tool on a hidden-surface pass the move test reads nothing for a contact on the tool's straight side, so a far-travelling move is now broken there. `blisk_flat` then reads 0.0522 mm, none beyond one cell, in 10.6 s; at 0.025 mm, 0.0286 mm at 43 samples. A bull nose is measured, not traced (0.0158 mm in a keyway, with and without the rule). The record's follow-up waits for the owner's choice between this rule, the proof, or both.
- **The owner's decision, relayed by the coordinator:** the proven check becomes a per-operation "Thorough gouge check", off by default; off is `main` with the fixes above. Not built on this branch.
- **Corrections to this note.** The "10 deepest are real overcuts" of the flat-end blisk is withdrawn (above). An earlier explanation that `main` keeps long moves because a jump cannot be raised was wrong: the cause was the arm for no tool at the middle (#1009).
- **Subby "Propeller tips" (issue #801), exact contact.** With Exact STEP surface contact on, `main` does not finish in an hour; off, 904.2 s (8,477 lines; Simulate at 0.1 mm: 0.0457 mm, none beyond one cell). Tier B with it off does not finish in an hour. The cause is in the exact drop on rational B-spline faces that close on themselves (issue #1014): a plan is with the coordinator, nothing is built.

### The measurement switches

`se-perf/*.diff` are throwaway patches against the code head `5f66a7d`, not applied in the tree: the dump of every failed final sample and of the refined mesh (`dump-tracing.diff`), the refinement target (`refinement-target-tracing.diff`), the two remedies (`option-b-tracing.diff`, `shortcut-band-tracing.diff`), the timing trace (`timing-tracing.diff`) and the replay through `contact.rs` on the triangles round each pose (`replay-test.diff`, `replay-test-flat.diff`).
