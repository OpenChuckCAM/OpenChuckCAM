# Owner check for #1140: the installer is listed with 7-Zip and its licence notices are found

**For:** the project owner. **Time:** about 10 minutes. **Machine:** a Windows computer with NSIS and 7-Zip installed (the release workflow's Windows runner has both).

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

The pull request for #1140 makes the Windows installer build refuse a file list without the licences and notices, and makes `cargo xtask windows-installer check` list the finished installer with `7z l -slt` and fail when one is missing. The unit tests use a stand-in lister, so they show the rule but not that 7-Zip lists a real NSIS installer by those names. Only a real installer can show that.

## What to do

1. Build an installer from a release archive folder (or let the release workflow's dry run do it) and keep its path:
   ```powershell
   cargo xtask windows-installer build --stage dist\<archive-folder> --channel prerelease --version 0.0.0 --commit-time 0 --label test --out dist\test-setup.exe
   cargo xtask windows-installer check --stage dist\<archive-folder> --installer dist\test-setup.exe --version 0.0.0
   ```
2. Run `7z l -slt dist\test-setup.exe` and look for a `Path = ` line for each of `LICENSE.txt`, `OPENCASCADE-NOTICE.txt`, `LICENSE_LGPL_21.txt`, `OCCT_LGPL_EXCEPTION.txt`, `TOOL-DATA-CREDITS.txt`.
3. Delete `TOOL-DATA-CREDITS.txt` from the archive folder and run step 1 again.

## Expected

| Check | Expected result |
| --- | --- |
| Step 1, whole folder | `check` prints no finding |
| Step 2 | all five names are listed |
| Step 3 | `build` stops, naming `TOOL-DATA-CREDITS.txt` |

Tell me on #1140 whether step 2 lists the five names (if 7-Zip shows only the installer, the check needs another way to read it).
