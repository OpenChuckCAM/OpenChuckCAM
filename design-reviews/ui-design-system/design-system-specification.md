# OpenChuckCAM interface design system

16 Dec 2026 · a design review, not a source of truth (see `README.md`)

## Summary

This proposes one design system for the whole OpenChuckCAM window: one frame that every workspace uses, a look taken from the machine shop instead of from web dashboards, a small set of components, and one set of rules for the behaviour that crosses workspaces (undo, saving, stale results, problems, modes, search). The working name for the direction is **Datum**: a bench instrument, not a dashboard.

It is a design and specification exercise. No code, requirement or architecture document was changed, and nothing here is a source of truth until the owner accepts it through a decision record.

| Area | Today | Proposed | Why |
| --- | --- | --- | --- |
| Bars | Four bars, 168 px of height (title 32, workflow 44, view toolbar 44, footer 48) | Three bars, 116 px (top 40, view strip 36, bottom 40) | 52 px goes back to the part, and “where am I” is said once |
| Reaching a workspace | Numbered circles, a dot or triangle, an underline and a coloured line under the bar | Four workspaces on a graduated rule, a mark each, and a solid triangle under the open one | Four signals for one fact become two; decision 0282 is kept |
| Project panel | A tree with every section open, showing structure (“Placement · 1 step”) | Groups that close to a one-line answer; the open workspace’s group is open | The panel reads as a summary of the job |
| Inspector | Uppercase section headers over long forms; the result is not shown first | An outcome strip, then answer cards: a question, and its answer on one line | Brings the Setup (#1274) and Operations (#1286) reviews into one pattern |
| Look | Blue-tinted slate, uppercase tracked labels, bordered boxes, blue for five different things | Warm neutral “Iron” and “Paper” themes, sentence-case headings, tone steps, blue for selection, focus, links and the one primary action | The part and the paths become the brightest things on screen |
| Signature | None of its own | The readout, the scale and the datum mark, with drafting line styles | A look that comes from the subject |
| Behaviour | Decided screen by screen | Three kinds of change with one rule each; undo that says what it did; a mode bar; one search | The same question gets the same answer everywhere |
| Growth | Each feature brings its layout | A table of places, a tokens file, a component gallery and an eleven-question check | New features fit without a new pattern |

The evidence is thinner than the design. The two finished reviews are solid inputs. A research report of 16 December 2026 (43 searches, 10 pages opened) tested the twenty statements this design rests on: it supports ten, supports five in part, is mixed on one and found no direct evidence for four. It contradicts none, and it changed the design in fourteen places, listed under *What the research changed*. No user was observed, the report could not reach Reddit, YouTube or Discord, and the Simulation review is not finished.

The view keeps every guide, mark and box it draws today, among them the hatched unreachable areas with their numbered markers. *What the view shows* lists them all and gives each a layer, a pattern and a legend row.

Eighteen points need the owner’s decision before any of this becomes a specification change; they are listed under *Open questions*.

## Scope, inputs and limits

**In scope:** the window’s layout, how workspaces are reached, the look and feel, the shared components, the behaviour that crosses workspaces, how the finished reviews fit, and how the system grows.

**Not in scope:** the layouts and workflows inside Setup, Operations and Simulate (their own reviews hold those), any code, and any edit to the requirements or the architecture.

| Input | What it gave |
| --- | --- |
| Setup review, issue #1274 and its report (50 pages as first written; revised on 16 December 2026 to follow this design system, 51 pages) | The guided hybrid: four numbered parts, one-line answers, sizes and gaps in place of coordinates, a named program zero, the “At the machine” card, the read-only table of exact positions |
| Operations review, issue #1286 and its report (149 pages as first written; revised on 16 December 2026 to follow this design system, 118 pages at a smaller print scale) | Six question cards, levels of settings with a Basic and All switch, a search of settings, the outcome strip, picture help, the plan with tool-change separators, findings F1 to F14, and the personas Sam and Priya |
| Issues #1162 (model import and placing), #989 (settings dialog), #579 (no screen-reader support), #727 (light theme) | Problems the frame has to leave room for |
| `docs/ui-design/ui-specification.md` (accepted with decision 0038) | The current window, tokens, wording rules, keyboard table and its ten principles; this proposal builds on them |
| Decisions 0282, 0233, 0712, 0738, 0706, 0127, 0029, 0173 | Four steps with export as an action; unconfirmed edits; undo history; auto-save; the 1920 by 1080 target; tools outside the project tree; tool windows; health marks |
| Requirements UI-10 to UI-23, PRJ-08, VC-01 to VC-06, NFR-09, NFR-12 | What must hold, and what is planned at P2 |
| The current build’s screenshots in the user guide | The audit under *The window today* |
| Provisional web research: 27 searches, findings R1 to R34 | What users praise and dislike in other CAD and CAM programs, and design-system practice |
| Research report of 16 December 2026 (research-report.md): 43 searches, 10 pages opened | Praise and complaints ranked and graded, pages on SolidCraft and MitCad, verdicts on the twenty statements, and design-system guidance for an immediate-mode toolkit |

**Limits, stated plainly.**

- No user was observed. The persona tests are walkthroughs done in character, not usability tests.
- The research report is one session: 43 searches and 10 pages opened, with most sources read from the search extract only. It could not reach Reddit, YouTube or Discord, so beginners and Makera owners are under-represented. Its grades are A for many independent sources, B for several, and C for one or two.
- The earlier provisional notes (findings R1 to R34) are kept for their sources. Where the two disagree, the report wins.
- SolidCraft and MitCad exist and are as described, and both change fast: MitCad went from version 0.12.0 to 0.87.0 between 18 October and 12 December 2026. SolidCraft is built on egui and wgpu. MitCad is built on Qt 6 Widgets, so only SolidCraft is evidence about egui.
- The Simulation review is in progress. The Simulate wireframe shows how the frame would hold it, not what it should contain.
- The wireframes are HTML drawings at 1920 by 1080, not egui. Seven things need a short spike before they are promised; phase 1 under *Delivery* lists them.
- Contrast figures were computed from the token values with the WCAG 2 formula; nothing was measured on a screen.

## Who it is for

Two people test every choice in this document. Their names come from the Operations review, so the three reviews speak about the same users.

|  | Sam | Priya |
| --- | --- | --- |
| Who | New to CNC. Bought a Makera Z1 with the 4th axis and has a model they want to cut | A competent machinist. Uses a paid CAM program at work and cannot justify one at home |
| Knows | 3D printing and a slicer. Not feeds, speeds, work offsets or G-code | Feeds, speeds, tooling, G54, safe heights, how to read G-code. Not this program |
| Wants | A first part without breaking a tool, and to understand a little more each time | To get to the setting they have in mind in seconds, and to trust what the program did |
| Fears | Crashing the machine; not knowing what they do not know | Being slowed down; a “simple” program that hides what they need |
| Reads the window by | Following the order, reading answers and pictures | Scanning for known words, numbers and the keyboard |
| Leaves when | A screen asks ten things with no hint which matter | A setting cannot be found, or a result cannot be checked |
| Needs from the frame | An order to follow, a next step, plain words, what the program does not check | Density, search by the names used elsewhere, every value visible, shortcuts, no forced wizard |

Two more readers are kept in mind, without full walkthroughs:

- **The returning user**, who opens the program once a month and has forgotten where things are. They are served by whatever serves Sam, plus a window that shows where the job was left.
- **The contributor**, who adds a strategy, a check or a panel. The design system is as much for them: it should make the right layout the easy one.

**A point to confirm.** Requirements section 2 describes the user as a machinist, maker or small-shop programmer who is comfortable with G-code, tooling, feeds and speeds. Sam is outside that description. The brief for this review, and the Operations review before it, both design for Sam. The requirements are not changed here; whether section 2 should name the newcomer is an open question for the owner.

## The window today

The structure of the current window is sound and is kept: a project tree on the left, the part in the middle, the selected item on the right, messages underneath, and one primary action at the bottom right. What makes it read as generic is the layer on top of that structure. The numbers below match the pins on the screenshot.

![The current Operations screen with eleven numbered pins](wireframes/today-annotated.png)

*The window today: the Operations step in the current build, 1920 by 1080, with the pins the table refers to.*

| Pin | What is there | The problem |
| --- | --- | --- |
| 1 | A workflow bar under the menu bar: numbered circles, a dot or triangle per step, an underline, and an amber line under the whole bar | Two bars say where you are, and four signals carry one fact |
| 2 | Duplicate, New operation, Tool library and a “Needs attention” badge at the top right | Actions sit in three places: here, in the inspector (Delete) and at the bottom right. The badge says something is wrong but not what |
| 3 | The view toolbar: text buttons in boxed groups, 44 px high | The boxed groups and the 44 px of height make it read as a web toolbar. The words are worth keeping; the boxes are not |
| 4 | A tree that shows structure: “Placement · 1 step”, “Work offset and clearance · G54” | Sam cannot read the job from it. Every section is always open, and the operations, which are worked on most, get two rows at the bottom |
| 5 | A legend of seven states, three rows high | Two of the seven are on screen. It is the largest fixed block in the panel |
| 6 | Uppercase, letter-spaced section headers: PROJECT, INSPECTOR, GEOMETRY, TOOL AND FEEDS | Hierarchy by capitals instead of by size and weight. It is the most recognisable mark of a generated interface |
| 7 | The inspector opens with a paragraph that describes the strategy; “Warning” stands alone | The result of the last run (time, moves) is not shown first, and the warning does not say what it is about |
| 8 | Values share their box with where they came from: “500 · from…”, “0.453571 · fro…”; a message paragraph sits between two fields | Numbers are cut off, six decimals are shown, and a long message breaks the form |
| 9 | Dock tabs with counts in brackets; the open tab is a filled blue box | The same blue as the primary action, for a tab |
| 10 | A sentence in the footer: “Enter confirms; leaving a form asks about unconfirmed changes; undo with Ctrl Z” | A rule that needs a permanent sentence on screen is a rule to simplify |
| 11 | Blue fills on the open step, the view toggles, the selected row, the open dock tab and the primary button | Blue means five things, so the one action that moves the job forward does not stand out |

**Why it reads as generic.** Put together, these are the defaults a model or a template reaches for: a blue-tinted dark slate, a single bright blue accent, small uppercase labels, every group in a bordered box, equal weight everywhere, and nothing drawn from the subject. The research report found the same list named by several writers (AI1, AI2, AI6), and notes that a dark window with one blue accent overlaps the dark-dashboard pattern they describe. The earlier notes add a warning that the fashionable alternative, cream with terracotta, is becoming the next default (R28).

**What works and is kept.** The familiar six-region layout; state shown by shape as well as colour; the primary action at the bottom right; the colours of the part, stock and paths in the view; the view tools as a strip and not an overlay; the line “Verify G-code before running it”; the Messages, Results and Jobs tabs; IBM Plex as the typeface.

## Design principles

The UI specification already has ten principles (its section 2), and they stay. These ten add what was missing: a point of view. Each comes with the question a reviewer asks of a new screen.

| No. | Principle | What it means | The test |
| --- | --- | --- | --- |
| 1 | One frame, everywhere | Every workspace uses the same six regions. A feature finds its place in the frame and never brings its own layout | Could this screen be described using only the region names? |
| 2 | Answers before settings | Every object says what it is on one line. A closed card reads as a sentence, not as a heading | Can Sam read the job aloud from the closed cards? |
| 3 | The outcome first | What the last run produced, and whether it still matches the settings, sits above the settings | Is the result visible without scrolling or opening anything? |
| 4 | Say what the program cannot see | What must be done at the machine, and what is not checked, is said in the same place and the same style every time (NFR-12) | Does the screen say where its checking stops? |
| 5 | The work is the brightest thing | The frame is quiet and neutral. Colour belongs to the part, the paths and the state of things | With eyes half closed, is the part what you see? |
| 6 | One meaning per signal | Blue is for acting and selecting. Shapes are for state. The solid triangle is “you are here”. A dashed line is a limit | Does any colour, shape or line style mean two things here? |
| 7 | Change is safe and visible | An edit applies at once, can be undone, and shows what it made stale | After any edit, can the user see what changed and take it back? |
| 8 | Never trap, never block | No question is asked about something undo can restore. A mode says it is a mode and leaves with Esc. Work runs in the background | Is there any moment when the window will not answer? |
| 9 | Two speeds, one window | Sam and Priya use the same program. Levels belong to settings, not to users, and search and the keyboard reach everything | Does the screen serve both without a “beginner mode”? |
| 10 | From the shop, not from the web | Readouts, graduated scales, datum marks and drafting line styles carry meaning because machinists already read them | Is there something on this screen that only a CAM program would draw? |

Principle 9 deserves a sentence, because it is where many programs go wrong. A global “simple mode” gives newcomers a different program from the one their tutorials and their more experienced friends use, and they meet a wall the day they switch it off. The Operations review reached the same conclusion: a level for each setting, a Basic and All switch that only changes how much of the same card is shown, and a rule that a setting which is changed, in error or needed is always shown whatever the switch says.

## The window

One frame holds every workspace. It has six regions, and each has one job. Sizes are logical pixels at 100% scale, for the 1920 by 1080 target of UI-16 and decision 0706. The numbers match the pins on the wireframe.

![The proposed frame in the Operations workspace with ten numbered pins](wireframes/frame-anatomy.png)

*The frame, shown in Operations at 1920 by 1080 in the Iron theme. Pins match the table below. The view strip keeps a word beside each icon.*

| Pin | Region | Size | Holds | Never holds |
| --- | --- | --- | --- | --- |
| 2 | Top bar | 40 high | The program mark and menus; the project name and save state; the workspace bar and the G-code status; search, Undo, Redo, History | Actions on the selected item |
| 1, 4 | Project panel | 300 wide (200 to 400) | Tabs: Project, Guide. The whole job as groups that close to one-line answers; the legend of marks | Settings to edit; they live in the inspector |
| 5 | View strip | 36 high | View tools on the left (shading, projection, standard views, fit, what is shown); tools that act in the view on the right (pick, measure, section, turn to A) | Anything that changes the project by itself |
| 6 | View | the rest | The part, stock, workholding and paths; every guide, mark and box the view draws today (listed in What the view shows); the boxes keep fixed places and never overlap | Forms |
| 7 | Tray | 28 high closed, 260 open (120 to half the window) | First tab: the open workspace’s own instrument (Setup checks, Playback). Then Messages, Results, Jobs in every workspace | Settings |
| 3, 8 | Inspector | 372 wide (280 to 520) | The selected item: name, kind, outcome strip, what it needs, Basic and All with a search, answer cards, notes | Lists of other items |
| 9, 10 | Bottom bar | 40 high | What the program is doing; the next step in words; error and warning counts; mm and in; “Verify G-code before running it”; the workspace’s actions with one filled button at the far right | Hints about how the interface works |

**What moved, compared with the current specification (its section 3).**

- The title bar and the workflow bar become one top bar. The actions that sat at the right of the workflow bar go to where their object is: “Add” in the Operations group heading, Duplicate and Delete in the item’s own menu, the tool library in the Tools menu and in search.
- The “Needs attention” badge is replaced by three things that say more: a mark on each workspace, the error and warning counts in the bottom bar, and the “Next:” line. Decision 0282 item 6 describes the badge, so this is a change for the owner to decide.
- The Auto-save switch of decision 0738 moves from the title bar into a small popover that opens from the save state, with Save now and the recovery checkpoints. Also a change to decide.
- The view toolbar loses 8 px and its boxed groups, and keeps its words: each tool is an icon with a short label, its tooltip adds the shortcut, and every tool is also in the View menu (UI-14). Single-colour icons without labels drew some of the longest complaints the research found (BL4), and labels are praised where they are kept (MT5).
- The tray is closed to its rail by default, except where its first tab is the workspace’s instrument and there is something to show (Playback in Simulate, Setup checks in Setup). A new error does not open it: the count in the bottom bar changes and can be clicked.
- The legend strip under the view on Model and Setup moves into the legend box in the view, with every row it has today, so one legend serves all four workspaces.

**Rules that hold in every workspace.**

- Panels resize by their splitters and collapse with Ctrl 1, Ctrl 2 and Ctrl 3, as today. Sizes and collapsed states are kept per user (UI-15).
- Panels stay in their places. They do not float over the view and do not detach. A collapsed panel always leaves a rail to click, and View > Reset layout puts every panel back at its default size. Floating panels slowed Figma’s daily users until it went back to fixed ones (FG1, FG2), and a panel that has vanished is among the most common reports about Fusion, FreeCAD, BobCAD and Rhino 8 (FU8, FR1).
- The primary action is the only filled button on the screen and is always the right-most control of the bottom bar. A second action sits to its left, unfilled. Decision 0282 item 2 fixes the two on Simulate.
- The “Next:” line names the earliest thing the job still needs, in the words of the button that does it. It is a hint, never a gate.
- In a window narrower than about 1500 px, the menus fold into one Menu button, the view strip drops its labels, and the side panels take 264 and 340 px. Below the 1366 by 768 threshold the existing rule applies: the tray collapses, then the inspector. Nothing smaller is promised (UI-16).
- On macOS the menus are also in the system menu bar, and Settings is where the system puts it. SolidCraft was asked for this the day after its first wide coverage (SC7, SC8). It needs a native menu crate, so it is an open question.

![The Operations workspace in a 1366 by 768 window](wireframes/operations-1366.png)

*The same workspace at 1366 by 768: one Menu button, icons without labels in the view strip, narrower side panels.*

## What the view shows

Earlier versions of this document drew the view too bare, and their rule of “at most five overlays” left out marks the program draws today, among them the hatched unreachable areas and their numbered markers. This section corrects that. **Nothing the view draws today is removed, recoloured or renamed.** The accepted UI specification (sections 7.2 to 7.5 and 11.2 to 11.5) stays the authority for how each mark is drawn. What the design system adds is a place for each one: a layer, a pattern, a legend row and a fixed spot for its box, so that the next mark has somewhere to go.

![The Operations workspace with a rest machining operation that could not reach two areas, with nine numbered pins](wireframes/view-marks.png)

*Marks in the view, on an operation that could not reach two areas. (1) The legend: kinds of move are tick boxes, and every mark has a row drawn as the mark is drawn. (2) An unreachable area, hatched on the surface, with its numbered marker. (3) Marker 2 pulses after “Show in view 2”. (4) A chip names what is hidden. (5) Messages offers “Show in view” for each area, by the same number. (6) Proposed: the same numbered list in the operation’s own card. (7) The A0 mark, the A+ arrow, the rotary axis and the stock outline. (8) The cube’s caption says whether the view is of the part or the machine. (9) The axes gadget.*

### Five layers

Everything in the view belongs to one of five layers. A higher layer draws over a lower one. Layers 1 to 4 turn with the part; layer 5 is fixed to the window.

| Layer | What it holds | In the program today |
| --- | --- | --- |
| 1. The work | The things being machined and the motion | Part, stock, chuck and workholding, tool, toolpaths, the cut part in Simulate |
| 2. Guides | Lines that say where things are | Rotary axis, A+ arrow, work zero labelled X, Y and Z, the A0 mark, clearance cylinder and safe Z, machine travel limit, stock outline, bounding box with sizes, the dimensions in Setup |
| 3. Marks on the surface | Areas of the part that mean something | Selection and hover, saved selection sets, avoid and check surfaces, held regions, retaining tabs, unreachable areas, mesh findings, Facing cutter sweep, deviation colours |
| 4. Callouts | A number, label or value tied to a point | Numbered markers, “Tab 1”, the tool’s label, Facing labels and stop marker, the probe value, deviation points A and B |
| 5. Boxes, banners and chips | Fixed to the window, never over each other | Legend, view cube and its caption, readout, axes gadget, colour scale, selection tools, “Simulation out of date” banner, waiting lozenge, the “Hidden:” chip and the other view chips |

### Every indicator the program has today

This is the list a new screen is checked against. The drawing of each is the accepted one; the last column gives its place in this frame.

| Indicator | How it is drawn today | Where it lives in this frame |
| --- | --- | --- |
| Unreachable areas (decisions 0515 and 0549) | Black diagonal lines in a white casing, 1 mm apart, painted on the surface; a flat tint at a distance | Layer 3, on Operations and Simulate while the operation’s toolpath is shown and its result is current. Legend row “Unreachable (operation name)”. Show menu: “Unreachable areas”, on by default |
| Numbered markers | Dark disc, white ring, white number; one for each area, in the warning’s order; pulses after “Show in view N” | Layer 4, at the area’s point nearest its middle. Messages keeps “Show in view N”; the operation’s Limits and checks card lists the same numbers (proposed) |
| Held regions | Violet cross-hatch with a solid outline; outline only over deviation colours | Layer 3, every workspace from Setup on. Legend row |
| Retaining tabs | Sand fill, dark outline, labelled “Tab 1”; tabs offered but not added are dashed outlines labelled “Default tab, not added” | Layers 3 and 4. Legend row |
| Avoid and check surfaces | Red hatch in one direction | Layer 3. Legend row “Avoid” |
| Selection and hover | Blue fill at 40% for the working selection; yellow outline under the pointer; magenta hovered edge; orange selected edge, 3 px wide | Layer 3. Legend row “Selected” |
| Saved selection sets | The set’s own swatch at 40% with a framed outline | Layer 3; the swatch is repeated on the set’s row in the project panel |
| Mesh findings | Red outline; holes ringed in amber | Layer 3, Model. Legend rows |
| Rotary axis, A+ arrow, work zero, A0 mark | Chain line; arrow; axes labelled X, Y and Z; “A0” at the part’s far end, with thin leaders so labels do not touch | Layer 2, every 3D view |
| Clearance cylinder and safe Z | Green dashes | Layer 2, Setup and Operations |
| Machine travel limit | Red hatched band | Layer 2, Setup |
| Stock outline | Blue dashes | Layer 2 |
| Bounding box and dimensions | Box with sizes in Model; the dimension chain in Setup’s two panes | Layer 2. Setup keeps its fixed front and end views |
| Tool | Grey body, lilac tip, a label with the tool and the A angle | Layers 1 and 4, Simulate |
| Kinds of toolpath move (decision 0693) | Cut, Link, Rapid, Entry and exit with Plunge, Lead-in and ramp, and Lead-out under it | Layer 1. Their legend rows are tick boxes that show or hide each kind |
| Facing cutter sweep, labels and stop marker (decisions 0507 and 0702) | Lime sweep; labels and marker as accepted | Layers 3 and 4. Legend row with a tick box, empty until ticked |
| Deviation bands (decisions 0216 and 0513) | Overcut vermilion; within tolerance grey; three blues for material left; Unreachable (enclosed) violet cross-hatch; Not measured slate hatch | Layer 3, Simulate. The colour scale box, bottom left, with a title that says what is coloured |
| Deviation points A and B | Chips such as “A · move 9,946” and marks on the position bar | Layer 4 and the Playback rule |
| Probe value | Tooltip near the pointer, above every box; values can be pinned | Layer 4, Simulate |
| View cube and caption (decision 0511) | Cube top right; caption “Part” or “Machine” | Layer 5, top right |
| Readout | X, Y, Z to 3 places, A to 2, the frame and what is measured | Layer 5, bottom right |
| Axes gadget | X red, Y green, Z blue, no box | Layer 5, bottom left; the colour scale sits above it in Simulate |
| Selection tools | Filter, pick mode and the selection commands | Layer 5, top left while picking; the legend sits below it |
| View chips | “Hidden: Rapid, Lead-out”, “View turned to A −53.20°”, “Showing unapplied workholding”, “Some bands are hidden” | Layer 5. Chips about what is shown sit in the view strip beside Show; a chip about one object sits at the top left of the view |
| Out-of-date banner and waiting lozenge | “Simulation out of date” with “Run simulation again”; “Colouring the cut part… N%” with Stop | Layer 5, top centre of the view |
| Show or hide menu (V) | Every layer and kind above, with “Show everything” | The Show button in the view strip |

The boards show a sample of these, not all of them at once. The Simulate review owns the cut-part bar, the playback window’s trace and anything else particular to Simulate.

### One meaning for each pattern

Colour alone never carries a mark. Each area mark has a pattern, and a pattern means one thing wherever it appears, in the view, in the legend and in a diagram in a panel.

| Pattern | Means | Used by |
| --- | --- | --- |
| Cross-hatch, violet | Material that stays | Held regions; Unreachable (enclosed) in the deviation scale, in its own violet |
| Single hatch, red | The tool must not go here | Avoid and check surfaces; the machine travel limit |
| Black lines in a white casing | The tool could not get here | Unreachable areas |
| Single hatch, slate | Not known | Not measured |
| Dashes | A limit or an outline, not a surface | Stock outline, clearance cylinder, safe Z, tabs offered but not added |
| Dots | Motion that does not cut | Rapids |
| Chain line | A centre line | The rotary axis |
| Flat fill at 40% | Chosen by the user | The working selection and saved sets |

A new mark takes an existing pattern if it has the same meaning, and a new pattern only if it means something new. The component gallery in *Growing the program* shows every pattern beside its legend swatch.

### Numbered markers

The numbered marker is the design system’s answer to any finding that has a place on the part. Unreachable areas use it today. Mesh findings, a collision, the worst overcut or a move slowed by a limit can use it later, without a new device.

- The number in the view is the number in the list. “Area 2” in Messages is “2” on the part and “2” in the operation’s card.
- Each numbered row offers “Show in view”. It frames the place in one camera step, which “Previous view” undoes, and the marker pulses once.
- A marker is never hidden by its own area’s hatch or by the legend. Where two markers would touch, they move apart and keep thin leaders to their points.
- When there are more findings than the list shows, the view still marks every one.
- A marker’s numbers belong to one result. When the operation goes stale, the markers and the hatch go with its toolpath, and the row says why.

### Rules for the legend, the boxes and the chips

- **Every mark has a legend row, drawn as the mark is drawn.** A hatched area has a hatched swatch; a dashed line has a dashed swatch. A row appears only while its mark is in the view, so the legend is never a list of things that are absent.
- **Rows for kinds of move are tick boxes**, the same choice as the Show menu and the View menu.
- **A hidden thing leaves a chip.** If any kind of move or band is hidden, a chip in the view strip says which. No view is ever missing something without saying so.
- **Boxes keep fixed places.** Top left: selection tools, then the legend. Top right: the cube and its caption. Bottom left: the axes gadget, with the colour scale above it. Bottom right: the readout. Top centre: a banner or the waiting lozenge. The probe follows the pointer. Boxes are dark in both themes, as the view is.
- **A box that would meet another collapses to its button**, as the legend does today in a short view.

Two things in the wireframes are additions to what the program has, not replacements: the X scale under the part and the mode bar at the top of the view. Both are raised in *Open questions*, because the accepted specification says the view holds at most five boxes.

## Workspaces and how to reach them

**The workspace bar.** The four workspaces of decision 0282 (Model, Setup, Operations, Simulate) sit in the middle of the top bar, in the order of the work, on a graduated rule. Each shows its number, an icon, its name and one status mark. A solid triangle on the rule, the datum mark, points at the open one.

- A workspace’s mark is the worst state of what is inside it, drawn with the same shapes as everywhere else. Its tooltip names what needs attention (decision 0173, unchanged).
- Workspaces are views over one project, not modes (specification section 4, unchanged). Any available workspace opens at any time, by a click or Alt 1 to Alt 4. One that is not available yet is dimmed and says what it needs: “Import a model first”.
- The G-code status follows the fourth workspace: “G-code”, and under it “Not written” or “Written 14:07”. As decision 0282 item 5 says, it is a status and not a button. Post and export stays an action: Ctrl E, Alt 5, the File menu, search, and the button on Simulate.
- **Home** is not a fifth workspace. It is what the window shows when no project is open, and File > Home returns to it.

**Other ways in.** The research on other programs is clear that a single switcher is missed by many users: Autodesk said so of Fusion’s own (R14), and FreeCAD’s manual says workbenches confuse newcomers (R15). So the bar is not the only way:

- A group heading in the project panel opens that group’s workspace.
- Selecting an item never changes workspace. The inspector shows it wherever the user is, and its menu has “Show in Operations” (or Setup, or Model).
- “Show” on a message, in the status line after an undo, and in search results goes to the workspace, selects the item and opens the card.
- The “Next:” line and the primary action lead to the next workspace when the current one is complete.

**A place for everything.** The frame offers six kinds of place. A new feature picks one; it does not invent a seventh.

| Place | It is for | Examples now | Later, from the requirements | Opens with | Leaves with |
| --- | --- | --- | --- | --- | --- |
| Workspace | A stage of the job with its own way of looking at the part | Model, Setup, Operations, Simulate | Rare; needs a decision record | The workspace bar, Alt 1 to 4 | Another workspace |
| Panel tab | Another view of the whole project | Project, Guide | Revisions (VC-01 to VC-06) | The tabs at the top of the project panel | Another tab |
| Tray tab | A list or an instrument that belongs under the view | Setup checks, Playback, Messages, Results, Jobs | G-code preview beside Playback | The tray rail, Ctrl 3 | Collapse |
| Mode | A temporary meaning for clicks in the view | Pick on the part | Measure, section, turn to A (UI-21) | The view strip, or a card that asks for geometry | Done, Enter, Cancel, Esc |
| Tool window | A task with an end, or a library that outlives the project | Post and export, Import, Tool library, Machine library, Settings, About | Materials, recipes | Menus, a button, search | Its filled button, Cancel, Esc |
| Popover | A short list that belongs to one control | Menus, History, search results, the save state | Recent views, units | The control | A choice, a click outside, Esc |

Tool windows keep the rule of decision 0029 item 17: their own operating-system window where the platform allows, inside the main window where it does not. Their contents follow one layout, called a *sheet* in this document: a title that names the task, a body of fields and notes, and a foot with one filled button at the right.

**Choosing the place for something new.**

1. Does it change what a click in the view means? It is a mode.
2. Is it about one selected item? It is a card in the inspector.
3. Is it a list or a timeline about the whole job? It is a tray tab.
4. Does it have an end, or outlive the project? It is a tool window.
5. Is it another way to see the whole project? It is a panel tab.
6. Only if it is a stage of the job with its own view of the part is it a workspace.

**Two rules for places, from the research.**

- A task that needs the user to see or click the part is never a sheet over the view. It is a card in the inspector or a mode. Dialogs that cover the model are a long-running complaint about Onshape, Creo, NX, SOLIDWORKS and Rhino 8 (ON2, DG1), and no complaint was found about a docked panel. A tool window that previews in the view, such as Import, opens beside the view.
- A tab looks like a tab: the open one joins the content beneath it. Fusion’s 2019 toolbar was tabbed without looking it, and users asked Autodesk to make that obvious (FU2).

**Home.** Three columns and nothing else: start (new project, open, import a model, recent projects); learn (example projects that open ready to simulate, and the first job in five steps); and “New in this version”, which lists what moved or was renamed. Search also knows the old names, so a tutorial written for an earlier version still leads somewhere. Home is the UI-23 start page. It reads no network (NFR-09): everything on it ships with the program.

**The Guide tab.** The second tab of the project panel shows the job as steps with their state, and the guide page for whatever is selected, from the user guide that ships with the program. It is how Sam follows an order without a wizard taking over the window, and Priya never has to open it.

## Visual language

The idea in one line: **the frame is the instrument, the part is the light.** The window should feel like a good bench instrument, a height gauge or a machine’s control, where everything is quiet until it means something.

![Token board for the Iron and Paper themes](wireframes/tokens.png)

*The tokens in both themes: surfaces, text, action, status, roles in the view, type, size and shape, line styles and the three devices.*

**Three devices make the window ours.** They are used wherever they apply, and nowhere as decoration.

| Device | What it is | Where it is used |
| --- | --- | --- |
| The readout | A number in the mono cut, right-aligned to its unit, in a dark field, as on a machine’s position display | Every field with a quantity; the position readout in the view; times, counts and sizes in the outcome strip |
| The scale | A graduated rule with minor and major ticks | The workspace bar; the Playback rule; progress in the bottom bar; the X scale under the part; the dimension chain in Setup |
| The datum mark | A solid triangle that means “you are here” | The open workspace; the move being played; the current step in History |

**Line styles carry meaning in panels as they do in the view,** following drafting convention: solid for what is actual (a cut, an edge, a value that is set); dashed for a limit or the stock; dotted for a rapid or something only planned; a chain line for an axis; hatching for material that is held or kept clear. So a dashed outline round a note means “outside what the program controls”, and a dashed field is one the user cannot type in.

**Area patterns** work the same way for regions of the part: cross-hatch for material that stays, a single red hatch where the tool must not go, black lines in a white casing where it could not get, a slate hatch for what was not measured. The table is in *What the view shows*, and the token board lists every role in the view, the deviation bands included, with the accepted colours.

**Colour.** Two themes share one set of names: *Iron* (dark, the default) and *Paper* (light, for a bright workshop and for print; UI-20, issue #727).

- Surfaces are warm neutral greys in five steps. Regions are separated by a step of tone and a 1 px gap, not by boxes.
- Blue has one family of jobs: the single primary action, the selected row, the keyboard focus and links. Toggles, open tabs and the open workspace are shown by tone and weight, not by blue.
- State colours (green, amber, red, light blue) only ever appear with their shape.
- The view has its own group of tokens: its background and the role colours of specification section 7.4. The role colours are the same in both themes, so a path is the same colour in a screenshot whatever the theme, and the part sits in its own light.
- How dark the view’s background is belongs to the user, as a setting apart from the theme. Dark geometry on a dark background is hard to see and users ask for a neutral grey (FU18); SolidCraft keeps the two apart for the same reason (SC24).
- A high-contrast set is the answer for users with low vision, who ask for stronger colours they control (FU18). It is not drawn here. The token tiers make it a third set of values and not a redesign.

| Pair | Iron | Paper | Needed |
| --- | --- | --- | --- |
| Main text on a panel | 14.3 : 1 | 15.5 : 1 | 4.5 |
| Label text on a panel | 8.1 : 1 | 6.6 : 1 | 4.5 |
| Caption text on a panel | 5.4 : 1 | 5.4 : 1 | 4.5 |
| Caption text on a card | 4.7 : 1 | 6.1 : 1 | 4.5 |
| Link text on a panel | 8.2 : 1 | 6.9 : 1 | 4.5 |
| White text on the primary button | 4.5 : 1 | 6.2 : 1 | 4.5 |
| Field outline on a panel | 3.6 : 1 | 3.5 : 1 | 3.0 |
| Field outline on a card | 3.2 : 1 | 3.9 : 1 | 3.0 |
| Green, amber, red, blue marks on a panel | 6.8 : 1 or more | 4.9 : 1 or more | 3.0 |

The check changed the first draft: caption text was 4.0 : 1 and was lightened, field outlines were 2.0 : 1 and got their own token, and Paper’s green was darkened. The white-on-blue pair in Iron has no margin and must not be made lighter.

The figures are held to WCAG 2.2. APCA is used only as a second check on colours that already pass, because the contrast method of the WCAG 3 draft is undecided (DS6).

**Type.** IBM Plex stays, bundled as today. Three cuts, each with one job: **Sans** for names, headings and running text; **Sans Condensed** for the one-line answers, captions and dense labels, where it fits more words into the same width; **Mono** for every number, code and key. Sizes are 15 (the selected item’s name), 13 (everything else) and 12 or 11 (captions and codes). Headings are sentence case in semibold. There are no uppercase labels and no letter-spacing anywhere, and Mono is never used for a label or a heading: small monospace labels over headings are among the named marks of a generated interface (AI2). The condensed cut is new to the bundle and is an open question.

**Shape and space.** Corners are 2 px, 3 px on a sheet. Lines are 1 px. There are no shadows inside the frame; only a popover or a sheet, which really is above the window, has one. Spacing is on a grid of 4. Chips are rectangles, never pills.

**Density.** Two settings, kept per user: *Comfortable* (30 px rows, 28 px controls, 13 px text) and *Compact* (24, 24, 12). Compact is not a different layout; it is the same tokens at smaller values. Density is a new setting with no requirement behind it yet. Experienced users ask for it where it is missing: JetBrains added a compact mode in answer to complaints about its new interface (DS8, DS9).

![The Operations workspace in the Paper theme at compact density](wireframes/operations-light-compact.png)

*Operations in Paper at Compact density. The view keeps its own light.*

**Icons.** One set, drawn on a 20 px grid with a 1.5 px stroke and square ends. Three rules come from the research, where single-colour icons that differ only in fine detail are one of the best-documented complaints (BL4) and labels are valued wherever they are kept (MT5, DS8).

1. A word sits beside every icon by default, in the view strip as elsewhere. Labels drop only in a narrow window or when the user turns them off, and the tooltip always gives the name and the shortcut. An icon stands alone only where its mark is universal: Undo, Redo, History, collapse, add, show or hide, and an item’s menu.
2. Each icon is recognisable by its outline at 16 px. The gallery shows the whole set side by side so that two that look alike are caught.
3. An icon may carry one second colour from the view’s roles where that colour is its meaning: amber for a cut path, cyan for the axis. These two-tone icons are specified here and not yet drawn.

Each strategy has a small glyph that draws its pattern (a helix, rings, a zigzag), so a plan can be read down its left edge.

**Numbers.** A quantity always shows its unit. Lengths show three decimals in a field and as few as tell the truth in an answer (“0.45 apart”). Thousands are grouped (“18,507 moves”). Where a value came from is said in small text inside the field (“from the tool”), never joined to the number.

**Motion.** Nothing moves to decorate. A panel opens at once; a popover fades in 120 ms; progress is drawn on a scale. Nothing the user must wait for is animated. Pointing at a control changes its tone by one step and moves nothing (BL7).

**What is deliberately avoided, and why.**

| Avoided | Because |
| --- | --- |
| Uppercase, letter-spaced section labels | The strongest mark of a generated interface, and slower to read |
| A bright accent on every active thing | The primary action disappears among toggles |
| Cards with rounded corners and shadows, and cards inside cards | Boxes replace hierarchy; height is lost to padding |
| Pills and badges for facts | They look pressable and are not |
| Gradients, glass and glow in the frame | They compete with the part |
| Icons without labels, or told apart only by fine detail in one colour | Sam cannot guess, and Priya cannot search for a picture |
| Cream with terracotta, or any other look of the moment | It would only swap one default for the next (R28) |
| Small monospace labels over headings | A named mark of a generated interface (AI2). Mono is for numbers, codes and keys |
| Panels that float over the view, and dialogs over the part | Slower for people who use the program all day (FG1), and resented where the dialog hides what must be clicked (ON2) |
| A value that changes when the mouse wheel passes over it | A silent edit with no record of the old value; disliked in every program that has it (FR8, SW1) |
| A message that fades, or that is shown only far from the work | It is missed (MT12) |

## Components

Every screen is built from the parts below, and a screen that needs something else first asks whether one of these would do. The board shows each in the dark theme at comfortable density.

![Component board](wireframes/components.png)

*The components, each with the rule it follows.*

| Component | Use it for | Rules |
| --- | --- | --- |
| Answer card | One question about the selected item, with its settings inside | Title is the question’s subject (“Where to cut”). Closed, it shows the answer as one line built from the values. A number when the order matters (Setup’s parts), an icon when it does not. One card is open at a time unless the user pins more. A warning or error mark sits by the title when something inside needs it |
| Outcome strip | What the last run produced and whether it still matches | Always directly under the item’s name and kind. A mark, a state in words with the reason (“Stale · stepover changed”), the figures in mono, and the one action that fixes it |
| Needs line | Something missing that stops the item being used | Amber, one line, says what is missing and has a link that goes to it. Never used for advice |
| Note | Something the program cannot do or check | A dashed outline and a short title in semibold Sans: “At the machine” for what the user must do there, “Not checked” for where the checking stops. The same two titles everywhere (NFR-12) |
| Field | One value | Label left, value in mono, unit at the right. Small text in the field says where the value came from. A dot before the label marks a value changed from its default, with reset in its menu (UI-19). States: focus, needs an answer, error with the reason beneath, worked out (dashed, not typeable), not applicable (dimmed, with why). The mouse wheel never changes a value; over a field it scrolls the panel (FR8, SW1) |
| Segmented choice | Two or three exclusive choices | Words, not icons. Four or more become a list |
| Level switch and settings search | How much of the cards is shown | “Basic” and “All”, then a search of this item’s settings. A setting that is changed, in error or needed is shown whatever the switch says. “+ n more settings” at the foot of a card opens the rest of that card only |
| Help foot | What the focused setting means | A small picture and two sentences at the foot of the open card, for the field that has the focus. Follows the keyboard as well as the pointer (UI-14) |
| Button | An action | One filled button per screen. Others are plain, outlined (opens something) or quiet (secondary). A trailing ellipsis means a window opens |
| Chip | A short fact beside a name | Mono for codes (T204, G54), condensed for words. Rectangular. Not pressable |
| Status mark | The state of an item | Seven states, each with its own shape: up to date, stale, running, finalising, warning, error, off (UI-11). The same seven in the panel, the workspace bar, the tray and the outcome strip |
| Project row | An item in the project panel | Name, a second line that answers “what is it”, a time or chip, a mark. Operations add a checkbox, a strategy glyph and a drag handle. Tool changes are drawn as dashed separators between rows |
| Tray tabs and message row | Lists under the view | A mark, the item’s name in bold, what happened in plain words, and “Show”. The open tab joins the list beneath it, so it reads as a tab. Counts are plain numbers beside the tab’s name |
| The rule | Anything with a length in time or distance | Segments for operations above, ticks beneath, the datum mark at the current place |
| Mode bar | A mode in the view | Centred at the top of the view, in the action blue: what a click does, a count where it helps, Done with Enter, Cancel with Esc |
| Readout | Positions and measurements in the view | Axis letters keep their axis colours; a caption says what is being read and in which work offset |
| Popover | A short list from one control | Rows of 30 px with the shortcut at the right. Closes on a choice, a click outside or Esc |
| Sheet | The contents of a tool window | Only for a task that does not need the part in sight. Title names the task. One filled button, at the right of the foot, named for what it does (“Write G-code”, never “OK”). Cancel beside it. What will happen first is said in the body (“1 operation is stale and will be generated first”) |
| Bottom bar job | Work in progress | A running mark, what is being done, progress on a scale with a percentage, and Stop as the filled button while it runs |
| View legend | Naming every line and mark now in the view | A row for each mark, with a swatch drawn as the mark is drawn. Rows for kinds of move are tick boxes. A row is there only while its mark is in the view |
| Numbered marker | A finding that has a place on the part: unreachable areas today | The same number in the view, in Messages and in the item’s card. Each numbered row offers “Show in view”, and the marker pulses once |
| Area pattern | A region of the part with a meaning: held, avoided, unreachable, not measured | One meaning for each pattern, listed in What the view shows. Never colour alone |
| View chip | Saying that the view is not showing everything, or is showing something not yet applied | Names what is hidden or turned. Outlined in the warning colour. Clicking it opens the menu that puts it back |
| View banner and waiting lozenge | The picture in the view is out of date, or is still being worked out | Top centre of the view. The banner carries the one action that puts it right; the lozenge carries Stop |
| Probe | The value at the point under the pointer | Follows the pointer, above every box. Mono for the number, with its unit and where it is |

**States every interactive component has:** rest, pointer over, pressed, keyboard focus (a 1 px ring in the link blue, never removed), disabled (dimmed, with the reason in its tooltip), and where it applies selected, changed, needed and error. The provisional research found a complaint in SolidCraft’s tracker that buttons gave no feedback when pointed at or pressed (R6); the gallery described under *Growing the program* exists so that every state can be seen and checked.

**Empty and first-use states.** An empty group says what goes there and offers the action: “No operations yet. Add one to say what to cut.” An empty tray tab says “Nothing to report”, and never says or implies that the program is right for the machine.

## Behaviour that crosses the program

These rules belong to no single workspace, which is why they drift when each screen is designed alone. Each is stated once here and then holds everywhere.

### Three kinds of change

The question “did that take effect, and can I take it back?” has one answer for each kind of change.

| Kind | Where | Takes effect | Taken back with | How it looks |
| --- | --- | --- | --- | --- |
| Project edit | The inspector, the project panel, the view | At once: on Enter, or on moving to another field | Undo and History | No Apply button. A dot marks a value changed from its default |
| Draft | A sheet: export, import, add operation, a library entry | When the sheet’s filled button is pressed | Cancel or Esc while it is open; Undo afterwards if it changed the project | A title that names the task; Cancel beside the filled button |
| Preference | Settings, panel layout, density, theme, navigation style | At once, for this user on this computer (UI-15) | “Reset” beside the setting; never Undo | The words “Kept on this computer, not in the project” |
| Running work | Generate, simulate, export | In the background; the window stays usable (UI-09) | Stop; the last good result is kept | Progress on a scale in the bottom bar; detail under Jobs |

**A change proposed to decision 0233.** Today, leaving a form with typed but unconfirmed text asks Keep, Discard or Cancel, and the footer carries a sentence to explain it. The proposal is that leaving a field by any route applies its text if it is valid, as one undoable step, and that invalid text stays in the field, marked in red with the reason, while the item shows a needs line. No question is asked, because Undo restores the old value. The workholding draft of specification section 11.7, which has its own Apply, would become an ordinary set of project edits. Decision 0233 is accepted and stands until the owner decides otherwise.

### Undo, redo and history

The undo history of decision 0712 is kept as it is: a popover from the top bar or Ctrl H, newest first, the current step marked (here with the datum mark), undone steps in italics, and a green line at the last save. This adds the rules around it.

- **What is in history:** every project edit. Model, setup, operation, selection-set and project-tool changes; adding, deleting, reordering, renaming, switching on and off.
- **What is not:** the camera, what is shown or hidden, the selection, the open workspace, panel sizes, display units, preferences. Generating and simulating are not steps either: results follow the settings, so undoing a setting marks its result stale again. Users of drafting programs ask repeatedly for view changes to stay out of undo (UN1).
- **Undo never moves the user.** If the change being undone is in another workspace, the user stays where they are. The bottom bar says what happened, “Undid: Set stepover (2 Finish)”, with Show and Redo. One poster argues the other way: record the view, so that the user sees what is being undone (UN2). Saying what was undone, with Show beside it, answers that without putting the camera in history. Complaints elsewhere are that undo does not say what it will undo (R24); the Undo button’s tooltip names the step for the same reason.
- **No “are you sure” for what undo restores.** Deleting an operation, a setup or a selection set just happens and is announced with Undo beside it.
- **Questions are kept for what cannot be undone:** overwriting a file on disk, discarding recovery data, closing with unsaved changes, deleting a library entry that projects use.
- **Libraries** (tools, machines) are outside the project, so their edits are drafts in their own window and are not in the project’s history.

![Search results and the undo history over the Operations workspace](wireframes/search-and-history.png)

*Search (1) finds settings, commands, other programs’ names and guide pages. History (2) marks the current step, an undone step and the last save. The status line (3) says what undo did, with Show and Redo.*

### Saving and recovery

- The top bar always shows the project’s name and “Saved” or “Edited, not saved”, and says whether Auto-save is on. Nothing saves by itself unless Auto-save is on (decision 0738, unchanged). Lost work is the complaint users are angriest about (grade A), and the Fusion user who lost eight hours had assumed the program saved by itself (FU14).
- Recovery checkpoints follow PRJ-08 and decision 0243, unchanged. One rule is added: checkpoints carry on while a sheet is open or a job runs. Fusion’s recovery save does not run while a command is active (FU15).
- A project that has never been saved needs recovery too. Fusion keeps no recovery copy for one (FU16). PRJ-08 keeps its checkpoints in a folder inside the project, so this case is an open question for the owner and not a rule made here.
- Saving does not clear history (a complaint about other programs, R24).
- Written files are outside undo. The export sheet says what it will replace before it writes (decision 0240).

### Stale results and regenerating

- An edit never starts work by itself. It marks what it reaches as stale: the operation, the Simulate workspace and the G-code status.
- The stale result stays visible, dimmed, until it is replaced, so there is always something to look at.
- The outcome strip says why it is stale, in words: “Stale · stepover changed”.
- One primary action brings everything up to date: “Generate stale (1)”. “Regenerate all” stays beside it, unfilled (Ctrl Shift G, decision 0711).

### Problems

- A problem is never a dialog. It is a mark on its item, a needs line or an error in the inspector, and a row in Messages (the specification’s principle 5).
- A refusal is shown where the user is working as well as listed. A refused value is marked in its field with the reason. An action that cannot run says why in the status line beside it, and the line stays until the next action. MitCad’s fading message was missed (MT12), so nothing that matters is shown only for a moment or only in the tray.
- The counts of errors and warnings are in the bottom bar in every workspace. Clicking one opens the tray on Messages.
- A message says what happened to which item in plain words, and has “Show”, which opens the workspace, selects the item, opens the card and puts the cursor in the field (decision 0536).
- A message leaves the list when it no longer applies. An accepted warning stays, listed as accepted.

### Modes in the view

While a click in the view means something other than “select” (picking faces, measuring, placing a section, turning to an A angle), a mode bar at the top of the view says what a click does and how to leave. Enter or Done keeps the result; Esc or Cancel leaves without it. Changing workspace leaves the mode as Cancel does. Only one mode runs at a time, and the camera works normally inside every mode.

### Selection

One item is selected at a time across the panel, the view and the tray; the inspector always shows it. Selecting in one place selects in all. With nothing selected, the inspector shows the workspace’s own subject: the model, the setup, the plan or the simulation. Selection is not part of history and does not change workspace.

### Search

One field in the top bar, Ctrl K, searches four things and groups the results under plain headings:

1. Settings of the selected item, then settings elsewhere, each with its current value and the card it lives in.
2. Commands, with their shortcuts.
3. “Also known as”: the names other programs use, leading to ours (“Lead-in” to “Entry: Ramp”, “Stepdown” to “Depth of cut”).
4. Pages of the guide that ship with the program.

Choosing a setting goes to it and puts the cursor in its field. UI-17 asks for command search only; settings, other programs’ names and guide pages go beyond it and need the owner’s agreement. The programs looked at in the provisional research each have a command search (R2, R10, R20), and FreeCAD added a search of its preferences in 1.1 (R16).

Three points come from the research report.

- Search crosses workspaces. A Fusion user asked for exactly that when its search was tied to the open workspace (FU21).
- Each command in the results has “Where is this?”, which opens its menu or panel and points at it, as SOLIDWORKS does (SW5). It teaches the place while it saves the trip, and it is the map for anything a later version moves.
- Experienced users live in such a search (FU22), and MitCad and Zoo search settings as well as commands (MT3, ZO1). Whether it helps a real beginner was not established, so nothing Sam needs may be reachable by search alone.

### Help

Help comes in four sizes, smallest first: the one-line answer on a closed card; the help foot for the focused field; “About this strategy” or “About this” as a link that opens the guide page in the Guide tab; and the user guide. None needs the network (NFR-09). There is no tour that takes over the window.

### Units and numbers

The mm and in switch stays in the bottom bar (UI-18, decision 0737). It changes what is shown and typed, never what is stored. A unit typed with a value is accepted (“0.5in”). Angles are always degrees. A field accepts simple sums (“24/2”) only if the owner wants it: it is common in CAD programs but has no requirement here.

### Keyboard

The shortcut table of specification section 16 is kept whole. Added: every icon’s tooltip shows its shortcut; search shows shortcuts beside commands; Tab order follows the regions in reading order (top bar, project panel, view strip, view, tray, inspector, bottom bar), and F6 moves between regions. Customisable shortcuts are not proposed now, but commands get stable names so they can be offered later, as SolidCraft does (R2).

### Moving the view

Orbit, pan and zoom offer presets named after the programs users come from (this program’s own, Fusion, SOLIDWORKS, Onshape, Blender), each with a trackpad variant. They are chosen in Settings and offered once at first run, on Home. Autodesk calls navigation the biggest learning curve in Fusion (FU10, the vendor’s own statement). Five programs in the research ship such presets (FU11, MT3, VC1); one added them after reports that the mouse would not orbit (VC1), and Blender offers its keymaps on its first screen (BL1). This is a new setting with no requirement behind it and is listed for the owner.

### Settings

Settings is a tool window laid out as a sheet with a list of pages on the left and a search at the top (issue #989). Every setting is a preference: it applies at once, has Reset, and says it is kept on this computer. One page should hold few enough controls to read without scrolling; SolidCraft’s own tracker shows what happens otherwise (R7).

### Accessibility

- State is never carried by colour alone (UI-11), and text meets the contrast figures under *Visual language* in both themes.
- Everything is reachable and operable by keyboard, and anything shown on hover is shown on focus (UI-14).
- The focus ring is always visible.
- Screen-reader support (issue #579) is not solved by this document. The components are defined so that each has a name, a role and a value to expose through AccessKit when that work is done.

## High-level workflows

The board below draws five flows: a job from start to finish, a change and what it makes stale, a problem from notice to fix, undo, and the three kinds of change. The wireframes after it show the same job, a turned baluster on the Makera Z1, in each place of the frame. They show how the frame holds each workspace; what goes inside Setup, Operations and Simulate belongs to their reviews.

![Five workflows drawn as steps](wireframes/workflows.png)

*Five flows: a job from start to finish; a change and what it makes stale; a problem from notice to fix; undo and redo; three kinds of change.*

### A job from start to finish

| Step | The user’s question | Complete when | Leads on with |
| --- | --- | --- | --- |
| Home | Where do I start? | A project is open | An example, a recent project or a model file |
| 1 Model | Is this the right part, at the right size, with no mesh problems? | There is a model and none is in error | Continue to Setup |
| 2 Setup | How is it held, and where is zero? | There is a machine, stock and a part, and no setup check warns | Continue to Operations |
| 3 Operations | What cuts, with which tool, in what order? | Every enabled operation is up to date | Generate stale, then Continue to Simulate |
| 4 Simulate | Does the cut leave the part I drew? | Every enabled operation is simulated as it is now | Run simulation; Post and export |
| Post and export | Which machine, which file? | G-code is written from every enabled operation as it is now | Write G-code |
| At the machine | Outside the program | Never marked complete by the program | The setup sheet, which repeats every “At the machine” note |

The “complete when” column is the specification’s (section 4) and is unchanged. What is new is that each step is phrased as a question, that the same mark shows its state in the workspace bar and on its group in the project panel, and that the bottom bar always names the next one.

### Home

Shown when no project is open. Start, learn, and what is new in this version.

![Home](wireframes/home.png)

### Model

The model’s group is open in the project panel; Setup and Operations are closed to a line each. The inspector’s cards ask what the file is, how big it is, how it lies on the axis and whether the mesh check found any problems (issue #1162 holds the detail).

![The Model workspace](wireframes/model.png)

### Setup

The Setup review’s four numbered parts, plus clearance and tabs, are answer cards. The view is the review’s drawn front view with a dimension chain. The tray’s first tab is Setup checks. “At the machine” is a note, and the exact positions are a read-only table.

![The Setup workspace](wireframes/setup.png)

### Operations

The plan is the open group, with tool changes drawn between rows. The inspector shows the outcome strip, then the Operations review’s six question cards. The primary action is “Generate stale (1)”.

![The Operations workspace](wireframes/operations.png)

### Simulate

The tray’s first tab is Playback, drawn on the rule with the datum mark at the current move. The inspector shows the simulation’s outcome and its questions, and a “Not checked” note. The two buttons of decision 0282 sit at the bottom right in their fixed order.

![The Simulate workspace](wireframes/simulate.png)

*The view keeps what it draws today: the legend of moves at the top left, the colour scale with the accepted band colours at the bottom left above the axes gadget, the cube’s caption “Machine”, the tool’s label, and points A and B on the Playback rule. The part’s own colouring here is a stand-in.*

### Post and export

A sheet over the window: machine, file, what will be written, what will be generated first, the “At the machine” note, and one filled button, “Write G-code”.

![The Post and export sheet](wireframes/export-sheet.png)

## How the Setup, Operations and Simulate reviews fit

The two finished reviews reached the same idea from different ends: ask the user a small number of questions, show each answer on one line, and keep the detail one click away. The design system turns that idea into shared components, so the reviews’ layouts become instances of the system and not two separate inventions.

**Both reviews are now aligned with this design system.** On 16 December 2026 the Setup and Operations reports, and the text of issues #1274 and #1286, were revised to follow it. Each report now draws its layout in the frame and with the components below, uses this document’s words, and has a section, *Fit with the interface design system*, with its own mapping table and a list of every change. What each review proposes is unchanged, and so are its research, its findings on today’s program and its appendices. The two tables below are the short form of the reports’ own.

### Setup (issue #1274, the guided hybrid)

| In the review | In the design system | Where in the frame |
| --- | --- | --- |
| Four numbered parts: Chuck, Stock, Part in the stock, Program zero | Numbered answer cards, with a fifth for clearance and tabs | Inspector; the same five as rows of the Setup group |
| One-line answers | The closed card’s answer line, and the row’s second line | Inspector and project panel |
| The drawn chuck and stock | The view in its front view, with the X scale beneath | View |
| Sizes and gaps, not coordinates | Readout fields, and a dimension chain drawn with the scale device | Inspector and view |
| A named program zero | A label at the zero in the view, and card 4’s answer | View and inspector |
| The “At the machine” card | The note component with that title | Inspector, the export sheet, the setup sheet |
| The read-only table of exact positions | Readout rows in a worked-out (dashed) style, “from X0” and “from the jaw front” | Foot of the inspector |
| Setup checks | The tray’s first tab in Setup | Tray |

### Operations (issue #1286, question cards)

| In the review | In the design system | Where in the frame |
| --- | --- | --- |
| Six question cards | Answer cards 1 to 6 | Inspector |
| Levels: Essential, More, Fine tuning | The Basic and All switch; “+ n more settings” at a card’s foot; fine tuning as the last group under All | Inspector |
| The always-shown rule | Part of the level switch’s definition: changed, needed and in-error settings always show | Inspector |
| Search of settings | The settings search beside the switch, and the top bar’s search | Inspector and top bar |
| The outcome strip | The outcome strip component, used for every kind of item | Under the item’s name |
| Picture help at the card’s foot | The help foot | Inspector |
| The strategy picker | A sheet, “Add operation”, opened by Add in the group heading or its shortcut | Tool window |
| Recipes | “Save as a recipe…” in the item’s menu; chosen in the Add operation sheet | Popover and tool window |
| The plan with glyphs, times and tool-change separators | Project rows with strategy glyphs and dashed separators | Project panel |

### Simulate (review in progress)

Nothing here pre-empts that review. The frame offers it these places, and the wireframe fills them with stand-ins:

- Playback as the tray’s first tab, on the rule, with operations as segments and the datum mark at the current move.
- An outcome strip for the simulation itself: whether it matches the project as it is now, programmed time, moves, and any rapid in material.
- Answer cards for what is shown, material left and overcut, tool load, and the accuracy of the simulation.
- A “Not checked” note for what the simulation leaves out.
- The colour scale box at the bottom left of the view, above the axes gadget, with the accepted band colours and names. Held regions, tabs and unreachable areas keep their rows in it, as they have today.
- Room for a later G-code tab beside Playback, so a line and a move can be followed together (no requirement asks for it yet).

When the Simulation review reports, its layout should be checked against the component list and this section revised.

### The other open reviews

- **Model import and placing (issue #1162):** the Model workspace’s cards (file and units, on the rotary axis, mesh check), with Import as a sheet whose preview is the main view, as the specification already requires.
- **Settings (issue #989):** a sheet of pages with a search, under the preference rule.

### What the reviews changed to fit

These are the changes made to the two reports and their issues on 16 December 2026.

- **Both: the frame.** Every whole-window drawing is redrawn in the one frame: one top bar with the four workspaces and their marks, the project panel, the view strip, the tray and the bottom bar. The workflow bar and the “Needs attention” badge are gone from the drawings (open question 4).
- **Both: one header for the selected item.** Each review had drawn it in its own way. Both now use the shared one: name, kind line with links, outcome strip, needs line.
- **Both: words.** The design system’s words (workspace, project panel, tray, bottom bar, view) replace each review’s own, and captions inside the drawings are sentence case in the sans face.
- **Setup: five numbered answer cards.** Clearance and tabs is card 5. “At the machine” is the shared note, outside the cards, with its title fixed; Simulate and export use the same component. The exact positions sit at the foot of the inspector as worked-out readings.
- **Setup: actions moved out of the top bar.** “Arrange for me” sits beside the setup’s name. “Setup complete” is the workspace’s mark and the outcome line, not a badge.
- **Setup: the stock shape is a list,** because a segmented choice holds at most three options. The front view has the X scale beneath it (open question 18).
- **Operations: two positions on the level switch.** The review named three levels; Fine tuning is now the last group of a card under All, not a third position. The always-shown rule is unchanged.
- **Operations: Generate sits in the operation’s outcome strip,** and the bottom bar carries the “Next:” line, the counts and “Generate stale”.

Each review now asks the owner about its own layout only. The questions this document owns (the audience, the one top bar, the badge, how a typed value is applied, the X scale and the mode bar) are asked once, under *Open questions*, and both issues point to them.

One point came out of the alignment and is put to the owner in #1286, question 5: in a window with no badge, an accepted warning would leave the row’s mark, the workspace’s mark and the bottom bar’s count, and stay only in Messages.

## Growing the program

A design system earns its keep on the feature nobody has designed yet. Four things make this one hold as the program grows: a place for everything, tokens in one file, components in one crate with a gallery, and a short check that every new screen passes.

### Planned features, placed

Most rows are from the requirements’ P2 list, with their IDs. Three have no requirement behind them and say so; they are here to test the system, not to propose the features. None needed a new kind of place, and only two needed a new component.

| Feature | Where it goes | Built from | New component |
| --- | --- | --- | --- |
| More than one setup (SET-07) | More rows in the Setup group; operations grouped under their setup with a separator, as tool changes are | Project rows, separators | None |
| More strategies | More entries in the Add operation sheet; each brings a glyph and its answers to the same six cards | Sheet, answer cards | None |
| Holder, collet and machine collisions (COL-01 to COL-03) | A card under “Limits and checks”; results as messages; the “Not checked” note shrinks as checks are added | Answer card, message row, note | None |
| Measure, section, turn to A (UI-21) | Modes started from the view strip; results in the readout | Mode bar, readout | None |
| Undo history (UI-22) | Already a popover from the top bar | Popover | None |
| Version control (VC-01 to VC-06) | A third tab, Revisions, in the project panel; the difference between two revisions as an outcome strip and changed-value dots | Panel tab, project rows, outcome strip | A two-value field for “was, is” |
| G-code beside Playback (no requirement) | A tray tab beside Playback, following the datum mark | Tray tab, the rule | A text view with line numbers |
| A materials library (TL-09), and recipes (from the Operations review; no requirement) | Tool windows, like the tool library | Sheet, project rows | None |
| Inch display (UI-18) | The switch already in the bottom bar | Segmented choice | None |
| Light theme (UI-20, issue #727) | The Paper token set | Tokens | None |
| A second machine, or another axis layout | A machine entry and its post; the workspaces are unchanged | Machine library | None |
| Translation (no requirement) | Every string through one table; layouts sized for text a third longer; no text in pictures | All | None |

### Tokens

Values live in one place, in three tiers, and nothing in the interface code names a colour or a size directly.

| Tier | Example | Who uses it |
| --- | --- | --- |
| Primitive | `grey.850 = #1c1c1a`, `blue.500 = #3f6fe6`, `space.3 = 12` | Only the semantic tier |
| Semantic | `surface.panel`, `text.label`, `action.primary`, `state.stale`, `control.outline`, `size.row` | Components. Each theme and each density is one set of these |
| Component | `card.answer.gap`, `field.height`, `rule.tick.major` | One component, where it needs a value of its own |

- **One file.** The tokens are kept as one JSON file in the Design Tokens Community Group format, whose first stable version was published in October 2025 (R29). A repository check written in xtask confirms that the theme the program builds matches the file, and can print the contrast table above. Rerun’s egui interface keeps its tokens in a comparable way (R30).
- **One function applies them.** A single function sets the whole egui style from the tokens, so that no default egui colour or spacing survives (SC31).
- **Resolved once, not every frame.** In an immediate-mode interface every widget asks for its colours on every frame. SolidCraft measured that at 24% of a frame, and fixed it by keeping the resolved tokens until the theme changes (SC24, one pull request).
- **Checked by the build.** The xtask check also fails when a colour is written outside the token files, as a related project’s does (SC32), and when a text pair falls under its contrast figure (SC36). There is no stylesheet to audit, so the check is the audit.
- **Reloaded while running,** in development builds, so that a token can be tuned on the real window (DS5).
- **Roles in the view** are tokens too, in their own group, and are the same in every theme.
- A new colour or size is a new token with a name that says what it is for, never a literal in a screen.

### One kit, one gallery

- Each component is one function in the interface crate. A screen calls `answer_card`, `outcome_strip`, `field`; it does not lay out its own. SolidCraft, which is also built on egui and wgpu, went the same way and rejects screens that paint their own containers (R3).
- **A component gallery** is a window in development builds that shows every component in every state, in both themes and both densities. It is where a contributor looks first, where states are checked, and a source for the user guide’s pictures. SolidCraft publishes one (R4).
- **The kit owns what a custom-drawn interface gets reported for.** SolidCraft’s tracker shows that the reports are not about looking native. They are about missing glyphs drawn as empty boxes (SC13), system file dialogs that froze the program when called synchronously (SC11), and a shortcut recorder that took the first key event (SC15). So the kit has a font fallback for symbols and non-Latin text, calls the system’s file dialogs without blocking the window, and has one tested control for capturing a key.
- The egui and wgpu rule of the architecture is unchanged: only the interface and viewport crates use them.

### The check for a new screen

1. Which place is it (workspace, panel tab, tray tab, mode, tool window, popover)? If it is a sheet, can the task be done without the part in sight?
2. Is it built only from the components? If not, which component is being proposed, and does the gallery show it?
3. Does every item say what it is on one line?
4. Is the outcome above the settings?
5. Is there exactly one filled button, and is it named for what it does?
6. What kind of change is each edit: project edit, draft or preference?
7. Does it say what must be done at the machine and what is not checked? Does any wording imply the G-code is safe (NFR-12)?
8. Can every part be reached and worked with the keyboard, and is its state shown by more than colour?
9. Does it hold in Paper, in Compact, and at 1366 by 768?
10. Can each setting and command be found by search, including under the name other programs use?
11. Does everything it draws in the view have a layer, a legend row drawn the same way, a line in the Show menu, and a pattern that already means the same thing? And is every mark the view had before still there?

### Keeping it true

A change to a token, a component or a place is a decision record, as any change after the documents is. Once accepted, the system would live in the UI specification (sections 3 to 10 and 14 to 16), with the tokens file and the gallery as its working form, so there is one description and not two.

## Persona tests

Each task below was walked through on the wireframes twice, once as Sam and once as Priya, asking at every step: what do I see, what do I think it means, what would I do, and what happens. These are walkthroughs in character by the author of the design, not tests with people. They find where a design contradicts itself; they do not show that real users succeed.

| No. | Task | As Sam | As Priya | Result |
| --- | --- | --- | --- | --- |
| 1 | From first launch to a G-code file | Opens an example from Home, sees a finished job with four green marks, then starts their own and follows “Next:” | Ignores Home’s middle column, drops a model on the window, works along the bar with Alt 1 to 4 | Holds. Home needed the example column to be first for Sam and skippable for Priya, which three columns give |
| 2 | Find a setting known by another name | Types “how deep” and finds nothing useful; types “depth” and finds “Depth of cut” | Types “stepdown” and “lead-in” and is taken to our names | Holds for Priya only because search knows other programs’ names. Plain-language questions (“how deep”) are not promised, and the research could not show that search helps beginners, so Sam’s route also has to work by reading the cards |
| 3 | Change the stepover, see the effect, change their mind | Sees the dot, the amber diamond and “Stale · stepover changed”; presses the filled button; later presses Undo and reads what was undone | Wants the old and new time side by side before regenerating | Holds for Sam. For Priya the outcome strip shows “Last run” figures but no comparison after the new run: noted for the Operations work |
| 4 | A problem appears while in another workspace | Notices the count in the bottom bar change; clicks it; presses Show; lands on the field | Reads the message, presses Show, fixes it by keyboard | Holds. It is the reason for the rule that undo and messages never move the user without being asked |
| 5 | Work on a 1366 by 768 laptop in a bright garage | Switches to Paper; the labels leave the view strip and the icons need their tooltips | Uses Compact; collapses the project panel with Ctrl 1 | Holds, after two changes: the narrow layout was overflowing in the first draft, and the light theme’s caption and green were too faint |
| 6 | Come back after a month | Reads the project panel’s closed groups as a summary; the marks show Simulate is stale | Opens History; sees only this session | Partly. The panel serves as “where was I”. History does not span sessions; revisions (VC-01, P2) would |
| 7 | Do everything without the pointer | Not attempted | Reaches every region with F6 and Tab; opens cards with Enter; search reaches the rest | Holds on paper. Needs proving in egui, and screen-reader support stays open (issue #579) |
| 8 | Know what the program has not checked | Reads “At the machine” in Setup and “Not checked” in Simulate; sees the verify line in every workspace and on the export sheet | Wants the list of unchecked things in the setup sheet too | Holds. The notes use two fixed titles so they are recognised, and the sheet repeats them |
| 9 | Manage a plan of twelve operations | Not Sam’s task yet | Scans glyphs and times down the list, drags to reorder, sees tool changes redraw | Holds for twelve rows at Compact in a 1080-high window; grouping by setup is needed beyond that (SET-07) |
| 10 | Upgrade to the version where things moved | Reads “New in this version” on Home | Types the old name of a moved command into search and is taken to the new place | Holds, if search keeps old names and Home lists moves. The research on Fusion’s and Blender’s redesigns says this is where goodwill is lost (R13, R17) |

**What was changed after the walkthroughs and the render checks.**

- Field outlines and caption text were raised to a measured contrast; both failed in both themes as first drawn.
- The narrow layout now drops labels from the view strip and folds the menus; as first drawn it overflowed at 1366 px.
- Segmented choices are limited to three options; a four-option control overflowed the inspector.
- “At the machine” and “Not checked” became one component with two fixed titles; they had been drawn differently on different screens.

**Choices the walkthroughs settled.**

- The legend stays visible as one line of the marks on screen, with “All marks” for the rest. Hiding it would fail Sam and UI-11; showing all seven always costs the panel three rows.
- Undo, messages and selection never change workspace by themselves; “Show” does. Jumping to the change would lose Priya’s place.
- Search answers to the names other programs use. Priya’s task 2 fails without it.

**What still does not hold.**

- Sam still has to learn what a program zero and a stepover are. The frame gives the words a place and a picture; it cannot remove the learning. The Setup and Operations reviews carry that work.
- Priya has no way to customise shortcuts or the view strip, and no comparison of a result before and after a change.
- Nothing here was tried by a person. The first build of the frame should be put in front of one newcomer and one machinist before the components are multiplied.

## What the research changed

The research report of 16 December 2026 contradicts none of the twenty statements this design rests on, and it changed the specification in fourteen places. It supports ten statements, supports five in part, is mixed on one and found no direct evidence for four. Grades are the report’s: A for many independent sources, B for several, C for one or two. The codes lead to the sources at the end.

### Changes made

| No. | What the report found | Grade | Change made here | Section |
| --- | --- | --- | --- | --- |
| 1 | Single-colour icons that differ in fine detail are hard to tell apart, and labels are valued (BL4, MT5, DS8) | A for Blender, B overall | The view strip keeps its labels; icons must differ in outline; one second colour is allowed where it is the meaning | The window; Visual language |
| 2 | A mouse wheel that changes a value while the user scrolls a panel is disliked everywhere (FR8, SW1) | A | The wheel never changes a value | Components |
| 3 | Panels vanish, and “reset layout” does not always bring them back (FU8, FR1) | A | Panels stay in their places, a collapsed panel leaves a rail, and View > Reset layout exists | The window |
| 4 | Floating panels slow people who use a program all day (FG1, FG2) | A | Nothing floats over the view by default; stated as a rule | The window; Visual language |
| 5 | Dialogs over the model are a long-running irritation (ON2, DG1) | B | A task that needs the part in sight is never a sheet | Workspaces; Components |
| 6 | Lost work is what users are angriest about; recovery was missing while a command was active and for files never saved (FU14, FU15, FU16) | A | The save state says whether Auto-save is on; checkpoints run while a sheet is open; the never-saved case goes to the owner | Saving and recovery |
| 7 | Small monospace labels over headings are a named mark of a generated interface (AI2) | B | Note titles changed from Mono to Sans in every wireframe; Mono is kept for numbers, codes and keys | Visual language; Components |
| 8 | Dark geometry on a dark view is hard to see, and users with low vision ask for colours they control (FU18, SC24) | A for demand, B for the caveat | The view’s background is a setting apart from the theme; a high-contrast set is planned | Visual language |
| 9 | On macOS a custom-drawn program is asked for the system menu bar at once (SC7, SC8) | C, one product | A platform rule and an open question | The window |
| 10 | Redesigns land best with a long opt-in period, a way back and a map from old to new (DS8, FG4, RH2) | B | The current look stays selectable for a period; “Where is this?” in search; an opt-in period for the frame goes to the owner | Delivery; Search |
| 11 | A message that fades, or sits far from the work, is missed (MT12) | C | Refusals are shown where the user is working as well as listed | Problems |
| 12 | In egui the costs are token lookups on every frame, fonts, file dialogs and key capture (SC24, SC13, SC11, SC15) | B, one product | Token rules, three duties for the kit, and four more items in the spike | Growing the program; Delivery |
| 13 | Navigation presets named after other programs are expected (FU11, VC1, BL1) | B | Presets are named by program and offered at first run | Moving the view |
| 14 | Search is how experienced users reach commands; its help to beginners is unproven (FU22, FU21) | B, C for beginners | Search crosses workspaces; nothing Sam needs is reachable by search alone | Search; Persona tests |

### The twenty statements

| No. | Statement, shortened | Verdict | Grade | What it means here |
| --- | --- | --- | --- | --- |
| H1 | A visible order helps beginners and does not bother experts, if every stage opens at any time | No direct evidence; supported indirectly | C | The workspace bar and “Next:” stay. This is the first thing to test with people |
| H2 | Undo, save, view and search in fixed places are valued | Supported | C | One top bar in every workspace |
| H3 | A tree on the left, the model in the middle and properties on the right is expected | Supported | B | The six regions are kept |
| H4 | Docked panels with a live preview are preferred to dialogs over the model | Supported | B | Change 5 |
| H5 | Command search serves experienced users and helps beginners | Supported for experienced users; unproven for beginners | B, C | Search stays and is never the only route |
| H6 | Navigation differences are a leading early complaint; presets are praised | Supported | B | Change 13 |
| H7 | Icon-only toolbars hurt beginners; labels with a way to hide them are preferred | Supported in part | B | Change 1 |
| H8 | A hobby user who sees no toolpath in fifteen minutes gives up | No evidence for the figure; the direction is supported | C | Examples on Home stay; no time is promised |
| H9 | Experts want density, beginners fewer controls; hide settings, never commands | First half supported; nothing on the second | B, none | Compact stays. Basic and All rests on the Operations review, not on this research |
| H10 | Backlash follows what moved without a map | Supported | B | Change 10 |
| H11 | Undo covers project edits and not the camera; a visible history is valued | Mostly supported for the camera; nothing on history lists | B, none | The undo rules stay. The History popover rests on decision 0712 |
| H12 | Lost work is among the most damaging experiences | Supported | A | Change 6 |
| H13 | Floating toolbars look modern and cost discoverability | Supported | A | Change 4 |
| H14 | Fixed regions that collapse and resize, with a reset, are enough | Mixed: a two-monitor minority asks firmly for panels that detach | B | Change 3; detaching is an open question |
| H15 | A lasting “what next” hint helps beginners and irritates experts | No evidence | none | “Next:” stays one quiet line. Whether it can be switched off is left to testing |
| H16 | One list of problems with links is preferred to pop-ups and consoles | Weakly supported | C | The list stays, with change 11 |
| H17 | Quiet interface colours let the model and the paths stand out | Supported | B | Principle 5 |
| H18 | Familiar structure matters more than familiar looks | Supported for structure; thin for looks | B, C | The look may be ours. Places do not move without a reason |
| H19 | A custom-drawn interface is accepted if text is sharp, shortcuts follow the platform and file dialogs are the system’s | Supported, from one product | B | Changes 9 and 12 |
| H20 | Showing the simulated result and naming what is not checked builds trust | No direct evidence | none | The two notes stay because NFR-12 asks for them, not because research proves trust |

### Still unproven

- **Beginners were not heard.** The report reached no Reddit, YouTube or Discord page, and little from Makera owners. What Sam needs rests on the two reviews and on walkthroughs.
- **Whether the Datum look will be liked.** The report supports quiet colours and familiar structure. It also found that a distinctive look is praised mainly where it follows conventions its users know, and that Figma’s rounded floating panels were disliked as “purely aesthetic” (FG4). Each of the three devices has to carry meaning every time it is used.
- **Polish ahead of substance.** Readers of SolidCraft’s coverage distrusted a polished surface they thought hid problems, and tied it to machine-written code and documentation (SC3). A better-looking window raises what users expect of the checking behind it.
- **The filled primary button.** JetBrains removed a bright blue fill from a routine button after feedback (DS8, one source). The fill is kept here for the one action that moves the job forward; it should be watched in the first tests.
- **The order of work, the “Next:” line and levels of settings** (H1, H15 and the second half of H9) have no evidence either way.

## Delivery

Only the research of phase 0 is done. Nothing else has started, and none of it starts without the owner’s decisions. The order is chosen so that each phase leaves the program whole and the earliest phases carry the least risk.

| Phase | What | Changes for users | Risk |
| --- | --- | --- | --- |
| 0 | The research report and the revision that follows it (both done, 16 December 2026); the owner answers the open questions | None | None |
| 1 | A decision record for the direction; a spike for the seven egui unknowns (the condensed cut at small sizes, the painted workspace bar, popover focus, the mouse wheel over number fields, glyph fallback, system file dialogs called without blocking, the macOS menu bar) | None | Low |
| 2 | Tokens only: the tokens file, the xtask check, Iron’s colours, sentence-case headings, the corner and line rules. No layout change | The window looks different and works the same. The current look stays selectable as a theme for a period | Low. Most of the “generic” impression goes here |
| 3 | The frame: one top bar, the view strip with labelled icons, the tray rail, the bottom bar, the status line | Things move; “New in this version” and search by old names ship in the same release, after an opt-in period if the owner agrees | Medium |
| 4 | The components and the gallery: answer card, outcome strip, needs line, note, fields. Setup (#1274) and Operations (#1286) are already drawn with them (both reports were revised on 16 December 2026) and adopt them as that work is built | The reviews’ layouts arrive in one style | Medium |
| 5 | Search over settings and other names; the Guide tab; Home | New ways in | Medium |
| 6 | Paper (issue #727), Compact, and the accessibility work the components prepare for (issue #579) | Choice of theme and density | Low to medium |

**Documents an accepted version would touch.** The UI specification’s sections 2 to 10 and 14 to 16, and its section 20 mockups; requirements only where the owner agrees new ones (density, navigation presets, the wider search, the Guide tab, the view background); the user guide’s pictures and its pages on the window, which would need recapturing in the same change as phases 2 and 3; and a decision record for each of the points below that the owner accepts. The decisions named under *Open questions* would be amended, not contradicted.

**Risks.**

- *Users who know the current window.* Redesigns that moved things cost Fusion, Blender, Mastercam and Rhino goodwill (R13, R17, R18, RH1). Those that went well gave a long opt-in period, a way back and a map. JetBrains made its new interface the default for existing users only when 87% had already chosen it (DS8), and Figma kept a switch back to the old one (FG4). The answer is in phases 2 and 3: keep the old look selectable for a time, move things once, say where they went, and let search find old names and show where a command lives.
- *egui.* Everything drawn here is ordinary immediate-mode drawing, but seven items are unproven and are the phase 1 spike. SolidCraft’s reception shows where the reports come from: fonts, file dialogs and key capture, not a window that does not look native (SC2, SC3).
- *Polish ahead of substance.* A window that looks finished raises what users expect of the checking behind it (SC3). Principle 4, the two notes and plain wording have to keep pace with the look.
- *Two descriptions.* If the specification and the tokens file disagree, the system has failed. The xtask check and the gallery exist to prevent that.
- *Scope.* A design system invites polishing. The measure of each phase is the persona tasks, not the pixels.

## Open questions for the owner

Each point departs from an accepted document or adds something no requirement asks for. Until it is decided, the accepted document stands.

| No. | Question | Touches | Recommendation |
| --- | --- | --- | --- |
| 1 | Is the direction accepted in principle: warm neutral themes, the three devices, blue kept for acting and selecting? | Specification section 14 | Yes, and prove it with phase 2 before anything moves |
| 2 | Should the requirements’ description of the user name the newcomer as well as the machinist? | Requirements section 2 | Yes. Two reviews already design for Sam |
| 3 | One top bar in place of the title bar and the workflow bar, with the workflow bar’s actions moved to their objects? | Specification sections 3 and 4 | Yes |
| 4 | Replace the “Needs attention” badge with a mark per workspace, the counts and the “Next:” line? | Decisions 0282 item 6 and 0173 | Yes. The three say what and where; the badge says only that |
| 5 | Should the G-code status stay a status, or open Post and export when clicked? | Decision 0282 item 5 | Keep it a status, as decided. It is drawn that way |
| 6 | Move the Auto-save switch into a popover on the save state? | Decision 0738 | Yes, if the save state always says whether Auto-save is on |
| 7 | Apply a valid value when its field is left, with no Keep, Discard or Cancel question, and make the workholding draft ordinary edits? | Decision 0233; specification sections 8 and 11.7 | Yes, but only after checking the cases that led to 0233 (issue 304) against the undo rule |
| 8 | Does a one-line legend of the marks on screen, with “All marks” beside it, meet “a legend that stays visible”? | UI-11 | Yes |
| 9 | Add IBM Plex Sans Condensed to the bundled fonts? | Bundle size; the fonts’ licence is the same as the Plex cuts already shipped | Yes, if the spike shows it reads well at 12 px in egui; otherwise Sans at 12 with shorter answers |
| 10 | Which of these get a requirement: a density setting; navigation presets; search over settings, other programs’ names and guide pages; the Guide tab; the view background as a setting of its own; a high-contrast theme; sums typed into fields? | Requirements, UI group | Density, presets, the wider search and the view background, yes. The Guide tab after Home. High contrast with the accessibility work. Sums, no |
| 11 | Search (UI-17), levels of settings (UI-19) and the light theme (UI-20) are P2, and this system leans on the first two. Raise them? | Requirements priorities | Raise UI-17 and UI-19. Leave UI-20 |
| 12 | Keep tokens in one file in the Design Tokens format with an xtask check, and build a component gallery into development builds? | Architecture section 12 (repository layout); decision 0678 for the check | Yes |
| 13 | What happens next: when the Simulation review folds in, whether a second research pass goes after the voices this one missed (Reddit, YouTube, Makera owners), and whether this stays a design review on its branch or becomes a pull request with a decision record? | Process | A decision record for points 1 to 12 and 14 to 18. Then put the first build of the frame in front of one newcomer and one machinist, which will say more than another desk study |
| 14 | On macOS, put the menus in the system menu bar as well, and Settings where the system puts it? | A native menu crate that is not in the crate selection (NFR-14); specification section 3 | Yes, after the spike. The menus in the window stay on Windows and Linux |
| 15 | Keep the current look selectable while the new tokens settle, and offer the new frame as an opt-in for one release before it becomes the default? | Delivery phases 2 and 3; two frames to maintain for that release | The old look as a theme, yes: it costs one set of tokens. The opt-in frame only if the spike shows both frames can share the components |
| 16 | Should panels detach into their own windows for users with two monitors? | Specification section 3; UI-15 | Not at first. The research is mixed: lost panels are common, and a two-monitor minority asks firmly. Revisit when users ask |
| 17 | Does a project that has never been saved get recovery checkpoints? | PRJ-08; decision 0243, which keeps checkpoints in a folder inside the project | Check what happens today. If there are none, either keep them in a per-user folder until the first save, or have the save state say “Not saved yet: no recovery” |
| 18 | May the view gain two things it does not have today: the X scale under the part and the mode bar at its top? | UI specification section 7.2, which allows at most five boxes in the view, in fixed places | Yes to both, as additions. The scale is a guide drawn with the part, not a box. The mode bar shows only during a mode, at the top centre; a banner or waiting lozenge sits under it. Every indicator the view has today stays as it is |

## Sources

**In the repository.**

- Issues: [#1274 Setup review](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1274), [#1286 Operations review](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1286), [#1162](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1162), [#989](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/989), [#727](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/727), [#579](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/579).
- Review reports, both revised on 16 December 2026 to follow this design system: `design-reviews/1274-setup-placement/` on branch `claude/elegant-maxwell-h4h3o1` at commit `cf172c4` (first edition at `847f475`), and `design-reviews/1286-operations-workflow/` on branch `claude/upbeat-mccarthy-fl8dh7` at commit `03f1f39` (first edition at `a4ee531`).
- `docs/ui-design/ui-specification.md`; `docs/requirements.md`; decisions 0029, 0038, 0127, 0173, 0233, 0240, 0243, 0282, 0536, 0706, 0711, 0712, 0737 and 0738 in `docs/decisions/`.
- This review’s folder, `design-reviews/ui-design-system/`: the research prompt, the research report of 16 December 2026 with its full list of sources, the provisional research notes with all 34 findings, the wireframes and their HTML sources.

**From the earlier provisional notes (R codes; read from search summaries, not from the pages).** Only the findings this document cites are listed; the folder has the rest.

| Ref | Finding | Source |
| --- | --- | --- |
| R2, R3, R4 | SolidCraft: a command palette with stable command names; all values from theme tokens; a kit crate with a component gallery | [command reference](https://docs.solidcraft.io/reference/commands.html), [UI kit](https://docs.solidcraft.io/dev/ui-kit.html), [issue 10641](https://github.com/tangency-labs/solidcraft/issues/10641) |
| R6, R7 | SolidCraft: buttons without hover or press feedback; a crowded preferences page | [issue 8561](https://github.com/tangency-labs/solidcraft/issues/8561), [issue 9863](https://github.com/tangency-labs/solidcraft/issues/9863) |
| R10 | MitCad: command search and panels with live preview | [README](https://github.com/mitcad/Mitcad/blob/main/README.md) |
| R13, R14 | Fusion: complaints about the 2019 tabbed toolbar; Autodesk on the workspace switcher being missed | [forum thread](https://forums.autodesk.com/t5/fusion-360-design-validate/the-new-ui-why/td-p/8969869), [Autodesk blog](https://www.autodesk.com/products/fusion-360/blog/ui-modernization-update/) |
| R15, R16 | FreeCAD: workbenches confuse newcomers; preferences search added in 1.1 | [manual](https://wiki.freecad.org/Manual:The_FreeCAD_Interface), [release notes 1.1](https://wiki.freecad.org/Release_notes_1.1) |
| R17, R18 | Blender 2.8 and Mastercam 2017: redesigns that split their users | [Blender Artists thread](https://blenderartists.org/t/new-2-8-ui-is-annoying/1134439?page=24), [reseller post](https://mcamnw.com/?p=10252) |
| R19 | Navigation presets are offered and expected | [Autodesk](https://www.autodesk.com/products/fusion-360/blog/quick-tip-pan-zoom-orbit-preferences/), [Shapr3D](https://support.shapr3d.com/hc/en-us/articles/7873881091356), [FreeCAD](https://wiki.freecad.org/Mouse_navigation/en) |
| R20 | Fusion’s S-key shortcut box | [Autodesk blog](https://www.autodesk.com/products/fusion-360/blog/quick-tip-the-s-key/) |
| R24 | Undo that does not say what it will undo; history lost on saving | [Onshape forum](https://forum.onshape.com/discussion/comment/41390), [Eng-Tips](https://www.eng-tips.com/threads/why-cant-i-undo.405894) |
| R25 | Fusion autosave does not run while a command dialog is open; lost-work reports | [Autodesk support](https://autodesk.com/support/technical/article/How-to-find-recovery-files-in-Fusion-360), [forum thread](https://forums.autodesk.com/t5/fusion-support-forum/no-auto-recover-file-after-crash/td-p/7266337) |
| R27, R28 | The marks of a generated interface, and the next default | [925 Studios](https://www.925studios.co/blog/ai-slop-design-tells), [StrictThemes](https://strictthemes.com/guides/ai-slop-ui-tells/), [audit tool](https://github.com/funboy322/avoid-ai-design) |
| R29 | Design Tokens format, first stable version, 28 October 2025 | [specification](https://www.designtokens.org/tr/2025.10/) |
| R30 | Rerun’s design tokens for egui | [re\_ui](https://docs.rs/re_ui) |

**From the research report of 16 December 2026 (letter codes).** One research session; most pages were read from the search extract and not opened. Only the sources this document cites are listed. `research-report.md` in the folder has all of them and says which pages were opened.

| Code | What it supports | Source |
| --- | --- | --- |
| FG1, FG2, FG4 | Figma UI3: floating panels found slower for daily users and made fixed again; a switch back to the old interface; panels disliked as “purely aesthetic” | [FG1](https://www.figma.com/blog/our-approach-to-designing-ui3/), [FG2](https://forum.figma.com/suggest-a-feature-11/launched-fixed-panels-are-back-23789), [FG4](https://forum.figma.com/t/ui3-feedback/77610/14) |
| FU8, FR1 | Panels that vanish in Fusion and FreeCAD, and resets that fail | [FU8](https://forums.autodesk.com/t5/fusion-support/browser-keeps-disappearing/td-p/10899809), [FR1](https://forum.allaboutcircuits.com/threads/free-cad-windows-lost-wrong-size.185236/) |
| FU14, FU15, FU16 | Fusion: eight hours of work lost; no recovery save while a command is active; none for a file never saved | [FU14](https://forums.autodesk.com/t5/fusion-design-validate-document/latest-fusion-360-is-unstable-lost-over-8-hours-worth-of-work/m-p/7983172), [FU15](https://forums.autodesk.com/t5/fusion-360-design-validate/autosave-not-working/td-p/6798679), [FU16](https://forums.autodesk.com/t5/fusion-design-validate-document/why-is-auto-recovery-not-working-at-all/m-p/13297875) |
| FU18, SC24 | Dark mode wanted, with the contrast caveats; SolidCraft keeps the view’s darkness apart from the theme and caches resolved tokens | [FU18](https://forums.autodesk.com/t5/fusion-360-design-validate/dark-mode/td-p/6254347), [SC24](https://github.com/tangency-labs/solidcraft/pull/8935) |
| FU2, FU21, FU22 | Fusion: tabs that did not look like tabs; search tied to the open workspace; a trainer who rarely uses the toolbar | [FU2](https://forums.autodesk.com/t5/fusion-360-design-validate/the-new-ui-why/td-p/8969869), [FU21](https://forums.autodesk.com/t5/fusion-360-ideastation-archived/shortcut-fo-the-novice/idi-p/5967873), [FU22](https://www.lynda.com/Fusion-360-tutorials/key/2810401/2825307-4.html) |
| SW5, ZO1, MT3 | Search that shows where a command lives (SOLIDWORKS); search over settings (Zoo, and MitCad’s user guide) | [SW5](https://help.solidworks.com/2025/English/SolidWorks/Sldworks/t_searching_commands.htm), [ZO1](https://docs.zoo.dev/docs/zoo-design-studio/features/workspace/command-bar), [MT3](https://github.com/mitcad/Mitcad/blob/main/docs/user-guide.md) |
| FU10, FU11, VC1, BL1 | Navigation as the biggest learning curve (Autodesk’s statement); presets named after other programs; Blender’s keymaps on its first screen | [FU10](https://www.autodesk.com/products/fusion-360/blog/understanding-navigation-and-preferences-in-autodesk-fusion/), [FU11](https://www.autodesk.com/products/fusion-360/blog/quick-tip-pan-zoom-orbit-preferences/), [VC1](https://github.com/muni-works/vcad/pull/1203), [BL1](https://wiki.blender.org/release_notes/2.80/ui/) |
| BL4, MT5 | Blender 2.8’s single-colour icons; labels under icons in MitCad | [BL4](https://blenderartists.org/t/i-completely-hate-the-new-monochrome-buttons/1148225), [MT5](https://github.com/mitcad/Mitcad/issues/476) |
| DS8, DS9 | JetBrains: the opt-in rollout and its 87% figure, tool-window names, a bright button removed, compact mode | [DS8](https://blog.jetbrains.com/blog/2024/07/08/the-new-ui-becomes-the-default-in-2024-2/), [DS9](https://blog.jetbrains.com/idea/2023/03/new-ui-enhancements-in-intellij-idea-2023-1/) |
| BL7 | Blender’s guidelines: keep the interface calm | [BL7](https://developer.blender.org/docs/features/interface/human_interface_guidelines/best_practices/) |
| FR8, SW1 | The mouse wheel changing values: FreeCAD’s report, and Bambu Studio after removing it | [FR8](https://tracker.freecad.org/view.php?id=377), [SW1](https://forum.bambulab.com/t/feature-request-disable-scroll-wheel-in-prepare-menu/2618) |
| ON2, DG1 | Dialogs that cover the model in Onshape and Creo | [ON2](https://forum.onshape.com/discussion/5965/more-intelligent-pop-up-window-placement), [DG1](https://community.ptc.com/creo-modeling-questions-5/dialog-boxes-cover-toolbar-19269) |
| RH1, RH2 | Rhino 8 for Mac: a redesign with no map from old to new | [RH1](https://discourse.mcneel.com/t/rhino-8-for-mac-is-a-massive-regression-in-ui-ux-and-function/175114), [RH2](https://discourse.mcneel.com/t/rhino-8-mac-docking-floating-containers-not-working/168865) |
| UN1, UN2 | View changes in undo: the request to keep them out, and the dissent | [UN1](https://forum.bricsys.com/discussion/34304), [UN2](https://forum.bricsys.com/discussion/comment/15853) |
| MT12 | MitCad: a fading message that was missed | [MT12](https://github.com/mitcad/Mitcad/issues/1576) |
| SC2, SC3 | How SolidCraft was received on Hacker News and Hackaday | [SC2](https://news.ycombinator.com/item?id=50064840), [SC3](https://hackaday.com/2026/10/17/solidcraft-is-parametric-automation-friendly-cad-for-desktop-and-browser/) |
| SC7, SC8, SC11, SC13, SC15 | SolidCraft’s tracker: the macOS menu bar, system file dialogs, missing glyphs, shortcut capture | [SC7](https://github.com/tangency-labs/solidcraft/issues/2361), [SC8](https://github.com/tangency-labs/solidcraft/pull/4531), [SC11](https://github.com/tangency-labs/solidcraft/pull/1114), [SC13](https://github.com/tangency-labs/solidcraft/pull/2956), [SC15](https://github.com/tangency-labs/solidcraft/issues/5394) |
| SC31, SC32, SC36, DS5 | One function that applies the tokens; a build that fails on a colour outside them; contrast tested in code; token reload in Rerun | [SC31](https://github.com/wdunn001/pcbcraft/pull/48), [SC32](https://github.com/UCS-Care-Group/projectcraft/pull/21), [SC36](https://github.com/tangency-labs/fieldcraft/pull/869), [DS5](https://docs.rs/crate/re_ui/latest/source/src/hot_reload_design_tokens.rs) |
| AI1, AI2, AI6 | The named marks of a generated interface | [AI1](https://world.hey.com/kostac/spot-the-slop-a-ui-designer-s-guide-to-fixing-ai-defaults-4c448c9c), [AI2](https://aiweekly.co/alerts/gist-names-eight-llm-ui-smells-blames-rlhf-and-training-data), [AI6](https://cdn.jsdelivr.net/npm/pixelslop@0.3.8/dist/skill/resources/ai-slop-patterns.md) |
| DS6 | WCAG 2.2 as the standard, APCA as a second check | [DS6](https://adrianroselli.com/2026/04/wcag3-contrast-as-of-april-2026.html) |
