# Owner check for #1236: low links no longer rapid into the stock between the blades

**For:** the project owner, on any platform. **Time:** about 40 minutes (optional), mostly waiting for Simulate. **Machine:** none.

> [!NOTE]
> This check looks at the toolpath and the simulation only. Nothing here shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## What changed, and what to check

With **Links between passes** set to **Stay low where clear**, a link between two passes stays the approach distance above the stock it finds under the tool. It used to find that stock along nine lines under the tool, at points half a tool radius apart along the link. Between the blades of the leaned blisk, roughing and swarf leave stock of an irregular shape, and a blade is a thin wall: a piece of it standing under the tool between those lines, or between two points, was missed, and the rapid cut it.

The link now reads the highest stock over discs that cover the tool's whole path along the link (as the rapid approach has done since #801). A thin piece of left-over stock anywhere under the tool keeps the link above it, or the link retracts.

Your project from the issue was run with the change, so this check is optional: it confirms on your own machine what the tests and the run below show. This pack has two parts:

- **A.** Your project from the issue (`low-link-rapid-into-stock.zip`), as uploaded and with "Floor and fillets" also on Low.
- **B.** A small stand-in in [`project/`](project/): the hub with six thin leaned blades from the #1235 check, roughed as there, then **Simultaneous 4-axis finishing** with the Z1 ball metal 2x6 and **Links between passes** on Low. It did **not** show a rapid cut before the change either, so it is only a control that the change keeps a clean run clean.

Part A, from `openchuck-cli simulate` (cell 0.1 mm):

| Project | Build | Rapid cuts | Floor and fillets | Hub, spinner and blade tips |
| --- | --- | --- | --- | --- |
| as uploaded | before | a touch of 0.071 mm (a note) | 2:41:02 (Retract) | 1:04:02 |
| both on Low | before | a rapid 0.183 mm into the stock; the run fails | 1:13:47 | 1:04:02 |
| both on Low | with the change | none | 1:14:13 | 1:05:16 |

Rotary roughing's links are checked the same way now; "Rough" takes 6 s longer and "Rough the passages" 1 min 36 s longer.

Part B, from `openchuck-cli simulate` (cell 0.1 mm), `main` at `3393d72` against the change:

| Build | Rapid cuts | Finish moves | Finish time | Deepest overcut |
| --- | --- | --- | --- | --- |
| before | none | 49,024 | 1:34:28 | 0.0828 mm |
| with the change | none | 49,046 | 1:34:33 | 0.0828 mm |

A few links near the blades go higher than before, which costs 5 s here; generating and simulating took 20.9 s against 18.9 s.

## Steps

Use a build with this change (the pull request for #1236, or a nightly once it merges).

1. **Your project (A).** Unzip `low-link-rapid-into-stock.zip` and move its `models/` folder into `project/`, as in the issue. Run `openchuck-cli simulate project`. **Expect:**
   - no `Rapid cut` warning and no `rapid move ... goes ... into the stock` line;
   - no `error: ... problem(s) found`;
   - the time of "Hub, spinner and blade tips" about 1:05:16; a note may say that some links could not be lowered.
2. Still on A: set `link_height = "low"` on the "Floor and fillets" operation as well (the first case in the issue, with the Z1 ball metal 2x6), and simulate again. **Expect:** the same as step 1, and "Floor and fillets" about 1:14:13 (it was 2:41:02 on Retract).
3. **The stand-in (B).** Run `openchuck-cli simulate` on a copy of [`project/`](project/). **Expect:** no rapid cut, a finish time of about 1:34:33.

## Pass and fail

- **Pass:** steps 1 and 2 show no rapid cut, and both operations keep most of the Low links' saving over Retract.
- **Fail:** any rapid cut on A; or every link retracting, so the time is near the Retract workaround's.

## What to report back

The `summary:` lines of both operations, any `Rapid cut` lines, and any note about links that could not be lowered.

## How the project was made

`project/` is the #1235 pack's project, with a second tool (`Z1 ball metal 2x6`, a 2 mm ball, 6 mm flutes, number 2) and a second operation, `Finish low links` (`simultaneous_finishing`, the whole part, `link_height = "low"`, the other settings at their defaults).
