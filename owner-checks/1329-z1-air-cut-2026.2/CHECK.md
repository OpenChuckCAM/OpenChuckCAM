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
   **No output:** everything here still holds. **Any `makera-z1.nc` listed:** run `python3 compare.py app-v0.55.0 CANDIDATE` with [run/compare.py](run/compare.py), and add every program marked `MOTION CHANGED` to the ones you run.
2. Check out the candidate and write the projects, then the programs, with the **candidate's own** `openchuck-cli`:
   ```sh
   cargo run -p openchuck-cli --example sample_projects -- projects
   openchuck-cli regenerate projects/first_cut --post makera-z1 --tool-numbers keep --setup-sheet --acknowledge-collision-warnings --out out/first_cut
   ```
   Repeat the second command for `lobed`, `face_flow` and `sphere`. `first_cut` and `face_flow` each show a possible collision that must be acknowledged (tool length; stock above the flute). Both concern a fitted tool or stock, and this air cut has neither.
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

Use the [first-cut pack](../oi-2152-repeat-first-cut/CHECK.md) from its part C on, with the file you just air-cut. Its program figures and hashes are older and no longer apply: the program is now 12,858 moves.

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
Carried over by comparison (choice A): cone, groove, cone_axial, cone_axial_lead, cone_indexed, cone_held_tabs, drilling, swarf: agreed / not agreed
Finish tool load: accepted / change the project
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
