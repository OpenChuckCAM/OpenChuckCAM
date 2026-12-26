# 0774: A weekly regression library: many projects, small golden outputs, one Linux runner (issue #1326)

- **Status:** Proposed by lane WEEKLY-LIBRARY on 26 Dec 2026. **Nothing in this record is built yet**: the owner asked to see the proposal before the library is built.
- **Date:** 26 Dec 2026.
- **Issues:** [#1326](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1326) (what we are aiming for).
- **Requirements:** none changed. The library adds checks for NFR-08 (golden-file and regression tests), GC-07 and NFR-06 (the same output whatever the thread count), under verification policy 7 (determinism) of `docs/verification-plan.md`. Each project also names the requirements of the strategies and settings it uses (the tables below). NFR-12 is untouched: the library shows that output did not change unnoticed, not that a program is right for a machine. `docs/requirements.md` and `docs/architecture.md` are not edited.
- **Amends:** nothing. It adds a weekly run beside the pull request, `main` and nightly runs of [decision 0516](0516-ci-architecture.md) and the scheduled checks of [decision 0102](0102-coverage-off-pull-requests.md); it takes no check away from any of them. When built it adds a row to "Where checks run" in `docs/ci-performance.md`, a line to section 8 of the verification plan, and a rule to `AGENTS.md` (Consequences).
- **Open items:** OI-2372 to OI-2376 (new, below). No project schema number, no library version change, no new dependency.

## Context

Issue #1326 gives the aim. In short: the pull request checks compare a small, stable set of golden programs (the reference jobs of `docs/reference-jobs.md`, the first-cut project, three blisk jobs, the tutorial piece with one post). That is the right size for a pull request. It leaves unchecked, between releases:

1. **What a new operation writes today.** The reference jobs turn off adaptive spacing and Face free ends, and are saved operations, so the defaults of a new operation ("on for new operations, off for operations saved without it", for example the Thorough gouge check, Limit tool load, blended ring steps, low links) are in no golden program except the tutorial's.
2. **Projects with several operations**, where the stock one operation leaves is the next one's input (rough, finish, rest, pencil), on the real parts in `testdata/`.
3. **The spread of settings**: tool shapes, entries, links, pass patterns, stock shapes, held regions and tabs, selection roles, output grouping.
4. **The simulation's result, the warnings and notes, and the time estimates** of such projects. Issue #1213 (34 areas left uncut on the blisk where there had been 6) was found by a measurement made for another change, and the two tests of OI-2359 became 13 and 60 times slower for a week before anyone saw it.

The constraints, from the issue and from `docs/ci-performance.md`:

- Linux only; as few runners as possible; the run may take hours.
- Nothing added to the time of a pull request run.
- The test-data size policy ([decision 0004](0004-slice-0-guardrails.md); `testdata/README.md`): 1 MiB a file, 20 MiB in all, of which about 9.2 MiB is used. The tutorial's one program is 1.2 MB, so whole programs for a library of this size cannot be committed.

Measured for this proposal (a 4-vCPU Linux container, `main` at `bc7662f`, a release build of `openchuck-cli`; Verification below): the tutorial project regenerates and posts in 32 s and simulates in 33 s; eight of the reference projects take 0.2 to 20 s to generate and 3 to 28 s to simulate; a three-operation job on the blisk mesh takes about 4 minutes to generate (145,271 moves, a 4.1 MB program) and 3.5 minutes to simulate; roughing and simultaneous finishing take 2 min 46 s on the crankshaft STEP part and 11 min 40 s (177,910 moves, a 5.3 MB program) on the blisk STEP part. A release build makes a broad library affordable on one runner.

## Decision

### 1. A project is a recipe, not a saved folder

Each project of the library is one folder, `testdata/weekly/<project>/`, with a recipe (`recipe.toml`) and its golden outputs (`expected/<configuration>.txt`). The recipe says, in the program's own names:

- the **part**: a model file already in `testdata/` (no model is copied or added), or a generated part of `openchuck-testkit::parts` by name and size;
- its placement and units, the **machine**, the **setup** (stock, material, offsets, clearance, held regions, tabs) and the **tools**, taken by name from the built-in tool libraries (`crates/openchuck-project/defaults/`) or `testdata/tools/`;
- the **selection sets** (face and edge numbers on a STEP part; a window of X and angle on a mesh);
- the **operations** in order: strategy, tool, the sets in each role, and **only the settings that differ from a new operation's defaults**;
- **configurations**: named changes to the base (a setting, a tool, the stock, an output option). Each configuration is built and run on its own and has its own golden file. A project with no list has one configuration.

The harness builds the project folder in a scratch directory the way a user does: `openchuck-cli new`, `import`, `units`, `transform`, `machine`, `setup` and `tool` as separate processes, then the selection sets and the operations through the application (`Application::add_operation`, the call behind **Add operation**), because the command line cannot add operations (OI-310). This is the split the end-to-end suite already uses (`apps/openchuck-cli/tests/e2e.rs`).

So a recipe **follows the defaults**: when a pull request changes what a new operation does, the golden outputs of the projects that use that strategy change, and the pull request sees it. A setting a recipe names is checked against the strategy's settings, so a renamed or removed setting fails the project instead of being ignored.

Three projects are **saved folders run as they are** (the shipped tutorial project and the committed projects of `testdata/projects/`): they show that a project saved by an earlier build still writes what it wrote.

### 2. What is run for each configuration

```mermaid
flowchart TD
  R["recipe.toml<br/>+ one configuration"] --> B["build the project folder<br/>(openchuck-cli, then Add operation)"]
  B --> G1["run 1: regenerate, Makera Z1 post<br/>4 threads"]
  G1 --> G2["run 2: the same again<br/>1 thread"]
  G1 --> G3["run 3: regenerate, LinuxCNC post<br/>1 thread"]
  G1 --> S["run 4: simulate<br/>2 threads"]
  G2 --> T{"run 2's programs equal<br/>run 1's byte for byte?<br/>runs 3 and 4 give the<br/>same operation summaries?"}
  G3 --> T
  S --> T
  T -->|no| X["Broken: a defect<br/>(also: a failed gate, a crash,<br/>an overcut over the limit, the time limit)"]
  T -->|yes| C{"the transcript equals<br/>expected/NAME.txt?"}
  C -->|yes| E["Same"]
  C -->|no| F["Changed: review,<br/>then fix or bless"]
```

Runs 2, 3 and 4 work on copies of the folder, side by side on the runner's four cores, after run 1 has finished. Every run is a separate process, so nothing is shared but the project folder (the operation cache is in memory only).

1. Build the project (item 1).
2. **Run 1:** `openchuck-cli regenerate` with the Makera Z1 post at 4 threads, writing the programs.
3. **Run 2:** the same command at 1 thread. Its programs must equal run 1's **byte for byte** (GC-07, NFR-06).
4. **Run 3:** `regenerate` with the LinuxCNC post at 1 thread: the second post's programs.
5. **Run 4:** `simulate` at 2 threads. It generates the toolpaths again itself, so it is a third generation.

A configuration whose generation takes a minute or more is marked **heavy** in its recipe and runs less: run 1 with one post (the recipe names it, so the heavy configurations are shared between the two posts), run 2 at 2 threads, and run 4; no run 3. A configuration that changes only an output option of its project's base (the grouping, the post, the tool numbers, the setup sheet) runs run 1 only, and one that changes only the simulation's cell runs run 4 only.

The harness then requires:

- **gates 1 and 2** on every program: "replay matches the toolpath", and no failed check (as the end-to-end suite does);
- **the same output at every thread count**: run 2's programs and messages equal run 1's exactly, and the `summary:` line of each operation is the same in runs 1, 3 and 4. (Not every line is compared between `regenerate` and `simulate`: measured for this proposal, `simulate` adds its own tool-load notes and `regenerate` adds the checks before writing; the summaries and the generation's notes are common to both.)
- **the expected exit codes**: 0, or the code a refusal configuration names;
- **no overcut over the limit**: the simulation's deepest overcut is at most one simulation cell (0.1 mm), unless the recipe gives another limit with its reason;
- **the transcript equals the golden file**.

A failure of the first four is **Broken**: a defect whatever the golden file says. A transcript that differs is **Changed**: it needs a person to look, and either a fix or a new golden file.

### 3. The golden output is a transcript, not the programs

`expected/<configuration>.txt` is plain text of about 2 to 10 kB, in sections, with the same masks as the golden programs (the version in the generator comment, the operations' ids) and, in addition, the scratch folder's path and every wall-clock time:

| Section | Holds | Why |
| --- | --- | --- |
| Setup | The checks `openchuck-cli setup` prints (problems, where to set the work offset) | Stock, workholding and clearance checks |
| Messages | Every `warning:` and `note:` line of the generation, as Results shows them | Unreached areas, tool load, ramps, links, free ends, feed limits: where most regressions first show |
| Summary | The `summary:` line of each operation (moves, cut length, A travel, A unwinds, programmed and estimated time) and the `estimate:` line | The size and time of each path |
| Checks | The lines under `checks before writing the G-code:` and the exit code | Acknowledgements and refusals |
| Program (one per file and post) | File name, bytes, lines, **SHA-256 of the masked program**, the count of rapid and feed moves, the range of X, Y, Z, A and F read from the program text, the tool numbers, and the replay line (tip and A difference, cut time) | Any byte of any program that changes, changes the fingerprint; the ranges and counts say roughly how |
| Simulation | What `simulate` prints: columns, material before and after, volume removed and tool load for each operation, most material left and deepest overcut with their places | What is cut and what is left |

A diff of such a file in a pull request reads, for example, "Finish: 20091 moves, cut length 6160.0 mm" becoming "20120 moves, 6171.4 mm", one new note, and a new fingerprint. That is enough to judge whether a change is the intended one, and it is the same on every reviewer's screen.

**Whole programs are not committed.** Each run uploads them, with the full transcripts, as one artifact kept 14 days (two weekly runs). To read a real diff of a program, compare the artifact of the last run on `main` with the one of a run on the branch; the harness's `--keep FOLDER` does the same on a developer's machine.

Estimated size: about 140 golden files, under 1 MiB in all, and no new model file.

### 4. The projects

38 projects, about 140 configurations, in five groups. The names are the folder names. "New defaults" means every setting not named is a new operation's default. The list is the plan: a configuration the program refuses stays in as an expected refusal where that is the point, or is replaced, and the document says which (Verification, "Not verified").

#### Group A: saved projects, run as they are (3 projects, about 19 configurations)

| Project | Folder | Configurations | Checks beyond the pull request run |
| --- | --- | --- | --- |
| `saved-tutorial` | `testdata/examples/baluster/baluster-project` (Rough, Finish) | Grouping by setup, by operation, by tool and by project; the LinuxCNC post; the guide's example post (`testdata/examples/minimal-post`); the setup sheet in mm and in inches; the simulation at 0.1 and 0.05 mm cells | The pull request run compares the Makera program only; the messages, the simulation and the other output options are new |
| `saved-first-cut` | `testdata/projects/first_cut` (its part generated) | One | Messages and simulation of the gate 5 project |
| `saved-reference-jobs` | The eleven other folders of `testdata/projects/` | One for each job | The simulation and the messages of each reference job; the programs are already compared on three platforms |

#### Group B: the user guide's tutorial and worked examples, built today (10 projects, about 30 configurations)

Each is built from the page's steps, so its golden file holds the numbers the page quotes. When one changes, the page's numbers need a look (the rule of issue #441). Two sets of pages are known to be behind the current build (OI-2362, OI-2371): the golden files are made from the build, not from the pages, and the document says where they differ.

| Project | Guide page | Part | Operations and configurations |
| --- | --- | --- | --- |
| `guide-tutorial` | Tutorial | Baluster (STL) | Rotary roughing, helical finishing, new defaults |
| `guide-stepover-scallop` | Stepover, stock to leave and scallop | Baluster | The page's stepovers, scallop heights and stock to leave |
| `guide-limit-to-a-region` | Limit an operation to a region | Baluster | The finish on the whole part, on the finial's ball only (Cut on), on everything else (Avoid) |
| `guide-rest-machining` | Rest machining | Baluster | Rest with the 2 mm ball after Rough and Finish; rest alone (the warning) |
| `guide-tabs` | Tabs and held regions | Baluster | Default tabs; a tab shorter than the tool is wide; a tab with no room |
| `guide-flute-length` | The flute-length warning | Baluster | 3 mm of flute: the two warnings, and each change they suggest |
| `guide-simultaneous` | Simultaneous finishing | Crankshaft (STEP) | Roughing and simultaneous finishing; lead angle and largest tilt as on the page |
| `guide-selection-sets` | Selection sets on a blisk | Blisk (STEP) | The five kinds of set in the two operations of the page |
| `guide-face-flow` | Face-flow finishing on a blisk floor | Blisk (STEP) | By stepover, by scallop, with a guide edge set |
| `guide-swarf` | Swarf on a blisk blade | Blisk (STEP) | Flat end, ball end, an avoid set, a negative tip extension |

The custom machine and the example post of the other two pages are in `sweep-output` and `saved-tutorial`.

#### Group C: whole jobs on the real parts (12 projects, about 16 configurations)

Realistic sequences, new defaults, where each operation starts from the stock the one before left.

| Project | Part and stock | Operations | Exercises |
| --- | --- | --- | --- |
| `job-blisk-step` | `step/valid/blisk.step`, 42 mm cylinder | Rotary roughing; simultaneous finishing (ball, Thorough gouge check); face flow on the five hub floors; swarf on the blade sides; rest machining (2 mm ball) | The heaviest project: OP-02, OP-05, OP-07, OP-28, rest; unreached areas; exact STEP contact |
| `job-blisk-stl` | `stl/blisk.stl`, 42 mm cylinder | Roughing indexed along X; helical finishing with adaptive spacing; pencil clean-up. Second configuration: axial finishing in place of helical | A real mesh; adaptive spacing; pencil on triangles |
| `job-crankshaft-step` | `step/valid/crankshaft.step`, 38 mm cylinder, held start, default tabs | Facing (unheld end); roughing; simultaneous finishing; rest machining | Sections off the rotary axis; tabs; free ends |
| `job-crankshaft-stl` | `stl/crankshaft.stl`, box stock | Facing (box sides); roughing indexed; indexed finishing at 8 angles; pencil clean-up | Box stock; 3+1 work only |
| `job-baluster-square` | Baluster, 25 mm square bar, held start, a frustum tab at the tail | Facing (round); roughing; helical finishing in rings; Finish to a point | Round facing between arcs; rings; a point beside a tab |
| `job-shouldered-shaft` | `step/valid/shouldered_shaft.step` | Roughing; helical finishing (flat end, then bull nose); pencil clean-up | Shoulders, a sharp inside corner and a fillet on exact faces |
| `job-hub-fin` | `step/valid/hub_fin.step` | Finishing with a tapered ball, Limit tip depth off and on | OP-30 (Lowest tip Z) |
| `job-drilled-rod` | `step/valid/rotary_blank_drilled.step`, turned 30 degrees | Facing (flat); helical finishing; radial drilling with pecks; edge following round the hole's rim (chamfer) | OP-10, OP-08, placement of a STEP part |
| `job-hex-bar` | `step/valid/hex_bar.step` | Swarf on the six flats; edge following along the edges (V-bit) | OP-07, OP-08 |
| `job-carved-relief` | Generated carved relief | Axial and helical finishing with a V-bit, whole part and in a region; beside a held box and a tab | Carving; regions |
| `job-two-setups` | Generated cone, cut from both ends | Setup 1 held at the start (G54); setup 2 held at the end (G55); two tools | Several setups; grouping by setup and by tool; work offsets |
| `job-imports` | `step/valid/box_inch.step`, `multi_body.step`, `revolved_spline.step`, `stl/cube_inch.stl` | One finishing operation each | Units, several solids, a B-spline surface of revolution |

#### Group D: one setting at a time, on small generated parts (12 projects, about 70 configurations)

Each project has a base (new defaults) and one configuration for each value. They are quick (seconds each), so this group is also the fast check for a pull request (item 6).

| Project | Part | Configurations |
| --- | --- | --- |
| `sweep-roughing` | Stepped cylinder in box stock | Continuous around (spiral, rings), continuous along, indexed along, index angle 90; entry by ramp, plunge and helix; Limit tool load off; adaptive spacing on (along); Extend past the stock; Plunge to remove face nubs |
| `sweep-facing` | Cone in box stock | Flat at four angles; round as a spiral and in rings; unheld end; box sides (all four, and a face at an arbitrary A); coverage Part only; beside a held start |
| `sweep-helical` | Cone and helical groove | Spiral; rings with sharp and with blended steps; negative rotation; start angle 90; adaptive spacing on, a scallop height, neither; Finishing layers; Extend both ends; each of the four entries; links that retract; retract to the safe Z; Face free ends off; a stock to leave |
| `sweep-axial` | Cone | Zig-zag and climb; adaptive spacing on and off; tangent-arc and ramp entry; a coarse step along X; the three cutting directions at a free end |
| `sweep-indexed` | Stepped cylinder | A list of angles; count 6 from 15 degrees; climb; Finishing layers |
| `sweep-simultaneous` | Lobed vase | Spiral, rings and the axial pattern; lead angle -10 and 10; largest tilt 0 and 30; Thorough gouge check off; a 2 degree angle step |
| `sweep-rest-pencil` | Stepped cylinder with a sharp inside corner | Rest after roughing, as a spiral and in rings; pencil at two crease angles, Shortest cut 0 |
| `sweep-tools` | Lobed vase | Helical and simultaneous finishing with each tool shape: flat, ball, bull nose, tapered ball, V-bit, chamfer, and the custom corner rounder of `testdata/tools/` |
| `sweep-stock-holding` | Cone | Cylinder, box and bounding-box stock; held start; held both ends with a cylinder tab, a frustum tab and three tabs round the axis; default tabs; clearance from the stock; a minimum clearance |
| `sweep-selection-roles` | `step/valid/shouldered_shaft.step` | Cut on; Contain within; Avoid with Cut short, Warn only and Ignore; Check with Cut short and Warn only |
| `sweep-edge-following` | Generated carved relief and `hex_bar.step` | Depths and tools of edge and curve following on mesh edges and on STEP edges |
| `sweep-output` | Cone, two operations, two tools | Each grouping with each shipped post; tool numbers kept and renumbered; the setup sheet; the "Example router" machine of the guide's custom-machine page; part offset and Zero at X |

#### Group E: refusals and acknowledgements (1 project, about 8 configurations)

`refusals`: configurations that must **not** write a program, each with its exit code and message in the golden file: a partial path without `--acknowledge-partial-path`, and with it; a possible collision without `--acknowledge-collision-warnings`, and with it; a tab that holds nothing; a tool with no cutting data for the stock's material; a model file changed on disk; a path beyond the machine's travel. They guard NFR-07 (a clear error, never a crash) and the rule that nothing is written while a check stops it.

#### What every strategy is in

| Strategy | Projects |
| --- | --- |
| Rotary roughing | `guide-tutorial`, every `job-` with roughing, `sweep-roughing` |
| Facing | `job-crankshaft-step`, `job-crankshaft-stl`, `job-baluster-square`, `job-drilled-rod`, `sweep-facing` |
| Helical finishing | `saved-tutorial`, `guide-` projects on the baluster, `job-blisk-stl`, `job-shouldered-shaft`, `sweep-helical`, `sweep-tools` |
| Axial finishing | `job-blisk-stl`, `job-carved-relief`, `sweep-axial` |
| Indexed finishing | `job-crankshaft-stl`, `sweep-indexed` |
| Simultaneous 4-axis finishing | `guide-simultaneous`, `job-blisk-step`, `job-crankshaft-step`, `sweep-simultaneous`, `sweep-tools` |
| Rest machining | `guide-rest-machining`, `job-blisk-step`, `job-crankshaft-step`, `sweep-rest-pencil` |
| Pencil clean-up | `job-blisk-stl`, `job-crankshaft-stl`, `job-shouldered-shaft`, `sweep-rest-pencil` |
| Face flow finishing | `guide-face-flow`, `guide-selection-sets`, `job-blisk-step` |
| Edge and curve following | `job-drilled-rod`, `job-hex-bar`, `sweep-edge-following` |
| Swarf (flank) machining | `guide-swarf`, `job-blisk-step`, `job-hex-bar` |
| Radial drilling | `job-drilled-rod` |

### 5. Where the code goes, and what a pull request run pays

- **The harness** is in `apps/openchuck-cli`, the system-level harness of verification plan sections 5 and 8: the logic in `tests/common/weekly/` (recipes, the build, the runs, the transcript), and a program `examples/weekly_library.rs` that runs it, as `examples/sample_projects.rs` and the nightly `step_mutations` example do. It is not a set of `#[test]` functions: nextest would build and list it in every pull request run, and one long test per project gives no summary table.
- **`cargo xtask weekly`** is the one command (the xtask rule of decision 0678): it builds the release `openchuck-cli`, builds `openchuck-step-worker` when a chosen project reads a STEP file, and runs the program. `--list`, `--only PATTERN`, `--group quick|guide|jobs|saved|refusals`, `--bless`, `--keep FOLDER`.
- **`cargo xtask weekly --check`** (in Fast checks, no build of the product): every project folder has a recipe, a golden file for each configuration and no stray one, and a section in the document; every section in the document has a project.
- **The pull request run pays** the build of one more example of `openchuck-cli` (no new dependency), the unit tests of the harness's own logic (written test first, named by NFR-08, GC-07 and NFR-06), and **one** small configuration run end to end in the existing `e2e` test binary, so the harness cannot stop working unseen. Estimate: under 30 s of one test share and under 20 s of build; measured before the pull request is opened and given in it (`docs/ci-performance.md`, "A new job needs an estimate").

### 6. The weekly run

- **One workflow**, `.github/workflows/weekly-regression.yml`, with **one job** on `ubuntu-latest` that builds and runs everything in order, then the small `issues` job (seconds) that alone can write issues, as in `nightly.yml`. So the run never holds more than one of the project's 20 concurrent jobs.
- **When:** Sunday 20:07 UTC. The scheduled runs of each night start at 01:43 UTC (`nightly-build.yml`, then `nightly.yml`, `coverage.yml`, the full `ci.yml`), so the weekly run ends before they begin and its result is there on Monday morning. The time is the owner's to change.
- **Budget:** about 4 to 4.5 hours of one runner a week (Verification, "Estimate"), against a job limit of 6 hours; the job's time limit is 330 minutes. Rules that keep it there: a configuration is marked heavy from a minute of generation (item 2), a configuration over 15 minutes needs a reason in the document, and the library's measured total stays under 4.5 hours. Over that, in this order: the heavy configurations drop run 2 (about 45 minutes); a project is made smaller; or the run is split into a second job that starts when the first ends, so it is still one runner at a time.
- **Build:** the release profile, so the weekly run checks the build users get; the OpenCASCADE install comes from the existing cache (`.github/actions/occt`).
- **Report:** a table in the job summary (project, configuration, result, generation and simulation time, and for a Changed one the first lines of the diff), Broken first. The transcripts and programs are uploaded as an artifact (14 days).
- **Issue:** `.github/actions/nightly-issue` with the label `weekly-regression-library`: the first failing run opens one issue with the table, each later failing run adds a comment, and the first passing run closes it.
- **By hand:** `workflow_dispatch` on any branch, with `only` (a pattern) and `bless`. With `bless` the run writes the golden files again and uploads them as the artifact `weekly-expected`, to download and commit: a pull request author needs no local build of the kernel.
- **Times:** `testdata/weekly/times.toml` records each configuration's generation time on the hosted runner when it is blessed. A run reports every configuration that took more than twice its recorded time (the margin of [decision 0725](0725-time-limited-tests-work-counts-and-calibration.md)). It is listed in the summary and in the issue; whether it also fails the run is OI-2375.

### 7. How a pull request uses it, and who updates the golden files

The library is **not a merge gate** and adds no required check.

1. **A pull request that means to change generated output** (a toolpath, a default, a message, the simulation, a post) runs the projects its change is aimed at: `cargo xtask weekly --group quick` (group D, minutes) and the projects the document lists for the strategy, or the manual run on its branch. It reviews the diff of the golden files, blesses them, and says in its description which projects changed and why. The document says for each project what it is sensitive to.
2. **What a pull request did not foresee** shows in the weekly run as Changed. The issue lists each configuration with its diff and the commits merged since the last passing run. The work is then a review: each change is traced to its pull request and blessed, or it is a regression and gets its own issue. One "weekly bless" pull request a week is the expected cost, since most weeks change some output.
3. **Broken** results (a failed gate, an overcut beyond one cell, a crash, thread counts that disagree) are defects: they are never blessed away.

### 8. The document

`docs/weekly-regression-library.md`, linked from `docs/README.md`:

- what the library is for and what it does not show (NFR-12);
- how to run one project, a group or everything, locally and on a branch; how to read a Changed and a Broken result; how to bless; how to add a project;
- **one section for each project**: the part and where it comes from, the stock and workholding, the tools, each operation and why it is there, the configurations, the requirements it touches, what kind of change it is sensitive to, what its golden file is expected to show (the warnings that are meant to be there), and its measured time;
- the table "what every strategy is in" and a table "what every setting is in", so a pull request can find the projects for its change.

## Alternatives considered

- **Commit whole golden programs.** The clearest diff, but about 140 configurations with two posts is far over the 20 MiB policy (the tutorial's one program is 1.2 MB). A separate test-data repository or Git LFS is still the open decision of architecture section 13; the fingerprint and the uploaded artifact do not need it.
- **Commit the projects as saved folders.** Easy to open, but a saved operation keeps the behaviour it was saved with, so the library would not see a change of defaults, which is most of what it is for; and every schema change would rewrite 38 folders. Group A keeps this view for the projects that are already committed.
- **Write the projects in Rust, as the end-to-end suite's `Sample` table.** Works, but a recipe file can be read in review and in the document, a project can be added without touching the harness, and `cargo xtask weekly --check` can match recipes, golden files and the document in Fast checks without building the product.
- **Nextest tests behind a profile**, as the nightly long tests. Each would be compiled and listed in every pull request run, and a debug build generates several times slower; the release program on one runner is cheaper and checks the shipped build.
- **Several runners in parallel.** Shorter, but the aim is the opposite: the run is weekly and may be slow.
- **Windows and macOS too.** The golden programs of the pull request run already compare three platforms; the owner asked for Linux only.
- **Tolerant comparison of numbers** (as the carving golden files, 1.5e-6). It would hide the small changes the library exists to show. If a value turns on the runner's processor, that is a finding for policy 7, handled as OI-319 was (OI-2372).

## Consequences

When this record is accepted, the build adds, in one pull request:

- `testdata/weekly/` (recipes, golden files, `times.toml`) and its row in `testdata/README.md`;
- the harness in `apps/openchuck-cli` and `cargo xtask weekly`;
- `.github/workflows/weekly-regression.yml`, with the checklist of `docs/ci-performance.md` filled in and its "Where checks run" table given a Weekly row;
- `docs/weekly-regression-library.md`, a row in `docs/README.md`, a line in section 8 of the verification plan, and a row for the label in the nightly issue list;
- a rule in `AGENTS.md` and `CLAUDE.md`: a change that means to alter generated output runs the projects it is aimed at and blesses them (item 7);
- the label `weekly-regression-library`.

The golden files are blessed on a hosted runner (the manual run), not on a developer's machine, so the first scheduled run compares like with like (OI-2372).

**Cost:** one runner for about 4 to 4.5 hours a week, and the weekly review of what changed. Nothing is added to a pull request run but the build and tests of item 5.

## Open items

| ID | Item |
| --- | --- |
| OI-2372 | Whether the golden files are the same on every hosted Linux runner. Native floating point can differ in the last bit between processors (OI-319; glibc chooses some functions by the processor), and [decision 0113](0113-toolpath-choices-rounding-cannot-flip.md) made the path's choices safe against it for the programs compared today. The first runs of the library show whether any of its transcripts turns on the runner; one that does is a determinism finding to fix or record, not to mask. |
| OI-2373 | Gate 3 for the library's larger LinuxCNC programs. `docs/reference-jobs.md` leaves open where the blisk programs' replay in LinuxCNC runs (about 40 minutes for three). The weekly job could replay a chosen set after the comparison, on the same runner, with the Docker image of `docker/linuxcnc`. Not in this proposal's budget; the owner's decision. |
| OI-2374 | The showcase projects (the `Showcase-Projects` repository; today the spiral tree) as weekly projects. They need the showcase's Python model build and a second checkout, and their generation takes hours, so they are left out of the first library. |
| OI-2375 | Whether a configuration that takes more than twice its recorded time fails the weekly run or is only reported (item 6). Reported only at first, until a few weeks of times show the spread on hosted runners. |
| OI-2376 | A comparison of two runs' programs that gives, for each changed program, the lines changed and the largest change of each axis word, so "moved by 0.0004 mm" and "a different path" can be told apart without reading the diff. A review aid, after the library exists. |

## Verification

This record proposes; what follows is what was measured to size it. Environment: a 4-vCPU Linux container (15 GB), `main` at `bc7662f`, cargo 1.97.0, `openchuck-cli` 0.94.0 built with `cargo build --release`.

### What was run

| Project | Operations | Generate and post, 4 threads | Simulate | Result |
| --- | --- | --- | --- | --- |
| Tutorial (`testdata/examples/baluster/baluster-project`, as saved) | Rough, Finish | 32.0 s | 33.4 s | Exit 0; 41,648 moves; a 1.2 MB program; replay matches; most material left 0.9239 mm, deepest overcut 0.0490 mm |
| Reference projects `cone`, `cone_axial`, `cone_indexed`, `groove`, `sphere` (written by the `sample_projects` example) | One each | 0.2 to 0.9 s | 2.8 to 4.3 s | Exit 0 |
| Reference project `cone_held_tabs` | One | 4.7 s | 8.2 s | Exit 0 |
| Reference project `lobed` | One | 3.3 s | 7.6 s | Exit 0 |
| `first_cut` | Its operations | 20.0 s | 28.2 s | Exit 0; 12,858 moves |
| Blisk as a mesh (`stl/blisk.stl`, 42 mm cylinder) | Rough; helical Finish with adaptive spacing; Pencil | 4 min 10 s | 3 min 31 s | Exit 0; 145,271 moves; a 4,096,751-byte program; 15 warnings, 23 notes; estimate 6:26:37; most material left 2.1512 mm, deepest overcut 0.0540 mm |
| Crankshaft as STEP (`step/valid/crankshaft.step`) | Rough; simultaneous Finish with the Thorough gouge check | 2 min 46 s | not run | Exit 0; 95,762 moves; a 2.6 MB program; 16 warnings, 33 notes; estimate 4:50:04 |
| Blisk as STEP (`step/valid/blisk.step`) | Rough; simultaneous Finish with the Thorough gouge check | 11 min 40 s | not run | Exit 0; 177,910 moves; a 5,337,410-byte program; replay matches; 17 warnings, 83 notes; estimate 14:27:05 |

The commands were `openchuck-cli --threads 4 regenerate PROJECT --post makera-z1 --tool-numbers keep --out FOLDER --acknowledge-collision-warnings --acknowledge-partial-path` and `openchuck-cli --threads 4 simulate PROJECT`, timed with `time`. The three larger jobs were made by hand for the measurement (operation files written into copies of the example projects, in a scratch folder); they are not the library's recipes and are not committed. All times but those of the crankshaft and the blisk as STEP were taken while a build of the STEP kernel was using the same four cores, so they are upper limits.

Builds: `cargo build --release -p openchuck-cli` took 2 min 16 s; `cargo build --release --locked -p openchuck-import --features kernel --bins` (the STEP worker, with OpenCASCADE built from source) took about 23 minutes. The weekly job takes OpenCASCADE from the cache of `.github/actions/occt`.

### What the measurements settled

- **Whole programs cannot be the golden output.** One job's program is 4.1 to 5.3 MB; the policy allows 1 MiB a file and 20 MiB in all (item 3).
- **The thread-count check of item 2 holds today.** On `lobed` and `first_cut`, `regenerate` at 4 threads and at 1 thread wrote byte-identical Makera programs (71,294 and 224,353 bytes) and the same messages, and the LinuxCNC run printed the same warnings, notes and summaries as the Makera run.
- **`regenerate` and `simulate` do not print the same lines**, so item 2 compares only the operations' `summary:` lines between them. On the tutorial and the blisk mesh the `summary:` and `estimate:` lines and most notes were the same; `simulate` adds a tool-load note for each operation and its own tool-load warnings, and `regenerate` adds the checks before writing and the "has not been simulated" warnings.
- **Configurations of a minute or more need the shorter sequence** (item 2, "heavy"): two operations on the blisk STEP part take 11 min 40 s at 4 threads, so a run at 1 thread would take over half an hour.
- **One project will be over the 15 minutes of item 6**: `job-blisk-step` has five operations, of which the two measured take 11 min 40 s. Its roughing is 103,021 moves (a programmed time of 12.5 hours), which is what the part needs with a 3 mm tool; the document gives this as its reason.

### Estimate

| Part of the run | Configurations | Estimate |
| --- | --- | --- |
| Build of `openchuck-cli` and the STEP worker (release), OpenCASCADE from the cache | | 15 min (about 45 when the cache is cold) |
| Group A, saved projects | 19 | 15 min |
| Group B, guide examples | 30 | 95 min |
| Group C, whole jobs | 16 | 100 min |
| Group D, one setting at a time | 70 | 25 min |
| Group E, refusals | 8 | 5 min |
| **Total** | **about 140** | **about 4 h 15 min** |

A light configuration is counted as its generation time, plus the longer of the 1-thread generation (taken as three times the 4-thread one) and the simulation; a heavy one as its generation time, plus the longer of twice that and the simulation. `job-blisk-step` is counted as 45 minutes and each configuration of `job-blisk-stl` as 12. A hosted Linux runner of a public repository has four cores, as the container measured has, but how fast it is beside the container is not known until the first run there.

**Not verified:** no recipe, harness or workflow exists yet, so the configuration count, the size of the golden files and the total time are estimates. Whether every configuration in the tables generates is not known: some may be refused by the program (the blisk as an STL was refused by simultaneous finishing under OI-318) and will be replaced or kept as an expected refusal when the library is built. No run has been made on a hosted runner.
