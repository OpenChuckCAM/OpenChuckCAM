# 0732: The pre-release channel keeps its own settings, library and logs (lane RELEASE-TOOLING; with decision 0718)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane RELEASE-TOOLING on 29 Nov 2026 (built and tested locally, see *Verification*). It recorded the owner's answer to Q9 (the pre-release channel has its own settings and library folders, to avoid clashes with the release; relayed by the coordinator, 29 Nov 2026). The owner chose the channel's name and its members (Q10, answer A: the channel is "Pre-release", holding nightlies and release candidates; relayed 29 Nov 2026), so the folder names are fixed. The owner chose the first-run copy (Q11, answer A: machines and tool library only, never `settings.toml`; relayed 29 Nov 2026), so item 6 was decided and built with the rest (tests first).
- **Date:** 29 Nov 2026.
- **Lane:** RELEASE-TOOLING (milestone 2026.2), PR 1 of 3 (separate data), branch `claude/lane-release-tooling-channel-data`.
- **Requirements:** SET-01 and TL-01 (the default machine and tool library folders), PRJ-08 (recovery), NFR-16 (the build information), NFR-18 (the diagnostic log), NFR-12 (the notice acknowledgement), NFR-09 (no network).
- **Amends:** [decision 0151](0151-build-traceability.md) (only the front ends use the build information; they now also say the channel), [decision 0029](0029-slice-8-viewport-and-shell.md) item 15 (the default library folders), and [decision 0718](0718-windows-installer.md) item 18 (shared data, replaced by this record).
- **Numbers:** decision 0732, allocated by the coordinator on 29 Nov 2026. No open item was needed: the first-run copy is built, not deferred.
- **Open items:** none added.

## Context

The application reads and writes per-user files in a folder named by one constant, `APP_FOLDER` (`"OpenChuckCAM"`, `crates/openchuck-app/src/library.rs`), and a log folder with the same name in `apps/openchuck-ui/src/logging.rs`. A release and a nightly or a release candidate installed side by side (decision 0718, items 16 to 18) would use the same files. The owner asked for separate folders.

## The per-user locations today, and for the pre-release channel

Windows paths are shown; Linux and macOS follow the same rule (`config_folder_from`, `user_folder`). The pre-release folder name is `OpenChuckCAM-Prerelease` (the owner's Q10 A; once released it is never changed).

| What | Where today | Pre-release channel | Notes |
| --- | --- | --- | --- |
| `settings.toml`: interface, window, recent projects, Simulate choices, the export notice acknowledgements | `%APPDATA%\OpenChuckCAM\settings.toml` (`settings.rs`, `acknowledgement.rs` share the file) | `%APPDATA%\OpenChuckCAM-Prerelease\settings.toml` | separate |
| Machine profiles | `%APPDATA%\OpenChuckCAM\machines` | `%APPDATA%\OpenChuckCAM-Prerelease\machines` | separate |
| Tool library | `%APPDATA%\OpenChuckCAM\tools` | `%APPDATA%\OpenChuckCAM-Prerelease\tools` | separate; its default tools install on first use (TL-12) |
| Log | `%LOCALAPPDATA%\OpenChuckCAM\logs\openchuckcam.log` (`OPENCHUCK_LOG_DIR` overrides; then beside the program; then a private temp folder) | `%LOCALAPPDATA%\OpenChuckCAM-Prerelease\logs` | separate; on macOS `~/Library/Logs/OpenChuckCAM-Prerelease`, on Linux `$XDG_STATE_HOME/openchuckcam-prerelease` |
| Recovery checkpoints | `.openchuck-recovery` inside each project folder | unchanged | shared: part of the project |
| Result cache | `cache` inside each project folder (`openchuck-project/src/cache.rs`) | unchanged | shared: part of the project; its key holds the build version |
| Projects, exported G-code, example projects | where the user puts them | unchanged | shared: the user's files |
| Window state of the graphics toolkit | not kept: the application does not use eframe's persistence | none | nothing to separate |
| The command line | no default library folder: `--library <folder>` is explicit on each command | none | nothing to separate |

Found no other per-user location in the source (a search of `crates` and `apps` for the configuration, state, cache and recent-file folders, 29 Nov 2026); a crash or bug-report file is not written to a folder of its own today.

## Decision

1. **The channel is a build-time fact.** `build-archives.yml` sets `OPENCHUCK_RELEASE_CHANNEL` (`release` for a release, `prerelease` for a nightly and a release candidate: the owner's Q10 A) for the two cargo builds of the front ends; `openchuck-buildinfo`'s build script reads it, with `cargo:rerun-if-env-changed`, and `BuildInfo` gains a `channel` the About window and `--version` show, with the commit (decision 0717's release candidate text uses the same mechanism). Unset, the channel is `release`.
2. **The front ends pass the folder name into the application.** `openchuck-app` may not use the build information (decision 0151, the `xtask` dependency table). `openchuck-app::library` gets `set_app_folder(name)` (set once, at the start of `openchuck-ui`; a second call is ignored, and the name must be one safe folder name) and `app_folder()` replacing the constant `APP_FOLDER`; `default_folders`, `SettingsFile::default_location` and `Acknowledgements::default_location` use it. `openchuck-ui`'s log folder takes the same name. No `xtask` dependency edit is needed: the front ends already use both crates. The folder names are `OpenChuckCAM` and `OpenChuckCAM-Prerelease`.
3. **All platforms.** The pre-release folders apply on Linux, macOS and Windows: a nightly on any platform and a release have the same clash.
4. **A developer or local build** (no variable) uses the Release folders: nothing changes for developers, and the tests, which read no real folder, are unaffected.
5. **A portable (zip) nightly** is the same binary as the nightly installer's, so it uses the same pre-release folders; a release zip uses the Release folders. The folder follows the build, not how it was installed.
6. **First run of the pre-release channel (the owner's Q11, answer A, relayed 29 Nov 2026).** It starts with an empty tool library (the default tools install, TL-12), no machine profiles and default settings. When its machine and tool folders hold no file and the Release folders hold some, and the pre-release folder holds no answer yet, the program asks once, in a plain prompt, never automatically: "Copy your machine profiles and tool library from OpenChuckCAM?" with **Copy** and **Start empty**. The answer is kept in the pre-release folder (`first-run-copy.toml`), so it is not asked again. **Copy** copies the files of `machines` and `tools` (the tool sets too), unchanged and byte for byte, never `settings.toml` (the export notice acknowledgements, the window and the recent projects start fresh), never over a file that exists, never through a symbolic link, and writes nothing to the Release folders. Files from a newer schema than this build reads are copied unchanged and refused when read, by number, as today (decision 0703, issue #864); the prompt then says how many files were copied and how many this build cannot read. The wording is shown to the owner with the other user-visible text before release.
7. **The command line** has no default library or settings folder, so nothing follows a channel except the build text (`openchuck-cli --version` shows the channel). The folder of a data file is the `--library` flag; the guide's examples that name `~/.config/OpenChuckCAM/...` stay right for the Release channel and the pre-release guide text names the other folder. No new flag or environment variable. `OPENCHUCK_LOG_DIR` still overrides the log folder for either channel.

## Tests

- Unit tests for each path function with a given channel name and environment: the settings file, the machine and tool folders, the log folder, on the three platforms, with no real user folder read or written (`req_set_01_...`, `req_tl_01_...`, `req_nfr_18_...`).
- A test that two channel names give disjoint folders and that no name is empty, has a separator or is `..`.
- A `openchuck-buildinfo` test of the text with each channel and with none, and a CLI test that `--version` shows the channel.
- A test that the first-run offer copies files and not `settings.toml`, never writes the Release folders, and reports an unreadable file (item 6).

## Consequences

- **Code:** `openchuck-buildinfo` (build script, text), `openchuck-app` (library, settings, acknowledgement path functions), `openchuck-ui` (start-up, log folder, the offer and its window), `openchuck-cli` (nothing but the version text), `build-archives.yml` and `release.yml` and the nightly caller (the variable). Only application crates and workspace tooling change: no library crate (`openchuck-types`, `-path`, `-post`, `-gcode`), so no `CHANGELOG.md` entry of a crate and no `cargo-semver-checks` effect; a heavy CI run, as any shipped-code change.
- **Documents:** the guide's install, settings, machine-profile and tool-library pages name the pre-release folders; the About window text; decision 0718 item 18; the release notes bullet under *UI and workflow*.
- **Order:** this is its own pull request, separate from #777 and #697. The build-time channel shares its plumbing with decision 0717's "release candidate" text (the optional Q-RC-ABOUT), so they should ship together or this first; the installer pull request (#697) comes after this one, because the installer's Pre-release channel relies on the pre-release folders being separate.

## Owner questions

- Q11, answered A (relayed 29 Nov 2026): the offer copies machines and tools only.
- Q10, answered A (relayed 29 Nov 2026): the channel is "Pre-release"; its folders are `OpenChuckCAM-Prerelease`; the Settings entry is "OpenChuckCAM Pre-release"; a candidate installs beside the full release as the Pre-release channel.


## Verification

Built and tested on Linux in the session, at the commits of the branch `claude/lane-release-tooling-channel-data`; nothing was run on Windows or macOS, and no nightly build was made with the channel set.

- **Tests (all pass):** `openchuck-buildinfo` 14 (the channel names and folders, the variable parsing, the candidate text of decision 0717), the `openchuck-app` library tests (333 at the full run, 335 after the tests added for the coverage check) and its integration library tests (23) (the folder-name rules, set once, disjoint per-channel folders on the three platforms, the release default, the settings files in the application folder, the first-run copy: due or not, not asked again, machines and tools copied and not `settings.toml`, the release's folders never written, no overwrite, no link followed, unreadable files reported, a failed copy keeps the question), `openchuck-ui` 849 (the log folder per platform and channel, the first-run dialog: asks, Copy, Start empty, failure, nothing to ask), `openchuck-cli` (the `--version` channel line). `cargo clippy --workspace --all-targets` and `cargo fmt` are clean; `cargo xtask deps`, `licences`, `records` and `trace` (106 of 106 P1 requirements have tests) pass on the branch's own base.
- **Written with the code, not first.** With each core rule broken in turn the tests failed, and the code was restored: both channels using one folder name (the build information test), the folder function ignoring the channel name (the integration test), `settings.toml` copied too and the answer written into the release's folder (the first-run copy test).
- **Coverage** (`cargo llvm-cov`, the crates' own new tests): `openchuck-buildinfo` 97.6% (every new line covered), `first_run_copy.rs` 99.2% (uncovered: two defensive error returns), the new `library.rs` lines covered; in `openchuck-ui` the lines not reached by these tests are `Shell::new`'s call that reads the environment, `choose_channel_folders` in `main.rs` (runs only in `main`) and the environment-reading log folder default.
- **By hand:** a misspelt `OPENCHUCK_RELEASE_CHANNEL` stops the build with its message.
- **Answer to CodeRabbit on #1041 (commit 6e9fe4e1; the owner's rule held this edit out of that push).** The default tools (TL-12) are not installed into the pre-release's own library while the first-run question is pending (`first_run_copy::start_up_tools`, called by `run_app`); they install after the answer (Start empty, or a successful Copy), so they cannot make the library non-empty and hide the question. A failed copy installs nothing and takes back the files it wrote, so the question comes again; an unreadable source folder is an error; a symbolic-link destination folder is refused. Tests, written first and failing before the fix: `req_set_01_req_tl_12_the_default_tools_wait_for_the_first_run_answer`, `req_set_01_req_nfr_07_a_failed_copy_leaves_the_pre_release_as_it_was`, `req_set_01_req_nfr_07_an_unreadable_source_folder_is_an_error`, `req_set_01_a_copy_does_not_write_through_a_link_in_the_pre_release` (`openchuck-app`) and the changed `req_set_01_start_empty_copies_nothing_and_is_not_asked_again` (`openchuck-ui`). Run: `openchuck-app` library 345, integration 683, `openchuck-ui` 851 (1 ignored). Not verified: the start-up order in a real launch. Ticket #1074 holds two minor findings (log fallback folders by channel; test expectations that read the variable).
- **Not verified:** the Windows and macOS path rules on those systems (they are tested as pure functions with the platforms named), a real nightly build with `OPENCHUCK_RELEASE_CHANNEL=prerelease` in CI, the dialog on a real display, and that two builds never overwrite each other's settings choices (`settings.toml` is written by table, and the two channels no longer share it). The table of locations comes from reading the source.
