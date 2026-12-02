# Decision 0745: dry run of the macOS waiver

Raw evidence for [decision 0745](../../decisions/0745-a-macos-job-no-runner-took-does-not-block-the-merge.md), Verification.

- `dry_run.py`: takes the `Check the required jobs` step from `.github/workflows/ci.yml` as it is, and runs it with `gh` replaced by a stub. The stub serves the fixture's jobs (in the jobs API's shape, page by page) and annotations. It prints the step's output, its exit code and the number of API calls.
- `cases/*.json`: the seventeen cases the record lists. Cases 13 and 14 are the jobs of runs 46691555704 and 46681016209, as the Merge Manager read them on 1 Dec 2026; their `source` field says so. In each, `needs` is the `needs` context, `jobs` or `pages` the run's jobs, `annotations` the check-run annotations by job id, and `expect` the exit code the step must give.

Run all seventeen from the repository root:

```
for f in docs/archive/0745-macos-not-acquired-waiver/cases/*.json; do
  python3 -I docs/archive/0745-macos-not-acquired-waiver/dry_run.py .github/workflows/ci.yml "$f" | tail -1
done
```

Produced on branch `claude/lane-ci-hygiene-macos-gate` (lane CI-HYGIENE, 1 Dec 2026): all seventeen gave their expected exit code.
