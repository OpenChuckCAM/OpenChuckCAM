# 0754: Playback checkpoints are spaced by replay time, about 0.25 s apart, within the playback memory (SIM-04, NFR-04, NFR-06; issue #1183)

- **Status:** Accepted by the project owner on 11 Dec 2026. Amendment 1 (the cut rate is learnt from short batches summed; the last sentence of item 3) is proposed on 17 Dec 2026 and is not yet accepted by the project owner. Originally: Proposed on 6 Dec 2026.
- **Date:** 6 Dec 2026.
- **Requirements:** SIM-04 (the stock at any point of the program), NFR-04 (never block, use the memory well), NFR-06 (the same stock at any thread count).
- **Issue:** #1183.
- **Amends:** accepted [decision 0322](0322-simulate-playback-frame-cost.md) item 5 and accepted [decision 0333](0333-playback-information-with-generation.md) item 1: the checkpoints inside an operation are no longer spaced evenly in moves "never closer than 1,000 moves"; the even spacing that fills the memory is now the closest they may be, and replay time spaces them within it. The setting, its range and its default, the copies that must be kept, the refusal when they do not fit and the budget a checkpoint may not pass are unchanged.
- **Open items:** none opened or closed.

No project schema number, no setting and no library-family change (`openchuck-sim` and `openchuck-app` only). Record number 0754 taken as the next free one across `main` and the unmerged branches (0752 is on `main`, 0753 on a branch).

## Context

A jump in playback replays the simulation from the nearest checkpoint before the point asked for. Decisions 0322 and 0333 space the checkpoints inside an operation evenly in moves, to fill "Memory for playback checkpoints", never closer than 1,000 moves. Moves differ widely in what they cost to simulate again (a long roughing move with a large tool against a short finishing move; the cost per pose of one finishing changes three times along it), so a fixed count of moves gives jumps of very different lengths: on the blisk a jump waited up to 0.49 s, while the carving test piece kept 631 checkpoints (1.39 GB) for jumps of at most 0.08 s.

## Decision

1. **A checkpoint inside an operation is kept once about 0.25 s of simulation has passed since the last one** (`CHECKPOINT_REPLAY` in `openchuck-app`), measured as the simulation runs (`Simulator::set_checkpoint_replay` and `with_checkpoint_replay` in `openchuck-sim`), and no sooner than the even spacing in moves that fills the memory (decision 0322 item 5, decision 0333 item 1). It applies to both ways playback information is made: preparing playback, and with toolpath generation.
2. **The 1,000-move floor is removed.** Replay time now bounds how close the checkpoints come, and the cost of keeping one (packing a copy) is small against 0.25 s.
3. **Where a checkpoint is due is known before the poses waiting to be cut are cut.** The simulator times each batch it cuts and counts the poses sampled but not yet cut at that rate. Each operation starts with a short batch (2,048 poses) to learn how fast its tool cuts, and while checkpoints are spaced by replay time each batch is cut by about an eighth of the replay time, so a change of rate is learnt before a long batch runs past the time a checkpoint was due. A batch of fewer than 256 poses (the cut before a rapid) does not change the rate.
4. **The stock, the toolpaths and the G-code are unchanged.** Where checkpoints fall depends on the computer's speed and load, but a checkpoint, and the end of a batch, only change where a batch of poses ends, and a column takes its poses in the same order (decision 0333 item 1), so the stock is the same bit for bit wherever they fall and at any thread count. Only how long a jump waits changes.

## Alternatives considered

- **A count of work instead of the clock** (poses, or poses times the columns a tool covers): the same places on every computer, but the cost per pose depends on the tool, the cell and the stock left (three times within one finishing here), so it would need a calibration per computer to mean a time. The clock measures what a jump waits for directly.
- **Keep the move spacing and lower the floor only:** cheap moves would still fill the memory with copies a jump hardly needs (631 on the carving test piece).
- **Batches of a fixed small size while spacing by time:** simpler, but a short batch costs the parallel cut; cutting by an eighth of the replay time keeps batches as long as the timing allows.

## Consequences

- On every example measured a jump now waits at most about 0.25 to 0.30 s at 4 threads, where the memory allows it.
- Fewer copies where moves are cheap: the carving test piece keeps 75 checkpoints in 165 MB instead of 631 in 1,391 MB, so its jumps are longer (0.27 s at worst instead of 0.08 s) but stay near the target, and the memory is free for the rest of the program.
- Where moves are slow there are more checkpoints than before (the blisk: 148 instead of 132), up to what the memory allows; with too little memory the spacing is the memory's, as before.
- Preparing the blisk's playback took 10% longer (37.8 s against 34.2 s), from the shorter batches and the extra copies; the baluster and the carving within the run-to-run spread.
- Two runs of the same project may keep checkpoints at different moves. Nothing stored or compared depends on where they are.

## Amendment 1: the cut rate is learnt from short batches summed (proposed 17 Dec 2026, not yet accepted by the project owner; pull request #1184's review)

**It replaces the last sentence of item 3** ("A batch of fewer than 256 poses (the cut before a rapid) does not change the rate"). Items 1, 2 and 4, the rest of item 3, the replay time, the memory rule and the batch sizes are unchanged. Item 3's text above is left as the owner accepted it.

**What was wrong.** While checkpoints are spaced by replay time a batch is cut once the poses waiting are worth about an eighth of the replay time (31 ms). When a tool cuts at about 120 µs a pose or slower (31 ms / 256 poses), every batch after the operation's first therefore holds fewer than 256 poses, and under item 3 none of them changed the rate: the rate learnt from the first batch stood for the whole operation. If the cost per pose then rose (three times within the blisk's finishing, item 3's own reason for short batches), each batch took that many times longer than an eighth of the replay time, and the poses waiting were counted that many times too cheap, so a checkpoint came late by up to that batch. The other way round, an operation whose first batch was a few poses timed slow (the cut before a rapid, at more than 120 µs a pose) was held to batches of under 256 poses to its end, however fast its tool really cut. Review of pull request #1184 found it; none of the examples measured cuts that slowly (see Verification below), so it is a fault in the rule, not one seen in a measurement.

**The rule now.** The rate is taken from at least 256 poses in all (`CutRate` in `openchuck-sim`):

1. The first batch of an operation sets the rate, however short (there is nothing else to go by).
2. After that the time and the poses of each batch cut are added to a running sum. When the sum holds 256 poses or more, the rate becomes the sum's time over its poses, and the sum starts again from nothing.
3. A batch of a few poses (the cut before a rapid) still times too little to go by alone, as in item 3; it now counts towards the next sum instead of being thrown away.
4. The sum and the rate start again in each operation (another tool cuts at another rate).

```mermaid
flowchart TD
    A[A batch of n poses is cut in t seconds] --> B{First batch of the operation?}
    B -- yes --> C[rate = t / n; sum = nothing]
    B -- no --> D[sum time += t; sum poses += n]
    D --> E{sum poses >= 256?}
    E -- no --> F[rate unchanged]
    E -- yes --> G[rate = sum time / sum poses; sum = nothing]
    C --> H[Poses waiting are counted at the rate: when to cut the next batch, and when a checkpoint is due]
    F --> H
    G --> H
```

**What does not change.** The stock, the toolpaths and the G-code (item 4: only where a batch ends changes). On a tool that cuts faster than about 120 µs a pose every batch already held 256 poses or more, and the rule gives the same rate as before, except that a short batch before a long one is now averaged into it.

**Alternative not chosen:** lower the 256-pose floor, or drop it. A batch of a few poses times too little to go by (item 3), so one such batch would set a wrong rate for the poses after a rapid.

### Verification of amendment 1

Measured on 17 Dec 2026 on one 4-vCPU cloud container with 15 GB (rustc 1.97.0), release build, 4 threads, the default 1,536 MB, nothing else running, with `seek_times` as above (200 jumps): `main` before pull request #1184 (`2287ccc`, checkpoints spaced by moves), `main` at `751b12c` (this record as accepted) and `751b12c` with the amendment (`9a58057`), the last two twice each, turn and turn about. Raw output: the `amendment-1-*.txt` files in [docs/archive/0754-checkpoints-by-replay-time/](../archive/0754-checkpoints-by-replay-time/). Two values are the two runs.

| Project | | Prepare playback | Checkpoints | Memory held | Jump median | 90% | Worst |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Baluster | spaced by moves | 4.3 s | 31 | 96 MB | 0.064 s | 0.130 s | 0.257 s |
| | `main` | 5.0, 4.9 s | 22, 21 | 68, 64 MB | 0.105, 0.111 s | 0.191, 0.203 s | 0.251, 0.282 s |
| | with the amendment | 5.0, 4.6 s | 22, 20 | 68, 62 MB | 0.113, 0.113 s | 0.200, 0.214 s | 0.304, 0.298 s |
| Blisk | spaced by moves | 33.2 s | 132 | 741 MB | 0.124 s | 0.235 s | 0.400 s |
| | `main` | 38.3, 35.7 s | 157, 147 | 885, 827 MB | 0.125, 0.119 s | 0.217, 0.201 s | 0.309, 0.300 s |
| | with the amendment | 36.9, 34.2 s | 141, 131 | 795, 738 MB | 0.127, 0.130 s | 0.231, 0.223 s | 0.301, 0.294 s |
| Carving test piece | spaced by moves | 20.9 s | 631 | 1,391 MB | 0.018 s | 0.031 s | 0.083 s |
| | `main` | 21.3, 20.3 s | 79, 75 | 174, 165 MB | 0.125, 0.130 s | 0.224, 0.233 s | 0.271, 0.287 s |
| | with the amendment | 21.5, 21.6 s | 79, 79 | 174, 174 MB | 0.120, 0.114 s | 0.216, 0.210 s | 0.250, 0.248 s |
| Baluster, with generation | spaced by moves | from the run | 31 | 96 MB | 0.069 s | 0.130 s | 0.303 s |
| | `main` | from the run | 20, 26 | 62, 80 MB | 0.110, 0.098 s | 0.222, 0.185 s | 0.394, 0.257 s |
| | with the amendment | from the run | 20, 21 | 62, 65 MB | 0.116, 0.101 s | 0.203, 0.189 s | 0.367, 0.233 s |

What the figures show:

- **The amendment changes nothing that can be told from the spread between two runs on the baluster and the carving test piece.** Their tools cut far faster than 120 µs a pose, as expected.
- **On the blisk the amendment kept about 16 fewer checkpoints in both pairs of runs** (141 and 131 against 157 and 147; about 90 MB less) with the same jumps (0.29 to 0.30 s at worst). Two runs each is not enough to call it more than likely; the cause was not looked for.
- **The record's own conclusions hold on today's `main`**, with one exception. Jumps wait at most about 0.25 to 0.31 s where playback is prepared afterwards (0.40 s on the blisk before). The carving test piece's jumps are longer than when spaced by moves (median 0.018 s to about 0.12 s) for about 1.2 GB less memory, as the Consequences say. The blisk holds 738 to 885 MB against 741 MB, and takes 3 to 15% longer to prepare (34.2 to 38.3 s against 33.2 s). The exception: with playback information made with generation, the baluster's worst jump was 0.39 s (`main`) and 0.37 s (with the amendment) in one run of two, above the 0.30 s the Consequences give; the other run of each was 0.26 s and 0.23 s.
- **The 975 MB and the 16% slower preparation of the blisk first reported with this amendment** (measured on 7 Dec on a container that simulated 10 to 20% more slowly, against a "before" from another day) **were not seen again**: a slower computer keeps more checkpoints for the same moves, as the last paragraph of Verification below says. Those two files are not kept.

Tests (`cargo test -p openchuck-sim`, uninstrumented; in the first two the timings are given, not measured, so they do not depend on the computer's speed):

- `simulation::tests::req_sim_04_req_nfr_04_the_cut_rate_follows_a_slow_tool_in_short_batches` (under 0.01 s): the first batch of an operation sets the rate; short batches of a tool at 200 µs a pose change nothing alone and set the rate once their sum reaches 256 poses; the sum starts again after each update; a long batch sets it at once; an empty batch changes nothing; a new operation starts unknown.
- `simulation::tests::req_sim_04_req_nfr_04_the_cut_rate_recovers_from_a_slow_first_batch` (under 0.01 s): a first batch of 10 poses timed at 200 µs a pose, then a tool at 10 µs a pose cut in the batches of 155 poses that rate gives: the rate is the tool's after two of them.
- `simulation::tests::req_sim_04_req_nfr_04_a_group_cut_in_short_batches_sets_the_rate_from_their_sums` (0.1 s): the simulator itself, on a real group of 1,200 moves of five poses with a replay time of a nanosecond, so that every batch after the first is a few poses. The rate is set once by the first batch and then once for every 256 poses or so, from the sums, and it is the time of the cut: within 50 times of the run's own time a pose (measured: 0.9 to 1.5 times; a clock read before the cut gives about 1/1,800). The test fails if the simulator does not hand the batch's time to `CutRate`, or reads the clock before the cut.
- All of `openchuck-sim` passes (121 tests), and `openchuck-app`'s checkpoint, playback, `sim_04` and `stock_at` tests (73). Line coverage of `openchuck-sim/src/simulation.rs` on its checkpoint and cut-rate tests: every line of `CutRate` and of the batch timing is covered.

Not verified: a project whose tool cuts at 120 µs a pose or slower, the case the amendment is for. None of the examples does. One try, the baluster at a 0.04 mm cell, was no test of it: there the memory sets the spacing (68 checkpoints in 1,312 MB with and without the amendment) and not the replay time. The amendment rests on the three tests above and on the reasoning under "What was wrong". Also not verified: thread counts other than 4, and the reference computers.

## Verification

Measured on `main` at `2287ccc` (with the measurement example `d3c37de3`) and on this change at `d76de1ee`, release build, 4 threads, a 4-vCPU cloud container with 15 GB, nothing else running, the default 1,536 MB of "Memory for playback checkpoints". `cargo run --release -p openchuck-app --example seek_times -- PROJECT 4` prepares playback and times 200 jumps (the replay of the stock only, half-way through a move) at evenly spaced points, from the end back to the start, so each replays from a checkpoint. Raw output: [docs/archive/0754-checkpoints-by-replay-time/](../archive/0754-checkpoints-by-replay-time/).

| Project (moves) | | Prepare playback | Checkpoints | Memory held | Jump median | 90% | Worst |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Baluster (29,098) | before | 4.6 s | 31 | 96 MB | 0.065 s | 0.125 s | 0.280 s |
| | after | 5.5 s | 25 | 77 MB | 0.092 s | 0.171 s | 0.225 s |
| Blisk, rotary roughing and helical finishing (129,440) | before | 34.2 s | 132 | 741 MB | 0.128 s | 0.244 s | 0.491 s |
| | after | 37.8 s | 148 | 834 MB | 0.121 s | 0.215 s | 0.265 s |
| Carving test piece (628,329) | before | 21.0 s | 631 | 1,391 MB | 0.017 s | 0.030 s | 0.076 s |
| | after | 20.7 s | 75 | 165 MB | 0.128 s | 0.219 s | 0.270 s |
| Baluster, playback information with generation | before | from the run | 31 | 96 MB | 0.060 s | 0.121 s | 0.276 s |
| | after | from the run | 24 | 74 MB | 0.088 s | 0.159 s | 0.219 s |

The blisk is the user guide's starting project, which has no operations; the example adds rotary roughing with its flat end mill and helical finishing with its ball, as the baluster has. A first version that counted the waiting poses at the rate of the batch before, with batches of up to 32,768 poses, left jumps of up to 0.81 s on the baluster: at the start of the finishing a whole batch (0.79 s) was cut at a rate learnt from the roughing's tool. With the short first batch alone the baluster's worst was 0.43 s and the blisk's 0.70 s, where the cost per pose rose three times within the finishing (one batch of 22,000 poses took 0.66 s); the short batches of item 3 brought both within 0.3 s.

Tests (`cargo nextest run`, uninstrumented):

- `req_sim_04_req_nfr_06_checkpoints_spaced_by_replay_time_replay_any_move` (`openchuck-sim/tests/simulation.rs`, 1.7 s): no replay time gives exactly the checkpoints spaced by moves; a replay time longer than the run keeps only the start and the end of each group; a short replay time measured as it runs keeps no checkpoint closer than the spacing in moves and no more than the run's time allows; the same stock in every case, and the same stock at any move as from checkpoints spaced by moves; setting it back to none spaces by moves again.
- `req_sim_04_req_nfr_07_checkpoints_are_spaced_to_fill_the_memory_budget` (`openchuck-app` `stockplay.rs`) and `req_sim_04_req_nfr_07_each_operation_shares_the_checkpoint_memory` (`pipeline.rs`), updated: the even spacing that fills the memory, with no floor in moves.
- The rest of `openchuck-sim` (117 tests) and `openchuck-app`'s checkpoint, playback, `sim_04` and `stock_at` tests (72) pass. Line coverage of `openchuck-sim/src/simulation.rs` on its checkpoint tests alone: every new line covered.

Not verified: the owner's carving project and the reference computers (only this container); thread counts other than 4; a computer under other load, where the checkpoints come closer in moves (each holds the same 0.25 s of this computer's time) and a jump on an idle computer is then shorter.
