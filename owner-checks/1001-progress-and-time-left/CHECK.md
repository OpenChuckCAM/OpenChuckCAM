# Owner check for #1001 part B: does the progress move, and is the time left honest?

**For:** the project owner, on the reference laptop (Intel Core i5-8265U, Windows). **Time:** about 20 minutes of your attention, plus the generation runs. **Machine:** none.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Do not run the G-code on a machine from this check. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

While a job runs, the status bar, the **Jobs** tab and `openchuck-cli` in a terminal now give an estimate of the time left beside the percentage, for example "Generating… 42 %, about 3 min left" (decision 0751, *Steps 3 to 5 as built*). The estimate is shown from 10 s into a run. It is worked out from the pace of the progress, with the last minute or so counting for most; it counts down between steps of the work and rises once the bar has stood still for more than 10 s, or twice the job's usual gap between reports if that is longer. It is only as even as the bar: on the blisk carving project roughing fills half the bar in seconds, so the estimate starts short, rises through the slow finishing (past the real time during its long stand-still) and falls back at the end; in the cloud container it was within a factor of 2 of the time really left in about half the polls. It never changes the G-code (a test checks the bytes).

Two open questions wait for your computer:

- **OI-890:** does the one progress figure move enough on a long run to show it is alive? In a 4-core Linux container it stood still for 18 to 20.5 s of a 50 to 55 s run (and 40 s of 141 to 147 s on one thread) on the blisk carving project, at 56 %, inside the axial finishing. That stand-still is a stage with no count inside one operation, which weighting the operations would not fix, so no weights were built. If on your laptop the bar stands still *between* operations, weights follow.
- **OI-1720:** with Exact STEP surface contact on, does the estimate appear early enough to decide whether to wait?

## What to do

1. Use a build with the change: the pull request for #1001 part B, or a nightly built after it merges (its release notes say "Time left while a job runs"). Note the version: `openchuck-cli --version`.
2. **A long run in the program.** Open a copy of your own project with the long axial finishing you measured before (the one behind OI-890), or of `testdata/examples/baluster/baluster-project`. Choose Generate. Watch the status bar with a stopwatch, and open the **Jobs** tab once. Note:
   - the longest time the percentage stood still, and at what percentage;
   - when "about … left" first appeared, what it said, and how long the run then really took;
   - whether it ever said something clearly wrong (for example "under a minute left" with minutes to go), and when;
   - that the Jobs tab shows the same words after the elapsed time, and its tooltip says it is an estimate.
3. **Exact contact (OI-1720).** On your Subby project (or the public one from the #1014 pack), Generate "Propeller tips" with **Exact STEP surface contact** on. Note when the estimate first appeared, what it said, and the real time.
4. **The command line.** In a terminal, run `openchuck-cli regenerate <project>`. A line "Generating… N %" should be rewritten in place, gain "about … left" after about 10 s, and disappear when the run ends. Then run it again with its output sent to a file (`openchuck-cli regenerate <project> 2> run.txt`): `run.txt` should hold no progress line.
5. **Optional, if you have Rust:** from the repository at the build's commit, run
   ```text
   cargo run --release -p openchuck-app --example progress_trace -- testdata/stl/blisk.stl
   cargo run --release -p openchuck-app --example progress_trace -- <your project>
   ```
   and copy the last lines of each (`done:`, `still:`, `straight:`, `estimate:`), which hold times and percentages only.

## Expected

| Check | Expected result |
| --- | --- |
| The percentage | never goes back; reaches 100 % only at the end |
| The estimate | none in the first 10 s; then "about N min left" or "under a minute left", which may rise and fall |
| How far off | note how far the words are from the real time; on an uneven bar they start short |
| Jobs tab | the same words after the elapsed time; the tooltip says it is an estimate that can rise or fall |
| Command line on a terminal | the line shows, gains the estimate, and is cleared at the end |
| Command line to a file | no progress line in the file |

## Report

Tell me on #1001: the version; for each run, the longest stand-still and where, when the estimate first appeared and what it said, and the real time; anything clearly wrong; and, for OI-890, whether the bar moves enough or needs weights. Send numbers only; do not attach a project.
