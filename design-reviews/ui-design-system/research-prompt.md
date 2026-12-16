# Research prompt: what users like and dislike in CAD and CAM interfaces

Paste everything below the line into an agent that has open web access (forums, Reddit, YouTube transcripts, Discord previews, GitHub issues, vendor help sites, review sites).
It is self-contained. The agent needs no access to the OpenChuckCAM repository.

---

## Your task

You are a UX researcher. Find out what users of CAD and CAM software like and dislike about those programs' interfaces as a whole, and what good practice says about building a design system for a dense professional desktop tool. Your report will be used to check and correct a design system that is being written for an open-source CAM program. Evidence matters more than opinion: every claim needs a source a reader can open.

This is research only. Do not log in, post, vote or contact anyone. Do not quote from private groups.

## The product the research is for

OpenChuckCAM is a free, open-source (AGPL) desktop CAM program. It turns a 3D model (STL or STEP) into G-code for 4-axis rotary machining (X, Y, Z and a rotary A axis). The first machine it supports is the Makera Z1, a desktop CNC.

- It runs offline on Windows, macOS and Linux, with no account and no telemetry.
- It is written in Rust. The interface is drawn with egui (an immediate-mode toolkit) and the 3D view with wgpu. It is not a web page and has no native widgets.
- The window today: a menu bar; a bar of four workflow steps (Model, Setup, Operations, Simulate) with Post and export as an action; a project tree on the left; a 3D view in the centre; an inspector on the right; a dock below for messages, jobs and results; a footer with status and one primary action. Dark theme, a blue accent, IBM Plex Sans and Mono. The owner's verdict on the look is "AI generic": it resembles any generated dark dashboard.
- Generated G-code is always the user's to check before running it. Nothing in the interface may say or imply that a program is safe or verified.

Two users matter most:

1. **New to CNC.** Has a desktop machine and little or no CAM background. Does not know what a work offset or a stepover is. Wants a first part cut without damage.
2. **Competent machinist without paid software.** Knows machining, feeds and speeds, G-code, and probably one or two CAM programs. Uses free or hobby licences at home because professional seats cost too much. Wants speed, control and no hand-holding.

## What is already known (do not repeat it)

Two earlier reviews looked at about twenty CAM programs for two narrow topics: how they place stock, part and work zero in a setup, and how they create and edit machining operations (strategy choice, the settings form, feeds and speeds, calculation, templates). Their main results:

- Users praise a preview that matches the cut, a short path to a first cut, values that arrive filled in, and work reused through templates.
- Users complain most about failures with no usable explanation, heights and depths with no stated reference, feeds and speeds that are wrong or split across places, and settings that cannot be found.
- No professional CAM program has a curated first level of settings. 3D-printing slicers do (Simple, Advanced, Expert), with four known faults: a mode that hides commands and not only settings, a search that skips hidden settings, a second switch that overrides the first, and a toggle that is easy to miss.

Those reviews could not open Reddit, YouTube, Discord, Facebook groups, the Vectric, CamBam and DeskProto forums, Makera's own manual and community, or the Autodesk, Mastercam, SolidCAM and SOLIDWORKS CAM help sites. Beginner questions and Makera owners' own discussion are therefore missing. **Give those sources priority.**

This research is about the level above those reviews: the overall window layout, how users reach each workspace, general look and feel, and behaviour that crosses the whole program (undo, save, search, messages, navigation).

## Programs to cover

**New open-source CAD projects that have had a lot of attention in 2026. Study these two in depth:**

- **SolidCraft** (github.com/tangency-labs/solidcraft, solidcraft.io, docs.solidcraft.io). Parametric CAD in Rust on egui and wgpu, the same toolkit as OpenChuckCAM, so it shows what that toolkit can be made to look and feel like.
- **MitCad** (github.com/mitcad/Mitcad, mitcad.org). Parametric CAD; its 0.12.0 release introduced "a floating window layout without a solid bar".

For each: the anatomy of the window (what is where, sizes if they can be read from screenshots), how the user moves between workspaces, the toolbar model, how commands are found, the timeline or history, the inspector or dialog model, theme and typography, the icon style, onboarding, and settings. Then what users, reviewers and issue reporters say about the interface: praise, complaints, and requests, from GitHub issues and discussions, Discord previews, Hacker News, Reddit, YouTube reviews and blog posts. Note what each changed in its interface after feedback, and why. If either has written design guidelines or a theme or token file, summarise it.

**Other recent or well-regarded interfaces:** Plasticity, Shapr3D, Onshape, Dune 3D, Zoo Design Studio, the FreeCAD 1.0 and 1.1 interface work (including Ondsel's), Blender (the 2.8 redesign as a case study of overhauling a dense technical tool).

**Established CAD and CAM, for long-running feedback:** Fusion (Design and Manufacture workspaces, the 2019 interface change, the personal-licence limits), SOLIDWORKS and SOLIDWORKS CAM, Mastercam (the 2017 ribbon change), SolidCAM, hyperMILL, NX CAM, Rhino 8, FreeCAD's CAM workbench, Vectric (VCarve, Aspire, including rotary jobs), Carbide Create, MeshCAM, Estlcam, DeskProto (rotary), Kiri:Moto, MillMage, Makera CAM, Easel.

**Neighbours whose users overlap with ours:** the slicers (PrusaSlicer, OrcaSlicer, Bambu Studio, Cura), and machine control software (Carvera Controller and the community controller, gSender, CNCjs, UGS, Mach4, LinuxCNC's Axis, QtDragon and Probe Basic).

## Questions

Answer each from evidence. Where the two user groups differ, say so.

### A. Layout and workspace access

1. Which overall layouts do users praise or resent: ribbon, classic toolbars, a workflow tab bar, floating toolbars over the model, a context toolbar that changes with the selection, marking (radial) menus, a left tree with a right inspector, floating dialogs over the model?
2. How do programs let the user move between stages of work (design, setup, toolpaths, simulation, output)? What do users say when a toolbar or panel changes wholesale between workspaces? Do users lose their place?
3. Is a visible workflow order (numbered steps, a guided sequence) liked by beginners and tolerated by experts? What makes it feel like a cage?
4. Fixed panels, dockable panels or free-floating windows: what do users actually ask for? How often do users report losing a panel or breaking their layout, and what do they say about a "reset layout" command?
5. Modal dialogs against docked panels with a live preview: what is said about each?
6. Multi-monitor use, detachable 3D views, small laptop screens and high-DPI scaling: what breaks, and what do users praise?
7. How much of the screen does the model get, and do users notice? What is said about collapsible panels and full-screen view modes?

### B. Look and feel

8. What do users say about the visual design of these programs: dated, cluttered, clean, modern, toy-like, professional? Collect the words they use, with the program each is about.
9. Does a distinctive look matter to users of technical tools, or does familiarity ("it looks like Fusion") matter more? Find evidence either way.
10. Dark and light themes, and the 3D background: what do users choose and why? Is contrast of edges and toolpaths against the background a recurring topic?
11. Icons: icon-only, icon with label, or text? Complaints about icons that cannot be told apart, icon redesigns that drew backlash, and icon sets that are praised.
12. Density: do experienced users ask for more compact interfaces and beginners for fewer controls? Is a density or interface-scale setting praised?
13. What do designers and users in 2025 and 2026 name as the marks of a generic or "AI-generated" interface (colours, typefaces, shapes, layout habits, wording)? What do they name as the marks of a crafted professional tool? Prefer concrete, sourced observations to opinion pieces.
14. For programs that draw their own interface (egui, Dear ImGui, custom Qt styles, Blender's own toolkit): which complaints follow from that choice (text rendering, native menus on macOS, file dialogs, input methods, screen readers, text selection, system shortcuts)? What do SolidCraft's users say on these points?

### C. Behaviour that crosses the whole program

15. **Undo and redo.** What do users expect undo to cover (project edits, parameter changes, selection, camera moves, visibility)? What goes wrong in practice: undo that reverts the view, undo lost after a recalculation, undo that crosses documents, limits on depth? Which programs show a history list, and is it used?
16. **Save, auto-save, crashes and recovery.** How strongly do lost work and crashes feature in complaints? What is praised?
17. **Finding commands.** Command search or palettes (Fusion's S key, Blender's F3, Onshape, Rhino's command line, SOLIDWORKS search): who uses them, and do they help beginners? Are customisable shortcuts and importable shortcut sets asked for?
18. **3D navigation.** How much first-hour frustration comes from orbit, pan and zoom differing between programs? Are navigation presets named after other programs praised? What about trackpads and 3D mice?
19. **Messages and errors.** What do users say about error pop-ups, log consoles, status bars and problem lists? Is "take me to the cause" praised?
20. **Long calculations.** Progress, cancel, time estimates, working while a calculation runs, stale results.
21. **Number entry.** Units typed with a value, arithmetic in fields, scrubbing, a mouse wheel that changes a value by accident, fields that apply on every keystroke.
22. **Help and learning.** Tooltips with pictures or video, first-run tours, sample projects, in-app links to documentation, "what's this". What do beginners credit for getting started, and what do experts switch off?
23. **Interface changes between versions.** Backlash cases (Fusion 2019, Mastercam 2017, Blender 2.8, Figma UI3, FreeCAD) and what softened them: opt-in periods, a map from old to new, search that knows old names.
24. **Trust in free software.** What makes a hobby or home user trust a free CAM program enough to run its output on a machine, and what makes them leave in the first half hour?

### D. Design systems

25. Current good practice for a design system for a dense desktop tool: token layers (primitive, semantic, component), the W3C Design Tokens format, theming, density scales, component states, content and wording guidelines, accessibility (WCAG 2.2; note where APCA is used), governance and versioning, and how a system is kept honest against the built product.
26. Published systems and guidelines for professional or dense tools, and what each does well: Blender's interface guidelines, Autodesk Weave, Siemens iX, IBM Carbon, Adobe Spectrum, SAP Fiori (compact), Microsoft Fluent 2, JetBrains Int UI, Visual Studio Code's UX guidelines, GNOME and KDE guidelines, Rerun's `re_ui` (an egui design system fed from design tokens).
27. What to avoid: documented failures and anti-patterns (too many variants, tokens named by value, a system that drifts from the code, components with no states, inconsistent status colours, colour used alone for meaning, overuse of the accent).
28. Anything specific to design systems for immediate-mode toolkits, or for products with a 3D view where the interface and the scene share one colour space.

## Statements to test

For each, give a verdict (supported, contradicted, mixed, or no evidence), the strength of the evidence, and the two or three best sources.

- **H1.** A visible workflow order helps beginners and does not bother experts, provided every stage can be opened at any time.
- **H2.** When the whole toolbar changes between workspaces, users lose shared commands; keeping undo, save, view and search in fixed places is valued.
- **H3.** A tree on the left, the model in the centre and properties on the right is what users of CAD and CAM expect, and departing from it costs more than it gains.
- **H4.** Docked panels with a live preview are preferred to modal dialogs that cover the model.
- **H5.** Command search is used heavily by experienced users and also helps beginners, if it understands plain words and old names.
- **H6.** Differences in 3D navigation are a leading first-hour complaint, and presets named after other programs are praised.
- **H7.** Icon-only toolbars hurt beginners; icons with labels on the main commands are preferred, with a way to hide the labels.
- **H8.** A hobby user who has not seen a toolpath within about fifteen minutes of first opening a CAM program is likely to give up; sample projects and a guided first job are credited when they stay.
- **H9.** Experienced users want density and beginners want fewer controls; a setting that hides settings but never commands satisfies both better than separate "simple" and "expert" modes.
- **H10.** Interface overhauls draw backlash in proportion to how many things moved without a map from old to new.
- **H11.** Users expect undo to cover every edit to the project and nothing else (not the camera, not what is shown or hidden), and they value a visible history.
- **H12.** Lost work is among the most damaging experiences a CAD or CAM program can give; visible save state and recovery after a crash are praised.
- **H13.** Floating toolbars over the model are seen as modern and give the model more room, but cost discoverability and get in the way on small screens.
- **H14.** Fully dockable layouts cause more "I lost my panel" problems than they solve for most users; fixed regions that collapse and resize, with a reset, are enough.
- **H15.** A persistent "what to do next" hint helps beginners and irritates experts unless it can be dismissed for good.
- **H16.** A single list of problems, each with a link to its cause, is preferred to pop-ups and log consoles.
- **H17.** Users of technical tools prefer the interface colours to be quiet so that the colours of the model, toolpaths and status stand out.
- **H18.** Familiar structure matters more to users than familiar looks: a program may look distinctive if things are where users expect them.
- **H19.** Interfaces that are not native (custom-drawn) are accepted in CAD and CAM as long as text is sharp, shortcuts follow the platform and file dialogs are the system's own.
- **H20.** Hobby users trust a free CAM program more when it shows the simulated result and names what it has not checked, than when it reports success.

## How to work

- Prefer primary sources: forum threads, issue trackers, video transcripts and comments, app-store and review-site reviews, vendor release notes and user-voice boards. Use opinion articles only for questions 13 and 25 to 27.
- Give priority to 2023 to 2026. Use older material when it documents a redesign and its reception.
- For each finding record: the claim, the program, who said it (beginner, hobbyist, professional, reviewer, maintainer, if it can be told), the date, the URL, a short quotation (under 40 words), and a rough count of independent sources that say the same thing.
- Grade each finding: **A** many independent sources or a large thread with agreement; **B** several sources; **C** one or two sources, or a single vocal poster.
- Separate what users say they want from what they are observed to do, where a source lets you.
- Record screenshots by URL with a one-line description of the layout they show. Do not copy images.
- Say plainly which sources you could not open, and what is therefore missing. Do not fill a gap from general knowledge without marking it as unverified.
- Do not invent quotations, counts or URLs. If you are unsure a product or a feature exists, say so.

## What to return

One Markdown report, in this order:

1. **Summary.** The fifteen findings that should most change an interface design, each one sentence with its grade.
2. **Likes and dislikes.** Two ranked tables (praise, complaints) across all programs: theme, grade, programs, which user group, best sources.
3. **Per-program pages.** For SolidCraft and MitCad, a full page each as described above. For every other program, half a page: layout anatomy, how workspaces are reached, the three most praised and three most criticised things about its interface, and screenshot URLs.
4. **Pattern table.** One row per interface pattern (for example a workflow bar, command search, floating toolbars, marking menus, a history list, a density setting): who uses it, how users receive it, and whether it suits a program with our two users.
5. **Answers to questions 1 to 28**, in order, each with sources.
6. **Verdicts on H1 to H20**, as a table.
7. **Design-system guidance.** A list of things to do and a list of things to avoid, each sourced, with a note on which apply to an immediate-mode toolkit.
8. **Vocabulary.** Words beginners use for things (for example "zero", "home", "origin") against the trade's terms, with sources.
9. **Gaps.** Sources not reached, questions left open, and claims that rest on one source.
10. **Sources.** Every URL used, grouped by program, with the date read.

Then an appendix: the findings as a CSV block with the columns `id, question, hypothesis, claim, program, user_group, grade, date, url, quote`.

Aim for a report that is complete rather than short. Keep sentences plain. Use British English.
