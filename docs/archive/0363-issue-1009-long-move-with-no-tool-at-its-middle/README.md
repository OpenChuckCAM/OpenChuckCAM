# Evidence for issue #1009 (decision 0363, follow-up of 29 Nov 2026)

Cited by the follow-up section of [decision 0363](../../decisions/0363-simultaneous-finishing-off-axis-sections-walls-and-held-ends.md). Produced by lane SE-PERF on 29 Nov 2026 in a cloud container (4 cores, release builds), from `main` at `e24ea63`, the fix at `3d1a0dd` (branch `claude/lane-se-perf-1009-unraisable-jump`) and the proven-check branch `claude/lane-se-perf` at `23fab1b` ("on" in the file names).

The cases are the timing cases of `docs/archive/SIMUL-EDGE-1-se2-handover/cases` on the lane-se-perf branch: `step_ball` (the STEP blisk, 3 mm ball), `blisk_ball` and `blisk_flat` (the STL blisk, 3 mm ball and 3 mm flat end), `crank_stl`. Each has one simultaneous finishing operation and no roughing; `step_ball_rough` adds the `first_cut` example's rotary roughing before it.

| File | What it is |
| --- | --- |
| `simulate-0.1mm.txt` | `openchuck-cli simulate --cell 0.1` on each case: `main`, the fix (`z`) and the proven check (`on`). The `TALLY` lines (samples overcut and left beyond each depth) come from `simulate-tally.diff`, a local printout that is not in the tree. |
| `fix-time.txt` | Generation time of the fix on `step_ball`, alone, 4 threads. |
| `main-times.txt` | Generation times of `main` on each case, alone, 4 threads (`timed.sh` of the hand-over folder). |
| `step-ball-main-moves-at-the-ten-places.txt` | Which fed moves of `main`'s program cut at the ten places Simulate lists (`moves.py`). One move at each. The same script finds none at any of them on the proven check's program. |
| `step-ball-main-longest-kept-moves.txt` | A local print in `refine_from` on `main`: the 40 longest moves kept with no tool position at their middle, and, for all 460 over 4 mm, whether the middle had a drive point and a planned angle. |
| `moves.py` | The script: reads a LinuxCNC program, takes each fed move as linear in X, Y, Z and A, and gives the depth of a place inside the ball. |

Not evidence that any program is fit to run: generated G-code is the user's to verify (NFR-12).
