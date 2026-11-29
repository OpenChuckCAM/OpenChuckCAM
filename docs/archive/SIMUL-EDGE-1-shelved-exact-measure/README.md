# SIMUL-EDGE-1: the shelved exact-part measure (tier C)

Raw evidence for decision record SIMUL-EDGE-1 (`docs/decisions/SIMUL-EDGE-1-continuous-seed-and-whole-tool-clearance.md`), section *The exact-part measure (shelved)*. The record specifies the design in full. This folder keeps the code and the measurements, so the work can be rebuilt if the branches holding it are deleted. Nothing here is a verification of generated G-code (NFR-12).

The project owner shelved the measure on 29 Nov 2026 (relayed by the coordinator). The Thorough gouge check of simultaneous finishing uses the earlier rule (tier B) instead.

## Where the commits are

- **Branch `claude/lane-simul-edge-se2-exact-measure-shelved`**, pushed at `23c5cc2c4bd391aeb3ce0df8a4985db4ee611412`. This is the shelved head: the measure, with the switches removed and the Thorough gouge check built on it.
- **Branch `claude/lane-simul-edge-se2-exact-edges-wip`**, at `470189664854f1b3a7563508813d91771979579e`. A side branch for lane SE-PERF up to `825f7052`.
- **Branch `claude/lane-simul-edge-se2-proven-check`**: the lane's work branch. It holds the same history up to the shelving, and goes on with tier B.
- **Annotated tags**, made locally on 29 Nov 2026, so the commits survive if a branch is deleted:
  - `shelved/se2-exact-measure-2026-11-29` at `23c5cc2c`;
  - `shelved/se2-exact-measure-experiments-2026-11-28` at `143db5f7c0998956132e70bc90bb94ccd46abefe`, with the temporary switches and the E1 and E2 experiments, as measured;
  - `shelved/se2-exact-edges-wip-2026-11-28` at `47018966`.

  The session's proxy refused pushing the tags (HTTP 403). They are to be pushed from a session that may push tags.

## Files

- `patches/`: every non-merge commit from `ebcbac3f` (exclusive) to `143db5f7`, written by `git format-patch --no-merges ebcbac3f..143db5f7`. This is 39 patches: the lane's measure work, and lane SE-PERF's commits merged into it in that span. Apply them with `git am` on `ebcbac3f` to rebuild the measured state. The merges themselves are not patches; where a patch does not apply cleanly, take the merge's resolution from the shelved branch.
- `tier-b-to-shelved-head.diff`: `git diff 23fab1bd 23c5cc2c -- crates/openchuck-path/src crates/openchuck-testkit/src`. That is everything the shelved head has in those crates beyond tier B as SE-PERF measured it (`23fab1bd`, on `claude/lane-se-perf`). It includes the parts kept in the product: the concave tool's convex hull, the outward winding, the lazy STEP gap data, the confirmed-cut wording and the setting.
- `evidence/`: small text files from the lane's runs (release build, 4 threads, this container, 28 Nov 2026):
  - `subset-37-poses.txt`, `subset-37-pose-ids.txt`: the 37 hard poses (from SE-PERF's 363) and the groups they came from (layer 2, 12, 15, 24, 27, 29, 31, 39, 40, 50, 52, 53, 56; hair 1, 3, 4, 6, 7, 8, 10, 13, 17, 19; mid 9, 11, 14, 16, 18, 28, 35, 41, 43, 49; cuts 224, 227, 253, 288). Each line is the grown tool's tip x y z and axis x y z, then SE-PERF's lower and upper.
  - `replay-825f7052.txt` (4 of 37 pass, 1,502.6 s), `replay-9554c585.txt` (3 of 37, 1,580.4 s): the subset replayed at those commits. One line per pose: index, lower, upper, verdict.
  - `replay-control-143db5f7.txt` (3 of 37, 1,596.4 s, 23,215 refined triangles over 37 patches), `replay-E1-143db5f7.txt` (3 of 37, 1,583.3 s, 23,814), `replay-E2-143db5f7.txt` (5 of 37, 2,336.8 s, 38,030): the three experiment runs.
  - `trace-pose-1.txt`, `trace-pose-9.txt`, `trace-pose-15.txt`, `trace-pose-15-E1.txt`: the temporary trace of the triangle and clips behind the failing answer at three poses.
  - `pose-288.txt`: the pose SE-PERF adjudicated as not a cut.
- Lane SE-PERF's evidence (the 363 replays, the checker's edge rule, the fuzz, pose 288) is in `docs/archive/SIMUL-EDGE-1-se2-handover/se-perf/`, at commit `23fab1bd` and in the shelved head. The pose replay code is in `docs/archive/SIMUL-EDGE-1-se2-handover/se2-replay.rs.txt`.
