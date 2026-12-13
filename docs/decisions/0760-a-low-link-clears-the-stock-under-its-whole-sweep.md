# 0760: A low link clears the stock under the tool's whole sweep, not only under its probes (OP-14, SIM-06, NFR-12, GC-07, NFR-06; issue #1236; lane toolpath-quality)

- **Status:** Proposed by lane toolpath-quality. Not accepted: it changes how [0496](0496-low-links-between-finishing-passes.md) item 3 checks a lowered link, and with it the programs of operations with low links and rotary roughing's lowered links near stock of an irregular shape, so the project owner reads it before the pull request is merged.
- **Date:** 13 Dec 2026.
- **Issue:** [#1236](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1236): on the leaned blisk showcase, simultaneous finishing with **Links between passes** on Low made rapids 0.19 to 0.49 mm into the stock between the blades, where rotary roughing and swarf leave stock of an irregular shape, and `openchuck-cli simulate` failed the run.
- **Requirements:** OP-14 (links never cross stock or part), SIM-06 (later operations work against the stock earlier ones left), NFR-12 (the user verifies the G-code), GC-07 and NFR-06 (determinism). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [0496](0496-low-links-between-finishing-passes.md) item 3 (the link height is read from "nine probes across" the tool "at any sample of the straight move, samples at most half a tool radius apart", and "a very thin feature of stock left by earlier operations between samples could be missed"), and so the same rule as used by [0521](0521-low-links-for-helical-rest-and-simultaneous-finishing.md) and [0033](0033-slice-14-rotary-roughing.md) item 6.
- **Builds on:** issue #801 (the tops over discs, `StockModel::top_over_disc`, and the narrower read by the stock's margin, which made the rapid approach find a sliver between its lines).
- **Open items:** closes OI-1742 (a swept-stock bound for lowered links). None added. No project schema number, no library version change.

## Context

A link that is lowered below the retract height (`local_link_height` in `openchuck-path/src/assemble.rs`) holds the tool's tip the approach distance above the highest stock it finds under the tool along the straight link. Since 0496 it found that stock with nine lines cast down the tool's axis, at the centre, at one tool radius out on the four axes and at 0.7 of it on the diagonals, at samples at most half a tool radius apart (A included, measured at the link height). The record said so, and OI-1742 asked for a swept bound.

The stock that earlier operations left is not convex. Between the blades of a blisk, roughing and swarf leave stock of an irregular shape; a blade itself is a thin wall. A piece of it that stands under the tool between the lines (a 2 mm ball's lines are 0.7 to 1 mm apart), or between two samples near the tool's edge, is not seen, and the rapid cuts it. The rapid approach had the same gap and closed it for #801 by reading the highest material over discs about the tool's axis, which the simulation's stock gives (`DexelStock::top_over_disc`) and which never misses material in the disc. The links did not use it.

## Decision

1. **The lines first, as before.** The nine lines are still cast at the samples. What they find is stock the tool meets, so the link is never lower than they hold it, and the reads below start from it.
2. **Where the stock gives tops over discs, the link reads them over the whole sweep.** The link is split into parts (eight samples each at first). A part's read (`Sweep::part_top`) is the disc about the tool's axis at the middle of the part, of the tool's radius widened by how far the footprint moves in half the part: its shift along and across the axis, plus the turn of A carrying stock that stands no further out than the stock's largest radius (and never beyond the link's height, as the assembly refuses a stock that reaches it). A turn by up to `phi` also raises a point that stands `w` across the axis by at most `w * phi` in the turned position, so `(radius + widening) * phi` is added to the height read. Every position of the tool in the part lies in the disc, so no stock under it is missed. The tool is taken as flat at its tip over the disc, as the lines took it. The disc is read narrower by the stock's margin (`top_over_disc_margin`), as for #801: the simulation cuts a column only where the tool meets its centre line. Over a stock that says it is the same at every angle of A (`StockModel::turns_unchanged`, the setup's round stock), the turn changes nothing under the tool and adds nothing.
3. **Refined until the read is tight, only where it matters.** A part whose read is higher than the highest stock found so far is halved, until its widening and lift together are no more than the operation's tolerance (at least 0.001 mm). So a wall the tool passes more than the tolerance beside does not raise the link, and a turn over stock that it leaves the same adds no more than the tolerance. A part read no higher than the highest found so far is not read further, and once the stock found means the link must go to the retract height anyway, the search stops. A link makes at most 20,000 reads; past that, each part left is taken at its first read, which is never lower than the stock. The parts are taken in order along the link on one thread, so the program is the same on every run and at every thread count (GC-07, NFR-06).
4. **Rotary roughing's pass stock gives tops too** (the owner's ruling during review: fix roughing as well). The height-field stock that rotary roughing checks its links against (`HeightStock`, `field.rs`) now gives a top over a disc: for every cell of its grid that the disc can reach, the cell's dilated top times the least cosine between the disc's angle and the cell's span of A, which bounds the cell's material over the disc from above. So roughing's lowered links are read over the whole sweep too. A stock that still gives no tops is held by the lines at the samples alone, as before.
5. **What it applies to.** Every link `local_link_height` lowers: low links between finishing passes (axial, indexed, helical, simultaneous, rest machining and Facing's), checked against the setup's stock or what earlier operations left, and rotary roughing's links checked against its pass stock. A link that cannot be lowered retracts as before, and is counted in the note as before.
6. **The setting's text.** The **Links between passes** description no longer says the stock is checked at sampled points and that a thin feature could be missed; it says the stock is checked under the tool's whole path along each link. It still says the generated G-code is the user's to verify (NFR-12). The user guide says the same.

## Alternatives considered

- **More lines, or samples closer together.** Narrows the gap but never closes it: a thin enough wall still fits between lines. The discs bound everything within them.
- **Read each part once, at half a tool radius, without refining.** Tried first: a part's disc was a quarter of a tool radius wider than the tool, read as flat, so a wall the tool passes 0.2 mm beside raised the link or sent it to the retract height, and every link that turned A was lifted by up to half its part's turn (0.74 mm for a 6 mm ball turning half a turn at a 25 mm link height) even over round stock. The review of the branch found both; refining where a read would raise the link removes them.
- **Read the discs with the tool's profile (the bands of `banded_entry`), not flat.** Lower links beside steep stock, at about ten reads per part for a 2 mm ball instead of one. Not needed for the fix; the flat read is what the lines did.
- **Use the tops only for stock left by earlier operations.** The analytic stock gives exact tops too, and a box stock's corner can fall between lines as well; one rule is simpler and never lower than the lines found at the same place.

## Consequences

- A link is never lower than before: the lines still hold it. It is higher only where the reads find stock under the tool that the lines missed (a thin piece between the lines or between two samples), plus at most the tolerance where it passes within the tolerance of stock or turns over stock that does not say it is round. Programs with low links can change there; programs whose links retract do not.
- The reads cost generation time where the stock gives tops; see *Verification*.
- No API change, no project schema change.

## Verification

Environment: debug test builds and release CLI builds, 4-core container shared with the test runs; base `main` `3393d72`; the change is the commit on the pull request that adds this record.

**Tests (by requirement ID), written first and seen to fail before the change.**

- `assemble::tests::req_op_14_req_sim_06_req_nfr_12_a_low_link_clears_stock_between_its_probes` (unit, `openchuck-path`): a 2 mm ball links 8 mm along X over a floor with a one-cell column (0.1 mm square, as the simulation keeps the stock) standing 4 mm above the pass ends: between the lines of one sample (0.35 mm across), and between two samples 0.98 mm across, where no sample's lines or one-radius disc reach it. The ball swept along the link at the height found must not reach the column. On `main` the link was at 2 mm, through the column. A column 1.5 mm across, beyond the tool, keeps the link at the approach distance over the pass ends.
- `assemble::tests::req_op_14_req_sim_06_req_nfr_12_a_turning_low_link_clears_a_pin_its_turn_reaches` (unit): a 2 mm ball links a quarter turn at a pass-end height of 10 mm; a pin to 12 mm at X 0.4 (which no line ever meets) stands midway between the middles of the link's first two parts, 1.19 mm across the axis at either, so only the turn's widening carries it under the tool. The ball must pass over it, and the link stays low. Fails on `main`, and fails with the turn's widening left out.
- `assemble::tests::req_op_14_req_nfr_12_a_part_of_a_link_bounds_every_position_in_it` (unit): for a 2 mm ball turning 40 degrees and moving 3 mm, four parts of the link are each checked against the tool placed at 401 positions in them over twelve pins: no pin point within the tool's radius stands above the part's read. Fails with the lift left out.
- `assemble::tests::req_op_14_req_nfr_12_a_wall_beside_a_low_link_does_not_raise_it` (unit, from the review): a 2 mm ball links 8 mm along a wall 1.2 mm from its axis standing 4 mm over the pass ends; the link stays 1 mm (the approach distance) over the ends, as with the lines, and a wall 0.9 mm from the axis holds it over the wall. Failed on the first version of the change, which raised it.
- `assemble::tests::req_op_14_req_gc_07_a_link_turning_over_round_stock_stays_low` (unit, from the review): a 6 mm ball links half a turn round a round stock of 20 mm at a 25 mm link height; the link is at 21 mm exactly over the setup's round stock, and within the tolerance of it over round stock that does not say it is round. Failed on the first version of the change (21.74 mm).
- `entry_link_stock::req_op_14_req_sim_06_req_nfr_12_a_low_link_clears_a_pin_left_between_its_probes` (integration): a strategy's two passes with a low link between them over round stock with a pin 0.1 mm square standing 3.5 mm above it, 1 mm across the link, as stock earlier operations left. The file's independent check sweeps the ball and the shank along every rapid at 0.1 mm steps. On `main` the rapid entered the pin; with the change no rapid enters the stock, and the link is still below the retract height. A pin 5 mm across leaves the link at the approach distance over the round stock.

**The stand-in part** (the hub with six thin leaned blades of the #1235 owner check, rotary roughing as there, then Simultaneous finishing with a 2 mm ball and **Links between passes** on Low; `openchuck-cli simulate`, release builds, cell 0.1 mm, run one after the other on an otherwise idle container): on `main` no rapid cut is found either, so this part does not reproduce the issue; it shows the change keeps the run clean and what it costs.

| Build | Rapid cuts | Finish moves | Finish time | Deepest overcut | Generate and simulate |
| --- | --- | --- | --- | --- | --- |
| `main` `3393d72` | none | 49,024 | 1:34:28 | 0.0828 mm | 18.9 s |
| with the change | none | 49,046 | 1:34:33 | 0.0828 mm | 20.9 s |

The first version of the change (each part read once, without refining) gave 1:34:52 and 40.5 s on the same part.

Three variants of the stand-in on `main` (a 3.175 mm ball; roughing at a 2 mm stepdown with 0.6 mm left; roughing round the part from A 0) found no rapid cut either.

- `field::req_op_14_req_nfr_12_the_field_bounds_its_material_over_a_disc` and `field::req_op_14_req_nfr_12_the_field_bounds_a_thin_pin_over_a_disc` (integration, `openchuck-path`): the roughing pass stock's top over a disc is never below its material in the disc (a cut cylinder, and a thin pin read by discs beside it and wide discs at several angles of A), and a far disc reads about the round stock. Seen to fail with the cell's span of A across the disc's angle, its least cosine, or its gap to the disc taken wrongly.
- Rotary roughing's goldens: the tutorial piece's program (`testdata/golden/examples/baluster_makera-z1.nc`) changes in its roughing links only, each at most 0.001 mm higher (one link split by a step of 0.001 mm), blessed in this change.

**The issue's project** (`low-link-rapid-into-stock.zip`, supplied by the owner during review; seven operations: two of rotary roughing, three of swarf on the blade walls, then Simultaneous finishing "Floor and fillets" and "Hub, spinner and blade tips"; `openchuck-cli simulate`, release builds with the STEP kernel, cell 0.1 mm). As uploaded, the Hub operation has Low links and Floor and fillets retracts; the second row sets Floor and fillets to Low as well, as in the issue.

| Project | Build | Rapid cuts | Floor and fillets | Hub, spinner and blade tips | Rough / Rough the passages |
| --- | --- | --- | --- | --- | --- |
| as uploaded | `main` | one touch of 0.071 mm (a note, Hub) | 2:41:02 (retract) | 1:04:02 | 2:52:28 / 2:14:06 |
| as uploaded | finishing reads only | none | 2:41:02 (retract) | 1:05:16 | unchanged |
| both Low | `main` | **a rapid 0.183 mm into the stock** (Floor and fillets; the run fails, "1 problem found"), and touches of 0.004 and 0.071 mm | 1:13:47 | 1:04:02 | 2:52:28 / 2:14:06 |
| both Low | finishing reads only | none | 1:14:13 | 1:05:16 | unchanged |
| both Low | with the change (roughing too) | none | 1:14:13 | 1:05:16 | 2:52:34 / 2:15:42 |

So the issue reproduces on `main`, and with the change both finishing operations simulate with no rapid cut and keep their Low links: Floor and fillets takes 26 s longer and the Hub operation 1:14 longer, against 2:41:02 with links retracting. Roughing's links stay down where they did (63 and 1) and its time grows by 6 s and 1:36. The deepest overcut is 0.0617 mm in all the runs with the change.

**Not verified.** Generation time on the blisk was measured only roughly (the runs shared the container with the test suite). Other projects whose rotary roughing links the change moves.
