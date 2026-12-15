# 0277: Exact ball drops on STEP parts for helical, indexed, rest and simultaneous finishing (lane STEPALL-X2; issue #349)

- **Status:** accepted by the project owner on 30 Oct 2026 (Europe/London). The owner read the condensed record in the coordinator session and approved it there; the acceptance was relayed to this lane session by the coordinator session (session_01CFw3bzew7zizFQ91L5tvT7), as decision 0049 allows. Originally: Proposed 29 Oct 2026.
- **Date:** 29 Oct 2026 (Europe/London).
- **Lane:** STEPALL-X2, branch `claude/lane-stepall-x2-ball-drops`, from `main` at `d5d0a74` (library family 0.26.0), with `main` at `f100c14` (0.27.0) merged once before the pull request. Issue #349 (STEPALL-0211 step 4 of 6), parent #257.
- **Requirements:** IMP-02, OP-02, OP-04, OP-05, OP-11, OP-12, OP-21, OP-23, SET-09, GC-07, NFR-04, NFR-05, NFR-06, NFR-07, NFR-12. Verification plan 4.1 (the 0.005 mm tessellation share of the 0.01 mm toolpath tolerance) and the *Exact surfaces* note of section 5.
- **Builds on:** [decision 0209](0209-step-geometry-for-every-strategy.md), [decision 0210](0210-step-face-sets-for-region-strategies.md), [decision 0211](0211-step-accuracy-measured.md) (accepted: query foundations, then ball drops; the 2-times limits of OI-835), [decision 0255](0255-bounded-tool-contact-checker.md) (accepted: the bounded checker), [decision 0256](0256-no-fixed-toolpath-mesh-qualifies.md) (accepted: no fixed finer toolpath mesh qualifies, accuracy left to STEPALL-X), [decision 0260](0260-exact-face-and-trim-queries.md) (accepted: the exact queries this drop builds on).
- **Open items:** OI-833 closed. Progresses OI-81 (ball tools done; other profiles are lane STEPALL-X3, #350), OI-835 (both limits met for the in-scope strategies, below), OI-1040 and OI-1041. New: OI-1110 (a last-bit library/application difference that exists on `main`), OI-1111 (no normal cone for rational patches), OI-1112 (the containment boundary is still the tessellation's window).
- **Numbers:** record 0277 and OI-1110 to OI-1112 from the coordinator's allocation (0277 to 0281, OI-1110 to OI-1129), checked free on `main` and every unmerged branch on 29 Oct 2026 and again after merging `main`. No project schema number: nothing stored changes. No library version change: the public API is additive and `cargo semver-checks -p openchuck-path --baseline-rev origin/main` passes (202 checks), as the Merge Manager ruled.

## Context

Every drop-based strategy on a STEP part dropped the tool onto the import's tessellation (OI-81), which lies up to 0.043 mm off the exact faces on the blisk (decision 0211, M1), so the zero-stock finishing operations cut 0.032 to 0.044 mm into the exact faces at the dropped poses (decisions 0211 and 0255). Decision 0260 made the exact queries two to three orders of magnitude cheaper, but measured decision 0211's probe (21 unlimited distance queries a drop, no seed) at 12.6 ms a drop on the blisk against 54 µs for a tessellation drop. Issue #349 asks for an exact ball drop with a justified search and error bound (not the kernel's deflection), the region, avoid and check sets as exact faces (OI-833), accuracy shown by the bounded checker, and generation within 2 times the import-tessellation baseline for the whole job and for every operation, before any strategy adopts it.

## Decision

1. **The drop is a branch and bound on the exact faces, not a search band about the tessellation's answer.** A ball of radius `r` moves along the tool line; a face point `p` is first held by the ball at the tip offset `lift(p) = z + sqrt(r^2 - rho^2)` (`z` along the axis from the ball's centre at offset 0, `rho` from the axis), and never when `rho > r`. The drop is the largest `lift` over the faces. No bound is taken from the tessellation.
   - Every point the search evaluates is a point of a face, so its `lift` is a real contact: the best found is never above the answer.
   - Every part the search passes over has a proven upper bound on its `lift` no higher than the best found plus `DROP_TOLERANCE`, 1e-4 mm: the answer is never more than that above the best found. Where a search would stop at its budget (decision 0260's 4,096 pieces), the tip is raised to the bound it stopped at, never below the true contact: the error is then a gap, not a gouge, and `ExactDrop::raised` reports it. No drop in any measurement below reached a budget.
2. **Faces.** Faces are visited highest bound first (the ball against each face's box); a face whose bound cannot beat the best is passed over.
   - **Boundary** (trim loops, or the parameter box of an untrimmed face): segments are visited highest bound first after a pass over runs of 16 segments; each segment is searched by halving its parameter, each piece bounded by the ball and the capsule of decision 0260 (the ball's highest reach to a ball about the piece's middle image, and to a capsule about its chord of radius `bend w^2 / 8`). Boundary points are the images of the loop polylines, as the closest-point search reads them (OI-1040).
   - **Inside an analytic face:** where the largest `lift` is at an inside point, the ball's centre lies on the face's normal at distance `r`, on an offset surface of the same kind: planes, cylinders, cones and spheres by a quadratic, the torus by a quartic, and a cone's apex as a point of its own. Each root is kept when its foot is inside the trims.
   - **Inside a B-spline face:** the hull cells of decision 0260. The distance from a point to a cell's boxes (axis-aligned and along the cell's frame) is convex, so the highest offset at which the ball reaches them is found by Newton steps from above, each an upper bound. A cell's middle gives a contact; a few Newton steps of the contact condition from a middle that beats the best tighten it.
   - **The normal-cone test.** A face's largest `lift` is where the ball rests tangentially (centre at `p + r n` or `p - r n` on the line), on its boundary (settled by the boundary search), or on a crease. A cell whose normals lie in a cone of axis `m` and half angle `theta` (from the cross products of its net's differences, which hold `S_u x S_v` for a polynomial patch) cannot hold a tangent point when the line keeps further than `2 r sin(theta / 2)` from both boxes shifted by `+- r m`; it is passed over. It is not applied to a rational patch whose weights differ by more than rounding (OI-1111), nor along a crease (an interior knot repeated to the degree, where the patch is only continuous: found by a unit test before any part had one). This is the critical-point test decision 0260 left open; for drops it also settles OI-1041's focal case. Without it, cells along a trim edge near the contact, where the untrimmed surface continues higher, were split to the tolerance (up to 1,400 cells and 1.2 ms a drop on the blisk).
3. **Profiles.** Only a tool whose lower envelope is a ball centred on its axis one radius above its tip (a ball end, or a ball end grown for stock to leave) has an exact drop (`ball_radius`). Any other profile falls back to the tessellation drop.
4. **Adoption per strategy, by an explicit choice.** `Strategy::exact_contact` (default false) says whether a host machines a STEP part with that strategy on exact contacts. It is true for helical, indexed, rest and simultaneous finishing, each measured within both limits below; rotary roughing, pencil clean-up and axial finishing keep the tessellation (outside this lane; axial and pencil are lane STEPALL-X3). Rest detection is unchanged. The application then builds every surface of the operation with `BrepSurface::with_exact_drops(true)`, when the tool is a ball (a tool without an exact drop rests on the tessellation, so its face sets stay the faces' triangles to match; found in review, see *Verification*): the part (and through `CompositeSurface` the held regions and tabs beside it, SET-09 and OP-21), the stock-to-leave zones, and the region, avoid, check and watched face sets, which become exact faces instead of their triangles (OI-833). A surface's `drop_accuracy` (0 for a mesh, the tolerance for exact drops) widens the region test (`RegionConstraint::allows`) and the watched-surface warnings by the drops' accuracy, so mesh behaviour is unchanged; the on-surface test uses a limited search (`SurfaceSource::within`). The containment boundary is still the window of the set's tessellation (OI-1112).
5. **Notes.** On a STEP part the operation note says "drops the ball-end tool on the STEP part's exact faces, to within 0.0001 mm, not on its tessellation" where it does, and names the tessellation and its deflection otherwise (decision 0209 item 4.4, OI-830). Nothing in it implies the output is safe (NFR-12).
6. **Kernel isolation and API.** Everything is in `openchuck-path` (`brep.rs`, new `brep/drop.rs`, additions to `brep/hull.rs` and `brep/trim.rs`, `surface.rs`, `region.rs`, `composite.rs`, `strategy.rs`) on the plain B-rep data, and in `openchuck-app` (`operation.rs`, `selection.rs`). Additive library API: `BrepSurface::drop_ball`, `with_exact_drops`, `exact_drops`, `ExactDrop`, `ball_radius`, `DROP_TOLERANCE`, and the provided methods `SurfaceSource::drop_accuracy`, `SurfaceSource::within` and `Strategy::exact_contact`.

## Verification

Tests written from the requirement, without the kernel (`crates/openchuck-path/tests/brep_drop.rs`, `src/brep/tests.rs`):

- every kind of trimmed face (plane, cylinder, cone, sphere, torus, a rational B-spline, a polynomial one and a creased one) against the highest `lift` of a brute-force sampling, 60 random lines each: never below a sample (less the tolerance), and the answer is a point of the face; a ball on the point of a cone; a ball grown for stock to leave drops as the larger ball; the same answers on four threads and in reverse order; a line that is not a number and a flat tool give no exact drop; region, avoid and check face sets judged as exact faces on a banded bar, where most exact contacts are off the triangles (OI-833);
- the normal cone holds every normal of polynomial cells, stored and split; a rational cell has no cone; the cell distance is a lower bound on the distance to the cell, with its gradient as its slope;
- a contact inside a facet of the tessellation (where a tool without an exact drop can rest) is on the triangles but not on the exact face set, so exact face sets go only with exact contacts (`req_op_02_a_tessellation_contact_is_not_on_the_exact_face_set`); review of the pull request found that the application gave exact face sets to non-ball tools too, now fixed, with a bull-nose face-set test in the application;
- in the application, the face-set tests of decision 0210 (helical, indexed, simultaneous) pass on exact contacts, and the note test names exact or tessellated contact; all 39 STEP-kernel tests pass.

Local coverage of the new file on its own tests: `brep/drop.rs` 94.7 % of lines; the lines left are the defensive branches of NFR-07 (a budget reached, a Newton step that is not finite, a B-spline face without hull cells).

## Measurements

Machine: Intel Xeon @ 2.10 GHz, 4 cores, 15 GB, cloud container, release build, nothing else running for the timings. Inputs: `testdata/step/valid/blisk.step` (SHA-256 `0e472ff5…b646`) placed as decision 0211 places it; the corpus parts of `testdata/step/valid/`. Harness: decision 0211's `step_accuracy` example, with a new form (d), the STEP part with exact contacts for the strategies that take them, which is what the application now makes; (b) is the STEP part on the import tessellation. Source of the timings `02f0da2` (binary SHA-256 `4971f053…70fd`, worker `39cb62c2…38f7`); raw outputs are kept with the lane's evidence.

**One drop, one thread** (`step_queries`, decision 0260's lines: a 1 mm ball dropped along the normal at every eighth vertex moved 1 mm off; mean µs):

| Part | Tessellation drop | Exact drop |
| --- | ---: | ---: |
| blisk | 44.3 | 52.0 |
| box / cylinder / cone | 8.4 / 20.2 / 19.2 | 3.2 / 6.2 / 5.3 |
| sphere / torus | 24.1 / 28.3 | 32.4 / 16.1 |
| filleted_box / rotary_blank_drilled | 24.4 / 77.6 | 11.7 / 7.1 |
| bspline_face / extruded_spline | 49.9 / 52.0 | 27.3 / 45.1 |
| revolved_spline / revolved_spline_partial | 31.2 / 29.1 | 89.3 / 66.9 |
| hex_bar / shouldered_shaft | 15.4 / 66.6 | 4.4 / 20.5 |

On helical-finishing lines of the blisk (radial, X every 0.5 mm, A every 6 degrees, 6,900 lines) the exact drop's mean is 20.9 µs against 24.2 µs (p99 108 µs, max 511 µs; at most 60 cells and pieces a drop). Before the normal-cone test it was 87 µs (p99 1.15 ms). The revolved splines are rational patches with varying weights, which get no cone (OI-1111).

**The 2-times limits (OI-835)**, blisk, full stepovers, the six operations that succeed in machining order on the stock the ones before left, five interleaved runs of each form at one and four threads, all 60 timed trials successful; median generation seconds:

| Operation | 1 thread: b | d | d/b | 4 threads: b | d | d/b |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Rotary roughing (unchanged) | 1.289 | 1.313 | 1.02 | 0.982 | 0.973 | 0.99 |
| Rest machining | 8.343 | 10.072 | **1.21** | 5.124 | 3.091 | **0.60** |
| Pencil clean-up (unchanged) | 2.596 | 2.664 | 1.03 | 3.504 | 3.620 | 1.03 |
| Helical finishing | 7.613 | 9.413 | **1.24** | 2.610 | 2.606 | **1.00** |
| Axial finishing (unchanged) | 28.835 | 28.998 | 1.01 | 11.980 | 13.452 | 1.12 |
| Indexed finishing | 0.0761 | 0.0994 | **1.31** | 0.0439 | 0.0395 | **0.90** |
| Job generation | 48.98 | 52.58 | **1.07** | 23.11 | 23.76 | **1.03** |
| Job wall time (with simulation) | 764 | 767 | 1.00 | 221 | 217 | 0.98 |

The unchanged operations run the same code in both forms; their spread (0.99 to 1.12) is the machine's. Rest and helical on four threads vary most from run to run (the drops are shared by four threads), which is why each of the five runs alternates the forms. The exact forms make fewer drops (helical 238,775 against 257,515), as the fitter needs fewer between smoother contacts.

**Simultaneous finishing** refuses the blisk on both forms at the same move, as decision 0211 documents: "cannot keep the move to X 20.006, A 12039.640 within the tolerance: it would cut 0.1401 mm into the surface" on (b) and 0.1432 mm on (d), after 100 s on (d). Its limits are measured on the two corpus parts decision 0211 used (quick stepovers, five runs each, medians), with helical beside it:

| Part | Operation | 1 thread: b | d | d/b | 4 threads: b | d | d/b |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: |
| cone | helical | 0.898 | 0.096 | 0.11 | 0.250 | 0.037 | 0.15 |
| | simultaneous | 1.506 | 0.165 | 0.11 | 0.820 | 0.060 | 0.07 |
| revolved_spline | helical | 1.282 | 2.341 | **1.83** | 0.359 | 0.656 | **1.83** |
| | simultaneous | 3.946 | 5.797 | 1.47 | 1.614 | 1.718 | 1.06 |

The revolved spline's helical finish is the closest to the limit: its patch is rational, so it gets no normal cone (OI-1111).

**Accuracy** (the bounded checker of decision 0255: every fed pose and the quarter, middle and three-quarter points of every fed move, intervals at most 0.0005 mm wide; M2 qualified in every run). "Within 0.01 mm" is the harness's new verdict on the proven deepest cut and the largest contact gap against the toolpath tolerance.

| Part | Operation | Form | Deepest cut | Proven at most | At the poses | Largest gap | Within 0.01 mm (cut, gap) |
| --- | --- | --- | ---: | ---: | ---: | ---: | --- |
| cone | helical | b | 0.0090 | 0.0094 | 0.0090 | 0.0005 | yes, yes |
| | | d | 0.0001 | 0.0006 | 0.0000 | 0.0005 | yes, yes |
| | simultaneous | b | 0.0090 | 0.0094 | 0.0090 | 0.0002 | yes, yes |
| | | d | 0.0000 | 0.0005 | 0.0000 | 0.0002 | yes, yes |
| revolved_spline | helical | b | 0.0191 | 0.0196 | 0.0191 | 0.0095 | **no**, yes |
| | | d | 0.0000 | 0.0005 | 0.0000 | 0.0002 | yes, yes |
| | simultaneous | b | 0.0169 | 0.0174 | 0.0169 | 0.0095 | **no**, yes |
| | | d | 0.0000 | 0.0005 | 0.0000 | 0.0002 | yes, yes |

The blisk at full stepovers (all six successful operations, both forms; 40,100 to 782,464 stations an operation):

| Operation | Form | Deepest cut | Proven at most | At the poses | Largest gap | Within 0.01 mm (cut, gap) |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| Rotary roughing (0.3 left) | b, d | 0 | 0 | 0 | 0.0071 | yes, yes |
| Rest machining | b | 0.0426 | 0.0430 | 0.0426 | 0.0102 | **no**, **no** |
| | d | 0.0041 | 0.0045 | 0.0001 | 0.0040 | yes, yes |
| Pencil clean-up (unchanged) | b, d | 0.0342 | 0.0347 | 0.0342 | 0.0065 | **no**, yes |
| Helical finishing | b | 0.0426 | 0.0430 | 0.0426 | 0.0102 | **no**, **no** |
| | d | 0.0041 | 0.0045 | 0.0001 | 0.0040 | yes, yes |
| Axial finishing (unchanged) | b, d | 0.0428 | 0.0432 | 0.0428 | 0.0092 | **no**, yes |
| Indexed finishing | b | 0.0318 | 0.0322 | 0.0317 | 0.0086 | **no**, yes |
| | d | 0.0039 | 0.0044 | 0.0001 | 0.0036 | yes, yes |

With exact contacts the dropped poses lie within the checker's resolution of the exact faces, at face edges as elsewhere: the trim polylines of OI-1040 did not show at any pose on the blisk or the corpus. What remains between poses is the path fitter's chord (its 0.004 mm limit, decision 0211 M2 item 3). Pencil and axial finishing keep the tessellation's cut until lane STEPALL-X3.

**Determinism and equivalence** (M4): on the corpus parts and the blisk, each form's toolpath and its posted G-code for both posts (Makera Z1 and LinuxCNC) are byte-identical at 1, 2 and 4 threads; through the application, both posts' programs are identical at 1, 2 and 4 threads, pass the replay gates, and equal the library's form (d) byte for byte. The library's and the application's paths are equal on the corpus; on the blisk's full sequence they differ by 1.2e-12 mm in indexed finishing's entry move at quick stepovers and 1.35e-9 mm in axial finishing's contact length at full stepovers, with byte-identical G-code; the first exists on `main` with the tessellation drop too (OI-1110). On the blisk's full sequence (form d, both posts, application regeneration 760 s at one thread, 217 s at four) every check passed; the harness now compares the paths to 1e-6 mm, a thousandth of the written resolution, and reports the largest difference and where it is (1.35e-9 mm, axial finishing's contact length).

## Alternatives considered

- **A search band about the tessellation's drop** (decision 0211's probe, refined with `project_within` and `project_from`). Its band needs a bound on the tessellation's error, which the kernel's deflection is not (decision 0211 M1), and its cost is in many whole-part distance queries.
- **A finer fixed tessellation** (decision 0256, accepted: none qualifies).
- **A smaller cell budget** (OI-1041): not needed for drops; the normal-cone test keeps a drop to tens of cells.
- **Splitting cells along the direction that bends most**, tried for the blisk's ruled blades: cells stayed long along the straight direction and never reached the tolerance near contacts (1,144 drops raised to their bound); the longer direction is kept.
- **A per-operation choice stored in the project**: not needed; the strategy decides, and none of the four exceeds the limits.

## Consequences

- **Output:** on STEP parts, helical, indexed, rest and simultaneous finishing with a ball end change: the poses lie on the exact faces (at most 0.0006 mm into them where measured, against 0.0094 to 0.0426 mm before), and their face sets are exact faces. STL parts, other tools and the other strategies are unchanged.
- **Documents:** this record; the decision index; `docs/open-items.md` (OI-833 closed; OI-81, OI-835, OI-1040, OI-1041 noted; OI-1110 to OI-1112 new); the verification plan's *Exact surfaces* note; the work breakdown's STEPALL row; the changelogs of `openchuck-path` and `openchuck-app`.
- **Later lanes:** STEPALL-X3 (#350: tapered-ball axial and flat-tool pencil) and STEPALL-Q (#351, OI-950, OI-951, OI-960, OI-961, OI-970) edit the same files: `crates/openchuck-path/src/brep.rs`, `brep/drop.rs`, `brep/hull.rs`, `brep/trim.rs`, `surface.rs`, `region.rs`, `strategy.rs`, `crates/openchuck-app/src/operation.rs`, `selection.rs` and the `step_accuracy` example.

## Follow-up, 29 Nov 2026: a B-spline piece that closes on itself is split across (issue #1014, lane SE-PERF)

**The defect.** A hull cell is halved along the direction in which its control net is longer, and that was measured between the net's corners (`Net::longer_in_u`). On a piece that closes on itself (a blade section modelled as one closed curve of degree 6, on the propeller of issue #801) the corners coincide across the closed direction, so every halving went the other way: after all 40 a cell was still the whole ring, 25.1 mm round in a box 10.8 mm across, with no width the other way, and its bound stood 0.72 mm above the best contact. A search on such a face could not settle. It used its whole budget of 4,096 cells and stopped, and the drop was raised to the bound it stopped at (item 1): the tool above the surface, so material is left; never a cut into the part. On that part 3,164 of the first 11,767 drops (27%) were raised, a drop took 22.9 ms against 88 microseconds on the repository's STEP test part, and generation with Exact STEP surface contact on did not finish in an hour (904 s with it off).

**The change.** Where a direction's corners are nearer than half the length of its two boundary control polygons, the direction is measured along those polygons; otherwise between the corners, as before. Only `Net::longer_in_u` changes. The stored tree, the dynamic halving of the ball drop and of the outline drop, and the closest-point and enclosure searches share it. Every split is still exact and every bound still holds its cell: the rule chooses which halving is made, not what a cell's bound is.

**Verification.**

- Tests, written first and seen failing on `main` at `f6b9a5b`:
  - `openchuck-path` `brep::tests::req_imp_02_a_piece_closed_on_itself_is_cut_across` (a rational patch of degree 6 by 3 closed in one piece): every leaf of its tree is under a quarter of the piece's size, and 40 halvings bring a cell under 0.001 mm. On `main`: "a leaf of 19.98 mm on a piece of 36.04 mm".
  - `brep_drop::req_op_12_exact_ball_drop_settles_on_a_piece_closed_on_itself` (that kind of face, trimmed; 144 tool lines towards the axis from all round, a 3 mm ball): every drop is at or above a dense sample less the drop tolerance, none is raised, and none looks at 2,000 cells and edge pieces. On `main` the drop finds no contact where the sample has one. 7.2 s uninstrumented (`cargo test --release`; `cargo-nextest` is not installed in the container).
- Suites, release: `openchuck-path` 165 library and 959 integration tests pass; `openchuck-app` 324 and 672; `openchuck-cli` 7, 35 and 50 end to end. No other test and no golden file changed. `cargo fmt --check`, `cargo clippy -p openchuck-path --all-targets`, `cargo xtask deps`, `licences`, `records` and `trace` pass.
- The propeller case with the rule behind a switch in a counting build of `e24ea63` (raw counters in [the archive folder](../archive/0277-issue-1014-closed-piece-split/README.md)), in the step that finds the faces across the axis:

  | | `main`'s rule | This rule |
  | --- | --- | --- |
  | Time a drop | 22.9 ms | 4.3 ms |
  | Searches stopped at their budget | 4,098 in 7,480 drops | 95 in 12,301 drops |
  | Drops raised to a bound | 27% | 2.5% |
  | Cells at the last halving | 596,249 | 0 |

  With `main`'s rule the run was still in that step after 10 minutes; with this rule it finished the step (20,655 drops) and the seeding and was refining when stopped at 1,724 s.
- The repository's STEP test part (the blisk, simultaneous finishing, 3 mm ball, exact contact on): the program is byte-identical under `main`'s rule and this rule (93,761 lines, one hash).

**Not verified, and what is left.**

- The propeller case with exact contact on, with the change (`main` at `f6b9a5b` with it, a plain build, 4 threads, alone), finished: 3,261 s and 20,017 lines, against 904.2 s and 8,477 lines with exact contact off. That is 3.6 times the tessellation run, outside the 2 times of OI-835. Simulate at a 0.1 mm cell: deepest overcut 0.0442 mm, none beyond one cell (0.0457 mm with exact contact off).
- The comparison with `main` is weak. `main` was stopped unfinished at 3,600 s, only 339 s more than this run took, and how far it had got is not known. What is measured is the table above: after 10 minutes `main`'s rule was about half way through the first step, which this rule finishes in a few minutes.
- **Found in that program, and not changed here:** with exact contact on it breaks the path at 3,214 places for shank clearance and leaves the surface there uncut; with exact contact off there is no such break. Traced with a print in `shank_clashes` (`simultaneous/hidden.rs`): the check compares two drops on one line, the cutting ball, dropped on the exact faces, and the tool with its shank, which has no exact drop and is dropped on the tessellation, and it calls a clash when the second rests more than a tenth of the tolerance (0.001 mm) above the first. In the first 100,001 calls the two differ by 0.02 mm at most, the two surfaces' own difference, and 14,842 (15%) are over 0.001 mm; none is a difference a shank could make. So these breaks compare two surfaces, not a shank with the part. The check is `main`'s, and shows now because the job finishes. No open item number is taken for it here: the coordinator files it.
- The change is not enough for that part. Three more causes were measured and are not changed here: the trim-edge search's bounds are the whole patch's (OI-2285); every shank check of simultaneous finishing repeats the seed's drop (OI-2286); a rational patch has no normal cone (OI-1111, now measured on a real part).
- An outline tool (a flat end, a tapered ball) on such a face: the outline drop shares the rule and was not run.
- Coverage was not measured (`cargo-llvm-cov` is not installed in the container). The STEP-kernel tests ran no tests there: CI shows them.
- Generated G-code remains the user's to verify (NFR-12).

Accepted by the project owner on 29 Nov 2026 (relayed by the coordinator, decision 0049).

## Follow-up, 29 Nov 2026 (second): a trim segment's bounds come from the cells it crosses (OI-2285, issue #1014, lane SE-PERF)

Built on the follow-up above (branch `claude/lane-se-perf-1014-local-edge-bounds`, stacked on `claude/lane-se-perf-1014-closed-piece-split`): without it a closed piece's cells are whole rings, and a cell's bounds are no tighter than the patch's.

**The defect.** The boundary search holds each loop segment's image in a ball, and within a bend of its chord (item 2). Both came from the derivative bounds of the whole patch (`bound.rs`). On a rational patch those bounds carry the whole control hull's size, so on the blade faces of the propeller of issue #801 the ball was 148 times the segment's real length and the bend bound about 15,000 times its real sag. Almost no segment could be passed over: about 242 were searched a drop, 74% of the drop's time once the closed pieces were split.

**The change.** A B-spline face's cells are built before its loops are indexed. A segment that stays in the search box takes the largest of each derivative bound over the leaf cells its parameter box meets, each cell's bound worked out by the same `bound::derivatives` on the cell's own Bezier net (`Net::derivatives`), once a cell, and never more than the whole patch's. A cell's net is an exact piece of the patch, so the bounds hold on the cell by the argument of `bound.rs`; the cells tile the search box, so the largest holds along the segment. Analytic faces, and segments that leave the search box, are as before. The ball drop, the outline drop and the closest-point boundary search read the same segment fields.

**A gap found by the new test, closed here.** The bend bound does not hold for a segment that reaches a crease of a B-spline face (a knot where the patch is only continuous): the image has a corner there, and no second derivative bounds how far it strays from its chord. With the bounds tight the soundness test caught it: a point 0.0911 mm off the chord against a bound of 0.0817 mm. The whole patch's bound on `main` has the same gap in principle; it was hidden by its looseness, the same test passes on the old code, and no case was found in which `main`'s bound fails. A segment that reaches a crease now has no bend bound (the ball alone, as for a segment that leaves the search box), on the new path and on the old one. No separate ticket: with this change no path uses the bound across a crease.

**A property of the exact drop, stated because this change shows it.** The drop fixes the tool's offset along its axis to `DROP_TOLERANCE`, 0.0001 mm. It does not fix which point of the surface it reports as the contact: every surface point that holds the ball within the tolerance of the highest contact will do, and for a ball of radius `r` those lie within about `sqrt(2 r x 0.0001)` of it, 0.017 mm for a 3 mm ball. The search reports the best it evaluated, so a change to the order of the search can report a different one. A cutting move's time is `60 x |contact travel| / feed` (`assemble.rs`, step 3), and the LinuxCNC feed word is the move's XYZ length over that time (`feed.rs`). So feed words can change while the poses do not. `main` has the same property. The owner decided on 29 Nov 2026 (relayed by the coordinator session) that the rule for these changes, no pose moving more than 0.0001 mm, covers poses only; a contact point made the same whatever the search order is OI-2293, optional and not built.

**Verification.**

- Tests, written first:
  - `openchuck-path` `brep::tests::req_imp_02_trim_segment_bounds_are_of_the_segments_own_size`: on a rational face closed in one piece, with a loop of 90 segments, the balls' diameters sum to under 3 times the edge's length. On the old code: "balls 507.4 mm across for 78.2 mm of edge".
  - `brep::tests::req_imp_02_cell_derivative_bounds_hold_over_the_cell`: a cell's bounds are at or above the first and second derivatives sampled on it, on that patch and 12 random rational ones. New with `Net::derivatives`.
  - `brep::tests::req_imp_02_trim_segment_bounds_hold_their_images`: 33 points of every segment's image lie in its ball and within its bend of its chord, on that face and 25 random rational patches with uneven and doubled knots. It passes on the old code and failed on the first form of this change, at a crease (above).
  - 0.2 s together.
- Suites, release, built in a target directory of their own: `openchuck-path` 168 library and 959 integration tests pass; `openchuck-app` 324 and 672; `openchuck-cli` 7, 35 and 50 end to end. No test and no golden file changed (the STEP-kernel tests, and so any STEP golden program, did not run in the container). `cargo fmt --check`, `cargo clippy -p openchuck-path --all-targets`, `cargo xtask deps`, `licences`, `records` and `trace` pass.
- The six reference cases, without and with the change ([the archive folder](../archive/0277-oi-2285-local-edge-bounds/README.md)): the lobed part, the crankshaft, the STL blisk with a ball end and with a flat end, and the STEP blisk with a flat end are byte-identical. The STEP blisk with a 3 mm ball end and exact contact on (93,760 lines) differs:
  - Poses, read through a copy of the post with 7 decimals: 312 lines differ, in Z only, by 0.000095 mm at most. As posted (3 decimals), 21 Z values differ by one last digit.
  - Feed words: 355 moves, by 0.04% at the median and 12% at most. Each has a different contact length (1,610 moves have; the largest difference is 0.0111 mm, inside the 0.017 mm above); 317 of them have the same start and end pose as written. The largest, recomputed: XYZ length 0.0050000 mm in both; contact length 0.0131337 mm without and 0.0156600 mm with; time 0.0017214 s without (the machine's axis limit, longer than 60 x 0.0131337 / 480) and 60 x 0.0156600 / 480 = 0.0019575 s with; F = 0.005 x 60 / time = 174.27 and 153.26, which the programs write as F174.2 and F153.2 (the archive lists all 355).
  - No move is added, removed or reordered.
  - A first run of this proof was invalid (a build that linked the other tree's library, noticed by its hash) and was redone; the hashes first reported, `accac8e4` without and `7325fe20` with, stand, each repeated.
- The propeller case of issue #801, exact contact on, 4 threads, alone: generation takes 1,587 s, against 904.2 s with exact contact off: 1.76 times (3,261 s and 3.6 times with the first follow-up alone). This is the time to generate only. No program was written, so there is no Simulate of it: the export's replay check refused the file ("the G-code ends before the IR does"). A partial count before that run: 0.53 ms a drop (2.3 to 4.3 ms before), the length bound 9.6 times the real length and the edge search 24% of the drop time.
- That refusal is not this change's, and is not changed here. Traced with a print in the comparison: the path has two fed moves in a row that turn A by 0.001 degree each with X, Y and Z unchanged as written (A 1733.559 to 1733.560 to 1733.561, at one of the 3,196 places where the shank check breaks the path; those breaks are the defect found in the first follow-up). The post writes them as one block, as decision 0506 allows, and `compare.rs` takes the pose between them for the block's end, because it is no more than the A tolerance (0.001 degree at three decimals) short of it; the next pose then has no block. The same refusal is reproduced on the comparison alone, with `main`'s code, by a path of two such moves (in the archive folder). It is a latent defect of the replay check, reported to the coordinator to file; `openchuck-gcode` and the post are not touched on this branch.
- The STEP-kernel tests ran no tests in the container: CI shows them. Coverage was not measured there (`cargo-llvm-cov` is not installed).

**The target (OI-835), as the owner answered on 29 Nov 2026 (relayed by the coordinator session).** Exact contact within 2 times the tessellation run is the goal for these changes, not a gate: each reports its measured ratio on the same part, and nothing is blocked for missing it.

**Not verified.**

- A whole program of any part other than the six and the propeller case.
- An outline tool on a B-spline face with trims (the outline drop reads the same bounds; its tests pass).
- Generated G-code remains the user's to verify (NFR-12).

Accepted by the project owner on 29 Nov 2026 (relayed by the coordinator, decision 0049).

## Follow-up, 30 Nov 2026: a ray that meets a face on its edge meets the face (issue #1043, lane SE-PERF)

Accepted by the project owner on 30 Nov 2026, relayed by the coordinator (decision 0049). Branch `claude/lane-se-perf-1043-ray-on-edge`, from `main` at `61b2f777`. Requirements IMP-02 and OP-20.

**The defect.** `BrepSurface::cast_ray` keeps a crossing of a face's surface when the even-odd trim test puts its (u, v) inside the face's loops. On a loop that test's answer is a matter of rounding, and a loop's points carry the kernel's rounding. On the propeller of issue #801 the hub is one closed cylinder face (u from 0 to a whole turn) with its seam in its outer loop: the edge at a whole turn is exact, and the edge at 0 runs from (0, 0) to (4.14e-13, 10). That leaves a sliver up to 4e-13 of a radian wide (2e-12 mm on the part) that is outside the loop from both sides of the seam: wrapped to a whole turn a point there is on the far edge, which the strict comparison does not count as inside, and at 0 it is short of the leaning edge. A ray aimed at the seam itself (u = -3.6e-16) fell in it and found nothing between the outside and the part's middle.

Simultaneous finishing's test of what the drive can see (`Plan::visible`, decision 0368) casts exactly such rays: the section chains start on that line. Of the section points on it, the ray missed at 35 of 39, and those points were classed as hidden from the drive and given hidden-surface passes, on a surface in plain view. Which few rays hit was decided by the last digits of the ray: two ray methods that agree on every crossing to 1e-6 mm gave programs of 8,477 and 8,479 lines, differing at four section points, all on that line. That is the "knife-edge" the owner asked to have found and fixed before a second ray method is considered (relayed by the coordinator, 29 Nov 2026).

**The change.** A crossing the trim test puts outside is still kept when it lies on one of the face's loops within the rounding of the parameters: 1e-12 of each parameter range (`TOL`), the allowance a face with no loops already has at its box (`in_box`); 7e-12 of a radian on the hub, 4e-11 mm. `ExactFace::on_an_edge` tests the wrapped point and its whole-period shifts with `TrimIndex::on_a_loop` (the segments of the point's strip). Only `ExactFace::ray_hits` uses it. The trim test (`contains`), the projection and the tool drops are unchanged. A ray that meets an edge two faces share can now meet both; the source takes the nearer, with ties by face order, as before.

Not chosen: making the trim test itself inclusive. Every query that reads `contains` would change (the drops and the closest point among them), on every STEP part, for a defect seen in the ray.

**Verification.**

- Tests, written first and seen failing on `main` at `61b2f777`, built in code on the real loop's shape (a first form with a straight loop passed on `main` and was replaced):
  - `brep_faces::req_imp_02_req_op_20_a_ray_at_the_seam_of_a_closed_face_meets_it`: on `main` the ray "lands at" the far wall (x -5), through the seam.
  - `brep_faces::req_imp_02_req_op_20_a_ray_at_an_edge_two_faces_share_meets_the_part`: on `main` the ray "passes between the faces". It also checks that a ray past the end of the part still meets nothing.
  - Each aims rays at the edge and from 1e-16 to 1e-11 mm either side. Both take under a second together, uninstrumented.
- Six reference programs (lobed bar, STL crankshaft, STL blisk with ball and flat end, STEP blisk with ball and flat end), before and after from one tree: all six byte-identical. No pose moves.
- The propeller case, exact contact off: 8,479 lines before, 8,171 after. The difference is the hidden-surface passes along the hub's seam line, which are no longer made.
- The propeller case under the two ray methods (a local build, see the archive): before, 4 of 81,905 visibility decisions differ and the programs differ; after, none of 81,526 differs and the two give one program. The section points on the seam line are all visible (25 of 25). Rays that find nothing in the whole run: 12, from 47 and 50. Hidden contours: 168, from 182 and 183.
- Simulate at a 0.1 mm cell of the propeller program after the change: deepest overcut 0.0457 mm, no line for samples beyond one cell; 3,588,727 surface samples counted. `main`'s program read 0.0457 mm on 29 Nov 2026 (an earlier `main`, not re-run at `61b2f777`).
- Suites at `61b2f777` with the change: `openchuck-path` 168 library and 961 integration tests pass (debug; the STEP-kernel test files run nothing in the container, CI shows them); `openchuck-app` 331 and 677 and `openchuck-cli` 7, 35 and 50 end to end pass (release). No golden file or pinned output changed. `cargo fmt --check`, `cargo clippy -p openchuck-path --all-targets`, `cargo xtask deps`, `licences`, `records` and `trace` pass.
- Coverage of the new lines, by the two new tests alone (`cargo llvm-cov test`, those two tests; a run of all the face tests was stopped at its 50 minute limit and the crate's whole suite was not run instrumented): 41 of the 45 executable lines of `ExactFace::on_an_edge` and `TrimIndex::on_a_loop` run. The four that do not are defensive (NFR-07): a face with no loops or a parameter that is not finite, a `v` below the loops' lowest strip, a strip that is not there, and a segment of no length.
- Not verified: that no other edge of this or another part still lets a ray through (the 12 rays that find nothing after the change were not each examined); a ray along an edge rather than across it; the crate's coverage as a whole with the change; a machine run.
- Generated G-code remains the user's to verify (NFR-12).
- Added after acceptance, 1 Dec 2026: the three follow-ups of this record and the #1070 follow-up of decision 0506 were merged with `main` at `caad9af4` into one change, and checked together against that `main` (commit `bd83ca0b`; raw output in [docs/archive/0277-combined-exact-step-faces/](../archive/0277-combined-exact-step-faces/)):
  - Reference programs, `main` against the merged tree: the lobed bar, the STL crankshaft, the STL blisk with ball and flat end and the STEP blisk with a flat end are byte-identical. The STEP blisk with a ball end differs as the second follow-up of 29 Nov 2026 measured: 373 of 93,760 lines; written at seven decimals the largest pose shift is 0.000095 mm (the same line as then), the rest are feed words (OI-2293). No move is added or removed.
  - The propeller case, exact contact off: 8,479 lines on `main`, 8,171 with the changes, as above. Exact contact on: generated and written in 1,999 s, 27,612 lines (at the second follow-up the export of this program was refused by the replay check, the fault of issue #1023, since fixed on `main`); Simulate at a 0.1 mm cell: deepest overcut 0.0442 mm, no line for samples beyond one cell, 3,588,727 surface samples counted.
  - Suites: `openchuck-path` 181 library and 980 integration tests, `openchuck-gcode` and `openchuck-post` pass (debug); `openchuck-app` 375 and 695 and `openchuck-cli` 7, 37 and 51 pass (release). `cargo clippy` on the two changed crates, `cargo xtask deps`, `licences`, `records` and `trace` pass.
  - Not verified on the merged tree: coverage; the two-ray-method comparison of this follow-up; why the exact-on program has the lines it has against an earlier one (no program of it was written before on a comparable tree); a machine run.
- Added after acceptance, 3 Dec 2026: `main` moved to `f62e8f2d` (family version 0.86.0), so the same change was merged with it, at family version 0.87.0, and checked again against that `main` (commit `aa49cee6`; raw output in the `3-dec-` files of [docs/archive/0277-combined-exact-step-faces/](../archive/0277-combined-exact-step-faces/)):
  - Reference programs, `main` against the merged tree: the lobed bar, the STL crankshaft, the STL blisk with ball and flat end and the STEP blisk with a flat end differ only in the comment line that names the software version. The STEP blisk with a ball end differs in 383 of 97,039 lines; written at seven decimals, 545 lines differ, the largest pose shift is 0.000095 mm and the rest are feed words (OI-2293). No move is added or removed.
  - The propeller case, exact contact off: 8,510 lines on `main` (713 s), 8,206 with the changes (497 s). Exact contact on, merged tree only: generated and written in 1,768 s beside the test suites, 39,121 lines; Simulate at a 0.1 mm cell: deepest overcut 0.0442 mm, no line for samples beyond one cell, 3,588,727 surface samples counted.
  - Suites: `openchuck-path` 214 library and 1,029 integration tests, `openchuck-gcode` and `openchuck-post` pass (debug); `openchuck-app` 399 and 721 and `openchuck-cli` 7, 41 and 51 pass (release). `cargo clippy` on the two changed crates, `cargo xtask deps`, `licences`, `records` and `trace` pass.
  - Not verified on this tree: the propeller with exact contact on from `main` at `f62e8f2d`, so the rise from 27,612 lines on 1 Dec to 39,121 is not attributed (`main` changed simultaneous finishing between the two); coverage; a machine run.
  - Added later on 3 Dec 2026, on that rise: `main` at `f62e8f2d` with exact contact on was then run alone and stopped at 6,900 s without writing a program (the merged tree: 1,768 s), so the two builds are not compared directly. The rise is attributed by the trees instead: the source of the tree of 1 Dec (`bd83ca0b`) and of this one (`aa49cee6`) differs exactly as `main` at `caad9af4` and at `f62e8f2d` differ (`git diff --stat` of the crates, apps and posts gives the same 90 files and line counts), so the change in the program comes from `main`'s changes between those commits. Of them only pull request #1057 changes simultaneous finishing. Not verified: which part of #1057 adds the lines. Accepted as written by the project owner on 3 Dec 2026 (relayed by the coordinator, decision 0049).
- Added after acceptance, 3 Dec 2026, at the release merge: `main` moved again, to `4eaa80f4` (family version 0.88.0), so the change was merged with it at family version 0.89.0 and the same checks were run on that tree against that `main` (commit `4a17a981`; the `0-89-0-` files of [docs/archive/0277-combined-exact-step-faces/](../archive/0277-combined-exact-step-faces/)). The results are as on 3 Dec above: five reference programs differ only in the version comment line; the STEP blisk with a ball end differs in 383 of 97,039 lines, 545 at seven decimals, with the largest pose shift 0.000095 mm; the propeller with exact contact off is 8,510 lines on `main` and 8,206 here; with exact contact on, 39,121 lines in 1,381 s, Simulate at a 0.1 mm cell 0.0442 mm deepest overcut and no line for samples beyond one cell. Suites: `openchuck-path` 220 library and 1,035 integration tests, `openchuck-gcode` and `openchuck-post` pass (debug); `openchuck-app` 402 and 724 and `openchuck-cli` 7, 42 and 51 pass (release). `cargo fmt --check`, clippy on the two changed crates, `cargo xtask deps`, `licences`, `records` and `trace` pass. Not verified, as before: coverage; the propeller with exact contact on from `main`; a machine run.

Raw output: [docs/archive/0277-issue-1043-ray-on-an-edge/](../archive/0277-issue-1043-ray-on-an-edge/).


## Follow-up, 7 Dec 2026: a ray beside a B-spline face starts no solve, and a face's points are evaluated alone (issue #1014)

Accepted by the project owner on 11 Dec 2026 (proposed on 7 Dec 2026). Branch `claude/lane-step-performance-5i7687`, from `main` at `4590a2f1` (family version 0.90.0). Requirements IMP-02, GC-07, NFR-04 and UI-12.

**Where the time went on `main`.** The propeller of issue #801 (the public Subby example's "Propeller tips", nine B-spline faces, 3 mm ball, exact contact on, 4 threads) now finishes on `main`: 1,688 s and 1.0 GB, 52,571 lines. Stack samples ([profile](../archive/0277-issue-1014-ray-skip/profile-main.txt)) put 59% of the busy time in ray casts on B-spline faces (`ExactFace::nurbs_ray`, its Newton solves `lm_ray`), from the drive's section centres and from each seed's drive point, and 40% in the exact drop. None was in the shank check: pull request #1057 removed the repeated seed drops OI-2286 counted. `nurbs_ray` starts a solve from every grid point near the ray, and most rays that come near a face do not cross it.

**Not taken: the hull walk of 29 Nov 2026** (commit `bff513c0`, never merged), which started a solve only from the middle of each leaf cell the ray passes through. Run beside the grid on every ray of the propeller case ([comparison](../archive/0277-issue-1014-ray-skip/ray-walk-against-grid.txt)), it missed a crossing in 4 of about 1.2 million casts: where a ray passes through a blade's thin edge, both crossings lie in one cell, the first solve ends there, and the second is never looked for. Those few rays changed which surfaces are hidden from the drive, and the program had 39,885 lines instead of 52,571 (cut length 111.6 m instead of 156.0 m). The six reference programs of 29 Nov 2026 did not show it.

**The change.**

1. **A ray that misses every hull cell of a B-spline face starts no solve** (`ExactFace::nurbs_ray`, `HullTree::meets_ray`, `Bound::ray_span` from `bff513c0`). Each cell's surface lies in both of its boxes, and the cells cover the search box the solves are clamped to, so a ray that misses every leaf's boxes crosses no point the grid's solves could return; the ray is tested a micrometre longer at both ends and the boxes are widened by more than a solve's tolerance. Otherwise the grid's solves run as before, in the same order, so the crossings are the grid's, bit for bit.
2. **A B-spline face's point is evaluated without its derivatives** (`Nurbs::point`, used by `ExactFace::eval`). It made the point with `Nurbs::d1`, which also sums both partial derivatives and their basis functions. The new evaluation makes the same basis functions (`basis_values`, the first half of `basis`) and the same sums of weighted poles and weights in the same order, so the point is the same bits. One case differs in principle: where a derivative overflows while the point does not, `d1` gives no point and `point` does; it needs knots closer than about 1e-300 apart, and none is known on a real part. The trim-edge search of the exact drop spends most of its time evaluating points.
3. **The tooltip of Exact STEP surface contact for a ball end** (helical, indexed, rest and simultaneous finishing; decision 0684 item 4's text) adds the measured case: "Generation can be slower: up to about 1.8 times on the parts measured, and about 3 times for simultaneous finishing on a part with many curved faces." On the propeller the ratio with this change is 2.8, and 3.7 on `main`, so "up to about 1.8 times" was not true of every part. The user guide's operations reference says the same in words, without figures. **For the owner to decide**, since the wording is decision 0684's: keep this, or keep 0684's text.

Not changed: a normal cone for rational patches (OI-1111) and any change to the search's order, which would move reported contact points and feed words (OI-2293) where this change keeps every byte. A cache of drops by their exact line saves 1.7% of the drop time ([counts](../archive/0277-issue-1014-ray-skip/drop-repeats.txt)) and is not made.

**Verification.**

- Tests, written first (`openchuck-path`, library):
  - `brep::tests::req_imp_02_a_ray_beside_a_b_spline_face_starts_no_solve`: 1,296 rays (216 of them along the axes) at a ring closed in one piece and eight random rational patches; for those the cells show to miss, no solve. Without the skip: "7545 solves for 834 rays that cross nothing".
  - `brep::tests::req_imp_02_a_ray_cast_on_a_b_spline_face_gives_the_grids_crossings`: every ray's crossings equal the grid's alone, bit for bit (both kinds of ray, over 150 of each).
  - `brep::tests::req_imp_02_a_ray_that_misses_the_cells_misses_the_surface`: no ray the cells show to miss crosses a triangle of an independent 64 by 64 mesh of the surface.
  - `brep::tests::req_imp_02_a_b_spline_point_alone_is_the_point_with_its_derivatives`: the point alone equals `d1`'s point bit for bit at the knots, the domain's ends, beyond them and at random parameters of 62 patches (rational, uneven and doubled knots, a closed ring, degree 14): over 100,000 pairs.
  - `strategy::tests::req_ui_12_the_exact_contact_tooltip_states_the_trade_off`, with the new text, seen failing before the tooltip changed.
  - Together under 3 s (release).
- Programs, `main` at `4590a2f1` against this branch, each run alone, 4 threads ([times](../archive/0277-issue-1014-ray-skip/times.txt)); every program is the same file (`cmp`):

  | Case | `main` | This change | Lines |
  | --- | --- | --- | --- |
  | Propeller, exact contact on | 1,688 s, 1.0 GB | 696 s, 1.0 GB | 52,571 |
  | Propeller, exact contact off | 453 s, 0.6 GB | 250 s, 0.6 GB | 8,231 |
  | STEP blisk, 3 mm ball, exact contact on | 216 s | 81 s | 97,039 |
  | STEP blisk, 3 mm flat end | 182 s | 69 s | 99,628 |

  Exact contact on against off on the propeller: 3.7 times on `main`, 2.8 with the change (OI-835's 2 times is a goal, not a gate, for this issue: the owner's answer of 29 Nov 2026). The skip alone, sampled and beside a build: 762 s, the same program.
- Not run: the STL cases (a mesh part has no B-spline face, so nothing here applies); the propeller at other thread counts; the whole Subby project; Simulate of the propeller program (it is the same file as `main`'s).
- Suites and checks: given with the pull request.
- Generated G-code remains the user's to verify (NFR-12).

**What is left.** In the samples, the refinement at the end of the propeller job ran on one or two of the four threads for most of its time (issue #990). The exact drop is three quarters of the busy time with this change ([profile](../archive/0277-issue-1014-ray-skip/profile-ray-skip.txt)), most of it in rational cells near trim edges that have no normal cone (OI-1111).

Raw output: [docs/archive/0277-issue-1014-ray-skip/](../archive/0277-issue-1014-ray-skip/).
