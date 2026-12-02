# 0711: Regenerate all makes every operation again and says when a kept toolpath was out of date (UI-09, UI-11, UI-14, GC-07, NFR-06, NFR-12; issue #559; lane SIM-UX)

- **Status:** Accepted by the project owner on 25 Nov 2026, relayed by the coordinator (decision 0049). Proposed by lane SIM-UX on 24 Nov 2026, built to the project owner's answers relayed by the coordinator:
  - Q7 C (24 Nov 2026): only "Regenerate all", in the menu that holds the generate commands (the Project menu), with no per-operation action;
  - Q8 B (24 Nov 2026): a warning when a forced run makes a toolpath that differs from the kept one;
  - the key Ctrl Shift G (26 Nov 2026).
- **Date:** 24 Nov 2026.
- **Requirements:**
  - UI-09: generation off the interface thread, with progress and cancel, unchanged.
  - UI-11: the stale and "Simulation out of date" rules keep their meaning.
  - UI-14: every command in a menu and on the keyboard.
  - GC-07 and NFR-06: the same project, post and version give the same bytes.
  - NFR-12: a toolpath that was out of date is said, not hidden.
- **Amends:** [specification section 16](../ui-design/ui-specification.md) gains the key, edited in the same pull request. Nothing else is amended.
- **Open items:** adds OI-2282 (the owner's acceptance of this record), closed by the acceptance of 25 Nov 2026.

Numbering: decision 0711 and OI-2282, assigned by the coordinator at release (drafted as "SIM-UX-F" and OI-9954). No project schema number and no library-family change.

## Context

Generation reuses an operation's kept result when its cache key, a hash of everything the operation is made from (architecture section 6), is unchanged. If an edit changes something the key does not hold, the operation is not marked stale, and its old toolpath stays on screen and can be exported. Issue #558 was such a case: a tab's length on an unheld end. It was fixed on 8 Nov 2026.

Before this change, nothing in the program made an up-to-date operation again, except closing and reopening the project (the cache lives in memory, PRJ-03). The owner asked for a workaround (#559). Asked what it should cover, the owner chose a single "Regenerate all" (Q7 C) that also reports a missed change (Q8 B).

## Decision

1. **Project > Regenerate all** (Ctrl Shift G), after "Generate and simulate", makes every enabled operation again in machining order, whatever the cache holds. It simulates when the project does, as Generate does. Its progress, its cancel (Esc) and its refusals are those of any generation. The tooltip says what it is for.
2. **The new results replace the kept ones**, so the next Generate reuses them.
3. **A toolpath that comes out differently is a warning.** For each operation whose new toolpath (moves, notes, warnings, tool, part bounds, unreached areas, facing data) differs from the one kept under the same key, the run has one warning, in the form of decision 0536: "Regenerate all (operation '<name>'): its toolpath came out differently from the one kept, although nothing it is made from had changed, so a change was not noticed. The new toolpath is the one used now. Please report it, with this message: build <version>, key <first 12 characters>, <n> moves kept, <m> moves now, first difference at move <k>."
   - The warning names the operation and nothing else from the project.
   - The key is a hash and does not reveal the project.
   - The warning shows in Messages and Results, and as `warning:` on the command line.
4. **Nothing changes when nothing was missed.** An operation whose toolpath is the same gives no warning, and its G-code is byte-identical (GC-07).

## Alternatives considered

- **Regenerate the selected operation and the ones after it** (Q7 B), or only the selected one (Q7 A): not chosen; the owner chose C.
- **Say nothing when a toolpath differs** (Q8 A): not chosen; a missed change is a fault the owner wants to hear about.
- **Ctrl G:** rejected, because the export dialog's G-code preview uses Ctrl G for "go to line".

## Consequences

- `openchuck-app`: `Application::start_regenerate_all`; the pipeline takes a `force` flag that skips cache hits and compares with the kept result.
- `openchuck-ui`: the menu item, the key and its handling, the shortcuts list, the Jobs tab's entry ("Regenerating all", with what it made), and `RunPanel::start_regenerate_all`.
- Specification section 16, the user guide's Keyboard and shortcuts, and the release notes.

## Note of 28 Nov 2026, at release: posting

Decision 0710 (merged first) reuses the posted files when every operation's cache key is the same. "Regenerate all" now posts again instead of taking them, and keeps what it posts under the keys. Otherwise a toolpath it made differently under the same key, the case its warning is about, would get the files posted from the old one. Test: `posting::req_gc_07_req_ui_09_regenerate_all_posts_again_and_keeps_what_it_posted`, which fails without the rule (one post instead of two) and passes with it.

CodeRabbit's review of the release push found two more paths to the old files, both fixed in the fix push:
- A Regenerate all run with no post chosen left the files kept, so posting afterwards reused them. Now a run that makes a kept toolpath differently drops the posted files, with or without a post, and counts it (`Application::toolpaths_replaced`).
- The export dialog kept its own files as current while the project and post were unchanged, so it could list and write the old G-code. Its key now holds that count, so it posts again.

Tests: `operation::req_gc_07_req_ui_09_a_toolpath_made_differently_drops_the_files_posted_from_the_old_one` (2 to 3 s; fails without the drop: one post instead of two) and `export_panel::tests::req_gc_07_req_ui_09_files_from_before_a_toolpath_made_differently_are_not_current` (1 to 3 s; fails without the count in the key). The dialog test uses a hidden test hook, `Application::note_toolpath_replaced_for_tests`, because the interface crate cannot register a strategy that changes a toolpath under the same key.

Its review of the fix push found two more ways to the old files, fixed in a second fix push:
- A posting run that overlapped a Regenerate all could keep files made from the old toolpath after they were dropped. The key of the posted files now holds the count as the run read it, with its own, so such files are neither kept nor reused.
- A run with nothing kept to compare could not tell that a toolpath came out differently. A Regenerate all with no kept result for an operation (dropped for newer ones, or caching off) now counts as a replacement, so the export dialog posts again. Turning caching off drops the posted files, because the runs made while it is off compare nothing.

Tests, each watched failing without its part of the fix: `cache::tests::req_gc_07_files_posted_across_a_replaced_toolpath_are_not_kept`, `operation::req_gc_07_req_ui_09_regenerate_all_with_nothing_kept_to_compare_drops_the_posted_files` and `operation::req_gc_07_files_posted_before_caching_was_off_are_not_reused_after` (each under 4 s). A Regenerate all with nothing kept for an operation therefore posts again once, though its G-code is unchanged when nothing was missed.

Its review of the second fix push found that other kept results could also come from the old toolpath, fixed in a third fix push (the owner's answer to Q7 was that Regenerate all drops the whole cache):
- A disabled later operation's result, made on the old toolpath's stock, kept a key that was still equal, so enabling it reused it.
- A simulation that started before the replacement could attach its stock to the new toolpath.

A Regenerate all that makes a toolpath differently, or has nothing kept to compare it with, now drops every kept result but the ones it has made itself, with their stocks, as well as the posted files. A result or stock from a run that read the replacement count before that is not kept. When every toolpath comes out the same, nothing is dropped. Cost: after such a run, a disabled operation, or an older version kept for undo, is made again when it is next needed. The first Regenerate all after opening a project has nothing kept to compare, so it does this too.

Tests, each watched failing without its part of the fix: `operation::req_ui_09_req_gc_07_a_toolpath_made_differently_drops_a_disabled_operation_made_on_it` (under 4 s; it also checks that nothing is dropped when nothing differs) and `pipeline::tests::req_gc_07_a_stock_from_before_a_replaced_toolpath_is_not_kept` (under 2 s).

## Note of 1 Dec 2026, lane REGEN-GAPS (issue #999)

Status of this note: Accepted by the project owner on 1 Dec 2026, relayed by the coordinator (decision 0049). It was proposed by lane REGEN-GAPS on 30 Nov 2026.

The three findings left open on #911 are closed, all from one cause: the count of replaced toolpaths moved only when a forced run noticed a difference, not when a result was put over a different one under the same key.
- A put that replaces a different toolpath under a key (a forced run's put after an overlapping posting run put its own in the window after the replacement was counted) is now itself a replacement, counted under the cache lock: the posted files and every result but the run's own are dropped. A forced run cancelled part way no longer leaves a replaced entry beside a dependent one (finding 1), and files posted from the other run's toolpath are not kept beside the new one (finding 2).
- The key of the posted files holds each toolpath by identity, so files are kept only for the very toolpaths they were posted from (finding 2, the fix CodeRabbit proposed). An equal toolpath put again keeps the allocation already held, so files posted from it stay reusable.
- A run records the count it was made under (`Regeneration::replaced`); `output_preview`, `prepare_output` and `write_output` refuse a run whose count is not the cache's (finding 3), the same refusal as a project edited since. A run made after the replacement is accepted.

Tests: `pipeline::tests::req_gc_07_req_ui_09_a_put_over_a_different_path_drops_what_was_made_on_the_old_one`, `req_gc_07_posted_files_are_bound_to_the_paths_they_were_made_from`, `req_gc_07_req_nfr_12_output_from_a_run_kept_across_a_replaced_toolpath_is_refused`. No format change, no library-family change.

## Owner check

1. Open the baluster tutorial project, `testdata/examples/baluster/baluster-project` (copy it first), and press **Generate stale (2)**.
2. Open the **Project** menu. Expect **Regenerate all** with "Ctrl+Shift+G", after "Generate and simulate"; its tooltip says what it is for.
3. Press <kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd>. Expect both operations to generate again: the Jobs tab lists "Regenerating all" with "Generated 2", with no warning, and the program unchanged. **Post and export** shows the same line counts and times.
4. **Pass:** each step does as written. **Fail:** say which step and what you saw.

## Verification

Linux cloud container, 4 vCPU, no GPU; branch `claude/lane-sim-ux-f`, rebased on `main` `361613e`.

**Tests, written first from the owner's answers (Q7 C, Q8 B) and UI-14, and watched failing.**
- `operation::req_ui_09_req_gc_07_regenerate_all_makes_every_operation_again_and_says_when_one_differs` (`openchuck-app` integration; 2.1 to 3.4 s). It uses a test strategy whose path depends on a value outside its cache key, to stand in for a missed change. It checks that:
  - with nothing missed, Regenerate all makes both operations again, reuses none, gives the same toolpath and gives no warning;
  - after the hidden change, Generate reuses the old path (the bug being worked round), while Regenerate all makes the new one and warns once, for that operation only, naming it, with the build and the move counts;
  - the next Generate reuses the new path.
  With the forced run turned off, it failed at the first check.
- `shell::frame_tests::req_ui_14_req_ui_09_ctrl_shift_g_makes_every_operation_again` (`openchuck-ui`; 1.7 to 4.8 s): Ctrl Shift G makes every operation again although none is stale, and the Jobs tab lists the run as "Regenerating all" with "Generated N". The owner check (OWNERCHECKS-PACKS, 25 Nov 2026) found that the run was missing from the Jobs tab: its job name was not among the ones the tab lists. The test failed on that before the fix.

**Suites and checks:**
- `cargo nextest run -p openchuck-app -p openchuck-ui -p openchuck-cli`: 1,751 tests, all passed.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets`, with no warnings.
- `cargo xtask deps`, `licences`, `records`, `trace` and `changelog check-pr`, all ok.

**Not verified:** a real keyboard and window manager (the owner check above), and the owner's projects (none used).
