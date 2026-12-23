# 0773: Fewer ramps and lifts: links stay down whatever the entry, by a limit taken from the passes they join, and hidden passes cut only what is left (OP-11, OP-12, OP-14, OP-20, OP-29, GC-07, NFR-06, NFR-12; issues #1035, #1167 and #1317)

- **Status:** Accepted by the project owner on 22 Dec 2026, relayed (decision 0049). Originally: Proposed on 21 Dec 2026.
- **Number:** accepted as record 0771 and renumbered 0773 on 23 Dec 2026, because `main` took 0772 first and a new record is numbered above the highest there. The decision is the one accepted.
- **Date:** 21 Dec 2026.
- **Issues:** [#1035](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1035) part C (no new ramp where the link stays down), which the owner held (Q-031) and released on 21 Dec 2026; [#1167](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1167) (short revisits of an area); [#1317](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1317) (links rarely stay down on stock that earlier operations left, OI-2364). None is closed by this record.
- **Requirements:** OP-11 (entries), OP-14 (links), OP-12 (never cut into the model beyond the tolerance), OP-20 (hidden surfaces), OP-29 (tool load), GC-07 and NFR-06 (determinism), NFR-12 (the user verifies the G-code). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [0749](0749-links-between-adjacent-passes-stay-down.md) decision item 1 (the entry, the part and the stock conditions), its amendment of 14 Dec 2026 (the stock a link may meet) and its stop after four declined links; [0750](0750-a-ramp-starts-above-what-earlier-passes-left.md) item 9 (part C held); [0368](0368-simultaneous-finishing-of-hidden-surfaces.md) (which hidden passes are cut).
- **Open items:** closes OI-2336 and OI-2364 (issue #1317); raises OI-2370 and OI-2371.
- **Library API:** no public change; the output changes.

## Context

An entry is the slowest part of a program that has many short passes. A ramp goes down at the plunge feed at a few degrees, so 1 mm of descent takes tens of millimetres of travel. Measured on `main` with ramp entry, the entries are 86% of the blisk's roughing time, 91% of its axial finishing and 87% of the baluster's axial finishing.

Three things made entries that were not needed:

1. **A link was only tried with plunge entry.** With a ramp or a helix the tool always lifted and ramped down again, even where the next pass started a stepover away. Ramp is the default for new roughing (decision 0736).
2. **On stock an earlier operation left, links almost never stayed down** (issue #1317, OI-2364). A link was declined where its middle met 0.01 mm more stock than its two ends did, and roughed stock is uneven by far more than that. Four declined links in a row then ended the trying for the rest of the operation. Beside a thin blade the gouge check read the blade's far face and declined every link (issue #1235).
3. **Simultaneous finishing cut finished surface again.** A surface counts as hidden by whether the drive's rays meet it, not by whether the tool reached it. In the project of #1167 (a tree of thin boughs), the round of the ball on the main passes had finished much of what no ray met, and each short pass there had its own lift and entry.

## Decision

![A link and the stock it may meet, the layer the gouge check reads, and a hidden pass cut back](0773-fewer-ramps-and-lifts-between-passes.svg)

```mermaid
flowchart TD
  L[Next pass starts within 4 tool radii] --> E{Entry}
  E -- Tangent arc --> X[Lift, and enter as before]
  E -- Plunge --> K
  E -- Ramp or helix --> D{Link descends no more steeply than the ramp angle?}
  D -- no --> X
  D -- yes --> K{Clear of held regions?}
  K -- no --> X
  K -- yes --> T{One tool drop a sample: could it be clear of the part?}
  T -- no --> X
  T -- yes --> S{Stock no more than the two passes meet near it, plus the tolerance?}
  S -- no --> X
  S -- yes --> N{Tool grown by the stock to leave clear of sharp edges?}
  N -- no --> X
  N -- yes --> G{Gap proof over the whole move}
  G -- not proven --> C[Count it] --> X
  G -- proven --> M[One move at the cutting feed, going down no faster than a plunge; no entry]
```

1. **Any entry but the tangent arc may be replaced by a link that stays down.** The pass it reaches has no ramp, helix or plunge. With ramp or helix entry the link goes down no more steeply than the ramp angle, so a tool that cannot plunge is never asked to. A tangent arc is chosen for the mark it leaves on the surface, so it stays.
2. **The gouge check looks four tolerances past the stock to leave**, not a tool diameter. A tool that cuts the part passes through the layer just below its surface, so it is always read; a wall thinner than the tool no longer reads as material the tool stands in. On a STEP part the check looks at least four times the tessellation's own error, up to a tool diameter: a gap query refines the triangles to a quarter of what it looks at, and refining the tree of #1167 to 0.01 mm ran for over 40 minutes without finishing. Looking farther can only decline a link. The link leaves the operation's stock to leave, less the tolerance, all along. Where an end itself leaves less, both ends must agree within the tolerance and the link comes no nearer than the nearer one.
   **Sharp edges are checked apart**, with the tool grown by the stock to leave, as the passes themselves are placed. The gap query measures each face along its own normal, over that face, so it proves that the tool does not enter the part, but not how near it passes outside an edge (part 4 of the figure). Without this check, a roughing link past the corner of a cube left 0.71 mm there of the 0.8 mm asked for. 0749 has the same gap, and rarely met it.
3. **A link may meet as much stock as the two passes it joins meet within 4 tool radii of it**, plus the tolerance. That stock is read by rays only, which find only material that is there, so the limit is never set too high. The link's own reading keeps the bounds of issue #1215, which are never too low.
4. **Only a failed gouge proof counts towards giving up**, and the operation stops trying once those outnumber the links that stayed down by more than 16. The cheap checks come first (one tool drop a sample, then the stock), and one part of the proof may split into at most 2,000 pieces.
5. **A hidden pass is cut back to what the main passes left.** The surface is measured along the pass, across the strip it is there to finish. A stretch is finished where what stands on it, measured out along the surface's normal, is no more than the stock to leave, the tolerance and the ridge two passes a stepover apart leave on a flat, `radius − √(radius² − (stepover / 2)²)`: the point that far out was in the fluted part of the tool on a main pass, with none of the part between. On a STEP part the point and its normal are read from the exact face, since the triangles lie a little off it. The triangles may be wound the other way, so each contour records once which way along their normals is out of the material; that does not turn when the contour is cut the other way round, as every other one of an area is. It also decides at an edge, or at a wall thinner than the triangles' own error, where the nearest exact face is another one. A wall nearer than that error is not counted as standing between. Nearness alone does not count, since a tool in front of a thin blade is near its back face too, and the shank above the flutes is near a deep wall without cutting it. Stretches left are kept with a tool radius either side. A finished stretch under 4 tool radii between two kept ones is cut through, since stepping over it would save nothing. A note says how much was not cut again. A place where a hidden pass broke (it would gouge, or the shank would meet the part), or that the tool does not reach, is reported as left uncut only where the main passes did not finish it by the same measure.

6. **A link goes down no faster than the plunge feed**, since it takes the place of a plunge. 0749 held only roughing's links to it.

### Safety

- **Gouges.** Every link is proven over its whole length, the turn of A included, by the gap query of decision 0729. A link that cannot be proven lifts. The collision oracle is still asked.
- **Stock to leave.** A link leaves it, less one and a half tolerances, at sharp edges as on faces. One older limit stays, OI-2370: a link between two selections with a small stock to leave can cross a selection with a larger one, over at most 4 tool radii, and leave only the smaller amount there. It does not cut the part.
- **Tool load.** The link cuts no deeper than the passes beside it already do. It can cut at full width where they cut a stepover, as the first pass into a layer and a ramp do, over at most 4 tool radii. Roughing links lie at the depth of their layer. Limit tool load (OP-29) shapes the passes and not the links, as before.
- **Surface.** The hidden passes left out leave at most the ridge the operation's own stepover leaves between two passes.
- The program is still the user's to verify (NFR-12).

## Options considered

| Question | Option | Result |
| --- | --- | --- |
| Stock a link may meet | The two ends plus the tolerance (0749, today) | Almost no link stays down on roughed stock |
| | The ends plus one cell of the stock model (0.1 mm) | A number about the model and not the cut; a quarter of the baluster's declined links are over it |
| | **The most the two passes meet near the link** | Taken: the tool is already loaded that much there |
| Giving up | Four declined in a row (0749, today) | Ends early: 16 of 372 allowed links on the crankshaft |
| | Never | The adaptive roughing test takes 148 s against 89 s, for links that cannot be proven |
| | **More than 16 failed proofs beyond the links made** | Taken |
| Reach of a link | 10 times longer (40 tool radii) | The blisk's roughing gains nothing (0 of 926 links); the baluster's saves 8 of 84 ramps, 3.6% of its time |
| | **4 tool radii (0749, today)** | Kept: the tool load of a long full-width link is not worth it |
| Short revisits (#1167) | Join the passes that adaptive spacing adds to the pass beside them | Built and measured. It moves 4 of 1,126 passes on the blisk, 1 of 1,470 on the crankshaft, none of 69 on the baluster's helical finishing, 86 of 1,126 on the blisk with ramps and 16 of 344 on the baluster with ramps, where it saves 2.9%. It changes the order of cutting and needs a breaking field on `Pass`. Not taken |
| | Drop small added passes | The same as a larger **Allowed excess**, which the user already sets. Not taken |
| | **Cut hidden passes back to what is left** | Taken: it is where #1167's revisits are |

## Figures

The same projects on `main` and with the change. Machining times are the program's own estimate. Generation times are single runs with nothing else on a 4-core machine and vary by about a fifth between runs. The projects, the program that measured them and every line are in [the archive folder](../archive/0773-fewer-ramps-and-lifts/README.md). A dash marks runs made beside other work, whose times are no measure. An operation's lifts are how often it leaves the cut to reach its next pass, each with an entry after it.

**The project of #1167** (STEP, plunge entry):

| Operation | Lifts | Links that stay down | Machining time, s | Generation, s |
| --- | --- | --- | --- | --- |
| End facing | 84 → 84 | 0 → 0 | 524 → 524 | 15 → 20 |
| Rough | 1,995 → 1,382 | 16 → 603 | 9,324 → 8,482 | 206 → 248 |
| Semi-finish (simultaneous) | 500 → 234 | 0 → 106 | 7,072 → 6,091 | - |
| Boughs (face flow) | 27 → 26 | 0 → 1 | 2,321 → 2,320 | - |
| Trunk and loop (simultaneous) | 240 → 117 | 0 → 123 | 1,908 → 1,780 | - |
| **All** | **2,846 → 1,843** | 16 → 833 | **21,149 → 19,197** | - |

**Ramp entry:**

| Part and operation | Ramps | Lifts | Links that stay down | Machining, s | Generation, s |
| --- | --- | --- | --- | --- | --- |
| Baluster, rotary roughing | 84 → 84 | 110 → 107 | 0 → 3 | 3,252 → 3,251 | 8 → 10 |
| Baluster, axial finishing | 515 → 345 | 516 → 346 | 0 → 170 | 24,157 → 17,258 | 265 → 208 |
| Baluster, helical finishing | 86 → 81 | 101 → 95 | 0 → 6 | 7,916 → 7,567 | - |
| Blisk, rotary roughing | 918 → 918 | 926 → 926 | 0 → 0 | 25,890 → 25,890 | - |
| Blisk, axial finishing | 1,427 → 1,156 | 1,441 → 1,169 | 0 → 272 | 88,946 → 73,549 | - |
| Blisk, helical finishing | 596 → 558 | 614 → 574 | 0 → 40 | 52,061 → 49,411 | - |
| Crankshaft, rotary roughing | 502 → 501 | 608 → 607 | 0 → 1 | 26,985 → 26,973 | - |
| Crankshaft, axial finishing | 1,824 → 1,142 | 1,864 → 1,175 | 0 → 680 | 87,113 → 52,230 | - |

**Plunge entry:**

| Part and operation | Lifts | Links that stay down | Machining, s | Generation, s |
| --- | --- | --- | --- | --- |
| Baluster, rotary roughing | 110 → 103 | 0 → 7 | 1,852 → 1,847 | 7 → 6 |
| Baluster, axial finishing | 350 → 243 | 166 → 273 | 3,046 → 2,756 | 51 → 61 |
| Baluster, helical finishing | 101 → 89 | 0 → 12 | 4,562 → 4,542 | 31 → 39 |
| Baluster, simultaneous finishing | 2 → 2 | 0 → 0 | 1,656 → 1,656 | 14 → 18 |
| Blisk, rotary roughing | 926 → 926 | 0 → 0 | 4,618 → 4,618 | 20 → 24 |
| Blisk, axial finishing | 1,441 → 1,020 | 0 → 421 | 9,295 → 8,569 | 157 → 208 |
| Blisk, helical finishing | 614 → 553 | 0 → 61 | 10,503 → 10,416 | - |
| Blisk, simultaneous finishing | 602 → 566 | 0 → 20 | 13,371 → 12,953 | - |
| Crankshaft, rotary roughing | 608 → 606 | 0 → 2 | 7,766 → 7,765 | 76 → 64 |
| Crankshaft, axial finishing | 1,851 → 1,103 | 13 → 752 | 7,492 → 6,230 | 108 → 287 |
| Crankshaft, helical finishing | 1,437 → 1,387 | 0 → 50 | 12,835 → 12,724 | - |
| Crankshaft, simultaneous finishing | 107 → 14 | 0 → 1 | 2,078 → 1,672 | - |
| Blisk (STEP), rotary roughing | 925 → 925 | 0 → 0 | 4,600 → 4,600 | 34 → 28 |
| Blisk (STEP), axial finishing | 3,873 → 3,319 | 4 → 558 | 19,053 → 18,128 | 197 → 196 |
| Crankshaft (STEP), rotary roughing | 600 → 598 | 0 → 2 | 7,762 → 7,761 | 105 → 64 |
| Crankshaft (STEP), axial finishing | 2,419 → 1,257 | 18 → 1,171 | 8,661 → 6,822 | 157 → 339 |

What they show:

- Finishing on stock that roughing left gains most, which is what #1317 asked for.
- **An earlier version of this change removed more**: 219 lifts in place of 234 in the semi-finish of #1167. It took a surface for finished wherever a main pass came near enough, and so left out passes that still had 0.33 to 1 mm of stock to cut where 0.26 mm is allowed. Decision item 5 no longer does. A second version read every other contour of a STEP part from inside the material, and kept 80 lifts too many here.
- Roughing the blisk, the baluster and the crankshaft hardly changes, since their passes start out of a link's reach. Roughing the tree does.
- **Measuring the surface on its normal costs no more time**: the semi-finish of #1167 alone took 285 s with the second version, and 290 s with the first, one after the other on the same machine. Before the change the whole project took 972 s to generate, and 897 s with the first version.
- **Generation takes longer where many links are proven**: two to three times as long for the crankshaft's axial finishing. Each link that stays down costs a proof, and so does each one that fails it.

## Consequences

- Programs change for rotary roughing, for finishing with **Links between passes** on **Stay low where clear**, and for simultaneous finishing of parts with hidden surfaces. **Retract to the clearance** on a part with no hidden surface is unchanged.
- No new setting and no project schema change.
- The tutorial's program changes by 12 s of 1 h 12 min. The guide's screenshots of it, and the counts read from them, wait for a re-capture (OI-2371).
- **What is left.** Most of the blisk's roughing ramps start a pass in another channel between blades, out of a link's reach. Only another order of the passes would remove them.

## Verification

22 Dec 2026, a 4-core Linux container, on the final code of the change.

**Tests written for it** (`openchuck-path`):

| What must hold | Tests |
| --- | --- |
| A pass whose link stays down has no ramp; a lead keeps its arc; a pass out of reach still ramps | `req_op_11_req_op_14_a_pass_whose_link_stays_down_has_no_ramp`, `req_op_11_a_pass_entered_by_a_lead_keeps_it`, `req_op_11_req_op_14_a_ramped_pass_out_of_reach_still_ramps` |
| A link meets no more stock than the passes beside it; a link that cannot stay down does not stop the later ones | `req_op_14_req_sim_06_a_link_cuts_no_more_than_the_passes_beside_it_do`, `req_op_14_req_gc_07_a_link_that_cannot_stay_down_does_not_stop_the_later_ones` |
| A thin wall beside the tool is no hindrance, and one across the way is never cut | `req_op_14_req_op_12_a_link_along_a_wall_thinner_than_the_tool_stays_down`, `req_op_12_req_nfr_12_a_link_through_a_thin_wall_is_not_kept_down` |
| The stock to leave holds all along, and at a sharp edge | `req_op_12_req_op_14_a_link_leaves_the_stock_to_leave_all_along`, `req_op_11_req_op_12_a_link_leaves_the_stock_to_leave_at_a_sharp_edge` |
| Ends that leave less than the stock to leave must agree, and the link comes no nearer than they do | `req_op_12_req_op_11_ends_that_leave_less_must_agree_and_the_link_leaves_no_less` |
| A link goes down no faster than a plunge | `req_op_14_a_link_goes_down_no_faster_than_the_plunge_feed` |
| The gouge check asks for no finer tessellation of a STEP part | `req_nfr_04_req_op_12_the_gouge_check_of_a_link_asks_for_no_finer_tessellation` |
| A link that would cut in only between its samples is refused by the gap proof, and an assembly stops trying after 16 more failed proofs than links made | `req_op_12_req_nfr_12_a_link_that_cuts_only_between_its_samples_is_not_proven`, `req_op_14_req_nfr_04_an_assembly_stops_trying_links_after_sixteen_more_failed_proofs` |
| Which way is out of a STEP part holds whichever way a contour is cut and its triangles are wound, and next to another face | `req_op_20_req_op_14_a_wall_is_finished_whichever_way_its_contour_is_cut`, `req_op_20_req_op_14_a_thin_wall_s_far_face_is_left_whichever_way_its_contour_is_cut`, `req_op_20_req_op_14_the_opposite_face_does_not_say_which_way_is_out`, `req_op_20_req_op_14_triangles_off_the_face_and_wound_inwards_are_no_hindrance` |
| The far face of a thin wall, a wall beside the shank and a surface behind another wall are not taken for finished | `req_op_20_req_op_14_the_far_face_of_a_thin_wall_is_not_finished_from_this_side`, `req_op_20_req_op_14_a_wall_beside_the_shank_is_not_finished`, `req_op_20_req_op_14_a_tool_beyond_another_wall_finishes_nothing` |
| A place the main passes finished is not reported as uncut; one they left is | `req_op_20_req_op_12_a_place_the_main_passes_finished_is_not_reported_uncut`, `req_op_20_req_op_12_an_unreached_place_the_main_passes_finished_is_not_reported` |
| Hidden passes do not cut again what the main passes finished | `req_op_20_req_op_14_hidden_passes_do_not_cut_again_what_the_main_passes_finished`, and the unit tests of `simultaneous/left_over.rs` |

**Existing tests.** Every test of the workspace was run before the last change, which made hidden passes and their reports follow decision item 5 as it now stands. All of `openchuck-path` passed, and 3,417 tests of the other crates. After it, the tests it can reach were run again and pass: the 344 unit tests of `openchuck-path` and the 261 integration tests on simultaneous finishing, links, pass order, load relief and unreached areas; 706 tests of `openchuck-app`; 95 command-line and end-to-end tests. The 52 tests of `openchuck-app` that need the STEP kernel (`--features kernel-tests`, release build) pass too. In the full run one test failed, `req_ui_04_picking_a_million_triangles_stays_within_its_budget` in `openchuck-geom`. It is a time budget (2 s to build a hierarchy, 2.2 to 2.4 s in this container), in a crate the change does not touch, and `main` failed it in two of three runs on the same machine. Three tests in `openchuck-app` failed at first and pass now:

- `req_op_11_req_op_03_roughing_leaves_at_least_the_largest_and_finishing_each_its_own` found the sharp edge of decision item 2. The code was changed, not the test.
- The golden program of the tutorial baluster was read line by line and written again. That reading found the descents of decision item 6.
- `req_op_29_req_sim_16_a_new_simultaneous_finish_on_the_crankshaft_blank_is_relieved` expected a note on short heavy stretches that lay on hidden passes no longer cut. The simulation finds the same 74 stretches over the limit and the same heaviest cut as on `main`. The test now asks for the warning about those.

In `openchuck-path`, the two pass order tests on the crankshaft use a stepover of 0.5 mm in place of 1 mm, since at 1 mm the main passes finish 246 of the 271 mm of hidden passes and leave nothing to order. The comparison path of the A counter test in `tests/roughing.rs` now lifts where the real one must. An A axis with limits no longer lifts for a reset it never makes.

**Simulation of the real parts**, `main` and the change, `openchuck-cli simulate` with a 0.1 mm cell:

| Part and finish | Heaviest cut, finish (mm²; limit 6.35) | Stretches over the limit | Deepest overcut (mm) | Most material left (mm) |
| --- | --- | --- | --- | --- |
| Baluster, axial, ramp | 3.88 → 3.88 | 0 → 0 | 0.0507 → 0.0507 | 0.8585 → 0.8585 |
| Baluster, helical, plunge | 4.33 → 4.33 | 0 → 0 | 0.0495 → 0.0495 | 0.9237 → 0.9237 |
| Blisk, axial, plunge | 4.45 → 4.45 | 0 → 0 | 0.0546 → 0.0546 | at least 3.0 → at least 3.0 |
| Crankshaft, axial, plunge | 1.95 → 1.95 | 0 → 0 | 0.0427 → 0.0427 | 1.3362 → 1.3362 |
| Crankshaft, simultaneous, plunge | 6.63 → 5.91 | 13 → 0 | 0.0459 → 0.0459 | 2.0 → 2.0 |
| The project of #1167, semi-finish | 1.83 → 1.83 | 0 → 0 | 0.0993 → 0.0993 (whole job) | 0.3948 → 0.3948 (whole job) |

In the project of #1167, *Trunk and loop* goes from 0.26 to 0.27 mm² and *Boughs* stays at 0.36 mm². The heaviest cut of the roughing is the same in every project. The deepest overcut and the most material left are at the same points before and after, so no link or shortened pass is the worst place of any part. The crankshaft's simultaneous finish and the project of #1167 were simulated again after the last change. The whole-job figures are blind to one thing: they were the same with the earlier version that left stock on hidden surfaces after the semi-finish, because later operations cut there. The unit tests of `simultaneous/left_over.rs` hold that, and the semi-finish of #1167 was checked by itself with a temporary diagnostic, against the facets of its closed mesh, which all face outwards. Of the first 217,115 samples taken for finished, all were read from outside the material, and none held more than 0.02 mm over what is allowed, which is the step it was measured in. It was stopped there, before the end of the operation. The crankshaft and blisk with ramp entry were measured for ramps and time, but not simulated.

**Other checks:** `cargo fmt`, `cargo clippy --workspace --all-targets`, `cargo xtask records`, `numbering`, `deps`, `licences` and `trace`, and `cargo semver-checks` on the four library crates, which asks for no version bump.

**Coverage:** 1,289 of the 1,339 changed lines that hold code (96.3%), from the unit tests of `assemble` and `left_over`, those on unreached places, `tests/stay_down_links.rs` and one test of `tests/simultaneous_hidden.rs` alone, so a lower bound. The nightly run measures the whole crate. The lines not reached are the answers to a tool that cannot be grown, a move too long to sample, a turn that cannot be made or a stretch with no points (NFR-07), a link refused by the collision oracle, a hidden pass that breaks where the shank would touch, and the note for hidden surfaces the main passes finish entirely.

**After the rebase of 23 Dec 2026** on `main` at 8eba8b82, which had taken in [decision 0770](0770-a-ramp-starts-above-the-stock-it-enters.md) (ramps start lower) and [decision 0772](0772-lowest-tool-tip.md) (Limit tip depth):

- **The ramp-entry times under *Figures* are from before 0770**, which made every ramp shorter, with and without this change. So less time is saved. Measured again on both sides, with the same ramps and lifts saved: the baluster's axial finish with ramp entry has 515 → 345 ramps, 516 → 346 lifts and takes 13,531 → 10,248 s (24,157 → 17,258 s before), and its roughing 110 → 107 lifts and 2,727 → 2,726 s. The crankshaft and the blisk with ramp entry were not measured again. The plunge-entry figures do not depend on ramps.
- **Limit tip depth lifts passes after a strategy has made them**, so decision item 5 would have taken a surface for finished where the main pass over it was then lifted off it. A main pass now counts only in the stretches the limit leaves where they are, so more hidden passes are kept and never fewer. With the limit off nothing changes. Tests: `req_op_20_req_op_30_main_passes_lifted_by_the_tip_limit_leave_no_hidden_pass_out`, which failed first, and `req_op_20_req_op_30_a_main_pass_the_tip_limit_lifts_finishes_nothing`. A link stays above the limit by itself: it is one straight move in the machine's axes between two points that are.
- The golden program of the tutorial was written again. Against `main` it differs by its 9 links that stay down and two time comments.
- Every test of `openchuck-path` and `openchuck-app` in the default profile, the command-line tests and the 61 tests of `openchuck-app` that need the STEP kernel were run again and pass.

**Not verified:** nothing was cut on a machine. Generation times are single runs. The crankshaft and the blisk were simulated with plunge entry, not with ramp entry.
