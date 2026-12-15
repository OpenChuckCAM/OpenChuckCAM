# 0746: Posting is faster on large toolpaths, with the G-code byte-identical (GC-07, NFR-04, NFR-06; issue #698 part 2)

- **Status:** Accepted by the project owner on 11 Dec 2026. Originally: Proposed by the posting-speed work on issue #698, 6 Dec 2026. The owner released the work on 5 Dec 2026 (the go-ahead OI-1993 waited for).
- **Date:** 6 Dec 2026.
- **Requirements:** GC-07 (the same project, post and version give byte-identical G-code), NFR-04, NFR-06.
- **Amends:** nothing. It builds the options A and C of OI-1993 on [decision 0710](0710-posted-files-reused-when-nothing-changed.md) (part 1). Option B, a native writer that would amend [decision 0019](0019-sp-10-template-engine.md), is not needed.
- **Open items:** closes OI-1993; adds OI-2356 (the owner's review of this record).

## Context

After [decision 0710](0710-posted-files-reused-when-nothing-changed.md), a run that changes anything still posts the whole program. The measure of OI-1993 on the owner's carving (293k moves) put the template render at 3.5 to 4.5 s of 6.3 to 6.9 s of posting, the read-back check at 1.0 to 1.5 s, the conversion at 0.7 s and assembly at 0.5 s. The export plan then assembled every file once more, only to have a fallback time.

## Decision

1. **The plan reuses the posting's times.** `plan_files` takes each file's programmed time from the run that was posted (same post and grouping) or from posting it (another post), which both give a time for every file. It assembles a file only when no time exists for its name, which posting does not leave.
2. **Leaner built-in templates.** `makera-z1` and `linuxcnc` (still one template text) write a move with fewer template operations: the line-number prefix is written inline for a move instead of through a macro call, the words of a line are joined onto one text instead of building and joining a list, an axis's kept value is stored only when it changes, the first-move flag is dropped (the kept values start empty, so the first move writes every axis; a turn drop before the first move leaves the kept A empty), and the decimals and options are read once. The output is unchanged.
3. **The read-back check and the conversion are left as they are.** Measured, the check is 70 ms of the 390 ms posting of the baluster project and rounding in it is not the cost (a reused buffer gained 3 ms and was dropped); no change there is worth a library release now.

## Alternatives considered

- **A native writer for the unchanged built-in posts (option B of OI-1993).** Not needed: render time is now 140 ms for 29k moves, and posting a first time is no longer the larger share of a run. Revisit if the owner's carving shows render above about 2 s.

## Consequences

- `openchuck-app` (`posting::plan_files`, an assembly counter for tests) and the built-in post templates in `openchuck-post` (data: a changelog entry, no version bump). The user guide's modal-state page shows the same pattern.
- The golden programs and the determinism tests are unchanged and pass.

## Verification

Linux cloud container, 4 vCPU; release build, uninstrumented; temporary timing spans, not committed. The carving test piece is not in the repository, so the numbers are the public baluster tutorial project (29,098 moves), Makera Z1 post, before to after, same machine:

| Step | Before | After |
| --- | --- | --- |
| Template render | 228 to 250 ms | 137 to 142 ms |
| Conversion (`to_machine_program`) | 53 ms | unchanged |
| Assembly in posting | 25 to 33 ms | unchanged |
| Read-back check | 70 to 74 ms | unchanged (read 11, replay 3, static 1, compare 47 to 49) |

The LinuxCNC post renders 220 to 286 ms before and 137 ms after. The generated text of both posts for the baluster project was compared byte for byte before and after the template change: identical (860 KB and 805 KB).

- Test, written first from GC-05 and NFR-04: `connections::req_gc_05_req_nfr_04_planning_files_does_not_assemble_them_again` (a count of assemblies: none planning a run posted with the same post, one per file with another post, none more).
- The existing golden-program, posting and determinism tests prove the bytes (see the pull request for the run).
- **Not verified:** the owner's carving (not in the repository), so its figure is expected from the baluster ratio, not measured; posting with a post folder that copies the old template (unchanged by this record).
