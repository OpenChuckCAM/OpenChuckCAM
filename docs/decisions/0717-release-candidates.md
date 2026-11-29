# 0717: Release candidates: an `-rc<N>` application tag publishes a pre-release (issue #777; lane RELEASE-TOOLING)

- **Status:** Proposed by lane RELEASE-TOOLING on 29 Nov 2026. The owner chose option A for question 1 (relayed by the coordinator, 29 Nov 2026); questions 2 and 3 are not answered yet. Only the project owner accepts this record (decision 0049).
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
3. **The plan job** sets `prerelease=true` when the tag is a candidate and `false` otherwise. The rule is `cargo xtask release-plan <tag>`, not shell, so it is tested.
4. **`publish-app`** passes `--prerelease` for a candidate, titles the release "OpenChuckCAM <version> release candidate <N>" and adds one line to the notes: this is a candidate, not the release. The notice that generated G-code must be verified before it is run on a machine (NFR-12) stays in the notes. The release gate, the archives and their checks run unchanged.
5. **`publish-docs` is skipped for a candidate**: nothing is written to `docs-releases`, so the site's version list has final releases only. The `docs` job still builds and checks the guide (question 2: whether a candidate needs the version's release-notes section, as proposed here so that the checks run unchanged).
6. **The first real test is a candidate tag**, so it is first run in a throwaway private repository (question 3), by the owner. The steps are in `docs/releasing.md`.

## Alternatives considered

- Publish candidates as `nightly`-style rolling pre-releases: rejected, a candidate must keep its own tag and archives for the owner's checks.
- Run candidates as dry runs only: rejected, a dry run never reaches `publish-app` (`docs/releasing.md`, *What a dry run proves*).
- Relax the release-notes checks for a candidate: rejected here, the candidate then proves less than the release will need (question 2).

## Owner questions

1. Tag spelling: answered A (relayed, 29 Nov 2026).
2. Does a candidate need the version's section in `user-docs/src/release-notes.md` (as proposed), or are the release-notes checks relaxed for it?
3. Dry run: a private copy of the repository (an owner step), or only a read of the commands?

## Consequences

- `xtask/src/release_gate.rs`, a `release-plan` subcommand, `.github/workflows/release.yml`, `docs/releasing.md`.
- No library, project or user-visible change: `No user-visible change: a release-process change`.

## Verification

Not yet run. To fill in: the unit tests by name, a dry run of the release workflow on the branch, and the private-copy run of a candidate tag.
