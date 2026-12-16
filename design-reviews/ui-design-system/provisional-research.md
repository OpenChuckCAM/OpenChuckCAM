# Provisional research: CAD/CAM interfaces and design systems

Method: 27 web searches, no pages opened. Every finding below was read from search-result summaries, so wording is paraphrased and nothing is a verified quotation. Grades: A = several independent sources in the results, B = a couple, C = one source.

## Findings

**SolidCraft and MitCad**

- R1 (SolidCraft, C): Window parts are title bar, tabbed toolbar (MODEL, SURFACE, ASSEMBLE, INSERT, INSPECT, MANAGE, VIEW, SHEET METAL), a workspace switcher at the left, browser, viewport, axis view, navigation bar, bottom timeline and command search. https://docs.solidcraft.io/guide/ui-tour.html
- R2 (SolidCraft, C): The command palette opens on S, and every command has a stable ID in a published command reference. https://docs.solidcraft.io/reference/commands.html
- R3 (SolidCraft, B): Colours, type, dimensions, spacing and radii all come from `theme::Tokens`; every outer host must use a kit `Container` with a semantic `Surface`, and raw egui hosts and outer shadows are rejected. https://docs.solidcraft.io/dev/ui-kit.html https://github.com/tangency-labs/solidcraft/pull/13384
- R4 (SolidCraft, B): Theme and UI kit were split into reusable crates (`solidcraft-theme`, `solidcraft-ui-kit`), with a live component gallery that has a light/dark switch; other projects, including a CAM one, pin the kit. https://github.com/tangency-labs/solidcraft/issues/10641 https://github.com/tangency-labs/solidcraft/pull/16093 https://github.com/NeoTech/Camcraft/issues/655
- R5 (SolidCraft, C): One reviewed icon set is shared by toolbar, menus, palette, browser and timeline; the ribbon and application bar were redesigned from a written proposal. https://github.com/tangency-labs/solidcraft/pull/853 https://github.com/tangency-labs/solidcraft/pull/1439 https://github.com/tangency-labs/solidcraft/pull/2176
- R6 (SolidCraft, C): Users reported that dialog buttons gave no hover or press feedback; a theme-aware fix followed. https://github.com/tangency-labs/solidcraft/issues/8561 https://github.com/tangency-labs/solidcraft/pull/5331
- R7 (SolidCraft, C): Preferences grew crowded (about 20 controls on one page), prompting a proposal for 12 pages under four headings; the start page's seven equal-weight tiles were reported as unclear. https://github.com/tangency-labs/solidcraft/issues/9863 https://github.com/tangency-labs/solidcraft/issues/29757
- R8 (SolidCraft, B): Hacker News praise centres on low memory use, smoothness on old hardware, look and feel, and fast fixes; criticism is bugs, slowness for some, fragile fillets and doubts about long-term maintenance. https://news.ycombinator.com/item?id=50064840 https://news.ycombinator.com/item?id=50791703
- R9 (both, B): Comparisons rate SolidCraft's interface and viewport as the more pleasant and MitCad's fillets and shells as stronger; a MitCad user asked for a faster UI, citing SolidCraft's fluidity. https://modelrift.com/blog/solidcraft-vs-mitcad/ https://www.youtube.com/watch?v=k44faRgkiWs https://github.com/mitcad/Mitcad/issues/986
- R10 (MitCad, C): Tabbed toolbar, command panels with live preview and drag handles, Browser, Timeline, and a command search that opens on R showing the last 20 commands. https://github.com/mitcad/Mitcad/blob/main/README.md https://github.com/mitcad/Mitcad/releases
- R11 (MitCad, C): 0.12.0 made a Floating layout the default on Windows and Linux, switchable to Docked in Preferences; in Floating, the Timeline is a foldable card under the Browser card. https://github.com/mitcad/Mitcad/releases/tag/v0.12.0 https://github.com/mitcad/Mitcad/blob/main/docs/user-guide.md
- R12 (MitCad, C): 0.67.0 brought a new interface: one top bar holds menus, Undo, Redo and each design's tab, plus a Render workspace. https://github.com/mitcad/Mitcad/releases/tag/v0.67.0

**Established tools**

- R13 (Fusion, B): The 2019 tabbed toolbar drew complaints that tabs broke flow, did not look like tabs, added clicks and no longer matched tutorials. https://forums.autodesk.com/t5/fusion-360-design-validate/the-new-ui-why/td-p/8969869 https://forums.autodesk.com/t5/fusion-360-ideastation-archived/don-t-kill-the-original-toolbar/idi-p/8910579
- R14 (Fusion, B): Autodesk itself said new users found moving between environments confusing and many never noticed the workspace switcher. https://www.autodesk.com/products/fusion-360/blog/ui-modernization-update/ https://www.autodesk.com/products/fusion-360/blog/fusion-360-fresh-new-look/
- R15 (FreeCAD, A): The official manual says workbenches often confuse new users; Part versus Part Design naming is a recurring complaint; the wiki lists an ugly or confusing UI as a common newcomer concern. https://wiki.freecad.org/Manual:The_FreeCAD_Interface https://github.com/FreeCAD/FreeCAD/discussions/10205 https://wiki.freecad.org/FreeCAD_Managing_Expectations
- R16 (FreeCAD, B): 1.0 ships three themes (Classic, Dark, Light); 1.1 added preferences search, a transform overhaul and three-point lighting. https://wiki.freecad.org/Release_notes_1.1 https://freecad.github.io/Website/news/tutorial-themes-and-workbench-layout/
- R17 (Blender 2.8, B): Reception was split: reviewers and newcomers praised it, while veterans asked for the 2.79 layout back, called the dark theme busy and reported power-user regressions in the tool shelf. https://blenderartists.org/t/new-2-8-ui-is-annoying/1134439?page=24 https://devtalk.blender.org/t/will-we-be-able-to-use-a-ui-which-is-similar-to-2-79s-design/824
- R18 (Mastercam, B): The vendor called the 2017 ribbon response positive, but a 2020 reseller post says the change made users hesitant to upgrade; FeatureCAM's ribbon drew extra-clicks complaints. https://mcamnw.com/?p=10252 https://forums.autodesk.com/t5/featurecam-forum/featurecam-2018-released/m-p/7122603
- R19 (several, A): Navigation presets are expected: Fusion offers Fusion, SolidWorks, Inventor, Tinkercad, Alias and PowerMill (not Blender); Shapr3D adds Blender; FreeCAD has several mouse models; Rhino users ask for presets. https://www.autodesk.com/products/fusion-360/blog/quick-tip-pan-zoom-orbit-preferences/ https://support.shapr3d.com/hc/en-us/articles/7873881091356 https://wiki.freecad.org/Mouse_navigation/en https://discourse.mcneel.com/t/still-cant-mouse-button-swap-for-navigation/220165
- R20 (Fusion, C): The S-key shortcut box is customisable per workspace; praise found is vendor and instructor only. https://www.autodesk.com/products/fusion-360/blog/quick-tip-the-s-key/
- R21 (Shapr3D, Onshape, Plasticity, B): Shapr3D reviews praise its UI and responsiveness; Onshape reviewers find the versioning and context-editing mental model confusing; Plasticity is praised for fluid direct editing. https://www.g2.com/products/shapr3d/reviews https://www.capterra.com/p/164681/Onshape/reviews/ https://forum.onshape.com/discussion/20631/plasticity-1-0-released
- R22 (Vectric, Carbide Create, B): Opinion is split: Carbide Create is simple for basics but users outgrow it; several find VCarve easier and more capable. https://community.carbide3d.com/t/carbide-create-pro-vs-vcarve-pro/62494 https://community.carbide3d.com/t/vcarve-pro-versus-carbide-pro-ease-of-use-and-g-code/60051

**Undo and lost work**

- R23 (FreeCAD, B): Tracker reports cover undo skipping steps, undo not resetting the saved-state flag, and a crash on redo. https://tracker.freecad.org/view.php?id=3341 https://github.com/FreeCAD/FreeCAD/issues/6220 https://github.com/FreeCAD/FreeCAD/issues/19454
- R24 (Onshape, Inventor, others, C): Complaints that undo does not say what it will undo, that one undo reverted about 20 commands, and that saving clears undo history. https://forum.onshape.com/discussion/comment/41390 https://forums.autodesk.com/t5/inventor-forum/bulk-undo-bug/m-p/13065735 https://www.eng-tips.com/threads/why-cant-i-undo.405894
- R25 (Fusion, A): Autosave does not run while a command dialog is open (Autodesk's own article); many threads report missing or corrupt recovery files and hours lost. https://autodesk.com/support/technical/article/How-to-find-recovery-files-in-Fusion-360 https://forums.autodesk.com/t5/fusion-support-forum/no-auto-recover-file-after-crash/td-p/7266337 https://forums.autodesk.com/t5/fusion-support-forum/autosave-doesn-t-work/td-p/7331858
- R26 (FreeCAD, B): Recovery succeeds but drops work since the last autosave; users ask for a recovery point at every save. https://forum.freecad.org/t/recover-doesnt-get-the-last-save/96523 https://github.com/FreeCAD/FreeCAD/issues/31646

**Generic "AI" look**

- R27 (general, A, all secondary blogs): Named tells are Inter, purple-to-indigo gradients, centred hero, rows of rounded cards with large shadows, reflexive glass, untouched shadcn palettes, cards inside cards and emoji as icons. Fixes offered: a chosen typeface and palette, colour that carries meaning, varied layout. https://www.925studios.co/blog/ai-slop-design-tells https://strictthemes.com/guides/ai-slop-ui-tells/ https://lucadidomenico.studio/en/blog/ai-generated-ui-6-signs-ai-slop
- R28 (general, C): One audit tool also flags second-generation "tasteful" defaults (cream plus terracotta, mono chrome). https://github.com/funboy322/avoid-ai-design

**Design-system practice**

- R29 (DTCG, A): The Design Tokens Community Group published its first stable version, 2025.10, on 28 October 2025 (Format and Resolver modules); it is a Final Community Group Report, not on the W3C Standards Track. https://www.designtokens.org/tr/2025.10/ https://w3.org/community/design-tokens/2025/10/28/design-tokens-specification-reaches-first-stable-version/
- R30 (Rerun re_ui, B): A `DesignTokens` struct, once loaded from a JSON file, now has per-theme dark and light sets and a hot-reload option; many tokens are written into `egui::Style`. https://docs.rs/re_ui https://docs.rs/crate/re_ui/0.31.0/source/src/design_tokens.rs
- R31 (Blender HIG, B): Paradigms are non-overlapping, non-blocking and non-modal; modal dialogs are to be avoided and blocking work must be signposted and cancellable. The guidelines call themselves unfinished. https://developer.blender.org/docs/features/interface/human_interface_guidelines/ https://developer.blender.org/docs/features/interface/human_interface_guidelines/dialogs/
- R32 (general, C): Secondary sources describe three token tiers (primitive, semantic, component) and density as a multiplier on spacing tokens. https://uiux-atlas.pages.dev/lessons/design-systems/reference-design-systems https://kds.koder.dev/en-US/reference/themes-density.html

**egui**

- R33 (egui, B): AccessKit support covers native Windows and macOS but not the web build; a 2026 survey reports IME and screen reader working; default fonts lack CJK. https://github.com/emilk/egui/pull/2294 https://blog.wybxc.cc/blog/rust-gui-survey-2026/
- R34 (egui, B): egui has no native menu bar; projects add the muda crate for the macOS system menu, and muda events carry no modifier keys. https://github.com/patchbaylabs/egui-appmenu https://github.com/storytold/photocraft/pull/894

## SolidCraft interface

A Fusion-style window: title bar, a tabbed toolbar with a workspace switcher at its left, a browser tree, the viewport with an axis view and navigation bar, a History timeline strip along the bottom (plus an optional 2D timeline with one row per component) and an S-key command palette. Themes can be imported and are kept with preferences; colour-vision modes apply on top. The interface is built from a token-driven kit with a public gallery. No dedicated inspector panel was found. https://docs.solidcraft.io/guide/ui-tour.html https://docs.solidcraft.io/guide/timeline-2d.html https://docs.solidcraft.io/dev/ui-kit.html

## MitCad interface

A Qt application on Open CASCADE (per an auto-generated code summary) with a tabbed toolbar, command panels with live preview, Browser, Timeline, Projects, Chat and Comments panels. Layout is either Docked or Floating (cards over the viewport, default on Windows and Linux since 0.12.0). Warnings and refused actions can be shown beside the pointer. https://github.com/mitcad/Mitcad/blob/main/docs/user-guide.md https://gitdiagram.com/mitcad/mitcad

## Not found / uncertain

- What "BUILD with fewer clicks" changed, and any user reception of MitCad's floating layout.
- Any user critique of SolidCraft's toolbar, theme or icons specifically; its theme file format.
- Version numbers conflict across sources (SolidCraft 0.14.0 versus 0.66.0), and several SolidCraft guide sites are unofficial.
- Undo that includes camera moves, and undo cleared by recompute: no thread found.
- Fusion floating-dialog complaints, Blender F3 search reception, left-click-select reception.
- gSender: only its own description (clean, easy to learn); the search was swamped by an unrelated product.
- Plasticity's command palette and shortcuts; eMastercam threads in full.
- JetBrains Int UI, IBM Carbon density and public VS Code UX guidelines: no primary pages returned.
- egui: rfd, multi-viewport, text-rendering limits, AccessKit on Linux, and named examples of polished egui apps beyond Rerun.
