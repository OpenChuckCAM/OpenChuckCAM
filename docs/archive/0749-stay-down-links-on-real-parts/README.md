# Evidence: stay-down links on real parts, before and after the fix of issue #1215

Cited by [decision 0749](../../decisions/0749-links-between-adjacent-passes-stay-down.md), *Verification* (the measurement of 19 Dec 2026). Produced from two checkouts: `4130d06`, the commit before the fix (#1282, `3e5a03d`), and `main` at `a46940f`. Release builds, all 4 threads of a 4-core Linux container, one run at a time, the STEP worker built with the kernel from `a46940f`.

Nothing here is part of the program. The counters are a scratch patch applied to both checkouts; it changes no toolpath (the operations the fix does not reach have the same hash at both commits, and the same hash with and without the counters was not compared).

- `make-projects.sh`: writes the five projects with the command-line tool. The parts are the repository's real parts: the tutorial baluster (`testdata/examples/baluster/baluster.stl`), the blisk as STL and as STEP (`testdata/stl/blisk.stl`, `testdata/step/valid/blisk.step`) and the crankshaft as STL and as STEP (`testdata/stl/crankshaft.stl`, `testdata/step/valid/crankshaft.step`). Each has rotary roughing with the 3.175 mm flat end mill (0.3 mm left), then axial finishing and helical finishing with the 3.175 mm ball, both with **Links between passes** set to **Stay low where clear**, so both finishing operations link over stock that earlier operations left.
- `instrument.sh`, with `wrapper.rs`, `reasons.awk`, `link_stats.rs` and `link_measure.rs`: adds the counters to a checkout. `stay_down_link` is wrapped to count what it came to, the time in it, the `top_over_disc` queries it made and which of its eight checks declined a link; `link_measure` is an example program of `openchuck-app` that generates the operations one at a time and prints one line each.
- `run.sh` and `results.tsv`: the runs, two at each build for each project (60 lines). Columns: run, project, operation, strategy, generation time in seconds, moves, lifts (runs of rapid moves inside the operation, less the first approach), linking moves, links that stayed down, links declined, links out of reach (more than 4 tool radii), links tried on stock earlier operations left, seconds in the stay-down check, disc queries, a hash of the operation's toolpath, and the declined links by reason. The reasons, in the order of the checks: the two ends stand at different heights off the part; an end reads below the part; the turn has no axis; the part is nearer in the middle (the gap proof); too long to sample; the stock gives no tops over discs; the stock stands higher in the middle than at the ends; the collision oracle refused the move.
- `run-all-links.sh` and `results-all-links.tsv`: the same with the stop after four declined links in a row lifted (`OPENCHUCK_LINK_PATIENCE`, read only by the scratch patch), for the baluster and the crankshaft STL. The crankshaft's helical finishing was stopped after 25 minutes at the commit before the fix and is not in the file; its line for `main` comes from the run that also printed the excess, so its time and its disc queries include that printing and are not a measure. The blisk and the STEP parts were not run this way: the blisk's axial finishing alone would take about an hour a run.
- `excess-baluster-stl.txt`, `excess-crankshaft-stl.txt`: for each link `main` declined for its stock in those runs, how far the highest fine reading along the move stands above the higher end, in mm (read at four places for each sample, with the check's own widening of the disc; the check itself reads at slightly different places, so a few values are at or under the 0.01 mm tolerance). The crankshaft file is its axial finishing only.

## What the files show

Links that stayed down, lifts and generation time (the two runs), for the operations on stock earlier operations left:

| Project | Operation | Stayed down, before | after | Lifts, before | after | Time before, s | Time after, s |
| --- | --- | ---: | ---: | ---: | ---: | --- | --- |
| baluster (STL) | Axial finishing | 284 | 166 | 232 | 350 | 36.3, 37.3 | 39.7, 40.4 |
| baluster (STL) | Helical finishing | 14 | 0 | 61 | 75 | 26.7, 26.7 | 26.5, 26.1 |
| blisk (STL) | Axial finishing | 0 | 0 | 1,439 | 1,439 | 106.1, 112.0 | 107.3, 110.6 |
| blisk (STL) | Helical finishing | 36 | 0 | 551 | 587 | 121.9, 124.5 | 122.2, 125.1 |
| crankshaft (STL) | Axial finishing | 284 | 16 | 1,551 | 1,819 | 208.5, 205.2 | 81.6, 82.1 |
| crankshaft (STL) | Helical finishing | 34 | 0 | 1,380 | 1,414 | 155.5, 153.4 | 153.2, 152.7 |
| crankshaft (STEP) | Axial finishing | 759 | 20 | 1,651 | 2,390 | 333.7, 340.6 | 96.7, 95.1 |
| crankshaft (STEP) | Helical finishing | 3 | 0 | 1,469 | 1,472 | 155.4, 153.4 | 157.8, 163.4 |
| blisk (STEP) | Axial finishing | 6 | 4 | 3,870 | 3,872 | 111.8, 103.6 | 104.9, 104.0 |
| blisk (STEP) | Helical finishing | 0 | 0 | 385 | 385 | 114.5, 105.3 | 104.9, 107.5 |
| All | | 1,420 | 206 | | | | |

Rotary roughing, the first operation of each project, is not on stock earlier operations left: its toolpath has the same hash at both commits on all five parts, and none of its links stays down at either (four declined, then no more tried). The blisk's axial finishing (STL) and helical finishing (STEP) also have the same hash at both commits: four links declined for the part, then no more tried.

Every one of the 60 lines is the same in its two runs but for the time: the same moves, counts and hash.
