# 0770: A ramp starts above the stock it enters, not above stock its edge brushes or its legs reach (OP-11, OP-12, NFR-04, NFR-06, NFR-07, NFR-12, GC-07; issue #786)

- **Status:** Proposed by lane lane-786 on 21 Dec 2026.
- **Date:** 21 Dec 2026.
- **Issue:** [#786](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/786), the owner's comment of 21 Dec 2026 on the owner check: "ramping starts from much higher than the approach distance".
- **Requirements:** OP-11 (entry and exit moves), OP-12 (no gouge), NFR-04 (generation time), NFR-06 and GC-07 (determinism), NFR-07 (no crash), NFR-12 (the user verifies the program). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:**
  - accepted [decision 0543](0543-a-ramp-entry-follows-the-toolpath.md) D5 (a ramp starts the approach distance above the highest stock under its whole path);
  - accepted [decision 0695](0695-finishing-edges-points-and-ramps.md) (the length and number of a back-and-forth ramp's legs), which may now also be cut short by taller stock, and are counted over the stretch they use;
  - accepted [decision 0750](0750-a-ramp-starts-above-what-earlier-passes-left.md) items 3 and 4 (the rapid goes down to the ramp's start; a cell of the record's grid that is not certainly cut raises the start).
- **Open items:** none added. OI-2336 (issue #1035 part C) touches the same code and is not decided here.
- **Library API:** no public change. Programs with Entry Ramp change.

## Context

The owner's screenshot is the blisk of the #786 owner check, operation 2, face flow on the hub floor, at the end where the floor meets a shoulder. The strategies all build their entries in the same place (`openchuck-path`, `assemble`), so the causes are not particular to face flow. Three were found:

1. **The wall of a slot already cut** (roughing in layers, and any strategy cutting beside its own earlier pass). A layer above cut a slot of the tool's own width. The cells the stock and the cut record are read in are only counted as cut where they are wholly cut, so the wall is read a cell inside the tool's edge, and the ramp of the next layer started above the top of the wall. It grew with each layer.
2. **A skin on a shoulder beside the pass** (the screenshot; any finishing after a roughing that leaves stock). Roughing left 0.3 mm on the shoulder. The finishing ball runs against the shoulder itself, so 0.3 mm of its edge is in the skin all the way up. The stock under the tip was about 0.5 mm deep; the ramp started above the top of the shoulder, about 5 mm up, and took 16 legs to come down.
3. **Taller stock further along the pass** (face flow, pencil, simultaneous). A leg may be 14 mm long with a 3 mm tool at 3 degrees (decision 0695). The start was above the tallest stock anywhere under that stretch, such as an uncut step.

![The three causes: the wall of a slot already cut, the skin on a shoulder, and taller stock further along the pass](0770-a-ramp-starts-above-the-stock-it-enters.svg)

## Decision

1. **Under the tool means within three quarters of the cutting radius of its axis.** A ramp starts the approach distance above the highest stock there, over the stretch its legs use. Stock that only the outer quarter meets does not raise it.
2. **The rapid is not lowered with it.** It stops the approach distance above everything the tool's whole width may touch, read as before (decision 0750), or at the ramp's start where that is higher. From there the tool is fed straight down, at the plunge feed, to the ramp's start. What the edge meets on the way, at most a strip a quarter of the radius wide, is cut by the tool's side.
3. **The cut record is still read as a bound within that reach.** Tops over discs are read out to three quarters of the radius, or less where a cell of the record's grid could not show a slot of the tool's own width to be cut, or where the tool is steeper than 45 degrees over a cell. A tool that is that steep from its tip keeps the whole reach. Where the record gives no top over the tool, the start is the whole width's, as before.
4. **Legs stop short of taller stock.** The legs use the longest stretch over which the stock stands no more than half the approach distance higher than over the first tool radius of the pass. They are never shorter than the tool radius where the path allows it. Where the shorter legs would pass the limits on a ramp's legs or moves, the whole stretch is used as before.
5. **Legs are counted over the stretch they use.** The number of legs was worked out from the lowest point of the whole pass. On a pass that falls away, as down the hub's cone, that added legs which ran over the pass again once the ramp was down. It is now worked out from the lowest point the legs reach, as a spiral's turns already are (issue #951). The angle and the depth per traverse are unchanged.
6. **Real stock where the ramp goes in still raises it.** A skin thicker than a quarter of the radius, or an uncut step under the tool, is entered by the ramp from above.
7. **Nothing new to set.** It holds for every Ramp entry, saved operations included. Plunge, Tangent arc and Descending helix entries and links are unchanged.
8. **NFR-12.** Nothing here says a program is safe. Generated G-code remains the user's to verify before it is run on a machine.

```mermaid
flowchart TD
  W[Stock under the tool's whole width] --> R[Rapid stops the approach distance above it]
  T[Stock within 3/4 of the radius, less the operation's own cuts] --> L{Taller stock along the legs?}
  L -- no --> S[Ramp starts the approach distance above it]
  L -- yes --> C[Legs cut short, at least the tool radius]
  C --> M{Within the limits on legs and moves?}
  M -- yes --> S
  M -- no --> F[Whole stretch, started above the taller stock]
  R --> D[Fed straight down to the ramp's start]
  S --> D
```

## Alternatives considered

- **Only read the slot's wall more finely.** It mends cause 1 and leaves the screenshot as it was, since the skin is real stock.
- **Take the whole width less the operation's stock to leave.** The finishing operation does not know what the roughing left, and a skin is rarely even.
- **Half the radius.** Lower starts, but the straight feed could then cut a strip half the radius wide, which is closer to a plunge than to a side cut.
- **Lower the rapid too.** The rapid could then run the tool's edge into the skin.
- **Always use legs of the tool radius.** Many more reversals of A for no gain where the stock is level.

## Consequences

- On its way down to the ramp the tool may cut, with its edge and at the plunge feed, a strip up to a quarter of its radius wide (0.375 mm for a 3 mm tool) and as deep as the stock beside it. **This is the part of the rule for the owner to weigh:** a ramp used to descend through such a strip in steps.
- Passes stepped over by less than a quarter of the radius beside an earlier pass meet only such a strip, so their ramps are short.
- Where the legs stop short of taller stock, the pass meets that stock at its full depth, as it does after a plunge. Before, the ramp had cut down through the first part of it.
- A skin thicker than a quarter of the tool radius still starts the ramp above it.
- The note of plunges where no ramp fits still reads the whole width.

## Verification

