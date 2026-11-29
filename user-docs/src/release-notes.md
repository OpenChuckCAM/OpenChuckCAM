# Release notes

What changed in each release of OpenChuckCAM, what it cannot do yet, and which Makera Z1 machine values were confirmed for it. The *Development version* section at the end lists what has changed since the last release. Each release adds a section headed with its version number, newest first, before it is released. The release workflow refuses to publish a release whose section is missing.

Every section ends with the same reminder: generated G-code must be verified by you before it is run on a machine.

## 0.55.1

A fix release for 0.55.0. It fixes how three kinds of move are timed; everything else is as in 0.55.0.

### Fixed

- **A 4-axis program refused for a feed a fraction over the Z limit.** Writing the G-code of some 4-axis finishing operations on the Makera Z1 could fail its checks with a message such as "F650.9 is above the limit 650", and no change of feed or limit helped. The cause was a move whose small sideways change is lost when the position is written to three decimals: it was timed for the X and Y limit, but the written block moves only Z and A, so the checks hold it to the Z limit. Such moves are now timed for the Z limit, so the program is written. A few moves of this kind are slower than in 0.55.0, by up to half where the Z limit is half the X and Y limit; they are rare, because their sideways change is about a thousandth of a millimetre (#929).
- **A program refused for a tiny turn of the rotary axis.** A cutting move that only turns the rotary axis by a few thousandths of a degree, with the tool standing still, could be written with a small sideways step and a feed far above the machine's limit, so the program failed its checks. Such moves are now timed for that step (#943).
- **A program refused for a small turn of the rotary axis on the Makera Z1.** On the Makera Z1, which counts the rotary axis's travel in its feed, a cutting move that only turns the rotary axis, with the tool standing still at an angle between two written steps, could be written with a small sideways step, and its feed then counted the turn round the part against the X and Y limit, so the program failed its checks. Such turns are now timed for that (#948).

### Known limitations and known issues

Those of [0.55.0](#0550) still apply, apart from the fixes above, and so do its list of Makera Z1 values that are confirmed and not confirmed.

The Makera Z1 air cut of 0.55.0 was not repeated for this release: the project owner carried it over, because the air-cut reference job's programs from 0.55.1 are identical to those from 0.55.0 for both posts. In the other test programs that changed, only feeds changed, and none is higher than in 0.55.0.

Generated G-code must be verified by you before it is run on a machine. OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup.

## 0.55.0

The first release of OpenChuckCAM, an alpha (2026.1-alpha). It is for trying the program out and for reporting what you find. Expect rough edges, and expect the project file format and the generated programs to change in later releases.

### What is in this release

- **Models.** Import STL (ASCII and binary) and STEP files. A STEP part keeps its exact faces and edges for selection, drilling and swarf.
- **Setups.** Stock, [held regions](glossary.md#held-region) for the chuck and the tailstock, [tabs](glossary.md#tab), and a [machine profile](glossary.md#machine-profile) for each setup.
- **Strategies.** Rotary roughing; Facing (flat, round, the unheld end and box sides); helical, axial, indexed and simultaneous 4-axis finishing; rest machining; pencil clean-up; face flow finishing; edge and curve following; swarf; radial drilling. See [Operations and strategies](reference/operations.md).
- **Simulation** of the stock as it is cut, with deviation colours and a probe.
- **Posts** for the Makera Z1 and for LinuxCNC, a setup sheet with each program, and a [command line](reference/command-line.md), `openchuck-cli`, that regenerates, simulates and posts a project without a window.
- **Messages.** Errors, warnings and notes about each operation, setup and export, in one place. Possible collisions and partial paths must be acknowledged before any G-code is written.
- **Example projects** in a separate download, used by the tutorial and the worked examples.

### Known limitations

[Known limitations](start/limitations.md) lists what the program cannot do yet. The most important for this release:

- **Very little has run on a real machine.** The recorded runs are attended air cuts of the project's ten reference programs and of one first-cut program, and one small first cut in tooling board, all on one Makera Z1. Nothing has been run on any other machine.
- **The accuracy of a cut part is not yet shown.** The first cut ran with no unexpected event and matched the simulation, but the measured cone diameters were 0.14 to 0.49 mm larger than the model, and the part sat about 1.4 mm toward the tailstock because of how the part's zero along X was set. Further cut testing is planned.
- **Rotary precision** was measured once, on one Z1: A returned within 0.01 mm and repeated within 0.01 to 0.02 mm at a 23 mm radius, approached from one side. See [the built-in Makera Z1 profile](reference/machine-profiles.md#rotary-positioning-on-the-makera-z1).
- **Collisions with the machine are not checked.** The program does not model the chuck, the tailstock, the spindle, the tool holder or the machine body.
- **The programs are not signed.** macOS refuses to open the program the first time and Windows SmartScreen may warn. [Install and first run](start/install.md) and the README in each download give the steps.
- **The macOS build has not been tried by hand**, and it is for Apple silicon only. The Windows build has had less hands-on use than the Linux build.
- **The end of a pointed part.** Past the part's end, finishing runs on at the height of its last point, so a core of stock stays past a pointed or domed end unless **Face free ends** or Facing takes it down.
- **Partial paths.** With [adaptive spacing](glossary.md#adaptive-spacing) on, a finishing operation can stop short and ask you to accept a partial path. A partial path is not complete.
- **No screen reader support**, and the project format may change in a later release.

**Makera Z1 values.** The built-in Makera Z1 profile was measured on the project owner's Z1 (firmware 1.1.2 and 1.1.3, the supplied chuck), and every value in it is marked confirmed: the rotary axis, A direction and A range, the axis height, the rotary reference point, the travel, the feeds and rapids (A at most 1800 degrees per minute), the lowest spindle speed, the spindle to axis distance, the tool length measurement, the minimum block time and the 45 mm clearance values. Not confirmed, or only in part:

- the highest spindle speed, 13000 rpm (stated, but no run was recorded);
- the block window of 32 blocks (from the firmware, not measured);
- the clearance values, which hold only for the supplied chuck with its jaws reversed and fully open;
- the highest tool number, 1000, which is the program's choice, not the controller's;
- how straight the A axis runs along X, which the profile does not hold: on the owner's Z1 it was slightly off;
- other firmware versions, other Z1 machines and other chucks.

A value can differ on your machine, confirmed or not: see [Confirm machine profile values](how-to/confirm-machine-values.md). On the owner's Z1, setting G54 with `G10 L2` and a Z word cleared the tool length offset; check the offsets with `$#` after you set them.

### Known issues

The open bugs at this release, most serious first in each group. The number is the issue on the [issue tracker](https://github.com/OpenChuckCAM/OpenChuckCAM/issues?q=is%3Aissue+is%3Aopen+label%3Abug).

**Programs, and settings you could rely on wrongly**

- Swarf: the lead, ramp or helix at the start and end of a pass is checked only against the cut faces, so it can run into a neighbouring wall or floor with no warning. Check the ends of every swarf pass in the simulation (#572).
- Simultaneous finishing: **Largest lean on hidden surfaces** has no effect. Read the lean in the operation's note instead (#619).
- A copied machine profile keeps the "Confirmed" marks of the values you did not edit. Treat every value in a copy as unconfirmed (#603).
- Your own post definitions: coolant on never writes `M9` (#598); `unwind = "rotate"` writes no move, which affects the built-in LinuxCNC post but not the Makera Z1 post (#599); the safety-notice check accepts the notice anywhere in the program, so write it as comment lines at the start (#574).
- A hand-edited tool profile accepts an impossibly large radius (#628).
- Rest machining and helical finishing can warn "the contact feed is 0.0 mm/min" at the free end of the part; check the feeds near the tip (#510).
- Axial and simultaneous finishing: the simulation can report rapids that remove material, some as 0.000 mm³. Look at each one before you acknowledge it (#801).

**Operations that refuse or are slow**

- Facing refuses every STEP part ("no established projection bound"). Import the part as STL for Facing, or face the stock to length before it goes in the chuck (#800).
- Face flow refuses a closed shape whose edges do not join, such as a cylinder. Split the face along its seam in your CAD program (#791).
- End facing on a round bar can be refused at posting with larger slices; use a **Stepdown (band along the tool)** of about 1 to 1.5 mm (#650). Facing with the **Box** shape refuses on the baluster example (#500).
- A helical finish with a set in **Avoid** set to **Cut short** gives about four times the moves (#608); pencil clean-up with a flat end can leave most of a sharp inside corner uncut, or, with **Exact STEP surface contact** on, cut it in many short passes; check the corner in the simulation (#632); the last move of a lead-in is fed slightly slower than it needs (#685).

**Setups, machines and workholding**

- A setup can be refused with "the start of the stock is at machine X ..., outside the travel" while the stock looks inside the machine. On the Makera Z1, model X 0 is the headstock face, so stock starting at a negative X lies behind it: set **Offset along X** and **Zero at X** so the stock starts past your chuck (#820).
- The machine section says a copy differs in "axis height" when it differs in the rotary reference point (#824).
- The held-region warning understates the uncut zone by 0.5 mm (#774); the head zone line is out of date until you press **Apply** (#767).

**Keyboard and accessibility**

- A window that opens does not take keyboard focus: click in it first (#580). <kbd>Tab</kbd> can move to a field out of view, and nothing scrolls it in (#577). Most tooltips open only on mouse hover (#578). There is no screen reader support (#579).
- Smaller keyboard and layout problems: tab order, missing shortcuts in **Help > Keyboard shortcuts**, actions in no menu, <kbd>Esc</kbd>, and labels cut short at 1366 x 768 (#581); a wrapped choice row in **Avoid** (#609).

**Wording and display**

- After a refused **Generate**, Results still shows the previous run under the new error (#766). Hiding a path asks you to generate again, which you need not do (#607).
- Face flow and swarf: the hint says an empty **Cut on** cuts the whole part, but both refuse (#614); face flow shows two pass counts that seem to disagree (#631). "1 faces" and similar wording (#615).
- The **Geometry** section is crowded with several selection sets (#759). A deleted project's recovery warning cannot be dismissed (#681).
- `openchuck-cli` does not print the reminder to verify the G-code when it refuses for a missing acknowledgement; nothing is written (#645).

Other open bugs concern only the project's own tests, build and documentation; they are on the [issue tracker](https://github.com/OpenChuckCAM/OpenChuckCAM/issues?q=is%3Aissue+is%3Aopen+label%3Abug).

Generated G-code must be verified by you before it is run on a machine. OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup.

## Development version

The *latest* version of this guide describes the nightly build, the [development build](start/install.md#download-a-development-build) made each night from the main branch. Its limits are on [Known limitations](start/limitations.md). The changes below are those since the last release, grouped by what they change; the page of the [`nightly` pre-release](https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/nightly) lists the same, and when a release is made they move into its own section.

<!-- The sections, in this order (one bullet, in one section: the section where users meet the change; add its heading in this order if it has none): UI and workflow; Models, setups and workholding; Tools and tool libraries; Operations and strategies; Simulation; G-code generation and posts; Command line; User guide and examples. A bug fix's bold lead starts "Fixed:". Plain Markdown only: the counts, the folding and the fixes listed last are made when the guide and the nightly notes are built. -->

### UI and workflow

- **Start page and dropped files.** The card in the middle of an empty window lists your recent projects, newest first; choose one to open it. Dragging an STL or STEP file onto the window starts a new project named after it (or imports it into the open project), and dragging a project folder onto the window opens it. While you drag, the window says what the drop will do. On a Linux desktop running Wayland, dropping needs an X11 session for now (#706).
- **Toolpath moves.** Each kind of toolpath move can be shown or hidden in the view: tick or untick Cut, Link, Rapid, or Plunge, Lead-in and ramp and Lead-out under Entry and exit, in the path legend (on Operations, and on Simulate while the toolpaths are shown), in the view's **Show** menu, or in **View > Toolpath moves**. A label beside **Show** says what is hidden, and **Show all moves** shows everything again. The choice is kept for every project; the G-code and the simulation do not change.
- **Operations list.** Resting the pointer on an operation's tool number in the project panel, or moving to the operation with Tab, shows the tool's name and what it is. An operation with no tool shows **No tool** in red instead of nothing.
- **Keyboard.** A window that opens takes the keyboard and the first <kbd>Tab</kbd> goes into it, <kbd>Tab</kbd> follows reading order and scrolls the control it reaches into view, <kbd>Esc</kbd> closes a tool window, <kbd>1</kbd>, <kbd>3</kbd>, <kbd>7</kbd> and <kbd>0</kbd> turn the view, tooltips open on keyboard focus (including why a step is not available yet), letter keys work while a button has focus, **Help > Keyboard shortcuts** lists every key, **Project > Add setup** and **Edit > Delete** for a selection set are in the menus, and **Add** in **New operation** is the filled button at the bottom right (#577, #578, #580, #581). See [Keyboard and shortcuts](reference/keyboard.md).
- **Names for every choice.** Every choice in an operation's settings is shown with a plain name, for example **By region** and **After main passes** for **Pass order**, **Zig-zag** and **Climb** for **Direction**, and **Safe cylinder** and **Safe Z** for **Retract**, and not the short word a project file stores. Project files and saved settings are unchanged. See [Operations and strategies](reference/operations.md) (#613).
- **Small wording fixes.** The tools file in your tools folder no longer starts with an internal reference number, and the OpenCASCADE notice (in **Help > About**) now says that replacing the STEP reader inside `OpenChuckCAM.app` breaks the app's seal and how to seal it again (#775, #589).
- **Plainer messages.** When pass order by region saves time between passes, the note says "about 11.4 s less" and not "about -11.4 s". An area that lies at one X in a "cannot reach" warning reads "X 10.000" and not "X 10.000 to 10.000" (#612, #613).
- **Dialogs.** Typing in a dialog (import, **New operation**, **Rename**, **Post and export**) and then using its own buttons, **Cancel** or the close box no longer asks whether to keep or discard unconfirmed changes (#871).
- **Hiding a path.** Hiding or showing a toolpath with its eye no longer makes Results say the run is out of date, and no longer stops **Write G-code** with "the project changed after the files were made" (#607, #874).
- **Results after a refused Generate.** When **Generate** is refused, Results shows the refusal alone, without the previous run's figures and warnings, and counts only the refusal (#766).
- **Recovery of a deleted project.** The warning about recovery data kept for a project that is no longer there can be removed: click **Locate folder**, then **Forget this project** (#681).
- **Smaller fixes.** In an operation's **Geometry** section, a wrapped **Cut short / Warn only / Ignore** row stays beside its label (#609).
- **Tab past a scrolled inspector.** When the inspector is taller than the window and scrolls, <kbd>Tab</kbd> from its last control goes on to the footer instead of stopping on the inspector's splitter and going back into the dock.
- **Fixed: the window on start.** The window now opens centred on the screen at the size it had, or maximised if you closed it maximised (on macOS, a window you maximise while the program is open is reopened centred at that size). Before, after a session in a maximised window it opened as a screen-sized window off to one side, running past the edge of the screen.
- **Generate keys swapped.** <kbd>G</kbd> and <kbd>F5</kbd> now generate every stale operation, as the **Generate stale** button does, and <kbd>Shift</kbd>+<kbd>G</kbd> and <kbd>Shift</kbd>+<kbd>F5</kbd> generate the selected operation and the ones before it. See [Keyboard and shortcuts](reference/keyboard.md).
- **Regenerate all.** **Project > Regenerate all** (<kbd>Ctrl</kbd>+<kbd>Shift</kbd>+<kbd>G</kbd>) makes every operation again, ignoring the results kept from earlier runs. Use it when an operation should be stale after an edit but is not. If a toolpath comes out differently, a warning names the operation and asks you to report it, with the details a report needs (#559).
- **Undo history.** **Edit > Undo history** (<kbd>Ctrl</kbd>+<kbd>H</kbd>, or the ☰ button at the right of the title bar) lists every change since the project was opened, newest first, each with what it changed and how long ago, marks the changes you undid and where you last saved, and takes the project back or forward to the change you choose (#705). The title bar shows the project's name, whether it is saved, and the Undo and Redo buttons again: they had been pushed off the right of the window. See [Install and first run](start/install.md#the-first-time-it-opens).
- **Fixed: a "Not imported" line after a cancelled New project.** When you drop several models with no project open and then cancel the New project that the drop starts, the line naming the files that were not imported no longer stays in Messages for the next project you create or open (#958).
- **Fixed: forgetting the recovery line of a project folder that cannot be checked.** Choosing to forget a missing project's recovery line now refuses, and keeps the line, when the project folder is still there but OpenChuckCAM is not allowed to look inside it, because the folder may still hold the project's kept changes. Before, the line was removed as if the folder held none (#932).

### Models, setups and workholding

- **A tab that misses an end now asks for acknowledgement.** Where a tab on the axis does not meet an end of the part, the turn beside the end cuts the part free of the tab. A **Part cut free** warning now says so, and writing the program waits until you acknowledge it (on the command line, `--acknowledge-collision-warnings`). A project saved before this change with such a tab gives the warning when it is generated again (#834).
- **Setup values and the tabs.** A stock size that would leave a tab you placed outside the stock is refused with a message that names the tab and says what to change, without the setup's internal name. The refused value stays in its box and no longer stops you moving the tab: press **Apply** for the tab, then <kbd>Enter</kbd> in the box. Several setup values kept together are checked together and applied as one step, which one **Undo** reverses (#870).
- **Held regions.** The note an operation gets beside a held region is now information, not a warning, and says what happens: no part of the tool comes within 0.500 mm of the grip, and corners beside it may keep more. Each held region in the setup's **Workholding and tabs** section has a **Kept clear** row that says where the tools keep clear of the grip, and the head and tail zone lines follow the grip as you type it, before **Apply** (#774, #767).
- **Machine profile differences.** A machine profile that differs from its library copy in the rotary reference point names which coordinate differs (#824).

### Tools and tool libraries

- **Tool libraries shared with an older version.** A tool with a stick-out is saved in a newer format, so an older version that cannot read it says the tool needs a newer version of OpenChuckCAM and opens the other tools, instead of showing an error about `stick_out`. The released 0.55 versions do this for tools saved by this version; tools saved by a development build since 23 November show them the old error until you save them again. A tool file that holds a setting this version does not know is now named as written by a newer version (#864).
- **Tool sizes.** A tool larger than any real cutter (a diameter above 2000 mm, a length above 1000 mm, or a custom profile point more than 1000 mm from the tip) is refused with a message naming the size, instead of being accepted.

### Operations and strategies

- **Ramps and plunges measured more carefully.** A ramp round a whole ring now measures its depth per traverse at its deepest turn, not the average, so an uneven ring that cuts too deep in one turn is ramped back and forth over itself instead. A ramp at the start of a spiral counts only the stretch it uses, so a pass that goes lower further on is no longer steepened or refused for it, and ramps over a short flat start keep within their depth limit more often. The depth a straight plunge names in its note is now measured from where the stock begins, and a refusal of a ramp asks you to turn on **Steeper ramp near the axis** only where that could help (#951).
- **Finish to a point on a very short part.** A part shorter than the stretch past its point, at an extremely small step, is now refused with a message naming the step, instead of making more points than a job may. The **Largest angle step** description says that the turns down to the axis past a point have at most 3600 points a turn (#959).
- **Ends that do not reach round the axis are faced.** With **Face free ends** on, an end of the part that does not reach round the rotary axis, such as the end of a pin off the axis or of a crankshaft's web, was skipped with no word. It is now faced in arcs over the angles where the face is, layer by layer, down to its nearest point to the axis, with the **Part cut free** warnings where the stock or the part can come free. A new setting, **Cutting direction** (Climb by default, or Conventional or Meander), chooses which way those arcs are cut; whole turns are cut as before. An end that leans and cannot be faced this way gives a warning that names a Facing operation (#834).
- **Facing labels.** The labels Facing draws in the view are short and say what each number is measured from, for example "Face A 0°: 13.650 mm from axis", "A 0° to A 180°: 27.300 mm apart" and "Faced from X 25.490 (held start)"; the margin has one label of its own, only when it is not zero. A face at any angle keeps its labels short too, with fewer decimals where needed. While a Facing operation is selected, only its labels are drawn. Each kind (faces, margin, opposite faces, stops beside a grip) can be shown or hidden under **Facing labels** in the view's **Show** menu or in **View > Facing labels**, and the label beside **Show** names what is hidden, shortened to "Hidden (3)" in a narrow window. **Show everything** in the **Show** menu shows it all again. The choice is kept for every project; the G-code does not change (#881).
- **Fixed: the Facing stop marker after generating.** Once a Flat facing operation beside a grip is generated, the view marks where its cut stops, as its note says, not where the draft did (#895).
- **Thorough gouge check.** Simultaneous 4-axis finishing has a new setting in **Advanced**, **Thorough gouge check**, off by default. Off, each move is checked at points along it, as before, and programs do not change. On, every move is checked along its whole length for the whole tool, not only its tip; a place where no move can be shown to stay within the tolerance is left uncut and listed, as a place the tool would cut into the part or as a wall too thin to check. Generating can take much longer with it on than without it, most of all with a flat end mill or bull nose on a STEP part. Its tooltip and [Operations and strategies](reference/operations.md#simultaneous-4-axis-finishing) say what it costs for each kind of tool. Saved projects keep the check off. A project saved with this version is in a newer format, so an earlier version says it needs a newer version and does not open it.
- **Fixed: simultaneous finishing could cut into the part between two surfaces.** Where a pass of simultaneous finishing went from one surface to another and the tool found nothing to rest on at the middle of that move, the tool was fed straight across in one long move while the rotary axis turned, and could cut into the part on the way (up to 0.9 mm on a test part). Simulate showed the overcut; generating did not warn. The pass now stops at such a move, lifts and continues on the other side. Programs with such moves change there; other programs are unchanged (#1009).
- **Swarf entries.** A lead or helix entry that would cut a face next to the selected faces deeper than the pass itself does, such as a lead-out running on into the wall at the end of a blade, is now refused, naming the face; the face's note gives the tool's reach past the end of the rulings after any lift.
- **Ramp entry follows its own pass.** With Entry set to Ramp, a pass that turns the part as it moves along it (a spiral, and passes of face flow, pencil and simultaneous finishing) is now ramped back and forth over the start of the pass, as lines already were, instead of going round the part, where it could cut into features such as blades and webs (#786). The ramp keeps its angle and length, and its legs are kept short enough that the tool goes down no more on one traverse than one turn round the part would, and never more than the tool's radius. Ramps over lines and partial rings now keep to the tool's radius in the same way, taking more legs where they need to, and shorter ones where the pass climbs steeply from its start; where the pass starts with a step no legs can soften, the ramp follows the step down as before, and the note now gives that real depth instead of saying the ramp kept within its limit. Stock further along the pass than the ramp's legs reach no longer raises the ramp's start. A new setting, **Largest depth per traverse**, lets you keep those ramps shallower still; at its default, the tool's radius, programs do not change. A ramp round a whole ring is now held to it too (see the next item). A note gives each operation's ramp angle, legs and deepest depth per traverse, and what held the deepest back-and-forth ramp: the tool's radius, one turn round the part or the new setting. **Allow single-point plunge** is now called **Plunge where no ramp fits**; saved projects keep it. New operations have it and **Steeper ramp near the axis** on, so only passes with no room for a ramp are plunged, each named in a note with its reason and depth; operations you saved before keep their settings and programs. **Plunge where no ramp fits** now also covers a pass that starts with a stretch too short to ramp over, and **Steeper ramp near the axis** now tries every angle up to the Maximum ramp angle before it refuses. Entry, Ramp angle and Plunge where no ramp fits stay in the **Entry, links and retract** section; the other entry settings have moved to **Advanced**, and their tooltips now say how each changes the depth the tool takes. See [Operations and strategies](reference/operations.md).
- **Ramps round a whole ring keep to the same limit.** With Entry set to Ramp, a pass that starts as a whole ring used to ramp round itself, going down one turn's depth on each turn, which on a large ring can be several times the tool's radius. Where one turn would go down more than the tool's radius or **Largest depth per traverse**, the ring is now ramped back and forth over itself at the same ramp angle, as lines and spirals are, so the tool goes down no more than that limit on each traverse; the rotary axis reverses during the ramp only. Rings within the limit ramp round themselves as before. A pass that starts on the rotary axis still goes down there while the part turns, and is not held to the limit. Programs with ramped rings get a little longer, by about 1% on the examples measured (#786). See [Operations and strategies](reference/operations.md).
- **Pencil clean-up.** With a flat end it now cleans a sharp inside corner of a STEP part in one pass, with **Exact STEP surface contact** off or on: it judges the material left from the tool as it rests, and rests just clear of the wall beside it. A new setting, **Shortest cut** (by default the tool's diameter), leaves stretches shorter than it, and single points, uncut, and the notes say where (#632).
- **Exact STEP surface contact** has moved to the **Advanced** section of every operation that has it, and its tooltip now says how much closer to the surface and how much slower it was on test parts.
- **Facing beside a grip.** Box facing, and Flat or Round facing with the Part or Part plus tabs extent or a margin, no longer refuse when the requested extent reaches the held region. They face what the tool can reach, the whole tool 0.5 mm clear of the grip, and the operation's notes say where along X the face stops, why, and how much of the extent is left unfaced (#500). See [Facing](reference/operations.md#facing).
- **Face flow, Follow the outline.** With a scallop height, the loops are now spaced for the direction the face curves most, which may lie between its grid lines, so the ridge left between loops no longer exceeds the height asked for on such faces.
- **Facing on STEP parts.** A few rare B-spline faces that Facing refused are now bounded: knots written as a negative zero, very unequal weights, and a flat face that can fall back to its parameter box. A face too large to bound is refused at once instead of after a long wait. A face with a weight too small to keep its control point is now refused, naming the face, instead of being bounded loosely.
- **Swarf notes with a tapered tool.** Where a tapered tool is lifted clear of an avoid or check face, the face's note now gives how far the tool's end still reaches past the end of the rulings measured along the tool, so the figure is slightly larger than before (#887).
- **Pencil clean-up, Shortest cut.** It can now be set to **Tool diameter**, as in face flow, and then follows the operation's tool when you change it. New operations start that way; a number you set is kept, and the toolpaths are the same as before. A project saved with Shortest cut set to **Tool diameter** does not generate that operation in an earlier version, which reads only a number there: set a number before you open the project in an earlier version.
- **Face flow on round faces.** Face flow finishing cuts a face that closes round on itself, such as the whole side of a cylinder, in rings from one end to the other, instead of refusing it (#791).
- **Face flow with fewer lifts.** Face flow finishing has four new settings (#854). **Stay down between passes** goes from one pass to the next along the face instead of lifting, where the way is clear. **Pattern** can follow a face's own outline inwards, for faces with fingers, notches or holes such as the outside of a blisk between its blades; **Automatic** chooses. Rings round a face that closes on itself never reverse and are joined by **Steps between rings** (Sharp or Blended), as on the other ring strategies. **Shortest cut** leaves out cuts shorter than it and marks them on the part as not cut; it can be a length or the tool's diameter, as can edge following's **Shortest chain**. A new operation starts with them on (Shortest cut at the tool's diameter); an operation saved before keeps its program.
- **Face flow notes.** The two pass counts in the Results now agree, the face's line saying how many of its passes cut (#631). The Geometry line for face flow and swarf says they are not generated with no face set in **Cut on** (#614). A set of one face or edge reads "1 face" or "1 edge", and the STEP import note names face flow finishing among the strategies that use the exact faces (#615).
- **Adaptive spacing beside a grip and at steps.** Helical finishing with adaptive spacing on, on a part with a held region at one end or with step walls (such as a stepped cylinder cut with a flat end mill), no longer stops with a partial path. It now measures the gaps between turns only where the tool cuts, and leaves the corner at each step to the turn already cut there. The program with adaptive spacing off is unchanged (#826).
- **Finish to a point.** Helical, axial and indexed finishing have a new setting, **Finish to a point**. Where the part ends in a point inside the stock, such as the tutorial's finial, the finish now carries on past the end, following the part down to the rotary axis, so the point is cut instead of keeping a small blunt nub. A new finishing operation has it on; operations you saved before keep their settings and programs. Going down to the axis cuts the part free of the stock past the point, so a **Part cut free** warning says so, as Face free ends does. With adaptive spacing on, it also measures the material left past the point and adds passes there where they are needed (#779). See [Operations and strategies](reference/operations.md).
- **Geometry with several selection sets.** An operation's **Geometry** section now shows each set once, on its own line under its role, with its colour, its name and **×** to take it out; **Add a set…** on the role's line adds one, and **Cut short**, **Warn only** and **Ignore** sit just under the set's name. The note about **Warn only** is shown once for the role (#759).
- **Sets on Ignore.** A set on **Ignore** is greyed and struck through in the Geometry section, with a tooltip saying it limits nothing. When the operation is generated, Results says so in a note: it is no longer a warning, so it no longer marks the operation amber or counts as a warning, and the command line prints it as `note:`. A swarf boundary with both of its limits off is still a warning (#759).
- **Arc and helix entries beside a selection are checked.** On a STEP part, when an operation cuts only selected faces, a **Tangent arc** or **Descending helix** entry is now checked against the part's other faces that it comes near. Where it would cut into one, the operation is not made, and the message names the face and says what to do (use **Plunge** or **Straight ramp**, a smaller size, or a selection that keeps the passes clear). A project saved before this change can now stop at such an operation where it was made before (#957).

### Simulation

- **Tool load.** The simulation now measures how much material the tool removes per millimetre it travels, how much of its cutting edge is in the material, and the removal rate. An operation whose cuts are much heavier than its tool's cutting data describes gets a **Tool load** warning with the figures and where the heaviest cut is; for example, a finish run on the bar without roughing first. A new **Largest cut section** setting on each operation sets the limit. The Simulate step's results list each operation's average and highest removal rate and its heaviest cut, and the **Results** tab gives the same for the whole job (#844). See [Simulation and deviation colours](concepts/simulation.md#tool-load-and-removal-rate).
- **Deviation colours on the part.** Simulating again when nothing that the comparison depends on has changed no longer works the part's deviation colours out again: they show at once.
- **Fixed: hidden moves shown briefly in a new simulation.** Kinds of toolpath move you have hidden, such as Rapid, stay hidden when a new simulation is shown, instead of appearing for a moment first (#938).
- **Fixed: the Legend button in a very small Simulate view.** In a very small view, where the path legend is already a **Legend** button, opening it no longer moves the button, so a second click at the same place closes the legend again (#946).

### G-code generation and posts

- **Post templates.** A `namespace` key in a post template must be a name, and a template that stores a namespace inside itself no longer leaks memory.
- **Names in LinuxCNC comments.** A project, setup, operation or tool name that would start a comment LinuxCNC acts on, such as `MSG,` or `LOGOPEN,`, is written with `_` in front, so it stays an ordinary comment, and generating warns you which name was changed and where it came from. A post of your own can list its controller's words with the new option `active_comment_prefixes` ([Writing a post-processor](reference/writing-a-post.md)).
- **Custom posts.** Post templates run on a newer version of the template engine. The built-in posts give the same G-code as before. In a post you wrote yourself, an error inside `{{ ... }}` now points at the whole expression, and a few filters give different results for unusual input: `max` and `groupby` keep the first of equal items (equal ignoring letter case, too), empty values in `first`, `last` and `join` are handled differently, and `format` prints floats differently. If a post you wrote uses these filters, check its G-code again after updating.
- **Post and export.** The button beside **Write G-code** reads **Close**: it closes the dialog and keeps your choices for next time (#872).
- **Posting again.** Opening **Post and export** again, or generating with a post, when nothing that the G-code depends on has changed no longer posts the whole program again: the files already posted are used, byte for byte the same.

### Command line

- **Thorough gouge check from the command line.** `openchuck-cli regenerate` and `simulate` take `--thorough-gouge-check`, which turns the check on for every simultaneous finishing operation for that run only, without saving it.
- **Default tabs from the command line.** `openchuck-cli setup --default-tabs` now adds the default tab for each end that can have one, says where it put each, and prints a warning naming an end that cannot have one and why, so you add that one by hand. Before, it refused the whole command when one end had none. It still refuses, naming both ends, when neither end can have one (#676). See [Command line](reference/command-line.md).

### User guide and examples

- **What has changed.** The page of the `nightly` pre-release now lists what has changed since the last release, grouped by what the changes concern, as this section does; each group folds, with the number of its changes in its title, and its fixes come last. See [Install and first run](start/install.md#download-a-development-build).

<!-- Add a bullet at the end of its section above, not here. -->

Generated G-code must be verified by you before it is run on a machine. OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup.
