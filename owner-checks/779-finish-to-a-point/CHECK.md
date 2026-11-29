# Owner check for #779: the finial is finished to a true point, and the spacing near the tip follows the curve

**For:** the project owner, on Windows. **Time:** about 25 minutes, mostly waiting for Generate and Simulate. **Machine:** none.

> [!NOTE]
> This check looks at the toolpath and the simulation only. Nothing here shows that the program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## What changed, and what to check

The change is pull request #956 (lane PATH-QUALITY, PQ-3), merged as `04e92e5b` on 26 Nov 2026 (0.71.0), under decision 0695 Q2, which you answered (a) A, (b) A, (c) B. Helical, axial and indexed finishing have a new setting, **Finish to a point**: on for a new operation, off for one saved before it existed.

Where the part ends in a point inside the stock, as the baluster's finial does at X 61, the finish now carries on past the point. It follows the part down until the ball's centre is on the rotary axis, one tool radius past the point. With **Adaptive spacing** on, it also measures the material left past the point and adds passes there.

Your two questions from #779:

| Your question | What to look for | Expected result |
| --- | --- | --- |
| Does the finial end in a true point, with **Face free ends on**? | Simulate, the cut part at the point | A point on the axis, with no blunt nub (screenshot 3) |
| ... and with **Face free ends off**? | The same, after turning it off | The same point (screenshot 5), and a **Part cut free** warning to acknowledge (screenshot 4) |
| Does the spacing near the tip follow the curve? | The Finish's toolpath at the finial, with Adaptive spacing on and off | On: the turns crowd together where the ball curves in to the point, and past it (screenshot 2). Off: evenly spaced (screenshot 8) |
| What it was before | Finish to a point off | Face free ends on: a blunt nub at the point (screenshot 7). Face free ends off: a flat end about 5.3 mm across (screenshot 6) |

What the program leaves at the point, measured from the LinuxCNC programs (in [`run/`](run/README.md)): the radius the finish's ball leaves on the axis side, in mm, at X along the part.

| Finish settings | X 60.5 | X 61 (the point) | X 61.25 | X 61.75 | X 62.5 |
| --- | --- | --- | --- | --- | --- |
| Finish to a point on, Face free ends on | 2.133 | 0 | 0 | 0 | 0 |
| Finish to a point on, Face free ends off | 2.133 | 0 | 0 | 0 | 0 |
| Before: point off, Face free ends on | 2.741 | 2.660 | 0.733 | 0.239 | 0.002 |
| Before: point off, Face free ends off | 2.741 | 2.660 | 2.680 | 2.848 | 3.728 |

These are the figures in decision 0695's table, which goes on to X 62. Past the point the ball's centre reaches the axis (tip 1.587 mm below it).

Simulate at 0.1 mm gives the same deepest overcut (0.050 mm, at X 33.97 in the setup's frame, nowhere near the tip) and the same most material left (0.924 mm) with and without the setting. The Finish removes 2168 against 2154 mm³.

Adaptive spacing over the tip: with it on, 80 passes are added instead of 73. The helix turns per band of X are counted in [`run/turns-per-band.txt`](run/turns-per-band.txt):

| X band (mm) | 56–58 | 58–59 | 59–60 | 60–61 | 61–62 (past the point) |
| --- | --- | --- | --- | --- | --- |
| Adaptive spacing off | 5 | 2 | 2 | 2 | 3 |
| Adaptive spacing on | 9 | 5 | 4 | 8 | 10 |

## The example project

[`project/`](project/) is the public tutorial baluster (`testdata/examples/baluster/baluster-project`) with the Finish set to **Finish to a point** on, **Face free ends** on and **Adaptive spacing** on. Nothing else is changed. Work on a copy.

<details><summary>How the project was made (to regenerate it)</summary>

```sh
cp -r testdata/examples/baluster/baluster-project project
# text edits only:
#   project.toml: the name
#   operations/34e3aa5e-…toml (Finish): adaptive_spacing = true, and add face_free_ends = true, finish_to_a_point = true
openchuck-cli resave project
```

The tutorial's Finish was saved before the setting existed, so it opens with Finish to a point off. This copy turns it on.

</details>

## Steps

Use a nightly with `04e92e5b` (26 Nov 2026, 0.71.0, or later), on Windows. The latest nightly is best: the screenshots are from `80e87962` (0.79.0).

1. Copy [`project/`](project/) and open the copy. Click **3 Operations**, then **2 Finish**. In the Inspector, under **Pattern and tolerance**, **Face free ends**, **Finish to a point** and **Adaptive spacing** are all ticked (screenshot 1).
2. Click **Generate stale (2)** and wait for **Ready** (about a minute). Hide **1 Rough**'s path (its eye), and untick **Link** and **Rapid** in the legend. Click **Front**, then zoom and pan to the finial (the ball at the right-hand end). **Expect:** the turns crowd together as the ball curves in to the point, carry on past it, and go down to the axis (screenshot 2).
3. Click **Continue to simulate** and wait for it. In **Playback**, type the last move number in **Go to move** and press **Go**. Zoom to the finial. **Expect:** the finial comes to a point on the axis, with no blunt nub (screenshot 3).
4. Click **3 Operations**, **2 Finish**, untick **Face free ends**, and **Generate stale (1)**. **Expect** a warning in Messages: "Part cut free (operation 'Finish'): the point at X 61.000 is finished down to the rotary axis: the tool cuts a ring 3.175 mm wide from X 61.000 to 64.175 down to the axis, and the stock past the point is not held by anything in this setup…". The Inspector also has an amber line under **Finish to a point** (screenshot 4).
5. Simulate again and go to the last move, as in step 3. **Expect:** the same point (screenshot 5).
6. **Before (Face free ends off):** untick **Finish to a point**, Generate, Simulate, last move. **Expect:** the finial ends flat, about 5.3 mm across at X 61 (screenshot 6), and Simulate's **Largest material left** rises to 1.320 mm.
7. **Before (the old default):** tick **Face free ends** again, with **Finish to a point** still off. Generate, Simulate, last move. **Expect:** a blunt nub at the point (screenshot 7). This is what #779 reported.
8. **The spacing:** tick **Finish to a point** again and untick **Adaptive spacing**. Generate, and look at the toolpath at the finial as in step 2. **Expect:** evenly spaced turns (screenshot 8). Compare with screenshot 2.
9. Put **Adaptive spacing** back on, or close without saving.

## Pass and fail

- **Pass:**
  - steps 3 and 5 both show a true point;
  - step 4 gives the Part cut free warning;
  - steps 6 and 7 show the old flat end and nub;
  - with Adaptive spacing on, the turns crowd near the tip and past it.
- **Fail:**
  - a nub or flat at the point with Finish to a point on;
  - a gouge into the ball;
  - no warning in step 4;
  - spacing near the tip no closer with Adaptive spacing on.

  Report the step and a screenshot.

## What to report back

```text
#779 finish to a point
Build (Help > About version / commit):        Windows version:
3 true point, Face free ends on:                        PASS / ...
4 Part cut free warning with Face free ends off:        PASS / ...
5 true point, Face free ends off:                       PASS / ...
6-7 before: flat end (off/off), nub (point off, FFE on): PASS / ...
2 and 8 spacing near the tip follows the curve:          PASS / ... (your view of whether it is close enough)
Result: PASS / FAIL
```

## As captured here, and findings

True captures from the release build of `main` at `80e87962` (0.79.0), Linux, Xvfb with Mesa lavapipe, 1920 × 1080, in one session in step order. Screenshot 4 is the whole window. The others are the view or the Inspector, cropped. The simulation cell is the default 0.1 mm, so the point in screenshots 3 and 5 is drawn in 0.1 mm steps.

Findings for the lane. Neither stops this check.

1. **With Face free ends on, no Part cut free warning appears**, with Finish to a point on or off. The guide's **Extend past the stock** entry says that Face free ends "takes that end down to the axis, with a **Part cut free** warning to acknowledge". Here the Finish gives only the note "the end face at X 61.000 has nothing beyond it: the tool goes down beside it in 5 layers…". The same holds with 4 mm of stock past the point. Only Finish to a point with Face free ends off warns.
2. **The tutorial's stock ends 1 mm past the point** (X 62), not the "4 mm of stock past its pointed finial" the guide's Extend entry gives, which is the #779 report's stock. The toolpaths are the same with 4 mm past, so this check is not affected.

1. The Finish's settings.
   ![Finish settings](screens/01-finish-settings.png)
2. The toolpath at the finial, Adaptive spacing on: the turns crowd to the point and go down past it.
   ![Toolpath at the point, adaptive on](screens/02-toolpath-at-the-point-adaptive-on.png)
3. Simulate, Finish to a point on, Face free ends on: a true point.
   ![Simulate, point, free ends on](screens/03-simulate-point-free-ends-on.png)
4. Face free ends off: the Part cut free warning, and the amber line under Finish to a point.
   ![Part cut free warning](screens/04-free-ends-off-part-cut-free-warning.png)
5. Simulate, Finish to a point on, Face free ends off: the same point.
   ![Simulate, point, free ends off](screens/05-simulate-point-free-ends-off.png)
6. Before: both off: a flat end at the point.
   ![Before, both off](screens/06-before-point-off-free-ends-off.png)
7. Before: Finish to a point off, Face free ends on: the blunt nub of #779.
   ![Before, nub](screens/07-before-point-off-free-ends-on.png)
8. The toolpath at the finial, Adaptive spacing off: evenly spaced.
   ![Toolpath at the point, adaptive off](screens/08-toolpath-at-the-point-adaptive-off.png)
