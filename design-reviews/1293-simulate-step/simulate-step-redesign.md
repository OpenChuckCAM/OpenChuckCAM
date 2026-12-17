# Simulate step redesign proposal

16 December 2026 · Design review for issue #1293. Design only: no code and no project document is changed.

## Summary

This is a proposal for a new layout and behaviour of the Simulate workspace. It is built from three inputs: the review of the current build (20 findings, F1 to F20), the survey of other CAM software dated 16 December 2026, and the interface design system proposed in issue 1292. Nothing here is agreed. No code and no project document has been changed; this folder on a design branch holds the report and its sources only.

**This version replaces the earlier one.** The earlier proposal drew its own frame: a playback strip under the view, and a result card and tabs in the inspector. The design system sets one frame for every workspace and a shared set of components, and it asks for the Simulation review’s layout to be checked against them. I have done that. The behaviour proposed before is kept. Where each thing sits, what it is built from and what it is called now follow the design system. Where the two disagree, or where either meets an accepted decision, the document says so and leaves the choice to you.

The proposal makes seven changes:

1. **Open on the result.** The workspace opens at the end of the program. The inspector’s outcome strip gives the largest overcut, the most material left, the share within tolerance and the rapids in material. A “Not checked” note says what the run did not cover.
2. **Playback is the tray’s first tab, on the rule.** The tray opens only as tall as the transport and the rule need (about 148 pixels, not 260). When another tab is open or the tray is closed, its tab row keeps one line of playback state. At 1920 × 1080 the view is about 812 pixels high with Playback open; today it is 650.
3. **Every finding with a place has a number.** The same numbered marker appears on the part, on the rule, in the Results tab and in the inspector. “Show in view” turns the part and moves playback there. Playback stops exactly at each one, and Play carries on to the next.
4. **One card for the comparison, one vocabulary.** The card is called “Material left and overcut”. It holds what to colour, which point is measured, the findings and the distribution, and it always says which point of the program its figures describe.
5. **Settings by kind of change.** “What is shown” holds view choices, which are kept on this computer. “Accuracy of the simulation” holds the two settings that are saved in the project and make the result stale.
6. **Stale says one thing and keeps your place.** After an edit the last result stays on screen, dimmed, with one banner and one action. A new run returns to the same move, speed and display.
7. **Room for what is specified but not built.** G-code following playback (SIM-12) is a tray tab beside Playback. Collisions (COL-07) become numbered findings like the others. A machining time estimate (SIM-08) has one place.

The design system is itself a proposal: issue 1292 is open and not yet triaged. This document assumes its frame and components are accepted. If they are not, the behaviour in phase A1 still applies to today’s screen, and the layout in phase A2 does not.

The review is not only on the receiving end. It found nine places where the design system’s Simulate section should change, the clearest being that it says no requirement asks for G-code beside playback, when SIM-12 does. Those are listed in the section “How the proposal fits the interface design system”.

Fourteen points need your decision, listed near the end. Seven of them are places where the design system, this proposal or both meet something already accepted: decisions 0172 and 0238, your choice on issue 305, and three rules of the UI specification. Agreeing the layout also changes where decisions 0169, 0322 and 0747 put their controls. I have flagged those and not resolved them.

## Evidence

Three inputs feed the proposal, and they differ in what they can show.

- **The review** looked at the build at `main` commit `4903025`, running the baluster example at 1920 × 1080 and 1366 × 768, and at the specification and the code. It shows what is wrong on this screen. It was one reviewer on one small project, with no user testing.
- **The survey** read forums, issue trackers, release notes and documentation for about 25 products. It shows what users of other CAM software praise and complain about. It could not reach Reddit or YouTube, most sources were read as search extracts only, Fusion dominates, and coverage of Makera users is thin.

* **The design system** (issue 1292, which calls it Datum) is a design review of the whole interface. It sets one frame for every workspace, ten principles, a list of shared components, and rules for change, stale results and problems. It shows how a screen should be built, not what is wrong with this one. It says of itself that it is not a source of truth until you accept it through a decision record, and its Simulate section is marked as waiting for this review. I read its specification and its Simulate board at commit `c549460`.

Where both inputs point the same way, I treat the direction as firm. Where only the survey speaks, I give its own confidence and treat the direction as a lean. Codes such as F4 are review findings; codes in brackets such as \[F8\] are survey sources, listed at the end.

| Problem | Here today | In other products | Confidence | Response |
| --- | --- | --- | --- | --- |
| The result is hard to reach and to read | F1, F2, F7 | Regular Fusion users jump to the end instead of playing \[F7\] \[F8\]. Hobby tools show the finished part first \[V3\] \[M3\]. | Medium-low for opening on the result | Open at the end, on the outcome strip |
| A reported problem does not lead to its place | F4 | “Stop on collision” that does not stop is a repeated complaint \[F7\] \[F8\] \[F9\]. Creo’s Play carries on to the next problem \[PT1\]. No product links a worst deviation to its place. | High for the need | Numbered markers, “Show in view” and exact stops |
| Two kinds of fault read as one | F3, F11 | Users confuse collision and gouge because both are red \[F9\] \[F10\]. | High | One word and one mark per kind; only overcut colours the surface |
| A setting changes what is checked without saying so | F10 | Fusion’s Fast mode drops checks \[F6\]. Preview quality hidden in a menu \[V5\] \[CC2\]. | High | Two cards by kind of change; the cell size in its card’s one-line answer |
| The same value in several places | F9, F15, F18, F20 | Three machining times in three places \[F15\]. | High | One readout, one wait message, one time |
| Results go stale | F8 | Users dislike silent staleness and also recomputation that blocks editing \[SL1\] \[F3\]. | Medium | The stale result stays, dimmed; one wording; keep the place |
| The whole toolpath hides the part | F13 | A trailing “ghost” path was built by Carvera users for themselves \[M3\]. | Low to medium | Tail as the default path display |
| What the simulation covers | A strength: honest wording | Users blame the CAM program for post and machine faults \[F12\] \[F17\] \[F18\]. “A visual aid, not a safety check” \[FC5\]. | Low (inferred from failures) | A “Not checked” note under the cards |
| G-code beside playback | SIM-12, not built | Six independent signs of demand \[NV1\] \[UG1\] \[CA2\] \[LC1\] \[MM1\] \[GS5\]. | Medium to high | A tray tab beside Playback; build it first in phase B |
| The timeline’s unit | F6 (sized by moves) | No source states a unit. Marks are supported \[F14\] \[M3\]. | Low on the unit | Programmed time; your decision |

The survey also supports four things the current design already does, and the proposal keeps them: simulation stays in the editing workspace, the part turns under a fixed tool, the 0.1 mm cell is finer than most hobby tools show, and no wait blocks the window.

## Design principles

Eight rules drive the layout. They come from the review and the survey, and each user story traces to at least one. Each also sits under one of the design system’s ten principles, named in italics, so the two documents pull the same way.

1. **Result before replay.** The first thing the workspace shows is how the part came out. Playback explains the result; it is not the way to reach it. *The outcome first.* (F1, F2, F7; survey question 1)
2. **Playback state is always on screen.** Playback is the tray’s instrument. When another tray tab is open, or the tray is closed, the tab row keeps play or pause, the move, the time and a thin bar. Nothing in it scrolls. *One frame everywhere.* (F5)
3. **A finding that has a place leads there.** It gets a numbered marker, and “Show in view” goes to it. A figure with no place is plain text and does not look like a link. *The work is the brightest thing.* (F4; survey question 3)
4. **Different faults look and read differently.** Overcut is a fact about the surface, so it is a colour band on the part. A rapid in material is a fact about a move, so it is a warning with a number. A collision, when that check is built, is another kind of numbered finding. The word and the mark carry the difference, not colour alone (NFR-15). *One meaning per signal.* (F3; survey finding 1)
5. **Say which point, and what was not checked.** Every block of figures names the point of the program it describes. The “Not checked” note says what the run did not cover, in words that never imply the G-code is safe (NFR-12). *Say what the program cannot see.* (F1; survey finding 10)
6. **Nothing in the display changes what is checked.** View choices are preferences and never alter a result. The two settings that do change the result are project edits, in a card of their own. *Change is safe and visible.* (F10; survey finding 3)
7. **One place for each thing.** One readout, one message per wait, one name per idea. *One meaning per signal.* (F9, F11, F15; survey, three machining times in Fusion)
8. **Keep the user’s place.** Leaving and returning, running again, and undo all come back to the same move, speed and display. *Never trap, never block.* (F8)

### One name per idea

| Today | Proposed | Why |
| --- | --- | --- |
| “Deviation colours” tick box | “Material left and overcut”: the card’s title, a row in the Show menu and the scale’s title | The design system titles a card by its subject. These are the words the bands already use |
| Colour by: Deviation, Remaining, Overcut | Colour by: Both, Material left, Overcut | The same words as the card |
| “Generate current deviation data” | “Measure here” | A verb for an action, beside what it changes |
| “Final result”, “Cut part at the end” | “End of program” | One name for the last point, beside A and B |
| “SIMULATION RESULTS” (inspector) | No heading. The inspector’s name is “The cut, as simulated”, with the outcome strip under it | No clash with the tray’s Results tab |
| “WORST VALUES AFTER THE LAST OPERATION” | “Measured at: End of program, A or B” in the card | The label is true whatever the view shows |
| “rapid cut(s)” | “Rapid in material” | The design system’s words. They say what happened: a rapid move passed through material |
| “Go to” (my earlier proposal, and the design system’s Simulate board) | “Show in view” | The design system’s own name for the action on a finding |
| “Turn part with A” | “The view follows: The machine, or The part” | Matches the view cube’s caption (decision 0511). No clash with “Turn to A” in the view strip |
| “Skip stock simulation” tick box | “Stock: Simulated, or Skipped” in “Accuracy of the simulation” | A choice between two states reads better than a negative tick |
| “0:11:33 / 0:50:26” | “0:11:33 of 0:50:26 programmed” | The time says what kind of time it is |
| “The simulation matches the project”; the design system’s “Matches the project” | “Up to date · simulated 14:02” | Beside deviation figures, “matches” can be read as “the part matches the model” |

Two words are still used for one state. The design system’s mark and outcome strip say “Stale”. The view banner says “Simulation out of date”, which decision 0238 fixed and the design system keeps. I have drawn both as they stand; choosing one is part of decision 2.

The band names are kept as decision 0513 set them (“Overcut”, “Within tolerance”, “Up to 0.25 mm left” and so on). The scale in the view lists only the bands present on the part, which is the design system’s rule for a legend, so the first reading is short without a Details disclosure.

## How the proposal fits the interface design system

The design system’s Simulate section is marked “review in progress”, and it says that when the Simulation review reports, its layout should be checked against the component list and the section revised. This section is that check. It has three parts: what the proposal takes from the design system, what it asks the design system to change, and the design system’s own eleven questions for a new screen.

### What the proposal takes

| Earlier proposal | Now | Part of the design system |
| --- | --- | --- |
| A fixed playback strip under the view, 96 high | Playback is the tray’s first tab. The tray opens to the height the instrument needs, and the tab row carries one line of playback state | The tray. “A list or a timeline about the whole job is a tray tab” |
| A timeline with Operations and Marks tracks | The rule: segments sized by programmed time, a row of marks, ticks beneath, and the datum mark at the current move | The rule |
| A result card ending in “Simulated / Not simulated” | The outcome strip under the inspector’s name, and a “Not checked” note | Outcome strip; note |
| Inspector tabs Summary and G-code, with four sections | No tabs. A name and kind line, the outcome strip, Basic and All with a search box, four answer cards, the note | Answer card; level switch |
| A “Compare with model” group | The card “Material left and overcut” | A card is titled by its subject |
| A “By operation” table in the inspector | The Results tray tab | Tray tab |
| “Go to” links, diamond and triangle marks, a pinned marker | Numbered markers and “Show in view” | Numbered marker |
| Quick tick boxes in the view toolbar | The “What is shown” card, the Show menu and view chips | View strip; view chip |
| “Simulation settings · changes the project” | “Accuracy of the simulation” for project edits, apart from “What is shown”, which is “Kept on this computer, not in the project” | Kinds of change |
| A filled Play button | Play is a plain button. The one filled button is in the bottom bar (decision 0282) | One filled button per screen |
| A compact scale with a help button | A scale box at the bottom left that lists only the bands on the part, titled with the point measured | View legend |
| “A hobby or small-shop machinist” | Sam, who is new to CNC, and Priya, a competent machinist | The two personas |
| A slate-blue drawing style of my own | The Iron theme, sentence case and the IBM Plex faces, drawn with the design system’s own wireframe kit | Visual language |

### What the review asks the design system to change

| The design system’s Simulate section | What the review found | Change asked for |
| --- | --- | --- |
| “Room for a later G-code tab beside Playback… (no requirement asks for it yet)” | SIM-12 (P2) asks for the posted G-code beside playback, following the current move. Specification 11.5 gives it a panel 300 wide. The survey found six independent signs of demand | Correct the sentence and plan the tab |
| The outcome strip shows: matches the project, programmed time, moves, rapids in material | The workspace’s question is how the part came out. Time and moves describe the program, not the result | Show largest overcut, most material left, share within tolerance and rapids in material. Put time and moves in the kind line |
| The state reads “Matches the project” | Beside deviation figures this can be read as “the part matches the model”, which is close to a claim NFR-12 forbids | “Up to date · simulated 14:02”. Also choose between “stale” and “out of date” |
| The tray is 260 high when open, whatever the tab. A closed tray, or another tab, shows nothing of playback | The transport and the rule need about 120. At 260 the tray takes the height the review found missing (F5). Hiding playback behind another tab is the same finding again | The tray opens to its instrument’s height on that tab. The tab row keeps one line of instrument state |
| Three transport buttons; speed as a segmented choice of five | The outer buttons jump by operation and nothing goes to the start or the end (F2). Speed has seven choices, and the design system’s own rule turns four or more into a list | Seven buttons, with transport symbols allowed to stand without a word. Speed as a list |
| Its Simulate board says “Go to” and draws all eight band rows in the scale | Its own rules say “Show in view” for a finding, and a legend row only while its mark is in the view | Apply those rules on the board. In Simulate, “Show in view” also moves playback, and the bottom bar offers the way back |
| The rule has segments, ticks and a datum mark | Decisions 0169 and 0747 put the playback window and points A and B on the timeline, and findings need places on it | Add a row of marks and a window bracket to the rule |
| The “Not checked” note is the last thing in the inspector | In a 1366 × 768 window, with the first card open, it is below the fold. A fixed list will also go wrong as checks are added | Write the list from what the run did, and keep the note in sight at the foot of the inspector |
| The component list | Three things could not be built from it | Add a finding row (number, mark, name, value, place, “Show in view”), a distribution row (swatch, range, share, tick box, for SIM-15) and the tray’s one-line state |

Three of the design system’s general rules also meet accepted decisions, and its list of open questions does not name them: a stale result stays on screen (decision 0172 item 3 empties the view when an operation is turned off), the outcome strip carries the action that fixes it (decision 0238 allows no rerun button in the inspector), and selecting an item never changes workspace (decision 0238 item 5 opens Operations from a Simulate row). They are decisions 8, 9 and 10 near the end.

### The design system’s check for a new screen

| Question | Answer for this proposal |
| --- | --- |
| 1. Which place is it? | A workspace. Playback, Results and later G-code are tray tabs. There is no sheet and no mode |
| 2. Is it built only from the components? | Not quite. It proposes a finding row, a distribution row and the tray’s one-line state, and extends the rule with a marks row and a window bracket. The gallery shows none of these |
| 3. Does every item say what it is on one line? | Yes. Each closed card gives a one-line answer, and each Results row names its finding |
| 4. Is the outcome above the settings? | Yes. The outcome strip and the findings come first; the two settings cards come last |
| 5. Exactly one filled button, named for what it does? | Yes. “Post and export…” when the simulation is up to date and “Run simulation” when it is stale, both in the bottom bar (decision 0282) |
| 6. What kind of change is each edit? | What is shown, speed, “Stop at problems” and the tray’s state are preferences. Cell size and Stock are project edits that can be undone and make the result stale. Points A and B belong to the run, not the project (decision 0747). The design system’s kinds do not name that case |
| 7. Does it say what is not checked, with no wording that implies the G-code is safe? | Yes. The “Not checked” note, “Up to date” in place of any word of approval, and the verify line in the bottom bar. The note’s list still has to be written from what the engine does |
| 8. Keyboard, and state shown by more than colour? | Partly. The specification’s keys are kept and Home and End are added. Markers carry numbers and bands carry patterns. Moving through the marks and the probe by keyboard is specified in the stories but not drawn, and a screen reader is untested |
| 9. Does it hold in Paper, in Compact, and at 1366 by 768? | Partly. The main board holds in all three, shown below. The detail boards are drawn in Iron at Comfortable only. One fault was found: at 1366 × 768 the note falls below the fold |
| 10. Can each setting and command be found by search, under other programs’ names too? | Planned, not drawn. US-27 lists the names: gouge, rest material, stock to leave, backplot, verify |
| 11. Does everything in the view have a layer, a legend row, a Show menu line and a pattern, and is every earlier mark still there? | Yes for the bands and the numbered markers. The toolpath tail is a new way to draw an existing mark and needs its legend wording. No earlier mark is removed |

The main board in the Paper theme at Compact density:

![The Simulate board in the light Paper theme at Compact density. The same frame, cards, tray and rule hold.](boards/check-paper-compact.png)

The main board in a 1366 × 768 window. The view is 762 pixels wide and about 500 high with Playback open; today it is about 340 high. The view strip drops its words, and the transport drops its labels. The “Not checked” note is cut off at the foot of the inspector:

![The Simulate board in a 1366 by 768 window. The frame holds; the Not checked note at the foot of the inspector is cut off.](boards/check-1366.png)

## The new layout

The frame is the design system’s: three bars, the project panel, the view, the tray and the inspector. This proposal does not redraw it. It fills three places in it: the tray’s first tab, the inspector, and the boxes in the view.

### Regions at 1920 × 1080

| Region | Today | The design system’s frame | In Simulate, as proposed |
| --- | --- | --- | --- |
| Top | Title bar 32 and workflow bar 44 | One top bar, 40 | Unchanged. The Simulate mark and the G-code status show the state |
| View strip | View toolbar, 44 | 36 | Unchanged. The Show menu gains “Material left and overcut” |
| Project panel | 264 wide | 300 wide | The two operations with their marks and times |
| 3D view | 1316 × 650 | Not stated | About 1246 × 812 with Playback open; about 932 high with the tray closed |
| Tray | Dock, 260: Messages, Jobs, Results, Playback | 260 open, 28 closed: Playback, Messages, Results, Jobs | On Playback it opens to about 148: the tab row of 28 and the instrument of 120. Results is drawn at about 180. Closed, the tab row shows the playback state |
| Inspector | 340 wide, one flat scroll | 372 wide | Name and kind line, outcome strip, Basic and All, four cards, the “Not checked” note |
| Bottom | Footer, 48 | Bottom bar, 40 | Job state, the “Next:” line, counts, units, the verify line, “Run simulation” and “Post and export…” (decision 0282) |

The view is 70 pixels narrower than today because the design system widens both side panels. It is 162 pixels taller with Playback open. At 1366 × 768 it is about 500 high with Playback open, against about 340 today. I measured these on the boards; nothing is built.

### What moves where

| Control | Today | Proposed |
| --- | --- | --- |
| Transport, timeline, speed | Dock, Playback tab | Tray, Playback tab: seven buttons, the speed list and the rule |
| Playback window | A strip under the timeline (decision 0169) | A bracket on the rule; behaviour as decided |
| “Go to move” box, readout row, time | Dock, two rows | One Move field that shows and accepts the move number, with the time beside it |
| X, Y, Z, A; tool, spindle speed, feed | View box and a dock row | The view’s readout only, with F and S rows added |
| Points A and B, “Generate current deviation data” | Dock row (decision 0747) | “Measured at” in the card, with “Measure here”; A and B on the rule’s marks row. The \[ and \] keys are kept |
| “Deviation colours” and “Colour by” | Top of the inspector | The “Material left and overcut” card and a row in the Show menu |
| Range filter | Under the removal-rate table | Tick boxes on the distribution rows it filters |
| Removal rate | A table in the inspector | The “Tool load” card |
| Worst values and counts per operation | A table in the inspector | The Results tray tab, one row per finding |
| Cell size | Last item of the results | “Accuracy of the simulation” |
| “Skip stock simulation” | Dock, beside “Turn part with A” | “Accuracy of the simulation”, as “Stock: Simulated, or Skipped” |
| “Turn part with A”, “Tool”, toolpath display | Dock | “What is shown” |
| “Hide path outside window” | Dock | “What is shown”, at the All level |
| Scale legend with six lines of text | Box over the view | The scale box: a title and the bands present |
| Cut-part progress | Its own unlabelled bar (decision 0322 item 8) | The tint of the rule’s segments, with its text in the status slot |
| “Run simulation again” | Banner, dock and footer, in three wordings | The view banner and the bottom bar only (decisions 0238 and 0282) |

### Boards

The boards are drawn with the design system’s own wireframe kit, so they show its frame, its Iron theme and its components at real size. They fix position, grouping, order and words. They are drawings, not a build. The job is the baluster example. Its totals are the example’s own: two operations, 29,108 moves, 0:50:26 programmed, largest overcut 0.049 mm, most material left 0.924 mm, 91.6 % within tolerance, no rapids in material. Everything else is illustrative: the split of time between the operations, where the findings sit, the clock time, and every figure about a rapid in material.

**Today, for comparison.** The current build at 1920 × 1080, part-way through the baluster program with the comparison switched on. The inspector’s figures are those of the end of the program, and the readout row at the bottom of the dock is cut off.

![The current Simulate step: playback controls in a dock tab, results in one long inspector column](boards/today.png)

**Board 1: Simulate opens on the result.** The datum mark is at the end of the program. The outcome strip answers first, the two findings are numbered on the part and on the rule, the scale lists only the bands present, and the tray is on Playback at the instrument’s height.

![Board 1. The Simulate workspace in the design system's frame, opened at the end of the program, with the outcome strip, numbered findings and Playback in the tray.](boards/s1-result.png)

**Board 2: Playback in the tray.** Six states of the instrument: playing part-way through; stopped at a problem; another tab open, with the playback line in the tab row; the tray closed; G-code beside Playback, which is later work (SIM-12); and the narrow form for a 1366 × 768 window.

![Board 2. The Playback tray tab in six states, with a note beside each.](boards/s2-tray.png)

**Board 3: the inspector.** Four columns: on entry, with the figures of the end of the program; measured at point A; “What is shown” open, with its preference line; and “Accuracy of the simulation” open, with its project line. The “Not checked” wording is an example only (decision 4).

![Board 3. The Simulation inspector in four states: on entry, measured at point A, What is shown, and Accuracy of the simulation.](boards/s3-inspector.png)

**Board 4: stopped at a problem.** Playback has stopped on the first move of a rapid in material. Marker 3 is on the part, in the Results row and in the card. The probe offers “Show in Operations”, the tab row keeps the playback line while Results is open, and the bottom bar offers the way back to the move the user came from. The values are illustrative: the baluster example has no rapids in material.

![Board 4. Playback stopped at finding 3, a rapid in material, with the Results tab open and the probe on the part.](boards/s4-problem.png)

**Board 5: stale after an edit.** The stepover of 2 Finish has changed. The last result stays, dimmed. The banner in the view carries the reason and “Run simulation again”; the outcome strip gives the reason with no button (decision 0238); the old figures sit under “Results of the out-of-date simulation:”; and the bottom bar’s filled button is now “Run simulation”. A run with an operation turned off or removed is a different case and stays under decision 0172 until you decide otherwise (decision 8).

![Board 5. The Simulate workspace after an edit: the last result dimmed, the out-of-date banner in the view, and Run simulation as the filled button.](boards/s5-stale.png)

## Flow 1: the user’s loop

![Flow 1. A problem leads to its place, to its operation, and back to the result.](flows/flow-1-users-loop.png)

Today the loop breaks at two steps. There is no “Show in view” for most figures, so the user searches the part by eye. “Run again” returns to move 1 at 1× with the colours off. The proposal makes both steps one action each, and brings the user back to the outcome strip they left. This is the design system’s flow “a problem from notice to fix”, applied to Simulate.

## Flow 2: the states of the step

![Flow 2. Each state names its next action; only an up-to-date simulation can be exported.](flows/flow-2-states.png)

Each state has one of the design system’s seven status marks, drawn the same way on the workspace bar, in the project panel, on the outcome strip and in the bottom bar. While the result is stale, the action is offered in two places only: the banner in the view and the filled button in the bottom bar. Inside “Up to date”, Play, pause, step, seek and “Measure here” move between the four positions, and “Measured at” in the card says which one the figures describe. I did not trigger a failed simulation in the review, so the Failed state is drawn from requirement UI-11, not from the build.

## Flow 3: what happens on “Show in view”

![Flow 3. One click on a finding moves the rule, the view and the probe together.](flows/flow-3-show-in-view.png)

Steps 2 to 4 happen together, from one click or key press. The same sequence runs whether the user starts from a finding in the card, a row in the Results tab, a mark on the rule or the “Next problem” key. The design system’s “Show in view” turns the view to a marker. In Simulate it also moves playback, so the bottom bar offers “Back to move N”. Step 5 is optional and is the hand-off to Operations. In phase A1 the sequence works for rapids in material and for rows that name a move; the worst-place findings join it in phase B.

## User stories

There are 27 stories in seven groups. Each has acceptance criteria that can be tested, the requirement or decision it traces to, its evidence, and its phase (A1, A2, B or C, explained under Phasing). The users are the design system’s two personas. Sam is new to CNC and wants a first part without breaking a tool. Priya is a competent machinist who works fast and by keyboard. Each story is written for the one who feels it most, and serves both.

### Result first

**US-01 · Open on the result.** As Sam, I want Simulate to open on the finished cut part and its outcome, so that I learn how the part came out before I replay anything.

- Entering Simulate with an up-to-date run puts the datum mark at the end of the program and shows the cut part there. Returning to a run I have already looked at keeps the place I left, as today.
- The outcome strip is directly under the inspector’s name. It shows the largest overcut, the most material left, the share within tolerance and the rapids in material, with one status mark.
- Play pressed at the end starts from the first move.

Traces to SIM-04, SIM-05 and specification section 2, principle 3. Evidence: F1, F2, F7; survey question 1 (medium-low). Phase A1 for the opening position; A2 for the strip.

**US-02 · Say what was not checked.** As Sam, I want the screen to say what the run did not cover, so that I do not take it as a check of things it never looked at.

- A “Not checked” note sits at the foot of the inspector and stays in sight while a card is open. Its list is written from what this run did.
- With Stock set to Skipped, the outcome strip says so and shows no comparison figures.
- No wording says safe, verified, checked or ready (NFR-12). The state reads “Up to date”.

Traces to NFR-12, SIM-07 and decision 0168. Evidence: survey finding 10 and question 12 (low); the 1366 × 768 check. Phase A2; in A1 the same list is a line in today’s inspector. The wording needs your approval (decision 4).

**US-03 · Numbers name their point.** As Priya, I want every block of figures to say which point of the program it describes, so that the picture and the numbers never disagree without telling me.

- “Measured at” in the card shows End of program, Point A or Point B. The scale’s title in the view names the same point.
- When the view is at a move that has no measurement, one line in the card says “The view is at move N. These figures are for the end of the program.” and offers “Measure here” and “Show the end of the program”.
- In the Results tab, the rows of the operation at the datum mark are marked.

Traces to SIM-05, SIM-14 and decisions 0740 and 0747. Evidence: F1. Phase A1 for the notice; phase B for worst values per operation.

**US-04 · Give the view the height, and keep playback in sight.** As Sam on a 1366 × 768 laptop, I want the 3D view to have most of the window’s height without losing track of playback, so that I can see the part I am checking.

- On Playback the tray is as tall as the transport and the rule need, and nothing in it scrolls. An error is shown in the status slot, not below a fold.
- With another tray tab open, or the tray closed, the tab row shows play or pause, the move, the time and a thin bar with the marks.
- At 1920 × 1080 the view is at least 800 pixels high with Playback open. At 1366 × 768 it is at least 480.
- The tray’s open tab and height on Simulate are kept per user.

Traces to UI-15 and UI-16. Evidence: F5, the 1366 × 768 capture and the check board. Phase A2. It needs the two tray changes asked of the design system.

### Playback and the rule

**US-05 · A transport that means what it shows.** As Priya, I want start, end and operation jumps as separate buttons, so that the outer buttons do what they do in every other player.

- Seven buttons in this order: start, previous operation, one move back, play or pause, one move on, next operation, end.
- All seven are plain buttons of one size. Play is not filled, because the screen’s one filled button is in the bottom bar. Disabled buttons keep their places.
- Home and End go to the start and the end. Each tooltip names its key.

Traces to SIM-04, UI-14 and NFR-15. Evidence: F2, F17; survey \[F7\] \[F8\]. Phase A1.

**US-06 · A speed that suits the program and stays.** As Sam, I want playback to start at a useful speed and remember my choice, so that pressing Play on a long program visibly does something.

- Speed is a list: real time, 10×, 100×, 1000×, 10 000×, whole program in 60 s, whole program in 10 s. Keys make it slower and faster.
- The first-run default is whole program in 60 s. The choice is a preference, kept on this computer.
- The cut part after stepping back to a move is the same as after playing forward to it.

Traces to SIM-04 and UI-15. Evidence: F12; survey \[F5\] \[F9\]. Phase A1.

**US-07 · One rule I can read.** As Priya, I want one timeline whose parts are named, so that I can read it without hovering.

- Operations are segments on the rule, each with its number, name and tool, sized by programmed time. The ticks beneath are in minutes. Hovering anywhere gives the time, move and operation.
- A dashed line marks each tool change. Hovering or focusing it gives the programmed time until it.
- The playback window is a bracket with two handles on the rule, behaving as decision 0169 describes.
- Cut-part progress is the tint of the segments. Its text (“Cut part 4 s behind”) is in the status slot.

Traces to SIM-04 and decisions 0169 and 0322. Evidence: F6; survey question 2 (low on the unit). Phase A2. The unit is decision 5.

**US-08 · Marks I can jump to.** As Priya, I want findings and measured points marked on the rule, so that I can see where things happen and go there with one click.

- The rule has a marks row. Findings carry their numbers, and points A and B carry their letters. Each mark’s target is at least 24 pixels.
- Clicking a mark does “Show in view”. Hovering or focusing it names it.
- Marks can be reached and used with the keyboard.

Traces to SIM-04, SIM-11, UI-14, NFR-15 and decision 0747; COL-07 later. Evidence: F4, F6; survey \[F14\] \[M3\]. Phase A2 for rapids in material and points; phase B for overcut and material left.

**US-09 · Stop at problems.** As Sam, I want playback to stop exactly at each problem and carry on to the next when I press Play, so that I cannot play past one.

- “Stop at problems” is on by default. Playback stops on the first move of a problem at every speed, including whole program in 10 s.
- Space plays on and stops at the next. “Next problem” and “Previous problem” have keys.
- When stopped, the status slot and the bottom bar name the problem by its number, for example “Stopped at 3 · rapid in material · 1 of 2”.

Traces to SIM-04 and SIM-11; COL-07 later. Evidence: F4; survey finding 2 and \[PT1\] (high). Phase A1 for rapids in material; phase B for overcut.

**US-10 · See the path without hiding the part.** As Sam, I want to choose how much of the toolpath is drawn, so that the path explains the cut instead of covering it.

- “What is shown” has Toolpaths as a list: Off, Tail, Up to here, This operation, All.
- Tail is the first-run default: recent moves are solid and older moves fade. Rapids stay distinct from cutting moves, and the view legend names the mode.
- The choice is a preference. The per-operation eye buttons and the playback window still apply.

Traces to SIM-01 and decisions 0169 and 0693. Evidence: F13; survey question 5 (low to medium). Phase A1 for the modes, in today’s dock; A2 for their place.

### From a number to its place

**US-11 · Show the worst place.** As Priya, I want “Largest overcut” and “Most material left” to take me to where they are, so that I do not hunt for a colour on a turning part.

- Each is a numbered finding with “Show in view”. It turns the part so the place faces the camera, pulses its marker once and opens the probe there.
- When the move that left the place is known, playback goes to it. Otherwise it goes to the end of the program. The bottom bar offers “Back to move N”.
- A figure that has no place is plain text and does not look like a link.

Traces to SIM-11 (P2). Evidence: F4; the survey found no product that does this. Phase B.

**US-12 · Results rows that navigate.** As Priya, I want each row in the Results tab that names a move to take me there, so that I do not copy move numbers by hand.

- A row that names a move or a range of moves has “Show in view”, which goes to its first move.
- Rows are set out in columns: number, mark, finding, where.
- Selecting a row highlights the same number in the view and on the rule.

Traces to UI-12, SIM-04 and decision 0519. Evidence: F4. Phase A1 for the link; A2 for the numbers and columns.

**US-13 · A probe that says where and what.** As Priya, I want the value under the pointer to come with its position and the operation and move that left it, so that I know what to change.

- The probe shows the value, the tolerance, the position, and the operation and move.
- A probe opened from a finding carries the finding’s number and offers “Show in Operations”.
- The probe can be moved and held with the keyboard.

Traces to SIM-11 (P2) and UI-14. Evidence: F4; survey \[F22\]. Phase B.

**US-14 · One readout.** As Priya, I want each value shown once, so that I never see two numbers for the same thing.

- The move number appears once, in the Move field. It follows playback, and typing a number and pressing Enter goes to that move.
- Beside it: the time (“of … programmed”) and one status slot. X, Y, Z and A, the feed, the spindle speed and the tool are in the view’s readout only.
- Counts use thousands separators everywhere.

Traces to SIM-02 and SIM-04. Evidence: F9, F18, F20; survey \[F15\] \[F16\]. Phase A1.

### Material left and overcut

**US-15 · One card for the comparison.** As Sam, I want everything about the comparison in one place, so that I do not work across three panels.

- The card “Material left and overcut” holds, in order: “Measured at” (End of program, Point A, Point B) with “Measure here”; the findings; the distribution. At the All level it adds Colour by, the tolerance and the range shown.
- Closed, the card gives its answer on one line.
- The scale box in the view has a title that names the point measured, and lists only the bands on the part.

Traces to SIM-05, SIM-15 and decisions 0216, 0740 and 0747. Evidence: F3, F16; survey question 4. Phase A2.

**US-16 · A distribution I can read.** As Priya, I want the distribution drawn as bars, so that I can see the shape of the result at a glance.

- Each band is a row: its swatch with its pattern, its name, a bar and its share.
- Ticking a band filters the view (SIM-15). Worst values and counts stay those of the whole part.

Traces to SIM-15. Evidence: F14. Phase A2. The open item on bands against a continuous scale (OI-194) is not affected.

**US-17 · A short first reading.** As Sam, I want the first reading to hold only what applies to my part, so that I can read it without learning the vocabulary.

- At the Basic level the card lists the bands that have a share, under the names already decided. Colour by, the tolerance and the range shown are at the All level.
- A band with no share is not listed in the card or in the scale. “Unreachable (enclosed)” and “Not measured” appear when they have a share.
- Each band has a pattern as well as a colour.

Traces to SIM-05, NFR-15 and decisions 0216 and 0513. Evidence: F3, F7; survey question 4 (low on layout). Phase A2.

**US-18 · Different faults look different.** As Sam, I want overcut and rapids in material to be told apart everywhere, so that I never read one as the other.

- Overcut is a band on the surface and the word “Overcut”. A rapid in material is a numbered finding with the warning mark and the words “Rapid in material”. The same pair is used in the card, on the rule, in the Results tab and in the view.
- Hovering or focusing a finding in one of those places highlights its number in the others.
- A collision, when that check exists, is a numbered finding with the error mark.

Traces to SIM-05 and NFR-15; COL-07 later. Evidence: F3; survey finding 1 (high). Phase A1 for the words; A2 for the numbers.

### Editing and running again

**US-19 · One stale message.** As Sam, I want every place to say the same thing when the simulation is stale, so that I know what to do next.

- The banner in the view says “Simulation out of date” with the reason, and offers “Run simulation again”. The outcome strip gives the same reason. The bottom bar’s filled button is “Run simulation”. No other place offers the action or uses other words.
- After an edit the last result stays in the view, dimmed, with its figures under “Results of the out-of-date simulation:”.
- Nothing suggests generating toolpaths while the banner asks for a simulation. The bottom bar’s “Next:” line says what the one action will do first.

Traces to decisions 0192, 0238 and 0282. Evidence: F8. Phase A1. The view after an operation is turned off is decision 8.

**US-20 · Keep my place.** As Priya, I want to come back to where I was after running again or undoing, so that a small change does not cost me my set-up.

- After a new run, playback is at the same move, or at the end if the program is now shorter. The speed, what is shown and the open card are unchanged.
- After an undo that restores the same run, points A and B are restored too. After a new run they are dropped, and one line says so.
- Undo never moves me to another workspace. The bottom bar says what was undone.

Traces to UI-15. Evidence: F8; survey \[F2\]. Phase A1.

**US-21 · From a problem to its operation.** As Sam, I want to go from a problem to the operation that caused it, so that the loop from finding to fixing is one click.

- Each finding offers “Show in Operations” in its probe and in its row’s menu. It opens Operations with that operation selected.
- Returning to Simulate restores the place (decision 0238).

Traces to UI-10 and decision 0238. Evidence: review section 4.5. Phase A1. What a plain click on an operation row does is decision 10.

**US-22 · One message per wait.** As Sam, I want each wait reported in one place, so that I am not reading four progress messages.

- Work on the picture is reported in the view’s lozenge. A simulation run is reported in the bottom bar and in Jobs. The cut part catching up is shown on the rule and in the status slot. No other place repeats it.
- The lozenge is exposed to screen readers (OI-2110).

Traces to UI-09, UI-14 and decisions 0322 and 0740. Evidence: F15. Phase A1.

### Settings and search

**US-23 · Know which controls change the project.** As Sam, I want project settings kept apart from view choices, so that I know what is safe to play with.

- “Accuracy of the simulation” holds Cell size and Stock (Simulated or Skipped). Its foot says “Saved in the project. A change here makes the simulation stale and can be undone.”
- “What is shown” holds the cut part, the toolpaths, the tool and what the view follows. Its foot says “Kept on this computer, not in the project.”
- Closed, each gives its values on one line, for example “Cells 0.100 mm · stock simulated”.

Traces to SIM-07 and decision 0168. Evidence: F10; survey finding 3 and \[V5\]. Phase A2. This reverses your choice on issue 305 (decision 7).

**US-27 · Find it by the name I know.** As Priya, I want search to accept the names other programs use, so that I find a setting without learning our words first.

- Typing “gouge” finds Overcut. “Rest material” and “stock to leave” find Material left. “Backplot” and “verify” find Simulate.
- The search box in the inspector filters the settings of its cards.
- Choosing a result opens its card and marks the setting.

Traces to UI-17. Evidence: survey finding 1 (two words for one fault); the design system’s walk-through of finding a setting known by another name. Phase A2, with the design system’s search.

### Reserved places

**US-24 · G-code beside playback.** As Priya, I want the posted G-code to follow playback, so that I can connect what I see to the line that will run.

- G-code is a tray tab beside Playback. The current line is highlighted and follows the datum mark, and the tab row still shows the playback line.
- Clicking a line moves playback. Clicking a move in the view selects its line.
- The tab uses the post the export will use.

Traces to SIM-12 (P2). Evidence: survey question 6 (medium to high). Phase B, and I suggest it is built first in that phase. Its place is decision 12.

**US-25 · Collisions, when they are checked.** As Sam, I want collisions listed, marked and stopped at in the same way as other problems, so that a new check needs no new screen.

- A collision is a numbered finding with the error mark: in the Results tab, on the rule, in the view and at “Stop at problems”.
- The “Not checked” note shortens as each check is added.

Traces to COL-01, COL-02 and COL-07 (P2, secondary). Evidence: survey finding 9. Phase C.

**US-26 · One time, labelled.** As Sam, I want one time that says what it is, so that I do not plan around a number that leaves things out.

- Until an estimate exists, the only time shown is labelled “programmed”, and its tooltip says what it leaves out.
- When an estimate exists (SIM-08), it is shown in one place, from one model, with what it assumes.

Traces to SIM-08 (P2). Evidence: F20; survey finding 4 (high). Phase A1 for the label; phase C for the estimate.

## What changes against the specification and the decisions

No new requirement is needed for phases A1, A2 and B. The table lists every place where the proposal differs from the UI specification or from an accepted decision, and says whether the change comes from this review or from the design system. I have edited neither document.

| Change | Touches | Comes from | Kind of change |
| --- | --- | --- | --- |
| The frame: three bars, wider side panels, the tray | Specification sections 3 and 5 | The design system | For its own decision record, not this proposal |
| Playback as the tray’s first tab, at the instrument’s height, with one line of state in the tab row | Specification sections 3 and 11.5 | The tab is the design system’s. The height and the line are this review’s | Specification edit. Needs two tray changes in the design system |
| Open at the end of the program | Specification 11.5 | This review | New behaviour. I found no rule that fixes the starting point |
| The rule sized by programmed time | Specification 11.5 (“sized by moves”) | This review. The design system’s board also draws time | Specification edit (decision 5) |
| Seven transport buttons; Home and End; keys for speed and for next and previous problem | Specification 11.5 and the keyboard table in section 16 | This review | Specification edit. New keys must not clash with the table |
| Speed as a list, a new default, kept per user | Specification 11.5 and section 13 | This review | Specification edit |
| Toolpath display modes | Decisions 0169 and 0693 | This review | Adds to both; reverses neither |
| The playback window as a bracket on the rule | Decision 0169 (a strip under the timeline) | This review | Placement amended; behaviour kept |
| Cut-part progress as the tint of the segments | Decision 0322 item 8 (a thin bar under the position bar) | This review | Placement amended; states and texts kept |
| Points A and B in the card; the button named “Measure here” | Decision 0747 (a row under “Go to move”) | This review | Placement and one name amended; behaviour and the \[ and \] keys kept |
| “Skip stock simulation” becomes Stock in “Accuracy of the simulation” | Decision 0168; your choice on issue 305 | Both | Reverses the issue 305 choice (decision 7) |
| “The view follows: The machine, or The part” in place of “Turn part with A” | Specification 11.5; the caption of decision 0511 | This review | A name; behaviour kept |
| G-code as a tray tab | Specification 11.5 (a G-code panel 300 wide) | The place is the design system’s; the requirement is SIM-12 | Specification edit (decision 12) |
| Numbered findings and “Show in view” on Results rows | Decision 0519 | Both | Adds; within the decision |
| The last result stays, dimmed, after an edit | Decision 0192 as amended by 0238 | Both | Within the decisions |
| The stale action in the view banner and the bottom bar only | Decisions 0192, 0238 and 0282 | The design system’s outcome strip would add the action | Kept as decided on the boards (decision 9) |
| The view after an operation is turned off or removed | Decision 0172 item 3 | The design system’s stale rule would reverse it | Kept as decided on the boards (decision 8) |
| A plain click on an operation row in Simulate | Decision 0238 item 5 | The design system’s selection rule would reverse it | Kept as decided on the boards (decision 10) |
| The stale action reads “Run simulation”, and the “Next:” line says what it does first | Specification section 5, rule 3 (“Generate and simulate op N”) | The design system’s “one primary action”, drawn here | Specification edit if agreed (decision 11) |

Unchanged: only the final cut part is coloured, and the waiting lozenge (decision 0740); the band colours and names (decisions 0216 and 0513); the two fixed bottom-bar actions, one of them filled (decision 0282); the view cube’s caption (decision 0511); and the open item on bands against a continuous scale (OI-194).

### Considered and not proposed

- **Simulating again automatically after every edit.** The survey leans towards background updates, but it also found that eager recomputation gets switched off. The design system says the same: an edit never starts work by itself. The explicit “Run simulation” action and the block on export are kept.
- **A fixed playback strip outside the tray.** This was my earlier proposal. The design system’s frame has one place for a workspace’s instrument, and a strip would be a region only Simulate has. The tray at the instrument’s height gives the view the same room.
- **A G-code tab in the inspector.** Also my earlier proposal. It would hide the outcome and the cards while the user reads G-code. A tray tab keeps both in sight.
- **A button in the outcome strip to run again.** The design system’s strip carries the action that fixes it. Decision 0238 allows no second rerun button in the inspector, so the boards leave it out.
- **A separate simulation window.** The survey weakly favours one workspace, and the current design already has it.
- **An unwrapped or developed view.** The survey found no demand, and wrapped pictures confuse users of two other products.
- **Machine simulation.** It is COL-03 and COL-04, both secondary. The layout does not depend on it.

## Phasing

The work splits into four phases by what each depends on. I have not estimated effort.

| Phase | What it contains | Depends on | Stories |
| --- | --- | --- | --- |
| A1. Behaviour, in today’s frame | Open at the end; seven transport buttons with Home and End; the speed list, its default and its memory; stop at rapids in material; “Show in view” on Results rows; one stale wording in fewer places; kept place; one readout; toolpath modes; the new names; “programmed” on the time | Your decisions 1 to 4. No engine work that I know of. It does not wait for the design system | US-05, US-06, US-09, US-10, US-14, US-19 to US-22; the first parts of US-01, US-03, US-12, US-18 and US-26 |
| A2. Layout, in the design system’s frame | Playback in the tray on the rule; the tab row’s playback line; the inspector with its outcome strip, four cards and note; numbered markers; the scale box; the Results columns; search by other names | The design system’s frame and components (its phases 3 and 4) and the nine changes asked of it. Your decisions 5 to 12 | US-02, US-04, US-07, US-08, US-15 to US-17, US-23, US-27; the rest of US-01, US-12 and US-18 |
| B. The written P2 requirements | G-code beside playback (SIM-12); show the worst place, and a probe with operation and move (SIM-11); worst values per operation and at the cursor (SIM-14); overcut and material-left findings on the rule | The engine recording which move left each place. Whether the comparison already keeps the position of its worst sample is not something I checked | US-11, US-13, US-24; the later parts of US-03, US-08 and US-09 |
| C. Checks and estimates | Collisions as numbered findings (COL-01, COL-02, COL-07); a machining time estimate (SIM-08); simulating the posted file (SIM-09) | Tool assemblies (TL-08) and the priorities in decision 13 | US-25, US-26 |

Phase A is split so that the layout is built once. The earlier proposal built a new layout in today’s frame. With the design system on the table, that layout would be built and then rebuilt. A1 holds only what survives a change of frame, and it fixes finding F2 and parts of F1, F4 and F8 straight away. A2 fixes F5 and the rest, and should not start before the design system’s frame is decided. If the design system is not accepted, A2 falls back to the earlier layout, with the strip under the view.

## Decisions for the project owner

Fourteen decisions, with my recommendation for each. Decisions 1 to 4 are needed before phase A1. Decisions 5 to 12 are needed before phase A2, and decisions 8 to 11 belong as much to the design system as to this proposal. Agreeing the layout also means agreeing the placement changes to decisions 0169, 0322 and 0747 in the table above.

**Before phase A1**

1. **Open at the end of the program?** Recommended: yes. The evidence is medium-low. The cost is one click for a user who wants to watch from the start, since Play at the end restarts.
2. **The names.** Recommended: as in the table under Design principles, with “problem” as the word that covers overcut, rapids in material and, later, collisions in “Stop at problems”. Two points sit inside this. The first is “Up to date” in place of the design system’s “Matches the project”. The second is the pair “stale” and “out of date” for one state: I recommend keeping “Simulation out of date” in the banner, as decision 0238 fixed it, and asking the design system to settle the pair.
3. **First-run defaults.** Recommended: speed at whole program in 60 s; Toolpaths at Tail; “Material left and overcut” on (it is off today); the tray open on Playback.
4. **The content of the “Not checked” note (NFR-12).** The design system fixes the title. The board shows an example of the list. The real list must be written from what the engine does, and I have not done that. In phase A1 the same sentence would go into today’s inspector.

**Before phase A2**

5. **The rule’s unit.** Recommended: programmed time, with the move number always in the Move field and on hover. The specification says moves. The design system’s board draws time. The survey does not settle it. If you want a switch to moves, it can sit at the All level of “What is shown”; I have not drawn it.
6. **Playback’s place and the tray’s height.** Recommended: the tray’s first tab, opening to the instrument’s height, with one line of state in the tab row. This needs the design system to accept both tray changes. With its tray as written, at 260 whatever the tab, the view is no taller than today while Playback is open.
7. **Move “Skip stock simulation” into “Accuracy of the simulation”, as Stock?** Recommended: yes. This reverses your choice on issue 305.
8. **The view after an operation is turned off or removed.** Decision 0172 item 3 empties it. The design system’s rule keeps every stale result on screen, dimmed, and its open questions do not mention the conflict.
   - (a) Keep decision 0172. The emptied view carries the same banner and action.
   - (b) Follow the design system: the last result stays, dimmed, with export blocked, as Board 5 shows for an edit.

   Recommended: decide it once, in the design system’s record, because it is a rule for every workspace. I recommended (a) before. I now lean to (b): the dimmed treatment on Board 5 is hard to mistake for a current result, and one stale behaviour is easier to learn than two. Against (b), the dimmed part still shows the removed operation’s cuts, which is what decision 0172 set out to prevent. The boards keep (a) until you decide.
9. **Where the stale action sits.** Decision 0238 puts it in the view banner and allows no rerun button in Playback or the inspector. The design system’s outcome strip carries “the one action that fixes it”. Recommended: keep decision 0238 in Simulate. The strip gives the reason, and the action is in the banner and the bottom bar. The design system would then say that the strip omits its action where the bottom bar already carries it.
10. **A plain click on an operation row in Simulate.** Decision 0238 item 5 opens Operations. The design system says selecting an item never changes workspace, and offers “Show in Operations” in the row’s menu. This is your call, and one for the design system’s record. If selection stays in Simulate it has a use: it can mark that operation’s segment on the rule and its rows in the Results tab. US-21 works under either answer, and the boards depend on neither.
11. **The stale action’s label.** Specification section 5, rule 3 names the button “Generate and simulate op N” when an operation is not generated either. Board 5 keeps “Run simulation” and lets the “Next:” line say “1 operation is stale and is generated first”. Recommended: the fixed label, because a button whose name changes is harder to find.
12. **G-code’s place (SIM-12).** There are three candidates: a tray tab beside Playback, which is the design system’s reserved place and what Board 2 shows; a panel 300 wide, which is specification 11.5; and an inspector tab, which was my earlier proposal. Recommended: the tray tab. Its cost is that the transport is not on screen while the G-code tab is open. The tab row’s playback line, with play or pause, stands in for it.

**At any time**

13. **Priorities.** Three questions the survey raises about requirements, none of which the design depends on:
    - Build SIM-12 first in phase B? The survey’s evidence for G-code beside playback is medium to high.
    - Holder and shank collision (COL-02) is the missing check hobby users ask for first. Does that change its place in the plan?
    - Should a requirement be added for saving a picture of the result? There is none today, so I have not designed it.
14. **The form of this proposal, and its home.** Recommended: phase A1 becomes a small proposed decision record of its own on a `docs/decision-…` branch, with the edit to specification 11.5. Phase A2 is folded into the design system’s decision record as the revision of its Simulate section, which answers its own open question about when the Simulation review folds in. Until you say, it stays as this document. I have posted nothing to issue 1292.

## Limits and sources

### Limits

- **Nothing here has been tested with users.** The boards are drawings made with the design system’s wireframe kit. None of it is built in egui, so the sizes are those of the drawings.
- **The design system is itself a proposal.** This version assumes its frame and components. I read its specification and its README and looked at its Simulate board. I did not read its research files. It says itself that keyboard use needs proving in egui and that screen-reader support is open (issue 579).
- **Some values on the boards are illustrative.** The totals are the baluster example’s own. The split of time between the two operations, the positions of the findings, the clock time and every figure about a rapid in material are made up for the drawing; the example has no rapids in material.
- **The checks were partial.** Only the main board was drawn in Paper, at Compact and at 1366 × 768. The detail boards are in Iron at Comfortable. I did not measure contrast, and nothing is drawn at 200 % scale.
- **One fault found is not solved.** At 1366 × 768 the “Not checked” note falls below the fold when the first card is open. I ask for it to stay in sight but have not drawn how.
- **The review was narrow.** One reviewer and one small example project. I did not test a screen reader, the light theme of today’s build, a failed simulation, a project with several setups, or the tree’s click-through to Operations.
- **Several setups are not designed.** The boards show one setup’s program. How a second setup appears on the rule and in the outcome strip still has to be worked out.
- **The survey was uneven.** It reached no Reddit or YouTube content, read most sources as search extracts, is dominated by Fusion, and found little from Makera owners. Its confidence levels are carried through unchanged.
- **Two points of feasibility were not checked in the code.** Whether the comparison keeps the position of its worst sample (US-11), and whether Results lines carry their move numbers as data or only as text (US-12).

### Files in this folder

- The review of the current build: [review/simulate-ux-review.md](review/simulate-ux-review.md), with its screenshots in [review/shots/](review/shots/)
- The survey brief: [survey/survey-prompt.md](survey/survey-prompt.md)
- The survey report: [survey/survey-report.md](survey/survey-report.md)
- The boards as PNG files: [boards/](boards/)
- The boards’ HTML sources, on the design system’s wireframe kit: [boards/src/](boards/src/)
- The flow diagrams: [flows/](flows/)

The design system the boards are drawn in is in `design-reviews/ui-design-system/` on its own design branch, linked from issue #1292.

### Survey sources cited

The links are as the survey gave them. I did not open them. The survey’s own source list has the dates and types.

| Code | What it supports | Link |
| --- | --- | --- |
| F2 | Display settings re-applied on each entry | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture-forum/simulation-performance-fast-mode-unusably-wrong-and-standard/m-p/6553534/highlight/true) |
| F3 | Recomputation that slows editing gets switched off | [Autodesk forum](https://forums.autodesk.com/t5/fusion-support-forum/when-in-simulation-mode-screen-goes-black-on-left-and-is-really/td-p/11606082) |
| F5 | Playback too fast to follow; real time wanted | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture/which-toolpath-to-use/td-p/9641939) |
| F6 | A fast mode that drops checks | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture/stock-not-centered-with-latest-update/m-p/9761105) |
| F7 | “Stop on collision” ignored; go-to-end as the normal route | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture-forum/quot-stop-on-collision-quot-being-ignored-in-simulation/td-p/10326697) |
| F8 | Stops when jumping but not when playing | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture-forum/toolpath-simulation-collision-detection-issues/td-p/12455988) |
| F9 | Red means gouge on the stock and collision on the timeline | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture-forum/tool-collision-not-shown-in-simulation/td-p/10780110) |
| F10 | A gouge read as a missed collision | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture-forum/simulation-did-not-detect-collison-with-part-any-reasons/td-p/10795743) |
| F12 | A crash the simulation did not show | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture-forum/machine-crash-not-shown-in-machine-simulation/td-p/12238423) |
| F14 | Problems marked on the timeline; G-code following playback | [Autodesk blog](https://www.autodesk.com/products/fusion-360/blog/fusion-machine-simulation-collision-detection/) |
| F15 | Three machining times in three places | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture-forum/machining-time-estimates-are-junk/m-p/9830607) |
| F16 | Two position readouts that disagree | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture-forum/in-machine-simulation-behaviour-different-from-g-code/m-p/13817292) |
| F17 | 4th-axis depth wrong in posted code, fine in simulation | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture/4th-axis-z-depth-crash-simulation-not-depicting-it/m-p/8933397) |
| F18 | 4th-axis slot fine in simulation, wrong on the machine | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture/4th-axis-simultaneous/td-p/12731471) |
| F22 | Measuring in the simulation asked for | [Autodesk forum](https://forums.autodesk.com/t5/fusion-manufacture-forum/can-you-measure-in-simulation/m-p/10141364) |
| M3 | Ghost trail, tool-change flags, time to next change | [Carvera community docs](https://carvera-community.gitbook.io/docs/updates/firmware-controller-2.3.0-rc1) |
| V3 | The finished part shown first; save a preview image | [Vectric docs](https://docs.vectric.com/docs/V11.0/Aspire/ENU/Help/form/Preview%20Toolpaths) |
| V5 | Preview quality hidden in a menu | [Vectric forum](https://forum.vectric.com/viewtopic.php?p=238403) |
| CC2 | A preview that drops real cuts | [Carbide 3D forum](https://community.carbide3d.com/t/carbide-create-simulation-problem-with-paths-fading-out/8886) |
| FC5 | “A visual aid, not a safety check” | [FreeCAD issue](https://github.com/freecad/freecad/issues/29758) |
| PT1 | Play carries on to the next collision or gouge | [PTC Creo help](https://support.ptc.com/help/creo/creo_pma/usascii/manufacturing/nc/about_the_play_simulation_dialog_box.html) |
| NV1 | Click the path to see its G-code line | [Carbide 3D forum](https://community.carbide3d.com/t/cnc-simulation-software/33496) |
| UG1 | Selected rows highlighted in the view | [UGS wiki](https://www.github.com/winder/Universal-G-Code-Sender/wiki/Features) |
| CA2 | Stepping line by line called critical | [CAMotics group](https://groups.google.com/g/camotics-users/c/GYs3GpfI_MM) |
| LC1 | A request for path-to-line | [LinuxCNC forum](https://forum.linuxcnc.org/31-cad-cam/58017-gcode-review) |
| MM1 | Preview synced to the job line asked for | [V1 Engineering forum](https://forum.v1e.com/t/millmage-public-release-candidate/49817?page=5) |
| GS5 | A G-code stepper added to gSender | [Sienci](https://sienci.com/author/kevin-gn/) |
| SL1 | A simulation that did not refresh after an edit | [Snapmaker forum](https://forum.snapmaker.com/t/ask-me-about-rotary-module-here/16500?page=11) |
