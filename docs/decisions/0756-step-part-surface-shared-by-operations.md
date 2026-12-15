# 0756: the exact surface of a STEP part is shared by the operations that machine it, and a stay-down link's proof is tried in parallel (issue #1161)

- **Status:** Accepted by the project owner on 11 Dec 2026. Originally: Proposed on 8 Dec 2026.
- **Number:** 0756, the next free number across `main` (8cfae47a) and the unmerged branches (0755 the highest). No schema number, no spike.
- **Open items:** OI-2342 to OI-2345 (raised here). OI-2337 (the closest-point start from the parent triangle) is unchanged and is the larger part of what is left.
- **Date:** 8 Dec 2026.
- **Issues:** #1161 (refs, not closes: the issue's second point, showing the model before the checks finish, and a re-run on the reporter's machine are open).
- **Requirements:** NFR-04 (generation uses the cores); NFR-06 and GC-07 (the same project, post and version give byte-identical G-code). No document is edited.
- **Builds on:** [decision 0753](0753-parallel-step-refinement.md) (#990), [decision 0729](0729-continuous-seed-and-whole-tool-clearance.md) (the Thorough check's error data), [decision 0749](0749-links-between-adjacent-passes-stay-down.md) (the stay-down proof).

## Context

The reporter's project (a spiral tree, one 1.8 MB STEP file of 17 faces and 175,062 tessellation triangles; five operations: facing, rotary roughing, two simultaneous finishing and one face-flow finishing) took 27 min 48 s to check (`openchuck-cli validate`, which regenerates every operation) and 31 min 29 s to regenerate and post, on four cores in release mode (the in-app log of the report shows 210 s, 1,477 s and 160 to 240 s for the generate, generate and post jobs). Only 2.4 of the 4 cores were busy on average (66 CPU-minutes in 28 minutes of `validate`).

Sampling the running program every 15 s (archive timeline) gave:

1. **The exact-face error data was built three times**, about 185 s each (146 s measured alone, 4 threads). Every operation on a STEP part imports the file again and builds its own `BrepSurface`; the Thorough gouge check (and a refined placement) asks that surface for the exact-face error of every triangle (`gap_data`: 29 closest-point queries per triangle, 5 million in all), and the answer is the same for every operation on the same faces.
2. **One operation spent about 500 s in one thread** in `stay_down_link` (`assemble.rs`): the proof of a link between two passes is a gap query for each short part of the move, tried one after another.
3. **Posting and the replay check** took about 5 minutes at the end of the run. They were not sampled in detail (OI-2344).

## Decision

1. **A shared base.** `BrepSurface` keeps what the faces fix (the exact faces, the joined tessellation, the holes, the deflection, the error data and the refined tessellations) in an `Arc`; its own drop settings (`exact_drops`, the refined placement) stay per surface. `BrepSurface::base()` gives a `BrepBase` and `BrepSurface::from_base()` makes another surface over it, with the defaults of `new`. A new surface made by `new` or `with_faces` is its own base, so the library's behaviour is unchanged for every caller that does not ask for sharing.
2. **A small cache in `openchuck-app`** (`surface_share.rs`) keeps the last three bases, found by comparing the placed part itself (`BrepModel` equality) and the face choice, so a changed model, setup offset or face selection never meets an old base (a hash could be wrong; equality cannot). The operations take their surface from it where they built one. Errors are not kept.
3. **The stay-down proof in batches.** The parts of a link's proof are independent (the link is declined when any part is not clear), so `parallel::any_in_batches` tries them eight at a time on the pool and stops after the first batch with a failure. The answer is that of a plain loop; the batch is a fixed number, never the thread count, so the work done is the same on every machine.
4. **No change to any toolpath or program.** Nothing is measured differently: the same functions give the same numbers to the bit.

## Verification

Environment: the cloud container, 4 cores, release build with the STEP kernel; before is `main` at a8fae8e1, after is this branch. Evidence: [docs/archive/0756-step-part-surface-shared/](../archive/0756-step-part-surface-shared/).

- **Tests** (written first; the first two failed to compile before the code existed):
  - `brep::tests::req_nfr_04_surfaces_over_one_base_build_the_gap_data_once` (`openchuck-path`): two surfaces over one base with different drop settings build the gap data once and give the same largest error to the bit; a surface made alone builds its own.
  - `surface_share::tests::req_nfr_04_operations_on_one_part_share_its_exact_surface_and_a_changed_part_does_not` (`openchuck-app`): the same part and faces share a base; a face choice has its own; a changed part never meets an old base; a refusal is not kept.
  - Review round 1: the gap data and each refinement are built outside the `OnceLock` initialiser and the `refined` lock, then published (a worker waiting inside `map_in_order` can take up another job over the same base and re-enter it). `brep::tests::req_nfr_04_a_job_taken_up_during_the_gap_build_over_the_same_base_finishes` and `..._during_a_refinement_over_the_same_base_finishes` re-enter on a one-thread pool and time out against the old locking; `req_nfr_04_a_base_keeps_a_bounded_number_of_refinements` covers the cap of four refinements per base. The `surface_share` test uses its own cache, so parallel operation tests cannot evict its entries.
  - Review round 2: the wall distances (`MeshSurface::walls`) are measured outside their `OnceLock` and published in it, as the gap data is (`neighbours` runs no parallel work, so it is unchanged). `surface::gap_with_error_tests::req_nfr_04_a_query_taken_up_while_the_walls_are_measured_finishes` re-enters on a one-thread pool and times out against the old initialiser. The cache looks again for its key before entering a surface built outside the lock: `surface_share::tests::req_nfr_04_two_jobs_that_build_the_same_part_together_share_one_base`.
  - `parallel::tests::req_nfr_04_req_gc_07_any_in_batches_answers_as_any_and_stops_after_the_batch_with_a_hit`: the answer of `any_in_batches` equals `any` for sizes 0 to 40 and hits at every position, no batch begins after the one with a hit, and the answer is the same in pools of 1 and 3 threads.
  - The existing suites of `openchuck-path` and `openchuck-app` pass unchanged (result below).
- **On the reporter's project**, `openchuck-cli regenerate --post makera-z1 --tool-numbers keep` (all five operations): 31 min 29 s before, **19 min 49 s after** (CPU 67 min before, 36 min after). The G-code written is **byte-identical** (`cmp` of `01-setup-1.nc`, 8,632,721 bytes).
- **Tried and dropped:** listing only the trim segments the search can reach (`boundary_closest`) gave no measurable change in the error data's time (146 s before, 158 s after, same bits), so it is not kept.
- **Not verified:** a run on the reporter's machine and a Windows build; the in-app view build (the issue's second point); anything beyond four cores; the phases after generation (OI-2344).

## Open items

- **OI-2342.** The error data is still 146 s of the 19 minutes on one build of it (more than 90% of it the trim-boundary search of each of the 29 samples of every triangle, bounded by the nearest segment centre only). Bounding that search by the seeded interior answer, or starting each sample from its parent triangle's closest point (OI-2337), would cut it several times but can change the measured errors in their last bits, so the refined mesh and, rarely, a program. Needs the owner's agreement that the measure's last bits may change.
- **OI-2343.** The stay-down proof is still about 7 of the 19 minutes: each part's gap query (`tool_gap_with`, `search` over the triangles) runs on one thread, and a link has only a few parts. Parallelising inside the query would give the rest.
- **OI-2344.** Posting and the replay check were about 5 minutes on the project and were not sampled in detail.
- **OI-2345.** The owner's review of this record.
- The issue's second point, drawing the part before the checks and the toolpath view finish, is an ordering change in the interface, to be planned as its own item.
