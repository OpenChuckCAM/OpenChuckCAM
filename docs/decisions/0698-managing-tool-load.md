# 0698: Managing the load on the tool: measure the engagement in the simulation, warn past a limit, and let the strategies keep within it (SIM-03, SIM-06, OP-03 to OP-11, OP-17, TL-04, TL-05, NFR-04, NFR-06, NFR-12; issue #844; lane TOOL-LOAD)

- **Status:** **Accepted by the project owner on 25 Nov 2026, relayed by the coordinator (decision 0049)**, at head `5ac16f4` of pull request #927, with the lane's recommendation on each of the four points of *For acceptance*: the SIM-16 removal-rate clause is added; the floor of the nominal values stays per tool and material, with the guide's wording as given; TL-1b's breaking change and schema number are assigned in merge order after lane MOPUP-1's #864; the lowered metal values are accepted and OI-2270 stays deferred, as enhancement issue [#931](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/931) (machine torque limits, milestone 2027.1). Proposed by lane TOOL-LOAD on 25 Nov 2026; all seven questions answered by the owner the same day (the table below). `docs/requirements.md` and `docs/verification-plan.md` are edited in the build pull requests (SIM-16 in TL-1, OP-29 in TL-2); `docs/architecture.md` does not change.
- **Date:** 25 Nov 2026.
- **Issue:** [#844](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/844) (a strategy can put a large amount of material along the whole cutting edge at once, with nothing said). The owner took it into its own lane on 25 Nov 2026 (decision [0695](0695-finishing-edges-points-and-ramps.md), Q5, relayed by the coordinator), with the guiding point: **the goal of ramping, and more widely of toolpath strategy, is to manage the tool's load, so it must be designed in, not only gouge safety.**
- **Requirements:** none covers this yet (the issue says so). Related: SIM-03 and SIM-06 (the simulation and its carried stock), OP-11 (stepdown, stepover, ramping), OP-17 (adaptive roughing, P2), TL-04 and TL-05 (flute length, cutting data), SIM-10 (feed by engagement, P3), NFR-04 (never block, use the cores), NFR-06 (determinism), NFR-12 (the user verifies the program).
- **Builds on:** accepted decisions [0509](0509-flute-length-against-the-deepest-cut.md) and [0522](0522-the-flute-check-warns.md) (the flute check, which warns only past the flute length), [0345](0345-finishing-layers.md) (Finishing layers, with "no engagement promise", OI-1373), [0545](0545-blended-steps-between-rings.md) D3 (new operations get a new default, saved ones keep their programs), [0536](0536-message-levels-operation-reference-and-setting-links.md) (message levels), [0168](0168-simulate-controls-and-stock-simulation.md) (the stock is simulated by default), [0661](0661-a-rapid-that-removes-less-than-the-simulation-resolves.md) (the simulation's per-column depth), and [0695](0695-finishing-edges-points-and-ramps.md) (accepted 25 Nov 2026, relayed) Q3's tool-load requirement for ramps (PQ-2), whose terms this record shares (Q6).
- **Would amend, if answered as recommended:** nothing accepted. It adds two requirements (Q1) and their verification-plan rows, once the owner agrees the wording. It answers OI-1373 in part (Q2 to Q4).
- **Open items:** adds OI-2262 to OI-2270 (listed under *Open items* below). Updates OI-1373 in place. Depends on no open item for TL-1. TL-2's simultaneous-finishing part waits for lane SIMUL-EDGE's build (OI-2235), which changes the same code.

Numbering: proposed as TOOL-LOAD-1 with OI-9911 to OI-9919 (provisional); renumbered at release on 27 Nov 2026 by the coordinator to decision 0698 and OI-2262 to OI-2270, in order (OI-9911 became OI-2262, through OI-9919, which became OI-2270; OI-2261 is held for lane WORK-FRAME). The cited items of lane PATH-QUALITY carry their released numbers: PATH-QUALITY-1 is decision 0695, and its OI-9996 is OI-2235. The requirement IDs SIM-16 and OP-29 are as proposed; SIM-16 is in `docs/requirements.md` since TL-1 (#934). TL-1b's project schema number is still provisional, assigned by the coordinator in merge order (Q3). No spike: the measurement below was made with a throwaway change to the simulator, kept only as a patch in the archive.

## For the owner

The owner's answers (25 Nov 2026, relayed by the coordinator):

| Question | Answer | What follows |
| --- | --- | --- |
| Q1 requirement wording | B | SIM-16 and OP-29 both P1, wording as written; the removal-rate clause in SIM-16 to confirm (*For acceptance*, 1) |
| Q2 the measure | A, with the removal-rate statistics | measured in the simulation on the stock at each move; average and highest removal rate per operation, setup and job (Q2, *The owner's addition*) |
| Q3 the limit | C, with nominal values and an operation override | a Largest cut section per tool and material, conservative nominal values with their sources, an override in the operation like Spindle speed, fallback rules for entries without one (Q3, *The limit as answered*) |
| Q4 the response | C, with smooth relief | TL-1, TL-3, then TL-2; Limit tool load relieves whole zones in blended layers and warns, never pecks, at small high-load areas (Q4, *TL-2 makes smooth paths*) |
| Q5 the flute check | A | the flute check unchanged, beside the new measure (Q5, the owner's question on box stock answered there) |
| Q6 ramps | A | one set of terms with PQ-2; ramp moves measured like any other |
| Q7 saved projects | A | the measure and warning apply to every project; Limit tool load on for new operations only; no golden changes |

## For acceptance

Four points the owner's acceptance settles, each with the lane's recommendation:

1. **The SIM-16 removal-rate clause.** Q1 was answered "as written", and Q2's addition implies one more clause in SIM-16: after "Show the heaviest cut of each operation, with where it is," add "**and the average and highest removal rate of each operation and of the whole job,**". Recommended: accept it, so the statistics are traced to a requirement and tested by `req_sim_16_...`.
2. **The floor of the nominal values, and the guide's roughing (OI-2269).** With the floor at the tool maker's own slot (stepdown × D), tools 104 and 204 in Hardwood get 3.17 mm², and the guide's own roughing on the crankshaft is warned: 1,388 of 23,120 stretches, up to 5.32 mm² (1.7 times the maker's slot), at its first passes and shoulders. The choices:
   - **Keep the floor and the values (recommended).** It is the conservative reading the owner asked for, and the roughing does cut up to 1.7 times what the maker's data describes. The guide's simultaneous-finishing example then says, at the roughing step: "Generating shows a Tool load warning on the roughing: at its first passes and at the shoulders it removes up to about 5.3 mm² per millimetre of travel, against the tool's nominal 3.17 mm². The nominal value is conservative, not a measured limit for your machine. If you judge that load acceptable for your tool and machine, enter a larger Largest cut section on this operation; otherwise lower its Stepdown." No program changes; the user sees and decides.
   - **Raise the floor to twice the maker's slot** (2 × stepdown × D, the first proposal's rule): 6.35 mm² for 104 and 204 in Hardwood; the guide's roughing is not warned, the finish alone still is. Less conservative than asked.
   - **No floor:** 2.52 mm² for these long-flute tools; 2,639 stretches of the guide's roughing warned. The most conservative, and it warns against the maker's own data.
3. **TL-1b's breaking change and schema.** The Largest cut section field is a public field of `CuttingData` in `openchuck-types`: a breaking change of the library family (workspace minor bump and changelog, decision 0048), the next project schema number and, for standalone tool-library files, library schema 3 (a file declares the lowest library schema that holds its fields, decision 0703). They are assigned by the coordinator in merge order, after lane MOPUP-1's fix for #864 (which makes an older program refuse a newer tool library cleanly); the work breakdown's schema table carries the provisional claim. TL-1 itself needs neither.
4. **The metal values and a spindle-power limit.** After the owner-supplied Z1 aluminium figures, the Aluminum and Brass factor is 0.1 and Copper 0.05 (first drafted at 0.2 and 0.1), so tool 101 in Aluminum sits on Makera's own 0.635 mm² slot. Recommended: accept these values, and keep a machine-level removal-rate limit against the spindle's power as OI-2270, to decide after TL-1 shows real removal rates.

The questions as they were put, in the order the coordinator put them:

1. **Q1: the requirement wording. Answered B:** both requirements P1, with the wording as written. SIM-16, the simulation measures the load on the tool and warns past a limit; OP-29, an operation can limit the load, and the strategies keep within it.
2. **Q2: what "engagement" is and where it is measured. Answered A, with the average and highest removal rate added to the Simulate inspector.** As recommended: in the simulation, on the stock as it is at each move, over each stretch of one tool diameter of travel: the length of flute in the material, the width of cut, and the **cut section** (material removed per millimetre of travel), which sets the load.
3. **Q3: what counts as too much. Answered C:** a Largest cut section per tool and material in the tool library, conservative nominal values for the built-in sets with their sources, and an operation override like Spindle speed. As first recommended, **A**: twice a full-width slot at the tool's own stepdown from its cutting data (for the crankshaft's tools in hardwood, 2 × 1.0 mm × 3.175 mm = 6.35 mm²).
4. **Q4: what the program does about it. Answered C**, with the requirement that TL-2's relief gives smooth paths (no pecking or chatter at small high-load areas). As recommended, **C**, built in stages: TL-1 measures and warns (the first slice, about a week, for you to judge); TL-3 lets the warning add a roughing operation before the heavy one; TL-2 adds **Limit tool load** to the strategies, which cut in layers only where the stock is deep.
5. **Q5: the flute check. Answered A.** Recommended: **A**, keep it as it is, beside the new measure, and record the later narrowing.
6. **Q6: ramps (PATH-QUALITY's PQ-2). Answered A.** Recommended: **A**, one set of terms; ramp moves are measured like any other, and a heavy stretch inside a ramp names the entry.
7. **Q7: saved projects. Answered A.** Recommended: **A**, the measure and its warning apply to every project at once (they change no program); Limit tool load is on for new operations and off for saved ones, so saved programs and every golden are unchanged.

And what to look at: the three figures below, and the measurement in [docs/archive/0698-managing-tool-load](../archive/0698-managing-tool-load/README.md).

## Context

### What happens today

On the public crankshaft (38 mm hardwood bar, the guide's two tools, the guide's setup; measured on the STL model, as the container had no STEP reader built), the simulation now measures what each move removes ([archive](../archive/0698-managing-tool-load/README.md); a throwaway change to the simulator, on `main` `aadf3cc`):

| Operation | Removes | Moves with one tool diameter (3.175 mm) or more of flute in the material | Largest length of flute in the material | Largest cut section (over one diameter of travel) |
| --- | --- | --- | --- | --- |
| Simultaneous finishing alone, nothing roughed first | 34,661 mm³ | 10,699 | 21.5 mm of the 22 mm flute | **185.7 mm²** |
| Rotary roughing (3.175 mm flat, stepdown 1 mm) | 35,275 mm³ | 24 (slivers) | 14.7 mm (a sliver) | 5.3 mm² |
| The same finish after that roughing | 476 mm³ | 22 (slivers) | 10.1 mm (a sliver) | 1.5 mm² |

None of the three gives any warning about the load on the tool. The flute check of decisions 0509 and 0522 warns only where the stock stands deeper over the tip than the flute length, and 21.5 mm is under 22 mm. So a finishing operation run first on the bar, as a user may well do, buries the ball in the wood along its whole flute, more than a hundred times as heavy as the guide's own finish, and the program says nothing (#844).

Lane PATH-QUALITY's estimate on the STEP example, made outside the program, found the same largest figure (21.5 mm) and the same pattern ([0695](0695-finishing-edges-points-and-ramps.md), *#844*).

![The public crankshaft: the heaviest cut section of each operation, against the proposed limit](0698-crankshaft-measured.svg)

### Why the length of flute in the material is not enough

The rough and the finish after it each have moves with 10 to 15 mm of flute in the material, yet they are light: those are slivers: each of the longest removes well under a cubic millimetre in its move, a thin skin at a shoulder where the tool's side brushes a tall wall. A warning on the engaged length alone would warn on the guide's own example every time. What loads the tool is the material it removes per millimetre it travels, the **cut section**: about the engaged length times the width of cut. The finish alone takes up to 186 mm² per millimetre; the rough at most 5.3; the finish after it at most 1.5. That separates the three cleanly.

![What is measured: the engaged length, the width of cut and the cut section](0698-what-is-measured.svg)

### What exists in the code

- **The flute check** (`openchuck_path::flutes`, decisions 0509 and 0522): the stock's depth over the tip along the tool axis, exact for the setup's own box or round stock and a conservative bound on stock earlier operations left (OI-2025). It reads the stock before the operation, not as the operation's own passes leave it, and warns only past the flute length.
- **Finishing layers** (decision 0345): helical, axial and indexed finishing can cut layers above the final pass, at the operation's Stepdown along the tool axis. Off by default, everywhere at once, and with "no engagement promise" (OI-1373).
- **The simulation** (`openchuck-sim`, dexels, decision 0022): cuts the stock pose by pose and already returns the volume removed per batch and, for rapids, the most removed from one column (decision 0661). It runs after each operation by default in the program (decision 0168), and in the pipeline whenever a later operation of the setup needs its stock. The architecture already gives it "tool engagement" (section 5.5, and section 6, the operation pipeline: "Simulate ... produces deviation and engagement"); nothing measures it yet.
- **Facing** checks its own engagement for its box passes (decision 0547), and the test kit has an independent width-of-cut check used only in tests (decision 0545).
- **The tool's cutting data** (TL-05) already holds, per tool and stock material, a stepover and a stepdown: the user's own statement of the cut the tool should take.
- **Requirements that touch it:** OP-17 (adaptive, constant-engagement roughing, P2) and SIM-10 (feed adjusted by the engagement measured in the simulation, P3) both need the measure this record proposes, and neither is scheduled.

### The prototype's cost

For each pose, the change adds up the material removed and the highest and lowest removed point along the tool axis, over the columns the pose cuts, then sums each move. On the finish alone (19,506 moves, 258,370 poses, about 12 s to simulate), it added about 0.6 s, **about 5 % of the simulation**; on the rough and finish together, about 2 s on a 49 s run. It reads the stock the simulation already cuts, so it needs no extra pass over the path.

## Questions for the owner

### Q1: the requirement wording

**The owner's answer (25 Nov 2026, relayed by the coordinator): B.** SIM-16 and OP-29 are both P1, with the wording as written below. The requirements and the verification plan are edited only in the build pull requests, after this record is accepted: SIM-16 in TL-1's, OP-29 in TL-2's, each with its tests in the same pull request, so `cargo xtask trace` never sees a P1 requirement without a test. As P1, OP-29 is needed for the first usable release; the verification-plan row below is changed to P1 accordingly. The Q2 addition (the removal-rate statistics) is covered by SIM-16's "removal rate" and its "show"; the one clause it adds to SIM-16 is marked in Q2 for confirmation at acceptance. The options are kept as they were put.

Proposed text, for `docs/requirements.md` once agreed (section 3.6 for SIM-16, section 3.5 for OP-29):

> **SIM-16** (P1). Measure the load each operation puts on the tool from the stock as the simulation leaves it at each move (SIM-06): for each stretch of path, the length of the cutting edge in the material along the tool axis, the width of cut, the material removed per millimetre of travel (the cut section) and the removal rate at the programmed feed. Show the heaviest cut of each operation, with where it is, and warn, with the figures and the place, where the cut section passes a limit set from the tool and its cutting data. A warning, or none, does not say that a cut is safe for the tool or the machine (NFR-12).
>
> **OP-29** (P1 by the owner's answer B; first proposed as P2). Tool load in the strategies: an operation can limit the load on its tool, using the measure of SIM-16 and the same terms as ramp entries (OP-11). Where the stock an operation is given stands deeper over a pass than the limit allows, the strategy cuts it in layers, or by another way it names, so that the cut section stays within the limit, and where it cannot, it says so and where. An operation saved before the setting existed keeps its program.

And their rows in `docs/verification-plan.md`:

| ID | Priority | Method | Level | Criterion |
| --- | --- | --- | --- | --- |
| SIM-16 | P1 | T | System | On analytic cases (a flat end slotting a box at a known depth; a ball stepping over a cylinder) the reported cut section and engaged length equal the hand-computed values within one cell; the public crankshaft's finish alone is warned and the guide's rough then finish is not; the figures are the same at any thread count |
| OP-29 | P1 (answered B; P2 as first proposed) | T | System | With the limit on, the simulation of each strategy that offers it on synthetic parts and on the public crankshaft finds no stretch past the limit inside a relieved zone, or the operation says where it could not keep within it; the relieved paths meet Q4's smoothness criteria (depth changes, retracts, turns, short blocks); with it off, the path is byte-identical to before |

- **A. As written (recommended).** SIM-16 is P1 because the measure and the warning are what stop the crankshaft case being silent. OP-29 is P2: relief inside the strategies follows the measure, which it is checked against (TL-2).
- **B. Both P1.** OP-29 is then needed for the first usable release, and every strategy that cuts in passes needs a test of it before its slice closes.
- **C. Both P2.** The warning is then not required for the first release; the crankshaft case stays silent until it is built.

*If you answer as recommended:* the two requirements and their rows are added in TL-1's pull request (SIM-16) and TL-2's (OP-29), each with the tests named by ID (`req_sim_16_...`, `req_op_29_...`), so `cargo xtask trace` holds them. The architecture needs no change: section 5.5 already gives `openchuck-sim` the engagement, and the strategies read stock through the existing `StockModel` port.

### Q2: what "engagement" means, and where it is measured

**The owner's answer (25 Nov 2026, relayed by the coordinator): A**, with an addition: the average and highest removal rate (mm³/min) as statistics in the Simulate step's inspector, per operation and for the whole job. How that is defined, shown and built is under *The owner's addition* below. The options are kept as they were put.

- **A. In the simulation, on the stock as it is at each move (recommended).** As the simulation cuts each pose, it notes the material removed and where it was along the tool axis. Over each stretch of one tool diameter of travel it gives:
  - the **engaged length**: how much of the cutting edge is in the material, along the tool axis (the highest removed point less the lowest);
  - the **cut section**: the material removed per millimetre of travel, in mm² (the stretch is a tool diameter long because most finishing moves are shorter than a millimetre, and one move's volume would count the tool's own footprint where it starts);
  - the **width of cut**: the cut section divided by the engaged length (the mean width across the travel);
  - the **removal rate**: the cut section times the programmed feed, in mm³/min.

  It sees the stock as earlier operations left it and as this operation's own earlier passes leave it, which is what the tool meets. It is exact to the simulation's cell. It costs about 5 % of the simulation (measured above), and nothing where the project skips the stock simulation (decision 0168); there a note says the load was not measured. About 5 to 7 days with the warning (TL-1); 6 to 8 with the owner's removal-rate addition below.
- **B. From the path and the stock before the operation.** Extend the flute check's measure (`flutes::deepest`) to give the depth of stock over the tool for every move, during generation. No simulation needed, so it works with the simulation off; but it does not see what the operation's own earlier passes removed, it gives no width of cut, and on stock earlier operations left it is the conservative bound of OI-2025, which would warn on the guide's finish after roughing. About 3 days.
- **C. Both.** B during generation as a quick early warning, and A in the simulation for the figures shown. About 8 to 10 days; two figures for one thing, which can disagree.

*If you answer as recommended:* the measure lives in `openchuck-sim` (not in the library family, so no semver check applies); the program and the command line's `simulate` show it; every figure is deterministic (each column is cut by the poses in order, and the tallies are reduced in a fixed order, as decision 0661's per-column depth already is; NFR-06). Feeding the measure back into generation for relief is Q4's TL-2, which reads the stock through the `StockModel` port before each pass instead.

#### The owner's addition: the average and highest removal rate in the Simulate inspector

![The removal-rate rows in the Simulate step's Results inspector (mock-up)](0698-removal-rate-inspector.svg)

- **Where it goes (designed for 1920 × 1080).** In the Simulate step's Results inspector (specification 11.5, 340 pixels wide at the default layout, 280 to 520), a block **REMOVAL RATE, mm³/min** directly under the existing **BY OPERATION** table, one row per operation with **Average**, **Highest** and **Load** (the heaviest cut section of Q2 A, in mm²), and a last row **This setup**. The existing table keeps its four columns (Operation, Moves, Removed mm³, Status): three more columns would not fit the narrowest inspector, so the new figures are a block of their own with the same operation names, in the same order. Numbers are whole mm³/min, in the monospace of the table. Hovering a figure gives its definition (below); on Highest and Load the tooltip offers **Go to**, which moves playback to the start of that stretch, as Go to overcut does (SIM-11). **The whole job** (every setup) is one information line in the Results tab's summary, since the inspector shows one setup at a time: "Removal rate over the job: average N mm³/min while cutting, highest N mm³/min (operation 'Finish', setup 'Setup 1')." The command line's `simulate` prints the same per operation and for the job. **Agreed with lane SIM-UX (25 Nov 2026):** SIM-13's summary is in the operation inspector (the owner's Q4 A, lane SIM-UX); the Results inspector's removal-rate block is TOOL-LOAD's; programmed time is SIM-13's, cutting time is TOOL-LOAD's denominator. SIM-UX adds nothing to the Results inspector's tables (its other Simulate work, the deviation colours, touches the viewport, the playback dock and Settings, and shares only `results_panel.rs`, in lines apart from the table). If the owner later wants SIM-13 in Results too, that is a new decision, and it would be added as lines of this block, not a second table.
- **How "average" is defined.** **Material removed ÷ cutting time**: the sum of the volume removed by the operation's fed moves (cuts, ramps, leads, plunges and fed links), divided by the **cutting time**: the programmed time of the fed moves that remove material. The tooltip names it "cutting time" ("average over the cutting time, the time of the moves that remove material") so that it is not read against SIM-13's **Programmed time** in the operation inspector, which is the sum of all the operation's move durations, rapids included (decision 0028 item 3), and does not divide into this figure. The programmed time is the program's own time estimate of each move (SIM-08), with the machine's feed limits applied (on the crankshaft finish, 14,796 moves are slowed by the machine's limits, so the programmed feed alone would overstate the rate). It is the rate the tool works at while it is in the material, which is what bears on its load. Two other averages were considered and not taken as the figure shown: over all fed time (air cutting included), which falls as the path wanders in air without the tool working any less hard; and over the whole program's time (rapids and tool changes included), which is the job's throughput, a figure for SIM-08's time estimate rather than for the tool. The tooltip gives the over-the-whole-time figure beside it, labelled as such, so both are available. **This setup** and **the job** are the total removed ÷ the total time cutting material, not the mean of the operations' averages.
- **How "highest" is defined.** The highest rate over any stretch of one tool diameter of travel (the same stretches as the cut section): the volume removed over the stretch ÷ its programmed time. A stretch, not a single move, because one short move's volume includes the tool's footprint where it starts, which would make a 0.1 mm move read as a very high rate.
- **Rapids and air moves.** Rapids are left out of both figures, volume and time. A rapid that removes material is already reported on its own as a rapid cut (decision 0661, the Status column) and is not a rate the tool is meant to work at. Fed moves that remove nothing (air cutting) add nothing to the volume and are left out of the average's time; they still count in the over-the-whole-time figure of the tooltip.
- **When the stock simulation is skipped (decision 0168).** Nothing is measured, and no figure is guessed: the inspector has no simulated results to show, so the block is not drawn, and the Results tab's summary says "Removal rate and tool load were not measured: the stock simulation is skipped (Skip stock simulation in Playback)." The command line says the same.
- **Stale results.** Dimmed with the rest under "Results of the out-of-date simulation:", as the specification already does for every figure there.
- **Cost.** Next to nothing on top of TL-1: the volume per move is TL-1's tally, and the time per move is already computed for playback and the time estimate; the figures are two sums and a running maximum over the stretches, linear in the number of moves, with two numbers kept per operation. No change to the measured 5 %.
- **Which pull request.** TL-1 carries it, with the warning and the Results line: about one more day (TL-1 becomes 6 to 8 days). It changes the specification's section 11.5 (the new block and the summary line) in the same pull request. Tests: `req_sim_16_...` on an analytic slot (a flat end slotting a box at a known depth and feed: the average equals depth × diameter × feed within one cell's share), the crankshaft's two operations (the setup's figure is the total ÷ the total time, not a mean of means), rapids and air moves left out, and the skipped-simulation summary line.
- **The one clause it adds to SIM-16** (for confirmation when the record is accepted, since the wording was answered "as written"): after "Show the heaviest cut of each operation, with where it is," add "**and the average and highest removal rate of each operation and of the whole job,**".

### Q3: what counts as too much

**The owner's answer (25 Nov 2026, relayed by the coordinator): C**, a limit of its own in the tool library, "largest cut section" per tool and material, which the user sets, **with two requirements of the owner's:** (1) "for each configuration set conservative nominal values based on CNC best practices", and (2) the operation can override the tool's value, "similar to the RPM setting". The options as they were put are kept after this answer; *The limit as answered* below is the design that follows from it.

#### The limit as answered

**The field.** Each cutting-data entry (TL-05: one tool in one stock material, beside spindle speed, feed per tooth, plunge feed, stepover and stepdown) gains an optional **Largest cut section**, in mm²: the most material the tool should remove per millimetre of travel in that material. It is stored as `largest_cut_section` in the entry, in tool library files and in the project's tool snapshots (TL-07), written only when set. In the tool library window (specification 12.1) it is the last value of each material's row of cutting data, after stepdown, in the "in detail" part ("Largest cut section, mm²"), with the tooltip: "The most material this tool should remove per millimetre it travels in this material: about the depth of cut times the width of cut. The simulation warns where a cut removes more. A nominal value, not a statement that a heavier cut is unsafe or a lighter one safe."

**What the warning uses, in order:**

1. the operation's own value, where the operation sets one (below);
2. the tool's Largest cut section for the setup's material, where the entry has one;
3. otherwise, the rule of option A: twice a full-width slot at the entry's stepdown (2 × stepdown × diameter);
4. where the tool has no cutting data for the material at all, a stepdown of half the diameter in that rule (the diameter squared).

The warning and the inspector's tooltip say which applied ("the tool's largest cut section in Hardwood", "this operation's value", "twice a full-width slot at this tool's 1.0 mm stepdown in Hardwood, as the tool has no largest cut section"), so a user sees why a limit is what it is.

**The operation's override** (the owner's second requirement), in the same pattern as Spindle speed and the feeds. The operation inspector's Tool and feeds section (specification 8; `FormSection::ToolAndFeeds`) gains **Largest cut section** (mm², optional, above 0) after the feeds. Empty, it shows the value that applies as a hint with its source, as every cutting-data field does: "3.17 · from the tool's cutting data" when the tool's entry has one, "6.35 · twice the slot at the tool's stepdown" when it falls back (rules 3 and 4; a new `Source` wording beside "from the tool's cutting data" and "default"). A number typed in overrides it for this operation only; clearing the field returns to the tool's value. It is stored in the operation's parameter map, like the other overrides, so it needs no schema change; a saved operation has no value there and so uses the tool's (or the fallback), and its program does not change, since the limit only warns (and, with Limit tool load in TL-2, shapes new operations only, Q7). The CLI reads and writes it with the other parameters.

**Compatibility.** A tool library or project from before the field has no value in any entry: rules 3 and 4 apply, and nothing else changes. The field is a new member of `CuttingData` in `openchuck-types`, whose fields are public and which refuses unknown fields, so: (a) it is a breaking change of the library family's public API, which bumps the workspace minor and adds a changelog entry (decision 0048; the coordinator assigns the version in merge order); (b) an older version of the program refuses a tool file that holds it. Lane MOPUP-1's fix for issue #864 (an older version opens a library with stick-out tools partially instead of refusing it cleanly) is what makes that refusal clean for the whole library; this field relies on it and follows it in merge order.

**Schema.** It changes what tool library files and project tool snapshots hold, so it takes the next project schema number, with a migration step that changes only the number and refuses an older-schema tool file that already holds the field, as schemas 8 (`centre_cutting`) and 29 (`stick_out`) did. A standalone tool-library file that holds the field declares library schema 3, after Library 2 (decision 0703: each file declares the lowest library schema that holds its fields, so a file without the field keeps its lower number and released builds still read it). **Claimed provisionally as the next free after `main`'s 29 and lane MOPUP-1's #864 claim** (row added to the work breakdown's schema table, marked provisional); the coordinator assigns the number. The built-in libraries' files are written at that schema with the nominal values below.

#### The nominal values (the owner's first requirement)

**Nominal, conservative, not confirmed by the owner for this machine.** These values are defaults for a warning, derived below from public rules of thumb. They are not a statement that a cut below them is safe or above them unsafe for a tool, a material or a machine (NFR-12); the tool library window marks them "nominal" until the user changes them (as decision 0081's provenance marks do for the built-in tool data), and the guide says the same. Confirming them on the Makera Z1 is OI-2269.

**How each value is derived.** A full-width slot is the heaviest common cut, so the limit is the section of a slot at a conservative depth: `largest cut section = f × D × D × r`, floored at the tool maker's own slot, where:

- `D` is the tool's cutting diameter;
- `f` is the slot depth as a share of the diameter for the material:

  | Material | f | Source and reasoning |
  | --- | --- | --- |
  | Hardwood | 0.5 | Onsrud's hardwood chip-load chart takes a depth of cut of 1 × D as the depth its recommended chip load applies to, and asks for 25 % and 50 % less chip load at 2 × D and 3 × D ([Onsrud chart, on WoodWeb](https://www.woodweb.com/knowledge_base_images/zp/Chipload_Hardwood.pdf)). That chart is for production routers; for a light desktop machine this lane halves it (a judgement, not from the source). |
  | Softwood | 0.5 | No separate public softwood rule was found; taken as hardwood, which is the conservative side (softwood cuts more easily). |
  | Plastic | 0.5 | No public slotting depth rule for plastics was found; taken as wood (a judgement), which also keeps the chip from melting into the slot on deep cuts. |
  | Aluminum, Brass | 0.1 | Mitsubishi Materials' carbide end-mill guide: for slotting with an ordinary cutting edge, a depth of 0.05 to 0.2 × D; up to 1 × D only for roughing-type edges ([Mitsubishi Materials, depth of cut](https://www.mmc-carbide.com/permanent/courses/70/depth-of-cut.html)). The middle of the ordinary range is taken, not its top, for the Z1's 150 W spindle, after the owner-supplied figures below (first drafted at 0.2). Haas's slotting tables for its high-performance aluminium end mills go to 1 × D ([Haas HSAM2 slotting, metric](https://www.haascnc.com/content/dam/haascnc/ecommerce-assets/linedrawings/milling/end_mills/speeds-and-feeds/(03-1851%20to%2003-1856)%20End%20Mills,%20HSAM2,%20Speeds%20and%20Feeds,%20Slotting,%20Metric.pdf)), on a rigid machining centre, so not taken. Brass is taken as aluminium (a judgement). |
  | Copper | 0.05 | The bottom of Mitsubishi's ordinary range (above), because copper is gummy and loads small tools (a judgement; first drafted at 0.1). |
  | Carbon Fiber, PCB | none | No public rule in these terms was found for abrasive laminates cut with burr ("corn") bits; no nominal value. |

- `r` is 0.5 for a tool whose flutes are longer than three diameters, and 1 otherwise: Haas's speeds-and-feeds sheets ask for "cut depth and feed reduced by 50 % for long-flute or long-reach tools" (the sheet above); the three-diameter threshold is this lane's choice.
- **The floor:** never less than the tool maker's own full-width slot at the stepdown in the tool's cutting data (stepdown × D). The built-in Makera Z1 data comes from Makera's pages (decision 0081, OI-270); a nominal value below the maker's own recommended cut would warn on every operation that follows the maker's data. Values set by the floor are marked * below.

**Which sets get a value.** Every built-in cutting-data entry (one Makera Z1 tool in one material, `crates/openchuck-project/defaults/z1/`) of a flat end or ball end in a material with an `f` above. **No value**, so the fallback rules 3 and 4 apply: V-bits (301 to 314) and the chamfer (401), whose section at a depth depends on the V's shape and for which no public slotting rule was found; the burr bits (106 to 108) in Carbon Fiber and PCB; the drills (501 to 504), which the warning does not cover (Q4); every built-in tool without cutting data (103, 109 to 121, 401, 501 to 504); and the generic default tools (`defaults/tools/`), which have no cutting data (OI-270). Machine profiles hold no cutting data, so none gets a value. The values (mm², rounded to 0.01; computed from each file's diameter, flute length and stepdown):

| Tool | Type | D mm | Flute mm | Nominal largest cut section, mm², by material |
| --- | --- | --- | --- | --- |
| 101 Z1 O-flute metal 3.175x12 | flat_end | 3.175 | 12.0 (long) | Hardwood 3.17*; Softwood 6.35*; Plastic 3.17*; Aluminum 0.64*; Brass 0.50; Copper 0.32* |
| 102 Z1 O-flute metal 2x8 | flat_end | 2.0 | 8.0 (long) | Hardwood 1.00*; Softwood 2.00*; Plastic 1.00*; Aluminum 0.30*; Brass 0.20*; Copper 0.20* |
| 103 Z1 O-flute metal 1x3 | flat_end | 1.0 | 3.0 | no cutting data: no value |
| 104 Z1 O-flute 3.175x25 | flat_end | 3.175 | 25.0 (long) | Hardwood 3.17*; Softwood 6.35*; Plastic 3.17* |
| 105 Z1 O-flute 3.175x42 | flat_end | 3.175 | 42.0 (long) | Hardwood 3.17*; Softwood 6.35*; Plastic 3.17* |
| 106 Z1 corn 0.6x3 | flat_end | 0.6 | 3.0 (long) | Carbon Fiber none; PCB none |
| 107 Z1 corn 1x7 | flat_end | 1.0 | 7.0 (long) | Carbon Fiber none; PCB none |
| 108 Z1 corn 2x10.5 | flat_end | 2.0 | 10.5 (long) | Carbon Fiber none; PCB none |
| 109 Z1 corn 3x12 | flat_end | 3.0 | 12.0 (long) | no cutting data: no value |
| 110 Z1 O-flute metal 4x12 | flat_end | 4.0 | 12.0 | no cutting data: no value |
| 111 Z1 O-flute metal 4x17 | flat_end | 4.0 | 17.0 (long) | no cutting data: no value |
| 112 Z1 O-flute metal 4x22 | flat_end | 4.0 | 22.0 (long) | no cutting data: no value |
| 113 Z1 O-flute 4x22 | flat_end | 4.0 | 22.0 (long) | no cutting data: no value |
| 114 Z1 O-flute 4x25 | flat_end | 4.0 | 25.0 (long) | no cutting data: no value |
| 115 Z1 O-flute 4x32 | flat_end | 4.0 | 32.0 (long) | no cutting data: no value |
| 116 Z1 O-flute metal 6x17 | flat_end | 6.0 | 17.0 | no cutting data: no value |
| 117 Z1 O-flute metal 6x25 | flat_end | 6.0 | 25.0 (long) | no cutting data: no value |
| 118 Z1 O-flute metal 6x30 | flat_end | 6.0 | 30.0 (long) | no cutting data: no value |
| 119 Z1 O-flute 6x22 | flat_end | 6.0 | 22.0 (long) | no cutting data: no value |
| 120 Z1 O-flute 6x25 | flat_end | 6.0 | 25.0 (long) | no cutting data: no value |
| 121 Z1 O-flute 6x32 | flat_end | 6.0 | 32.0 (long) | no cutting data: no value |
| 201 Z1 ball metal 3.175x10 | ball_end | 3.175 | 10.0 (long) | Hardwood 3.17*; Softwood 6.35*; Plastic 3.17*; Aluminum 0.64*; Brass 0.50; Copper 0.32* |
| 202 Z1 ball metal 2x6 | ball_end | 2.0 | 6.0 | Hardwood 2.00*; Softwood 4.00*; Plastic 2.00*; Aluminum 0.40*; Brass 0.40; Copper 0.20* |
| 203 Z1 ball metal 1x3 | ball_end | 1.0 | 3.0 | Hardwood 1.00*; Softwood 2.00*; Plastic 1.00*; Aluminum 0.20*; Brass 0.10*; Copper 0.10* |
| 204 Z1 ball 3.175x22 | ball_end | 3.175 | 22.0 (long) | Hardwood 3.17*; Softwood 6.35*; Plastic 3.17* |
| 205 Z1 ball 2x12 | ball_end | 2.0 | 12.0 (long) | Hardwood 2.00*; Softwood 4.00*; Plastic 2.00* |
| 206 Z1 ball 1x4 | ball_end | 1.0 | 4.0 (long) | Hardwood 1.00*; Softwood 2.00*; Plastic 1.00* |
| 207 Z1 ball metal 4x12 | ball_end | 4.0 | 12.0 | Hardwood 8.00; Softwood 8.00*; Plastic 8.00; Aluminum 1.60; Brass 1.60; Copper 0.80 |
| 208 Z1 ball metal 6x18 | ball_end | 6.0 | 18.0 | Hardwood 18.00; Softwood 18.00; Plastic 18.00; Aluminum 3.60; Brass 3.60; Copper 1.80 |
| 209 Z1 ball 4x12 | ball_end | 4.0 | 12.0 | Hardwood 8.00; Softwood 8.00*; Plastic 8.00 |
| 210 Z1 ball 4x22 | ball_end | 4.0 | 22.0 (long) | Hardwood 4.00*; Softwood 8.00*; Plastic 4.00* |
| 211 Z1 ball 4x32 | ball_end | 4.0 | 32.0 (long) | Hardwood 4.00*; Softwood 8.00*; Plastic 4.00* |
| 212 Z1 ball 6x12 | ball_end | 6.0 | 12.0 | Hardwood 18.00; Softwood 18.00; Plastic 18.00 |
| 213 Z1 ball 6x22 | ball_end | 6.0 | 22.0 (long) | Hardwood 9.00; Softwood 12.00*; Plastic 9.00 |
| 214 Z1 ball 6x32 | ball_end | 6.0 | 32.0 (long) | Hardwood 9.00; Softwood 12.00*; Plastic 9.00 |
| 301 Z1 V-bit 60 deg tip 0.1 | v_bit | 3.175 | 8.0 | Hardwood none; Softwood none; Plastic none; Aluminum none; Brass none; Copper none; PCB none |
| 302 Z1 V-bit 30 deg tip 0.2 | v_bit | 3.175 | 9.0 | Hardwood none; Softwood none; Plastic none; Aluminum none; Brass none; Copper none; PCB none |
| 303 Z1 V-bit 30 deg tip 0.3 | v_bit | 3.175 | 9.0 | Hardwood none; Softwood none; Plastic none; Aluminum none; Brass none; Copper none; PCB none |
| 304 Z1 V-bit metal 30 deg tip 0.3 shank 4 | v_bit | 4.0 | 7.0 | Hardwood none; Softwood none; Plastic none; Aluminum none; Brass none; Copper none; PCB none |
| 305 Z1 V-bit metal 30 deg tip 0.4 shank 4 | v_bit | 4.0 | 7.0 | Hardwood none; Softwood none; Plastic none; Aluminum none; Brass none; Copper none; PCB none |
| 306 Z1 V-bit metal 30 deg tip 0.5 shank 4 | v_bit | 4.0 | 7.0 | Hardwood none; Softwood none; Plastic none; Aluminum none; Brass none; Copper none; PCB none |
| 307 Z1 V-bit 30 deg tip 0.1 shank 4 | v_bit | 3.85 | 7.0 | Hardwood none; Softwood none; Plastic none |
| 308 Z1 V-bit 30 deg tip 0.2 shank 4 | v_bit | 3.95 | 7.0 | Hardwood none; Softwood none; Plastic none |
| 309 Z1 V-bit 30 deg tip 0.3 shank 4 | v_bit | 4.0 | 7.0 | Hardwood none; Softwood none; Plastic none |
| 310 Z1 V-bit 30 deg tip 0.4 shank 4 | v_bit | 4.0 | 7.0 | Hardwood none; Softwood none; Plastic none |
| 311 Z1 V-bit 30 deg tip 0.5 shank 4 | v_bit | 4.0 | 7.0 | Hardwood none; Softwood none; Plastic none |
| 312 Z1 V-bit 20 deg tip 0.3 shank 6 | v_bit | 6.0 | 17.0 | Hardwood none; Softwood none; Plastic none |
| 313 Z1 V-bit 20 deg tip 0.4 shank 6 | v_bit | 6.0 | 17.0 | Hardwood none; Softwood none; Plastic none |
| 314 Z1 V-bit 20 deg tip 0.5 shank 6 | v_bit | 6.0 | 17.0 | Hardwood none; Softwood none; Plastic none |
| 401 Z1 chamfer 90 deg | chamfer | 3.175 | 3.0 | no cutting data: no value |
| 501 Z1 drill 1 | drill | 1.0 | 10.0 (long) | no cutting data: no value |
| 502 Z1 drill 2 | drill | 2.0 | 12.0 (long) | no cutting data: no value |
| 503 Z1 drill 2.5 | drill | 2.5 | 12.0 (long) | no cutting data: no value |
| 504 Z1 drill 3 | drill | 3.0 | 12.0 (long) | no cutting data: no value |

(long): flutes longer than three diameters, so `r` = 0.5. *: set by the floor, the maker's own slot (stepdown × D). none: no nominal value; the fallback rules apply.

**The owner-supplied Z1 aluminium figures (25 Nov 2026, relayed by the coordinator; owner-supplied, secondary, not confirmed by this lane or for this machine).** For the Z1's 150 W spindle (up to 13,000 rpm), aluminium 6061 and a 3.175 mm single-flute metal end mill (tool 101), as cut sections (depth × width of cut):

| Figure | Section, mm² | Where it comes from (as supplied) |
| --- | --- | --- |
| Makera's default slot | 0.635 (0.2 mm × 3.175 mm, 12,000 rpm, 500 mm/min) | Makera Wiki, Speeds & Feeds |
| A real-world test | 0.60 to 1.20 (1.0 to 1.5 mm × 0.6 to 0.8 mm), about 1.0 cm³/min at 1,200 mm/min | one independent video benchmark, which measured about 12 N of cutting force and chatter at that level |
| Adaptive roughing at most | 1.28 to 2.00 (2.0 to 2.5 mm × 0.64 to 0.80 mm) | calculated by its author from cutting-energy figures; not published by Makera |
| The spindle's practical ceiling, as claimed | about 1.5 to 2.0 at 1,000 to 1,200 mm/min, about 2 cm³/min (50 to 70 W at the tool) | the same secondary source |

**How the nominal values compare.** As first drafted (`f` = 0.2), tool 101 in Aluminum got 1.01 mm²: inside the real-world test's band, at the level where that test found chatter, and above Makera's default slot. That is not conservative enough for this machine, so `f` for Aluminum and Brass is now 0.1 and for Copper 0.05, the middle and bottom of Mitsubishi's ordinary range. Tool 101 in Aluminum then gets 0.64 mm², set by the floor: Makera's own default slot (0.2 mm × 3.175 mm = 0.635 mm²), which is exactly the first owner-supplied figure, so the floor and the figure agree. The 4 mm and 6 mm metal ball ends (207, 208) get 1.60 and 3.60 mm² in Aluminum: the 6 mm's value is above the claimed spindle ceiling. A section limit per tool cannot see the spindle's power, which is a limit on the removal rate at the feed, not on the section; that is the second limit below.

**The floor is chosen per tool and material,** from that entry's own stepdown in the maker's cutting data (stepdown × D): 0.635 mm² for tool 101 in Aluminum (stepdown 0.2 mm), 3.175 mm² for tools 104 and 204 in Hardwood (stepdown 1.0 mm). There is no single floor across materials, and the aluminium figures say nothing about wood directly. Wood takes much less energy per cubic millimetre removed than aluminium, so the hardwood values are not contradicted by a spindle limit measured in aluminium, but the spindle's power applies to every material: a heavy wood cut at a high feed can reach it too. The guide-example question (*For acceptance*, 2) is unchanged by these figures.

**A second, machine-level limit: removal rate against the spindle's power.** The figures point to a limit the per-tool section cannot express: the material removed per minute that a 150 W spindle can drive, which depends on the material and the feed, not on the tool. TL-1's removal-rate statistic already measures the removal rate per stretch. A machine-profile value per stock material, "Largest removal rate" (mm³/min), with a warning past it, would use it directly. **Recommended: an open item now (OI-2270), not a part of this record's build.** It needs a value per material with a sourced derivation (spindle power times a usable share, divided by each material's specific cutting energy, all from public sources, with the owner-supplied 2 cm³/min in aluminium as a check, not a fact), a machine-profile field (a machine schema number) and its editor, and the removal-rate statistic of TL-1 to exist first. About 4 to 5 days, after TL-1b; whether to do it, and when, is the owner's call once TL-1's statistics show real removal rates on the Z1.

On the crankshaft: tool 104 in Hardwood gets 3.17 mm² (the maker's slot at 1.0 mm), tool 204 3.17 mm² likewise. With them, the finish alone is warned (7,944 stretches past 3.17, up to 185.7 mm²) and the finish after roughing is not (largest 1.47); **the guide's own roughing is warned too**: 1,388 of 23,120 stretches pass 3.17, up to 5.32 mm² (1.7 times the maker's slot), at its first passes and shoulders. That is what a conservative nominal value gives with the maker's 1 mm stepdown; the guide's example says so, and a user who judges that load acceptable raises the operation's value. Without the floor it would be 2,639 stretches past 2.52.

**What TL-1 needs.** TL-1 needs none of the new field: it measures, warns against rules 1, 3 and 4 (the operation's override, which is in the parameter map, and the fallbacks), shows the removal-rate statistics, and has no schema or library-family change. The field, the nominal values, the library window's row and the migration are a pull request of their own, **TL-1b**, straight after TL-1: about 3 to 4 days; the library-family minor bump; the schema number; after MOPUP-1's #864 fix. The owner judges TL-1's warning first, then TL-1b brings the per-tool values.

#### The options as they were put

The measure needs a limit to warn against. The tool's cutting data (TL-05) already says, per stock material, the stepdown and stepover the user wants for this tool. A full-width slot at that stepdown, stepdown × diameter, is the heaviest cut that data describes.

- **A. Twice the tool's slot at its own stepdown (recommended).** Warn where a stretch's cut section passes 2 × stepdown × diameter, from the cutting data for the setup's material; where the tool has no cutting data for it, a stepdown of half the diameter (so the limit is the diameter squared). No new setting in TL-1; TL-2 adds the operation's own limit (Q4). On the crankshaft this limit is 6.35 mm²: the finish alone is warned (4,757 stretches past it, up to 185.7 mm²), the guide's rough (largest 5.3) and the finish after it (1.5) are not. The factor of two leaves room for rotary roughing, which reaches up to 1.7 times its slot on the crankshaft; a cut past it is outside anything the cutting data describes.
- **B. Once the tool's slot (1 × stepdown × diameter).** Stricter: the guide's own roughing is warned (1,388 stretches between 1 and 1.7 times), so the warning would be noise on the example a new user follows.
- **C. A value of its own in the tool library**, "largest cut section" per tool and material, which the user sets. The most precise, but a new tool field (a project schema number and a tool-library change), and one more value to set for every tool before the warning means anything.

Under any answer the engaged length is shown beside the cut section but is not warned on by itself: slivers make it large on light cuts (the table in *Context*). Past the flute length the existing flute warning still applies (Q5).

*If you answer as recommended:* a warning reads, for example (the place and move are filled in by the program):

> Tool load (operation 'Finish', tool 'Z1 ball 3.175x22'): 4,757 stretches of the path remove more than 6.35 mm² per millimetre of travel, twice a full-width slot at this tool's 1.0 mm stepdown in Hardwood. The heaviest removes 185.7 mm² per millimetre at X …, A … (move …), with 21.5 mm of the 22 mm flute in the material. A cut like this can be far heavier than the tool and the machine are meant to take. Rough the setup first, use Finishing layers where the operation has them, or lower the cut, and check the cut in the simulation. Generated G-code must be checked before it is run on a machine.

It is a warning that does not need acknowledging at export, like the flute warning (decision 0522 item 1), shown in Messages and Results with its operation, and listed in the export checks. The Results tab shows, for every simulated operation, an information line: "Tool load (operation 'Rough'): the heaviest cut removes 5.3 mm² per millimetre of travel (limit 6.35), with up to 14.7 mm of flute in the material." The program's own words never call a cut safe (NFR-12).

### Q4: what the program does about it

**The owner's answer (25 Nov 2026, relayed by the coordinator): C**: TL-1 (measure and warn), then TL-3 ("Add roughing before this operation"), then TL-2 (Limit tool load); D (feed by engagement) not now. **With a requirement on TL-2: the relief must not make the toolpath peck or chatter where it finds small areas of high load; the goal is smooth toolpaths.** How TL-2 meets it is under *TL-2 makes smooth paths* below, with its acceptance criteria; the options as they were put follow it.

#### TL-2 makes smooth paths (the owner's requirement)

Limit tool load adds layers above a pass only over **zones**, never over single stretches, and builds each layer as a continuous pass. The rules:

1. **Relief is decided per zone of a pass, not per stretch.** Before cutting a pass, the strategy reads the stock over it (the `StockModel` query of TL-2) at stations no further apart than a tenth of the tool diameter, and finds where the depth of stock over the final pass is more than the allowed depth: the limit divided by the width the pass cuts there (its stepover, or the tool's diameter on a first pass that slots). A zone is a run of such stations.
2. **Hysteresis.** A zone starts where the depth passes the allowed depth and ends only where it falls below 80 % of it, so a depth that wanders about the threshold does not switch layers on and off.
3. **A minimum extent.** Zones less than two tool diameters apart along the pass are merged into one. A zone shorter than three tool diameters after merging is not relieved: the pass is cut as it is there, and TL-1's warning names the stretch with its figure ("a short heavy cut of N mm² at X, A was not relieved, to keep the path smooth"). **A small spike is warned, never pecked.**
4. **Consistent across neighbouring passes.** Zones are smoothed across passes as well as along them: a zone of one pass is widened to cover the zones of the passes either side where they overlap within one stepover, and a pass inside a run of relieved passes is relieved over the same extent even where its own zone is short. Layer boundaries therefore line up from pass to pass instead of making a ragged edge.
5. **Whole layers, constant over the zone.** Over a zone, the number of layers is the deepest depth in the zone divided by the allowed depth, rounded up, and the same along the whole zone; each layer is the final pass raised along the tool axis by an equal share, so it follows the final pass's own curvature. Where a layer leaves the stock inside the zone it stays down and cuts air, rather than lifting and coming back (as decision 0686's Stay down does), so the depth is not toggled. *Amended by [decision 0774](0774-layers-that-follow-the-stock.md) (Accepted by the project owner on 27 Dec 2026, relayed) for the finishing strategies: each layer is an equal share of the stock at each point, so it does not leave the stock; and rule 6 beside a step in the stock.*
6. **Blended in and out.** Each layer starts and ends one tool diameter beyond its zone, and goes down into and up out of its depth along the pass at no more than the operation's Ramp angle (PATH-QUALITY's PQ-2 rule), as a ramp along the pass, never a vertical step. Between layers of the same zone the tool stays down and links along the pass or over the next layer's start as the strategy already links its passes (decision 0545's blend for rings), with no retract.
7. **No extra retracts.** A retract is added only where the strategy already makes one, or once per zone where the zone's layers end and the final pass resumes elsewhere; never inside a zone.
8. **No feed changes.** Layers are fed at the operation's cutting feed; Limit tool load does not change feeds (option D is not taken).

**Limit tool load and Finishing layers (the owner's answer of 27 Nov 2026, relayed by the coordinator: A).** Helical, axial and indexed finishing already offer Finishing layers (decision 0345), which add layers point by point, all of one layer before the next, lifting between runs; rules 1 to 7 forbid exactly that pattern. Lane TOOL-LOAD asked which decides the layers when both apply, recommending that Limit tool load does; the owner chose that (A): **when Limit tool load is on, it decides the layers, and Finishing layers is not offered beside it** (the operation form shows one or the other). Saved operations keep their programs: nothing changes unless Limit tool load is switched on (Q7). Decision 0345 itself is not amended by this record; its option stays as it is wherever Limit tool load is off. Where the table below and option C say these strategies "use Finishing layers", read: they cut Limit tool load's own layers, under rules 1 to 8.

**Acceptance criteria** (measured on the program, for each strategy that offers Limit tool load; the verification of OP-29 in TL-2's pull request):

- **Depth changes:** per pass, at most two changes of layer count per zone (in and out); no zone shorter than three tool diameters; no layer count that changes and changes back within three tool diameters.
- **Retracts:** with Limit tool load on, at most one more retract per zone than with it off; none inside a zone.
- **Smoothness:** along each layer, the largest turn between consecutive moves is no larger than on the final pass it is offset from, except in its blends in and out, which stay within the Ramp angle; the number of reversals of the tool's motion along the tool axis per 10 mm of path is no larger than on the final pass, plus two per zone.
- **Short blocks (Makera Z1, decision 0245, OI-992, #693):** the share of fed blocks the post reports as short, at the machine profile's short-block settings (7 ms, 32 blocks on the Z1), is no larger with Limit tool load on than off, and the slow-down mode adds no more time per metre of path.
- **Load:** the simulation of the result finds no stretch past the limit inside a relieved zone; every stretch past it outside the zones is one that rule 3 left and warned.
- **Determinism:** the same program at any thread count (NFR-06, GC-07).

**Tests** (public or synthetic models only): a synthetic cylinder with a narrow raised rib shorter than three diameters (not relieved, warned, no layer); a broad raised band (one zone per pass, two depth changes per pass, boundaries aligned across passes); a band whose height wanders about the threshold (hysteresis: no toggling); a band that leaves the stock inside the zone (stays down, no retract); the public crankshaft, finish alone with Limit tool load on, after lane SIMUL-EDGE (load within the limit inside zones, the criteria above, and short blocks not increased against the same finish with it off); and with Limit tool load off, every program byte-identical to before.

The thresholds above (one tenth of a diameter, 80 %, two and three diameters, one diameter of run-in) are fixed in TL-2, written in its user-guide text, and not settings; the owner may ask for any to become one after seeing TL-2's results.

#### The options as they were put

The owner's point is that tool load is designed in, not only reported. The choices, from least to most:

- **A. Measure and warn only** (TL-1). The user relieves the cut: roughing first, Finishing layers, a smaller Stepdown or Stepover. About 6 to 8 days with the removal-rate statistics (Q2's addition). Low risk. No program changes.
- **B. A, and relief by pass order** (TL-1 and TL-3). Where the warned operation is the first to cut in its setup, the warning in Messages offers "Add roughing before this operation": a rotary roughing operation in the same setup, placed before it, with a tool from the project that has cutting data for the material (the warned tool where it is a flat end) and that data's stepdown and stepover, leaving the finish's own allowance. The user sees and can change it before generating. On the crankshaft this is exactly the guide's order, which takes the finish from 185.7 mm² to 1.5. About 2 to 3 days more. Low risk; an undoable edit (UI-08).
- **C. B, and relief inside the strategies: Limit tool load (recommended)** (TL-1, TL-3, then TL-2). A new operation setting, **Limit tool load**, with the limit of Q3 shown and editable:
  - helical, axial and indexed finishing use Finishing layers (decision 0345), but only where the stock over a pass would pass the limit, read from the stock through the `StockModel` port before the pass; elsewhere one pass, as today;
  - simultaneous finishing gains layers of the same kind (offsets of the final pass along the tool axis, clipped to the stock) where they are needed; it has none today. This part follows lane SIMUL-EDGE's build in `simultaneous.rs`;
  - rotary roughing already holds its Stepdown to the flutes (OI-153); with the setting on, a pass with a zone that would still pass the limit (the first pass on box stock, a shoulder) is cut in two layers at half the Stepdown over that zone, under the same smoothness rules;
  - the other strategies (swarf, face flow, pencil, rest, edge following, Facing) are measured and warned under A, and say in their notes that they do not limit the load themselves. Drilling is measured but not warned: a drill cuts on its end by design, and its own pecking manages that (OP-10).

  Where a strategy cannot keep within the limit, the stretch is warned as in A. The relief reads the stock before the pass; the simulation's measure afterwards is the check that it worked (the verification of OP-29). About 3 weeks for TL-2. Medium risk: the stock read must be exact on the simulated stock, so TL-2 adds a defaulted `StockModel` query for the depth of the simulated stock over the tool's disc (`openchuck-sim` implements it), which also gives the flute check its exact answer (Q5, OI-2025).
- **D. Lower the feed where the cut is heavy** (SIM-10, P3). Keeps the chip load per tooth where the section is high. It does not reduce the depth of the cut and changes cycle time; it needs the measure first. Not proposed now (OI-2266).

*If you answer as recommended:* TL-1 first, as the slice you judge (about a week); then TL-3; then TL-2 after lane SIMUL-EDGE merges. A new finishing operation run first on the crankshaft bar is cut in layers where the stock is deep and once elsewhere; the warning disappears, or names the stretches still past the limit. Saved operations keep their programs (Q7).

| Strategy | TL-1 measure and warning | TL-2 relief with Limit tool load |
| --- | --- | --- |
| Rotary roughing (all forms) | yes | Stepdown halved over a zone past the limit (Q4's smoothness rules) |
| Helical, axial, indexed finishing | yes | Finishing layers where needed |
| Simultaneous finishing | yes | new layers where needed, after SIMUL-EDGE |
| Swarf, face flow, pencil, rest, edge following | yes | no; said in notes (OI-2265 lists them for later) |
| Facing | yes (beside its own engagement check, decision 0547) | no; its own Stepdown already holds |
| Radial drilling | figures shown, not warned | no |

### Q5: the flute check

**The owner's answer (25 Nov 2026, relayed by the coordinator): A.** The flute check stays as it is, beside the new measure. **The owner asked whether the flute check handles stock that is not a cylinder, such as box stock.** It does, for the setup's own stock: decision 0509 item 1 reads box and round stock exactly at every A, in closed form (`StockModel::top_over_disc` in `openchuck_path::flutes`), so a box's corner is measured where it is uppermost over the axis, stock off the axis and stock turned about X as they lie, and nothing can fall between readings; it is tested (the 35 × 35 mm box crankshaft with 25 mm of flute, warned at 25.096 mm, and 27.231 mm with the box off the axis; `crates/openchuck-path/tests/flutes.rs`, decision 0522's Verification). Only the stock that earlier operations left (the simulation's stock, carried to the next operation) is not read exactly: it is held to the conservative bound of its farthest radius from the axis less the tip's height, plus 1 mm, narrowed to the tool's reach by decision 0524 (OI-2025, issue #540), so it can warn where the real stock would not. OI-2267 records how TL-2's exact query would narrow it. The options are kept as they were put.

The flute check of decisions 0509 and 0522 warns where the stock stands over the tip further than the flute length. It reads the stock before the operation, and on stock earlier operations left it is a conservative bound (OI-2025, issue #540), which can warn where the real stock would not.

- **A. Keep it as it is, beside the new measure (recommended).** Two separate warnings: the flute check says the shank may meet the stock; the tool-load warning says the cut is heavy. Nothing that warns today stops warning. When TL-2 adds the exact `StockModel` depth query, the flute check uses it on simulated stock, which narrows the bound for #540 (OI-2267); that is a separate small change.
- **B. Where the operation was simulated, replace the flute check's bound by the measured engaged length.** Fewer false flute warnings at once, but the flute warning is made during generation and the measure only after the simulation, so a warning would appear and then be withdrawn; and with the simulation off it still needs the bound.
- **C. Merge both into one "Tool load" warning.** One message, but two different risks (the shank meeting the stock, and a heavy cut) in one, and decision 0522's accepted wording changes.

*If you answer as recommended:* the flute warning, its tests and decision 0522 are unchanged; the tool-load warning names the flute length beside the engaged length, so the two read together.

### Q6: ramps, and PATH-QUALITY's PQ-2

**The owner's answer (25 Nov 2026, relayed by the coordinator): A**, one set of terms (*Terms*), shared with lane PATH-QUALITY's PQ-2; the relation of the load limit to the ramp's settings is below. The options are kept as they were put.

The owner's answer to decision 0695 Q3 makes the ramp manage the tool's load, with its own figures: the angle along the tip's real path, the number of legs and the deepest step per traverse, in the ramp's path note, and in PQ-2's verification "the material removed per millimetre of ramp". The two lanes are to agree the terms before PQ-2's notes are written.

- **A. One set of terms (recommended).** "Cut section" is the material removed per millimetre of travel, which is PQ-2's "material removed per millimetre of ramp"; "engaged length" is along the tool axis; "depth per traverse" and the ramp's angle stay PQ-2's, as the ramp's own figures known before cutting. The TL-1 measure covers ramp and lead moves like any other, so a ramp too steep for the stock is warned; where the heaviest stretch of a warned operation is inside an entry, the warning says so and names the Ramp angle setting. PQ-2's notes and TL-1's warning use the same words. No change to PQ-2's design or effort.
- **B. Ramps measured separately.** Entry moves are left out of TL-1's measure, since PQ-2 bounds them by geometry. Simpler, but a ramp into deep stock (a first operation on the bar) is then not measured at all.

*If you answer as recommended:* this record's glossary (*Terms*, below) is the one PQ-2's path notes use; lane PATH-QUALITY is told before it writes them.

#### The ramp's settings and the load limit (the owner's question of 25 Nov 2026, relayed)

The owner asked whether the ramp's settings, angle-based today, should change now that a ramp's purpose is the tool's load. Lane PATH-QUALITY is writing the options for the ramp's own settings in PQ-2 (pull request #930); this note is how this record's limit relates to them, so the two lanes give one answer.

- **On a ramp, the load is set by the depth per traverse, not the angle.** Where a leg passes over a place the tool has already cut, it cuts the full width of the tool, as deep as the step since that last traverse. So a ramp's cut section is about the tool's diameter times its depth per traverse (less with a ball end). A cut-section limit `L` therefore means a depth per traverse of at most `L ÷ diameter`: with Q3 A, twice the tool's stepdown (2 mm for the crankshaft's tools in hardwood).
- **The angle stays, beside the limit, not replaced by it.** The angle sets how steeply the tool's end cuts into fresh material and how long the ramp is; that is about the tool's end (whether and how steeply it can cut downwards), which the cut section does not capture. Saved operations store an angle, and the tool makers state a ramp angle.
- **The limit adds a second bound on PQ-2's legs.** PQ-2 already bounds the depth per traverse by one turn of the spiral ramp at the same radius and by the tool's radius. With Limit tool load on (TL-2), it is also bounded by `L ÷ diameter`, by shortening the legs (more legs; time, not load), as PQ-2 does for its own bound. With it off, the ramp is as PQ-2 builds it, and TL-1's measure checks it after the fact like any other stretch (Q6 A).
- **Who owns what.** Lane PATH-QUALITY owns the ramp's geometry and its settings (Ramp angle, Maximum ramp angle, Steeper ramp near the axis, the legs and their bounds). This lane owns the measure, the limit and where its value comes from (Q3), and Limit tool load (Q4). TL-2 passes the limit into PQ-2's leg bound and adds no ramp setting of its own.
- **If the owner wants a load-based ramp setting instead of the angle** (for example, a target depth per traverse that sets the legs), that is a change to the ramp's settings and belongs in PQ-2's options; this record's limit would then feed it as the default, and nothing here changes.


#### Agreed with lane PATH-QUALITY: the ramp's load bounds (25 Nov 2026, at the owner's request, relayed by the coordinator)

The two lanes agreed in writing, so that neither conflicts with the other or handles the same thing twice (decision 0695 records the same):

1. **One function, PQ-2's.** PQ-2 (pull request #930, with its Q8 A: the depth per traverse of every back-and-forth ramp at most the tool radius, and of a spiral at most one spiral-ramp turn at the start radius) puts the effective bound in one crate-private function in `crates/openchuck-path/src/assemble/entry.rs`. It takes the radius bound, the spiral-turn bound (spirals only) and an optional extra cap in mm, and gives the longest leg from the smallest, `cap / (2 tan θ)`. PQ-2 passes no cap.
2. **TL-2 only supplies the cap.** With Limit tool load on, TL-2 passes `L ÷ D` as the cap, and edits only the call site that reads the setting and the limit and passes it in. It does not change the leg logic in `path_ramp.rs` or the ramp code in `entry.rs`.
3. **One owner per function.** PQ-2 owns `path_ramp::back_and_forth`, the follow and ring-ramp code in `entry.rs`, and the ramp note, which names the bound that limited the deepest leg ("the tool radius", "one turn at the start radius" or "the tool-load limit"; the last is written by PQ-2 now, and TL-2 only selects it). This lane owns the measure, the limit, Limit tool load and the call site that supplies the cap.
4. **Merge order.** PQ-2 (#930) merges first; TL-2 rebases on it and reads the leg bound through that function. TL-1 is unaffected: it measures ramp and lead moves like any other fed move (Q6 A).
5. **Terms.** This record's glossary (*Terms*): ramp angle, depth per traverse, cut section. PQ-2 does not compute the cut section, which is this lane's, from the simulation.
6. **Tests, none duplicated.** PQ-2 tests the ramp's geometry (`tests/ramp_load.rs` and the `path_ramp` unit tests). TL-2 adds one test: with Limit tool load on and `L ÷ D` below the tool radius, the deepest ramp step is at most `L ÷ D` and the note names the tool-load limit; it does not test the radius or turn bounds again. TL-1 has no ramp-specific test; neither lane tests the other's figure.
7. **No second ramp setting.** Whatever the owner answers to PATH-QUALITY's Q9 (the ramp's settings), Limit tool load adds no ramp setting; it only feeds the cap. Under Q9 B, PQ-2's own setting is a fourth input to the same function; under Q9 C, a joint design after TL-2; under Q9 A, TL-1 measures the whole-ring step (`2πr · tan θ`, which can pass the tool radius on a large ring) and warns. **The owner answered Q9 B (25 Nov 2026, relayed by lane PATH-QUALITY):** PQ-2 adds a "Largest depth per traverse" setting (mm; default the tool radius, 0 meaning the radius), the fourth input to the same function (the radius, one turn for spirals, the setting, and this lane's cap). At its default it changes nothing beyond PATH-QUALITY's Q8; rings stay outside the bound until the owner has seen measured numbers, and TL-1 measures and warns of them meanwhile. TL-2's call site and its one test are unchanged.
### Q7: saved projects and the goldens

**The owner's answer (25 Nov 2026, relayed by the coordinator): A.** The measure and its warning apply to every simulated project at once; Limit tool load is on for new operations and off for saved ones, so saved programs, the reference projects and every golden G-code file are unchanged. The options are kept as they were put.

- **A. The measure for every project; Limit tool load for new operations (recommended).** The measure and its warning change no program, so they apply at once to every project that is simulated: a saved project with a heavy cut gains a warning, which is the point of #844. Limit tool load follows decision 0545 D3: on for a new operation of a strategy that has it, off for an operation saved without it, so saved programs, the reference projects and every golden G-code file stay byte-identical.
- **B. Limit tool load on for every operation.** Saved programs change wherever the stock is deep; the goldens are re-blessed where they cut deep (none of the reference projects' finishes run first on a bar, so few or none would change, but each must be checked).
- **C. Off for every operation; the user turns it on.** No program changes anywhere; the relief is not designed in by default, against the owner's guiding point.

*If you answer as recommended:* no golden G-code changes in any of the three pull requests. Tests that list a reference project's messages gain the tool-load information line where they list Results information; that is the only test churn expected in TL-1.

## Terms

The words the program, the guide and PATH-QUALITY's PQ-2 use (Q6 A):

| Term | Meaning | Unit |
| --- | --- | --- |
| Engaged length | How much of the cutting edge is in the material, along the tool axis | mm |
| Width of cut | The mean width of material the tool removes across its travel (cut section ÷ engaged length) | mm |
| Cut section | The material removed per millimetre of travel, over a stretch of one tool diameter | mm² |
| Removal rate | Material removed ÷ the programmed time of the moves that remove it (the program's time estimate, machine feed limits included); where the feed is not limited, cut section × feed | mm³/min |
| Average removal rate | Over an operation, a setup or the job: material removed ÷ time spent cutting material (rapids and air moves left out) | mm³/min |
| Highest removal rate | The highest removal rate over any stretch of one tool diameter of travel | mm³/min |
| Limit | The largest cut section allowed before a warning (Q3), or before Limit tool load adds layers (Q4) | mm² |
| Depth per traverse | A ramp's or plunge's step down in one pass over the same place (PQ-2) | mm |
| Ramp angle | The ramp's slope along the tip's real path (PQ-2, decision 0543 D4) | degrees |

## Effort, risk and how the work would be split

| Pull request | What | Effort | Risk | Program and golden changes | Library API | Can go alone |
| --- | --- | --- | --- | --- | --- | --- |
| TL-1 | The measure in `openchuck-sim` (per-pose tally, stretches of one diameter, per-operation summary); the warning and the Results line in `openchuck-app`; the `simulate` line in `openchuck-cli`; the average and highest removal rate in the Simulate inspector and the job's summary line (Q2's addition); the guide's simulation and Messages pages; SIM-16 added to the requirements and the verification plan | 6 to 8 days | low to medium (the simulation's inner loop; budget: no more than 10 % added to the crankshaft finish's simulation, measured in the pull request) | none; warnings and information only | none in the library family (`openchuck-sim`, `openchuck-app` only) | yes; first |
| TL-1b | Largest cut section (Q3 C): the `CuttingData` field in `openchuck-types`, tool library files and project snapshots with the migration step, the tool library window's row, the nominal values in the built-in Makera Z1 files, the warning's rule 2 and the hint's source; the guide's tool library page | 3 to 4 days | low | none (the limit only warns) | **breaking**: a public field of `CuttingData`; workspace minor bump and changelog (decision 0048), version assigned by the coordinator | after TL-1, and after lane MOPUP-1's #864 fix; takes the next project schema number |
| TL-3 | "Add roughing before this operation" from the warning | 2 to 3 days | low | none (an edit the user makes) | none | after TL-1 |
| TL-2 | Limit tool load: the `StockModel` depth query (defaulted, implemented in `openchuck-sim`); layers where needed in helical, axial and indexed finishing, and new layers in simultaneous finishing; roughing's split; the form and the guide; OP-29 added | 13 to 19 days | medium (simultaneous finishing's layers are new; they follow SIMUL-EDGE in `simultaneous.rs`) | none for saved operations (Q7 A); new operations differ where the stock is deep | additive: a defaulted `StockModel` method and new parameter names in `openchuck-path`, as decision 0509 added its methods; no minor bump expected. If the build finds a breaking change is the better design, it bumps the workspace minor (decision 0048) and the coordinator assigns the version in merge order | after TL-1, and after SIMUL-EDGE for its simultaneous part |

Total at the recommended answers: about 24 to 34 working days, 5 to 7 weeks (TL-1 about a week and a half, TL-1b about four days, TL-3 about half, TL-2 about three to four). The first slice is TL-1 alone: no program changes, and on the crankshaft it turns a silent 185.7 mm² cut into a warning with its figures. (The figures in days are information only: under the owner's standing rule of 25 Nov 2026, effort is not a reason for or against any option in this record.)

Each pull request changes the user guide's text for what it adds, adds a *Development version* line to the release notes (no decision, open item or requirement numbers there), and, for TL-2, an entry to `crates/openchuck-path/CHANGELOG.md`.

Where the lanes meet: lane SIMUL-EDGE works in `simultaneous.rs` and `simultaneous/hidden.rs`, so TL-2's simultaneous layers wait for it; lane PATH-QUALITY's PQ-2 works in `assemble/entry.rs` and shares only the terms (Q6). TL-1 touches `openchuck-sim` (`dexel.rs`, `simulation.rs`), which no other lane in flight changes as far as the unmerged branches show on 25 Nov 2026.

**The owner's hand check.** Nothing needs it before TL-1 is built. After TL-1, an optional look in the program on the public crankshaft example would show the warning: open `testdata/examples/crankshaft-simultaneous`, add Simultaneous finishing with the ball and generate (the warning, with its figures); then add Rotary roughing with the flat end before it and generate again (no warning; the Results line shows the heaviest cut). The coordinator routes it to lane OWNERCHECKS-PACKS with that public project. Nothing is cut on a machine for this.

![Where tool load is measured and managed, and the order of the build](0698-staged-build.svg)

## Alternatives considered

The options not recommended under each question are the alternatives, with their reasons. Two more were set aside:

- **Warn on the engaged length alone** (for example, past one tool diameter), the measure #844 first named and PATH-QUALITY's Q5 B. Not taken: on the crankshaft it warns on the guide's own rough (24 moves) and finish after rough (22 moves), all slivers, and says nothing about a full-width slot at a shallow depth.
- **Constant-engagement (adaptive) roughing now** (OP-17, P2). It is the strategy-level answer for roughing, but a new strategy of its own; it needs this measure to be checked, so it comes after. Recorded under OI-2266.

## Consequences

- **Code** (after the answers): `openchuck-sim` (`dexel.rs`, `simulation.rs`) and `openchuck-app` (the pipeline's simulation step, Messages and Results, the export checks) for TL-1; `apps/openchuck-cli` (`simulate`); `openchuck-app` and the operation form for TL-3; `openchuck-path` (`finishing.rs`, `helical.rs`, `axial.rs`, `indexed.rs`, `simultaneous.rs`, `roughing.rs` and `rotary.rs`, the `StockModel` port) and `openchuck-sim` for TL-2. Tests named by requirement (SIM-16, OP-29, OP-11, NFR-06) on synthetic parts and the public crankshaft.
- **Documents:** `docs/requirements.md` and `docs/verification-plan.md` (SIM-16, OP-29, once agreed); `docs/ui-design/ui-specification.md` for the Results line, the warning's action (TL-3) and the Limit tool load setting (TL-2); the user guide's simulation, Messages, finishing and Entry pages. `docs/architecture.md` does not change.
- **Performance (NFR-04):** the measure runs inside the simulation's existing jobs on its worker pool, about 5 % of the simulation on the crankshaft; TL-2's stock reads run in generation, on the same pool, and are part of its effort estimate.
- **Determinism (NFR-06, GC-07):** the measure changes no G-code; its figures are reduced in a fixed order. TL-2's layers depend only on the stock and the settings.
- **NFR-12.** Nothing here says a cut or a program is safe. The warning says the cut is heavy and how to relieve it; no warning is not a statement that the load is acceptable; generated G-code remains the user's to verify before running it on a machine.

## As built (TL-1)

Built by lane TOOL-LOAD in pull request [#934](https://github.com/OpenChuckCAM/OpenChuckCAM/pull/934), merged to `main` as `f7085ea` (0.71.0), from head `3b07dff`. It closes OI-2263. Requirement SIM-16 (P1) is in `docs/requirements.md` with the owner's text and clause, with its row in `docs/verification-plan.md` and in slice 7 of the work breakdown's traceability table.

- **The measure** (`openchuck-sim`, `load.rs`, `dexel.rs`, `simulation.rs`). As the dexel simulation cuts each pose it tallies the volume removed and its lowest and highest point along the tool axis, reduced in row order, so the result does not depend on the thread count (NFR-06). Per move: volume, engaged length and the tip's travel. Per operation, over stretches of one tool diameter of travel that restart at each rapid: the cut section, the engaged length and the removal rate; the average is over the cutting time (fed moves that remove material). Replays for the viewport do not measure.
- **The limit and the warning** (`openchuck-app`, `tool_load.rs`). The limit is the operation's own Largest cut section where set (stored in the operation's parameter map, owned by the application and removed before the parameters reach a strategy), else twice a full-width slot at the stepdown of the tool's cutting data for the stock material, else the diameter squared (Q3 until TL-1b). A Tool load warning names the operation and tool, the heaviest cut, its move, the flute in the material and the remedies, and links the setting; it needs no acknowledging and ends with the reminder to verify the program (NFR-12). Radial drilling is measured but not warned. One information line per operation and one for the job; a note when the project skips the stock simulation.
- **Where it shows.** The REMOVAL RATE, MM³/MIN block in the Simulate Results inspector (Average, Highest, Load and This setup, with focusable figures and tooltips; `docs/ui-design/ui-specification.md` 11.5), a Largest cut section field at the end of Tool and feeds, and a tool-load line per operation in `openchuck-cli simulate`. The focus router now passes over a side panel's splitter, which an overflowing inspector had made a Tab stop (UI-14).
- **Different from this record.** "Go to" on Highest and Load (Q2) is not built: the tooltips name the move instead; it is issue #935, planned with TL-3. The tool library field and the nominal values of Q3 are TL-1b (OI-2268). No project schema, toolpath, G-code or library-family change.
- **Measured on the public crankshaft** (the guide's setup): the finish run alone is warned, 4,292 stretches past 6.35 mm², the heaviest 166.96 mm² with 21.5 of the 22 mm flute in the material; the guide's rough then finish is not warned (heaviest 5.02 and 1.37 mm²). The measure costs about 1 % of the simulation (20.96 s against 20.8 s). The prototype's 185.7 mm² of phase 1 used a different stretch; the pattern is the same.
- **Review findings left for later:** three Minor findings of the automated review, in sev3 issue [#960](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/960): the window maximum of the engaged length by a monotonic deque (performance), the cut section's wording in the messages ("mm² per millimetre of travel" for an area), and a drilling row coloured as a warning in the inspector.

## Verification (TL-1)

- **Tests, by name:** `openchuck-sim`: `req_sim_16_a_slot_gives_its_cut_section_engaged_length_and_rate` (an analytic slot: exactly 12 mm², 2 mm engaged, 7,200 mm³/min), `req_sim_16_req_nfr_06_the_tool_load_does_not_depend_on_the_thread_count` (1 and 4 threads identical) and the `load` unit tests. `openchuck-app`: the `tool_load` unit tests (warning text, singular count, the information line, the average without a stretch, the job total, drilling), and `flute_check::req_sim_16_req_nfr_12_finishing_the_crankshaft_blank_is_warned_of_its_tool_load`, `flute_check::req_sim_16_roughing_first_leaves_the_finish_within_its_tool_load` and `flute_check::req_sim_16_the_operations_own_largest_cut_section_sets_the_limit`. `openchuck-ui`: the Simulate results inspector at 1920 × 1080 shows the block, and `req_sim_16_the_setup_total_counts_stretches_against_each_operations_limit`.
- **Results:** on the merge with `main` `04e92e5`, `cargo nextest run` of `openchuck-sim`, `-app`, `-cli` and `-ui`: 1,948 passed, 3 skipped; after the review fixes, their tests and the CLI tests 82 of 82. `cargo fmt`, `cargo clippy --workspace --all-targets`, `cargo xtask records`, `trace`, `deps`, `licences` and `changelog check-pr` passed. CI on `3b07dff` passed (Ubuntu and Windows test shares, LinuxCNC simulator gate, each library alone, fast checks with semver, UI smoke, CLA).
- **Environment:** a Linux cloud container, 4 cores; the public `testdata/stl/crankshaft.stl` only, no owner project.
- **Not verified:** coverage was checked locally only on `openchuck-sim`'s new tests (`load.rs` 100 %); `openchuck-app` and `openchuck-ui` are left to the nightly run. Nothing was cut or air-cut; the limit's values are not confirmed for the Makera Z1 (OI-2269).

## As built (TL-3 and #935)

Built by lane TOOL-LOAD on branch `claude/lane-tool-load-tl3` (pull request to come), from `main` `f906fa5`. It closes OI-2264 and issue #935.

- **Add roughing before this operation** (Q4, B). It is a second link on an operation's Tool load warning in Messages. It is offered only where all of these hold:
  - the operation's strategy is warned;
  - it is not rotary roughing itself, whose remedy is a smaller Stepdown;
  - it is the first enabled operation in its setup;
  - the project has a flat end with cutting data for the operation's material (the operation's own tool first, then the first in the project's order).

  Not offering it to rotary roughing was the lane's reading. The owner accepted it as built on 28 Nov 2026 (A), relayed by the coordinator (decision 0049).

  Taking it adds, as one undoable step (UI-08), a rotary roughing operation named "Roughing for <name>" in the same setup, just before the operation, with that tool and the operation's material. The operation is selected. Its Stepdown and Stepover come from the tool's cutting data, as for any new roughing. Asked for anywhere else, the action is refused with the reason (NFR-07).
- **Stock to leave.** It is the default of decision 0205 (a tenth of the diameter), raised to the operation's own Stock to leave where that is larger, so the roughing never cuts below the operation's target. This was the lane's reading of "leaving the finish's own allowance". The owner accepted it as built on 28 Nov 2026 (A), relayed by the coordinator (decision 0049).
- **Go to** (Q2, #935). An operation's Highest and Load figures in the removal-rate block can be chosen, by mouse or Enter, and move playback to the start of their stretch, paused. Their tooltip says so. They stay figures rather than separate links, so the block keeps its width at 280 pixels. This setup's figures and an operation with no stretch offer none.
- **Two Minor review findings of #934** (issue #960, items 2 and 3).
  - The warning and information line now give the cut section as an area ("a cut section (the material removed per millimetre of travel) above 12.70 mm²").
  - A radial drilling row counts no stretch past its limit, so its Load figure is not in the warning colour and its tooltip names no warning.
  - Item 1, the window maximum, is for TL-2a.
- No library-family change, no project schema change, and no toolpath or G-code change. `openchuck-app` gains `Application::add_roughing_before`, `tool_load::roughing_tool`, `MessageAction::AddRoughingBefore` and `OperationSimulation::id`.

Accepted by the project owner on 29 Nov 2026 (relayed by the coordinator, decision 0049).

## Verification (TL-3 and #935)

- **Tests, by name:**
  - `openchuck-app`:
    - `flute_check::req_sim_16_req_ui_08_the_tool_load_warning_offers_roughing_first_and_undo_restores_it`: the link is offered; taking it adds rotary roughing before the finish with its tool; the finish is not warned after it; undo restores the project exactly.
    - `flute_check::req_sim_16_roughing_first_is_offered_only_to_the_first_operation_in_its_setup`: a warned second operation and a warned roughing are offered nothing, and refused.
    - `flute_check::req_sim_16_req_nfr_07_no_roughing_is_offered_without_a_flat_end_for_the_material`.
    - The `tool_load` unit tests, with the new wording.
  - `openchuck-ui`:
    - `shell::simulate_tests::req_sim_16_go_to_on_load_and_highest_moves_playback_to_the_start_of_the_stretch`, at 1920 × 1080. It fails with the shell's wiring removed.
    - `shell::simulate_tests::req_sim_16_req_nfr_07_add_roughing_with_no_flat_end_says_why`.
    - `results_panel::tests::req_sim_16_a_drilling_row_past_its_limit_is_not_shown_as_a_warning`.
- **Results:** see the pull request. Each new test was timed with `cargo nextest`, uninstrumented: the three crankshaft tests take 2.5 to 33 s and the UI tests under 2 s.
- **Not verified:** nothing was cut or air-cut; only the public crankshaft STL and the synthetic cube were used.

## As built (TL-2a)

Built by lane TOOL-LOAD on branch `claude/lane-tool-load-tl2a` (pull request to come), from `main` `f62e8f2` (0.86.0). It builds OP-29 in rotary roughing and helical, axial and indexed finishing; simultaneous finishing is TL-2b, built after it (*As built (TL-2b)*). OP-29 (P1) is in `docs/requirements.md` with the owner's text, with its row in `docs/verification-plan.md` and in slice 12 of the work breakdown's traceability table.

- **The stock query** (Q4, option C). `DexelStock` answers `StockModel::top_over_disc`: the highest simulated material over the tool's disc along the tool axis, never below it and within a cell. Limit tool load reads its depths from it on the stock earlier operations left, and from the analytic stock otherwise. The flute check reads it too, so it is exact on carried stock: its warning says "stands up to" with the measured depth. The user guide's worked example *The flute-length warning* was recaptured with `capture_example.py flutes` on this branch's release build, and its click positions changed for the inspector's rows (OI-2267, closed).
- **The setting.** `limit_tool_load` (Limit tool load, off by default) is in the schemas of helical, axial and indexed finishing and rotary roughing. `tool_load_limit` is the limit each layer is held to. The application fills it from the operation's tool-load limit (its Largest cut section, else the tool's, as TL-1 measures against), and the form shows no second field for it. With Limit tool load on, Finishing layers and its Finish allowance leave the finishing strategies' form and schema, as the owner answered (A). Off, every path is unchanged (tested).
- **Rules 1 to 3.** Stations a tenth of a diameter apart along each pass, with the depth of the stock over the tool's disc. The width a pass cuts is its distance to the operation's earlier cut beside it: the middle of those distances over a run (its stepover), or the whole diameter where nothing of the operation has cut within three quarters of a diameter (a first pass). Zones use the 80 % hysteresis, are merged under two diameters and are left and warned under three diameters, as written. The thresholds are fixed and are in the user guide.
- **Rule 1 on a turning pass: the lane's reading, accepted by the owner on 3 Dec 2026 (Q-TL2A-1, A), relayed by the coordinator (decision 0049).** On a pass that turns about the rotary axis, the material higher up the tool sweeps further than the tip, so a cut `d` deep removes `w (d + t d² / 2r)` per millimetre of the tip's travel. Here `w` is the width, `r` the tip's distance from the axis and `t` the share of the motion that turns. The allowed depth is the `d` at which that equals the limit, which is the cut section the simulation measures. A pass along X (`t` = 0) keeps the record's limit over width.
  - **Reversed by the project owner on 4 Dec 2026 (Q-TL2A-TURN, A), relayed by the coordinator (decision 0049).** The correction matched the measure of the tip's travel. Since TL-1c, SIM-16 measures the cut along the middle of the cutting edge in the material, so a cut's section is `w d` on any pass. Rule 1 is again the limit over the width on every pass, and the turning term is removed from `load_relief`. On the crankshaft blank (helical finishing, the `flute_check` case, under TL-1c's measure), with Limit tool load on, 628 stretches stay past the limit either way, but the relieved path has 18,954 stretches instead of 39,562: about half the layers near the axis, for the same load. Off, 943 of 3,866 are past it. The heaviest, 78.46 mm², is a short stretch that rule 3 leaves and warns of, in both. Rotary roughing's warning gives the allowed depth as the limit over the diameter (0.472 mm at 1.5 mm² with a 3.175 mm tool, against 0.464 mm with the correction).
- **Rule 4.** A station joins the relief where relieved stations of other passes lie on both sides of it within a stepover and a half (a pass inside a run of relieved passes). A zone is widened along its pass over the stations next to it that have a neighbour's relieved station within that reach. A turn of the same spiral more than two diameters back counts as a neighbour. A zone that rule 4 brings in takes at least two layers, so its edges line up.
- **Rules 5 to 8.** Over each zone, finishing cuts `n − 1` layers in equal shares of the zone's deepest stock above the pass, then the pass itself. `n` is the deepest over the least allowed depth in the zone, rounded up, and never more than the flutes allow. The layers go back and forth over the zone and one diameter beyond it, as one pass with no retract. Each traverse steps down to the next layer at no more than the Ramp angle, over as many traverses as that takes. The pass itself follows, linked as the strategy links its passes. Feeds do not change. A zone's layers are cut just before their pass.
- **Rotary roughing** (Q4, option C). Each pass's depth is read from the stock as it is when the pass starts. Neighbours are passes within half the Stepdown of the same distance from the axis, so the layer above is not taken for a neighbour. A pass's zones are cut in two layers of half their depth, then the pass. The first of them takes the pass's stock, its link and its place at the start of the layer. Where half is still past the limit (a first pass that slots, for example), a warning names the worst place.
- **Messages.** A note gives the stretches and layers cut first. A Tool load warning names the heavy stretches shorter than three diameters that were left, with the deepest place and depth. The TL-1 warning's advice now says to turn on Limit tool load instead of Finishing layers.
- **Issue #960, item 1.** The engaged-length maximum of a stretch is kept in a monotonic deque (`openchuck-sim`), with the same results.
- **No breaking change.** `openchuck-path` gains the `load_relief` module, `params::Unit::SquareMillimetres` (the enum is non-exhaustive) and `topic::TOOL_LOAD`, and there is no version bump. There is no project schema change. G-code changes only for operations that turn Limit tool load on.

- **Review of #1136 (CodeRabbit, 4 Dec 2026).** All ten findings were confirmed and fixed with tests:
  - Zones are found over the whole pass and then split by the width the pass cuts, only where each part is at least three diameters long. Before, a heavy stretch was cut short where it changed from a first cut to a cut beside an earlier one.
  - A stock with no disc query (rotary roughing's carried stock) is read by rays across the tool's disc, not down its centre alone.
  - On a closed pass (a ring), the layers end where the pass starts, and the pass is linked low there, so no retract is added inside the zone (rule 7).
  - The relief is held to the operation's **Most points for layers** (`relief_points`; 4,000,000 by default, a whole number from 100,000 to 50,000,000, shown with Limit tool load on, with no unlimited value) and refused past it, naming the setting (NFR-07). The owner asked for the bound to be a user setting (4 Dec 2026, relayed by the coordinator). An operation without the value, as saved before the setting, takes the default, so its program is unchanged. The estimate checked before making the layers counts each layer's ramp and its traverse at height, and the relief stops when the job is cancelled, inside a long pass too.
  - Face free ends' and Finish to a point's turns, which step down by the Stepdown, are warned of where they pass the limit with the whole tool cutting (OP-29: the operation says where it cannot keep within the limit).
  - Roughing compares each station's half with its own allowance, and its note does not claim the limit was kept where it was not.
  - The flute warning does not suggest Finishing layers while Limit tool load hides it.
  - The disc query has analytic tests of a cell grazed off its centre and a cell more than one away.
  - Three points from the review's summary were fixed too: the disc query allows for an axis that is all but along the columns drifting sideways over the stock's height; `StockModel::top_over_disc` says a cell model may answer up to one cell above the material and never below it; and rule 4's test checks that the smoothed zones cover the passes with no gaps.
  - CodeRabbit's follow-ups were fixed in the same push: the warning of unrelieved turns names each end it is at, and the disc query's brute-force reference reads each cell's whole footprint, with a test that a taller cell the disc does not reach is not read.

### The public crankshaft, finish alone (the Load criterion: not met as written; the owner ruled B, TL-1c)

This is the setup of `flute_check`: a 35 × 35 mm box blank, a 3.175 mm flat end with 25 mm of flute, and helical finishing at a 1 mm stepover with tolerance 0.1, simulated at 1 mm cells against 12.70 mm².

- With Limit tool load off, the simulation finds 929 stretches past the limit. With it on, it finds 494.
- With it on, every stretch past the limit with the tip more than 4 mm from the rotary axis is gone, except 26 at about 13.5 mm from it, at 12.9 to 13.9 mm². Those 26 lie outside the zones the relief found: the stock is read to within a cell.
- All the others have the tip within 4 mm of the axis. There the section per millimetre of the tip's travel grows without bound, because the tip hardly moves while the flutes sweep. No number of layers can meet the measure there.
- The heaviest stretch, 242.93 mm² at X 0.64, is in the short helical pieces at the narrow end. Rule 3 leaves them, and they are warned.

The lane's recommendation was (a) (Q-TL2A-2): for TL-2a, near-axis stretches are left and warned as rule 3's are, and the criterion is read outside the near-axis region and within a cell. OI-2332 held (b): measuring SIM-16's section near the axis differently, over the engaged flute's mean radius instead of the tip's travel. The owner ruled B on 3 Dec 2026 (relayed): TL-1c.

Accepted by the project owner on 3 Dec 2026 (relayed by the coordinator, decision 0049), with Q-TL2A-1 answered A. On Q-TL2A-2 the owner ruled B: SIM-16's section is to be measured at the engaged flute's mid-height, built as TL-1c in its own pull request.

## Verification (TL-2a)

- **Tests, by name:**
  - `openchuck-path`, in `tests/load_relief.rs`:
    - `req_op_29_off_the_path_is_as_before` and `req_op_29_rotary_roughing_off_is_as_before`: identical paths with it off.
    - `req_op_29_deep_stock_is_cut_in_equal_layers_then_the_final_pass`.
    - `req_op_29_within_the_limit_nothing_changes`.
    - `req_op_29_limit_tool_load_decides_the_layers_over_finishing_layers`: the owner's answer A.
    - `req_op_29_req_nfr_07_on_without_a_limit_is_refused`.
    - `req_op_29_req_nfr_06_relief_is_identical_at_1_2_and_n_threads`.
    - `req_op_29_layers_step_down_by_a_ramp_no_steeper_than_the_ramp_angle`: 3° and 10°, within the path's tolerance.
    - `req_op_29_a_narrow_rib_across_the_passes_is_warned_and_not_pecked`: axial and indexed.
    - `req_op_29_a_rib_along_a_spiral_is_relieved`.
    - `req_op_29_a_pass_between_relieved_passes_is_relieved_too`: rule 4. It failed before rule 4 was built.
    - `req_op_29_rotary_roughing_cuts_a_heavy_zone_in_two_half_layers`.
    - `req_op_29_req_nfr_12_rotary_roughing_says_where_half_a_layer_is_still_too_deep`.
  - `openchuck-path`, the unit tests of `load_relief`: the zone rules on their own.
  - `openchuck-sim`: `req_sim_16_the_top_over_a_disc_of_a_box_is_its_top`, `req_sim_16_req_tl_04_the_top_over_a_disc_is_within_a_cell_and_never_below` (against a brute-force reading), `req_sim_16_req_nfr_07_the_top_over_a_disc_of_nonsense_is_none` and `req_sim_16_the_engaged_length_of_a_stretch_is_its_longest_move` (the deque against a scan).
  - `openchuck-app`: `flute_check::req_op_29_the_limit_is_the_operations_tool_load_limit_and_not_a_field`, `flute_check::req_op_29_req_sim_16_limit_tool_load_relieves_the_finish_on_the_blank` (fewer than two thirds of the stretches past the limit, the short ones warned), and `flute_check::req_tl_04_req_nfr_12_a_finish_past_the_flutes_after_roughing_is_made_with_a_warning`, now exact on carried stock.
- **Results:** see the pull request. Each new test was timed with `cargo nextest`, uninstrumented: the path tests take 0.1 to 6 s and the crankshaft tests about 2 s.
- **The flute check's time with the exact query (OI-2025), measured on 3 Dec 2026** at `95f67fc` in a Linux cloud container (4 cores), release build, uninstrumented, 5 runs each, medians. A throwaway example, not committed, ran the public crankshaft in the 35 × 35 mm box: rotary roughing (Stock to leave 0.3, Stepdown 4, Stepover 2.5), simulated at 0.1 mm cells, then simultaneous finishing (Stepover 2.5, tolerance 0.1) on the stock the roughing left, with a 3.175 mm flat end. It timed the program's own "flute check" stage with the exact query and with the old bound (the same stock without it).
  - 25 mm of flute: 21.6 ms against 21.9 ms. The bound already clears the flutes, so the exact query is not asked.
  - 12 mm of flute: 387 ms against 95 ms, and the finish's whole generation 642 ms against 348 ms. The warning gives 20.123 mm measured against a bound of 21.143 mm.
  - 8 mm of flute: 412 ms against 94 ms, and the generation 661 ms against 344 ms.

  Where the exact query is needed it is about four times slower than the bound: about 0.3 s more on this finish, about 1 to 2 % of the whole job with its simulation. The exact query runs only where the quick bound is past the flute length. The project owner accepted the cost on 3 Dec 2026 (Q-OI2025-PERF, A), relayed by the coordinator (decision 0049), and OI-2025 is closed; revisit only if a real case is slow. Ways to make it faster if needed: measure exactly only where the quick bound fails; stop once the depth found is past the flutes; keep the highest point per column strip.
- **Not verified:**
  - the Load criterion on the crankshaft, which is pending the owner (above);
  - the short-block criterion against the Z1's 7 ms and 32 blocks;
  - the smoothness criterion's turn and reversal counts, which are not measured by a test;
  - simultaneous finishing (TL-2b).

  Nothing was cut or air-cut. Only the public crankshaft STL and synthetic parts were used.

## As built (TL-2b)

Built by lane TOOL-LOAD on branch `claude/simultaneous-finishing-1k3gm0`, from `main` `26cffad` (0.90.0), after lane SE-PERF's work merged (#1066, #1134), which lifted the hold.

- **The setting.** Simultaneous finishing's schema has `limit_tool_load`, `tool_load_limit` and `relief_points` as the other finishing strategies have them (`load_relief::specs` and `schema_for`); the application fills the limit from the operation's tool-load limit as before. Simultaneous finishing has no Finishing layers, so nothing is hidden beside it. Off, every path is unchanged (tested).
- **The relief.** The finish's passes, hidden-surface passes included, go through `load_relief::relieve` at the end of generation, after links are marked and before the flute check. The stations, rules 1 to 8, the Ramp angle, Most points for layers and the warnings are as in TL-2a. The layers are offset along each point's own tool axis (`tool_axis(a)`), so on a leaned tool they stand above the pass along that axis. The depth is read over the tool's disc along that axis. Its note and warnings join the operation's.
- **With the Thorough gouge check on, no layers are made** (CodeRabbit on #1169; the maintainer's ruling). Every cutting move the check keeps is proven clear within the tolerance; layers raised along the tool axis would be moves it never proved. The operation is made without layers and a Tool load warning says why and names the setting. With the check off, the layers are made. *Replaced by [decision 0755](0755-limit-tool-load-on-in-new-operations-and-proven-layers.md) (proposed, 8 Dec 2026): the layers are made and each of their moves is proven by the check; a move it cannot prove is left out and warned of. The same record writes Limit tool load on into new operations, as Q7 A says, which had not been built.*
- **Stations on a turning move** are blended in the machine's axes, as the move is cut, not along the chord in the part (CodeRabbit on #1169): on a 100 mm radius a 5° chord's middle is 0.095 mm inside the surface. A move with A fixed is unchanged; for the other strategies, the stations of a move that turns now lie on the surface.
- **No breaking change, no schema change.** A saved operation without the setting keeps its program.

## Verification (TL-2b)

- **Tests, by name:** simultaneous finishing joins the strategies of `load_relief.rs`: `req_op_29_off_the_path_is_as_before`, `..._deep_stock_is_cut_in_equal_layers_then_the_final_pass`, `..._within_the_limit_nothing_changes`, `..._req_nfr_07_on_without_a_limit_is_refused`, `..._req_nfr_06_relief_is_identical_at_1_2_and_n_threads`, `..._layers_step_down_by_a_ramp_no_steeper_than_the_ramp_angle`; and `req_op_29_simultaneous_finishing_offers_the_limit_only_with_it_on`, `req_op_29_req_op_26_simultaneous_layers_are_not_made_where_the_thorough_check_proves_the_moves`, and the unit test `req_op_29_a_point_between_the_ends_of_a_turning_move_stays_on_the_surface`.
- **Not verified:** a leaned tool's layers against the gouge, shank and holder checks beyond what generation already runs on the finished path; the Load criterion on the public crankshaft with simultaneous finishing; nothing was cut.

## As built (TL-1c)

Built by lane TOOL-LOAD on branch `claude/lane-tool-load-tl1c` (pull request to come), from `main` `f62e8f2`, after the owner's ruling B on Q-TL2A-2 (3 Dec 2026, relayed by the coordinator, decision 0049): SIM-16's cut section is measured along the travel of the engaged flute's middle, not the tool tip's.

- **Why.** The cut section was the volume removed over a stretch divided by how far the tool's tip travelled through the part. On a pass that turns the part, material higher up the flute sweeps further than the tip. A cut `d` deep and `w` wide, with the tip `r` from the rotary axis, measured `w (d + d² / 2r)` per millimetre of the tip's travel, which grows without bound as `r` goes to 0. On the crankshaft blank at X 0.64 (tip about 2 mm from the axis, 24.94 mm of flute in the material) it read 242.93 mm² for a cut whose cross-section is about 34 mm².
- **The measure** (`openchuck-sim`). Each move also records `MoveLoad::swept`: summed pose to pose, how far the point on the tool axis halfway up what that pose removed travelled (the tip where it removed nothing). The stretches, at least one tool diameter of that travel, and their cut sections are taken along it. On a pass along X it equals the tip's travel, so the slot cases are unchanged. The removal rate (volume over time), the engaged length and the volume are unchanged.
- **Wording.** The Tool load warning, the Results tooltip and the guide say "the material removed per millimetre the cutting edge in the material travels". The guide's definition says the travel is measured halfway up the cutting edge in the material.
- **Not changed.** There is no library-family change (`openchuck-sim` and `openchuck-app` only), no project schema, and no toolpath or G-code. Results stay deterministic: each pose's contribution is added in pose order. Figures past the limit change wherever A turns: fewer and smaller near the axis.
- **Requirement wording, accepted by the project owner on 4 Dec 2026 (Q-SIM16-WORDING, A), relayed by the coordinator (decision 0049).** SIM-16's clause "the material removed per millimetre of travel (the cut section)" now reads, in `docs/requirements.md`:

  > the material removed per millimetre travelled by the middle of the cutting edge in the material (the cut section; where the part turns, it is the cut's cross-section however near the rotary axis the tool's tip is)

  The verification-plan row of SIM-16 adds: "a groove turned with the tool's tip near the rotary axis measures its width times its depth within a tenth of it."

  The owner approved the six wording changes as sent: the Tool load warning, the Results tooltip, the guide's Cut section definition and its Messages example, the SIM-16 clause and the verification-plan row.
- **Follow-up, planned:** TL-2a's turning correction to rule 1 (the owner's answer A to Q-TL2A-1) matched the tip-travel measure. Under this measure a cut's section is about `w d` on any pass, so the allowed depth goes back to the record's limit over width. A small follow-up pull request after both merge removes `allowed_depth`'s turning term, re-runs the crankshaft relief against this measure, and records the figures in *As built (TL-2a)*.

## Verification (TL-1c)

- **Tests, by name:**
  - `openchuck-sim`: `req_sim_16_a_groove_turned_near_the_axis_measures_its_width_times_depth`. A 3 mm flat end with its tip 2 mm from the axis turns a groove 10 mm deep in a 24 mm bar: 30.03 mm² per millimetre swept (width × depth = 30), against 105.0 per millimetre of the tip. It failed before the change (128 mm² for the heaviest stretch).
  - The existing `req_sim_16_*` tests in `openchuck-sim`, the TL-1 and TL-3 tests in `openchuck-app` (`flute_check`) and the UI's removal-rate tests pass unchanged, apart from the warning's new wording.
- **Results:** `cargo nextest run` of `openchuck-sim`, `-app`, `-ui` and `-cli`: 2,252 passed, 3 skipped (before the wording change; see the pull request for the final run).
- **The crankshaft blank** (the `flute_check` setup: a 35 × 35 mm box, a 3.175 mm flat end with 25 mm of flute, simultaneous finishing, 12.70 mm²): 892 stretches past the limit, the heaviest 92.81 mm² at X 1.039, where the finish's first turn slots into the blank's end.
- **Not verified:** nothing was cut. Only the public crankshaft STL and synthetic cases were used.

## Open items

Added:

- **OI-2262:** the owner's answers to Q1 to Q7 and acceptance of this record. Closed: all answered and the record accepted on 25 Nov 2026, relayed (decision 0049).
- **OI-2263:** build TL-1: the tool-load measure in the simulation, its warning and Results line, and the average and highest removal rate in the Simulate inspector (SIM-16). Closed: built in pull request #934 (main `f7085ea`, 0.71.0); see *As built (TL-1)*.
- **OI-2264:** build TL-3: "Add roughing before this operation" from the tool-load warning. Closed: built with #935; see *As built (TL-3 and #935)*.
- **OI-2265:** build TL-2: Limit tool load in rotary roughing and helical, axial, indexed and simultaneous finishing (OP-29), meeting Q4's smoothness rules and criteria (zones, hysteresis, a minimum extent, blended layers, no retracts inside a zone, short blocks not increased), after lane SIMUL-EDGE; and whether swarf, face flow, pencil, rest and edge following should relieve the load themselves later.
- **OI-2266:** later uses of the measure, not proposed now: feed adjusted by engagement (SIM-10, P3; SUG-09), the path coloured by load in the viewport, and constant-engagement roughing (OP-17, P2).
- **OI-2268:** build TL-1b: Largest cut section in the tool library (Q3 C), with the nominal values, the migration and the library-family minor bump, after lane MOPUP-1's #864 fix.
- **OI-2269:** the nominal Largest cut section values of Q3 are conservative defaults from public rules of thumb, not confirmed for the Makera Z1: the owner confirms or replaces them (for example from cuts on the reference machine), and decides whether the floor at the maker's slot stays.
- **OI-2270 (issue #931, milestone 2027.1):** a machine-level limit on the removal rate (mm³/min) against the spindle's power, per stock material, in the machine profile, with a warning past it; suggested by the owner-supplied Z1 aluminium figures (150 W spindle, about 2 cm³/min claimed in aluminium; secondary, not confirmed). After TL-1's removal-rate statistic and TL-1b; about 4 to 5 days and a machine schema number.
- **OI-2267:** the flute check reads the exact depth of the simulated stock once TL-2's `StockModel` query exists, narrowing the bound of OI-2025 (issue #540). Closed in TL-2a: see *As built (TL-2a)*.
- **OI-2332:** SIM-16's cut section near the rotary axis: per millimetre of the tip's travel it grows without bound where the tip passes close to the axis while the flutes sweep, so neither Limit tool load nor any layer count can keep within it there (TL-2a, *The public crankshaft, finish alone*). Whether to measure it there over the engaged flute's mean radius, or otherwise, is the owner's (Q-TL2A-2).

Updated in place: OI-1373 (material-engagement limits off the centreline): this record proposes the measure (Q2), the limit (Q3) and the relief (Q4); it stays open until TL-2 is built.

## Verification (phase 1)

- **What was checked, and how:** on `main` `aadf3cc` (0.63.0), in a Linux cloud container (4 cores, nothing else running during the timed runs), with a release build of `openchuck-cli`. Two projects were built with the command line from the public STL crankshaft (`testdata/stl/crankshaft.stl`) with the setup of `testdata/examples/crankshaft-simultaneous` (38 mm hardwood bar, held 6 mm, the Makera Z1 library's tools 104 and 204): the finish alone (simultaneous finishing, defaults) and rough (rotary roughing, Stepdown 1 mm) then finish. Each was regenerated with the Makera Z1 post and simulated at 0.1 mm cells. A throwaway change to `openchuck-sim` (kept as a patch in the archive; applied, built, run and reverted; never on a branch) wrote, per move, the volume removed, the highest and lowest removed point along the tool axis and the tip's travel; the cut section was taken over sliding stretches of one tool diameter of travel. The run with and without the change was timed.
- **Results:** the tables in *Context* and Q3. Raw notes with every command, setting and time: [docs/archive/0698-managing-tool-load](../archive/0698-managing-tool-load/README.md).
- **Not verified:** the STEP example itself (no STEP reader in the container; lane PATH-QUALITY's estimate on it agrees on the largest engaged length); the width of cut as a separate measurement; other parts and strategies; the cost of TL-2's stock reads; nothing was cut or air-cut; no owner project was used.
