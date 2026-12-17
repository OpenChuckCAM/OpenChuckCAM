# Evidence for decision 0754: playback checkpoints spaced by replay time

Raw output of `crates/openchuck-app/examples/seek_times.rs`, cited by [decision 0754](../../decisions/0754-checkpoints-spaced-by-replay-time.md). Release build, 4 threads, a 4-vCPU cloud container with 15 GB of memory, nothing else running, "Memory for playback checkpoints" at its default of 1,536 MB, 200 jumps each, half-way through a move.

- `before.txt`: `main` at `2287ccc` with only the measurement example added (`d3c37de3`): checkpoints a fixed number of moves apart. The blisk ran last, once the STEP reader was built.
- `after.txt`: this change at `d76de1ee`, the three projects with playback prepared afterwards (`off`), then the baluster with playback information made with toolpath generation (`on`), first this change and last `main` again (`before` binary).

The blisk is the starting project of the user guide's examples, which has no operations; the example adds rotary roughing with its 3 mm flat end mill and helical finishing with its 3 mm ball, as the baluster has. The carving test piece is `CarvedRelief::STANDARD` meshed at 0.1 mm, with the project of `playback_times`.

Added for amendment 1 of the record (the cut rate learnt from short batches summed), all measured on 17 Dec 2026 on one container of the same size (rustc 1.97.0), the same four runs as `after.txt` in each file. The blisk was run after the other three, once the STEP reader was built, in the same order of binaries.

- `amendment-1-before-1184.txt`: `main` at `2287ccc` with the measurement example as merged (`4c02f20`): checkpoints a fixed number of moves apart.
- `amendment-1-main-1.txt`, `amendment-1-main-2.txt`: `main` at `751b12c`, the record as accepted, two runs.
- `amendment-1-with-1.txt`, `amendment-1-with-2.txt`: `751b12c` with the amendment (commit `9a58057`), two runs.

The order was: with the amendment, `main`, before #1184, `main`, with the amendment. The toolpaths of `751b12c` differ slightly from those of `2287ccc` (the carving test piece has 630,169 moves against 628,329).
