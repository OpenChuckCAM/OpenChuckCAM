# Owner check for #1035 B: a ramp starts above what the operation's earlier passes left

**For:** the project owner, on Windows. **Time:** about 15 minutes, mostly waiting for Generate and Simulate. **Machine:** none.

> [!NOTE]
> This check looks at the toolpath, its notes and the simulation only. Nothing here shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## What changed, and what to check

This is part B of your answer on #1035 ("D, then B and C"; and "B now, C after"). The rule is in decision record 0750 (proposed).

Before this change, a ramp started the approach distance above the stock the operation was given. That stock knew what earlier operations had cut, but not the operation's own earlier passes. So a pass that adaptive spacing adds between two passes already cut was ramped down through air from the top of that stock, back and forth.

A Ramp entry now starts above the stock less what the operation's own earlier passes cut. Only material the tool's cutting part certainly went through counts as cut, so a ramp can start a little higher than it needs to, but never inside material. Plunge, Tangent arc and Descending helix entries, and links, are unchanged.

The project is the tutorial baluster from the #786 pack. Rough is rotary roughing with Ramp. Finish is helical finishing with Ramp and **Adaptive spacing on** (73 passes added). Both have Plunge where no ramp fits and Steeper ramp near the axis on.

Cut time as the command line reports it, through the Makera Z1 post (files in [`run/`](run/README.md)):

| Case | Plunge | Ramp before | Ramp now |
| --- | --- | --- | --- |
| Finish alone | 4138 s (69 min), 48,207 moves | 10,402 s (173 min), 90,268 moves | 4595 s (77 min), 53,198 moves |
| Finish after Rough | 3834 s (64 min), 48,167 moves | 6721 s (112 min), 71,601 moves | 4361 s (73 min), 52,978 moves |
| Rough (Ramp) | – | 2485.5 s | 2404.7 s |

Simulate at 0.1 mm gives the same deepest overcut with Ramp as with Plunge, 0.0502 mm, and the same 0.924 mm most material left. The Finish removes 2154 mm³ in both.

## Steps

Use a nightly with this change (the pull request that Refs #1035 B), on Windows.

1. Open a copy of [`project/`](project/). Click **3 Operations**, then **Generate stale (2)**. **Expect:** both generate, with no refusal.
2. Open **Results**, untick **Warnings**, and read Finish's **Ramp entry** lines. **Expect:**
   - 28 passes go back and forth over their own path, reversing A 56 times (before: 74 passes, 400 times);
   - 32 passes are ramped, in up to 10 legs (before: 78 passes, up to 12 legs).
3. Click **Finish**. Hide Rough, and untick **Link** and **Rapid** in the legend. Look at the passes adaptive spacing added between the main helix's wraps. **Expect:** most of their pink **Lead-in and ramp** legs are gone or very short, just above the surface; before, each went back and forth from the roughed stock.
4. Click **Continue to simulate**, go to the last move and tick **Deviation colours**. **Expect:**
   - **Largest overcut** about 0.050 mm;
   - **Overcut samples** none;
   - both operations **Clean** under By operation;
   - no red on the part.
5. The program time in the setup's summary. **Expect:** the Finish takes about 73 minutes, against about 112 before.
6. Optional: set Finish's **Entry** to **Plunge** and generate again. **Expect** about 64 minutes. Ramp now costs about 9 minutes more than Plunge on this part, instead of about 48.

## Pass and fail

- **Pass:**
  - both operations generate;
  - the added passes' ramps are short;
  - Simulate shows no overcut beyond its tolerance;
  - the times match the table within a minute.
- **Fail:**
  - a refusal;
  - a ramp that starts inside material (a pink leg or a rapid that cuts, shown in red by Simulate);
  - an overcut that Plunge does not have.

## Not part of this check

- Part C (no new ramp between adjacent passes) is held, as you answered: on this part only 10 of 162 links end within a tool radius of the next pass.
- The crankshaft and blisk figures are in the pull request if they were measured; this pack uses the STL baluster so it opens on any build.
