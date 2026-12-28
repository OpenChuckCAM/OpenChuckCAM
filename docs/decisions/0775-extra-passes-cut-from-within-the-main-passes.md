# 0775: Extra finishing passes are cut from within the main passes (OP-04, OP-12, OP-14, OP-15, OP-20, SIM-08, GC-07, NFR-06, NFR-12; issue #1167)

- **Status:** Accepted by the project owner on 28 Dec 2026 (relayed; decision 0049), with its amendments of decisions 0520, 0297, 0410 and 0773.
- **Date:** 26 Dec 2026.
- **Issue:** [#1167](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1167), the owner's feedback after [0773](0773-fewer-ramps-and-lifts-between-passes.md): much better, but "there is still an element of a second pass" with **Pass order** on **By region**; "there needs to be stronger merging of tool paths here".
- **Requirements:** OP-14 (links), OP-12 (never cut into the model beyond the tolerance), OP-15 (direction), OP-04 and OP-20 (faces across the axis, hidden surfaces), SIM-08 (the user is told), GC-07 and NFR-06 (determinism), NFR-12 (the user verifies the G-code). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [0520](0520-pass-order-by-region.md) items 2 and 3 (what may move, and where it goes), when links stay low; [0297](0297-helix-strategies-turn-at-faces-across-the-axis.md) and [0410](0410-face-turns-round-an-off-axis-section.md) (where a turn starts), for a turn that is joined; [0773](0773-fewer-ramps-and-lifts-between-passes.md) items 2 and 3 (how alike the ends of a link must be, and the stock a very short link may meet).
- **Open items:** raises OI-2372; updates OI-2042.
- **Library API:** no public change; the output changes.

## Context

By region (0520) puts the extra passes, the turns at faces across the axis and the contours on hidden surfaces, *between* whole main passes. The main spiral of the project in #1167 is in effect one pass of 40,555 points. There was nothing to put them between, so they came after it as a second pass over the same part: 42 whole turns and 295 contours, about 1,381 s of cutting, going along the part again and again. Yet every one of them has both ends within a link's reach, 4 tool radii, of the spiral.

## Decision

![Four ways an extra pass is cut from within a main pass](0775-extra-passes-cut-from-within-the-main-passes.svg)

```mermaid
flowchart TD
  X[Extra pass] --> L{By region, links that stay low, and an entry other than Tangent arc?}
  L -- no --> O[Placed as by 0520]
  L -- yes --> T{Whole turn?}
  T -- yes --> S[Start it at the point nearest a main pass]
  T -- no --> P[Quickest place to leave for one end, and place to go on from at the other]
  S --> C
  P --> C{Quicker than a lift, and both links pass the cheap tests?}
  C -- yes --> J[Main pass cut in two there, extra pass between]
  C -- no --> N{With a contour beside it, down one and back along the other?}
  N -- yes --> J
  N -- no --> R[In runs, placed as by 0520]
  J --> A[Assembly proves each link in full, and lifts where it cannot]
  A --> F{Refused, or a ramp that comes to a straight plunge?}
  F -- first time --> G[Again, joining only where the entry fits every piece]
  G --> F
  F -- again --> W[Again, every main pass whole]
  W --> H{Refused, or a plunge there too?}
  H -- no --> M[That path, with a note]
  H -- yes --> K[Of the paths made, the one with the fewest plunges, the first of equals]
  K -- none was made --> Q[Refused]
```

1. **An extra pass is cut from within a main pass** where the tool can go there and back without lifting. The tool leaves the main pass, cuts the extra pass, and goes on from the same place or from one it passed shortly before. The places are up to a quarter of a tool radius apart, and the ones taken cost least time for the two links and the moves cut twice. If that takes longer than lifting out to the clearance and back, the pass is not joined.
2. **The main pass is still cut whole**, in its order, direction and way round. It is only cut in two on its own moves.
3. **A whole turn may start at any of its points**, the same way round (OP-15). 0297 fixed the start angle, and nothing on the surface depends on it. **A contour on a hidden surface may be cut from either end**: it has no direction of its own, and 0368 already reverses every other one. With a **Lead angle** other than 0 it is not turned round, alone or in a pair: the lead leans the tool towards the way it travels, so the other way round it would lean away.
4. **Two contours beside each other may be cut as a pair**, down one and back along the other, where that is quicker, or where one end of each lies too deep between thin boughs for a link.
5. **What cannot be joined is placed as by 0520**, a hidden area's passes now in runs that lie within a link's reach, not all as one group.
6. **Only where a link may stay low.** With **Retract to the clearance**, and with **Tangent arc** entry, which keeps an arc into every pass (0773), every link lifts, so interrupting a main pass would only add lifts and arcs in the middle of it. **After main passes** is unchanged too. With **Ramp** or **Descending helix** entry a link goes down no more steeply than the ramp angle (0773). The search and the assembly ask that by the same test, each way on its own: a pass a little below the main one may be reached too steeply and left easily. Nor is a main pass left across a held region, where the assembly lifts. With **Ramp** entry a main pass is cut only into pieces long enough to ramp into, ten tolerances or the tool radius (0543), so that a link that lifts after all does not make the operation refuse a piece it made itself.
7. **Joining never refuses an operation that can be made without it.** Where a link lifts after all, the tool enters the rest of the main pass, or the extra pass, anew. There are three ways that can refuse the whole operation:
   - **The entry does not fit.** A **Descending helix** may have no room there beside a wall, and a **Ramp** near the rotary axis may need more than its 10 turns' length (0026, 0695).
   - **The ramp is really a plunge.** Over a stretch shorter than the tool's radius, near the axis, or with **Plunge where no ramp fits**, the tool goes straight down into the stock. The path is made, but an operation whose tool cannot cut straight down is refused for it (0543, 0544).
   - **The strategy itself refuses.** The pieces and the moves cut twice add points, which **Limit tool load** counts against **Most points for layers**.

   So an operation with passes joined that is refused, or whose **Ramp** entry has such a plunge, is made again. Passes are then joined only where the entry itself, with its own settings and checks, can be made on trial, with no plunge, into every piece of the main pass and into every extra pass as it is then cut, from the other end where it is turned round. If that is no better, the operation is made with every main pass whole, as with 0520, and a note gives the reason. Where every path that could be made has such plunges, the one with the fewest is kept, and of those with as many the first, which has the most passes joined: a plunge that every order has is not for the order, but one that another order avoids is. The note is given only where the path kept is the one with whole main passes. The library does not know whether the tool can cut straight down, so it does this for every tool. With **Plunge** entry there is nothing to try, and the second step is left out. The trial is not made at first, because it would lose passes that need no entry: a turn against a shoulder never has room for a helix, so by itself it is refused, but from within the main pass the tool goes on to it in the cut.
8. **The user is told** how many of the extra passes were joined. The note of 0520 on where the rest go then speaks of "the other" passes. The note on hidden surfaces (0368, 0660) no longer says that their passes come "after the main ones", nor does the description of **Largest lean on hidden surfaces**: by region that is not so.

Two rules of 0773 for links are eased, in every operation that has such links:

9. **The error of the gap query itself no longer counts as a difference between two ends.** On a STEP part the query takes the triangles' error, 0.026 mm here, off what it reads, more on one side of the tool than on the other. Ends that leave the stock to leave then read as different, and the link was refused. They may now read that much less, up to four tolerances. A dropped tool, which has no such error, must still show the full stock to leave less the tolerance, at the samples and round sharp edges. Two ends alike that read less than the full stock may do so for this reason, or because their selection leaves less than the operation: a link that keeps either the full stock as above, or what the two ends leave less the tolerance as in 0773, stays down. A link is still never allowed to read more than the tolerance inside the part.
10. **A link no longer than a quarter of the tool's radius is not compared with the stock its passes meet.** A turn of A counts by how far it moves the stock farthest from the rotary axis, not only the tip: near the axis the tip hardly moves while the tool above it swings through the stock. So all of the link lies within an eighth of a radius of where one of the two passes cuts anyway. Links of a few hundredths of a millimetre were refused over how coarsely the stock beside them is read.

### Safety

The assembly still proves every link over its whole length and lifts where it cannot (0749, 0773), so a wrong guess in the search costs a lift, not a gouge. The search uses the proof's own test of a link's ends, so that it does not leave a main pass for a link that is bound to be refused. The program is still the user's to verify (NFR-12).

## Options considered

| Option | Result |
| --- | --- |
| Return to the place the tool left | Tried first. A contour along a bough ends far from where it starts, so the way back lifted: more lifts than before |
| **Leave near one end, go on near the other** | Taken. A few millimetres are cut twice |
| Turn only as far round as the face goes | Tried. Many of the 42 turns are at walls that stand square to the axis over a short arc only. On the roughed stock the semi-finish took 5,581 s in place of 5,842 s, but with 168 lifts in place of 98 (an earlier build of this change). It changes what is cut, not the order. Left to the owner: OI-2372 |
| Drive visible and hidden surfaces as one (OI-1450) | Deferred by the owner; a new strategy, not a change of order |

## Figures

Before (`main` at bc7662f9) and after. Machining times are the program's own estimate. *X between cuts* is the travel along X at the rapid rate. *Sweeps* is how often the tool sets off along X the other way for 10 mm or more, the retraces the owner asked to look for. Every line is in [the archive folder](../archive/0775-extra-passes-within-main-passes/README.md).

**The owner's project of #1167:**

| Operation | Lifts | Links that stay down | X between cuts, mm | Sweeps | Machining, s |
| --- | --- | --- | --- | --- | --- |
| End facing | 84 → 84 | 0 → 0 | 0 → 0 | 0 → 0 | 524 → 524 |
| Rough | 1,382 → 1,373 | 603 → 609 | 17,849 → 17,846 | 1,090 → 1,090 | 8,482 → 8,476 |
| **Semi-finish** (simultaneous) | **234 → 102** | 106 → 425 | **438 → 117** | **11 → 3** | 6,091 → 5,845 |
| Boughs (face flow) | 26 → 26 | 1 → 1 | 172 → 172 | 282 → 282 | 2,320 → 2,320 |
| Trunk and loop (simultaneous) | 117 → 114 | 123 → 142 | 115 → 117 | 1 → 1 | 1,780 → 1,738 |

**Other parts** (plunge entry):

| Part and operation | Lifts | Links that stay down | X between cuts, mm | Sweeps | Machining, s |
| --- | --- | --- | --- | --- | --- |
| Crankshaft, simultaneous | 14 → 12 | 1 → 12 | 100 → 2 | 5 → 1 | 1,672 → 1,583 |
| Blisk, simultaneous | 566 → 414 | 20 → 468 | 625 → 391 | 12 → 5 | 12,953 → 12,321 |
| Crankshaft, helical | 1,387 → 1,384 | 50 → 51 | 163 → 171 | 3 → 3 | 12,724 → 12,651 |
| Baluster, helical | 89 → 89 | 12 → 12 | 147 → 147 | 6 → 6 | 4,542 → 4,542 |
| Crankshaft, axial | 1,103 → 1,053 | 752 → 802 | 7,462 → 7,462 | 857 → 857 | 6,230 → 6,128 |

**With a ramp entry** the crankshaft's simultaneous finish lifts 11 times and takes 1,783 s. When the search did not yet ask the ramp angle it lifted 15 times and took 1,838 s. The figures above are for plunge entry with no lead angle. At least one ramp there came to a straight plunge into stock, so with item 7 the path is made again: on `main` at fa95e6f9 it lifts 11 times and takes 1,817 s, where the path with the plunge took 1,732 s.

**Holding turns near the rotary axis to the stock** (item 10) costs some lifts. While a very short link was measured at the tip alone, the semi-finish lifted 95 times and took 5,827 s, and Trunk and loop 106 times and 1,715 s.

**On `main` at fa95e6f9**, which plans the layers of **Limit tool load** anew (decision 0774), the finishes of the two crankshafts and the baluster take a little less time than above (1,532 s, 12,563 s and 4,533 s), with the same lifts. Item 7 does not change them, nor any operation of the owner's project.

What they show:

- **The semi-finish no longer has a second pass over the part.** The tool still turns back along X three times, for the passes that could not be joined.
- **The other operations of the project.** Trunk and loop never had a second pass. Rough and Boughs turn back often because their pattern is rows or layers along X; this change does not touch that order.
- **The crankshaft's helical finish joins nothing.** Its turns are arcs between the webs, and going back to the helix from their far end would cut most of a turn twice. Its cutting time falls by 55 s only because **Limit tool load** adds its relief by the stock standing at the time; with that off the cutting takes 4,173 and 4,175 s.
- **A little is cut twice**: the semi-finish cuts for 5,359 s in place of 5,264 s, the blisk for 10,518 s in place of 10,039 s, each less than the time saved on lifts.
- **Generation takes longer.** The semi-finish alone on a quiet machine: 197 → 242 s, single runs one after the other.

## Consequences

- Programs change for helical finishing, simultaneous finishing and rest machining with **By region** and **Stay low where clear**, the defaults for a new operation. Through items 9 and 10, programs of any other operation with links that stay down may change too.
- An operation that is refused with passes joined, or whose ramps come to a straight plunge, takes two or three times as long to generate, or to be refused, since it is made again. With a tool that can cut straight down that is more than it needs, and it may have fewer passes joined.
- No new setting and no project schema change.

## Verification

26 and 27 Dec 2026, a 4-core Linux container.

| What must hold | Tests (`openchuck-path`) |
| --- | --- |
| Every cutting move of the old order is still cut from end to end, whole or in parts, with fewer lifts and less time; the user is told | `req_op_14_req_op_12_req_sim_08_low_links_cut_the_extra_passes_from_within_the_main_ones`, whose check is itself tested by `req_op_12_a_move_counts_as_cut_only_from_end_to_end` |
| A pass is cut from the middle of a main pass; a contour is left for at one end and come back from at the other; two are cut as a pair | `req_op_14_req_op_12_an_extra_pass_is_cut_from_within_the_main_pass`, `req_op_14_req_op_12_a_contour_is_left_for_at_one_end_and_come_back_from_at_the_other`, `req_op_14_two_contours_side_by_side_are_cut_down_one_and_back_along_the_other` |
| A turn keeps its way round and starts beside the main pass | `req_op_15_a_turn_starts_where_the_main_pass_comes_by`, `req_op_14_req_op_04_a_turn_at_a_shoulder_is_cut_as_the_helix_comes_by` |
| No main pass is interrupted with Tangent arc entry, in any strategy with a pass order | `req_op_11_req_op_14_only_an_entry_that_may_stay_down_joins`, `req_op_14_req_op_11_no_main_pass_is_interrupted_with_tangent_arc_entry` |
| With a ramp or a helix no main pass is left for a link steeper than the ramp angle, in or out, and a pair is cut the way round that is not | `req_op_11_req_op_14_no_main_pass_is_left_for_a_link_steeper_than_the_ramp`, `req_op_11_req_op_14_a_pair_is_cut_the_way_the_ramp_allows` |
| No piece of a main pass is too short to ramp into | `req_op_11_req_nfr_07_no_piece_of_a_main_pass_is_too_short_to_ramp_into` |
| A piece or an extra pass that no helix fits into beside a wall, or no ramp near the rotary axis, or only one that is a plunge, is not made when the entries are tried | `req_op_11_req_nfr_07_a_pass_no_helix_fits_into_is_not_made_by_joining`, `req_op_11_req_nfr_07_a_spiral_is_not_gone_on_with_where_no_ramp_fits` |
| An operation refused with passes joined is made again, with the entries tried and then with the main passes whole; the user is told | `req_nfr_07_req_op_11_req_sim_08_joining_passes_never_refuses_an_operation` |
| So is one that the strategy refuses itself | `req_nfr_07_joining_passes_never_makes_a_strategy_refuse_the_operation` |
| So is one with a straight plunge that whole main passes do not have; where they have as many, or are refused, the first path stands | `req_nfr_07_req_tl_04_joining_passes_adds_no_straight_plunge` |
| Where every path has straight plunges, the one with the fewest is kept, the first of equals; the user is told where that is the one with whole main passes | `req_nfr_07_req_tl_04_the_path_with_the_fewest_straight_plunges_is_kept` |
| A turn no helix fits into is still cut where the tool goes on to it in the cut | `req_op_11_req_nfr_07_a_turn_no_helix_fits_into_is_cut_in_the_cut` |
| No main pass is left over a held region | `req_op_14_req_op_12_no_main_pass_is_left_over_a_held_region` |
| A contour with a lead angle keeps its direction | `req_op_15_req_op_20_a_contour_with_a_lead_angle_is_not_turned_round` |
| The notes agree with the order and with each other | `req_sim_08_req_op_20_the_hidden_surfaces_note_agrees_with_the_order`, `req_sim_08_the_notes_agree_where_only_some_passes_are_joined` |
| Nothing is joined through a wall, to an end no link may reach, or where a lift is quicker | `req_op_12_req_nfr_12_a_pass_behind_a_wall_is_not_joined`, `req_op_14_req_op_12_no_main_pass_is_left_for_an_end_no_link_may_reach`, and the second test above |
| What is left goes beside its region in runs; bad input changes nothing | `req_op_14_passes_that_cannot_be_joined_go_beside_their_region_in_runs`, `req_nfr_07_joining_with_a_bad_feed_or_no_points_changes_nothing` |
| The gap query's own error does not lift a link, and a real difference still does; only a very short link is spared the stock check | `req_op_14_req_op_12_the_gap_query_s_own_error_does_not_lift_a_link`, `req_op_14_req_op_12_ends_that_leave_a_little_less_alike_stay_down`, `req_op_14_req_op_29_a_very_short_link_is_not_held_to_the_stock_beside_it`, `req_op_14_req_op_29_a_turn_near_the_axis_is_held_to_the_stock` |
| The same output at any thread count | `req_gc_07_req_nfr_06_joined_passes_are_identical_at_1_2_and_n_threads` |

**Existing tests.** All of `openchuck-path` (1,542 tests) and of `openchuck-app` and `openchuck-cli` (1,313 tests), on `main` at fa95e6f9, pass in the default profile, golden programs included and unchanged.

**Coverage**, before the rules for the entry and the lead angle were added: 951 of the 1,001 changed lines that hold code (95%), from the unit tests of `order` and `assemble`, `tests/pass_order.rs` and `tests/stay_down_links.rs` alone, so a lower bound. Half of the rest is the call in `rest.rs`, which the rest machining tests reach, and the parts of a test's stand-in surface that are not asked for; the others are answers to missing points or a move that cannot be sampled (NFR-07).

**Simulation** of the owner's rough and semi-finish, `openchuck-cli simulate`, 0.1 mm cell. The most material left is the same, 0.7995 mm at the same point, and there is no overcut before or after. The heaviest cut of the semi-finish goes from 1.83 to 3.54 mm² (the limit is 6.35), with no stretch over it.

**Not verified:** nothing was cut on a machine. Only the owner's rough and semi-finish were simulated, not the other parts.
