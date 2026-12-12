# decision 0719: cross-platform hashes of the evaluators and the mesh queries

Raw evidence for [decision 0719](../../decisions/0719-cross-platform-bit-identity.md) (its *Verification* section). Produced by lane PLATFORM-IDENTITY (issue #695) on 29 Nov 2026 by the test `platform_identity` in `crates/openchuck-path/tests/platform_identity.rs` (commit `lane/platform-identity-695`), run on the GitHub-hosted runners by a throwaway workflow on the never-merged branch `scratch/platform-identity-run` (workflow `platform-identity-probe.yml`; the branch is deleted once the record is settled; its commits are 1767eb39 and 775f17bf). The runners: `ubuntu-latest` x86-64, `windows-latest` x86-64 (MSVC), `macos-latest` **arm64** (aarch64-apple-darwin). No x86-64 macOS runner exists in the CI.

| File | What it is |
| --- | --- |
| `README.md` | This file. |
| `run-2-default.txt` | Run 46279889541 (commit 775f17bf): the `HASH <arch> <table> <hex>` lines of the default build, per runner, for the 22 tables of the test and the 11 `libm` crate tables. |
| `ci-runs-2026-12-10.txt` | The `PASS` lines of the three `platform_identity` tests in ordinary CI runs on 10 Dec 2026, once the test was on `main`: macOS arm64 and Ubuntu x86-64 in run 48454334486 (push to `main` at 4b491a23), Windows x86-64 in run 48462911724 (a pull request run whose history contains 4b491a23; a push to `main` runs no Windows tests). Copied from the job logs by the issue #695 follow-up, cited in the record's *Verification*. |
| `release-binary-2026-12-10.txt` | The shipped Linux binary of the nightly of 9 Dec 2026 (commit 15d629e9, release build) regenerating the example baluster project in the developer container, whose glibc differs from the runner's: its program differs from `testdata/golden/examples/baluster_makera-z1.nc` only in the masked version line. The command, the output, the diff and the SHA-256. |
| `run-1-platform-built-inputs.txt` | Run 46278376867 (commit 1767eb39): the first fixture, whose pose tables took their ray origins and meshes from the platform's `sin` and `cos`; kept because it shows those pose tables differ, and run 2 shows why. |

Run 2 also ran the build with `parry3d-f64`'s `enhanced-determinism` feature (a `sed` of the workspace manifest in the throwaway run): its 22 lines were identical to the default's on `ubuntu-latest` and `windows-latest`; the macOS step failed on BSD `sed -i` and was not rerun. The `libm` tables are in `run-2-default.txt` under `libm:`; the tables use FNV-1a over the bit patterns of the results, so a hash is a comparison, not a value to read.
