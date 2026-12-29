# Owner check: Makera Z1 air cut for 2026.2 (#1329)

**For:** the project owner, on the Makera Z1. **Time:** about 15 minutes at the computer, then about 3 hours attended at the machine (air cut only). The gate 5 cut is separate, about half a day.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine: read each program, simulate it, and stay with the machine with the emergency stop in reach.

## Decide first

There is no 2026.2 release candidate yet. The figures here are from `main` at `b9ab133dd` (0.94.0, the nightly of 29 Dec 2026); step 1 shows whether they still hold for the candidate.

| Choice | What you do | What the release can say |
| --- | --- | --- |
| **A. Short air cut (suggested)** | Run `first_cut`, `lobed` and `face_flow`, with `sphere` as a control. Carry the other eight over | Gate 4 done, with eight programs carried over by comparison |
| B. Full air cut | Run all 12 programs | Gate 4 done on every program |
| C. No air cut | Use the release-notes text at the end | The air cut was not repeated, and what is unconfirmed |

**The whole 0.55.0 air cut cannot be carried over this time.** Three programs move differently now:

| Program | Since the last air cut (0.55.0-rc3) | Air cut before? |
| --- | --- | --- |
| `first_cut` | A new part (stepped cylinder), one tool | **Never**: rc3 ran the older cone |
| `face_flow` | Motion changed, 1547 to 1535 command lines | **Never** |
| `lobed` | Same length, almost every line moved (up to 0.34 mm in X, 2.9 degrees in A) | An older version, on rc2 |
| `sphere`, `cone`, `groove`, `cone_axial`, `cone_axial_lead`, `cone_held_tabs`, `drilling` | Only F words changed: lower by at most 0.1 %, none higher | Yes |
| `cone_indexed` | Only F words changed: lower by at most 2 %, none higher | Yes |
| `swarf` | Identical commands | Yes |

Evidence: [comparison](run/compare-0.55.0-to-b9ab133dd.txt). The nightly also wrote all 12 programs [the same as the committed ones](run/regenerated-against-committed.txt). The LinuxCNC replay (gate 3) passed on this commit, in all five of its jobs ([CI run](https://github.com/OpenChuckCAM/OpenChuckCAM/actions/runs/52523753486); that run is red overall, with macOS jobs cancelled).

## 1. At the computer

In a checkout with the tags fetched. `CANDIDATE` is the candidate's tag, for example `app-v<version>-rc1`.

1. Check that the programs have not changed since this pack:
   ```sh
   git diff --stat b9ab133dd CANDIDATE -- testdata/golden/reference testdata/golden/first_cut
   ```
   **No output:** everything here still holds. **Any `makera-z1.nc` listed:** run `python3 compare.py app-v0.55.0 CANDIDATE` with [run/compare.py](run/compare.py), and add to the ones you run every program marked `MOTION CHANGED` **and every program with one or more feeds raised** (`FEEDS ONLY, ... N raised` with N above 0). Carry over only programs that are `IDENTICAL`, or `FEEDS ONLY` with `0 raised`. If you add any, or choose C, check the release-notes text at the end against this output and correct it: the count of programs with the same moves, and "feeds the same or up to 2 % lower".

   **If `git diff` lists `first_cut`, `lobed`, `face_flow` or `sphere`, their figures in section 2 are out of date**, even though they were already to be run. Before you run one, take its X range, lowest Z and unwind lines from the candidate's own program, and its programmed time from the `summary:` lines that step 2 prints. Use them in place of the table, the notes under it and the report form. The same commands serve a program added above:
   ```sh
   f=testdata/golden/first_cut/first_cut_makera-z1.nc   # or testdata/golden/reference/<name>_makera-z1.nc
   git show CANDIDATE:$f > program.nc
   sed '/G53/d; s/([^)]*)//g' program.nc | grep -oE 'X-?[0-9.]+' | cut -c2- | sort -n | sed -n '1p;$p'   # X range
   sed '/G53/d; s/([^)]*)//g' program.nc | grep -oE 'Z-?[0-9.]+' | cut -c2- | sort -n | head -n 1        # lowest Z
   grep -n 'G92\.4' program.nc   # the line of each unwind
   ```
2. Check out the candidate and write the projects, then the programs, with the **candidate's own** `openchuck-cli`:
   ```sh
   cargo run -p openchuck-cli --example sample_projects -- projects
   openchuck-cli regenerate projects/first_cut --post makera-z1 --tool-numbers keep --setup-sheet --acknowledge-collision-warnings --out out/first_cut
   ```
   Repeat the second command for `lobed`, `face_flow`, `sphere` and any program step 1 added (take its X range, lowest Z and times from its own program and setup sheet). `first_cut` and `face_flow` each show a possible collision that must be acknowledged (tool length; stock above the flute). Both concern a fitted tool or stock, and this air cut has neither.
3. Compare each file with its committed program. Only the version line and the `(operation ...)` lines may differ.

## 2. Air cut (gate 4)

Follow the [air-cut procedure](../../docs/z1-air-cut-procedure.md) and sections 1 and 2 of the [safe-practice checklist](../../docs/z1-safe-practice-checklist.md). **No tool, no material, chuck empty, tailstock out of the way.** If the firmware is not 1.1.2 or 1.1.3, do steps 1 and 6 of the procedure first.

**Set X0 clear of the jaws, not from the setup sheet.** The sheets put X0 17.99 mm from the headstock face. With no tool, the spindle nose itself may come down to the program's lowest Z, so the nose, not just its centre, must clear the jaws over the whole X range. Check that by jogging before the first run.

| Order | Program | X range (mm) | Lowest Z above the axis (mm) | Programmed time | Run it at |
| --- | --- | --- | --- | --- | --- |
| 1 | `sphere` (control) | -10 to 10 | 4.2 | 133 s | 10 %, then 100 % |
| 2 | `lobed` (Y moves too, ±2.9 mm) | 0 to 20 | 9.1 | 145 s | 10 %, then 100 % |
| 3 | `face_flow` | 21.5 to 60.2 | 9.0 | 69 s | 10 %, then 100 % |
| 4 | `first_cut` | 70.1 to 95.9 | 5.0 | 3782 s + 227 s | 10 % to the first unwind (line 203), then 25, 50 and 100 % |

- `first_cut` takes about 67 minutes at 100 %, and over 8 hours at 10 %, which is why the override goes up once its start looks right.
- Time one whole operation at a steady 100 %: `lobed`, `face_flow`, and Finish in `first_cut`. The times above include rapids.
- **A must not move at an unwind** (`G92.4 A0 S0`). `first_cut` has 21 of them, the first at line 203; `lobed` has one at the end; `face_flow` has none.

**Pass:** no alarm, no refused line, motion as simulated, no A movement at an unwind, and each measured time within 10 % of the programmed time. **Fail:** anything else. Stop, note the line number, keep the program, and do not go on to gate 5.

## 3. First cut (gate 5), only after `first_cut` passes above

Use the [first-cut pack](../oi-2152-repeat-first-cut/CHECK.md) with the file you just air-cut. Its program figures and hashes are older and no longer apply: the program is now 12,858 moves. Do these parts of it, in this order:

1. **Part A, steps 4 and 5: the simulated radii.** Open `projects/first_cut` from step 1.2 above in the candidate's application, not the pack's own `project/` folder. **Generate**, then **Simulate** at a 0.1 mm cell. Write the simulated radius at each of the nine stations on the first-cut form, and save the screenshot. Part E passes or fails the cut against these values, so do not use values from an older program.
2. **Part B, step 8: the safe-Z margin, with the real tool fitted and measured.** **Work it out before you run anything:** the expected machine Z is -73.000 + L + 45, where L is the tool's length out of the collet face in mm. It must stay below the -1.0 soft limit, so **L must be under 27 mm. If it is not, do not start the program, mount stock or cut.** The tool library gives 29.3 mm for this tool, which comes to **+1.3, above the limit**. The tool length warning from step 1.2 says the same: at 29.3 mm the tip can rise only 42.7 mm above the axis, not the 45 mm clearance radius ([output](run/first_cut.regen.txt)). The cut is 19.7 mm deep, so L must also be more than that plus a margin. If no safe L fits both, the project needs another tool, which is a new program with its own air cut.

   If L fits: no material, 10 % override, hand on the stop, X0 still clear of the jaws as in section 2. Run the air-cut file only to its first safe-Z rapid (`G0 ... Z45.000`), read machine Z, and stop the program there. It should match the figure you worked out. The air cut had no tool, so it shows nothing about this. **If it does not pass, do not cut.**
3. **Parts C to E**: stock and work zero, the cut, the measurements.

**Settle this before cutting.** The simulation now warns about tool load in **Finish**: 26 stretches are above the 6.35 mm² limit. The heaviest is 13.09 mm² at X 70.309, near the start of Finish, with 19.7 mm of the 3.175 mm tool's flute in the material ([output](run/first_cut.sim.txt)). Look at that place in **Simulate**, then either accept it for tooling board or ask for the project to be changed. A changed project is a new program and needs its own air cut. The air cut itself is not affected.

## Report back on #1329

```text
Choice: A / B / C
Candidate (version, commit):            Firmware (controller / ESP32):
Step 1: programs unchanged since b9ab133dd: yes / no (which)
G54 X / Y / Z from $#:                  X0 taken from:

Program   | highest override | programmed s | measured s | alarms, refused lines, odd motion | pass/fail
sphere    |                  | 133          |            |                                   |
lobed     |                  | 145          |            |                                   |
face_flow |                  | 69           |            |                                   |
first_cut |                  | 3782 + 227   |            |                                   |

A still at every unwind: yes / no
Added by step 1 (motion changed or feeds raised): none / which
Carried over by comparison (choice A; strike out any added by step 1): cone, groove, cone_axial, cone_axial_lead, cone_indexed, cone_held_tabs, drilling, swarf: agreed / not agreed
Finish tool load: accepted / change the project
Before the cut, real tool fitted: L = ___ mm, machine Z at the first safe-Z rapid = ___ (below -1.0: yes / no)
Gate 5: done (attach the first-cut form) / not done for 2026.2
```

## Release-notes text for choice C

A draft for the version's *Known limitations*. Check it against the candidate.

> **The Makera Z1 air cut was not repeated for this release.** Of the ten reference programs air-cut for 0.55.0, nine have the same moves in this release, with feeds the same or up to 2 % lower. The tenth (simultaneous finishing) has changed and has not been run on a machine. Neither the face flow reference program nor the new first-cut test part has ever been run on a machine.
>
> The values in the built-in Makera Z1 profile have not changed since 0.55.0, and its list of confirmed and unconfirmed values still applies. Also not confirmed: that the controller reads feeds written with two or three decimals (used below 100 mm/min) exactly as written.
>
> Generated G-code must be verified by you before it is run on a machine.

If gate 5 is not done either, keep the 0.55.0 statement that the accuracy of a cut part is not yet shown.
