# Decision 0729, the verification sweep (SE-4): raw evidence

Cited by [decision 0729](../../decisions/0729-continuous-seed-and-whole-tool-clearance.md), *Verification (SE-4: the verification sweep)*. Issue #710. Produced on the branch at `cf7af604` (the code under test is `main` at `cf7af604`'s base; the branch changes only tests, the guide and these notes), release builds, a Linux cloud container with 4 cores.

The cases are those of [`docs/archive/0729-se2-handover/cases`](../0729-se2-handover/) (the public blisk, STL and STEP, 3 mm ball and 3 mm flat end, the defaults). The `_tilt0` cases add `max_tilt = 0.0` to the operation's parameters.

| File | What it is |
| --- | --- |
| `blisk_zones.rs.txt` | The throwaway example that made the runs (`crates/openchuck-app/examples/`, not committed): opens a case, sets the simulation cell, optionally turns the Thorough gouge check on, generates, simulates and prints the deviation by zone; with `DUMP=<file>` it writes every deviation sample (position, normal, value as seven `f32` and a zone byte). |
| `zones.sh.txt` | Runs `blisk_zones` on a fresh copy of each case: `zones.sh CELL thorough\|off CASE...`. |
| `zones.py.txt` | Reads the sample dumps and prints, per zone, the most material left, its 99.9th percentile, the count left by more than a cell, the deepest overcut and the count overcut by more than a cell. The zones are defined at its head (the blade tips: radius over 19.8 mm, X 13 to 48 from the part's start, not across the axis). |
| `blisk_zones-0.1-check-on.txt`, `-check-off.txt`, `-tilt0.txt` | `blisk_zones`' own output at a 0.1 mm cell, with its time (generate and simulate, taken while other runs shared the cores, so not a timing). |
| `zones-0.1.txt` | `zones.py` over every 0.1 mm dump. |
| `zones-0.05.txt`, `blisk_zones-0.05.txt` | The same at a 0.05 mm cell, for the cases that ran (see the record). |

The dumps themselves (67 to 117 MB each) are not kept; they are made again by `zones.sh`.
