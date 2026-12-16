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
| Growth | Each feature brings its layout | A table of places, a tokens file, a component gallery and a ten-question check | New features fit without a new pattern |

The evidence is thinner than the design. The two finished reviews are solid inputs. The web research behind this document is provisional (search summaries only), no user was observed, and the Simulation review is not finished. The research prompt delivered with this document asks an agent with wider access to test twenty statements, each of which maps to a choice made here.

Thirteen points need the owner’s decision before any of this becomes a specification change; they are listed under *Open questions*.

## Scope, inputs and limits

**In scope:** the window’s layout, how workspaces are reached, the look and feel, the shared components, the behaviour that crosses workspaces, how the finished reviews fit, and how the system grows.

**Not in scope:** the layouts and workflows inside Setup, Operations and Simulate (their own reviews hold those), any code, and any edit to the requirements or the architecture.

| Input | What it gave |
| --- | --- |
| Setup review, issue #1274 and its report (50 pages) | The guided hybrid: four numbered parts, one-line answers, sizes and gaps in place of coordinates, a named program zero, the “At the machine” card, the read-only table of exact positions |
| Operations review, issue #1286 and its report (149 pages) | Six question cards, levels of settings with a Basic and All switch, a search of settings, the outcome strip, picture help, the plan with tool-change separators, findings F1 to F14, and the personas Sam and Priya |
| Issues #1162 (model import and placing), #989 (settings dialog), #579 (no screen-reader support), #727 (light theme) | Problems the frame has to leave room for |
| `docs/ui-design/ui-specification.md` (accepted with decision 0038) | The current window, tokens, wording rules, keyboard table and its ten principles; this proposal builds on them |
| Decisions 0282, 0233, 0712, 0738, 0706, 0127, 0029, 0173 | Four steps with export as an action; unconfirmed edits; undo history; auto-save; the 1920 by 1080 target; tools outside the project tree; tool windows; health marks |
| Requirements UI-10 to UI-23, PRJ-08, VC-01 to VC-06, NFR-09, NFR-12 | What must hold, and what is planned at P2 |
| The current build’s screenshots in the user guide | The audit under *The window today* |
| Provisional web research: 27 searches, findings R1 to R34 | What users praise and dislike in other CAD and CAM programs, and design-system practice |

**Limits, stated plainly.**

- No user was observed. The persona tests are walkthroughs done in character, not usability tests.
- The web research was read from search-result summaries, not from the pages, and could not open Reddit, YouTube, Discord, Facebook groups or several vendor forums. Each finding is graded and should be treated as a lead. `research-prompt.md` is written to replace it.
- SolidCraft and MitCad were confirmed to exist and to be the programs the owner meant (the second is spelled MitCad). What is said about them here is from search summaries only.
- The Simulation review is in progress. The Simulate wireframe shows how the frame would hold it, not what it should contain.
- The wireframes are HTML drawings at 1920 by 1080, not egui. Three things need a short spike before they are promised: a condensed font cut at 11 to 12.5 px, a custom-painted workspace bar, and focus handling in popovers.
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
| 3 | The view toolbar: text buttons in boxed groups, 44 px high | It reads as a web toolbar and spends height on words that icons with tooltips carry |
| 4 | A tree that shows structure: “Placement · 1 step”, “Work offset and clearance · G54” | Sam cannot read the job from it. Every section is always open, and the operations, which are worked on most, get two rows at the bottom |
| 5 | A legend of seven states, three rows high | Two of the seven are on screen. It is the largest fixed block in the panel |
| 6 | Uppercase, letter-spaced section headers: PROJECT, INSPECTOR, GEOMETRY, TOOL AND FEEDS | Hierarchy by capitals instead of by size and weight. It is the most recognisable mark of a generated interface |
| 7 | The inspector opens with a paragraph that describes the strategy; “Warning” stands alone | The result of the last run (time, moves) is not shown first, and the warning does not say what it is about |
| 8 | Values share their box with where they came from: “500 · from…”, “0.453571 · fro…”; a message paragraph sits between two fields | Numbers are cut off, six decimals are shown, and a long message breaks the form |
| 9 | Dock tabs with counts in brackets; the open tab is a filled blue box | The same blue as the primary action, for a tab |
| 10 | A sentence in the footer: “Enter confirms; leaving a form asks about unconfirmed changes; undo with Ctrl Z” | A rule that needs a permanent sentence on screen is a rule to simplify |
| 11 | Blue fills on the open step, the view toggles, the selected row, the open dock tab and the primary button | Blue means five things, so the one action that moves the job forward does not stand out |

**Why it reads as generic.** Put together, these are the defaults a model or a template reaches for: a blue-tinted dark slate, a single bright blue accent, small uppercase labels, every group in a bordered box, equal weight everywhere, and nothing drawn from the subject. The provisional research found the same list named in several places (R27), together with a warning that the fashionable alternative, cream with terracotta, is becoming the next default (R28).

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

*The frame, shown in Operations at 1920 by 1080 in the Iron theme. Pins match the table below.*

| Pin | Region | Size | Holds | Never holds |
| --- | --- | --- | --- | --- |
| 2 | Top bar | 40 high | The program mark and menus; the project name and save state; the workspace bar and the G-code status; search, Undo, Redo, History | Actions on the selected item |
| 1, 4 | Project panel | 300 wide (200 to 400) | Tabs: Project, Guide. The whole job as groups that close to one-line answers; the legend of marks | Settings to edit; they live in the inspector |
| 5 | View strip | 36 high | View tools on the left (shading, projection, standard views, fit, what is shown); tools that act in the view on the right (pick, measure, section, turn to A) | Anything that changes the project by itself |
| 6 | View | the rest | The part, stock, workholding and paths; at most five overlays: the key, the view cube, the readout, the X scale and the mode bar | Forms |
| 7 | Tray | 28 high closed, 260 open (120 to half the window) | First tab: the open workspace’s own instrument (Setup checks, Playback). Then Messages, Results, Jobs in every workspace | Settings |
| 3, 8 | Inspector | 372 wide (280 to 520) | The selected item: name, kind, outcome strip, what it needs, Basic and All with a search, answer cards, notes | Lists of other items |
| 9, 10 | Bottom bar | 40 high | What the program is doing; the next step in words; error and warning counts; mm and in; “Verify G-code before running it”; the workspace’s actions with one filled button at the far right | Hints about how the interface works |

**What moved, compared with the current specification (its section 3).**

- The title bar and the workflow bar become one top bar. The actions that sat at the right of the workflow bar go to where their object is: “Add” in the Operations group heading, Duplicate and Delete in the item’s own menu, the tool library in the Tools menu and in search.
- The “Needs attention” badge is replaced by three things that say more: a mark on each workspace, the error and warning counts in the bottom bar, and the “Next:” line. Decision 0282 item 6 describes the badge, so this is a change for the owner to decide.
- The Auto-save switch of decision 0738 moves from the title bar into a small popover that opens from the save state, with Save now and the recovery checkpoints. Also a change to decide.
- The view toolbar loses 8 px and its text buttons; each icon has a tooltip with its name and shortcut, and every tool is also in the View menu (UI-14).
- The tray is closed to its rail by default, except where its first tab is the workspace’s instrument and there is something to show (Playback in Simulate, Setup checks in Setup). A new error does not open it: the count in the bottom bar changes and can be clicked.
- The legend strip under the view on Model and Setup is replaced by the key overlay in the view.

**Rules that hold in every workspace.**

- Panels resize by their splitters and collapse with Ctrl 1, Ctrl 2 and Ctrl 3, as today. Sizes and collapsed states are kept per user (UI-15).
- The primary action is the only filled button on the screen and is always the right-most control of the bottom bar. A second action sits to its left, unfilled. Decision 0282 item 2 fixes the two on Simulate.
- The “Next:” line names the earliest thing the job still needs, in the words of the button that does it. It is a hint, never a gate.
- In a window narrower than about 1500 px, the menus fold into one Menu button, the view strip drops its labels, and the side panels take 264 and 340 px. Below the 1366 by 768 threshold the existing rule applies: the tray collapses, then the inspector. Nothing smaller is promised (UI-16).

![The Operations workspace in a 1366 by 768 window](wireframes/operations-1366.png)

*The same workspace at 1366 by 768: one Menu button, icons without labels in the view strip, narrower side panels.*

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

**Colour.** Two themes share one set of names: *Iron* (dark, the default) and *Paper* (light, for a bright workshop and for print; UI-20, issue #727).

- Surfaces are warm neutral greys in five steps. Regions are separated by a step of tone and a 1 px gap, not by boxes.
- Blue has one family of jobs: the single primary action, the selected row, the keyboard focus and links. Toggles, open tabs and the open workspace are shown by tone and weight, not by blue.
- State colours (green, amber, red, light blue) only ever appear with their shape.
- The view keeps its own cool gradient and the role colours of specification section 7.4 in both themes, so a path is the same colour in a screenshot whatever the theme, and the part sits in its own light.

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

**Type.** IBM Plex stays, bundled as today. Three cuts, each with one job: **Sans** for names, headings and running text; **Sans Condensed** for the one-line answers, captions and dense labels, where it fits more words into the same width; **Mono** for every number, code and key. Sizes are 15 (the selected item’s name), 13 (everything else) and 12 or 11 (captions and codes). Headings are sentence case in semibold. There are no uppercase labels and no letter-spacing anywhere. The condensed cut is new to the bundle and is an open question.

**Shape and space.** Corners are 2 px, 3 px on a sheet. Lines are 1 px. There are no shadows inside the frame; only a popover or a sheet, which really is above the window, has one. Spacing is on a grid of 4. Chips are rectangles, never pills.

**Density.** Two settings, kept per user: *Comfortable* (30 px rows, 28 px controls, 13 px text) and *Compact* (24, 24, 12). Compact is not a different layout; it is the same tokens at smaller values. Density is a new setting with no requirement behind it yet.

![The Operations workspace in the Paper theme at compact density](wireframes/operations-light-compact.png)

*Operations in Paper at Compact density. The view keeps its own light.*

**Icons.** One set, drawn on a 20 px grid with a 1.5 px stroke and square ends, in the text colour. An icon stands alone only in the view strip and the top bar, always with a tooltip that gives its name and shortcut. Elsewhere a word sits beside it. Each strategy has a small glyph that draws its pattern (a helix, rings, a zigzag), so a plan can be read down its left edge.

**Numbers.** A quantity always shows its unit. Lengths show three decimals in a field and as few as tell the truth in an answer (“0.45 apart”). Thousands are grouped (“18,507 moves”). Where a value came from is said in small text inside the field (“from the tool”), never joined to the number.

**Motion.** Nothing moves to decorate. A panel opens at once; a popover fades in 120 ms; progress is drawn on a scale. Nothing the user must wait for is animated.

**What is deliberately avoided, and why.**

| Avoided | Because |
| --- | --- |
| Uppercase, letter-spaced section labels | The strongest mark of a generated interface, and slower to read |
| A bright accent on every active thing | The primary action disappears among toggles |
| Cards with rounded corners and shadows, and cards inside cards | Boxes replace hierarchy; height is lost to padding |
| Pills and badges for facts | They look pressable and are not |
| Gradients, glass and glow in the frame | They compete with the part |
| Icons with no label and no tooltip | Sam cannot guess, and Priya cannot search for a picture |
| Cream with terracotta, or any other look of the moment | It would only swap one default for the next (R28) |

## Components

Every screen is built from the parts below, and a screen that needs something else first asks whether one of these would do. The board shows each in the dark theme at comfortable density.

![Component board](wireframes/components.png)

*The components, each with the rule it follows.*

| Component | Use it for | Rules |
| --- | --- | --- |
| Answer card | One question about the selected item, with its settings inside | Title is the question’s subject (“Where to cut”). Closed, it shows the answer as one line built from the values. A number when the order matters (Setup’s parts), an icon when it does not. One card is open at a time unless the user pins more. A warning or error mark sits by the title when something inside needs it |
| Outcome strip | What the last run produced and whether it still matches | Always directly under the item’s name and kind. A mark, a state in words with the reason (“Stale · stepover changed”), the figures in mono, and the one action that fixes it |
| Needs line | Something missing that stops the item being used | Amber, one line, says what is missing and has a link that goes to it. Never used for advice |
| Note | Something the program cannot do or check | A dashed outline and a short title: “At the machine” for what the user must do there, “Not checked” for where the checking stops. The same two titles everywhere (NFR-12) |
| Field | One value | Label left, value in mono, unit at the right. Small text in the field says where the value came from. A dot before the label marks a value changed from its default, with reset in its menu (UI-19). States: focus, needs an answer, error with the reason beneath, worked out (dashed, not typeable), not applicable (dimmed, with why) |
| Segmented choice | Two or three exclusive choices | Words, not icons. Four or more become a list |
| Level switch and settings search | How much of the cards is shown | “Basic” and “All”, then a search of this item’s settings. A setting that is changed, in error or needed is shown whatever the switch says. “+ n more settings” at the foot of a card opens the rest of that card only |
| Help foot | What the focused setting means | A small picture and two sentences at the foot of the open card, for the field that has the focus. Follows the keyboard as well as the pointer (UI-14) |
| Button | An action | One filled button per screen. Others are plain, outlined (opens something) or quiet (secondary). A trailing ellipsis means a window opens |
| Chip | A short fact beside a name | Mono for codes (T204, G54), condensed for words. Rectangular. Not pressable |
| Status mark | The state of an item | Seven states, each with its own shape: up to date, stale, running, finalising, warning, error, off (UI-11). The same seven in the panel, the workspace bar, the tray and the outcome strip |
| Project row | An item in the project panel | Name, a second line that answers “what is it”, a time or chip, a mark. Operations add a checkbox, a strategy glyph and a drag handle. Tool changes are drawn as dashed separators between rows |
| Tray tabs and message row | Lists under the view | A mark, the item’s name in bold, what happened in plain words, and “Show”. Counts are plain numbers beside the tab’s name |
| The rule | Anything with a length in time or distance | Segments for operations above, ticks beneath, the datum mark at the current place |
| Mode bar | A mode in the view | Centred at the top of the view, in the action blue: what a click does, a count where it helps, Done with Enter, Cancel with Esc |
| Readout | Positions and measurements in the view | Axis letters keep their axis colours; a caption says what is being read and in which work offset |
| Popover | A short list from one control | Rows of 30 px with the shortcut at the right. Closes on a choice, a click outside or Esc |
| Sheet | The contents of a tool window | Title names the task. One filled button, at the right of the foot, named for what it does (“Write G-code”, never “OK”). Cancel beside it. What will happen first is said in the body (“1 operation is stale and will be generated first”) |
| Bottom bar job | Work in progress | A running mark, what is being done, progress on a scale with a percentage, and Stop as the filled button while it runs |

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
- **What is not:** the camera, what is shown or hidden, the selection, the open workspace, panel sizes, display units, preferences. Generating and simulating are not steps either: results follow the settings, so undoing a setting marks its result stale again.
- **Undo never moves the user.** If the change being undone is in another workspace, the user stays where they are. The bottom bar says what happened, “Undid: Set stepover (2 Finish)”, with Show and Redo. Complaints elsewhere are that undo does not say what it will undo (R24); the Undo button’s tooltip names the step for the same reason.
- **No “are you sure” for what undo restores.** Deleting an operation, a setup or a selection set just happens and is announced with Undo beside it.
- **Questions are kept for what cannot be undone:** overwriting a file on disk, discarding recovery data, closing with unsaved changes, deleting a library entry that projects use.
- **Libraries** (tools, machines) are outside the project, so their edits are drafts in their own window and are not in the project’s history.

![Search results and the undo history over the Operations workspace](wireframes/search-and-history.png)

*Search (1) finds settings, commands, other programs’ names and guide pages. History (2) marks the current step, an undone step and the last save. The status line (3) says what undo did, with Show and Redo.*

### Saving and recovery

- The top bar always shows the project’s name and “Saved” or “Edited, not saved”. Nothing saves by itself unless Auto-save is on (decision 0738, unchanged).
- Recovery checkpoints follow PRJ-08 and decision 0243, unchanged. One rule is added from the research: checkpoints carry on while a sheet is open or a job runs. Fusion’s autosave stops while a command dialog is open, by Autodesk’s own account, and lost work is the result users report most (R25).
- Saving does not clear history (a complaint about other programs, R24).
- Written files are outside undo. The export sheet says what it will replace before it writes (decision 0240).

### Stale results and regenerating

- An edit never starts work by itself. It marks what it reaches as stale: the operation, the Simulate workspace and the G-code status.
- The stale result stays visible, dimmed, until it is replaced, so there is always something to look at.
- The outcome strip says why it is stale, in words: “Stale · stepover changed”.
- One primary action brings everything up to date: “Generate stale (1)”. “Regenerate all” stays beside it, unfilled (Ctrl Shift G, decision 0711).

### Problems

- A problem is never a dialog. It is a mark on its item, a needs line or an error in the inspector, and a row in Messages (the specification’s principle 5).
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

### Help

Help comes in four sizes, smallest first: the one-line answer on a closed card; the help foot for the focused field; “About this strategy” or “About this” as a link that opens the guide page in the Guide tab; and the user guide. None needs the network (NFR-09). There is no tour that takes over the window.

### Units and numbers

The mm and in switch stays in the bottom bar (UI-18, decision 0737). It changes what is shown and typed, never what is stored. A unit typed with a value is accepted (“0.5in”). Angles are always degrees. A field accepts simple sums (“24/2”) only if the owner wants it: it is common in CAD programs but has no requirement here.

### Keyboard

The shortcut table of specification section 16 is kept whole. Added: every icon’s tooltip shows its shortcut; search shows shortcuts beside commands; Tab order follows the regions in reading order (top bar, project panel, view strip, view, tray, inspector, bottom bar), and F6 moves between regions. Customisable shortcuts are not proposed now, but commands get stable names so they can be offered later, as SolidCraft does (R2).

### Moving the view

Orbit, pan and zoom should offer presets that match what the user’s hands already know (this program’s own, and those of the common CAD programs), chosen in Settings and offered once on Home. The research found presets expected everywhere (R19). This is a new setting with no requirement behind it and is listed for the owner.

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
| 1 Model | Is this the part, the right size, and sound? | There is a model and none is in error | Continue to Setup |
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

The model’s group is open in the project panel; Setup and Operations are closed to a line each. The inspector’s cards ask what the file is, how big it is, how it lies on the axis and whether the mesh is sound (issue #1162 holds the detail).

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

### Post and export

A sheet over the window: machine, file, what will be written, what will be generated first, the “At the machine” note, and one filled button, “Write G-code”.

![The Post and export sheet](wireframes/export-sheet.png)

## How the Setup, Operations and Simulate reviews fit

The two finished reviews reached the same idea from different ends: ask the user a small number of questions, show each answer on one line, and keep the detail one click away. The design system turns that idea into shared components, so the reviews’ layouts become instances of the system and not two separate inventions.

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
- The key overlay in the view for the colour scale.
- Room for a later G-code tab beside Playback, so a line and a move can be followed together (no requirement asks for it yet).

When the Simulation review reports, its layout should be checked against the component list and this section revised.

### The other open reviews

- **Model import and placing (issue #1162):** the Model workspace’s cards (file and units, on the rotary axis, mesh check), with Import as a sheet whose preview is the main view, as the specification already requires.
- **Settings (issue #989):** a sheet of pages with a search, under the preference rule.

### What the reviews would adjust to fit

- The Operations review names three levels; the system shows a two-position switch and treats the third as a group. The always-shown rule is unchanged.
- Each review drew the selected item’s header in its own way. The system gives one: name, kind line with links, outcome strip, needs line.
- The Setup review’s “At the machine” card becomes a component that Simulate and export also use, with the title fixed.
- Any segmented choice with more than three options becomes a list.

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
- **Roles in the view** are tokens too, but are the same in every theme.
- A new colour or size is a new token with a name that says what it is for, never a literal in a screen.

### One kit, one gallery

- Each component is one function in the interface crate. A screen calls `answer_card`, `outcome_strip`, `field`; it does not lay out its own. SolidCraft, which is also built on egui and wgpu, went the same way and rejects screens that paint their own containers (R3).
- **A component gallery** is a window in development builds that shows every component in every state, in both themes and both densities. It is where a contributor looks first, where states are checked, and a source for the user guide’s pictures. SolidCraft publishes one (R4).
- The egui and wgpu rule of the architecture is unchanged: only the interface and viewport crates use them.

### The check for a new screen

1. Which place is it (workspace, panel tab, tray tab, mode, tool window, popover)?
2. Is it built only from the components? If not, which component is being proposed, and does the gallery show it?
3. Does every item say what it is on one line?
4. Is the outcome above the settings?
5. Is there exactly one filled button, and is it named for what it does?
6. What kind of change is each edit: project edit, draft or preference?
7. Does it say what must be done at the machine and what is not checked? Does any wording imply the G-code is safe (NFR-12)?
8. Can every part be reached and worked with the keyboard, and is its state shown by more than colour?
9. Does it hold in Paper, in Compact, and at 1366 by 768?
10. Can each setting and command be found by search, including under the name other programs use?

### Keeping it true

A change to a token, a component or a place is a decision record, as any change after the documents is. Once accepted, the system would live in the UI specification (sections 3 to 10 and 14 to 16), with the tokens file and the gallery as its working form, so there is one description and not two.

## Persona tests

Each task below was walked through on the wireframes twice, once as Sam and once as Priya, asking at every step: what do I see, what do I think it means, what would I do, and what happens. These are walkthroughs in character by the author of the design, not tests with people. They find where a design contradicts itself; they do not show that real users succeed.

| No. | Task | As Sam | As Priya | Result |
| --- | --- | --- | --- | --- |
| 1 | From first launch to a G-code file | Opens an example from Home, sees a finished job with four green marks, then starts their own and follows “Next:” | Ignores Home’s middle column, drops a model on the window, works along the bar with Alt 1 to 4 | Holds. Home needed the example column to be first for Sam and skippable for Priya, which three columns give |
| 2 | Find a setting known by another name | Types “how deep” and finds nothing useful; types “depth” and finds “Depth of cut” | Types “stepdown” and “lead-in” and is taken to our names | Holds for Priya only because search knows other programs’ names. Plain-language questions (“how deep”) are not promised |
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

## Delivery

Nothing below has started, and none of it starts without the owner’s decisions. The order is chosen so that each phase leaves the program whole and the earliest phases carry the least risk.

| Phase | What | Changes for users | Risk |
| --- | --- | --- | --- |
| 0 | Run the research prompt with a wider-access agent; the owner answers the open questions; revise this document | None | None |
| 1 | A decision record for the direction; a spike for the three egui unknowns (condensed cut, painted workspace bar, popover focus) | None | Low |
| 2 | Tokens only: the tokens file, the xtask check, Iron’s colours, sentence-case headings, the corner and line rules. No layout change | The window looks different and works the same | Low. Most of the “generic” impression goes here |
| 3 | The frame: one top bar, the view strip as icons, the tray rail, the bottom bar, the status line | Things move; “New in this version” and search by old names ship in the same release | Medium |
| 4 | The components and the gallery: answer card, outcome strip, needs line, note, fields. Setup (#1274) and Operations (#1286) adopt them as that work is built | The reviews’ layouts arrive in one style | Medium |
| 5 | Search over settings and other names; the Guide tab; Home | New ways in | Medium |
| 6 | Paper (issue #727), Compact, and the accessibility work the components prepare for (issue #579) | Choice of theme and density | Low to medium |

**Documents an accepted version would touch.** The UI specification’s sections 2 to 10 and 14 to 16, and its section 20 mockups; requirements only where the owner agrees new ones (density, navigation presets, the wider search, the Guide tab); the user guide’s pictures and its pages on the window, which would need recapturing in the same change as phases 2 and 3; and a decision record for each of the points below that the owner accepts. The decisions named under *Open questions* would be amended, not contradicted.

**Risks.**

- *Users who know the current window.* Redesigns that moved things cost Fusion, Blender and Mastercam goodwill (R13, R17, R18). The answer is in phase 3: move things once, say where they went, and let search find old names.
- *egui.* Everything drawn here is ordinary immediate-mode drawing, but three items are unproven and are the phase 1 spike.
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
| 10 | Which of these get a requirement: a density setting; navigation presets; search over settings, other programs’ names and guide pages; the Guide tab; sums typed into fields? | Requirements, UI group | Density, presets and the wider search, yes. The Guide tab after Home. Sums, no |
| 11 | Search (UI-17), levels of settings (UI-19) and the light theme (UI-20) are P2, and this system leans on the first two. Raise them? | Requirements priorities | Raise UI-17 and UI-19. Leave UI-20 |
| 12 | Keep tokens in one file in the Design Tokens format with an xtask check, and build a component gallery into development builds? | Architecture section 12 (repository layout); decision 0678 for the check | Yes |
| 13 | What happens next: who runs the research prompt, when the Simulation review folds in, and whether this stays a design review on its branch or becomes a pull request with a decision record? | Process | Research first, then one revision, then a decision record for points 1 to 12 |

## Sources

**In the repository.**

- Issues: [#1274 Setup review](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1274), [#1286 Operations review](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1286), [#1162](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/1162), [#989](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/989), [#727](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/727), [#579](https://github.com/OpenChuckCAM/OpenChuckCAM/issues/579).
- Review reports: `design-reviews/1274-setup-placement/` at commit `847f475` and `design-reviews/1286-operations-workflow/` at commit `a4ee531`.
- `docs/ui-design/ui-specification.md`; `docs/requirements.md`; decisions 0029, 0038, 0127, 0173, 0233, 0240, 0243, 0282, 0536, 0706, 0711, 0712, 0737 and 0738 in `docs/decisions/`.
- This review’s folder, `design-reviews/ui-design-system/`: the research prompt, the provisional research notes with all 34 findings, the wireframes and their HTML sources.

**On the web (provisional: read from search summaries, not from the pages).** Only the findings this document cites are listed; the folder has the rest.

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
