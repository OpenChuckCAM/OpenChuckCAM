# SIMUL-EDGE-1: the review lanes and the proposed plan (29 Nov 2026)

These are the raw evidence and the proposed plan for decision record 0729 (named SIMUL-EDGE-1 when they were written; [`docs/decisions/0729-continuous-seed-and-whole-tool-clearance.md`](../../decisions/0729-continuous-seed-and-whole-tool-clearance.md)). The record's newer text, with its *Verification (SE-2)* section, is on the unpushed branch `docs/decision-SIMUL-EDGE-1-continuous-seed-and-clearance`.

The project owner asked, through the coordinator, for three read-only review sessions on the Thorough gouge check of simultaneous finishing and its slow cases. Lane SIMUL-EDGE started them on 29 Nov 2026. Each worked independently, was not shown the others' findings, and read `claude/lane-simul-edge-se2-review-snapshot` at `6b7c7100173f872c2ca3517112204df9843841e3`. That snapshot branch is never merged and has no pull request.

These files were first kept on the branch `claude/simul-edge-review-lanes-plan`, which opens no pull request, so that the evidence outlived the sessions, whose scratch directories are deleted when they end. On 1 Dec 2026 they were folded into record 0729's pull request (#926) unchanged. Nothing here verifies generated G-code (NFR-12).

## Files

- `plan.md`: the options and the proposed plan, by SIMUL-EDGE with SE-PERF, for the owner. Nothing in it is approved.
- `lane-a-review.txt`: lane A (review of the implementation), session `session_017vEio245niXQJSTVjJArCW`, report of 10:19Z, verbatim.
- `lane-a-logs.txt`: lane A's three counter logs, verbatim, with their key: the STL blisk to the end, and the STEP blisk cut short twice, once with drops as the code makes them and once with the flat end on the exact faces. Lane A's instrumented diff was not kept.
- `lane-b-brainstorm.txt`: lane B (brainstorm of other ways to create and check), session `session_017vEinzDyYStNMW2pAAjDMK`, report of 10:40Z, verbatim.
- `lane-b-evidence.txt`: lane B's replay and counter summaries, from its evidence messages of 10:42Z.
- `lane-b-prototype-main.rs.txt` and `lane-b-prototype-Cargo.toml.txt`: lane B's throwaway prototype check, which is not product code.
  - Joined from two messages, it has SHA-256 `fec4458b...`, not the `ff05785b...` lane B gave for its file. Lane B retyped it, so whitespace or slips may differ; lane B's scratch copy was the reference while its session lived.
  - It builds against a scratch copy of `6b7c7100` (paths `../wt/crates/...`).
  - Lane B's counter diff for the product (environment switches `OCC_STATS`, `OCC_MOVELOG`, `OCC_DUMP_REFINED`, in `simultaneous.rs` and `brep.rs`) is described in `lane-b-evidence.txt`. It is not reproduced.
- `lane-c-single-contact.txt`: lane C (single-point contact and side cutting), session `session_017vEinz92dSznNiUBM7wXqA`, report of 11:00Z, verbatim.
- `lane-c-evidence.txt`: lane C's four evidence items of 11:02Z, verbatim:
  - the scratch diffs of experiment E/E2;
  - the outline-drop switch;
  - the shrunk-tool drop comparison;
  - the run summaries;
  - the two STEP runs' summary lines (11:03Z).

Lane SE-PERF's #1014 profile, which the plan also uses, is in `docs/archive/0277-issue-1014-closed-piece-split/` on `claude/lane-se-perf-1014-closed-piece-split` at `dabdb2a8`.

Lane B's move logs, its dumped refined STEP mesh and its gdb samples were not kept. `lane-b-evidence.txt` says how to regenerate them.

The reports were copied from the sessions' messages, with their HTML entities decoded. Their busy-machine times give ratios only; their counts are exact.
