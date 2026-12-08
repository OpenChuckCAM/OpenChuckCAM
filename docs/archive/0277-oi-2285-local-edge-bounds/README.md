# OI-2285: trim-edge bounds from the cells a segment crosses

Cited by the second follow-up section of 29 Nov 2026 in [decision 0277](../../decisions/0277-exact-ball-drops.md). Produced by lane SE-PERF on 29 Nov 2026 in a cloud container (4 cores, release builds). "Without" is `main` at `f6b9a5b` with the first follow-up's change (a closed piece split across); "with" adds this change. Not a verification of generated G-code (NFR-12).

| File | What it is |
| --- | --- |
| `six-cases.txt` | The six reference cases generated without (`a14`) and with (`e85`) the change: result, time, lines, hash of the program. The times were not all taken alone on the machine. |
| `step-ball-pose-shift.txt` | The STEP blisk's two programs compared word by word (`poseshift.py`): as posted, and through a copy of the LinuxCNC post with 7 decimals. |
| `feed-changed-moves.txt` | Every fed move whose F word differs (355), without and with: the written end pose, XYZ length, A change, duration, contact length and contact feed, printed in the post's conversion (`feed-inputs-print.py` adds the print; never merged). |
| `subby-counters-first-331s.txt` | The counting build of issue #1014's archive folder with this change, on the propeller case of issue #801: the counters after 331 s. A partial count, not a result. |
| `subby-times.txt` | Generation times of the propeller case; the last lines are this change's (`rc=1`: generated in 1,587 s, the export refused). |
| `subby-replay-first-mismatch.txt` | The propeller case's export refusal: where the replayed G-code and the toolpath first fall out of step, printed from `compare.rs` (the print is not committed). |
| `replay-refusal-repro.txt` | The same refusal reproduced on the replay comparison alone, with `main`'s code. |
| `poseshift.py`, `feed-inputs-print.py` | The two helpers. |

One run in this work was invalid and is not kept: a "without" build made in the same cargo target directory as the "with" tree linked the "with" tree's library and gave its program. It was rebuilt in a directory of its own and gives the original hash (`accac8e4`; "with" is `7325fe20`).
