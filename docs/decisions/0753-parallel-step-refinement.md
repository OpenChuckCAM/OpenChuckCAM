# 0753: a STEP part's refinement places its split points in parallel (issue #990)

- **Status:** Accepted by the project owner on 7 Dec 2026, relayed by the coordinator (decision 0049). Proposed on 7 Dec 2026.
- **Number:** 0753, the next free number across `main` (fafe76b) and the unmerged branches (0752 the highest). No schema number, no spike.
- **Open items:** OI-2337 (the error measure is now nearly all of refinement's time; raised here). OI-2315 (cancel during refinement) is unchanged.
- **Date:** 7 Dec 2026.
- **Issues:** #990.
- **Requirements:** NFR-06 and GC-07 (deterministic, thread-count-independent output); NFR-04 (toolpath generation uses multiple cores). Neither document is edited.
- **Builds on:** [decision 0729](0729-continuous-seed-and-whole-tool-clearance.md) (refinement at load, OI-2307), decision records 0012 and 0015 item 4 (deterministic parallel maps).

## Context

`refine::refine` (`crates/openchuck-path/src/refine.rs`) refines a STEP part's tessellation by longest-edge bisection until each triangle is within a target of its exact face, for the Thorough gouge check's tool gap and a flat end's refined placement. Issue #990 reported 78 s for the public blisk at the default target and asked for the per-triangle error measure to run in parallel.

On `main` the measure of each round's new triangles already ran in parallel (`parallel::map_in_order`). What ran on one thread was the splitting, and in it the placing of each new point on the exact faces: a closest-point projection for a side inside a face, and up to 50 rounds of alternating projections for a side on a boundary between two faces.

## Decision

1. **Points placed ahead, in parallel.** Each round's triangles over the target are split in batches of 2048 (`BATCH`), in index order as before. Before a batch, the walk each of its triangles will make (`Work::walk_sides`, the same longest-edge walk without splitting, at most 64 steps) gives the sides it will split, as the mesh stands; their points are placed in parallel, each alone, in order. A split takes the point placed for its side when it was placed on the same faces, and otherwise places it itself (a side an earlier split of the batch made, or a walk the batch has changed).
2. **Why the output cannot change.** A point is a function of its side's two ends and its faces alone (`refine::place`), and is the same to the bit with the ends swapped (it takes their sum, their difference and its length). So whether it was placed ahead or at its split, on whatever thread, the same bits go into the mesh: the refined mesh, its errors and its largest error are the same at any thread count and the same as before this change. The batch size cannot change the output either; it is fixed only for predictable memory.
3. **No API change.** The functions are crate-private; `BrepSurface` calls `refine` as before. No setting, message or output changes.

## Verification

Environment: the cloud container, 4 cores (Intel Xeon @ 2.30 GHz), release build with `kernel-tests`, `RAYON_NUM_THREADS` set per run. Commit: this pull request's head, against `main` at fafe76b.

- **Tests** (`crates/openchuck-path/src/refine.rs`, written first):
  - `req_gc_07_req_nfr_06_refinement_is_byte_identical_at_1_2_and_n_threads`: on the test kit's shouldered shaft (82,656 triangles after refinement), every vertex, triangle, face, error and the largest error are bit for bit the same in pools of 1, 2, 3 and 8 threads, and the same as placing every point at its split on one thread.
  - `req_nfr_04_most_split_points_are_placed_in_parallel_ahead_of_their_splits`: at most a fifth of the points are placed one at a time (on the shaft, 34,333 of 37,008 are placed ahead, 93%), and with placing ahead off every point is placed at its split.
  - The existing `req_gc_07_req_nfr_06_refinement_is_the_same_every_time`, `req_op_12_refined_triangles_are_within_the_target_and_the_mesh_has_no_new_cracks` and `req_nfr_07_refine_splits_a_fan_whose_sides_tie` pass unchanged.
- **Same as `main`.** A hash of every bit of the refined mesh and its errors was the same on `main` and on this branch for three shaft cases (4 segments at 0.0025 mm, 82,656 triangles; 3 at 0.001 mm, 235,810; 6 at 0.0005 mm, 486,342), and on the public blisk at 0.003125 mm (89,198 triangles, the issue's case) at 1, 2, 3 and 4 threads (`78cd31707eceb66b` in every run, on `main` too).
- **Measured on the public blisk** (`testdata/step/valid/blisk.step`, placed as `step_accuracy`'s `blisk()`, the first refined drop of a 3 mm flat end with refined placement at 0.003125 mm; it includes building the import's error data and the drop itself):

  | Threads | `main` | This change |
  | --- | --- | --- |
  | 1 | 109.2 s | 103.9 s |
  | 2 | 56.6 s | 55.8 s |
  | 3 | | 39.3 s |
  | 4 | 31.4 s | 26.1 s |

  Inside refinement at 4 threads: splitting 1.4 s (4.8 s on one thread), the error measure 20.4 s (82.0 s on one thread, so it scales by 4.0 on 4 cores). The issue's 78 s was measured in the job at the default target; on this machine on `main`, refinement takes about 27 s of the 31.4 s at 4 threads (the rest, building the import's error data and the drop, is about 4.3 s).
- **Evidence:** [docs/archive/0753-parallel-step-refinement/](../archive/0753-parallel-step-refinement/): the timing harness and the run output.
- **Not verified:** a machine with more than 4 cores; the whole `step_ball` job of the issue (only refinement and one drop were timed).

## Open items

- **OI-2337.** The error measure is now about 95% of refinement's work, already parallel and scaling with the cores. On B-spline faces each new triangle's measure starts with a search over the whole face for the closest point to its centre (`ExactFace::triangle_error`); starting from its parent triangle's closest point would cut that, but can change the measured errors in their last bits and so the refined mesh. Not done here, since this change keeps the output identical.
