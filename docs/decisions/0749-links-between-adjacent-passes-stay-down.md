# 0749: Links between adjacent passes stay down where a straight move is proven safe (OP-14, OP-12, SET-09, NFR-06, NFR-07, NFR-12, GC-07; issues #1171 and #1160; lane toolpath-quality)

- **Status:** Accepted by the project owner on 11 Dec 2026. Originally: Proposed by lane toolpath-quality. It changes the link rule of [0496](0496-low-links-between-finishing-passes.md) and [0033](0033-slice-14-rotary-roughing.md) item 6, and rotary roughing's output with it, the project owner read it before the pull request was merged.
- **Date:** 6 Dec 2026.
- **Issues:** #1171 (simultaneous finishing retracts many times round a plain cylinder), #1160 (axial roughing wastes time with small retractions and moves).
- **Amends:** 0496 item 1 and 0521 item 1 (what `low` does), and 0033 item 6 (roughing's lowered links).
- **Open items:** OI-2334 (whether the owner wants the shared rule, or an option to switch it off); OI-2335 (the original project of #1171 could not be fetched, so the cause of its many short paths is not confirmed).

## Context

Both issues are one fault seen in two strategies. Between two passes the assembly (`assemble.rs`) always leaves the cut, goes up, moves across and comes down again. Low links (0496, 0521, 0033 item 6) shorten the climb to the approach distance above the highest stock under the tool, but the tool still rises and falls at each pass, by the stock above the surface plus the approach distance, at the rapid Z speed (600 mm/min on the Z1). Where passes are short, or a pass is broken into many pieces (shank breaks, the drive splitting at a disagreement, a held region), the lift and drop is most of the time. The next pass starts within a stepover of where the last ended, so there is nothing to climb over.

## Decision

1. **The rule.** When the next pass starts no more than 4 tool radii from where the tool is, the assembly links to it with one straight move (A turning with the axes, as the post writes it) at the cutting feed, with no lift, if all of these hold:
   - the part is no nearer the tool anywhere on the move than at the nearer of the two ends, less the tolerance. The move is split in parts of at most a quarter of a tool radius, and each part is proven by the gap query (decision 0729), A turn included (the same query simultaneous finishing proves its moves with);
   - the stock under the tool's footprint, at samples half a tool radius apart with A included, nowhere stands higher above the tip than it does at the higher of the two ends, plus the tolerance: the move removes no more than the passes at its ends do. In air at both ends the move stays in air;
   - the move does not lie over a held region's keep-out interval (SET-09);
   - the pass is entered by a plunge (the entry styles with a lead, a ramp or a helix keep their links), does not start a helical turn or ask to turn above a radius, and the collision oracle allows the move.
   Any condition that fails leaves the link exactly as it was.
2. **Where.** It applies to passes that may be linked low: every pass of an operation whose **Links between passes** is **Stay low where clear** (0496, 0521), and every rotary roughing pass, which has its own stock. With **Retract to the clearance** nothing changes, and the program is byte-identical.
3. **What is written.** One `Linking` move at the cutting feed. A note says how many links between adjacent passes stayed down. The generated G-code is still the user's to verify (NFR-12); the parameter text says the stay-down check is made at sampled points.
4. **Determinism.** The check is serial and sampled in a fixed order; the same project, post and version give the same bytes at any thread count (GC-07, NFR-06).

## Alternatives considered

- **A new option beside Links between passes.** More to learn, and the choice already says "stay low where clear"; a stay-down move is the lowest a link can be. Raised as OI-2334 for the owner.
- **Joining the pieces in the strategies.** Each strategy would need its own rule and would not reach roughing's layer-to-layer links; the assembly sees every adjacent pair.
- **Proving the whole move with one gap query.** Its bound did not converge for a turn of about 12 degrees at the end of a cylinder (lower bound -1.2 mm for a true gap of 0), so the move is proven in short parts.

## Consequences

- **Code:** `openchuck-path` `assemble.rs` (`stay_down_link`), `assemble/entry.rs` (`is_plunge`), `simultaneous.rs` (`axis_turn` shared). No parameter, no project schema change.
- **Library:** the output of rotary roughing and of low links changes, so the library family takes a minor bump and a changelog entry (decision 0048).
- **Tests:** `crates/openchuck-path/tests/stay_down_links.rs`: `req_op_14_adjacent_passes_are_linked_without_lifting_or_a_rapid`, `req_op_14_stay_down_links_are_one_feed_move_with_the_same_cuts`, `req_op_14_retract_links_are_unchanged`, `req_op_14_a_link_beyond_the_reach_is_not_kept_down`, `req_set_09_a_link_over_a_held_region_is_not_kept_down`, `req_op_12_req_nfr_12_stay_down_links_never_gouge_a_cone`, `req_gc_07_req_nfr_06_stay_down_links_are_identical_at_1_2_and_n_threads`.
- **Documents:** the user guide (Links between passes), the release notes, the open-items register and the decision index.

## Verification

Verified on the branch with `cargo test -p openchuck-path --test integration` (the `stay_down_links`, `axial_links`, `descent_feed` and `finishing_links` modules) and, with the STEP worker built (`--features kernel`) and `--features kernel-tests`, the `step_pipeline`, `step_strategies`, `step_drilling` and `step_selection` tests.

- The face-flow golden programs (`face_flow_makera-z1.nc`, `face_flow_linuxcnc.ngc`) changed as intended: each lift, rapid turn and plunge between two adjacent passes on the surface became one `A` move at the cutting feed (6 links per program). They were blessed with `OPENCHUCK_BLESS=1` and the diff read.
- The `selection` test caught an earlier rule that joined regions leaving different stock; the rule now requires the end gaps to agree within the tolerance.
- Review findings applied: a link whose sample count would exceed the cap is declined; the stock is also probed a quarter radius either side of the line of the move; links are counted only when a move was written.
- Cost: a proof is a gap query for each part of the move, 0.2 to 0.6 s each in a debug build on the 43 000-triangle test band. Where the links are not provable (the lobed and banded roughing fixtures, 128 of 129 links declined), the first version made the adaptive roughing tests up to six times slower (`adaptive::req_op_04_req_op_11_roughing_keeps_its_stock_to_leave` 26 s without links, 158 s with) and timed out the CI test shares. An assembly now stops trying after 4 declined links in a row (`STAY_DOWN_PATIENCE`, in pass order, so the output is the same on every run); that test runs in 30 s. The full `openchuck-path` suite passes (1071 integration tests).
- Stock bound: on stock that earlier operations left (not convex; one-cell columns can stand anywhere), the stock under the cutter is bounded from the model's tops over discs of the cutter with the cutter's own profile (`swept_entry`, as a rapid is), so a ball tool is not declined for stock its profile clears; a model that gives no tops leaves the link as before. Test `req_op_14_req_op_11_req_sim_06_a_thin_column_between_the_rays_stops_a_link_staying_down` (a column 0.1 mm wide between the rays; it fails with the rays alone, passes with the bound). The setup's own stock and a pass's own stock are still read by rays across the footprint and beside the line of the move (a quarter radius either side), as they give no tops over discs; a column thinner than that spacing in a pass's own stock can still be missed there.
- Amendment of 14 Dec 2026 (issue #1215), proposed with the same status: on stock that earlier operations left, the two ends are held to what the rays certainly find there (a bound from below), not to the band-bounded read (a bound from above, up to a band's rise, about 0.1 mm, too high). The interior is still read from above. An end read too high could let through an interior that cuts more than either end. Test `req_op_14_req_op_12_req_sim_06_a_column_the_ends_clear_but_the_middle_cuts_stops_a_link_staying_down`: a column 0.05 mm over the bar, 0.6 mm from the start of a link whose start the ball clears, was passed before (the link stayed down and cut 0.05 mm of it) and is declined now. Links of a bar with no column are unchanged: 31 links, none lifted, before and after (generation 1.3 to 1.4 s before, 1.4 to 1.5 s after, debug build, the `stay_down_links` fixture). A link over stock whose height the rays do not find at an end, where only the bands see material, is declined now: that is the cost.
- Not verified: no fixture produces a descending roughing stay-down link (five roughing fixtures, a raised band, a raised lobe, a cone at two stepdowns and a cylinder, with plunge entry, give none: roughing links there are lifts), so the descent cap on a stay-down link (`limit_descent`, decision 0548's allowance) is covered by the code and not by a test; the test that stood for it passed with no links and was removed. Also not verified: a column thinner than the ray spacing in a pass's own stock (above). The stay-down link's descent cap uses decision 0548's allowance (descent plus one written unit), as the cuts do; a review finding that the post's rounding of A adds to the written Z travel applies to the cuts too and is left to a separate change.
