# Command line

`openchuck-cli` is OpenChuckCAM without a window. It opens, checks and changes a project folder, regenerates its toolpaths, simulates them and writes the G-code, so you can script a job or run it on a computer with no screen. It reads and writes the same project folders as the program with a window.

> [!WARNING]
> Every run that writes G-code ends with the program's notice: generated G-code must be verified by you before it is run on a machine. OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup. See [Checking G-code before you run it](../safety/checking-gcode.md).

The command line cannot add or change operations: make them in the program window. It can do everything else a job needs: create a project, import and place the model, choose the machine, set up the stock and the workholding, add tools, and regenerate, simulate and post a project that has operations.

## Running it

```text
openchuck-cli <command> [options]
openchuck-cli --help
openchuck-cli <command> --help
```

In the commands below, `PROJECT` is a project folder.

These options work with every command:

`--threads N`
: The number of worker threads. The default is one per core. The output is the same whatever the number.

`--job-memory PERCENT`
: The share of the computer's memory one toolpath job may use, from 10 to 90 in steps of 5; the default is 50. The command line does not read the program's settings. Adaptive spacing that would need more is stopped with an error and nothing is made for that operation; other strategies and other memory a job uses are not limited by it.

`--create`
: If the folder has no `project.toml`, create a project there. Without it, the command asks on a terminal and otherwise stops with an error.

`--version`
: The version, the commit it was built from, and the version of each part.

Results go to standard output. Warnings, notes and questions go to standard error. The command asks a question only when it runs in a terminal: to create a project, about the unit of an imported model, and to confirm the tool numbers. In a script, give the answer as an option instead.

| Exit code | Meaning |
| --- | --- |
| 0 | The command worked. |
| 1 | An error, printed as `error: ...`, or a check failed. |
| 2 | The command line itself was wrong, for example an unknown option. |

## Projects

`new PROJECT [--name NAME]`
: Creates an empty project. The folder is created if needed. The name defaults to the folder's name.

`validate PROJECT`
: Opens the project, checks its files, checks that each model file still matches what was imported, and regenerates to show every note. A model that cannot be read, has changed or is missing is an error. Writes nothing.

`report PROJECT`
: Prints a summary: the models, setups and operations, the machine profile with where each value came from, each setup and its checks, and each tool. Writes nothing.

`resave PROJECT`
: Loads and saves the project, rewriting only the files whose text changes.

## Models

`inspect PATH [--units U]`
: Prints the size, bounds and checks of a model file, or of every model in a project. `--units` (`um`, `mm`, `cm`, `m` or `in`, default `mm`) applies to a file.

`import PROJECT FILE [--link] [--units U]`
: Adds a model to the project. By default the file is copied into the project's `models/` folder; `--link` leaves it where it is and refers to it by its path, so the project breaks if the file moves.

`copy-model PROJECT [MODEL]`
: Copies linked models into the project's `models/` folder. Without `MODEL`, every linked model.

`units PROJECT MODEL UNIT`
: Sets the unit a model was drawn in: `um`, `mm`, `cm`, `m`, `in`, or `default`.

`transform PROJECT MODEL [STEPS...] [--clear]`
: Adds placement steps, applied in order after the model's existing ones: `translate=X,Y,Z`, `rotate=AXIS:DEGREES`, `scale=FACTOR`, `mirror=AXIS`, `centre` (onto the rotary axis), and `orient=DIRECTION` (for example `orient=+z`: turn that direction onto the rotary axis and centre the part). `--clear` removes the existing steps first.

A model can be named by its ID, its path or its file name.

## The machine

`machines [--library FOLDER]`
: Lists the built-in machine profiles and those in a library folder, with how many values are unconfirmed.

`machine PROJECT [PROFILE] [--library FOLDER] [--clear]`
: Shows the project's machine profile, every value marked `confirmed` or `UNCONFIRMED` with its source, or sets it. `PROFILE` is a built-in name such as `makera-z1`, a profile in the library folder, or the path of a profile file. The project keeps its own copy. `--clear` removes it. See [Machine profiles](machine-profiles.md).

## Setups

`setup PROJECT [SETUP] [options]`
: Adds a setup (`--new NAME`) or changes one, then prints its checks. With no options it only prints them.

| Option | Value |
| --- | --- |
| `--new NAME`, `--name NAME` | Add a setup, or rename one. |
| `--part MODEL` | The part, or `none`. |
| `--stock` | `cylinder=DIAMETER,LENGTH,X_START`, `box=X0,Y0,Z0,X1,Y1,Z1`, `bbox=OFFSET` (the part's bounding box grown by the offset), or `none`. In millimetres. `X_START`, `X0` and `X1` are along the rotary axis and are measured from the work zero (**Zero at X**; if you give `--work-x` in the same command, from that one); the other numbers are in the model frame. |
| `--material NAME` | The stock material, or `none`. It chooses the tools' cutting data. |
| `--part-offset MM` | Moves the part along the rotary axis; the stock, tabs and work zero stay. |
| `--work-offset G54` to `G59` | The work offset register. |
| `--work-x MM` | **Zero at X**: where the work zero is along the rotary axis, measured from the machine's rotary reference point. It moves only the program's X0: the stock, the held regions and the tabs stay where they are, and the X values typed for them are measured from this zero. |
| `--clearance RADIUS,SAFE_Z` or `machine` | The safe cylinder and safe Z, or the machine profile's. |
| `--min-clearance MM` or `machine` | The smallest safe cylinder allowed. |
| `--clearance-from-stock MM` or `off` | A margin added to the stock's radius for the safe cylinder. |
| `--held-start LENGTH[,DIAMETER]`, `--held-end ...` or `none` | The [held region](../glossary.md#held-region) at the low-X or high-X end, never cut. |
| `--tab SPEC` | A tab: `cylinder=X_START,LENGTH,DIAMETER` or `frustum=X_START,LENGTH,START_DIAMETER,END_DIAMETER`, optionally followed by `@COUNT,START_ANGLE,RADIAL_OFFSET`. `X_START` is measured from the work zero. Repeat it for more tabs. |
| `--clear-tabs`, `--default-tabs` | Remove the tabs first, or add the default head and tail tabs worked out from the part. `--default-tabs` adds the tab for each end that can have one and says where it put it; for an end that cannot (the part comes to a point there, or a held region reaches the part) it prints a warning with the reason, and you add that tab by hand with `--tab`. It is refused, naming both ends, when neither end can have a default tab, and when the setup already has tabs. |

The workholding is checked as **Apply** checks it: a tab outside the head and tail zones is refused, and nothing is saved; a tab shorter than a tool of the setup is wide, an automatic tab with no room and tabs that overlap are saved, each with a `warning:` line. The printout includes where to set the work offset on the machine, for example "set G54 to machine X ... Y ... Z ... at A 0".

## Tools

`tools PROJECT [--library FOLDER]`
: Lists the project's tools with their checks and, with `--library`, how each differs from the library. The project's copy is always the one used.

`tool PROJECT TOOL [options]`
: Shows a project tool, or changes it. `TOOL` is a name, an ID or `T<number>`.

  - `--add --library FOLDER` copies the tool from the library into the project, with the number from the machine's tool set, or the next free number.
  - `--update --library FOLDER` replaces the project's copy with the library's, keeping its number.
  - `--number N`, `--length-offset N`, `--diameter-offset N` set the T number and the H and D registers (`0` follows the tool number).
  - `--stick-out MM` sets how far the tool sticks out of the collet, tip to collet face, which the tool-length checks use; `--stick-out none` leaves it to their assumption, the flute length + 5 mm.
  - `--remove` takes it out of the project.

`tool-numbers PROJECT [--auto | --set TOOL=NUMBER ...] [--max N]`
: Shows the tool numbers the program will use, or changes them and saves them in the project. `--auto` numbers the tools in order of first use from 1; `--set` gives one tool a number and can be repeated.

`library LIBRARY <subcommand>`
: Works with a tool library folder: `list`, `import FROM`, `export TO [TOOLS...]`, `profile TOOL FILE` (give a tool a custom profile), `store PROJECT TOOL` (copy a project's tool into the library), and `tool-set MACHINE [--set NUMBER=TOOL ...] [--unset NUMBER ...]`. See [Tool library](tool-library.md).

The command line does not install the ready-made tools: the program window installs them into your tool library the first time it starts. Point `--library` at that folder (see [Tool library](tool-library.md#where-the-library-is-kept)).

## Regenerating and writing G-code

`regenerate PROJECT [options]`
: Regenerates every toolpath. With `--post` and `--out`, it writes the G-code.

| Option | Default | What it does |
| --- | --- | --- |
| `--post POST` | none: toolpaths only | `makera-z1`, `linuxcnc`, or the folder of a post of your own. See [G-code and posts](gcode-and-posts.md). |
| `--out FOLDER` | none: a summary only | The folder to write into. It needs `--post` or `--setup-sheet`. |
| `--tool-numbers keep` or `auto` | none | Confirms the tool numbers shown (`keep`), or numbers the tools in order of use (`auto`). Required with `--post` when no terminal can ask. A change is saved in the project. |
| `--grouping` | `setup` | How the program is split into files: `project` (one file; only for a project with one setup), `setup`, `operation`, or `tool`. |
| `--setup-sheet` | off | Also writes the setup sheet as HTML and PDF. It needs `--out`. |
| `--sheet-units` | `mm` | The unit of the lengths on the setup sheet: `mm` or `in`. An inch sheet says so at the top and gives the millimetres of the values entered at the machine in brackets. The G-code is in millimetres either way. |
| `--acknowledge-partial-path` | off | Writes the files even though an operation's path is partial (see [Operations and strategies](operations.md#a-partial-path-must-be-acknowledged)), for this run only. Without it, nothing is written while a path is partial. |
| `--acknowledge-collision-warnings` | off | Writes the files even though they hold possible collisions of the tool, its shank or its holder (see [Operations and strategies](operations.md#possible-collisions-must-be-acknowledged)), for this run only. Without it, nothing is written while there is one. Read each warning first. |
| `--thorough-gouge-check` | as saved | Turns on the **Thorough gouge check** of every simultaneous finishing operation for this run only, without saving it, including an operation saved with it off (a new operation has it on already) (see [Simultaneous 4-axis finishing](operations.md#simultaneous-4-axis-finishing)). Generation takes longer: on most test parts 1.1 to 1.8 times, and on a bladed disk read from a STEP file 3.6 times with a ball end and 14 times with a flat end (the [table there](operations.md#simultaneous-4-axis-finishing) has each measurement). |
| `--acknowledge-unheld-tabs` | off | Writes the files even though a retaining tab does not meet the part and so holds nothing there (the warning says which tab), for this run only: the part may drop or shift when it is cut free. Without it, nothing is written while there is one. Read each warning first. |

While `regenerate` or `simulate` runs in a terminal, a line on the error output shows its progress and, after about ten seconds, an estimate of the time left, as the status bar does: `Generating… 42 %, about 3 min left`. The line is cleared when the run ends. When the output goes to a file or another program, nothing is shown, so a script's output is as before.

`validate`, `regenerate` and `simulate` each print a `summary:` line for each generated operation: its moves, cut length, A travel, A unwinds, programmed time (the moves at their programmed feeds) and [estimated time](../concepts/simulation.md#estimated-machining-time). An `estimate:` line then gives the whole run's estimated time and what it includes. Neither is the machine's real time.

With `--out`, `regenerate` checks before it writes anything, as the export in the program window does. It makes each program in memory, reads it back and replays it, and runs the export's checks, then prints them under `checks before writing the G-code:`:

- an `error:` line for each check that stops the export, such as a program whose replay does not match its toolpath; then `error: 1 check(s) above stop the G-code from being written; nothing was written`, and the command ends with exit code 1. No file is written.
- a `warning:` line for each check that does not stop it, such as an operation that has not been simulated, or machine values that are not confirmed. The files are written.

A possible collision (see [Operations and strategies](operations.md#possible-collisions-must-be-acknowledged)) is listed as a warning in the same words as Messages, for example "Flute length (operation 'Finish', tool '...'): ...", ending "A possible collision: acknowledge it before the files are written", and stops the files from being written unless you pass `--acknowledge-collision-warnings`. A tab that does not meet the part holds nothing and has a flag of its own: without `--acknowledge-unheld-tabs` the run stops and writes nothing, with "This result has 1 tab that holds nothing, which must be acknowledged before the files are written: Tab (setup 'Setup 1'): tab 1 (diameter 4.000 mm) does not meet the part at its head end: ... Read it, then acknowledge it to write the files. Pass --acknowledge-unheld-tabs to write the files." The flag asks nothing, so the command line runs unattended. A tab shorter than the tool is wide is a `note:` and asks for neither flag.

With the flag the files are written, and the run says `warning: writing with 2 possible collisions acknowledged for this run: check each before running the program`. The flag holds for that run only.

Then, for each file, it prints the number of moves and whether the replay matches the toolpath, and last the notice, which it prints on every run. A project with no operations writes no G-code file, and so has nothing to check.

For example, with a post whose template writes a move that goes nowhere, nothing is written:

```text
checks before writing the G-code:
error: 01-setup-1.ngc failed its checks (the replay does not match). Look at the checks in the messages and fix the operation.
warning: Operation 'Rough' has not been simulated. Run the simulation to see what it removes.
warning: Operation 'Finish' has not been simulated. Run the simulation to see what it removes.
error: 1 check(s) above stop the G-code from being written; nothing was written
```

`simulate PROJECT [--cell MM] [--thorough-gouge-check]`
: Regenerates and simulates the material removal of every operation, then compares the stock left with each setup's part: the most material left and the deepest overcut, and every rapid move that removes material, with how deep it goes into the stock and the volume. It exits with 1 if it finds an overcut deeper than one cell or a rapid move that goes deeper than one cell into the stock; a rapid no deeper is listed only. Under each operation a `tool load:` line gives its heaviest cut section against the operation's limit, how many stretches of the path are past it, and its removal rate, average and highest (see [Tool load and removal rate](../concepts/simulation.md#tool-load-and-removal-rate)). `--cell` sets the simulation's cell size, from 0.025 mm to 1 mm (default 0.1 mm), and saves it in the project: finer costs time and memory. `--thorough-gouge-check` is as for `regenerate`.

`gcode-sim PROGRAM REPORT [--tolerance T] [--source-lines FIRST:LAST]`
: A check the project uses: compares the report of a run in the LinuxCNC simulator with the program it ran.

## A bug-report file

`bug-report --out FILE [--log-folder FOLDER] [--project PROJECT [--models]] [--program FILE]...`
: Writes one `.zip` file for a bug report, as **Help > Save files for a bug report…** does: the build information always; the log files from `--log-folder` (the folder **Help > About** shows); the project's own files with `--project`, its model files too with `--models`, and each `--program` file. It prints what the file holds. Folder names show your home folder as `~`. Nothing is sent anywhere. See [Reporting a problem](../reporting.md#the-bug-report-file).

## An example

This takes the finished tutorial project from the repository, [`testdata/examples/baluster/baluster-project`](https://github.com/OpenChuckCAM/OpenChuckCAM/tree/main/testdata/examples/baluster/baluster-project), and writes its G-code and setup sheet. Copy it first, so the example stays as it is:

```text
cp -r testdata/examples/baluster/baluster-project baluster
openchuck-cli validate baluster
openchuck-cli tool-numbers baluster
openchuck-cli simulate baluster
openchuck-cli regenerate baluster --post makera-z1 --tool-numbers keep --out baluster-out --setup-sheet --acknowledge-collision-warnings
```

`tool-numbers` shows `T104 Z1 O-flute 3.175x25` and `T204 Z1 ball 3.175x22`. The project's roughing tool, T104, may be too long to clear the workholding within the Z travel on the Makera Z1 (the [tutorial](../tutorial/07-operations.md) explains it), which is a possible collision, so `regenerate` writes the files only with `--acknowledge-collision-warnings`: read the warning first. The last command checks the program, writes `01-setup-1.nc`, `baluster-setup-sheet.html` and `baluster-setup-sheet.pdf` into `baluster-out`, and prints:

```text
  01-setup-1.nc: 41648 moves; replay matches the toolpath (tip 0.0007 mm, A 0.0005 deg; cut 4064.8 s, toolpath 4064.3 s)
wrote baluster-out/baluster-setup-sheet.html
wrote baluster-out/baluster-setup-sheet.pdf
baluster: 2 toolpath groups, 1 G-code files
Generated G-code must be verified by the user before it is run on a machine. OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup.
```

Before that, on standard error, it prints what the run found, each at its level, then the checks that did not stop the export:

```text
warning: Tool load (operation 'Rough', tool 'Z1 O-flute 3.175x25'): limit tool load left 3 heavy stretches shorter than three tool diameters as they are, the deepest with the tool tip at X 62.879, A 9557.5°, with 4.211 mm of stock over the pass where the largest cut section allows 2.000 mm. ...
warning: Tool load (operation 'Rough', tool 'Z1 O-flute 3.175x25'): limit tool load could not keep 2 heavy stretches within the largest cut section of 6.35 mm²: cut in two layers of half the Stepdown, the worst with the tool tip at X 21.790, A 2447.5° still takes 2.277 mm where 2.000 mm is allowed. Take a smaller Stepdown or Stepover there.
note: Feed limit (operation 'Rough'): 13234 moves were limited by the machine's feed limits. In the worst case the target was 1000.0 mm/min, but the move was reduced to 11.0 mm/min to stay within the machine's capabilities.
note: Feed limit (operation 'Finish'): 19443 moves were limited by the machine's feed limits. In the worst case the target was 500.0 mm/min, but the move was reduced to 0.5 mm/min to stay within the machine's capabilities.
note: Shoulders (operation 'Rough'): the part has a step across the rotary axis (a shoulder facing along X): the tool makes one extra turn round the axis, without moving along it, at X 49.889, so the shoulder keeps only the stock to leave.
note: Links (operation 'Rough'): 3 links between adjacent passes stayed down: one move at the cutting feed, checked against the part and the stock, with no lift.
note: Ramp entry (operation 'Rough'): 23 passes, from pass 37 to pass 91 (37, 38, 39 ... 57, 75, 91) are single points with no path for a ramp to follow, so they are entered by a straight plunge, as Plunge where no ramp fits asks; a plunge takes the whole descent in one move, a depth per traverse of up to 1.678 mm.
note: Free ends (operation 'Finish'): the end face at X 61.000 has nothing beyond it: the tool goes down beside it in 5 layers of 1 mm to the rotary axis, turning once round the axis in each.
note: Held region (operation 'Finish'): no part of the tool comes within 0.500 mm of the held region at the start of the stock, so the surface beside it is not cut there, and corners beside it may keep more. The setup's Workholding section shows where the tools keep clear.
note: Links (operation 'Finish'): 6 links between adjacent passes stayed down: one move at the cutting feed, checked against the part and the stock, with no lift.
note: Rotary axis (operation 'Finish'): moves 19480 to 19551 (72 moves): A turns with the contact point at the rotary axis during these moves, so the contact point barely moves and the rotary axis's speed limit sets the time taken (0.167 s); the feed set is 500.0 mm/min.
summary: operation 'Rough': 23393 moves, cut length 10286.2 mm, A travel 78074.1 deg, 11 A unwinds, programmed time 45:26, estimated time 45:26
summary: operation 'Finish': 20091 moves, cut length 6160.0 mm, A travel 47257.6 deg, 0 A unwinds, programmed time 26:34, estimated time 26:34
estimate: 1:12:00 in all. Estimated time: the moves at their feeds within the machine's feed limits, with no limit on the A axis's acceleration, as the machine profile gives none, and 2 tool changes taking no time, as the machine profile gives no tool-change time. It leaves out the linear axes' acceleration and fixturing. It is an estimate, not the machine's real time.
short-block settings: Report (machine profile), 7.000 ms (machine profile), 32 blocks (machine profile)
checks before writing the G-code:
warning: Tool load (operation 'Rough', tool 'Z1 O-flute 3.175x25'): ... (the two warnings above, again)
warning: Tool length (tool 'Z1 O-flute 3.175x25', setup 'Setup 1'): tool 104 may be too long to clear the workholding within the Z travel: ... A possible collision: acknowledge it before the files are written
warning: Operation 'Rough' has not been simulated. Run the simulation to see what it removes.
warning: Operation 'Finish' has not been simulated. Run the simulation to see what it removes.
warning: writing with 1 possible collision acknowledged for this run: check each before running the program
```

`validate`, `regenerate` and `simulate` print each message of the run as the program's **Results** tab shows it: a `warning:` line for something that may be a problem when you machine, and a `note:` line for information, where the goal was met with a compromise. Each line starts with what it is about, as in Messages: "Held region (operation 'Finish'): …". The moves the machine's feed limits slowed are one `note:` line for each operation, and notes about consecutive moves that say the same thing are one line, with the moves' numbers ("moves 19480 to 19551 (72 moves)").

Each command runs on its own, so the `simulate` run before does not count as a simulation for `regenerate`: read its result yourself. Measure the machine values on your own machine, confirmed or not (see [Confirm machine profile values](../how-to/confirm-machine-values.md)).

"Replay matches the toolpath" means the file says what the toolpath says. It does not mean the program is right for your machine, stock or fixture.

A project started on the command line goes as far as the setup and its tools; add the operations in the program window:

```text
openchuck-cli new baluster2
openchuck-cli import baluster2 testdata/examples/baluster/baluster.stl
openchuck-cli machine baluster2 makera-z1
openchuck-cli transform baluster2 baluster.stl centre
openchuck-cli setup baluster2 --new "Setup 1" --part baluster.stl --stock cylinder=24,63,-1 --material Hardwood --held-start 8
openchuck-cli tool baluster2 "Z1 ball 3.175x22" --add --library ~/.config/OpenChuckCAM/tools
```

The library path is the Linux one; see [Tool library](tool-library.md#where-the-library-is-kept) for the others.
