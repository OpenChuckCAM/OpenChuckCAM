# 0751: Plan for progress reporting and predicted time (plan only)

- **Status:** Accepted by the project owner on 11 Dec 2026. Originally: Proposed by lane progress-time on 6 Dec 2026. Plan only: nothing is built, and nothing here changes a requirement or the architecture.
- **Number:** 0751, the next free number across `main` and the unmerged branches (0750 the highest). No schema number, no spike.
- **Open items:** OI-890 and OI-1720 are open and are what this plan would settle; no new item.
- **Requirements:** UI-09, INT-04, NFR-04, SIM-08 (P2), SET-08, GC-06, GC-12.
- **Amends:** nothing yet. If accepted, it would amend [decision 0218](0218-one-progress-figure-and-the-job-in-the-status-bar.md), whose "time-based estimates: not chosen" would change for display only.

## Context

Decision 0218 gave one forward-only progress figure with equal shares per operation. It rejected time-based estimates because they change with the machine and can move back. OI-890 asks whether equal shares move enough on the reference laptop. OI-1720 notes that Exact STEP contact can take about 31 times longer and the application gives no estimate. SIM-08 (machining time per operation and in total) is not built; the IR carries segment duration, so it costs little.

"Predicted time" means two things: how long the machine will cut (SIM-08), and how long the software will take to finish the running job.

## Plan

1. **Owner decisions (this record).** Whether to build both kinds of estimate; whether a smoothed run-time estimate may reverse 0218's rejection, for display only; which comes first.
2. **Machining time (SIM-08).** Per-operation and total time from IR feeds, rapids, tool changes and the optional rotary acceleration limit (SET-08). Show it in the operation tree, the Results tab, GC-06 comments and the GC-12 setup sheet. Deterministic (GC-07, NFR-06). Independent of the rest, so it can land first.
3. **Progress weights (OI-890).** Measure equal shares against real time on the reference laptop and the blisk and carving examples. If the bar stalls, weight shares by cost hints known beforehand (strategy, pass count, Exact contact), keeping the forward-only rule and the library API unchanged.
4. **Time remaining while a job runs.** In the `openchuck-app` job manager only, behind the existing `ProgressSink`: elapsed time over fraction done, smoothed, shown only after a warm-up, rounded ("about 3 min left"), free to rise and fall, worded as an estimate and never a promise (OI-1720). For Exact STEP contact, use the first stage's rate to warn early. Never feeds back into output.
5. **Surfaces.** Status bar, Jobs tab and the command line; an optional default method on the host progress API (INT-04), so existing hosts compile. A non-breaking addition; otherwise bump per decision 0048.
6. **Tests, named by requirement ID.** `req_ui_09_*`: no estimate before warm-up; converges on a constant-rate job; rises on a slowdown; none after cancel; the bar still never goes back. `req_sim_08_*`: hand-computed times. Output byte-identical with estimates on or off. UI frame gaps stay within NFR-04.
7. **Docs and registers.** User guide and release notes with each pull request; amend 0218; close or update OI-890 and OI-1720. Nothing is stored in the project file, so no schema number.

Size: one record, then two or three pull requests (SIM-08; weights; run-time estimate and surfaces).

## Verification

Not applicable: no code changed. The facts above were read from `docs/requirements.md`, `docs/architecture.md`, decision 0218, `docs/open-items.md` and `crates/openchuck-app/src/jobs.rs` on `main`.
