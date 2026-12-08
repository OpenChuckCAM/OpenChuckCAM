# Owner check for #1161: how long your spiral tree project takes to check, generate and post

**For:** the project owner, on your own computer. **Time:** about 10 minutes of your attention, plus two runs (about 30 minutes each on the old build, depending on your computer). **Machine:** none. **Project:** your own `tree-slow-project-checks-gcode-post` project from the issue. Send numbers only; do not attach it.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Do not run the G-code on a machine from this check. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

You reported that checking, building the view and posting your tree project takes a long time. I measured it on your attachment in a 4-core Linux container (release build, STEP kernel), regenerating all five operations and posting with the Makera Z1 post:

| Build | Check (`validate`) | Regenerate and post | CPU time | Program |
| --- | --- | --- | --- | --- |
| `main` at `8cfae47a` | 27 min 48 s | 31 min 29 s | 67 min | `01-setup-1.nc`, 8,632,721 bytes |
| The pull request | not re-timed | 19 min 49 s | 36 min | the same file, byte for byte |

Where the time went on the old build: the exact-face error of your part's 175,062 triangles, which the Thorough gouge check measures first, was built three times (about 3 minutes each) because each operation built it again; one operation then spent about 8 minutes in a single thread proving links that stay down; and posting with its replay check took about 5 minutes. The change shares the error data between operations and tries a link's proof several parts at a time. It does not change any program.

What this does not do, and what only you can say: whether it is fast enough on your computer, and the view. Showing the part before the checks and the toolpath view have finished is a separate change that is not in this pull request.

## What to do

1. Get two builds: the current nightly (or `main`), and a build with the fix (the nightly built after the pull request merges: its release notes say "Faster generation on a STEP part with the Thorough gouge check"). Note each version: `openchuck-cli --version`.
2. With each build, on a copy of your project, time the whole run and write the G-code. In a terminal (Windows PowerShell shown):
   ```powershell
   Measure-Command { openchuck-cli regenerate <project> --post makera-z1 --out out-<build> --tool-numbers keep --acknowledge-collision-warnings --acknowledge-partial-path }
   ```
   In the application, **Generate stale** then **Post and export** and read the times in the Jobs tab instead.
3. Compare the two programs: `fc.exe /b out-old\01-setup-1.nc out-new\01-setup-1.nc` should print "no differences encountered".

## Expected

| Check | Expected result |
| --- | --- |
| The build with the fix, regenerate and post | clearly faster than the old build (about two thirds of its time on the container above) |
| The two programs | the same file, byte for byte |
| Checking and generating a project with no STEP part or without the Thorough gouge check | unchanged |

Tell me on #1161 the two times, whether the programs are the same, and what still feels slow (the check, the view, the posting). Send numbers only.
