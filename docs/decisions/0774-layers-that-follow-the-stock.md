# 0774: Limit tool load's layers follow the stock: each layer is the same share of the stock at every point (OP-29, SIM-16, GC-07, NFR-06, NFR-07, NFR-12; issue #844)

- **Status:** Proposed on 26 Dec 2026, for the project owner to accept.
- **Date:** 26 Dec 2026.
- **Issue:** [#844](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/844): the owner's test of 26 Dec 2026 found the layers running far above the material, and the review after it recommended this change. The issue stays open for the owner's check (OI-2340).
- **Requirements:** OP-29 (Limit tool load), SIM-16 (the tool-load measure), GC-07 and NFR-06 (determinism), NFR-07 (bounded, clear errors), NFR-12 (the user verifies the G-code). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [decision 0698](0698-managing-tool-load.md) (accepted), Q4 *TL-2 makes smooth paths*: rule 5, and rule 6 beside a step in the stock; and the bound on points in its *As built (TL-2a)*. Rules 1 to 4, 7 and 8 stand.
- **Open items:** none added. OI-2340 stays open.
- **Library API:** no public change; the output changes.

## Context

Rule 5 of decision 0698 raised a whole pass by the same amount for each layer: an equal share of the deepest stock anywhere in the heavy stretch. It also said that a layer that leaves the stock stays down and cuts air. Where a stretch is 21 mm deep in one place and 2 mm in another, every layer over the shallow part then runs in the air. On the public crankshaft, simultaneous finishing run first on the bar had its first cutting move 18 mm above the bar, and 29% of its cutting length was above the uncut bar.

Roughing first makes this rarer but does not cure it: the one stretch still relieved after roughing climbed 13.8 mm above the bar. The rule is the cause, so the rule changes.

## Decision

![Layers before and now, and a layer beside a step in the stock](0774-layers-that-follow-the-stock.svg)

1. **A layer is a share of the stock at each point (replaces rule 5's equal raise).** With `n` layers over a stretch, layer `k` stands `(n - k) / n` of the way from the pass to the top of the stock, at every point along it. The pass itself is still the last. The number of layers does not change: the deepest stock over the least depth allowed, rounded up, the same all along the stretch. So no layer takes more than before, and where the stock is equally deep all along, the layers are the same as before.
2. **The top of the stock** at a point is the highest reading within a tenth of the tool's diameter along the pass. A layer is therefore already up when it meets taller stock, instead of running into its side, and this is the only place it stands above the stock. Where there is no stock over the pass at all (past the end of the bar, or a gap), the layer runs on level from the stock beside it: nothing is cut there.
3. **How a layer goes down (amends rule 6).** The depth a layer has in the material grows no faster than the Ramp angle along the pass, so on level stock it goes down from one layer to the next as before.
   - Where the stock falls gradually, so that the layer itself falls by up to 60 degrees along the tool's travel, the tool follows it down at the depth it has. Square to the travel, that depth is no more than on the level.
   - A steeper fall is a step. The layer comes down beside it at once, but only as far as what is already cut there, and ramps into the material from there.
   - Climbing is not limited.
4. **When a layer is done.** The tool goes back and forth until the layer is reached at every point whose stock is deeper than allowed. Shallower stock can never overload a cut, so no traverse is repeated for it. A dip shorter than a tool diameter would take many traverses at the ramp angle, which is the pecking the owner ruled out, so the traverses of a layer are bounded by what a dip one diameter long needs. The next layer then passes level over the dip from the stock beside it, so the cut there stays within what is allowed, but for the ramp's fall across the dip.
5. **Points are counted as they are made** against Most points for layers, because the number of traverses now depends on the stock's shape. A stretch where one traverse for each layer is already too many is refused before any are made. The messages are the same.

```mermaid
flowchart TD
  Z["Heavy stretch: depth of the stock at each point (rules 1 to 4, unchanged)"] --> N["n = deepest / least allowed, rounded up"]
  N --> L["Layer k: height = (n - k) / n of the stock at each point"]
  L --> T["Traverse: follow the stock; beside a step, down to what is cut; deeper into material at the Ramp angle"]
  T --> Q{"Reached wherever the stock is deeper than allowed?"}
  Q -- "no, and within the bound" --> T
  Q -- yes --> M{"Last layer?"}
  M -- no --> L
  M -- yes --> P["The pass itself"]
```

All the finishing strategies with Limit tool load (helical, axial, indexed and simultaneous) make their layers in this one place, so they all change. So does rotary roughing, whose two halves are now half of the stock at each point.

## Consequences

- **The layers still go over the whole stretch.** Over shallow stock they are thin cuts instead of air, so the program gets little or no shorter from this change alone (see the figures below). Roughing first is still the way to a short program, and the guide says so.
- **A layer's height changes along the pass** where the stock's does, so 0698's acceptance criteria on smoothness (turns between moves, and reversals along the tool axis) are to be read against the stock's own shape as well as the final pass's.
- **Programs change** only for operations with Limit tool load on, and only where the depth of the stock varies along a heavy stretch. No project or library schema changes.
- **NFR-12:** a layer that follows the stock is not a statement that the cut is safe. The simulation's measure afterwards is the check, and the G-code is the user's to verify.

## Alternatives considered

- **Trim the layers where they leave the stock.** It would save the most time, but it lifts inside a stretch, which rule 7 forbids.
- **Hold each layer level and clamp it to the top of the stock.** It also stays within the stock, but over shallow stock the first layers would only rub along the surface, and the stock there would then be cut in few, uneven layers.
- **Limit every descent to the Ramp angle, in air too.** At 3 degrees a 10 mm step takes 190 mm to come down, all of it above the stock: the fault again.
- **Come down only to what is already cut on every fall, gradual or not.** Built first and measured. On a box blank the stock rises and falls four times a turn, and the foot of each dip then needs many traverses at the ramp angle: the crankshaft test's path was five times as long (296,076 stretches of one tool diameter, against 56,487 before the change).

## Verification

@@V@@
