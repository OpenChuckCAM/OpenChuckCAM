# 0719: Cross-platform bit identity on the release platforms: what is identical, what is not, and the golden-file policy (lane PLATFORM-IDENTITY; issue #695; OI-28, OI-64, OI-75)

- **Status:** Accepted by the project owner on 29 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane PLATFORM-IDENTITY. The owner chose option B on 29 Nov 2026 (relayed, decision 0049). Questions 1 (macOS means the arm64 runner; Intel macOS support is removed) and 2 (`libm` pre-approved on a trigger, below) were answered the same day; OI-2290 stays open as the trigger. The verification plan's policy 7 is not edited by this record.
- **Date:** 29 Nov 2026.
- **Lane:** PLATFORM-IDENTITY, `lane/platform-identity-695` (milestone 2026.2).
- **Issue:** #695 (narrowed by the owner to the x86-64 platforms the release ships; arm64 is #1020, milestone 2027.1).
- **Requirements:** GC-07 and NFR-06 (the same project, post and software version give identical G-code), NFR-08 (golden files), NFR-14 (a dependency outside the selection needs a recorded justification).
- **Amends:** nothing yet. If accepted with option A or the wording of item 4, it adds to verification plan section 2, policy 7.
- **Numbers:** takes 0719 and OI-2290 (the coordinator's allocation, checked 29 Nov 2026 against `main` and the pushed branches). No project schema number.

## Context

Decision 0113 (OI-319) made the toolpath's *choices* immune to last-bit noise, and the three blisk programs and the reference goldens have matched byte for byte on Linux, Windows and macOS since. Three items stayed open: OI-28 (goldens that depend on kernel tessellation), OI-64 (whether parry3d-f64's results are bit-identical across platforms) and OI-75 (whether the pure-Rust evaluators are). Nothing on `main` measured them: there was no pose hash and no evaluator table.

**Which runners the CI really covers.** `ubuntu-latest` is x86-64 Linux, `windows-latest` is x86-64 (MSVC), and **`macos-latest` is arm64** (the build, release and UI-smoke jobs name `aarch64-apple-darwin` for it). No leg runs x86-64 macOS. The release ships `x86_64-unknown-linux-gnu`, `x86_64-pc-windows-msvc` and `aarch64-apple-darwin`. Every "macOS" result below is therefore an arm64 result. A pull request builds on macOS but runs no macOS test shares; those run on a push to `main` and on scheduled and manual runs.

## What was measured

`crates/openchuck-path/tests/platform_identity.rs` hashes (FNV-1a over the bit patterns of every result) 22 tables: the platform's `sin`, `cos`, `sin_cos`, `tan`, `acos`, `asin`, `atan2`, `hypot`, `exp`, `ln`, `powf` and `sqrt` over fixed sweeps; the closed-form radius evaluators of the five standard parts; and parry3d-f64 `cast_ray` and `project` queries on three prism meshes (circle, ellipse, concave star) whose vertices, ray origins and directions are built from `+ - * /` and `sqrt` only (a rational circle), so any difference is the queries' own. Raw evidence and run ids: [docs/archive/0719-cross-platform-hashes/](../archive/0719-cross-platform-hashes/README.md).

| Group | Ubuntu x86-64 | Windows x86-64 | macOS arm64 |
| --- | --- | --- | --- |
| `sqrt`; correctly rounded arithmetic | baseline | identical | identical |
| parry3d-f64 `cast_ray` and `project` (libm-free inputs), default build | baseline | identical | identical |
| the same with parry's `enhanced-determinism` feature | identical to default | identical to default | not run (a `sed` error in the throwaway step) |
| std `sin`, `cos`, `sin_cos`, `tan`, `acos`, `asin`, `atan2`, `hypot`, `exp`, `ln`, `powf` | baseline | **all 11 differ** | **all 11 differ** (and differ from Windows) |
| part evaluators that call them (helical groove) | baseline | differs | differs |
| part evaluators that use only `sqrt` and arithmetic (cylinder, cone, sphere, ruled hyperboloid) | baseline | identical | identical |
| the `libm` crate 0.2.16, the same 11 sweeps | identical on all three, and in the developer container | identical | identical |

Also: the first fixture, whose pose inputs came from the platform's `sin` and `cos`, gave different pose hashes on Windows and macOS. Run 2 shows those came from the inputs and not from parry. And the developer container and the `ubuntu-latest` runner differ in `hypot` alone (two glibc builds), so even Linux is not identical between libc builds: the baseline is the CI runner's, not a developer's.

## Findings

1. **OI-64: parry3d-f64's ray and projection results are bit-identical on Ubuntu x86-64, Windows x86-64 and macOS arm64**, with and without `enhanced-determinism` where run (Ubuntu, Windows). The feature changes nothing for these queries. It is not needed for them.
2. **OI-75: the evaluators that use only correctly rounded operations are bit-identical; the ones that call the platform's transcendental functions are not**, on any of the three, and between two Linux libc builds for `hypot`. The pure-Rust `libm` crate gives the same bits on every runner.
3. **OI-28: no golden today depends on kernel tessellation.** STEP accuracy tests use the independent exact-face checker (OP-23), not goldens, so a tolerance mode would have no user.
4. **GC-07 holds in practice** for the G-code (the goldens match on all three runners, decision 0113), because the choices are tie-robust. What is not identical is the last bit of intermediate evaluator values. A change that puts a choice on a rounding tie again would break GC-07 on one platform first.

## Options for the golden-file policy

- **A. Enforce bit identity with libm.** Route every `sin`, `cos`, `tan`, `acos`, `asin`, `atan2`, `hypot`, `exp`, `ln` and `powf` in the library family and the evaluators through the `libm` crate (and keep parry as is). *Proves:* the same bits for the evaluators on every platform and libc, by construction; removes the rounding-tie risk of 0113's *What stays noise-sensitive*. *Costs:* Linux's own results move, so every golden is re-blessed; `libm` is outside the crate selection (NFR-14 justification; licence MIT/Apache); some functions are slower; the guarantee holds only for calls that go through it.
- **B. Keep exact-text goldens and the tie-robust choices; guard with the hash test; record the policy.** The libm-free tables must match on every runner (a failure is a real parry or arithmetic difference); the platform-maths tables are reported against the `ubuntu-latest` baseline; a per-platform golden is allowed only with a recorded reason (verification plan policy 7). *Proves:* what the CI sees today, and detects a future change in parry or the toolchain. *Costs:* no change to the product; the evaluators' last bits remain platform-dependent.
- **C. A tolerance on non-analytic faces.** Not adopted: no golden needs it (finding 3). Revisit at the first tessellation-dependent golden.

**Chosen by the owner (relayed, 29 Nov 2026): B.** A stays the fallback. Under B nothing is changed in the product; the test and this record are the deliverable.

## Decision

1. Adopt option B: the hash test stays in `crates/openchuck-path/tests/platform_identity.rs`, with the `ubuntu-latest` runner's values as its baseline; its libm-free tables fail on any runner that differs.
2. State in the verification plan (when the owner agrees to edit it) that the release platforms are Linux x86-64, Windows x86-64 and macOS arm64, that bit identity of G-code is checked by the goldens on all three, and that evaluator values through the platform's `libm` are not promised to be bit-identical.
3. Option C is not adopted. Option A is the recorded fallback if a golden ever differs between platforms again.
4. OI-64 and OI-28 are closed and OI-75 is narrowed to the evaluators that use std transcendentals, in the same pull request, on the owner's choice of B (29 Nov 2026, relayed). The `libm` crate for those evaluators is not adopted unless the owner says so or the guard shows a real difference in a golden.

## Owner questions (parked, one at a time)

1. (Answered 29 Nov 2026, relayed: option A.) "macOS" in this policy means the arm64 runner the CI has, and the owner removed Intel macOS support (decision [0731](0731-intel-macos-dropped.md)): the macOS build is Apple silicon only. No Intel macOS leg is added and x86-64 macOS is not measured, by decision, not by omission.
2. (Answered 29 Nov 2026, relayed: option A, on a trigger.) The `libm` crate is **pre-approved for the differing operations only** (entry arcs, lead angles, `a_facing`, the kinematics' `sin_cos`, as needed) **if the platform guard ever shows a real golden difference between the runners**. It is **not adopted now**: policy B stands and there is no code change. If the guard fires, the lane or its successor tells the coordinator first, writes the NFR-14 justification (`libm` is outside the crate selection) and a decision record for the owner to accept, and re-blesses only the goldens that depend on those operations.
3. (Answered 29 Nov 2026: B.) The wording of decision item 2 in the verification plan still needs the owner's agreement before that document is edited; this change does not edit it.

## Verification

- **Commands.** `cargo test -p openchuck-path --test integration platform_identity -- --nocapture` on Linux x86-64 (developer container, then the runners). Results in the table above; raw lines in the archive folder.
- **Environment.** Runs 46278376867 (commit 1767eb39) and 46279889541 (commit 775f17bf) on the throwaway branch `scratch/platform-identity-run`, rust 1.97.0 (the repository's pin), debug build, one test thread.
- **What the fixture proves and does not.** It proves bit identity of the platform's `std` maths, the `libm` crate and parry3d-f64's `cast_ray` and `project` at fixed inputs, on the three runners. It does not prove whole-program output (the goldens cover that, decision 0113), other meshes, other parry calls, or any other platform.
- **Not verified.** macOS here means arm64: x86-64 macOS was not measured (Intel macOS support is removed, by the owner's decision of 29 Nov 2026), and the macOS arm64 run of the `enhanced-determinism` variant was **not run** (a BSD `sed -i` error in the throwaway step; the answer to OI-64 does not depend on it); the macOS arm64 run of the `enhanced-determinism` variant; Windows or Linux on arm64 (issue #1020); whether routing the library through `libm` keeps the goldens' bytes on Linux (it would change them; not tried).
- **Tests.** `platform_identity::req_gc_07_req_nfr_06_evaluator_and_pose_hashes_match_the_committed_ones` and `req_gc_07_hashes_are_repeatable`; both run in under 2 s uninstrumented; no long-running test. The test adds no product code, so there are no new product lines to cover.
- **Platform-maths differences in CI (review Minor of #1072, issue #1106).** A passing test's output is hidden by `cargo nextest run`, so a `DIFFERS` line for a report-only table did not show in CI. The test now also writes the tables that differ, with the architecture, to the file `GITHUB_STEP_SUMMARY` names, which GitHub Actions shows on the run's summary page; outside Actions nothing is written, and the test still passes (option B). Test: `platform_identity::req_gc_07_a_platform_maths_difference_is_named_in_the_step_summary` (the text names each table and is appended to what the file holds; nothing when none differ). Checked end to end on Linux x86-64 with one committed hash changed and the variable set: the summary named that table, and the test passed. The same run named `hypot` too: on the developer container (Linux x86-64), `hypot` differs from the `ubuntu-latest` baseline, which is a platform-maths table and so is reported, not failed. Accepted by the project owner on 3 Dec 2026, relayed by the coordinator (decision 0049).

## Consequences

- Code: tests only (`crates/openchuck-path/tests/platform_identity.rs` and its module line in `tests/integration.rs`).
- Documents: this record, its archive folder, `docs/open-items.md` (OI-28, OI-64, OI-75 and the new OI-2290), the SP-4 and SP-9 Status cells in `docs/work-breakdown.md`. No change to `docs/requirements.md` or `docs/architecture.md`.
