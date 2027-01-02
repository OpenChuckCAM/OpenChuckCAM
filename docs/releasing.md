# Releasing

Two kinds of release, each started by a tag: the library family on crates.io (`lib-v<version>`) and the application (`app-v<version>`), whose release also publishes that version's user guide. The release workflow is `.github/workflows/release.yml` ([decision 0091](decisions/0091-release-workflow-and-gate.md)).

- [The library family on crates.io](#the-library-family-on-cratesio)
- [Each application release](#each-application-release)
- [Release candidates](#release-candidates)
- [What the application archives hold](#what-the-application-archives-hold)
- [Protect the release tags](#protect-the-release-tags)
- [One-time setup for the documentation site](#one-time-setup-for-the-documentation-site)
- [Merge queue](#merge-queue)

## The library family on crates.io

What the project owner does to publish `openchuck-types`, `openchuck-gcode`, `openchuck-path` and `openchuck-post` to crates.io ([decision 0138](decisions/0138-library-family-publish-step.md), OI-303). The release workflow (`.github/workflows/release.yml`, [decision 0091](decisions/0091-release-workflow-and-gate.md)) does the publishing, and only when the owner asks for it. A tag push alone never publishes a crate.

Publishing cannot be undone. A published version can be yanked (new projects stop resolving it), but it cannot be deleted or replaced, and its source stays downloadable.

### What is published, and what is not

- **Published:** the library family only, the four crates above, all at the workspace version (lockstep, decision 0031 item 2). Each package holds `src/`, `README.md` and `CHANGELOG.md`, plus `examples/` (`openchuck-types`, `openchuck-path`) and `posts/` (`openchuck-post`: the built-in posts, [decision 0103](decisions/0103-built-in-posts-live-in-the-post-crate.md)). The tests stay out: they read the repository's `testdata/` and the test-only `openchuck-testkit`.
- **Never published:** `openchuck-testkit`, `openchuck-buildinfo`, `openchuck-cli`, `openchuck-ui`, `xtask` and `openchuck-benches` say `publish = false`. The library family does not depend on any of them, nor on the application crates: `cargo xtask deps` and `cargo xtask publish` check this on every pull request. The other application crates (`openchuck-geom`, `-import`, `-sim`, `-project`, `-app`, `-viewport`) are not published by the workflow either.
- **Names:** the owner reserved the four library names on 11 Oct 2026 with `0.0.0` placeholder versions (and `openchuck-geom`, `openchuck-import`, `openchuck` and `openchuckcam` the same day). The first real publish becomes each crate's latest version; the placeholder stays in the version list.

### Once: set up the credential

1. Sign in to [crates.io](https://crates.io) with the GitHub account that owns the crates (`paulhampson`).
2. **Account Settings, API Tokens, New Token.** Name it for this repository (for example `OpenChuckCAM release workflow`), give it an expiry, tick the scope **publish-update** only, and restrict it to the crate pattern `openchuck-*`. Copy the token: crates.io shows it once.
3. In the GitHub repository: **Settings, Environments, `crates-io`, Environment secrets, Add secret**, named `CARGO_REGISTRY_TOKEN`, holding the token, so only the publish job can read it. (A repository secret of the same name also works.)
4. **Settings, Environments, `crates-io`** (create it, or the first run creates it):
   - Tick **Required reviewers** and add yourself. The publish job then waits for your approval before it runs (the owner's decision, 20 Oct 2026). Leave **Prevent self-review** off: as the only maintainer you start the run and approve it, which that setting would forbid.
   - Consider turning off **Allow administrators to bypass configured protection rules**, so the approval is asked for every time, of the owner too.
   - Under **Deployment branches and tags**, choose **Selected branches and tags**, click **Add deployment branch or tag rule**, choose the type **Tag**, and enter `lib-v*`. Add no branch rule. Only a run on a library release tag can then use the token (the same pattern as `docs-release`, step 3 of the documentation setup below).

   The menu names were checked against this document's other steps, not clicked through (lane PACKAGING, 7 Nov 2026).

Renew the token before it expires and replace the secret. Revoke it on crates.io if it may have leaked.

### Each library release

1. On `main`, with the release work merged: the workspace version in `Cargo.toml` is the version to publish, and each crate's `CHANGELOG.md` has its entry. (`cargo-release` may bump and tag locally, without publishing.) After a version bump, run `cargo xtask fuzz-lock` so the fuzz workspace's lock file holds the new version of the project crates and the product's dependency versions (issue #876; `cargo xtask records` fails until it does).
2. Push the tag `lib-v<version>`, for example `lib-v0.11.0`. The tag's version must be the workspace version, or the release gate fails. The tag push runs the gate and the publish dry run; it publishes nothing.
3. **Actions, Release, Run workflow:** choose the tag `lib-v<version>` (not a branch), **untick** `dry_run`, **tick** `publish_crates`. A run on a branch, with `dry_run` ticked or on an `app-v` tag, stops before the gate and publishes nothing.
4. The run passes the release gate and the publish dry run, waits for your approval if `crates-io` has a reviewer, and then publishes `openchuck-types`, `openchuck-gcode`, `openchuck-path` and `openchuck-post` in that order (the last three depend on `openchuck-types` and nothing else in the family). Cargo waits for each crate to reach the index before the next.
5. If the run stops part way (a network failure, an expired token), fix the cause and run it again the same way: a crate already on crates.io at that version is skipped.
6. Check the crates' pages on crates.io and their documentation on docs.rs.

Generated G-code is the user's to verify before running it on a machine (NFR-12). Publishing a crate does not change that, and nothing in a crate's page or README may say otherwise.

## Each application release

**The release notes come first.** The section for the new version on `user-docs/src/release-notes.md` (a `## <version>` heading, newest first, above *Development version*) is written in a pull request to `main` and merged before the tag is pushed. A lane drafts the release notes for each application release by default (the owner's choice, 1 Nov 2026), from the *Development version* section of the same page, the crate changelogs, the merged pull requests and the closed issues since the previous release.

**The changelog since the last release** ([decision 0678](decisions/0678-a-changelog-since-the-last-release.md)). Between releases, the *Development version* section of `user-docs/src/release-notes.md` lists every change users could notice since the last release, one bullet each: each pull request that changes what users see adds or changes a bullet (and a library-family crate its `CHANGELOG.md` entry), or says `No user-visible change: <reason>` in its description, which the Fast checks step `Changelog since the last release` checks (`cargo xtask changelog check-pr`). The notes of the rolling `nightly` pre-release are made from that section at the built commit (`cargo xtask changelog nightly-notes`), and the latest guide shows it. **The bullets are grouped in sections** ([decision 0704](decisions/0704-development-version-in-sections.md)), `### ` headings in this order: *UI and workflow* (windows, the start page, the keyboard, dialogs, the view, the project panel, Results and message wording, projects and recovery); *Models, setups and workholding* (import, stock, held regions, tabs, machine profiles); *Tools and tool libraries*; *Operations and strategies* (each operation's settings, notes, warnings, Geometry section and labels in the view); *Simulation*; *G-code generation and posts* (Post and export, the posts, post templates, the checks on the written program); *Command line*; *User guide and examples* (the guide, the example projects, the downloads and the nightly page). One bullet goes in one section, at its end: the section where users meet the change. A new setting of one operation goes in *Operations and strategies* although it shows in a panel; a change to every dialog or all messages goes in *UI and workflow*; a warning the simulation raises goes in *Simulation*; a change to the command line alone goes in *Command line*, and one seen in the window too goes in the window's section; a bullet that covers two unrelated changes is split. A heading is there only while its section has bullets: the first bullet of a section adds it, in that order. A bug fix's bold lead starts `Fixed:`. The source stays plain Markdown, in merge order: the guide's build (`user-docs/tools/build.py`) and the nightly notes show each section folded, closed, with the number of its bullets in its title, and its fixes after its other bullets. The pull request check fails a new bullet outside the eight sections, and a heading that is unknown, repeated, out of order or empty. The release-notes pull request starts with `cargo xtask changelog start-release <version>`, which moves the sections whole, headings and bullets in order, into a new draft `## <version>` section above the previous release, each section's fixes last, and leaves *Development version* with its introduction, comments and notice only; the writer edits them (in each section the fixes may go last), adds the rest of the section below, and deletes the draft comment. The release refuses a version whose section is still the draft or whose *Development version* still has bullets (`cargo xtask changelog check-release`, a step of the release gate job; a dry run reports it and goes on), so after each release the section again means "since the last release". The same step checks the user guide ([issue #441](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/441)): a pull request that changes the program, a post or an example must change a page of `user-docs/src/` or carry a line `User guide: <updated, or why not>` in its description (`No user-visible change: <reason>` also satisfies it). Release helpers like these are `cargo xtask` commands; Python is kept for the user-guide site tools only (the tooling rule in `AGENTS.md`). The draft is in plain language for users, grouped by what changed, names breaking changes and new settings, and never implies that generated G-code is verified (NFR-12). The owner reviews and edits the draft before the release is published; there is no placeholder section, because the check below exists to stop a release whose notes were never written. A dry run before that pull request merges reports the section as missing, which is expected.

Before pushing the tag `app-v<version>`, the project owner ticks these items and records them in the release's verification report (verification plan section 9, Records). The release workflow checks the items marked *(checked)* and refuses to publish if they fail ([decision 0400](decisions/0400-user-documentation-site.md), section R).

- [ ] The tag ruleset protecting `lib-v*` and `app-v*` and the `crates-io` environment's restrictions are still **Active** (set up by the owner on 7 Nov 2026; [Protect the release tags](#protect-the-release-tags), OI-305). *(reported: the run's plan job warns when it cannot see one, or when the run was started by someone who is not a named maintainer, see [Protect the release tags](#protect-the-release-tags); it never fails the run)*
- [ ] The unsigned first run works as the README says, on a downloaded copy of the dry run's archives (decision 0541, OI-2107): on a Mac, open `OpenChuckCAM.app` from the macOS archive as downloaded and follow the README's steps (the "Not Opened" dialog, then **Open Anyway**, or the `xattr` command); on Windows, start `openchuck-ui.exe` from the zip as downloaded and check the SmartScreen steps. Record what macOS and Windows showed in the verification report.
- [ ] The Makera Z1 air cut has been run, or the release notes say which Z1 values are unconfirmed ([decision 0106](decisions/0106-air-cut-is-a-manual-release-step.md)). For 0.55.1, the owner carried the 0.55.0 air cut over (26 Nov 2026, relayed): the `first_cut` reference job's G-code is byte-identical to 0.55.0's with both posts, and every other changed golden program changes only F words, none higher; the comparison is in [decision 0692](decisions/0692-a-move-timed-for-the-shift-from-writing-a.md), *Verification*.
- [ ] The example and reference projects are current ([decision 0758](decisions/0758-example-projects-are-migrated-at-each-release.md), issue #842): `cargo xtask examples-resave` changes nothing in `testdata/examples/` and `testdata/projects/` (every project at the current schema, with the built-in Z1 and the library's tool snapshots), and the tests that read each example, their golden programs and the user guide's screens that show an example are unchanged, or the change is listed in the pull request, accepted by the owner where a golden program changed, and the screens re-captured or marked reviewed (`reviewed_at` in the folder's `CAPTURED.toml`). A change to the schema, the built-in machine or a default tool runs the command in its own pull request, so this is normally a confirmation. A project that must stay older on purpose is listed with its reason in `testdata/migration-exceptions.toml`. *(checked on every pull request: `cargo xtask testdata` and the `example_machines` tests; the release does not rerun them)*
- [ ] The tutorial screenshots match this release: re-captured with `user-docs/tools/capture.py` at the release commit, or checked against the release build and marked reviewed in `user-docs/src/tutorial/images/CAPTURED.toml`. *(checked: the capture or review commit is not older than the last change to the screens)*
- [ ] Every setting, operation, strategy, machine-profile field and command-line command added or changed since the previous release is described in the reference pages of the user guide.
- [ ] The release-notes page (`user-docs/src/release-notes.md`) has a section for this version: what changed, the known limitations, the unconfirmed Z1 values and the notice that generated G-code must be verified before it is run on a machine. *(checked: a section headed with the version exists, it is not the draft that `cargo xtask changelog start-release` made, and the *Development version* section has no bullets left)*
- [ ] The release notes' *Known issues* summarise every open issue labelled `bug` that the release does not fix, reviewed against the issue tracker at release time (including those found while testing the release candidate): each in plain words, with its issue number and a workaround where there is one, and the most serious first. Issues that concern only the project's own tests, build and documentation are covered by one sentence that links to the list.
- [ ] The safety pages of the user guide still agree with `docs/z1-air-cut-procedure.md` and `docs/z1-safe-practice-checklist.md`.
- [ ] The user guide builds with no broken link or anchor, valid HTML and no request to another site. *(checked)*
- [ ] The footer of every page of the guide names this version and tag. *(checked)*
- [ ] The Windows installer works as the guide says, on a real Windows machine ([decision 0718](decisions/0718-windows-installer.md), OI-2289; the update test of the workflow proves it on a runner, not on a person's computer): run the dry run's or the candidate's `...-setup.exe` as downloaded and write down what SmartScreen showed; install it; start the program; run the next version's installer over it and check that the program, its folder, its Start menu entry and its one Settings, Apps entry are the new version's and that your projects, settings and tool library are untouched; remove it from Settings, Apps. Record the result in the verification report.
- [ ] The OpenCASCADE notice and source offer are in each archive ([decision 0003](decisions/0003-step-kernel-route.md), NFR-10, OI-29). *(checked: each archive holds `openchuck-step-worker`, `OPENCASCADE-NOTICE.txt`, `LICENSE_LGPL_21.txt` and `OCCT_LGPL_EXCEPTION.txt`, and the notice names `occt-sys` and the OCCT version in `Cargo.lock`)* In the first release run (OI-304), also check by hand, on the dry run's archives for the three platforms: open `OPENCASCADE-NOTICE.txt` and read it through; confirm that the OCCT version matches `occt-sys` in `Cargo.lock`, that the crates.io address and the build command in the source offer still work, and that the "Source:" line of the archive's `README.txt` names the release commit; confirm that `openchuck-step-worker` sits beside `openchuck-ui` and that a STEP file imports. The notice says what a user can do (rebuild the worker against their own OpenCASCADE and replace the file); it gives no legal conclusion, and the legal review of its wording is the owner's item OI-23. Record the result in the verification report. When the version of `occt-sys` changes, update the version in `LICENSES/OpenCASCADE-NOTICE.txt` and the path in `build-archives.yml`.

Then push the tag. The run builds the archives and the user guide, checks both, publishes the release, and then adds the guide to the `docs-releases` branch as `v<version>/` (job `publish-docs`), which redeploys the site with the new version in its version list. A release's copy sends its reader to that release's own page, never to the nightly build: the guide's source marks text for the latest copy (`<!--latest-only-->`) or a release's copy (`<!--release-only-->`) and `build.py` fills `@@DOWNLOAD_URL@@` and `@@RELEASE_VERSION@@`, and `check.py --release` fails if a release's copy links the nightly pre-release, or its install page calls the program a development build or lacks the link to `releases/tag/app-v<version>`; the latest copy must link the nightly pre-release and `releases/latest` (decision 0715, issue #1004). A pull request builds a throwaway copy for `0.0.0` and runs the download-link checks on it, so a mistake fails there. A released copy is never changed, so the guides of 0.55.0 and 0.55.1 keep their links to the nightly build; the release notes say so. A dry run (`workflow_dispatch` with `dry_run` ticked) does all of this except publishing. It runs every check of the guide, the release checks included, and reports their failures without stopping the run; a real release refuses to publish on any of them.

### If the documentation did not publish

The program release is published before its guide, so a failure in `publish-docs` leaves the release published but its guide missing from the site. The job says why. Fix the cause (usually the one-time setup below), then open the failed run and use **Re-run failed jobs**. The job adds the guide only if `v<version>/` is not on `docs-releases` yet; it never rebuilds or replaces a version that is there.

### Withdrawing a released version

A released version of the guide is never changed. If one holds an error that matters for safety, the owner, and only the owner:

1. records the reason in a decision record;
2. under the ruleset's bypass, replaces the files of `v<version>/` on `docs-releases` with a single page saying why the version was withdrawn and linking to the newest release, and rewrites its `MANIFEST.sha256` with `python3 user-docs/tools/manifest.py write v<version>`;
3. adds a line to that release's notes giving the new manifest's SHA-256.

The next deploy publishes the change. Nothing else ever writes that branch.

## Release candidates

[Decision 0717](decisions/0717-release-candidates.md) (issue #777). A release candidate is a pre-release of the version about to be released, for testing before the release.

- **The tag:** `app-v<version>-rc<N>`, `<version>` the workspace version in `Cargo.toml` (it is not changed for a candidate) and N a positive whole number without a leading zero: `app-v0.56.0-rc1`, then `-rc2`. A library tag takes no suffix.
- **What the run does:** the same as for a release: the release gate (it checks the tag's form and version), the archives and their checks, the user guide built and checked at the candidate's tag, and the release notes check, which a candidate needs to pass as a release does (the owner's choice, decision 0717 question 2): run `cargo xtask changelog start-release <version>` and write the version's section **before the first candidate** (the command prepares the release; the section is added to afterwards with `--into-existing`); the candidate's release page text and guide use that section. The archives are named `openchuckcam-<version>-rc<N>-<target>`.
- **What is different:** the GitHub release is a **pre-release** titled `OpenChuckCAM <version> release candidate <N>`, whose notes say it is a candidate and not the release. The programs say `OpenChuckCAM <version> release candidate <N>` in Help > About, in `openchuck-cli --version` and in Results; they are built for the Pre-release channel, so they keep their settings, machine profiles, tool library and log in `OpenChuckCAM-Prerelease` folders, apart from a release's (decision 0732). **No guide is published** (`publish-docs` is skipped), so the site's version list shows releases only. crates.io is not reached: only a `lib-v` tag run can publish crates.
- **What is not different:** the generated G-code. It carries the plain version, so a candidate and the release write the same program for the same project, post and version (GC-07, NFR-06). The notice that generated G-code must be verified before it is run on a machine (NFR-12) is in a candidate's notes as in a release's.
- **Changes after a candidate** (decision 0717 item 8): they add their bullets under *Development version* as always (the pull request check wants them there). Before the final tag, run `cargo xtask changelog start-release <version> --into-existing`: it adds those bullets to the version's section, each after the entries already in the section it names (a section the version lacks is added in the order of the eight sections), and empties *Development version*, which the release check requires. Run it again after any later change; check where the entries stand and that each section's fixes are last. Without the flag `start-release` refuses a version that has a section. While the version is being prepared the nightly notes say so and name the release before it (the nightly workflow passes `--preparing` when there is no published release `app-v<version>`).
- **The release after it** is a new tag, `app-v<version>`, on the commit to release: a candidate is never promoted by editing its release.
- **First use:** the candidate path of the workflow was first run to the end, and checked, with `app-v0.94.0-rc3` on 1 Jan 2027 ([Release run 53179757866](https://github.com/OpenChuckCAM/OpenChuckCAM/actions/runs/53179757866); the check is on issue #1333). The runs of `-rc1` and `-rc2` stopped before publishing anything: `-rc1` at the Windows installer's update test, `-rc2` at the release notes check of the release gate. The owner had chosen not to try the path in a private copy first (decision 0717 question 3, answer B). A dry run (`dry_run` ticked) proves the parts that are not specific to a candidate and does not reach `publish-app`. [Decision 0717](decisions/0717-release-candidates.md), *Verification*, says what a dry run proves, and what to watch on a candidate: the plan job's summary, the archive names and README, the guide's footer, a GitHub **Pre-release** titled `release candidate <N>`, and `publish-docs` skipped. If a run publishes a final release for a candidate tag, delete the release and the tag and fix the plan job. The owner's check for it (what to see on the plan summary, the archives, the Pre-release page and the skipped guide and crates.io steps) is on the `owner-checks/packs` branch, `owner-checks/777-release-candidate/CHECK.md`.

## What the application archives hold

[Decision 0541](decisions/0541-macos-app-bundle-linux-glibc-floor-and-release-tags.md) (OI-300, OI-301, OI-135). `build-archives.yml` builds one archive per platform for the nightly build and the release alike.

| Archive | Built | Holds | Runs on |
| --- | --- | --- | --- |
| `x86_64-unknown-linux-gnu.tar.gz` | in an `ubuntu:22.04` container, pinned by digest, on `ubuntu-latest` | `openchuck-ui`, `openchuck-cli`, `openchuck-step-worker` | glibc 2.35 or newer with the libstdc++ of GCC 12 or newer: Ubuntu 22.04, Debian 12, Fedora 36 or later (x86-64) |
| `x86_64-pc-windows-msvc.zip` | on `windows-latest` | `openchuck-ui.exe`, `openchuck-cli.exe`, `openchuck-step-worker.exe` | Windows x64 |
| `aarch64-apple-darwin.tar.gz` | on `macos-latest` | `OpenChuckCAM.app` (identifier `cam.openchuck.desktop`; the project's icon, `apps/openchuck-ui/assets/icon/icon-512.png` (decision 0542); with `openchuck-ui` and its own `openchuck-step-worker` in `Contents/MacOS`, ad-hoc signed), `openchuck-cli`, `openchuck-step-worker` beside it | macOS 11 or later on Apple silicon |
| `x86_64-pc-windows-msvc-setup.exe` | on `windows-latest`, from the same folder as the zip | The Windows installer (decision 0718): per user, no administrator rights, an uninstaller and a Settings, Apps entry, an update of an older install in place; for the Release channel (a release) or the Pre-release channel (a nightly build, a release candidate). Not signed | Windows x64 |

Each archive also holds `README.txt`, the licences and notices, and `TOOL-DATA-CREDITS.txt` (the credit for the Makera Z1 tool data, OI-269).

**The examples zip** (lane EXAMPLEZIP). Beside the three archives, the nightly pre-release and every release carry a fourth file, `<name>-examples.zip` (`openchuckcam-nightly-<date>-<commit>-examples.zip`, `openchuckcam-<version>-examples.zip`), built once by the `examples` job of `build-archives.yml` with `cargo xtask examples-zip`. It holds everything under `testdata/examples/` (a folder walk, so a new example joins at the next build) and an `EXAMPLES-README.txt` that lists each project and states that generated G-code must be verified by the user before it is run on a machine (NFR-12). Entries are sorted, every time is 1 January 1980 and entries are stored uncompressed, so the same tree gives the same bytes (NFR-06). The build fails on anything outside `testdata/examples/`, on a symbolic link, and on a file type not in `ALLOWED_EXTENSIONS` in `xtask/src/examples_zip.rs` (`stl`, `step`, `stp`, `toml`, `md`, `txt`, `py`, and `post` for the example post-processor template); an example that needs another type adds it there, in the pull request that adds the example. The archives have no checksum file, so the job summary shows the zip's SHA-256 and nothing more is published. The publish steps count five files (three archives, the examples zip and the Windows installer).

**Not signed.** The programs and the `.app` are not signed with a certificate and not notarised: signing is out of scope for 2026.1-alpha (the owner's decision of 7 Nov 2026, OI-135). The `.app` carries only an ad-hoc signature (`codesign --sign -`, no certificate, the owner's answer of 7 Nov 2026), which Apple silicon needs to run it and which lets macOS offer **Open Anyway** rather than call a downloaded copy damaged. Do not change the bundle identifier between releases: macOS keys the user's preferences, permissions and **Open Anyway** approval to it. What a user sees, and what the README says to do:

- **macOS** (15 and later): opening the app shows "OpenChuckCAM" Not Opened ("Apple could not verify..."), with **Done** and **Move to Trash**. The user clicks **Done**, then **System Settings, Privacy & Security**, **Open Anyway** under Security, and confirms. Or, in Terminal: `xattr -dr com.apple.quarantine OpenChuckCAM.app openchuck-cli openchuck-step-worker`. The quarantine flag comes from the browser download; a copy made with `curl` has none.
- **Windows**: SmartScreen may show "Windows protected your PC"; **More info**, then **Run anyway**. Or unblock the zip first (**Properties, Unblock**). The installer is not signed either, and SmartScreen may warn for it in the same way (the screen names and buttons are from memory and have not been checked on Windows).
- **Linux**: nothing; the archive has no signature to check.

**The glibc floor.** A Linux program needs at least the glibc it was linked against; built on `ubuntu-latest` (now 26.04) the nightly `openchuck-ui` needed `GLIBC_2.43` on 7 Nov 2026, which only the newest distributions have. The Linux leg therefore builds in Ubuntu 22.04, and `cargo xtask glibc-floor` reads each binary's version needs and fails the build if one needs a newer `GLIBC_`, `GLIBCXX_`, `CXXABI_` or `GCC_` version than the floor. The floor is stated once, as `GLIBC_FLOOR` and `LINUX_FLOOR_TEXT` in `build-archives.yml`; the archive README takes its wording from there. The nightly UI smoke test (`ui-smoke.yml`) also launches the Linux archive in the same Ubuntu 22.04 image, which shows that the floor holds in practice. The OpenCASCADE install of the container build is cached under its own variant (`ubuntu2204`), so it is never mixed with the runner image's (decisions 0039, 0251).

To move the floor: change the image and its digest in `build-archives.yml` and `ui-smoke.yml`, the variant name, `GLIBC_FLOOR` and `LINUX_FLOOR_TEXT`, the Linux row above, the user guide's install page, and record why in a decision record. The first build on a new variant builds OpenCASCADE once (about 21 minutes).

**The release page's text** (issue #833). The GitHub release page is made by `cargo xtask release-page` from the template `.github/release-page.md` (headings: what the release is, the G-code notice word for word, *Before you use it*, *Downloads*, the unsigned-and-not-notarised notice, *The user guide*) and from the release notes: the version's section of `user-docs/src/release-notes.md` carries a `### Before you use it` subsection, written by whoever writes the release notes, saying what to know first and which Makera Z1 values are unconfirmed or were not checked in detail; the page adds a link to the release notes' known limitations and known issues. The page names no decision, open item or requirement number (the command fails if it would) and makes no claim that the program passed internal checks. Change the page's wording in the template, not in the workflow. The gate job's step *Release page text* prints the page on the run's summary, so a dry run lets the owner read it before the tag; a publishing run stops if the `Before you use it` text is missing.

**What a dry run proves, and what it does not.** A dry run (Actions, Release, Run workflow, `dry_run` ticked) runs the same build: it proves the container build, the glibc check, the STEP reader's tests on the shipped Linux build, the bundle, `Check the archives` (the bundle's files, the version in its `Info.plist`, the floor in the Linux README, the tool data credit), and whether the plan job can read the rulesets. Only a real `app-v` run proves the published release with these archives and the tag check on a real tag push; the first-run dialogs on a downloaded copy are checked by hand (the checklist above).

## Protect the release tags

What the owner does once, so that only the maintainer can create, move or delete the tags that start a publishing release run (`lib-v*`, `app-v*`; OI-305).

**Why it matters most for `app-v` tags.** Pushing an `app-v` tag starts a release run that publishes the application release with no further step (after the gate and the checks pass), so whoever can push such a tag can publish. A `lib-v` tag push publishes nothing: crates reach crates.io only through a manual run with `publish_crates` ticked, in the `crates-io` environment, after the owner approves it (above). The ruleset closes the first door; the environment closes the second. The release workflow cannot change repository settings. It only reports, in its first job: a warning when no active tag ruleset covers `lib-v*` and `app-v*`, or when the run was started by someone who is not a named maintainer (the repository variable `RELEASE_MAINTAINERS`, below; the repository owner when it is not set). The warning never fails the run, so a token that cannot read the rulesets does not block the first release; it can become a failure once a run has shown that the check works (decision 0541).

1. In the repository, **Settings**; under "Code, planning, and automation" in the left sidebar, **Rules**, then **Rulesets**.
2. **New ruleset**, then **New tag ruleset**.
3. **Ruleset name:** `Release tags are created by the maintainer only`. **Enforcement status:** **Active**.
4. Under **Bypass list**, click **Add bypass**, choose the role **Repository admin** (the owner, who can still create the tags), and click **Add selected**; leave it as **Always allow**. Add nobody else, and not the docs release App: it writes the `docs-releases` branch, never a tag.
5. Under **Target tags**, click **Add target**, **Include by pattern**, and enter `lib-v*`; then again for `app-v*` (GitHub stores them as `refs/tags/lib-v*` and `refs/tags/app-v*`).
6. Under **Tag rules** (*unchecked*: GitHub's documentation may call this section "Rules" or "Tag protections"), tick **Restrict creations**, **Restrict updates**, **Restrict deletions** and **Block force pushes**.
7. Click **Create**.

The menu names were checked against this document's other ruleset steps (step 4 of the documentation setup), not clicked through (lane PACKAGING, 7 Nov 2026).

**Who may start a release: the variable `RELEASE_MAINTAINERS`** (OI-2147; the owner's decision of 16 Nov 2026). The first job of the release workflow compares the person who started the run with the logins in this repository variable. Because the repository belongs to the organisation `OpenChuckCAM`, the repository owner is the organisation, never a person, so name the maintainers. The owner created it on 16 Nov 2026 (value `paulhampson`); the steps are kept for setting it up again or from scratch:

1. In the repository, **Settings**, then **Secrets and variables** in the left sidebar, then **Actions**, then the **Variables** tab (*unchecked*: the tab's exact name).
2. Click **New repository variable**. **Name:** `RELEASE_MAINTAINERS`. **Value:** `paulhampson`. For more than one maintainer, separate the logins with commas (`paulhampson, alice`); case and spaces around the commas do not matter.
3. Click **Add variable**.

This changes only a warning. If the variable is unset or empty, the workflow falls back to the repository owner (the organisation), so every run then warns that it was started by a person. The step never fails a run, and it does not decide who can start one: the tag ruleset above and the `crates-io` environment do that. When the warning appears, the run summary says which list it compared with.

To check it: the ruleset's **Insights** tab lists the pushes it evaluated; a tag push by anyone outside the bypass list (a collaborator) must be refused, naming the ruleset. Also run the Release workflow by hand on `main` with `dry_run` ticked. Its summary should say "An active tag ruleset covers lib-v*" and the same for `app-v*`. If it warns that it could not read the rulesets, check the ruleset by hand in **Settings, Rules, Rulesets** before each release.

## One-time setup for the documentation site

What the repository owner does once, so that the user guide is published to GitHub Pages and each application release can add its own copy ([decision 0400](decisions/0400-user-documentation-site.md)). These are owner actions: nothing in the repository does them. Until they are done, the guide is still built and checked; the nightly deploy skips with a notice (step 6), and a release's `publish-docs` job fails with a message naming what is missing (steps 1 to 5), after the program release has been published.

The menu names below were checked on 31 Oct 2026 against the source of GitHub's documentation (`github/docs`). Where GitHub's screens may differ, the step says so (*unchecked*).

**Two environments, two different jobs.**

| Environment | Used by | May run from | Can do |
| --- | --- | --- | --- |
| `github-pages` | `docs-site.yml`, job "Publish to GitHub Pages" | `main` only (a run after a Nightly build or Release run, or by hand, runs as `main`) | Deploy the Pages site. It only reads `docs-releases`. |
| `docs-release` | `release.yml`, job `publish-docs` | `app-v*` tags only | Write `docs-releases`, with the App below. It holds the App's client ID and private key. |

So limiting `docs-release` to release tags does not stop the nightly "latest" from being published: that is the other environment.

### 1. Create the GitHub App that writes `docs-releases`

1. Click your profile picture (top right), then **Settings**.
2. In the left sidebar, click **Developer settings**, then **GitHub Apps**, then **New GitHub App**.
3. **GitHub App name:** `OpenChuckCAM docs release` (it must be unique on GitHub and at most 34 characters; add your name if it is taken).
4. **Description:** "Writes the released user guide to the docs-releases branch of OpenChuckCAM/OpenChuckCAM. Used only by the release workflow."
5. **Homepage URL:** `https://github.com/OpenChuckCAM/OpenChuckCAM`.
6. Leave **Callback URL** and **Setup URL** empty; leave **Request user authorization (OAuth) during installation** and **Enable Device Flow** unticked.
7. Under **Webhook**, untick **Active**. The App receives no events.
8. Under **Permissions**, **Repository permissions**: set **Contents** to **Read & write**. Leave everything else at **No access** (GitHub adds **Metadata: Read-only** itself).
9. Under **Where can this GitHub App be installed?**, choose **Only on this account**. The repository belongs to the organisation `OpenChuckCAM`, so "this account" must be the organisation: a private GitHub App can be installed only on the account that owns it. To create the App for the organisation, start from the organisation's settings instead of your profile (step 1 above: on github.com click your profile picture, then **Your organizations**, then **Settings** next to `OpenChuckCAM`, then **Developer settings**, **GitHub Apps**; *unchecked*). An App created on a personal account is moved with **Settings, Developer settings, GitHub Apps**, the App, **Advanced**, **Transfer ownership**, choosing `OpenChuckCAM` (*unchecked*: the exact wording of this screen). Its client ID and private key do not change on transfer, so the environment's variable and secret (step 3) stay valid.
10. Click **Create GitHub App**.
11. On the App's settings page, note the **Client ID** (shown in the "About" section near the top; *unchecked*: the exact place on the page).
12. Generate a private key: in the left sidebar click **Credentials**, then **New key**; or, on the older page layout, under **Private keys** click **Generate a private key**. Your browser downloads a `.pem` file. GitHub keeps only the public half.

### 2. Install it on this repository only

The App is owned by, and installed on, the organisation `OpenChuckCAM`. The owner transferred the App to the organisation and installed it on this repository on 16 Nov 2026 (OI-2147); the steps are kept for setting it up from scratch or replacing it.

1. Back in **Developer settings, GitHub Apps** (the organisation's, or the personal one the App is still owned by), click **Edit** next to the App, then **Install App**.
2. Click **Install** next to the organisation `OpenChuckCAM` (the account that owns the repository, not a personal account).
3. Choose **Only select repositories**, select `OpenChuckCAM`, and click **Install**.

### 3. Create the `docs-release` environment

1. In the repository, **Settings**, then **Environments** in the left sidebar, then **New environment**. Name it `docs-release` and click **Configure environment**.
2. Optionally, tick **Required reviewers** and add yourself: the job then waits for your approval at each release.
3. Under **Deployment branches and tags**, choose **Selected branches and tags**, click **Add deployment branch or tag rule**, choose the type **Tag**, and enter `app-v*`. Add no branch rule.
4. Under **Environment variables**, click **Add Variable**: name `DOCS_RELEASE_APP_CLIENT_ID`, value the App's client ID (step 1.11).
5. Under **Environment secrets**, click **Add Secret**: name `DOCS_RELEASE_APP_PRIVATE_KEY`, value the whole content of the `.pem` file, including the `-----BEGIN RSA PRIVATE KEY-----` and `-----END RSA PRIVATE KEY-----` lines.
6. Delete the downloaded `.pem` file from your computer. If the key is ever lost or may have leaked, generate a new one on the App's page, replace the secret, and delete the old key there.

### 4. Make the App the only writer of `docs-releases`

1. In the repository, **Settings**; under "Code, planning, and automation" in the left sidebar, **Rules**, then **Rulesets**.
2. **New ruleset**, then **New branch ruleset**.
3. **Ruleset name:** `docs-releases is written by the release workflow only`. **Enforcement status:** **Active**.
4. Under **Bypass list**, click **Add bypass**, search for the App (`OpenChuckCAM docs release`), select it and click **Add selected**. Leave it as **Always allow**. Add nobody else.
5. Under **Target branches**, click **Add target**, choose **Include by pattern**, and enter `docs-releases`. The branch does not have to exist yet: the first application release creates it.
6. Under **Branch rules** (*unchecked*: GitHub's documentation calls this section "Branch protections"), tick **Restrict creations**, **Restrict updates**, **Restrict deletions**, **Require linear history** and **Block force pushes**. Do not tick **Require a pull request before merging**: the branch is never merged.
7. Click **Create**.

GitHub's documentation lists deploy keys as bypass actors only on GitHub Enterprise Server, which is why the writer is an App and not a deploy key.

### 5. Check the `github-pages` environment

GitHub creates `github-pages` when Pages is switched on (step 6). In **Settings, Environments, github-pages**, check that **Deployment branches and tags** allows `main` only (*unchecked*: GitHub's default for this environment). Add no secrets: the deploy job needs none.

### 6. Switch on GitHub Pages

**Settings**, then **Pages** (under "Code, planning, and automation"). Under **Build and deployment**, **Source**, choose **GitHub Actions**. The guide is served at the custom domain `openchuck.cam`: it is set under **Settings, Pages, Custom domain**, and the domain's DNS points to GitHub Pages. No `CNAME` file is needed, because the site is deployed by Actions; the build places the site at the root of the domain (`--base /` in `.github/actions/user-docs/action.yml`).

The guide appears after the next Nightly build that publishes the `nightly` pre-release, or at once if you run the **Docs site** workflow by hand (**Actions, Docs site, Run workflow**, on `main`). Its address is `https://openchuck.cam/`.

### 7. Check it

1. Run the **Docs site** workflow by hand on `main`. It should build, check and deploy, and the page should show the nightly build's date and commit in its footer.
2. Run the **Release** workflow by hand on `main` with **dry_run** ticked. The job "User guide for the release" should build and check the guide (on a dry run, problems are reported and the run goes on); `publish-docs` does not run.
3. Try to push to `docs-releases` yourself, for example `git push origin HEAD:docs-releases` from any clone. GitHub must refuse it, naming the ruleset. If it is accepted, the ruleset is not working: check that it is **Active** and that only the App is in its bypass list, then remove the branch you created (set the ruleset to **Disabled** for that, and back to **Active** after).

The first application release then creates `docs-releases` with its own folder, and the site lists the version.

## Merge queue

How pull requests merge. GitHub's merge queue is available to this repository now that an organisation owns it ([decision 0764](decisions/0764-the-merge-queue-is-available.md), which supersedes in part [0499](decisions/0499-up-to-date-rule-relaxed.md); the workflow side is [0498](decisions/0498-merge-queue.md)). The owner enables it with the ruleset change below. The two parts after that say what holds until the queue is enabled and what holds when it is.

### Ruleset settings

Settings, Rules, Rulesets, "Main branch protection". Only the owner changes the ruleset.

- **Require merge queue:** on.
- **Merge method:** squash.
- **Build concurrency:** 1 for the first queued pull request, then 3.
- **Minimum and maximum group size:** 1. Each pull request is tested alone, on top of the entries ahead of it.
- **Status checks that must pass:** ALLGREEN. Only `CI required checks` is required for the queue commit.
- **Time to wait for checks:** 60 minutes.
- **Required checks list:** keep `CI required checks`. Remove `CodeRabbit`: it reports on the pull request head and is not verified to report on a queue commit, so the queue would wait for it until the time ran out. The review of the head stays a process rule.
- **Require branches to be up to date before merging:** leave it cleared. The queue builds every entry on the current `main`.
- Leave a repository administrator able to bypass the queue, as a fallback.

### Until the queue is enabled

Decision 0499 applies. "Require branches to be up to date" is cleared, because with it on every merge turned the other ready pull requests behind, and each had to merge `main`, push and wait for a full CI run.

**How merges are serialised.** The Merge Manager merges one pull request at a time, in the order it sets. A pull request that is behind `main` merges without being updated or re-run, once `CI required checks` is green on its own head and it has a CodeRabbit review of that head (a process rule; GitHub does not enforce it). Before it merges, the Merge Manager runs `cargo xtask numbering --head <pull request head sha> --target origin/main` on the current tip of `main` (a second, quick run of the check that the pull request's own run made against an older tip): the push run on `main` compares a commit with its parent and cannot see a version, schema number, record number or open item ID that another pull request took first. A lane merges `main` only for a real conflict or a register check (`cargo xtask records`).

**CI on `main`.** Each merge triggers the push run of `ci.yml`. The Merge Manager looks at it before the next merge, because a pull request merged while behind has not been tested with the ones merged after its last run. The push run is light only when the merged tree equals the tree the pull request's own run tested (decision 0358, Option 4, and 0757), so after a merge while behind it is a full run.

**If `main` goes red:** the Merge Manager stops merging, finds the pull request that broke it, and has its lane push a fix pull request or has the owner revert it. Merging resumes when `main` is green.

### When the queue is enabled

**How merges are serialised.** A pull request is added to the queue once it is ready, `CI required checks` is green on its head and it has a CodeRabbit review of that head (the process rule above). A draft cannot be queued: `CI required checks` fails on it. GitHub builds a queue commit, the pull request squashed on top of `main` and of the entries ahead of it, and runs `ci.yml` and `cla.yml` on it (`merge_group`). Nobody merges `main` into a branch to catch up; a lane merges `main` only for a real conflict or a register check.

**The queue run** is a ready pull request run on the queue commit: the path filters are taken against the commit it was built on, so a Markdown-only change skips the heavy jobs; the fuzz smoke, the user guide check and `cargo semver-checks` are included; `CLA signatures` passes at once; and it is never cancelled by a push to a pull request. It also runs `cargo xtask numbering` and `cargo xtask accepted` against the commit it was built on. The numbering check is made at the queued pull request's own head (`--queue-ref`), because the queue commit hides a schema number or version that an entry ahead of it also took. So the Merge Manager's manual numbering run above is no longer needed: a pull request that took a number an entry ahead of it also took fails in the queue. When `CI required checks` passes, GitHub moves `main` to the queue commit. When it fails, or 60 minutes pass, the entry is removed, `main` is unchanged and the entries behind it are built again.

**CI on `main`.** The push run of `ci.yml` after a queue merge is a light run, because the queue's run tested the pushed tree: Fast checks, the Ubuntu build without its test shares, and the macOS build, tests and Each library alone, which run nowhere before the merge. If the queue's run cannot be matched to the pushed commit, the push run is full.

**If `main` goes red** (a macOS test, or a merge that bypassed the queue): stop adding to the queue, and fix or revert as above.

**The fallback.** An administrator can merge a pull request past the queue. The rules of *Until the queue is enabled* then apply to that merge, the manual numbering run included, and its push run on `main` is full unless the pull request was up to date.

### First-run checks

Nothing in the `merge_group` paths has run yet (OI-2001). For the first queued pull request, use a small change to code (so the heavy jobs are due), set build concurrency to 1, and when its queue run has finished run:

```
tools/ci/queue-run-check.sh <id of the merge_group run of CI>
```

It needs `gh` (signed in) and `jq`, and only reads. It takes the pull request from the queue branch's name and compares with the newest completed run of that pull request's head; give that run's id as a second argument to choose another. It prints one row per job with its conclusion in both runs, then the checks. This is the expected end of its output (from the test payloads in `tools/ci/testdata/queue-run-check/`; the ids and counts will differ):

```
ok   the run's event is merge_group (it is merge_group)
ok   the run is completed (it is completed)
ok   the pull request run's event is pull_request
ok   Detect changes succeeded on the queue commit
ok   CI required checks succeeded on the queue commit
ok   no job of the queue run was cancelled
ok   the queue run ran and skipped the same jobs as the pull request run (36 ran, 2 skipped)
ok   CLA signatures reported on the queue commit (run 49649000002: success)
note the queue commit is on main: main was moved to it, not to a new commit
note push run 49649420245 of the queue commit on main (failure): light

Every check passed.
```

A line that starts `FAIL` names what differs, and the script exits 1 (2 when something a check needs could not be read). A macOS job that no hosted runner took shows as a cancelled job and fails that line; `CI required checks` waives it ([decision 0745](decisions/0745-a-macos-job-no-runner-took-does-not-block-the-merge.md)), so read it as a note. The two `note` lines are filled in once the entry has merged and the push run on `main` has finished, so run the script again then: the first should say the queue commit is on `main`, the second `light` (the script reads the mode from the log of the push run's `Detect changes` job, and says `mode unknown` when it cannot; after a Markdown-only merge it says `full`, because no code job is due and the run tests nothing again). The conclusion in brackets is the push run's own; `failure` with `CI required checks` green is the macOS waiver.

Then, by hand (the rest of OI-2001):

1. Queue a Markdown-only pull request: its queue run skips the heavy jobs and `CI required checks` passes.
2. Queue a pull request that fails a check in the queue (or cancel its run): the entry is removed and the next one is built again.
3. Set build concurrency to 3 and queue two pull requests at once: the second is built on the first, and its push run on `main` is light.
4. If any assumption listed under *Not verified* in decision 0764 turns out wrong, record it in OI-2001 before queuing more.
