# 0746: the Thorough gouge check is on by default for a ball end (OP-12, NFR-04)

- **Status:** Proposed on 5 Dec 2026, built to the project owner's answer B of 5 Dec 2026 (relayed, decision 0049). Awaiting the owner's acceptance of this record.
- **Number:** 0746, the next free number across `main` (`50d2aeb6`, rechecked at `9aec810f`) and the unmerged branches (0745 the highest), provisional until release. No schema number: the project file is unchanged. No spike.
- **Date:** 5 Dec 2026.
- **Issues:** none filed. OI-2331 (added by #1147: the default move check does not catch a cut into a sharp convex tip; #1107 waits on it through OI-2303).
- **Requirements:** OP-12 (never cut into the model beyond the tolerance for the tool), NFR-04 (time), GC-07 and NFR-06 (determinism, unchanged). `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** [decision 0729](0729-continuous-seed-and-whole-tool-clearance.md), the Thorough gouge check's default (off for every tool, the owner's answer of 29 Nov 2026): it is now on for a ball end where the operation does not set it. Nothing else of 0729 changes. [Decision 0730](0730-cheaper-move-proof.md) (SP-16) and OI-2311 are unchanged and now cover the other tools only.

## Context

OI-2331: on the public blisk, with a 3 mm ball at the defaults, simultaneous finishing on `main` `f62e8f2d` cuts the blade tips 0.094 mm deep (simulated at 0.05 mm cells, 351 samples beyond one cell). With the Thorough gouge check on, the same job stays within 0.051 mm. The default check tests each move with drops of the tool at its middle and its two quarter points (`Plan::refine_from`), and halves the move only when one of them fails, so a sharp tip the tool passes over between those three poses is not seen. The Thorough check proves the cutting part over the whole motion (decision 0729).

The options put to the owner (answer to the question on OI-2331, 5 Dec 2026):

| Option | Soundness | Time, measured unless marked |
| --- | --- | --- |
| A. Thorough on by default for every tool | Proven for the cutting part | 1.5 to 3.3 times; flat end 2.4 times (STEP blisk) and 19.8 times (STL blisk) |
| **B. Thorough on by default for a ball end only (chosen)** | Proven for a ball; other tools unchanged | 1.6 to 1.9 times on the two ball blisk cases |
| C. Extra test poses at sharp features in the default check | Heuristic | 1.05 to 1.3 times (estimate) |
| D. Denser even sampling | Bounded for a ball only | About the Thorough check's (estimate) |
| E. Thorough only near sharp features | Proven near them | Ball 1.1 to 1.3, flat 3 to 7 times (estimate) |
| F. Release #1107 with a guide note, fix later | Default still overcuts | None |
| G. Run SP-16 first, then decide under OI-2311 | Proven if a candidate passes | Target at most 2 times |

The measured times (release build, the command line's `regenerate`, 4 threads, idle, one run each, the generating code that #1057 merged):

| Case | Check off | Check on | Factor |
| --- | --- | --- | --- |
| lobed reference job | 1.7 s | 2.5 s | 1.5 |
| crankshaft (STL), 3.175 mm ball | 1.5 s | 5.0 s | 3.3 |
| blisk, STL, 3 mm ball | 34.7 s | 64.8 s | 1.9 |
| blisk, STEP, 3 mm ball | 168.9 s | 269.4 s | 1.6 |
| blisk, STL, 3 mm flat end | 7.1 s | 140.5 s | 19.8 |
| blisk, STEP, 3 mm flat end | 140.3 s | 334.4 s | 2.4 |

## Decision

The owner's answer: **B now, and G for flat ends and bull noses; not F.**

1. **The rule.** Where a simultaneous finishing operation does not set **Thorough gouge check**, it is on when the tool's cutting end is one ball (`simultaneous::thorough_default`: the profile's envelope is a single convex arc centred on the axis, the same test as the ball of Exact STEP surface contact), and off for every other tool: flat end, bull nose, tapered ball, V-bit, chamfer, drill and a custom profile that is not one ball. A bull nose whose corner radius is the whole radius has a ball's cutting end, and is treated as one. A tapered ball keeps the check off: its cost was not measured.
2. **A value the operation sets wins**, on or off, for every tool. The setting is still stored only once the user sets it (schema 30, decision 0729); nothing is written to the file by this change.
3. **Where it is resolved.** The application resolves it from the operation's tool, as it does the distance past the stock (decision 0212) and pencil's shortest cut (decision 0684): in the values a path is made from (`operation::parameter_values`), in where the tool rests on a STEP part (`operation::placement_refinement`, which now takes the tool's profile), and as the form's default. The pathing library's schema keeps its default (off): a host that does not resolve it gets the check off unless it sets it, and `thorough_default` gives the rule to every host.
4. **Saved projects.** An operation saved without the setting follows the rule at its next Generate: with a ball end its program changes and takes longer. This follows decision 0729 Q5, which did not apply decision 0545 D3's rule that saved operations keep their programs to the check.
5. **The command line.** `--thorough-gouge-check` still turns the check on for every simultaneous finishing operation for one run; its help says the check is already on for a ball end that does not set it.
6. **Words.** The setting's description, the command-line help, the guide and the release note say that it is on by default for a ball end and off for other tools, with the measured times. No wording implies the program is safe to run (NFR-12).
7. **Flat ends and bull noses (G).** They keep the default check until spike SP-16 (decision 0730) has given its numbers and the owner has answered Q-MEASURE and the cost cheap enough for the check to be on by default (OI-2311).
8. **Measure.** With a ball the check now measures by default in measure C (decision 0729 Q2, the owner's answer of 26 Nov 2026). Q-MEASURE (OI-2311) stays open; the disagreement between the two measures is largest at a flat end's rim.

## Consequences

- OI-2331 is settled for a ball end: its case, the STEP blisk with a 3 mm ball, simulates at 0.0294 mm against 0.0937 mm (see *Verification*). It stays open for flat ends and bull noses under G (SP-16, OI-2311).
- Simultaneous finishing with a ball end takes 1.6 to 1.9 times as long on the blisk cases measured, and up to about 3.3 times on a small part (the crankshaft: 1.5 s to 5.0 s).
- Places the check cannot prove are left uncut and listed by default with a ball end (on the STEP blisk, 3 places).
- Tests that generate simultaneous finishing with a ball end through the application now run the check; their times are listed under *Verification*.

## Verification

Branch `lane/lane-simul-edge` from `main` `50d2aeb6`; 5 Dec 2026; a 4 vCPU Linux container.

- **Tests written first and seen to fail** (with the new signatures in place and no behaviour):
  - `simultaneous_thorough::req_op_12_the_thorough_check_is_on_by_default_for_a_ball_end_only` (`openchuck-path`): the rule for a ball end, a 6 mm ball, a flat end, a bull nose (0.5 mm corner), a tapered ball, a V-bit, and a bull nose whose corner is the whole radius.
  - `operation::tests::req_op_12_the_thorough_check_follows_the_tool_where_the_operation_sets_none` (`openchuck-app`): for a ball end, a flat end and a bull nose, with nothing stored and with the opposite value stored, the values a path is made from, where the tool rests on a STEP part (`placement_refinement`) and the form's value and source.
  - `simultaneous_thorough::req_op_12_the_thorough_gouge_check_is_a_setting_off_by_default` now also checks that the description starts by saying it is on by default for a ball end.
- **Suites:** `cargo nextest run -p openchuck-app -p openchuck-cli`: 1,229 passed, 1 skipped (32 min, 4 vCPU, golden files included). The `openchuck-path` tests of the Thorough check pass.
- **Programs** (release builds, the command line's `regenerate`, 4 threads, one run at a time, this branch against `main` `50d2aeb6`, headers removed):

  | Case | Tool | `main` | This change | Program |
  | --- | --- | --- | --- | --- |
  | lobed reference job | 3 mm ball | 1.6 s | 2.5 s | identical to `main` with `--thorough-gouge-check` |
  | crankshaft, STL | 3.175 mm ball | 1.4 s | 4.6 s | identical to `main` with the check (20,506 to 20,578 lines) |
  | blisk, STL | 3 mm ball | 34.1 s | 62.1 s | identical to `main` with the check (132,508 to 136,273 lines) |
  | blisk, STEP | 3 mm ball | 166.5 s | 261.8 s | identical to `main` with the check (97,039 to 101,182 lines) |
  | blisk, STL | 3 mm flat end | 6.7 s | 6.8 s | identical to `main` |
  | blisk, STEP | 3 mm flat end | 135.8 s | 136.8 s | identical to `main` |

- **OI-2331's case** (`simulate --cell 0.05`, 4 threads, the STEP blisk with the 3 mm ball at the defaults): `main` `50d2aeb6` overcuts 0.0937 mm at (42.561, 18.358, 7.911), 351 samples beyond one cell, and `simulate` exits with 1; this change 0.0294 mm, none beyond a cell, exit 0 (390 s and 481 s for generation and simulation together). On the STL blisk with the same tool both give 0.0299 mm.
- **Test times** (`cargo nextest run`, 4 threads, the ten simultaneous tests of the two crates side by side, `main` then this change): held_region's simultaneous finishing beside a held start 70.3 to 128.6 s, the reference jobs at 1 and N threads 142.5 to 168.3 s, the lobed sample end to end 95.0 to 122.4 s; the ten together 165 to 219 s. Every test over a minute was already listed in `.config/nextest.toml`; the times are added there.
- **Checks:** `cargo fmt --all`, `cargo clippy --workspace --all-targets` (no warnings), `cargo xtask deps`, `licences`, `records` and `trace` pass.
- **Not verified here:** coverage of the changed lines (run before the pull request is marked ready); the guide's site build.

## Open items

- OI-2331: its row says it is settled for a ball end by this record; it stays open for flat ends and bull noses, which wait on G.
- OI-2311: unchanged; now covers the default of the tools other than a ball end.
