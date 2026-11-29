# decision 0719: cross-platform hashes of the evaluators and the mesh queries

Raw evidence for [decision 0719](../../decisions/0719-cross-platform-bit-identity.md) (its *Verification* section). Produced by lane PLATFORM-IDENTITY (issue #695) on 29 Nov 2026 by the test `platform_identity` in `crates/openchuck-path/tests/platform_identity.rs` (commit `lane/platform-identity-695`), run on the GitHub-hosted runners by a throwaway workflow on the never-merged branch `scratch/platform-identity-run` (workflow `platform-identity-probe.yml`; the branch was deleted after the measurements were recorded here, its commits are 1767eb39 and 775f17bf). The runners: `ubuntu-latest` x86-64, `windows-latest` x86-64 (MSVC), `macos-latest` **arm64** (aarch64-apple-darwin). No x86-64 macOS runner exists in the CI.

| File | What it is |
| --- | --- |
| `README.md` | This file. |
| `run-2-default.txt` | Run 46279889541 (commit 775f17bf): the `HASH <arch> <table> <hex>` lines of the default build, per runner, for the 22 tables of the test and the 11 `libm` crate tables. |
| `run-1-platform-built-inputs.txt` | Run 46278376867 (commit 1767eb39): the first fixture, whose pose tables took their ray origins and meshes from the platform's `sin` and `cos`; kept because it shows those pose tables differ, and run 2 shows why. |

Run 2 also ran the build with `parry3d-f64`'s `enhanced-determinism` feature (a `sed` of the workspace manifest in the throwaway run): its 22 lines were identical to the default's on `ubuntu-latest` and `windows-latest`; the macOS step failed on BSD `sed -i` and was not rerun. The `libm` tables are in `run-2-default.txt` under `libm:`; the tables use FNV-1a over the bit patterns of the results, so a hash is a comparison, not a value to read.
