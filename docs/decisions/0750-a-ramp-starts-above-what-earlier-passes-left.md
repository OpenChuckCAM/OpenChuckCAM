# 0750: A ramp starts above the material the operation's own earlier passes left (OP-11, OP-12, NFR-04, NFR-06, NFR-07, NFR-12, GC-07; issue #1035 B; lane PATH-QUALITY)

- **Status:** Accepted by the project owner on 6 Dec 2026, relayed by the coordinator (decision 0049; Q-032, answer A); the amendment of 10 Dec 2026 (items 4 and 6) accepted by the project owner on 10 Dec 2026, relayed; the amendment of 12 Dec 2026 (items 4 and 6), made on the owner's ruling on the review of pull request #1182, accepted by the project owner on 12 Dec 2026, relayed. The amendment of 14 Dec 2026 (items 1 and 2: the rim step of a ball end and the per-move sample cap; issues #1268, #1269, #1270) is accepted by the project owner on 17 Dec 2026, relayed (answer of 17 Dec 2026). Accepted by the project owner on 17 Dec 2026 (the amendment of 14 Dec 2026). Proposed by lane PATH-QUALITY on 6 Dec 2026. Built on the project owner's answers on issue #1035, relayed by the coordinator (decision 0049):
  - "D, then B and C" (29 Nov 2026). D is [decision 0736](0736-new-roughing-and-facing-operations-start-with-a-ramp.md).
  - Q-031, "B now, C after" (6 Dec 2026): build B in this change, and hold C until B is measured.
  - Amended on 10 Dec 2026 on the owner's answer to Q-066, relayed ("A: fix the issue"): review of the pull request found that a strip of stock left between two cuts, thinner than the probe's lines are apart, could be missed. Items 4 and 6, *Consequences* and *Verification* are amended; the amended record was accepted by the project owner on 10 Dec 2026, relayed by the coordinator (decision 0049).
  - Amended on 12 Dec 2026 on the owner's ruling on the review of pull request #1182, relayed (option A for the first point): lines cast into a stock bound nothing between them, so they no longer stand for its top over a disc; the tops over discs with the record taken away are read also where the probe's lines find the same with and without it; and a lookup passes over the positions that cannot meet its window. Items 4 and 6 and *Verification* are amended; the amended record was accepted by the project owner on 12 Dec 2026, relayed by the coordinator (decision 0049).
- **Date:** 6 Dec 2026.
- **Issue:** #1035 (ramped finishing programs are 5 to 15 times as long as plunged ones; Refs #786).
- **Requirements:**
  - OP-11 (entry and exit moves) and OP-12 (no gouge);
  - NFR-04 (generation time);
  - NFR-06 and GC-07 (determinism);
  - NFR-07 (no crash) and NFR-12 (the user verifies the program).
- **Amends:** accepted [decision 0543](0543-a-ramp-entry-follows-the-toolpath.md) D5 (a ramp starts the approach distance above the highest stock under its path). "Stock" there now means, for a ramp, the stock the operation was given less what its own earlier passes certainly cut. Decisions 0543 D1 to D4 and D6 to D10, and [0695](0695-finishing-edges-points-and-ramps.md) Q3, Q4, Q8 and Q9, are unchanged.
- **Number:** 0750, the next free number across `main` (59538b3, which holds up to 0745) and the unmerged branches (up to 0749), checked on 6 Dec 2026. No project schema number: nothing new is stored.
- **Open items:**
  - Adds OI-2336 (part C, held).
  - Adds OI-2341 (the cut record and stock that earlier operations left, found when `main` with issue #801 was merged) and closes it with the amendment of 10 Dec 2026 (item 4).
  - Narrows OI-2111: a ramp now counts the operation's earlier passes; links, leaves and the other entries do not.

## Context

The owner's probe asked whether finishing strategies are given the setup's stock even after roughing. They are not. The application's pipeline hands each operation the stock the operations before it in the setup left (`pipeline.rs` to `generate_operation_on`; decision 0344's `LeftByEarlier`). The #786 pack's figures came from finishing operations run alone, from the setup's whole stock.

What no stock model knows is the operation's own earlier passes (OI-2111). Adaptive spacing (decision 0239) adds a pass halfway between two passes the operation has already cut, over the stretch where they left too much. Only a cusp is left over that pass. Its ramp still started the approach distance above the stock the operation was given, and went back and forth down through air.

Measured on the tutorial baluster before this change: helical Finish, adaptive spacing on (73 passes added), release build of `main` 59538b3, Makera Z1 post, cut time as the command line reports it. On average, the added passes' first cut points lay 2.5 mm below the stock their ramps started from.

| Case | Plunge | Ramp |
| --- | --- | --- |
| Finish alone (setup stock) | 4138 s, 48,207 moves | 10,402 s, 90,268 moves |
| Rough first, then Finish | 3834 s, 48,167 moves | 6721 s, 71,601 moves |

## Decision

1. **What is counted.** Assembly records the tool's positions along every pass of the operation already cut. Every cutting move is sampled at most a quarter of the tool radius apart, in the machine's coordinates, as it is posted, except that one move is given at most 10,000 samples: that cap takes precedence on a very long move with a small tool (a 0.2 mm tool, a move over 250 mm), whose samples are then wider apart. Wider samples only count less as cut, so a ramp can only start higher than needed (amendment of 14 Dec 2026, issue #1270). Rapids inside a pass and the plunges that remove face nubs (decision 0543 section 4, point 3) are not counted.
2. **The tool.** The record holds the tool's cutting part only, up to its flute length, not the shank, as a stack of cylinders inside the tool.
   - The cylinder of radius `r` starts at the profile's height at `r`.
   - Neighbouring cylinders differ by at most a 48th of the tool radius, in radius and in height. Where the profile is almost vertical, as at the rim of a ball end, an interval of it whose height difference passes that step is subdivided (amendment of 14 Dec 2026, issue #1269; a 6 mm ball's last step was 0.066 mm).
   - For a convex profile, whose height never falls outwards, every cylinder lies inside the tool. A profile that is not convex is not counted at all.
3. **Where it is used.** Only a **Ramp** entry uses it: its start (D5), the rapid down to that start, and the plunge that a ramp falls back to (decision 0695 Q4). These probe the stock with the record's material taken away. Plunge, Lead and Helix entries, links, leaves and retracts probe the stock as before.
4. **Never too little material.** The record takes away only material that the cutting part certainly passed through:
   - what the tool sweeps between samples is not counted;
   - along a probe line, only a few of the cylinders the line comes within are tried, which only counts less as cut;
   - where a probe line leaves the counted space and is in the stock, material is taken to begin there;
   - what is left is not convex: a strip of stock between two cuts can be thinner than the probe's lines are apart. So the record also gives the highest material left over a disc across the tool axis (`StockModel::top_over_disc`), and wherever it lowers what the probe's lines find, the probe is also bounded from those tops over discs of the cutter, as for stock earlier operations left (issue #801). The disc is read on a grid of 16 by 16 square cells across the tool. A cell counts as cut down to a height only where its whole column, from there up to the stock's top, lies inside one counted cylinder of one recorded position: the column is a convex prism, so its eight corners decide it. The stock's top is the stock's own top over the disc where it gives one (the setup's stock, and stock earlier operations left, which is how the record now lowers the #801 bound). For a stock that gives none, as a roughing pass's own stock, it is the height that its reach from the rotary axis (`StockModel::max_radius`) allows (amendment of 12 Dec 2026): lines cast into the stock, at the centre and round the rim, bound nothing between them, so a thin column there could be missed. Where the stock gives neither, the record lowers no top, and a probe that the record lowered with no top over the cutter to bound the rest keeps the stock's own answer. A probe across the tool's footprint is never left higher than the stock's own rays found, as before the record (decision 0033 item 6): that loose bound only stops the record lowering it. Where the probe's lines find the same with and without the record, the stock may still have lost material between them, so the tops over discs with the record taken away are read there too, and the stock's own where those give none.

   So a ramp may start higher than it needs to, never inside material. A ramp still follows its own pass, raised (decision 0543 section 3), so the part, held regions and tabs are as safe as before.
5. **Where the operation cut nothing nearby,** the ramp starts as before. A pass beside stock that no earlier pass cut starts above that stock: the stock beside the first cut point is under the tool's footprint (decision 0034, as built).
6. **Lookup.** Positions are filed by slice along X, one tool radius wide, and by sector of angle about the rotary axis, each with its own reach (`asin(R / ρ)` either side of its axis). Each slice and sector also keeps the nearest and farthest from the rotary axis that its positions' counted parts come, so a probe line passes over those its window cannot meet (amendment of 12 Dec 2026). A probe line is walked a tool radius at a time, and only the narrowest cylinders it comes within there, and the widest, are tried. A disc's cells are read once per centre and axis; the positions tried are those whose tool axis is within 60 degrees of the disc's, found by slice and by angle, best first, and a cell is passed over once no position left can lower it. The work is sequential and in pass order, so the program does not depend on the thread count (GC-07).
7. **A fallback plunge into nothing is not named.** Where a pass has no room for a ramp (decision 0695 Q4), but the operation's earlier passes have cut all the material over it, its descent loads nothing. It is not listed in the note of plunges where no ramp fits, nor among the entries that a tool that cannot plunge must refuse.
8. **Nothing new to set.** It is on for every Ramp entry, including saved operations, whose ramped programs change (decision 0048: before the first release).
9. **C is held** (Q-031). On the baluster only 10 of 162 links end within a tool radius of the next pass's start, because adaptive spacing orders its added passes along X, not round A. C is recorded as OI-2336 and is decided once B has been measured.
10. **NFR-12.** Nothing here says a program is safe. Generated G-code remains the user's to verify before it is run on a machine.

## Alternatives considered

- **Carry an in-process stock per pass,** as the simulation does. That is more exact, but the path library cannot depend on the simulation, and a voxel or dexel stock per pass costs memory on thousands of passes.
- **Bound the material over an added pass by adaptive spacing's own measure.** The measure samples and is not a bound (decision 0239, "What is not proved"), so a ramp could start inside material.
- **Count the shank too.** It is not meant to cut, and an operation that drives it through stock already gets the flute-length warning (decision 0509).
- **Apply it to Plunge.** That would shorten plunged programs too, but every saved and golden plunged program would change. The owner asked for the ramp's start (B).

## Consequences

- **Ramped programs are shorter;** everything else is unchanged. Plunge, Lead and Helix programs, and every golden and example program (none uses Ramp), are unchanged.
- On the tutorial baluster, as first built (same build otherwise):

  | Case | Ramp before | Ramp after | Plunge |
  | --- | --- | --- | --- |
  | Finish alone | 10,402 s | 4595 s, 53,198 moves | 4138 s |
  | Rough first, then Finish | 6721 s | 4361 s, 52,978 moves; 6793 s, 72,014 moves with #801 (see below) | 3834 s; 3841 s with #801 |

  - **With issue #801 (merged on `main` while this change waited, 8 Dec 2026),** the descent onto stock that earlier operations left is also bounded from the highest material over discs of the cutter (`StockModel::top_over_disc`), which the record cannot lower: it answers for the material, not for what this operation cut. So after roughing, a Finish's ramps start above what roughing left, as before this change (6793 s against 6721 s), and the gain stays only where an operation starts from the setup's own stock (Finish alone, rotary roughing). Ramps are no less safe. How the record could answer that bound soundly is OI-2341.

  Rough (rotary roughing, Ramp) goes from 2485.5 s to 2404.7 s, because a roughing pass's own stock is the stock at the start of its layer (decision 0033) and the layer's earlier passes are now counted.
- **With the amendment of 10 Dec 2026 (item 4),** measured the same way on `main` with #801 (release build, this container, 4 cores):

  | Case | Ramp before 0750 | As first built | Amended | Plunge |
  | --- | --- | --- | --- | --- |
  | Finish alone | 10,402 s | 4595 s | 6632 s, 66,619 moves | 4138 s |
  | Rough first, then Finish | 6721 s | 6793 s | 5630 s, 63,515 moves | 3841 s |
  | Rough (rotary, Ramp) | 2485.5 s | 2404.7 s | 2463.1 s | - |

  The sound bound gives back part of the gain where the operation starts from the setup's stock, and now gains after roughing too (OI-2341 closed). A grid of 24 cells instead of 16 gave 6531 s and 5540 s, for more time; 16 is kept.
- **Generation time, amended:** the baluster's ramped Finish alone 56 s against 32 s as first built; rough first, both operations, 55 s against 47 s. The public blisk's ramped roughing in rings (`ramp_follows`, a listed long test) takes 178 s against 100 s on the same machine.
- **Generation time:** the baluster's ramped Finish takes about as long as before (30 s against 31 s, 4 cores). The lookup is bounded by the positions within a tool radius along X and within reach in angle.
- **The ramp notes** (decision 0695 Q4) report the ramps as they now are: fewer legs, fewer reversals, fewer steepened ramps.

## Verification

Tests were written first and watched fail ("the second ramp starts 17.000 mm from the axis") before the record was used.

- `openchuck-path`, `ramp_above_cut` (integration):
  - `req_op_11_a_ramp_between_cut_passes_starts_above_what_they_left`: a pass added halfway between two passes 2 mm apart starts the approach distance above their 0.172 mm cusp, never below it and within 0.15 mm of it, not above the 16 mm stock;
  - `req_op_11_req_op_12_a_ramp_beside_uncut_stock_starts_above_it`;
  - `req_op_11_req_op_12_a_ramp_away_from_what_was_cut_starts_above_the_stock`;
  - `req_op_11_a_plunge_between_cut_passes_is_unchanged`.
- `openchuck-path`, `assemble::cut_so_far` (unit):
  - `req_op_12_material_is_never_found_below_where_it_begins`: 400 random ball positions and 300 random lines; the found entry is never below the true one, found by stepping through the true balls. Checked to fail with every floor lowered by 0.5 mm.
  - `req_op_11_req_op_12_material_begins_just_above_where_the_tool_has_been`, `req_op_11_req_op_12_above_the_flutes_and_beyond_the_tool_the_stock_is_whole` and `req_op_11_two_positions_side_by_side_leave_their_cusp`.
- Amendment of 10 Dec 2026 (Q-066), tests written first and watched fail before the record gave its tops (`assemble::cut_so_far`, unit):
  - `req_op_11_req_op_12_a_thin_stripe_between_two_cuts_is_not_missed`: the review's case, a 6 mm flat cutter's two grooves 0.12 mm apart; no probe line meets the strip, and the entry is now above it;
  - `req_op_11_the_top_over_a_disc_the_tool_has_cut_is_lowered`;
  - `req_op_12_the_top_over_a_disc_is_never_below_what_is_left`: 300 random ball positions and 40 random discs; the top is never below the highest material left, found by stepping down 169 columns through the true balls.
  - The ramp, entry, plunge and load-relief tests of `openchuck-path` pass, `ramp_above_cut` included.
- Amendment of 12 Dec 2026 (review of #1182), tests written first and watched fail on the code before it:
  - `assemble::cut_so_far` (unit) `req_op_12_lines_cast_into_a_stock_with_no_disc_tops_bound_nothing_between_them`: the review's case, a 0.1 mm column to Z 10.05 between the probe's lines over cuts through Z 10; the top over the disc was given as 10, and is now at least 10.05;
  - `assemble` (unit) `req_op_11_req_op_12_a_ramp_reads_the_tops_left_where_its_lines_find_the_same`: a cut column between the lines of a finishing probe; the entry stopped above the column at Z 10, and now starts below Z 4, never below the floor;
  - `assemble` (unit) `req_op_12_a_wide_probe_lowered_by_its_rays_alone_is_not_trusted`: a stock with no tops and no reach; the footprint's rays alone lowered the entry from Z 10 to Z 1.2, and now it stays at Z 10;
  - `ramp_follows` (integration) `req_op_11_req_set_09_continuous_roughing_in_rings_ramps_every_layer_round_its_ring`, already on `main`: it failed while the loose bound could raise a roughing layer's ramp above its own stock's rays, and passes with the cap;
  - `assemble::cut_so_far` (unit) `req_op_11_a_window_beyond_where_the_positions_reach_finds_nothing`: 2,000 positions at one place; a window above their reach finds nothing, one through them still finds them;
  - `assemble::cut_so_far` (unit) `req_op_11_req_op_12_a_cone_full_height_at_its_rim_keeps_its_narrower_cylinders` (a cone's rim cylinder has no height; the narrower ones are kept).
  - Not re-measured: the baluster and blisk timings and program lengths above. A roughing pass's own stock is now bounded from its reach from the rotary axis, which can lower less than the rays did, so the rough-first figures may be longer.
- The measurements above were taken with `openchuck-cli regenerate <copy> --post makera-z1 --tool-numbers keep --grouping operation --acknowledge-collision-warnings --acknowledge-partial-path --out <dir>` on copies of the #786 pack's `project-baluster` (owner-checks/786-ramp-tour), with the Finish's `adaptive_spacing = true` and `entry` set to `ramp` or `plunge`.
- Amendment of 14 Dec 2026 (review minors of #1182, issues #1268, #1269, #1270), tests written first:
  - `assemble::cut_so_far` (unit) `req_op_11_req_op_12_a_ball_ends_cylinders_differ_by_at_most_the_step_at_the_rim`: for 3, 6 and 12 mm balls, adjacent cylinders differ by no more than a 48th of the radius in radius and in height, every cylinder is within the profile, and the full-radius cylinder is kept; failed before (a 6 mm ball's step was 0.066 mm);
  - `assemble::cut_so_far` (unit) `req_op_11_req_op_12_a_move_is_sampled_a_quarter_radius_apart_up_to_the_cap`: a 0.2 mm ball takes 8,000 samples over 200 mm and 10,000 over 400 mm. The cap is kept, not raised: it bounds the record's memory, and the effect is only a ramp starting higher.

Not verified: no air or wood cut.
