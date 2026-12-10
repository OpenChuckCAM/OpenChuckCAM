# 0729, SE-3 (the continuous seed): raw evidence

Cited by [decision 0729](../../decisions/0729-continuous-seed-and-whole-tool-clearance.md), *Verification (SE-3: the continuous seed)*. Produced on 7 Dec 2026 in a Linux cloud container (4 cores, Intel Xeon @ 2.30 GHz), one run at a time, from release builds of `main` `73c16fe1` and of the SE-3 branch at `c2252a2f` (issue #1095).

| File | What it is |
| --- | --- |
| `timings.txt` | Generation times, `main` against SE-3, for the six cases of [`../0729-se2-handover/`](../0729-se2-handover/README.md) (its *How to run the six cases*; the lobed model written by `../0729-se1/lobedgen.rs.txt`), with that folder's `timed.sh`: wall time, peak memory of the program and of the STEP worker, and G-code lines. |
| `simulate.txt` | The summary lines of `openchuck-cli simulate <case> --cell 0.1 --threads 4` on the four blisk cases, `main` and SE-3: moves, material removed, the most material left and the deepest overcut against the part. |
| `compare_paths.py.txt` | The throwaway comparison behind the lobed golden's figure: for each tool tip of the new program, its distance to the old program's path in the part's frame. Not built or run by the repository. |

Nothing here verifies a program for a machine (NFR-12).
