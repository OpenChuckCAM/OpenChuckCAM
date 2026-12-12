# Owner check for #1235: rotary roughing along the length no longer cuts through thin blades

**For:** the project owner, on any platform. **Time:** about 10 minutes, mostly waiting for Simulate. **Machine:** none.

> [!NOTE]
> This check looks at the toolpath and the simulation only. Nothing here shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## What changed, and what to check

Rotary roughing joins two neighbouring passes with one straight move at the cutting feed, with no lift, where it can prove the move clear of the part. The proof only showed that the part is no nearer the tool anywhere on the move than at the move's two ends. Beside a thin wall, such as a blade, the gap measure also counts the far face of the wall. So both ends of such a link read as being "below the part" even when they are clear. A move straight through the wall reads no lower than that, so the proof passed for a move that cut through the blade.

A straight link is now made only where both of its ends are proven clear of the part. Elsewhere the tool lifts over, as before.

The fix could not be run on your attached project: the session could not download issue attachments. This pack has two parts:

- **A.** Your project from the issue (the leaned blisk, `roughing-through-blade-corners.zip`), which only you can run.
- **B.** A small stand-in part in [`project/`](project/): a hub with six thin blades (0.8 mm thick, leaning 45°, tips at radius 11.75 mm), with the same roughing settings as your issue. The settings are the Z1 O-flute metal 3.175x12, Along the length of the part, Plunge, Adaptive spacing off, 0.3 mm stock to leave, stepdown 1 mm, start angle 7.5° and 27 mm stock.

Before and after on part B, from `openchuck-cli simulate` (cell 0.1 mm):

| Build | Deepest overcut | Programmed time |
| --- | --- | --- |
| main before the change | 1.3595 mm at (20.035, 6.035, 11.750), the front tips of the blades | 33:42 |
| with the change | no overcut found | 33:42 |

The tool also passes clear of every blade at start angles 0, 2.5 and 5°, with stepdown 0.2 or 1 mm and with 27, 28 or 30 mm stock (24 runs). On main, start angles 5° and 7.5° with 27 mm stock and a 1 mm stepdown overcut by 0.52 mm and 1.36 mm.

## Steps

Use a nightly build with this change (the pull request that Refs #1235).

1. **Your project (A).** Unzip `roughing-through-blade-corners.zip` and move its `models/` folder into `project/`, as in the issue. Run `openchuck-cli simulate project`. **Expect:**
   - no `OVERCUT beyond 0.1 mm` line; the deepest overcut, if any is listed, is 0.1 mm or less (one cell);
   - no cut-section warning at A ≡ 0 (mod 60°); the heaviest cut section is under 1.27 mm².
2. Still on A: set `start_angle` to 2.5 and then 5 under `[parameters]` in `project/operations/b1ade002-0000-4000-8000-000000000002.toml`, and simulate each. **Expect:** the same as step 1 for each.
3. Optional, on A: add the second roughing operation from the issue (the same with the 2 mm tool) and simulate. **Expect:** no overcut beyond 0.1 mm (before: 1.90 mm).
4. **The stand-in part (B).** Run `openchuck-cli simulate` on a copy of [`project/`](project/). **Expect:** `no overcut found at the simulation's resolution`, and a programmed time of about 33:42.
5. Look at the program time of your project in step 1 against the issue's 2:27:01. **Expect:** it can be somewhat longer, because the tool now lifts over the blades there instead of cutting through them. With start angle 5° the issue measured 2:52:28.

## Pass and fail

- **Pass:**
  - simulating A at start angles 0, 2.5 and 5° shows no overcut beyond one cell (0.1 mm);
  - B shows no overcut.
- **Fail:**
  - any overcut beyond 0.1 mm on a blade;
  - a cut section over the limit at A ≡ 0 (mod 60°).

## Not part of this check

- Other strategies' links are unchanged in kind: the same rule (both ends proven clear) now applies to every link that stays down, so finishing with **Stay low where clear** also lifts beside a thin wall instead of going straight past it.
