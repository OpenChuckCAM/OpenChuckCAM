# 0715: Each release's copy of the user guide links that release, not the nightly build (lane WORDING-DOCS; issue #1004)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane WORDING-DOCS on 28 Nov 2026. The plan was checked and its answers given by the owner (Q-A and Q-B A, and the addition of the latest-release link), relayed by the coordinator on 28 Nov 2026 (decision 0049); the owner then accepted the record as it stood.
- **Date:** 28 Nov 2026.
- **Lane:** WORDING-DOCS, `claude/lane-1004-guide-links`, from `main`.
- **Issue:** #1004 (the pull request says "Refs #1004" only).
- **Requirements:** NFR-11, NFR-12, NFR-19. Generated G-code remains the user's to verify before running it on a machine (NFR-12).
- **Amends:** [decision 0400](0400-user-documentation-site.md) sections R (release checks) and V (the version stamp): what a release's copy says and what the release check refuses.
- **Numbers:** 0715 is provisional (the next free across `main` and the unmerged branches on 28 Nov 2026); the Merge Manager may renumber at release. No open item.

## Context

Each release has its own copy of the guide (the **Version** switch). The Install and first run page of those copies told the reader to download from the rolling `nightly` pre-release and called the program a development build: on the published copies of 0.55.0 and 0.55.1 (checked on `docs-releases`) every release link on that page is the nightly one.

## Decision

1. **One source, two copies.** `build.py` already knows which copy it makes (`--version` and `--tag` for a release, none for latest). The Markdown marks text only the latest copy shows with `<!--latest-only-->`, text only a release's copy shows with `<!--release-only-->`, and uses `@@DOWNLOAD_URL@@` (the release's own page, `releases/tag/app-v<version>`, or `releases/tag/nightly`) and `@@RELEASE_VERSION@@`. The markers are HTML comments, so the source reads as plain Markdown. The install section has the same anchor (`#download`) in both copies, so the pages that link to it work in both.
2. **What the install page says.** Latest keeps the nightly text and also links `https://github.com/OpenChuckCAM/OpenChuckCAM/releases/latest` ("For the newest released version, see the latest release"). A release's copy says it describes that release, links that release's page for the download and for the examples zip, points to the latest copy for the nightly build, and does not call the program a development build. Its note says the release checks are of the program, not of the programs it writes, and that every program is to be checked before it is run on a machine (NFR-12).
3. **The check.** `check.py` fails a release's copy that links `releases/tag/nightly` on any page except the release notes and the print page (which holds them: history belongs there), whose install page calls the program a development build, or that does not link `releases/tag/app-v<version>`. It fails a latest page whose install page lacks the nightly link or the `releases/latest` link; a released copy inside the assembled site is not judged as latest. The release job and its dry run run it through `--release`. In the guide's pull-request job (`.github/actions/user-docs`) a throwaway copy for `0.0.0` is built and checked with `--release-downloads 0.0.0`, so a mistake in the markers fails the pull request rather than the release. The check is Python because it is a guide tool (its CI runs without the Rust toolchain; AGENTS.md).
4. **Published copies stay as they are** (the owner's answer, Q-A A): `docs/releasing.md` says a released copy is never changed, and nothing here is a safety error. The *Development version* release notes carry one line saying the install pages of the guides for 0.55.0 and 0.55.1 link the nightly build and the releases page should be used; it moves into the next release's section.

## Consequences

A release's reader is sent to that release's binaries. The check runs on every pull request that builds the guide, so the trial copy costs one more `build.py` run (mdBook builds the book in about a few seconds; no installs, the tools are cached): estimated under one runner minute per docs pull request, on a job that already runs for such pull requests.

## Verification

Run here: `python3 -m unittest discover -s user-docs/tools/tests` (93 tests; the new ones are `DownloadLinks` in `test_build.py` and the release, latest and trial-copy cases in `test_check.py`), and a real build with mdBook 0.5.4 of the latest copy and a `0.0.0` copy: the release copy's install page links only `releases/tag/app-v0.0.0`, the latest copy links `releases/tag/nightly` and `releases/latest`, no marker is left, and `check.py --release-downloads 0.0.0` passes; the first run of the check on the unedited sources failed on `release-notes.html`, `print.html` and three pages that say "development build" of a screenshot or a past event, which is why the wording rule is only for the install page. Not run here: lychee and the Nu HTML Checker (not installed; they run in CI), `cargo xtask`'s checks beyond `records` and `changelog`, and a real release dry run.
