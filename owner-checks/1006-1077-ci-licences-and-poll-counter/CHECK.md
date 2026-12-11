# Owner check for #1006 and #1077: licences on a light CI run, and the Gate 3 poll counter

**For:** the project owner, on GitHub. **Time:** about 10 minutes of your attention, plus two CI runs. **Machine:** none. **Needs:** the pull request merged to `main` (or its branch checked out). No project file is needed.

> [!WARNING]
> This check runs CI only; it writes no G-code. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

- **#1006:** the unit tests prove the licences step in `ci.yml` has no path-filter condition and that the closing check requires it on every run. They cannot show how GitHub treats a pull request that changes only a YAML file outside the heavy filters. A real light run does.
- **#1077:** the counter lives in `tools/linuxcnc/sim_driver.py`, which only runs inside LinuxCNC. The 11 tool tests do not import it. A Gate 3 run shows that the report still has `polled_samples`.

## What to do

1. **#1006.** Open a throwaway draft pull request that changes only `.github/FUNDING.yml`, with its first line (the SPDX header) removed. Wait for `Fast checks`.
   - Expected: `Fast checks` fails with ".github/FUNDING.yml has no SPDX-License-Identifier: AGPL-3.0-or-later in its first 5 lines". Close the pull request without merging.
2. **#1077.** Open the Gate 3 job log of any ready pull request run on `main` or on the branch after the change (a change to `tools/linuxcnc/**` turns it on).
   - Expected: all five shares pass, and the uploaded `report.json` of a share has `"polled_samples"` with a whole number above zero.

## What to report

**Numbers only:** pass or fail for each step, the `Fast checks` error text for step 1, and one `polled_samples` value for step 2.
