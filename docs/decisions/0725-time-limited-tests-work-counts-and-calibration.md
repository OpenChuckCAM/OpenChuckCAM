# 0725: time-limited tests check counted work where it can be counted, calibrated against the time it stands for; the rest keep a time check that a coverage build only prints (lane CI-HYGIENE)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane CI-HYGIENE on 29 Nov 2026, built to the owner's answers of 29 Nov 2026 to the timing questions (Q1 C, Q2 A, Q3 A, Q4 B, Q5 A and Q6 A), relayed by the coordinator.
- **Number:** 0725, assigned by the coordinator on 29 Nov 2026 from the lane's allocation 0721 to 0727. No schema number.
- **Open items:** OI-2291 (the owner's acceptance; opened and closed on 29 Nov 2026); OI-2292 (the hosted runner's calibration values, still to measure from the first nightly run; open); OI-2031 updated.
- **Date:** 29 Nov 2026.
- **Lane:** CI-HYGIENE, branch `claude/lane-ci-hygiene-timing`, from `main` at `d9fd5dd`.
- **Issues:** #700 (OI-2031), #666 (and its duplicate #1015), #669, #170.
- **Requirements:** NFR-03 and NFR-04, and UI-04 and UI-09. The figures come from the decisions the tests cite:
  - [0036](0036-slice-13-simultaneous-finishing.md) and [0066](0066-slice-11b-brep-selection.md): a pick at most 1 ms at the 95th percentile, its hierarchy built in at most 2 s;
  - [0022](0022-sp-6-simulation-stock.md) item 4 and [0025](0025-slice-7-simulation.md): the reference simulation in 30 s on 4 threads and 120 s on 1, in 256 MB;
  - [0040](0040-slice-9-display-and-playback.md) item 8: a poll gap under 17 ms, and a cancel within 2 s;
  - [0509](0509-flute-length-against-the-deepest-cut.md): the flute check's bounded work.

  No requirement changes. `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [decision 0025](0025-slice-7-simulation.md). The budget test is no longer ignored: it runs in the nightly `long` profile as below, and the hand run in release stays. `docs/ci-performance.md` gains the rule for time checks.

## Context

The nightly coverage run builds everything with instrumentation, which makes the same work 6 to 11 times slower. It had failed on 16 of 18 nights (OI-2031). Some of those failures came from tests that assert a time:
- `helical_faces` asserted a 5 s limit; it took 5.9 s instrumented, and 162 s in one run (#666);
- the million-triangle edge-picking test failed once on a loaded pull-request runner (#669).

The time limits stood for figures in decisions. Under instrumentation, or on a loaded runner, they failed with no fault in the code.

## Decision: the owner's answers

**Q1 C, calibration on both machines.** A counted work unit has two calibrations:
- **The reference figure.** This is the owner's machine, measured once with the command below, on an idle machine, in release, uninstrumented: `cargo run --release --locked -p openchuck-geom --example pick_calibration`. The owner sends the printed table; this record then gives the values and names the machine, as "the owner's reference machine" with the CPU and OS the owner reports.
- **The CI check.** The hosted Ubuntu runner's own value, measured by the nightly calibration check.

The owner's figures were measured on 29 Nov 2026 (below). The runner's values wait for the first nightly run (OI-2292).

**Q2 A, margin ×2.** A work limit is the decision's time divided by the time per unit, divided by 2. The nightly check flags a unit that takes more than twice its recorded time.

**Q3 A, a work bound alone where the decision gives work, not time.** Decision 0509 gives work, so the flute checks assert at most 2 × `STEP_BUDGET` = 512 stock readings per step, with no time check. The steps are cut as the check cuts them: 0.5 mm, 0.5 degree. The 2 is one budget of halvings plus the readings at a step's own places.

**Q4 B, the simulation budget also runs nightly.** The reference simulation runs in the nightly `long` profile, uninstrumented, on the hosted runner (about 62 to 72 s in that build).
- Its times go through the calibration check, so drift beyond ×2 flags through the same issue and does not fail the night.
- The 256 MB limit and the equal results at 1 and 4 threads are asserted as before. The memory was 27.1 MB, stable.
- The hand run in release still asserts 30 s and 120 s (decision 0025).

**Q5 A, the refusal tests keep today's checks.** No library counters. Each refusal test checks that the refusal names its limit constant, and the deviation test also checks its memory peak. Their time limits are hang guards, `openchuck_testkit::hang_limit`, ten times longer under `cfg(coverage)`.

**Q6 A, a time check where the work cannot be counted, or is too little to stand for the time.**
- `openchuck_testkit::calibration::assert_time_budget` asserts the time, except in a coverage build, where it prints it.
- These tests run alone in their share: `threads-required = "num-cpus"` in `.config/nextest.toml`.
- The cancel test also keeps its load-independent check: the worst stop is under a quarter of the whole run.
- No hierarchy-walk traversal of our own, and no change to `JobContext`.

## Every time-limited test and its treatment

| Test | Before | Now |
| --- | --- | --- |
| geom `pick` `req_ui_04_picking_a_million_triangles_stays_within_its_budget`: build, p95 pick | ≤ 2 s, ≤ 1 ms (×5 on CI) | Time (Q6): a pick makes about 2 counted ray–triangle tests at 668 ns each on the owner's reference machine, the rest being parry's hierarchy walk, which is not exposed. Runs alone. |
| geom `pick` `req_ui_04_picking_edges_of_a_million_triangle_part_stays_within_its_budget`: the model's rims, build and p95 | ≤ 2 s, ≤ 1 ms (×5 on CI) | Time (Q6): 3 units a pick is too little work to stand for the time. Runs alone. |
| the same test: the rough scan, build | ≤ 2 s (×5 on CI) | Time (Q6). |
| the same test: the rough scan, p95 pick | ≤ 1 ms (×5 on CI) | **Work**: at most 6,379 boxes and segments tested at p95 (1 ms ÷ 78.37 ns ÷ 2, the owner's reference machine). Now 679. |
| path `flutes` `req_tl_04_req_nfr_07_stock_flush_with_the_flutes_is_settled_in_bounded_work` (two checks) | < 1 s each | **Work** (Q3): ≤ 512 readings per step. Now 1 to 23. |
| path `flutes` `req_tl_04_req_nfr_07_a_cut_exactly_at_the_flutes_is_read_in_bounded_work` | < 1 s | **Work** (Q3): now 401 readings over 200 steps. |
| path `helical_faces` `req_nfr_07_req_tl_04_a_free_end_flush_with_the_flutes_on_round_stock_is_faced` | < 5 s | **Work** (Q3): now 4,915 readings over 14,973 steps (#666). |
| path `helical_faces` `req_nfr_07_a_stepdown_that_would_make_too_many_points_is_refused`, `..._the_point_limit_beside_an_end_counts_the_arcs_own_work` | < 60 s | Hang guard, `hang_limit(60)` (Q5). |
| path `brep_enclosure` `..._too_large_to_bound_...`, `..._too_many_pieces_...` | < 20 s | Hang guard, `hang_limit(20)` (Q5). |
| path `face_flow` `req_op_28_req_nfr_07_an_outline_needing_too_many_levels_is_refused` | < 20 s | Hang guard, `hang_limit(20)` (Q5). |
| sim `deviation_bounds` `req_nfr_07_req_sim_07_a_surface_too_fine_to_compare_...` | < 10 s, peak < 1 MiB | Hang guard, `hang_limit(10)`; the memory peak is kept (Q5). |
| sim `budget` `req_sim_03_req_nfr_04_reference_job_meets_the_budget` | ignored; ≤ 30 s / 120 s in release by hand | Nightly `long`: calibration check of both times (Q4); by hand in release: asserted. 256 MB asserted in both. |
| app `playback` `req_ui_09_req_nfr_04_polling_a_running_job_never_blocks_the_interface_thread` | p95 < 17 ms | Time (Q6): a poll does no countable work. Runs alone. Its 120 s loop guard is a hang guard. |
| app `playback` `req_ui_09_cancel_stops_a_run_within_two_seconds_and_leaves_no_partial_result` | < 2 s, and worst < whole ÷ 4 | Time (Q6) for the 2 s, plus the kept relative check. Runs alone. |

Hang guards in the UI tests use `testing::wait_limit` (decision [0721](0721-ci-setup-and-test-wait-limits.md)). Tests that only print a time are unchanged:
- sim `simulation` `req_sim_07_finer_resolution_...`;
- app `step_strategies`.

## The calibration values

**Reference: the owner's reference machine (release, idle, uninstrumented).** Windows 11 Home, Intel Core i5-8265U, 32 GB RAM at 2400 MT/s. Measured by the owner with `pick_calibration` on 29 Nov 2026 (relayed by the coordinator).

| Workload | Unit | ns per unit, median (fastest to slowest of 5) | Units per pick, p95 / most |
| --- | --- | --- | --- |
| surface pick, benchmark model | ray–triangle test | 668.31 (486.91 to 707.81) | 2 / 2 |
| edge pick, model rims | box or segment tested | 79.00 (76.07 to 103.84) | 3 / 3 |
| edge pick, rough scan | box or segment tested | 78.37 (75.38 to 80.68) | 679 / 723 |

- The rough scan's work limit is 1 ms ÷ 78.37 ns ÷ 2 = 6,379 boxes and segments tested at p95. Its p95 count, 679, is under it by a factor of 9.4.
- The units per pick are the same as on the lane's container, as they should be: the count does not depend on the machine (NFR-06).
- The surface pick's spread (487 to 708 ns) is wider than the edge rows', but it sets no threshold. The surface pick keeps a time check (1 ms at p95) and has no work count: with 2 tests a pick, the fixed cost of a pick and the timer's noise dominate. Even the slowest, 708 ns × 2 or about 1.4 µs a pick, is some 700 times under the budget. The nightly drift check covers only the edge unit.

**For comparison: the lane's 4-core cloud container** (release, 29 Nov 2026; not the reference machine):

| Workload | Unit | ns per unit, median (fastest to slowest of 5) | Units per pick, p95 / most |
| --- | --- | --- | --- |
| surface pick, benchmark model | ray–triangle test | 516.26 (489.99 to 1102.12) | 2 / 2 |
| edge pick, model rims | box or segment tested | 43.82 (43.76 to 51.15) | 3 / 3 |
| edge pick, rough scan | box or segment tested | 70.31 (68.86 to 73.34) | 679 / 723 |

**Hosted runner (the nightly `long` profile's build).** These are pending the first nightly run, which prints them; they are recorded in the tests (`RUNNER_NS_PER_EDGE_UNIT` in `tests/pick.rs`, `RUNNER_SECONDS` in `tests/budget.rs`) and here (OI-2292). On the lane's container the same build gave:
- 246.6 to 267.1 ns per edge unit;
- 15.8 to 23.2 s on 4 threads and 46.0 to 48.2 s on 1 thread for the reference simulation.

## The nightly flag

- **The check.** In the nightly long-tests job, the calibration checks run with `OPENCHUCK_CALIBRATION_REPORT` set:
  - `pick` `calibration::req_ui_04_work_units_keep_their_calibrated_time`;
  - the budget test.

  Each prints its measured value. Drift past ×2 adds a row to that file. A check never fails on drift.
- **Reporting.** A step after the tests sets the job output `drift` and puts the rows in the job summary.
- **The issue.** A new job, `calibration-drift`, needs long-tests, builds nothing and takes about 10 s. It fails only when `drift` is true, and so it is the only job that goes red for drift. The existing issues job lists it, `calibration-drift|Calibration drift|...`, so the nightly-issue action keeps one issue: it comments while the drift lasts and closes the issue on a clean night.
- **Other failures.** A failing long test still fails long-tests and its own issue, as before; the action keys an issue per job, so neither masks the other.
- **A manual run.** `only: long-tests` runs both jobs.
- **Leaving the coverage runs.** The two calibration checks are left out of the pull-request, coverage and coverage-full profiles: their times say nothing instrumented, and the budget would run for minutes there.

## Consequences

- **Runner minutes.** About 10 s a night for `calibration-drift`, and about 1 to 1.5 min a night inside the long-tests job for the two checks. No job is added to a pull-request run.
- **Pull-request runs.** The four time-kept tests each hold their share's cores while they run, about 8 s in all.
- **Library API.** `openchuck-geom` gains `MeshPicker::pick_counted`, `EdgePicker::pick_counted` and `PickWork`. openchuck-geom is not in the published library family. The library family is unchanged.
- **Test support.** `openchuck-testkit` gains `calibration`, `picking` and `hang_limit`. It is test-only.

## Verification

Environment: the lane's cloud container, Linux x86-64, 4 cores, Rust 1.97.0, cargo-nextest 0.9.152.

- **Fail-first, Q3.** With the pre-fix behaviour put back into `flutes::between` for the run (no budget, and the bound growing with the whole reach or with a turn on round stock), each work-bound test failed:

  | Test | Readings | Steps | Per step |
  | --- | --- | --- | --- |
  | cut at the flutes | 157,286,201 | 200 | about 786,000 |
  | flush straight cut | 15,728,621 | 20 | – |
  | helical free end flush | 283,116,115 | 14,973 | about 18,900 |

  The library was then restored unchanged.
- **Counts.** `req_ui_04_req_nfr_06_a_pick_counts_the_same_work_every_time`: the counts are the same on every run, and the hits are unchanged.
- **The drift path, end to end.** With the recorded edge value set to 1.0 ns for one run and `OPENCHUCK_CALIBRATION_REPORT` set, the check wrote `| edge pick, rough scan: a box or segment tested | 1.000 ns | 267.120 ns | x2 |` and passed. The value was then restored to pending.
- **Long profile.** The budget ran in 61.9 s (15.8 s on 4 threads, 46.0 s on 1, 27.1 MB), with both times pending. The pull-request profile lists neither check; the long profile lists both.
- **Tests.** The geom, testkit and app playback tests pass (65). The flutes and helical_faces tests pass (110). The six refusal tests pass, in 0.01 to 2.9 s. `cargo clippy --workspace --all-targets` gives no warning.
- **The owner's reference run.** On the owner's reference machine (Windows 11 Home, Intel Core i5-8265U, 32 GB RAM at 2400 MT/s), `cargo run --release --locked -p openchuck-geom --example pick_calibration` printed the table in *The calibration values* (29 Nov 2026, relayed by the coordinator). The rough scan's limit in `tests/pick.rs` was set from it (78.37 ns, 6,379 units), and the pick tests pass with it. The edits to this record (the owner's reference-run values) were accepted by the project owner on 30 Nov 2026, relayed by the coordinator (decision 0049).
- **Not verified here:**
  - the nightly workflow itself (it runs on `main` only; the first night after merge shows the runner values and the flag path);
  - a coverage run of the whole suite (nightly).
