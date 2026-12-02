- **Plan step 2, built (O2 and O3; draft for the record's Verification section, to go in with step 2's pull request).** On local branch `claude/lane-simul-edge-step2-placement`, stacked on SE-2 at `b0880f70` (main `d9fd5ddb` merged). Machine: the lane's container, 4 threads, idle.
  - **O2:** with the Thorough gouge check on, a tool on a STEP part that Exact STEP surface contact does not place rests on the tessellation refined to 0.3125 times the tolerance. That is a quarter of the gap queries' limit, the surface the check measures. The switch to "always" is `simultaneous::PLACE_ON_CHECKED_SURFACE_ALWAYS`, off.
  - **O3:** a move's cut in is also read at the face the dropped tool rests on, on every pass.
  - **Tests, written from the findings and each seen to fail on SE-2:**

    | Test | On SE-2 | With step 2 |
    | --- | --- | --- |
    | `simultaneous_hidden::req_op_12_req_op_20_a_flat_end_is_not_fed_through_a_blade_on_a_hidden_pass` (lane SE-PERF's, #1010) | deepest −0.1372 mm, fails | −0.0038 mm |
    | `simultaneous_hidden::req_op_12_req_op_20_a_flat_end_finishes_a_keyways_walls_and_cuts_nothing_in` (SE-PERF's) | −0.2523 mm anywhere, fails | −0.0042 mm |
    | `step_accuracy::req_op_12_with_the_check_on_a_flat_end_rests_within_the_refinement_bound_of_the_exact_faces` (kernel tests; the O2 trace's two tie poses and its grazing pose) | — | see below |
    | `simultaneous_thorough::req_op_12_the_thorough_gouge_check_is_a_setting_off_by_default` (the tooltip's new sentence) | fails | passes |

    For the placement test, the depth of the exact faces inside the tool was measured by `Geometry::clearance`:
    - at the grazing pose: 0.0051 to 0.0054 mm on the import tessellation, which fails the test; 0.0018 to 0.0023 mm on the refined one, inside the 0.003125 mm bound;
    - at both ties: within the checker's 0.0005 mm on either placement.

    The placement test takes 96 s in debug, almost all of it building the refined tessellation (0.8 s without it). It is listed in both nextest profiles.
  - **Whole crates:** `cargo nextest run -p openchuck-path -p openchuck-app -p openchuck-project -p openchuck-cli`: 2,492 passed, 2 skipped, the goldens unchanged. Clippy and `cargo xtask deps` and `trace` are clean.
  - **Whole-job times**, release CLI, regenerate, SE-2 (`b0880f70`) against step 2 (`0db64656`):

    | Case | Off: SE-2 | Off: step 2 | On: SE-2 | On: step 2 | Programs, off |
    | --- | --- | --- | --- | --- | --- |
    | lobed | 2.1 s | 2.1 s | 2.6 s | 2.6 s | identical (on too) |
    | crank_stl | 1.6 s | 1.5 s | 5.3 s | 5.3 s | identical (on too) |
    | blisk_flat | 6.9 s | 7.4 s | 838.6 s | 139.8 s | 98,644 → 118,316 lines |
    | blisk_ball | 35.0 s | 36.0 s | 74.0 s | 63.4 s | 129,862 → 132,508 lines |
    | step_ball | 155.0 s | 171.6 s | 344.1 s | 277.3 s | 95,277 → 97,039 lines |
    | step_flat | 126.3 s | 141.5 s | did not finish in 2 h (earlier runs) | 354.6 s | 81,087 → 99,628 lines |

    With step 2, step_flat with the check on leaves 123 areas it could not prove within the tolerance, and 10 hidden areas unreached.
  - **"Always"** (a local build with the constant set; for Q-PLACE, which the owner answered A on 29 Nov 2026, relayed: the constant stays off), check off:
    - step_flat: 172.9 s against 141.5 s, and its program changes (94,523 lines);
    - step_ball: 194.6 s against 171.6 s, with the program identical. The refined tessellation is built for the reach check (`drop_tool_tessellated`) although the ball drops onto the exact faces.
  - **Simulate, check off, 0.1 mm cells:**

    | Case | Deepest overcut: SE-2 → step 2 | Most material left: SE-2 → step 2 |
    | --- | --- | --- |
    | blisk_flat | 1.9884 mm (360,422 samples beyond one cell) → 0.0522 mm (none beyond) | 2.5514 → 2.5514 mm |
    | step_flat | 2.5497 mm (636,930 samples beyond) → 0.0814 mm (none beyond) | 2.5202 → 2.5255 mm |

    The number of samples left over 0.1 mm was not counted by this run; lane SE-PERF's E2 figures on `blisk_flat` are above.
  - **The checker at every kept move (the plan's exit item 2).**
    - *Method:* the `step_accuracy` harness's M2 (decision 0211), with a scratch operation for the 3 mm flat end at its defaults, check off and on; `--only m2 --parts blisk --forms d` on step 2 at `89c040ee`. Form d is the application's path. The harness change is not committed; it is archived as a patch.
    - *What it measures:* the bounded checker's clearance against blisk.step's exact faces, at every fed pose and at the middle and quarter points of every move (checker tolerance 0.0005 mm).

    | 3 mm flat end | Stations | Deepest cut (proven at most) | Deepest at the poses | Within 0.01 mm |
    | --- | --- | --- | --- | --- |
    | Check off | 1,158,020 | 0.0898 mm (0.0903) | 0.0001 mm | no |
    | Check on | 1,165,820 | 0.0107 mm (0.0110) | 0.0001 mm | no |

    - *Check on: where the checker reads more than the tolerance (traced).* In the checker's tool-side measure, 5 stations are deeper than 0.01 mm (worst 0.0107 mm, proven at most 0.0110), and 15 cannot be proven within it. All of them are at a move's middle or quarter point; every pose is within 0.0001 mm.
    - *Which moves.* The moves were traced with scratch instrumentation (not committed). All 15 are moves the check passed (its own verdict: proven): none failed, none was split to its limit, and none came from the assembler's merging at walls (10,670 such moves logged; none within 0.05 mm of these).
    - *Measure C at the same moves.* The 15 moves were replayed through the move check, with the placed part saved and a scratch unit test (not committed). Asked as the check asks, with its acceptance, measure C at each move's worst pose is:
      - proven within 0.01 mm at 11 (lower bounds −0.0064 to −0.0098 mm);
      - undecided at that one pose at 4: their intervals (lower bounds −0.0102 to −0.0117 mm) reach above zero, so they are not proven within 0.01 mm either, nor shown deeper;
      - deeper at none.
    - *Reading.* The checker's excess is at points beside a convex edge, which measure C does not count: the convex-neighbour rule of the owner's answer to Q2 (26 Nov 2026, option A). It is the disagreement between the two measures that the review found, here 1.07 times at the worst, and evidence for Q-MEASURE (OI-9978) and the spike's criterion 4. At 11 of the 15 worst poses the check's measure is proven within the tolerance; at the other 4 it is neither proven within it nor shown deeper.
    - *A first reading, corrected.* A query without the acceptance had at first been read as measure C at these poses, and so as a miss of the check. That query counts the points beside convex edges that the rule leaves out.
    - *Check off.* Moves cut up to 0.09 mm between poses that are themselves within 0.0001 mm.
  - **Coverage:** `cargo llvm-cov nextest --profile coverage -p openchuck-path --locked` on its own tests at `89c040ee`, 1,158 passed, 35 skipped; the instrumented build was cleaned after. Line coverage of the changed files: `simultaneous.rs` 93.6%, `brep.rs` 93.5%, `strategy.rs` 94.3% (`simultaneous/hidden.rs`, unchanged by step 2, 93.8%). Of step 2's changed lines, two stay uncovered, both in `refined_placement`: the fall-back to the schema's default when the operation stores no Thorough gouge check value, and the `None` when the tolerance has no default (a defensive branch, NFR-07).
  - **Not verified:** measure C narrowed fully at the four undecided poses (a query with the acceptance stops once it cannot prove); the E2 and #1010 comparison at 0.025 mm cells beyond SE-PERF's own run.
