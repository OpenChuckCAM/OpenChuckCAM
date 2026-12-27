# Evidence: extra passes cut from within the main passes, decision 0775

Cited by [decision 0775](../../decisions/0775-extra-passes-cut-from-within-the-main-passes.md), *Figures* and *Verification*. Release builds in a 4-core Linux container, 26 and 27 Dec 2026. `base` is `main` at bc7662f9. The others are three states of the change: `new` is the first, `fixed` adds the rules for the ramp angle, the tangent arc and the lead angle, and `fixed2` is the change as it stands, which also holds a short turn near the rotary axis to the stock. **The record quotes `fixed2`** unless it says otherwise. Making a refused operation again (item 7 of the record) came later. Compared by hash with the state before its last part, on `main` at fa95e6f9, `tree`, the crankshafts and the baluster give the same toolpaths with plunge entry; the crankshaft's simultaneous finish with ramp entry is made again, as the record says.

Nothing here is part of the program.

- `entry_measure.rs`: the measurement, an example program of `openchuck-app` copied in to build it and then removed. It is the one of [decision 0773's folder](../0773-fewer-ramps-and-lifts/README.md) with two columns more.
- `results.tsv`: every line it printed for `base` and `new`. Runs were made beside other work, so the generation times are not a measure.
- `results-quiet.tsv`: the semi-finish of `tree` alone, on full round stock, with nothing else running: the generation times the record quotes.
- `results-entry.tsv`: the crankshaft with plunge and with ramp entry, and the semi-finish of `tree` alone, `new` against `fixed`, which is `new` with the ramp angle, the tangent arc and the lead angle taken into account. Runs were made beside other work, so the generation times are not a measure.
- `results-stock.tsv`: every line it printed for `fixed2`.
- `simulate-base.txt` (`base`), `simulate-new.txt` (`fixed2`): the summary of `openchuck-cli simulate`, 0.1 mm cell, on the rough and the semi-finish of `tree`, with no facing before them.

`tree` is the project the owner supplied for issue #1167. It is not copied here. The other projects are written by `make-projects.sh` in decision 0773's folder, with `finish_to_a_point` taken out of the simultaneous operations, which have no such setting. `crankshaft-helical-plunge-no-load-limit` is `crankshaft-helical-plunge` with Limit tool load off in the finish.

Columns: build, project, operation, seconds to generate, moves, entries made by a ramp, entries made by a plunge, lifts, links that stayed down, then seconds of machining time in all and by kind (cutting, entries, links at feed, rapids, other), `hops` (mm of travel along X at the rapid rate), `sweeps` (how often the tool sets off along X the other way for 10 mm or more), and a hash of the toolpath. Machining times are the program's own estimate.
