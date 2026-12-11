# 0759: Simultaneous finishing splits a move with no tool at its middle at the tool dropped there, so a sharp edge is not cut across (OP-12, NFR-06; issue #1213)

- **Status:** Accepted by the project owner on 11 Dec 2026, relayed by the coordinator (decision 0049). Proposed on 10 Dec 2026. The owner accepted, before the build (relayed), that the change may alter the programs of saved operations with the Thorough gouge check off where they now cut a sharp edge (item 3).
- **Date:** 10 Dec 2026.
- **Issue:** [#1213](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1213) (blisk simultaneous finishing: more areas left uncut with the Thorough gouge check, and deeper tip cuts with it off), and its findings comment of 8 Dec 2026.
- **Requirements:** OP-12 (never cut into the model beyond the tolerance for the tool), NFR-06 and GC-07 (determinism), NFR-12 (the user verifies the G-code). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [decision 0752](0752-thorough-check-by-separation-on-by-default.md) item 4 ("an operation saved without the setting keeps its program"): see item 3.
- **Builds on:** [decision 0363](0363-simultaneous-finishing-off-axis-sections-walls-and-held-ends.md) item 2 (the raised tool at a move's middle), [decision 0729](0729-continuous-seed-and-whole-tool-clearance.md) (the proof's split of a move that fails, Q3 and Q4).
- **Open items:** none added or closed. No project schema number, no library version change.

## Context

Simultaneous finishing refines each move by halving it at the tool placed at its middle on the track (`refine_from` in `openchuck-path/src/simultaneous.rs`). The findings on #1213 logged every move the Thorough gouge check left out on the STEP blisk (with #1214's trims): each was past the halving limit, through a raised tool, its two ends at the same track parameter to six digits with their contacts 0.02 to 1.4 mm apart, and **no tool at its middle**. There the drive jumps over a sharp convex edge (a blade's tip): at one track parameter the tool rests on the flank on one side and on the tip on the other, and the straight move between them cuts the corner off the edge.

With no middle node, the refinement had nothing to split at:

- with the Thorough gouge check on, the proof failed the move, the split found no middle (`None` gives no split) and the move was left out and listed;
- with it off, the move reached the arm "a shorter one is kept: a middle with nothing under it (a hole or a seam narrower than the tool) is no reason to break", and was kept without any test, cutting the tip.

The findings prototyped a split at the tool dropped at the middle of the straight move, which removed both symptoms on #1214's head.

## Decision

1. **The pivot.** Where a move has no tool at its middle, the tool is dropped at the middle of the straight machine move (linear axes and A each halfway), along the move's own axis there, whatever the ends' track parameters (`Plan::pivot`). The straight move's cut-in at its middle is read from that drop as the move test reads it (`deviation_of`). No pivot is taken where the drop meets nothing or where the shank, wider than the cutting part, meets the part there.
2. **Where it splits.**
   - In the no-middle arm (both settings of the Thorough gouge check), a move that travels further than the chord is split at the pivot when the straight move cuts in at its middle by more than the chord. A move that cuts in no more is kept whole, as before: over a hole or a seam narrower than the tool the tool dropped there rests on its rims, no higher than the move, so nothing changes there.
   - In the proof's split (check on), a move with no middle is split at the pivot instead of being left out. The existing filter on the track parameter stays for a middle node and a raised one; the pivot's parameter is the ends' middle even where they are equal.
   - Both are bounded as the raised moves are, by `MAX_DEPTH + RAISES` halvings, and the proof's split by its `GOUGE_SPLITS`.
3. **Saved operations (amends decision 0752 item 4).** An operation saved without the Thorough gouge check keeps its setting, but its program changes wherever such a move cut a sharp edge: the move is split instead of kept. The owner accepted this before the build (relayed). Where no such move occurs the program is byte-identical (see *Verification*: the blisk, both settings).

## Alternatives considered

- **Turn the Thorough gouge check on for saved operations.** Not needed for this: the split acts with the check off too, and decision 0752 item 4 keeps the setting as saved.
- **Split whenever the straight move is off the pivot by more than the chord, either way (the prototype).** A straight move below the pivot (the tool could go lower) cuts nothing; splitting there would make the tool dip into every seam narrower than the tool. Only a cut in splits.
- **Relax the proof's track-parameter filter for every split (the prototype's `>=`).** Kept strict for middle and raised nodes, whose behaviour is unchanged; the pivot alone is exempt.

## Consequences

- A move whose ends straddle a sharp convex edge with no tool between them rolls round the edge in short moves, with the check off and on, instead of cutting the edge or being left out.
- Programs change only where the no-middle arm met a move that cuts in, or the proof's split met a move with no middle; elsewhere they are byte-identical.

## Verification

Environment: release builds, 4 threads, 4-core container; base `main` `1e30413` (with #1214 merged); the change is the commit on the pull request that adds this record. Evidence: [docs/archive/0759-pivot-split-at-sharp-edges](../archive/0759-pivot-split-at-sharp-edges/README.md).

**Tests (by requirement ID), written first and seen to fail before the change.**

- `simultaneous::tests::req_op_12_a_move_with_no_tool_at_its_middle_is_split_round_a_sharp_edge` (unit, `openchuck-path`): the refinement is given a move with no tool at its middle round a sharp edge of a square bar (a 3 mm ball resting on the edge at both ends, 8 degrees apart, 1.2 mm of tip travel; kept whole it cuts 0.12 mm into the bar), past the halving limit as on the blisk. Before the change it failed in both settings: with the check off the move was kept whole, with it on it was left out. After it, in both settings, the move is split, nothing is left out, and no move reaches more than the 0.01 mm tolerance into the bar (each move sampled at 101 poses, the linear axes and A moved in proportion).
- `simultaneous::req_op_12_a_short_move_over_a_seam_narrower_than_the_tool_is_kept_whole` (integration): on a cylinder, the drive finds nothing over a band half a move wide while the tool rests on both sides; the program and the areas listed are the same as without the band, with the check off and on.

A test at the level of the whole strategy on a mesh was tried and dropped: on a mesh the continuous seed (decision 0729, Q1 A) rolls round the edge without a jump, and no wrapper of the drive's rays or drops reached the no-middle arm with ends closer than the tool's reach; the blisk's jumps come from the exact faces' drops.

**The blisk** (`testdata/examples/blisk-start`, one Simultaneous finishing operation, 3 mm ball, defaults, saved without the check; `regenerate` and `simulate --cell 0.05`):

| Run | Generation | Deepest overcut | Areas left uncut | Most material left | Moves |
| --- | --- | --- | --- | --- | --- |
| `main`, check off | 187 s | 0.0294 mm | - | 2.59 mm | 79,701 |
| change, check off | 149 s | 0.0294 mm | - | 2.59 mm | 79,701 |
| `main`, check on | 645 s | 0.0294 mm | 1 (X 60, the hub's end face, 54 mm², not shown) | 2.59 mm | 80,755 |
| change, check on | 594 s | 0.0294 mm | 1 (the same) | 2.59 mm | 80,755 |

The G-code with the change is byte-identical to `main`'s in both settings (SHA-256 in the evidence): on `main` `1e30413` the blisk no longer meets a move with no tool at its middle that cuts in. Both symptoms of #1213 are gone on that `main` already: with the check on, 1 area left uncut (34 in the issue, 6 before #1107); with it off, a deepest overcut of 0.0294 mm, within one cell (0.152 mm in the issue, 0.094 mm before #1107). The 15 hidden areas "too narrow for this tool" are unchanged. The time differences are of runs sharing the container with other work, not of the change.

**Not verified.** Which change on `main` since the findings removed the blisk's jumps (#1194's continuous seed and #1214's merged form are the candidates); the pivot on a real part where it changes the program (none of the runs above met it); other parts and tools on the command line; the proof's pivot split (check on, no middle, straight move within the chord at its middle) is not reached by the tests: with no middle and a cut in, the no-middle arm splits first.
