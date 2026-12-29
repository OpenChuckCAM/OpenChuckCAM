# Owner check: Makera Z1 air cut for 2026.2 (#1329)

**For:** the project owner, on the Makera Z1. **Time:** about 15 minutes at the computer, then about 3 hours attended at the machine (air cut only). The gate 5 cut is separate, about half a day.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine: read each program, simulate it, and stay with the machine with the emergency stop in reach.

## Decide first

There is no 2026.2 release candidate yet. The figures here are from `main` at `b9ab133dd` (0.94.0, the nightly of 29 Dec 2026); step 1 shows whether they still hold for the candidate.

| Choice | What you do | What the release can say |
| --- | --- | --- |
| **A. Short air cut (suggested)** | Run `sphere` (control), `cone`, `lobed`, `face_flow` and `first_cut`. Carry the other seven over | Gate 4 done, with seven programs carried over by comparison, four of them from rc2 |
| B. Full air cut | Run all 12 programs | Gate 4 done on every program |
| C. No air cut | Use the release-notes text at the end | The air cut was not repeated, and what is unconfirmed |

**The whole 0.55.0 air cut cannot be carried over this time.** Each program is compared here with the version that last ran on the machine. That was 0.55.0-rc3 for four programs and 0.55.0-rc2 for six: the rc3 test did not run those six again, and carried rc2's result over.

| Program | Last run | What changed since that run | In choice A |
| --- | --- | --- | --- |
| `first_cut` | **Never** (rc3 ran the older cone part) | A new part (stepped cylinder), one tool | Run |
| `face_flow` | **Never** | Motion changed since rc3, 1547 to 1535 command lines | Run |
| `lobed` | rc2 | Motion changed: almost every line moved | Run |
| `cone` | rc2 | Rapid height Z40 to Z45; feeds up to 50 % lower (the A speed limit) | Run |
| `sphere` | rc3 | Feeds at most 0.1 % lower | Run, as the control |
| `groove`, `cone_axial`, `cone_held_tabs` | rc3 | Feeds at most 0.1 % lower | Carry over |
| `cone_axial_lead`, `drilling` | rc2 | Rapid height Z40 to Z45; feeds at most 0.1 % lower | Carry over **a second time** |
| `cone_indexed` | rc2 | Rapid height Z40 to Z45; four X words by 0.001 mm; feeds at most 2 % lower | Carry over **a second time** |
| `swarf` | rc2 | Rapid height Z40 to Z45; feeds the same | Carry over **a second time** |

No feed is higher than in the last run. The four programs marked **a second time** were already carried from rc2 to 0.55.0 without a run. The Z45 rapid height itself did run on rc3, in the other programs. For `cone`, the first feed of the helical pass was F709.4 on rc2 and is F464.0 now, about 35 % lower; the largest drop on any cutting move is 50 %.

Evidence: [comparison with the last run](run/compare-with-last-run.txt), the [rc3 test record](../../docs/archive/0653-release-0-55-verification/rc3-test-record-part-1.md) (steps B-01 to B-04 ran; B-05, `cone` or `lobed`, was not run), and the [rc2 test record](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/586#issuecomment-6805176778) (all ten reference programs) for what ran. The nightly also wrote all 12 programs [the same as the committed ones](run/regenerated-against-committed.txt). The LinuxCNC replay (gate 3) passed on this commit, in all five of its jobs ([CI run](https://github.com/OpenChuckCAM/OpenChuckCAM/actions/runs/52523753486); that run is red overall, with macOS jobs cancelled).

## 1. At the computer

In a checkout with the tags fetched. `CANDIDATE` is the candidate's tag, for example `app-v<version>-rc1`.

1. Compare the candidate with the last runs, using [run/compare.py](run/compare.py). Run this step on the `owner-checks/packs` branch, starting from the repository's root folder:
   ```sh
   cd owner-checks/1329-z1-air-cut-2026.2/run
   python3 compare.py v0.55.0-rc3 CANDIDATE sphere groove cone_axial cone_held_tabs
   python3 compare.py v0.55.0-rc2 CANDIDATE cone cone_axial_lead cone_indexed drilling swarf lobed
   git diff --stat b9ab133dd CANDIDATE -- :/testdata/golden/reference :/testdata/golden/first_cut
   ```
   - **Run, do not carry over,** every program marked `MOTION CHANGED` or `RAISED` (a feed is higher than in its last run), and every one whose position changes are not in [this pack's comparison](run/compare-with-last-run.txt).
   - If you add any, or choose C, correct the release-notes text at the end to match this output.

   **If `git diff` lists `first_cut`, `lobed`, `face_flow`, `cone` or `sphere`, their figures in section 2 are out of date**, even though they were already to be run. Before you run one, take its X range, lowest Z and unwind lines from the candidate's own program, and its programmed time from the `summary:` lines that step 2 prints. Use them in place of the table, the notes under it and the report form. The same commands serve a program added above:
   ```sh
   f=testdata/golden/first_cut/first_cut_makera-z1.nc   # or testdata/golden/reference/<name>_makera-z1.nc
   git show CANDIDATE:$f > program.nc
   sed '/G53/d; s/([^)]*)//g' program.nc | grep -oE 'X-?[0-9.]+' | cut -c2- | sort -n | sed -n '1p;$p'   # X range
   sed '/G53/d; s/([^)]*)//g' program.nc | grep -oE 'Z-?[0-9.]+' | cut -c2- | sort -n | head -n 1        # lowest Z
   grep -n 'G92\.4' program.nc   # the line of each unwind
   ```
2. Go back to the repository's root folder (`cd ../../..`), check out the candidate there (it does not hold this pack's folder), and write the projects, then the programs, with the **candidate's own** `openchuck-cli`:
   ```sh
   cargo run -p openchuck-cli --example sample_projects -- projects
   openchuck-cli regenerate projects/first_cut --post makera-z1 --tool-numbers keep --setup-sheet --acknowledge-collision-warnings --out out/first_cut
   ```
   Repeat the second command for each program you will run, including any step 1 added. `first_cut` and `face_flow` each show a possible collision that must be acknowledged (tool length; stock above the flute). Both concern a fitted tool or stock, and this air cut has neither. The one on `first_cut` matters again in section 3.
3. Compare each file with its committed program **in the candidate's checkout** (this branch's `testdata` is older). Only the version line and the `(operation ...)` lines may differ.

## 2. Air cut (gate 4)

Follow the [air-cut procedure](../../docs/z1-air-cut-procedure.md) and sections 1 and 2 of the [safe-practice checklist](../../docs/z1-safe-practice-checklist.md). **No tool, no material, chuck empty, tailstock out of the way.** If the firmware is not 1.1.2 or 1.1.3, do steps 1 and 6 of the procedure first.

**Set X0 clear of the jaws, not from the setup sheet.** The sheets put X0 17.99 mm from the headstock face. With no tool, the spindle nose itself may come down to the program's lowest Z, so the nose, not just its centre, must clear the jaws over the whole X range. Check that by jogging before the first run.

The table is from the programs at `b9ab133dd`, rounded outward. The `testdata` folder on this branch is older and gives other figures.

| Order | Program | X range (mm) | Lowest Z above the axis (mm) | Programmed time |
| --- | --- | --- | --- | --- |
| 1 | `sphere` (control) | -10 to 10 | 4.1 | 133 s |
| 2 | `cone` | 0 to 30 | 5.0 | 190 s |
| 3 | `lobed` (Y moves too, ±2.9 mm) | 0 to 20 | 9.0 | 145 s |
| 4 | `face_flow` (Y 0 to 1.3 mm) | 21.5 to 60.3 | 8.9 | 69 s |
| 5 | `first_cut` | 70.0 to 96.0 | 5.0 | 3782 s + 227 s |

- **Override:** the procedure starts at 10 %, but your rc2 record says the controller's lowest is 50 %. Start each program at the lowest it allows, with a hand on the stop, then run it at 100 %. For `first_cut`, raise it after the first unwind (line 203) if all looks right: it takes about 67 minutes at 100 %.
- Time one whole operation at a steady 100 %: the four short programs, and Finish in `first_cut`. The times above include rapids.
- **A must not move at an unwind** (`G92.4 A0 S0`). `first_cut` has 21 of them, the first at line 203; `sphere`, `cone` and `lobed` have one at the end; `face_flow` has none.

**Pass:** no alarm, no refused line, motion as simulated, no A movement at an unwind, and each measured time within 10 % of the programmed time. **Fail:** anything else. Stop, note the line number, keep the program, and do not go on to gate 5.

## 3. First cut (gate 5), only after `first_cut` passes above

Use the [first-cut pack](../oi-2152-repeat-first-cut/CHECK.md) with the file you just air-cut. Its program figures and hashes are older and no longer apply: the program is now 12,858 moves. Do these parts of it, in this order:

1. **Part A, steps 4 and 5: the simulated radii.** Open `projects/first_cut` from step 1.2 above in the candidate's application, not the pack's own `project/` folder. **Generate**, then **Simulate** at a 0.1 mm cell. Write the simulated radius at each of the nine stations on the first-cut form, and save the screenshot. Part E passes or fails the cut against these values, so do not use values from an older program.
2. **Part B, step 8: the safe-Z margin, with the real tool fitted and measured.** **Work it out before you run anything:** the expected machine Z is -73.000 + L + 45, where L is the tool's length out of the collet face in mm. It must stay below the -1.0 soft limit, so **L must be under 27 mm. If it is not, do not start the program, mount stock or cut.** The tool library gives 29.3 mm for this tool, which comes to **+1.3, above the limit**. The tool length warning from step 1.2 says the same: at 29.3 mm the tip can rise only 42.7 mm above the axis, not the 45 mm clearance radius ([output](run/first_cut.regen.txt)). The cut is 19.7 mm deep, so L must also be more than that plus a margin. L = 26 mm comes to -2.0; setting it in the project removed the warning and wrote the same program, byte for byte. Check that the holder still clears the stock. If no safe L fits both, the project needs another tool, which is a new program with its own air cut.

   If L fits: no material, the lowest override the controller allows, hand on the stop, X0 still clear of the jaws as in section 2. Run the air-cut file only to its first safe-Z rapid (`G0 ... Z45.000`), read machine Z, and stop the program there. It should match the figure you worked out. The air cut had no tool, so it shows nothing about this. **If it does not pass, do not cut.**
3. **Parts C to E**: stock and work zero, the cut, the measurements.

**Settle this before cutting.** The simulation now warns about tool load in **Finish**: 26 stretches are above the 6.35 mm² limit. The heaviest is 13.09 mm² at X 70.309, near the start of Finish, with 19.7 mm of the 3.175 mm tool's flute in the material ([output](run/first_cut.sim.txt)). Look at that place in **Simulate**, then either accept it for tooling board or ask for the project to be changed. A changed project is a new program and needs its own air cut. The air cut itself is not affected.

## Report back on #1329

```text
Choice: A / B / C
Candidate (version, commit):            Firmware (controller / ESP32):
Added by step 1 (motion changed, positions changed or feeds raised): none / which
G54 X / Y / Z from $#:                  X0 taken from:

Program   | highest override | programmed s | measured s | alarms, refused lines, odd motion | pass/fail
sphere    |                  | 133          |            |                                   |
cone      |                  | 190          |            |                                   |
lobed     |                  | 145          |            |                                   |
face_flow |                  | 69           |            |                                   |
first_cut |                  | 3782 + 227   |            |                                   |

A still at every unwind: yes / no
Carried over (choice A; strike out any added by step 1):
  last run on rc3: groove, cone_axial, cone_held_tabs: agreed / not agreed
  last run on rc2, carried over a second time: cone_axial_lead, cone_indexed, drilling, swarf: agreed / not agreed
Before the cut, real tool fitted: L = ___ mm, machine Z at the first safe-Z rapid = ___ (below -1.0: yes / no)
Finish tool load: accepted / change the project
Gate 5: done (attach the first-cut form) / not done for 2026.2
```

## Release-notes text for choice C

A draft for the version's *Known limitations*. Check it against the candidate.

> **The Makera Z1 air cut was not repeated for this release.** The project's ten reference programs were air-cut on one Makera Z1 with test versions of 0.55.0, not with this release:
>
> - Four (`sphere`, `groove`, `cone_axial`, `cone_held_tabs`) last ran on release candidate 3. Their moves are the same in this release, with feeds at most 0.1 % lower.
> - Five (`cone`, `cone_axial_lead`, `cone_indexed`, `drilling`, `swarf`) last ran on release candidate 2. Since then their rapid moves are 5 mm higher above the axis (45 mm, not 40 mm), a few positions in `cone_indexed` have moved by 0.001 mm, and no feed is higher. Feeds are up to 50 % lower in `cone` and at most 2 % lower in the others.
> - One (`lobed`, simultaneous finishing) last ran on release candidate 2. Its moves have changed, and the new ones have not been run on a machine.
>
> The face flow reference program and the new first-cut test part have never been run on a machine.
>
> The values in the built-in Makera Z1 profile have not changed since 0.55.0, and its list of confirmed and unconfirmed values still applies. Also not confirmed: that the controller reads feeds written with two or three decimals (used below 100 mm/min) exactly as written.
>
> Generated G-code must be verified by you before it is run on a machine.

If gate 5 is not done either, keep the 0.55.0 statement that the accuracy of a cut part is not yet shown.
