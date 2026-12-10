# 0757: a light run on `main` does not test the tested tree again (lane CISPEED)

- **Status:** Accepted by the project owner on 10 Dec 2026, relayed by the coordinator (decision 0049). Proposed by lane CISPEED on 9 Dec 2026; item 2 built to the owner's ruling Q-057 of 9 Dec 2026 (yes: build Ubuntu, do not run its test shares again), relayed.
- **Number:** 0757, the next free number across `main` (15d629e) and the unmerged branches (0756 the highest). No schema number, no spike.
- **Date:** 9 Dec 2026.
- **Lane:** CISPEED, branch `lane/lane-1220`, from `main` at `15d629e`.
- **Issues:** #1220.
- **Requirements:** none changed. No test, golden file or product build flag changes; GC-07 and NFR-06 are untouched. `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [decision 0358](0358-ci-time-where-it-goes-and-what-to-change.md), Option 4 (what a light run on `main` runs, and when a pull request run counts as green). Builds on [0499](0499-up-to-date-rule-relaxed.md), [0516](0516-ci-architecture.md) and [0745](0745-a-macos-job-no-runner-took-does-not-block-the-merge.md).
- **Open items:** OI-1999 (closed by this record); OI-2346 (new: the after-measurement).

## Context

A push to `main` is light (decision 0358, Option 4) when the pushed commit's git tree is the tree a full, green pull request run tested, read from that run's `tested-tree` artifact. Issue #1220 measured the 29 pushes to `main` of 4 to 8 Dec 2026 (Actions API): 11 full runs (510 to 700 runner minutes each, about 6,800 in all), 13 light (250 to 315 each, about 3,600) and 5 docs only (about 20). Two gaps make `main` repeat tests of a tree a pull request already passed:

1. **A waived macOS job made the run "red".** `tools/ci/main-run-mode.sh` asked for the run conclusion `success`. Under decision 0745 a macOS job that no hosted runner took does not fail `CI required checks`, but the run's conclusion is still `failure`, so the push was full (34b06bdb, run 47428527651).
2. **A light run tests Ubuntu again.** It ran the Ubuntu build and all 6 Ubuntu test shares (about 105 runner minutes and 6 runners for about 20 min) on the tree the pull request run had just passed on Ubuntu. The macOS build, the 2 macOS shares and macOS Each library alone are not repeats: a pull request does not run them (0516, option C).

Of the other full runs, 5 came from a pull request run that tested a stale merge ref (a separate fix, not a CI change) and 5 from a pull request that was behind `main`; those are the first test of the merged tree (0499, item 4) and stay full.

## Decision

1. **Green means `CI required checks` passed.** `light_ok` takes the newest completed `pull_request` run of the head. It counts as green when its conclusion is `success`, or `failure` with that run's `CI required checks` job a success (the 0745 waiver). The job is read from `GET …/actions/runs/{id}/jobs?filter=latest`; no such job, more than one, or an unreadable list means full. The `tested-tree` artifact is written only when that job passed, so it stays the gate; every other check (one merged pull request, the tree, `full=true`) is unchanged.
2. **A light run builds Ubuntu but does not run its test shares** (the owner's ruling Q-057, 9 Dec 2026: yes). Light mode sets the Ubuntu share count to 0, the same path macOS takes on a pull request: the `Ubuntu / Build` job runs (clippy, doctests, examples, and the `main` build cache that pull requests restore, 4 to 8 min), the 6 `Ubuntu / Tests` shares are skipped. `CI required checks` still treats `bt-ubuntu` as due (its count is set) and needs it to succeed; a reusable workflow whose test jobs were skipped by their condition succeeds. Fast checks still run (`cargo audit` and `deny` can change on an identical tree), and so does everything macOS.

   **The risk, named:** a test that passed on the pull request is not run again on the identical tree on Ubuntu, so a flaky Ubuntu test is found only by the nightly full run. Option 4 already accepts this for Windows.
3. **Unchanged.** A merged tree that no pull request run tested (a pull request merged while behind, a stale merge ref, a direct push) still gets the full run. The nightly run is full. Any error while deciding still means full.

## Alternatives considered

- **Keep re-testing Ubuntu.** Costs about 105 runner minutes and 6 runner slots on every light push for no new information on the tree; it catches only flakes.
- **Drop the Ubuntu build too.** Saves 4 to 8 more minutes but lets the Ubuntu `rust-cache` on `main` go stale between nightly runs, so every pull request builds slower; clippy, doctests and examples would also go unchecked on `main`.
- **Accept any `failure` conclusion when the artifact exists.** The artifact already implies the required job passed, but reading the job states the reason and survives a later change to the upload step.
- **Re-run a behind pull request instead of testing on `main`.** Costs more, not less (0499); only a merge queue removes this case (0498, OI-2001).

## Consequences

- `tools/ci/main-run-mode.sh` (`required_ok`, `light_ok`, light mode `ubu=0`) and `tools/ci/main-run-mode.test.sh` (five new cases for item 1; the light outputs case now expects Ubuntu at 0 shares and no Ubuntu Each library alone leg).
- `.github/workflows/ci.yml`: the header, the run-mode step and the build-and-test comments. No job, condition, permission or `needs` entry changes (the `changes` job already has `actions: read`, which the jobs API needs).
- `docs/ci-performance.md`: the "Push to `main`" row of *Where checks run*.
- Expected effect on the sample: item 1 turns about 1 in 11 full runs light (about 350 runner minutes); item 2 saves about 105 runner minutes on every light run (13 of 29 pushes). About 1,750 of 10,400 runner minutes on `main` pushes (17%), about 3,900 (37%) once the stale merge ref fix lands. A light run's wall time stays about 70 min (macOS sets it).

## Verification

- `bash tools/ci/main-run-mode.test.sh` on the branch: all 25 cases pass, including "run failed only on waived macOS jobs → light", "run failed, required job missing → full", "run failed, two required jobs → full", "run failed, jobs unreadable → full", "waived run, but no artifact → full", and the light, scheduled and pull request output cases.
- The CI jobs themselves cannot run here: the first light push after the merge shows `Ubuntu / Build` green, no `Ubuntu / Tests` job and `CI required checks` green.
- **Before:** the issue #1220 sample above (29 pushes, 4 to 8 Dec 2026). **After:** runner minutes and wall time over at least 10 pushes to `main` after the merge (`docs/ci-performance.md`, *Measuring*) are still to be measured (OI-2346).
