# Owner check for #710: the blisk finished by simultaneous finishing, and its root-corner limit

**For:** the project owner, on your own computer. **Time:** about 15 minutes of your attention, plus one generation and one simulation of about a minute each (35 s and 68 s here). **Machine:** none (an air cut is optional, at the end).

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine. Any machine step follows the [air-cut procedure](../../docs/z1-air-cut-procedure.md).

## Why a check is needed

#710 is done when "the blisk finishes with a documented setting, or the limit is recorded with a clear user message and a workaround". The work that closes it has two halves:

- **The blisk finishes.** With the default settings (3 mm ball or 3 mm flat end, the Thorough gouge check on, as a new operation has it), simultaneous finishing now generates on the public blisk, STL and STEP, and the simulation finds no overcut deeper than one cell anywhere. The blade tips keep a thin skin, about 0.1 mm at most on the tip faces at a 0.1 mm cell, and nothing is cut into them.
- **The limit is recorded.** Where the blades meet the flat face of the disc, a 3 mm tool square to the axis leaves about 2.5 mm in the corner. The generated program warns about it (**Unreached areas**), and the user guide (Operations, Simultaneous 4-axis finishing, "Inside corners and faces across the axis: a bladed disk") now states the limit and the workaround: face-flow finishing on the disc face, swarf machining along the blade root, or a smaller tool with rest machining.

The tests and the simulation figures are in the pull request. What they cannot show is whether the result is what you wanted when you raised #710: whether the warning is clear enough to act on, whether the guide's workaround is the right advice, and whether the finished blades look right to you. The look of the blade tips is also #1095's check ([its pack](../1095-blisk-tips-rolling-seed/CHECK.md)); if you have done that one, step 5 here is already answered.

## What to do

1. Get a build with the pull request that refers to #710 (or a nightly built after it merges: its release notes say "Simultaneous finishing on a bladed disk"). Note the version: `openchuck-cli --version`.
2. Copy the `project/` folder beside this file somewhere of your own, and open it. It is the public blisk (`testdata/stl/blisk.stl`) with one **Simultaneous** operation: 3 mm ball, the defaults, the Thorough gouge check on.
3. Generate the operation. Open the **Results** list and read its warnings. Note whether the **Unreached areas** warning says where the tool cannot reach (X 12 to 15 near the disc, and X 48 to 50 at the free end) and why ("too narrow for this 3.000 mm tool, or deeper than its flutes or shank allow").
4. Open **Simulate** at the default 0.1 mm cell. Note **Deepest overcut** and **Most material left**, and turn the part to look at the corner where the blades meet the disc face.
5. Look along three or four blades at their tips and along their faces: material left, on size, or overcut.
6. Open the user guide's Operations page, Simultaneous 4-axis finishing, and read the paragraph "Inside corners and faces across the axis: a bladed disk". Judge whether it would have told you what to do with the corner.
7. Optional: an air cut of the blades and hub, away from the root corner, following the air-cut procedure.

From the command line, steps 3 and 4 can be run as `openchuck-cli regenerate <folder>` and `openchuck-cli simulate <folder>`.

## Expected

| Check | Expected result |
| --- | --- |
| Generate | a program, with no refusal and no gouge warning |
| The warning list | **Unreached areas** (140 hidden areas), naming X 12 to 15 and X 48 to 50; **Tool holder** (not checked on the hidden-surface passes) and **Flute length** (the uncut stock stands above the 16 mm flutes: this project finishes from the bar, with no roughing first); notes on Tool tilt, Shoulders and Hidden surfaces |
| Deepest overcut at 0.1 mm | 0.0523 mm, within one cell |
| Most material left | 2.6054 mm, at the root corner (X 10) |
| Blade tips and faces | on size, or a thin skin (about 0.1 mm at most) along the tips; no overcut colour |
| The guide | states the 2.5 mm left in the corner, the warning, and the three ways to finish it |

**Pass:** the blades and hub look finished, the corner is left as the warning and the guide say, and the guide's advice is what you would want. Then #710 can be closed. **Fail:** an overcut colour on a blade, a band of material left along a tip, a refusal, or a warning or guide paragraph that does not tell you what to do.

## What to report

On #710: pass or fail, the `--version` line, the two Simulate figures, and, if it failed, a screenshot with the view's position (X and the blade's angle). Say whether the guide's wording should change. Send numbers and pictures only.

## How the project was made

`project/` is the `blisk_ball` timing case of decision 0729 (`docs/archive/0729-se2-handover/cases/blisk_ball`), with `testdata/stl/blisk.stl` as its model, and `thorough_check = true` added to the operation's parameters with its file marked schema 30, which introduced the setting, as a new operation has it (a saved operation keeps the check off). It holds only public material. The figures above were measured with the release command line on Linux x86_64, `main` at `9ef97b6a`: `regenerate --threads 4` and `simulate` at the default cell.
