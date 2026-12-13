# 0760: A low link clears the stock under the tool's whole sweep, not only under its probes (OP-14, SIM-06, NFR-12, GC-07, NFR-06; issue #1236; lane toolpath-quality)

- **Status:** Proposed by lane toolpath-quality. Not accepted: it changes how [0496](0496-low-links-between-finishing-passes.md) item 3 checks a lowered link, and with it the programs of operations with low links (and rotary roughing's lowered links) near stock of an irregular shape, so the project owner reads it before the pull request is merged.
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

1. **Where the stock gives tops over discs, the link reads them over the whole sweep.** The link is split into the same parts as before (half a tool radius each, A's turn measured at the link height). A part's read is the disc about the tool's axis at the middle of the part, of the tool's radius widened by how far the footprint moves in half the part: its shift along and across the axis, plus the turn of A measured at the link height, beyond which no stock stands (the assembly refuses a stock that reaches the retract height). A turn also lifts what it carries by up to that much, which is added to the height read. So every position of the tool along the link lies in some part's disc, and no stock under it is missed. The tool is taken as flat at its tip over the disc, as the lines took it, so the height found is never lower than where the tool meets the stock. The disc is read narrower by the stock's margin (`top_over_disc_margin`), as for #801: the simulation cuts a column only where the tool meets its centre line.
2. **Cheap where the link is clear.** The parts are read eight at a time first, and a read is halved only while it is higher than the highest stock found so far; once the stock found means the link must go to the retract height, the search stops. The parts are taken in order along the link on one thread, so the program is the same on every run and at every thread count (GC-07, NFR-06).
3. **A stock that gives no tops** (the height-field stock of the field strategies) is probed by the lines at the samples, as before.
4. **What it applies to.** Every link `local_link_height` lowers: low links between finishing passes (axial, indexed, helical, simultaneous, rest machining and Facing's), checked against the setup's stock or what earlier operations left, and rotary roughing's links checked against its pass stock, where those stocks give tops. A link that cannot be lowered retracts as before, and is counted in the note as before.
5. **The setting's text.** The **Links between passes** description no longer says the stock is checked at sampled points and that a thin feature could be missed; it says the stock is checked under the tool's whole path along each link. It still says the generated G-code is the user's to verify (NFR-12). The user guide says the same.

## Alternatives considered

- **More lines, or samples closer together.** Narrows the gap but never closes it: a thin enough wall still fits between lines. The discs bound everything within them.
- **Read the discs with the tool's profile (the bands of `banded_entry`), not flat.** Lower links beside steep stock, at about ten reads per part for a 2 mm ball instead of one. Not needed for the fix; the flat read is what the lines did.
- **Use the tops only for stock left by earlier operations.** The analytic stock gives exact tops too, and a box stock's corner can fall between lines as well; one rule is simpler and never lower than the lines found at the same place.

## Consequences

- Links near stock of an irregular shape, or beside a thin wall, can be a little higher than before, or retract where they were lowered; elsewhere a link is at the same height or higher by at most the stock the lines missed. Programs with low links can change; programs with links that retract do not.
- No API change, no project schema change.

## Verification

Environment: debug test builds and release CLI builds, 4-core container shared with the test runs; base `main` `3393d72`; the change is the commit on the pull request that adds this record.

**Tests (by requirement ID), written first and seen to fail before the change.**

- `assemble::tests::req_op_14_req_sim_06_req_nfr_12_a_low_link_clears_stock_between_its_probes` (unit, `openchuck-path`): a 2 mm ball links 8 mm along X over a floor with a one-cell column (0.1 mm square, as the simulation keeps the stock) standing 4 mm above the pass ends: between the lines of one sample (0.35 mm across), and between two samples 0.98 mm across, where no sample's lines or one-radius disc reach it. The ball swept along the link at the height found must not reach the column. Before the change the link was at 2 mm, through the column; after it, above the column. A column 1.5 mm across, beyond the tool, keeps the link at the approach distance over the pass ends.
- `entry_link_stock::req_op_14_req_sim_06_req_nfr_12_a_low_link_clears_a_pin_left_between_its_probes` (integration, `openchuck-path`): a strategy's two passes with a low link between them over round stock with a pin 0.1 mm square standing 3.5 mm above it, 1 mm across the link (between the lines, inside a 6 mm ball's reach), as stock earlier operations left. The file's independent check sweeps the ball and the shank along every rapid at 0.1 mm steps. Before the change the rapid entered the pin; after it, no rapid enters the stock, and the link is still below the retract height. A pin 5 mm across leaves the link at the approach distance over the round stock.

**The stand-in part** (the hub with six thin leaned blades of the #1235 owner check, rotary roughing as there, then Simultaneous finishing with a 2 mm ball and **Links between passes** on Low; `openchuck-cli simulate`, cell 0.1 mm): on `main` no rapid cut is found either, so this part does not reproduce the issue; it shows the change keeps the run clean. See *Not verified*.

| Build | Rapid cuts | Finish moves | Finish time | Deepest overcut |
| --- | --- | --- | --- | --- |
| `main` `3393d72` | none | 49,024 | 1:34:28 | 0.0828 mm |
| with the change | none | 49,048 | 1:34:52 | 0.0828 mm |

Three variants of the stand-in on `main` (a 3.175 mm ball; roughing at a 2 mm stepdown with 0.6 mm left; roughing round the part from A 0) found no rapid cut either.

**Not verified.** The issue's own project (`low-link-rapid-into-stock.zip`, and the showcase's "Floor and fillets" operation): the session could not download issue attachments, and the showcase repository is outside its access, so whether both operations now simulate with no rapid cut, and how much of the Low links' time saving they keep, is left to an owner check (the pull request refers to the issue and does not close it). Generation time on the blisk with low links. Rotary roughing's lowered links on a part where the change moves them.
