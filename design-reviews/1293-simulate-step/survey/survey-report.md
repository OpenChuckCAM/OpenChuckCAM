

<pasted_content id="d925">
document:
# What users like and dislike about simulation in CAM software

Research report for OpenChuckCAM. Compiled 16 December 2026.

**How to read the citations.** Each bracketed code, such as [F8], is a link to the source. Section 9 lists every source with its date, type and what it supports. "Snippet only" means I relied on the search-result extract and did not open the page. "bk" means background knowledge that I did not verify in this survey.

---

## 1. Summary

Ten findings that should most change the design of a simulation screen.

1. **Users confuse "collision" and "gouge", and the screen does not help them.** In Fusion, red on the timeline means the holder or shank touched stock. Red on the stock means too much material was cut. The two do not line up, and users read one as the other [F9] [F10] [F11]. Use different words, colours and places for each. *Confidence: high.*
2. **A reported problem must stop playback and take the user to it, every time.** "Stop on collision" that works when jumping but not when playing, or fails at high speed, is a repeated Fusion complaint [F7] [F8] [F9]. *High.*
3. **Speed settings that change what is checked destroy trust.** Fusion's "Fast" stock mode drops collision checks, the comparison colours and the true stock shape, and it came back as the default after an update [F6]. Vectric and Carbide Create previews hide real cuts at low resolution [V5] [CC2]. *High.*
4. **Time estimates are widely distrusted.** They ignore acceleration, and Fusion shows three different times in three places [F15]. Makera's were well off at first [M1]. *High.*
5. **If simulation is slow, users stop using it, and parts get scrapped.** One Fusion user lost a part valued at $40,000 after the simulation would not load [F1]. Vendors are answering with GPU simulation [F23] and rewritten visualisers [GS2]. *High.*
6. **Rotary users are the ones most often told "the simulation looked perfect" before the machine did something else.** The cause is usually the post-processor or machine set-up, which a toolpath simulation never sees [F16] [F17] [F18] [F20] [V8]. *Medium to high.*
7. **Rotary users want the part to turn as it does on the machine.** A tool orbiting a fixed part was an explicit Fusion complaint [F19]. Wrapped previews that distort the part confuse users of Vectric and Carveco [V1] [CV1]. *Medium.*
8. **Makera users had no 4th-axis preview in Makera CAM as of January 2026** [M1]. The community has since built stock simulation into the controller's G-code viewer, with a trailing "ghost" path, tool-change flags and time to next tool change [M2] [M3]. Users of our reference machine built these for themselves. *Medium.*
9. **Holder and shank collision is the missing check hobby users ask for first.** It is an open FreeCAD request [FC6], Makera has just added tool collision detection [M4], and a Fusion user crashed after choosing not to simulate the holder [F24]. *Medium.*
10. **Say plainly what is not checked, next to the result.** FreeCAD's own developers call their simulator "a visual aid, not a safety check" [FC5]. Users who meet one crash the simulation did not show stop trusting the whole product [F12] [F17]. Linking the path to its G-code line is valued wherever it exists [NV1] [UG1] [F14]. *Medium.*

---

## 2. Method and coverage

**What I did.** I ran 30 web searches and opened 11 pages in one session; three more page fetches failed. I searched vendor forums, independent forums, issue trackers, review sites, release notes and documentation. I gave weight to posts from 2021 onwards.

**Choices I made where the brief was open.**

- Quotations are shorter than the brief allows: under 15 words, and no more than one per source. Everything else is paraphrase.
- Where a forum page showed no date, I say "date not seen". I did not guess dates from thread numbers.
- Length: about 7,300 words of prose, a little over the aim, so that all 16 themes and 12 questions are covered.
- I added products that came up for desktop rotary users: the Carvera Community Controller, Snapmaker Luban, PixelCNC, PTC Creo (as a reference pattern) and two third-party FreeCAD simulators.

**What I could not reach.**

- **Reddit and YouTube: nothing.** No search returned Reddit or YouTube pages and I opened none. The report therefore has no video timestamps and under-represents hobby voices who post there.
- **FreeCAD wiki** (CAM SimulatorGL page): blocked by bot protection. I used the search extract.
- **FreeCAD GitHub issue #29758**: the fetch service hit its rate limit twice. I used the search extract.
- **Fusion's help page for the Simulate dialog**: not found by search. My layout description of Fusion is therefore partial.
- Practical Machinist, CNCZone, Hobby-Machinist and Home Shop Machinist returned almost nothing recent on simulation.

**Coverage is uneven.** Fusion dominates because its forum is large, indexed and dated. For most small tools I found one or two user remarks. Treat cross-product claims as "Fusion plus supporting cases", not as a balanced sample.

| Product | Tier | User sources found | Opened | Notes |
|---|---|---|---|---|
| Autodesk Fusion | 1 | about 25 threads | 6 | Strong. Many are snippet only. |
| Makera CAM / Makera Studio | 1 | 1 magazine review, 1 forum user, 2 low-quality review sites | 2 | Thin. Vendor release notes help. |
| Carvera Community Controller | added | 0 user posts; community-written docs | 2 | Shows what users built for themselves. |
| FreeCAD CAM | 1 | 3 users, 4 issue-tracker items | 0 | All snippet only. |
| DeskProto | 1 | 0 on simulation | 0 | Vendor pages only. |
| Vectric VCarve / Aspire | 1 | 5 | 1 | Main rotary thread is from 2015. |
| Kiri:Moto | 1 | 5 forum posts | 0 | Snippet only. |
| Carbide Create | 1 | 4 | 0 | Old threads, dates not seen. |
| Estlcam | 1 | 2 | 0 | Snippet only. |
| Carveco | 1 | 2 | 0 | Snippet only. |
| MillMage | 1 | 1 | 0 | Snippet only. |
| MeshCAM | 1 | 0 useful | 0 | No evidence found. |
| CAMotics | 1 | 3 | 0 | Snippet only. |
| NC Viewer | 1 | 3 | 0 | Snippet only. |
| gSender | 1 | 4 plus release notes | 0 | Snippet only. |
| UGS | 1 | 1 plus feature list | 0 | Snippet only. |
| CNCjs, bCNC, Candle | 1 | 1 old remark on bCNC | 0 | No evidence found for CNCjs or Candle. |
| Mastercam | 2 | 3 | 0 | Old or undated. |
| SolidCAM | 2 | 1 review-site page | 0 | Reviewer and date not confirmed. |
| SprutCAM | 2 | 1 (2019) | 0 | Too old to rely on. |
| Onshape CAM Studio | 2 | 2 | 0 | Early-access users. |
| BobCAD, RhinoCAM, Alibre CAM, CamBam, ESPRIT, OneCNC, HSMWorks | 2 | 0 | 0 | No evidence found. |
| Vericut and other tier 3 | 3 | vendor pages only | 0 | Used for reference only. |

---

## 3. Themes across products

### 3.1 Getting in and out

**What users like.** Vectric's preview sits beside the toolpath list, and a "Reset Preview" then double-click on the toolpath is the taught way back to editing [V3] [V4] (vendor and trainer; high for the layout, low for user feeling). Makera Studio is sold on putting CAM, simulation and machine control in one workspace [M5] (third-party news, snippet only).

**What users dislike.**

- Settings that do not stick. A Fusion user complained of having to switch on the stock view and toolpath display every time they simulate [F2] (one user, old, date not seen; low).
- Results that silently fail to follow edits. Snapmaker Luban users report the simulation image not refreshing after a toolpath change until a visibility icon is toggled [SL1] (one user, date not seen; low). An Onshape CAM Studio tester found the studio said updates were needed and then refused to update [ON3] (one user, early-access programme; low).
- Automatic recomputation that blocks editing. Fusion's "in-process stock" (the stock as cut so far, kept up to date for every operation) makes large files slow. Autodesk staff advise turning it off [F3], and users in the scrapped-part thread had done so [F1] (two threads, 2022; medium).
- Needing to replay everything. A Fusion user reported that simulating operation 3 of 7 no longer started from the stock left by earlier operations [F22c] (one user, date not seen; low).

**Disagreement.** None stated. But users dislike both extremes: stale results without notice, and updates that freeze the program.

**What this suggests.** Keep simulation in the editing workspace. Recompute in the background, mark results as out of date at once, and never block editing or clear the view while doing so.

### 3.2 Playback controls

**What users like.** Fusion has a "Go to end of toolpath" button and a "Go to next operation" button, and forum regulars use them as the normal way to get a result [F7] [F8] (snippet and opened; medium).

**What users dislike.**

- **Too fast to see.** A Fusion woodworker said the simulation "plays at hyperspeed" and could not be slowed; he wanted real time at the programmed feed [F5] (hobby, date not seen). Another reported it running start to finish instantly whatever the slider said [F4] (date not seen). Two users; medium.
- **Too slow to finish.** A Kiri:Moto user found the animation near real time on an old CPU despite pressing speed-up several times [KM3] (hobby, November 2020; low).
- **No step back.** A SolidCAM reviewer noted that in simulation "you cant do a backward step" [SC1] (G2 review; reviewer and date not seen; low).
- **Stepping back corrupts the stock.** In Fusion, stepping back and replaying gave a different stock; the workaround was to "toggle stock off and on again after you step backward in simulation" [F9] (Autodesk engineer, November 2021; a fix was promised; medium).

**Defaults and shortcuts.** No source states the default speed or start position for any product. The Carvera community controller added configurable shortcuts [M3]; no user comment found.

**What this suggests.** Offer few speeds, make them honest (a real-time option and a "whole program in N seconds" option cover the two complaints), and make reverse stepping exact or do not offer it.

### 3.3 The timeline

**What exists.** Fusion's timeline carries red marks for collisions [F9]. In machine simulation, "Red segments on the timeline represent collisions", black lines mark where collision state changes, and hovering or clicking gives detail [F14] (vendor, December 2024). The Carvera community controller puts tool-change flags on its playback bar; hovering shows the time until that change [M3].

**What users like.** No direct praise found. The Carvera flags were built by users, which shows demand (low to medium).

**What users dislike.** Red marks that playback does not stop at. One Fusion user saw several red bars the simulation ran straight through and could not tell whether they were real [F11] (snippet only, about 2023; low alone, medium with [F8]).

**Units, ranges, loops.** No evidence found for any product.

**Scrubbing.** The Carvera controller updates the stock as the slider is dragged [M3]. A MillMage user asked for a slider to "sync the preview in Millmage based on the current line of the job" [MM1] (hobby, about August 2025, snippet only; low).

**What this suggests.** Mark operations, tool changes and problems on one timeline, and make every mark a jump target. The evidence does not settle the unit.

### 3.4 Seeing the stock

**What users like.** FreeCAD 1.0's new simulator drew warm praise: "The new path/stock simulator is WAY faster/better than it was" [FC1] (hobby, LinuxCNC forum, thread begun December 2024, snippet only; one user). Vectric's realistic material preview is used as a customer proof, with a "Save Preview Image" button [V3] [V7] (vendor and reseller; medium for the use, since forum users refer to it as routine [V9]).

**What users dislike.**

- **Low-resolution stock that lies.** Vectric helpers often trace "wrong" previews to preview resolution; one user replied "where on earth do I find this" [V5] (date not seen). Carbide Create's 3D preview runs an optimisation that drops small features, so real cuts go missing from the picture [CC2]. A user called the result "not so pretty to look at" for customer proofs [CC1]. Three or more users across two products, mostly old; medium.
- **A fast mode that changes the shape.** Fusion's "Fast (3 axis)" mode draws a bounding box instead of the real stock [F6] (several users, 2020; medium).
- **Wrong tool, silently.** FreeCAD's new simulator replaced an invalid tool with a 1/4 inch one and showed it chewing up the part, with no message [FC6c] (one user, about August 2025, snippet only; low).

**Starting from an earlier stock; saving the stock.** Fusion users have long asked to carry cut stock into the next set-up. The route is "Save Stock" to STL and re-import, which arrives at ten times the size and has produced corrupt files [F22b] (several users, dates not seen; medium).

**What this suggests.** Our 0.1 mm height-field is finer than what most hobby tools show, which is an asset. Never let a display or quality setting alter what is checked, and say on screen what resolution the picture represents.

### 3.5 Comparing stock with the model

**What exists.** Fusion has a "Comparison" colourisation in standard mode only [F6b]. DeskProto has shown rest material in green since version 4, and also where too much is removed [D3] (vendor, old). A proof-of-concept FreeCAD add-on checks the simulated result against the job's model [FC7a].

**What users dislike.**

- **The feature vanishes with the mode.** A Fusion user thought comparison had been removed; he was in Fast mode [F6b] (September 2020).
- **Red means two things.** An Autodesk engineer had to explain that red on the stock in comparison mode shows gouges, which ruin the part, while red on the timeline shows collisions, which endanger the tool; the two do not correspond [F9]. Another user had a real crash and asked why no collision was flagged; staff answered that it was a gouge, not a collision [F10] (two threads, late 2021; medium to high).
- **It can be wrong.** In the scrapped-part case the finished stock simulation showed a perfect part although the real part was gouged [F1] (one user, July 2022; low as a general claim, high in impact).
- **Jumping to the end can degrade it.** In an Inventor CAM thread, a user advised playing through instead of jumping to the end to get the best comparison result [F25] (one user, date not seen, snippet only; low).

**Finding the worst spot.** No product was found that lists the worst deviation and jumps to it. No evidence found.

**What this suggests.** One panel, one legend, plain words. Keep "too much removed" and "holder hit something" visibly separate. A "largest overcut: go there" link would be new among the products surveyed.

### 3.6 Collisions and errors

**What is checked.** Fusion checks flute, shaft and holder against stock, selectable [F21b]; machine simulation adds machine parts and fixtures [F14]. Onshape CAM Studio's machine simulation stops on a collision and colours the faces red [ON1] (vendor). PTC Creo's dialog offers "Stop at Collision" and "Stop at Gouge"; pressing play again runs to the next one, and a report lists gouges [PT1] (vendor documentation).

**What users like.** Regulars treat a Fusion collision warning as worth heeding; one said he had learned to pay attention because it is more often right than wrong [F26] (one user, old; low).

**What users dislike.**

- **Stop on collision that does not stop.** "if I play the simulation the tool never stops it just turns red" [F8] (December 2023; Autodesk confirmed a bug). An earlier thread blamed the speed slider being too fast [F9]. An older thread is titled *"Stop on collision" being ignored in simulation* [F7] (date not seen). Three threads; high.
- **False alarms.** "Ghost" collisions on drilling [F8], on internal threading [F26], and holder-collides messages where no contact exists [F27] (three or more users, dates mostly not seen; medium).
- **Missed crashes.** A 5-axis job crashed on the 13th of 24 slots; Autodesk said Fusion "currently lacks the ability to simulate connections between toolpaths" [F12] (September 2023; staff later suspected the control). Linking moves between operations are exactly where a rotary program is most at risk.
- **Users switch the check off.** A user whose holder hit the part on the machine wrote "We do not simulate with the holder." [F24] (one user, about 2021, snippet only).

**Hobby tools.** FreeCAD has no collision detection and two open requests for it [FC5] [FC6]. A PixelCNC user asked for the holder to be drawn and crashes shown red [PX1]. Makera Studio 0.1.3.0 "Enhanced the machining preview with tool collision detection and 3D tool geometry visualization." [M4].

**What this suggests.** Add holder and shank against stock first. Stop exactly at the first event at any speed, list all events, and let "play" continue to the next, as Creo does.

### 3.7 Machine simulation

**Who wants it.** Production users expect it. Hobby and small-shop evidence is mixed.

- **Set-up cost is the barrier.** Fusion needs a machine definition, a model and correct kinematics; forum help threads for 4th-axis machines are long, and machine simulation will not run if the post-processor carries its own kinematics [F28] [F29] (many users, dates not seen; high). An OpenBuilds user had G-code working and was "still working out" machine simulation [F30] (hobby, December 2023).
- **It arrived uninvited.** When Fusion turned machine simulation on by default for set-ups with a machine, users found the view stuck at the tool viewpoint and asked how to get plain simulation back [F13] (two or more users; medium).
- **Makera owners cannot easily use it.** A Carvera owner got an error from "Simulate with Machine" for 4-axis work, and then a simulation in which tool and stock origins disagreed [F20] (one user, about February 2025, snippet only).

**Disagreement.** Small-shop Fusion users ask for it when they have a real collision worry (dust boot, rotary) [F21]. Others want it out of the way [F13].

**What this suggests.** For a Z1 with a rotary, ship the machine, chuck and tailstock ready-made so there is no set-up. A generic machine builder is where hobby users give up.

### 3.8 Rotary and 4-axis specifics

**Part turns or tool orbits.** An archived Fusion idea asked for the part to sit on its rotary so users "see the spindle and the parts move as they really will in the machine" [F19] (date not seen, old; the poster said everyone he had asked agreed). Another user was puzzled that the spindle rotated around the body [F19b] (date not seen). Fusion's answer is machine simulation. Two users; medium, old.

**Wrapped previews.** Vectric wraps a flat job round a cylinder. A senior forum member found "the preview does not necessarily show what is actually being cut" [V1] (2015), and a newcomer expected to see the part as a cylinder and did not. Vectric's version 12 documentation still warns that the wrapped simulation "may not be a 100% accurate representation" [V2], so the complaint holds. Carveco added rotary-view simulation and a user at once asked "Are the rotary views supposed to be distorted?" [CV1] (date not seen). Three users, two products; medium.

**True rotary simulation.** DeskProto said rotary simulation had been requested many times and was hard to build [D2] (vendor; the two vendor pages I saw do not settle whether it arrived in version 7.1 or 8 [D1]). FreeCAD's simulator "will not display rotation of path" [FC4] (forum helper, about November 2023), and a 2026 tracker item says multi-axis work has not yet reached either simulator [FC5]; a pull request for indexed (3+2) support was opened on 6 November 2026 [FC7c]. CAMotics does not recognise a rotary axis [CA1] (hobby, 2026).

**Viewers get rotary wrong.** A builder found UGS and NC Viewer both drew an A-axis sweep as a straight line; UGS later fixed it [UG2] (date not seen). gSender's visualiser misdraws a rotary mounted along Y [GS4].

**Limits of height-field methods.** The Carvera controller's cylindrical engine states "Undercuts cannot be represented" and cutting below the centre line is unsupported; it switches to voxels for off-axis moves [M2].

**Unwrapped views, section views, A-axis winding.** No evidence found of users asking for an unwrapped simulation view, a section view for rotary, or A-axis limits in simulation.

**What this suggests.** Turning the part under a fixed tool matches what users asked for. Say clearly where a radial height-field cannot represent the cut, as the Carvera documentation does.

### 3.9 Toolpath display during playback

**What exists.** The Carvera community controller's "Ghost display" draws older moves faint and recent ones solid, giving a trailing highlight [M3]. Makera's own preview draws cutting moves green and rapids red [M7]. UGS colour-codes segments [UG1].

**What users like and dislike.** Almost no direct comment found. One DeskProto vendor note says drawing the cutter at true size can hide what the user wants to see, so it is optional [D2].

**What this suggests.** The ghost trail is the only display mode I found that users built for themselves. It is the best-supported default.

### 3.10 G-code alongside

**What users like.**

- **Path to line.** A Carbide 3D forum user prefers the online viewer because you can "click anywhere on the toolpath and it shows which G-code line" it is [NV1] (hobby, date not seen). A LinuxCNC user asked how to get the same thing in his tool [LC1].
- **Line to path.** UGS highlights selected rows in the visualiser and can run from a selected row [UG1] (project feature list). G-Wizard Editor moves the tool when a line is clicked [GW1] (vendor). Fusion's machine simulation now shows NC code that follows playback, and clicking a line moves the simulation [F14] (vendor, December 2024).
- **Stepping.** A CAMotics user called it critical to "step though the program, line by line" and asked for breakpoints [CA2] (date not seen). gSender added a G-code stepper to its pendant in 1.7.0-Edge [GS5].

**Internal toolpath against posted code.** A Practical Machinist poster wrote "G-Code verification lets me be a lot more confident at the machine" than simulating the CAM's internal data, with the caveat that it is only as good as the modelled set-up [PM1] (production, date not seen, old). Vendors of G-code simulators make the same argument [VC1] [GW2] (commercial tie). Hobby users act on it. A Kiri:Moto user checks output in CAMotics before milling [KM2]. Carbide Create users are pointed to third-party G-code simulators [CC1]. A FreeCAD helper sends rotary users to NC Viewer [FC4].

**What this suggests.** Hobby users already run a second tool on the posted file. Simulating the posted G-code, and showing it line by line, would remove that step and answer finding 6.

### 3.11 Numbers and reports

**Machining time.** The strongest complaint in this theme. A long Fusion thread is titled *Machining time estimates are junk*; one reply reads "The time estimates are usually off by at least a factor of 2" [F15] (many users, 31 replies, over 15,000 views; dates not seen). The same job showed 1:54, 2:49 and 2:29 in three places. Autodesk staff confirmed no acceleration model and suggested a per-machine scale factor. A later thread reports the same for drilling [F15b] (date not seen). Make: found Makera CAM's estimates off, improving with updates [M1]. gSender users saw the time-to-finish stuck on a large file [GS3]; the Carvera controller now uses machine limits for 4th-axis estimates [M3]. High.

**Why it matters to users.** Quoting jobs, and one hobby user who must stop before night for the neighbours [F15].

**Other numbers.** No user comment found on distance, volume removed, per-operation breakdown, position readouts, set-up sheets or video export. A Fusion 4th-axis user found the simulation's two position readouts disagreed [F16] (date not seen, snippet only).

**What this suggests.** Show one time, in one place, from one model, and say what it assumes. A sum of moves at programmed feed should be labelled as a lower bound.

### 3.12 Inspecting

**Measuring.** Asked for in Fusion: "The ability to directly measure/inspect the cam simulation would be pretty nice" [F22a] (old idea thread). A later thread asks the same and is answered with a how-to link [F22] (two users, dates not seen; low to medium).

**Section views.** Fusion lists them in its tutorial [F31]; no user comment found. **Which operation cut this:** no evidence found in any product.

**What this suggests.** Hover-to-read deviation, which we have, already answers part of the measuring wish. Measuring is asked for more than sectioning in what I found, but the evidence is thin.

### 3.13 Waiting

**What users dislike.**

- Fusion: files of about 120 toolpaths per set-up became unusable; simulation would not load [F1] (several users, July 2022; partly fixed in an update that August). An older thread is titled *Fast mode unusably wrong and standard unusably slow* [F2].
- Estlcam: for a three-hour V-carve job, "it will take 20-30 minutes to show me the preview" [ES1] (hobby, date not seen).
- Vectric: slow previews on weak computers; a trainer teaches how to stop one early [V4].
- Crashes and freezes: Makera CAM on large files [M6b] (low-quality source); Onshape CAM Studio on reset [ON2].

**What vendors did.** Fusion shipped GPU-based stock simulation on Windows in the September 2025 update [F23]. Fusion machine simulation lets users watch while it is still calculating and raises a warning box as soon as a problem is found [F14]. gSender's February 2026 rewrite claims about 55% faster loading, about 75% for rotary files, and an 85 MB file loading for the first time [GS2]. Kiri:Moto's author describes animation as costly "so you can watch while it does it" [KM1].

**What this suggests.** Show a usable picture early, refine it, and report problems as they are found. No source gives a number for acceptable waiting; 20 minutes is plainly too long and the largest vendor now advertises cutting calculation from hours to seconds [F23b].

### 3.14 Layout

Product-by-product descriptions are in section 4. Cross-product remarks:

- **Separate window against shared view.** FreeCAD's new simulator is a separate window [FC3]. Fusion, Vectric and Makera keep one 3D view.
- **Hidden options.** Vectric's preview quality lives in a menu users cannot find [V5]. Fusion's stock mode sits inside a tab and silently gates other features [F6].
- **Small screens.** A Vectric option keeps the toolpath list visible beside the preview form and warns it "requires more screen space" [V10]. gSender staff said of a full 4-axis layout that lack of space is an issue [GS6].
- **Floating against docked.** No user comment found.

**What this suggests.** Put quality and mode settings where their effect is visible, not in a menu.

### 3.15 Learning it

- **Collision against gouge** is the term that most needs explaining [F9] [F10].
- **Fast against standard** mode in Fusion [F6] [F6b].
- **Wrapped against true rotary.** Vectric makes users switch to the flat view to calculate, as a deliberate reminder that the job is really flat [V1].
- **"Simulate" against "Simulate with Machine"** in Fusion [F13] [F20].
- **Tool definition.** Users leave tool length or holder undefined, so checks are meaningless [F24] [FC6c].

**What this suggests.** Each of these is a place where the screen should state its current mode and what that mode does not show.

### 3.16 Trust and safety wording

**How products say it.**

- FreeCAD tracker: "It is a visual aid, not a safety check" [FC5] (developer discussion, 2026, snippet only).
- Vectric documentation: the wrapped simulation may not be fully accurate [V2].
- Carvera community documentation: lists engine limits but has no safety statement and does not say what is unchecked [M2].

**Crashes the simulation did not show, and what users concluded.**

- 5-axis crash, Fusion, September 2023: the user said he was now frightened to use simultaneous toolpaths and was disappointed as a paying extension customer [F12].
- 4th-axis engraving, Fusion (date not seen, old thread): Z went far too deep in the posted code though the simulation looked fine; it "makes me not trust the simulation" [F17].
- 4th-axis slot, Fusion: fine in simulation, wrong on the machine [F18]. Custom B-axis router: simulation perfect, G-code wrong [F18b]. Both were post or set-up faults (dates not seen, snippet only).
- Scrapped $40,000 part, Fusion, 2022 [F1].
- A Carvera Air reviewer: "I crashed a tool once because the Z-height preview was misleading." [M6] (review site with probable commercial tie; low).

**What experienced users advise.** Run new programs at 5% rapid in single block [F12]. Vectric users are told to compare against a test cut, not a screenshot [V9].

**What this suggests.** Blame lands on the CAM program even when the post or the control is at fault. State on the results panel what was simulated (internal toolpath or posted file) and what was not checked. A general disclaimer elsewhere will not carry that message.

---

## 4. Product profiles

Layouts use only what I could confirm from documentation and from users' descriptions. Section 3 has the detail behind each item of praise or criticism.

### 4.1 Autodesk Fusion (tier 1)

**Layout.** Simulate opens from Manufacture > Milling > Actions > Simulate, or "Simulate with Machine" when the set-up has a machine [F31] [F33]. The 3D view stays central. A player at the bottom has transport buttons, with "Go to next operation" and "Go to end of toolpath" at the far right [F7] [F8]. A timeline at the bottom carries red collision marks [F9]. A dialog holds the display options: tool (with holder, and which part of the tool is checked [F21b]), toolpath, and stock with a mode (Standard or Fast), colourisation (including Comparison) and material [F6] [F6b] [F31]. It also holds "Stop on collision", position information and cycle time [F31]. Right-clicking the stock offers Save Stock [F22b]. Machine simulation adds an Issues button and an NC code view [F14]. Tab names not confirmed.

**See:** [F14] (vendor blog with screenshots), [F31] (vendor tutorial).

**Praised.** Collision warnings that regulars trust [F26] [F24]. Jump buttons [F7] [F8]. One hobby user calls it "great" beside Estlcam's preview [ES3].

**Criticised.** Unreliable stop on collision and ambiguous red marks [F8] [F9] [F10]. Slow or failing on large programs [F1] [F2] [F3]. Time estimates [F15], and rotary results the simulation did not show [F12] [F17] [F18].

### 4.2 Makera CAM, Makera Studio and the Carvera controller (tier 1)

**Layout.** Makera CAM starts with a choice of workspace (3D Relief, 4th axis and others). A large central 3D view shows stock and design [M8]. The preview has a playback speed setting [M4]. Makera Studio, launched 6 August 2026, puts CAM, machining simulation and machine control in one workspace [M5]; I found no documentation of its simulation screen. The official controller shows a G-code preview, cutting moves green and rapids red, beside G-code and manual-command panels [M7]. The community controller's G-code viewer has a toolbar (stock settings, ghost display), a playback slider with tool-change flags, a remaining-time readout and optional live carving during a job [M2] [M3].

**See:** [M7] (official manual), [M2] (community documentation).

**Praised.** Nothing found about simulation. Praise is for the integrated 4th axis [M6b] and ease for beginners [M1].

**Criticised.** No rotary preview: "the CAM app doesn't support previewing 4th-axis toolpaths" [M1] (as of January 2026). Time estimates [M1]. Crashes on large files and a misleading Z preview [M6] [M6b] (low-quality sources).

### 4.3 FreeCAD CAM (tier 1)

**Layout.** Two simulators: a legacy one in the main view, and a new one (version 1.0, November 2024) in a separate window with its own graphics context [FC2] [FC3]. I could not open the wiki page, so its controls are not described.

**See:** [FC3] (blocked to my tool; opens in a browser).

**Praised.** The new simulator's speed [FC1]. Nothing else found.

**Criticised.** No rotary or multi-axis simulation [FC4] [FC5]. No collision detection or holder [FC5] [FC6] [FC6b]. Silent wrong results from a badly defined tool [FC6c]. An add-on author writes that "simulation has been a pain point for ages for freecad" [FC7b].

### 4.4 DeskProto (tier 1)

**Layout.** A "Show simulation" button in the wizard and a Calculate Simulation command in the Create menu [D5] [D6]. Detail is set in the part parameters [D1]. Rest material is drawn in green [D3].

**See:** [D1].

**Praised and criticised.** No user evidence found. The vendor says rotary simulation was requested many times [D2]. A long Onefinity forum post on DeskProto rotary set-up says nothing about simulation [D4].

### 4.5 Vectric VCarve and Aspire (tier 1)

**Layout.** A Preview Toolpaths form beside the 2D and 3D views. Options: animate preview, draw tool. Buttons: preview selected, all or visible; reset preview; save preview image. Material and colour settings are on the same form [V3]. Preview quality is in the Toolpaths menu [V5]. Rotary jobs can be shown wrapped or flat [V2].

**See:** [V3], [V2].

**Praised.** A realistic picture fit to send to a customer [V7] [V3]. The vendor-backed expectation that the part will match the preview [V12] (one user, old).

**Criticised.** The wrapped rotary preview is not what gets cut [V1] [V2]. A hidden quality setting; low quality misleads [V5]. Slow on weak computers [V4] [V11].

### 4.6 Other tier 1 tools

- **Kiri:Moto.** Preview, then "Animate". One user found it "very cool to see" [KM3]; the author calls it approximate and costly [KM1]. Animation and path disagree with large tools [KM4] [KM6]. A browser setting once blocked it [KM5].
- **Carbide Create.** "Show simulation". Coarse, missing fine cuts, sometimes blank [CC1] [CC2] [CC3] (old threads).
- **Estlcam.** A preview button. Slow on V-carving [ES1]; an old crash report [ES2].
- **Carveco.** View toggles for material, simulation and rotary or flat [CV2]. Distorted rotary view [CV1].
- **MillMage.** One request, to sync and scrub the preview with the job [MM1].
- **CAMotics.** Liked as a free 3D check [NV1] [KM2]. "CAMotics doesn't recognize the rotary axis" [CA1]. Users want line stepping [CA2].
- **NC Viewer.** A line plot, not stock removal [SI1]. Recommended for rotary by a FreeCAD helper [FC4]; one report of rotary sweeps drawn wrongly [UG2].
- **gSender.** Rotary visualiser since 1.4.0 [GS1]. A lightweight mode for weak computers once halted a job when switched [GS7]. Much faster since February 2026 [GS2].
- **UGS.** Selected G-code rows are highlighted in 3D [UG1]. Fixed a rotary drawing fault after a report [UG2].
- **bCNC.** One old remark: slow with large files [BC1].
- **MeshCAM, CNCjs, Candle.** No evidence found.

### 4.7 Tier 2 products with some evidence

- **Mastercam.** Backplot, Verify and Machine Simulation [MC3]. A forum member says Verify improves each release but "that is still a very low bar" beside a third-party verifier [MC2] (date not seen). An old report has Backplot and Verify disagreeing with the posted code [MC1] (version X7; too old to rely on).
- **SolidCAM.** Reviewers like the simulation and dislike instability on large files; one misses stepping back [SC1].
- **Onshape CAM Studio.** Backplot, Verify and Machine Simulation; the last stops on a collision and reddens the faces [ON1]. An early tester: "Pressed Reset in the Simulation, and the program locked up CAM STUDIO." [ON2].
- **SprutCAM.** One 2019 review [SPR1]; too old. **Others:** no evidence found.

**ModuleWorks.** The only confirmation I saw is that PTC labels Creo's NC check as ModuleWorks [PT1]. From background knowledge (bk), several tier 2 and 3 products license it. I did not verify which, so no complaint is attributed to it.

---

## 5. Feature matrix

Y = yes, N = no, P = partial, ? = unknown or not confirmed. A note follows for anything surprising. Columns:
1 stock removal · 2 stock-against-model colour map · 3 holder collision check · 4 machine simulation · 5 stop on collision · 6 event list that jumps to the move · 7 timeline with operations marked · 8 reverse playback · 9 G-code following playback · 10 measure on stock · 11 section view · 12 machining time estimate · 13 save stock as mesh · 14 rotary or 4-axis simulation.

| Product | 1 | 2 | 3 | 4 | 5 | 6 | 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| Fusion | Y | Y | Y | Y | Y | P | P | Y | P | P | Y | Y | Y | Y |
| Makera CAM / Studio | P | ? | P | ? | ? | ? | ? | ? | ? | ? | ? | Y | ? | N |
| Carvera Community Controller | Y | ? | ? | ? | ? | ? | P | P | Y | ? | ? | Y | ? | Y |
| FreeCAD CAM | Y | ? | N | N | N | N | ? | ? | ? | ? | ? | ? | ? | N |
| DeskProto | Y | P | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | Y |
| Vectric VCarve / Aspire | Y | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | P | P |
| Carveco | Y | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | P |
| Kiri:Moto | P | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? |
| Carbide Create | P | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? |
| Estlcam | Y | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? |
| MillMage | P | ? | ? | ? | ? | ? | ? | ? | N | ? | ? | ? | ? | N |
| CAMotics | Y | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? | N |
| NC Viewer | N | N | N | N | N | ? | ? | ? | Y | ? | ? | ? | N | P |
| gSender | N | N | N | N | N | ? | ? | ? | P | ? | ? | Y | N | P |
| UGS | N | N | N | N | N | ? | ? | ? | Y | ? | ? | Y | N | P |
| Mastercam | Y | ? | ? | Y | ? | ? | ? | ? | ? | ? | ? | ? | ? | ? |
| SolidCAM | Y | ? | ? | ? | ? | ? | ? | N | ? | ? | ? | ? | ? | ? |
| Onshape CAM Studio | Y | ? | ? | Y | Y | ? | ? | ? | ? | ? | ? | ? | ? | ? |
| PTC Creo (reference) | Y | P | ? | ? | Y | P | ? | ? | P | ? | ? | ? | ? | ? |

**Notes.**

- **Fusion.** 2: Standard stock mode only [F6b]. 5: with the faults in section 3.6 [F8]. 6: an Issues list exists in machine simulation; I did not confirm that entries jump to the move [F14]. 7: collisions are marked; operation marks not confirmed [F9]. 8: stepping back exists; it corrupted the stock in 2021 [F9]. 9: machine simulation only [F14]. 10: by a workaround [F22]. 13: STL, with scale problems [F22b].
- **Makera.** 1: "machining simulation" in launch coverage [M5]. 3: tool collision detection added in Studio 0.1.3.0 [M4]; holder not confirmed. 14: N is for Makera CAM as of January 2026 [M1]; Studio not confirmed.
- **Carvera Community Controller.** 7: tool-change flags, not operations [M3]. 8: by scrubbing [M3]. 14: with the limits in section 3.8 [M2].
- **FreeCAD.** 2: only in a third-party proof of concept [FC7a]. 3 to 6: no collision detection [FC5] [FC6]. 14: indexed support in progress [FC7c].
- **DeskProto.** 2: rest material in green, and excess removal shown [D3]; no legend or statistics confirmed.
- **Vectric, Carveco.** 13: Vectric saves an image, not a mesh [V3]. 14: wrapped only, with distortion [V2] [CV1].
- **Kiri:Moto, Carbide Create.** 1: approximate by the author's account [KM1]; drops small features [CC2].
- **MillMage.** 9 and 14 from a competitor comparison and a user request in one forum thread [MM1]; low confidence.
- **NC Viewer.** 1: line plot [SI1]. 9: from background knowledge (bk); a user praises an unnamed online viewer for exactly this [NV1].
- **gSender, UGS.** 9: gSender has a line stepper [GS5]; UGS highlights selected rows [UG1]. 12: [GS3] [UG3]. 14: toolpath lines only [GS1] [UG2].
- **SolidCAM.** 8: one reviewer [SC1].
- **Creo.** 2 and 6: a gouge report; 9: tool-path data with line numbers [PT1].
- CNCjs, bCNC, Candle, MeshCAM and the remaining tier 2 products are left out: every cell would be unknown.

---

## 6. Patterns worth copying, and mistakes to avoid

### Worth copying

1. **Play continues to the next problem.** Creo. Stop at the first collision or gouge; pressing play again stops at the second [PT1]. It answers the Fusion complaint that red marks are passed over [F8] [F11].
2. **Problems on the timeline, with state changes marked.** Fusion machine simulation. Red segments, black lines where the state changes, hover for detail [F14]. Users already read the timeline for this [F9].
3. **Warn as soon as the first problem is found, while still calculating.** Fusion machine simulation [F14]. It removes the wait before bad news.
4. **Ghost trail.** Carvera Community Controller. Old moves faint, recent moves solid [M3]. Built by users of our reference machine.
5. **Tool-change flags with time-to-change.** Carvera Community Controller [M3]. The remaining-time text alternates between next tool change and end of job.
6. **Path and G-code linked both ways.** UGS and an online viewer praised on the Carbide 3D forum [UG1] [NV1]; now also Fusion machine simulation [F14].
7. **Jump to end and jump to next operation as first-class buttons.** Fusion [F7] [F8]. Regulars use them more than play.
8. **State the engine's limits in plain words.** Carvera community documentation: no undercuts, nothing below the centre line [M2]. FreeCAD developers: a visual aid, not a safety check [FC5].
9. **A picture of the finished part that can be saved.** Vectric "Save Preview Image" [V3]. Hobby users use it as a proof [V7] [CC1].
10. **Stock read from the posted file.** The Carvera controller takes stock size and origin from comments written by the post-processor [M2]. It ties the check to the file that will run.

### Mistakes to avoid

1. **A fast mode that quietly removes checks.** Fusion Fast stock mode: no collisions, no comparison, a box for stock, and restored as default by an update [F6] [F6b].
2. **One colour for two different faults.** Fusion: red for gouge on the stock, red for collision on the timeline [F9] [F10].
3. **Stop on collision that depends on speed or on how you got there.** Fusion [F8] [F9].
4. **Different numbers for the same thing.** Fusion: three machining times in three places [F15].
5. **Quality settings hidden in a menu.** Vectric preview quality [V5].
6. **A preview that drops real cuts to save time.** Carbide Create [CC2].
7. **A wrapped picture shown as if it were the part.** Vectric and Carveco rotary views [V1] [CV1].
8. **Simulating operations but not the moves between them.** Fusion, by Autodesk's own account in 2023 [F12].
9. **Silent substitution.** FreeCAD's new simulator swapping in a different tool without a message [FC6c].
10. **Recomputing so eagerly that editing stalls, so users switch it off.** Fusion in-process stock [F1] [F3].

---

## 7. Answers to our questions

**1. Open at the start of the program or on the finished result?**

The evidence leans to the finished result, but does not settle it. Hobby tools present simulation as a picture of the finished part first: Vectric [V3], DeskProto [D5], and the Carvera community's stock preview [M3]. Fusion opens for playback, and its regular users reach for "Go to end of toolpath" [F7] [F8]. No user was found asking to start at the beginning. One caution: in Inventor CAM a user found the comparison worse after jumping to the end than after playing through [F25], so the end state must be computed, not approximated. *Suggested:* open on the finished result with any problems listed, and make playback one click away. Confidence: medium-low.

**2. Timeline in time, moves or G-code lines? What should be marked?**

The evidence does not settle the unit. No source states it for any product. What is supported is the marking: collisions and their state changes [F14], tool changes with time-to-change [M3], and operations as jump targets [F8]. Users think in two currencies: time ("how long until the tool change") [M3] and G-code line ("which line is this") [NV1] [MM1]. A time axis with a line number readout serves both, but only if the time model is credible (see question 11). Confidence: low on unit, medium on marks.

**3. How should a reported problem take the user to its place?**

Three behaviours have evidence. Stop exactly at the event at any speed [F8] [F9]. Continue to the next on play [PT1]. Mark it on the timeline and list it in one place [F14]. Fusion users' confusion shows that the mark, the stop and the colour on the part must all refer to the same event and say which kind it is [F9] [F11]. No product was found that links a worst-deviation figure to its location; that would be new. Confidence: high for the need, medium for the form.

**4. How should stock-against-model comparison be presented?**

Evidence for trust: it must not depend on a display mode [F6b]; it must not be degraded by jumping to the end [F25]; it must use different language and colour from collisions [F9] [F10]; and resolution must be visible, since low resolution is the usual cause of "wrong" previews [V5] [CC2]. Evidence for speed of reading: DeskProto's single idea, rest material in one colour, has lasted since version 4 [D3]. No user evidence was found on legends, histograms or statistics. *Suggested:* one panel, three plain states (too much removed, within tolerance, material left), with the detail behind a disclosure. Confidence: medium on trust, low on layout.

**5. What should be drawn of the toolpath while playing?**

A trailing tail with older moves faint is the one user-built answer found [M3]. Rapids in a distinct colour is the Makera convention our users already know [M7]. No complaints about clutter were found, so the evidence is thin. Confidence: low to medium.

**6. How much do hobby and small-shop users want G-code beside playback?**

Clearly wanted, mainly as a link between picture and line. Six independent signs: praise for click-path-to-line [NV1]; a request for it [LC1]; UGS's row highlighting [UG1]; CAMotics users wanting line stepping and breakpoints [CA2]; a MillMage user wanting the preview synced to the job line [MM1]; gSender adding a stepper [GS5]. Experienced users trust a simulation of posted code more than one of internal toolpaths [PM1], and hobbyists routinely run a second tool for that reason [KM2] [CC1] [FC4]. Confidence: medium to high.

**7. For rotary work, should the part turn or the tool orbit? Are unwrapped or section views wanted?**

The part should turn, as on the machine. That is what Fusion users asked for [F19] [F19b], and Fusion's remedy was a full machine model. No one was found asking for the tool to orbit. Wrapped or developed pictures confuse when they are shown as the part [V1] [CV1], so an unwrapped view should be an extra view, clearly labelled, if offered at all. No demand for unwrapped or section views of the simulation was found. Confidence: medium on turning (two users, old), low on the rest.

**8. How much waiting do users accept? Update automatically or by button?**

No number can be given. Minutes for a preview draw complaints [ES1] [V4]; failure to load leads to skipped checks and scrap [F1]. Users accept watching a result build up [KM1] [F14]. On updating: automatic updates that slow editing get switched off [F3] [F1]; results that go stale without notice also draw complaints [SL1]. Blocking export until re-simulation, as we do, was not seen elsewhere, and no user comment bears on it. *Suggested:* automatic, in the background, cancellable, with an immediate out-of-date mark. Confidence: medium.

**9. Separate mode or part of the editing workspace?**

Weak evidence, leaning to part of the workspace. Vectric's teaching flow is preview, reset, edit, preview, on one screen [V4]. Makera's new product is sold on one workspace [M5]. The costs of separation show in Fusion: settings re-applied on each entry [F2] and confusion between two simulate commands [F13] [F20]. FreeCAD's separate window drew no comment either way. Confidence: low.

**10. What do Makera Carvera and Z1 users say?**

Coverage is thin; I could not reach their Reddit or Discord. Makera CAM could not preview 4th-axis toolpaths as of January 2026, and time estimates were off [M1]. The community controller now offers what the vendor's CAM lacked: stock simulation with a cylindrical engine for rotary jobs, a ghost trail, tool-change flags, estimates from machine limits and Z1 support [M2] [M3] (2.3.0 release candidate, about October 2026). Makera has since added tool collision detection [M4] and launched Studio with simulation built in [M5]. An owner who tried Fusion for 4-axis work hit a machine simulation error and mismatched origins [F20]. Two review sites report a crash from a misleading preview and crashes on large files [M6] [M6b]; both read like affiliate content. The pattern: these users check the posted file in the controller, because that is where a rotary preview existed.

**11. Which missing features are asked for most, in order?**

From users like ours, by number and strength of independent requests:
1. **Collision check of holder and shank** [FC6] [FC6b] [PX1] [M4] [F24].
2. **G-code following, and simulating the posted file** [NV1] [LC1] [CA2] [MM1] [UG1], reinforced by the rotary mismatches [F17] [F18] [F18b] [F20].
3. **A credible time estimate** [F15] [M1] [M3] [GS3].
4. **Machine, chuck and fixture simulation**, provided it needs no set-up [F19] [F21] [F30] [FC8].
5. **Saving the stock**, mostly to carry into another set-up [F22b].
6. **Measuring on the stock** [F22] [F22a].
7. **Section view**: no user request found.

Items 5 and 6 are close; saving had more voices, but for a multi-set-up need that rotary work reduces. Confidence: medium for the top three, low below.

**12. How should a simulation say what it does not check, without being ignored?**

No product was found doing this well. The failures give three pointers. Users blame the CAM program for faults in the post or the control [F12] [F18], so the statement must say what was simulated: the internal toolpath or the posted file. The honest wording that exists is short and specific: a visual aid, not a safety check [FC5]; no undercuts [M2]; the wrapped view may not match [V2]. And users do not connect a general caveat with a particular result [F10]. *Suggested:* a fixed "Checked / Not checked" line on the results panel, specific to the run (checked: tool against stock; not checked: holder, chuck, machine limits, posted file). The advice experienced users give, a first run at low rapid in single block [F12], could be offered at export. Confidence: low; this is inference from failures, not from a success.

---

## 8. Other workflow remarks

- **The post-processor and machine definition are where rotary users lose most time.** Long help threads cover axis direction, the work origin on the rotary centre line, and kinematics defined in two places [F28] [F29] [F34]. A CAM program with a known machine and a tested post avoids all of it.
- **Fusion's rotary strategies are seen as limited.** An Avid forum member: "true 4 axis milling is actually very limited" [AV1] (date not seen). A FreeCAD forum user could find no other CAM with 4th-axis support on Linux [FC4].
- **Rotary feed rates surprise users.** Degrees per minute against millimetres per minute produces crawling moves [FC4] [MY1]. This affects both time estimates and what a feed readout should show.
- **Reliability outweighs features.** An Onshape CAM Studio tester took about four days on a part he judged a two-hour job in Fusion, and hand-edited the G-code [ON4].
- **Offline use matters to makers.** Makera CAM's need for a connection was called frustrating [M1].

---

## 9. Sources

Types: U = user (h hobby, s small shop, p production where I could tell), V = vendor or project, R = reviewer or trainer with a possible commercial tie, C = community-written documentation. "so" = snippet only. Dates are as seen on the page; "n/s" = not seen. "Age" dates are worked out from the page age shown by the search tool on 16 December 2026 and are approximate.

### Autodesk Fusion

- [F1] — Jul to Aug 2022 — U(p) — opened. Scrapped part; simulation would not load; large-file slowness; partial fix.
- [F2] — n/s, old — U — so. Fast mode wrong, standard slow; settings re-applied each time.
- [F3] — Dec 2022 — U and V — so. In-process stock slows simulation; staff advise turning it off.
- [F4] — n/s — U — so. Simulation runs instantly whatever the speed slider.
- [F5] — n/s — U(h) — so. Too fast; wants real time.
- [F6] — 22 Sep 2020 — U and V — so. Fast mode shows a box; default reset by update.
- [F6b] — Sep 2020, v2.0.8950 — U — so. Comparison colourisation absent in Fast mode.
- [F7] — n/s — U — so. Stop on collision ignored; jump-to-end button.
- [F8] — 21 to 22 Dec 2023 — U and V — opened. Stops when jumping, not when playing; ghost collisions; bug logged.
- [F9] — 24 to 25 Nov 2021 — U and V — opened. Meaning of red marks; gouge against collision; step-back fault.
- [F10] — about Dec 2021 (age) — U(p) and V — so. Crash was a gouge, not a collision.
- [F11] — about Mar 2023 (age) — U — so. Red bars not stopped at; shaft collision.
- [F12] — 13 to 21 Sep 2023 — U(p) and V — opened. Crash not shown; links between toolpaths not simulated.
- [F13] — n/s — U and V — so. Machine simulation on by default; view confusion.
- [F14] — 12 Dec 2024 — V — opened. Timeline marks, warning box, NC code link, Issues list.
- [F15] — n/s; 31 replies — U and V — so. Time estimates; three different times; no acceleration.
- [F15b] — n/s — U — so. Drilling time doubled.
- [F16] — n/s — U — so. Machine simulation motion differs from G-code; two position readouts.
- [F17] — n/s, old — U — so. 4th-axis depth error not shown.
- [F18] — n/s — U — so. 4th-axis slot fine in simulation, wrong on machine.
- [F18b] — n/s — U(h) — so. Custom B axis; simulation perfect, G-code wrong.
- [F19] — n/s, archived idea — U — so. Wants part to turn as on the machine.
- [F19b] — n/s — U — so. Spindle orbits the body.
- [F20] — about Feb 2025 (age) — U(h) — so. Carvera owner; machine simulation error.
- [F21] — n/s — U(s) — so. Dust boot collision.
- [F21b] — n/s — V — so. Holder or flute check selector.
- [F22] — n/s — U and V — so. Measuring in simulation.
- [F22a] — n/s, archived idea — U — so. Save simulation as body; measure.
- [F22b] — n/s — U — so. Save stock workflow; corrupt files.
- [F22c] — n/s — U — so. Must simulate from the beginning.
- [F23] — 8 Sep and 8 Oct 2025 — V — so. GPU-based stock simulation (Windows).
- [F23b] — n/s — V — so. Marketing claim for GPU simulation speed.
- [F24] — about Jan 2021 (age) — U — so. Did not simulate holder; crash.
- [F25] — n/s — U — so. Play through for best comparison (Inventor CAM).
- [F26] — n/s, old — U and V — so. False collisions in threading; warnings usually right.
- [F27] — n/s — U — so. Holder-collides message without contact.
- [F28] — n/s — V and U — so. Machine configuration; machine simulation needs it.
- [F29] — n/s — U and V — so. Rotary machine definition help.
- [F30] — from 20 Dec 2023 — U(h) — so. OpenBuilds; machine simulation not yet working.
- [F31] — n/s — V — opened. Simulate command and topics.
- [F33] — n/s — V — so. "Simulate with machine" in training video transcript.
- [F34] — n/s — U — so. Work origin on rotary centre line.

### Makera

- [M1] — 26 Feb 2026 — R (magazine) — opened. No 4th-axis preview; time estimates; offline.
- [M2] — retrieved Nov 2026; v2.3.0 — C — opened. Stock simulation engines and limits.
- [M3] — about Oct 2026 (age) — C — opened. Ghost display, flags, estimates, Z1 support.
- [M4] — 8 Nov, year n/s — V — opened. Tool collision detection in preview; speed bug.
- [M5] — about Aug 2026 (age) — R (news digest) — so. Studio launch, 6 August.
- [M6] — about May 2026 (age) — R (probable affiliate) — so. Misleading Z preview; claims no simulation.
- [M6b] — about May 2026 (age) — R (probable affiliate) — so. Crashes on large files.
- [M7] — n/s — V — so. Official manual; G-code preview colours.
- [M8] — about May 2026 (age) — R (reseller) — so. Makera CAM layout.

### FreeCAD

- [FC1] — thread from 9 Dec 2024 — U(h) — so. New simulator faster.
- [FC2] — 18 Nov 2024 (v1.0) — V — so. New simulator in release notes.
- [FC3] — n/s — V — so; page blocked. Separate window.
- [FC4] — about Nov 2023 (screenshot date) — U — so. No rotation in simulator; NC Viewer; rotary feed.
- [FC5] — about May 2026 (age) — V/U — so; fetch failed twice. Simulator limits.
- [FC6] — about Dec 2024 (age) — U — so. Tool holder request.
- [FC6b] — about Jun 2025 (age) — U — so. Collision detection request.
- [FC6c] — about Aug 2025 (age) — U — so. Silent tool substitution.
- [FC7a] — n/s — U (developer) — so. Rotary simulator add-on.
- [FC7b] — n/s — U (developer) — so. BearCAM simulator add-on.
- [FC7c] — 6 Nov 2026 — V — so. 3+2 simulation pull request.
- [FC8] — about Jun 2025 (age) — U — so. Machine, chuck and spindle objects.

### DeskProto

- [D1] — about Feb 2021 (age) — V — so. Voxel simulation; resolution.
- [D2] — n/s — V via reseller — so. Rotary simulation requested many times.
- [D3] — n/s, old — V — so. Rest material in green.
- [D4] — Aug 2025 — U(h) — so. Rotary set-up; nothing on simulation.
- [D5] — n/s — V — so. "Show simulation" in tutorial.
- [D6] — n/s, old — V manual copy — so. Calculate Simulation; older limits.

### Vectric, Carveco

- [V1] — 2015 — U(h/s) — opened. Wrapped preview not the real cut.
- [V2] — v12 — V — so. Wrapped simulation caveat.
- [V3] — v11 — V — so. Preview form and buttons.
- [V4] — n/s — R (trainer) — so. Stopping slow previews.
- [V5] — n/s — U — so. Preview resolution hidden.
- [V7] — n/s — R (reseller) — so. Customer proofs.
- [V8] — n/s — U(h) — so. Preview good, rotary motion wrong.
- [V9] — n/s — U — so. Save Preview Image; advice to newcomers.
- [V10] — v9 — V — so. Screen space option.
- [V11] — n/s — U — so. Slow simulation; renderer setting.
- [V12] — n/s, old — U — so. Vendor's promise about the preview.
- [CV1] — n/s, build 1.52 — U — so. Distorted rotary views.
- [CV2] — n/s — V — so. View toggles.

### Other tier 1 CAM

- [CC1], [CC2], [CC3] — n/s, old — U(h) and V — so. Carbide Create simulation quality.
- [ES1] — n/s — U(h) — so. Estlcam preview time.
- [ES2] — n/s, old — U(h) — so. Estlcam preview crash.
- [ES3] — n/s — U(h) — so. Praise for Fusion simulation.
- [KM1] — about Jan 2022 (age) — V (author) and U — so. Animate is approximate and costly.
- [KM2] — about Mar 2021 (age) — U(h) — so. Checks in CAMotics.
- [KM3] — 28 Nov 2020 — U(h) — so. Animation slow; liked.
- [KM4] — 1 Nov 2024, v4.0.31 — U(h) — so. Animation offset.
- [KM5] — Jul 2023 — U(h) — so. Browser blocks animation.
- [KM6] — about Apr 2025 (age) — U(h) — so. Large-tool offset.
- [MM1] — about Aug 2025 (age) — U(h) — so. MillMage preview sync request.

### Simulators and senders

- [CA1] — 2026 — U(h) — so. CAMotics lacks rotary.
- [CA2] — n/s — U — so. Line stepping, breakpoints.
- [NV1] — n/s — U(h) — so. Click path to line.
- [SI1] — n/s — V (Sienci) — so. Visualiser comparison table.
- [LC1] — n/s — U — so. Wants path-to-line.
- [UG1] — n/s — V — so. UGS features.
- [UG2] — n/s — U(h) — so. Rotary drawn wrongly; later fixed.
- [UG3] — n/s — V — so. UGS duration estimates.
- [GS1] — n/s — V — so. gSender releases; rotary visualiser.
- [GS2] — 25 Feb 2026 — V — so. Visualiser rewrite figures.
- [GS3] — n/s — U — so. Time-to-finish stuck.
- [GS4] — n/s — U(h) — so. B-axis rotary misdrawn.
- [GS5] — n/s — V — so. G-code stepper; depth gauge.
- [GS6] — n/s — V — so. Screen space with four axes.
- [GS7] — n/s — U — so. Lightweight mode halted job.
- [BC1] — n/s, old — U(h) — so. bCNC slow with large files.
- [GW1], [GW2] — n/s — V (commercial) — so. G-Wizard Editor; argument for G-code simulation.

### Tier 2, tier 3 and others

- [MC1] — n/s, version X7 — U — so. Backplot and Verify disagree.
- [MC2] — n/s — U — so. Verify against third-party verifier.
- [MC3] — n/s — R (course) — so. Three levels of checking.
- [SC1] — n/s — U (review site) — so. SolidCAM step back; stability.
- [SPR1] — Apr 2019 — U (review site) — so. SprutCAM animation.
- [ON1] — n/s — V — so. Onshape three levels; stop and redden.
- [ON2] — n/s, early access — U — so. Reset froze the product.
- [ON3] — n/s, early access — U — so. Updates refused.
- [ON4] — n/s, early access — U — so. Four days against two hours.
- [PM1] — n/s, old — U(p) — so. G-code verification and confidence.
- [VC1] — n/s — V — so. CAM checks internal toolpaths.
- [PT1] — n/s — V — so. Creo play simulation dialog.
- [PX1] — n/s — U(h) — so. PixelCNC holder request.
- [SL1] — n/s — U(h) — so. Luban simulation not refreshing.
- [AV1] — n/s — U(s) — so. Fusion rotary limits.
- [MY1] — Sep 2018 — U(h) — so. Rotary feed crawl.

[F1]: https://forums.autodesk.com/t5/fusion-manufacture/large-cnc-program-files-incredibly-slow/m-p/11284232/highlight/true
[F2]: https://forums.autodesk.com/t5/fusion-manufacture-forum/simulation-performance-fast-mode-unusably-wrong-and-standard/m-p/6553534/highlight/true
[F3]: https://forums.autodesk.com/t5/fusion-support-forum/when-in-simulation-mode-screen-goes-black-on-left-and-is-really/td-p/11606082
[F4]: https://forums.autodesk.com/t5/fusion-support-forum/cam-simulation-speed/m-p/10845214
[F5]: https://forums.autodesk.com/t5/fusion-manufacture/which-toolpath-to-use/td-p/9641939
[F6]: https://forums.autodesk.com/t5/fusion-manufacture/stock-not-centered-with-latest-update/m-p/9761105
[F6b]: https://forums.autodesk.com/t5/fusion-manufacture/simulate-gt-stock-gt-colorization-comparison-mode-missing/td-p/9749381
[F7]: https://forums.autodesk.com/t5/fusion-manufacture-forum/quot-stop-on-collision-quot-being-ignored-in-simulation/td-p/10326697
[F8]: https://forums.autodesk.com/t5/fusion-manufacture-forum/toolpath-simulation-collision-detection-issues/td-p/12455988
[F9]: https://forums.autodesk.com/t5/fusion-manufacture-forum/tool-collision-not-shown-in-simulation/td-p/10780110
[F10]: https://forums.autodesk.com/t5/fusion-manufacture-forum/simulation-did-not-detect-collison-with-part-any-reasons/td-p/10795743
[F11]: https://forums.autodesk.com/t5/fusion-manufacture-forum/collisions-bug-or-am-i-misinterpreting/td-p/11824614
[F12]: https://forums.autodesk.com/t5/fusion-manufacture-forum/machine-crash-not-shown-in-machine-simulation/td-p/12238423
[F13]: https://forums.autodesk.com/t5/fusion-manufacture-forum/machine-simulation-does-not-currently-check-for-machine/td-p/10821830
[F14]: https://www.autodesk.com/products/fusion-360/blog/fusion-machine-simulation-collision-detection/
[F15]: https://forums.autodesk.com/t5/fusion-manufacture-forum/machining-time-estimates-are-junk/m-p/9830607
[F15b]: https://forums.autodesk.com/t5/fusion-manufacture-forum/machining-time-does-it-show-the-correct-time/m-p/13323626
[F16]: https://forums.autodesk.com/t5/fusion-manufacture-forum/in-machine-simulation-behaviour-different-from-g-code/m-p/13817292
[F17]: https://forums.autodesk.com/t5/fusion-manufacture/4th-axis-z-depth-crash-simulation-not-depicting-it/m-p/8933397
[F18]: https://forums.autodesk.com/t5/fusion-manufacture/4th-axis-simultaneous/td-p/12731471
[F18b]: https://forums.autodesk.com/t5/fusion-manufacture/custom-xyz-b-cnc-problem-with-grbl-pp-output/m-p/11963674
[F19]: https://forums.autodesk.com/t5/fusion-360-ideastation-archived/support-4th-axis-cam-simulation/m-p/7792779
[F19b]: https://forums.autodesk.com/t5/fusion-manufacture-forum/setting-a-4th-axis/m-p/9806129/highlight/true
[F20]: https://forums.autodesk.com/t5/fusion-manufacture-forum/makera-carvera-direction-error/m-p/13292125
[F21]: https://forums.autodesk.com/t5/fusion-manufacture/dust-boot-collision-detection/m-p/12790558
[F21b]: https://forums.autodesk.com/t5/fusion-360-computer-aided/cam-help-horizontal-rapid-collision-with-stock/td-p/7919348
[F22]: https://forums.autodesk.com/t5/fusion-manufacture-forum/can-you-measure-in-simulation/m-p/10141364
[F22a]: https://forums.autodesk.com/t5/fusion-360-ideastation-archived/save-cam-simulation-as-a-body/m-p/6626861
[F22b]: https://forums.autodesk.com/t5/fusion-manufacture/corrupted-save-stock-killing-my-workflow/td-p/10093734
[F22c]: https://forums.autodesk.com/t5/fusion-manufacture/simulation-not-recognizing-rest/m-p/11123952
[F23]: https://www.autodesk.com/products/fusion-360/blog/september-2025-product-update-whats-new/
[F23b]: https://www.autodesk.com/products/fusion-360/blog/fusion-new-features/
[F24]: https://forums.autodesk.com/t5/fusion-360-manufacture/bad-output/td-p/10019713
[F25]: https://forums.autodesk.com/t5/hsm-forum/bad-simulation-preview/m-p/11760282
[F26]: https://forums.autodesk.com/t5/fusion-manufacture/rapid-collision-with-stock-at-end-of-lathe-internal-threading/td-p/8114555
[F27]: https://forums.autodesk.com/t5/fusion-manufacture/collision-errors/td-p/8824787
[F28]: https://forums.autodesk.com/t5/hsm-post-processor-forum/how-to-set-up-a-4-5-axis-machine-configuration/m-p/8951766
[F29]: https://forums.autodesk.com/t5/fusion-manufacture/rotary-toolpath-not-simultaneous/td-p/12899118
[F30]: https://builds.openbuilds.com/goto/post?id=140836
[F31]: https://www.autodesk.com/learn/ondemand/tutorial/simulate-the-toolpath
[F33]: https://autodesk.com/learn/ondemand/course/fusion360-cam-2.5-axis-milling-cert-prep/unit/6Fkkn1acs0ElISWkLycZR
[F34]: https://forums.autodesk.com/t5/fusion-support/post-help-needed-for-mitsubishi-m80-a-axis/m-p/12877142
[M1]: https://makezine.com/article/digital-fabrication/machining/makera-carvera-air-makes-milling-a-breeze/
[M2]: https://carvera-community.gitbook.io/docs/dev/controller/features/stock-simulation
[M3]: https://carvera-community.gitbook.io/docs/updates/firmware-controller-2.3.0-rc1
[M4]: https://github.com/MakeraInc/MakeraCAM/releases/tag/Studio_v0.1.3.0
[M5]: https://www.thecraftycatsman.com/news/cnc-digest-2026-08-11/
[M6]: https://gardenhavenmag.com/makera-carvera-air-review/
[M6b]: https://inductionhardwarereviews.com/carvera-air-4th-axis-review/
[M7]: https://cdn-reichelt.de/documents/datenblatt/I200/MAKERA_CARVERA_HB-EN.pdf
[M8]: https://core-electronics.com.au/guides/getting-started-with-the-carvera-makera-cam-tutorial/
[FC1]: https://www.forum.linuxcnc.org/31-cad-cam/54697-freecad-1-0-who-s-using-it?start=0
[FC2]: https://wiki.freecad.org/Translations:Release_notes_1.0/125/en
[FC3]: https://wiki.freecad.org/CAM_SimulatorGL
[FC4]: https://devtalk.freecad.org/t/4th-axis/66499?page=2
[FC5]: https://github.com/freecad/freecad/issues/29758
[FC6]: https://github.com/FreeCAD/FreeCAD/issues/18690
[FC6b]: https://github.com/freecad/freecad/issues/22178
[FC6c]: https://github.com/FreeCAD/FreeCAD/issues/23068
[FC7a]: https://github.com/kevenwyld/CAMRotarySim
[FC7b]: https://github.com/bisonactual/Bearcam-Sim-For-Freecad
[FC7c]: https://github.com/FreeCAD/FreeCAD/pull/34173
[FC8]: https://github.com/FreeCAD/FreeCAD/issues/21817
[D1]: https://www.deskproto.com/products/newinv71.php
[D2]: https://www.sainsmart.com/products/deskproto-hobby-license-key
[D3]: https://www.deskproto.com/products/newinv4.php
[D4]: https://forum.onefinitycnc.com/t/software-hell-or-finding-what-works-for-revolution-long-post-deskproto/34896
[D5]: https://www.deskproto.com/files/dp70tutorial.pdf
[D6]: https://www.scribd.com/document/251912467/deskproto
[V1]: https://forum.vectric.com/viewtopic.php?p=159896
[V2]: https://docs.vectric.com/docs/V12.0/Aspire/ENU/Help/form/rotary-machining-and-wrapping
[V3]: https://docs.vectric.com/docs/V11.0/Aspire/ENU/Help/form/Preview%20Toolpaths
[V4]: https://learnyourcnc.squarespace.com/blog/how-to-save-time-on-toolpath-previews
[V5]: https://forum.vectric.com/viewtopic.php?p=238403
[V7]: https://www.yetitool.com/Support/KNOWLEDGE-BASE/software-vectric-toolpaths-high-quality-toolpath-preview
[V8]: https://forum.sienci.com/t/rotary-turning-diameter-seems-to-be-wrong/25250
[V9]: https://forum.vectric.com/viewtopic.php?p=227976
[V10]: https://docs.vectric.com/docs/V9.0/VCarveProTrialEdition/ENU/Help/Interface/Options%5COptions.html
[V11]: https://community.carbide3d.com/t/vcarve-pro-simulation-very-slow/102147
[V12]: https://forum.linuxcnc.org/38-general-linuxcnc-questions/30053-loss-of-detail-when-3d-machining
[CV1]: https://support.carveco.com/hc/en-gb/community/posts/13485526777756--Flat-and-rotary-simulation-views
[CV2]: https://support.carveco.com/hc/en-gb/community/posts/15686699090716/comments/15717995347356
[CC1]: https://community.carbide3d.com/t/simulation-for-customer-design-proof-use-create-or-3rd-party/7440
[CC2]: https://community.carbide3d.com/t/carbide-create-simulation-problem-with-paths-fading-out/8886
[CC3]: https://community.carbide3d.com/t/carbide-create-simulation-gives-blank-screen/7570
[ES1]: https://forum.v1e.com/t/estlcam-slow-preview/23545
[ES2]: https://forum.v1engineering.com/t/estlcam-preciew-error/5506
[ES3]: https://forum.v1engineering.com/t/preview-gcode-in-openscad/10632
[KM1]: https://forum.grid.space/t/help-contour-issue/524
[KM2]: https://forum.grid.space/t/rendering-issue-with-many-holes/297
[KM3]: https://forum.grid.space/t/recap-of-2-4-developments-this-week/159/1
[KM4]: https://forum.grid.space/t/animation-erroneously-offset-only-above-certain-tool-diameter/2219
[KM5]: https://forum.grid.space/t/animation-security-issue-in-kiri-moto/979
[KM6]: https://forum.grid.space/t/large-tool-error-in-kirimoto-cam-for-cnc-routing/2490
[MM1]: https://forum.v1e.com/t/millmage-public-release-candidate/49817?page=5
[CA1]: https://forum.linuxcnc.org/49-basic-configuration/58847-xyza-simulation-install-problems?start=0
[CA2]: https://groups.google.com/g/camotics-users/c/GYs3GpfI_MM
[NV1]: https://community.carbide3d.com/t/cnc-simulation-software/33496
[SI1]: https://resources.sienci.com/?p=2551
[LC1]: https://forum.linuxcnc.org/31-cad-cam/58017-gcode-review
[UG1]: https://www.github.com/winder/Universal-G-Code-Sender/wiki/Features
[UG2]: https://hackaday.io/project/176110-multibot-cnc-v2/log/205303-round-and-round
[UG3]: https://winder.github.io/ugs_website
[GS1]: https://github.com/Sienci-Labs/gsender/releases
[GS2]: https://sienci.com/2026/02/25/gsender-edge-1-6-0-edge-4/
[GS3]: https://forum.sienci.com/t/gsender-1-4-12-rotary-grblhal-jobs-stats-and-more/10990?page=3
[GS4]: https://forum.sienci.com/t/gsender-with-b-axis/15459
[GS5]: https://sienci.com/author/kevin-gn/
[GS6]: https://forum.sienci.com/t/gsender-v1-6-3-release-thread/26189?page=4
[GS7]: https://forum.sienci.com/t/gsender-hal-rotary-support-early-alpha/8462/28
[BC1]: https://discuss.inventables.com/t/mismatched-y-axis-belt-teeth-counts/17174?page=2
[GW1]: https://s3.amazonaws.com/s3.cnccookbook.com/GWETour.html
[GW2]: https://www.cnccookbook.com/g-code-simulator-cnc-viewer
[MC1]: https://www.emastercam.com/profile/5297-litnin/content/
[MC2]: https://mastercamforums.com/forum/index.php?msg=46834
[MC3]: https://www.lynda.com/Mastercam-tutorials/Simulating-operations/802848/3505236-4.html
[SC1]: https://www.g2.com/products/solidcam
[SPR1]: https://www.g2.com/products/sprutcam/reviews
[ON1]: https://www.onshape.com/en/resource-center/tech-tips/when-to-simulate-verify-or-backplot-in-onshape-cam-studio
[ON2]: https://forum.onshape.com/discussion/comment/96405/
[ON3]: https://forum.onshape.com/discussion/comment/98481
[ON4]: https://forum.onshape.com/discussion/comment/98692
[PM1]: https://www.practicalmachinist.com/forum/threads/vericut-users.264104/post-2017828
[VC1]: https://vericut.com/resources/blog/cad-to-nc-program-verification
[PT1]: https://support.ptc.com/help/creo/creo_pma/usascii/manufacturing/nc/about_the_play_simulation_dialog_box.html
[PX1]: https://itch.io/post/1175919/view-in-topic
[SL1]: https://forum.snapmaker.com/t/ask-me-about-rotary-module-here/16500?page=11
[AV1]: https://forum.avidcnc.com/t/rotary-continuous-4-axis/2252
[MY1]: https://www.mycncuk.com/archive/index.php/t-12224.html
</pasted_content id="d925">
