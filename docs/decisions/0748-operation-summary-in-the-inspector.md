# 0748: the operation summary in the operation inspector (#707, SIM-13)

- **Status:** Accepted by the project owner on 11 Dec 2026. Originally: Proposed on 6 Dec 2026. The summary is in the operation inspector, not the Results panel, as the owner agreed.
- **Number:** 0748, the next free number across `main` (6e14b842) and the unmerged branches (0747 the highest). No schema number, no spike.
- **Open items:** OI-2350 (tool-change time is in no estimate; open).
- **Date:** 6 Dec 2026.
- **Issues:** #707.
- **Requirements:** SIM-13 (P2); SIM-08 (programmed time against the estimate). Neither document is edited.

## Context

SIM-13 asks for a summary of each generated operation: moves, cut length, A travel, A unwinds and programmed time. The tool-load work shows the removal rate in the Results inspector. The agreed split: the operation summary is in the operation inspector; the Results inspector's removal-rate block belongs to the tool-load work; programmed time is SIM-13's, cutting time is the tool-load work's denominator (the time of the fed moves that remove material, from the same `Segment::duration`).

## Decision

1. **The values**, in `openchuck_app::operation_summary::OperationSummary`, from the run's toolpath groups of the operation (`Regeneration::operation_summary`):
   - moves: every segment;
   - cut length: the contact length of Cutting, Plunge, LeadIn and LeadOut moves;
   - A travel: the sum of the absolute change of A from each group's start pose through every segment;
   - A unwinds: the number of `rotary_reset_after` entries;
   - programmed time: the sum of the segments' durations, the figure the setup sheet and playback use.
2. **Where shown.** A "Result summary" grid in the operation inspector, between the error banner and Geometry, two by three large numbers. It is read from the latest run while that run holds moves of the operation, so it is hidden before the first generation. While the operation is stale it is dimmed, under "From the last generation; this operation has changed since" (UI-11). "Programmed time" has the tooltip "The moves at their programmed feeds; not the machine's real time" (decision 0028 item 3).
3. **Command line.** `regenerate` prints one `summary:` line per generated operation with the five values.
4. **Tool-change time** is in no estimate although SIM-08 says "and tool changes": OI-2350.

## Verification

- `req_sim_13_each_summary_value_is_the_sum_over_its_moves` and `req_sim_13_a_travel_starts_from_the_groups_start_pose` (hand-built toolpath), `req_sim_13_the_line_names_the_five_values`, and on a project run `req_sim_13_req_sim_08_programmed_time_is_the_playback_and_setup_sheet_figure` (`crates/openchuck-app/tests/posting.rs`).
- `cargo clippy` clean for `openchuck-app`, `openchuck-cli` and `openchuck-ui`.
- Not verified: the layout at 280 to 520 px in a running window.
