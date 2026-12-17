# Evidence: the STEP blisk reruns of issues #917 and #862 on `main`

Cited by [decision 0743](../../decisions/0743-a-section-nearly-all-met-keeps-the-axis.md) and [decision 0744](../../decisions/0744-face-flow-on-a-face-across-the-rotary-axis.md), *Verification* (the rerun of 17 Dec 2026). Produced on `main` 3e5a03d: release builds, 4 threads, a 4-core Linux container, the STEP worker beside the CLI.

- `run.sh`: the runs. The blisk-start example with one Simultaneous finishing operation (3 mm ball, defaults, the operation of `docs/archive/0729-se2-handover/cases/step_ball/`), with the Thorough gouge check on and off; then issue #862's steps, the `face_flow` project on face 15 and on face 0 at a stepover of 1.0 mm. Each is `regenerate` (LinuxCNC post) and `simulate --cell 0.05`.
- `summaries.txt`: for each run, the wall times, the simulation summary (moves, the most material left, the deepest overcut), the areas listed as unreached or left uncut, the count of off-axis notes, the face-flow notes and the SHA-256 of the G-code.
- `gcode_time.py` and `face-flow-time.txt`: where the face-flow programs spend their time at feed. It reads the G-code written by `run.sh`: the straight lifts and plunges, and the time and slow moves by the tip's distance from the rotary axis.
