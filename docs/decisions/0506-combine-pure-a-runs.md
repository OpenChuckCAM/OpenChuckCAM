# 0506: Consecutive pure-A moves written as one block (GC-04, GC-07, GC-08, GC-10, GC-17, NFR-06, NFR-07, NFR-12; issue #503; lane A-MOVES)

- **Status:** accepted by the project owner on 3 Nov 2026, including item 6 (the GC-17 reading) and the regenerated first-cut goldens, relayed by the coordinator (decision 0049). Written as 0648; renumbered 0506 at the release of #517 by the Merge Manager (the next number after main's highest when it merges). Originally: Proposed by lane A-MOVES on 2 Nov 2026. Item 1 (build it now, before the air cut confirms the cause; on in both built-in posts; off for a post file without the key) is the owner's choice D1, relayed by the coordinator on 2 Nov 2026.
- **Date:** 2 Nov 2026.
- **Issue:** #503, severity proposal sev3 (Tier 2 bug).
- **Builds on:** [0007](0007-sp-12-z1-conventions.md) (the Z1's feed rule, A-only moves included), [0222](0222-short-moves-minimum-block-time.md) and [0245](0245-short-block-report-and-slowdown.md) (GC-17: Report and Slow down; Merge deferred), [0161](0161-tools-keep-clear-of-the-gripped-length.md) (the end turn at a held region), [0390](0390-helical-finishing-in-rings.md), [0420](0420-rings-for-rest-roughing-and-round-facing.md) and [0497](0497-rings-for-the-simultaneous-spiral.md) (rings), [0241](0241-continuous-rotary-operation-boundaries.md) and [0247](0247-long-operation-rotary-accumulation.md) (counter resets at declared boundaries), the [first-cut tail investigation](0245-short-block-report-and-slowdown.md#first-cut-far-end-tab-underflow-like-motion-at-100-override-oi-993-owner-report-25-oct-2026) (OI-993).
- **Open items:** OI-993 closed on 20 Nov 2026 on the owner's air cut (Verification, below). OI-2015 (a G93 block split by gate 2) is carried by pull request 519.

## Context

The owner sees jerky rotation on the Makera Z1 when a ring is cut (rotary roughing with Rings). The first-cut investigation (OI-993) had already found the likely cause in the published firmware 1.1.2 source: a move that turns A alone reaches the planner with no direction vector (`Robot.cpp:1724`), so the planner skips junction blending for it (`Planner.cpp:172`) and, with `minimum_planner_speed` 0, plans every such block to stop at its end. This is read from source; the installed binary has not been checked against it.

**Where the small steps come from.** From the toolpath, not the post. The continuous forms place a node every **Largest angle step** (`max_angle_step`, default 5 degrees) round each ring (decisions 0390, 0420, 0497), round the end turn at a held region (0161) and round the turn at a face across the axis (0297). The strategy needs the nodes: the depth and whether to cut are decided at each one. The post writes each IR segment as one block and never splits an A move, so a ring at constant depth becomes 72 blocks of 5 degrees at one machine point, all with the same F.

**Measured** on `main` `71eb139` (release CLI, the public Baluster example with its Rough operation switched to Rings; the golden first-cut program):

| Program | Moving blocks | Pure-A blocks | After combining | File size | Estimated time | Rest-to-rest A prediction |
| --- | ---: | ---: | ---: | ---: | --- | --- |
| Baluster Rough in Rings, Z1 | 9,920 | 6,498 (5, 2.5 and 1.25 degrees) in 152 runs | 392 (3,805 blocks in all) | 130,115 to 70,357 bytes | 756.4 s, unchanged | 1,503 s to 581 s |
| Baluster Rough in Rings, LinuxCNC | 9,910 | 6,498 | 392 (3,804 in all) | 145,701 to 80,388 bytes | 756.4 s, unchanged | |
| Baluster Finish (helical), Z1 | 19,077 | 318 | 34 | 599,694 to 596,570 bytes | 841.0 s, unchanged | 70 s to 26 s |
| Golden first cut, Z1 and LinuxCNC | 18,113 and 18,091 | 2,240 in 75 runs | 76 | see the goldens | unchanged | 528 s to 204 s |

The estimated time is the IR's, under the controller's feed rule; it does not change because every combined run has one F. The last column is a prediction, not a measurement: the A-only time if every block starts and ends at rest with the published A acceleration of 360 degrees/s² (firmware config), against one rest-to-rest move per combined block. Every other golden program has no run of two or more pure-A blocks and is byte-identical.

## Decision

1. **The option (D1, the owner's choice, relayed).** A post option `combine_rotary_runs` (GC-04), on in both built-in posts, Makera Z1 and LinuxCNC, so the LinuxCNC simulator checks the same blocks the Z1 runs (GC-10). A post definition without the key reads it as off and writes every step as before. It is built now, before the air cut confirms the firmware cause, so the owner can post one program both ways and compare them on the machine.
2. **What is combined (exact, no tolerance).** In `openchuck-post` (`to_machine_program`, shared by every post), a fed move joins the block before it when, as written: its X, Y and Z words are identical to that block's (the tool stays at one machine point), A moves the same way round, the move is of the same kind, the block before it is also such a move with nothing written between them, and the written F word is the same per-minute value. A rapid, a move that changes X, Y or Z, a different F, a different kind, a reversal, a tool change, spindle or comment line and a rotary counter reset (`RotaryBoundary`, decision 0247) all end the run. Inverse-time (G93) feeds are never combined (no built-in post writes them; a combined G93 block would need a new F).
3. **Direction and A.** A is written absolute and unwrapped (the Z1's A is continuous; the LinuxCNC check machine's A is not wrapped), so a combined block's end A says how far and which way it turns: a whole turn from A0 ends at A360 (or A-360), two at A720. Counter resets happen only at declared boundaries, which end a run, so no reset falls inside a combined block.
4. **The same motion.** Each step of a run turns A about the axis with the tool at the same machine point, so the run sweeps the same circle whether it is one block or many, at the same rate. The IR is not changed: the simulation (which interpolates in machine coordinates), the gouge, keep-out and held-region checks and the estimated time see exactly what they saw before.
5. **Gate 2 (the independent check, GC-08).** `openchuck-gcode`'s comparison, written separately from the post, accepts an IR pose part way along a G-code block only where the block is a fed pure rotation at exactly the pose's written X, Y and Z and the pose's A lies strictly between where the block was last reached and its end, more than the A tolerance short of it. The pose is then compared and timed as the part of the block that reaches it (1% as before), and observers see that part. An inverse-time (G93) block is never split this way, because its F word is the whole block's time. A block that turns past the IR's last pose, stops short of it, goes the other way round, also moves a linear axis, or misses a pose in order, fails. Everything else in the comparison is unchanged.
6. **GC-17 (accepted by the owner with this record).** GC-17 keeps Merge deferred and says a merge, if added, "must use a stated tolerance and the independent model checker". This change reads as such a merge with a stated tolerance of zero: it joins only moves whose written words describe the same motion, and gate 2 checks every IR pose against the combined block. It is not the deferred Merge mode of decision 0222 (joining short moves within a geometric tolerance, OI-932), which stays deferred, and it is not a `short_block_mode`. GC-17's Report and Slow down count the blocks as written: a combined block is one block, and Slow down, if it lowers a combined block's feed, shares the new time among the block's IR segments in proportion to their own times.
7. **NFR-12.** Nothing in the wording says the combined program is safe or checked; generated G-code remains the user's to verify before running on a machine.

## Alternatives not chosen

- **Fewer nodes round a ring in the toolpath.** The strategy needs a node every step to decide depth and where to cut. A single 360-degree IR segment would also break consumers that draw or test the IR in the model frame (the viewport's lines, path checks).
- **An IR transform before the post** (the place decision 0222 named for a tolerance Merge): the same objection, for no gain, since this combine is exact.
- **In the Z1 template only.** A template sees one step at a time and cannot know what follows.

## Documents

- No change to the requirements or the architecture. Item 6 states how this change reads against GC-17's wording; the owner accepted that reading with this record.
- Verification plan: no row change proposed in this pull request; the GC-04 and GC-17 rows' tests gain the cases below.
- The first-cut goldens (`testdata/golden/first_cut/`) are regenerated: only their pure-A runs change.

## Consequences

- `PostOptions` and `ConvertOptions` gain a public field: a breaking change to `openchuck-post` (decision 0048): the family moves to 0.39.0, with changelog entries in `openchuck-post` and `openchuck-gcode`.
- A user's copy of a built-in post made before this change keeps writing every step until the key is added.
- A user template that writes something per fed block writes it once per combined block.
- A feed hold in the middle of a combined block holds part way round, as it would part way along any long move.

## Verification

- `openchuck-post` `tests/rotary_runs.rs`: `req_gc_04_combine_rotary_runs_writes_an_equal_feed_ring_as_one_block` (both posts: 72 blocks to one, the same estimated time, deterministic), `..._is_on_in_the_built_in_posts_and_off_when_a_post_omits_it`, `..._keeps_a_full_turn_going_the_same_way_round` (A-360, a reversed A direction, two turns to A720), `..._splits_where_anything_else_changes` (feed, Z, kind, reversal), `..._does_not_cross_a_rotary_counter_reset`, `req_gc_17_report_counts_the_blocks_as_written_after_combining`, `req_gc_17_slow_down_spreads_a_combined_blocks_time_over_its_segments`.
- `openchuck-gcode` `tests/rotary_runs.rs`: `req_gc_08_replay_accepts_an_exact_combined_rotation` (poses, travel, time and the observed parts), `req_gc_08_replay_refuses_a_combined_block_that_does_not_pass_every_pose` (beyond, short, the other way round, a linear axis moving, a pose off the point, poses out of order, the wrong rate), `req_gc_08_replay_never_splits_an_inverse_time_block` (found by CodeRabbit on pull request 517).
- The CLI's own gate 2 passes on every Baluster program above with the option on (`replay matches the toolpath`, tip 0.0007 mm, the cut time equal to the toolpath's).
- **The owner's air cut (OI-993), 20 Nov 2026.** Build 0.55.0-rc3 (commit `aa73540022c3994e2cf27e350cff6fb47713672b`), Makera Z1, firmware 1.1.3 / ESP32 1.1.3, 100 % override. Evidence: the [status comment on issue #586](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/586#issuecomment-7049066645), from the owner's rc3 test record (steps C-03 to C-07).
  - First-cut program air cut: the far end of the part, the tab and the tail rings ran with smooth motion at 100 % override; the underflow-like motion reported in OI-993 was not seen (C-03).
  - Baluster Rough in Rings, generated twice from the same project: `combine_rotary_runs` on (the built-in Makera Z1 post) gave smooth rotation; off (a copy of the post folder with the option set false) gave significant jerkiness on strings of pure A rotation commands. The owner judged "on" better for the machine. This supports keeping the option on in both built-in posts, as decided; no code or post change.
  - Not verified: neither run was timed; nothing was cut; the cause was not confirmed against the installed firmware source (the read of the published 1.1.2 source in Context stands as a reading, and the physical location of the first report was never found). These stay as notes, not blockers.
  - OI-993 was closed on 20 Nov 2026 on this evidence, by the owner's decision relayed by the coordinator.

## Follow-up, 29 Nov 2026: poses a single written unit of A apart on one block (issue #1023, lane SE-PERF)

**The defect.** Gate 2 (`openchuck-gcode` `compare`) lets one fed block that turns A alone stand for several consecutive IR poses (item 2 of the decision). A pose was taken to lie on the way along the block only when it was more than the A tolerance short of the block's end; a pose within the tolerance was the block's end. At three decimals the A tolerance is 0.001 degree (`Tolerances::for_decimals`), which is also one written unit of A. So in a run whose poses are 0.001 degree apart, the pose before the last was taken for the end, the last pose found no block, and a correct file was refused with "the G-code ends before the IR does". Nothing was written (the export check blocks the file).

It was found on the propeller of issue #801 with Exact STEP surface contact on (the second follow-up of 29 Nov 2026 in [decision 0277](0277-exact-ball-drops.md)): two fed moves in a row from A 1733.559 to 1733.560 to 1733.561 at one written X, Y and Z, written as one block. It does not depend on that part or on exact contact: a path of two such moves is refused on its own.

**The change.** A pose within the A tolerance of the block's end is still the end, unless the next pose lies on the block beyond it: fed, at the same written X, Y and Z, its A beyond this pose's and not beyond the block's end, with no counter reset between them. Then this pose is on the way, compared and timed as the part of the block that reaches it, as any other. Only `compare.rs` changes. The post still combines such runs: the file was right, the check was wrong, and the two-unit block is what item 2 allows.

Not chosen: the post no longer combining a run of single-unit steps. It would have hidden the comparison's rule instead of correcting it, changed programs that are correct, and brought back the short blocks the decision removes.

**Verification.**

- Test, written first and seen failing on `main` at `80e8796` ("2 poses 0.001 apart, one block: the G-code ends before the IR does: group 0 needs a move to tip (0.000, 0.001, 30.000) A 0.002"): `openchuck-gcode` `rotary_runs::req_gc_08_replay_accepts_a_combined_rotation_in_single_written_units`: runs of 2, 3 and 5 poses 0.001, 0.002 and 0.003 degree apart, each written as one block and step by step; every pose is counted, the A travel and the cut time are the toolpath's. On `main` the 0.001 cases fail and the others pass.
- The decision's own tests still pass, among them `req_gc_08_replay_refuses_a_combined_block_that_does_not_pass_every_pose` (a block beyond the last pose, short of it, the other way round, with a linear axis, with a pose off the point, with poses going back, at the wrong rate).
- Suites, release: `openchuck-gcode` (37 tests in 7 targets) and `openchuck-post` (95 in 6) pass; `openchuck-app` 331 library and 677 integration tests; `openchuck-cli` 7, 35 and 50 end to end, each of which runs gate 2 on the programs it writes. No test and no golden file changed. `cargo fmt --check`, `cargo clippy -p openchuck-gcode --all-targets`, `cargo xtask deps`, `licences`, `records` and `trace` pass.
- Not verified: the propeller case's export with this change (it needs the branch of decision 0277's second follow-up as well; reported separately). No machine run. Coverage was not measured in the container (`cargo-llvm-cov` is not installed).
- Generated G-code remains the user's to verify (NFR-12).

Accepted by the project owner on 29 Nov 2026 (relayed by the coordinator, decision 0049).

## Follow-up, 30 Nov 2026: the same run replayed as a binary32 controller holds the words (issue #1070, lane SE-PERF)

Found by the review of the follow-up above, and reproduced. The test that the next pose lies on the block compared the pose's A with the block's end exactly. A replay that holds each word as a binary32 float (the Facing written-motion check's second replay, `openchuck-app` `facing::written::verify_output`) holds A0.005 as 0.00499999989, so the last pose of a run ending there lies a float's rounding beyond the block's end, the pose before it was again taken for the end, and the file was refused with the same message. Only a file with a Facing operation is replayed that way; a file without one is checked by the decimal replay alone, which the follow-up above corrected.

**The change.** The block's end and the next pose are compared at the written decimals of A (`Tolerances::a_decimals`), as the block's X, Y and Z already are (decision 0646). The tolerance checks on every matched pose are unchanged. `crates/openchuck-gcode/src/compare.rs` only.

**Verification.**

- Test, written first and seen failing on the follow-up above ("5 poses 0.001 apart, one block: the G-code ends before the IR does: group 0 needs a move to tip (0.000, 0.003, 30.000) A 0.005"): `rotary_runs::req_gc_08_float_replay_accepts_a_combined_rotation_in_single_written_units`, the same nine runs through the binary32 replay.
- Suites at `03251dc5` with the change: `openchuck-gcode` 38 tests and `openchuck-post` 95 pass (debug); `openchuck-app` 331 library and 677 integration tests and `openchuck-cli` 7, 35 and 50 end to end pass (release). The decision's refusal tests are among them. No golden file changed. `cargo fmt --check`, `cargo clippy -p openchuck-gcode --all-targets`, `cargo xtask deps`, `licences`, `records` and `trace` pass.
- Not verified: a posted file with a Facing operation and such a run, end to end. No machine run. Coverage was not measured in the container.
- Added after acceptance, 1 Dec 2026: merged with `main` at `caad9af4` and the follow-ups of decision 0277 into one change (commit `bd83ca0b`): `openchuck-gcode` and `openchuck-post` pass (debug), `openchuck-app` 375 and 695 and `openchuck-cli` 7, 37 and 51 pass (release). The propeller of issue #801 with Exact STEP surface contact on (no Facing operation, so the single-precision replay does not run on it) is written, 27,612 lines; no posted file with a Facing operation and such a run was tried. Raw output: [docs/archive/0277-combined-exact-step-faces/](../archive/0277-combined-exact-step-faces/).
- Added after acceptance, 3 Dec 2026: merged again, with `main` at `f62e8f2d`, at family version 0.87.0 (commit `aa49cee6`): `openchuck-gcode` and `openchuck-post` pass (debug), `openchuck-app` 399 and 721 and `openchuck-cli` 7, 41 and 51 pass (release). The propeller of issue #801 with Exact STEP surface contact on is written, 39,121 lines. Still not tried: a posted file with a Facing operation and such a run. Raw output: the `3-dec-` files of [docs/archive/0277-combined-exact-step-faces/](../archive/0277-combined-exact-step-faces/).
- Added after acceptance, 3 Dec 2026, at the release merge: merged with `main` at `4eaa80f4`, at family version 0.89.0 (commit `4a17a981`): `openchuck-gcode` and `openchuck-post` pass (debug), `openchuck-app` 402 and 724 and `openchuck-cli` 7, 42 and 51 pass (release). Raw output: the `0-89-0-` files of [docs/archive/0277-combined-exact-step-faces/](../archive/0277-combined-exact-step-faces/).
- Generated G-code remains the user's to verify (NFR-12).

Accepted by the project owner on 30 Nov 2026, relayed by the coordinator (decision 0049).

## Follow-up, 6 Dec 2026: the blisk's refused simultaneous finish was the same defect (issue #916, OI-2233)

- **Status:** Accepted by the project owner on 11 Dec 2026 (proposed on 6 Dec 2026). It records a cause and adds a test; it changes no rule of this decision and no product code.

**What was reported.** On `main` at `d1674b7` (0.63.0) the Makera Z1 program of the STL blisk's simultaneous finish in the axial pattern was refused by gate 2 with "line 180683: rotary counter reset is not at a reached declared boundary or does not match the controller", while the LinuxCNC program of the same toolpath was written and its replay matched ([decision 0695](0695-finishing-edges-points-and-ramps.md), Context; OI-2233).

**The cause.** Not the post's counter reset, and not the toolpath: the defect of the follow-up of 29 Nov 2026 above (issue #1023). At X 18.616 the toolpath turns A by single written units (A 581.971, 581.972, 581.973, segments 158239 to 158241 of 181,240). The Z1 post writes feeds in units a minute and wrote both turns with the same F word (F4.22, three significant figures then), so it combined them into one block `A581.973 F4.22`, as item 2 allows. Gate 2 took the pose at A 581.972, one written unit and so within the A tolerance of the block's end, for the end; every later pose was matched one move late, and the walk met the only counter reset, after the final retract (line 180683), while the toolpath still expected a pose, with no reached boundary before it. The LinuxCNC post writes these moves in inverse time (G93), which it never combines, so its file was never affected. The post was right in both files.

**On `main` now.** The comparison's correction of 29 Nov 2026 accepts such a block. Separately, feeds are now written to four significant figures, so these two turns get different F words (F4.215 and F4.221) and are no longer combined. Either change alone lets the blisk's program be written. No code changes here.

**Verification.**

- Reproduced at `d1674b7` with a release build of `openchuck-cli` in a Linux container (4 cores): a project made with the command line from `testdata/stl/blisk.stl` (`setup --stock cylinder=42,52,-1 --material oak`, the Makera Z1), the 3 mm ball of `testdata/examples/blisk-start`, and an operation file with strategy `simultaneous_finishing` and `pattern = "axial"`, all else at its defaults; `openchuck-cli regenerate P --post makera-z1 --tool-numbers keep --out P/out --acknowledge-partial-path --acknowledge-collision-warnings` refused the file with the message above (2 min 34 s). A throwaway instrumented copy of `compare.rs` at that commit, outside the repository and since deleted, showed the reset met with no reached boundary and the first mismatched pose at A 581.972 against the block `A581.973`.
- The same project on `main` at `1798595` (0.90.0), release: the Makera Z1 file is written, "183410 moves; replay matches the toolpath (tip 0.0009 mm, A 0.0005 deg; cut 12761.1 s, toolpath 12759.1 s)", with one counter reset, after the final retract.
- Tests, in `crates/openchuck-app/tests/blisk_rotary_reset.rs`, on the blisk's own moves copied at full precision from the refused toolpath (segments 158231 to 158325: down from the clearance, along the pass through the run of single units, and out to the clearance, where the Z1 post drops the whole turns):
  - `blisk_rotary_reset::req_gc_09_req_gc_10_the_blisk_axial_finish_replays_with_both_posts`: both built-in posts write the moves and each replay matches them, with the toolpath's A travel; the Z1 file has its one counter reset.
  - `blisk_rotary_reset::req_gc_09_the_blisk_combined_run_of_single_units_replays`: today's Z1 file with the two turns combined as the post wrote them at `d1674b7` (`A581.973 F4.22`) is accepted, with the same poses and A travel as the file with them separate. Seen failing with `compare.rs` as it was at `d1674b7`, with the issue's message ("line 108: rotary counter reset is not at a reached declared boundary or does not match the controller"), and passing on `main`. Each test takes under 0.1 s.
- Not verified: a whole-blisk test in the suite (one regeneration takes over 2 minutes in a release build, so the two tests take the blisk's moves at the place that failed instead); a machine run. Generated G-code remains the user's to verify (NFR-12).
