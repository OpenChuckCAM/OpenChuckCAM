# SP-16: a cheaper proof for the Thorough gouge check

**Status: run, 5 Dec 2026.** This is spike SP-16 of [decision record 0730](../../docs/decisions/0730-cheaper-move-proof.md) (accepted). It runs on `main` `50d2aeb6` with the spike's own product patch on top. This branch is never merged. Nothing here verifies generated G-code (NFR-12).

## Answer in brief

**O4b, the swept tool against measure C's per-triangle slabs, separated by GJK, is the candidate to build.**

- **Agreement:** on the four replayed blisk cases (443,085 moves), it never fails a move the product's tier B proves.
- **Cost:** it takes 3% to 20% of tier B's check time.
- **Estimated whole job, against check-off:**
  - blisk_flat 2.2×, just over the proposed bar of at most 2×;
  - step_ball 1.2×, within it;
  - blisk_ball 1.2× and step_flat 1.25×.
- **Where it proves more than tier B:** 764 moves tier B fails.
  - The independent checker finds none of the 53 it sampled deeper than the tolerance in measure C.
  - By the tool-side measure, no point of a surface is deeper than the tolerance inside the tool, except one blisk_flat pose at 0.01052 mm beside a sharp edge.
  - The difference is a definition: tier B counts a tool point deeper than the layer as a cut at the layer (record 0729, *Layer*); the checker and O4b's slabs count nothing deeper than the layer. See *The two measure Cs*.

**O5a, the tool-side measure: the swept tool shrunk by the allowance, separated from the triangles.**

- It costs about the same as O4b.
- It is sound in its own measure: no point deeper in 1,200 checked moves at 64 poses.
- Its verdicts differ from tier B both ways, as a different measure would. That choice is Q-MEASURE, the owner's (OI-2311).

**O4a and O5b are not cheaper:**
- O4a, a full-search swept query per second-order stretch, costs 14× to 600× tier B's.
- O5b, one drop of the shrunk tool per sample, costs 1.4× to 2.8× on the ball cases.

**The 1.41 relation holds on a plane and is refuted at an edge.** The ratio of measure C's depth to the tool-side depth is at most 1.4135 over 64 random leans of a flat end on a plane, and up to 96 beside a 90 degree edge, where 4 of 26 poses are above √2. See *The 1.41 relation*.

## Method

### The product patch

The spike-only patch (`crates/openchuck-path`, never merged) adds:
- `OCC_MOVELOG`: every move `Plan::gouges_between` examines, with its exact motion (first tip, shift, tool axis, the turn's line and angle), tier B's verdict and its single-thread time;
- `OCC_DUMP_REFINED`: the refined STEP mesh and each triangle's error;
- `MeshSurface::tool_gap_with`, made public.

### The cases

Each case is generated with `regenerate --thorough-gouge-check --threads 1`, release build, on a 4 vCPU container. The parts are the public blisk as STL, and as STEP on the refined tessellation (target 0.003125, largest error 0.003124, 89,198 triangles). Every move is replayed; step_flat is not cut to its first 10,000.

| Case | Moves | Tier B failed | Job, check on | Job, check off | Tier B's check |
| --- | --- | --- | --- | --- | --- |
| blisk_flat (3 mm flat end) | 116,853 | 72 | 398 s | 18.6 s | 378.7 s |
| blisk_ball (3 mm ball) | 135,081 | 23 | 206 s | 103.8 s | 100.6 s |
| step_flat | 93,003 | 1,425 | 1,177 s | 445.0 s | 639.7 s |
| step_ball | 98,148 | 410 | 872 s | 524.1 s | 248.0 s |

The bull-nose keyway case was not run (no project for it), and the synthetic set is covered only by the plane self-test (`slabtest`) and the ratio test.

### The candidates

These are in `src/main.rs` and `src/gjk.rs`.

- **Stretches.** All candidates split a move by the turn's sagitta, e = f²/8 · (θ²ρ + 2|θ||s|), where ρ is the part's reach from the rotary line plus the layer and the shift.
- **Sagitta share.** A stretch is halved while e is over 0.75 of the allowance (`SP16_E_SHARE`). At 0.25 and 0.5 the verdicts are identical, and the time is longer (blisk_flat O4b 29.9 s and 24.5 s against 21.0 s).
- **Shortest stretch.** A stretch is halved down to 2 µm of travel, then the move fails.
- **O4b.** The slab of each triangle runs from the allowance (less the triangle's error) down to the layer, inside its prism, and the allowance below the plane of each convex neighbour. Neighbours are found by the product's rule (`gap::convex_neighbours`): a shared corner, by exact position; not parallel; each on or below the other's plane within 1e-9 times the scale.
  - **Separation.** It is tried by each slab's own planes first, then by GJK. A slab GJK cannot decide is clipped to the tool's box and tried again. An undecided test fails the stretch.
  - **Two bugs found on the way** (edge neighbours only, and GJK on 40 mm slivers) and fixed. The plane self-test (`slabtest`) agrees for flat end and ball at leans of 0 and 20 degrees.
- **O5a.** The tool is shrunk by the allowance less each triangle's error and separated from the triangles by planes, then GJK. It is lane B's prototype rebuilt: a ball as well as a flat end, the shift term in ρ, and a fixed margin of 1e-9 mm on the growth.
- **O4a.** Each stretch is one swept, turning query of the product (`tool_gap_with`, full search), accepted above the allowance less e.
- **O5b.** One drop of the shrunk tool per sample, spaced as today's rule (growth a half of the room, then quarters), with the room the allowance less the largest triangle error.

### The judges

These are the `judge`, `pose` and `brute` modes.

- **The checker (decision 0255):**
  - `face_gap` (measure C) for O4. It runs on the triangles within the tool's reach of each move; on the whole STEP mesh it takes about 25 s a pose.
  - `clearance` (tool-side) for O5.
- **The record's 64 poses a move** are used for `clearance` and for every class judged by the product's pose query. For `face_gap` the samples are 16 poses a move, because of its speed. The checker tolerance is 5e-4 mm.
- **Brute force.** One disputed pose was checked by brute force: 865,440 tool samples, the product's clip rule, with or without the points deeper than the layer.

## Results

### Every move, sagitta share 0.75

Times are single thread, and the share is of tier B's check time on the same moves.

| Case | O4b time | O4b fails where tier B proved | O4b proves where tier B failed | O5a time | O5a only fails | O5a only proves |
| --- | --- | --- | --- | --- | --- | --- |
| blisk_flat | 21.8 s (5.7%) | 0 | 5 | 20.5 s (5.4%) | 6 | 35 |
| blisk_ball | 19.8 s (19.7%) | 0 | 0 | 19.4 s (19.3%) | 27 | 0 |
| step_flat | 20.8 s (3.2%) | 0 | 470 | 19.1 s (3.0%) | 82 | 583 |
| step_ball | 13.6 s (5.5%) | 0 | 289 | 13.4 s (5.4%) | 91 | 221 |

- **Per move.** O4b's median per move is 135, 106, 109 and 72 µs; tier B's is 426, 101, 791 and 107 µs. The p90 of O4b's ratio to tier B on the same move is 5 to 8, because tier B often proves a move in one stretch query that O4b splits.
- **Estimated whole job.** The job less tier B's check plus the candidate's, against check-off:

  | Case | O4b | O5a |
  | --- | --- | --- |
  | blisk_flat | 2.21× | 2.14× |
  | blisk_ball | 1.21× | 1.20× |
  | step_flat | 1.25× | 1.25× |
  | step_ball | 1.22× | 1.22× |

  The estimate assumes the same moves; a build that splits differently changes it.
- **O4a and O5b, first 500 moves of each case:**

  | Case | O4a | O5b |
  | --- | --- | --- |
  | step_ball | 14.5× tier B | 2.84× |
  | blisk_ball | 631× (one move 47.6 s) | 1.41× |
  | blisk_flat | over 1,200 s against tier B's 113 s (cut off) | 0.1% |
  | step_flat | over 1,200 s (cut off) | 18% |

### Soundness

Criterion 1 of the record. Each cell gives the moves judged, the poses per move, the deepest point found, and whether any pose was deeper than 0.01 mm.

**O4b proved, by the checker in measure C (`face_gap`):**

| Case | Moves | Poses | Deepest | Deeper than 0.01 |
| --- | --- | --- | --- | --- |
| blisk_flat | 8 | 16 | 0.000286 | none |
| blisk_flat | 24 | 16 | 0.004321 | none |
| blisk_ball | 8 | 16 | 0.001291 | none |
| blisk_ball | 24 | 16 | 0.003750 | none |
| step_flat | 24 | 16 | 0.0 | none |
| step_ball | 24 | 16 | 0.0 | none |

**O4b proved where tier B failed:**

| Case | Judge | Moves | Poses | Deepest | Deeper than 0.01 |
| --- | --- | --- | --- | --- | --- |
| blisk_flat | `face_gap` | 5 | 64 | 0.009928 | none |
| step_flat | `face_gap` | 24 | 16 | 0.006972 | none |
| step_ball | `face_gap` | 24 | 16 | 0.007670 | none |
| blisk_flat | `clearance` | 5 | 64 | 0.010520 | 1 pose |
| step_flat | `clearance` | all 470 | 64 | 0.009771 | none |
| step_ball | `clearance` | all 289 | 64 | 0.009597 | none |

The blisk_flat `clearance` pose is beside a sharp edge, where the tool-side measure reads a little deeper than measure C. This is the limit the guide states (0.0107 mm on a test part).

**O5a proved, by the checker's tool-side measure (`clearance`):**

| Case | Moves | Poses | Deepest | Deeper than 0.01 |
| --- | --- | --- | --- | --- |
| blisk_flat | 200 | 64 | 0.006590 | none |
| blisk_ball | 200 | 64 | 0.007594 | none |
| step_flat | 200 | 64 | 0.004288 | none |
| step_ball | 200 | 64 | 0.005588 | none |
| step_flat, where tier B failed | 200 | 64 | 0.008002 | none |
| step_ball, where tier B failed | 200 | 64 | 0.008560 | none |

**The STEP cases are judged on the refined mesh,** within 0.003124 mm of the exact faces, not on the exact faces. Up to 185 of the moves that tier B failed and O4b or O5a proved have a pose between 0.006876 and 0.01 mm, which the exact faces could move either way within the triangles' error.

### The two measure Cs

This is what lies behind criterion 2, agreement with tier B.

At one pose of blisk_flat move 24903 (fraction 0.0476):
- tier B's pose query reads the layer, 0.0125 mm;
- the checker reads 0.001852 mm at its finest setting;
- brute force, by the product's clip rule, reads 0.001849 mm counting no point deeper than the layer, and 0.0125 mm (26 faces) counting such points as the layer.

So tier B and the checker differ by definition. Tier B, by record 0729's *Layer*, reads a tool point deeper than the layer below a face as the layer. Here these points belong to faces whose prisms the 16 mm cutting part passes through far below them. `face_gap`, and O4b's slab, which stops at the layer, count nothing deeper. All of O4b's 764 extra proofs are of this kind.

A slab running 100 mm deep fails every move of both STL cases, so tier B's rule also depends on which faces its search reaches, and O4b does not reproduce it. Matching tier B exactly would need a deeper slab limited as tier B's search is; that is not built.

Whether the extra proofs are acceptable is the owner's call. By the checker's measure C they are within the tolerance, and by the tool-side measure no surface point is deeper than it except the one pose above.

### Determinism

Criterion 5. O4b's and O5a's verdicts with the moves shared over 2 and 4 threads are identical to one thread on blisk_flat and step_ball (`threads` mode). Each move's verdict depends on that move alone.

### The 1.41 relation

Criterion 4, the `ratio` mode: a 3 mm flat end with random leans up to 60 degrees and depths of 0.001 to 0.021 mm, checker tolerance 1e-4 mm.

| Surface | Poses where both measures show a cut | Largest ratio, measure C to tool-side | Above √2 |
| --- | --- | --- | --- |
| A plane | 64 | 1.4135 | 0 |
| A 90 degree edge | 26 | 96.5 | 4 |

At the edge the rim sits deep by measure C while the edge itself is barely inside the tool, so the tool-side depth is tiny. This is the disagreement record 0730 expected at a part's sharp edge, and it is much larger than √2 there. The `slabtest` pose (a flat end leaning 20 degrees, 0.011 mm deep in a plane) fails measure C and passes the tool-side measure, which agrees with a ratio between 1 and √2.

## What is not done

- **The bull-nose keyway case.**
- **The checker's full 64 poses for `face_gap` on every class.** Its speed allowed 16 poses on 8 to 24 moves a class.
- **Judging on the exact STEP faces** (`Geometry::of_faces`).
- **O4b's reproduction of tier B's deep-layer reading.**
- **The product's SIDE_MARGIN and the layer floor's margin** in the slabs.
- **A product build:** these are replay estimates of the check alone.

## Files

- `src/main.rs`: the harness (candidates, judges, the self-tests).
- `src/gjk.rs`: GJK, the tool's support, the BVH, the slabs and the ratio test.
- The patch in `crates/openchuck-path` (simultaneous.rs, brep.rs, surface.rs): the move log and the refined-mesh dump. It is spike only.

The logs and verdicts are not kept: 100 MB, and regenerated by the steps above.
