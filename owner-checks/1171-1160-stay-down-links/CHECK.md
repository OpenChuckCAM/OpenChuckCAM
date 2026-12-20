# Owner check for #1171 and #1160: links between adjacent passes that stay down

**For:** the project owner. **Time:** about 10 minutes. **Machine:** none. This is a check in the application only.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Do not run the G-code of a project on a machine from this check. Generated G-code is yours to verify before it runs on a machine.

> [!IMPORTANT]
> **Update, 20 Dec 2026: read this before running the check.** The stock check was tightened after this pack was written (#1215, PR #1282). On stock left by earlier operations, far fewer links now stay down, and rotary roughing kept none on the five parts measured (PR #1303, OI-2364). Expect many lifts to remain, and do not expect the #1160 row below to pass. It may be better to wait for the OI-2364 decision. Use a current nightly, not the #1185 branch.

## Why a check is needed

Pull request #1185 ([decision 0749](../../docs/decisions/0749-links-between-adjacent-passes-stay-down.md), proposed) joins neighbouring passes with one straight move at the cutting feed and no lift, where it is proven clear of the part and no deeper into the stock than the passes at its ends. Tests on a cylinder and a cone show the lifts gone and no gouge. The project attached to #1171 ("Trunk and loop") could not be fetched in the work session, so whether it fixes that project, whose cause of many short paths is not confirmed, needs your run.

## What to do

1. Build the branch of #1185 and open the #1171 project (`tree-slow-project-checks-gcode-post.zip`).
2. Set the final operation 'Trunk and loop' to **Links between passes: Stay low where clear**. Generate. Read its notes.
3. Count the moves that rise between cuts (view the path legend, **Link** and **Rapid**), once on `main` and once on the branch.

| Check | Expected result |
| --- | --- |
| Note on the operation | "N links between adjacent passes stayed down" |
| Round the cylinder base | far fewer lifts; neighbouring passes joined by short feed moves |
| Cuts | the same cutting moves as on `main` |
| Simulation | no gouge, no collision |
| #1160: rotary roughing along the length, a meander | far fewer small lifts between passes of a layer |

If the base still shows many separate paths, look at the operation's notes for shank clearance or partial path lines (#1017): those break the path where the tool cannot go, and no link can join them.

Tell me on #1171 whether the lifts round the base are gone.
