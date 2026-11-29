# Issue #1014: the ray cast on a B-spline face walks the face's cells

Cited by the third follow-up section of 29 Nov 2026 in [decision 0277](../../decisions/0277-exact-ball-drops.md). Produced by lane SE-PERF on 29 Nov 2026 in a cloud container (4 cores, release builds). Not a verification of generated G-code (NFR-12).

| File | What it is |
| --- | --- |
| `step-ball-ray-profile-before.txt` | The counting build of this issue's first archive folder on the STEP blisk with a 3 mm ball, exact contact on, before this change: the `nurbs_ray` line gives its calls and CPU seconds by step, the solves started, those that did not converge, those that ended on a root already found, and the hits kept. The whole job took 295.7 s and 791 s of CPU. |
| `six-cases.txt` | The six reference cases with this change: result, time, lines, the program's hash, and the hash without it (`e85`, the second follow-up's build). These times were taken with another job on the machine. |
| `times.txt` | The two STEP cases without and with the change, each alone on the machine, and the propeller case. |
