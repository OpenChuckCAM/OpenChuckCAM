# Evidence for decision 0752: playback checkpoints spaced by replay time

Raw output of `crates/openchuck-app/examples/seek_times.rs`, cited by [decision 0752](../../decisions/0752-checkpoints-spaced-by-replay-time.md). Release build, 4 threads, a 4-vCPU cloud container with 15 GB of memory, nothing else running, "Memory for playback checkpoints" at its default of 1,536 MB, 200 jumps each, half-way through a move.

- `before.txt`: `main` at `2287ccc` with only the measurement example added (`d3c37de3`): checkpoints a fixed number of moves apart. The blisk ran last, once the STEP reader was built.
- `after.txt`: this change at `d76de1ee`, the three projects with playback prepared afterwards (`off`), then the baluster with playback information made with toolpath generation (`on`), first this change and last `main` again (`before` binary).

The blisk is the starting project of the user guide's examples, which has no operations; the example adds rotary roughing with its 3 mm flat end mill and helical finishing with its 3 mm ball, as the baluster has. The carving test piece is `CarvedRelief::STANDARD` meshed at 0.1 mm, with the project of `playback_times`.
