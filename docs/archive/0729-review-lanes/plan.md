# The Thorough gouge check and the slow cases: options and proposed plan

**Goal (the project owner's):** fast, highly accurate toolpath generation, with fast, accurate checks. Neither is traded for the other.

**Status:** a proposal from lane SIMUL-EDGE, 29 Nov 2026, for the owner through the coordinator. Lane SE-PERF reviewed the draft and agreed with its corrections folded in (11:03Z). Its agreement covers only what touches its own measurements: it has not seen the three lane reports. Nothing in it is built or pushed as product code. The owner approves the plan before any step starts. SE-PERF's change A (`claude/lane-se-perf-1014-closed-piece-split` at `dabdb2a8`) and the #1009 and #1010 branches stand, as already agreed. Nothing here verifies generated G-code (NFR-12).

**Sources** (all in this folder; each lane worked independently and read-only on `claude/lane-simul-edge-se2-review-snapshot` at `6b7c7100`, and file:line references are to that commit):
- lane A, the review (`lane-a-review.txt`);
- lane B, the brainstorm (`lane-b-brainstorm.txt`, `lane-b-evidence.txt`, and the prototype);
- lane C, single contact and side cutting (`lane-c-single-contact.txt`, `lane-c-evidence.txt`);
- SE-PERF's #1014 profile (`docs/archive/0277-issue-1014-closed-piece-split/` on its branch);
- SIMUL-EDGE's own counts (decision record SIMUL-EDGE-1, Verification (SE-2), on the unpushed docs branch).

**How to read the numbers:**
- *Measured* means it was run.
- *Estimated* means it was derived from counts or the code.
- *Busy* means other jobs shared the machine. Busy times give ratios, not benchmarks; counts are exact.

## 1. The plan in brief

1. **Ship SE-2 as built.** The Thorough gouge check stays off by default, with cancel within one query. Add only the waste fixes that keep every verdict, proven byte-identical (step 1).
2. **Next pull request: fix the two faults that make the proof fail moves it cannot cure.** Both lanes found both faults independently. Neither change alters the measure.
   - On a STEP part, place a flat end or bull nose on the surface it is checked against.
   - With a flat end, read the cut where the tool really touches.
   - Then time the slow cases on an idle machine with the check on, and settle the flat-tool wording from those times (step 2).
3. **In parallel: SE-PERF's STEP drop and query costs (#1014).** Byte-identical only where a change is byte-identical by construction. Otherwise changes are shown to be within the drop tolerance, and goldens may move for OI-2285 with the owner's agreement (step 3).
4. **The measure question.** It goes to the owner with a spike: a much cheaper proof is possible in either measure, and the independent checker's own measure is the simpler of the two. The owner's answer decides whether the check can be on by default (step 4).
5. **The rest, in the chosen measure:** how a failed move is retried and how spacing is chosen (step 5).

## 2. Where the lanes agree, differ, or do not know

### Agreed by two or more lanes

| # | Finding | Lanes | Evidence (marked) |
| --- | --- | --- | --- |
| F1 | On a STEP part, a flat end or bull nose is placed on the import tessellation (up to 0.043 mm off on blisk.step) but checked against one refined to 0.0031 mm. Simultaneous finishing's exact contact is Ball only (`simultaneous.rs:527-529`, `contact.rs:64-68`). So 26 to 41% of moves already rest too deep for the check, and halving cannot cure that. | A1, B4.3, C | Measured: at their first poses 26.1% deeper than 0.0069 mm (B); a real point deeper than 0.005 mm on 41% (C); failed moves 36% (C) and 44% (B). Measured with the existing outline drop: failures 0.8% (C); median queries per visible move 62 → 30 (A). |
| F2 | With a flat end, the fitter between rests reads the wrong point, so moves that plainly gouge pass it. On hidden passes it reads the rest point's depth inside the tool, which is 0 at the rim (`simultaneous.rs:2996-3001`, `hidden.rs:526-533`); on visible passes it reads the drive point's normal. With the check off they are kept; with it on, the proof spends most of its time rejecting them. | C, B5 (candidates are real cuts), A4 (rim cuts) | Measured (C): failed moves are 68 to 85% of check time on blisk_flat; 2,550 of 2,551 failing hidden moves were caught by reading at the contact. SE-PERF's #1010 removes the moves the fitter cannot judge. It is a rule, not a better reading: with a flat-bottomed tool on a hidden pass, a move longer than the cutting radius is not fed, and the pass breaks and is linked. Same 0.0522 mm at 0.1 mm cells, 10.6 s idle with the check off; 0.0286 mm at 0.025 mm cells. Samples with more than 0.1 mm left: 405,081 against main's 396,382 and tier B's 402,849 (measured, SE-PERF). |
| F3 | The proof spaces samples by first-order travel: 0.01 mm at level 0, with A's whole arc counted (`simultaneous.rs:263`, `3422`). That is why a move asks 26k to 35k queries: inside the design, not a runaway. | A4, B §2, C | Measured: counts (A, B, SIMUL-EDGE). Estimated (B): a second-order turn bound gives about 0.6 mm stretches, 158,299 against 10,192,877 level-0 samples. |
| F4 | Both B's separation test and C's shrunk-tool drop are proofs in the independent checker's measure (decision 0255 `Geometry::clearance`), far cheaper per pose or stretch than the tool gap. | B3.1, C form B | Measured: B, about 240× faster on blisk_flat's 108k moves (busy, one thread against the product's thread time) and about 200× on step_flat's first 2k. C, 92,179 of 92,179 poses agree with the checker, about 20 µs each. Estimated: C as a move check, 7 to 54× less check time. |
| F5 | Both measures differ from tier B's measure C, which the owner chose on 26 Nov (SIMUL-EDGE-1 Q2): on a small share of moves, and most at sharp rims and sharp part edges. | B3.1, C(2a) | Measured: B, they disagree on 391 + 19 of 107,999 moves (0.4%). Derived for a plane and a 90° edge (C): up to about 1.41 in either direction. |

### Found by one lane, and not contradicted

- **Wasted search (A2).** The gap search keeps splitting after it can no longer prove anything: once `best < accept` (`gap.rs:2211-2216`). About 526 of 900 s of gap CPU on STEP (measured, busy).
- **Redundant queries (A6, A7).** The own-growth stretch query is redundant: 38% of queries on the STL, and only 26 of 9,182 stretches were proven by it alone. The stretch is also asked twice on entering the finest level: 2 to 3%.
- **Retries and narrowing (A5, A8).** Halvings retry a spot that has already failed: 15% of queries on the STL and 69% of failed-proof queries on STEP. A failed sample is narrowed to `GAP_ACCURACY` after its answer is known: about 20% of gap CPU on the STL.
- **Refinement under a lock (A10).** The 104 s refinement runs under a mutex that every other thread waits on.
- **STEP drop costs (SE-PERF #1014).** Baseline: a drop on step_ball is 88 µs and 34 cells; on the Subby tips it is 260 times that.
  - *Cause 1, the closed Bézier piece,* is removed by change A (pushed, `dabdb2a8`, no pull request). It was also an accuracy defect: a raised drop leaves the tool above the surface (0.72 mm in the cell sampled), so material is left, never cut.
    - Face-finding drops only: 22.9 → 4.3 ms.
    - Drops raised to a bound: 27% → 2.5%. Searches stopped at the 4,096-cell cap: 4,098 in 7,480 drops → 95 in 12,301.
    - With A, seeding drops take 2.3 to 3.3 ms and refinement drops 5.7 ms. Main never reached those steps in 10 minutes, so there is no before figure.
    - A alone is not enough: the counting run with A was stopped at 1,724 s, still refining. A plain build with A, exact contact on, is running (SE-PERF).
    - It changes output on any part with a B-spline piece that bends more than half way round; step_ball is byte-identical.
  - *Cause 2 (OI-2286)* is a repeated seed drop: 47% of ball drops. Byte-identical by construction.
  - *Shank clearance with exact contact on (issue #1017, sev3, milestone 2026.2; traced by SE-PERF at `8340392b`, not fixed).* `Plan::shank_clashes` (`simultaneous/hidden.rs`) drops the cutting ball and the body on one line. It calls a clash when the body rests more than `SHANK_SLACK` × tolerance (0.001 mm) above the ball.
    - With exact contact on, the ball is dropped on the exact faces but the body (no exact drop) on the tessellation. So the comparison measures the two surfaces' own difference: in the first 100,001 calls, never beyond 0.02 mm either way, and over 0.001 mm in 14,842 (15%).
    - On the Subby tips the path breaks at 3,214 places for "shank clearance" with exact contact on, against 0 with it off. Seeds are lost, the path is broken and linked, and the surface is left uncut. This applies to any STEP part with exact contact on and a shank wider than the cutter.
    - The sibling test near `hidden.rs:1048` (`b.offset <= c.offset + slack`) compares the same way.
    - It sits in the same function as OI-2286. One change could settle both: reuse the seed's contact, and compare like with like (both drops on the same surface). Unlike OI-2286 alone, that change is not byte-identical: it restores the uncut surface with exact contact on.
    - Trace: `docs/archive/0277-issue-1014-closed-piece-split/subby-shank-check-trace.txt` on `claude/lane-se-perf-1014-closed-piece-split` at `8340392b`.
  - *Cause 3 (OI-2285),* trim bounds taken over the whole patch, is 74% of drop time after A. That is its share, not a measured gain. It can move contacts within the drop tolerance (0.0001 mm) on any STEP part with B-spline faces.
  - *Cause 4 (OI-1111):* no normal cone for rational patches. It needs a derivation and a proof test.
- **Check-off STEP time (B4.1).** With the check off, STEP time is in `nurbs_ray` Newton solves started from every grid point.
- **Single contact (C).** Placement already uses one contact point; nothing assumes both corners are down. The owner's single-contact idea applies to the fitter's reading (F2).

### Where the lanes differ

There is no contradiction; the lanes differ only in emphasis.
- A treats the cost as mostly waste inside the proof plus F1.
- B treats it as the first-order spacing (F3), and the measure.
- C treats it as the fitter (F2), plus F1.

The three fit together: F1 and F2 make the proof fail moves it cannot cure, and F3 makes each failure expensive.

### Not known

- Whole-job idle times for step_flat with any fix: no STEP run went to its end.
- The Subby tips: the three review lanes did not run them (no public model). SE-PERF did:
  - main with exact contact on: not finished at 1 h (2,067 MB);
  - exact contact off: 904.2 s, Simulate at 0.1 mm 0.0457 mm, none beyond one cell;
  - tier B with exact contact off: not finished at 1 h;
  - with change A, exact contact on (main `f6b9a5b`, plain build, 4 threads, alone): finished in 3,261 s, 20,017 lines, against 904.2 s and 8,477 lines with exact contact off (3.6 times). Simulate at 0.1 mm: 0.0442 mm deepest, none beyond one cell.

  Main with exact contact on was stopped unfinished at 3,600 s, so the comparison with change A is weak. No run with the Thorough check on and exact contact on exists.
- Bull nose and ball for F2 and F4: not measured.
- Whether C's experiment E2 is sound as a rule at mesh edges and at leans near 90°.
- The true size of the 0.04 to 0.05 mm residual overcut, which is at the simulation's resolution.
- Whether each waste fix is byte-identical in practice, and the combined saving, since the shares overlap.
- The 1.41 relation beyond the plane and the 90° edge.
- B's prototype is flat end only, and its turn bound takes the part's reach plus the tolerance, not yet the shift over the stretch.

## 3. Options

| Option | What it proves | Accuracy | Speed | Risk | Tests against the checker (0255) | Programs and goldens | Owner decision? |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **O1** Waste fixes that keep verdicts: A2, A6, A7, OI-2286 | The same as today | Unchanged | Measured shares: A2 about 58% of STEP gap CPU; A6 38% of STL queries; OI-2286 46% of ball drop time. Combined: not measured | Low, if verdicts are identical | Byte-identical G-code with the check on and off on six cases; the existing suite | None | No |
| **O2** Place a flat end or bull nose on STEP on the checked surface: the outline drop (0338), or the refined mesh for a bull nose (OI-1350) | Nothing new; it removes resting poses too deep to prove | Better: placement within the faces, not up to 0.043 mm off, also with the check off if applied always | Measured, partial: failures 36% → 0.8%; queries per move 28 → 13. The drop costs 196 µs against 9 µs. Whole job: not measured | Medium: the outline drop was off by default over generation limits (OI-835, OI-1351) | `Geometry::of_faces` clearance at the resting poses; Simulate | Change on STEP with flat or bull-nose tools; goldens re-recorded (SIMUL-EDGE-1 Q5) | Yes: check-on only, or always (Q-PLACE) |
| **O3** The fitter reads the cut at the face the tool rests on (C's E2), with or without #1010's break | Nothing (sampled); it keeps the fitter from handing on gouging moves | Measured, check off: blisk_flat 1.9884 → 0.0522 mm | Measured: check off +2 s (12.6 → 14.9 s, busy); check on 3,483 → 539 s (busy), 213 s idle with E2 | Medium: a facet's normal at mesh edges; ill-conditioned near 90° lean | Simulate; the checker's clearance at sampled poses of kept moves | Change for flat and bull-nose tools; goldens re-recorded | Yes: it touches Q-1010 (variant 3) |
| **O4** A cheaper proof in measure C: second-order stretches (B3.3), then per-triangle slabs (B3.2) | The same as today | Unchanged | Estimated: 158k stretches against 10.2M samples. Not built | Medium: the slab clip rule must match `gap.rs` exactly | `face_gap`, the decision 0211 counterexample, the 0255 closed forms | Few: only near rounding | No, if the measure is kept |
| **O5** A proof in the checker's measure: B3.1 separation, or C form B shrunk-tool drops | The checker's `clearance` over every pose | Different: stricter at sharp part edges, laxer at sharp tool rims by up to about 1.41 (derived) | Measured: prototype about 200 to 240× (B); 20 µs a pose (C). Estimated as a move check: 7 to 54× (C) | Medium: a new method; needs a fixed rounding margin and a depth for warnings | `clearance` property tests; plane certificates; 0211 and 0255 cases | Moves change where the measures differ (about 0.4%) | **Yes: Q-MEASURE (SIMUL-EDGE-1 Q2)** |
| **O6** Retry differently: stop at a repeated spot (A5), stop narrowing (A8), or lift until it passes (B5) | The same proof; different listing or cutting | Lifting cuts where it leaves out today | Measured shares: A5 15% (STL) and 69% (STEP failed-proof queries); A8 20% | Medium: it changes what is listed | The checker on kept moves; the listed areas | Yes | Yes for lifting |
| **O7** STEP speed: #1014 change A (done), OI-2286, OI-2285, OI-1111; refinement outside the mutex (A10); `nurbs_ray` seeded from the mesh hit (B4.1) | The same proof | Change A also removes raised drops, so less material is left | Measured: face-finding 22.9 → 4.3 ms a drop. The rest: estimated shares | Low (OI-2286) to medium (OI-2285, OI-1111) | Per change: byte-identical only for OI-2286 (by construction). Otherwise the exact-drop tests against brute force, the work-budget test, and goldens compared, with any difference shown to be within the drop tolerance. A10 and B4.1 are not SE-PERF's, and their byte-identity is unvouched | A changes parts with closed B-spline pieces; OI-2285 and OI-1111 may move goldens within 0.0001 mm | Yes for OI-2285: Q-1014-C and Q-1014-TARGET |
| **O8** Spacing from local curvature when creating the path (the owner's idea), with the proof unchanged | Nothing by itself | Unchanged | Not measured | Low | Clearance at the decision 0133 stations | Yes | No |

## 4. Recommended order, with exit criteria

**Step 1: SE-2 ships.**
- *Scope.* Lane SIMUL-EDGE, work branch `claude/lane-simul-edge-se2-proven-check`, one draft pull request when the coordinator releases it. The setting as built, with cancel, plus O1 items that are byte-identical.
  - A7 and A6 are local to `MoveCheck`.
  - A2 is in `gap.rs`.
  - OI-2286 is in SIMUL-EDGE's files. The coordinator assigned it to SE-2 under O1 (29 Nov 2026, 11:12Z), to keep two branches out of the same code; SE-PERF supplies its counting-surface test and the seed-drop evidence.
  - #1017, the shank-clearance comparison with exact contact on, goes with OI-2286 (the coordinator, 12:40Z) as a separate commit with its own test.
    - The test compares like with like on the same surface: a public STEP case with a shank wider than the cutter if one exists, otherwise a case built in code.
    - It restores uncut surface, so it is NOT byte-identical. It is kept out of O1's byte-identical claim, and the pull request and the record say so.
    - Goldens on STEP parts with a shanked tool may move, under Q-1014-C-style approval. Test: a counting surface (no line dropped on twice for one seed) plus byte-identical programs.
- *Exit.*
  - Byte-identical G-code with the check off and on, on the six cases, before and after O1.
  - The full suite and the xtask checks pass.
  - The guide's "to be decided" cells are filled from step 2's numbers, or the pull request waits.
- *No change of measure.*

**Step 2: O2 and O3.**
- *Scope.* One pull request; the coordinator assigns the lane (SE-PERF already holds #1010). It merges after SE-2.
- *Exit.*
  - Simulate on blisk_flat and step_flat, check off: deepest overcut no worse than the one-cell resolution, and material left unchanged.
  - The checker's `clearance` at sampled poses of every kept move.
  - On STEP, `Geometry::of_faces` at the resting poses.
  - Goldens re-recorded under Q5.
  - Idle whole-job times for the six cases, off and on.
  - The E2 and #1010 comparison (the coordinator, 11:12Z): material left at the same counts and cell, SE-PERF's two-blade test and its flank test. Q-1010 stays as answered (c) until these results are in.
- *No change of measure.*

**Step 3: O7.**
- *Scope.* Lane SE-PERF, in parallel with steps 1 and 2.
  - Change A is done.
  - OI-2286 is built by whichever lane is agreed.
  - OI-2285 waits for the owner's answer, with goldens re-recorded if they move.
  - OI-1111 only if still short of the target.
  - A10 and B4.1 have no owner yet.
- *Exit.* Byte-identical where the change is byte-identical by construction (OI-2286). Otherwise the exact-drop tests against brute force, the work-budget test, and the goldens compared, with any difference shown to be within the drop tolerance. A complete Subby run with exact contact on.
- *No change of measure.*

**Step 4: the measure spike, then Q-MEASURE.**
- *Scope.* A spike branch (`spike/...`, never merged) building:
  - O4's second-order stretches in measure C;
  - O5 (B3.1, or C form B) on the same flat-end mesh case, then the ball and bull nose.
- *Exit.* Property tests against `face_gap` (O4) and `clearance` (O5), including the 0211 counterexample and the 0255 closed forms, with the 1.41 relation shown or refuted. The owner then answers Q-MEASURE.
- *The owner decides the measure here.*

**Step 5: O6 and O8.** In the chosen measure, after step 4.

## 5. How this settles the open questions

- **Q-1010** (variant 3, the blunt rule, with the check off; the proof with it on).
  - O3 fixes the same blindness at about 2 s on blisk_flat with the check off, without blunting.
  - The proposal: the owner revisits Q-1010 once step 2's Simulate results are in. Variant 3 stays the fallback if O3 is not sound enough at mesh edges.
  - If step 4 makes the proof cheap enough, the check could be on by default, and the split falls away.
- **Q-THOROUGH-FLAT** (no time limit, a work limit, the wording).
  - Today's numbers come from the two faults. The answer waits for step 2's idle times.
  - The work-limit question (c1 or c2) stays with the owner. Lane A's counts put the worst move inside the design at 26k to 36k queries, so a per-move budget is the right unit if one is still needed after step 2.
  - Cancel within one query is built.
- **The progress ticket (#1001).** Unchanged: "pass k of N" belongs in the #1001 plan. A predicted time is meaningful only after step 2.
- **The draft-mode ticket.** The default (check off) is the fast mode. Step 2's O2 and O3 make it more accurate at about the same cost. A separate draft mode needs no new check.

**Owner questions this plan raises:**
- **Q-MEASURE:** SIMUL-EDGE-1 Q2, measure C or the tool-side measure, with the 1.41 factor and the 0.4% disagreement. Asked after step 4.
- **Q-PLACE:** O2 with the check on only, or always. **Answered C by the owner on 29 Nov 2026 (relayed):**
  - O2 is built for the check-on case, with the switch to "always" kept separate and easy to flip.
  - Idle whole-job times for the six cases, off and on, with O2 in both modes (a local build for "always"), go to the owner, who then decides "always".
  - "Always" is not on by default before that.
- **Q-O2, the placement for the check-on case:** (i) the exact outline drop, or (ii) the refined tessellation the check measures. Both were measured on 29 Nov 2026. The owner answered C (relayed): investigate first. The two unexplained samples of (ii) (−0.0164 mm, and one at +18.6 mm) are traced, and (ii)'s per-drop time is measured with the mesh built beforehand, before the owner chooses. Nothing for O2 is built until then.
- **Q-1010:** revisited after step 2, if E2 is sound and leaves less material.
- **Q-THOROUGH-FLAT:** after step 2's idle times.
- **Q-1014-C:** may STEP programs change within the drop tolerance, for OI-2285?
- **Q-1014-TARGET:** the drop's speed target (2 times the tessellation baseline, OI-835).

## 6. Runs still needed

- Idle whole-job times, check off and on, for lobed, crank_stl, blisk_ball, step_ball, blisk_flat and step_flat: after step 2, at the final head.
- step_flat with the check on, to its end. It needs a session with no 2-hour command limit, or step 2 first.
- The Subby tips with the Thorough check on and exact contact on, and again after the shank-clearance fix. Needs SE-PERF's setup, or the owner's model.
- E2's material left at the same counts as #1010 (samples with more than 0.1 mm left; #1010 405,081, main 396,382), and its overcut at 0.025 mm cells. If E2 keeps the long moves, still reads 0.05 mm and leaves less, it is the better default, and Q-1010 (c) goes back to the owner.
- E2 on SE-PERF's two-blade test `simultaneous_hidden::req_op_12_req_op_20_a_flat_end_is_not_fed_through_a_blade_on_a_hidden_pass` (0.1372 mm on main). SE-PERF's own flank test left 0.4178 mm there, and splitting instead of breaking left 0.1440 mm; E2's 0.0522 mm differs from both and needs this test.
- Bull nose and ball, for O3 and O5.
- O1's byte-identity and its combined saving.
