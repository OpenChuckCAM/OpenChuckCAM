# 0764: The merge queue is available: a light run on `main` after a queue merge, a first-run check, and the ruleset settings (NFR-06; issue #1288; supersedes in part decision 0499)

- **Status:** Accepted by the project owner on 16 Dec 2026, relayed (decision 0049).
- **Date:** 16 Dec 2026.
- **Issue:** [#1288](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1288) (get the merge queue ready to enable).
- **Requirements:** none changed. No test, golden file or product build flag changes; GC-07 and NFR-06 are untouched. `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Supersedes in part:** [0499](0499-up-to-date-rule-relaxed.md): its statement that a merge queue is not available here, and its item 2 (the queue steps are withdrawn). Its items 1 and 3 to 5 stand until the owner enables the queue (item 1 below).
- **Amends:** [0358](0358-ci-time-where-it-goes-and-what-to-change.md), Option 4, as amended by [0757](0757-a-light-run-on-main-does-not-test-the-tested-tree-again.md) (which run's tested tree makes a push to `main` light), and [0498](0498-merge-queue.md) (its consequence "Main after a merge" no longer holds; a queue run now also runs the numbering checks).
- **Builds on:** [0498](0498-merge-queue.md) (CI on `merge_group`), [0745](0745-a-macos-job-no-runner-took-does-not-block-the-merge.md) (the macOS waiver), [0516](0516-ci-architecture.md) (what a pull request run tests), [0130](0130-register-checks.md) and issue #1254 (numbers taken once).
- **Open items:** OI-2001 reworded (no longer deferred: its trigger is now the ruleset change that enables the queue, then the first queued pull request). None added, none closed. No project schema number, no library version change.

## Context

Decision 0498 made `ci.yml` and `cla.yml` run on `merge_group`. Decision 0499 then withdrew the steps that enable the queue, because GitHub does not offer one on a personal-account repository. The repository is now owned by an organisation, so the queue can be enabled by a change to the ruleset "Main branch protection", which only the owner makes. Nothing in the `merge_group` paths has run yet.

Two gaps were known (issue #1288):

1. After a queue merge, the push run on `main` would be a full run. `tools/ci/main-run-mode.sh` looked only at the run of the merged pull request's head, and that run tested the pull request merged with the `main` of its own time, which is not the tree the queue builds on top of a newer `main`. The queue had already tested the pushed tree, so the full run would repeat it (510 to 700 runner minutes against 250 to 315 for a light run, issue #1220).
2. The `merge_group` paths were checked only by reading (OI-2001), and there was no tool to check the first queue run.

Reading the workflow for this record found a third: the numbering checks of issue #1254 did not run on a queue commit (item 4).

GitHub's documentation is not readable from the session that wrote this record, so what GitHub's queue does is stated here as understood and listed under *Not verified*. Every such assumption fails safe: if it is wrong, the push run on `main` is full, as it is today.

## Decision

1. **The queue is available; the owner enables it.** The settings are in `docs/releasing.md`, "Merge queue", and are the ones in issue #1288: merge queue required, squash, build concurrency 1 for the first queued pull request and 3 after it, group size 1, ALLGREEN, 60 minutes, `CI required checks` the only required check, `CodeRabbit` off the required list, and an administrator able to bypass. **Until the queue is on**, decision 0499 items 1 and 3 to 5 govern: "Require branches to be up to date" stays cleared and the Merge Manager merges one pull request at a time. **When the queue is on**, the queue orders the merges and tests each on top of the ones ahead of it; "Require branches to be up to date" stays cleared (the queue builds on the current `main`, so the rule has nothing left to do); decision 0498 item 6 applies (a ready, green pull request is added to the queue; nobody merges `main` into a branch to catch up). This record changes no ruleset.

2. **A push to `main` is light when the queue's run of the pushed commit tested its tree.** `main-run-mode.sh` asks for the newest completed `ci.yml` run with event `merge_group` on the pushed commit. The push is light when that run is green (its conclusion is `success`, or `failure` with its `CI required checks` job a success, the 0745 waiver, as in 0757), its `tested-tree` artifact names the pushed commit's tree, and the artifact says `full=true`. If that does not hold, the run of the merged pull request's head is tried as before (0358, 0757), so a merge outside the queue is treated as it is today. Any error, and any merged tree that no run tested, still means a full run. A light run is what 0757 defines: Fast checks, the Ubuntu build without its test shares, and the macOS build, tests and Each library alone, which neither a pull request run nor a queue run executes.

   The queue's run is found by the commit alone, not through the pull request: a run of this repository's `ci.yml` on that exact commit, with its required checks green, is the evidence, whichever pull requests the commit holds.

3. **A queue run records its tested tree.** The two steps at the end of `CI required checks` that write and upload `tested-tree` now run on `merge_group` as on a ready pull request: only after the required-jobs step passed, with `full=true` only when the code jobs were due.

4. **A queue run checks the numbers against the entries ahead of it.** `cargo xtask numbering` and `cargo xtask accepted` (Fast checks) ran on a pull request and on a push, not on `merge_group`. Two pull requests that each took the same decision record number, open item ID, schema number or version pass alone, and the second one's queue commit merges cleanly on top of the first; the duplicate would have reached `main` and failed the push run there. They now run on `merge_group`, against `merge_group.base_sha`, the commit the queue commit was built on, which holds every entry ahead of it. `cargo xtask accepted` compares the queue commit with it. `cargo xtask numbering --queue-ref <queue branch> --before <base_sha>` does not, because the queue commit hides one case: when an entry ahead raised a schema number or the version to the value this pull request also chose, the queue commit and the commit it was built on hold the same value, and nothing looks raised. So it checks the queued pull request at its own head, as the pull request's own run did, with the commit the queue commit was built on as the target. It reads the pull request number from the queue branch name and fetches `refs/pull/<number>/head`; a branch name it cannot read, a head it cannot fetch or a missing base commit fails the step and never passes it. A raise of one step from the entry ahead still passes. This is the check the Merge Manager makes by hand before each merge today (`docs/releasing.md`). It adds a check to the queue run and removes none.

5. **`tools/ci/queue-run-check.sh` checks a queue run.** Given the id of a `merge_group` run of `ci.yml`, it prints each job's conclusion beside the same job of the pull request's own run (the newest completed run of the queued pull request's head, or a run id given as a second argument) and checks: the event is `merge_group`; the run is completed; `Detect changes` and `CI required checks` succeeded on the queue commit; no job was cancelled; the queue run ran and skipped exactly the jobs the pull request run did; `CLA signatures` succeeded on the queue commit. It then notes whether `main` was moved to the queue commit and whether the push run there was light or full, read from the `mode:` line in the log of that run's `Detect changes` job (unknown when the log cannot be read; never guessed from which jobs ran). It reads only; it exits 0 when every check passes, 1 when one fails and 2 when something could not be read. It is a shell script beside `main-run-mode.sh`, not an xtask command (the rule of decision 0678), because issue #1288 asks for it there, it needs only `gh` and `jq`, and the owner runs it from any clone without building the workspace.

6. **The `merge_group` paths, read again** (issue #1288, item 3). No fault was found in the four points the issue names:

   | Point | Where | Finding |
   | --- | --- | --- |
   | `Detect changes` takes both filters against `merge_group.base_sha` | `ci.yml`, steps `filter` and `heavy` | Both have `base: ${{ github.event.merge_group.base_sha }}`. Empty on every other event, which is the action's default. |
   | `CI required checks` passes only if every due job passed | `ci.yml`, job `required` | The draft test reads an empty value on `merge_group` and does not fire. Every job in `needs` is checked; the fuzz smoke and the user guide are due on `merge_group` as on a pull request; the build and test layout is the pull request's (`main-run-mode.sh`, and a new test compares the two outputs). The only waiver is 0745's. |
   | `CLA signatures` passes at once | `cla.yml` | On `merge_group` the job runs one `echo` step and skips the action. |
   | The concurrency group is the run id | `ci.yml` and `e2e.yml` | `github.event_name == 'pull_request' && github.ref \|\| github.run_id`, with `cancel-in-progress` true only on a pull request. A queue run is never cancelled or replaced by a pull request push. |

   What was changed is items 3 and 4 above, and the comments that said the queue is not used.

7. **`CodeRabbit` leaves the required list when the queue is enabled** (0498 item 5, unchanged): it reports on the pull request head, and it is not verified to report on a queue commit, so the queue would wait for it until the 60 minutes ran out. The rule that no pull request is queued without a CodeRabbit review of its final head stays a process rule.

```mermaid
flowchart TD
    A[Ready pull request, CI required checks green on its head] --> B[Added to the merge queue]
    B --> C[GitHub builds the queue commit: the pull request squashed on main and on the entries ahead]
    C --> D[ci.yml runs on merge_group: the jobs of a ready pull request run, plus the numbering checks: the pull request's own head against base_sha]
    D -->|CI required checks fails or 60 minutes pass| E[Entry removed from the queue; main unchanged]
    D -->|CI required checks passes| F[tested-tree artifact: the queue commit's tree, full=true]
    F --> G[GitHub moves main to the queue commit]
    G --> H[Push run on main: main-run-mode.sh]
    H --> I{A green, full merge_group run of the pushed commit tested its tree?}
    I -->|yes| L[Light run: Fast checks, Ubuntu build, macOS build and tests]
    I -->|no| J{The merged pull request's head run tested the pushed tree?}
    J -->|yes| L
    J -->|no, or any error| K[Full run]
```

## Not verified

None of these could be run or read from GitHub's documentation here. The first queued pull request settles them (OI-2001), and `queue-run-check.sh` reports on each one it can see.

- That GitHub moves `main` to the queue commit itself, so the pushed commit has the sha the `merge_group` run tested. If `main` gets a new commit instead, no queue run is found for it and the push run is full. The script's note "the queue commit is on main" shows which it is.
- That the workflow runs API finds a `merge_group` run by `event=merge_group&head_sha=<queue commit>`, and that the run's branch is `gh-readonly-queue/main/pr-<number>-<base sha>` (the script reads the pull request number from it; a run id can be given instead).
- That `merge_group.head_ref` is that branch name and that `refs/pull/<number>/head` can be fetched in the run without credentials (the repository is public; the fetch was tried from a clone here, not in a queue run). If either is wrong the numbering step fails, and the entry leaves the queue; it does not pass.
- That `dorny/paths-filter` diffs against a base sha on a `merge_group` event (0498).
- That `actions/checkout` with `fetch-depth: 0` leaves `origin/main` in a queue run's clone, which `cargo xtask accepted` needs. Without it that check prints that the records are not compared and passes, which is today's behaviour on a queue run. The numbering check needs the commit the queue commit was built on instead, and fails without it.
- When several entries merge at once, `main` may move past more than one queue commit in one push. The push run is then of the last commit, whose queue run tested the tree with every entry before it; the earlier commits get no push run of their own.
- Whether `CodeRabbit` can stay a required check (item 7).

## Alternatives considered

- **Leave the push run full after a queue merge.** Safe, and what 0498 left for later: it repeats on Windows and Ubuntu what the queue just ran on the same tree, on every merge.
- **Find the queue's run through the pull request** (its number and the queue branch name). More calls and one more thing GitHub could report differently; the commit is the stronger link, and it also covers a queue commit that holds more than one pull request.
- **Skip the push run after a queue merge.** The macOS tests run nowhere before the merge (0516, option C), and the `main` build caches that pull requests restore are written by this run.
- **Run macOS tests in the queue run and nothing on the push.** Adds the macOS queue time (the longest, `docs/ci-performance.md`) to every entry's wait and to the 60-minute limit.
- **Write the check as an xtask command.** It would need the workspace built to read two API answers; see item 5.
- **Leave the numbering checks to the push run.** Then a duplicate number reaches `main` and turns it red, which the queue exists to prevent.

## Consequences

- `tools/ci/main-run-mode.sh` (`tree_tested`, `pull_request_tested`, `light_ok`) and `tools/ci/main-run-mode.test.sh` (15 new cases and one output comparison).
- New: `tools/ci/queue-run-check.sh`, `tools/ci/queue-run-check.test.sh` and the payloads in `tools/ci/testdata/queue-run-check/`. Fast checks run the test (one new step, under a second; no new job).
- `.github/workflows/ci.yml`: the tested-tree steps and the numbering and accepted steps also run on `merge_group`, the numbering step with `--queue-ref`; comments. `xtask/src/numbering.rs` and `xtask/src/main.rs`: `cargo xtask numbering --queue-ref`. `.github/workflows/cla.yml`: a comment. No job, permission or `needs` entry changes, and the list of jobs `CI required checks` requires is unchanged.
- `docs/releasing.md`: "Up-to-date rule relaxed" becomes "Merge queue", with the settings, the rules before and after the queue is enabled, and the first-run checks with the script's expected output. `docs/ci-performance.md`: the "Push to `main`" row. Decisions 0498 and 0499 get a pointer line. OI-2001 is reworded.
- **Cost when the queue is on:** each merge costs one more full pull-request-style run (the queue's), and the push run after it becomes light instead of full, about 250 to 400 runner minutes less per merge on the figures of issue #1220. Before the queue is on, nothing changes except one more API call in the push run's `Detect changes`.
- **Risk:** as 0757 names it. A test that passed in the queue run is not run again on the identical tree on Windows and Ubuntu; a flaky test is found by the nightly full run.

## Verification

- **Environment:** a Linux container, bash 5, jq, zip; branch from `main` at `17a8c72`.
- `bash tools/ci/main-run-mode.test.sh`: 41 cases pass. The new ones were written first and three failed before the change ("queue merge, the queue run tested the tree", "queue merge, no pull request found", "queue run failed only on waived macOS jobs"). They cover a match, no queue run with a squash merge whose tree differs, a queue run that tested another tree, was not full, failed, was cancelled, has not finished or has no artifact, API errors, a run of another commit, and that a `merge_group` run has the outputs of a pull request run.
- `bash tools/ci/queue-run-check.test.sh`: 33 cases pass: the payloads as they are (the output equals `testdata/queue-run-check/expected.txt`, and `docs/releasing.md` shows its checks), one case per check that must fail, the notes after the merge, and what cannot be read.
- `cargo test -p xtask queue`: two tests pass, written before the code. One reads the pull request number from queue branch names and refuses other refs. The other builds a repository where two pull requests raise the project schema from 31 to 32: the queue commit against the commit it was built on finds nothing, the pull request's own head against that commit finds "project schema 32 is already taken", a pull request that raises it to 33 passes, and a ref that is not a queue branch, a pull request that cannot be fetched and a missing `--before` are errors. `cargo xtask numbering --queue-ref refs/heads/gh-readonly-queue/main/pr-1289-abc --before origin/main` fetched this pull request's head from GitHub and passed.
- **The payloads.** The pull request run (49638373017, pull request 1281, 38 jobs) and the light push run on `main` (49649420245) are recorded from the Actions API on 15 Dec 2026. **No `merge_group` run has ever existed**, so the queue run payload is not recorded: it is the pull request run with the id, event, branch and commit changed to what a queue run is expected to report (`tools/ci/testdata/queue-run-check/README.md`). The first real queue run replaces it (OI-2001).
- **Not run:** any `merge_group` run, the changed `ci.yml` steps on that event, and the script against the live API for a queue run. The workflow files parse as YAML.
