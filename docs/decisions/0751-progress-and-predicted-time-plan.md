# 0751: Plan for progress reporting and predicted time, and the machining time estimate (SIM-08)

- **Status:** Accepted by the project owner on 15 Dec 2026, relayed (decision 0049): both kinds of estimate are to be built, step 2 (the machining time, SIM-08) first. Proposed on 6 Dec 2026 as a plan only. Step 2 is built (*Step 2 as built*, below); steps 3 to 7 are not.
- **Number:** 0751, the next free number across `main` and the unmerged branches (0750 the highest). Project schema 32 and machine profile schema 9 (step 2); no spike.
- **Open items:** OI-890 and OI-1720 stay open for steps 3 and 4. OI-9955 is closed by step 2. New: OI-2357 (the Makera Z1 has no tool-change time or A acceleration yet). OI-107 is updated: SET-08 is built, the Z1's value waits with OI-2357.
- **Requirements:** UI-09, INT-04, NFR-04, SIM-08 (P2), SET-08 (P2), GC-06, GC-12, GC-07, NFR-06, NFR-12. Neither `requirements.md` nor `architecture.md` is edited.
- **Issues:** #1001 (part A is step 2; part B, steps 3 to 5, follows).
- **Amends:** decision 0028 item 3 and 0748 item 4: the setup sheet, the operation summary and the G-code comments now give the estimated time beside, or in place of, the programmed time. Step 4 will amend [decision 0218](0218-one-progress-figure-and-the-job-in-the-status-bar.md), whose "time-based estimates: not chosen" changes for display only; that is not built yet.

## Context

Decision 0218 gave one forward-only progress figure with equal shares per operation. It rejected time-based estimates because they change with the machine and can move back. OI-890 asks whether equal shares move enough on the reference laptop. OI-1720 notes that Exact STEP contact can take about 31 times longer and the application gives no estimate. SIM-08 (machining time per operation and in total) is not built; the IR carries segment duration, so it costs little.

"Predicted time" means two things: how long the machine will cut (SIM-08), and how long the software will take to finish the running job.

## Plan

1. **Owner decisions (this record).** Whether to build both kinds of estimate; whether a smoothed run-time estimate may reverse 0218's rejection, for display only; which comes first. *Answered: both, step 2 first (accepted 15 Dec 2026).*
2. **Machining time (SIM-08).** Per-operation and total time from IR feeds, rapids, tool changes and the optional rotary acceleration limit (SET-08). Show it in the operation tree, the Results tab, GC-06 comments and the GC-12 setup sheet. Deterministic (GC-07, NFR-06). Independent of the rest, so it can land first. *Built: see below.*
3. **Progress weights (OI-890).** Measure equal shares against real time on the reference laptop and the blisk and carving examples. If the bar stalls, weight shares by cost hints known beforehand (strategy, pass count, Exact contact), keeping the forward-only rule and the library API unchanged.
4. **Time remaining while a job runs.** In the `openchuck-app` job manager only, behind the existing `ProgressSink`: elapsed time over fraction done, smoothed, shown only after a warm-up, rounded ("about 3 min left"), free to rise and fall, worded as an estimate and never a promise (OI-1720). For Exact STEP contact, use the first stage's rate to warn early. Never feeds back into output.
5. **Surfaces.** Status bar, Jobs tab and the command line; an optional default method on the host progress API (INT-04), so existing hosts compile. A non-breaking addition; otherwise bump per decision 0048.
6. **Tests, named by requirement ID.** `req_ui_09_*`: no estimate before warm-up; converges on a constant-rate job; rises on a slowdown; none after cancel; the bar still never goes back. `req_sim_08_*`: hand-computed times. Output byte-identical with estimates on or off. UI frame gaps stay within NFR-04.
7. **Docs and registers.** User guide and release notes with each pull request; amend 0218; close or update OI-890 and OI-1720. Nothing is stored in the project file for steps 3 to 5, so no schema number.

Size: one record, then two or three pull requests (SIM-08; weights; run-time estimate and surfaces).

## Step 2 as built: the machining time estimate

### The two machine values (SET-08, SIM-08)

The machine profile gains two optional values, each written only when set and each with its provenance (UI-13):

- `max_rotary_acceleration`, deg/s² (SET-08): finite and above zero. Unset, no limit is assumed.
- `tool_change_time`, seconds: finite and at least zero. Unset, a tool change takes no time in the estimate. This settles OI-9955: SIM-08's "and tool changes" stands, and the time is a machine-profile value.

Only the estimate uses them; neither changes a position, a feed word or any other G-code byte. The machine editor shows them under *Maximum feeds* and *Tools and spindle*; the machine panel lists them when given. The built-in Makera Z1 gives neither (OI-107, OI-2357), so on the Z1 the estimate equals the programmed time until the user enters them. Format: project schema 32 and machine profile schema 9; the step from 31 (8) changes only the number and refuses an older file that already holds either value.

### The estimate of a group

`openchuck_types::timing::group_time` gives a toolpath group's time in three parts:

1. **Moves:** the sum of the segments' durations, the IR's own time of each move at its feed within the profile's feed limits (decisions 0076 and 0647). This is the programmed time.
2. **Rotary acceleration** (SET-08): each move turns A at a constant speed ω = ΔA / t. The A axis never runs faster than a move's own speed, so where the speed rises it reaches the new speed only after the move starts, and where it falls it has slowed before the move ends. The distance it is late by, at the faster speed, is the time lost (the shaded areas in the figure):
   - from rest, or to rest: ω / (2α);
   - from `lo` to `hi` in the same direction: (hi − lo)² / (2α · hi);
   - a reversal passes through rest: (|ω₁| + |ω₂|) / (2α).

   Those are the figures where the ramps fit. The speeds are planned over the group as a controller's look-ahead does: where two moves meet, the A speed is at most the slower of theirs (zero at a reversal or next to a move that does not turn A), at most what α reaches over the moves before (a forward pass), and at most what it can still slow from over the moves after (a backward pass). Each move then takes the time of a trapezoidal profile between those speeds, or a triangular one where it is too short to reach its own speed, and loses what that takes beyond its programmed time. So a run of short moves is not charged a whole ramp at every junction: 0.1° and 0.2° moves of 5 ms each, alternating between 20 and 40 °/s at α = 500 °/s², take about 14.5 ms a pair, between the programmed 10 ms and the 15 ms of a steady 20 °/s, not the 30 ms of a whole ramp at each junction.

   A group starts and ends at rest; a move that takes no time sets no speed. Linear accelerations are not in the profile and are not modelled.
3. **Tool change:** the profile's tool-change time, once, when the program changes the tool at the start of the group.

![A-axis speed through three moves: programmed and with the acceleration limit](0751-rotary-speed-change.svg)

Hand check: one move turning A 90° in 3 s (30 deg/s) at 60 deg/s² reaches speed in 0.5 s over 7.5°, stops in 0.5 s over 7.5°, and runs 75° at 30 deg/s in 2.5 s: 3.5 s, so 0.5 s lost = 2 × 30 / (2 × 60).

### Where the pieces are

```mermaid
flowchart LR
    P["Machine profile<br/>max_rotary_acceleration<br/>tool_change_time"] --> L["TimeLimits::of"]
    IR["Runs toolpath groups<br/>segment durations"] --> G["openchuck_types::timing::group_time"]
    L --> G
    G --> E["openchuck_sim::MachiningEstimate<br/>per operation, total, tool changes"]
    G --> C["openchuck-post: operation comment<br/>about N s (GC-06)"]
    E --> A["openchuck-app::machining_time<br/>Regeneration::machining_estimate, basis"]
    A --> T["Operations tree: time per operation,<br/>total in the header"]
    A --> I["Inspector Result summary:<br/>Estimated time"]
    A --> R["Results tab: Time column,<br/>setup total"]
    A --> S["Setup sheet: Estimated time column,<br/>Job totals, Notes (GC-12)"]
    A --> CLI["Command line: summary and estimate lines"]
```

- The group rule is in `openchuck-types` beside the IR, so the post's GC-06 comment (the library family may not depend on `openchuck-sim`) and the simulation crate's estimate are one figure. The estimate itself, per operation and in total, is `openchuck_sim::MachiningEstimate`, returned as data (architecture section 5.5, the SIM-08 row of section 9).
- **Tool changes** are counted as a program for each setup makes them: at the first group of each setup, and wherever the tool differs from the group before. The G-code comment counts the tool change its own file makes, so with one file per operation each file's first comment includes one.
- **Comments.** `PostJob::timing` carries the limits; the comment that starts each operation says `about N s` with the group's estimate. With no limits it is the programmed time, so the G-code of a profile without the values is byte-identical to before. Under Short moves *Slow down* the comment gives the slowed moves' estimate.
- **Surfaces.** The operations tree shows each generated operation's time beside its tool chip and the total in the Operations header, worked out once per run (NFR-04). A time is in italics once it no longer holds: the operation (for the total, any operation, or which operations are on) has changed since the run, or the profile's rotary acceleration or tool-change time has. Those two values are not inputs to any path, so the operation cache key leaves them out, with their provenance entries (the machine editor records a change or a confirmation there): changing or confirming them makes no operation out of date, and the next run reuses every path. The inspector's Result summary then dims its *Estimated time* alone, under the line "Estimated time from the last generation; the machine's rotary acceleration or tool-change time has changed since"; a change to the operation still dims the whole summary. The inspector's Result summary gains *Estimated time* as its sixth value. The Results tab's BY OPERATION table gains a *Time* column, whose heading's tooltip says what the estimate includes, and a *Total* row when the setup has more than one operation (so the panel gains no row for a single operation). The setup sheet's operations column is *Estimated time*, its Job section gives *Estimated time* and *Programmed time*, and its Notes say what the estimate includes. `regenerate` adds the estimated time to each `summary:` line and prints an `estimate:` line for the run.
- **Wording** (NFR-12): every surface calls it an estimate, says it is not the machine's real time, and names what it includes and what it leaves out (linear acceleration and fixturing). It never implies the G-code is safe to run.
- **Determinism** (GC-07, NFR-06): every figure is a plain sum over the toolpath in machining order, so the same project, post and version give the same estimate and the same bytes, whatever the thread count.
- **Library API:** `MachineProfile`, `ProfileField`, `ConvertOptions` and `PostJob` gain public fields or variants, a breaking change before 1.0 (decision 0048); the workspace minor version is bumped with this change, to 0.92.0 (0.91.0 is taken by another change in review; the owner chose to bump now and check for a conflict when the change is marked ready).

## Verification

Environment: the cloud container (Linux, 4 cores), debug builds, `cargo nextest`. Branch from `main` 26fd395.

- **Hand-computed times** (`req_sim_08_*`): `openchuck-types` `timing::tests` (a single turn, a speed change, a reversal, a steady turn split into moves, a move too short for its ramps, short moves alternating in speed, a tool change, no limit, a bad limit); `openchuck-sim` `timing::tests::req_sim_08_time_per_operation_and_in_total_by_hand` (three operations, two setups, three tool changes, 44 s) and `req_sim_08_req_gc_07_the_estimate_is_deterministic`; `openchuck-post` `machine_program::req_gc_06_req_sim_08_the_operation_comment_gives_the_estimated_time` (24 s and 4 s, moves unchanged).
- **On a project run:** `openchuck-app` `posting::req_sim_08_req_set_08_req_gc_06_the_estimate_adds_the_profiles_values` (the summary, the run estimate and each G-code comment agree with the group rule; only comments change).
- **Format:** `openchuck-project` `setup::req_set_08_req_sim_08_req_prj_04_time_estimate_values_need_project_schema_32` and `machines::tests::req_set_08_req_sim_08_the_time_estimate_values_need_profile_schema_9`; `openchuck-types` `data::req_set_08_req_sim_08_a_profile_can_give_a_rotary_acceleration_and_a_tool_change_time` and `req_nfr_07_a_bad_rotary_acceleration_or_tool_change_time_is_refused`.
- **Surfaces:** `openchuck-app` `machining_time::tests::req_sim_08_the_basis_says_what_the_estimate_includes`, `operation_summary::line_tests::req_sim_13_req_sim_08_the_line_names_the_five_values_and_the_estimate`, `output_options::req_gc_12_req_sim_08_times_come_from_the_toolpath_and_are_labelled_as_estimated`; `openchuck-ui` `inspector_layout_tests::req_sim_08_req_nfr_04_the_tree_keeps_the_estimated_times_between_repaints` `req_sim_08_the_tree_marks_an_estimate_that_no_longer_holds` and `req_sim_08_the_result_summary_marks_an_estimate_the_machine_values_changed`; `openchuck-app` `overview::req_sim_08_req_set_08_the_estimate_values_leave_the_paths_up_to_date`; the setup sheet snapshots (`testdata/golden/setup_sheet/`) re-blessed for the new column, Job rows and Notes.
- **Golden G-code** is unchanged: the built-in profiles give neither value.
- **Not verified:** the tree, inspector and Results layout in a running window at 280 to 520 px (the narrowest-inspector test of the Results block passes); the model against a timed run on a machine (OI-2357); the command line's lines end to end (their text is unit-tested).
