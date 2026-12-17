# 0755: Limit tool load is on in new operations, and simultaneous finishing proves its layers with the Thorough gouge check (OP-29, OP-12, SIM-16, NFR-06, NFR-12; issue #844)

- **Status:** Accepted by the project owner on 11 Dec 2026. Originally: Proposed on 8 Dec 2026. The owner chose the scope on 8 Dec 2026 (relayed): items 1 to 3 below, and not the others put to them (see *Alternatives considered*).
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

On `main` `f6aa06c` (0.90.0) and this branch, in a Linux cloud container (4 cores), with `cargo nextest run` (the dev profile: `openchuck-path` at opt-level 3, the application at 0). Only the public crankshaft STL and synthetic parts were used; nothing was cut or air-cut.

- **Tests, by name** (each written before the code it tests):
  - `openchuck-path`, `load_relief::req_op_29_req_op_26_simultaneous_layers_with_the_thorough_check_are_proven_and_kept` (replaces `..._simultaneous_layers_are_not_made_where_the_thorough_check_proves_the_moves`). A radius 10 cylinder in radius 12 stock, limit 1.5 mm², Thorough check on: the layer at 11 mm and the final pass at 10 mm are cut, with the same levels as with the check off, no cutting move ends inside the part, and there is neither the old warning nor a "left out" one. Against the old code it fails: no layers were made. It takes 41.6 s.
  - `openchuck-path`, unit `simultaneous::tests::req_op_29_req_op_26_a_layer_move_the_check_cannot_prove_is_left_out`. A layer whose move from X 2 to X 3 the check refuses is cut in two pieces, both marked proven. The second piece is neither low-linked nor a new start. The strategy's own pass is left as it was. The warning names one move and A 5.0°.
  - `openchuck-app`, `operation::req_op_29_req_gc_07_a_new_operation_has_limit_tool_load_on_and_a_saved_one_keeps_it_off`. A new rotary roughing, helical, axial, indexed or simultaneous finishing operation has `limit_tool_load = true` written in, and the schema's default stays off. The user's own choice is kept. Pencil finishing gets no such value, and the fixture's saved operation has none stored.
  - `openchuck-app`, `flute_check::req_op_29_req_sim_16_a_new_simultaneous_finish_on_the_crankshaft_blank_is_relieved`. It uses `flute_check`'s crankshaft blank (the public `crankshaft.stl` in a 35 × 35 mm oak box, a 3.175 mm flat end with 25 mm of flute, simulated at 1 mm cells). A simultaneous finishing operation is added as the user adds it (both defaults on, checked), at stepover 2.5 and tolerance 0.1, with links set to Retract. It is generated and simulated with Limit tool load off, then on. Off: 907 of 2,210 stretches are past the 12.70 mm² limit, the heaviest 92.81 mm² (as decision 0698's TL-1c found). On: 66 of 62,823, the heaviest 26.06 mm², all in 11 short stretches the relief leaves and warns of ("shorter than three tool diameters"). No layer move was left out. It takes 7.6 s.
- **Generation time, and a finding outside this change.** With the new operation's default links (Low, decision 0749, #1185), generating the unrelieved finish on that blank took 627 s in the debug test build. Stack samples with `gdb` showed it in `assemble::stay_down_link`'s gap queries, run on one thread. It takes that long on `main` too, without this change. The test sets links to Retract so it stays short; the cost is reported for decision 0749's follow-up. The proof of the layer moves is in the 7.6 s above.
- **Test runs:**
  - `cargo nextest run -p openchuck-app -p openchuck-cli -p openchuck-path -p openchuck-ui` on `f6aa06c` plus this change: 3,511 tests, 3,510 passed. The one failure, `playback::req_ui_06_an_operation_is_added_edited_generated_and_deleted_as_undoable_steps`, lists a new operation's defaults and now includes Limit tool load; it passes.
  - After rebasing on `main` `9bda993`, the changed and related tests (`load_relief`, `simultaneous`, `flute_check` and the two above) were run again: 176 passed.
  - `cargo clippy --workspace --all-targets` is clean, and `cargo xtask deps`, `licences`, `records` and `trace` pass.
  - Coverage was not measured locally: `cargo-llvm-cov` is not installed in the container, and its disk could not hold an instrumented build. Each new branch has a test named above, so the nightly run is the check.
- **Not verified:**
  - the STEP example in its round bar with the ball end (no STEP reader in the container);
  - the layers' look in the simulation;
  - a leaned tool's layers against the shank and holder beyond what generation checks;
  - generation time in a release build.

  These are the owner's check (OI-2340; the pack `owner-checks/844-heavy-cut-layers/CHECK.md` on branch `owner-checks/packs`). The user guide's worked examples that add rotary roughing or finishing operations (*Simultaneous finishing*, the tutorial) were not re-captured. Their figures and counts were taken before new operations started with Limit tool load on, as with decision 0736's default.

## Open items

- **OI-2340** (added): the owner's check of #844 with this record, from the pack above.
