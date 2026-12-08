# 0756: the exact surface of a STEP part shared by operations (issue #1161)

Raw evidence for [decision 0756](../../decisions/0756-step-part-surface-shared-by-operations.md).

| File | What it is |
| --- | --- |
| `gap_errors.rs` | Timing harness: imports a STEP file, builds the exact surface, times the first gap query (the exact-face error of every tessellation triangle) and prints the largest error's bits. Built as an example of `openchuck-app` with `kernel-tests`: copy it to `crates/openchuck-app/examples/` and register it with `required-features = ["kernel-tests"]`. |
| `timeline-before-regenerate-and-post.txt` | Stack samples every 15 s of `openchuck-cli regenerate --post makera-z1` on the reporter's project before the change: seconds since the start, then the count of frames whose name matches a phase (`gap_data`, `triangle_error`, `link`, `simulation`, `posting`, ...). |
| `timings.txt` | The wall and CPU times before and after, and the comparison of the two programs. |

Produced on a 4-core container, release build with the STEP kernel, at the head of the pull request that adds decision 0756 (before: `main` at a8fae8e1). The project is the reporter's attachment to issue #1161 and is not kept here.
