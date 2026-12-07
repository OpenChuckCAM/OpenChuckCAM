# Owner check for #777: the first release candidate (`app-v<version>-rc1`)

**For:** the project owner, on GitHub (Actions and Releases pages). **Time:** about 15 minutes of attention, plus the workflow run. **Machine:** none.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

The release workflow can now make a release candidate (PR #1093, decision 0717): a tag `app-v<version>-rc<N>` gives a GitHub **pre-release** with its own archives, and the user guide and crates.io are not published for it. The tests cover the tag gate, the build text ("release candidate N"), the guide tool and the changelog commands. **The candidate path of `release.yml`, `build-archives.yml` and the `user-docs` action has never run on a runner.** Only a real candidate tag proves it, so this is the check. If the plan job misclassifies, `publish-app` would publish a final release for the tag: be ready to delete the release and the tag.

## Before you tag

1. The version's `## <version>` section is written on `user-docs/src/release-notes.md` and merged (`cargo xtask changelog start-release <version>`), as for a release. A candidate needs it too.
2. The tag's version equals the workspace version exactly. Tag the merged commit: `app-v<version>-rc1` (`-rc` then a whole number from 1, no leading zero).

## What to do

1. Push the tag, open **Actions**, **Release**, and watch the run.
2. When it ends, open the run summary and the **Releases** page and tick the table below.

## Expected

| Where | Expected result |
| --- | --- |
| Plan job summary | "Release candidate: 1 (channel prerelease)", "Publishes: true", "Publishes the library family to crates.io: false" |
| Release gate | the `tag` step and the release notes step pass |
| Archives (three builds) | pass; files named `openchuckcam-<version>-rc1-<target>.<ext>` |
| Linux archive | `openchuck-cli --version` shows "release candidate 1" and "Channel: Pre-release"; its README starts "OpenChuckCAM <version> release candidate 1" |
| User guide job | passes; footer reads "Describes OpenChuckCAM <version> release candidate 1 (app-v<version>-rc1, commit ...)" |
| Release page | badge **Pre-release**; title "OpenChuckCAM <version> release candidate 1"; candidate paragraph first in the notes; four files (three archives and `...-rc1-examples.zip`); it does not replace the latest release |
| Publish the release's user guide | **skipped**: no new commit on `docs-releases`, the site's version list unchanged |
| Library jobs and crates.io | not run; nothing published |
| Next nightly's notes | say "Version <version> is being prepared" |

Also not verified before this run: the macOS and Windows builds with the tag set, and the full guide checks (`lychee`, the Nu checker) at a candidate tag.

## Report

Tell me on #777 which rows failed (with the job and step), or "all as expected". If a failure leaves a wrong public page, delete the release and the tag first. Send nothing private.
