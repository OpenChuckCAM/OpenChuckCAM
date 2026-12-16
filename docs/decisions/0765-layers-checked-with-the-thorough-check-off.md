# 0765: Limit tool load's layers are checked with the Thorough gouge check off, a lone point is no proven pass, and the soundness test reads every pose (OP-29, OP-12, OP-20, OP-04; issues #1173, #1193, #1200)

- **Status:** Accepted by the project owner on 2026-12-16, relayed by the coordinator (decision 0049). Originally: Proposed on 16 Dec 2026.
- **Date:** 16 Dec 2026.
- **Issues:** [#1173](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1173) (Limit tool load's layers are not checked with the Thorough gouge check off), [#1193](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1193) (no test shows that face turns are really checked), [#1200](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1200) (the soundness test passes when poses time out).
- **Requirements:** OP-29 (Limit tool load), OP-12 (never cut into the model beyond the tolerance), OP-20 (hidden surfaces), OP-04 (face turns), NFR-06 and GC-07 (determinism), NFR-12. `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Builds on:** [decision 0755](0755-limit-tool-load-on-in-new-operations-and-proven-layers.md) (accepted; layers proven with the Thorough check on), [decision 0752](0752-thorough-check-by-separation-on-by-default.md) (accepted; the proof by separation and its soundness test), [decision 0729](0729-continuous-seed-and-whole-tool-clearance.md) (accepted; the Thorough gouge check), [decision 0698](0698-managing-tool-load.md) (accepted; Limit tool load).
- **Open items:** adds OI-2358. No project schema number, no library version change.

## Context

Limit tool load (decision 0698) makes layers: each layer point is a station of a finishing pass raised along the tool's axis by a non-negative height. Decision 0755 proves each layer move with the Thorough gouge check on. With the check off nothing tested them (#1173).

Why they were thought safe: a supported tool's profile never narrows from the tip upwards (`RevolvedProfile` refuses an undercut tool, test `req_tl_03_monotone_rule_rejects_a_turn_back_naming_the_segment`), and a shank narrower than the cutting part is modelled as a cylinder of the cutting radius. So the raised tool lies inside the column the tool at the pass sweeps along its own axis. Where a pass is made by dropping the tool along that axis from outside the stock, as in rotary roughing and helical, axial and indexed finishing, nothing of the part is in that column (the drop would have stopped on it), so no layer can cut the part. Simultaneous finishing also cuts hidden surfaces (OP-20): passes under an overhang, reached sideways. Over those the column runs into the overhang, and a layer there can cut it.

Writing the face-turn test of #1193 found a defect with the check on: where two moves in a row of a simultaneous track are left out, the lone point between them was kept as a pass of its own, marked proven. Assembly plunged the tool to it and lifted it off: the point was proven by no move, and in the test it sat 0.18 mm inside the part.

#1200: the soundness test of decision 0752 read the poses of each proven move one after another with a 10 s deadline each, and stopped at the first that ran out; the case then passed with the rest unread, and nothing said so.

## Decision

1. **With the Thorough gouge check off, simultaneous finishing tests each layer move at its two ends and its middle** (#1173). At each pose the cutting part, and the shank where it is wider (on its own, as a flat cylinder from where it starts upwards, not as one cylinder of its radius down to the tip, which would meet the walls of a groove the cutting part fits in), is asked the surface's proven gap query (`SurfaceSource::tool_gap`, read down to 1.25 times the allowance, the bound the Thorough check uses). A move with a pose deeper than the allowance is left out and its layer breaks there, as decision 0755 item 2 does with the check on: the pieces either side are kept, and a Tool load warning says how many layer moves were left out and where the first is: "there the part stands over the pass along the tool's axis. The next layer or the pass itself cuts that stock, so the load there may be above the limit". The passes themselves, and everything with the check on, are unchanged. Three poses are not a proof of the whole move (between them a corner of the part can still be met); the check-off path has never proved its moves, and this keeps it as it is for passes, with the gap query rather than a drop, so a layer in the open is never left out for what stands over it far away.

   ![A layer point over a pass in the open, and one over a pass under a lip](0765-layers-checked-with-the-thorough-check-off.svg)

2. **Tool profiles** (#1173, its second criterion): no supported profile narrows above the cutting part (above), and the check measures the cutting part and any wider shank, so every profile the tool library accepts is checked; none needs a separate rule or warning.
3. **Other strategies' layers stay as they are**: their passes are dropped along the tool axis from outside, so the argument above holds for them. No test on an overhanging part shows it yet: OI-2358.
4. **With the Thorough gouge check on, a piece of a simultaneous track needs two points** (#1193). A lone point between two moves left out is dropped, not kept as a pass. With the check off, nothing changes. Where the check then leaves no pass at all (a part whose every move fails, such as a wall thinner than the layer all round, whose path before was only such lone points), the operation is refused with why: "the Thorough gouge check could prove no move of simultaneous finishing clear of the part, so nothing is cut: " and the thin-wall or gouge warning, rather than assembly's bare "the strategy produced no cut for this selection".
5. **The soundness test reads every pose of a proven move on its own, within a budget of work, not a deadline** (#1200). Each of the 25 poses is read in parallel by the checker with at most 200,000 pieces; one that does not settle in that is counted *unsettled* (not passed and not failed) and printed with its interval, and the others are still read. The run fails if any pose is read deeper, if more than 5% of the poses read are unsettled, or if no pose was read. A panic in the checker fails it, as before. A budget gives the same answer on every machine, where a deadline does not. The 24 cases come from a fixed seed.

```mermaid
flowchart LR
  R["Relief: passes and layers"] --> C{"Thorough check?"}
  C -- on --> P["Prove each layer move (decision 0755)"]
  C -- off --> G["Gap query at the ends and middle of each layer move"]
  P --> K["Keep the moves that pass, break the layer at the others"]
  G --> K
  K --> W["Tool load warning: how many left out, where the first is"]
```

## Alternatives considered

- **Drop the tool from far along its axis at each layer pose** (the first form tried). It needs no gap query, but it is wrong both ways: over a pass under a lip it rests on the lip whether or not the layer reaches it, so it left out layers that were clear (on the dovetail test below, layers clear in fact were left out, with a warning).
- **Make no layers over a pass the drop does not reach from outside** (the issue's second option). Simpler, but it leaves every hidden-surface pass unrelieved, where only the few layer moves in the overhang need to go.
- **Prove the layer moves with the check off as with it on.** That is the Thorough check's cost, which the user turned off.
- **Fail the soundness test on any pose that does not settle.** The issue warns it would be flaky; a budget makes it deterministic, but a threshold on the share keeps a change of the checker's speed from failing the run on one pose.

## Consequences

- **Code:** `openchuck-path`: `simultaneous.rs` (`Plan::layer_check`, `Plan::layer_pose_clear`, `Plan::shank_disc` and `hidden::shank_disc`, `layers_under_the_part_warning`; `proven_layers` takes whether its pieces are proven; `Plan::keeps` in `track_passes`); `load_relief.rs` (`blend` is crate-visible). No public API change.
- **Programs:** with the check off, a simultaneous program with Limit tool load changes only where a layer move would cut into the part, which is now left out with a warning. With the check on, a program changes only where a lone point was kept: one plunge and retract less; an operation whose path was only such points is refused with why. Goldens are unchanged (Verification).
- **Generation time:** three gap queries per layer move with the check off; the dovetail case below runs in about 8 s in a debug test build with them.
- **NFR-12:** no warning is not a statement that a layer or a program is safe; the program is the user's to verify.

## Verification

Commit: the head of this change. Linux x86-64, debug test build, `cargo nextest run`.

- `load_relief::req_op_29_req_op_12_with_the_check_off_a_layer_under_an_overhang_is_left_out` (integration, about 15 s): a bar with a T-shaped section (a cap 8 mm wide over a stem 3 mm wide), a 1 mm ball, Limit tool load at 0.5 mm², the check off. The passes under the cap are reached with the tool leaning; the layers over them are left out with the "stands over the pass" warning, and no move the layers add (a move with an end that is not a pose of the path made with Limit tool load off, A compared within one turn) cuts into the part beyond the tolerance by the surface's gap query at its end and middle (the independent checker of `openchuck-testkit` took over 10 minutes on a sample of such moves, so it is not used). With the strategy's call to the check replaced by the relief's passes (a test edit, not kept), it fails: no warning, and layer moves 0.0125 mm (the query's floor) into the stem.
- `load_relief::req_op_29_req_op_12_with_the_check_off_no_layer_cuts_under_an_overhang` (integration, about 8 s): a revolved dovetail (lips over a groove), a 3.175 mm ball, Limit tool load at 3 mm², the check off. A tool that cannot lean along X reaches only the bottom under the opening; layers reach under the lips, none cuts into the part, and none is left out (no false positive).
- `load_relief::req_op_29_req_op_12_a_wider_shank_over_a_narrow_groove_keeps_its_layers` (integration, about 5 s): a 1 mm ball with 8 mm of flute on a 3.175 mm shank in a groove 2 mm wide and 4 mm deep, the check off: layers are made in the groove, none is left out, none cuts in. With the shank asked as one cylinder down to the tip (the first form of item 1, a test edit, not kept) it fails: the layers in the groove are left out with the warning.
- `simultaneous::tests::req_op_29_req_op_12_with_the_check_off_a_layer_move_under_the_part_is_left_out` (unit): a block over a pass along the tool axis; the layer poses under it are not clear, the moves into it are left out, the pieces either side are kept, the pass is unchanged and the warning names the count and place. Failed before item 1.
- `simultaneous::tests::req_op_29_req_op_26_a_layer_move_the_check_cannot_prove_is_left_out` (decision 0755's, with the check on): unchanged, passes.
- `simultaneous_thorough::req_op_12_req_op_04_with_the_check_on_a_face_turn_move_into_the_part_is_not_kept` (integration, about 5 s): a stepped shaft with a block the drops do not see (only the gap queries and the proof's triangles see it) on the shoulder's face turn. With the check off a turn move puts the ball 0.19 mm into the block (read in closed form, sharing nothing with the strategy); with it on no fed move goes deeper than the tolerance, the turn still goes 180° round and the place is listed. Failed before item 4 (0.1855 mm, a plunge to a lone point). With the proof skipped on a turn's track (a test edit, not kept) it fails (0.1853 mm), while the clear-turn test `req_op_12_req_op_04_with_the_check_on_a_face_turn_on_the_axis_is_proven` still passes, as #1193 said.
- `simultaneous_walls::req_op_12_req_nfr_07_a_part_where_no_move_can_be_proven_is_refused_with_why` (new): the thin tube alone, check on, is refused naming the check and the thin wall. The thin-wall tests that used that tube alone (`simultaneous_walls::req_op_12_a_wall_thinner_than_the_layer_is_reported_as_a_thin_wall_not_a_gouge`, `simultaneous_thorough::req_op_12_with_the_check_on_every_move_is_proven_or_listed`, `simultaneous_thorough::req_op_12_req_nfr_07_a_cancel_stops_the_thorough_check_within_one_gap_query`) failed with item 4, since their whole path was lone points; they now finish the tube beside a solid bar the check proves, and pass with their assertions unchanged.
- `move_proof::tests::req_op_12_a_proven_move_has_no_pose_the_checker_reads_deeper` (about 5 s): 250 poses of proven moves read, none unsettled within 200,000 pieces, none deeper.
- `move_proof::tests::req_op_12_an_unsettled_pose_is_counted_and_the_rest_are_still_read` (under 1 s): every pose of a proven move from the seeded run is read; an unsettled pose is counted and the poses after it are still judged (a deeper one after it fails the case).
- `move_proof::tests::req_op_12_a_pose_the_checker_does_not_settle_is_counted_and_fails_the_run` (about 3.5 s): the real checker on a leaning ball whose side dips into the shaft. With a budget of one piece every pose ends in the checker's budget error and is read unsettled; all 25 are counted and the run's verdict fails; with the full budget each is read deeper and the case fails. With the budget error read as within (the #1200 defect, a test edit, not kept) it fails.
- The tests of `openchuck-path` and `openchuck-app` matching simultaneous, load relief, tool load, golden, move proof, thorough and relief (217 tests): all pass after the changes above. The whole suites exceeded an hour in the session's container and are left to CI.

Not verified: the layers of rotary roughing and helical, axial and indexed finishing on an overhanging part (OI-2358); a run on a STEP part with hidden surfaces and Limit tool load; coverage (`cargo llvm-cov` is not installed in the session's container), so the new lines are covered by the tests above as far as reading them shows.
