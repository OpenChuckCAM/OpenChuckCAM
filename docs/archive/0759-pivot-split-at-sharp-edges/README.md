# Evidence for decision 0759

Cited by [decision 0759](../../decisions/0759-split-a-move-with-no-middle-at-a-pivot.md), *Verification*.

- `blisk.sh`: the run of each case. `runs/blisk` is `testdata/examples/blisk-start/blisk-project` with the operation of `docs/archive/0729-se2-handover/cases/step_ball/operations/` (one Simultaneous finishing operation, 3 mm ball, defaults, saved without the Thorough gouge check); `on` adds `--thorough-gouge-check`. It runs `regenerate` (LinuxCNC post) and `simulate --cell 0.05`, release builds, 4 threads, 4-core container, the STEP worker beside the CLI.
- `blisk-summaries.txt`: wall times, the simulation summary (moves, most material left, deepest overcut), the areas listed as not reached or left uncut, and the SHA-256 of each G-code file. `main` is `1e30413`; `fix` is that commit with the change of decision 0759.
