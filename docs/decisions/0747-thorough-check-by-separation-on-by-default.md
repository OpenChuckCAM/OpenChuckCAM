# 0747: The Thorough gouge check proves each move by separation, and is on by default for new simultaneous finishing operations (OP-12, NFR-04, NFR-06)

- **Status:** Proposed on 5 Dec 2026, built to the project owner's approval of 5 Dec 2026 (relayed, decision 0049). Awaiting the owner's acceptance of this record; its pull request stays a draft until then.
- **Number:** 0747, the next free number across `main` and the unmerged branches (0746 the highest, on `lane/lane-simul-edge`), provisional until release. No project schema number: the project file is unchanged (see item 4).
- **Date:** 5 Dec 2026.
- **Requirements:** OP-12 (never cut into the model beyond the tolerance for the tool), NFR-04 (the time it may cost), NFR-06 and GC-07 (determinism), NFR-07 (no crash on input), NFR-12 (the user verifies the G-code). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [decision 0729](0729-continuous-seed-and-whole-tool-clearance.md), its *Layer* term (item 3) and the default of the Thorough gouge check (item 4).
- **Supersedes:** decision 0746 (the check on by default for a ball end only; PR #1152, closed, never merged, branch `lane/lane-simul-edge` kept for reference only). Nothing of 0746 was released.
- **Builds on:** [decision 0730](0730-cheaper-move-proof.md) (spike SP-16, candidate O4b) and the owner's answer Q-MEASURE (a) of 5 Dec 2026, relayed: measure C in the checker's version, which counts nothing deeper than the layer; and [decision 0255](0255-bounded-tool-contact-checker.md) (the independent checker).
- **Open items:** closes OI-2331 and OI-2311's build (the default for every tool shape, for new operations only); OI-2303's condition on #1107 is met by it (see *Verification*).

## Context

OI-2331: the default move check of simultaneous finishing tests each move at its middle and its quarter points, so a sharp convex tip passed between them is not seen: on the public blisk with a 3 mm ball, `main` cut the blade tips 0.094 mm deep at a 0.05 mm simulation cell where the Thorough gouge check keeps them within 0.051 mm. Decision 0729's check (tier B) proves every move, but costs 1.5 to 3.3 times the generation time with a ball and up to 19 times with a flat end on an STL part, so it was off by default. Spike SP-16 (decision 0730) found a proof that costs 3 to 20% of tier B's check and never fails a move tier B proves. The owner chose measure C in the checker's version (Q-MEASURE (a)) and approved building it, on by default for every tool shape, for new operations only.

## Decision

1. **The proof.** The Thorough gouge check proves a move by separation (decision 0730, O4b), in `openchuck-path` (`move_proof`):
   - Each triangle has a *slab*, a convex polytope built once per operation: the points measure C counts as a cut under it, from the allowance (less the triangle's error against its exact face) down to the layer (plus that error), inside the triangle's prism, and the allowance below the plane of each convex neighbour (the neighbours of decision 0729, *Overcut depth*, option A; at most 16, the nearest; one left out only makes the slab larger).
   - A move is cut into stretches by the sagitta of its turn, `e = f²/8 · (θ²ρ + 2|θ||s|)`, where `f` is the stretch's share of the move, `θ` the turn, `s` the shift and `ρ` the furthest a tool point that can meet the part is from the turn's line (the part's reach plus the layer, the growth and the shift). A stretch is halved while `e` is over 0.75 of the allowance.
   - A stretch is proven when its swept tool, the convex hull of the tool at its two ends grown by `e` and a rounding margin of 1e-9 mm, is separated from every slab it may meet: first by a plane of the slab (a certificate), else by GJK on the two convex shapes' support functions; a slab GJK leaves undecided is clipped to the swept tool's box and tried again. An undecided test counts as not separated.
   - An unproven stretch is halved; a stretch of at most 2 µm of travel that is not proven fails the move, as does a move that needs more than 4,096 stretches.
   - The slab keeps the margins of the gap queries: its prism's sides and its floor are taken in by `SIDE_MARGIN` (1e-7 mm), as `gap.rs` takes a tool point that near a side as off the face.
   - A move the proof does not prove goes to the sampled check of decision 0729 (tier B), which keeps its failure handling: the place and depth of a gouge, a thin wall, and the confirmation by distance to the surface. Tier B can still prove such a move (it is stricter than the proof only by its margins); a move is kept when either proves it. Cancelling stops the proof between stretches (NFR-07).
2. **Support functions.** The tool is its convex cover (decision 0729, "Concave Q1 B"), whatever its shape. Its support function along a direction is closed-form from the profile's pieces: a line gives its ends, a convex arc the point of its circle along the direction when the direction lies within the arc, and the axis points at the tip and the top. A ball, a flat end, a bull nose, a tapered ball, a V-bit, a chamfer and a custom profile (through its convex hull) are one code path.
3. **The Layer term of decision 0729 is amended (the owner's Q-MEASURE (a)).** Tier B read a tool point deeper than the layer as a cut at the layer ("a convex tool cutting deeper passes through it and reads the layer"). In the proof, a tool point deeper than the layer counts nothing, as in the independent checker's `face_gap` (decision 0255): a slab ends at the layer. The layer stays 1.25 times the allowance, so a tool that cuts a face by more than the allowance still crosses the slab. The 764 moves SP-16 found that tier B failed and O4b proves are of this kind: faces whose prisms the cutting part passes through far below them. The *Thin wall* term and the sampled check are unchanged.
4. **The default, for new operations only.** The schema's default stays off, so an operation saved without the setting keeps its program (decision 0545 D3's pattern; GC-07). A new simultaneous finishing operation is written with `thorough_check = true`, for every tool shape, as decision 0545 D3 writes other new defaults: the operation shows the check on and the user can turn it off. No file-format change and no schema number: `thorough_check` is the optional parameter of schema 30 (decision 0729). The command line's `--thorough-gouge-check` stays a one-run override that turns the check on for operations saved without it (and for ones where it was turned off).
5. **Where the tool rests** (decision 0729, Q-PLACE) is unchanged: with the check on, a tool Exact STEP surface contact does not place rests on the refined surface the check measures.
6. **Words.** The setting's description (the tooltip), the command-line help, the user guide and the release note say that new operations have the check on, what it costs (the measured times, below) and that saved operations keep it off. No wording implies the program is safe to run (NFR-12).

## Consequences

- OI-2331 is closed: a new operation's default check is the proof, for every tool shape.
- Generation with the check on takes the times of *Verification*: far less than tier B's, close to the check-off times where tier B's was largest (a flat end on an STL part).
- Programs with the check on are the same as tier B's except where the proof proves a move tier B failed (decision 0730) or, where it differs, a few moves in the margins; see *Verification*.
- A saved operation is unchanged until the user turns the check on.

## Open items

None added. OI-2331 closes; OI-2311's last sentence ("the next build; it is not started") is done by this record.

## Verification

Environment: release build, 4 threads, 4-core container; base commit 4f7df78. Evidence: [docs/archive/0747-thorough-check-by-separation](../archive/0747-thorough-check-by-separation/README.md).

**Tests (by requirement ID).** `move_proof::tests`: `req_op_12_ball_over_a_plane`; the decision 0211 counterexample inside and outside; the slabs read a plane as the checker does for every shape (five shapes, leans 0, 20 and 45 degrees); nothing deeper than the layer counts; a convex edge clips each face's slab; proptests of soundness against the checker's `face_gap`; cancel; no loop; determinism at 1, 2 and N threads; closed-form support functions against a dense point cloud. Integration: `simultaneous_thorough`. App: `req_op_12_req_gc_07_a_new_simultaneous_operation_has_the_thorough_check_on_and_a_saved_one_keeps_it_off`.

**Generation, check off / on (new proof) / on (sampled check of `main`), seconds:**

| Case | Off | New | Sampled | New vs off |
| --- | --- | --- | --- | --- |
| crank (STL, flat) | 1.5 | 1.7 | 5.1 | 1.1x |
| blisk, ball (STL) | 36.1 | 42.6 | 67.7 | 1.2x |
| blisk, flat (STL) | 7.7 | about 13.3 | 150.3 | 1.7 to 1.8x |
| STEP, flat | 150.7 | 192.1 | 372.7 | 1.3x |
| STEP, ball | 175.3 | 213.9 | 291.9 | 1.2x |

The six-case brief listed a lobed part; its model was not generated here, so it was not run. The 2x target for the blisk with a flat end is met (1.7 to 1.8x); the further steps (a cached last separating plane, a move-level broad phase, back-face culling) were not needed and are not built.

**Programs.** New and sampled programs are byte-identical on the crank and the blisk with a ball end. On the blisk with a flat end they differ by 5 lines, the moves the proof proves and the sampled check failed (decision 0730); on the two STEP parts they differ at moves in those margins, with the same count of areas listed as not shown (3 and 6). A program made with the check on is byte-identical at 1, 2 and 4 threads (crank).

**Simulation at 0.05 mm cell.** Blisk, ball: deepest overcut 0.0299 mm with the check off, new and sampled alike. Blisk, flat: 0.0387 mm off, 0.0313 mm new and sampled alike. Times: ball 465 s off, 323 s new, 355 s sampled; flat 72, 77, 209 s. The 0.094 mm tip cut quoted in the Context was not reproduced on these case files; the differences between the check off and on shown here are small.

**Not verified.** The lobed part; checker samples of proven moves on the blisk (not run); memory on a very large refined STEP mesh (a slab costs about 600 bytes, so a mesh of several million triangles would need a few GB); a bull nose, tapered ball, V-bit and custom profile on a real part (covered by the unit tests only).
