# 0775: Extra finishing passes are cut from within the main passes (OP-04, OP-12, OP-14, OP-15, OP-20, SIM-08, GC-07, NFR-06, NFR-12; issue #1167)

- **Status:** Proposed by lane 1167 on 26 Dec 2026.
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
  X[Extra pass] --> L{By region, and links that stay low?}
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
```

1. **An extra pass is cut from within a main pass** where the tool can go there and back without lifting. The tool leaves the main pass, cuts the extra pass, and goes on from the same place or from one it passed shortly before. The places are up to a quarter of a tool radius apart, and the ones taken cost least time for the two links and the moves cut twice. If that takes longer than lifting out to the clearance and back, the pass is not joined.
2. **The main pass is still cut whole**, in its order, direction and way round. It is only cut in two on its own moves.
3. **A whole turn may start at any of its points**, the same way round (OP-15). 0297 fixed the start angle, and nothing on the surface depends on it. **A contour on a hidden surface may be cut from either end**: it has no direction of its own, and 0368 already reverses every other one.
4. **Two contours beside each other may be cut as a pair**, down one and back along the other, where that is quicker, or where one end of each lies too deep between thin boughs for a link.
5. **What cannot be joined is placed as by 0520**, a hidden area's passes now in runs that lie within a link's reach, not all as one group.
6. **Only with links that stay low.** With **Retract to the clearance** every link lifts, so interrupting a main pass would only add lifts. **After main passes** is unchanged too.
7. **The user is told** how many of the extra passes were joined.

Two rules of 0773 for links are eased, in every operation that has such links:

8. **The error of the gap query itself no longer counts as a difference between two ends.** On a STEP part the query takes the triangles' error, 0.026 mm here, off what it reads, more on one side of the tool than on the other. Ends that leave the stock to leave then read as different, and the link was refused. They may now read that much less, up to four tolerances. A dropped tool, which has no such error, must still show the full stock to leave less the tolerance, at the samples and round sharp edges. A link is still never allowed to read more than the tolerance inside the part.
9. **A link no longer than a quarter of the tool's radius is not compared with the stock its passes meet.** All of it lies within an eighth of a radius of where one of the two passes cuts anyway. Links of a few hundredths of a millimetre were refused over how coarsely the stock beside them is read.

### Safety

The assembly still proves every link over its whole length and lifts where it cannot (0749, 0773), so a wrong guess in the search costs a lift, not a gouge. The search uses the proof's own test of a link's ends, so that it does not leave a main pass for a link that is bound to be refused. The program is still the user's to verify (NFR-12).

## Options considered

| Option | Result |
| --- | --- |
| Return to the place the tool left | Tried first. A contour along a bough ends far from where it starts, so the way back lifted: more lifts than before |
| **Leave near one end, go on near the other** | Taken. A few millimetres are cut twice |
| Turn only as far round as the face goes | Tried. Many of the 42 turns are at walls that stand square to the axis over a short arc only. On the roughed stock the semi-finish took 5,581 s in place of 5,842 s, but with 168 lifts in place of 98. It changes what is cut, not the order. Left to the owner: OI-2372 |
| Drive visible and hidden surfaces as one (OI-1450) | Deferred by the owner; a new strategy, not a change of order |

