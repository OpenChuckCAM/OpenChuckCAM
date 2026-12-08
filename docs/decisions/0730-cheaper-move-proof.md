# 0730: SP-16, a cheaper proof for the Thorough gouge check (OP-12, NFR-04, NFR-06)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane SIMUL-EDGE on 29 Nov 2026. It is the spike of step 4 of the plan that followed the review of the Thorough gouge check (decision 0729, OI-2310). The project owner approved that plan on 29 Nov 2026, option A, steps 1 to 4, relayed by the coordinator (decision 0049). The coordinator approved this spike's plan on the same day.
- **Date:** 29 Nov 2026.
- **Spike branch:** `spike/sp-16-cheaper-move-proof`. The code is in `spikes/sp16-move-proof/`, a separate Cargo project with an empty `[workspace]` table, and the write-up is in `RESULT.md` beside it. It is never merged.
- **Requirements:**
  - OP-12: never cut into the model beyond the tolerance for the tool.
  - NFR-04: the time it may cost.
  - NFR-06 and GC-07: determinism.
- **Runs after:** step 2 of the plan is merged (the placement of a flat end on a STEP part's checked surface, and the fitter's reading at the contact), so that the STEP cases' moves can be proven at all.
- **Builds on:** decision 0729 (the Thorough gouge check, its plan step 4) and accepted [decision 0255](0255-bounded-tool-contact-checker.md) (the independent checker). Amends nothing.
- **Open items:** adds OI-2311 (listed under *Open items* below).
- **Number:** 0730, assigned by the coordinator on 29 Nov 2026 (rechecked at release). Until then the record was named after the lane (SIMUL-EDGE-2). Its open item had the provisional number OI-9978 until release; the coordinator assigned OI-2311 on 1 Dec 2026.

## Context

### Question

Can the Thorough gouge check prove every move within the tolerance for the whole tool at a small fraction of today's cost? The spike answers it in each of two measures, so that the owner can decide which measure the check uses on numbers:

- **M-C, tier B's measure C** (the owner's answer to 0729 Q2, 26 Nov 2026): no tool point lies deeper than the tolerance t under a face, along the face's normal, within the face's prism and under its convex neighbours' clip planes.
- **M-T, the independent checker's tool-side measure** (decision 0255, `Geometry::clearance`): no surface point lies deeper than t inside the tool.

**Which measure the check uses is the owner's decision (Q-MEASURE, OI-2311), not this lane's.** The spike gives the numbers. The review found that the two measures disagree on about 0.4% of moves, and by up to about 1.41 times at a flat end's sharp rim and at a part's sharp edge (derived for a plane and a 90° edge only). The evidence is in [`docs/archive/0729-review-lanes/`](../archive/0729-review-lanes/README.md) (record 0729's pull request).

## Decision

The spike is run as follows.

### Candidates

- **O4a (M-C).** Second-order stretches inside today's gap query (review lane B, 3.3). A move is cut into stretches by the turn's sagitta e = f²/8 · (θ²ρ + 2|θ||s|), not by first-order travel. Each stretch is asked as one swept query, with the allowance less e.
- **O4b (M-C).** Separation against per-triangle slabs (lane B, 3.2). Each triangle's measure-C slab, a convex polytope, is built once. The swept, grown tool (the hull of two poses, grown by e) is tested against it by GJK.
- **O5a (M-T).** Separation of the swept tool, shrunk by t, from the triangles (lane B, 3.1). It is lane B's prototype, rebuilt:
  - the shift term is added to e;
  - a fixed rounding margin;
  - the ball, bull nose and tapered ball as closed-form supports.
- **O5b (M-T).** One drop of the tool shrunk by t per sample (lane C, form B), with today's sampling rule.

### Throwaway build

The spike crate depends on `openchuck-path`, `openchuck-types` and `openchuck-testkit` by path, at the SE-2 head. It replays moves logged from the product: lane B's counter format, generated with `--thorough-gouge-check` on the archive's cases. Each candidate gives, per move, proven or failed, and the queries or tests it used.

Cases:
- `blisk_flat` (STL, 3 mm flat end), all moves;
- `step_flat`, its first 10,000 moves, on the refined tessellation;
- `blisk_ball` and `step_ball`;
- a bull-nose case: a 6 mm keyway with a 0.5 mm corner;
- a synthetic set: a plane at several leans, a 90° edge, a thin wall, and the closed forms of decision 0255.

### Pass criteria

1. **Soundness**, judged by the checker in the candidate's own measure (`face_gap` for O4, `clearance` for O5):
   - of the moves a candidate proves, no pose sampled at 64 points along the move is deeper than t, within the checker's interval;
   - of the moves it fails, every one has a sampled pose deeper than t, or lies within the checker's interval of it;
   - property tests over random moves with a turn, over analytic parts, at 256 cases;
   - decision 0211's counterexample, as a pass just inside the tolerance and a fail just outside it.
2. **Agreement with today, for O4a and O4b:** their verdicts equal tier B's on every replayed move, or each difference is explained by a checker reading.
3. **Cost:** single-thread time per move against tier B's on the same moves (median, p90 and max), on an idle machine. The lane's proposal for "cheap enough to be on by default" is at most 2 times the check-off generation time on `blisk_flat` and `step_ball`. The coordinator puts that number to the owner with Q-MEASURE, after the spike's results.
4. **The 1.41 relation** between M-C and M-T: a property test on flat ends over planes at random leans and 90° edges shows the ratio of the two depths, or refutes the bound.
5. **Determinism:** the same verdicts at 1, 2 and N threads.

### If it fails

- If no candidate is sound, the proof stays as tier B, with the plan's steps 1 to 3.
- If only the M-T candidates are cheap enough, the owner decides Q-MEASURE with that cost difference stated.
- If none is cheap enough, the setting stays optional, and the work limit (Q-THOROUGH-FLAT, c1 or c2) is the fallback.

## Open items

Added (numbered at release, 1 Dec 2026):

- **OI-2311** (29 Nov 2026): Q-MEASURE, the owner's choice of the Thorough gouge check's measure (tier B's measure C or the checker's tool-side measure), and the cost the owner counts as "cheap enough to be on by default". It is asked after SP-16's results. **Closed 5 Dec 2026:** the project owner answered (a), relayed (decision 0049): measure C, in the checker's version, which counts nothing deeper than the layer (O4b as built in the spike; see *Verification*, criterion 2). The default for every tool shape, for new operations only, is the next build; it is not started.

## Verification

### Where the run is

The spike ran on 5 Dec 2026, after the plan's step 2 merged (#1057, #1088).

- **Branch:** `spike/sp-16-cheaper-move-proof`, at `c517b9ad`, with `main` `50d2aeb6` merged in.
- **Write-up:** the full method, tables and judges are in `spikes/sp16-move-proof/RESULT.md` on that branch. This section summarises them.
- **Product patch (spike only, never merged):** it logs every move the Thorough check examines, with its exact motion, tier B's verdict and its single-thread time, and dumps the refined STEP mesh with each triangle's error.
- **Machine:** release builds on a 4 vCPU Linux container, one thread.
- **Cases:** the public blisk as STL and as STEP, each with a 3 mm flat end and a 3 mm ball. Every move is replayed: 116,853, 135,081, 93,003 and 98,148.
- **Deviations from this record's plan:**
  - step_flat is replayed whole, not only its first 10,000 moves;
  - the bull-nose keyway case was not run;
  - the synthetic set is covered only by a plane self-test and the ratio test;
  - the checker's `face_gap` is used at 16 poses on 8 to 24 moves a class instead of 64 poses, because of its speed (about 25 s a pose on the whole refined STEP mesh). `clearance`, and the product's pose query as a second judge, are used at 64 poses.

### Results against the pass criteria

1. **Soundness.**
   - **O4b**, measure C by the checker's `face_gap`: no proved move it sampled was deeper than the tolerance, in all four cases.
     - That holds also for the moves it proved where tier B failed (53 checked).
     - By the tool-side `clearance` on all 764 of those, one blisk_flat pose is 0.01052 mm, beside a sharp edge (the guide's known limit); none other is deeper than 0.01 mm.
   - **O5a**, by `clearance`, 200 proved moves a case at 64 poses: none deeper.
   - The STEP cases are judged on the refined mesh (largest error 0.003124 mm), not the exact faces.
2. **Agreement with tier B.**
   - O4b never failed a move tier B proved (0 of 443,085).
   - It proved 5, 0, 470 and 289 moves tier B failed (blisk_flat, blisk_ball, step_flat, step_ball). Each such difference is a difference of definition, shown at one pose by brute force:
     - tier B reads a tool point deeper than the layer below a face as a cut at the layer (record 0729, *Layer*): here, faces whose prisms the 16 mm cutting part passes through far below them;
     - the checker's `face_gap`, and O4b's slab, which stops at the layer, count nothing deeper.
   - O4a was too slow to replay in full (see 3).
3. **Cost** (single thread, check time against tier B's check on the same moves):
   - **O4b:** 5.7%, 19.7%, 3.2% and 5.5%.
   - **O5a:** 5.4%, 19.3%, 3.0% and 5.4%.
   - **O4b's estimated whole job** (the job less tier B's check plus O4b's), against the job with the check off: blisk_flat 2.21×, blisk_ball 1.21×, step_flat 1.25×, step_ball 1.22×. Against the proposed bar of at most 2 times on blisk_flat and step_ball, blisk_flat is just over and step_ball within.
   - **O4a** (one full-search swept query per stretch), first 500 moves: 14.5× tier B on step_ball, 631× on blisk_ball, and over 10× on the two flat-end cases, where the run was cut off.
   - **O5b** (one drop of the shrunk tool per sample): 1.4× to 2.8× tier B on the ball cases, less on the flat-end cases.
4. **The 1.41 relation**, a flat end with random leans:
   - on a plane, the ratio of measure C's depth to the tool-side depth is at most 1.4135 (64 poses);
   - beside a 90 degree edge it reaches 96 (4 of 26 poses above √2).

   The bound holds on a plane and does not hold at an edge.
5. **Determinism:** O4b's and O5a's verdicts are identical at 1, 2 and 4 threads on blisk_flat and step_ball.

### Reading

- **O4b** keeps measure C, the measure the owner accepted (decision 0729, Q2; Q-011 of 5 Dec 2026). It costs a small fraction of tier B's check. It is the candidate to build for one default for all tool shapes (the owner's answer to Q-013).
- **Q-MEASURE (OI-2311) answered (a)** by the project owner on 5 Dec 2026, relayed (decision 0049): measure C, in the checker's version, which counts nothing deeper than the layer. That is what O4b implements, so its 764 extra proofs stand as proofs in the chosen measure, and tier B's deep-layer reading is not kept.
- **Not reproduced by the spike:** the product's SIDE_MARGIN and the layer floor's margin.
- **blisk_flat is still about 2.2×** with O4b. Further speed is possible, by caching each triangle's last separating plane (the review's idea 3.x), but it was not measured.

### Not verified

- the bull nose;
- the exact STEP faces;
- a product build: these are replay estimates of the check alone, and a build that splits moves differently changes them;
- `face_gap` at 64 poses on every class.

Nothing here verifies generated G-code (NFR-12).
