# Evidence for decision 0751, steps 3 to 5: the progress figure and the time left against the clock

Cited by [decision 0751](../../decisions/0751-progress-and-predicted-time-plan.md), *Steps 3 to 5 as built* and *Verification (steps 3 to 5)* (issue #1001 part B). Each file is the summary printed by the `progress_trace` example (`crates/openchuck-app/examples/progress_trace.rs`) at the commit that last changed this folder, in the cloud container (Linux, 4 cores, release build), with the time-left rule as built (retuned on 18 Dec 2026). The per-second lines are left out; they hold only times, percentages and operation names.

- `progress-trace-baluster.txt`: `testdata/examples/baluster/baluster-project` (a copy), every core, simulated.
- `progress-trace-blisk.txt`: the carving project of the timing examples built around `testdata/stl/blisk.stl` (rotary roughing with a 3 mm ball, axial finishing with a 60 degree V-bit at 0.03 mm), every core, simulated.
- `progress-trace-blisk-1-thread.txt`: the same on one worker thread.

The `still:` line is the longest time the figure stood still, the `straight:` line how far the figure strayed from the share of the time gone, and the `estimate:` line when the estimate first showed and, over the polls with a tenth of the run or more left, how often it was shown, its ratio to the time really left, how often it was within a factor of 2 of it, and how often its words ("under a minute left", "about 3 min left") were the words the time really left would give.
