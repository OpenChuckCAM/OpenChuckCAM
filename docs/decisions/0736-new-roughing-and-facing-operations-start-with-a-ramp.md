# 0736: New rotary roughing and Facing operations start with a Ramp entry; every other strategy keeps Plunge (OP-11, NFR-07, NFR-12, GC-07; issue #1035; lane PATH-QUALITY)

- **Status:** Proposed by lane PATH-QUALITY on 29 Nov 2026. It records the owner's answers on issue #1035, relayed by the coordinator (decision 0049): Q-RAMP-COST, "D then B and C", and Q-1035-D = A, "D as proposed". Only the project owner accepts this record (decision 0049); it is run past the owner before the pull request that adds it is merged.
- **Date:** 29 Nov 2026.
- **Issue:** #1035 (the length of ramped programs; Refs #786).
- **Requirements:** OP-11 (entry and exit moves), NFR-07, NFR-12, GC-07 and NFR-06 (determinism).
- **Amends:** accepted [decision 0695](0695-finishing-edges-points-and-ramps.md) Q4 (iii), which writes Plunge where no ramp fits and Steeper ramp near the axis into every new operation whose Entry offers Ramp: a new rotary roughing or Facing operation now also gets Entry Ramp. [Decision 0543](0543-a-ramp-entry-follows-the-toolpath.md) is unchanged: the Entry setting's default stays Plunge.
- **Open items:** none added. Parts B and C of the owner's answer (a ramp above the material this operation has already cut, and no new entry where the pass before ends beside it) are planned only, each for its own record.

Numbering: decision 0736, given by the coordinator on 29 Nov 2026, to be rechecked across `main` and the unmerged branches at the release push. No project schema number is needed: nothing new is stored, and the schema's defaults do not change.

## For users

- A **new Rotary roughing** or **Facing** operation starts with **Entry** set to **Straight ramp**, with **Plunge where no ramp fits** and **Steeper ramp near the axis** on, as before. Every other new operation starts with **Plunge**, as before; **Tangent arc** is not a default.
- **Saved operations do not change.** An operation saved without Entry reads its default, Plunge, and makes the same program.
- **The cost.** A ramped roughing program is longer than a plunged one. On the tutorial's baluster (its finished project, Rough set to Ramp with both settings on, through the Makera Z1 post), Rough's cut time is 2485.5 s (41.4 min) against 1364.1 s (22.7 min) with Plunge, and 20,752 moves against 9,167; Finish is unchanged (1444.9 s). The #786 owner-check pack measured the same, 41 against 23 minutes. The tutorial's programmed time on page 09 grows by the same 1121 s, from about 49 min 46 s to about 68 minutes, and page 09 now says so. The tutorial's screenshots and its finished project (`testdata/examples/baluster/baluster-project`) are not re-captured here, so they still show a Rough with Plunge (pages 07 and 09 say so in words; the re-capture is for DOCS-GUIDES or WF-3).

## Context

The #786 tour (owner-checks/786-ramp-tour) measured Ramp against Plunge on each strategy. In finishing near the rotary axis, ramped programs ran 5 to 15 times as long as plunged ones, because every pass is entered on its own and each entry ramps back and forth over the pass. In roughing, which removes material in layers, a ramp spreads each entry's load along the pass, which is what decision 0543 built it for. The owner chose to make Ramp the starting entry where material is removed in layers, and to keep Plunge everywhere else (D), with B and C to follow.

Every strategy's Entry default was already Plunge, and no new operation was written with Ramp, so D changes only rotary roughing and Facing.

## Decision

1. **Rotary roughing and Facing.** `Application::add_operation_on` writes Entry = `ramp` into a new rotary roughing or Facing operation, beside Plunge where no ramp fits and Steeper ramp near the axis (decision 0695 Q4 (iii)), in decision 0545 D3's pattern: written into the new operation, not a schema default.
2. **Every other strategy** keeps the schema's Entry, Plunge: helical, axial, indexed and simultaneous finishing, rest machining, pencil clean-up, face flow, swarf, edge following and radial drilling. Tangent arc (Lead) is not a default anywhere: it is refused where it would cut faces outside a selection (decision 0701) and plunges at single points, so it would add refusals to new operations.
3. **Saved operations** keep what they have, with no migration. The schema's default does not change, so every saved project, example and golden program is as before.
4. **NFR-12.** Nothing here says a program is safe. Generated G-code remains the user's to verify before it is run on a machine.

## Verification

Tests were written first; the first was seen to fail before the change ("rotary_roughing: None").

- `openchuck-app`, `operation`:
  - `req_op_11_new_roughing_and_facing_operations_start_with_a_ramp_entry`: a new rotary roughing and a new Facing operation have Entry `ramp`, with Plunge where no ramp fits and Steeper ramp near the axis on.
  - `req_op_11_new_finishing_operations_keep_a_plunge_entry`: a new helical, axial, indexed and simultaneous finishing, rest machining, pencil, face flow, swarf, edge following and radial drilling operation has no Entry written, and the schema's default is `plunge`.
  - `req_op_11_a_saved_roughing_operation_keeps_its_entry_and_its_program`: a roughing operation saved without Entry makes the same toolpath as one with Plunge written; a new roughing operation on the same part generates with Ramp and is not refused, and its toolpath differs.
- `openchuck-app` and `openchuck-cli` suites in release on f207a37e with the change: 1103 tests pass (1 skipped).
- The tutorial's cost, measured with `openchuck-cli regenerate --post makera-z1` on two copies of `baluster-project` (as saved, and with the Rough's Entry Ramp and both settings on): the figures under *For users*.

Not verified: no air or wood cut; the tutorial's screenshots are not re-captured.
