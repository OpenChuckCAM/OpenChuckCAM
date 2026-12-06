# Evidence for decision 0752

Cited by [decision 0752](../../decisions/0752-thorough-check-by-separation-on-by-default.md), *Verification*.

- `times.txt`: wall-clock times (4 threads, release build) of `regenerate` per case with the check off on the base commit (`main-off`), on with the new proof (`new-on`) and on with the sampled check of the base commit (`main-on`), then the 0.05 mm `simulate` runs. The `blisk_flat` `new-on` line (20.3 s) is from before the failing-pose change; the final build took about 13.3 s.
- `simulation-summaries.txt`: most material left and deepest overcut of each simulation.

Base commit `4f7df78`; new = the commit named in the record. Cases are those of `docs/archive/0729-se2-handover/cases`.
