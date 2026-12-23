# Evidence: entries and lifts before and after decision 0773

Cited by [decision 0773](../../decisions/0773-fewer-ramps-and-lifts-between-passes.md), *Figures* and *Verification*. Release builds in a 4-core Linux container. `base` is `main` before the change; `new` is the change.

Nothing here is part of the program.

- `entry_measure.rs`: the measurement, an example program of `openchuck-app` copied in to build it and then removed. It generates a project's operations one at a time and reads the finished toolpath, so it needs no counters in the path code.
- `make-projects.sh`: writes the measured projects: the baluster, the blisk and the crankshaft (the repository's STL files), each with rotary roughing (3.175 mm flat end mill, 0.3 mm left) and then one finishing operation with the 3.175 mm ball and **Stay low where clear**, with plunge and with ramp entry.
- `run.sh`: runs a list of builds and projects one at a time.
- `results-quiet.tsv`: runs with nothing else on the machine. The generation times quoted in the record come from here, and for `base` on `tree` from `results-base.tsv`.
- `results-base.tsv`: earlier runs of `base`, several at once except the `tree` lines, so only the `tree` generation times are a measure.
- `results-loaded.tsv`: runs beside other work: the counts and machining times are good, the generation times are not a measure.
- `results-after-rebase.tsv`: 23 Dec 2026, `base` is `main` at 8eba8b82 (decisions 0770 and 0772 in) and `new` the change rebased on it: the baluster with ramp entry, and the guide's simultaneous finishing example with a lead of 0 (`guide0`) and 10 (`guide10`), on the change alone. Made beside other work, so the generation times are not a measure.

The `new` lines of the other files were made with the change, 22 Dec 2026. Hidden passes were last changed after them; every project with hidden surfaces was then run again, and lines whose toolpath differed were replaced (the last lines of `results-loaded.tsv`). The hashes of the others are the same. The projects named `-step-` are the same parts from their STEP files.

`tree` is the project attached to issue #1167. It is not copied here.

Columns: build, project, operation, seconds to generate, moves, entries made by a ramp, entries made by a plunge, lifts, links that stayed down, then seconds of machining time in all and by kind (cutting, entries, links at feed, rapids, other), and a hash of the toolpath. Machining times are the program's own estimate.
