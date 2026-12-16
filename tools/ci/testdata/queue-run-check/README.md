# Payloads for `tools/ci/queue-run-check.test.sh`

GitHub API answers, cut down to the fields `tools/ci/queue-run-check.sh` reads. The fake `gh` of the test serves them.

| File | What it is |
| --- | --- |
| `pull-request.json` | Pull request 1281, recorded on 15 Dec 2026 (`GET /repos/{repo}/pulls/1281`). |
| `pull-request-run.json`, `pull-request-jobs.json` | The ready `ci.yml` run 49638373017 of that pull request's head `e79e2df`, and its 38 jobs, recorded on 15 Dec 2026. |
| `push-run.json`, `push-jobs.json`, `push-changes.log` | The light `ci.yml` push run 49649420245 on `main` at `17a8c72` (the merge of pull request 1281), its jobs, and five lines of the log of its `Detect changes` job (the line `mode: light` and lines near it), recorded on 15 Dec 2026. |
| `merge-group-run.json`, `merge-group-jobs.json`, `cla-run.json` | **Not recorded.** The merge queue had never run when these were written, so no `merge_group` payload existed. They are the pull request run and its jobs with the run id, the event (`merge_group`), the branch (`gh-readonly-queue/main/pr-1281-<the commit it was built on>`) and the commit (`17a8c72`, the commit on `main`) changed to what a queue run of that pull request is expected to report, and a `CLA` run of the same commit. Replace them with the payloads of the first real queue run ([decision 0764](../../../../docs/decisions/0764-the-merge-queue-is-available.md), OI-2001). |

`expected.txt` is what the script prints for these payloads; `docs/releasing.md`, "Merge queue", shows its checks.
