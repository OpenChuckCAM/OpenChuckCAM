# 0768: Lowest tool tip: a limit in machine Z from the rotary axis, for every strategy (OP-30; issue #1309)

- **Status:** Proposed on 20 Dec 2026, for issue #1309. The project owner chose the requirement and its measure (a new OP-30, the tip's machine Z from the rotary axis) and the default (off, with the warning suggesting a value) on 20 Dec 2026, relayed, and asked for an assessment of whether the setting should cover more strategies or be a machine setting. The scope below is that assessment's conclusion, for the owner to accept with the record.
- **Date:** 20 Dec 2026.
- **Issue:** [#1309](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1309) (limit how deep the tool tip may go in simultaneous 4-axis finishing; tapered tools reach far past the rotary axis).
- **Requirements:** adds **OP-30** (P1) to `docs/requirements.md`, the owner's text with the scope below. Relations: OP-11 (common parameters), OP-12 (gouge protection), OP-05, OP-20, TL-04 (the flute check), GC-07 and NFR-06 (determinism), NFR-07, NFR-12. `docs/architecture.md` is not edited.
- **Builds on:** [decision 0014](0014-slice-4-tool-library.md) (the monotone rule of the tool profile, which this relies on), [decisions 0509](0509-flute-length-against-the-deepest-cut.md) and [0522](0522-the-flute-check-warns.md) (the flute-length warning), [decision 0515](0515-unreachable-areas-in-the-viewport.md) (unreached areas carry their surface points), [decision 0698](0698-managing-tool-load.md) (a setting that applies across strategies, off for a saved operation).
- **Open items:** none added; none closed. No project schema number (no new field in the project file: the two values are ordinary operation parameters). The workspace version goes to 0.94.0: `UnreachedReason` in `openchuck-path` gains a variant (decision 0048).

## Context

A user reported (issue #1309) that with a tapered ball end mill of 8 degrees included angle (4 degrees half angle), simultaneous 4-axis finishing sometimes drives the tool tip about 20 mm below the rotary axis in machine Z, so the tapered side is in the cut and the collet comes close to the stock. Avoid regions on the faces that cause it were their only way round it.

### Reproduced first, on a mesh and a STEP part

The test part: a hub of radius 10 mm, 30 mm long, with one radial fin 2 mm thick out to radius 35 mm, in a 72 mm stock cylinder; simultaneous finishing with every other setting at its default; a tapered ball of 0.5 mm tip radius, 4 degrees half angle, 6 mm shank and 40 mm of flute. The mesh is built by `openchuck_testkit::parts::prism`; the STEP file, `testdata/step/valid/hub_fin.step`, is written by `testdata/step/generate/make_fixtures.cpp` and is the same part with an exact arc.

| Part | Lowest tip, machine Z from the axis | Cutting moves with the tip more than 5 mm below the axis |
| --- | --- | --- |
| Mesh (STL) | −29.7 mm | 2,848 of 26,334 |
| STEP | −35.2 mm | 130 of 18,352 |

Two kinds of position give it, both accepted by the gouge check (OP-12) because nothing cuts into the part:

- the tool comes down beside the hub to reach the fin's side, its tip on the fin far below the axis;
- the issue's case: the tapered side rests on an edge and the tip hangs in air below it. On the mesh 606 moves rest the taper on the hub with the tip 0.7 to 5 mm clear of the part, down to 27.4 mm below the axis; on the STEP part the taper rests on the fin's outer edge with the tip 35.2 mm below the axis.

Setting **Largest lean on hidden surfaces** to 0 changes nothing on the mesh part: the main passes do it, not only the hidden-surface passes.

![A tapered tool resting on the hub beside the fin, its tip far below the axis, and the same tool lifted to the Lowest tip Z](0768-lowest-tool-tip.svg)

### Which strategies do it

Every strategy on the same part, same tool, defaults (the probe was temporary and is not kept; its results):

| Strategy | Mesh lowest tip Z | STEP lowest tip Z |
| --- | --- | --- |
| Simultaneous finishing | −29.7 | −35.2 |
| Indexed finishing | −26.2 | −25.1 |
| Helical, axial finishing, rest machining | 0.0 | −3.6 |
| Rotary roughing | 0.0 | 0.0 |
| Pencil clean-up | +6.8 | +6.9 |

Facing (it works on the stock's outside), swarf and face flow (they need chosen faces) were not run. Swarf cuts with the tool's side by design, so it is the next likeliest to go deep.

## Decision

1. **OP-30, measured in machine Z from the rotary axis** (the owner's answer). The setting is the lowest point the tool tip may reach, in millimetres in machine Z from the rotary axis, negative below it. It reads the same at every A. Round stock's top is at its radius at every A, so one value is the clearance between the stock and whatever is a fixed distance up the tool (the collet). A depth below the stock surface would change meaning with A on box stock and as earlier operations remove material.

2. **For every strategy, as a common parameter.** Indexed finishing goes as deep as simultaneous finishing on the test part, so the limit is not for simultaneous finishing alone. Every strategy gives its passes to one shared step before they are assembled (`generate_unsettled` in `crates/openchuck-path/src/strategy.rs`, after the keep-out check), so the limit is applied there once, with one implementation, one set of tests and one warning. The two settings are among the common parameters (`params::common_parameters`), so every strategy's schema has them:
   - **Limit tip depth** (`limit_tip_z`, a flag, off by default);
   - **Lowest tip Z** (`lowest_tip_z`, mm, any value, 0 by default: the axis's height).

   They are shown in the inspector's Advanced section.

3. **Not a machine setting.** The safe depth depends on the tool's stick-out and holder and on the stock's radius, which change with every tool and job; one value per machine would be too strict for a short tool and too loose for a long one. The machine profile already holds what the machine itself limits (its Z travel, and the advisory `min_clearance_radius` and `spindle_to_axis`). The full answer is the holder collision check of TL-08 and COL-02 (#713), when holder shapes exist.

4. **What the limit does.** With Limit tip depth on, each cut point of the strategy's passes whose tip is below the Lowest tip Z is lifted along the tool axis to it, with its contact point; entries, links and feeds are then made by assembly from the lifted points as from any others. Off, the passes are untouched, so an operation saved before the setting existed, which has neither value, keeps its program byte for byte (GC-07).

   Lifting never cuts into the part. The tool is always along machine Z, so the lift moves the whole tool straight up, away from where it touched. Under the monotone rule of decision 0014 no tool gets narrower going up (undercut tools are refused when a tool is made), so at every height the lifted tool is no wider than the tool was there before, and it comes into no material it was clear of. A move between two points at or above the limit stays at or above it: the controller moves X, Y and Z linearly, so the tip's Z along a move lies between its ends' Z.

5. **What it leaves, and how it is said.** A lifted point no longer touches the part. Where a run of neighbouring points along a pass is lifted by more than the operation's tolerance, the material it would have cut is left: each run is an unreached area (`UnreachedReason::BelowLowestTip { lift }`, `lift` the largest lift in it, which bounds what is left along the tool axis), runs within one and a half stepovers of each other are joined, and each area carries the surface points of its contacts, as decision 0515 has it, so the viewer marks them. One warning, topic *Lowest tip*, names the limit, counts the areas and lists the five largest by X span, A and area with their largest lift, and asks the user to finish them with another operation or tool, or lower the limit, and to check them in the simulation (NFR-12). Its setting is Lowest tip Z.

6. **The holder warning and the suggested value** (the owner's answer: off by default, the warning suggests a value). The flute-length warning (decisions 0509 and 0522) already measures what the issue asks to be warned of: how far the stock stands above the tool's tip along its axis, against the flute length. On the test part it fires on both parts (the stock stands 64.4 mm and 62.3 mm above the tip, past 40 mm of flute). So no separate side-contact warning is added; the flute warning gains the setting:
   - While Limit tip depth is off and a fed move takes the tip more than 1 mm below the axis (`flutes::DEEP_TIP`), its list of remedies adds "or turn on Limit tip depth to keep the tip higher" before Finishing layers. The 1 mm keeps the wording of ordinary jobs, where only a tool facing an end reaches the axis, as it was.
   - Where the tool's stick-out is known, the application adds a suggested value: the stock's farthest radius from the axis less the stick-out, plus 2 mm (`TIP_LIMIT_MARGIN`, room for the collet nut), "a Lowest tip Z of V mm or higher keeps the end of the stick-out 2 mm above the stock's R mm radius", and says that the holder and collet are not checked. The path library does not know the stick-out, so the application adds this sentence.

   This departs from the issue's proposal (a warning where only the tool's side touches with the tip deeper than about the flute length) because the flute warning already covers the case and a second warning about the same place would repeat it.

```mermaid
flowchart TD
    S[Strategy makes its passes] --> K[Keep clear of held regions]
    K --> L{Limit tip depth on?}
    L -- off --> A[Assembly: entries, links, feeds]
    L -- on --> T["Lift each tip below the Lowest tip Z along the tool axis<br/>(contact point moves with it)"]
    T --> U["Runs lifted by more than the tolerance<br/>become unreached areas + one Lowest tip warning"]
    U --> A
    A --> F{Stock above the tip<br/>past the flutes?}
    F -- yes --> W["Flute length warning<br/>(+ Limit tip depth while off and the tip is over 1 mm below the axis;<br/>+ suggested value where the stick-out is known)"]
    F -- no --> P[Path]
    W --> P
```

## Alternatives considered

- **For simultaneous finishing only, the issue's first step.** Rejected on the evidence: indexed finishing reaches 26 mm below the axis on the same part, and the shared step makes every strategy cost the same as one.
- **A depth below the stock surface.** Rejected by the owner: harder to predict on box stock and after earlier operations.
- **A machine setting.** Rejected above (item 3).
- **On by default, from the tool's stick-out.** Rejected by the owner: the stick-out is usually not filled in, and a computed value is a guess at the holder's shape until holders are modelled; a value applied by itself would change programs when a user fills in the stick-out.
- **Leave the lifted stretches out of the pass instead of lifting them.** Rejected: the passes would break and relink around each stretch, adding retracts, where lifting keeps the pass whole and cuts what the tool still reaches.

## Consequences

- Every strategy's schema gains two parameters. A saved operation has neither, so its program is unchanged; the operation's parameters in the project file are a map, so no schema number is needed.
- `openchuck-path` gains the public module `lowest_tip`, the topic `topic::LOWEST_TIP`, `flutes::DEEP_TIP`, and the variant `UnreachedReason::BelowLowestTip` (breaking for a host that matches the enum exhaustively; workspace version 0.94.0, crate changelog).
- The flute warning's text changes only where the tip goes more than 1 mm below the axis with the limit off.
- Generated G-code remains the user's to verify (NFR-12): the limit keeps the tip higher, it does not check the holder or collet.

## Verification

To be completed with the test results on the final commit.
