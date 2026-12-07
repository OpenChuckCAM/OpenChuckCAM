# Issue #1014: a ray beside a B-spline face starts no solve, and points are evaluated alone

Cited by the follow-up section of 7 Dec 2026 in [decision 0277](../../decisions/0277-exact-ball-drops.md). Produced on 7 Dec 2026 in a cloud container (4 cores, release builds with debug information), from `main` at `4590a2f1` and the branch of the pull request for that follow-up. The propeller is the "Propeller tips" operation of the public Subby example (repository `OpenChuckCAM/subby`, `models/subby_full.step`), built with its `build_step_project.py` with only that operation, the frustum tab left out (the current build refuses it) and the r0.5 tapered ball added to a copy of the default library; the project folder is not stored here. Not a verification of generated G-code (NFR-12).

| File | What it is |
| --- | --- |
| `times.txt` | Every timed run: build, case, wall time, peak memory, lines and hash of the program, and whether two builds' programs are the same file (`IDENTICAL`, by `cmp`). |
| `profile-main.txt` | Stack samples (gdb, every 30 s) of the propeller case on `main`: functions by share of the busy samples, inclusive and as the innermost frame. |
| `profile-ray-skip.txt` | The same with the ray skip: the exact drop is then three quarters of the busy samples. |
| `ray-walk-against-grid.txt` | The hull walk of the unmerged commit `bff513c0` and the grid run on every ray cast of the propeller case, with every disagreement printed: the walk misses crossings where a ray passes through a thin blade edge, which is why it was not taken. |
| `drop-repeats.txt` | A counting build: how many exact drops repeat one of the last 4,096 on the same thread, bit for bit, and their share of the drop time (1.7%). |
| `run.sh.txt`, `sample.sh.txt`, `agg.py.txt` | The timing script, the stack sampler and the sample summariser (`$WORK` is the scratch folder they ran in). |
