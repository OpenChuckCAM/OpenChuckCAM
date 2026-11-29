# 0716: The versioned user guide and the documentation release gate have run on two releases (NFR-19, NFR-11; issue #709; lane DOCS-GUIDES)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane DOCS-GUIDES on 29 Nov 2026.
- **Date:** 29 Nov 2026.
- **Requirements:** NFR-19 (the user guide is versioned and checked, P2), NFR-11 (documentation, P2).
- **Builds on:** [decision 0400](0400-user-documentation-site.md) (section V, the versioned site; section R, documentation as a release gate).
- **Open items:** OI-1523 and OI-1526 (closed by this record); OI-2288 (the owner's check of the version switch on the live site), opened and closed on 29 Nov 2026.
- **Number:** 0716, taken on 29 Nov 2026 (`main` at `d9fd5ddb` and every unmerged branch held decision 0714 as the highest; 0715 is held locally by lane WORDING-DOCS).

No code, workflow or project schema change. This record only states what the two application releases already proved.

## Context

OI-1523 (the versioning of the guide) and OI-1526 (documentation as a release gate) were opened on 31 Oct 2026 and kept open until a release had run them. Issue #709, written on 9 Nov, still said the release half had not run. Since then application releases 0.55.0 (22 Nov) and 0.55.1 (26 Nov) have been published.

## Decision

1. **OI-1526 is closed.** The gate (the checklist in `docs/releasing.md`, the verification plan's section 9 criterion and the release workflow's `docs` job) ran on a release: both application releases passed it.
2. **OI-1523 is closed.** The release half ran twice; the site was assembled from `latest/` and both fixed versions without error, and the owner checked the live site (item 3).
3. **OI-2288 was opened for the owner's check of the live site and is closed:** the owner checked the live published site in a browser on 29 Nov 2026 and found the version selector as expected. This session could not reach the site (the network policy refused the host when it was tried), so the owner's check is the evidence.
4. Issue #709 was closed by the owner after that check, not by a pull request.

## Verification

Environment: `main` at `d9fd5ddb`, `docs-releases` at `e14c6364`, 29 Nov 2026; read-only, nothing was run on a release again.

Verified:

- **The release workflow ran the guide's gate on both releases.** Run 8 (tag `app-v0.55.0`, 22 Nov) and run 13 (tag `app-v0.55.1`, 26 Nov) of `release.yml` finished with success. In run 13 the jobs *Release gate*, *User guide for the release* (the `docs` job: build and check, including the checks the checklist marks as checked), *Check the archives*, *Publish the application release* and *Publish the release's user guide* all succeeded, in that order (the program release is published before its guide, as `docs/releasing.md` says).
- **Each release's fixed guide is on `docs-releases`.** The branch holds `README.md`, `v0.55.0/` and `v0.55.1/`, each with a `MANIFEST.sha256` and a built guide; its two commits are the bot's "User guide for app-v0.55.0" and "User guide for app-v0.55.1".
- **The site assembles with the versions.** `python3 user-docs/tools/assemble.py site --latest <development build> --releases <docs-releases checkout> --out <dir>` finished with "Assembled latest and 2 released versions". It checks each version against its manifest, so both manifests were valid. `versions.json` lists *latest*, 0.55.1 (the newest release) and 0.55.0; the root page links to `v0.55.1/`; the pages of `latest/` carry the version switch and a link to `versions.html`.

Verified by the owner on 29 Nov 2026 (browser check, relayed by the coordinator): the live site's version selector is as expected (OI-2288). This session did not see the live site.

Not verified:

- Whether the release workflow's `docs` job would catch a stale page in a release whose checklist items were not ticked: only the two successful runs were read, and no failing release exists to read.

## Not chosen

A dry-run command in xtask that builds a version's guide without publishing. Both releases already ran the real path, and the workflow's own dry run (`dry_run` ticked) does the same checks, so a second way to run them would be a second thing to keep right.
