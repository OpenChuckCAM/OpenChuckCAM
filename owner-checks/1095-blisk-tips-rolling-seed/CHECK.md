# Owner check for #1095: simultaneous finishing rolls round the blisk's blade tips

**For:** the project owner, on your own computer. **Time:** about 15 minutes of your attention, plus two generations of about 3 minutes each and two simulations of about 4 minutes each. **Machine:** none (an air cut is optional, at the end).

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine. Any machine step follows the [air-cut procedure](../../docs/z1-air-cut-procedure.md).

## Why a check is needed

Pull request #1194 changes how simultaneous finishing places the tool. The tool is dropped along the drive's line, turned to its planned lean and dropped again, so at a sharp edge such as a blade tip it stays touching the edge while its lean turns from one face to the other. Before, it jumped across the edge. Every simultaneous finishing program changes.

The tests, the timings and the simulation's numbers are in the pull request. On this project (the public STEP blisk, 3 mm ball, the defaults), Simulate at 0.1 mm cells gives:

| Build | Deepest overcut | Most material left |
| --- | --- | --- |
| `main` at `73c16fe1` | 0.094 mm, at a blade tip | 2.56 mm, at the blade root corner |
| The pull request | 0.050 mm | 2.56 mm, at the blade root corner |

What the numbers cannot show is how the blade tips look: Simulate reports only the largest figure, which is always the root corner. Only you can judge from the simulation's colours whether the tips are now finished cleanly, with no band left uncut and no cut into them.

## What to do

1. Get two builds: the current nightly (or `main`), and a build of pull request #1194 (or a nightly built after it merges: its release notes say "Simultaneous finishing rolls round sharp edges"). Note each version: `openchuck-cli --version`.
2. Copy the `project/` folder beside this file twice, as `blisk-old` and `blisk-new`.
3. Open `blisk-old` in the old build. Select the operation **Simultaneous** (3 mm ball) and generate it. Open **Simulate** at the default 0.1 mm cell.
4. Turn the part so you look along a blade at its tip, at three or four blades round the part. Note the colour along each tip: material left, on size, or overcut.
5. Do steps 3 and 4 with `blisk-new` in the new build.
6. Optional, for a closer look: in the new build set the simulation cell to 0.05 mm and simulate again (about 13 minutes here).
7. Optional: an air cut of a region of blades and hub, away from the root corner, following the air-cut procedure.

From the command line, steps 3 and 5 can be run instead as `openchuck-cli simulate <folder>`; it prints the deepest overcut and the most material left.

## Expected

| Check | Expected result |
| --- | --- |
| Old build, blade tips | some tips show a thin overcut (the 0.094 mm above) |
| New build, blade tips | the tips are on size along their length; no overcut deeper than one cell; no band of material left along the tip |
| Both builds, the root corner where the blades meet the hub | material left (about 2.5 mm), as before: a limit of the 3 mm tool there |
| The warning list | the old build warns "Material left … some moves leave up to 0.5732 mm"; the new build has no Material left warning |

**Pass:** the new build's tips look finished and nothing is cut into them. **Fail:** a tip with a band of material left, or an overcut colour along it, in the new build.

## What to report

On #1095: pass or fail, the two `--version` lines, and, if it failed, a screenshot of the tip with the view's position (X and the blade's angle). Send numbers and pictures only.

## How the project was made

`project/` is the `step_ball` timing case of decision 0729 (`docs/archive/0729-se2-handover/cases/step_ball`), with `testdata/step/valid/blisk.step` as `models/blisk.step`, saved by the command line at the current schema (31). It holds only public material.
