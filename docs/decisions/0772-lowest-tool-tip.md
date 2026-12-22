# 0772: Lowest tool tip: a limit in machine Z from the rotary axis, for every strategy (OP-30; issue #1309)

- **Status:** Accepted by the project owner on 2026-12-22 (answer to Q-149), relayed by the coordinator (decision 0049). Originally: proposed on 20 Dec 2026, for issue #1309. The project owner chose the requirement and its measure (a new OP-30, the tip's machine Z from the rotary axis) and the default (off, with the warning suggesting a value) on 20 Dec 2026, relayed, and asked for an assessment of whether the setting should cover more strategies or be a machine setting. The scope below is that assessment's conclusion, for the owner to accept with the record. On 21 Dec 2026 (relayed) the owner did not accept the first version, which only lifted the tool and reported what that left, and asked for the surface to be kept in the same pass where it can be: item 4 is that design, with what it cannot keep.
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

![A tapered tool resting on the hub beside the fin, its tip far below the axis; the same tool lifted only, clear of the point it cut; and lifted and slid along its flank, still on that point](0772-lowest-tool-tip.svg)

### Which strategies do it

Every strategy on the same part, same tool, defaults (the probe was temporary and is not kept; its results):

| Strategy | Mesh lowest tip Z | STEP lowest tip Z |
| --- | --- | --- |
| Simultaneous finishing | −29.7 | −35.2 |
| Indexed finishing | −26.2 | −25.1 |
| Helical, axial finishing, rest machining | 0.0 | −3.6 |
| Rotary roughing | 0.0 | 0.0 |
| Pencil clean-up | +6.8 | +6.9 |

Facing (it works on the stock's outside) was not run. Swarf and face flow, which need chosen faces, were run with the limit off and on (Verification, *Swarf and face flow*).

## Decision

1. **OP-30, measured in machine Z from the rotary axis** (the owner's answer). The setting is the lowest point the tool tip may reach, in millimetres in machine Z from the rotary axis, negative below it. It reads the same at every A. Round stock's top is at its radius at every A, so one value is the clearance between the stock and whatever is a fixed distance up the tool (the collet). A depth below the stock surface would change meaning with A on box stock and as earlier operations remove material.

2. **For every strategy, as a common parameter.** Indexed finishing goes as deep as simultaneous finishing on the test part, so the limit is not for simultaneous finishing alone. Every strategy gives its passes to one shared step before they are assembled (`generate_unsettled` in `crates/openchuck-path/src/strategy.rs`, after the keep-out check), so the limit is applied there once, with one implementation, one set of tests and one warning. The two settings are among the common parameters (`params::common_parameters`), so every strategy's schema has them:
   - **Limit tip depth** (`limit_tip_z`, a flag, off by default);
   - **Lowest tip Z** (`lowest_tip_z`, mm, any value, 0 by default: the axis's height).

   They are shown in the inspector's Advanced section.

3. **Not a machine setting.** The safe depth depends on the tool's stick-out and holder and on the stock's radius, which change with every tool and job; one value per machine would be too strict for a short tool and too loose for a long one. The machine profile already holds what the machine itself limits (its Z travel, and the advisory `min_clearance_radius` and `spindle_to_axis`). The full answer is the holder collision check of TL-08 and COL-02 (#713), when holder shapes exist.

4. **What the limit does: keep the surface where the flank cuts, lift otherwise** (the owner's answer of 21 Dec 2026). With Limit tip depth on, each cut point of the strategy's passes whose tip is below the Lowest tip Z is raised along the tool axis to it, by its *lift*. Entries, links and feeds are then made by assembly from the moved points as from any others. Off, the passes are untouched, so an operation saved before the setting existed, which has neither value, keeps its program byte for byte (GC-07).

   **Kept: the tool slides along its flank.** A point's contact (the place on the part the tool touches) is at a height *h* above the tip and a distance *ρ* from the tool axis. Where that is on a straight piece of the tool's profile, within the tolerance, the piece's line is a generator of the tool's surface: the taper of a tapered ball or tapered flat tool, or the side of a cylindrical one. Moving the tool along that line keeps the line where it is, so the contact stays on the tool with the same normal, and the same surface point is cut. Moving up by the lift along the axis, the tool moves across the axis, towards the contact, by the lift times the piece's slope (its widening per millimetre of height: tan 4° = 0.07 for the test tool, 0 for a straight side). The tip stays at the Lowest tip Z, because the move across is square to machine Z. On the test part a lift of 22 mm moves the tool 1.54 mm across (the diagram).

   The point is kept only where:
   - after the slide, the contact is still on the same straight piece. A lift that would carry it below the piece's lower end, onto the ball or the corner radius, cannot keep it.
   - the moved tool is clear of the part. It is checked as the strategies place their points: dropped along its own axis from the spindle side onto the whole part in its column, it first touches with its tip no higher than where it is, within the operation's tolerance.
   - the moved tool is also clear of what else the operation protects: the faces next to the selection and the avoid, check and watched sets (which the strategies measured before the slide), and it leaves the allowance, so a slide that would cut into it lifts the point instead. The part is checked as the strategies place their points: with no leave zones, the tool grown by the operation's stock to leave is dropped on the whole part; with leave zones (stock to leave per selection), each zone's surface is met by the tool grown by that zone's amount and the highest counts, so no zone's amount stands for another's. The other protected faces are met by the tool grown by the operation's amount. A tool that cannot be grown is never slid. A slid tool is allowed to cut as much as the strategy's own tool did, up to ten tolerances along the axis, because a steep wall (a 6 degree draft) turns a tolerance across it into up to ten times that along the axis and the strategy's own poses sit that far in it.
   - the slid tip, and every move to and from it, stays out of the held regions (the setup's keep-out along X): the passes were trimmed to them before the slide, and a slide along X must not bring a move back in, which would refuse the whole operation. A slide that would is lifted only.
   - every move to and from it is clear of the part. It is checked the same way at poses along the move no more than a quarter of the tool's cutting radius apart, with X, Y, Z and A moving together in proportion as the machine moves them.

   Where a move fails, its moved ends are lifted only and the moves beside them are checked again, until every move with a moved end passes. A slide on a straight side (slope 0) is the lift itself and needs no check.

   **Lifted only: where the tip does the cutting.** Where the contact is on the ball, a corner radius or the flat end, the normal there changes with height, so no slide keeps the surface: the tool is lifted along the axis with its contact point, and the place is reported (item 5). Lifting never cuts into the part. The tool is always along machine Z, so the lift moves the whole tool straight up, away from where it touched. Under the monotone rule of decision 0014 no tool gets narrower going up (undercut tools are refused when a tool is made), so at every height the lifted tool is no wider than the tool was there before, and it comes into no material it was clear of.

   **Swarf's contact is on the bare face.** With a stock to leave, swarf stands its tool that far off the wall while the pose's contact stays on the wall, so the contact is not on the tool's straight piece. The slide takes the contact moved back onto the flank, along the flank's normal by the stock to leave, so the flank is seen cutting and the allowance is left (a test at 0.5 mm: every pose slid, the wall left at 0.5 mm within 0.004 mm, none cut into).

**A cut that is a line: swarf.** Swarf's cut at a pose is not a point but the whole ruling the tool's side lies along, so the contact the strategy gives (the ruling's middle) stands for a line. Sliding the tool along its flank keeps the whole of that line where it is, but the tool has moved up along it: the part of the line within the lift of the flank's lower end now falls past that end, onto the tip, and is not cut. So for swarf (which applies the limit itself, to its own passes, since only it knows the rulings) the pose is kept while any of its ruling stays on the flank (the ruling's top, not its middle, must still be on the piece), and the part that slides off, from the ruling's lower end up by the height it slid, is reported as left: an unreached area whose points are on that part of the wall and whose amount is its height. The area's width is the length of ruling left, not a stepover. A pose whose whole ruling would be past the flank's end is lifted only and its whole ruling is reported. Where a pass has no such line (every other strategy), nothing changes.

**The limit holds on every move.** Every point, kept or lifted, has its tip at or above the limit. A move between two such points stays at or above it: the controller moves X, Y and Z linearly, so the tip's Z along a move lies between its ends' Z.

   **What is kept on the test part.** On the mesh part, 30 mm long with a 1 mm stepover and a limit of −5 mm, 728 points are kept. The other 2,182 points below the limit by more than the tolerance are lifted only. Every one of them has its contact on the 0.5 mm ball, within 0.33 mm of the tip, so the tip itself is cutting the fin's side or the hub below the axis. No kept point failed a check there. Those places could only be kept by turning the part (another A) so that the surface faces the tool's tip from above. That re-plans the point rather than moving the tool, and is not part of this record.

5. **What it leaves, and how it is said.** A point lifted only no longer touches the part. Where a run of neighbouring points along a pass is lifted by more than the operation's tolerance, the material it would have cut is left: each run is an unreached area (`UnreachedReason::BelowLowestTip { lift }`, `lift` the largest lift in it, which bounds what is left along the tool axis), runs within one and a half stepovers of each other are joined, and each area carries the surface points of its contacts, as decision 0515 has it, so the viewer marks them. An area's A range is the smallest arc holding its points' angles, so an area across A 0 (passes at A 315 and A 0, or at 358 and 2) is reported from 315 to 360 or from 358 to 362, near A 0, and not as most of a turn on the other side; points with no gap wider than 10° between them are all round, as in the hidden-surface and wall areas. One warning, topic *Lowest tip*, names the limit, counts the areas and lists the five largest by X span, A and area with their largest lift, and asks the user to finish them with another operation or tool, or lower the limit, and to check them in the simulation (NFR-12). Its setting is Lowest tip Z.

6. **The holder warning and the suggested value** (the owner's answer: off by default, the warning suggests a value). The flute-length warning (decisions 0509 and 0522) already measures what the issue asks to be warned of: how far the stock stands above the tool's tip along its axis, against the flute length. On the test part it fires on both parts (the stock stands 64.4 mm and 62.3 mm above the tip, past 40 mm of flute). So no separate side-contact warning is added; the flute warning gains the setting:
   - While Limit tip depth is off and a fed move takes the tip more than 1 mm below the axis (`flutes::DEEP_TIP`), its list of remedies adds "or turn on Limit tip depth to keep the tip higher" before Finishing layers. The 1 mm keeps the wording of ordinary jobs, where only a tool facing an end reaches the axis, as it was.
   - Where the warning names the setting (so only in those same cases, never on a flute warning whose tip stayed above that depth) and the tool's stick-out is known, the application adds a suggested value; it finds those warnings by the words the library adds, `flutes::OFFER_TIP_LIMIT`: the stock's farthest radius from the axis less the stick-out, plus 2 mm (`TIP_LIMIT_MARGIN`, room for the collet nut), "a Lowest tip Z of V mm or higher keeps the end of the stick-out 2 mm above the stock's R mm radius", and says that the holder and collet are not checked. The path library does not know the stick-out, so the application adds this sentence.

   This departs from the issue's proposal (a warning where only the tool's side touches with the tip deeper than about the flute length) because the flute warning already covers the case and a second warning about the same place would repeat it.

```mermaid
flowchart TD
    S[Strategy makes its passes] --> K[Keep clear of held regions]
    K --> L{Limit tip depth on?}
    L -- off --> A[Assembly: entries, links, feeds]
    L -- on --> T["For each tip below the Lowest tip Z: lift along the tool axis"]
    T --> Q{"Contact on a straight flank<br/>that the lift keeps it on?"}
    Q -- yes --> V["Slide along the flank: also move across by lift × slope"]
    V --> C{"Pose and its moves clear of the part?<br/>(drop check, within the tolerance)"}
    C -- yes --> KP["Kept: the same surface point is cut"]
    C -- no --> LO
    Q -- "no: the tip cuts" --> LO["Lifted only: the contact moves up with it"]
    LO --> U["Runs lifted only by more than the tolerance<br/>become unreached areas + one Lowest tip warning"]
    KP --> R{"Swarf: the cut is a ruling?"}
    R -- yes --> RL["The part of the ruling that slid past the flank's lower end<br/>is listed as left"]
    R -- no --> A
    RL --> U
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
- **Lift only, and report everything it leaves** (this record's first version). Rejected by the owner (21 Dec 2026): where the tool's flank was cutting, the surface can be kept in the same pass, which saves a second operation.
- **Prove each slid pose and move with the tool gap query** (decision 0729) in place of the drop check. Tried first. A cone pressed against a convex surface along a line is that query's hardest case, and the tests took over 9 minutes of CPU each in a debug build, against seconds. The drop check is how every strategy places its own points, and it was checked independently here (Verification). A strategy's Thorough check (decision 0729) still applies to its own moves.
- **Keep tip cuts too, by choosing another A.** Not done: it re-plans the point (a new orientation and contact) rather than moving the tool, which is the strategy's work. The owner's answer keeps reporting these.
- **Leave the lifted stretches out of the pass instead of lifting them.** Rejected: the passes would break and relink around each stretch, adding retracts, where lifting keeps the pass whole and cuts what the tool still reaches.

## Consequences

- Every strategy's schema gains two parameters. A saved operation has neither, so its program is unchanged; the operation's parameters in the project file are a map, so no schema number is needed.
- `openchuck-path` gains the public module `lowest_tip`, the topic `topic::LOWEST_TIP`, `flutes::DEEP_TIP`, and the variant `UnreachedReason::BelowLowestTip` (breaking for a host that matches the enum exhaustively; workspace version 0.94.0, crate changelog).
- The flute warning's text changes only where the tip goes more than 1 mm below the axis with the limit off.
- Generated G-code remains the user's to verify (NFR-12): the limit keeps the tip higher, it does not check the holder or collet.

## Verification

Linux x86-64, rustc 1.97.0, debug builds, 4 cores. First version on the branch's commit `4fadd76e`, rebased on `main` 9806c445; the design of item 4 (keeping the surface) on the commit after `442f9948`, where every test below was run again.

**Reproduction.** Measured with temporary probe tests on the mesh and the STEP part, through the path library and the whole application (the numbers in *Context*; the probes are not kept). The tests below keep the reproduction as their first assertion: without the limit the tip goes more than 20 mm below the axis.

**Tests** (each named after the requirement; times from one `cargo nextest run` of the 96 tests matching `lowest_tip` or `flute` in both crates, sharing the cores):

| Test | What it shows | Time |
| --- | --- | --- |
| `openchuck-path` `lowest_tip::req_op_30_no_move_of_simultaneous_or_indexed_finishing_takes_the_tip_below_the_limit` | mesh part, simultaneous and indexed finishing: below −20 mm without the limit; with a Lowest tip Z of −5 mm no move (cuts, entries, links, retracts) has its tip below −5 mm, and the passes are still cut | 35.1 s |
| `lowest_tip::req_op_30_req_gc_07_off_the_path_is_the_one_made_without_the_setting` | no setting, the setting off with a value, and a limit below every move give the same path move for move | 15.6 s |
| `lowest_tip::req_op_30_the_places_the_limit_leaves_are_listed_with_how_much` | the lifted stretches are unreached areas on the part with their surface points; the largest lift is the deepest tip's depth below the limit (within 1 mm); one Lowest tip warning naming the limit, with Lowest tip Z as its setting | 19.9 s |
| `lowest_tip::req_op_30_the_flute_warning_offers_the_limit_only_while_it_is_off` | the flute warning names Limit tip depth while it is off; with it on the warning is still there and does not | 8.6 s |
| `openchuck-path` unit `lowest_tip::tests::req_op_30_an_area_across_a_0_is_reported_across_a_0` | the A range of an area across A 0 (358 and 2; 315 and 0) is the short arc there; an area away from it keeps its range; angles all round with no wide gap are all round | 0.0 s |
| `lowest_tip::req_op_30_req_nfr_06_the_limited_path_is_identical_at_1_2_and_n_threads` | the path, notices and areas with the limit on are byte-identical at 1, 2 and N threads | 19.5 s |
| `lowest_tip::req_op_30_req_op_16_every_strategy_offers_the_limit_off_by_default` | every built-in strategy's schema has both settings, the flag off | 0.0 s |
| `openchuck-path` unit `lowest_tip::tests::req_op_30_only_a_straight_flank_slides_and_its_slide_keeps_the_contact` | a contact on the 4° taper slides lift × tan 4° across, and the moved tool's distance to the contact is 0 (within 1e-9 mm); no slide for a contact the lift would carry onto the ball, a contact on the ball, one on the axis, or one on a flat end; a flat end mill's side keeps its contact with no move across | 0.0 s |
| `openchuck-path` unit `lowest_tip::tests::req_op_30_req_op_12_a_slide_that_would_cut_the_part_is_lifted_only` | with a 0.6 mm block where the slid tool would stand, the point is lifted only (kept with the block away); with the block halfway along a move between two slid points, both are lifted only. With the drop check taken out of the code, the test fails | 0.0 s |
| `lowest_tip::req_op_30_req_op_12_where_the_flank_cut_it_the_tool_keeps_cutting_and_cuts_nothing_else` | item 4, checked by the independent checker (`openchuck_testkit::gouge`) against the exact part, not the mesh the path was made on: of the 384 cutting tips held at −5 mm on a 10 mm part (stepover 2), 96 still touch the part within the tolerance plus the mesh's chord error (0.014 mm); with keeping taken out of the code, 0 do and the test fails. The deepest cut into the part at any cutting pose is 0.0032 mm, the mesh's chord error | 12.6 s |
| `openchuck-app` `lowest_tip::req_op_30_the_tip_stays_at_the_lowest_tip_z_on_the_mesh_part_and_messages_say_what_is_left` | through the application: below −20 mm without the limit, at or above −5 mm with it; one Lowest tip message, a warning, naming the operation and the limit, never "safe" | 22.5 s |
| `lowest_tip::req_op_30_req_gc_07_with_the_limit_off_the_program_is_byte_identical` | the G-code with the setting absent and with it off is byte-identical | 5.0 s |
| `lowest_tip::req_op_30_req_nfr_12_the_flute_warning_suggests_a_lowest_tip_z_from_the_stick_out` | with a 45 mm stick-out in 72 mm stock the flute message suggests −7.000 mm and says the holder and collet are not checked; without a stick-out it names the setting and gives no value; on a bar of radius 2 in 88 mm stock, whose tip never goes below the axis, the flute warning (42 mm against 40 mm of flute) names neither the setting nor a value though the stick-out is known (this part fails with the application's check on the library's words taken out) | 5.7 s |
| `step_strategies` (kernel) `req_op_30_req_imp_02_the_tip_stays_at_the_lowest_tip_z_on_the_step_hub_with_a_fin` | the STEP part: below −20 mm without the limit, at or above −5 mm with it | 5.4 s |

**Whole suites.** First version: `cargo nextest run -p openchuck-path -p openchuck-app`, 2,637 tests run, 2,637 passed. Item 4's version: 2,642 tests run, 2,642 passed (91 slow, none new among them), 3 skipped, before the two unit tests above were added; they were run with the lowest-tip tests after. The kernel test was run with `cargo test -p openchuck-app --features kernel-tests --test step_strategies req_op_30` and `OPENCHUCK_STEP_WORKER` set to the built worker. `cargo fmt --all` and `cargo clippy --workspace --all-targets` are clean; `cargo xtask records`, `numbering`, `trace` (108 of 108 P1 requirements have tests), `deps` and `licences` pass.

**Coverage after the review fixes and the extra verification** (the same command, 83 tests matching `req_op_30` or `flute`): `lowest_tip.rs` 98.6 % of lines (10 of 708 missed), `flutes.rs` 98.3 %; swarf.rs shows 63 % on this subset alone, its other tests cover the rest.

**Coverage** (earlier, local, `cargo llvm-cov nextest --profile coverage -p openchuck-path`, on the tests matching `lowest_tip` and `flute` only, a lower bound): `lowest_tip.rs` 98.4 % of lines, `flutes.rs` 98.3 %. Not reached: the defensive `else` of bounds-checked indexes and the `_` arm when the warning reads an area's lift (they cannot happen with the areas this module makes), a lift within the tolerance (the test part has none), and the warning's "all round" and "and N smaller" wording (the test part has neither).

**Kept and lifted, measured.** A temporary count in `apply` (not kept): on the 30 mm part with a 1 mm stepover, 728 points kept and 2,182 lifted only; on the 10 mm part with a 2 mm stepover, 128 and 382. Every point lifted only had its contact on the ball, at most 0.33 mm above the tip; no kept point failed the drop check on this part. The first attempt proved the poses and moves with the tool gap query instead, and each test then ran for over 9 minutes of CPU (stopped; see *Alternatives*).

**Independent review of the pushed branch** (three findings, fixed in one commit on `d1ab025f`): the A range of an area across A 0 was a plain minimum and maximum; the application added its suggested value to every flute warning, also one whose tip stayed high; and the flute test's "not once it is on" half sat inside an `if let`, so it could pass with no warning. After the fix the tests above, `cargo nextest run -p openchuck-path -p openchuck-app` in full, clippy and the xtask checks were run again (results in the commit's report).

**Swarf and face flow** (the owner's request of 21 Dec 2026), each run with chosen faces on a part where the tip goes deep, Limit tip depth off and on, and checked with the independent checker against the exact surface (swept poses, 8 steps per move for swarf; the poses for face flow). Run on the branch's code with `cargo test -p openchuck-path --test integration req_op_30`.

| Case | Limit | Lowest tip Z | Kept / lifted | Deepest cut into the part | Left |
| --- | --- | --- | --- | --- | --- |
| Swarf, 6° draft cone of radius 10, Z −16 to −10, 6° tapered ball | off | −16.81 | | 0.0037 mm (swarf's own tolerance) | none |
| | −13 mm | −13.00 | all 129 poses kept (the unmodified first version lifted them all) | 0.0035 mm | the lower part of each ruling, up to 2.96 mm of wall (area listed, 1) |
| | −11 mm | −11.00 | all kept | 0.0034 mm | up to 4.92 mm (listed, 1) |
| Face flow, floor 10 mm below the axis in a channel, 4 mm ball | off | −10.00 | | 0 | none beyond what face flow itself reports (edges) |
| | −6 mm | −6.00 | all lifted only (the ball cuts a floor) | 0 | the floor, up to 4.2 mm (listed, 1 area added) |

The first run of swarf with the limit on found the finding the owner suspected. The pass's contact point, a ruling's middle, was tested alone: with a lift of 3.8 mm the middle of a 6 mm ruling is within 3.8 mm of the flank's lower end, so every pose was lifted only, which left the whole wall (0.4 mm everywhere above, the lower part wholly) and reported the whole area as lifted. And a pose kept on the contact alone would have claimed the whole ruling while the lower part slid off the flank. The fix is the paragraph *A cut that is a line*: swarf now keeps the poses and the part of each ruling that stays on the flank, and the checker finds that part cut to the tolerance (samples at least 0.3 mm above where the flank now ends: left at most the tolerance), nothing cut into the wall (at most 0.0035 mm), and the part below it left (more than 0.5 mm more than 1 mm below the tip) and listed.

Face flow's contact is one point on the surface at a time, so there is no line to keep: a flank contact is kept or lifted by the same rule as any other strategy's point. The floor case has only ball contacts, so all of it is lifted only and listed; a kept point in face flow is the same code path as the simultaneous finishing case above, with the contact from face flow's own drop on the face.

New tests: `swarf::req_op_30_req_op_07_swarf_keeps_the_part_of_each_ruling_that_stays_on_the_flank_and_reports_the_rest` (both limits, the independent checker, the area's points on the lower part, the Lowest tip warning; the slide's sideways move equals the lift times the taper's tangent within 0.05 mm), `swarf::req_op_30_req_gc_07_swarf_with_a_limit_below_every_tip_is_the_path_without_one`, `face_flow::req_op_30_req_op_28_a_floor_below_the_lowest_tip_is_cut_at_the_limit_and_the_rest_is_reported`, and in the unit test of the slide a line of 6 mm height about the contact (nothing left at a lift of 15 mm, a part left at 19.5 mm, no keep at 24 mm).

**Review findings of 21 Dec 2026**, fixed and tested: the slide was checked against the selected faces only (now also the neighbour, avoid, check and watched surfaces); it ignored the stock to leave (now the grown tool); with a stock to leave above the tolerance swarf never kept (the contact offset above); and a slide along X could bring a move into a held region, which refused the operation (now lifted only). Tests: the unit test of the slide (a guard surface, a block 0.14 mm from the tool lifted only at a leave of 0.3 mm, a held region), `swarf::req_op_30_req_op_11_swarf_with_stock_to_leave_keeps_the_flank_cut_and_leaves_the_allowance`. A drop check of the slid tool against the strategy's own position (the allowed cut above) was needed for swarf at a stock to leave: without it half the moves between poses 2.8 degrees apart failed on the chord alone.

**Swarf with a step and a clamp beside the tool** (the owner's request of 21 Dec 2026): the 6° cone at a Lowest tip Z of -13 mm, with an unselected step (the region's neighbour faces, 36 to 39.5 mm along X, 3 to 6 mm in Z) on the wall side of the pose at +X and a check-set clamp (20.5 to 26 mm) on the wall side of the pose at -X, each 0.05 mm clear of the tool's cylindrical part above its taper before the limit. Checked with the independent checker against the whole part (the cone's samples), the step and the clamp, over the swept motion. Result: lowest tip -13.000 mm; of 129 poses 106 slid and 23, those beside the step and the clamp, lifted only (listed as unreached); the cone is cut at most 0.0035 mm (swarf's tolerance), the step and the clamp are cleared by 0.14 mm, and nothing touches them. With the same slide made without the step and the clamp known to the operation, the tool cuts 0.25 mm into both, so the test has teeth. Nothing needed fixing. Test: `swarf::req_op_30_req_op_07_swarf_with_a_step_and_a_clamp_beside_the_tool_cuts_into_neither`.

**Rulings that do not run along the flank** (the owner's request of 21 Dec 2026): a tapered tool of 8° on the 6° cone and one of 6° on a 4° cone, so the rulings lean 2° from the flank, limit off and on (-13 mm), checked finely (below) on the exact cone. A straight tool on a leaning cone is refused by swarf (decision 0061 item 1), and a straight tool on a 1° cone turns A so that its tip stays 9.9 mm above the axis, where the limit changes nothing (slid 0, program identical). Results for the two tapers: swarf's own path overcuts the cone by 0.11 mm along the axis (its own tolerance, the tilt); lowest tip -16.81 and -16.89 mm off, -13.000 on; with the limit on 42 and 38 of 129 poses are slid and the rest lifted only and listed (1 area); the deepest cut falls to 0.030 and 0.026 mm. The cap of ten tolerances on what a slid tool may copy of swarf's own cut (item 4) lifts the poses where that overcut is above 0.1 mm along the axis, which is most of them here. The upper wall the lifted-only poses leave (up to 0.47 mm and 0.36 mm) is inside the listed area. Nothing needed fixing. Test: `swarf::req_op_30_req_op_07_swarf_where_the_rulings_do_not_run_along_the_flank_cuts_no_more_than_without_the_limit`.

**Between the slide check's samples** (same request). The slide check drops the tool at poses at most a quarter of the tool's radius apart along a move (0.75 mm for a 3 mm radius). The independent checker was run at 64 poses per move between swarf's poses (about 0.01 mm of travel), against the whole cone, the step and the clamp, and for simultaneous finishing on the hub with a fin at one pose every 0.1 mm of tool travel (42,000 poses, against the exact part): swarf's cone is cut at most 0.0037 mm, the step and the clamp are cleared by 0.14 mm (the same as at 8 poses), and the hub is cut at most 0.0045 mm, the mesh's chord error and exactly what it is without the limit. Nothing was found between the samples. Tests: the step and clamp test now looks every 0.01 mm; `lowest_tip::req_op_30_req_op_12_between_the_slide_checks_samples_the_path_cuts_nothing_either`.

What the sampling can miss. (a) A feature narrower than the sample spacing and thinner than the scallop between two samples of a round tool: for a 3 mm radius at 0.75 mm spacing the tool's swept envelope dips 0.75²/(8 × 3) = 0.023 mm between two samples at its widest, so a sharp edge standing up less than that from the surface can be missed; only a ridge or an unselected feature that thin. (b) Only the surfaces the operation knows are checked: the part, the neighbour, avoid, check and watched sets. A fixture, the holder or the collet is not modelled (TL-08, COL-02), so a slide towards one is not seen; the limit keeps the tip higher, it does not check the holder (NFR-12). (c) The check is the drop along the axis within the tolerance, and for a steep wall that is many times stricter across it than the tolerance (about ten times for a 6° draft), so the check errs towards lifting; it can accept a tool that is within that vertical tolerance of a steep wall. (d) A move is taken straight in machine coordinates between its ends; the controller follows that, but a post that splits a long A turn into steps, or a different move order, would differ in between.

**Not verified.** A swarf pose whose slid position the drop check refuses (covered by the unit test of the check, not by a swarf case). The viewport marking of the new areas was not looked at on screen: the areas carry their surface points as every unreached area does. The user guide's screenshots are unchanged: the flute-length example's tip stays above the axis, so its message is unchanged. No machine run.

### Review finding of 22 Dec 2026: faces that share no edge with the selection

For swarf the application gave the slide check only the selected faces, the faces that share an edge with them, and the avoid, check and watched sets. A face behind a ledge (a riser) shares no edge with the wall, so a slide could reach it unseen. The application now also gives swarf every face of the part outside the selection (`outside`), and the slide check drops the tool onto it with the other guard surfaces, as this record's item 4 says (the whole part). Test: `operation::limits_cancel::req_op_30_swarf_limits_carry_every_unselected_face_for_the_slide_check` (the limits hold more than the neighbours). Not verified end to end with a ledge-and-riser model; the path-level step-and-clamp test passes the step as a guard surface.

### Leave zones: each checked with its own stock to leave (owner's answer to Q-143, 22 Dec 2026)

Each zone is checked with its own stock to leave. The first version of this looked up the zone each point's contact lies on and grew one tool by that amount for the whole part. An independent review found it wrong both ways: with a stock to leave the contact is off the surface (it is on the tool), so no zone was found and the operation's amount was used; and one zone's amount, applied to the whole part, let a slide cut a neighbouring zone's allowance. The check now does what the strategies do when they place a point (`Fit::drop`): every zone's surface is met by the tool grown by that zone's amount, and the highest counts. No contact is looked up.

Tests (whole paths: helical finishing with leave zones at a Lowest tip Z of -12 mm on the hub with its fin and a ridge on each face of the fin, 6 mm long, so every contact is the strategy's own; clearance measured to points of the mesh no more than 0.3 mm apart, allowed 0.015 mm):

- `lowest_tip::req_op_30_req_op_11_a_zone_with_stock_to_leave_keeps_its_allowance_beside_a_step`: the operation leaves 0, one zone 0.5 mm. No move comes nearer than 0.485 mm. Before the fix the tool came 0.086 mm from the ridge.
- `lowest_tip::req_op_30_req_op_11_a_zone_with_less_stock_than_the_operation_keeps_its_flank_cuts`: the operation leaves 0.5 mm, the hub (whose surface the kept cuts of this part lie on) 0.2 mm. More than 50 tips held at the limit still cut the hub to 0.2 mm, and each zone's amount is left. Before the fix, none did.
- `lowest_tip::req_op_30_req_op_11_a_slide_on_one_zone_leaves_the_next_zones_allowance`: the fin's wall leaves 0, its ridge 0.5 mm. No move cuts into either allowance. Before the fix the tool came 0.119 mm from the ridge.

The exact-part checker of `openchuck_testkit::gouge` samples the part only about the tool tip's side, so it does not see a flank resting on the far side of the part; these tests sample the whole mesh.

Not verified: leave zones on a STEP part, and with indexed or axial finishing (they place their points by the same drop).
