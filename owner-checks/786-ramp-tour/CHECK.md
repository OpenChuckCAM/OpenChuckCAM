# Owner check for #786: a short tour of Entry = Ramp across the strategies

**For:** the project owner, on Windows. **Time:** about 45 minutes, mostly waiting for Generate and Simulate on the blisk. **Machine:** none.

> [!NOTE]
> This check looks at toolpaths, notes and the simulation. Nothing here shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## What changed, and what to check

#786 asked for every strategy's **Entry = Ramp** to be reviewed and made consistent. All of its starting points are now built or settled on `main`:

- #778 (swarf's ramp follows the face, decision 0645);
- #687 (fixed in #761);
- #640, #642, #643 and #644 (decisions 0543, 0544, 0546 and 0548);
- #779 (PQ-3, #956);
- #421 (decision 0543 D7 and D10, and decision 0695);
- #572 (#866).

The rules are in decision 0695, which you answered (Q3, Q4, Q8 and Q9). They were built in #930 and #955. The rules as built:

- **A ramp follows its own pass**, back and forth over the start of the pass, or round a whole ring. It never goes round the part where the pass does not cut. Because it stays over the pass's own path, it cannot cut deeper than the pass does.
- **Its load is bounded.** The depth per traverse is at most the tool radius, or the **Largest depth per traverse** where that is smaller. A note gives the angle, the most legs or turns, and the deepest depth per traverse.
- **A plunge only where no ramp fits:**
  - a single point;
  - a stretch shorter than the shortest ramp;
  - a ring or spiral that would need more than 10 turns even at the **Maximum ramp angle**.

  A note names each such pass and the plunge's depth. New operations get **Plunge where no ramp fits** and **Steeper ramp near the axis** on.

**Not part of this check:** #957, where an entry is checked against the operation's surface rather than the whole part, is split out on its own.

What must **not** happen anywhere in the tour:

- a gouge: Simulate's **Largest overcut** with Ramp is the same as with Plunge, within one 0.1 mm cell;
- a needless refusal: every operation generates;
- a ramp that wraps round the part over features its pass does not cut.

Each operation was also run alone with Ramp and with Plunge on the command line (files in [`run/`](run/README.md)):

| Operation | Deepest overcut, Ramp, before (0.63.0, decision 0695's survey) | Ramp now | Plunge now | Moves, Ramp / Plunge | Cut time, Ramp / Plunge |
| --- | --- | --- | --- | --- | --- |
| Baluster, rotary roughing | refused at the defaults | 0.0396 mm | 0.0396 mm | 20,751 / 9,166 | 41 / 23 min |
| Blisk, face flow on the hub floor | 0.379 mm | 0.0455 mm | 0.0455 mm | 11,690 / 2,306 | 19 / 3 min |
| Blisk, pencil, whole part | 0.542 mm | 0.0483 mm | 0.0483 mm | 16,071 / 2,593 | 25 / 3 min |
| Blisk, simultaneous on the blade wall | 0.684 mm | 0.0485 mm | 0.0485 mm | 271,460 / 3,720 | 4.3 / 0.4 h |
| Blisk, simultaneous on the hub floor | 0.492 mm | 0.0460 mm | 0.0460 mm | 475,591 / 11,301 | 4.0 / 0.4 h |
| Blisk, swarf on the blade wall | 0.0558 mm (as Plunge) | 0.0558 mm | 0.0558 mm | 317 / 48 | 1.6 / 0.2 min |
| Crankshaft, simultaneous spiral | 0.423 mm | 0.0441 mm | 0.0441 mm | 75,019 / 17,059 | 3.4 / 0.7 h |
| Crankshaft, helical spiral (not in the tour project) | 0.261 mm | 0.0456 mm | 0.0456 mm | 2,678,561 / 62,106 | 83 / 5.5 h |

The gouges are gone: in every case Ramp now simulates exactly as Plunge does. The price is length. A ramp that goes back and forth over its own pass, within the tool-radius bound, takes many legs. On the simultaneous and helical finishes near the axis, the ramped program runs 5 to 15 times as long as the plunged one. That is the trade the rules make. The tour asks you to look at it.

## The example projects

Three public projects. Work on copies. Each operation uses **Entry: Straight ramp**, with **Plunge where no ramp fits** and **Steeper ramp near the axis** on, as a new operation gets them. Everything else is at its default.

| Project | Part | Operations |
| --- | --- | --- |
| [`project-baluster/`](project-baluster/) | the tutorial baluster (STL) | 1 Rough (rotary roughing), 2 Finish (helical), both as in the tutorial but with Ramp |
| [`project-blisk/`](project-blisk/) | the public blisk (STEP, `testdata/examples/blisk-start`) | 1 Rough (rotary roughing), 2 Face flow on the hub floor (face 20), 3 Pencil on the whole part, 4 Simultaneous on the blade wall (face 19), 5 Simultaneous on the hub floor, 6 Swarf on the blade wall. The selection sets **Blade wall (face 19)** and **Hub floor (face 20)** are made |
| [`project-crankshaft/`](project-crankshaft/) | the public crankshaft (STEP, `testdata/examples/crankshaft-simultaneous`) | 1 Rough, along (rotary roughing, passes along the part, adaptive spacing off), 2 Simultaneous, spiral |

<details><summary>How the projects were made (to regenerate them)</summary>

Copies of `testdata/examples/baluster/baluster-project`, `blisk-start/blisk-project` and `crankshaft-simultaneous/crankshaft-project`. The operation and selection files were written by hand, since the command line cannot add operations: `operations/0c0c0786-…-03xx.toml`, `…-04xx.toml` and `selections/0c0c0786-…-0219/0220.toml`. Each project was then saved with `openchuck-cli resave <project>`. The baluster's two operations gained `entry = "ramp"`, `allow_single_point_plunge = true` and `ramp_steeper_near_axis = true`.

</details>

## Steps

Use a nightly with `80e87962` (29 Nov 2026, 0.79.0) or later, on Windows. That is the build the screenshots and figures are from. The ramp rules themselves are on `main` from #930 (26 Nov 2026), and the Largest depth per traverse setting from #955.

**Baluster (about 5 minutes)**

1. Open your copy of [`project-baluster/`](project-baluster/). Click **3 Operations**, then **Generate stale (2)**. **Expect:** both generate, with no refusal.
2. Open **Results**, untick **Warnings**, and read the **Ramp entry** lines (screenshot 6). **Expect** Rough's lines to say:
   - its ramps go back and forth over each pass's own path;
   - pass 85 is steeper, up to 5.61°, as Steeper ramp near the axis asks;
   - the deepest depth per traverse is 1.587 mm, within the tool radius;
   - 23 single-point passes are entered by a straight plunge, up to 1.784 mm deep, as Plunge where no ramp fits asks.

   Finish says that pass 6 descends on the rotary axis while the part turns.
3. Click **+ New operation**, choose **Helical finishing**, and open its **Entry, links and retract** and **Advanced** sections. **Expect:** **Plunge where no ramp fits** and **Steeper ramp near the axis** are ticked for the new operation, as the guide says. This step was not run here. Screenshot 2 shows the settings on a tour operation, where they were set in the file. Delete the new operation.

**Blisk (about 30 minutes, mostly waiting)**

4. Open your copy of [`project-blisk/`](project-blisk/) (screenshot 1). Click **3 Operations**, then **Generate stale (6)**, and wait for **Ready** (about 5 minutes on 4 cores). **Expect:** all six generate.
   - Results has 10 warnings. None is about the entry: flute length, the tool holder and unreached areas on the simultaneous and face-flow finishes, the pencil's tool load, and swarf's known overcut on a ruled face that is not developable.
5. Click **2 Face flow, hub floor**. Hide the other five paths with their eyes, and untick **Link** and **Rapid** in the legend. Zoom to the hub floor. **Expect:** the pink **Lead-in and ramp** legs lie on the floor at the start of each pass, along the pass. None wraps round the part over the blades (screenshot 3). Before #930 each pass was entered by up to 4.4 turns round the part, over the blades.
6. In **Results**, read the face flow's **Ramp entry** lines (screenshot 4). **Expect** "their ramps go back and forth over each pass's own path, reversing A 120 times…" and "the deepest depth per traverse is 1.500 mm, at pass 1, within the tool radius (1.500 mm)".
7. Click **Continue to simulate** and wait. Go to the last move (type it in **Go to move**, then **Go**) and tick **Deviation colours** (screenshot 5). **Expect:**
   - **Largest overcut** 0.056 mm, within ±0.100 mm;
   - **Overcut samples** none;
   - every operation **Clean** under By operation;
   - no red on the part.

**Crankshaft (about 10 minutes)**

8. Open your copy of [`project-crankshaft/`](project-crankshaft/). **Generate stale (2)**, then **Continue to simulate**, last move, Deviation colours (screenshot 7). **Expect:** Largest overcut 0.044 mm, Overcut samples none, both operations Clean. The simultaneous spiral's notes say 102 passes are ramped back and forth, steeper near the axis up to 5.64°.

**The guide (about 5 minutes)**

9. Open the user guide's **Operations and strategies** page, the **Entry** row and the paragraphs **How a ramp follows the pass** and **How a ramp manages the tool's load**. **Expect** them to match what you saw:
   - the four entries are **Plunge**, **Tangent arc**, **Straight ramp** and **Descending helix**;
   - a ramp goes back and forth over the start of its pass and never round the part where the pass does not cut;
   - the depth per traverse is held to the tool radius;
   - a plunge only where no ramp fits, with a note.

## Pass and fail

- **Pass:**
  - every operation generates;
  - no ramp wraps round the part;
  - Simulate shows no overcut beyond its tolerance;
  - the notes and the guide say what you saw.
- **Fail:**
  - a refusal in steps 1, 4 or 8;
  - a ramp leg that leaves its pass's path to go round the part;
  - red overcut on the part;
  - a note that disagrees with the guide.

  Report the step, the operation and a screenshot.
- **Your judgement:** the program-length cost in the table above. Ramped programs are 5 to 15 times as long on the near-axis finishes. If that is not acceptable, say so. Plunge and Descending helix remain the alternatives, and that cost is a question for the lane, not a defect found here.

## What to report back

```text
#786 ramp tour
Build (Help > About version / commit):        Windows version:
1-2 baluster: generates, notes (back and forth, steeper 5.61 deg, 23 single-point plunges): PASS / ...
3   new operation has Plunge where no ramp fits and Steeper ramp near the axis on:            PASS / ...
4-6 blisk: all six generate; face-flow ramps stay on the floor; notes:                        PASS / ...
7   blisk Simulate: overcut 0.056, none beyond tolerance, all Clean:                           PASS / ...
8   crankshaft Simulate: overcut 0.044, all Clean:                                             PASS / ...
9   guide's Entry text matches:                                                               PASS / ...
Program length with Ramp (5 to 15 times Plunge near the axis): acceptable / not acceptable (why)
Result: PASS / FAIL
```

## As captured here

True captures from the release build of `main` at `80e87962` (0.79.0), Linux, Xvfb with Mesa lavapipe, 1920 × 1080. Screenshots 1, 3, 4 and 5 are from one session on the blisk project, in step order. Screenshot 2 is from a second blisk session. Screenshot 6 is from the baluster and 7 from the crankshaft. Smoothness and real generation times on your machine were not judged here.

Not checked here:

- step 3's new-operation defaults;
- the Tangent arc and Descending helix entries;
- edge following and radial drilling, which offer Plunge only;
- Facing.

The tour covers the strategies decision 0695's survey found at fault. The guide's sentences were compared by reading.

1. The blisk tour's operations.
   ![Blisk tour operations](screens/01-blisk-tour-operations.png)
2. The entry settings: Straight ramp, Plunge where no ramp fits, Steeper ramp near the axis, the Maximum ramp angle and the Largest depth per traverse.
   ![Entry settings](screens/02-entry-settings.png)
3. Face flow on the hub floor, only its path, links and rapids hidden: the ramp legs (pink) lie on the floor along each pass.
   ![Face-flow ramps on the floor](screens/03-face-flow-ramps-stay-on-the-floor.png)
4. The face flow's Ramp entry notes.
   ![Ramp entry notes, blisk](screens/04-ramp-entry-notes-blisk.png)
5. Blisk, Simulate at the last move with Deviation colours: overcut samples none, every operation Clean.
   ![Blisk simulate](screens/05-blisk-simulate-no-overcut.png)
6. Baluster, Rough's Ramp entry notes, among them the single-point plunges.
   ![Ramp entry notes, baluster](screens/06-ramp-entry-notes-baluster-plunge-where-no-ramp-fits.png)
7. Crankshaft, Simulate at the last move: overcut samples none, both operations Clean.
   ![Crankshaft simulate](screens/07-crankshaft-simulate-no-overcut.png)
