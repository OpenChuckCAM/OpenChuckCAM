# 0751: Plan for progress reporting and predicted time, and the machining time estimate (SIM-08)

- **Status:** Accepted by the project owner on 15 Dec 2026, relayed (decision 0049): both kinds of estimate are to be built, step 2 (the machining time, SIM-08) first. The plan was proposed on 6 Dec 2026 and accepted on 11 Dec 2026. Step 2 is built (*Step 2 as built*, below). **Added 17 Dec 2026:** *Steps 3 to 5 as built* and *Verification (steps 3 to 5)*, accepted by the project owner on 18 Dec 2026, relayed (decision 0049), with the time left's smoothing retuned at the owner's request on 18 Dec 2026; with them [decision 0218](0218-one-progress-figure-and-the-job-in-the-status-bar.md) gains its Amendment 1.
- **Number:** 0751, the next free number across `main` and the unmerged branches (0750 the highest). Project schema 32 and machine profile schema 9 (step 2); no spike.
- **Open items:** OI-890 and OI-1720 stay open for steps 3 and 4. OI-2350 is closed by step 2. New: OI-2361 (the Makera Z1 has no tool-change time or A acceleration yet). OI-107 is updated: SET-08 is built, the Z1's value waits with OI-2361.
- **Requirements:** UI-09, INT-04, NFR-04, SIM-08 (P2), SET-08 (P2), GC-06, GC-12, GC-07, NFR-06, NFR-12. Neither `requirements.md` nor `architecture.md` is edited.
- **Issues:** #1001 (part A is step 2; part B, steps 3 to 5, follows).
- **Amends:** decision 0028 item 3 and 0748 item 4: the setup sheet, the operation summary and the G-code comments now give the estimated time beside, or in place of, the programmed time. Step 4 amends [decision 0218](0218-one-progress-figure-and-the-job-in-the-status-bar.md) (its Amendment 1), whose "time-based estimates: not chosen" changes for display only.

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
- `tool_change_time`, seconds: finite and at least zero. Unset, a tool change takes no time in the estimate. This settles OI-2350: SIM-08's "and tool changes" stands, and the time is a machine-profile value.

Only the estimate uses them; neither changes a position, a feed word or any other G-code byte. The machine editor shows them under *Maximum feeds* and *Tools and spindle*; the machine panel lists them when given. The built-in Makera Z1 gives neither (OI-107, OI-2361), so on the Z1 the estimate equals the programmed time until the user enters them. Format: project schema 32 and machine profile schema 9; the step from 31 (8) changes only the number and refuses an older file that already holds either value.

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
- **Library API:** `MachineProfile`, `ProfileField`, `ConvertOptions` and `PostJob` gain public fields or variants, a breaking change before 1.0 (decision 0048); the workspace minor version is bumped with this change, to 0.92.0.

## Steps 3 to 5 as built: progress weights and the time left (issue #1001 part B)

### Step 3: the progress weights were measured, and are not built

The `progress_trace` example (`crates/openchuck-app/examples/progress_trace.rs`) runs a project's Generate as the status bar sees it, polling every 100 ms, and reports how long the figure stood still, how far it strayed from a straight line in time, and how the time-left estimate compared with the time really left. In the cloud container (4 cores, release build, `main` at `86e6f40` with this change):

| Run | Time | Longest stand-still | Furthest from a straight line in time |
| --- | --- | --- | --- |
| Baluster example (rough and finish, simulated) | 11 to 13 s | 2.0 to 2.4 s, at 22 % or 55 % (17 to 18 % of the run) | 15 to 17 points ahead, 34 to 35 behind |
| Carving project on the blisk STL (rotary roughing, axial finishing at 0.03 mm, simulated), 4 threads | 45 to 56 s | 16.1 to 20.5 s at 56 % (36 to 37 % of the run) | 43 ahead, 31 behind |
| The same, 1 thread | 126 to 147 s | 35.7 to 40 s at 56 % (27 to 28 % of the run) | 46 ahead, 30 to 31 behind |

The figure does stall, but not where weights would help. The long stand-stills on the blisk are *inside* one operation's share: a stage of axial finishing that reports no count, after the halving rule of decision 0218 item 2 has given it its part. Weighting the shares of operations by a cost known beforehand (strategy, pass count, Exact contact) would move where the finishing share starts, not the stand-still within it. The other strain, roughing filling half the figure in 3 to 8 s of a 45 to 147 s run, is a weight problem, but the cost hints known before a strategy runs do not tell a 3 mm rotary rough on box stock from a 0.03 mm V-bit finish without the passes, which are known only once the strategy runs (decision 0218's reason for equal shares). So **no weights are built**: the library API and the forward-only rule are unchanged, and OI-890 stays open for the owner's check on the reference laptop (the check pack `owner-checks/1001-progress-and-time-left`). If that check finds the bar stalls between operations, weights follow then.

### Step 4: the time left

The estimate is made in `openchuck-app`'s job module, by the host, from the reports the job already sends through the existing `ProgressSink` (`openchuck_app::TimeLeft`, folded in by `JobLog`). Nothing reads it back.

```mermaid
flowchart LR
    W["Library work<br/>(strategies, simulation)"] -->|"ProgressSink::report"| R["RunProgress: one figure,<br/>forward only (decision 0218)"]
    R -->|"Event::JobProgress"| L["JobLog::update<br/>(the host, each frame)"]
    L --> T["TimeLeft::observe<br/>(time into the job, share done)"]
    T --> S{"10 s and 2 %<br/>warm-up past?"}
    S -->|no| N["No estimate shown"]
    S -->|yes| E["Share left over the recent pace,<br/>read at the frame's time"]
    E --> X["time_left_text: about 3 min left"]
    X --> B["Status bar"]
    X --> J["Jobs tab"]
    X --> C["Command line, on a terminal"]
    T -.->|"never"| W
```

1. **Rate.** The share left over the job's pace. The pace is the progress made over the time it took, with each step weighted by e^(−age / 60 s), so the progress of the last minute or so counts for most (it halves in about 42 s). A step's progress is taken as made evenly over its time, so a steady job is estimated exactly. The plan's rule, the pace over the whole run, was built first: on the uneven blisk figure it read about half the time really left for most of the run, because roughing fills half the figure in seconds. The owner asked for the smoothing to be retuned (18 Dec 2026, relayed).
2. **Between reports.** Reports come in steps, so a short gap is normal: the estimate counts down with the clock. Once the figure has stood still for longer than a pause, the rest of the silence is read as time without progress, so the estimate rises through a stage that reports nothing, instead of counting down to nothing or disappearing, and falls when the work speeds up again. The pause is 10 s (`TIME_LEFT_PAUSE`) or twice the job's usual gap between reports, whichever is longer (`TIME_LEFT_PAUSE_GAPS`; the owner's ruling of 18 Dec 2026, relayed). The usual gap is the gap the job is in at a moment taken at random: each gap counted by its own length, with recent gaps counting for more on the same 60 s time constant as the pace. One long silence widens the pause for a few minutes, not for good. The pause is capped so that the estimate never counts down to nothing (the owner's rulings of 18 Dec 2026, relayed): a job whose first report came after a minute and which then went silent would otherwise reach nothing before the pause was over. The countdown and the slowed pace meet at their lowest, which is above nothing while the pause is shorter than the weighted time taken plus the estimate at the report; the cap is 10 s short of that sum (or half of it, if that is less). A first cap at the estimate itself made a steady job with 90 s steps say "about 2 min", then "under a minute", then "about 2 min" again in its last step; with the cap 10 s short of the sum, the last long step counts down to a few seconds and rises by about a sixth of the step, so steps of up to about six minutes keep saying "under a minute left" to the end. Passes on several threads that finish together report in the same poll, a few polls apart or a few seconds apart. Counted by their length, those short gaps barely move the usual gap, so the group counts as the long gap before it; and each report's progress is taken as made over its own gap or the usual gap, whichever is longer, so the group does not make the pace read fast. (A fixed window, first for the same poll and then for a second after a group's first report, missed groups spread a little wider: four passes 1.1 s apart every 20 s brought the usual gap down to 3.5 s and the swing back.) With a fixed 10 s pause, a steady job that reports every 20 s swung by about ±10 min at an hour left, rising at every gap and dropping back at every report; with the scaled pause it counts down steadily, to within one gap of the time left. Nothing else smooths it: a second smoothing of the shown figure, tried on the recorded traces, pulled it low again.
3. **Warm-up.** Nothing before 10 s into the job (`TIME_LEFT_WARM_UP`) or 2 % of the figure (`TIME_LEFT_MIN_FRACTION`). After it the estimate is always shown while the job runs.
4. **How good it is.** It is only as even as the figure. Over the polls with a tenth of the run or more left, the estimate over the time really left had a median of 0.65 on the blisk at 4 threads and 1.12 at 1 thread, and was within a factor of 2 in 175 of 313 and 441 of 1,049 of those polls; its words were right in all 313 (that run is under a minute) and in 198 of 1,049. On the 11 s baluster it first shows at 10 s, in the last tenth of the run, reading "under a minute left". The time constant and the pause were chosen by replaying the recorded traces of four blisk runs (two at each thread count) through the rule with each value: 60 s and 10 s were the only pair no worse than the plan's rule on any trace, in the median's distance from 1, in the polls within a factor of 2 and in the polls whose words were right, and better in the polls within a factor of 2 on every trace. On the 1-thread blisk the estimate still starts short (roughing fills half the figure in seconds), rises past the time really left during the 36 s stand-still inside finishing, and falls back when the simulation's share passes in seconds; that unevenness is the figure's own (OI-890), and the owner's check decides whether weights are needed. Other rules were tried and dropped:
   - **The pace over the whole run** (the plan's rule, built first): replayed on the same two traces, medians 0.53 and 0.58, within a factor of 2 in 97 of 314 and 351 of 1,050 polls, words right in 314 and 161.
   - **The pace of the latter half of the job so far:** about 10 times too long on the blisk runs (median 11 at 1 thread), with its words never right.
   - **Shown only while the pace was steady** (the latter half and the last quarter each within a factor of 2 of the whole): it hid the estimate until the last seconds of every run (first shown at 135 s of 147 s), and withdrew it during every silent stage, so it flickered off between reports.
5. **Wording.** Always "about", rounded up in every band, more coarsely the longer it is: "under a minute left", "about 3 min left" (whole minutes under 10 min), "about 25 min left" (5 min steps under an hour), "about 1 h 20 min left" (10 min steps). The Jobs tab's tooltip says it is an estimate from the progress so far, that it can rise or fall, and that it changes nothing that is made (NFR-12: it says nothing about whether the G-code is safe to run).
6. **Exact STEP contact (OI-1720).** No rule of its own: the estimate is shown from 10 s into the run. An operation with Exact contact is slow from its first stage, so the estimate rises towards its time as that stage goes on. When it follows quick operations it starts short and rises. OI-1720 stays open until the check pack's Exact contact run.
7. **None after the job.** A job that has finished, failed or been cancelled has no estimate.

### Step 5: where it is shown, and the host API

- **Status bar:** "Generating… 42 %, about 3 min left: Generating 'Roughing'" (decision 0218 item 4's text, with the estimate after the percentage); the status bar's tooltip names the estimated time left.
- **Jobs tab:** after the elapsed time, muted, with the tooltip above.
- **Command line:** `regenerate` and `simulate` show "Generating… 42 %, about 3 min left" on standard error, rewritten in place and cleared at the end, only when standard error is a terminal, so a script's output is unchanged. It waits on the job's result between reads rather than sleeping, so the `simulated in` time is the run's own on a terminal as off one.
- **Host API (INT-04).** The plan named an optional default method on the host progress API. As built, the library's `ProgressSink` is **unchanged**: the estimate is made from the reports a host already receives, so a library method would have no caller in the libraries and a host using only the library family can fold its own reports into the same type. The addition is in `openchuck-app`, and only adds: `TimeLeft` (`observe`, `at`), `JobLog::time_left`, `time_left_at` and `time_left_text`, `JobLog::update_at` (made public, for a host on its own clock), `JobHandle::wait_for` (the result within a timeout, so a host that shows progress while it waits gets the result at once), the free function `time_left_text`, the constants `TIME_LEFT_WARM_UP`, `TIME_LEFT_MIN_FRACTION` and `TIME_LEFT_NOTE`, and a re-export of `Progress` for `Event::JobProgress`. Existing hosts compile unchanged; the library family's API does not change, so no version bump (decision 0048).
- **Determinism (GC-07, NFR-06).** The estimate only reads the progress events; a run whose events are folded and estimated at every poll gives the same G-code bytes as one that is only waited for.

## Verification

Environment: the cloud container (Linux, 4 cores), debug builds, `cargo nextest`. Branch from `main` 26fd395.

- **Hand-computed times** (`req_sim_08_*`): `openchuck-types` `timing::tests` (a single turn, a speed change, a reversal, a steady turn split into moves, a move too short for its ramps, short moves alternating in speed, a tool change, no limit, a bad limit); `openchuck-sim` `timing::tests::req_sim_08_time_per_operation_and_in_total_by_hand` (three operations, two setups, three tool changes, 44 s) and `req_sim_08_req_gc_07_the_estimate_is_deterministic`; `openchuck-post` `machine_program::req_gc_06_req_sim_08_the_operation_comment_gives_the_estimated_time` (24 s and 4 s, moves unchanged).
- **On a project run:** `openchuck-app` `posting::req_sim_08_req_set_08_req_gc_06_the_estimate_adds_the_profiles_values` (the summary, the run estimate and each G-code comment agree with the group rule; only comments change).
- **Format:** `openchuck-project` `setup::req_set_08_req_sim_08_req_prj_04_time_estimate_values_need_project_schema_32` and `machines::tests::req_set_08_req_sim_08_the_time_estimate_values_need_profile_schema_9`; `openchuck-types` `data::req_set_08_req_sim_08_a_profile_can_give_a_rotary_acceleration_and_a_tool_change_time` and `req_nfr_07_a_bad_rotary_acceleration_or_tool_change_time_is_refused`.
- **Surfaces:** `openchuck-app` `machining_time::tests::req_sim_08_the_basis_says_what_the_estimate_includes`, `operation_summary::line_tests::req_sim_13_req_sim_08_the_line_names_the_five_values_and_the_estimate`, `output_options::req_gc_12_req_sim_08_times_come_from_the_toolpath_and_are_labelled_as_estimated`; `openchuck-ui` `inspector_layout_tests::req_sim_08_req_nfr_04_the_tree_keeps_the_estimated_times_between_repaints` `req_sim_08_the_tree_marks_an_estimate_that_no_longer_holds` and `req_sim_08_the_result_summary_marks_an_estimate_the_machine_values_changed`; `openchuck-app` `overview::req_sim_08_req_set_08_the_estimate_values_leave_the_paths_up_to_date`; the setup sheet snapshots (`testdata/golden/setup_sheet/`) re-blessed for the new column, Job rows and Notes.
- **Golden G-code** is unchanged: the built-in profiles give neither value.
- **Not verified:** the tree, inspector and Results layout in a running window at 280 to 520 px (the narrowest-inspector test of the Results block passes); the model against a timed run on a machine (OI-2361); the command line's lines end to end (their text is unit-tested).

## Verification (steps 3 to 5)

Environment: the cloud container (Linux, 4 cores), `main` at `86e6f40` plus this change; tests in debug builds with `cargo nextest`, measurements in a release build.

- **The estimate** (`crates/openchuck-app/src/jobs.rs`, `jobs::tests`): `req_ui_09_no_time_left_before_the_warm_up`, `req_ui_09_the_time_left_converges_on_a_steady_job` (70 s left at 30 s of a steady 100 s job, to 0.01 s, counting down between reports), `req_ui_09_the_time_left_rises_on_a_slowdown` (rises at a quarter of the pace and through a minute's stall, counts down with the clock in a 3 s pause, falls when the pace returns), `req_ui_09_a_quick_first_operation_stops_deciding_the_estimate` (a quarter of the figure in 60 s, the rest over 3,240 s: within 5 % of the time left 15 min in, where the pace over the whole run gives under half), `req_ui_09_the_time_left_counts_down_between_steps` (a steady hour-long job reporting every 8 s: never rises between steps), `req_ui_09_a_job_that_reports_seldom_counts_down_without_a_swing` (a steady two-hour job reporting every 20 s: from an hour left it never rises between reports and stays within 20 s of the time left; a 200 s stall still makes it rise), `req_ui_09_reports_that_arrive_together_count_as_one_gap` (the same job with four reports together every 20 s: the usual gap is 20 s, no rise between bursts, within 20 s of the time left), `req_ui_09_reports_read_a_few_polls_apart_count_as_one_gap` (the same four reports read in four polls 0.2 s apart: the usual gap is 18 to 20 s, no rise between bursts, within 20 s of the time left), `req_ui_09_passes_that_end_seconds_apart_count_as_one_gap` (the four passes ending 1.1 s apart every 20 s: the usual gap above 12 s, no rise between groups, within a minute of the time left at an hour), `req_ui_09_a_long_first_gap_does_not_count_down_to_nothing` (first report at 60 s at half done, then silent to 300 s: never nothing, higher at the end), `req_ui_09_a_long_last_step_counts_down_without_going_back_up` (steady jobs with 90 s and 5 min steps: once "under a minute left", it stays so to the end, and never reads nothing), `req_ui_09_a_long_silent_stage_keeps_the_time_left_and_lets_it_rise` (8 min into a job, 2 min with no report: shown every second, never counted down to nothing, higher at the end), `req_ui_09_an_uneven_figure_gives_an_estimate_that_corrects_itself` (half the figure in 8 s then 0.05 % a second: shown from 10 s, five times higher by 120 s), `req_ui_09_no_time_left_after_cancel`, `req_ui_09_the_bar_never_goes_back_while_the_time_left_rises` and `req_ui_09_the_time_left_is_worded_as_an_estimate` (rounded up in every band: 89 s is "about 2 min", 9 min 20 s "about 10 min"); `req_nfr_04_wait_for_hands_the_result_over_as_soon_as_it_is_there`.
- **Output unchanged:** `posting::req_ui_09_req_gc_07_the_g_code_is_byte_identical_with_the_time_left_estimate_on_or_off` (`crates/openchuck-app/tests/posting.rs`).
- **Command line:** `tests::req_ui_09_the_terminal_line_gives_the_percentage_then_the_time_left_and_is_cleared` (`apps/openchuck-cli/src/main.rs`) runs the terminal loop on a stepped clock with a captured writer: the percentage alone within the warm-up, "Generating… 20 %, about 2 min left" after it, the line cleared at the end, all of it on the writer given (standard error).
- **Measurement:** the table in *Step 3*, from `cargo run --release -p openchuck-app --example progress_trace -- <project or STL> [THREADS]`, judged over the polls with a tenth of the run or more left (near the end "under a minute left" is right whatever the estimate). With the retuned rule the estimate was shown from 10.0 s on every run: in none of 100 such polls on the 11 s baluster (10 s is in its last tenth), 313 of 413 on the 46 s blisk at 4 threads and 1,049 of 1,149 on the 128 s blisk at 1 thread. On the two blisk runs the estimate over the time really left had medians of 0.65 and 1.12 (ranges 0.25 to 7.58 and 0.06 to 11.42), was within a factor of 2 in 175 of 313 and 441 of 1,049 polls, and its words were right in 313 of 313 and 198 of 1,049. The plan's rule, replayed on the same recorded traces, gave medians of 0.53 and 0.58, within a factor of 2 in 97 and 351 polls, words right in 314 and 161; the time constant and the pause were chosen by replaying the traces of these two runs and of the two earlier ones the same way (*Step 4* item 4), and the rules dropped there were measured the same way. The summaries are in [`docs/archive/0751-progress-and-predicted-time-plan/`](../archive/0751-progress-and-predicted-time-plan/).
- **Not verified:** the status bar and the Jobs tab in a running window (their text is built by the same functions the tests check); the command line's line on a real terminal (the loop is tested with a captured writer; the rewriting in place was not watched); the reference laptop (OI-890) and an Exact contact run (OI-1720), both in the owner's check pack `owner-checks/1001-progress-and-time-left` on the `owner-checks/packs` branch; UI frame gaps under NFR-04 were not measured, the estimate being a few arithmetic operations per running job per frame.

