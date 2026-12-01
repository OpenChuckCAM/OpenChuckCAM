# 0699: Every position a message gives is in the work frame (UI-12, NFR-07, NFR-12, SET-05, GC-07; the owner's decision of 26 Nov 2026 on OI-2237; lane WORDING-DOCS)

- **Status:** Accepted by the project owner on 26 Nov 2026, relayed by the coordinator (decision 0049), on the coordinator's summary of its content: question 1 option B, question 2 A, question 3 the labels and both positions on travel messages, question 4 A, question 5 no frame word, and the WORK-FRAME build lane. Proposed by lane WORDING-DOCS on 26 Nov 2026, with the owner's five answers recorded below (all 26 Nov 2026, relayed). Amendments and addenda merged on 29 Nov 2026 (#987) were accepted by the project owner on 29 Nov 2026 (relayed) on the same instruction.
- **Date:** 26 Nov 2026.
- **Requirements:** UI-12 (results and messages), NFR-07 (clear messages), NFR-12 (the user verifies the G-code, and a position in a message that matches the G-code is one they can verify), SET-05 (work zero and part position), GC-07 (a run's output follows its project: the G-code must not change).
- **Amends:** nothing is edited by this record. Option B adds a rule to [decision 0536](0536-message-levels-operation-reference-and-setting-links.md) (one form for messages) and change what [decision 0201](0201-setup-offset-moves-the-part.md) item 5 says the Setup step shows; it keeps 0201's frames.
- **Open items:** OI-2260 (the owner's acceptance of this record, closed by the acceptance on 26 Nov 2026), OI-2261 (the build lane below, open). OI-2237 (raised in PQ-4, earlier called OI-9998) is the issue this answers; its question 5 is answered below, and it closes when the work is built.
- **Inventory:** [message-review/frames.md](../message-review/frames.md) lists every place a position is printed and its frame. A drawing is in [the diagram](0699-every-position-is-in-the-work-frame.svg).

## Context

The owner's decision (26 Nov 2026, relayed by the coordinator): "every coordinate should be in a single reference frame; the most logical is the shown origin point, i.e. the WCS origin; tell me if you disagree; there may be specific exceptions for certain messages." It follows OI-9998, raised when lane PATH-QUALITY, in PQ-4, found that adaptive spacing's warning would say "X 52.900", a position in the setup frame (measured from the rotary reference point), where the part's own start is at X 17.99 in that frame. If that project's **Zero at X** is 17.99, the same point is 52.900 − 17.99 = 34.910 from the work zero, which is what the playback and cursor readouts and the G-code would show. (This lane did not open that project; the figures are the PATH-QUALITY lane's and the **Zero at X** value is an assumption.)

What the code does today (the inventory has every site):

- **Two frames carry almost all positions, and they differ by Zero at X.**
  - The **setup frame** (decision 0201): X is measured from the machine's rotary reference point. The stock, the held regions, the tabs, the work zero and every toolpath are given in it, so every position in a path message, the Setup step's rows, the workholding panel, the setup sheet and most of the command line is in it (about 66 sites).
  - The **work frame** (the WCS): the setup frame moved by **Zero at X** (`RotaryFrame::work`; Y and Z are distances from the axis). The G-code, the simulation's playback line, the viewport's cursor readout ("G54 work coordinates") and the G-code checks are in it (5 sites).
  - They agree only when **Zero at X** is 0. In the example projects and the tutorial it is the part's offset (17.99 and 18), so a warning "at X 39.193" is X 21.203 in the G-code and on the readouts.
- **The shown origin marker is the work zero.** The viewport's work axes start at **Zero at X** (`scene.rs`, at setup X = `work_offset.x`), which is also the value of the Setup step's **Zero at X** field. So the WCS origin the owner points to is that marker, and it is not the setup frame's zero (the rotary reference point) unless **Zero at X** is 0.
- **The setup fields are typed in the setup frame.** **Start X** (and **X from** and **X to**), the held regions, the tabs and the grips are positions measured from the rotary reference point, and **Zero at X** itself is too. **Offset along X** is a distance, not a position; the Position row shows the part's range in the setup frame. A user who types **Zero at X** 18 and then reads "X 21.203" in a warning must subtract by hand to find the position they typed.
- **A few positions are in other frames:** the machine frame for travel limits and the register value (about 11 sites), and the placed model for the Position row's breakdown, the command line's `bounds` line and the inspector note (3 sites). Nothing prints the model file's own coordinates. About 35 sites print lengths, deltas and angles, which have no frame.
- **The wording is loose:** "work zero at model X" (setup sheet, command line) and "Model X of the work zero" mean the setup frame; "model frame" (the command line's `bounds` line) is the placed model; the viewport readout says "work coordinates" even when no setup is chosen; the playback line is the work frame with no frame word.

## Options

- **Option A: messages only.** Every message gives its positions in the work frame. The setup fields stay measured from the rotary reference point and say so.
  - A message that quotes a field the user typed (a tab at X 12.99 to 17.99) would then give different numbers from the field. That is the mismatch the owner's rule is meant to remove, so A leaves the main case open.
- **Option B: messages and the setup fields, converted at the edge.** Every position a user reads or types is in the work frame: the messages, the Results, the command line, and the Setup step's fields (**Start X**, held regions, tabs, grips, and the Position row). The project keeps storing the setup frame; a position is converted when it is printed or typed, once, in one place each way.
  - **Zero at X** and **Rotary reference X** are the only two values still given from another origin, labelled "from the rotary reference point" and "machine X", because they define the work frame and the machine's place.
  - When the user changes **Zero at X**, the stock, the held regions and the tabs stay where they are physically (decision 0201 item 1: the work zero is set against the machine, not the part), so their typed numbers change by the difference. The Setup step says so on that field.
  - The G-code is unchanged byte for byte (GC-07): nothing about generation or posting changes.
- **Option C: store the work frame.** The setup frame's origin becomes the work zero; the stock, the tabs, the held regions and the toolpaths are stored and computed in it.
  - No position needs converting for a message: every number in the code is already in the one frame.
  - Changing **Zero at X** would then move every stored position with it, or rewrite every stored position to keep the part where it is; either way it reverses decision 0201 item 2 (the zero stays put when the part moves) and needs a project schema bump with a migration of every stored position.
  - Computing in a shifted frame can change the last bit of a position, so the 3-decimal G-code of an existing project could in rare cases change a digit (GC-07), and every golden file would need checking.

## Recommendation

**Option B (the owner's answer, question 1), with a guard that makes a missed conversion fail a test.**

- The inventory's strongest finding is that two frames meet in the same sentence: the travel message gives "at X v" in the setup frame and "machine X v" in the machine frame, and a G-code check quotes the work frame for the same position. A rule stated for messages only (A) leaves the fields and the messages disagreeing, which is the case a user meets first (they type a tab and read a warning about it).
- C removes the need to convert but changes what a stored value means and reverses an accepted record; the mismatch it removes is the one B removes at the edge, without changing a stored value or the G-code.
- B's risk is a site that prints a raw setup-frame number. The guard answers it: every position goes through one formatter (a function in `openchuck-types` taking the setup frame and returning the work-frame text, with the frame word the exceptions need), and the message check in `xtask` (decision 0536's ratchet) fails on a position-looking `X {` format string that does not use it. The completeness test for exceptions is a list in the code of the exception labels.

## Proposed rule and exceptions

**Every position a message gives is in the work frame, measured from the work zero (the shown origin marker), written "X 21.203 mm" with no frame word.** A position in another frame is written with its label. The exceptions the inventory justifies:

| Exception | Label | Why |
| --- | --- | --- |
| Machine limits and travel: "the machine reaches X −207.000 to −1.000", the register value, the rotary reference | "machine X" | They are the machine's own numbers, set and checked on the machine; a user compares them with the controller. |
| **Zero at X**, and **Rotary reference X** | "from the rotary reference point" and "machine X" | They define the work frame and where it sits. |
| The model's own geometry: an import's size, the placement steps, the `bounds` line, a face's position on the model, selections and face ids | "model X" | They describe the model file and its placement, before any setup; the work frame does not exist yet (no setup chosen). |
| Lengths, distances, widths, depths, deltas ("moved 18 mm", "tab 2 mm long") and angles (A) | none | They have no frame. |
| The viewport's cursor readout with no setup chosen | "model X" (not "work coordinates") | There is no work zero until a setup is chosen. |

A message that quotes a setup field uses the field's frame, which under B is the work frame, so a typed number and the message about it agree. A travel message gives both, each labelled: "at X 21.203 mm (machine X −177.187)".

## What it would need

- **Messages only (A or the message half of B):** the position formatter and its guard in `openchuck-types` (or `openchuck-path`), the work zero as an input of `openchuck-path` (a new field on the generation context it already takes), and the app's, the command line's and the interface's own strings.
- **The setup fields (B):** `openchuck-app` and `openchuck-ui` (the setup form's conversion in and out, the Position row, the workholding panel, the setup sheet, the command line's `setup` options), the tooltips and the user guide pages and screenshots that quote positions.
- **Scope, as information and not as a reason for or against an option:** B touches about 66 print sites and the Setup step's fields, and adds the work zero to the input of `openchuck-path`; C touches every stored position.
- **Library impact:** a new input to `openchuck-path` and a new function in `openchuck-types` are API changes; adding a field to a struct that users build by literal is breaking, so the workspace minor version is bumped with a changelog entry (decision 0048; the coordinator assigns the number). The wording of messages is a changed output of `openchuck-path` (a crate changelog line each). `openchuck-gcode` and `openchuck-post` need no change: they are already in the work frame. The G-code does not change.
- **Lanes (proposed, for the coordinator):**
  - the message formatter, the guard and the path crate's messages: a path-messages lane;
  - the setup fields, the Position row, the workholding panel and the command line: the setup and interface lanes;
  - the guide and the screenshots that quote positions (the example pages' Results text and images would all read 17.99 less in the work frame): a docs lane, after the code, because the screenshots need the STEP kernel build.
- **Tests (from the requirements):** a test per site family that the message gives the work-frame number for a setup whose **Zero at X** is not 0 (so a missed conversion fails); a test that a position typed in a setup field and the message quoting it agree; a test that the formatter's labels are the exceptions' labels and no others; the `xtask` check above. A project with **Zero at X** 0 must read the same as today.

## Questions for the owner and the answers (all five answered on 26 Nov 2026, relayed)

1. **Which option: A, B or C?** **Answered, 26 Nov 2026 (relayed by the coordinator, decision 0049): B** (messages and the setup fields in work-zero X; the project file and the G-code unchanged; **Zero at X** and **Rotary reference X** are the only values still given from the other origin, labelled so; decision 0201 is kept). The record as a whole is not accepted yet.
2. When the user changes **Zero at X**, should the typed numbers of the stock, the held regions and the tabs change (the part stays where it is, as in decision 0201) or should the stock and workholding move with the zero? **Answered, 26 Nov 2026 (relayed by the coordinator, decision 0049): they stay where they are physically** (decision 0201); the typed numbers shift by the change in **Zero at X**; the **Zero at X** field's tooltip says so. Display and tooltip only, no project change.
3. The label wording of the exceptions, and whether the machine's numbers in a travel message are shown beside the work-frame position or only the work-frame position is shown. **Answered, 26 Nov 2026 (relayed by the coordinator, decision 0049):** (i) the labels are accepted as proposed: "machine X" (travel limits, the G54 register value, **Rotary reference X**), "from the rotary reference point" (**Zero at X** itself), "model X" (import, placement, face geometry, and the cursor readout when no setup is chosen), and no label for lengths, deltas and angles; (ii) a travel message shows both positions, each labelled (for example "at X -82.760 (machine X -263.160)"). The list of labels is enforced by a test, so no other label appears.
4. Whether the examples' Results text and screenshots are re-captured in one change after the code, or page by page. **Answered, 26 Nov 2026 (relayed by the coordinator, decision 0049): in one change.** All the example pages and screenshots are re-captured in one docs change after the code lanes have landed, so the guide is never half in one frame. Docs only.

5. **OI-2237: should a message that gives X name its frame ("setup X")?** **Answered, 26 Nov 2026 (relayed by the coordinator, decision 0049): no frame word on a normal position.** "Setup X" is never written. Every unlabelled position is work-zero X, and only the exceptions of question 3 carry a label.

## The build lane (accepted, not started)

The work implied by option B is a breaking library change, so it is a separate lane after this record is accepted. Name: **WORK-FRAME**, in three pull requests in this order (each opened as a draft, one push after release):

1. **WF-1, the position formatter and the path crate.**
   - Scope: the work zero becomes an input of `openchuck-path` (a new field on the generation context); one position formatter in `openchuck-types` taking the setup frame and giving the work-frame text with the labels of question 3 (the label list is a constant); every position in an `openchuck-path` message goes through it (about 26 sites) and `openchuck-types`' setup and workholding messages (5 sites); the `xtask` message check fails on a position-looking `X {` format string that does not use it (decision 0536's ratchet).
   - Library impact: breaking; the workspace minor version is bumped with changelog entries for `openchuck-types` and `openchuck-path` (decision 0048; the coordinator assigns the number).
   - Exit criteria: a test per message family that its X is the work-frame number for a setup whose **Zero at X** is not 0; a test that the formatter's labels are exactly the five of question 3; the `xtask` check fails on a raw position string and passes on the formatter; a project with **Zero at X** 0 reads as today; G-code and golden files unchanged (GC-07).
2. **WF-2, the application, the setup fields, the command line and the interface.**
   - Scope: the setup fields (**Start X** and the box's **X from** and **X to**, the held regions, the tabs, the grips and the Position row) typed and shown in work-zero X, converted at the edge, with the project file unchanged; the **Zero at X** tooltip says that the stock, held regions and tabs stay where they are when it changes (question 2); the travel messages show both positions, each labelled (question 3); the setup sheet, the command line (`setup`, `--tab`, `--held-start`, the `bounds` line, the "work zero ... at model X" wording), the viewport readout (labelled "model X" with no setup chosen) and the playback line; `openchuck-app` and the application crates are outside the library family.
   - Exit criteria: a position typed in a setup field and the message quoting it agree (a test per field family); changing **Zero at X** moves no stored value and no G-code byte; the travel message shows both positions; the unit and CLI tests of the changed rows pass; the user-docs and release notes say it (the guide pages only for the changed texts; the examples wait for WF-3).
3. **WF-3, the user guide and the screenshots (docs only).** One change that re-captures all the example pages' quoted text and screenshots and the tutorial's numbers in work-zero X (question 4), after WF-1 and WF-2 have merged, on a machine with the STEP kernel build; `CAPTURED.toml` hashes true.

- **Where it sits:** it needs only this record accepted and the numbers assigned; WF-1 first (it changes the library), WF-2 after WF-1 has merged, WF-3 last. It touches `openchuck-path`, so it must not run beside a lane that is changing path messages; its row is in the work breakdown's "Parallel work" table (status accepted, not started; the coordinator assigns WF-1's version number when it is released).

## Consequences

If accepted as recommended, no stored value and no G-code changes; a warning's X reads the same as the playback readout and the G-code for the same point; a user can compare a warning, the readout and the program directly (NFR-12). A project with **Zero at X** 0 reads the same as today. Every example's quoted positions change (17.99 less), as do the tutorial's and the screenshots'.

## As built (WF-1)

Branch `claude/lane-work-frame-1`, version 0.79.0 (main was at 0.78.0 at the merge) (the merge order settles the number).

- **Design.** The work zero is carried in `JobContext` (`with_work_frame`, `work_frame`; a context from `new` has zero at X 0). `openchuck_types::position::WorkFrame` is the one formatter (`x`, `n`, `x_span`, and the labelled forms "machine X" and "model X"). `openchuck-path` writes each position into its message as a marker (`words::x`, `n`, `x_span`, `x_list`, private-use characters) and `generate_with` settles every notice and every `PathError` once, at the edge (`words::settle`; exported as `openchuck_path::settle` for hosts and tests that call a planner directly). `SetupWarning::text(frame)` replaces the old `Display`; `validate_workholding` and the setup overview take the frame; `operation.rs` passes `WorkFrame::of_setup(&setup.frame)`. The project file and the G-code are unchanged (option B).
- **Real site counts.** The record's "about 26 sites" was an undercount: **77** position sites in `openchuck-path` (21 files) were moved to the formatter, plus the setup and workholding messages in `openchuck-types` and the one wiring call in the application. The label list is **three** constants ("machine X", "from the rotary reference point", "model X"), not the "five" of the exit criteria; a test pins exactly these three.
- **Guard.** `xtask/messages.toml` gained `[raw_positions]`, a ratchet of the "X {:.3}" format strings left in product files (the formatter's own lines, the stock start labelled from the rotary reference point, and the application, command line and interface texts that WF-2 moves); it exempts "machine X {" and "model X {" and only falls.
- **Version and changelogs.** Workspace minor bump (breaking: `SetupWarning` loses `Display`, `JobContext` gains a field and `validate_workholding` a parameter); changelog entries for `openchuck-types`, `-path`, `-post`, `-gcode`; `fuzz/Cargo.lock` in step; `cargo-semver-checks` is not installed in the session, so CI is the check.
- **Files.** `crates/openchuck-types/src/{position (new), lib, job, setup, workholding}.rs`; `crates/openchuck-project/src/model.rs`; `crates/openchuck-path/src/{words, error, lib, strategy, adaptive, rest, flutes, simultaneous, assemble, assemble/entry, face_flow, faces, finishing, pencil, edge_following, swarf, program, facing/held, facing/end, facing/end/routing, facing/validation, facing/validation/legacy}.rs`; `crates/openchuck-app/src/{operation, overview, setup}.rs`; tests in `openchuck-path/tests/{facing_end_plan, helical_faces, swarf}.rs`, `openchuck-app/tests/setup.rs` and `apps/openchuck-cli/tests/cli.rs`; `xtask/{messages.toml, src/messages.rs}`; the four crate changelogs, the release notes and the verification plan.
- **Left for WF-2.** The application, setup field, command line and interface texts counted in `[raw_positions]`, the **Zero at X** tooltip and the travel messages showing both positions in the setup fields (the library's travel text already shows both).

## As built (WF-2a)

Branch `claude/lane-wf-2a`, local until released; the application, command line and interface texts that are messages and readouts (WF-2b, below, takes the setup's fields and what is typed in them).

- **Moved to the work frame (from the setup's work zero):** the Results lines for the most material left and the deepest overcut (`simulation::most_left_line`, `overcut_line`), the place a heavy cut is warned at (`tool_load::warning` takes the frame), the labels Facing draws (`facing::display`, through the job context's work frame) and the readout's axis lines (the shared formatter's number, so a value that rounds to zero is `0.000`), the zone refusals and findings of the tabs, the clearing note and the default tabs' skipped ends (`workholding`), the setup sheet's stock, grips, tab rows and work offset (the work zero is said to be measured from the rotary reference point), and the command line's "added a default tab" and part-size lines.
- **Labelled, not converted:** the machine's travel in the machine panel and the command line (`machine X`), the model's bounds in `inspect` and `import` and the placement row's translation (`model X`), and the travel message of an out-of-travel position, which gives both, each labelled: "at X -82.760 (machine X -263.160), is 56.160 mm past the machine's X travel, which reaches machine X -207.000 to -1.000".
- **The `Zero at X` tooltip** says the stock, the held regions and the tabs stay where they are (question 2).
- **Guard.** `xtask/messages.toml` `[raw_positions]` falls from 44 to 22 raw sites in 7 fewer files; what is left is the setup fields' own texts (the setup form, the workholding view and panel, the command line's `setup` printout), the formatter, the labelled stock start, and the overlay labels' one helper (it converts with the formatter's frame and fits the decimals to the label's 32 characters).
- **Left for WF-2b.** The setup fields (Start X, X from and X to, the held regions, the tabs, the grips and the Position row) typed and shown in work-zero X and converted at the edge, the command line's `setup` options and printout, the workholding view and panel.

Accepted by the project owner on 29 Nov 2026 (relayed by the coordinator, decision 0049).

## As built (WF-2b)

Branch `claude/lane-wf-2b`, local until released, after WF-2a.

- **The setup fields in work X, converted at the edge.** The X values of the stock (**Start X**; **X from** and **X to** of a box) and of a tab (**Start X**) are shown from the setup's work zero and typed from it: `setup_form::stock_rows` and `apply`, the workholding panel's tab row and the draft's `set_tab_span`, and the command line's `--stock` and `--tab` (the zero used is the one the command sets with `--work-x`, if it gives one). They are stored from the rotary reference point as before, so the project file does not change. The **Position** row gives the part's X range from the work zero and its breakdown labels the placement `model X`. Lengths, deltas and a held region's length have no frame and are unchanged.
- **Zero at X moves nothing stored (question 2).** `apply` for **Zero at X** only sets the zero; the numbers shown for the stock, the held regions and the tabs change by the same amount (`setup_form::tests::req_ui_12_req_set_03_start_x_and_the_box_x_are_shown_and_typed_from_the_work_zero`, `cli::req_ui_12_cli_takes_and_shows_the_stock_x_from_the_work_zero`). The tooltip says so.
- **Texts.** The workholding view's spans, zone lines, kept-clear values, held-span lines, grip warning, "Not inside the stock" and "No default" texts, the viewport tooltips of the solids and the panel's tab header take the frame (`workholding_view::{check_draft, held_span, zone_lines, kept_clear, no_default_line, grip_warning, display_items, display_scene}` gain a frame argument); the command line's `setup` printout writes the stock and the tabs from the work zero.
- **A visible change for scripts.** A script that typed a setup-frame X in `--stock` or `--tab` together with a non-zero `--work-x` now gets a stock or tab that many millimetres further along; the release note says so. With **Zero at X** 0, and for every script that does not give `--work-x`, nothing reads differently. The CLI sample builders of `e2e.rs` pass the numbers as the work zero reads them, and their programs are unchanged.
- **Guard.** `[raw_positions]` is now 5 raw sites: the formatter's three, the labelled stock start and the overlay labels' one helper.
- **Left for WF-3.** The guide's example and tutorial text and screenshots in work-zero X, in one docs change.

Accepted by the project owner on 29 Nov 2026 (relayed by the coordinator, decision 0049).

## Verification

Docs only. The inventory was read from the code at `main` (17dcdded) with one search pass of `crates/` and `apps/` and a check of the key claims: the work zero marker's place (`scene.rs`), `RotaryFrame::work` and the G-code conversion (`convert.rs`), the playback line and cursor readout (`playback_panel.rs`, `viewport_overlays.rs`), and `SetupFrame` and decision 0201. The counts are by site, approximate. Not verified: no program was run; the 52.900 and 34.910 figures are the PATH-QUALITY lane's, not re-measured; the "last bit" risk of Option C is a reading, not a measurement.

### Verification of WF-1 (uninstrumented, on the branch before its first push)

Run here: `cargo test -p openchuck-types`, `-p openchuck-project`, `-p openchuck-path --lib` (158) and `--test integration` (947; four tests that call a planner directly were changed to settle its text), `-p openchuck-app --lib` (318) and `--test integration` for the `setup::`, `overview::`, `golden_audit::`, `held_region::`, `flute_check::`, `reach::`, `off_axis_ends::`, `part_offset::` and `new_setup::` modules (105), `-p openchuck-cli` (all targets), `cargo xtask golden` (goldens and posted G-code byte-identical: messages only changed, GC-07), `cargo xtask deps`, `licences`, `records`, `trace`, `messages`, `cargo fmt --all` and `cargo clippy` on the changed crates. **Not run here:** the rest of the `openchuck-app` integration suite and the UI crate (left to CI), `cargo-semver-checks` and `cargo llvm-cov` (not installed, so the 95% line-coverage check of the changed crates was not run locally; nightly coverage reports it). The new tests are named by requirement (`req_ui_12_...`, `req_nfr_07_...`, `req_set_05_req_set_06_...`).
