# 0731: Intel macOS is dropped; macOS is Apple silicon only (OI-103, OI-135; lane RELEASE-TOOLING)

- **Status:** Proposed by lane RELEASE-TOOLING on 29 Nov 2026. It records the owner's decision of 29 Nov 2026 (Q-PLAT-2 A: "remove Intel Mac support and close associated tickets"), relayed by the coordinator (decision 0049). The wording proposed for the architecture and NFR-02 (items 3 and 4) is not agreed: the owner's choices are Q-INTEL-1 and Q-INTEL-2. Only the project owner accepts this record.
- **Date:** 29 Nov 2026.
- **Requirements:** NFR-02 (Windows, macOS and Linux). No code or test changes.
- **Amends, if accepted:** [decision 0023](0023-nightly-builds.md) (open question 1), [decision 0031](0031-slice-20-packaging-and-trial-documents.md) (item 5 and open question 2) and [decision 0541](0541-macos-app-bundle-linux-glibc-floor-and-release-tags.md), each for Intel macOS only. Proposes edits to `docs/architecture.md` section 12 and `docs/requirements.md` NFR-02; neither is edited here.
- **Numbers:** decision 0731, allocated by the coordinator on 29 Nov 2026. No open item added. No schema number.
- **Open items:** OI-103 (reworded: Linux arm64 only), OI-135 (reworded: Intel macOS settled).

## Context

Intel macOS was never built, tested or shipped: every workflow row uses `macos-latest` and `aarch64-apple-darwin`, and no check lists an Intel archive. It appeared only as "not built for the first release; add a matrix row on request" in open items OI-103 and OI-135 and in decisions 0023 and 0031, and in architecture section 12.

## Decision

1. **macOS is Apple silicon (arm64) only.** There is no Intel macOS build, no Intel runner and no Intel check, now or as a deferred item. The release and nightly archives, the `.app` bundle, the UI smoke test and the CI test shares stay as they are.
2. **OI-103 is Linux arm64 only** (tracked by #1019, milestone 2027.1). OI-135 keeps the Windows installer (#697) and signing (#696). Intel macOS leaves both.
3. **Architecture section 12 (proposed wording, for the owner).** In the application binaries paragraph, replace "Intel macOS and Linux arm64 are not built for the first release;" with "macOS is built for Apple silicon only and Intel macOS is not supported (the owner's decision of 29 Nov 2026, decision 0731); Linux arm64 is not built yet (OI-103);".
4. **NFR-02 (proposed wording, for the owner; Q-INTEL-1).**
   - Variant 1, edit the requirement: "Runs on Windows, on macOS on Apple silicon, and on Linux, with 3D rendering through each platform's native graphics support."
   - Variant 2, leave NFR-02 as it is: it names no architecture, so it is not contradicted, and the architecture line (item 3) carries the Apple silicon limit.
5. **User-facing wording (Q-INTEL-2).** The README, the install page and the limitations page already say "Apple silicon". Whether they also say "Intel Macs are not supported" is the owner's choice; that line is not in this change.

## Alternatives considered

- Keep Intel macOS as "add a matrix row on request": rejected by the owner.
- Add an x86-64 macOS leg: rejected by the owner; it would need a second macOS leg and an x86-64 OpenCASCADE build for a shrinking platform, and the Free plan's 5 macOS jobs at once (`docs/ci-performance.md`) are already the tightest.

## Associated tickets

#1019 narrowed to Linux arm64 and #1020 narrowed to Linux arm64 and #695 retitled to x86-64 Linux and Windows and macOS on Apple silicon, by the coordinator. #697 stays open (the Windows installer). No other open issue is about Intel macOS alone (an issue-search of 29 Nov 2026 by lane RELEASE-TOOLING).

## Consequences

Documents only: `docs/open-items.md` (OI-103, OI-135), pointers in decisions 0023, 0031 and 0541, the index. No workflow, code or user-guide change. `No user-visible change: a record and register wording, the product already ships Apple silicon only`.

## Verification

`cargo xtask records` (register and index checks) on this branch. The audit that found no Intel macOS build was a text search of `origin/main` for `x86_64-apple-darwin`, `macos-13`, `macos-*-intel` and "Intel Mac" (none outside the records above); it does not prove that no one runs an x86-64 macOS build by hand.
