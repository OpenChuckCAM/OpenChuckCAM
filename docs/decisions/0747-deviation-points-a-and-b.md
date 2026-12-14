# 0747: Generate current deviation data, points A and B, the compact form and a memory cap (SIM-04, SIM-05, NFR-04, NFR-07; issue #454; lane SIM-UX, A1b)

- **Status:** Accepted by the project owner on 6 Dec 2026. Originally: Proposed by lane SIM-UX. It builds the rest of the project owner's decisions of 26 Nov 2026 on deviation data, relayed by the coordinator (decision 0049), which [decision 0740](0740-only-the-final-cut-part-is-coloured.md) (accepted) left as OI-2352: the owner's option Y ("Generate current deviation data"), points A and B, the compact form with refinement on screen, and the cap "Memory for deviation data". The owner has not yet reviewed this record.
- **Date:** 5 Dec 2026.
- **Requirements:** SIM-04 (the stock at any point of the program), SIM-05 (the deviation colours), NFR-04 (never block, use the cores and the memory well), NFR-07 (a memory cap, never a crash), NFR-06 (the same colours at any thread count).
- **Amends:** [decision 0238](0238-simulate-display-and-operation-navigation.md) item 4 and [decision 0322](0322-simulate-playback-frame-cost.md) item 8, as decision 0740 did: deviation values on the cut part are now those of a measurement made for that stock (the end of a setup's program, or a point the user generated), never of another stock projected onto it. Rewords the line under "Deviation colours" from decision 0740 item 7 ("Colours show the finished result at the end of the program.") to say what has data. Edits the [UI specification](../ui-design/ui-specification.md) sections 11.5 (the points, the lozenge texts, the scale), 13 (the setting) and 16 (the keys "[" and "]").
- **Open items:** closes OI-2352. Adds OI-2354 (what this record leaves for later) and OI-2355 (the owner check below).

No project schema number: the setting is a per-user settings field read as its default from an older file. No library-family change. Record number 0747 taken as the next free one across `main` and the unmerged branches (0746 is on a branch).

## Context

Decision 0740 colours only the cut part at the end of a setup's program. The owner asked for a way to see the deviation at any other move: a fresh comparison of the stock there with the finished part (option Y), with two such results kept to compare, and a memory cap so that held results cannot grow without limit.

## Decision

1. **"Generate current deviation data"** (a button in the playback dock, in a row "Deviation data:" under "Go to move"). `Application::start_current_deviation(playback, cursor)` takes the stock at the live cursor (a pause in the middle of a move included, so the point is found where the cut part on screen is, and its chip returns to exactly that cursor), reads the setup's part as the run did (a part file changed since the run is refused, decision 0492), builds the same deviation target (the part with the setup's held regions and tabs), runs `compare_classified` of the stock against it, builds the sample index of that comparison, and holds the result. It is a job ("generate deviation data", Jobs tab) and a stopped one holds nothing. The comparison has no reach classes (the enclosed and too-small classes of the run's comparison, which need the tool and a longer search): generated data has overcut, on the surface, material left and not measured only (OI-2354).
2. **Two points, A and B.** The result takes the free place, A first; with both held, a third replaces the older one (the one held first). A × on a chip lets that point go first, so both can be kept. A new toolpath run discards both: they live in the `StockPlayback`, which a run replaces. Generating turns Deviation colours on, since the user asked to see them.
3. **The compact form.** A held point keeps its comparison's sample index and its cut part coloured by whole triangles, with no picker (`StockSurface` with the picker off): the form of a frame shown while playing. `start_held_surface(playback, mark, refine)` gives it.
4. **Refinement on screen.** When the cursor stands on a held point and playback is still, the compact form is shown at once and then the full form (faces across a band's edge in pieces, and the picker for the probe) is made under the lozenge ("Refining the colours… N%", no Stop). The full form is not kept: it is dropped when the cursor leaves, and made again from the samples when the cursor returns.
5. **"Memory for deviation data"** (Settings > Simulate): 1,024 MB by default, 128 to 8,192 MB in steps of 128, a per-user setting. The points hold their samples and compact cut parts within it. Past it the older point's compact form is let go first, then the newer's, so the points keep only their samples and are coloured again, the same, when shown (the compact form is kept again only when the cap allows). The samples themselves are always kept, so the cap bounds the memory the compact forms add; a very small cap does not refuse a point. Lowering the setting applies to the points held at once.
6. **Controls.** Chips "A · move 9,946" and "B · move 20,311" jump to their point; "[" goes to A and "]" to B while no text field has the keyboard; the position bar carries an A and a B mark. The button's tooltip says what it does and that a new run discards the points.
7. **Colour scale.** On a held point the scale's title reads "Point A · move 9,946 · measured against the finished part"; at the end of the program "Cut part at the end · measured against the finished part" (decision 0740). Under the scale, for every colour scale: "0: on the finished surface (within ±0.100 mm); above 0: material still to remove; below 0: cut under the finished surface". At a move with no data the cut part is plain and the line under Deviation colours says "No deviation data at this move. Use Generate current deviation data to measure it; points A and B and the end of the program have it."
8. **The lozenge** (the states of decision 0740 item 5 and these): "Preparing deviation colours… N%" (the sample index, made when first needed and while the user waits), "Colouring the cut part… N%" (the final cut part), "Generating deviation data at this point… N%" (with Stop) and "Refining the colours… N%". Stop on a point being generated cancels that point only and leaves Deviation colours as they are; Esc does the same under the rule of decision 0740. Stop on the colouring of the final cut part still turns Deviation colours off.
9. **Background preparation** is as decision 0740 item 6 (one thread, outside the job pool, stopped by anything else, even with colours off, the setting "Prepare deviation data in the background"). Generation by the user is a foreground job and takes every thread.

## Alternatives considered

- **Keep three or more points.** Rejected by the owner's decision: two points, and a third replaces the older.
- **Hold the full form.** About 400 MB on the baluster for the final cut part alone; the compact form with refinement on screen is the owner's choice, and the cap exists for it.
- **Classify reach for a generated point.** A larger search for each point; left to OI-2354.

## Consequences

- `openchuck-app` (not semver-checked): `stockplay::Mark`, `DEFAULT_DEVIATION_MEMORY`, `Application::start_current_deviation`, `start_held_surface`, `StockPlayback::held_cursor`, `mark_at`, `release`, `compact_kept`, `deviation_bytes`, `set_deviation_memory`, `index_built`; `SimulateSettings::deviation_memory_mb` and `DEVIATION_MEMORY_MB`. The crate's changelog says so.
- `openchuck-ui`: the "Deviation data:" row, the marks, "[" and "]", the lozenge states, the scale title and rows, the setting.
- User guide: *Simulation and deviation colours*, *Settings* and *Keyboard and shortcuts*; the release notes.

## Not built, kept as OI-2354

The held points dimmed while the run is out of date, and kept when a new run shares the comparison (they are discarded with the playback); reach classes on a generated point; the lozenge's Stop reached by Tab after the view toolbar as its own stop (it is a button of the shell's view overlay as in decision 0740).

## Owner check

On your laptop, with the baluster tutorial project (a copy), Simulate it once.
1. Go to the middle of the program (drag the playhead), press **Generate current deviation data**. Expect the lozenge "Generating deviation data at this point… N%" after 0.3 s if it lasts, then the cut part coloured, a chip "A · move N", a mark A on the position bar and the scale titled "Point A · move N · measured against the finished part".
2. Go elsewhere: the cut part is plain with the line "No deviation data at this move…". Generate at a second place: chip B. Generate at a third: it replaces the older (A). Press × on a chip first and generate again: the other chip stays.
3. Press "[" and "]": the playhead goes to A and B. Click a chip: the same.
4. Start Generate and press Stop (or Esc): no point is held and Deviation colours stays ticked.
5. Settings > "Memory for deviation data": set it to 128 MB, go to a point: it is coloured again (a short wait, "Refining the colours…" after the compact colours).
6. Play at 10× and at 100× across a point and say whether the cut part keeps up.

Generated G-code is always yours to check before running it on a machine; nothing here changes the G-code.

## Verification

Linux cloud container, 4 vCPU, no GPU; branch `claude/worker-brief-pending-03-xv9lcu`, from `6e14b84`.

**Tests, written from the owner's decisions before the code** (they did not compile against `main`, so they failed first by not building):
- `openchuck-app`: `playback::req_sim_05_a_fresh_comparison_at_the_cursor_is_held_as_point_a_then_b`, `playback::req_sim_05_req_nfr_06_a_held_point_is_coloured_compact_and_refined`, `playback::req_sim_05_req_nfr_07_past_the_memory_cap_points_keep_only_their_samples`, `playback::req_nfr_04_a_cancelled_generation_holds_nothing`, `stockplay::tests::req_nfr_04_a_stopped_generation_replaces_no_held_point` (the check is under the points lock), `settings::req_ui_15_req_nfr_07_the_deviation_data_memory_is_personal_and_bounded`.
- `openchuck-ui`: `playback_panel::tests::req_sim_05_generate_current_deviation_data_holds_points_a_and_b`, `req_sim_05_req_ui_09_stopping_a_point_cancels_that_point_only`, `req_sim_05_a_point_generated_mid_move_is_found_at_that_cursor`, `req_sim_05_a_plain_cut_part_asked_for_earlier_never_replaces_a_new_point`. The Stop and cancellation tests hold the generation at its commit with `StockPlayback::pause_point_commits`, so they do not depend on scheduling; `req_sim_05_two_points_at_one_cursor_stay_selectable` (the chip and `]` pick A or B at one cursor, the point last chosen being shown) and `req_sim_05_a_finished_capture_keeps_the_shown_cursor_and_hiding_clears_it`. `req_sim_05_releasing_the_shown_point_keeps_the_tool_with_its_surface` (the surface on screen keeps its cursor, so the tool stays with it, when its point is let go while the next surface is made). The two new jobs are in the Jobs list (`job_label`), so the lozenge shows their percentage.

**Not verified:** the GPU drawing and the lozenge, chips and marks on a real display (the owner check); the timing of a generation on the baluster (not measured: the tests use the small test project); play at 10× and 100× on a held point.
