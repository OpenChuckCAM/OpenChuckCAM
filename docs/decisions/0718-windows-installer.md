# 0718: A Windows installer beside the zip (issue #697, OI-135; lane RELEASE-TOOLING)

- **Status:** Draft, Proposed by lane RELEASE-TOOLING on 29 Nov 2026. Nothing is built; the form (question 4) and the other owner questions are unanswered. Only the project owner accepts this record (decision 0049).
- **Date:** 29 Nov 2026.
- **Issue:** #697, narrowed by the owner to the Windows installer only (Intel macOS and Linux arm64 moved to 2027.1 under #1019). Signing is #696 and is not in scope.
- **Requirements:** NFR-02 (runs on Windows), NFR-10 (licences and notices ship), NFR-12 (no wording implies the G-code is verified), NFR-06 (the same commit gives the same files).
- **Amends:** [decision 0541](0541-macos-app-bundle-linux-glibc-floor-and-release-tags.md) and [decision 0031](0031-slice-20-packaging-and-trial-documents.md) items 4 to 6 (no Windows installer for the first release), and architecture section 12, which says there is none (a document edit if accepted).
- **Open items:** OI-135 (narrowed), OI-2289 (the installer's CI check).

Numbering: decision 0718 and OI-2289, allocated by the coordinator on 29 Nov 2026. No project schema number.

## Context

NFR-02 asks that the application runs on Windows; it does not ask for an installer, and the zip runs unpacked. #697 asks for one. Without a certificate (#696) an installer is unsigned: Windows shows SmartScreen for it as it does for the zip.

The application writes its logs to `%LOCALAPPDATA%\OpenChuckCAM\logs` and its tool library under `%APPDATA%` (`apps/openchuck-ui/src/logging.rs`, `crates/openchuck-app/src/library.rs`), outside the program folder.

## Options (the form: owner question 4)

| Option | What the user sees | Cost and risk |
| --- | --- | --- |
| 1. The zip alone | Unpack and run | Does not answer #697 |
| 2. The zip with an unsigned `install.ps1` that makes shortcuts | A script to allow | The default PowerShell policy blocks it; no entry in Settings, Apps |
| 3. A WiX MSI | A wizard; Program Files; Start Menu; uninstall in Settings, Apps | Needs an administrator prompt per machine; the WiX 4 tool must be installed on the runner (to check); a fixed upgrade code for ever |
| 4. An NSIS `setup.exe` (proposed) | A wizard; a per-user folder, no administrator; Start Menu shortcut; uninstaller and a Settings entry | `makensis` on `windows-latest` is not checked; its script language is its own; no group-policy deployment |
| 5. MSIX | A store-style install | Windows refuses an unsigned package, so it cannot ship while signing is out of scope |

## Decision (proposed)

1. **Option 4**, an NSIS installer beside the zip, not instead of it. Questions 4 and 5 (the form, per-user or per-machine) are the owner's.
2. **Per-user.** It installs to `%LOCALAPPDATA%\Programs\OpenChuckCAM`, with no administrator prompt, adds a Start Menu shortcut, and registers an uninstaller under the user's Settings, Apps.
3. **What it holds:** the files of the Windows archive (`openchuck-ui.exe`, `openchuck-cli.exe`, `openchuck-step-worker.exe`, `README.txt`, the licences and notices, `TOOL-DATA-CREDITS.txt`). The licence page shows `LICENSE.txt` and the OpenCASCADE notice. The installer's own text says nothing about the G-code being checked, and carries the notice that generated G-code must be verified by the user before it is run on a machine (NFR-12).
4. **Uninstall** removes the program folder, the shortcut and the Settings entry. The user's projects, logs, settings and tool library are left, and the uninstaller says so. It does not touch `PATH` (the installer does not add the folder to it; the command line is run from the folder).
5. **Version:** the installer's product version is the workspace version, read at build time, so the same commit gives the same installer (NFR-06). The installer's file time and the files' times are the commit time (as the zip).
6. **The build** is a step of the Windows leg of `build-archives.yml`, after the zip is packed, with the installer tool pinned by version. Whether the nightly pre-release carries it is question 6.
7. **The check** is `cargo xtask windows-installer check` (OI-2289): it reads the packed file list and the generated script and fails on a missing program or notice, a version that is not the workspace version, or wording that implies the G-code is verified. A silent install and uninstall into a temporary folder on `windows-latest` then proves that the programs start (`openchuck-cli --version`) and that uninstall removes what install added and nothing else.
8. **The release** carries five files (three archives, the examples zip and the installer); the asset count in `release.yml` and the archives checks change with it.
9. **First-run steps:** the README, the release notes and the install page of the guide describe the installer's SmartScreen dialog with the zip's steps (question 7). Nothing says the installer is signed.

## Alternatives considered

Options 1, 2, 3 and 5 above. MSI is the choice if group-policy deployment is wanted.

## Owner questions

4. The form: NSIS (proposed), a WiX MSI, or the zip alone.
5. Per-user (proposed) or per-machine.
6. The installer in the nightly pre-release, or only in releases.
7. The wording of the installer's first-run steps, with signing out of scope.

## Cost (to be measured)

About 3 minutes added to the Windows leg of `build-archives.yml` (tool install and packaging 1 to 2, the silent install and uninstall check 1); nothing on a pull request run if `ci.yml` does not call it (to check); about 3 minutes a nightly run if the nightly carries it. No new job. The estimate goes in the pull request.

## Consequences

`.github/workflows/build-archives.yml`, `release.yml`, a new `packaging/windows/` folder, `xtask`, `docs/releasing.md` (archives table, checklist), architecture section 12, OI-135, the user guide's install page and the release notes (*User guide and examples*).

## Verification

Not run. Nothing in this record is built or checked on a runner: the tool on `windows-latest`, the silent install and the Settings entry are to be verified.
