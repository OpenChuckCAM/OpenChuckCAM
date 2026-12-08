# Issue #1043: a ray aimed at an edge or seam of an exact face passed through the part

Cited by the follow-up section of 30 Nov 2026 in [decision 0277](../../decisions/0277-exact-ball-drops.md). Produced by lane SE-PERF on 29 and 30 Nov 2026 in a cloud container (4 cores, release builds). The case is the propeller of issue #801, operation "Propeller tips" alone (simultaneous finishing, 3 mm ball, Exact STEP surface contact off, 4 threads). The part is the user's and is not in the repository.

| File | What it is | Build |
| --- | --- | --- |
| `stages-before.txt` | Two runs that differ only in how a B-spline face's ray crossings are found (a local switch, never merged): the first planning stage whose output differs in more than last digits. | Local trace build: `main` at `f6b9a5b` with the branches of this record's first two follow-ups, a local second ray method and logging. |
| `visibility-before.txt` | The same two runs with every `Plan::visible` call logged: the four section points whose answer differs. | The same. |
| `failing-ray.txt` | One ray that finds nothing, with the hub face's loops at its crossing. | The same. |
| `visibility-after.txt` | The two runs with this follow-up's change: programs, visibility decisions that differ, the answers at the seam line, rays that find nothing, hidden contours. | The same with the change. |
| `programs-before-after.txt` | The six reference programs and the propeller case, before and after: lines, hash, time (other jobs ran beside them), and the comparison of poses. The first three `b1043` STEP lines are a run without the STEP helper (`rc=1`), repeated below them. The last line starts a Simulate whose result is in the record. | `b1043`: `main` at `61b2f777`. `f1043`: the same tree with the change. |
| `simulate-after-0.1mm.txt` | Simulate at a 0.1 mm cell of the propeller program after the change: the summary lines. The time includes generating the path again, beside other jobs. | `f1043`. |
