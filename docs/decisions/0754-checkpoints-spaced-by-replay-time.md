# 0754: Playback checkpoints are spaced by replay time, about 0.25 s apart, within the playback memory (SIM-04, NFR-04, NFR-06; issue #1183)

- **Status:** Proposed on 6 Dec 2026. The project owner has not yet reviewed this record.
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
3. **Where a checkpoint is due is known before the poses waiting to be cut are cut.** The simulator times each batch it cuts and counts the poses sampled but not yet cut at that rate. Each operation starts with a short batch (2,048 poses) to learn how fast its tool cuts, and while checkpoints are spaced by replay time each batch is cut by about an eighth of the replay time, so a change of rate is learnt before a long batch runs past the time a checkpoint was due. The rate is taken from batches of at least 256 poses in all: short batches are summed until they hold that many, so a short batch (the cut before a rapid) times too little to go by alone, and a tool that cuts slowly (about 120 µs a pose or slower, where every batch after the first is shorter than 256 poses) still updates it. The sum starts again in each operation.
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

**Re-measured after the review fix to the cut rate** (item 3: short batches summed; pull request #1184's review), on another container of the same size that simulates 10 to 20% more slowly, both sides again: `main` at `2287ccc` ("before") and this change on `main` at `4c02f20a` with the fix ("after"), whose toolpaths differ slightly from `2287ccc` (the carving test piece has 630,155 moves). Raw output: `before-rerun.txt` and `after-cut-rate-fix.txt` in the same folder.

| Project | | Prepare playback | Checkpoints | Memory held | Jump median | 90% | Worst |
| --- | --- | --- | --- | --- | --- | --- | --- |
| Baluster | before | 4.9 s | 31 | 96 MB | 0.072 s | 0.154 s | 0.308 s |
| | after | 6.1 s | 26 | 80 MB | 0.097 s | 0.186 s | 0.246 s |
| Blisk | before | 39.4 s | 132 | 741 MB | 0.152 s | 0.279 s | 0.528 s |
| | after | 45.9 s | 173 | 975 MB | 0.123 s | 0.224 s | 0.297 s |
| Carving test piece | before | 23.4 s | 631 | 1,391 MB | 0.019 s | 0.035 s | 0.086 s |
| | after | 23.3 s | 84 | 185 MB | 0.120 s | 0.218 s | 0.260 s |
| Baluster, with generation | before | from the run | 31 | 96 MB | 0.079 s | 0.150 s | 0.414 s |
| | after | from the run | 24 | 74 MB | 0.104 s | 0.207 s | 0.320 s |

The conclusions hold: a jump waits at most about 0.25 to 0.32 s after the change on every example, and the carving test piece holds about 1.2 GB less. On the slower container the blisk keeps more checkpoints (173 against 148) for the same moves, since each move takes longer to simulate, and its preparation is 16% slower than before (45.9 s against 39.4 s).

Tests (`cargo nextest run`, uninstrumented):

- `req_sim_04_req_nfr_06_checkpoints_spaced_by_replay_time_replay_any_move` (`openchuck-sim/tests/simulation.rs`, 1.7 s): no replay time gives exactly the checkpoints spaced by moves; a replay time longer than the run keeps only the start and the end of each group; a short replay time measured as it runs keeps no checkpoint closer than the spacing in moves and no more than the run's time allows; the same stock in every case, and the same stock at any move as from checkpoints spaced by moves; setting it back to none spaces by moves again.
- `simulation::tests::req_sim_04_req_nfr_04_the_cut_rate_follows_a_slow_tool_in_short_batches` (`openchuck-sim/src/simulation.rs`, under 0.01 s, timings given, not measured): the first batch of a group sets the rate; short batches of a tool at 200 µs a pose change nothing alone and update the rate once their sum reaches 256 poses; the sum starts again after each update; an empty batch changes nothing; a new group starts unknown.
- `req_sim_04_req_nfr_07_checkpoints_are_spaced_to_fill_the_memory_budget` (`openchuck-app` `stockplay.rs`) and `req_sim_04_req_nfr_07_each_operation_shares_the_checkpoint_memory` (`pipeline.rs`), updated: the even spacing that fills the memory, with no floor in moves.
- The rest of `openchuck-sim` (118 tests with the cut-rate test) and `openchuck-app`'s checkpoint, playback, `sim_04` and `stock_at` tests (73 after the review fix) pass. Line coverage of `openchuck-sim/src/simulation.rs` on its checkpoint tests alone: every new line covered.

Not verified: the owner's carving project and the reference computers (only this container); thread counts other than 4; a computer under other load, where the checkpoints come closer in moves (each holds the same 0.25 s of this computer's time) and a jump on an idle computer is then shorter.
