# What users like and dislike in CAD and CAM interfaces

Research report for OpenChuckCAM. Compiled 16 December 2026.

**How to read the citations.** Each bracketed code, such as [FG1], is a link to the source. Section 10 lists every source with its type and whether I opened the page. "so" means snippet only: I relied on the search extract and did not open the page. Grades follow the brief: **A** many independent sources or a large thread with agreement; **B** several sources; **C** one or two sources, or one vocal poster.

**Read this first.**

- This is one research session, not the full study the brief describes. I ran 43 web searches and opened 10 pages. Coverage is uneven and section 9 lists what is missing.
- **Reddit, YouTube and Discord: nothing again.** No search returned pages from them. Beginner voices and Makera owners' own discussion are still under-represented.
- Quotations are shorter than the brief allows: under 15 words, and no more than one per source. Everything else is paraphrase.
- I could not view images. Layout descriptions come from documentation text, issue text and diagnostic logs, not from screenshots.
- **A correction to the brief:** MitCad is not built on egui. Its README says C++17 with Qt 6 Widgets and Open CASCADE, with Rust for the model and solver [MT1]. SolidCraft is the egui and wgpu project [SC4].
- Both new CAD projects exist and are as described, but they move very fast. MitCad went from 0.12.0 on 18 October to 0.87.0 by 12 December 2026 [MT2] [MT15]. Anything said here about either may be out of date within weeks.

---

## 1. Summary

The fifteen findings that should most change an interface design.

1. **Floating panels look modern and slow down people who use the tool all day.** Figma shipped them in UI3, measured the slowdown, and went back to fixed, resizable panels [FG1] [FG2]. **A**
2. **Dockable layouts produce a steady stream of "my panel has gone" reports, and "reset layout" does not always bring it back.** Fusion, FreeCAD, BobCAD and Rhino 8 all show it [FU7] [FU8] [FR1] [BC1] [RH2]. **A**
3. **Lost work is the complaint users are angriest about.** In Fusion the recovery save is skipped while a command is active and does not exist for a file never saved [FU15] [FU16] [FU14]. **A**
4. **Familiar structure is the most praised thing about SolidCraft.** Commenters call it Fusion-like and say it needs little adjustment [SC2] [SC3]. **B**
5. **Navigation presets named after other programs are now expected.** Fusion, Plasticity, SolidCraft, MitCad and vcad all ship them, and vcad added them after reports that the mouse would not orbit [FU11] [PL3] [SC5] [MT3] [VC1]. **B**
6. **Icons that cannot be told apart draw long complaints; colour and labels are what users ask for.** Blender 2.8's monochrome icons are the documented case [BL3] [BL4] [BL5]. **A** for Blender, **B** across programs.
7. **A mouse wheel that changes a value while the user scrolls a panel is hated everywhere.** FreeCAD, SOLIDWORKS, Bambu Studio and Adobe products all have threads; Bambu removed it and was thanked [FR8] [SW2] [SW1] [SW3]. **A**
8. **Dialogs that open over the model are a long-running irritation in at least five CAD programs** [ON2] [DG1] [DG2] [DG3] [RH4]. **B**
9. **Redesigns land best with a long opt-in period, a way back, and a map from old to new.** JetBrains and Figma did this; Rhino 8 for Mac did not, and users asked for exactly that map [DS8] [FG4] [RH2]. **B**
10. **On macOS, a custom-drawn program is asked for the system menu bar and system settings location almost at once.** SolidCraft received the request the day after its Hackaday coverage and shipped it [SC7] [SC8]. **C** (one product, but clear).
11. **The costs of drawing your own interface with egui show up as fonts, file dialogs and shortcut capture, not as "it does not look native".** SolidCraft's tracker has all three [SC12] [SC13] [SC9] [SC15]. **B** within one product.
12. **Viewport navigation should stay out of undo.** Drafting-CAD users ask for this repeatedly; a minority want view changes recorded [UN1] [UN3] [UN4] [UN2]. **B**
13. **Command search is the normal way experienced users reach commands, and beginners are routinely pointed to it** [FU22] [FU19] [FU21] [MT3] [ZO1]. **B**
14. **A dark theme is strongly wanted, and so is contrast.** Fusion's dark-mode thread has 227 replies; in the same thread users with low vision ask for user-set colours and high contrast [FU18]. **A** for demand.
15. **The "AI generic" look has named tells, and for these two CAD projects an AI origin itself lowers trust.** Designers name Inter, indigo-to-purple gradients and uniform rounded cards [AI1] [AI2] [AI4]; Hackaday readers distrust a polished surface they think hides problems [SC3]. **B**

---

## 2. Likes and dislikes

### 2.1 Praise, ranked

| # | Theme | Grade | Programs | User group | Best sources |
|---|---|---|---|---|---|
| 1 | Looks and works like a program I already know | B | SolidCraft, MitCad, Fusion (after 2019), Onshape | Experienced | [SC2] [SC3] [FU3] [ON1] |
| 2 | Nothing lost: automatic saving, few crashes | B | Onshape | All | [ON1] |
| 3 | Gets a first cut quickly and hides the jargon | B | Easel, Carbide Create, Vectric | Beginners | [EA1] [OF1] [VE2] |
| 4 | Navigation presets from other programs | B | Fusion, Plasticity, SolidCraft, MitCad, vcad | Experienced | [FU11] [PL3] [VC1] |
| 5 | Command search and custom shortcuts | B | Fusion, SOLIDWORKS, Plasticity, Zoo, MitCad | Experienced; taught to beginners | [FU22] [PL6] [ZO1] |
| 6 | Clean, uncluttered look | B | Onshape, Plasticity, SolidCraft, gSender | All | [ON1] [PL1] [SC3] [GS3] |
| 7 | A way back to the old interface during a redesign | B | Figma, JetBrains, Blender | Experienced | [FG4] [DS8] [BL1] |
| 8 | A compact or density setting | B | JetBrains IDEs, SolidCraft tables | Experienced | [DS9] [SC6] |
| 9 | Labels under toolbar icons | C | MitCad | All | [MT5] |
| 10 | Plain language in a machine controller | C | gSender | Beginners | [GS1] [GS3] |

### 2.2 Complaints, ranked

| # | Theme | Grade | Programs | User group | Best sources |
|---|---|---|---|---|---|
| 1 | Lost work after a crash; recovery that was not there | A | Fusion, Makera CAM, SOLIDWORKS | All | [FU14] [FU17] [MK1] [SC3] |
| 2 | A panel vanished or the layout broke | A | Fusion, FreeCAD, BobCAD, Rhino 8, MitCad | All | [FU8] [FR1] [BC1] [MT8] |
| 3 | A redesign moved things with no map | A | Rhino 8 Mac, Fusion 2019, Blender 2.8, FeatureCAM 2018 | Experienced | [RH1] [RH2] [FU3] [FE1] |
| 4 | Floating panels waste space and get in the way | A | Figma UI3; MitCad | Experienced | [FG2] [FG4] [MT6] |
| 5 | Scroll wheel changes values by accident | A | FreeCAD, SOLIDWORKS, Bambu Studio, Adobe | All | [FR8] [SW2] [SW1] |
| 6 | Icons hard to tell apart or too small | B | Blender 2.8, Mastercam, high-DPI cases | All | [BL4] [MA3] [DP1] |
| 7 | Dialog covers the model or the toolbar | B | Onshape, Creo, NX, SOLIDWORKS, Rhino 8 | Experienced | [ON2] [DG1] [DG2] |
| 8 | Could not get started at all | B | FreeCAD, Onshape CAM Studio | Beginners | [SC33] [FR5] [ON3] |
| 9 | No dark theme, or poor contrast | A (one product) | Fusion | All | [FU18] |
| 10 | Navigation does not match what I know | B | Fusion, SketchUp, vcad | Experienced | [FU12] [FU13] [VC1] |
| 11 | Ribbon costs clicks | C | Mastercam 2017, FeatureCAM 2018 | Experienced | [MA2] [FE1] [FE2] |
| 12 | Tiny or blurred interface on high-DPI screens | B | Inventor, PowerMill, Simplify3D, LightBurn, FlatCAM, Fusion (2019) | All | [DP1] [DP2] [DP3] [FU6] |
| 13 | Message too small or too far from where I am working | C | MitCad | All | [MT12] |
| 14 | Pop-up dialogs everywhere | C | Bambu Studio | All | [SL1] |
| 15 | Naming that does not match the task | C | FreeCAD | Beginners | [FR6] [FR7] |

---

## 3. Per-program pages

### 3.1 SolidCraft (full page)

**What it is.** Open-source parametric 3D CAD in Rust, MIT or Apache-2.0. Desktop app on egui and wgpu; the same app compiled to WebAssembly for the browser; a headless CLI; an MCP server so AI agents can drive it [SC1] [SC4]. Shown on Hacker News about 13 October 2026 (146 points, 52 comments) [SC2] and on Hackaday on 17 October 2026 [SC3]. Star counts in sources range from 9.5 thousand (repository page as stored on 23 October) [SC1] to 21.3 thousand in a December article [SC30]. A third-party guide site gives the latest release as 0.65.0 on 15 December 2026 [SC35]; I did not confirm that on GitHub.

**Window anatomy** (from documentation text; no screenshot viewed).

- A start page opens first, with six numbered areas: new design in millimetres or inches, open, import, recent designs, samples, and the File menu. A house icon at the top left returns to it [SC5].
- The working window has a ribbon (called the toolbar), a browser tree, a timeline, a properties panel, the viewport and an axis view that snaps the camera when clicked [SC5].
- An application bar at the top holds File, Undo and Redo. On macOS the content runs under a hidden title bar with room for the traffic lights [SC27] [SC28].
- Sizes from the UI kit, in points: controls 28 high, form headers 40, dialog footers 52, browser rows 26. Form rows use a 104 label column with a 10 gutter when wide, and 70 with 8 when compact. A settings window's page list is 188 wide, 150 below a 700-wide window, with 32 rows [SC6].

**Moving between workspaces.** Workspace tabs, each with its own accent colour token (`TabAccent`) [SC6] [SC23]. A Drawing workspace arrived by 0.45.0 according to a third-party site (unverified). CAM and simulation are deferred on the roadmap [SC35].

**Toolbar model.** Ribbon groups with drop-downs. Each drop-down row has a pin (Pin to Toolbar, Pin to Shortcuts) and a "more" menu that includes Change Keyboard Shortcut [SC17]. Pressing a tool's button or shortcut a second time ends that tool, as a preference [SC18]. Tooltips name the shortcut [SC19].

**Finding commands.** A command palette exists [SC29] [SC22]. A user still filed a request for a keyboard-first workflow with a search overlay in the middle of the viewport, modelled on Plasticity and Blender, arguing that menu-and-dialog CAD "breaks the creative 'flow state'" [SC20]. Mouse gestures (a ring of tools) exist but worked only in the SOLIDWORKS mouse mode; an issue asks for them in every mode [SC21].

**Timeline and history.** A feature timeline that rebuilds when a parameter changes; features can be edited, suppressed, renamed, reordered or deleted [SC29]. History items are coloured by kind: sketch green, surface orange, mesh yellow, form purple, solids blue [SC6].

**Inspector and dialogs.** Feature dialogs are forms built from the UI kit: `Panel`, `Window`, `Confirm`, `Menu`, all inside a mandatory `Container`. Pick boxes sit at the top of a form [SC6].

**Theme and typography.** Built-in Dark and Light plus theme files (the "phosphor" themes are mentioned); an optional accent colour applies only to themes that opt in [SC26] [SC25]. The viewport can have its own darkness, separate from the interface [SC24]. The interface used egui's built-in fonts; a user asked for a UI font setting next to UI scale [SC12]. Missing glyphs showed as empty boxes until a fallback was added [SC13] [SC14].

**Icons.** SVG masters compiled into a static icon set, rasterised per pixel size, tinted by theme, accent and colour-vision mode. An unknown icon name draws a placeholder [SC6].

**Onboarding.** The start page with samples [SC5]. I found no first-run tour.

**Settings.** Preferences cover navigation presets (Fusion, SOLIDWORKS, Inventor, Alias, NX, Tinkercad, OpenSCAD and a touchpad mode are named across sources), theme, UI scale, colour-vision mode, and shortcuts with importable settings profiles [SC5] [SC21] [SC22] [SC16].

**Design guidelines and tokens.** This is the most useful find for OpenChuckCAM. See section 7. In short: a `solidcraft-theme` crate holds the token contract; a `solidcraft-ui-kit` crate holds components that read only tokens; theme files are a separate host layer [SC23] [SC6].

**What people say.**

- *Praise.* It resembles Fusion and that is welcome: "I do prefer the take on using Fusion as the UI base." [SC2]. A licensed Fusion user found it needed little adjustment; another commenter called it sleek [SC3]. One Hacker News commenter liked the look more than FreeCAD's [SC2], and another said they had parts drawn without hours of tutorials, after failing to start in FreeCAD [SC33].
- *Complaints.* Fusion-likeness is not praise to everyone: one commenter thinks Fusion's interface was a step down from Inventor's [SC2]. The documentation reads to one user like machine-written walls of text [SC3].
- *Trust.* The sharpest theme. Several Hackaday readers dismiss it as "vibe coded"; one says such software tends to be "Clean, beautiful, and very functional, but usually with hidden serious problems" [SC3]. Others doubt it will be maintained [SC3].
- *Requests.* macOS menu bar [SC7]; UI font choice [SC12]; keyboard-first operation [SC20]; gestures in every mouse mode [SC21].

**What changed after feedback, and why.**

| Change | Trigger | Source |
|---|---|---|
| Native macOS menu bar; duplicate in-window File and history controls hidden to reclaim space | A request filed 18 October 2026: the app had "nothing on the macOS menu bar" | [SC7] [SC8] |
| Open and Save dialogs made non-blocking | Crashes on macOS when the window was resized with a dialog open; freezes on Windows and Linux | [SC9] [SC10] [SC11] |
| Symbol font fallback, then the system font provider | Arrows and superscripts drawn as empty boxes; names in unlisted scripts unreadable | [SC13] [SC14] |
| Shortcut recorder and text shortcuts fixed | Recorder bound the first key event, so chords could not be recorded | [SC15] [SC16] |
| Themes re-checked for readability | New components painted unreadable ink on accent fills in some themes | [SC25] |
| Token lookup cached | Building the palette at about 970 call sites cost 24% of a frame | [SC24] |

**Screenshot URLs** (not viewed): `https://github.com/tangency-labs/solidcraft/raw/main/docs/screenshots/demo-0.8.gif`, described on the repository page as a Raspberry Pi case modelled from an empty design [SC1].

### 3.2 MitCad (full page)

**What it is.** Open-source parametric desktop CAD for Windows, Linux and macOS, MIT licence. C++17, Qt 6 Widgets, Open CASCADE 8, Rust for the model, solver and import [MT1]. It reads Fusion, Inventor, FreeCAD, Revit, DWG, STEP and other files [MT1]. A Hacker News commenter describes both it and SolidCraft as Fusion-inspired and says MitCad is ahead on features while SolidCraft got the publicity [SC34]. I found no review, Reddit thread or video about MitCad; everything below comes from its own repository.

**Window anatomy** [MT3].

- A top toolbar with tabs: SOLID, a BUILD tab beside it, and SKETCH while sketching. Each tab has named groups (CREATE, MODIFY, ASSEMBLE, CONSTRUCT, INSPECT, INSERT, SELECT). Clicking a group's name opens a menu of all its commands.
- A Browser (model tree) on the left. A Timeline along the bottom, with features as icons in their component's colour; failed features red, warnings yellow.
- A Command panel on the right, shown only while a command has inputs, with live preview and drag handles.
- An orientation cube at the top right with a home icon. A navigation bar at the bottom centre [MT8].
- A message "capsule" above the Timeline that shows a message for a few seconds. A status bar with failed and warning counts.
- The title row holds Undo and Redo, the workspace tabs as a segmented control, the document name, command search, and Finish Sketch when in a sketch.

**Sizes**, read from diagnostic logs users pasted into issues, at 1920 × 1009 and scale 1: title row 36 high; quick-access block 91 × 34; tabs 98 × 34; message band 1896 × 44; timeline 1896 × 42; a 12-pixel margin either side; floating toolbar rows ending at y = 163 [MT14]. A second log shows them ending at y = 36, which I take to be the ribbon collapsed [MT15].

**Two layouts.** *Floating* is the default on every system: the 3D view fills the window and the Browser, Command panel and Timeline float over it as cards. On Windows and Linux only the menu bar stays fixed; the title row's controls and each toolbar group are separate cards, and clicks between them reach the view [MT2] [MT3]. *Docked* puts panels in docks. Switching needs a restart [MT3]. On macOS the cards use the system's glass material [MT3]. The Browser can be one card or "Rows", where each row is its own small box and the model can be clicked between rows [MT3].

**Moving between workspaces.** Click a tab. SKETCH appears while a sketch is open; Ctrl+Enter finishes it [MT3].

**Finding commands.** Press S, type, press Enter. Search also finds Preferences pages by what they set, for example "autosave" [MT3]. Right-click gives a context menu with commands that fit the selection, plus Edit and Repeat [MT3]. No marking menu is documented.

**Undo.** Each edit is one step, including dimension changes and timeline marker drags [MT3].

**Navigation.** Mouse schemes in Preferences, described by what the buttons do; trackpad is the default on macOS; the wheel zooms at the cursor [MT3]. The schemes are not named after other programs in the part of the guide I read.

**Settings.** Pages: General, Navigation, Display, Cache, Cloud, Updates, 3D Print, Diagnostics, Textures, Agents, Fonts. Shortcuts are editable under Tools. On macOS the same pages open from the application menu with Cmd+comma [MT3]. A user asked for Preferences to be tidied and "verified by a human" [MT17].

**Onboarding.** In-app tutorials exist. An issue asks for the tutorial panel to move left, right or centre as each step needs [MT13].

**Theme, typography, icons, design guidelines.** Light and dark exist. I found no written design guideline or token file. The architecture document is over 300,000 characters and my tool read only the first third; the window-layout section was not in it [MT4].

**What people say** (issue tracker only).

- *The floating default divides users.* One wants the toolbar docked and the browser floating, a mix the two-way switch does not allow [MT7]. Another says that since the layouts converged "the docked version is useless now" [MT6]. A third, when the new interface arrived, reported that "Docked mode is crazy", with no workspace selector [MT5]. The same reporter liked one thing in Docked: group labels and labels under icons were visible again [MT5].
- *Things go missing.* "Where did it go?" about the navigation bar [MT8]. Three status items present in Docked were absent in Floating [MT9]. Rendering faults in the floating layout appear in bug reports [MT14] [MT15] [MT18].
- *Two-monitor users want real windows.* One floats and tiles the command and browser panels on a second screen: "Every time. Every new design." [MT11]. Another asks that floated panels be tileable by the operating system [MT10]. Later releases made floated panels belong to the main window and fixed a second-monitor show-and-hide loop on Linux [MT16].
- *Messages are missed.* Refusals appear in the message band or status bar; a user says "There is a warning but it is small" and asks for it at the cursor [MT12].
- *Requests.* Join the quick-access toolbar with the left icons; add a 3D view toolbar with standard views; merge timeline and browser into one tree [MT6].

**What changed after feedback.** Floating became the default on Windows and Linux in 0.12.0 (18 October, year not shown on the page; 2026 by context) [MT2]. The release notes give no reason. By mid-November a redesign had brought the two layouts close together [MT6]. Floated panels gained system titles and stopped having their own task-bar entries in response to the tiling requests [MT16].

**Screenshot URL** (not viewed): `https://github.com/user-attachments/assets/20af482f-f1ce-47bf-ac72-7f07f74a9a08`, the bottom bar in the Docked layout, from the issue about missing status items [MT9].

### 3.3 Other programs

Programs where I found interface evidence in this pass. Those with none are listed in section 9.

**Fusion.** Tabbed toolbar within a workspace switcher (since August 2019), browser tree on the left, timeline at the bottom, dialogs that float. *Praised:* the S-key search and toolbox [FU22]; navigation presets [FU11]; after 2019, being closer to Inventor, SOLIDWORKS and Creo [FU3]. *Criticised:* lost work and unreliable recovery [FU14] [FU15] [FU17]; the browser that disappears, mostly on macOS with several desktops [FU7] [FU8]; no dark theme for years [FU18]. A long-time user who moved to Onshape calls Fusion's interface cluttered and inconsistent [FU24]. Screenshot (not viewed): `https://www.autodesk.com/products/fusion-360/blog/wp-content/uploads/2018/05/fresh-new-look-1.png`, the 2018 concept [FU1].

**Blender (2.8 case study).** Non-overlapping tiled editors, workspaces as tabs, a toolbar with active tools, F3 search. *Praised:* left-click select and the Industry Compatible keymap, whose design task drew 545 comments [BL2] [BL1]. *Criticised:* monochrome icons [BL3] [BL4]; muscle memory broken for long-time users [BL10]. *What softened it:* three keymaps offered on the splash screen, including the 2.7 one [BL1].

**Plasticity.** Sparse window: outliner, a few tools, command bar, command palette, radial menu, view cube [PL7]. *Praised:* an interface a reviewer calls "simple and uncluttered" [PL1]; shortcuts for everything, including options inside a command [PL6]; eight navigation presets [PL3]. *Criticised:* the same sparseness made it harder for the reviewer to find things [PL1]; a Rhino user calls it "hotkey memory madness" and toy-like [PL2]. The 2025.1 release revamped the interface again [PL4].

**Onshape.** Feature tree left, toolbar top, feature dialogs that float over the model and stay where the user drags them. *Praised:* clean and easy; "Almost never crashes, no lost data" [ON1]. *Criticised:* a dialog that covers what the user needs to select [ON2]; CAM Studio, where a user says "the UI doesn't feel like OnShape at all" and went back to older software [ON3].

**Shapr3D.** Review-site summaries say it is friendlier to newcomers than Onshape and focused on interface quality, at the cost of depth [ON4]. Nothing more found.

**Zoo Design Studio.** An always-visible top bar with project navigation, undo and redo, and the command bar. The command bar searches commands by name, description or keyword and can include settings [ZO1] [ZO2]. No user comment found.

**FreeCAD.** Workbench selector, toolbars, a combo view (tree plus properties) on the left, a task panel, a report view. Version 1.1 (24 March 2026) is reported to add a theme editor and token-based styling; I have this only from a secondary article [FR9]. *Praised:* extreme configurability [FR3]. *Criticised:* newcomers cannot get a result [SC33] [FR5]; workbench and object naming [FR6] [FR7]; panels lost [FR1] [FR2]. Its own wiki has a page that answers the charge that the interface is ugly or confusing by pointing to customisation [FR3].

**Rhino 8.** Command line plus toolbars and panels in "containers" that dock or float; unified across Windows and Mac in version 8. *Criticised:* Mac users felt the change as a regression, in a thread of 112 replies [RH1]; containers that would not re-dock [RH2]; a pop-up that hides the gumball [RH4]. Some users prefer the new one [RH3].

**Mastercam 2017 and FeatureCAM 2018 (ribbon changes).** The vendor's stated reason was that customers were not finding its more capable tools; each ribbon tab runs from simple to complex [MA4] [MA1]. Power users answered by building their own tabs: "Their default ribbon layout is not user friendly" [MA2]. A FeatureCAM user asked to run the old interface to avoid "all this double and triple clicking" [FE1]. A reviewer finds Mastercam's symbols confusing and tiny [MA3].

**SOLIDWORKS.** Command search on S or W, with a "show command location" action that points to where the command lives [SW5]. Complaints found: wheel changing values [SW2]; a dialog that pops up over the cut list [DG3]; crashes, from Hackaday commenters [SC3].

**Vectric VCarve and Aspire.** Drawing tab on the left, Toolpaths tab on the right, 2D and 3D views in the middle. "Switch layout" buttons pin one side and unpin the other as the user moves from design to toolpaths [VE1]. *Opinion is split:* one hobby user finds it simpler than Carbide Create [VE2]; another says the interface felt like MS-DOS [VE3]; a third finds it fussy [VE2].

**Easel and Carbide Create.** Easel puts design, toolpaths and machine control in one browser window. "Easel is about as easy as it gets" [EA1]. Carbide Create is called more capable but odd to use [EA1]. Experienced forum members advise starting with either because they "let you get carving quickly without learning a lot of the lingo" [OF1].

**Makera CAM.** A reseller's overview calls it easy but prone to crashing and advises saving often [MK1]. Two review sites that look like affiliate content call it approachable, with a disappointing first run and parameters split across two tabs [MK2] [MK3]. Low confidence.

**Slicers.** A Bambu forum poster says Bambu Studio's interface feels outdated beside its hardware and has "pop-up dialogs everywhere" [SL1]. Another documents interface slowness that OrcaSlicer fixed and Bambu Studio had not [SL2].

**Machine control.** gSender was started because the vendor's customers were confused by existing senders, which it says put features ahead of streamlined use and understandable language [GS1]. A Carbide forum user calls it "crafty and thoughtful" while preferring CNCjs's sharper look [GS3]. UGS names its actions "Reset zero" and "Return to zero" [UG1].

**JetBrains IDEs and Figma (not CAD; redesign case studies).** See questions 12 and 23.

---

## 4. Pattern table

| Pattern | Who uses it | How users receive it | Suits our two users? |
|---|---|---|---|
| Workflow tab bar (stages as tabs) | Fusion, MitCad, SolidCraft, Bambu Studio, Vectric (two-sided) | Accepted when tabs look like tabs [FU2]; resented when a tab swap removes shared controls [MT5] | Yes. Keep undo, save, search and view outside the part that swaps. |
| Ribbon | Mastercam, FeatureCAM, Fusion, MitCad | Vendors report better discovery [MA4]; power users count extra clicks and build custom tabs [MA2] [FE1] | Partly. Fine for four stages; allow pinning. |
| Floating cards over the model | MitCad (default), Figma UI3 (withdrawn), Plasticity | Looks modern; slows heavy users; wastes margin on laptops [FG1] [FG2] | No as a default. |
| Left tree, right command panel, bottom timeline | Fusion, SolidCraft, MitCad, Onshape (tree) | Praised as familiar [SC3] | Yes. It matches the current window. |
| Command panel docked, shown only while a command runs | MitCad | No complaint found | Yes; consistent with question 5. |
| Floating feature dialog | Onshape, Creo, NX, Rhino 8 | Recurrent "it covers my model" [ON2] [DG1] | No. |
| Command search | Fusion (S), SOLIDWORKS (S, W), Blender (F3), Zoo, MitCad (S), SolidCraft, Plasticity | Heavily used by the experienced; taught to beginners [FU22] [FU21] | Yes. Include settings in results [MT3] [ZO1]. |
| "Show me where this command lives" | SOLIDWORKS | No user comment found; the idea answers a redesign map [SW5] | Yes, cheap and useful. |
| Marking or radial menu, gestures | Fusion, SolidCraft, Plasticity | Asked for by experts; tied to mouse mode in SolidCraft [SC21] | Later, and only for the experienced user. |
| Navigation presets by program name | Fusion (6), Plasticity (8), SolidCraft, vcad | Expected; more presets requested [FU12] | Yes, at first run. |
| History timeline of features | Fusion, SolidCraft, MitCad | Part of the familiar structure | Our operations list plays this role. |
| Undo history list | None found documented | No evidence | Unknown. |
| Density or compact setting | JetBrains, SolidCraft tables, Blender scale | Added after negative feedback and kept [DS8] | Yes. |
| Labels under icons, optional | MitCad, JetBrains tool-window names | Asked for and praised [MT5] [DS8] | Yes, on by default. |
| Reset layout | Fusion, BobCAD, FreeCAD (asked for) | First answer to every lost-panel thread; sometimes fails [FU8] | Yes, and keep the layout simple enough that it cannot fail. |
| Detachable panels on a second monitor | MitCad, Fusion, Rhino 8 | A minority asks firmly [MT11] [MT10] | Not at first; see H14. |
| Message capsule that fades | MitCad | Missed by users [MT12] | No, unless also listed somewhere durable. |
| Start page with samples | SolidCraft, FreeCAD, Blender splash | No direct comment; beginners credit quick starts in general [OF1] | Yes. |
| Three keymaps offered on first run | Blender 2.8 | Calmed the keymap dispute [BL1] | The same idea fits navigation presets. |

---

## 5. Answers to questions 1 to 28

### A. Layout and workspace access

**1. Which overall layouts are praised or resented?**
*Praised:* the Fusion arrangement of tabbed toolbar, left browser and bottom timeline, mostly because it is known [SC2] [SC3]. *Resented:* floating panels in Figma UI3, by people who work in it all day: "The new floating panels waste so much design space" [FG2]; ribbons, by power users counting clicks [FE1] [FE2]; floating dialogs over the model [ON2] [DG1]. *Divided:* Plasticity's near-empty window with shortcuts and a radial menu [PL1] [PL2]. Group difference: sparse, shortcut-led layouts please experts from the same family of tools and lose people who need icons [PL2]. Grade B.

**2. How do programs move between stages, and do users lose their place?**
Tabs or a workspace switcher in all the Fusion-like programs [MT3] [FU4]. Vectric flips which side panel is pinned as the user moves from design to toolpaths [VE1]. Complaints when the swap is wholesale: Fusion's 2019 tabs were not visibly tabs, and a consultant asked Autodesk to "make it more obvious that the toolbar is actually tabbed" [FU2]; in MitCad's Docked layout the workspace selector itself went missing [MT5]; Fusion's search was limited to the current workspace and a user asked for it to cross workspaces [FU21]. I found no report of users losing their document position on a switch. Grade C.

**3. Is a visible workflow order liked by beginners and tolerated by experts?**
Thin evidence. Vendors order things from simple to complex (Mastercam's ribbon [MA1]) or by stage (Vectric [VE1], Bambu Studio [SL3]). Beginners credit programs that take them to a cut in few steps [OF1] [EA1]. I found no expert complaining about a stage order as such, and nothing on what makes one feel like a cage. Grade C; see H1.

**4. Fixed, dockable or free-floating: what do users ask for?**
Three different requests. Heavy users ask for fixed panels with no wasted margin [FG2] [FG4]. Two-monitor users ask for detachable panels that remember where they were [MT11] [MT10]. Everyone who loses a panel asks for a way back: "There is got to be a 'back to normal view' button." [FR1]. Frequency: Fusion's main thread on the disappearing browser has over 100 messages [FU8], and one user describes their sessions as mostly "trying to get the disappeared parts to reappear" [FU7]. BobCAD publishes an official how-to for recovering lost panes [BC1]. "Reset to default layout" is the stock reply and users report it failing [FU8]. Grade A for lost panels; B for the requests.

**5. Modal dialogs against docked panels with live preview.**
Complaints are about floating dialogs that sit on the geometry or the toolbar: Onshape ("the window covers the features I wish to select" [ON2]), Creo [DG1], NX [DG2], SOLIDWORKS [DG3], Rhino 8 [RH4]. Blender's guidelines say "Modal dialogs are not great design and should be avoided" and add that users learn to click them away [BL8]. I found no complaint about a docked command panel. MitCad's panel shows only while a command has inputs [MT3]. Grade B.

**6. Multi-monitor, detachable views, small screens, high-DPI.**
*High-DPI* is a broad, old complaint: Inventor [DP1], PowerMill after its ribbon [DP2], Simplify3D [DP3], LightBurn [DP4], FlatCAM [DP5], and Fusion, which in 2019 was not DPI-aware on Windows [FU6]. *Multi-monitor:* panels that detach and wander [FU8]; panels hidden and shown in a loop on a second monitor [MT16]; Fusion's browser vanishing when moved between macOS desktops [FU8]. *Small screens:* floating-panel margins hurt on a laptop [FG2]; JetBrains presents compact mode as suited to smaller screens [DS9]. *Praised:* an interface scale inside the program, separate from the system's (asked for in [DP3]; present in SolidCraft [SC12]). Grade B.

**7. How much of the screen does the model get, and do users notice?**
They notice. Figma users argued both ways: floating panels felt like more room to one, and cost real room to others [FG3] [FG2]. A Mastercam user asked how to remove the ribbon to gain pixels [MA5]. SolidCraft hid duplicate in-window controls on macOS specifically to reclaim space [SC8]. No measurements found. Grade C.

### B. Look and feel

**8. Words users use.** Paraphrased unless in quotation marks; one quotation per source.

| Word | Program | Source |
|---|---|---|
| sleek; clean; beautiful | SolidCraft | [SC3] |
| "simple and uncluttered" | Plasticity | [PL1] |
| toy-like | Plasticity | [PL2] |
| clean, easy | Onshape | [ON1] |
| cluttered, inconsistent | Fusion | [FU24] |
| dated | FreeCAD | [FR11] |
| horrendous | FreeCAD | [SC33] |
| outdated | Bambu Studio | [SL1] |
| like MS-DOS and Windows 3.11 | Vectric VCarve | [VE3] |
| fussy | Vectric VCarve | [VE2] |
| weird to use | Carbide Create | [EA1] |
| "crafty and thoughtful" | gSender | [GS3] |
| cluttered, outdated (the vendor's summary of its users) | JetBrains classic UI | [DS15] |
| "confusing, tiny symbols" | Mastercam | [MA3] |

**9. Does a distinctive look matter, or does familiarity?**
Familiar structure is what gets praised [SC2] [SC3] [FU3]. A distinctive look is praised for Plasticity, mostly by people from polygon modelling and Blender, whose conventions it follows [PL5] [PL1]. Against copying looks: nobody I found praised a program for looking like Fusion as opposed to working like it. Against distinctiveness for its own sake: Figma users disliked rounded floating panels as "purely aesthetic" [FG4]. Grade B for structure, C for looks.

**10. Dark and light themes and the 3D background.**
Dark is wanted for eye comfort and night work: Fusion's thread ran for years with 227 replies and over 220,000 views [FU18]. In that thread a user points out that a dark viewport background with dark geometry is hard to see, others ask for a neutral grey, and users with low vision ask for full control of colours [FU18]. Figma users disliked strong contrast between dark panels and a bright canvas [FG4]. SolidCraft keeps the viewport's darkness separate from the interface theme [SC24]. Grade A for demand, B for the contrast caveat.

**11. Icons.**
The Blender 2.8 case is the clearest: monochrome icons made users scan and concentrate, and one says "everything looks like a great big glob of nothing" [BL4] [BL3]. Supporters called them fresh and clean [BL5]. A Fusion user in the dark-mode thread praises Fusion's easily seen icons and hopes for no single-colour set [FU18]. A Rhino user refused Plasticity because he needs icons, not shortcuts [PL2]. MitCad users value labels under icons [MT5]. JetBrains added an option to show tool-window names after feedback [DS8]. Grade A for Blender, B overall.

**12. Density.**
Experienced users ask for compactness: JetBrains lists compact mode among the fixes it made in response to negative feedback on its new interface [DS8] [DS9]. Its classic interface, by contrast, was described by users as cluttered [DS15], so "dense" and "cluttered" are not the same complaint. Beginners' requests for fewer controls show up as praise for Easel and Carbide Create [OF1]. An interface-scale setting is requested where missing [DP3]. Grade B.

**13. Marks of a generic or "AI-generated" interface; marks of a crafted one.**
Opinion pieces, as the brief allows. Named tells, each in two or more sources:

- Inter (or system font) for everything [AI1] [AI2] [AI5].
- An indigo-to-purple gradient or accent, traced by one writer to Tailwind UI's default button colour [AI4] [AI3].
- The same corner radius and soft shadow on every card; cards inside cards [AI1] [AI6].
- Dark dashboards with glass cards, gradient text and a cyan accent [AI6].
- Small monospace "eyebrow" labels, pulsing badges and invented telemetry [AI2].
- Vague copy [AI7].
- A different colour on each block with no logic [AI3].

Marks of a crafted tool are less well sourced. What I can support: decisions made before generation (a type scale, a spacing and radius system, one priority per screen) [AI8]; a calm interface without flashy hover states [BL7]; real, specific content in place of placeholders [AI5]. The current OpenChuckCAM look (dark, blue accent) overlaps with the dark-dashboard pattern; IBM Plex does not appear on any list of tells. Grade B for the tells, C for the remedies.

**14. Complaints that follow from drawing your own interface.**
From SolidCraft's tracker, which is the best egui evidence available:

- *Fonts.* Missing glyphs as empty boxes; no UI font choice; fallback fonts found by file name until the system provider was enabled [SC13] [SC12] [SC14].
- *macOS menu bar.* Requested at once, then built with a native menu crate; follow-up bugs because the native menu kept working behind an in-app dialog and the in-window bar sat under the title bar in full screen [SC7] [SC8] [SC27].
- *File dialogs.* Native ones were used, and calling them synchronously crashed or froze the app [SC9] [SC10] [SC11].
- *Shortcut capture.* The recorder took the first key event [SC15].
- *Accessibility.* egui exposes its widget tree through AccessKit, on by default in eframe [DS14]; egui lists a native look as a non-goal [DS13]. I found no user report on screen readers, input methods or text selection in SolidCraft.

No commenter on Hacker News or Hackaday complained that SolidCraft does not look native [SC2] [SC3]. Blender's and Qt-styled programs' equivalents were not researched. Grade B.

### C. Behaviour that crosses the whole program

**15. Undo and redo.**
*Scope.* Users of drafting CAD want view changes out of undo: "Mixing Undos with View Changes is extremely irritating." [UN1]; the same request in Revit [UN3] and AutoCAD, where panning also marks the file as changed [UN4]. A dissenting BricsCAD poster argues view changes must be recorded so the user sees what is being undone [UN2]. In tools where the camera is an object in the scene, users ask the opposite [UN5] [UN6]. *MitCad* makes each edit one step, including parameter changes [MT3]. *History lists:* no evidence on use. Limits on depth, undo lost after recalculation, undo across documents: no evidence found. Grade B on scope.

**16. Save, auto-save, crashes, recovery.**
The strongest feelings in the whole survey. A Fusion user who lost eight hours: "I assumed the application autosaves, which was a gigantic mistake" [FU14]. Causes users were told: the recovery save "will not run if you have a command active" [FU15], and there is no recovery copy for a file never saved [FU16]. An electronics user who lost hours talks of legal action [FU17]. *Praised:* Onshape, for never asking the user to save [ON1]. Makera CAM is said to need frequent saving [MK1]. MitCad logs its recovery state at start-up and lists recovered documents [MT15] [MT3]; SolidCraft keeps autosaves and recovery copies [SC5]. Grade A.

**17. Finding commands.**
A trainer says of Fusion's S key: "I seldom go to the toolbar anymore" [FU22]. Forum helpers send novices to it [FU23]. Autodesk's reason for building it was reach: every command, wherever it lives [FU20]. SOLIDWORKS can map the user's own keywords to commands and show where a command is [SW5]. MitCad and Zoo search settings too [MT3] [ZO1]. Custom shortcuts are standard and their bugs get reported quickly [SC15]; SolidCraft has importable settings profiles [SC16]. Whether search helps real beginners, as opposed to being recommended to them, I could not establish. Grade B.

**18. 3D navigation.**
Autodesk's own blog says that for many users "the biggest learning curve in Autodesk Fusion isn't modeling, it's navigation" [FU10]. A prospective business customer rejected Fusion over orbit behaviour until told about the SOLIDWORKS preset [FU13]. Users ask for presets beyond those offered (Creo, Maya) or for a custom one [FU12] [FU25]. vcad added SOLIDWORKS, Onshape and Blender presets after reports that "the mouse won't orbit" [VC1]. *Trackpads:* presets differ in trackpad behaviour and users choose a preset for that reason [FU26]; Onshape CAM Studio's zoom was far too sensitive on a MacBook [ON5]; MitCad defaults to a trackpad scheme on macOS [MT3]. *3D mice:* SolidCraft supports them; a Rhino user faults Plasticity's support [SC22] [PL2]. Grade B.

**19. Messages and errors.**
Little direct evidence at whole-program level. MitCad's fading message is missed [MT12]. Bambu Studio's pop-ups are resented [SL1]. A team new to Onshape CAM Studio asked how to find out what is wrong with a toolpath at all [ON6]. MitCad's status bar counts failures and warnings and its timeline marks failed features red [MT3]. "Take me to the cause": no praise or complaint found in this pass; the earlier simulation report covers the Fusion Issues list. Grade C.

**20. Long calculations.** No new evidence at whole-program level in this pass. The earlier simulation report covers waiting. Blender's paradigms ask for a non-blocking interface [BL9].

**21. Number entry.**
The wheel is the clear finding. FreeCAD's report from 2011 was closed as "won't fix" [FR8]; SOLIDWORKS users ask how to stop it [SW2]; Bambu Studio removed it and a user wrote that "the scroll wheel no longer changes the values! It is so much better!" [SW1]; Adobe users file it repeatedly [SW3]. The danger users name is a silent change with no record of the old value [SW4]. Vectric fields accept calculations [VE1]. Units typed with a value, scrubbing, apply-on-keystroke: no evidence found. Grade A for the wheel.

**22. Help and learning.**
What beginners credit: programs that work before the jargon is learned [OF1]; video series, where their absence for Fusion CAM is noted [OF1] [VE4]; a short written walkthrough (FreeCAD's "for the Impatient" page sets itself 15 minutes) [FR12]. A redesign breaks third-party tutorials: a machine vendor had to warn that its videos no longer matched Fusion [FU5]. Tooltips that name the shortcut are treated as a bug when missing [SC19]. What experts switch off: no evidence found. Grade C.

**23. Interface changes between versions.**

| Case | What moved | What softened it | Outcome |
|---|---|---|---|
| Fusion 2019 | Toolbar to tabs; workspaces regrouped | Preview from 2018; revert "for a limited time"; comparison videos [FU1] [FU4] [FU5] | Mixed; some found it closer to other CAD [FU3] |
| Mastercam 2017 | Toolbars to ribbon | Customisable tabs [MA2] | Power users rebuilt their own |
| Blender 2.8 | Selection button, icons, layout | Old keymap kept; three keymaps on splash [BL1] | Loud, then adopted |
| Figma UI3 | Panels floated; labels changed | Easy switch back to UI2; floating reverted before full release [FG1] [FG4] | Praised for listening |
| JetBrains new UI | Toolbar, tool windows, icons | Preview from 2022 with 5,000 users; over 10 studies; default for existing users only when 87% had opted in [DS8] [DS10] | Smooth |
| Rhino 8 Mac | Whole Mac interface aligned to Windows | Little; a user asked for a guide to "the stuff you used to find here is now there" [RH2] | 112-reply regression thread [RH1] |
| FreeCAD 1.0 and 1.1 | Not researched in depth | — | — |

Search that knows old names: SOLIDWORKS keyword mapping is the nearest thing [SW5]; no user evidence. Grade B.

**24. Trust in free software.**
What builds trust, from the comments I found: evidence of maintenance and a future [SC3]; depth of features against a known rival [SC3]; reliability set against a paid tool that crashes [SC3]; surviving a real, large file [SC3]. What loses it: a surface more polished than the substance, linked by commenters to AI-written code and documentation [SC3]; errors found only at the machine [MK3]. What makes a newcomer leave early: not reaching any result [SC33] [FR5]; a poor first run [MK2]. I found nothing specific to trusting G-code from a free program beyond the earlier simulation report. Grade C.

### D. Design systems

**25. Current good practice.**

- *Token layers.* Three tiers are the consensus: primitive values, semantic roles, component tokens; components read semantic tokens only [DS11] [DS12].
- *Format.* The Design Tokens Community Group published its first stable version, 2025.10, on 28 October 2025. It is a community report, not a W3C standard. A companion Resolver module covers contexts such as light and dark [DS1] [DS2] [DS3].
- *Theming and density.* Treat density as an overlay on spacing and sizing tokens, like a theme [DS16]. JetBrains ships it as one switch [DS9].
- *States.* SolidCraft's kit lists enabled, disabled (with the reason on hover), selected, hover, focus, pressed, drag, warning, error, and indeterminate for checkboxes [SC6].
- *Wording.* Blender's guidelines include a writing style, down to avoiding contractions [BL11].
- *Accessibility.* WCAG 2.2 is the standard to meet now. APCA was removed from the WCAG 3 draft in 2023 and the draft's contrast method is undecided; one specialist advises using APCA only alongside colours that also pass WCAG 2 [DS6] [DS7].
- *Governance.* JetBrains: a preview programme, in-product feedback, studies, and a published adoption figure before the switch [DS8].
- *Keeping it honest.* Tests, not documents: see question 28.

Grade B. This rests on secondary articles for the token model.

**26. Published systems.**
Reached in this pass: **Blender's guidelines** (paradigms of non-overlapping and non-blocking; "Keep the UI calm."; components and writing style; openly marked unfinished) [BL6] [BL7] [BL9]; **JetBrains** (redesign process and compact mode) [DS8] [DS9]; **Rerun's `re_ui`** (tokens in JSON loaded into Rust, a colour table with scales, separate dark and light sets, hot reload of the token file during development) [DS4] [DS5]; **SolidCraft's UI kit** (section 7) [SC6]; **Carbon**, only through a secondary article on its token tiers [DS11]. **Not reached:** Autodesk Weave, Siemens iX, Adobe Spectrum, SAP Fiori, Microsoft Fluent 2, VS Code's guidelines, GNOME, KDE.

**27. What to avoid.**
Supported by sources: components reading primitive values directly, which blocks theming [DS12]; token names that drift into several spellings of one idea [DS17]; colour as the only carrier of a warning [SC6]; an accent that makes ink unreadable in some themes [SC25]; a bright accent on a routine control (JetBrains removed a bright blue Run button after feedback) [DS8]; strong hover effects [BL7]. Not sourced in this pass: too many variants, components without states, inconsistent status colours as documented failures.

**28. Immediate-mode toolkits and a shared colour space with the scene.**

- *One function sets the whole egui style from tokens.* The pattern in a related "Craft" project that reuses SolidCraft's approach: `apply(ctx, &Tokens)` sets spacing and every `Visuals` field [SC31].
- *Scene colours are tokens too, in their own group.* `CanvasColors` per theme [SC31]; SolidCraft lets the viewport be dark or light independently [SC24].
- *Cost of lookups.* In immediate mode every widget asks for colours every frame. SolidCraft measured palette construction at 24% of a frame across about 970 call sites and fixed it by caching until the theme changes [SC24].
- *Enforcement by test.* A related project fails its build if any source file outside the token set names a colour [SC32]. SolidCraft has a mandatory gate that rejects raw egui containers [SC6]. A sister project checks accent contrast and colour vision in tests, with stated ratios (6.26:1 light, 4.51:1 dark) [SC36].
- *Hot reload of tokens* in development [DS5].
- *Fonts are yours to manage.* Fallback, CJK and symbol coverage need a plan [SC13] [SC14].

---

## 6. Verdicts on H1 to H20

| H | Verdict | Strength | Best sources | Note |
|---|---|---|---|---|
| H1 | No direct evidence; indirectly supported | C | [OF1] [VE1] [MA1] | Beginners credit short paths. Nothing on experts or on "cage". |
| H2 | Supported | C | [MT5] [FU21] [ZO2] | Missing workspace selector and workspace-bound search drew complaints. Zoo and MitCad keep undo and search in a fixed bar. |
| H3 | Supported | B | [SC2] [SC3] [MT3] | Praise is for familiarity. The cost of departing is shown by Rhino 8 Mac and Plasticity's split reception. |
| H4 | Supported | B | [ON2] [DG1] [BL8] | Evidence is complaints about floating dialogs, plus Blender's guidance. No head-to-head. |
| H5 | Supported for experienced users; unproven for beginners | B / C | [FU22] [FU21] [SW5] | Old names: only SOLIDWORKS keyword mapping, no user evidence. |
| H6 | Supported | B | [FU10] [FU13] [VC1] | "Leading" rests on a vendor statement plus threads. |
| H7 | Partly supported | B | [BL4] [MT5] [DS8] | Strong on icons being hard to tell apart. Labels-with-hide has two sources. |
| H8 | No evidence for fifteen minutes; direction supported | C | [SC33] [OF1] [FR12] | The only "15 minutes" found is FreeCAD's own walkthrough target. |
| H9 | First half supported; second half no new evidence | B / — | [DS8] [DS9] [OF1] | Nothing new on hiding settings against hiding commands. |
| H10 | Supported | B | [RH2] [DS8] [FG4] | Proportionality cannot be measured from forum threads. |
| H11 | Mostly supported for the camera; no evidence on history lists | B / — | [UN1] [UN3] [UN2] | One dissent: record view changes so undone edits are visible. Visibility not covered. |
| H12 | Supported | A | [FU14] [FU15] [ON1] | |
| H13 | Supported | A | [FG1] [FG2] [FG3] | "More room" is disputed: some felt it, others measured the lost margin. |
| H14 | Mixed | B | [FU8] [FR1] [MT11] | Lost panels are common. A two-monitor minority asks firmly for detachable panels. |
| H15 | No evidence | — | [MT13] | Only a request about tutorial panel placement. |
| H16 | Weakly supported | C | [MT12] [SL1] [BL8] | Caution: a message far from the work is missed, so a list alone is not enough. |
| H17 | Supported | B | [BL7] [DS8] [FG4] | |
| H18 | Supported for structure; thin for looks | B / C | [SC3] [ON3] [PL5] | Onshape CAM Studio shows the cost of inconsistent structure inside one product. |
| H19 | Supported | B | [SC7] [SC11] [SC13] | The three conditions match what SolidCraft's reporters asked for. One product. |
| H20 | No direct evidence | — | [SC3] [MK3] | Indirect: polish without substance lowers trust. See the simulation report for the rest. |

---

## 7. Design-system guidance

"IM" marks items that apply specifically to an immediate-mode toolkit such as egui.

### Do

1. **Keep tokens in three tiers and let components read only semantic ones** [DS11] [DS12].
2. **Hold the token contract in its own crate, apart from components and from theme files.** SolidCraft split it this way so components draw with built-in tokens when a host sets nothing [SC23]. (IM)
3. **Set the entire egui style from tokens in one function**, so no default egui colour or spacing survives [SC31]. (IM)
4. **Put 3D-view colours in the token set as their own group**, and let the view's darkness differ from the interface's [SC31] [SC24].
5. **Cache resolved tokens and rebuild only when theme, accent or vision mode changes** [SC24]. (IM)
6. **Fail the build when a colour is written outside the token files** [SC32]. (IM, since there is no stylesheet to audit.)
7. **Test contrast and colour-vision safety of each theme in code**, with the ratios recorded [SC36] [SC25].
8. **Name every component state, and keep the reason on a disabled control** [SC6].
9. **Never signal a warning by colour alone; write what is wrong** [SC6].
10. **Fix a small set of sizes.** SolidCraft's are 28 for controls and 26 for tree rows, with compact and wide form rows [SC6].
11. **Offer density as one setting that overlays spacing and size tokens** [DS9] [DS16].
12. **Offer an interface scale and a UI font choice inside the program** [SC12] [DP3]. (IM)
13. **Plan font fallback before users file it:** symbols, CJK, and the system provider [SC13] [SC14]. (IM)
14. **Use the system file dialogs, asynchronously** [SC11]. (IM)
15. **On macOS, mirror the menus into the system menu bar and put Settings where the system puts it** [SC7] [SC8]. (IM)
16. **Keep the interface calm:** subtle hover, no layout jumps [BL7].
17. **Write a wording guide** [BL11].
18. **Meet WCAG 2.2 contrast; use APCA only as a second check** [DS6].
19. **Export tokens in the DTCG 2025.10 format if they need to leave the code**, and hot-reload them in development [DS2] [DS5].
20. **Roll out visual changes behind an opt-in and publish what moved** [DS8] [RH2].

### Avoid

1. **Floating cards as the default layout** [FG1].
2. **A layout that can lose a panel**, or a reset that can fail [FU8] [FR1].
3. **Icons distinguished only by fine shape at one colour** [BL4].
4. **A bright accent on routine controls** [DS8].
5. **The generic set: Inter, indigo-purple gradient, one radius and one soft shadow everywhere, glass cards, monospace eyebrow labels** [AI1] [AI2] [AI6].
6. **Mouse-wheel editing of a field the pointer merely passes over** [SW1] [FR8]. (IM: egui's drag values need checking for this.)
7. **Modal dialogs as routine** [BL8].
8. **Messages that fade with no durable copy** [MT12].
9. **Theme files that can make ink unreadable on an accent fill** [SC25].
10. **Machine-sounding documentation and copy** [SC3] [AI7].

---

## 8. Vocabulary

Thin, because the beginner sources were out of reach.

| What beginners say | Trade or program term | Evidence |
|---|---|---|
| "zero", "set zero", "zero the machine" | Work offset; work coordinate system origin (G54) | gSender's buttons are Zero, X0, Y0, Z0, Home and Go To [GS4]. UGS has "Reset zero" and "Return to zero" and speaks of work coordinates [UG1]. |
| "machine zero" used for both the homed position and the job origin | Machine coordinates against work coordinates | An Easel user could not see why homing in one program and zeroing in another gave different results [EA2]. |
| "home" | Homing cycle; machine reference | [GS4] [UG1] |
| "stock zero", "Z zero", "zero block" | Probing the work origin | [GS3] |
| "Z-Zero Position" | Work Z origin on the top of the stock or the bed | Vectric's own label [VE5] |
| "lingo" | Feeds, speeds, stepover and the rest | Beginners are steered to tools that hide it [OF1] |
| "part" used for an assembly; "body" for a part | FreeCAD's object names | [FR6] |
| "Path", "CAM", "CNC" used for the same workbench | CAM | [FR7] |
| "carving", "cut out" | Milling operations | [OF1] |

---

## 9. Gaps

**Sources not reached.**

- **Reddit, YouTube, Discord, Facebook groups:** nothing. No search returned them.
- **Makera's own community and manual:** nothing new. Only a reseller overview and two probable affiliate reviews.
- **Hacker News thread 50559429:** the fetch service was rate-limited twice. I used the search extract [SC34].
- **MitCad's architecture document and second half of the user guide:** too long for one read [MT4] [MT3].
- **SolidCraft's "tour of the window" page and the last third of the UI kit page** [SC5] [SC6].
- **Vendor help sites** for Autodesk, Mastercam, SolidCAM and SOLIDWORKS CAM, beyond one SOLIDWORKS page.

**Programs in the brief with no interface evidence in this pass:** Dune 3D, Ondsel, SOLIDWORKS CAM, SolidCAM, hyperMILL, NX CAM, MeshCAM, Estlcam, DeskProto, Kiri:Moto, MillMage, PrusaSlicer and Cura (as distinct from Bambu Studio and OrcaSlicer), Carvera Controller and the community controller, CNCjs (one remark), Mach4, LinuxCNC's Axis, QtDragon and Probe Basic. Shapr3D and Zoo have one source each.

**Questions left open.** 3 (what makes a workflow order a cage), 15 (history lists, depth, recalculation), 20 (long calculations), 22 (what experts switch off), 24 (trust in G-code specifically), and most of 26.

**Hypotheses with no direct evidence.** H1, H8's threshold, H9's second half, H15, H20.

**Claims that rest on one source.**

- Figma's "slowed people down" is the vendor's own account [FG1].
- "Navigation is the biggest learning curve" is Autodesk's statement [FU10].
- The 24% frame cost of token lookups is one pull request [SC24].
- The build-failing colour test is from a related project, not SolidCraft itself [SC32].
- FreeCAD 1.1's theme editor and token styling come from a secondary article [FR9].
- SolidCraft's 0.65.0 and 0.45.0 details come from a third-party site [SC35].
- Makera CAM's interface faults come from sites that look like affiliate content [MK2] [MK3].

**Not done from the brief.** Counts of independent sources per finding are rough and folded into the grades. Dates are missing for many forum posts. Observed behaviour, as opposed to stated wishes, is available only for Figma (the vendor's measurement) and JetBrains (adoption figure).

---

## 10. Sources

All read on 16 December 2026. "opened" = page fetched; "so" = snippet only. U = user; V = vendor or project; R = reviewer or writer.

### SolidCraft

- [SC1] V, opened (stored copy of 23 Oct 2026). Repository page.
- [SC2] U, opened. Show HN thread, about 13 Oct 2026.
- [SC3] U and R, opened. Hackaday article and comments, 17 Oct 2026.
- [SC4] V, opened. Documentation front page.
- [SC5] V, opened. Getting started.
- [SC6] V, opened in part. UI kit.
- [SC7] U, so. macOS menu bar request, 18 Oct 2026.
- [SC8] V, so. Native menu bar pull request.
- [SC9] U, so. Crash on resize with a dialog open.
- [SC10] U, so. Panic on File > Open.
- [SC11] V, so. Non-blocking file dialogs.
- [SC12] U, so. UI font setting request.
- [SC13] V, so. Symbol font fallback.
- [SC14] U and V, so. System font provider.
- [SC15] U, so. Shortcut recorder bug, Oct 2026.
- [SC16] V, so. Shortcut normalisation; settings profiles.
- [SC17] V, so. Toolbar drop-down menus, 4 Nov 2026.
- [SC18] V, so. Press again to close a tool.
- [SC19] V, so. Tooltip names its shortcut.
- [SC20] U, so. Keyboard-driven workflow request.
- [SC21] U, so. Mouse gestures in every mode.
- [SC22] V, so. Roadmap detail.
- [SC23] V, so. Token contract as a shared crate.
- [SC24] V, so. Token caching.
- [SC25] V, so. Themes readable with newer UI.
- [SC26] V, so. Theme accent.
- [SC27] V, so. macOS full-screen application bar.
- [SC28] V, so. Window chrome.
- [SC29] R, so. Blog summary; command palette.
- [SC30] R, so. Star count, December 2026.
- [SC31] V (related project), so. Theme tokens and `apply`.
- [SC32] V (related project), so. Test that keeps colours inside the token set.
- [SC33] U, so. Hacker News comment comparing FreeCAD and SolidCraft.
- [SC34] U, so; fetch failed twice. Hacker News comment naming both projects.
- [SC35] R (third-party site), so. Release 0.65.0.
- [SC36] V (sister project), so. Accent contrast tests.

### MitCad

- [MT1] V, opened (stored copy of 20 Oct 2026). Repository page.
- [MT2] V, opened. Release 0.12.0.
- [MT3] V, opened in part. User guide.
- [MT4] V, opened in part; layout section so. Architecture.
- [MT5] U, so. Docked mode with the new UI, 19 Nov 2026.
- [MT6] U, so. New UI wishes.
- [MT7] U, so. Mixed docked and floating.
- [MT8] U, so. Interface disappearing, 7 Nov 2026.
- [MT9] U, so. Status items missing in Floating.
- [MT10] U, so. Tile floating windows.
- [MT11] U, so. Panel position preference, 6 Dec 2026.
- [MT12] U, so. Clarity of warnings, Dec 2026.
- [MT13] U, so. Tutorial placement, 23 Nov 2026.
- [MT14] U, so. Bug with layout log, 1 Dec 2026.
- [MT15] U, so. Bug with layout log, 12 Dec 2026.
- [MT16] V, so. Releases page.
- [MT17] U, so. Preferences tidy-up.
- [MT18] U, so. Blank start page.

### Figma, JetBrains

- [FG1] V, so. Designing UI3.
- [FG2] U, so. Fixed panels thread.
- [FG3] U, so. Bring back floating panels.
- [FG4] U, so. UI3 feedback thread (426 replies).
- [DS8] V, so. New UI becomes default, July 2024.
- [DS9] V, so. Compact mode, 2023.1.
- [DS10] V, so. Bridging classic and new UI.
- [DS15] V, so. Five things about the new UI.

### Fusion

- [FU1] V, so. 2018 new look.
- [FU2] U, so. "The new UI. Why?"
- [FU3] U, so. "New UI is very confusing".
- [FU4] V, so. August 2019 update.
- [FU5] V (machine vendor), so. Tutorials out of date.
- [FU6] V, so. DPI scaling, March 2019.
- [FU7] U, so. Browser constantly disappearing.
- [FU8] U and V, so. Browser keeps disappearing.
- [FU10] V, so. Navigation and preferences.
- [FU11] V, so. Pan, zoom, orbit presets.
- [FU12] U, so. Custom navigation request.
- [FU13] U, so. Orbit and the SOLIDWORKS preset.
- [FU14] U, so. Eight hours lost.
- [FU15] U and V, so. Autosave and active commands.
- [FU16] U, so. No recovery for untitled files.
- [FU17] U, so. Crash with no recovery files.
- [FU18] U, so. Dark mode thread.
- [FU19] V, so. S key.
- [FU20] V, so. Command search rationale.
- [FU21] U, so. Shortcut for the novice.
- [FU22] R, so. Trainer on the S key.
- [FU23] U, so. Novice pointed to S.
- [FU24] U, so. Fusion to Onshape article.
- [FU25] U, so. Navigation complaint (Maya).
- [FU26] U, so. Preset chosen for the trackpad.

### Blender

- [BL1] V, so. 2.80 interface notes.
- [BL2] V and U, so. Industry Compatible keymap task.
- [BL3] U, so. Bring back colourful icons.
- [BL4] U, so. Monochrome buttons.
- [BL5] U, so. New icons thread.
- [BL6] V, so. Human Interface Guidelines.
- [BL7] V, so. Best practices.
- [BL8] V, so. Dialogs.
- [BL9] V, so. UI paradigms (archived).
- [BL10] U, so. Industry standards thread.
- [BL11] V, so. Writing style.

### Other CAD

- [PL1] R, so. Plasticity review.
- [PL2] U, so. Rhino forum on Plasticity.
- [PL3] R, so. Plasticity presets.
- [PL4] R, so. Plasticity 2025.1.
- [PL5] U, so. Polycount impressions.
- [PL6] U, so. Onshape forum on Plasticity shortcuts.
- [PL7] V, so. Plasticity interface overview.
- [ON1] U, so. Onshape reviews.
- [ON2] U, so. Pop-up placement.
- [ON3] U, so. CAM Studio interface.
- [ON4] R, so. Onshape and Shapr3D comparison.
- [ON5] U, so. CAM Studio trackpad zoom.
- [ON6] U, so. What is wrong with a toolpath.
- [ZO1] V, so. Zoo command bar.
- [ZO2] V, so. Zoo top bar.
- [VC1] V, so. vcad navigation presets.
- [RH1] U, so. Rhino 8 Mac regression thread.
- [RH2] U, so. Docking containers.
- [RH3] U, so. Upgrade feels like a downgrade.
- [RH4] U, so. Pop-up obscures gumball.
- [FR1] U, so. FreeCAD windows lost.
- [FR2] U, so. Panels missing from menu.
- [FR3] V, so. Managing expectations.
- [FR5] R and U, so. Hackaday, February 2025.
- [FR6] R, so. Hackaday, April 2021.
- [FR7] U, so. Blog on FreeCAD naming.
- [FR8] U, so. Scroll wheel issue.
- [FR9] R, so. FreeCAD 1.1 summary.
- [FR11] U, so. FreeCAD reviews.
- [FR12] V, so. CAM walkthrough.
- [SW5] V, so. SOLIDWORKS command search.
- [BC1] V, so. BobCAD docking panes.

### CAM, slicers, control

- [MA1] R, so. Mastercam 2017.
- [MA2] U, so. Custom ribbon tabs.
- [MA3] U, so. Mastercam reviews.
- [MA4] R, so. Mastercam 2017 announcement.
- [MA5] U, so. Removing the ribbon bar.
- [FE1] U, so. FeatureCAM 2018.
- [FE2] U, so. Ribbon against toolbars.
- [VE1] V, so. Vectric interface overview.
- [VE2] U, so. Vectric VCarve Desktop thread.
- [VE3] U, so. VCarve remark.
- [VE4] U, so. Tutorials for VCarve and Fusion.
- [VE5] V, so. Z-Zero Position.
- [EA1] U, so. Carbide Create against Easel.
- [EA2] U, so. Homing and zero in Easel.
- [OF1] U, so. Why not Fusion.
- [MK1] R, so. Makera overview.
- [MK2] R (probable affiliate), so.
- [MK3] R (probable affiliate), so.
- [SL1] U, so. Ideal Bambu Studio.
- [SL2] U, so. Bambu Studio against Orca.
- [SL3] R, so. Orca against Bambu Studio.
- [GS1] V, so. gSender 1.0.
- [GS3] U, so. gSender thread.
- [GS4] V, so. Using gSender.
- [UG1] V, so. UGS usage.

### Cross-program behaviour

- [UN1] U, so. Undo and views.
- [UN2] U, so. Dissent on views in undo.
- [UN3] U, so. Revit.
- [UN4] U, so. AutoCAD.
- [UN5] U and V, so. Adobe 3D.
- [UN6] U, so. Blender camera undo.
- [DG1] U, so. Creo dialogs.
- [DG2] U, so. NX dialog.
- [DG3] U, so. SOLIDWORKS cut-list dialog.
- [SW1] U, so. Bambu Studio scroll wheel.
- [SW2] U, so. SOLIDWORKS scroll wheel.
- [SW3] U, so. Adobe scroll wheel.
- [SW4] U, so. Xfce scroll wheel.
- [DP1] U, so. Inventor on 4K.
- [DP2] U, so. PowerMill on 4K.
- [DP3] U, so. Simplify3D on 4K.
- [DP4] U, so. LightBurn icons.
- [DP5] U, so. FlatCAM high-DPI.

### Generic look

- [AI1] R, so. Spot the slop, July 2026.
- [AI2] R, so. Eight LLM UI smells.
- [AI3] R, so. Seven signs.
- [AI4] R, so. Tailwind indigo.
- [AI5] R, so. Detecting AI slop.
- [AI6] R, so. Pattern catalogue.
- [AI7] R, so. How to spot AI-generated design.
- [AI8] R, so. Ten signs.

### Design systems

- [DS1] V, so. DTCG stable announcement.
- [DS2] V, so. Technical reports 2025.10.
- [DS3] V, so. Resolver module.
- [DS4] V, so. `re_ui` design tokens.
- [DS5] V, so. `re_ui` hot reload.
- [DS6] R, so. WCAG 3 contrast, April 2026.
- [DS7] V, so. WCAG 3 introduction.
- [DS11] R, so. Token naming and Carbon.
- [DS12] R, so. Design-system guidance.
- [DS13] V, so. egui README.
- [DS14] V, so. egui accessibility.
- [DS16] R, so. Semantic tokens and density.
- [DS17] R, so. Naming conventions.

---

## Appendix: findings as CSV

```csv
id,question,hypothesis,claim,program,user_group,grade,date,url,quote
1,1,H13,Floating panels slowed heavy users and were reverted to fixed,Figma,professional,A,2024-10,https://www.figma.com/blog/our-approach-to-designing-ui3/,"The nail in the coffin was learning that they slowed people down."
2,1,H13,Floating panels waste space at the edges,Figma,professional,A,2024-08-07,https://forum.figma.com/suggest-a-feature-11/launched-fixed-panels-are-back-23789,"The new floating panels waste so much design space"
3,7,H13,Some users felt fixed panels were less modern,Figma,professional,B,2024-10,https://forum.figma.com/suggest-a-feature-11/shortcut-to-bring-back-floating-panels-in-ui3-20189/index3.html,"a feeling of claustrophobia"
4,4,H14,Browser panel disappears; reset does not always fix it,Fusion,hobbyist,A,2023,https://forums.autodesk.com/t5/fusion-support/browser-constantly-disappearing/td-p/12371285,"trying to get the disappeared parts to reappear"
5,4,H14,User lost the combo view and wanted a reset,FreeCAD,hobbyist,B,2022,https://forum.allaboutcircuits.com/threads/free-cad-windows-lost-wrong-size.185236/,"There is got to be a ""back to normal view"" button."
6,4,H14,Vendor publishes how to recover lost docking panes,BobCAD,all,C,,https://forum.bobcad.com/t/how-to-recover-your-docking-panes-in-the-v31-cnc-software-works-in-newer-versions-as-well/799,
7,4,H14,User re-floats panels on a second screen for every design,MitCad,experienced,C,2026-12-06,https://github.com/mitcad/Mitcad/issues/1232,"Every time. Every new design."
8,16,H12,Eight hours lost; user had assumed autosave,Fusion,professional,A,2018,https://forums.autodesk.com/t5/fusion-design-validate-document/latest-fusion-360-is-unstable-lost-over-8-hours-worth-of-work/m-p/7983172,"I assumed the application autosaves, which was a gigantic mistake"
9,16,H12,Recovery save is skipped while a command is active,Fusion,all,A,2017,https://forums.autodesk.com/t5/fusion-360-design-validate/autosave-not-working/td-p/6798679,"It will not run if you have a command active"
10,16,H12,No recovery copy for a file never saved,Fusion,all,B,2025,https://forums.autodesk.com/t5/fusion-design-validate-document/why-is-auto-recovery-not-working-at-all/m-p/13297875,
11,16,H12,Praised for no lost data,Onshape,professional,B,,https://www.capterra.com/p/164681/Onshape/reviews/,"Almost never crashes, no lost data"
12,9,H18,Fusion-like structure praised,SolidCraft,experienced,B,2026-10,https://news.ycombinator.com/item?id=50064840,"I do prefer the take on using Fusion as the UI base."
13,24,H20,Polish linked to hidden problems in AI-built software,SolidCraft,hobbyist,C,2026-10-17,https://hackaday.com/2026/10/17/solidcraft-is-parametric-automation-friendly-cad-for-desktop-and-browser/,"Clean, beautiful, and very functional, but usually with hidden serious problems"
14,14,H19,macOS users ask for the system menu bar,SolidCraft,experienced,C,2026-10-18,https://github.com/tangency-labs/solidcraft/issues/2361,"nothing on the macOS menu bar"
15,14,H19,Synchronous native file dialogs crashed the app,SolidCraft,all,B,2026-10,https://github.com/tangency-labs/solidcraft/issues/1088,
16,14,H19,Missing glyphs drawn as empty boxes,SolidCraft,all,B,2026,https://github.com/tangency-labs/solidcraft/pull/2956,
17,17,H5,Request for keyboard-first workflow and centred search,SolidCraft,experienced,C,2026-10,https://github.com/tangency-labs/solidcraft/issues/7054,"breaks the creative ""flow state"""
18,28,,Token lookups cost 24% of a frame until cached,SolidCraft,maintainer,C,2026,https://github.com/tangency-labs/solidcraft/pull/8935,
19,2,H2,Docked layout lost the workspace selector after redesign,MitCad,experienced,C,2026-11-19,https://github.com/mitcad/Mitcad/issues/476,"Docked mode is crazy"
20,1,H13,User finds the docked layout pointless after layouts converged,MitCad,experienced,C,2026-11,https://github.com/mitcad/Mitcad/issues/500,"the docked version is useless now"
21,4,H14,Navigation bar missing at start-up,MitCad,beginner,C,2026-11-07,https://github.com/mitcad/Mitcad/issues/185,"where did it go?"
22,19,H16,Refusal message too small and far from the work,MitCad,all,C,2026-12,https://github.com/mitcad/Mitcad/issues/1576,"There is a warning but it is small"
23,11,H7,Monochrome icons hard to tell apart,Blender,experienced,A,2019,https://blenderartists.org/t/i-completely-hate-the-new-monochrome-buttons/1148225,"everything looks like a great big glob of nothing"
24,23,H10,Mac users wanted a map from old to new,Rhino 8,professional,B,2024,https://discourse.mcneel.com/t/rhino-8-mac-docking-floating-containers-not-working/168865,"the stuff you used to find here is now there"
25,23,H10,New UI became default only after 87% had opted in,JetBrains IDEs,professional,B,2024-07-08,https://blog.jetbrains.com/blog/2024/07/08/the-new-ui-becomes-the-default-in-2024-2/,
26,2,H2,Tabs not visibly tabs after redesign,Fusion,experienced,C,2019,https://forums.autodesk.com/t5/fusion-360-design-validate/the-new-ui-why/td-p/8969869,"make it more obvious that the toolbar is actually tabbed"
27,1,,Ribbon costs clicks for power users,FeatureCAM,professional,C,2017,https://forums.autodesk.com/t5/featurecam-forum/featurecam-2018-released/m-p/7072272,"all this double and triple clicking"
28,1,,Power users replace the default ribbon with custom tabs,Mastercam,professional,C,,https://www.emastercam.com/profile/1385-jeff/content/page/7/,"Their default ribbon layout is not user friendly"
29,15,H11,View changes should not be undo steps,BricsCAD,professional,B,2019-01,https://forum.bricsys.com/discussion/34304,"Mixing Undos with View Changes is extremely irritating."
30,5,H4,Feature dialog covers the geometry to select,Onshape,professional,B,2017-03,https://forum.onshape.com/discussion/5965/more-intelligent-pop-up-window-placement,"the window covers the features I wish to select"
31,5,H4,Guideline: avoid modal dialogs,Blender,maintainer,B,,https://developer.blender.org/docs/features/interface/human_interface_guidelines/dialogs/,"Modal dialogs are not great design and should be avoided."
32,21,,Removing wheel-changes-value was welcomed,Bambu Studio,hobbyist,A,,https://forum.bambulab.com/t/feature-request-disable-scroll-wheel-in-prepare-menu/2618,"the scroll wheel no longer changes the values! It is so much better!"
33,18,H6,Vendor says navigation is the main learning curve,Fusion,all,C,2025,https://www.autodesk.com/products/fusion-360/blog/understanding-navigation-and-preferences-in-autodesk-fusion/,"the biggest learning curve in Autodesk Fusion isn't modeling, it's navigation"
34,18,H6,Presets added after reports that orbit did not work,vcad,all,C,2026,https://github.com/muni-works/vcad/pull/1203,"the mouse won't orbit"
35,17,H5,Trainer reaches commands through search,Fusion,experienced,B,,https://www.lynda.com/Fusion-360-tutorials/key/2810401/2825307-4.html,"I seldom go to the toolbar anymore"
36,10,H17,Dark theme thread with 227 replies,Fusion,all,A,2016-2022,https://forums.autodesk.com/t5/fusion-360-design-validate/dark-mode/td-p/6254347,
37,22,H8,Beginners steered to tools that hide jargon,Easel; Carbide Create,beginner,B,,https://forum.onefinitycnc.com/t/why-not-fusion-360/651,"let you get carving quickly without learning a lot of the lingo"
38,22,H8,Easel judged the easiest,Easel,beginner,B,,https://forum.easel.com/t/carbide-vs-easel/95708,"Easel is about as easy as it gets"
39,24,H8,Could not get started in FreeCAD; could in SolidCraft,FreeCAD; SolidCraft,beginner,C,2026-12,https://news.ycombinator.com/item?id=50790663,"just a horrendous UI, couldn't even get started"
40,9,H18,CAM module inconsistent with host product; user left,Onshape CAM Studio,experienced,C,2025,https://forum.onshape.com/discussion/comment/121787,"the UI doesn't feel like OnShape at all"
41,8,,Sparse shortcut-led interface rejected by icon users,Plasticity,professional,C,2023,https://discourse.mcneel.com/t/plasticity-new-software/152284?page=13,"hotkey memory madness"
42,8,,Reviewer finds it uncluttered but harder to navigate,Plasticity,reviewer,C,,https://www.creativebloq.com/3d/3d-software/forget-what-you-know-about-cad-plasticity-has-made-3d-modelling-fun-again,"simple and uncluttered"
43,19,H16,Pop-up dialogs resented,Bambu Studio,hobbyist,C,,https://forum.bambulab.com/t/lets-talk-about-my-ideal-version-of-bambu-studio/213135,"there are pop-up dialogs everywhere"
44,26,H17,Guideline: calm interface,Blender,maintainer,B,,https://developer.blender.org/docs/features/interface/human_interface_guidelines/best_practices/,"Keep the UI calm."
45,25,,Design Tokens format reached stable 2025.10,DTCG,maintainer,B,2025-10-28,https://w3.org/community/design-tokens/2025/10/28/design-tokens-specification-reaches-first-stable-version/,
46,25,,APCA removed from the WCAG 3 draft; method undecided,WCAG,reviewer,C,2026-04,https://adrianroselli.com/2026/04/wcag3-contrast-as-of-april-2026.html,
47,8,,Controller praised for thought; rival for sharper look,gSender,hobbyist,C,,https://community.carbide3d.com/t/gsender-from-sienci-labs-cncjs-based-sender/35937?page=3,"crafty and thoughtful"
48,6,,Icons tiny on a 4K screen regardless of system scale,Inventor,professional,B,2021,https://forums.autodesk.com/t5/inventor-forum/some-icons-are-tiny-on-a-4k-screen/m-p/10061050,
```

[SC1]: https://github.com/tangency-labs/solidcraft
[SC2]: https://news.ycombinator.com/item?id=50064840
[SC3]: https://hackaday.com/2026/10/17/solidcraft-is-parametric-automation-friendly-cad-for-desktop-and-browser/
[SC4]: https://docs.solidcraft.io/
[SC5]: https://docs.solidcraft.io/guide/getting-started.html
[SC6]: https://docs.solidcraft.io/dev/ui-kit.html
[SC7]: https://github.com/tangency-labs/solidcraft/issues/2361
[SC8]: https://github.com/tangency-labs/solidcraft/pull/4531
[SC9]: https://github.com/tangency-labs/solidcraft/issues/1088
[SC10]: https://github.com/tangency-labs/solidcraft/issues/1192
[SC11]: https://github.com/tangency-labs/solidcraft/pull/1114
[SC12]: https://github.com/tangency-labs/solidcraft/issues/1290
[SC13]: https://github.com/tangency-labs/solidcraft/pull/2956
[SC14]: https://github.com/tangency-labs/solidcraft/issues/20005
[SC15]: https://github.com/tangency-labs/solidcraft/issues/5394
[SC16]: https://github.com/tangency-labs/solidcraft/pull/9800
[SC17]: https://github.com/tangency-labs/solidcraft/pull/11853
[SC18]: https://github.com/tangency-labs/solidcraft/pull/18071
[SC19]: https://github.com/tangency-labs/solidcraft/pull/6071
[SC20]: https://github.com/tangency-labs/solidcraft/issues/7054
[SC21]: https://github.com/tangency-labs/solidcraft/issues/17858
[SC22]: https://github.com/tangency-labs/solidcraft/blob/main/docs/roadmap-detail.md
[SC23]: https://github.com/tangency-labs/solidcraft/issues/13304
[SC24]: https://github.com/tangency-labs/solidcraft/pull/8935
[SC25]: https://github.com/tangency-labs/solidcraft/pull/9468
[SC26]: https://github.com/tangency-labs/solidcraft/pull/10968
[SC27]: https://github.com/tangency-labs/solidcraft/pull/3690
[SC28]: https://github.com/tangency-labs/solidcraft/issues/12820
[SC29]: https://deniz.in/solidcraft-open-source-parametric-cad-in-rust-with-browser-and-mcp-support
[SC30]: https://lockergnome.com/solidcraft-open-source-rust-parametric-3d-cad-browser/
[SC31]: https://github.com/wdunn001/pcbcraft/pull/48
[SC32]: https://github.com/UCS-Care-Group/projectcraft/pull/21
[SC33]: https://news.ycombinator.com/item?id=50790663
[SC34]: https://news.ycombinator.com/item?id=50559429
[SC35]: https://solidcraft.tools/
[SC36]: https://github.com/tangency-labs/fieldcraft/pull/869
[MT1]: https://github.com/mitcad/Mitcad
[MT2]: https://github.com/mitcad/Mitcad/releases/tag/v0.12.0
[MT3]: https://github.com/mitcad/Mitcad/blob/main/docs/user-guide.md
[MT4]: https://github.com/mitcad/Mitcad/blob/main/docs/architecture.md
[MT5]: https://github.com/mitcad/Mitcad/issues/476
[MT6]: https://github.com/mitcad/Mitcad/issues/500
[MT7]: https://github.com/mitcad/Mitcad/issues/264
[MT8]: https://github.com/mitcad/Mitcad/issues/185
[MT9]: https://github.com/mitcad/Mitcad/issues/919
[MT10]: https://github.com/mitcad/Mitcad/issues/999
[MT11]: https://github.com/mitcad/Mitcad/issues/1232
[MT12]: https://github.com/mitcad/Mitcad/issues/1576
[MT13]: https://github.com/mitcad/Mitcad/issues/633
[MT14]: https://github.com/mitcad/Mitcad/issues/950
[MT15]: https://github.com/mitcad/Mitcad/issues/1586
[MT16]: https://github.com/mitcad/Mitcad/releases
[MT17]: https://github.com/mitcad/Mitcad/issues/1404
[MT18]: https://github.com/mitcad/Mitcad/issues/1454
[FG1]: https://www.figma.com/blog/our-approach-to-designing-ui3/
[FG2]: https://forum.figma.com/suggest-a-feature-11/launched-fixed-panels-are-back-23789
[FG3]: https://forum.figma.com/suggest-a-feature-11/shortcut-to-bring-back-floating-panels-in-ui3-20189/index3.html
[FG4]: https://forum.figma.com/t/ui3-feedback/77610/14
[FU1]: https://www.autodesk.com/products/fusion-360/blog/fusion-360-fresh-new-look/
[FU2]: https://forums.autodesk.com/t5/fusion-360-design-validate/the-new-ui-why/td-p/8969869
[FU3]: https://forums.autodesk.com/t5/fusion-support-forum/new-ui-is-very-confusing/m-p/9013905/highlight/true
[FU4]: https://www.autodesk.com/products/fusion-360/blog/august-13-2019-product-update-whats-new/
[FU5]: https://forum.langmuirsystems.com/t/fusion-360-new-user-interface/4690
[FU6]: https://forums.autodesk.com/t5/fusion-360-support/march-update-toolbar-scaling-issues-and-what-do-about-it/td-p/8654024
[FU7]: https://forums.autodesk.com/t5/fusion-support/browser-constantly-disappearing/td-p/12371285
[FU8]: https://forums.autodesk.com/t5/fusion-support/browser-keeps-disappearing/td-p/10899809
[FU10]: https://www.autodesk.com/products/fusion-360/blog/understanding-navigation-and-preferences-in-autodesk-fusion/
[FU11]: https://www.autodesk.com/products/fusion-360/blog/quick-tip-pan-zoom-orbit-preferences/
[FU12]: https://forums.autodesk.com/t5/fusion-360-ideastation-archived/better-ability-to-customize-pan-orbit-and-zoom-settings/idi-p/6520449
[FU13]: https://groups.google.com/g/padsandvicmo/c/ZbR_NGRBhfY
[FU14]: https://forums.autodesk.com/t5/fusion-design-validate-document/latest-fusion-360-is-unstable-lost-over-8-hours-worth-of-work/m-p/7983172
[FU15]: https://forums.autodesk.com/t5/fusion-360-design-validate/autosave-not-working/td-p/6798679
[FU16]: https://forums.autodesk.com/t5/fusion-design-validate-document/why-is-auto-recovery-not-working-at-all/m-p/13297875
[FU17]: https://forums.autodesk.com/t5/fusion-electronics-forum/crashed-and-no-recovery-files-hours-of-work-lost/m-p/11167900/highlight/true
[FU18]: https://forums.autodesk.com/t5/fusion-360-design-validate/dark-mode/td-p/6254347
[FU19]: https://www.autodesk.com/products/fusion-360/blog/quick-tip-the-s-key/
[FU20]: https://www.autodesk.com/products/fusion-360/blog/new-ways-to-access-commands-in-fusion-360/
[FU21]: https://forums.autodesk.com/t5/fusion-360-ideastation-archived/shortcut-fo-the-novice/idi-p/5967873
[FU22]: https://www.lynda.com/Fusion-360-tutorials/key/2810401/2825307-4.html
[FU23]: https://forums.autodesk.com/t5/fusion-support-forum/tutorial-assistance/m-p/7317777
[FU24]: https://www.printables.com/article/from-fusion-to-onshape-my-cad-workflow-rebuild-J5EMv45
[FU25]: https://forums.autodesk.com/t5/fusion-support/navigation-and-view/td-p/7072025
[FU26]: https://forums.autodesk.com/t5/fusion-design-validate-document/scroll-orbit-preferences-don-t-change/td-p/11876267
[BL1]: https://wiki.blender.org/release_notes/2.80/ui/
[BL2]: https://projects.blender.org/blender/blender/issues/54963
[BL3]: https://devtalk.blender.org/t/please-bring-back-the-colorful-icons/9214
[BL4]: https://blenderartists.org/t/i-completely-hate-the-new-monochrome-buttons/1148225
[BL5]: https://blenderartists.org/t/new-icons-for-blender-2-8/1112701?page=55
[BL6]: https://developer.blender.org/docs/features/interface/human_interface_guidelines/
[BL7]: https://developer.blender.org/docs/features/interface/human_interface_guidelines/best_practices/
[BL8]: https://developer.blender.org/docs/features/interface/human_interface_guidelines/dialogs/
[BL9]: https://wiki.blender.org/wiki/User:ThatAsherGuy/UI_Paradigms
[BL10]: https://devtalk.blender.org/t/blender-2-8-industry-standards-already-please/6185
[BL11]: https://wiki.blender.org/wiki/Human_Interface_Guidelines/writing_style/
[PL1]: https://www.creativebloq.com/3d/3d-software/forget-what-you-know-about-cad-plasticity-has-made-3d-modelling-fun-again
[PL2]: https://discourse.mcneel.com/t/plasticity-new-software/152284?page=13
[PL3]: https://digitalproduction.com/2023/10/04/plasticity-3d-cad-for-artists/
[PL4]: https://www.cgchannel.com/?p=165220
[PL5]: https://polycount.com/discussion/238217/plasticity-learning-exercises
[PL6]: https://forum.onshape.com/discussion/20631/plasticity-1-0-released
[PL7]: https://doc.plasticity.xyz/plasticity-essentials/user-interface-overview
[ON1]: https://www.capterra.com/p/164681/Onshape/reviews/
[ON2]: https://forum.onshape.com/discussion/5965/more-intelligent-pop-up-window-placement
[ON3]: https://forum.onshape.com/discussion/comment/121787
[ON4]: https://www.g2.com/compare/onshape-vs-shapr3d
[ON5]: https://forum.onshape.com/discussion/comment/98400
[ON6]: https://forum.onshape.com/discussion/29324/how-can-i-figure-out-what-is-wrong-with-a-cam-studio-tool-path
[ZO1]: https://docs.zoo.dev/docs/zoo-design-studio/features/workspace/command-bar
[ZO2]: https://zoo.dev/docs/zoo-design-studio/features/workspace/top-bar
[VC1]: https://github.com/muni-works/vcad/pull/1203
[RH1]: https://discourse.mcneel.com/t/rhino-8-for-mac-is-a-massive-regression-in-ui-ux-and-function/175114
[RH2]: https://discourse.mcneel.com/t/rhino-8-mac-docking-floating-containers-not-working/168865
[RH3]: https://discourse.mcneel.com/t/upgrade-to-8-feels-like-a-ui-downgrade-from-7/171097
[RH4]: https://discourse.mcneel.com/t/pop-up-window-obscures-dragging-with-gumball/209389
[FR1]: https://forum.allaboutcircuits.com/threads/free-cad-windows-lost-wrong-size.185236/
[FR2]: https://tracker.freecad.org/view.php?id=3736
[FR3]: https://wiki.freecad.org/FreeCAD_Managing_Expectations
[FR5]: https://hackaday.com/2025/02/08/software-in-progress
[FR6]: https://hackaday.com/2021/04/03/when-the-right-tool-is-wrong
[FR7]: https://walkerriley.github.io/posts/freecad
[FR8]: https://tracker.freecad.org/view.php?id=377
[FR9]: https://medium.com/@Re-News/freecad-1-1-arrives-with-major-ux-core-and-engineering-workflow-enhancements-bd5f3bfec0e1
[FR11]: https://www.capterra.com/p/167527/FreeCAD/reviews/?page=4
[FR12]: https://wiki.freecad.org/CAM_Walkthrough_for_the_Impatient/en
[SW5]: https://help.solidworks.com/2025/English/SolidWorks/Sldworks/t_searching_commands.htm
[BC1]: https://forum.bobcad.com/t/how-to-recover-your-docking-panes-in-the-v31-cnc-software-works-in-newer-versions-as-well/799
[MA1]: https://www.engineering.com/?p=17341
[MA2]: https://www.emastercam.com/profile/1385-jeff/content/page/7/
[MA3]: https://g2.com/products/mastercam/reviews
[MA4]: https://ctemag.com/node/23178
[MA5]: https://www.emastercam.com/tags/custimization/
[FE1]: https://forums.autodesk.com/t5/featurecam-forum/featurecam-2018-released/m-p/7072272
[FE2]: https://forums.autodesk.com/t5/featurecam-forum/featurecam-2018-corrupted-ui/m-p/7783470
[VE1]: https://docs.vectric.com/docs/V12.0/Aspire/ENU/Help/form/interface-overview/index.html
[VE2]: https://community.carbide3d.com/t/vectric-vcarve-desktop/26280
[VE3]: https://community.carbide3d.com/t/is-anyone-using-plasticity/78569
[VE4]: https://groups.google.com/g/hatchstigansach/c/WhMStiaV37Y
[VE5]: https://docs.vectric.com/docs/V12.0/VCarveDesktop/ENU/Help/page/single-page/index.html
[EA1]: https://forum.easel.com/t/carbide-vs-easel/95708
[EA2]: https://discuss.inventables.com/t/frustrations-with-easel/95685
[OF1]: https://forum.onefinitycnc.com/t/why-not-fusion-360/651
[MK1]: https://core-electronics.com.au/guides/makera-carvera-overview-the-best-beginner-cnc-mill/
[MK2]: https://thebackyardmag.com/carvera-air-review/
[MK3]: https://homeandgardenbyprime.com/carvera-air-review/
[SL1]: https://forum.bambulab.com/t/lets-talk-about-my-ideal-version-of-bambu-studio/213135
[SL2]: https://forum.bambulab.com/t/bambu-studio-is-still-lagging-while-orca-keeps-fixing-what-bambu-ignores/250577
[SL3]: https://www.obico.io/blog/orca-slicer-vs-bambu-studio/
[GS1]: https://sienci.com/2021/11/02/gsender-1-0-is-now-here-simple-and-powerful-control-of-grbl-cncs/
[GS3]: https://community.carbide3d.com/t/gsender-from-sienci-labs-cncjs-based-sender/35937?page=3
[GS4]: https://resources.sienci.com/view/gs-using-gSender/
[UG1]: https://www.github.com/winder/Universal-G-Code-Sender/wiki/Usage
[UN1]: https://forum.bricsys.com/discussion/34304
[UN2]: https://forum.bricsys.com/discussion/comment/15853
[UN3]: https://forums.autodesk.com/t5/revit-architecture-forum/remove-camera-move-from-undo-redo/m-p/12273037
[UN4]: https://forums.autodesk.com/t5/autocad-forum/zoom-and-pan-should-not-be-part-of-the-design-history/m-p/12802877
[UN5]: https://community.adobe.com/feature-requests-522/add-view-and-camera-edits-to-the-undo-redo-history-stack-1497687
[UN6]: https://projects.blender.org/blender/blender/issues/92099
[DG1]: https://community.ptc.com/creo-modeling-questions-5/dialog-boxes-cover-toolbar-19269
[DG2]: https://eng-tips.com/threads/quot-x-quot-the-dialog-please.350948
[DG3]: https://forum.solidworks.com/thread/234102
[SW1]: https://forum.bambulab.com/t/feature-request-disable-scroll-wheel-in-prepare-menu/2618
[SW2]: https://3dswym.3dexperience.3ds.com/question/solidworks-user-forum/any-way-to-prevent-the-mouse-scroll-wheel-from-affecting-the-value-of-a-feature_doGc3g7PTHerTMjAqC6kxA
[SW3]: https://community.adobe.com/feature-requests-530/enhancement-request-addressing-annoying-interface-behavior-during-panel-scrolling-1214493
[SW4]: https://forum.xfce.org/viewtopic.php?id=14278
[DP1]: https://forums.autodesk.com/t5/inventor-forum/some-icons-are-tiny-on-a-4k-screen/m-p/10061050
[DP2]: https://forums.autodesk.com/t5/powermill-forum/icon-size-on-4k-screens/m-p/7613963
[DP3]: https://forum.simplify3d.com/viewtopic.php?p=63890
[DP4]: https://forum.lightburnsoftware.com/t/new-version-of-lightburn-icons-blurry/16796
[DP5]: https://bitbucket.org/jpcgt/flatcam/issues/295/preferences-unreadable-on-high-dpi
[AI1]: https://world.hey.com/kostac/spot-the-slop-a-ui-designer-s-guide-to-fixing-ai-defaults-4c448c9c
[AI2]: https://aiweekly.co/alerts/gist-names-eight-llm-ui-smells-blames-rlhf-and-training-data
[AI3]: https://www.thefountaininstitute.com/blog/signs-vibe-coded-ui
[AI4]: https://dev.to/alanwest/why-every-ai-built-website-looks-the-same-blame-tailwinds-indigo-500-3h2p
[AI5]: https://github.com/Laith0003/ux-skill/wiki/How-to-detect-AI-slop-in-your-design
[AI6]: https://cdn.jsdelivr.net/npm/pixelslop@0.3.8/dist/skill/resources/ai-slop-patterns.md
[AI7]: https://uxplanet.org/how-to-spot-ai-generated-design-697aaabe76c8
[AI8]: https://pub.towardsai.net/10-signs-of-ai-generated-design-and-how-to-make-yours-not-look-like-it-482ff7da81fc
[DS1]: https://w3.org/community/design-tokens/2025/10/28/design-tokens-specification-reaches-first-stable-version/
[DS2]: https://www.designtokens.org/tr/2025.10/
[DS3]: https://www.w3.org/community/reports/design-tokens/CG-FINAL-resolver-20251028/
[DS4]: https://docs.rs/crate/re_ui/0.22.1/source/src/design_tokens.rs
[DS5]: https://docs.rs/crate/re_ui/latest/source/src/hot_reload_design_tokens.rs
[DS6]: https://adrianroselli.com/2026/04/wcag3-contrast-as-of-april-2026.html
[DS7]: https://w3.org/wai/wcag3
[DS8]: https://blog.jetbrains.com/blog/2024/07/08/the-new-ui-becomes-the-default-in-2024-2/
[DS9]: https://blog.jetbrains.com/idea/2023/03/new-ui-enhancements-in-intellij-idea-2023-1/
[DS10]: https://blog.jetbrains.com/idea/2024/10/bridging-the-gap-between-the-classic-and-new-uis/
[DS11]: https://www.netguru.com/blog/design-token-naming-best-practices
[DS12]: https://cdn.jsdelivr.net/npm/@hegemonart/get-design-done@1.60.4/reference/design-system-guidance.md
[DS13]: https://docs.rs/crate/egui/0.34.2/source/README.md
[DS14]: https://raw.githubusercontent.com/emilk/egui/main/docs/accessibility.md
[DS15]: https://blog.jetbrains.com/?p=354094/
[DS16]: https://sia.hackernoon.com/semantic-design-tokens-that-scale-across-platforms
[DS17]: https://www.alwaystwisted.com/articles/design-token-naming-conventions
