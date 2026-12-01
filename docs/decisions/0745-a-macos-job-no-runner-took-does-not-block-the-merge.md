# 0745: a macOS job that no hosted runner took does not fail `CI required checks` (lane CI-HYGIENE)

- **Status:** Proposed by lane CI-HYGIENE on 1 Dec 2026, built to the project owner's ruling Q-MACOS-GATE C of 1 Dec 2026, relayed by the coordinator.
- **Number:** 0745, the next free number across `main` (e591975d) and the unmerged branches (0744 the highest). No schema number, no spike.
- **Open items:** OI-2312 (the first real waiver, and a dry run against run 46691555704's own job data; open).
- **Date:** 1 Dec 2026.
- **Lane:** CI-HYGIENE, branch `claude/lane-ci-hygiene-macos-gate`, from `main` at `e591975d`.
- **Issues:** none filed; the blocked merge of #1054 (relayed by the coordinator).
- **Requirements:** none changed. The change keeps the single required status of decision 0516 working. `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [decision 0516](0516-ci-architecture.md), the rule of the `CI required checks` job: a due job that was cancelled no longer always fails it (below). `docs/ci-performance.md` gains one line in *Where checks run*.

## Context

The `main` branch ruleset requires one status, `CI required checks` (decision 0516; OI-149). That job fails when any job that is due did not succeed. GitHub's Free plan runs at most five macOS jobs at once, and a macOS job that waits too long for a hosted runner is cancelled with the annotation "The job was not acquired by Runner of type hosted even after multiple attempts". Such a job ran no step, so it says nothing about the change. It still failed the aggregate, and GitHub then refused the squash merge (HTTP 405) even when every job that ran was green. Pull request #1054 was blocked this way, and every pull request behind it waited.

## Decision

The owner's ruling Q-MACOS-GATE C: the aggregate treats such a job as non-failing, under narrow conditions, and says so.

1. **What is waived.** A job is waived only when all four hold:
   - its runner labels name macOS (a label starting `macos`);
   - its conclusion is `cancelled`;
   - it ran no step (the jobs API lists no steps);
   - its check run's annotations include "was not acquired by Runner of type hosted".

   A job that ran a step, a cancelled job that did run, and every job on Windows or Linux still fail the aggregate.
2. **A skipped job beside a waived one.** A job that needs a job that never ran is skipped by GitHub: when the macOS Build of `build-and-test.yml` gets no runner, its Tests shares are skipped. A skipped job is let through only in the same `needs` entry as a waived job, and only when every other job of that entry that did not succeed is waived. A skipped entry with no waived job still fails a due check, as before.
3. **How.** Only when a `needs` entry has not passed does the step read this run's jobs (`GET …/actions/runs/{run_id}/jobs?filter=latest`, page by page) and the annotations of each cancelled macOS job with no steps (`GET …/check-runs/{job_id}/annotations`). A job belongs to an entry by its name (`macOS / …` to `bt-macos`, `UI smoke test (…)` to `ui-smoke`, and so on). The job gains `actions: read` and `checks: read`, both read-only.
4. **Any doubt fails.** If the jobs or the annotations cannot be read, nothing is waived and the aggregate fails as before.
5. **Reported.** Each waived job is listed, by name and job id, in the job summary under "macOS jobs waived: no hosted runner took them (decision 0745)". A warning annotation gives the count, so the Merge Manager can keep its ledger.
6. **Unchanged.** The draft rule, the change-detection rule, the "due" rules, and the jobs in `needs` are unchanged. The runner-capacity limit itself is not addressed.

## Alternatives considered

- **Re-run the cancelled macOS jobs until a runner takes them.** This is what the Merge Manager did by hand. It costs a heavy run each time, and the queue stops meanwhile.
- **Drop macOS from the pull request run.** That moves checks off the pull request run, which needs an owner's decision with the risk named (0516). The owner chose to keep them and waive only the jobs that never ran.
- **Waive any cancelled macOS job.** A job cancelled after it started may have been cut off by a hang or a timeout in the change, so it would hide real failures.
- **Detect "not acquired" from `runner_name` or the timing alone.** The annotation is GitHub's own statement of the cause; zero steps alone could also be a job cancelled by a person before its first step.

## Consequences

- **A pull request can merge with no macOS evidence from its own run**, when the macOS legs never got a runner. Its tested tree is then recorded (decision 0358), and the push run on `main` runs light. The light run still builds and tests on macOS (Ubuntu and macOS test shares), so a macOS break shows on `main`'s next run, not at merge.
- **Runner minutes.** None in the normal case. When a due entry has not passed, two or three API calls, a few seconds, inside the existing job. No job is added and none moves.
- **The Merge Manager's ledger** reads the job summary of each merged run for waived jobs.

## Verification

Environment: the lane's cloud container, Linux x86-64, bash 5, jq 1.7.

- **Dry run of the step itself** (the harness and cases are in [docs/archive/0745-macos-not-acquired-waiver/](../archive/0745-macos-not-acquired-waiver/)). A harness takes the step's script from `.github/workflows/ci.yml` (by YAML, unchanged) and replaces only `gh` with a stub serving fixture JSON in the jobs API's shape. Twelve cases give the expected result:
  1. all jobs green: passes, with no API call;
  2. the macOS UI smoke leg cancelled, no steps, not acquired: **passes**, and the job is listed;
  3. the same with another annotation ("The operation was canceled."): fails;
  4. the same after three steps: fails;
  5. the Windows UI smoke leg cancelled, no steps, not acquired: fails;
  6. the macOS Build not acquired, its four Tests shares skipped: **passes**, and the Build is listed;
  7. one macOS share not acquired and another failed: fails;
  8. the API unreadable: fails;
  9. the Linux UI smoke leg failed and the macOS leg not acquired: fails;
  10. two entries each with a not-acquired macOS leg, over two pages of jobs: **passes**, and both are listed;
  11. a due macOS entry skipped with no waived job: fails;
  12. a draft: fails, as before.
- **Checklist of `docs/ci-performance.md`.** `tools/ci/main-run-mode.test.sh` passes. The new permissions are read-only. No job is added or moved; Windows is unchanged. The YAML parses.
- **Not verified here.**
  - The real API shape of a not-acquired job (that `steps` is empty and the annotation text is as above): the lane's session has no API access to the repository. A dry run against run 46691555704's job data, which the coordinator or Merge Manager provides, is OI-2312.
  - A real run of the changed step: the pull request's own ready run, and the first real waiver on any later run (OI-2312).
