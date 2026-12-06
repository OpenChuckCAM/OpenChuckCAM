# 0750: A ramp starts above the material the operation's own earlier passes left (OP-11, OP-12, NFR-04, NFR-06, NFR-07, NFR-12, GC-07; issue #1035 B; lane PATH-QUALITY)

- **Status:** Accepted by the project owner on 6 Dec 2026, relayed by the coordinator (decision 0049; Q-032, answer A). Proposed by lane PATH-QUALITY on 6 Dec 2026. Built on the project owner's answers on issue #1035, relayed by the coordinator (decision 0049):
  - "D, then B and C" (29 Nov 2026). D is [decision 0736](0736-new-roughing-and-facing-operations-start-with-a-ramp.md).
  - Q-031, "B now, C after" (6 Dec 2026): build B in this change, and hold C until B is measured.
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

1. **What is counted.** Assembly records the tool's positions along every pass of the operation already cut. Every cutting move is sampled at most a quarter of the tool radius apart, in the machine's coordinates, as it is posted. Rapids inside a pass and the plunges that remove face nubs (decision 0543 section 4, point 3) are not counted.
2. **The tool.** The record holds the tool's cutting part only, up to its flute length, not the shank, as a stack of cylinders inside the tool.
   - The cylinder of radius `r` starts at the profile's height at `r`.
   - Neighbouring cylinders differ by at most a 48th of the tool radius, in radius and in height.
   - For a convex profile, whose height never falls outwards, every cylinder lies inside the tool. A profile that is not convex is not counted at all.
3. **Where it is used.** Only a **Ramp** entry uses it: its start (D5), the rapid down to that start, and the plunge that a ramp falls back to (decision 0695 Q4). These probe the stock with the record's material taken away. Plunge, Lead and Helix entries, links, leaves and retracts probe the stock as before.
4. **Never too little material.** The record takes away only material that the cutting part certainly passed through:
   - what the tool sweeps between samples is not counted;
   - along a probe line, only a few of the cylinders the line comes within are tried, which only counts less as cut;
   - where a probe line leaves the counted space and is in the stock, material is taken to begin there.

   So a ramp may start higher than it needs to, never inside material. A ramp still follows its own pass, raised (decision 0543 section 3), so the part, held regions and tabs are as safe as before.
5. **Where the operation cut nothing nearby,** the ramp starts as before. A pass beside stock that no earlier pass cut starts above that stock: the stock beside the first cut point is under the tool's footprint (decision 0034, as built).
6. **Lookup.** Positions are filed by slice along X, one tool radius wide, and by sector of angle about the rotary axis, each with its own reach (`asin(R / ρ)` either side of its axis). A probe line is walked a tool radius at a time, and only the narrowest cylinders it comes within there, and the widest, are tried. The work is sequential and in pass order, so the program does not depend on the thread count (GC-07).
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
- On the tutorial baluster, after this change (same build otherwise):

  | Case | Ramp before | Ramp after | Plunge |
  | --- | --- | --- | --- |
  | Finish alone | 10,402 s | 4595 s, 53,198 moves | 4138 s |
  | Rough first, then Finish | 6721 s | 4361 s, 52,978 moves | 3834 s |

  Rough (rotary roughing, Ramp) goes from 2485.5 s to 2404.7 s, because a roughing pass's own stock is the stock at the start of its layer (decision 0033) and the layer's earlier passes are now counted.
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
- The measurements above were taken with `openchuck-cli regenerate <copy> --post makera-z1 --tool-numbers keep --grouping operation --acknowledge-collision-warnings --acknowledge-partial-path --out <dir>` on copies of the #786 pack's `project-baluster` (owner-checks/786-ramp-tour), with the Finish's `adaptive_spacing = true` and `entry` set to `ramp` or `plunge`.

Not verified: no air or wood cut.
