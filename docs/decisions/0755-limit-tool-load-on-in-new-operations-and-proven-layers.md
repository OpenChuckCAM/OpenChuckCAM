# 0755: Limit tool load is on in new operations, and simultaneous finishing proves its layers with the Thorough gouge check (OP-29, OP-12, SIM-16, NFR-06, NFR-12; issue #844)

- **Status:** Proposed on 8 Dec 2026, for the project owner's review. The owner chose the scope on 8 Dec 2026 (relayed): items 1 to 3 below, and not the others put to them (see *Alternatives considered*).
- **Date:** 8 Dec 2026.
- **Issue:** [#844](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/844) (a strategy can put a large amount of material along the whole cutting edge at once; the public crankshaft's simultaneous finish shows it).
- **Requirements:** OP-29 (Limit tool load, P1), OP-12 (never cut into the model beyond the tolerance), SIM-16 (the tool-load measure), NFR-06 and GC-07 (determinism), NFR-07, NFR-12. `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Builds on:** [decision 0698](0698-managing-tool-load.md) (accepted; the measure, the limit, Limit tool load, and its Q7 A: Limit tool load on for new operations), [decision 0752](0752-thorough-check-by-separation-on-by-default.md) (accepted; the Thorough gouge check on for new simultaneous finishing operations), [decision 0545](0545-blended-steps-between-rings.md) D3 (a new default for new operations, saved ones keep their programs).
- **Amends:** decision 0698, *As built (TL-2b)*, the bullet "With the Thorough gouge check on, no layers are made" (a ruling in the review of #1169): replaced by item 2.
- **Open items:** adds OI-2340 (the owner's check of the crankshaft pack). No project schema number, no library version change.

## Context

Decision 0698 built everything #844 asked for to measure and warn: the simulation measures each stretch's engaged length, width and cut section, warns past the limit with the figures and place, and offers "Add roughing before this operation"; Limit tool load cuts deep zones in blended layers in rotary roughing and helical, axial, indexed and simultaneous finishing.

The case #844 names was still not relieved by default, for two reasons found in the code on `main` `f6aa06c`:

1. **Limit tool load was off in new operations.** Decision 0698's Q7 A (the owner's answer, 25 Nov 2026) says on for a new operation of a strategy that has it, off for one saved without it. The schema default is off, as intended, but the application did not write the setting into a new operation (the other new-operation defaults are written in `opflow.rs`), so a new operation only warned.
2. **With the Thorough gouge check on, simultaneous finishing made no layers** (the review of #1169: layers would be moves the check never proved). Since decision 0752 the check is on in every new simultaneous finishing operation, so even with 1 fixed, a new simultaneous finish on the crankshaft got a warning and no relief.

## Decision

1. **Limit tool load is written on into a new operation** of every strategy whose schema offers it (rotary roughing; helical, axial, indexed and simultaneous finishing), as decision 0698 Q7 A says, in decision 0545 D3's pattern. The schema's default stays off, so an operation saved without the setting keeps it off and keeps its program; every golden is unchanged. The user's own choice, once set, is kept.
2. **With the Thorough gouge check on, simultaneous finishing makes the layers and proves them.** The relief runs as with the check off; then each move of each layer the relief added (and only those: the strategy's own passes were proven when made) is proven by the same check that proves the passes (`Plan::gouges_between`, on the grown tool, as helical turns are). A move it cannot prove is left out and its layer breaks there: the pieces either side are kept, marked proven so assembly keeps their points, and the piece after a break is linked as the strategy links its passes (no low link, no new start). A Tool load warning says how many layer moves were left out and where the first is, and that the next layer or the pass itself cuts that stock, so the load there may be above the limit. Nothing else changes: the stations, rules 1 to 8, the Ramp angle and Most points for layers are as in TL-2a and TL-2b.
3. **The evidence is a test on the public crankshaft blank** (the `flute_check` setup: the public `testdata/stl/crankshaft.stl` in a 35 × 35 mm box, a 3.175 mm flat end with 25 mm of flute), with a new simultaneous finishing operation added as the user adds it, and an owner-check pack (OI-2340). Issue #844 stays open, labelled for the owner's check, until the owner has looked.

## Alternatives considered

Put to the owner on 8 Dec 2026 and not chosen now:

- **The tool library's own Largest cut section** (the rest of OI-2268: the window's field, rule 2 of the limit, the nominal Makera Z1 values). Its values are not confirmed (OI-2269), and the fallback, twice a full-width slot at the cutting data's stepdown, already gives a limit.
- **Relief in swarf, face flow, pencil, rest and edge following.** They cut a thin skin by design, or follow another tool; left for later as decision 0698 left it (OI-2265's note).
- **Bringing this into the simultaneous-edge work** (#710, pull request #1194). The relief runs on the finished passes after generation, whatever made them, so that work's passes get it with no change; a separate change avoids conflicting with it.
- **Keep no layers with the check on** (the #1169 ruling). It leaves the case #844 names unrelieved in every new simultaneous operation.

## Consequences

- **Code:** `openchuck-path` (`load_relief.rs`: `Relief::layered`, which marks the layers among the passes; `simultaneous.rs`: `proven_layers` and `layers_left_out_warning`) and `openchuck-app` (`opflow.rs`, the new-operation default). No public API change.
- **Programs:** saved operations and goldens are unchanged. A new operation differs from before where the stock over a pass is deeper than the limit allows. A saved simultaneous operation with both Limit tool load and the Thorough check on (possible only since TL-2b, a few days) now gets layers where it got a warning.
- **Generation time:** the layer moves are proven as the passes' are, so time grows with the layers made; measured below.
- **NFR-12:** nothing here says a cut or a program is safe. The warning says where the load may be above the limit; no warning is not a statement that the load is acceptable.

## Verification

To be completed with the pull request (tests by name, results, the crankshaft figures and the generation time).
