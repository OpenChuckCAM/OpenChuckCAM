# 0717: Release candidates: an `-rc<N>` application tag publishes a pre-release (issue #777; lane RELEASE-TOOLING)

- **Status:** Proposed by lane RELEASE-TOOLING on 29 Nov 2026. The owner chose option A for question 1 (relayed by the coordinator, 29 Nov 2026); the owner chose that the program says "release candidate N" and that the G-code stays on the plain version (Q-RC-ABOUT, relayed 29 Nov 2026); the owner chose that a candidate needs the version's release-notes section, as for a release (Q2, answer A, relayed 29 Nov 2026); question 3 is not answered yet. Only the project owner accepts this record (decision 0049).
- **Date:** 29 Nov 2026.
- **Issue:** #777 (Release workflow: support release candidates), milestone 2026.2.
- **Requirements:** NFR-12 (the notice that generated G-code is verified by the user stays in a candidate's notes), NFR-06 (the same commit gives the same archives, candidate or release).
- **Amends:** [decision 0091](0091-release-workflow-and-gate.md) (the release workflow and its tag check) and [decision 0031](0031-slice-20-packaging-and-trial-documents.md) item 2 (the tag names the workspace version), for `app-v` tags only. [Decision 0541](0541-macos-app-bundle-linux-glibc-floor-and-release-tags.md) (release tags) is extended, not changed.
- **Open items:** none added.

Numbering: decision 0717, allocated by the coordinator on 29 Nov 2026. No project schema number is needed: nothing stored changes.

## Context

The gate's tag check (`xtask/src/release_gate.rs`, `tag_findings`) accepts only `app-v<version>` where the version is the workspace version, and the plan job of `release.yml` treats every `app-v*` tag as a final release: `publish-app` ends with `--prerelease=false` and `publish-docs` writes the version's guide to `docs-releases`. There is no way to publish a candidate for testing before the release without publishing the release.

## Decision (proposed)

1. **The tag (the owner's choice A, relayed 29 Nov 2026):** `app-v<workspace version>-rc<N>`, N a positive integer in lower case with no leading zero (`app-v0.56.0-rc1`). The workspace version in `Cargo.toml` stays the plain version, so a candidate's binaries and guide stamp show the final version. Option B (`Cargo.toml` saying `<version>-rc.<N>`, a version commit for each candidate) was not chosen.
2. **Library tags take no suffix.** `lib-v<version>-rc...` is refused. `crates.io` stays unreachable from an `app-v` tag (decision 0138).
3. **The plan job** classifies the tag in shell (`app-v<version>-rc<N>`, N a positive whole number without a leading zero): `candidate`, `prerelease` and `channel` (`prerelease` for a candidate, else `release`) are its outputs. The gate (`cargo xtask release-gate --tag`) checks the tag's exact form and version before anything is built, so a malformed tag stops there.
4. **`publish-app`** creates the GitHub release as a pre-release for a candidate, titled "OpenChuckCAM <version> release candidate <N>", whose notes say it is a candidate for testing and not the release, that it keeps its files in the Pre-release folders (decision 0732), and that the program says "release candidate N" in Help > About. The notice that generated G-code must be verified by the user before it is run on a machine (NFR-12) stays in the notes. The archives are named `openchuckcam-<version>-rc<N>-<target>`, so a candidate's files never share a name with the release's (to confirm with the owner: the archive name was not among the owner's questions). The release gate and the archive checks run unchanged.
5. **`publish-docs` is skipped for a candidate**: nothing is written to `docs-releases`, so the site's version list has releases only. The `docs` job still builds and checks the guide at the candidate's tag: the guide tools take `app-v<version>` or `app-v<version>-rc<N>`, and the footer stamp reads "Describes OpenChuckCAM <version> release candidate <N> (<tag>, commit ...)". **A candidate needs the version's release-notes section, exactly as a release does** (the owner's Q2, answer A, relayed 29 Nov 2026): the release preparation (`cargo xtask changelog start-release <version>`, which moves *Development version* into the version's section, then the writer's edits) is done before the first candidate; the candidate's release page and guide use that section, and the gate (`cargo xtask changelog check-release`, which runs for a candidate as for a release) keeps its checks. See item 8 for what happens to changes that land after the candidate.
6. **The program names the candidate** (the owner's Q-RC-ABOUT, answer A, relayed 29 Nov 2026). `build-archives.yml` passes the tag in `OPENCHUCK_RELEASE_TAG` (and the channel, decision 0732) to the two cargo builds of the front ends; `openchuck-buildinfo` reads it and the first line of the build text reads "OpenChuckCAM <version> release candidate <N>" in Help > About, in `openchuck-cli --version` and in the Results text. A release shows no tag line and a nightly (no tag) is unchanged. A build stops when the tag names another version, has another form, or is in the wrong channel (a candidate builds in the Pre-release channel, a release in the Release channel), so a program never says it is a candidate of a version it is not.
7. **The G-code and the result cache key stay on the plain version** (the same answer). A candidate's and the release's programs for the same project, post and version are byte-identical (GC-07, NFR-06): the candidate marker is in the build information only, which the library crates and the G-code never read (decision 0151).
8. **Changes after the candidate (found when checking the tools against this decision; the process is settled in part).** The release notes tools assume one preparation, then the tag: `start-release` refuses a version that is not newer than the newest section, so after the candidate's preparation it cannot be run again for the same version; the pull request check (`check-pr`) and the rule in `AGENTS.md` want a new bullet under *Development version*, not in the version's section; the release check (`check-release`) fails while *Development version* has bullets. So a change that lands after the candidate adds its bullet under *Development version* as always, and the writer moves those bullets into the version's section by hand before the final tag (the release check names them). The nightly notes read only *Development version* and call the newest section's version "the last release", so between the first candidate's preparation and the final tag they would say "since the last release, <the version being prepared>". The options (a small `start-release` flag that merges into the existing section; a nightly-notes line that knows the version is being prepared) are for the owner and are not built.
9. **The first real test is a candidate tag**, so it is first run in a throwaway private repository (question 3), by the owner. The steps are in `docs/releasing.md`.

## Alternatives considered

- Publish candidates as `nightly`-style rolling pre-releases: rejected, a candidate must keep its own tag and archives for the owner's checks.
- Run candidates as dry runs only: rejected, a dry run never reaches `publish-app` (`docs/releasing.md`, *What a dry run proves*).
- Relax the release-notes checks for a candidate: rejected here, the candidate then proves less than the release will need (question 2).

## Owner questions

1. Tag spelling: answered A (relayed, 29 Nov 2026).
2. Answered A (relayed, 29 Nov 2026): a candidate needs the version's release-notes section, as a release does.
3. Dry run: a private copy of the repository (an owner step), or only a read of the commands?

## Consequences

- `xtask/src/release_gate.rs` (the tag check), `.github/workflows/release.yml`, `.github/workflows/build-archives.yml`, `.github/actions/user-docs/action.yml`, `user-docs/tools/build.py`, `crates/openchuck-buildinfo`, `docs/releasing.md`. The build-time channel of decision 0732 is its base: this record is built on it.
- No library crate, project file or release (as opposed to candidate) build changes: `No user-visible change: a release candidate says so in its own build; releases and nightlies are unchanged`.

## Verification

Not yet run. To fill in: the unit tests by name, a dry run of the release workflow on the branch, and the private-copy run of a candidate tag.
