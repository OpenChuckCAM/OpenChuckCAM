# Archive: raw evidence cited by decision records

A task's verification and validation notes live in its decision record's Verification section. Raw evidence (logs, run output, generated reports, helper scripts) lives only here, in `docs/archive/<NNNN>-<name>/`, with a `README.md` that says what the files are, which record cites them and which commit produced them. Nothing here is a source of truth, a product API or a verification of generated G-code (NFR-12).

| Folder | Record | Contents |
| --- | --- | --- |
| [0211-stepall-m/](0211-stepall-m/) | [0211](../decisions/0211-step-accuracy-measured.md) | Released-main validation output (26 Oct 2026), the paused 24 Oct 2026 M3 batches with their scripts, and the ten `0211-*.txt` evidence files |
| [0241-0242-roughpath/](0241-0242-roughpath/) | [0241](../decisions/0241-continuous-rotary-operation-boundaries.md), [0242](../decisions/0242-optional-back-and-forth-ramp.md) | Fail-first and completion logs, coverage reports, released-integration logs |
| [0244-z1-gates-4-5/](0244-z1-gates-4-5/) | [0221](../decisions/0221-gate-5-first-cut-project-and-limit.md), [0222](../decisions/0222-short-moves-minimum-block-time.md), [0232](../decisions/0232-block-rate-program-checked-as-sp-12-was.md), [0244](../decisions/0244-bounded-first-cut-linuxcnc-replay.md), [0317](../decisions/0317-z1-measured-axis-height-and-safe-z.md) | The results and review record of the first runs of Z1 gates 4 and 5, moved verbatim out of the procedure |
| [0247-arot/](0247-arot/) | [0247](../decisions/0247-long-operation-rotary-accumulation.md) | Independent first-cut comparison script and the AROT raw measurements |
| [0234-replay-output/](0234-replay-output/) | [0234](../decisions/0234-replay-output-rounding-correction.md) | Replay output correction evidence |
| [0237-strategy-explanations/](0237-strategy-explanations/) | [0237](../decisions/0237-strategy-dropdown-and-information-panel.md) | The approved strategy explanation texts (OI-986) |
| [0255-bounded-m2/](0255-bounded-m2/) | [0255](../decisions/0255-bounded-tool-contact-checker.md) | Bounded M2 evidence and raw extract |
| [0256-toolpath-mesh/](0256-toolpath-mesh/) | [0256](../decisions/0256-no-fixed-toolpath-mesh-qualifies.md) | Toolpath-mesh candidate evidence |
| [0260-exact-face-queries/](0260-exact-face-queries/) | [0260](../decisions/0260-exact-face-and-trim-queries.md) | Benchmark evidence |
| [0248-rampbudget/](0248-rampbudget/) | [0248](../decisions/0248-ramp-clearance-budget.md) | Baseline, red/green, coverage and released-integration logs |
| [0682-swarf-entries-and-exits/](0682-swarf-entries-and-exits/) | [0682](../decisions/0682-swarf-entries-and-exits-meet-the-faces-next-to-the-face-set.md) | The blisk entry measurement helper and its two outputs (issue #572) |
| [0729-se1/](0729-se1/) | [0729](../decisions/0729-continuous-seed-and-whole-tool-clearance.md) | SE-1, the tool gap query: the time baseline and its runs |
| [0729-se2-handover/](0729-se2-handover/) | [0729](../decisions/0729-continuous-seed-and-whole-tool-clearance.md) | The SE-2 hand-over note, the timing script and the timings, with lane SE-PERF's measurements and replays |
| [0729-shelved-exact-measure/](0729-shelved-exact-measure/) | [0729](../decisions/0729-continuous-seed-and-whole-tool-clearance.md) | The shelved exact-part measure: its patch series, the diff from tier B and its evidence |
| [0729-review-lanes/](0729-review-lanes/) | [0729](../decisions/0729-continuous-seed-and-whole-tool-clearance.md) | The three review lanes' reports and the plan that followed the review |
| [0729-o2-trace/](0729-o2-trace/) | [0729](../decisions/0729-continuous-seed-and-whole-tool-clearance.md) | Plan step 2: the O2 placement trace, its instrumentation and its runs |
| [0729-evidence-2026-11-30/](0729-evidence-2026-11-30/) | [0729](../decisions/0729-continuous-seed-and-whole-tool-clearance.md) | Plan step 2: the checker at every kept move on the public blisk, the move and wall traces, the replay and the scratch patches |
| [0756-step-part-surface-shared/](0756-step-part-surface-shared/) | [0756](../decisions/0756-step-part-surface-shared-by-operations.md) | The error-data timing harness, a phase timeline of a slow run and the before and after timings (issue #1161) |
| [0766-library-alone-shares/](0766-library-alone-shares/) | [0766](../decisions/0766-each-library-alone-gives-the-long-tests-their-own-share.md) | Job, phase and per-test times of Each library alone over 10 to 23 runs, and the two long tests' times from 2 to 12 Dec 2026 (issue #1287) |
| [0749-stay-down-links-on-real-parts/](0749-stay-down-links-on-real-parts/) | [0749](../decisions/0749-links-between-adjacent-passes-stay-down.md) | Stay-down link counts and generation times on the baluster, the blisk and the crankshaft before and after the fix of issue #1215, with the counters and the run scripts |
| [0775-extra-passes-within-main-passes/](0775-extra-passes-within-main-passes/) | [0775](../decisions/0775-extra-passes-cut-from-within-the-main-passes.md) | Lifts, X travel and times before and after, and two simulation summaries (issue #1167) |
