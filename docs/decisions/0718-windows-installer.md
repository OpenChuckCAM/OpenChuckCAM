# 0718: A Windows installer beside the zip (issue #697, OI-135; lane RELEASE-TOOLING)

- **Status:** Draft, Proposed by lane RELEASE-TOOLING on 29 Nov 2026. Nothing is built. The owner chose the form (Q4: an NSIS `setup.exe`, per user, with an uninstaller and a Settings entry) and added the requirement that the installer supports updating an existing install (both relayed by the coordinator, 29 Nov 2026). Questions 6 and 7 and the update questions in *Owner questions* are open. Only the project owner accepts this record (decision 0049).
- **Date:** 29 Nov 2026.
- **Issue:** #697, narrowed by the owner to the Windows installer only (Intel macOS and Linux arm64 moved to 2027.1 under #1019). Signing is #696 and is not in scope.
- **Requirements:** NFR-02 (runs on Windows), NFR-10 (licences and notices ship), NFR-12 (no wording implies the G-code is verified), NFR-06 (the same commit gives the same files).
- **Amends:** [decision 0541](0541-macos-app-bundle-linux-glibc-floor-and-release-tags.md) and [decision 0031](0031-slice-20-packaging-and-trial-documents.md) items 4 to 6 (no Windows installer for the first release), and architecture section 12, which says there is none (a document edit if accepted).
- **Open items:** OI-135 (narrowed), OI-2289 (the installer's CI check).

Numbering: decision 0718 and OI-2289, allocated by the coordinator on 29 Nov 2026. No project schema number.

## Context

NFR-02 asks that the application runs on Windows; it does not ask for an installer, and the zip runs unpacked. #697 asks for one. Without a certificate (#696) an installer is unsigned: Windows shows SmartScreen for it as it does for the zip.

The application writes its logs to `%LOCALAPPDATA%\OpenChuckCAM\logs` and its tool library under `%APPDATA%` (`apps/openchuck-ui/src/logging.rs`, `crates/openchuck-app/src/library.rs`), outside the program folder.

## Options (the form: the owner chose 4)

| Option | What the user sees | Cost and risk |
| --- | --- | --- |
| 1. The zip alone | Unpack and run | Does not answer #697 |
| 2. The zip with an unsigned `install.ps1` that makes shortcuts | A script to allow | The default PowerShell policy blocks it; no entry in Settings, Apps |
| 3. A WiX MSI | A wizard; Program Files; Start Menu; uninstall in Settings, Apps | Needs an administrator prompt per machine; the WiX 4 tool must be installed on the runner (to check); a fixed upgrade code for ever |
| 4. An NSIS `setup.exe` (proposed) | A wizard; a per-user folder, no administrator; Start Menu shortcut; uninstaller and a Settings entry | `makensis` on `windows-latest` is not checked; its script language is its own; no group-policy deployment |
| 5. MSIX | A store-style install | Windows refuses an unsigned package, so it cannot ship while signing is out of scope |

## Decision (proposed)

The form (owner's choice, Q4, relayed 29 Nov 2026):

1. **An NSIS `setup.exe`, per user,** beside the zip, not instead of it. It installs to `%LOCALAPPDATA%\Programs\OpenChuckCAM` with no administrator prompt (`RequestExecutionLevel user`), adds a Start Menu shortcut, and registers an uninstaller under the user's Settings, Apps.
2. **What it holds:** the files of the Windows archive (`openchuck-ui.exe`, `openchuck-cli.exe`, `openchuck-step-worker.exe`, `README.txt`, the licences and notices, `TOOL-DATA-CREDITS.txt`). The licence page shows `LICENSE.txt` and the OpenCASCADE notice. The installer's text says nothing about the G-code being checked and carries the notice that generated G-code must be verified by the user before it is run on a machine (NFR-12).
3. **Version:** the installer's product version is the workspace version, read at build time, so the same commit gives the same installer (NFR-06). Its file time is the commit time, as the zip's. A release candidate has the plain workspace version (decision 0717, option A); whether the installer's title and file name also say "release candidate N" follows the owner's answer on the About box (Q-RC-ABOUT).
4. **The build** is a step of the Windows leg of `build-archives.yml`, after the zip is packed, with the installer tool pinned by version. Whether the nightly pre-release carries it is question 6.
5. **The release** carries five files (three archives, the examples zip and the installer); the asset count in `release.yml` and the archive checks change with it.
6. **First-run steps:** the README, the release notes and the install page of the guide describe the installer's SmartScreen dialog with the zip's steps (question 7). Nothing says the installer is signed.

Updating an existing install (the owner's requirement, relayed 29 Nov 2026). The reading: running a newer `setup.exe` upgrades the existing install in place. There is no update check, download or notification in the application or the installer: nothing may depend on a network client or telemetry (`AGENTS.md`, NFR-09), so the user fetches a newer installer themselves, and the installer makes no network call.

7. **A stable identity.** The installer registers one uninstall entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{BD1B9FE3-9CE0-4780-AF24-760FAD715CA8}` (a GUID made for this record, fixed from the first release and never changed, like the bundle identifier on macOS, decision 0541), and its settings under `HKCU\Software\OpenChuckCAM`. A newer installer finds the old install by that key.
8. **The same folder.** The install folder is stored in `HKCU\Software\OpenChuckCAM` (`InstallDir`) and offered again as the default, so an update goes where the old install is, even if the user chose another folder.
9. **No stale files.** The installer writes a list of the files it installed (`installed-files.txt`, in the install folder, made at build time from the staged tree, sorted). An update removes the files the old list names and the new one does not, and replaces the rest. It does not remove files the lists do not name, so a file a user put in the folder is left. (A recursive removal of the folder is never used.)
10. **User data is left alone,** by update and by uninstall: logs under `%LOCALAPPDATA%\OpenChuckCAM\logs`, the tool library under `%APPDATA%`, and every project file. The uninstaller says so.
11. **One Settings entry.** The update rewrites the same key: `DisplayVersion` becomes the new version and `DisplayName`, the uninstaller and the Start Menu shortcut are replaced at the same place. The entry count stays one.
12. **The application running.** Before changing anything the installer tests whether it can replace `openchuck-ui.exe`, `openchuck-cli.exe` and `openchuck-step-worker.exe` (a rename within the folder). If one is in use, an interactive install shows a plain message asking the user to close OpenChuckCAM, with Retry and Cancel; a silent install (`/S`) exits with a non-zero code and writes the reason to the installer's log, and changes nothing. It never ends a process.
13. **Same version and older version** (recommended, the owner's choice: question 8). Same version: allowed, as a repair or a reinstall of another build of that version (a release candidate and its release have the same plain version, and a nightly has the workspace version too), and the installer says "Reinstalling". Older version: the installer refuses, saying that a newer OpenChuckCAM is installed and naming both versions, and how to remove the new one first; a silent install exits non-zero. The reason: an older build may not open what a newer one wrote, and the newer file list is not known to it.
14. **A failed or cancelled update leaves the old install working.** Nothing is changed until the in-use test (item 12) passes. The installer then moves the old files into `<install folder>\.update-backup`, writes the new ones, and on any failure puts the backup back; it deletes the backup when the update has succeeded. Cancelling before the copy changes nothing. This is not a transaction: a power cut or a killed installer part-way can leave a mixed folder, and running the installer again repairs it (the backup folder is then used or removed first). This is to be proved by a test (item 16).
15. **The version shown matches the About text.** The installer's title, the Settings entry and the file name show the workspace version, the same as the About box's first line; a release candidate's marker follows Q-RC-ABOUT.

The check (OI-2289):

16. **`cargo xtask windows-installer check`** reads the packed file list and the generated script and fails on a missing program or notice, a version that is not the workspace version, or wording that implies the G-code is verified. On `windows-latest` an update test then runs, on two installers built from the same tree, the second with a higher fixture version, one added file and one file the first shipped and the second does not:
    - silent-install the first (`/S`, an install folder in a temporary place, and again once with no folder given, to read the remembered one);
    - plant a user file in the install folder and sentinel files for the logs and the tool library;
    - silent-install the second over it and assert: the programs and the new file are the second's, the file only the first shipped is gone, the planted user file is still there, the sentinel files are untouched, and `reg query` finds one uninstall entry with the new `DisplayVersion`;
    - run a silent install while a program is held open and assert a non-zero exit, a message in the log and the old files unchanged; run the second installer with a file made unreplaceable half way (a test hook) and assert the old install is back and starts (`openchuck-cli --version`);
    - install an older fixture over the newer one and assert the refusal; install the same version again and assert it is allowed;
    - silent-uninstall and assert the install folder and the registry entry are gone and the sentinel files and project files stay.
    A silent NSIS uninstaller copies itself and returns at once unless it is started with `_?=<folder>`; the test uses that to wait (to be verified on the runner).

## Alternatives considered

Options 1, 2, 3 and 5 above. MSI is the choice if group-policy deployment is wanted.

## Owner questions

6. The installer in the nightly pre-release, or only in releases.
7. The wording of the installer's first-run steps, with signing out of scope.
8. Older version: refuse (recommended) or allow with a warning. Same version: allow as a repair (recommended) or refuse.
Q-RC-ABOUT (decision 0717): whether a release candidate's installer title and file name carry "release candidate N".
Decided: the form (Q4) and per user (Q5 follows from it).

## Cost (to be measured)

About 4 minutes added to the Windows leg of `build-archives.yml` (tool install and packaging of two installers 2, the install, update and uninstall test 2); nothing on a pull request run if `ci.yml` does not call it (to check); about 4 minutes a nightly run if the nightly carries it; the update test could run in the release workflow only (to decide). No new job. The estimate goes in the pull request.

## Consequences

`.github/workflows/build-archives.yml`, `release.yml`, a new `packaging/windows/` folder, `xtask`, `docs/releasing.md` (archives table, checklist), architecture section 12, OI-135, the user guide's install page and the release notes (*User guide and examples*).

## Verification

Not run. Nothing in this record is built or checked on a runner: the tool on `windows-latest`, the silent install and the Settings entry are to be verified.
