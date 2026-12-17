# OpenChuckCAM Simulate step: UI and UX review

- **Reviewed:** `main` at `4903025` (16 Dec 2026). No code or document in the repository was changed.
- **Status:** a review, not a decision record. Nothing here is agreed. Where a finding touches an accepted decision, the decision is named so the trade-off is visible.

## 1. Summary

The Simulate step is technically strong and honest. It never implies the G-code is safe, its colour scale is built for colour-vision differences, long work never blocks the window, and it measures things most tools in this class do not (tool load, removal rate, material no tool can reach).

Its weakness is that it has grown by accretion. Each issue added a row, a tick box or a sentence, and the screen now asks the user to hold a lot in their head. The five problems that matter most:

1. **The numbers and the picture can describe different things (F1).** The inspector always reports the end of the program. The view may show mid-roughing, or point A, with colours that belong to that point.
2. **The result lives at the end of the program, and there is no button to go there (F2).** The transport's outer buttons are previous and next *operation*. The user guide tells people to play at 10 000× or drag the bar.
3. **Deviation is spread over three panels and about a dozen terms (F3).** The tick box is in the inspector, the button it tells you to press is in the dock, and the legend with six lines of explanation is in the view.
4. **Numbers do not lead to places (F4).** "Largest material left 0.924 mm" cannot be clicked. The probe gives a value with no position, operation or move.
5. **The Playback dock no longer fits its default height (F5).** The readout row is cut in half at 1920 × 1080, and an error line would be below the fold. The specification says everything fits.

None of these needs new engine work to fix. They are layout, grouping, naming and navigation.

## 2. Scope and method

| What | How |
| --- | --- |
| Specification | `docs/ui-design/ui-specification.md` sections 3 to 5, 7, 9, 10, 11.5, 16, 17 and 19; requirements SIM-01 to SIM-16 and UI-09 to UI-16 |
| Design history | Decisions 0168, 0169, 0192, 0238, 0322, 0519, 0740 and 0747 as the specification cites them, and the titles of the 57 open and closed issues on simulation and playback |
| Code | `playback_panel.rs`, `results_panel.rs`, `shell/dock.rs`, `shell/out_of_date.rs`, the viewport toolbar and overlays |
| The running program | A release build of `openchuck-ui` at the commit above, on a virtual display at 1920 × 1080 and 1366 × 768, with `testdata/examples/baluster` (two operations, 29,108 moves, 50 minutes programmed) |
| User guide | Tutorial step 9 and *Simulation and deviation colours* |

Judged against: Nielsen's ten heuristics, progressive disclosure, proximity and common-region grouping, Fitts's law for targets, the conventions of timeline players (video editors, audio workstations), and WCAG 2.2 for contrast, target size and non-colour cues.

**Limits of this review.** One reviewer and no user testing. One small example project. A software renderer, so I did not judge frame rate or waiting times. I did not test a screen reader, the light theme, a failed simulation, a multi-setup project, or the tree's click-through to Operations. Contrast was not measured with a tool.

Screenshots are in `shots/` beside this file.

## 3. What works well

Keep these. A redesign should not lose them.

- **Honest wording.** "Programmed time", "a check on the toolpaths, not a guarantee", "nearest target sample". Nothing says safe, verified or ready (NFR-12).
- **One out-of-date banner, in one place.** Stale numbers stay visible but dimmed, and export is blocked. This came from issue 297 and it reads clearly.
- **Fixed places.** The two footer actions never swap. The transport buttons stay put while disabled. The dock never changes height.
- **The colour scale.** Diverging, ordered by lightness, hatched for "not measured" and "unreachable", and checked for red-green colour vision (decision 0216).
- **Nothing blocks.** Every wait has progress. The lozenge waits 0.3 s before appearing, so quick steps do not flicker. Colouring has a Stop.
- **The playback window.** Dragging a range under the timeline to play and show only part of a program is a strong idea that few tools have.
- **Tool load and removal rate.** Unusual at this level, and the two "Go to" figures are the right pattern (see F4 for extending it).
- **Keyboard basics.** Space, arrows, Shift with arrows, `[` and `]`. Space still works after clicking a speed chip (tested).
- **View state kept apart from project state** in storage (per user, never in the project).

## 4. Workflow

The job the user is doing has six parts. Each is reviewed in turn.

```mermaid
flowchart LR
    A[Enter Simulate] --> B[Watch the cut]
    B --> C[Read the verdict]
    C --> D{Problem?}
    D -- yes --> E[Find where and why]
    E --> F[Change the operation]
    F --> G[Simulate again]
    G --> C
    D -- no --> H[Post and export]
```

### 4.1 Entering

- The step opens at move 1 with the uncut stock. The inspector is already full of final results. A first-time user sees a plain cylinder beside "Largest material left 0.924 mm" and has no cue that the answer is at the other end of the timeline (`shots/01-entry.png`).
- The tool starts at safe height, cut off by the top of the view. Fit does not include it.
- Speed starts at 1×. On a 50-minute program, pressing play appears to do nothing: the tool creeps down for many seconds. Speed is not remembered between runs (`Playback::new` sets 1.0).

### 4.2 Watching the cut

- The transport is five glyph buttons of about 24 pixels. Play is not larger or filled.
- ⏮ and ⏭ mean previous and next operation. On most players they mean start and end. The guide's own text calls the first one "go to the start".
- There is no go-to-start or go-to-end control, and no Home or End key (F2).
- The timeline is sized by move count, not time. In the example, roughing is a third of the bar but most of the programmed time. At a fixed speed the playhead visibly changes pace between segments.
- With Toolpaths ticked, the whole program is drawn at once over the cut part as a solid amber mass (`shots/02-toolpaths-on.png`). There is no quick "up to the playhead" or "this operation only" mode. The window and the per-operation eye can do it, but by hand.
- While playing, the cut part may lag the tool. The cut-part bar explains this, but the bar is not labelled (F6).

### 4.3 Reading the verdict

- There is no headline. The user must read six rows and a histogram to learn whether the part came out. The specification's own hierarchy (section 2, principle 3) puts "the result of the selected item" above its parameters, yet nothing is larger or first.
- The header "WORST VALUES AFTER THE LAST OPERATION" never changes. See F1.
- Deviation colours are off by default. Ticking them away from the end shows a three-line note instead of colours (`shots/06-mid-program.png`), and the note pushes the whole inspector down.

### 4.4 Finding where and why

This is the weakest part of the loop.

- "Largest overcut", "Largest material left", "Overcut samples: n in m places" and "n rapid cut(s)" are plain text. None goes to its place (SIM-11 is P2 and not built, issue 728).
- The probe says "Final result · Overcut 0.000 mm, within ±0.100 mm (nearest target sample)". It gives no position, and not the operation or move that left the point.
- Lines in the Results tab name moves in words ("moves 19077 to 19148") but do not seek playback.
- The only figures that do navigate, Highest and Load in the removal-rate table, look exactly like the figures that do not.
- No section view and no measuring (UI-21, P2, not built). On a rotary part, a section across the axis is the natural way to see what is left in a groove.

### 4.5 Changing the operation and simulating again

- A single click on an operation row leaves Simulate for Operations (specification 11.5 and decision 0238, the owner's choice; read, not tested). The playback position and camera are kept on return, which is good. It is still unusual for a click in a tree to change the whole screen, and a user who meant only to select has to find their way back.
- Turning one operation off empties the view and the dock (`shots/08-out-of-date.png`). This follows decision 0172 item 3, so that a removed operation's path is never shown. The cost is that the user loses everything they were looking at. Three texts then disagree: the banner says "Run simulation again", the dock says "Generate toolpaths to see and play them", and the footer says "Ready · Results show the latest simulation".
- Undo brings the run back but not the place: playback returns to move 1, speed to 1×, Deviation colours are unticked and point A is gone (`shots/09-after-undo.png`).
- "Simulate from operation N" (specification section 3 and 11.5) is not built. Caching covers most of the cost.

### 4.6 Post and export

- The hand-off is clear. "Post and export…" becomes the filled button once the simulation matches the project. No change suggested.

## 5. Presentation of information

### 5.1 The Playback dock

- **Three stacked bars with no labels** (`shots/01-entry.png`): the operations, the cut part's progress, and the window. Their meaning is only in tooltips. The A and B marks are 11-pixel letters.
- **It overflows** (F5). The fourth row, "Deviation data", was added by decision 0747. At the default 260-pixel dock the readout row is now cut in half, and the "Drawing n of m points" line is below it. In the code the error line is the last thing drawn in the scrolling part, so it would be below the fold too; I did not trigger one.
- **Duplicate readouts.** X, Y, Z, A and the move number are shown in the view's bottom-right box and again in the dock's last row. The "Go to move" box is a third place a move number appears, and it does not follow the cursor: it reads 1 while the cursor is at 29,108.
- **Missing from the readout:** the tool in use and the spindle speed. The specification's tool label in the view ("Its label gives the tool and A") is not drawn.
- **The time is unlabelled.** "0:11:33 / 0:50:26" does not say it is programmed time, here of all places.
- **Speed is eight chips in two units** (multiples, and whole-program durations), taking a full row.
- **Numbers are formatted three ways:** `29108`, `5,106` and `1265239`.

### 5.2 The results inspector

- **One long scroll, all at the same weight.** Tick box, colour-by, six worst-value rows, the distribution, two tables, a range filter and the cell size. At 1920 × 1080 it does not fit, and Resolution is below the fold.
- **The histogram's bars are 20 pixels wide** (`BAR_WIDTH`). At 91.6 % the bar is a small block, and the other rows are hairlines. It is a table with a decoration, not a chart. The mockup (`docs/ui-design/mockups/04-simulate.png`) drew a real distribution.
- **Tables use about 60 % of the panel width** and their stripes stop mid-panel.
- **The range filter is detached from what it filters.** "Show only from … to … mm" sits under the removal-rate table, two blocks away from the distribution.
- **"Colour by" is live while colours are off.** It sits under the heading, the tick box above it, and nothing shows that one depends on the other.
- **A project setting sits inside a results panel.** Cell size changes the project and invalidates every toolpath that depends on the stock, but it is the last item of a read-only report.

### 5.3 The view

- **The scale's box carries six lines of prose** all the time (about 235 × 180 pixels over the part; `shots/03-end-deviation-probe.png`). Explanation that is read once is competing with the geometry.
- **Two controls are both called "Show"** and sit side by side: the "Show ▾" menu and the quick boxes "Show ☐ Part ☑ Cut part ☐ Toolpaths". The menu has 20 entries on Simulate, including Selections and Facing labels (`shots/04-show-menu.png`).
- **The last ticked quick box is greyed** to protect it, which looks disabled with no visible reason.
- **Waiting is reported in up to four places at once** (`shots/07-point-a.png`): the lozenge ("Refining the colours…"), the footer ("Showing a deviation point…"), the cut-part bar ("Updating cut part") and the Jobs tab's count.

### 5.4 Words

The same idea has several names, and different ideas share one.

| Collision | Where |
| --- | --- |
| "Results" (the run's text notes) and "SIMULATION RESULTS" (the numbers) | Dock tab and inspector |
| "Show" twice | View toolbar |
| "Part", "Cut part", "stock", "finished part", "target" | Toolbar, legend, probe, guide |
| "Deviation", "Remaining", "Overcut", "Material left", "Left" | Colour-by, rows, legend |
| "Final result", "Cut part at the end", "Point A", "nearest target sample" | Legend title and probe |
| "Unreachable (enclosed)", "Left, not classified", "Not measured" | Rows and legend |

Each term is defensible. Together they are a vocabulary the user must learn before the screen can be read.

### 5.5 Controls of different weight look the same

- "Skip stock simulation" changes the project, is undoable, drops the results and adds an acknowledgement at export. It sits beside "Turn part with A", a view preference, with a thin divider (the owner's choice on issue 305).
- "Deviation colours" (view), "Colour by" (view), band tick boxes (session), and Cell size (project) are all in one column with the same look.

A user cannot tell from the screen which controls are safe to play with.

## 6. Usability details

- **Keyboard.** No Home or End. No keys for faster and slower. No key for Deviation colours or Toolpaths. Tab order through the dock was not tested.
- **Targets.** Transport buttons, the `×` on point chips and the band tick boxes are about 20 to 26 pixels. WCAG 2.2 asks for 24 as a minimum; 32 is the usual desktop comfort size for a primary transport.
- **Small text.** Section headings and hints are 11 to 12 pixel muted grey. They carry meaning (they are the only labels of the blocks).
- **Screen readers.** The lozenge exposes nothing yet (OI-2110, open).
- **1366 × 768** (`shots/10-1366x768.png`). The dock takes about 40 % of the height and the view is left about 750 × 340. The quick Show boxes move into the menu. Nothing breaks, which is what UI-16 asks for, but the 3D view is the point of this step.
- **Persistent hints.** Four lines under the tree ("Hiding a toolpath changes the view only…") and the tree legend are always there.

## 7. Specified or required but not built

These are gaps in the build, not flaws in the design. They are listed because a new layout must leave room for them.

| Item | Requirement | State |
| --- | --- | --- |
| Go to worst overcut and most material left; probe with operation and move | SIM-11 (P2) | Issue 728, open |
| Posted G-code beside playback | SIM-12 (P2) | Issue 729, open |
| Worst values per operation, and at the playback cursor | SIM-14 (P2) | Issue 730, open |
| Machining time estimate | SIM-08 (P2) | Not built; programmed time only |
| "Simulate from" operation N | Specification 3 and 11.5 | Not built |
| Section plane, measure, turn part to A | UI-21 (P2) | Not built |
| Tool label in the view | Specification 11.5 | Not drawn |
| Statistics by surface area, not triangle count | | Issue 516, open |
| Continuous scale against six bands | | OI-194, open |

## 8. Findings

Severity: **High** misleads the user or blocks a core task; **Medium** slows or confuses; **Low** is polish.

| ID | Severity | Finding | Evidence | Direction |
| --- | --- | --- | --- | --- |
| F1 | High | Inspector numbers always describe the end of the program; the view may show another point | `shots/06-mid-program.png`, `shots/07-point-a.png`; `result_block` in `results_panel.rs` | Title the results by what they measure ("End of program"); follow the cursor or point when data exists (SIM-14) |
| F2 | High | No go-to-start or go-to-end; outer transport buttons mean operation | `show_strip` in `playback_panel.rs`; tutorial step 9 item 4 | Add start and end; make operation jumps a separate pair; Home and End keys |
| F3 | High | Deviation spans three panels and about twelve terms | Section 5.4; `shots/06-mid-program.png` | One "Compare" group; one name per idea; explanation behind a help control |
| F4 | High | Numbers and messages do not navigate to their place | Section 4.4 | Every worst value, rapid cut and Results line that names a move is a link; links look like links |
| F5 | High | Playback dock overflows its default height; an error would be below the fold | `shots/01-entry.png`; specification 11.5 "everything fits without scrolling" | Fewer rows; errors first, not last |
| F6 | Medium | Three unlabelled bars; timeline by moves, not time | `timeline_bar` | One labelled timeline with layered tracks; a time scale, or a choice |
| F7 | Medium | No verdict at a glance | Section 4.3 | A summary card first: overcut, left, share within tolerance, rapid cuts, each with its state shape |
| F8 | Medium | Turning an operation off empties the screen; three texts disagree; undo loses the place | `shots/08-out-of-date.png`, `shots/09-after-undo.png` | One wording; keep the user's place across a restored run. Whether to keep a dimmed view needs the owner (decision 0172) |
| F9 | Medium | Readout duplicated; "Go to move" does not follow the cursor; no tool or spindle | Section 5.1 | One readout; one move field that is both display and entry |
| F10 | Medium | Project settings mixed with view choices | Section 5.5 | Group by consequence; mark what changes the project |
| F11 | Medium | Naming collisions ("Results", "Show") | Section 5.4 | Rename one of each pair |
| F12 | Medium | Speed: 1× default, not remembered, eight chips | Section 4.1, 5.1 | Default to a whole-program duration; remember it; a compact control; keys |
| F13 | Medium | Toolpaths are all or nothing over the cut part | `shots/02-toolpaths-on.png` | A quick mode: all, up to the playhead, this operation |
| F14 | Medium | Inspector is one long flat scroll; histogram is 20 pixels wide | Section 5.2 | Collapsible sections with remembered state; a real distribution |
| F15 | Medium | Waiting reported in four places | `shots/07-point-a.png` | One primary place per wait |
| F16 | Low | Legend box carries standing prose | `shots/03-end-deviation-probe.png` | Compact scale; prose in a tooltip or the guide |
| F17 | Low | Small targets and small muted labels | Section 6 | 32-pixel transport; 12-pixel minimum for labels that carry meaning |
| F18 | Low | Number formats differ | Section 5.1 | Thousands separators everywhere |
| F19 | Low | Tool clipped on entry; Fit ignores it | `shots/01-entry.png` | Fit to the stock and the tool's envelope on Simulate |
| F20 | Low | Time not labelled as programmed time in the dock | `show_rest` | Label it |

## 9. What the survey should settle

The review shows what is wrong here. It cannot show what users of other CAM tools expect, or which of several fixes they would prefer. These questions go to the survey:

1. Do users land on the start of the program or on the finished result, and which do they want?
2. Is the timeline by time, by move or by G-code line, and what do users mark on it (tool changes, collisions, rapids)?
3. How do liked tools take the user from a reported problem to its place, and stop playback there?
4. How is stock-against-model comparison presented, and what makes users trust or distrust it?
5. What do users want drawn of the toolpath during playback (all, a tail, by operation, by feed)?
6. How much do users at this level want G-code beside playback?
7. For rotary work: the part turning or the tool orbiting, and any unwrapped or sectioned views?
8. How do users feel about waiting for a simulation, and about results that go stale?
9. Is simulation a separate mode or part of the same workspace in the tools people like?
10. What do hobby and small-shop users of the Makera machines say in particular?

## 10. Next step

The survey prompt is in `survey-prompt.md` beside this file. When its report is back, the proposal (new layout, wireframes, flow diagrams and user stories) is written from this review and that report together.
