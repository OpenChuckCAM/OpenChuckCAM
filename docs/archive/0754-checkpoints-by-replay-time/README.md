# Evidence for decision 0754: playback checkpoints spaced by replay time

Raw output of `crates/openchuck-app/examples/seek_times.rs`, cited by [decision 0754](../../decisions/0754-checkpoints-spaced-by-replay-time.md). Release build, 4 threads, a 4-vCPU cloud container with 15 GB of memory, nothing else running, "Memory for playback checkpoints" at its default of 1,536 MB, 200 jumps each, half-way through a move.

- `before.txt`: `main` at `2287ccc` with only the measurement example added (`d3c37de3`): checkpoints a fixed number of moves apart. The blisk ran last, once the STEP reader was built.
- `after.txt`: this change at `d76de1ee`, the three projects with playback prepared afterwards (`off`), then the baluster with playback information made with toolpath generation (`on`), first this change and last `main` again (`before` binary).

The blisk is the starting project of the user guide's examples, which has no operations; the example adds rotary roughing with its 3 mm flat end mill and helical finishing with its 3 mm ball, as the baluster has. The carving test piece is `CarvedRelief::STANDARD` meshed at 0.1 mm, with the project of `playback_times`.

Added after the review of pull request #1184, on another container of the same size that simulates 10 to 20% more slowly:

- `before-rerun.txt`: the same `main` `2287ccc` binary as `before.txt`, run again on that container.
- `after-cut-rate-fix.txt`: `main` at `4c02f20a` (this change merged) with the review fix to the cut rate (short batches summed), on that container; the same four runs as `after.txt`.
