# Owner check for #1014: how long the Subby propeller takes with Exact STEP surface contact on

**For:** the project owner, on your own computer. **Time:** about 10 minutes of your attention, plus the generation runs (up to about 30 minutes each on the old build). **Machine:** none.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Do not run the G-code on a machine from this check. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

You reported that simultaneous finishing of the Subby "Propeller tips" (nine curved faces, 3 mm ball, Exact STEP surface contact on) did not finish in an hour. The pull request for #1014 makes two changes that leave every program the same, byte for byte, and only take less time. They were measured in a 4-core Linux container on the public Subby model (`OpenChuckCAM/subby`, `models/subby_full.step`), with "Propeller tips" as the only operation:

| Build | Exact contact on | Exact contact off |
| --- | --- | --- |
| `main` at `4590a2f1` | 1,688 s (52,571 lines) | 453 s (8,231 lines) |
| The pull request | 696 s (the same file) | 250 s (the same file) |

The STEP blisk test part also went from 216 s to 81 s (ball end) and from 182 s to 69 s (flat end), with the same programs. What is not known is how long your own project takes on your own computer, with all its operations, so only your run can say whether #1014 is fixed for you.

## What to do

1. Get two builds: the current nightly (or `main`), and a build with the fix (the pull request's branch, or a nightly built after it merges: its release notes say "Faster simultaneous finishing on curved STEP faces"). Note each version: `openchuck-cli --version`.
2. With each build, on your own Subby project (or the public one built by `build_step_project.py`), time the generation and write the G-code. In a terminal (Windows PowerShell shown):
   ```powershell
   Measure-Command { openchuck-cli regenerate <project> --post makera-z1 --out out-<build> --tool-numbers keep --acknowledge-collision-warnings }
   ```
   In the application, Generate all and read the time in the Jobs tab instead.
3. Compare the two programs: `fc.exe /b out-old\<file>.ngc out-new\<file>.ngc` should print "no differences encountered".

## Expected

| Check | Expected result |
| --- | --- |
| "Propeller tips" with exact contact on, the build with the fix | finishes; well under half the old build's time |
| The two programs | the same file, byte for byte |
| The tooltip of **Exact STEP surface contact** (simultaneous finishing, **Advanced**) | ends "…up to about 1.8 times on the parts measured, and about 3 times for simultaneous finishing on a part with many curved faces. No effect on a mesh part." |

Tell me on #1014 the two times, whether the programs are the same, and whether the tooltip's new wording is acceptable (it amends the wording you approved in decision 0684). Send numbers only; do not attach the project.
