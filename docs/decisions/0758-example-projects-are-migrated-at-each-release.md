# 0758: The example and reference projects are migrated at each release, and a check keeps them current (PRJ-04, SET-01, TL-07, GC-07, NFR-12; issue #842)

- **Status:** Accepted by the project owner on 11 Dec 2026, relayed by the coordinator (decision 0049). Proposed on 9 Dec 2026.
- **Date:** 9 Dec 2026.
- **Requirements:** PRJ-04 (every project file records its schema and older versions are migrated on load), SET-01 (the project keeps its own copy of the machine), TL-07 (the project's tool copies and the library), GC-07 and NFR-12.
- **Issue:** #842.
- **Amends:** nothing. It carries out what [decision 0674](0674-the-baluster-example-moves-to-the-current-project-schema.md) did for the baluster example for every example and reference project, and settles the part of [decision 0674](0674-the-baluster-example-moves-to-the-current-project-schema.md) that it left to "the owner's choice after the first release".
- **Open items:** closes OI-2149 (the reference jobs' machine copies) and OI-2188 (the Makera tool snapshots without the stick-out).

No project schema number, no setting and no library-family change (a Rust example in `openchuck-cli`, an `xtask` command and tests). Record number 0758 taken as the next free one across `main` and the unmerged branches (0757 is the highest on a branch).

## Context

Eleven of the twelve reference jobs in `testdata/projects/` were still schema 17, `first_cut` 28, `face_flow` 27 and, among `testdata/examples/`, the baluster 29, the blisk 27 and the crankshaft 27, against a current schema of 31. The older machine copies lacked the minimum clearance radius, and the older tool files could not hold the stick-out the library gives its ready-made Makera tools, so those projects showed "differs from the library" and checked tool length with an assumption (OI-2149, OI-2188, issue #809). Each earlier fix was a one-off and nothing made it a release step.

## Decision

1. **Every project under `testdata/examples/` and `testdata/projects/` is kept at the current schema, with the built-in machine and the library's tool snapshots.** The list is every folder holding a `project.toml` there (the three examples, the twelve reference jobs; the examples zip packs `testdata/examples/`). A project that must stay older on purpose, such as a test of the migration itself, is listed with a reason in `testdata/migration-exceptions.toml`. The list is empty: the migrations are tested on fixtures in `crates/openchuck-project/tests/fixtures/`.
2. **One command migrates them all.** `cargo xtask examples-resave` runs the `migrate_examples` example of `openchuck-cli` on every listed project: it opens and saves each with the current build (what `openchuck-cli resave` does), replaces a machine copy that is the Makera Z1 but differs from the built-in profile by the built-in profile, keeping the ID it records (`openchuck-cli machine --profile makera-z1`), and replaces each tool snapshot that differs from the built-in tool library by the library's tool, keeping the project's tool number and offsets (`openchuck-cli tool --update`). It prints each tool it changes with the fields that differed, so the pull request can list every change and nothing an example states changes silently.
3. **Two checks keep them there, on every pull request.**
   - `cargo xtask testdata` (a Fast checks step) fails a project older than the current schema that is not in the exceptions file, an exception that is no longer needed or has no reason, and a project newer than the program.
   - Two tests in `crates/openchuck-app/tests/example_machines.rs`: `req_prj_04_every_example_and_reference_project_is_saved_at_the_current_schema`, and `req_set_01_req_tl_07_the_example_projects_hold_the_current_machine_and_tools` (the machine copy equals the built-in Z1, and every tool the library also holds equals the library's copy).
   A pull request that bumps the schema, changes the built-in machine or changes a default tool therefore runs `cargo xtask examples-resave` and commits the result. The diff is mechanical (`schema = N`, and what a migration or the library adds). This is stricter than a check at release time, and it means the examples never fall behind; the cost is that two pull requests that bump the schema at once both change the same lines, so the second reruns the command.
4. **The release checklist has the step** (`docs/releasing.md`, *Each application release*): confirm the checks pass, rerun `cargo xtask examples-resave` and see that it changes nothing, and check that the examples' golden programs, the tests that read each example and the guide's screens that show an example are unchanged or re-captured or marked reviewed. The lane that drafts the release notes does it with the notes. There is no nightly report: the checks above run on every pull request and on the nightly build's tests, so an example cannot fall behind unseen.
5. **Migration never changes an example's stated values silently.** The migrations write a value that keeps the old behaviour (`exact_contact`, `adaptive_spacing`, `face_free_ends`, decision 0526 and the schema notes in `file.rs`); the tool update changes only fields the library now has; the pull request that runs the command lists each change.

## Consequences

- **Projects migrated now:** the baluster 29 to 31, the blisk 27 to 31, the crankshaft 27 to 31, `face_flow` 27 to 31, `first_cut` 28 to 31 and the other eleven reference jobs 17 to 31. The changes in the files are the `schema` number; `exact_contact` on the helical, indexed, rest, simultaneous and axial finishing and pencil operations that lack it; `adaptive_spacing = false` and `face_free_ends = false` where the older schema had none; the machine copy of ten reference jobs (`cone`, `cone_axial`, `cone_axial_lead`, `cone_held_tabs`, `cone_indexed`, `drilling`, `groove`, `lobed`, `sphere`, `swarf`) taking the built-in Z1's values they lacked: the spindle range 4000 to 13000 rpm, the block timing (7 ms, a window of 32 blocks, report mode), automatic tool length, the spindle-to-axis distance 72 mm, the recommended minimum safe Z 45 mm, the minimum clearance radius 45 mm and the provenance of each (decision 0649); and `stick_out` on the Makera tools of the crankshaft example (T104 29.3 mm, T204 25.3 mm) and of `first_cut` (T104, 29.3 mm), as in the library.
- **`first_cut` is the project the owner ran on the machine** ([decision 0680](0680-the-gate-5-reference-part-is-a-stepped-cylinder.md), air cut). Its tool now holds a stick-out, which feeds only the tool-length checks; its generated programs are checked below.
- **The user guide:** the screens that show these examples are unchanged, since a report of each project before and after differs only in the tool's stick-out line, which no figure shows (Verification).
- Generated G-code is still the user's to verify before it runs (NFR-12).

## Verification

Run on 9 Dec 2026 in a Linux cloud container, on `main` at `401d383`, uninstrumented.

- **Tests first:** the new tests failed before the migration (the examples were at schema 17 to 29; the crankshaft tools differed in `tool.stick_out`) and pass after it.
- **The migration:** `cargo xtask examples-resave`: it changed the stick-out of the crankshaft's two tools and of `first_cut`'s tool, and nothing else in the tools; the other files changed in the `schema` line and the values a migration adds (see Consequences).
- **Goldens:** `cargo test -p openchuck-cli --test e2e committed` (the committed reference jobs write their golden programs with both posts, `first_cut` at 1, 2 and N threads): 13 passed in 132 s, with no golden program changed. The STEP jobs `drilling`, `face_flow` and `swarf` are written by the kernel tests (`step_pipeline`), which need the kernel toolchain and were not run here; their machine copy changed in the same way as the others'.
- **Before and after:** `openchuck-cli report` and `tools` on each example and on `first_cut`, old against new: only the tool's stick-out line differs (the crankshaft's two tools; `first_cut` has no model file here, so it was compared by its tools).
- **Tests:** see the results recorded below by the run of the whole of `openchuck-app`'s integration tests, `openchuck-cli` and `openchuck-project`.
- **Not verified:** the user guide's figures were not re-captured (no desktop automation in the container); they were compared by the report above. The STEP-kernel tests (`step_pipeline`, which reads `drilling`, `face_flow` and `swarf`) need the kernel's toolchain and were not run here.
