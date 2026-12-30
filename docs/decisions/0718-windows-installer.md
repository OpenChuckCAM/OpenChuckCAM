# 0718: A Windows installer beside the zip (issue #697, OI-135; lane RELEASE-TOOLING)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane RELEASE-TOOLING on 29 Nov 2026 (the owner's channel requirement, nightly installers in a separate location, relayed 29 Nov 2026, is items 16 to 18). Built on 29 Nov 2026 (the script, the tools and the workflow steps; not run on Windows: see *Verification*). The owner chose the form (Q4: an NSIS `setup.exe`, per user, with an uninstaller and a Settings entry) and added the requirement that the installer supports updating an existing install (both relayed by the coordinator, 29 Nov 2026). The owner also answered Q6 to Q10 (nightly installers in a separate channel, the SmartScreen wording, older and same versions, separate data, the channel's name); see *Owner questions*.
- **Date:** 29 Nov 2026.
- **Lane:** RELEASE-TOOLING (milestone 2026.2), PR 3 of 3 (#697), branch `claude/lane-release-tooling-697-installer`.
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

## Decision

The form (owner's choice, Q4, relayed 29 Nov 2026):

1. **An NSIS `setup.exe`, per user,** beside the zip, not instead of it. It installs to `%LOCALAPPDATA%\Programs\OpenChuckCAM` with no administrator prompt (`RequestExecutionLevel user`), adds a Start Menu shortcut, and registers an uninstaller under the user's Settings, Apps.
2. **What it holds:** the files of the Windows archive (`openchuck-ui.exe`, `openchuck-cli.exe`, `openchuck-step-worker.exe`, `README.txt`, the licences and notices, `TOOL-DATA-CREDITS.txt`). The licence page shows `LICENSE.txt` and the OpenCASCADE notice. The installer's text says nothing about the G-code being checked and carries the notice that generated G-code must be verified by the user before it is run on a machine (NFR-12).
3. **Version:** the installer's product version is the workspace version, read at build time, so the same commit gives the same installer (NFR-06). Its file time is the commit time, as the zip's. A release candidate has the plain workspace version (decision 0717, option A); whether the installer's title and file name also say "release candidate N" follows the owner's answer on the About box (Q-RC-ABOUT).
4. **The build** is a step of the Windows leg of `build-archives.yml`, after the zip is packed, with the installer tool pinned by version. The nightly pre-release carries a Pre-release channel installer (the owner, relayed 29 Nov 2026; items 16 to 18).
5. **The release** carries five files (three archives, the examples zip and the installer); the asset count in `release.yml` and the archive checks change with it.
6. **First-run steps:** the README, the release notes and the install page of the guide describe the installer's SmartScreen dialog with the zip's steps (question 7). Nothing says the installer is signed.

Updating an existing install (the owner's requirement, relayed 29 Nov 2026). The reading: running a newer `setup.exe` upgrades the existing install in place. There is no update check, download or notification in the application or the installer: nothing may depend on a network client or telemetry (`AGENTS.md`, NFR-09), so the user fetches a newer installer themselves, and the installer makes no network call.

7. **A stable identity.** The installer registers one uninstall entry under `HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall\{BD1B9FE3-9CE0-4780-AF24-760FAD715CA8}` (a GUID made for this record, fixed from the first release and never changed, like the bundle identifier on macOS, decision 0541), and its settings under `HKCU\Software\OpenChuckCAM`. A newer installer finds the old install by that key.
8. **The same folder.** The install folder is stored in `HKCU\Software\OpenChuckCAM` (`InstallDir`) and offered again as the default, so an update goes where the old install is, even if the user chose another folder.
9. **No stale files.** The installer writes a list of the files it installed (`installed-files.txt`, in the install folder, made at build time from the staged tree, sorted). An update removes the files the old list names and the new one does not, and replaces the rest. It does not remove files the lists do not name, so a file a user put in the folder is left. (A recursive removal of the folder is never used.)
10. **User data is left alone,** by update and by uninstall: logs under `%LOCALAPPDATA%\OpenChuckCAM\logs`, the tool library under `%APPDATA%`, and every project file. The uninstaller says so.
11. **One Settings entry.** The update rewrites the same key: `DisplayVersion` becomes the new version and `DisplayName`, the uninstaller and the Start Menu shortcut are replaced at the same place. The entry count stays one.
12. **The application running.** Before changing anything the installer tests whether it can replace `openchuck-ui.exe`, `openchuck-cli.exe` and `openchuck-step-worker.exe` (a rename within the folder). If one is in use, an interactive install shows a plain message asking the user to close OpenChuckCAM, with Retry and Cancel; a silent install (`/S`) exits with a non-zero code and writes the reason to the installer's log, and changes nothing. It never ends a process.
13. **Same version and older version** (the owner's Q8, answer A, relayed 29 Nov 2026: this design as written). Same version: allowed, as a repair or a reinstall of another build of that version (a release candidate and its release have the same plain version, and a nightly has the workspace version too), and the installer says "Reinstalling". Older version: the installer refuses, saying that a newer OpenChuckCAM is installed and naming both versions, and how to remove the new one first; a silent install exits non-zero. The reason: an older build may not open what a newer one wrote, and the newer file list is not known to it.
14. **A failed or cancelled update leaves the old install working.** Nothing is changed until the in-use test (item 12) passes. The installer then moves the old files into `<install folder>\.update-backup`, writes the new ones, and on any failure puts the backup back; it deletes the backup when the update has succeeded. Cancelling before the copy changes nothing. This is not a transaction: a power cut or a killed installer part-way can leave a mixed folder, and running the installer again repairs it (the backup folder is then used or removed first). This is to be proved by a test (item 19).
15. **The version shown matches the About text.** The installer's title, the Settings entry and the file name show the workspace version, the same as the About box's first line; a release candidate's marker follows Q-RC-ABOUT.

Channels (the owner's requirement, relayed 29 Nov 2026: nightly installers exist, and a full release and a pre-release install side by side):

16. **Two channels, each its own install.**
    - **Release:** a release's installer. Name "OpenChuckCAM". Identity key `{BD1B9FE3-9CE0-4780-AF24-760FAD715CA8}`, settings under `HKCU\Software\OpenChuckCAM`, default folder `%LOCALAPPDATA%\Programs\OpenChuckCAM`, Start Menu shortcut "OpenChuckCAM".
    - **Pre-release:** the nightly installers and the release candidates' installers (the owner's Q10 A, relayed 29 Nov 2026: a candidate installs beside the full release as the Pre-release channel). Name "OpenChuckCAM Pre-release" (the owner's Q10 A, relayed 29 Nov 2026). Identity key `{145DA40E-DEF6-4D85-9CC6-CD48D6792E45}`, settings under `HKCU\Software\OpenChuckCAM-Prerelease`, default folder `%LOCALAPPDATA%\Programs\OpenChuckCAM Pre-release`, shortcut "OpenChuckCAM Pre-release", and a Settings entry of that name, so both appear in Settings, Apps. Each channel's two keys are fixed for ever.
    - An update replaces only the same channel's install. A candidate installed into the Pre-release channel leaves the release installed beside it. The programs have no file associations and register no handler today (none found in the source), so nothing clashes; if one is added later it belongs to the Release channel only.
    - The installer file name takes the archive's name, `<archive name>-x86_64-pc-windows-msvc-setup.exe` (`openchuckcam-<version>-...` for a release, `openchuckcam-nightly-<date>-<commit>-...` for a nightly, and, if decision 0717's candidate name is adopted, `openchuckcam-<version>-rc<N>-...`).
17. **Ordering inside a channel.** A nightly has the workspace version, so the version cannot order two of them. The installer records the build's commit time (`git log -1 --format=%ct`, as the archives' file times, so it is the same for the same commit, NFR-06) beside the plain version, and orders builds by version and then commit time.
    - Release channel: refuse an older version, allow the same version (decision item 13, Q8).
    - Pre-release channel: never refuse. It says which build it replaces and which it installs ("replacing nightly 28 Nov (abc1234) with release candidate 1"), and where the build it replaces is newer by that order, it says so and asks to continue (silent: continues). A pre-release is replaced by whatever the user chooses to install. Same commit: a repair.
    - The Settings entry's version reads the plain version for a release, and "<plain version> nightly <date> (<commit>)" or "<plain version> release candidate <N>" for the Pre-release channel.
18. **User data: separate per channel** (the owner's answer to Q9, relayed 29 Nov 2026). The Pre-release channel has its own settings, machine profiles, tool library and log folders (`%APPDATA%\OpenChuckCAM-Prerelease`, `%LOCALAPPDATA%\OpenChuckCAM-Prerelease\logs`). The application change, the per-location table and the first-run copy are decision 0732. The installer neither creates nor removes these folders, and an uninstall leaves them. Projects stay the user's files.
19. **`cargo xtask windows-installer check`** reads the packed file list and the generated script and fails on a missing program or notice, a version that is not the workspace version, or wording that implies the G-code is verified. On `windows-latest` an update test then runs, on two installers built from the same tree, the second with a higher fixture version, one added file and one file the first shipped and the second does not:
    - silent-install the first (`/S`, an install folder in a temporary place, and again once with no folder given, to read the remembered one);
    - plant a user file in the install folder and sentinel files for the logs and the tool library;
    - silent-install the second over it and assert: the programs and the new file are the second's, the file only the first shipped is gone, the planted user file is still there, the sentinel files are untouched, and `reg query` finds one uninstall entry with the new `DisplayVersion`;
    - run a silent install while a program is held open and assert a non-zero exit, a message in the log and the old files unchanged; run the second installer with a file made unreplaceable half way (a test hook) and assert the old install is back and starts (`openchuck-cli --version`);
    - install an older fixture over the newer one and assert the refusal; install the same version again and assert it is allowed;
    - install a Release and a Pre-release installer side by side (two folders, two entries, two shortcuts), update each in turn and assert the other is untouched; in the Pre-release channel install a nightly over a nightly with an older and a newer commit time and over a candidate, and assert the build named in the message and that none is refused;
    - silent-uninstall and assert the install folder and the registry entry are gone and the sentinel files and project files stay.
    A silent NSIS uninstaller copies itself and returns at once unless it is started with `_?=<folder>`; the test uses that to wait (to be verified on the runner).

20. **How it is built and what it does (as written, 29 Nov 2026).**
    - **Files:** the NSIS script `packaging/windows/openchuckcam.nsi` (every channel fact comes from `-D` defines); `xtask/src/windows_installer.rs` and its tests; the steps of `build-archives.yml` (Windows leg), `release.yml` (the archive check, the asset count, the release page text), `nightly-build.yml` and `ui-smoke.yml` (the file counts: 3 archives, the examples zip and the installer are 5 files).
    - **Commands:** `cargo xtask windows-installer build --stage <folder> --channel release|prerelease --version X.Y.Z --commit-time <s> --label <text> --out <file>` writes the file list (`installed-files.txt`, sorted, `\`), the licence page (the program's G-code notice first, NFR-12, then the licence) and runs `makensis` (from `PATH`, or `MAKENSIS`); `check` holds the stage (the nine files of the archive), the script and the installer to this record; `update-test` is the proof on a Windows runner and runs only on Windows and only where `CI` is set.
    - **NSIS:** installed from Chocolatey at the pinned version 3.10 in the Windows leg (a runner step; `build-archives.yml`); the script was compiled here with NSIS 3.09 on Linux for both channels with warnings as errors. The same inputs give the same installer byte for byte (NFR-06).
    - **Labels:** the Settings entry and the messages call a build "X.Y.Z" (a release), "nightly <date> (<commit>)", "release candidate <N>" or "dry run (X.Y.Z)"; a label may not hold `"`, `$`, `\` or `&`.
    - **Exit codes of a silent install (`/S`):** 0 done; 2 a program is in use (the reason is in `%TEMP%\<name>-setup.log`, nothing changed); 3 the Release channel refused an older version; 4 an update could not write a file and the old install was put back. The log is `OpenChuckCAM-setup.log` or `OpenChuckCAM-Prerelease-setup.log`.
    - **Install and update:** the registry (`HKCU\Software\OpenChuckCAM` or `...-Prerelease`) holds the folder, the version, the commit time and the label; it is written last, so it names only a complete install. An update moves the files the old list names to `<install folder>\.update-backup`, writes the new ones, then removes the backup; a failure deletes what it wrote and puts the backup back. The directory page is skipped when an install exists.
    - **Removal:** deletes the files the list names, their empty folders, the uninstaller, the shortcut and the two registry keys; shows (not when silent) that projects, settings, machine profiles, tool library and log were left. A file the user put in the install folder keeps the folder.
    - **The wording the installer shows** is held by `check` to the rule of NFR-12 (no "verified", "safe", "certified", "guarantee", "validated", "approved", "trusted"; "signed" only as "not signed").

## Alternatives considered

Options 1, 2, 3 and 5 above. MSI is the choice if group-policy deployment is wanted.

## Owner questions

Q7, answered A (relayed 29 Nov 2026): the guide says it explicitly, in a note on the install page about Windows SmartScreen for the unsigned installer and in a release-notes bullet that the installer is new and not signed; the checksum sentence was dropped (releases publish no checksum file).
Q8, answered A (relayed 29 Nov 2026): the Release channel refuses an older version and allows the same version as a repair; the Pre-release channel never refuses (item 17).
Q10, answered A (relayed 29 Nov 2026): the channel is "Pre-release", holding nightlies and release candidates.
Q-RC-ABOUT (decision 0717, answer A): the candidate's marker is in the program's About text; a candidate's installer is for the Pre-release channel and its label is "release candidate N".
Decided: Q8, the form (Q4), per user, nightly installers in a separate location (Q6) and separate data per channel (Q9), all relayed. The application change for separate data is decision 0732, which comes first.

## Cost (to be measured)

About 2 minutes added to the Windows leg of `build-archives.yml` for every build that makes an installer (the tool install and packaging), nightly and release alike; the update test (two fixture installers, about 2 more minutes) runs in the release workflow only; nothing on a pull request run if `ci.yml` does not call it (to check); about 2 minutes a nightly run, and no update test in the nightly. No new job. The estimate goes in the pull request.

## Consequences

`.github/workflows/build-archives.yml`, `release.yml`, a new `packaging/windows/` folder, `xtask`, `docs/releasing.md` (archives table, checklist), architecture section 12, OI-135, the user guide's install page and the release notes (*User guide and examples*).

## Verification

**The installer was never run.** There is no Windows machine in the session, and Wine, installed to run it, crashes in the container (a segmentation fault at start). What was done, on Linux, at the commits of the installer branch:

- **Compiled:** the script builds for both channels with `makensis` 3.09 and warnings as errors; the same inputs give the same installer bytes, also after a file's time is changed (`req_nfr_06_the_installer_builds_for_both_channels_and_the_same_inputs_give_the_same_bytes`).
- **Unit tests (xtask, 12):** the two GUIDs in the script, in the record and in the constants agree (`req_nfr_02_the_installer_keeps_its_permanent_identities`); per user, no machine-wide key, no network plugin or address (`..._is_per_user_and_makes_no_network_call`); the wording rule and the licence page (`req_nfr_12_the_installer_says_nothing_that_implies_the_gcode_is_checked`); the file list (`..._the_file_list_is_what_the_stage_holds`); the nine required files (`req_nfr_10_a_stage_must_hold_the_programs_and_every_notice`); versions, channels, labels (`req_nfr_07_a_label_with_a_special_character_is_refused`); `check` (`..._check_reports_a_missing_file_and_a_file_that_is_no_installer`); the `reg query` readers; and that the update test refuses off Windows. They were written with the code, not first; with the wording check, the sort of the file list, the per-user check and a permanent GUID each broken in turn, the tests failed (the raw output is not in the repository), and the code was restored.
- **The update test's code** (`update_test_run.rs`) compiles and passes clippy for `x86_64-pc-windows-msvc` (`cargo check` and `cargo clippy --target`), which is a type check, not a run.
- The YAML of the four workflows parses, `bash -n` accepts every `run` block, and the plan of counts (5 files) was read through the three workflows that count them.

**Never run, and the first run is the proof:** the Windows leg's installer step (Chocolatey's `nsis` 3.10, its path, `cargo xtask` on the runner), `check` on a real stage, the update test, and every behaviour of the script on Windows: that `/S` and `/D=` are read as written, the exit codes, `MessageBox /SD` defaults, `File /nonfatal` setting the error flag, a renamed file in use failing, `Abort` from a function setting the exit code, the rollback, the removal (the uninstaller copies itself and returns at once; the test waits for the folder to go), the Start menu entry and the Settings, Apps entry, and what SmartScreen shows (the screen names and buttons in the guide are from memory). The update test cannot catch what it does not look at: how the installer looks, and a person's own folders.

**What to watch on the first run** (a dry run of the Release workflow, or the next nightly build): in the Windows leg, the steps "Build the installer (Windows)" and, for a dry run, "Test installing, updating and removing"; the job summary's installer SHA-256; `dist/<name>-x86_64-pc-windows-msvc-setup.exe` among the artifacts (5 files in the run); the nightly pre-release holding 5 files; and for the owner, on a real Windows machine, the checklist item in `docs/releasing.md` (SmartScreen, install, update, remove). If NSIS 3.10 is not on Chocolatey the step fails at once with that message. The cost estimate (about 2 minutes for the installer step, 2 more for the update test in releases and dry runs) is not measured.

### After the merge (10 Dec 2026)

What has run since the installer merged (#1093, `main` `698b73f`, 4 Dec 2026), and what has not. The text above is the state at the merge and is kept as written.

- **The build and `check` run on `windows-latest`, and pass.** The Windows leg's step "Build the installer (Windows)" (Chocolatey's `nsis` 3.10, `cargo xtask windows-installer build`, then `check` on the real stage and installer) has passed in every nightly build since the merge: runs 47506062278 (5 Dec), 47633343801 (6 Dec), 47801169779 (7 Dec; that run failed on its macOS leg only, the Windows leg and this step passed), 48059013373 (8 Dec) and 48314938956 (9 Dec, `15d629e`, all green, with the Pre-release installer among its five files). #1199 (`4b491a2`) added the licence-notice listing of the installer to `check`.
- **The owner's hand check passed** (8 Dec 2026, on #697): the pre-release Windows installer, run by hand on a real Windows machine, installed and updated an existing install, and the program worked. This is the checklist item of `docs/releasing.md` for this release cycle; it is not to be repeated. What SmartScreen showed was not reported, so the guide's screen names stay as written.
- **The update test has not run.** "Test installing, updating and removing" runs only when the build is not a nightly, that is in the Release workflow (a release or a dry run), and no Release run has happened since the merge (the last was 26 Nov 2026). Its first run is the runner proof of item 19. **The owner's ruling (Q-063, 10 Dec 2026, relayed):** the hand check of install and update is enough to close #697 and OI-2289 now; the update test stays in the release workflow and runs at the next release or dry run, and a failure there is a new issue.
- **A test holds the workflow to this record** (written first, and seen to fail with the update test's condition changed): `req_nfr_02_every_windows_build_checks_its_installer_and_a_release_runs_the_update_test` reads `build-archives.yml` and `release.yml` and fails if the installer is not built and checked on every Windows build, if the update test does not run on every build that is not a nightly, if either step may fail quietly (`continue-on-error`), or if the release workflow passes a literal nightly kind; `req_nfr_02_a_workflow_step_is_read_from_its_name_to_the_next_step` tests its step reader. Run with `cargo test -p xtask workflow` on Linux, at the commit of this change.

### The first run of the update test (30 Dec 2026, issue #1348)

**Status of this follow-up:** Accepted by the project owner on 30 Dec 2026, relayed by the coordinator (decision 0049). It changes no decision above: it corrects the script to do what items 9, 14 and 20 say.

**What happened.** The update test ran for the first time in the Release run for `app-v0.94.0-rc1` (52789180600, commit `14fa914`) and failed on both attempts at its last step: the install folder was still there 90 seconds after the silent removal. The removal was not slow; it had ended with files left. Every earlier step (install, a program in use, the older version refused, update, repair, failed update, the two channels side by side) passed.

**The causes, all in `packaging/windows/openchuckcam.nsi`:**

1. **The removal stopped after the first file of the list.** NSIS has one error flag, and it stays set until something clears it. `FileRead` sets it at the end of the list, and the loop took a set flag for the end. After each file the loop also tried to remove the file's folder; for a file at the top that is the install folder, which is not empty, so `RMDir` failed and set the flag. The next read then looked like the end of the list. The programs stayed on the disk while the shortcut, the Settings entry and the uninstaller went. This happened on every removal, with or without an update before it.
2. **An update left the old version's empty folders.** It moved the old files away, but a folder that only the old version used stayed, the new list does not name it, and so the removal could not remove the install folder either.
3. **A failed update left the new version's empty folders,** with the same result.

**The correction.** Each loop over a list clears the flag before it reads. `RemoveEmptyFolders` removes the empty folders above a file, innermost first, and stops at the install folder; it never removes a folder that holds anything. The removal, the end of an update (for the old list) and the undoing of a failed update (for the new list) use it, and putting the old files back makes their folders again first.

```mermaid
flowchart TD
    A[Clear the error flag] --> B[Read the next line of the list]
    B -->|error flag set: end of the list| E[Remove the list, the uninstaller and the install folder if it is empty]
    B -->|a file| C[Delete the file]
    C --> D[Remove the empty folders above it, up to the install folder]
    D -->|a folder that is not empty stays, and sets the flag| A
```

**The tests.**

- `req_nfr_02_every_loop_over_a_list_of_files_clears_the_error_flag_before_it_reads` holds the script to the rule. It fails on the script of `14fa914`.
- The update test compares folders as well as files, its fixtures ship nested folders (one that an update drops, one that every version of the story has, so a failed update empties it and must make it again, and one that only the failed update has), it removes an install that holds a file of the user's and asserts that this file is all that is left, and a removal that does not finish names what is still there.

**What was run.**

- On Linux, under Wine 9.0 with NSIS 3.09 (the script built with the 64-bit stub, for this check only): install, update, failed update and removal. With the script of `14fa914` a removal left every file but the first, and the empty folders of causes 2 and 3; with the corrected one the folder was gone each time. Wine crashes at start in the container's own environment and runs when it is started with a clean one (`env -i`), which corrects the note above that it cannot run there.
- On Linux, the whole update test under Wine (`xtask` built for `x86_64-pc-windows-gnu`, `makensis` run on the Linux side): it passes with the corrected script; it fails at the failed update when the line of `RestoreOld` that makes a folder again is taken out (the old file is lost), and it fails with the script of `14fa914`.
- On `windows-latest` (image `windows-2025-vs2026`, NSIS 3.10): a dry run of the Release workflow on the corrected branch (run 52839217146, commit `f62975c`, 30 Dec 2026) passed whole. The step "Test installing, updating and removing" ended with "the update test passed" in 3 seconds, so the 90 seconds the test waits did not need to grow. The installer script has not changed since `f62975c`; the file that the failed update shares with the old version was added to the test's fixtures after that run, and had run under Wine but not on Windows when this was written.

**Known and left as it is:** after a failed update the old install has the new version's `uninstall.exe`, because the script writes it before it looks for errors. It reads the old list, which is put back, so it removes the old install correctly.

**Not covered:** an install removed with an earlier nightly build's uninstaller keeps its files in the install folder; nothing cleans them up, and the release notes say how to.
