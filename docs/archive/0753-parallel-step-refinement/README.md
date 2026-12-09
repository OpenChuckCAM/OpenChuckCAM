# Evidence for decision 0753 (issue #990)

Cited by [decision 0753](../../decisions/0753-parallel-step-refinement.md), Verification. Produced on 7 Dec 2026 in a 4-core cloud container (Intel Xeon @ 2.30 GHz), release build with `--features kernel-tests`, against `main` at fafe76b and this change.

- `refine_blisk.rs`: the timing harness. It was run as an example of `openchuck-app` (copied to `crates/openchuck-app/examples/`, with an `[[example]]` entry needing `kernel-tests`), with `OPENCHUCK_STEP_WORKER` pointing at the release `openchuck-step-worker` and `RAYON_NUM_THREADS` set. It times the first drop of a 3 mm flat end on the public blisk with refined placement at 0.003125 mm, which builds the refined tessellation.
- `blisk-new.txt`: this change at 4, 1, 2 and 3 threads. The `TIMING` lines came from temporary timers in `refine.rs` (not committed): the split points placed ahead and at their splits, the cumulative split and measure times, and a hash of every bit of the refined mesh and its errors.
- `blisk-main.txt`: `main` at 4, 1 and 2 threads, with the same hash line added temporarily.
