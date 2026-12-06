# Owner check for #801 and OI-2167: the Periscope's first approach (Subby)

**For:** the project owner, on your own computer, with your own Subby project. **Time:** about 15 minutes. **Machine:** none.

> [!IMPORTANT]
> **Numbers only.** Run the command on your own copy of the Subby project and send back only the numbers asked for below. Do not attach, commit or share the project.

> [!WARNING]
> A clean simulation does not show that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## What changed

On the 0.75.0 nightly one rapid still removed material: the Periscope's **move 1**, the rapid down to the start of its first pass, went 0.690 mm into the stock and removed 0.024 mm³, ending at (68.192, 0.000, 17.578). The Propeller's rapids were already gone.

The rapid down to a pass's start stops the approach distance above the stock it finds under the tool. It found that stock by casting lines from the cutter: 32 lines at each of 4 radii. For the setup's own stock (a cylinder or a box) that is enough. The stock that roughing leaves is not that simple: a thin piece of it, one simulation cell wide, can stand between the lines, and the rapid then comes down into it. With the tapered ball (r0.5, 5°) the lines on the flank are 0.4 mm apart across and up to 4.5 mm apart in height, so a sliver next to the periscope can slip between them.

The fix (branch `claude/lane-toolpath-quality-03-47rkhk`, from `9b32a74c`): on stock that earlier operations left, the descent is also bounded from the highest stock over discs of the tool, band by band out from its axis. That cannot miss a sliver, and it stops at most about 0.1 mm of the tool's profile and one cell higher than it needs to. The setup's own stock is handled as before.

A test builds that case: a one-cell column 0.6 mm from the tapered ball's axis, between its lines. Before the fix the descent missed the column and went 20 mm down, through it. With the fix it stops where the tool's flank meets the column's top (11.05 mm down). The public pin below has no such sliver and simulates cleanly before and after: it is a control. Neither build reproduces the Periscope's rapid on a public part. **Only your Subby project shows whether this was its cause.**

## The example project (public control)

[`project/`](project/) is a synthetic part: a Ø16 mm shaft, 40 mm long, with a radial pin of Ø3 mm whose top is 11 mm from the axis, at X 20. It stands in for the periscope. It is machined from a Ø24 mm bar:

- **Rough**: rotary roughing, 6 mm flat end, stepover 2.4 mm, stepdown 1 mm, 0.3 mm left;
- **Periscope**: axial finishing, the tapered ball r0.5 5°, stepover 0.3 mm, limited to the pin's faces (the selection set "Pin").

Its output is in [`run/simulate.txt`](run/simulate.txt): no `rapid move` line, exit status 0.

## Steps

1. Get a build with the fix: a nightly built after the pull request for #801 merges (it says "an approach could come down into stock an earlier operation left" in the release notes), or a build of the branch. Note its version: `openchuck-cli --version`.
2. **Control:**
   ```sh
   openchuck-cli simulate owner-checks/801-approach-sliver/project
   ```
   About 10 s. Expect no `rapid move` lines, exit status 0, and about:
   ```text
       operation 'Rough': 5978 moves, 68463 poses, removed 10348.7 mm3
       operation 'Periscope': 842 moves, 40239 poses, removed 23.7 mm3
   ```
3. **Your project:** make a copy of your Subby project folder (the program may ask to save it at the current schema, so work on the copy). Build it as in your comment of the 0.75.0 run, with the same operations (Rough, Tower and fairing, Propeller flanks, Propeller tips, Periscope), and run:
   ```sh
   openchuck-cli simulate <copy of your Subby project>
   ```
   Do not pass `--cell`; the default cell is 0.1 mm.
4. Under `operation 'Periscope'`, look for `rapid move` lines. A rapid that touches the stock reads, for example, `rapid move 1 goes 0.690 mm into the stock and removes 0.0240 mm3, ending at (...)`; one within the cell adds `, within the 0.100 mm cell`.
5. Read the last line: `simulated in …` (pass), or `error: N problem(s) found in the simulation above`.

## Pass and fail

- **Pass:** the Periscope has no rapid deeper than the cell (none at all, or only lines that say `within the 0.100 mm cell`), and `simulate` ends with `simulated in …`. #801 and OI-2167 can then be closed.
- **Fail:** a Periscope rapid still goes deeper than the cell. Then this was not (only) the cause. Send the numbers below; with the depth, the end position and the move number, the next step is to rebuild that place on a public part.

## What to report back

Paste this into #801, filled in. Numbers only: no project, no files.

```text
#801 / OI-2167 approach check
Build: openchuck-cli --version =
Control (public pin): exit status = ___ ; rapid move lines = ___ (expected none)

Subby (my copy, default cell 0.1 mm), operations run: ___
Last line: simulated / ___ problem(s)
Periscope rapids:  move | depth mm | within cell? | volume mm3 | end (x, y, z)
                   ...
Any other operation's rapid lines:
Periscope: moves ___ , removed ___ mm3 (before, on 0.75.0: ___)
```
