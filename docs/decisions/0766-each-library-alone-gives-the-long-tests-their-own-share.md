# 0766: Each library alone gives the long tests their own share, and deals the rest by count (issue #1287)

- **Status:** Accepted by the project owner on 16 Dec 2026, relayed (decision 0049). Proposed by lane CI-LIBSHARES on 16 Dec 2026.
- **Date:** 16 Dec 2026.
- **Issues:** [#1287](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1287) (the `Each library alone (windows-latest, share 2 of 2)` job takes 54 min and sets the length of a full run).
- **Requirements:** none changed, and none behind the change: it is CI layout only. No test, golden file or build flag changes; GC-07 and NFR-06 are untouched. `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [decision 0516](0516-ci-architecture.md), option C, item 5 (Each library alone in 2 shares, `openchuck-path` split by nextest's partition, the other three crates in share 2).
- **Open items:** OI-2359 (new: two tests of `openchuck-path` take 21 to 47 min in CI, over the 10-minute rule; the owner's decision). No project schema number, no library version change.

## Context

Issue #1287 asked for the two shares of `Each library alone` to be balanced, and named the cause as share 2 also running `openchuck-types`, `openchuck-post` and `openchuck-gcode`. The measurement (below, and [the evidence folder](../archive/0766-library-alone-shares/)) shows a different cause.

1. **The other three crates are not the cost.** Their 222 tests take 2 to 4 s, and with their builds and every doc test about 0.2 to 0.7 min of a job. Moving them changes nothing.
2. **Two tests are.** In the 10 full runs up to 15 Dec 2026, the job's time is its `openchuck-path` tests (19 to 52 min of a 23 to 58 min job), and two tests set it:

   | Test (`openchuck-path::integration`) | Windows, median | Ubuntu, median | In a workspace Tests share |
   | --- | --- | --- | --- |
   | `adaptive::req_nfr_06_req_gc_07_roughing_adaptive_spacing_is_identical_at_1_2_and_n_threads` | 47 min | 33 min | 21 min |
   | `finishing_links::req_gc_07_req_nfr_06_low_links_are_identical_at_1_2_and_n_threads` | 31 min | 21 min | 14 to 18 min |

   Nextest's `count` partition dealt both to share 2 in 9 of the 10 runs. A share cannot be shorter than its longest test, so no dealing of two shares gets Windows under 47 min while these tests run beside the others.
3. **They were short until 8 Dec 2026.** In the same job on Ubuntu the first took 84 to 136 s up to 7 Dec and 1,092 s from 8 Dec; the second took 13 to 33 s up to 10 Dec (01:27 UTC) and 1,873 s later that day. The job took 10 to 28 min on 6 Nov, 25 Nov and 2 Dec, and 23 to 58 min from 11 Dec. The slowdown is in what the tests generate, not in CI: it follows the changes of 8 to 10 Dec to links between passes and the Thorough gouge check (OI-2343 and OI-2347 record the same cost on real projects). It is outside this change and is raised as OI-2359.
4. **The same two tests set the longest Tests shares** (`Ubuntu / Tests` share 2 of 6, 29 min; `Windows / Tests` share 2 of 8, 26 min, run 49638373017).

Without the two tests, the sum of every `openchuck-path` test's time is about 200 minutes on Windows and 167 on Ubuntu, on runners that run four tests at once: about 50 and 42 minutes of job time to share out, plus about 7 min (Windows) or 3 min (Ubuntu) of set-up and build in each share.

## Decision

1. **Share 1 runs only the long tests.** `tools/ci/library-long-tests.txt` names the tests of `openchuck-path` that take about 10 minutes or more in CI (today the two above). Share 1 of each system runs those and nothing else, so no other test slows them.
2. **The other shares deal the rest by count.** Shares 2 to N run every other test of `openchuck-path`, dealt by nextest's `count` partition into N - 1 parts. The rest is selected by the exact opposite of share 1's filter, so every test is in exactly one share whatever the list says: no line can drop a test. A line that matches no test only costs balance, unless no line matches at all, in which case share 1 has no test and fails (`--no-tests=fail`); `tools/ci/library-share.test.sh` refuses such a line in Fast checks, before the heavy run.
3. **The last share also runs what runs once**: the three small crates, every crate's doc tests, the `cargo hack check` of each library on its own and (Ubuntu) the `cargo publish --dry-run`. It is the shortest share by the measurement.
4. **Windows has four shares and Ubuntu three** (two each before). macOS stays one share, on `main` and on scheduled and manual runs only (0516, option C).
5. **One script holds the layout**, `tools/ci/library-share.sh SHARE SHARES`, with `tools/ci/library-share.test.sh` in Fast checks. The share counts are `LIB_WIN_SHARES` and `LIB_UBU_SHARES` in `tools/ci/main-run-mode.sh`, which writes a system's matrix entries 1 to N from the count, so a share cannot be left out of the matrix.
6. **When the two tests are short again** (OI-2359), empty the list (every share is then a part by count) and try three Windows shares and two Ubuntu shares.

```mermaid
flowchart LR
  L["library-long-tests.txt<br/>(tests of 10 min or more)"] --> F["filter: the listed tests"]
  F --> S1["share 1<br/>the listed tests only"]
  F -- "not (filter)" --> R["the rest of openchuck-path"]
  R -- "count:1/(N-1)" --> S2["share 2"]
  R -- "count:…" --> S3["share …"]
  R -- "count:(N-1)/(N-1)" --> SN["share N<br/>+ types, post, gcode<br/>+ every doc test<br/>+ hack check, publish dry run"]
```

Every crate is still built and tested on its own, one `-p` at a time, and no test or doc test leaves the pull request run.

## Alternatives considered

- **Move the three small crates to share 1, or to a new share** (the issue's first option). They take under a minute; share 2 stays at 54 min.
- **Three shares by count, no list.** Dealt from the measured times: 33, 35 and 24 min on Windows, and the share with the 47-minute test is still bound by it. Four by count: 19, 40, 22 and 20 (both long tests land in one share).
- **Deal every test by measured time** (OI-2028). The better long-term answer for all shares, but it needs a committed table of times and a tool to keep it; one short list does the work here.
- **A list of every test over 100 s, dealt over the shares by time.** Balances a few minutes better on paper, but a share then runs two nextest invocations one after the other and a list of 30 tests goes stale quickly.
- **Shorten or split the two tests here.** They are product tests of the path library; why they grew thirteen and sixty times is a question about the library, not about CI (OI-2359).

## Consequences

- `.github/workflows/ci.yml`: the `libraries-alone` job calls the script; the hack check and the publish dry run move from share 1 to the last share; Fast checks gains the step `Each library alone share logic`. The job's name pattern, its conditions and its entry in `CI required checks` are unchanged: the matrix job fails if any share fails or is cancelled, and `CI required checks` then fails as before.
- `tools/ci/main-run-mode.sh` and its test: the matrix is written from the two counts; the test checks every share 1 to N of each system, once, in the pull request, scheduled and light cases.
- `.gitattributes`: `tools/ci/**` is checked out with LF line ends, because the Windows runner now runs a script there and reads the list.
- `docs/ci-performance.md`: the layout and how to rebalance it.
- **Cost:** three more jobs in a full pull request run (7 library jobs, 4 before), each with its own build of `openchuck-path`'s tests. Estimated 20 to 30 more runner minutes a run (149 before, median of 23 runs; about 175 after), for about 22 minutes off the longest job (51 to about 29 on Windows). The job is on the critical path of a pull request run; after the change the library jobs should finish with the longest Tests shares (26 to 29 min).

Predicted job times, from the per-test medians of the 10 runs (which include the slowdown the two long tests caused the others, so the shares by count should come in under these):

| System | Share 1 (long tests) | Shares by count | Before (median of 23 runs) |
| --- | --- | --- | --- |
| Windows | about 29 min (the 21-minute test plus about 7 min of set-up and build) | 25, 25 and 22 min | 31 and 51 min |
| Ubuntu | about 25 min | 24 and 24 min | 29 and 35 min |

## Verification

Environment: a 4-vCPU Linux container, `main` at `17a8c72`, cargo 1.97.0, cargo-nextest 0.9.154.

- **Measured before** (Actions API and job logs; [evidence](../archive/0766-library-alone-shares/)): the job times of the 23 full runs of 13 to 15 Dec 2026 with all four jobs green (`job-times.tsv`), the phases of each job in the last 10 (`phase-times.tsv`), each test's time over those 10 (`test-times.tsv`), and the two tests' times from 2 to 12 Dec (`slowdown-trace.tsv`).
- **Test counts.** Before: `cargo nextest list -p <crate>` gives 1,391 tests for `openchuck-path` (696 and 695 in the two shares), 89 for `openchuck-types`, 95 for `openchuck-post` and 38 for `openchuck-gcode`: 1,613. After, listing each share's commands (`DRY_RUN=1 tools/ci/library-share.sh K N`, with `nextest run` replaced by `nextest list`): four shares hold 2, 464, 463 and 684 tests (the last is 462 of `openchuck-path` and the 222 of the other crates), three shares hold 2, 695 and 916, one share holds 1,613. Each total is 1,613 with no test twice, and the sorted list equals the list before.
- `bash tools/ci/library-share.test.sh`: passes. It checks, for 1 to 5 shares and for the committed list, an empty list and a list over two binaries, that the long tests run once, the rest is the exact opposite filter in parts 1 to N - 1 once each, the three crates and all four doc-test runs are once and in the last share, and every nextest run has `--no-tests=fail`; that each listed test exists under its binary and module path in `crates/openchuck-path` (read from the sources, with the `mod` blocks the function is written inside; the check's own cases refuse 22 wrong binaries, modules, names and paths that leave out or add a module); and that bad arguments, a line with no test name, a name that is not a test path and a missing list stop the share.
- `bash tools/ci/main-run-mode.test.sh`: all cases pass; the pull request case expects Windows shares 1 to 4 of 4 and Ubuntu 1 to 3 of 3 and no macOS, the scheduled case those plus macOS 1 of 1, the light case macOS only.
- **Not verified here:** the job times after the change. A draft runs no heavy job, so the first full run of the pull request is the measurement; its times go into this section and `docs/ci-performance.md` before the merge. The script has not run on a Windows runner; `tools/ci/check-shares.sh` already runs there the same way.
