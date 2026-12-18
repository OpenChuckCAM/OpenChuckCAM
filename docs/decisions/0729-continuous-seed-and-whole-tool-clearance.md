# 0729: Simultaneous finishing that never cuts into a sharp edge: a continuous seed and a gap test of the whole tool (OP-05, OP-06, OP-12, OP-14, OP-20, NFR-04, NFR-06, NFR-07, NFR-12, GC-07; issues #914, #710; lane SIMUL-EDGE)

- **Status:** Accepted by the project owner on 29 Nov 2026, as amended that day (SE-1, SE-2 and plan step 2), relayed by the coordinator (decision 0049). It was first accepted by the owner on 25 Nov 2026, relayed by the coordinator. Proposed by lane SIMUL-EDGE on 25 Nov 2026; the owner answered all seven questions the same day, each as recommended (A), with three additions (see *The owner's answers* below), and accepted the record as updated to them, including the name *tool gap* (`SurfaceSource::tool_gap`, `ToolGap`). **Amended 29 Nov 2026 by lane SIMUL-EDGE:** the Thorough gouge check, OP-12's guarantee for the default, and the exact-part measure shelved (see *Later answers* and *The exact-part measure (shelved)*). The owner chose A on 29 Nov 2026 to each question asked (relayed). The owner accepted the record as amended on 29 Nov 2026 (OI-2308, closed). The Verification of plan step 2 was accepted by the project owner on 1 Dec 2026, relayed by the coordinator (decision 0049). The amendment of 0410 item 2, the Verification section and the guide text were accepted by the project owner on 2 Dec 2026, relayed by the coordinator (decision 0049), together with the pointer sentence in 0410 item 2. The Verification addendum for the review of 2 Dec 2026 on `c7fa6a09` was accepted by the project owner on 3 Dec 2026, relayed by the coordinator (decision 0049). **Updated 6 Dec 2026, accepted by the project owner on 6 Dec 2026 (relayed, decision 0049):** the state of OI-2305 under *Open items* (its exit not met: SE-3 and SE-4 not started), and the rows of OI-2305, OI-2231, OI-2235, OI-318 and OI-337 in `docs/open-items.md` brought up to date, as this record planned for its first build pull request. **Amended 7 Dec 2026 in SE-3 (issue #1095):** the two amendments under Q1, *As built in SE-3*, Q-SE3-NORMAL (accepted by the project owner on 7 Dec 2026) and Q-SE3-HIDDEN (chosen by the project owner on 7 Dec 2026), both relayed by the coordinator (decision 0049); the raise past the chord (Q-SE3-CUT, the crankshaft's web edge) and *Verification (SE-3)* were accepted by the project owner on 18 Dec 2026, relayed by the coordinator (decision 0049). **Added 13 Dec 2026:** *Verification (SE-4: the verification sweep)*, accepted by the project owner on 18 Dec 2026, relayed by the coordinator (decision 0049). **Added 17 Dec 2026:** the follow-up *a set allows for the error the part's placement reached* (issue #1255), accepted by the project owner on 18 Dec 2026, relayed by the coordinator (decision 0049).
- **Date:** 25 Nov 2026.
- **Issues:** #914 (simultaneous finishing cuts the public blisk's blade tips; sev2), #710 (simultaneous finishing over sharp edges and walls facing along the axis). Open items OI-318 and OI-337 (`main`); OI-9992 and OI-9996 (provisional, on PATH-QUALITY-1's unmerged branch), which this lane's work takes up.
- **Requirements:** OP-12 (gouge protection; P1), OP-05 and OP-06 (simultaneous finishing and its tool axis), OP-20 (hidden surfaces), OP-14 (linking round a break), NFR-04 (multiple cores, the UI never blocked), NFR-06 and GC-07 (determinism at any thread count), NFR-07 (clear messages, never a crash), NFR-12 (the user verifies the program).
- **Builds on:** the owner's answer to Q1 of the proposed record [PATH-QUALITY-1](https://github.com/openchuckcam/openchuckcam/blob/docs/decision-PATH-QUALITY-1-finishing-and-ramps/docs/decisions/PATH-QUALITY-1-finishing-edges-points-and-ramps.md) (draft pull request #913, on branch `docs/decision-PATH-QUALITY-1-finishing-and-ramps`), relayed by the coordinator on 25 Nov 2026: **option C, in its own lane** (this one). Option C is the general continuous seed of OI-337 item 1, and a clearance test of the whole tool at every test point, so that simultaneous finishing never cuts into the part, instead of only catching the cut (option A) or only rolling round edges (option B) (where the work starts); and accepted [decision 0255](0255-bounded-tool-contact-checker.md) (the convex-tool argument behind a bounded tool-to-surface distance, and the independent checker `openchuck_testkit::contact`), [0363](0363-simultaneous-finishing-off-axis-sections-walls-and-held-ends.md) item 2 (the wall move, the narrow seed fix), [0133](0133-simultaneous-fitter-tests-the-quarter-points.md) and [0113](0113-toolpath-choices-rounding-cannot-flip.md) (the move test), [0368](0368-simultaneous-finishing-of-hidden-surfaces.md) (hidden surfaces, and breaks where the shank meets the part), [0515](0515-unreachable-areas-in-the-viewport.md) (unreached areas on the part), [0048](0048-pre-1-0-api-changes.md) (a breaking library change bumps the workspace minor version) and [0545](0545-blended-steps-between-rings.md) D3 (when saved operations keep their programs).
- **Amends:** decision 0363 item 2's narrow seed (the flat bottom's blend from centre to corner is replaced by Q1's seed), and decision 0133's move test (its quarter points become Q3's proven test). Decision 0545 D3's rule that saved operations keep their programs is not applied here (Q5), with the reason given. With the Thorough gouge check on, decision 0410 item 2 (a face turn in a zone on the rotary axis is made by `helical::turn_passes`, as before) does not hold: the turn, and a face's ring in the rings pattern, is cut as a track at that X round a whole turn of A, as 0410 item 1 cuts one beside an off-axis section, so that its moves are proven as every other move is (the review of 1 Dec 2026, finding M5; the owner's answer Q-FACETURN A). With the check off, 0410 item 2 stands and the programs are byte-identical.
- **Open items:** adds OI-2304 to OI-2306 (listed under *Open items* below), and the review of 1 Dec 2026 adds OI-2313 to OI-2316 (see *Verification (the review of 1 Dec 2026)*). Depends on no open item. OI-318 and OI-337 are updated in the first build pull request that lands after PATH-QUALITY-1's branch merges, not in this record, because PATH-QUALITY-1's unmerged branch edits the same rows (decision 0130: a row two branches edit is kept twice).
- **Number:** 0729, assigned by the coordinator on 29 Nov 2026 (rechecked at release). Until then the record was named after the lane (SIMUL-EDGE-1). Its open items had provisional numbers (OI-9971 to OI-9978) until release; the coordinator assigned OI-2304 to OI-2311 on 1 Dec 2026, free on `main` (`caad9af4`) and on the unmerged branches, and sets the library version of the pull request that builds it. No project schema number is needed: nothing stored changes under the recommended answers (Q5 B would store a parameter in the operation's free map, as decision 0545 did). No spike.

## Context

### What happens today

Measured by lane PATH-QUALITY on `main` at `d1674b7` (0.63.0) on the public blisk (`testdata/stl/blisk.stl` and `testdata/step/valid/blisk.step`, through `testdata/examples/blisk-start`), simulated at 0.1 mm cells: simultaneous finishing generates at every setting tried, but cuts into the blade tips by 0.91 mm with the 3 mm ball on the STEP blisk, and by 1.7 to 2.55 mm with the 3 mm flat end on both forms. The STL blisk with the 3 mm ball stays within one cell. Generation took 83 to 118 s (STL, ball), 9 to 18 s (STL, flat end), 188 to 369 s (STEP, ball) and 197 s (STEP, flat end), on a shared four-core container, so the times are rough.

The code was read for this record at `main` `aadf3cc8` (0.63.0); `crates/openchuck-path/src/simultaneous.rs` is unchanged in the respect described here since `d1674b7`. Three causes in it are the subject of this record:

1. **The seed follows the surface normal** (`Plan::seed_tip`, `Plan::node`). Each point of a pass is placed by dropping the tool along a line that starts where the tool's point with the drive normal would sit on the drive point. The drive normal comes from the ray cast from outside at that point of the track, and it jumps where the ray passes from one face to another: about 80 degrees at a blade tip. So two track points 1e-7 apart can put the tool on the top of a tip and on its side. The tool-axis plan itself (`axis_plan_from`, a taut string through the tilt band) is continuous; the seed is not. Decision 0363 item 2 built a narrow fix for a flat bottom (its seed blends from centre to corner with the lean) and a raised pose for a jump at the last halving; OI-337 item 1's general form was left out because it changes every part's output.
2. **A test pose measures only where the tool rests** (`Plan::deviation`). The error of a move at a test pose is the drop's offset, read along the drive normal, or on a hidden-surface pass the depth inside the tool of the point the drop came to rest on. A flat end rests on its corner, which reads about zero at any depth, and on a visible pass the reading is scaled by the angle to a normal that has jumped.
3. **The last halving is tested only at its middle** (`Plan::refine_from`): the quarter points and the long-move poses (decision 0133, 0363 item 2) are tested only above `MAX_DEPTH`, and a middle the drop finds nothing under is accepted without a test.

![Seeding the tool at a blade tip: today, and option A of Q1](0729-continuous-seed.svg)

### What stays a limit under every answer

The corner where the shoulder (facing along X), the hub and the blade roots meet is out of reach of a 3 mm tool whose axis must lie across the rotary axis: about 2.5 mm of material stays there (2.56 to 2.59 mm measured). It is reported today as unreached hidden areas, and it stays so: a limit of 4-axis access with this tool, not a defect. #710's *Done when* allows a recorded limit with a clear message and a workaround (a smaller tool, or another strategy there, then rest machining).

### What the fix has to give

- No move of a simultaneous finishing program cuts into the part deeper than the operation's tolerance, for a ball, flat or bull end, on a mesh or a STEP part, on visible and hidden-surface passes (OP-12), and this is shown by a proof at each move, not by sampling.
- Where the tool cannot follow the surface without cutting in, the pass breaks and links round (OP-14), and the user is told where material is left (NFR-07).
- The tool follows a sharp convex edge by rolling round it, so the blade tips are finished, not left.
- The same project, post and version give byte-identical G-code at any thread count (GC-07, NFR-06).
- Nothing says the program is safe to run (NFR-12).

### Terms

To keep clear of the words other lanes and the program already use:

> **Changed on 26 Nov 2026, after the record was accepted.** The owner answered C to the question of what the overcut depth measures (relayed by the coordinator on 26 Nov 2026; see *Q2: the measure, answered after acceptance*). The three entries marked **changed** below replace the accepted wording, which is kept after each, struck through, so what moved can be seen. *On an exact curved face* (C extended to the exact faces, approved by the coordinator for the owner to see here), *Layer* and *Thin wall* are new; *Layer*'s depth was changed again the same day, marked in the entry.

- **Tool gap** (`SurfaceSource::tool_gap`, its answer `ToolGap`) **(changed)**: how far the tool's cutting part (revolved and capped at its top) is above the surface, each face measured along its own outward normal and over itself only: the least height above a face of a tool point whose foot on the face's plane lies on the face, over the faces. Negative by the depth the tool cuts below a face. Not "clearance": the program's linking settings already use Clearance for the distance the tool keeps above the part between cuts. ~~The smallest signed distance between the tool's cutting part (revolved and capped at its top) and the surface; negative where the surface lies inside the tool.~~
- **Overcut depth** **(changed)**: how deep the tool cuts below a face, along the face's normal, where the tool gap is negative; the same measure as the program's tolerance. **(Changed again on 26 Nov 2026, the owner's answer on the convex-edge flaw, option A: the depth into the material.)** **A face counts a tool point below it only where the point is also at least the acceptance (the tolerance) below the plane of each face that meets it at a convex edge or corner; above a face the tool is counted as before, so its clearance is unchanged. On a single face the value is C's. Without this rule, a tool resting on one face just past a sharp convex edge read, along the other face's normal, as cut as far below that face as it was past the edge, a false gouge.** The user-facing word is *gouge* or *overcut*, as the Q4 wording below says. Not "depth of cut" or "depth per traverse" (PQ-2: how deep a ramp's traverse cuts), and not *cut section* or *engaged length* (TOOL-LOAD-1: the tool's load in material). ~~How far the surface lies inside the tool where the tool gap is negative.~~
- **On an exact curved face** **(new)**: the same measure along the face's own local normal, over that face: the depth of a tool point below the face, measured from its foot on the face (the face point it is nearest, on the face's material side), counted where that foot lies on the trimmed face. It is what the re-check against a STEP part's exact faces measures (OI-2307's answer); on a triangle it is the measure above.
- **Layer, amended by [decision 0752](0752-thorough-check-by-separation-on-by-default.md) (proposed):** the proof of a move by separation counts nothing deeper than the layer (the checker's version of measure C, the owner's Q-MEASURE (a) of 5 Dec 2026); the sampled check, which the proof's failures go to, reads as below.
- **Layer** **(new; accepted by the owner as part of C, relayed 26 Nov 2026; depth changed the same day, see below)**: the depth below a face down to which the face counts the tool, the query's limit. **In the move check it is 1.25 times the tolerance (changed).** ~~(at most the larger of the tolerance and the check's allowance)~~ A convex tool cutting deeper passes through it and reads the layer; a tool beyond it, on the far side of a wall thicker than the layer, is not in that face's material and counts nothing there. *Why it changed:* a cut deeper than the layer reads as the layer, so with the layer equal to the tolerance a deep gouge read exactly the tolerance and the check accepted it. On a STL part a deep cut could pass; a STEP part was caught only because each triangle's error is taken off. SE-2 found this in its own check before it was pushed; with the layer a quarter deeper than the tolerance every cut deeper than the tolerance reads deeper than it and fails (the margin is well over the query's own accuracy of 0.0001 mm at the smallest tolerance). The coordinator agreed it as a correctness fix and is telling the owner. **The neighbouring faces at a convex edge are counted as in *Overcut depth* (the owner's answer, option A): a point within the tolerance of such a face's plane is not counted against the face beside it, so the layer's deeper reach reads no false cut at a sharp edge.**
- **Thin wall** **(new; the owner's instruction, wording confirmed by the coordinator, 26 Nov 2026)**: a wall thinner than the layer. When the tool finishes one side, it lies within the layer of the far side, which reads the layer, so the move cannot be proven and is left out (the safe side). Such a move is reported as a thin wall, not a gouge. On a failed move, the deepest point found is tested: a ray into the material from it gives the wall's thickness *t* there; if *t* is less than the depth read, the tool is past the far side of a thin wall. The move is then queried again with the wall's triangles left out (a triangle is in the wall when the material behind it, measured along its normal at its corners and centre, is thinner than the layer); if that query fails, the move is a gouge (a real gouge wins). Leaving the wall out cannot hide a gouge inside it: no point of material thinner than the layer is more than 0.63 times the tolerance from its surface. The sampled thickness decides only the label, never which moves are kept. Not covered: a thin wall no move comes within the layer of (no pass finishes beside it); a wall thicker than the layer needs no warning; on a STEP part *t* is measured on the refined tessellation, within a quarter of the tolerance. The wording, its own warning beside the gouge warning:
  - (a) "simultaneous finishing leaves {count} of the part uncut where a wall is thinner than {layer} mm (a quarter more than the tolerance of {tolerance} mm): {list}. A wall this thin is unlikely to survive milling, and the tool cannot be proven clear of its far side, so those moves are left out: check the model there (it may be a modelling error or a detail too fine to cut), and check these areas in the simulation before running the program". Each item: "X {x0} to {x1} mm on face {n} ({area} mm2), a wall about {t} mm thick" (no face on a mesh); after five, "; and N smaller".
  - (b) on the area's marker: "left uncut: the wall here is about {t} mm thick, thinner than {layer} mm, so the tool cannot be proven clear of its far side; a wall this thin is unlikely to survive milling".
  - The guide shows both beside the gouge wording and says, in its own NFR-12 wording, that neither text means the program is safe to run.
- **Swept tool** **(changed)**: the tool moved along a short straight piece of a move, turning about the rotary axis as the machine turns A along it (SE-2 bounds that motion itself); **piece**: the part of a move between two neighbouring tested poses. ~~The tool moved along a short straight piece of a move without turning (a convex shape).~~
- **Seed**: where the tool's line is placed before it is dropped (OI-337's word).

## Decision

### The owner's answers (25 Nov 2026, relayed)

| Question | Answer | What it means |
| --- | --- | --- |
| Q1: the seed at a sharp edge | A | Drop along the track's ray, turn about the tool's centre to the planned axis, drop again; the tool rolls round sharp edges |
| Q2: the gap query | A | A new method on the public `SurfaceSource` trait (breaking, decision 0048); a STEP part answers on its tessellation, whose stated accuracy comes off the tolerance |
| Q3: how rigorous the check is | A | A proof: every halving level, the whole tool, the sweep bound including A's turn |
| Q4: where no move holds | A | Break the pass, link round, mark an unreached area with a new reason, one warning; no longer refused. **Addition 1:** the reason must say plainly that following the surface there would gouge (overcut) the finished surface: final wording under Q4 |
| Q5: saved operations, goldens | A | Saved and new operations alike; the lobed goldens regenerated and the difference explained; the release note says saved operations' programs change |
| Q6: the time budget | A | 2 times on smooth parts, 3 times on the blisk, release builds, uninstrumented. **Addition 2:** a stage over budget is profiled and optimised first; the owner is asked only if it is still over after that (under Q6, and in SE-2 and SE-3) |
| Q7: the order of the work | A | SE-1 to SE-4 as proposed |

**Addition 3 (terms):** the names this work uses must not clash with those of TOOL-LOAD-1 (*cut section*, *engaged length*, *width of cut*, *Limit tool load*) or PATH-QUALITY-1's PQ-2 (*depth per traverse*). See *Terms* below: the query is named the **tool gap**, not "clearance", which the program already uses for the linking distance above the part.

What the record asked, for reference:

1. **Q1: what "continuous" means at a sharp edge.** Recommended: **A**, the tool's line is set from the track position and the planned axis alone (a drop along the track's ray, then a lean about the tool's centre and a second drop), so the tool rolls round a sharp edge instead of jumping across it. See the first figure.
2. **Q2: the gap query.** Recommended: **A**, a new method on the public `SurfaceSource` trait that gives the smallest gap between the whole tool (its cutting part, also swept along a short straight move) and the surface, exact on a mesh and on a STEP part's tessellation. A breaking library change (decision 0048). See the second figure.
3. **Q3: how rigorous the move check is.** Recommended: **A**, a proven test: every halving level is tested with the whole tool, and a move is kept only when the bound in the third figure shows no point of it cuts deeper than the tolerance.
4. **Q4: where no move holds.** Recommended: **A**, the pass breaks there, the tool lifts round it, and the place is marked on the part as an unreached area with its own reason and named in one warning. The operation is no longer refused for it.
5. **Q5: saved operations and the golden programs.** Recommended: **A**, every simultaneous operation, saved or new, gets the new behaviour, because the old one can cut into the part; the golden programs are regenerated with the difference measured and explained.
6. **Q6: the time it may cost.** Recommended: **A**, up to twice today's generation time on smooth parts and three times on the blisk, measured uninstrumented; beyond that the lane stops and reports before going on.
7. **Q7: the order of the work.** Recommended: **A**, four pull requests; the second (the proven check) stops the blade-tip cuts on its own and may merge before the third (the continuous seed), which finishes the tips.

And what to look at: the three figures below. The measured cuts are in PATH-QUALITY-1's evidence ([its archive on that branch](https://github.com/openchuckcam/openchuckcam/tree/docs/decision-PATH-QUALITY-1-finishing-and-ramps/docs/archive/PATH-QUALITY-1-phase-1)); this record measured nothing new (see *Verification*).

### Later answers (27 to 29 Nov 2026, relayed)

Recorded as relayed by the coordinator (decision 0049). Each amends the answers above where it says so.

**The measure on exact parts, 27 Nov 2026 (Q-A to Q-G).** The owner had the measure on exact (STEP) parts redesigned, then shelved the redesign on 29 Nov 2026. The answers, the design and the evidence are in *The exact-part measure (shelved)* below.

**The Thorough gouge check, 29 Nov 2026.**

- *First answer (A: build it).* The owner judged the time significant and the gain marginal, so the proven check became a per-operation setting, **Thorough gouge check** in the Advanced section of simultaneous finishing, off by default.
- *New evidence the same day* (lane SE-PERF, release build, Simulate at a 0.1 mm cell, the STEP ball-end blisk):
  - Off, the strategy as on `main` (`e24ea63`) overcuts by up to 0.907 mm. 109,680 of 4,044,878 surface samples are beyond one cell, and generation gives no warning.
  - The cause is about ten fed moves inside a pass that still jump between surfaces after every halving (5.6 to 26.5 mm, A turning up to 90 degrees). They are tested at their middle pose only and kept.
  - With the proven check on (the earlier rule, tier B, `23fab1bd`), the worst overcut is 0.051 mm and no sample is beyond one cell. 163 areas are left uncut.
- *Second answer (Q1 A).* The redesign (tier C) is shelved. The check behind the setting is the earlier rule, tier B. A fix to the default for such jumps is lane SE-PERF's, under issue #1009. The setting's shape and default are the owner's question 2, not answered yet.
- *Messages.* An area is called a gouge, "cutting about {depth} mm into it", only where a real tool point is confirmed that deep inside the part, by its own distance to the surface. The measure's depth below one face is not that distance at a part edge, as the 363 replays showed. Every other area left out reads "could not be shown to stay within the tolerance". The concave tool's text and the thin-wall text are kept.
- *Stored and command line.* The setting is the optional `thorough_check` (project schema 30); an older operation has none, so it is off. `--thorough-gouge-check` on `regenerate` and `simulate` turns it on for one run.
- *Q5 amended.* With the setting off, saved operations keep their programs, except where the fix under #1009 changes them.

**OP-12, 29 Nov 2026 (A: a decision record, no change to OP-12 or `docs/requirements.md`).** With the setting off, simultaneous finishing meets OP-12 as the verification plan already tests it:

- the property tests and the simulation;
- the tool-contact check of every fed pose, and of the quarter, middle and three-quarter points of every fed move (decisions 0115, 0133, 0209 item 4.1 and 0255);
- the chord splits;
- Simulate.

The Thorough gouge check is an optional stronger guarantee: the whole move proven within the tolerance, or the place listed. The owner chose A on 29 Nov 2026 (relayed); the owner accepted this record as amended on 29 Nov 2026, relayed by the coordinator (OI-2308, closed).

**Tool types, 29 Nov 2026 (the owner's addition to Q2 A).** The guide's text under the setting says what to expect for each tool type simultaneous finishing takes: flat end, ball end, bull nose, tapered ball, V-bit, chamfer and a custom profile. It gives the measured numbers where there are any and says "not measured" elsewhere. Lane SE-PERF is measuring the bull nose and the flat end on the STEP part, and the ball end on the flat-end mesh case, so that the factors per tool type are on the same parts. The numbers go in *Verification (SE-2)*.

- *Why the tool matters.* A flat end's or bull nose's corner, beside a wall on surfaces hidden from a straight approach, sits at the layer's floor. Those checks fail and are retried. A ball end has no such corner.
- *Proposed, for the owner: a note at the setting.* With the box ticked and a flat end or bull nose as the tool, a line under the row would say "With a flat end or bull nose this check can take many times longer, most of all on surfaces hidden from a straight approach." It is a note, not a warning, and blocks nothing. It is not built until the owner agrees.

#### What each setting guarantees

Neither setting says a program is safe (NFR-12). Both are about the surface the program was made from, within the tolerance.

| | Off (the default) | On |
| --- | --- | --- |
| What is checked | Each pose is dropped onto the surface, so the tool touches it there. Each move is tested at its middle and quarter points, and along a move longer than the tool's reach at poses a quarter of the reach apart (decisions 0133 and 0363 item 2). A move whose test pose leaves the straight move by more than the chord limit is halved, then raised at its middle. | Every move, with the whole tool over its whole length: samples of the tool grown by up to half the tolerance, close enough that no tool point moves more than twice the growth between them, and each failure checked again finer three times. A STEP part is measured on its tessellation, refined until each triangle is within a quarter of the tolerance of its face, with each triangle's error taken off both ways. |
| What it guarantees | No cut beyond the tolerance at the poses tested. **Between them nothing is proven.** A thin feature, a sharp edge, or a move that jumps from one surface to another between two tested poses can be cut into. Until the fix under #1009, such a jump inside a pass is kept; on the STEP blisk it overcut by up to 0.9 mm, which only Simulate showed. | Every kept move is proven within the tolerance against the surface measured. |
| Where it cannot keep a move | On a surface the drive sees, the operation is refused, naming the place. On a hidden surface, the pass breaks there. | The pass breaks, the place is marked and listed: as a gouge only where a cut is confirmed, otherwise as "could not be shown"; a wall thinner than the layer has its own warning. |
| Time (release build, 4 threads) | `main` (25 Nov 2026): `lobed` 1.7 s, `crank_stl` 1.7 s, `blisk_flat` 7.8 s, `blisk_ball` 40.7 s, `step_flat` 140 s, `step_ball` 168 s. | Tier B, measured by SE-PERF: the STEP ball-end blisk 257 s to 518 s (2 times), the STL ball-end blisk 1.3 times, the STL flat-end blisk 13.3 s to 865.5 s (65 times, almost all failed checks on the hidden surfaces' passes). The final head is timed before the guide gives a figure. |

The guarantee of the check (On) is in its own measure: how far the tool lies below each face along the face's normal, a point beside a convex edge counting only where it is the tolerance or more below the neighbouring face too (the owner's answer A to Q2 of 26 Nov 2026). In the independent checker's tool-side measure (decision 0255), the same moves can read deeper beside convex edges: on the public blisk (STEP, 3 mm flat end), the worst was 0.0107 mm against a tolerance of 0.01 mm, at a move's middle or quarter point. Which measure the check uses is Q-MEASURE (OI-2311, raised with [decision 0730](0730-cheaper-move-proof.md)). *This paragraph was accepted by the owner on 30 Nov 2026 (Q-WORDING A, relayed).*

### Questions for the owner

#### Q1: what "continuous" means at a sharp edge (the seed)

Every option keeps the tool-axis plan as it is (the taut string through the tilt band, whose angle is continuous along the track, decision 0497) and changes only where the tool's line is placed before it is dropped. A drop moves continuously with its line: the height at which a tool first touches a surface changes by no more than the line moves. So a line that moves continuously gives a tool that moves continuously, whatever the surface does.

- **A. Drop along the track's ray, then lean and drop again (recommended).** At each track point the tool is first dropped along the ray the track already casts from outside (its line is that ray, which moves continuously with the track). This places the tool's centre point (a ball's centre, a flat or bull end's bottom centre). The tool is then turned to the planned axis about that point and dropped again along its new axis. Both steps move continuously, so the tool does too. At a sharp convex edge the contact stays on the edge while the lean turns from one face's to the other's: the tool rolls round it (the first figure). Nothing detects an edge, so a mesh's facet boundaries and a STEP part's face boundaries are treated alike, and the flat end's special blend of decision 0363 is no longer needed. Ball end: its contact does not depend on the lean, so on a smooth surface it lands where it does today. Flat end: it rests on its corner wherever the surface is not square to its axis, as today, but its corner no longer flips sides. STEP: the drops use the exact drop where it is on, within its accuracy (1e-4 mm, decision 0277), so continuity holds to that; STL to rounding. On hidden-surface passes (OP-20) the first drop is along the contour's own reach direction in place of the ray. Cost: two drops per point instead of one (the second starts from a known contact, so it is shorter). Every simultaneous program changes a little, also on smooth parts (Q5).
- **B. Keep today's seed, and use A's only near an edge.** Where the drive normal turns more than a set angle between neighbouring samples, the seed switches to A's for a stretch round the edge. Fewer programs change (only parts with sharp edges). But the switch is itself a step in the seed, so it moves the jump to the ends of the stretch instead of removing it; a mesh's facet edges read as edges at a low threshold and real edges are missed at a high one.
- **C. Seed from the normal of the tool's offset surface.** Take the normal from the point the tool's centre would be at, offset from the surface by the tool's radius (by a closest-point query), which is smooth over a convex edge. Exact for a ball, and the result is close to A's for it; but a flat or bull end has no single offset surface, so it would need another rule, and the closest-point query is slower than a drop on a STEP part.

*If you answer as recommended:* the tool rolls round the blade tips, so the tips are finished rather than left; OI-337 item 1 is built in its general form; every simultaneous program changes slightly (Q5); `seed_tip`'s flat-bottom blend is removed.

> **As built in SE-3 (7 Dec 2026), within answer A; two amendments proposed by lane SIMUL-EDGE for the owner's acceptance (Q-SE3-HIDDEN and Q-SE3-NORMAL, asked 7 Dec 2026).** The seed is `rolling_seed` in `simultaneous.rs`: the tool is dropped along the line of the drive's ray (its axis pointing out of the part, through the ray's origin outside the part, so the line moves continuously even where the ray's first surface point jumps), turned about its centre to the planned axis, and the line through the turned tip along the planned axis is returned for the drop that places it. The centre is a round tip's centre (a ball, a tapered ball: the first piece of the profile is an arc centred on the axis) or the tip itself (a flat end's or bull nose's bottom centre, a point). It places the tool on every pass the drive's rays reach: spiral, rings, axial, held steps between rings, and the axial pattern's probes for adaptive spacing.
>
> - *Q-SE3-NORMAL (amends "the tool-axis plan as it is"):* for a round tip, the drive point and its normal are read where the tool dropped along the ray touches the surface, not where the ray meets it. A ball dropped along the ray touches where the surface normal passes through its centre, which is not the ray's point wherever the normal leaves the plane through the rotary axis. With the drive read at the ray's point, the axis is planned from a normal other than the one where the tool cuts: on the lobed reference part with Largest tilt 0, the existing OP-06 test read the axis 3.1 degrees off the normal at the contact (its bound is 0.1 degree), axial passes 3.0 degrees, and near a sphere's poles the second drop came to rest 10 mm off the plane through the axis. Read at the contact (on a mesh, the same smoothed normal as before, taken there; on an exact face, the normal at the exact surface point nearest the ball's centre, which is where an exact drop touches and where a drop on the triangles would touch the exact face), those tests pass unchanged. For the same reason a round tip's drive exists wherever the tool dropped along the ray's line rests on the part, not only where the bare ray meets it: beside two pins with a gap between them (OP-20's twin-pin test), the lines that slip through the gap carry a ball that rests on a pin, and requiring the bare ray to hit broke the pass there and left 0.064 mm under each pin (0.18 mm on the hub-less blades). The record's claim under A that a ball "lands where it does today" on smooth surfaces holds only where the normal lies in the plane through the axis. The drop is the seed's own first drop, reused (no drop is repeated, OI-2286's test). A flat bottom needs no change: it rests where the normal equals its axis. **The project owner accepted this amendment on 7 Dec 2026, relayed by the coordinator (decision 0049).**
> - *Q-SE3-HIDDEN (amends "on hidden-surface passes the first drop is along the contour's own reach direction"):* hidden-surface passes keep the seed of decision 0368 (the tool's point with the normal on the drive point) and, there only, the flat-bottom blend of 0363 item 2. On a hidden pass the axis lies roughly along the wall it finishes, so a first drop along the reach direction through the drive point slides along the wall and rests at its top, not on the drive point; and the reach search (`hidden::reaches`) and the placement must use the same seed, or a point found reachable is then refused. The blade tips are on the rays' passes. What this leaves is OI-2338. **The project owner chose this (keep the hidden passes' seed) on 7 Dec 2026, relayed by the coordinator (decision 0049).**
> - *Continuity, as measured:* across a sharp edge turning under the ray (a square bar's corner), the tip moves no further than a bound proportional to the track's step. Along a track that runs over an edge and down (a shoulder's outside edge, the drive's ray dropping to the face below), the ball rolls off the edge and its centre falls as the square root of the step, so no bound proportional to the step holds there; the test shows continuity by refining the step instead (a jump keeps its size, a roll shrinks).
> - *The crankshaft's web edge (Q-SE3-CUT, asked 7 Dec 2026; the owner answered "Investigate", relayed):* with the seed, the default check (Thorough off) cut the public crankshaft 0.0102 mm at one web edge (X 30), against its 0.01 mm tolerance (`main` 0.0062 mm). The cut came from a main pass, not a hidden one. Where the drive passes from a pin to the web, the move's ends stayed 0.86 mm apart on the part after every halving. The track's middle there is on another surface, so the move was read at one pose only, which said 0.0093 mm. That is past the chord (0.4 of the tolerance) but under the tolerance, and the rule of decision 0363 item 2 raised the tool at the middle only past the tolerance. The move was kept, and its deepest point, between the ends, cut 0.0107 mm. Now a move still past the chord after every halving is raised too (up to the same number of raises). One reading is no bound on the move, and the chord is the margin for what it does not see. The crankshaft then reads 0.0053 mm. This tightens 0363 item 2 within this record's aim that the default check keeps the tolerance where it tests; it does not prove the move (that is the Thorough check, Q3). **Proposed by lane SIMUL-EDGE.**

#### Q2: the gap query

The check needs, at a pose, the deepest point of the surface inside the whole tool, and how deep (the second figure). The cutting part, revolved and capped flat at the top of its profile, is a convex solid for every tool the library makes (ball, flat, bull, tapered ball); decision 0255 item 1 uses the same fact. For a convex solid, the depth of a surface point is a distance that a branch-and-bound over the surface's triangles, through the bounding-volume hierarchy the mesh already has, finds exactly. The same holds for the tool swept along a short straight move without turning, since that sweep is also convex: the third figure and Q3 use it.

- **A. A new method on `SurfaceSource`, answered on the triangles (recommended).** `SurfaceSource` gains a method, `tool_gap(profile, line, sweep, limit)`, that returns the smallest signed gap between the tool on `line`, swept along the vector `sweep` (zero for a single pose), and the surface, within `limit`, with the point where it is smallest. A mesh answers it exactly (to rounding) on its own triangles. A STEP part answers it on its tessellation and states how far the tessellation may be from the exact faces through a second method beside `drop_accuracy`; the check subtracts that from the tolerance. A part joined to held regions or tabs (`CompositeSurface`) answers for all of them, as its drop does. The method is written in `openchuck-path`, independently of the test checker `openchuck_testkit::contact`, which stays the independent judge (decision 0255 item 6). **This is a breaking change to the public library API** (decision 0048): the trait's contract grows (every source must answer a gap consistent with its drop) and a new public type carries the answer. The pull request bumps the workspace minor version and adds a changelog entry to `crates/openchuck-path/CHANGELOG.md` saying what broke and how a host adapts; the coordinator assigns the version at release, in merge order (expected 0.65.0 or later). The trait's other implementations in the repository (tests and examples) get the default where one fits.
- **B. As A, but against a STEP part's exact faces.** Port decision 0255's proven hulls of exact faces (Bézier patches, trims) into `openchuck-path`, so a STEP part is judged against its exact faces, not its tessellation. Exact for STEP, but about 1 to 1.5 weeks more, slower at every query, and the product and the independent checker would then rest on the same method, so an error in the method could pass both.
- **C. No trait change: compute it in `simultaneous.rs` from `tessellation()`.** No API break. But the strategy would bypass the surface abstraction the architecture gives every strategy, re-build a search structure per operation, and miss what a `CompositeSurface` or a STEP source knows about itself.

*If you answer as recommended:* `openchuck-path` gains a gap query on every surface source, and a minor version bump with a changelog entry; STEP parts are judged on their tessellation, with its stated accuracy taken off the tolerance, and an exact-face query stays open as OI-2306.

![What a test pose measures: the rest point, or the whole tool](0729-whole-tool-clearance.svg)

##### Q2: the measure, answered after acceptance (26 Nov 2026)

SE-2's tighter search showed that the accepted measure, the depth of the deepest surface point inside the tool, is less than how far a sharp tool corner cuts below a face: a flat end of radius 1.5 mm tilted 25 degrees with its tip 0.6 mm above a plane reads 0.0255 mm, while its corner is 0.0339 mm below the plane. For a corner of angle γ the accepted measure is at least sin(γ/2) of the cut (0.71 for a flat end's 90 degrees), so a move proven within the tolerance could cut up to about 1.41 times the tolerance below a face. Three options went to the owner: **A**, keep the measure; **B**, keep it and divide the allowance by the tool's sharpest corner factor; **C**, measure the depth below each face along its normal, over the face only. **The owner answered C** (relayed 26 Nov 2026).

As built: a face (a triangle, wound counter-clockwise seen from outside, as the import's mesh checks expect) counts the tool points whose foot lies on it, down to the layer (see *Terms*). The **layer** makes C workable where a thin wall stands between the tool and a far face (a blade's back face would otherwise read a cut through the blade); it errs to the safe side, a wall thinner than the limit with the tool within the limit of its far side failing the check. **The owner accepted it as part of C (relayed 26 Nov 2026), and asked that such a move be reported as a thin wall, not only as a gouge: see *Thin wall* in Terms.** The move check's layer is 1.25 times the tolerance, so that a cut deeper than the tolerance always fails (see *Layer* in Terms for the fault this corrects). ~~reading as a gouge. The coordinator approved it as part of C and has put it to the owner to confirm.~~ The proof: over a face's prism, the least height of the tool is at least the Lagrangian dual's bound for any multipliers on the prism's sides, and the best multipliers give the exact least; over a move, the dual's direction is fixed to the surface and the tool's support along it is bounded over each part of the move. The independent checker (`openchuck_testkit::contact`, `Geometry::face_gap`) bounds the same measure its own way (tangent and leaning supporting planes of its own tool model, real values from columns along the face's normal), with no code shared.

#### Q3: how rigorous the move check is

A machine move is straight in X, Y, Z and A. In the machine's frame the tool does not turn: it only moves in a straight line, and the part turns under it. So over a piece of a move, the tool sweeps exactly the convex shape Q2's query measures, and the only thing the query does not see is the part turning through that piece's share of A, which moves no point of the part further than that angle times the point's distance from the rotary axis.

- **A. A proven test (recommended).** Every move is tested at the quarter, middle and three-quarter points at every halving level, the last included, and a pose with nothing under it counts as tested (the gap query answers everywhere; there is no "nothing under it"). A move is kept only when, for each piece between neighbouring tested poses, the gap of the tool swept along that piece, less half the furthest any part point moves as A turns over it, is no deeper than the limit (the third figure). The limit is the operation's tolerance, less the path fitter's chord share (decision 0018 item 12) and the source's stated accuracy (Q2). Where a piece fails only because A turns too far over it, the piece is cut in two and tested again; where it fails because the sweep itself cuts in, the move is halved as today. That is a proof, up to rounding, that no point of the kept move cuts deeper than the tolerance into the surface the source answers for. Tests are made in a fixed order and the query visits its triangles in a fixed order, so the answer is the same at any thread count (GC-07, NFR-06); work is shared across passes, in order, as today. The cost is the number of pieces where A turns quickly (at an edge the tool rolls round, Q1); Q6 bounds it.
- **B. Every halving level and the whole tool, without the proof between poses.** As A, but a move is kept when every tested pose clears; between poses nothing is shown. Cheaper (no extra pieces where A turns quickly), and it would have caught every cut PATH-QUALITY-1 measured; but a sharp edge between two tested poses can still be cut by up to half the distance the tool moves between them, so "never cuts" would be a sampling claim.
- **C. An exact test of the continuous motion.** Solve, for each triangle, the tool's first touch along the combined straight-and-turning motion. Exact, with no pieces, but each test is a root search on a curved motion of a revolved profile for every tool shape; weeks more and the hardest to make deterministic.

*If you answer as recommended:* the move check proves each kept move against the tolerance (the meaning of "never gouges" in this record), the quarter-point test of decision 0133 becomes this test, and the cost is measured against Q6's budget before the work goes on.

> **As built in SE-2 (26 Nov 2026), within answer A.** The query bounds the move's own motion, a straight shift in the machine's frame while that frame turns about the rotary axis, rather than the straight sweep less an allowance for A's turn (the third figure). Seen from the tool, each surface point then moves on an exact curve, and the bound along any direction over a part of the move has a closed-form least, so no share of the tolerance goes to the turn. The proof is the same claim, now for the motion itself; the third figure shows the plan as accepted.

> **Change of method, 27 Nov 2026 (confirmed by the coordinator; the growth by the project owner, "Q1 A", relayed).** The move's own motion, bounded in one query as built on 26 Nov, is **replaced in the move check** by single-pose checks of a grown tool, which is what answer A first described (the furthest any part point moves between tested poses, allowed for).
>
> - *What SE-2 built and why it failed, measured.* The exact motion bound allows for the motion with a slack that grows with the size of the dual's multipliers. Where the tool runs along the edge of a face's region, those multipliers grow without end. Replayed on the public crankshaft (a 3.175 mm ball at the pin's root against the web, turning 0.00097 rad, its flutes 9.6 mm from the axis moving 0.0093 mm), one query ran to its cap at 20 s, against 2 ms for the same pose alone.
> - *What replaces it.* Each move is checked at sample poses, one pose per query, with the tool grown by the furthest any of its points moves between a sample and the midpoints to its neighbours (D). Every pose between then lies inside the grown tool at the nearer sample, and the measure reads no shallower for a larger tool, so a move whose every sample passes is proven.
> - *The growth.* For the first spacing, D is at most half the tolerance (the owner's answer, 27 Nov 2026; first proposed as a tenth). A sample that fails is checked again with finer samples and D a quarter as much, three times. At the finest, a failure is the move's: it is left out, as is a query that runs out of pieces (unproven, never "clear"). The travel counts only tool points within the part's reach of the rotary axis, since a turn keeps each point's distance from it.
> - *Single poses.* Each single-pose query is answered without the dual. It uses planes touching the tool from below, each bounded at the piece's corners, and, where that is short of the acceptance, over the polytope of the piece's region, which can show it empty. Real values come from columns. This is the method of the independent checker, written separately in the query; the checker stays independent. The dual stays for moving queries.
> - *Measured* (release, four threads): lobed 25.2 s and the STL crankshaft 309.2 s at D up to half the tolerance (46.2 s and 678.6 s at a tenth), against 2.0 s each with the check off. The G-code is unchanged in size (1,818 and 20,506 lines). The check before the layer fix took 1.7 s each, but it proved little: its bound was clamped at exactly the acceptance. The cost is the tool's travel divided by twice D: about 90 samples per move at half the tolerance. The move check proves against the operation's own tolerance, with no separate check tolerance (the owner's answer "Q2 A", 27 Nov 2026, relayed). A cheaper test for poses well clear of the surface (jumping samples by the tool's clearance, bounding a whole stretch before sampling, reusing triangles and clips between neighbouring samples; the same measure, tolerance and soundness) is approved and goes to a new lane (the owner's answer "Q3, A but do it in the fable lane", relayed). The overall time budget is with the owner.

![Proving a whole move from tested poses](0729-sweep-bound.svg)

#### Q4: what happens where no move holds

With Q1 A the tool rolls round convex edges, so most edges hold. Some places still do not: a concave corner narrower than the tool, a wall the axis cannot lean to (the shoulder), a lean the tilt band forbids.

- **A. Break the pass, link round, mark the place on the part (recommended).** After the last halving and the raised pose (decision 0363), a move that still fails breaks the pass there on every kind of pass (today only hidden-surface passes break; visible passes refuse the whole operation). The tool lifts and links round it (OP-14). The place is marked on the part as an unreached area (decision 0515) with a new reason, in plain words "the tool cannot follow the surface here without cutting into it", and one warning names how many places and the X and A of the first, and points to the simulation. The largest-tilt note is corrected to report the lean used against the faces the tool touches, not against the next face's normal (PATH-QUALITY-1 cause 5). The new reason is a new variant of the public `UnreachedReason` enum, `UnreachedReason::WouldGouge { depth }` (the overcut depth the move would have made, in millimetres): a breaking change, covered by the same bump as Q2.
- **B. As A, but refuse the operation on visible passes, as today.** Stricter, and no enum change; but one bad place refuses the whole operation, and the advice can only be to limit the operation by a region, which is what users found unhelpful on the blisk (OI-318).
- **C. As A, but the warning only, with no marking on the part.** No enum change; the user has to find the places in the simulation.

**Wording (the owner's addition 1; plain words, as the message rules ask: no decision, open item or requirement numbers).** In the list of unreached areas, after the area's place and size, the reason reads:

> left uncut: following the surface here would gouge the finished surface, cutting about {depth} mm into it, more than the tolerance of {tolerance} mm

and the warning that lists such areas reads:

> simultaneous finishing leaves {n} area(s) of the part uncut, because following the surface there would gouge (overcut) the finished surface by more than the tolerance: {list}; finish them with another strategy or a smaller tool, then check them in the simulation before running the program

The existing warning for unreached hidden areas keeps its wording; an area of either kind is listed with its own reason, and the messages reference (`user-docs/src/reference/messages.md`) explains both. The depth is the overcut the move that was left out would have made, so the user sees what the program avoided, not material removed.

**A tool whose profile is not convex** (a concave custom profile; the project owner's answer "Concave Q1 B" and his acceptance of the wording, 27 Nov 2026, relayed by the coordinator, decision 0049).

- **The rule.** The move check and the gap query both take such a tool as the convex hull of its profile, with each hollow replaced by its chord. The hull holds the tool, so a move proven for the hull is proven for the tool. This one rule replaces the gap query's earlier cylinder of the cutting radius, so the two places agree.
- **Wording.** For such a tool, the warning reads:

  > simultaneous finishing leaves {N areas} of the part uncut, because the tool could not be proven to stay within the tolerance there: {list}. This tool's profile is concave, and the check counts the hollow of the profile as solid, so the real tool may clear some of these areas, but that could not be proven; finish them with another strategy or a convex tool, then check them in the simulation before running the program

  Each area's reason reads:

  > left uncut: with the hollow of the tool's concave profile counted as solid, the tool would reach about {depth} mm into the finished surface here, more than the tolerance of {tolerance} mm; the real tool may clear it, but this could not be proven

- **No other note.** No information note is added to every operation with such a tool; the owner did not ask for one.
- **API.** The unreached reason has to say that the tool was taken as its hull, so `UnreachedReason` changes. That change goes in SE-2's breaking minor bump and its changelog entry.
- **Still to build** at the SE-2 integration:
  - the closed-form tests, written first;
  - the tool-gap test of a profile that is not convex, renamed for the hull;
  - the measured result and time of the lobed test for every tool profile, flagged if over 10 minutes.

*If you answer as recommended:* simultaneous finishing no longer refuses for a cut it cannot avoid; it leaves the place, marks it on the part and says so. The guide's simultaneous finishing pages and the messages reference say what the new warning means and how to finish such a place (another strategy or a smaller tool, then rest machining). The 2.5 mm at the blisk's root corner is reported as today.

#### Q5: saved operations and the golden programs

Q1 A and Q3 A change every simultaneous program a little, also on smooth parts: the lobed reference job's golden programs (`testdata/golden/reference/lobed_linuxcnc.ngc`, `lobed_makera-z1.nc`, used by `crates/openchuck-app/tests/reference_jobs.rs` and `apps/openchuck-cli/tests/e2e.rs`) and the guide's simultaneous finishing figures. No other golden program uses simultaneous finishing.

- **A. Every operation, saved or new, gets the new behaviour (recommended).** The goldens are regenerated in the pull request that changes them, and the pull request states the largest difference between the old and new tool positions on the lobed part and why. Decision 0545 D3 keeps saved programs where the old behaviour is sound; here the old behaviour can cut into the part, so keeping it for saved operations would keep a known cut (OP-12). GC-07 asks for the same output from the same version; a new version may change it, and the release notes say so.
- **B. Saved operations keep the old seed and check; new ones get the new.** A stored flag in the operation's parameters (as decision 0545 did) keeps saved programs byte-identical, but keeps the cut in every saved blisk-like operation and doubles the code to maintain and test.
- **C. A user setting for the new behaviour, on by default.** The user can turn off the safer behaviour; nothing would justify that.

*If you answer as recommended:* opening a saved project and regenerating gives a slightly different simultaneous program; the release notes say that simultaneous finishing now rolls round sharp edges and leaves, instead of cutting, places it cannot follow, so programs differ from earlier versions.

#### Q6: the time it may cost (NFR-04)

The proven check adds gap queries at every halving level, and pieces where A turns quickly; the continuous seed adds a second drop per point. This record has no measurement of the new code (none is built). Estimate: 1.3 to 2 times today's generation time on smooth parts (the lobed job, the crankshaft example), 1.5 to 3 times on the blisk, where the tool rolls round many edges. Everything stays on the existing parallel map across passes, so all cores are used and the UI is not blocked.

- **A. A budget of 2 times on smooth parts and 3 times on the blisk (recommended).** Measured in release builds, uninstrumented, at four threads, before and after, on the public STL and STEP blisk (3 mm ball and flat end, defaults), the lobed reference job, and the crankshaft example (`testdata/examples/crankshaft-simultaneous`, a simultaneous operation added as the guide's worked example does). If a stage goes over, the lane first profiles it (release build with debug symbols, uninstrumented, `perf` or an equivalent sampling profiler, on the public part that is over) and looks for optimisations that keep the proof: for example a cheaper bound on A's turn from the part's radius near the tool rather than its largest, reusing the gap at shared poses between neighbouring pieces, a tighter search margin for the gap query, or the second drop of Q1 started from the first's contact. Only if the stage is still over budget after that does it come to the owner with the figures, the profile and what was tried (Q3 B stays the fallback the owner can pick then). This is the owner's addition 2.
- **B. A tight budget (1.3 times).** It would in practice force Q3 B.
- **C. No budget; report the figures.** Simplest, but leaves a slow-down to be found by users.

*If you answer as recommended:* each pull request carries a before-and-after timing table; no test longer than about a minute is added to the default test run (long cases go to the nightly profile, `.config/nextest.toml`), and any over 10 minutes is brought to you first.

#### Q7: the order of the work

- **A. Four pull requests, the proven check before the seed (recommended).** See the table below. After SE-2 the blade tips are no longer cut (they are left and marked, as PATH-QUALITY-1's option A would have done, but by a proven check); after SE-3 they are finished. SE-2 may merge and be released alone, so #914's cut is closed early even if SE-3 takes longer.
- **B. One pull request.** One review, but a long one, and the cut stays in releases until all of it is done.
- **C. The seed first, then the check.** The seed alone removes most cuts but proves nothing, so a release between the two would still cut where the seed does not roll (concave corners).

*If you answer as recommended:* #914 closes with SE-2 (the cut is gone; the tips are left and marked); #710 closes with SE-3 and SE-4 (the tips are finished; the root corner's limit is recorded with its message and workaround).

### Effort, risk and how the work would be split

| Pull request | What | Effort | Risk | Golden changes | `openchuck-path` API | Can go alone |
| --- | --- | --- | --- | --- | --- | --- |
| SE-1 | Q2: the gap query on `SurfaceSource` (mesh, STEP tessellation with its stated accuracy, composite surfaces; single pose and swept), tested against closed forms and against the independent `openchuck_testkit::contact`; the baseline timings of Q6 | 5 to 7 days | medium (the query's speed) | none | breaking: minor bump, changelog | yes; first |
| SE-2 | Q3 and Q4: the proven move check at every halving level with the whole tool; break, link and mark on every pass; the new unreached reason and warning (Q4's wording); the largest-tilt note; the guide's text; the time against Q6's budget, profiled and optimised first if over | 5 to 7 days | medium (time; breaks on STEP parts from the tessellation's accuracy) | the lobed goldens may change (more halving) | breaking (the new `UnreachedReason` variant): one bump with SE-1 if released together | after SE-1; closes #914 |
| SE-3 | Q1: the continuous seed; the flat-bottom blend removed; the goldens and the guide's figures regenerated, the release note saying saved operations' programs change; the time against Q6's budget, profiled and optimised first if over | 6 to 9 days | high (every simultaneous program changes; hidden-surface passes, rings and held plans, decisions 0497 and 0545, are touched) | the lobed goldens change | none expected | after SE-2 |
| SE-4 | The verification sweep below: the property test over generated parts, the simulations of the public blisk at 0.1 mm and finer, the timings, the evidence in `docs/archive/`, the guide's blisk limit and workaround | 3 to 4 days | low | none | none | after SE-3; closes #710 |

Total about 4 to 5 weeks of lane time at the recommended answers (Q2 B adds 1 to 1.5 weeks; Q3 C adds weeks). All four touch `crates/openchuck-path/src/simultaneous.rs` and `simultaneous/hidden.rs`, so they merge one after the other; SE-1 also touches `surface.rs`, `brep.rs`, `composite.rs` and `assemble.rs`. PATH-QUALITY-1's PQ-2 (ramps, `assemble/entry.rs`) and PQ-3 and PQ-4 (`helical.rs`, `extend.rs`) do not touch these files; PQ-1 is not built, since its Q1 was answered C. Each pull request adds its *Development version* line to `user-docs/src/release-notes.md` (no decision, open item or requirement numbers there) and, where it changes the library, its entry to `crates/openchuck-path/CHANGELOG.md`.

Nothing here needs the owner's hand test before it is built. After SE-3, an optional air cut, or a cut in wood, of a blisk region (blades and hub, away from the root corner) with the public `testdata/examples/blisk-start` project would be routed through lane OWNERCHECKS-PACKS with clear instructions.

### Verification plan (for the build)

Tests are named by requirement and written from the requirement first (AGENTS.md). In `crates/openchuck-path/tests/` unless named; new files join the crate's single integration test binary (decision 0516).

1. **The gap query (SE-1).** `req_op_12_tool_gap_*`: a ball, flat, bull and tapered ball against a plane, a sharp edge and a concave corner at gouge, touch and gap, with closed-form answers; the swept form against the closed form of a ball moving past an edge; a STEP part's answer within its stated accuracy of `openchuck_testkit::contact`'s proven interval on the exact faces; a composite surface with a tab; a proptest of random convex tools and poses on random meshes whose answer lies inside `openchuck_testkit::contact`'s proven interval (the independent judge); bit-identical answers at 1 and 4 threads.
2. **The proven check (SE-2).** `req_op_12_simultaneous_*`: a move over a synthetic sharp edge (a prism with a knife edge, built with `openchuck_testkit::parts::prism`) that today's check keeps and the new one breaks; a middle with nothing under it is tested; a flat end on a hidden-surface pass is measured with the whole tool; a move whose piece fails only by A's turn is split, not broken; the warning and the new unreached reason name the place (`crates/openchuck-app/tests/unreached.rs`).
3. **The continuous seed (SE-3).** `req_op_05_seed_is_continuous_*`: along a track over a sharp edge, the tool's tip moves no further than a bound proportional to the track step, at tilt 0 and 10 degrees, ball and flat end, STL and STEP; the tool's contact stays on the edge while the lean turns.
4. **Never cuts beyond the tolerance, over generated parts (SE-4).** `req_op_12_simultaneous_never_cuts_beyond_the_tolerance`: a proptest over generated parts with sharp convex and concave edges (prisms with random sections, discs with random blades, built from `openchuck_testkit::parts`), random ball, flat and bull ends, tilts and steps. Every fed pose, and the quarter, middle and three-quarter points of every fed move, placed on the machine's straight move (the stations of decisions 0255 and 0133), is checked with `openchuck_testkit::contact`, and the proven deepest cut must not exceed the tolerance. A short case count stays in the default run (under a minute); a larger one runs in the nightly `long` profile.
5. **Simulation of the public blisk (SE-4).** STL and STEP, 3 mm ball and 3 mm flat end, defaults and tilt 0, through `openchuck-cli regenerate` and `simulate` at 0.1 mm and 0.05 mm cells, and at 0.025 mm over a region round two blade tips: no overcut deeper than one cell anywhere; the material left at the tips (expected under one cell after SE-3) and at the root corner (about 2.5 mm, reported) is stated. The evidence goes in `docs/archive/0729-<stage>/`.
6. **The existing suites.** The golden suite (reference jobs gates 1 and 2, regenerated goldens explained), `req_gc_07_*` determinism at 1 and N threads, the simultaneous, rings and hidden-surface tests, and `cargo-semver-checks` with the bump.
7. **Time (Q6).** The before-and-after table in each pull request's record section, release builds, uninstrumented, four threads.
8. **Coverage.** At least 95% of lines per changed crate on a local run of its own tests; the defensive branches left uncovered are named in the pull request.

### Design-time verification methods

The owner asked (29 Nov 2026) that the test methods this lane and SE-PERF used become part of how a strategy is designed. They found the weaknesses and validated the design, but each is far too slow to run inside the product. Each is described below: what it is, its cost, what it found and what it cannot show.

1. **Pose replay.** The tool poses a check failed on are written out (the grown tool's tip and axis) and asked again, alone, on the same surface, under a changed rule or setting. This compares rules without regenerating.
   - *Cost:* about 1,600 s per variant for the 37 hardest STEP poses, release build, 4 threads.
   - *Found:* that the redesign proved 3 of 37 hard poses. It also separated the experiments E1 to E3.
   - *Cannot show:* poses the strategy never reaches under another rule.
   - *Code:* the replay and dump code is archived in `docs/archive/0729-se2-handover/` (`se2-replay.rs.txt`); it was removed from the product.
2. **An independent brute-force oracle.** `openchuck_testkit::contact` measures the same gap by its own code (pair-by-pair convex planes, its own polytope corners), sharing no code with the product. With SE-PERF's edge rule it reads tessellated exact parts too.
   - *Cost:* seconds per pose; the 363 reports took minutes.
   - *Found:* that the measure's depth below one face is not the depth at a part edge (pose 288 and the 21 others). None of the 363 reports was a cut by the checker.
   - *Cannot show:* a cut on a curved STEP part's real edge. It can only confirm a pass there, not a failure.
3. **Fuzzing near edges.** Random poses near the part edges of public models, comparing the product's verdict with the oracle's.
   - *Cost:* SE-PERF's run of 1,400 poses (its time to be confirmed by SE-PERF).
   - *Found:* no pose the product passed that the oracle failed, and none the other way.
   - *Cannot show:* edges the generator does not sample.
4. **Generating with the check off and on, and comparing Simulate.** The same project is regenerated both ways and simulated, and the stock against the part is compared.
   - *Cost:* the generation time of both settings plus two simulations: hours on a bladed part.
   - *Found:* SE-PERF's measurement is running; its numbers go in *Verification (SE-2)*.
   - *Cannot show:* anything smaller than the simulation cell (0.1 mm by default, 0.025 mm at the finest), so it cannot confirm the 0.01 mm tolerance.

**Where this belongs.** A new section of the verification plan, *Design-time verification of a strategy*, after section 4. It would list these methods as what a strategy's design is validated with before it is built into the product's own checks, with their costs and limits, and leave the product's tests as they are. This is proposed and waits for the owner's agreement; the verification plan is not edited here.

## Alternatives considered

The options not recommended under each question are the alternatives, with their reasons. Two more were set aside:

- **PATH-QUALITY-1's option A alone (catch the cut, break the pass).** It is what SE-2 delivers on the way, but by sampling, not by proof, and it leaves the tips unfinished; the owner chose C.
- **Judge a move by the simulation instead of a check in the strategy.** The simulation's cells (0.1 mm) are ten times the tolerance, and it runs after generation; it stays a verification, not the check.

### The exact-part measure (shelved)

The owner shelved this on 29 Nov 2026 (relayed). It is specified here in full, at the owner's requirement, so it can be rebuilt from this record if the branches holding it are deleted.

#### The problem and the requirements it answered

- **The problem.** On a STEP part, the proven check (tier B) measures the gap on the tessellation and takes each triangle's error against its exact face off the answer, both ways. Where the error is a sizeable part of the tolerance, it left out moves for the error, not for a cut. On `step_ball` it left 163 areas, and lane SE-PERF found no real tool point deeper than 0.0099 mm in any of them (`docs/archive/0729-se2-handover/se-perf/step-ball-gouge-replay.txt`).
- **Requirements.** OP-12 (no cut beyond the tolerance), NFR-06 and GC-07 (the same answer at any thread count), NFR-07, NFR-12.
- **The rule of 26 Nov 2026** (the owner's option A on the convex-edge flaw; see *Overcut depth* under *Terms*). Below a face, a tool point counts only where it is also at least the acceptance below the plane of each face that meets it at a convex edge or corner. Above a face, the tool is counted without the clips.
- **The owner's answers of 27 Nov 2026** (relayed), in the coordinator's words:
  - **Q-A = A:** "accept the per-clip threshold rule (error into each clip threshold before the rule: same face max(0,(tol-e_T-eps)cos theta); real edge max(GAP_ACCURACY, tol-e_N-eps); meshes unchanged and byte-identical), closing the soundness gap."
  - **Q-B = B:** "the owner REQUIRES the band within 2e of the tolerance to be REMOVED NOW (not accepted as a price)".
  - **Q-C = yes** (by implication of Q-B): "measure a ONE-SIDED error per triangle at load (exact face above or below T) so only the error in the dangerous direction is subtracted (halves the band), plus exact bounds below; say plainly in the plan if a residual band remains and how large (do not claim it is gone if it is not), and report the load-time cost."
  - **Q-D = B:** the warning's first sentence "... would gouge (overcut) the finished surface by more than the tolerance, or could not be shown to stay within it:"; the reason text when no real deeper point was found: "left uncut: following the surface here could not be shown to stay within the tolerance of {tolerance} mm of the finished surface; no cut deeper than that was found, but the check could not rule one out"; the concave tool's approved text 2 kept for both cases. **Kept in the product.**
  - **Q-E = A:** "a temporary environment switch for old/new measurement, REMOVED before the pull request." Removed.
  - **Q-F = B:** "exact lowest-point bounds for BALL, FLAT and BULL-NOSE tools now (the bull nose needs the torus tube closed form and its tests); tapered, custom profiles and a concave tool's hull keep today's planes (sound, may false-alarm)."
  - **Q-G = A:** "ACCEPTED eps_band = GAP_ACCURACY = 0.0001 mm as the residual band after local refinement on failure (capped; past the cap the area is left out with the 'could not be shown' wording; never a pass)."

#### The design in full

This section describes the exact-part measure (tier C) as it stands at commit `23c5cc2c4bd391aeb3ce0df8a4985db4ee611412` on `claude/lane-simul-edge-se2-exact-measure-shelved`. Paths are under `crates/openchuck-path/src/`. It covers OP-12 (no gouge beyond the tolerance) and keeps NFR-06 (one query runs on one thread; triangles in index order; pieces leave the queue by bound, then triangle index, then the order they were made). Each step is labelled **Proof** where the code's argument is a proof (relative to the measure as defined), and **Judgement** where it is not.

##### The measure in one paragraph

The tool is its cutting profile revolved about its axis and capped flat at the profile's top (`gap.rs`, `Outline::new`). A face is a triangle wound counter-clockwise seen from outside, with outward unit normal `m`, plane `m . y = d`, and three sides `n . y <= b` (`n` square to `m`, pointing out; `Face::new`). A face counts a tool point `y` whose foot on the plane lies on the triangle, at height `m . y - d`. It counts no point deeper than the query's `limit` below it (the *layer*). A point below the plane counts only if it also lies below each *clip* (see 2). The gap is the least counted height over all faces and, for a moving query, over all poses. The answer is an interval `ToolGap { lower, upper, at }`: `lower` is proven, `upper` is the height of a real tool point at one pose over the face point `at`.

##### 1. One-sided error bands per triangle

**Data.** `gap.rs`, `struct Band { above, below }`. `above` is how far the exact face may lie outside the triangle (where it reads the tool deeper than the triangle does). `below` is how far it may lie inside. `Band::even(e)` sets both to `e`. `Band::most()` is `max(above, below)`. A mesh is its own surface, so its band is `Band::default()` (both zero).

**Measurement.** `brep.rs`, `ExactFace::triangle_band(t)` calls `signed_extent(t)`, which returns `(lo, hi)`, the least and most signed distance of a triangle point from the face, positive outside the material. Then `above = max(-lo, 0)` and `below = max(hi, 0)`. If no outward side is found, the band is `Band::even(unsigned_error(t))`.

- The sign comes from the face's outward normal at the face point nearest the triangle's centroid. The implicit function `g` is stepped `±1e-6 (1 + |foot|)` along that normal to see which way it grows.
- Plane: `g(p) = (p - o) . z` at the three corners (exact, since `g` is affine).
- Sphere: `(near - r, far - r)`, where `near` is the distance from the centre to the triangle and `far` is the largest corner distance (exact, since distance from a point is convex and its most is at a corner).
- Cylinder: the same, after projecting the triangle onto the plane square to the axis.
- Cone: `g(p) = radial - (r + h tan a)`. The most is at a corner. The least comes from nested golden-section searches (`golden_least`). Both are scaled by `cos a`.
- Torus and B-spline face: sampled by `sampled_range` at `SAMPLE_STEPS = 6` steps per side (28 points), starting from `lo = hi = 0`, then multiplied by `SAMPLED_SAFETY = 2.0`. For a B-spline face each sample is the closest-point distance, signed by the side of the face's normal.

**Proof** for plane, sphere, cylinder and cone (convexity of the distance function). **Judgement** for torus and B-spline faces: the `SAMPLED_SAFETY` factor is a measurement, not a bound (the doc comment says so).

**Code and comments differ slightly.** The `Band` doc says the band is measured "along the triangle's outward normal". `signed_extent` measures the signed closest-point distance of triangle points from the face, not a distance along the triangle's normal. The two differ by a second-order term in the face's curvature. The search uses the band as a shift along the triangle's normal.

**How the search uses a band** (`gap.rs`, `search`, `Search::push`, `Search::bound`, `Search::measure*`):
- Pruning and the first bound of a queued piece subtract `most()`: `far - most > limit` drops the piece, and `lower = dual_over(...).max(-limit) - most`.
- Every later bound, and every found value, subtracts `above`. The best is stored as `(h - above, point, band)`.
- The answer's `upper` is `found + above + below`, which is the tool point's height `h` plus `below`.
- **Proof** (given the band): the exact face lies at most `above` outside the triangle, so a counted point's height over it is at least `h - above`. It lies at most `below` inside, so the height is at most `h + below`.

**Where bands come from.** `brep.rs`, `BrepSurface::gap_data` computes one band per triangle of the outward-wound tessellation (`oriented`, see 8), in parallel, in input order (`parallel::map_in_order`). A triangle with no face gets `Band::even(deflection)`. `largest` is the most of all `most()`. `tool_gap_accuracy()` returns `largest`. The trait `SurfaceSource::tool_gap` of a `BrepSurface` (`brep.rs`, `impl ... tool_gap`) first sets `target = 0.25 * query.limit`. When `largest > target`, it uses the whole tessellation refined to that target (`refined_for(target)`, cached per `target.to_bits()` in a `Mutex<Vec<..>>`; see 4).

##### 2. The measure and the clip thresholds

**Neighbours.** `gap.rs`, `convex_neighbours(mesh)` returns, for each triangle `i`, a `Vec<Neighbour>` in index order, where `type Neighbour = (Vec3 normal, f64 offset, bool convex, u32 index, f64 rise)`.

- Corners are matched by bit-equal coordinates, with `-0` taken as `0` (`(x + 0.0).to_bits()`).
- A neighbour is any other triangle sharing a corner.
- A neighbour whose normal is within `m . n > 1 - 1e-12` of the triangle's own is skipped (coplanar).
- `eps = 1e-9 * max(1, largest |coordinate| of any vertex)`.
- `rise(pts, n, d) = max(0, max over the corners of n . p - d)`.
- The pair is convex when `rise(neighbour's corners, own plane) <= eps` and `rise(own corners, neighbour's plane) <= eps`: each triangle lies on or below the other's plane.
- The stored `rise` is 0 for a convex pair. Otherwise it is how far this triangle's highest corner is above the neighbour's plane.

`MeshSurface` (`surface.rs`) finds these lazily in a `OnceLock` (`neighbours()`). It then applies an optional `NeighbourRule` (`type NeighbourRule = Arc<dyn Fn(&TriangleMesh, &mut [Vec<Neighbour>]) + Send + Sync>`, set by `with_neighbour_rule`), or uses a list given whole by `with_neighbours`. `convex_neighbour_indices(i)` lists the `index` of every entry with `convex == true`.

**The rule of 26 Nov 2026 (option A, the depth into the material).** This is the `Face` doc in `gap.rs`. A face counts a tool point below its plane only where the point also lies at least the query's acceptance below the plane of every convex neighbour. **Proof** (on a mesh): a point within that of a neighbour's plane is within it of the surface, the material being below both planes at a convex edge. So that point is no cut deeper than the acceptance.

The acceptance enters as `inside` (`search`):
- `inside = max(-accept, GAP_ACCURACY)` when `accept` is finite;
- `inside = GAP_ACCURACY` otherwise.

`GAP_ACCURACY = 1e-4` mm. The move check asks `accept = -allowed`, so `inside` is the tolerance.

**Thresholds with the error (owner's Q-A, 27 Nov 2026).** `gap.rs`, `clip_depth(inside, same_face, m_normal, n_normal, above_m, above_n, rise)`. Let `cos = m_normal . n_normal`.

- **Tessellation edge.** If `same_face && cos >= CREASE_COS`, the depth is `max((inside - above_m) * cos, 0)`. `CREASE_COS = 0.866_025_403_784_438_6` (cos 30°).
  - **Proof** (from the comment): a point not counted is less than `(inside - above_m)/cos * cos`, so less than `inside - above_m`, below `m`'s plane. Over `m`'s footprint, `n`'s plane lies above `m`'s at a convex edge, and the point is at least `h cos θ` below `n`'s plane. So its depth below the exact face is at most that plus `above_m`, which is less than `inside`.
- **Part edge, crease or mesh.** Otherwise the depth is `max(inside - above_n - rise, GAP_ACCURACY)`.
  - This applies at an edge between faces, at a crease sharper than 30° within one face, or on a mesh (where `faces` gives `None`, so `same_face` is false).
  - On a mesh, `above_n = rise = 0` and the depth is `inside`, as before.

**The crease rule** (commit `49d03a9f`). At the blisk's blade tips, the tip and the blade side can be one exact face meeting at about 87°. There `inside * cos θ` was near zero, so a tool within the tolerance of the side read as cut to the layer below the tip. A same-face pair turning more than 30° therefore takes the part-edge threshold.

**Where the thresholds are applied.** `gap.rs`, `Search::face(corners, m, triangle)`.

1. Per triangle, cached in `Search::clips: BTreeMap<u32, FaceClips>` with `type FaceClips = (Vec<(Vec3, f64, f64)>, Vec<Vec3>)`, it builds, for each convex neighbour, the clip `(n, d - depth, depth)` with `same = faces(i).is_some() && faces(j) == faces(i)`. It also keeps every neighbour's normal (for `Face::around`).
2. Per piece, it keeps only the *relevant* clips: those that some piece corner, or some corner moved `limit` down along `-m` (the floor), lies beyond, using `n . p > b - 1e-9 (1 + |corner 0|)`. **Proof:** the region between face and floor is the convex hull of those six points, so a clip all six satisfy cuts nothing off.
3. `Face::inside` is set to the least depth among the relevant clips, starting from `Search::inside`.

**Code and comment differ.** The part-edge floor at `GAP_ACCURACY` is not covered by the comment's argument. Where `above_n + rise > inside - GAP_ACCURACY`, the threshold is held at `GAP_ACCURACY`, and a point that deep below `n`'s plane may be deeper than `inside` below `n`'s exact face.

##### 3. Bounds and the search

**The open and clipped regions.** In `Search::bound` and `Search::measure`, `open` is the piece's prism without clips and `clipped` is the prism with them. The piece's value is the open region's least height where that is not below the face, else the clipped region's, else 0. The proven bound is `max(open_lower, min(0, clipped_lower))`.

**The `Face::inside` shortcut.** The clipped region is worked out only where `open_lower < -face.inside`. Where `open_lower >= -face.inside`, `clipped_lower = min(0, max(open_lower, -inside))`. The same gate appears as `reaches(lower) = lower - above >= target && lower >= -clipped.inside`, and in `measure` as `short`. **Proof:** the clipped region is a subset of the open region, so its least is never below the open one. Skipping it only loses tightness.

**The dual.** `Face::dual(lam)` returns `w = m + Σ λ_i n_i` and `c = d + Σ λ_i b_i` over the sides then the clips (`Face::constraints`). `Body::dual_over(w, c, s0, s1)` bounds `min over the tool of w . y`, less `c`, over the fractions `s0..s1` of the move. At a single pose it is `lowest_first(w) - c`, where `lowest_first(w) = w . tip - reach_along(-w)`. **Proof** (Lagrangian weak duality): every `λ >= 0` gives a proven bound, and the best `λ` give the exact least.

**Exact support for ball, flat and bull-nose ends.** `reach_along(v)` is `outline.support(|v - axis (axis . v)|, axis . v)`, held at 0 or more. `Outline::support(a, b)` (with `a >= 0`) is the largest of:
- the tip `(0, 0)`;
- `a r + b z` at each end of each profile piece;
- for each convex arc whose angle range contains `atan2(b, a)`, the value `a r_c + b z_c + radius * hypot(a, b)`.

`Outline::support_point` returns where that largest value is reached.

**Proof:** a solid of revolution's support along `v` is reached with the radial direction along `v`'s radial part, which reduces it to the profile's support in the half-plane. Every profile is lines and convex arcs (the cap line is added by `Outline::new`), so the largest is at a vertex or at an arc's tangent point:
- a flat end has its corners;
- a ball end has its arc;
- a bull nose has its corner arc (a torus in 3-D) between two lines.

A profile that is not convex is first replaced by its convex hull (see 8).

**Multipliers.** `Body::multipliers(face, f, highest)` tries candidates and keeps the one with the highest dual. Each one-side multiplier is found by bisection of the slope `beyond(support_point(-(m + n λ)), i)`:
- the bracket is grown ×4 from `1e-3` up to `MAX_MULTIPLIER = 1e9`;
- then `MULTIPLIER_STEPS = 60` bisection steps follow;
- both ends of the last bracket are tried.

The steps are:
1. Zero multipliers, when the tool's lowest point along `-m` is inside every side.
2. One side at a time.
3. Two sides at a corner, from the tool's normal where the corner's column meets it (`corner_multipliers`).

**Dual ascent with exact support (owner's Q-F).** `Body::ascend(face, start)` does coordinate ascent at a single pose for at most `ASCENT_ROUNDS = 40` rounds. Each multiplier in turn is moved by bracket and bisection to where the slope `n . support_point(-w) - b` is zero. The ascent stops when a round gains no more than `ASCENT_GAIN = 1e-9` mm. **Proof:** any `λ` is a proven bound, and the ascent only raises it. Its limit is the exact least where the region holds the tool's lowest point (strong duality).

The ascent runs in `Search::bound` only when all of these hold:
- the query is at a single pose;
- `band.most() > 0` (an exact part; a mesh keeps its answers);
- the bound so far, `bound.max(-limit) - above`, is below `-Search::inside`.

It runs on the clipped face capped to `MOST_CLIPS` clips (`clipped.bounding().get(3..)`). It starts from `multipliers(capped, 0, false)`, unless `Body::beside(capped)` already shows the region empty.

**Polytope bound and `MOST_CLIPS`.** `Body::polytope_bound` intersects the region's sides, the floor `(-m, limit - d)`, a cap `(m, d + cap)` and one tool plane at a time. It takes the least of `m . y` over the corners (`polytope_lowest`, every three planes intersected, with tolerance `1e-10 * scale`). An empty polytope gives `INFINITY`. The tool planes come from `Body::cheap_planes` (moving) or `Body::lower_surface` (single pose; `LEAN_STEPS = 40`, `NEAREST_STEPS = 24`, `MOVING_LEAN_STEPS = 14`, `LEANS = [0, 0.05, 0.15, 0.3, 0.5, 0.75, 1.05, 1.35]` radians).

The work grows with the fourth power of the number of planes. So `Face::bounding()` keeps the three sides and at most `MOST_CLIPS = 24` clips: those with the least `b - n . centroid` (nearest the piece's centre), with ties broken by index. **Proof:** fewer clips give a larger region, so its least is still a lower bound, and where it is empty so is the clipped region (commit `23a58c97`; the case is the pole of a sphere of revolution).

**The search.** `gap.rs`, `search(body, triangles, limit, accept, budget, error, neighbours, faces)`.

1. Drop non-finite or degenerate triangles. `cap = min(budget, MAX_PIECES)` with `MAX_PIECES = 200_000`.
2. With a finite `accept`, run `Search::prove(triangles, accept + GAP_ACCURACY)`. This is bounds only, with the latest `KEPT = 8` proving planes reused across triangles. If every triangle is proven, or `cap == 0`, return `ToolGap { lower: least, upper: INF, at: tip }`, or `None` if `least > limit`.
3. Queue every triangle with `push` (span `(0, 1)`).
4. Loop, popping the least bound:
   - **Early break with a piece budget** (`budget.is_some()`): if a best value exists with `value + 2 * band.most() < accept`, break. **Proof:** `upper = value + above + below <= value + 2 most < accept`, so no bound can reach the acceptance.
   - If `piece.lower >= found - GAP_ACCURACY`, `>= accept` or `> limit`, finish. If `piece.lower < accept`, note the triangle short.
   - Measure the piece once if it is unmeasured.
   - Split it in two, either along the move (when the tool travels across it by at least a tenth of the deficit, or by at least the piece's length when nothing is found) or at its longest side. Pieces shorter than `MIN_PIECE = 1e-9` mm and spans shorter than `MIN_SPAN = 1e-9` are not split.
   - When `pieces >= cap`, stop.
5. Every piece left in the queue with `lower < accept` is noted short.
6. With nothing found and the cap reached, return `lower` with `upper = INF`.
7. Otherwise return `lower = min(lower, found)` and `upper = found + above + below`.

`SIDE_MARGIN = 1e-7` mm is the margin within which a tool touching a side is taken as off the face (`Body::beside`, `Body::over`).

**Short triangles.** A thread-local `SHORT: RefCell<Option<Vec<u32>>>` collects them while `collect_short(f)` runs. `note_short(t)` pushes `t` only when a collection is open. `collect_short` returns `(f(), sorted dedup list)` and restores any outer collection.

**`Search::measure_single`** handles a single pose without the dual:
- The bound is `Search::bound`'s.
- Real values are the columns (`Body::column`, `COLUMN_STEPS = 50`) through the piece's centre and corners, plus the polytopes' lowest corners and the tool's free lowest point (`Body::found`).
- The clipped region gives the value below the face, held at 0 or less.

**`Search::measure`** handles a moving query:
- It uses poses `s0`, mid, `s1` and the hint.
- It takes the dual at each pose with multipliers scaled by `MULTIPLIER_SCALES = [1e4, 1e3, 1e2, 30, 10, 3, 1]` (`scaled`).
- `MAX_PART_TURN = 1.0` radian is the most a part may turn for `dual_over` to bound it.

##### 4. Recheck of short triangles and refinement by quarters

**Constants** (`brep.rs`):

| Constant | Value | Meaning |
| --- | --- | --- |
| `RECHECK_BAND` | `1e-4` mm | Band width (both sides together) the recheck refines towards |
| `RECHECK_TRIANGLES` | `2_000` | Most starting triangles |
| `RECHECK_ROUNDS` | `8` | Most rounds |
| `RECHECK_PATCH` | `20_000` | Most triangles in the patch |

**Trigger** (`BrepSurface::tool_gap`). The search runs under `collect_short`. The answer `g` *fails* when `accept` is finite and `a - 2 * largest - GAP_ACCURACY <= g.lower < a`. The recheck runs only when all of these hold:
- the answer fails;
- `query.pieces` is `None`;
- the query is a single pose (sweep length 0 and no rotation);
- `query.skip_walls_thinner_than` is `None`;
- `largest > 0.5 * RECHECK_BAND`.

A `Some` answer from the recheck replaces `g`.

**Code and comment differ.** The comment says the band takes "at most the error off each clip's threshold". Since the rise allowance (5 and 7), a part-edge threshold can drop by `above_n + rise`, with `rise` up to the two triangles' band widths summed. A failure more than `2 * largest` short could then still come from the tessellation.

**`BrepSurface::recheck`**:

1. `near` = the short triangles plus their convex neighbours on the first surface, sorted and deduplicated. If it is empty or longer than `RECHECK_TRIANGLES`, return `None`.
2. Copy those triangles into a patch with remapped vertices, keeping each triangle's face and band. A missing band becomes `Band::even(deflection)`. `origin[k]` records each patch triangle's index in the first surface.
3. For each of up to `RECHECK_ROUNDS` rounds:
   1. Compute `convex_neighbours(patch)`.
   2. Apply `exact_convex` (see 5), with the source's `outside_pairs` and `edge_reach()`.
   3. Apply `inherited` (see 6) to make a `MeshSurface`.
   4. Ask it with `tool_gap_with` under `collect_short`, with the patch's bands and `largest`.
   5. If the answer is `None`, stop. Otherwise keep it as `answer`. If `answer.lower >= accept`, stop.
   6. `wanted` = the short triangles plus their convex neighbours in the patch, kept only where `above + below > RECHECK_BAND`. If it is empty, stop.
   7. `target = max(0.25 * widest, 0.5 * RECHECK_BAND)`, where `widest` is the largest `most()` among the wanted triangles.
   8. Run `refine::refine_only(faces, patch, face_of, bands, target, deflection, wanted)`. If the result has more than `RECHECK_PATCH` triangles, stop with the last answer.
   9. Map `origin` through `Refined::parents` and continue.
4. Return the last `answer`, which may still fail.

**Why the neighbours are wanted** (commit `4feea559`). A neighbour's `above` sets how deep below its plane a point must be for the short triangle to count it. A planar blade side with no error was left short by wide curved tip triangles that were never refined.

**Proof:** the first search proved every other triangle at least the acceptance by its own bound, and each bound is sound alone. A neighbour left out of the patch loses only its clip, which makes the patch count more, never less.

**Refinement** (`refine.rs`, `refine` and `refine_only`):
- Vertices repeated at face boundaries are merged by bit-equal coordinates.
- In each of up to `MAX_ROUNDS = 24` rounds, every wanted triangle with error (`Band::most`) over `target` is split by longest-edge bisection (Rivara's LEPP, `Work::refine`). The neighbour across the longest side is split first until it shares that side as its own longest. A guard stops after 10,000 steps.
- `Work::split(a, b)` splits every triangle on the side at its midpoint, keeping each triangle's winding (`[p, m, r]` and `[m, q, r]`).
- The midpoint is projected onto the face of each triangle using the side. With two or more faces (a shared edge), it is projected onto each in turn for up to `BOUNDARY_STEPS = 50` rounds, until it moves less than `1e-12`. A projection is accepted only within `|pa - pb|` of the chord midpoint.
- Sides shorter than `MIN_SIDE = 1e-5` mm are not split. Splitting stops at `MAX_TRIANGLES = 4_000_000`; a triangle left over its target keeps its measured band.
- New triangles are measured with `triangle_band` in parallel, in index order. A split child inherits `want` and `parent` from the triangle it came from.
- The result is `Refined { mesh, faces, bands, largest, parents }`.

**Doc and code differ.** The doc of `Work::split` says the point is "placed on the exact face of the lowest-numbered of their faces". The code projects onto all of them in turn.

##### 5. Exact-edge convexity

**Outside pairs.** `brep_edges.rs`, `outside_pairs(edges, faces) -> PartEdges`, where `type PartEdges = BTreeMap<(u32, u32), Vec<Vec<Point3>>>`. For each edge, examined in parallel in model order, it pairs `edge_pairs(edge, faces)` with the edge's points: the exact curve's samples (`exact_points`) where they agree with the polyline, else the kernel polyline. `fold_pairs` keeps a pair only if every edge it shares is outward. `edge_pairs` gives:
- **One face** (a boundary or a seam): no pair.
- **Two faces**, with a polyline of at least two points longer than `WELD = 1e-5` mm, and both faces found: one pair, outward if `outward_throughout`.
- **Three or more faces**, a degenerate edge, or a face not found: every pair, marked not outward. Such a pair can then never be in `PartEdges`.

`outward_throughout(a, b, polyline)` checks the places from `samples_along` (the midpoints of up to `MAX_SAMPLES = 32` evenly spread segments of the kernel polyline). At each place:
1. Both closest points must be found.
2. The faces must turn by more than `SIDE_DEGREES = 0.5°`, that is `na . nb <= cos 0.5°`.
3. `into_face` must find the direction into each face: square to the edge in the tangent plane, stepped `PROBE = 0.05` mm in `(u, v)` and kept on the face by its trim test.
4. The edge must be outward: `nb . into_a < 0` and `na . into_b < 0`.

**Judgement** (the doc says so): the places are samples. An edge is not proven outward between them. The argument is that an edge turning inward between two outward places must pass through tangency there.

**Upgrade.** `brep.rs`, `exact_convex(mesh, neighbours, faces, bands, pairs, near)` marks an entry `(i, j)` convex when all of these hold:
1. It is not already convex, and `faces[i] != faces[j]`.
2. The face pair (smaller number first) is in `pairs`.
3. A corner of `i` bit-equal to a corner of `j` (`same_point`) lies within `near` of a segment of one of that pair's edge lines (`distance_to_segment`).
4. `error = width(i) + width(j)` is finite, with `width = above + below`.
5. `j`'s corners are no more than `error` above `i`'s plane, and `i`'s corners no more than `error` above `j`'s plane. Here the heights are not clamped at zero.

The entry's `rise` from `convex_neighbours` is kept, so its clip is lowered by it (see 2).

`near` is `BrepSurface::edge_reach() = 2 * deflection + 1e-3` mm: the edge is sampled at the model's tolerance and its faces' tessellations are within it, so twice the stated deviation plus a micrometre. `BrepSurface::convex_rule(pairs, faces, bands)` wraps `exact_convex` as a `NeighbourRule`. It is set on the load-time surface (`gap_data`) and on each refined surface (`refined_for`).

The shared-corner condition (commit `9554c585`, lane SE-PERF's review) keeps out triangles that meet only at a point reached through a third face, or that are welded across a sliver.

##### 6. Option A inheritance

`brep.rs`, `inherited(source, mesh, faces, origin, neighbours) -> Option<MeshSurface>`. For each patch triangle `t` with origin `from` and face `f`, each non-convex entry `j` is marked convex when all of these hold:
- `origin[j] != from`;
- `faces[j] != f`;
- `origin[j]` is in `source.convex_neighbour_indices(from)`, cached per `from`.

The result is `MeshSurface::new(mesh).with_neighbours(neighbours)`. The clips use the children's own planes, and the entry keeps the `rise` that `convex_neighbours` gave.

**Why.** Refining a curved part edge leaves children that share only a midpoint. A new corner on the edge's curve can lie a hair outside a curved neighbour's chord. The mesh alone then loses the edge and its clip, and counts the tool beyond it (the blisk's blade tips, commit `a2bcb638`). This is "option A" (the owner's answer of 26 Nov 2026) carried through refinement.

##### 7. The curved-concave rise allowance

**What the code does.** For an upgraded or inherited pair, `clip_depth` subtracts `rise`, the height of the counting triangle's highest corner above the neighbour's plane, from the part-edge threshold.

**The argument** (the `clip_depth` doc; lane SE-PERF's caution of 28 Nov 2026):
- At a part edge whose faces meet at outside corners, `m`'s corners on the edge lie on `n`'s face.
- Beyond `n`'s footprint, `n`'s plane can pass below `n`'s face where that face curves the concave way along the edge.
- Over `m`'s footprint, the face's distance above `n`'s plane is taken to be at most its value at `m`'s corners, which is `rise`.

**Judgement, not a proof.** The bound holds for a face that curves one way along the edge. It is not shown for a face with an inflection along the edge, for a face that twists across it, or for corners of `m` that are not on the edge. The gate `rise <= width(i) + width(j)` (see 5) limits how far the allowance can go, but it is a tessellation-error gate, not part of a proof. The test `req_op_12_a_far_neighbour_at_a_concavely_curved_part_edge_hides_no_cut` pins one case: faces `z = k x²` and `y = k x²` with `k = 0.004`. A ball pressed 0.011 mm in reads below the tolerance; one pressed 0.008 mm in passes. The record 0729 is to state this judgement.

##### 8. Winding and the convex hull of a concave tool (both KEPT in the product)

**Winding.** `brep.rs`, `oriented(faces, mesh, face_of)` runs in parallel, per triangle, in order. A triangle is turned over (corners 1 and 2 swapped) when its normal points against the exact face's outward normal at the face point nearest its centroid (`closest_within(centre, f64::MAX)`). A triangle with no face or no nearest point keeps its winding. `gap_data` uses the oriented mesh for bands, refinement and the gap surface. Refinement keeps each child's winding. **Kept in the product** after the shelving (archive README, `tier-b-to-shelved-head.diff`).

**Convex hull of a concave tool** (owner's "Concave Q1 B", 27 Nov 2026):
- `cutter.rs`, `convex_hull_profile(p)` returns the profile itself when convex. Otherwise it replaces each convex arc (one bulging into the tool) by its chord and validates the result. It returns `None` if the result is still not convex.
- `convex_cover(p)` is the hull, or else the cylinder of the cutting radius from the tip to the top.
- `gap.rs`, `Outline::new` uses the hull, and its own bounding cylinder when the hull is `None`.
- `simultaneous.rs` grows the move check's tools from `convex_cover(&grown)` (see 9).
- **Proof:** the hull holds the tool, so a gap proven for it holds for the tool.
- **Kept in the product.**

**Docs and code differ.** The module doc of `gap.rs` (lines 8 to 11) and the doc of `SurfaceSource::tool_gap` in `surface.rs` still say a non-convex profile is replaced by the cylinder.

##### 9. The move check that calls it

**`simultaneous.rs`**:
- `LAYER = 1.25`: faces count the tool to `1.25 * allowed` below them.
- `move_query(sweep, allowed) = GapQuery::swept(sweep, LAYER * allowed).accept_above(-allowed)`.
- `proven(g, allowed)` is `g.lower >= -allowed`. Here `allowed` is the operation's tolerance.

**Grown tools.** With the Thorough check on:
- `checks[l] = (d_l, grow_profile(convex_cover(grown), d_l))` for `l = 0..CHECK_LEVELS`;
- `CHECK_LEVELS = 4`;
- `d_l = CHECK_GROWTH * tolerance / 4^l`, with `CHECK_GROWTH = 0.5`;
- so the growths are 0.5, 0.125, 0.03125 and 0.0078125 times the tolerance.

**Comment and code differ.** The comment above that code says "a tenth of the allowance, then each a quarter". The constant is a half.

**`check_motion` and `MoveCheck::span(f0, f1, level, asked)`**:
- `n = ceil((f1 - f0) * travel / (2 * grow))` samples, each at the middle of one of `n` equal steps. `travel` bounds how far any tool point moves over the whole move.
- So between a sample and the midpoints to its neighbours, no tool point moves more than `grow`, and between samples no more than `2 * grow`.
- Each sample asks `tool_gap(profile_l, grown(line, grow), move_query(0, allowed))`. `grown` moves the tip `grow` back along the axis.
- The pieces are `within_pieces(SAMPLE_PIECES = 4096)` except at the last level, which has the search's whole cap.
- A failed sample is checked again over its own step at `level + 1`. At the last level a failure is the move's.
- **Proof:** every pose between lies inside the grown tool (its Minkowski sum with a ball of radius `grow`). Each face's counted set for a larger tool holds the smaller tool's, so the measure reads no shallower. A move whose every sample is proven is therefore proven.

**Stretches** (owner's method 2):
- When the motion is given and `n <= STRETCH_MOST = 2^20`, runs of at least `STRETCH_MIN = 2` samples are first asked whole with `within_pieces(0)` (bounds only).
- An undecided run is asked once more with the finest growth.
- If still undecided, it is halved.
- Runs shorter than `STRETCH_MIN` are sampled.

**Thin walls.** `MeshSurface::walls()` is lazy (`OnceLock`). It samples `wall_at` at each triangle's centre and halfway to each corner, along `-n`. The first face hit counts as the back of a wall only if its normal makes more than 60° with the ray (`m . d > 0.5`). `GapQuery::skip_walls_thinner_than(w)` drops triangles whose wall is thinner than `w` (`near_triangles`).

After a failure, `thin_wall(line, query, g, profile)` works like this:
1. It projects `g.at` and casts a ray inward from `START = 1e-6` mm inside, to at most the layer.
2. If `wall < -g.upper` and `wall < layer`, it asks again with `skip_walls_thinner_than(layer)`.
3. If that answer is `None` or proven, the failure is a thin wall `(wall, face)`.

Either way the move is left out. A recheck (see 4) never runs on a query with `skip_walls_thinner_than` set.

**After a failure.**
- A cut is called *found* only when `g.upper < -allowed` and `depth_inside` confirms that a real tool point, less its growth, is deeper than `allowed` by its own distance to the surface.
- Otherwise the move is "not proven" (owner's answer of 29 Nov 2026).
- `GOUGE_SPLITS = 32` caps how many times one move may be split because its proof failed.

##### Tests that pin each rule

1. **Bands:**
   - `brep::tests::req_op_12_a_triangle_s_band_holds_its_face_on_the_side_it_bends`
   - `tool_gap::req_op_12_tool_gap_of_an_exact_part_takes_its_error_one_way`
   - `tool_gap::req_op_12_tool_gap_of_an_exact_part_states_its_tessellation`
2. **Measure and thresholds:**
   - `gap::tests::req_op_12_a_cut_past_the_tolerance_beside_a_near_level_edge_is_not_passed`
   - `gap::tests::req_op_12_a_cut_well_within_the_tolerance_on_a_curved_face_passes`
   - `gap::tests::req_op_12_the_gap_over_a_curved_face_never_passes_a_cut_past_the_tolerance` (proptest, 64 cases)
   - `gap::tests::req_op_12_a_tool_beside_a_sharp_crease_within_one_face_reads_no_false_cut` (crease rule)
   - `tool_gap::req_op_12_tool_gap_of_a_ball_resting_beside_a_square_edge_reads_no_cut`
   - `tool_gap::req_op_12_tool_gap_of_a_ball_plunged_at_a_square_edge_is_a_cut`
3. **Bounds and search:**
   - `tool_gap::req_op_12_tool_gap_at_a_corner_where_hundreds_of_faces_meet_is_answered_and_agrees` (`MOST_CLIPS`)
   - `tool_gap::req_op_12_tool_gap_within_no_pieces_is_from_the_bounds_alone`
   - `tool_gap::req_op_12_tool_gap_within_pieces_found_deeper_than_accepted_answers_with_what_it_has` (early break)
   - `tool_gap::req_op_12_tool_gap_of_a_bull_nose_on_a_slope`
   - `tool_gap::req_op_12_tool_gap_agrees_with_the_independent_checker`
4. **Recheck and refinement:**
   - `tool_gap::req_op_12_a_failed_pose_on_an_exact_part_is_rechecked_on_finer_triangles`
   - `tool_gap::req_op_12_a_tool_within_the_tolerance_of_a_curved_face_beside_a_part_edge_passes` (neighbours wanted)
   - `refine::tests::req_op_12_refined_triangles_are_within_the_target_and_the_mesh_has_no_new_cracks`
   - `refine::tests::req_op_12_refining_chosen_triangles_leaves_the_rest_as_they_were`
5. **Exact-edge convexity:**
   - `brep_edges::pair_tests::req_op_12_only_faces_meeting_at_outside_corners_are_convex_pairs`
   - `brep_edges::pair_tests::req_op_12_a_face_pair_with_one_inside_edge_is_not_convex`
   - `brep_edges::pair_tests::req_op_12_an_edge_of_three_faces_or_a_damaged_edge_makes_no_convex_pair`
   - `brep::tests::req_op_12_triangles_across_an_outside_part_edge_clip_within_their_error`
   - `brep::tests::req_op_12_a_concave_part_edge_never_clips` (pairs, band gate, one face, shared-corner condition)
   - `brep::tests::req_op_12_an_inside_corner_of_a_part_never_clips_and_its_outside_corners_do`. This test reads `surface.fallback`, a `MeshSurface` with no neighbour rule, so it checks the mesh-alone neighbours, not `exact_convex`.
6. **Inheritance:** `brep::tests::req_op_12_a_recheck_patch_keeps_the_convex_part_edges_it_came_from`
7. **Rise allowance:** `gap::tests::req_op_12_a_far_neighbour_at_a_concavely_curved_part_edge_hides_no_cut`
8. **Winding and hull:**
   - `tool_gap::req_op_12_tool_gap_of_an_exact_part_does_not_depend_on_its_triangles_winding`
   - `tool_gap::req_op_12_tool_gap_of_a_profile_that_is_not_convex_is_its_hull`
   - `simultaneous::tests::req_op_12_req_nfr_12_a_concave_tool_s_areas_say_its_hollow_was_counted_as_solid`
9. **Move check:**
   - `simultaneous::tests::req_op_12_a_move_the_check_proves_cuts_no_deeper_at_any_pose`
   - `simultaneous::tests::req_op_12_a_sample_the_coarse_growth_fails_is_proven_finer`
   - `simultaneous::tests::req_op_12_a_move_along_a_face_is_proven_by_stretches_with_few_queries`
   - `simultaneous::tests::req_op_12_the_move_check_finds_a_cut_deeper_than_its_layer`
   - `simultaneous::tests::req_op_12_req_nfr_12_a_cut_is_found_only_where_the_tool_point_is_that_deep_inside`
   - `simultaneous_walls::req_op_12_a_wall_thinner_than_the_layer_is_reported_as_a_thin_wall_not_a_gouge`

##### Where the shelved code and its comments disagree

Found while writing this specification. Each would need fixing in a rebuild:

1. **Non-convex profile.** The module doc of `gap.rs` and the doc of `SurfaceSource::tool_gap` still say a profile that is not convex is taken as the cylinder. The code takes the convex hull first (`convex_hull_profile`), and uses the cylinder only when the hull is not convex.
2. **Growth of the check's tools.** A comment in `simultaneous.rs` says "a tenth of the allowance, then each a quarter". `CHECK_GROWTH` is 0.5, so the growths are 0.5, 0.125, 0.03125 and 0.0078125 times the tolerance.
3. **Where a midpoint goes.** The doc of `refine.rs` `Work::split` says the midpoint is placed on the lowest-numbered face. The code projects it onto each face in turn, for up to `BOUNDARY_STEPS` = 50 rounds.
4. **The recheck trigger.** The trigger `g.lower >= a − 2·largest − GAP_ACCURACY` is justified by each clip threshold losing at most the error. With the rise allowance a part-edge threshold can drop by `above_n + rise`, up to about 4 × largest, so some failures the error could explain are never rechecked.
5. **The `GAP_ACCURACY` floor** of the part-edge threshold, `max(inside − above_n − rise, GAP_ACCURACY)`, is not covered by the doc's argument once `above_n + rise > inside − GAP_ACCURACY`.
6. **How a band is measured.** `Band`'s doc says "along the triangle's outward normal". `triangle_band` measures the signed closest-point distance from the face instead. The two differ to second order in curvature.
7. **The inside-corner test.** `req_op_12_an_inside_corner_of_a_part_never_clips_and_its_outside_corners_do` reads the mesh's own neighbours (`surface.fallback`, with no neighbour rule), not the ones `exact_convex` upgrades. Its name claims more than it tests.

Readings with no comment to confirm them: the clips of inherited and upgraded pairs are lowered by their `rise`; and the recheck returns its last round's answer, which may still fail, in place of the first answer (sound, since both are proven).

#### The lane's judgements, and their status

None of these is a proof. Each was the lane's call while building, told to the coordinator.

| Judgement | What it is | Status |
| --- | --- | --- |
| Crease | Within one exact face, a crease sharper than CREASE between neighbouring triangles is a part edge, as a boundary between faces is. On the public blisk the blade tip and side can be one face. | Built (`49d03a9f`); the angle is a judgement |
| Sampled edges | A face pair meets at an outside corner only where every shared edge is outside at every sampled place along it (a turn over 0.5 degrees each time, every sample told). Between samples it is assumed. | Built (`825f7052`); not proven between samples |
| Rise allowance | Across an outside part edge on a face curving one way, a far chord's gap is taken to be at most the rise at the corners. | Built (`9554c585`); reasoned, not proven |
| GAP_ACCURACY | 0.0001 mm, the search's own accuracy and the residual band (Q-G). | Accepted by the owner (Q-G) |
| RECHECK_BAND | 0.0001 mm, the band each refined triangle near a failing pose is refined to. | The lane's value, told to the coordinator; not changed without telling them |
| Winding | A STEP tessellation is rewound outwards from its exact faces before the gap is asked (found by SE-PERF). | Kept in the product |

#### The evidence

All measurements: release build, 4 threads, this container.

- **The 37-pose subset** (`docs/archive/0729-shelved-exact-measure/evidence/`). These are 37 of SE-PERF's 363 hard poses, in groups: layer readers 13, hair-short 10, in-between 10, cuts 4. Each is replayed alone.

  | Head | Pass of 37 | Time | Refined triangles |
  | --- | --- | --- | --- |
  | `825f7052` | 4 | 1,502.6 s | not counted |
  | `9554c585` | 3 (layer 2, 50; cut 288) | 1,580.4 s | not counted |
  | `143db5f7`, control | 3 | 1,596.4 s | 23,215 |
  | E1, the same-face upgrade | 3 | 1,583.3 s | 23,814 |
  | E2, a band a tenth of RECHECK_BAND next to clipping triangles | 5 (adds hair 4, cut 253) | 2,336.8 s | 38,030 |
  | E3, ten times finer search accuracy | estimate only: at most 13 to 16 | not run | not run |

  E2 also found, on mid pose 41, a witness at −0.0124 mm where the control found −0.0100 mm. Whether that is a real excess or a mesh effect was not settled. 21 of the 37 cannot pass under any of the three: their found value is below −0.01 mm.
- **The 363 replays** (`docs/archive/0729-se2-handover/se-perf/new-rule-gouge-replay*.txt`, SE-PERF, 801 s). The independent checker with its edge rule for tessellated exact parts (`b16f0f67`) reads 345 within the tolerance, 9 at it and 9 undecided, and none as a cut. The checker can only confirm a pass at a curved part's real edge (`21f6df6a`).
- **The fuzz** (`docs/archive/0729-se2-handover/se-perf/exact-edge-fuzz-test.diff`, SE-PERF). 1,400 poses near the exact edges, 700 with the fillet in 4 steps (1,505 s) and 700 in 16 steps (2,170 s). There was no break either way.
- **Pose 288** (`docs/archive/0729-se2-handover/se-perf/pose-288/`). It at first looked like a hidden cut. SE-PERF adjudicated it as not a cut: the checker's reading is a mesh artefact (`a3415505`).
- **Timings of the whole `step_ball` case:** `main` 257 s, tier B 518 s to 535 s, the redesign 3,150 s to 3,375 s (`8ad1fff8` and later).
- **Withdrawn claims.** Each was withdrawn when the evidence did not hold it up:
  - that pose 288 hid a cut (it did not);
  - that 4feea559's wider recheck was sound in every case (the side branch's note marks it suspect, `47018966`);
  - that a found value below the tolerance is a gouge ("cutting about 0.013 mm"): replaced by the confirmed-cut rule.

#### Why it was shelved

- It cost 6.5 times tier B on `step_ball` (3,375 s against 518 s).
- It removed no measured overcut. Tier B already leaves none beyond one cell on the STEP blisk.
- It left about as many areas out as tier B (170 against 163), mostly turning reports the checker reads as within the tolerance into passes on a few poses.
- The default's real overcuts (0.9 mm) come from moves the default never checks, not from the measure.

#### What would have to be true to revive it

- A use where tier B's false reports on exact parts cost the user real material or time, measured, not estimated.
- A way to pass the classes that can never pass now:
  - *The 21 poses with a found value below −0.01 mm.* These need a measure that is not the depth below one face at a part edge, or an exact-face query (OI-2306).
  - *Hair-short:* the deciding triangle is planar with band 0. The clips come from the neighbouring face at about 90 degrees, with depth 0.00993 to 0.00998 mm: the tolerance less that face's `above` of 1.8 to 7.2e-5 mm, amplified about ten times by the geometry, plus GAP_ACCURACY.
  - *Layer readers:* same-face facets that are genuinely concave (rises of 0.0009 to 0.007 mm on face 18 of the blisk). E1 changed nothing there.
- A time within the owner's budget (Q6: 2 to 3 times today's).

#### References

- **Branches:**
  - `claude/lane-simul-edge-se2-exact-measure-shelved` at `23c5cc2c4bd391aeb3ce0df8a4985db4ee611412` (pushed 29 Nov 2026), the shelved head;
  - `claude/lane-simul-edge-se2-exact-edges-wip` at `470189664854f1b3a7563508813d91771979579e`, the side branch for SE-PERF;
  - `claude/lane-simul-edge-se2-proven-check`, the lane's work branch, which goes on with tier B from `aa458842`.
- **Tags:** annotated, made on 29 Nov 2026:
  - `shelved/se2-exact-measure-2026-11-29` (at `23c5cc2c`);
  - `shelved/se2-exact-measure-experiments-2026-11-28` (at `143db5f7`);
  - `shelved/se2-exact-edges-wip-2026-11-28` (at `47018966`).

  The lane's session could not push tags (its proxy refused them on 30 Nov 2026). The owner chose to leave them unpushed for now (30 Nov 2026, relayed), so they are kept in the lane's clone and the branches that hold their commits are kept (OI-2309).
- **Archive:** `docs/archive/0729-shelved-exact-measure/`, which holds:
  - the 39 patches from `ebcbac3f` to `143db5f7`;
  - the diff from tier B (`23fab1bd`) to the shelved head;
  - the subset replays and traces.
- **The shelved commits**, oldest first:

  | Commit | What it did |
  | --- | --- |
  | `92da36fad328c227d37137ca7380dd971b33a9d6` | A STEP triangle's error taken one way |
  | `48c08da8907789db2447a0b4e99c8e621d1c9c24` | The gap takes a triangle's error only the way its face lies |
  | `4f7d4dd07b4eba649647efc4de97d733b4f3f434` | The error in the clip thresholds, a tighter clipped bound, and a recheck on finer triangles |
  | `c69809750d9e1f63fc0102f19378cc9e386770d3` | The temporary old/new switch and sample dump (removed) |
  | `43d0bbdaf999102112c825e05dbe710dec693d3e` | Winding each triangle outwards (kept) |
  | `5ff04d6ac66a17717043cea82586aa17e78c1f2a` | A concave tool checked as its convex hull, and the owner's wording (kept) |
  | `30befaccf86bfae2b3d53bf88467f8cdaf80cd3b` | Recheck only failures the error could explain, and counters |
  | `a06f4b6364ebd490db92ab47c7a7e9e1319fe5ce` | The recheck refines only the triangles that decide a failed pose |
  | `1853b7db7d77f9d59b53c61949959b13f40eb15e` | Recheck only the triangles left short and their clipping neighbours |
  | `8ad1fff811d2ad1a1818df2c66863d70b0496ee1` | The recheck refines by quarters, round by round |
  | `49d03a9f7834aa106cf6f070a390e30c4b0ec10f` | A sharp crease within one exact face is a part edge |
  | `2cba3f00886feeeddaf0250561b2dffb137b844e` | A temporary trace of the triangle and clips behind a failing answer, and a part-edge test |
  | `4feea5591b00252ff2f17adcbd10fabe5b0dfd8e` | The recheck also refines the wide neighbours that set a short triangle's threshold, and a pose replay |
  | `a2bcb638c62e0d99e87dbea190b6ec8ce31917e2` | A recheck's refined patch keeps its source's convex part edges (option A inheritance) |
  | `825f7052516ce885b9de61a053d85a3adab7bbe8` | Triangles across an outside part edge clip within their error (exact-edge convexity) |
  | `9554c5850a44e6215a5d6c2a98f6de43da63bdee` | An upgraded part-edge clip allows for its rise, and meets at the edge |
  | `143db5f7c0998956132e70bc90bb94ccd46abefe` | Experiments E1 and E2 behind temporary switches (measured, not built) |

## Consequences

- **Code** (after the answers): `crates/openchuck-path/src/surface.rs`, `brep.rs`, `composite.rs` (the query, SE-1); `simultaneous.rs` and `simultaneous/hidden.rs` (SE-2, SE-3); `assemble.rs` (the unreached reason, SE-2); `crates/openchuck-app` where the warning and the unreached reason are shown and named; the trait's implementations in tests and examples.
- **Library API:** breaking (Q2, Q4): the workspace minor bump and changelog entries under decision 0048; the version is the coordinator's to assign.
- **Documents:** the user guide's simultaneous finishing pages (`user-docs/src/examples/simultaneous-finishing.md`, `concepts/finishing-strategies.md`), `reference/messages.md` and `start/limitations.md` (the blisk's limit and workaround); the verification plan's OP-12 row if the new property test is named there. `docs/requirements.md` and `docs/architecture.md` do not change: OP-12 already asks for no cut beyond the tolerance, and architecture section 4's surface abstraction is where Q2 A puts the query.
- **Accepted records amended** (if answered as recommended): 0363 item 2 (the narrow seed) and 0133 (the move test).
- **NFR-12.** Nothing here says a program is safe. The check is a proof against the surface the program was made from, within the tolerance, not a promise about the machine, the stock or the holder; the warnings say what is left and to check it in the simulation. Generated G-code remains the user's to verify before running it on a machine.

## Open items

Added (numbered at release, 1 Dec 2026):

- **OI-2304:** the owner's answers to Q1 to Q7 of this record and its acceptance: closed 25 Nov 2026 (all A, with three additions; accepted).
- **OI-2305:** simultaneous finishing never cuts into a sharp edge: the build of this record in pull requests SE-1 to SE-4 (#914, #710). It takes up PATH-QUALITY-1's OI-9992 and OI-9996 (on that unmerged branch); the coordinator reconciles the three at merge.
  - **State on 6 Dec 2026: open, its exit not met.** SE-1, SE-2 and plan step 2 are on `main` (#1057, library 0.86.0, 3 Dec 2026), and #914 closed with them, as Q7 A planned. SE-3 (the continuous seed) and SE-4 (the verification sweep) are not started, so #710 stays open and items 3 to 5 of *Verification plan (for the build)* have not run. PATH-QUALITY-1 merged as [decision 0695](0695-finishing-edges-points-and-ramps.md): its OI-9992 and OI-9996 are OI-2231 and OI-2235, and both stay open on the same grounds (OI-2231 waits for the seed of OI-2235; OI-2235's clearance half is the Thorough gouge check, its seed half is SE-3). Decision 0747 (on the branch of pull request #1172, not yet merged) makes the check, proven by separation, the default for new operations; it does not build the seed. The register no longer says OI-2305 waits for OI-2304, which closed on 25 Nov 2026.
  - **State on 13 Dec 2026: open, for the owner.** SE-3 merged (#1095), and SE-4's sweep has run (*Verification (SE-4)*): items 4 and 5 of the verification plan pass, except the 0.025 mm window, which was not run. #710 stays open with the owner's check pack; the item closes when the owner accepts the sweep.
- **OI-2306:** a STEP part's tool gap against its exact faces rather than its tessellation (Q2 B), deferred if Q2 is answered A. **Updated 26 Nov 2026:** in part taken up by SE-2 under the owner's answer to OI-2307 (poses near the limit on a face whose measured error is over half the tolerance are re-checked against the exact faces); a full exact-face query stays deferred.
- **OI-2307** (found in SE-1, 25 Nov 2026): the stated accuracy of a STEP part's tessellation. Q2 A takes it off the tolerance, but the only figure the source had was the import's linear deflection, 0.01 mm by default, the same as the default tolerance, and not a bound on the deviation (decision 0003). **Answered and closed 26 Nov 2026** (the owner, relayed): **A with B on the half tolerance**. Each face's tessellation error is measured once, when the source is built: exact on analytic faces (plane, cylinder, cone, sphere, torus: closed-form bounds of the chord error), measured with a safety factor on freeform (B-spline) faces. Where a face's measured error is more than half the tolerance, poses whose gap is within that error of the limit are re-checked against the exact faces. SE-2 plans it as follows, as the owner asked:
  - *The proof per face kind:* analytic faces proven (closed-form bounds); freeform faces measured, not proven, except the poses B re-checks, which are proven against the exact faces; trims are the B-rep's polylines, as everywhere in the program.
  - *Independence kept:* the mesh poses are judged on the tessellation, which the independent checker evaluates by its own code. B's re-check uses the product's own exact-face evaluators (`brep.rs`: closed forms and de Boor subdivision), while the checker keeps its own rational Bézier hulls (decision 0255); the two share no crate, only the mathematics of the B-spline hull property. New tests compare the two on the public STEP blisk.
  - *Determinism of the trigger:* the trigger is a pure function of the face's measured error, the tolerance and the pose's interval; faces are measured in face order, ties are broken in index order, and pieces have fixed budgets with no time limits, so the same answer comes at any thread count (GC-07, NFR-06). A STEP case joins the thread tests.
  - *Not yet answered:* three recommendations sent with the answers on 25 Nov 2026 (a proven freeform bound by convex-hull subdivision at load; refining a face's triangles at load until its bound is at most a quarter of the tolerance, since at the defaults the blades' error is about half the tolerance and B would run on nearly every blade move; and shipping SE-2 only with the refinement or B). They wait for the owner.

- **OI-2308** (29 Nov 2026): the owner's acceptance of this record as amended on 29 Nov 2026. Closed on 29 Nov 2026: accepted by the project owner, relayed by the coordinator.
- **OI-2309** (29 Nov 2026): the annotated tags that keep the shelved measure, which the lane's session could not push. Open.
- **OI-2298** (29 Nov 2026): whether the product's Exact STEP surface contact meets the rim-on-edge ties found in the O2 trace (a flat end's exact drop that finds nothing, or the far side of the part, where its rim lies exactly on an edge), outside the Thorough gouge check, where the drop then falls back to the import tessellation. Open.
- **OI-2310** (29 Nov 2026): the owner's approval of the plan that follows the review of the Thorough gouge check (Q-PLAN). The plan and its evidence are in [`docs/archive/0729-review-lanes/`](../archive/0729-review-lanes/README.md). It raises Q-MEASURE, Q-PLACE, Q-1014-C and Q-1014-TARGET, and holds Q-1010 and Q-THOROUGH-FLAT until its step 2. **Accepted by the owner on 29 Nov 2026 (relayed by the coordinator), option A:** steps 1 to 4 as written; step 5 comes back to the owner after the measure answer. O2 is built for the check-on case, with the always-on switch kept separate until Q-PLACE is answered. Closed.
  - **Q-PLACE, answered C by the owner on 29 Nov 2026 (relayed).** O2 (a flat end or bull nose on a STEP part placed on the surface the check measures) is built for the check-on case, with the switch to "always" kept separate. The owner decides "always" after seeing the idle whole-job times of the six cases with O2 in both modes. "Always" is not on by default before then.
  - **"Always", answered A by the owner on 29 Nov 2026 (relayed by the coordinator):** with the check off, tools are placed as before step 2 (only O3's reading of a cut in applies); the refined placement is used only with the check on, and `simultaneous::PLACE_ON_CHECKED_SURFACE_ALWAYS` stays `false`. Measured with the check off, idle, 4 threads, on a local build with the constant set: `step_flat` 172.9 s against 141.5 s, with its program changed (94,523 lines against 99,628); `step_ball` 194.6 s against 171.6 s, with its program identical (the refined tessellation is built for the reach check although the ball drops onto the exact faces). *Limits (the options not taken):* B, "always" for a flat end or bull nose only; C, "always" for every tool on a STEP part.

- **OI-2313** (the review of 1 Dec 2026, finding M2): selection sets with refined placement. Pull request #1057 keeps the import's placement for an operation with any selection set; the fuller fix (the sets built from the exact faces) is issue #1116. Closed 8 Dec 2026 by the follow-up of that date (below; proposed, for the owner's review).
- **OI-2314** (finding M6): the shank is not swept; the proof is of the cutting part, and a wider shank is checked at the tested points. Whether to sweep it is the owner's choice, issue #1117. Open.
- **OI-2315** (finding M7): a cancel while the refined tessellation is built is seen only when it is finished. Latency only. Open.
- **OI-2316** (the side-margin finding, the owner's answer Q-SIDEMARGIN (i)): a tool within 1e-7 mm of an open mesh edge is read as clear by convention. Open, to revisit if open STL parts matter.
- **OI-2326** (the review of 2 Dec 2026, the thin-wall finding): the thin-wall retry leaves out a triangle by its thinnest sample, so a move that also gouges its thick part can be named a thin wall. The move is left out either way. The project owner accepts this as a known limit for now (Q-1057-ROUND2 B, relayed). Open.
- **OI-2327** (the edge-depth finding): a gouge's depth is confirmed along the normal `project` gives, which at a mesh edge can be the mean of two faces'. Only the warning's wording depends on it. Open.
- **OI-2328** (the refinement-caps finding): placement on a refinement stopped at its caps with a triangle above its target says nothing. The proof checks each triangle's own error. Open.

- **OI-2347** (the verification sweep, 13 Dec 2026): the Thorough gouge check's cost on the public blisk's STEP form, 14.4 times with the flat end and 3.6 with the ball, above Q6's budget and the guide's figures (*Verification (SE-4)*, item 7). Open, for the owner.

To update in the first build pull request after PATH-QUALITY-1 merges: OI-318 and OI-337 (the owner's choice and this record). #1057 did not update them; both rows were brought up to date on 6 Dec 2026 (OI-337's item 1 is SE-3, not started; OI-318's question is not answered).

## Verification (phase 1)

- **What was checked, and how:** the code that causes #914 was read at `main` `aadf3cc8` (0.63.0): `crates/openchuck-path/src/simultaneous.rs` (`seed_tip`, `node`, `deviation`, `straight_pose`, `refine_from`, `axis_plan_from`), `surface.rs` (the `SurfaceSource` trait and its fourteen implementations in the repository: `MeshSurface`, `BrepSurface`, `CompositeSurface` and test and example wrappers), `brep.rs` (`drop_tool`, `drop_accuracy`), `assemble.rs` (`UnreachedReason`, not marked non-exhaustive), and decision 0255 with `openchuck_testkit::contact` and `gouge`. Which goldens use simultaneous finishing was found by searching the tests and `testdata/golden/` (only the lobed reference job's two programs).
- **Measurements:** none new. The figures of *What happens today* are lane PATH-QUALITY's, on `main` `d1674b7`, from its archive (linked above). The generation-time budget of Q6 is an estimate; the baseline on the lobed job and the crankshaft example is taken in SE-1, before any code changes.
- **Terms (the owner's addition 3):** the names under *Terms* were checked against TOOL-LOAD-1 (branch `docs/decision-TOOL-LOAD-1-managing-tool-load` at `0792f7fb`: *cut section*, *engaged length*, *width of cut*, *Limit tool load*), PATH-QUALITY-1's PQ-2 (branch `claude/lane-path-quality-pq2-ramps` at `8db9f4cd`: *depth per traverse*), and `main`, where "clearance" is already the linking distance; none is reused with another meaning.
- **Not verified:** that the continuous seed gives the finish on the blade tips in simulation (SE-3 shows it); the cost of the proven check (SE-1 and SE-2 measure it); no owner project was used.
- **The figures** are schematics drawn from the code and the measured case.

## Verification (SE-1)

Pull request SE-1 (lane SIMUL-EDGE, branch `claude/lane-simul-edge-se1-tool-gap`, on this record's branch, which is `main` `aadf3cc8` plus the record): the tool gap query of Q2, with no change to any toolpath. Raw evidence: [docs/archive/0729-se1](../archive/0729-se1/README.md).

- **What was built.** `SurfaceSource::tool_gap(profile, line, query) -> Option<ToolGap>` and `SurfaceSource::tool_gap_accuracy()` (`crates/openchuck-path/src/surface.rs`), the search in `crates/openchuck-path/src/gap.rs`, and the answers of `MeshSurface` (through its bounding-volume hierarchy), `BrepSurface` (on its tessellation, its accuracy the import's linear deflection) and `CompositeSurface` (the part and its held regions and tabs, whose inscribed meshes add their chord error to the accuracy). `GapQuery` carries the sweep, the limit and an optional `accept_above` depth at which the search may stop once the gap is proven above it, which is what SE-2's check asks. The answer is an interval: `lower` is proven by three bounds on every piece of a triangle (the plane square to the tool's normal at the piece's centre, the centre's distance less the piece's reach, and the gap to the triangle's own plane), `upper` is a distance found at a surface point. Library version: the workspace's minor bump, 0.86.0, assigned by the coordinator at release (1 Dec 2026) for SE-1, SE-2 and plan step 2 together; `crates/openchuck-path/CHANGELOG.md` says what broke and how a host adapts. Both new trait methods have default implementations, so other implementations compile unchanged.
- **Tests** (`crates/openchuck-path/tests/tool_gap.rs`, a module of the crate's integration binary; 14 tests, 1.9 s in all in a debug build): closed forms for a ball above and into a plane, a tilted flat end (its corner's wedge), a ball over a sharp edge, a ball swept over the edge (deeper than at either end), a bull nose on a slope, a profile that is not convex (its cylinder); `None` beyond the limit and for input that is not finite (NFR-07); the early stop deeper than the limit; `accept_above`; the trait's default against `MeshSurface` (equal); a composite with a tab; a STEP part's stated accuracy; the same answer, bit for bit, on four threads (GC-07, NFR-06); and a property test against the independent bounded checker `openchuck_testkit::contact` (decision 0255) for ball, flat and bull ends at random leans on random sharp-edged meshes, one pose and swept (the swept lower bound never above the checker's value at 17 poses along the move). The property test passed at its default 48 cases and at 2,000 cases in a release build (43 s; not in the default run).
- **Time baseline before any change (Q6).** `main` `aadf3cc8`, release, uninstrumented, `--threads 4`, simultaneous finishing at its defaults:

  | Part (public) | Tool | Time | Moves | Budget (Q6 A) |
  | --- | --- | ---: | ---: | ---: |
  | Lobed reference job | 3 mm ball | 1.6 to 1.8 s | 1,805 | 2 times |
  | Crankshaft, `testdata/stl/crankshaft.stl` | 3.175 mm ball | 1.7 s | 20,493 | 2 times |
  | Blisk, STL | 3 mm flat end | 7.7 to 7.8 s | 98,631 | 3 times |
  | Blisk, STL | 3 mm ball | 40.7 s | 129,849 | 3 times |
  | Blisk, STEP | 3 mm flat end | 140.0 s | 79,813 | 3 times |
  | Blisk, STEP | 3 mm ball | 168.0 s | 93,748 | 3 times |

  PATH-QUALITY-1's times on the same parts (83 to 369 s) were taken on a container shared by three investigations; these were taken one at a time.
- **The query's own cost** (on the public blisk mesh, 6,386 triangles; 10,000 poses resting on the part): one pose 159 to 300 µs with a ball and 227 to 520 µs with a flat end (with and without `accept_above(-0.006)`); swept 0.5 mm, 1.6 to 4.0 ms. Most of it is the refinement near the contact, where a resting tool's gap is zero and the bounds along the facets' edges converge slowly. SE-2 will test several poses per move, so on the STL blisk with the flat end (98,631 moves, 7.8 s today) a first estimate is 4 to 5 times today's time, over Q6's budget. As the owner's addition 2 asks, SE-2 profiles and optimises first; candidates already seen are a bound that follows the deepest point inside each piece (a conditional-gradient step) instead of splitting it, an exact sphere-to-triangle gap for a ball, and reusing the gaps of a move's shared poses.
- **Found, for the owner before SE-2: OI-2307.** A STEP part's accuracy is taken as the import's linear deflection, 0.01 mm by default, equal to the default tolerance, and not a proven bound (decision 0003). Options for SE-2: (a) measure each face's tessellation against its exact surface when the source is built and state that (sampled, so not a proof), (b) where a STEP pose's gap lies within the deflection of the limit, refine it against the exact faces (part of Q2 B, OI-2306), (c) a finer tessellation for toolpaths (OI-834). The recommendation will come with SE-2's plan.
- **Checks:** `cargo fmt`, `cargo clippy --workspace --all-targets` clean; the whole `openchuck-path` suite passes (1,020 tests, `cargo test`; `cargo-nextest` could not be fetched in this container, so CI's nextest run is the first with it); line coverage of `gap.rs` on its own tests 95.4% (`cargo llvm-cov`, then cleaned), the lines left being defensive branches for input the profile check already refuses (a concave arc in a convex profile, a degenerate piece normal, an axis along X); `cargo xtask deps`, `licences`, `records` and `trace`.
- **Not verified:** the query is not called by any strategy yet, so no program changes and none was regenerated or simulated; the STEP accuracy is the stated deflection, not measured (OI-2307).

## Verification (SE-2: the Thorough gouge check)

Work branch `claude/lane-simul-edge-se2-proven-check`, local at the time of writing; the commits named are on it. Release builds, 4 threads, in this lane's container, 29 Nov 2026. Nothing here verifies generated G-code for a machine (NFR-12).

- **What was built.** Simultaneous finishing's Advanced setting **Thorough gouge check** (`thorough_check`, a flag, off by default), directly under **Exact STEP surface contact**, each tooltip naming the other. Behind it is the earlier rule, tier B (lane SE-PERF's `23fab1bd`), with the concave tool's convex hull, the outward winding, the lazy STEP gap data and the confirmed-cut wording. Project schema 30 stores it only when set. `--thorough-gouge-check` on `regenerate` and `simulate` turns it on for one run without saving it. Lane SE-PERF's #1009 fix is merged in (`7b935152`); at release it comes from `main` instead (the coordinator's order of 29 Nov 2026).
- **Off is the default and machines as before.** Six cases were compared, off against `main`: `lobed`, `crank_stl`, `blisk_flat`, `blisk_ball`, `step_flat` and `step_ball`. Before #1009 was merged, the G-code was byte-identical apart from the version header, and each case took the same time or less (`step_ball` 138.4 s against 162.6 s). The evidence is in `docs/archive/0729-se2-handover/off-vs-main.txt`. The tests `req_op_12_req_gc_07_with_the_check_off_no_move_is_proven_and_nothing_is_reported` and `req_op_12_the_thorough_gouge_check_is_a_setting_off_by_default` hold this. With #1009 merged, off changes only where #1009 changes it.
- **On, every kept move is proven or listed:** `req_op_12_with_the_check_on_every_move_is_proven_or_listed`, the thin-tube case. The tier B tests come back (simultaneous walls with the check on, the tool-gap suite less two tier C tests).
- **A move split, with the check on** (`6b7c7100`): `req_op_12_with_the_check_on_a_move_that_cuts_in_is_split_and_kept_where_its_halves_hold`, a 3 mm flat end over a fin 0.3 mm wide and 0.6 mm tall, 13 s. It was written after the code (tier B's): local coverage found no test reaching the branch, and a temporary trace, not kept, confirmed this case reaches it.
- **Coverage, local, lower bounds:** the 241 `openchuck-path` tests that exercise the changed files, at `1276bb5e`. Lines: `simultaneous.rs` 93.1%, `gap.rs` 93.0%, `refine.rs` 95.3%, `brep.rs` 93.0%. The changed lines left uncovered are:
  - the cancel checks inside the move check and the thin-wall query, reached only when a cancel lands there;
  - the refusal for a tool with no convex cover (NFR-07);
  - the refusal on a visible surface with the check off, as on `main`;
  - tier B's defensive fallbacks.
- **Cancel** (the coordinator's agreement of 29 Nov 2026, item a; `72060c8e`). The move check, the thin-wall query and `refine_from` look at the token before each gap they ask. Test-first: `req_op_12_req_nfr_07_a_cancel_stops_the_thorough_check_within_one_gap_query` cancels half way through a run's queries. Before the change, 1,424 queries were asked after the cancel; after it, at most one per thread. No output changes.
- **Clippy clean with no output change** (`6325b95e`): HashMap became BTreeMap, used only for lookups, and indexing became `get`. With the check on, `lobed`, `crank_stl`, `blisk_ball` and `step_ball` give byte-identical G-code at `1276bb5e` and at `72060c8e`, apart from the header.
- **Checks at `1276bb5e`:** `cargo fmt --all --check`, `cargo clippy --workspace --all-targets` (no findings), and `cargo xtask deps`, `licences`, `records` and `trace` (106 of 106 P1 requirements have tests) pass. The tests of `openchuck-path`, `openchuck-project`, `openchuck-app` and `openchuck-cli` gave 2,461 passed and 2 skipped at `22ffad14`. `openchuck-path` alone gave 1,169 passed and 1 skipped at `6325b95e`.
- **Time with the check on** (the record's *What each setting guarantees* table has the off times):

  | Case (tool) | Off | On | Machine |
  | --- | --- | --- | --- |
  | `lobed` (ball) | 1.5 s | 2.6 s | other work running |
  | `crank_stl` (ball) | 1.6 s | 6.4 s | other work running |
  | `blisk_ball`, STL (ball) | 33.1 s | 74.3 s | other work running |
  | `step_ball`, STEP (ball) | 138.4 s | 326.2 s | other work running |
  | `blisk_flat`, STL (flat) | 6.3 s | 1,452 s; SE-PERF, idle machine: 865.5 s | other work running |
  | `step_flat`, STEP (flat) | 119.5 s | **more than 7,000 s, no program**, at `22ffad14` | idle |

  The guide's time figure waits for runs on an idle machine at the final head (the coordinator's order). The flat end on a STEP part's hidden surfaces is the owner's question (Q-THOROUGH-FLAT, with the coordinator). Until it is answered, the guide's two cells for flat-bottomed tools on STEP hidden surfaces read "to be decided", **and must not ship as they are.**
- **The work a limit would bound** (gap queries, with the check on, an instrumented copy of `72060c8e`; the numbers for the owner's choice of item c):

  | Case | Visible passes: count, median, max | Hidden passes: count, median, max | Per move: median, p90, max |
  | --- | --- | --- | --- |
  | `lobed` | 1, 4,522 | none | 1, 6, 13 |
  | `crank_stl` | 9, 10,995, 11,967 | 97, 83, 89 | 6, 18, 77 |
  | `blisk_ball` | 1, 248,024 | 283, 302, 3,441 | 4, 130, 3,584 |
  | `step_ball` | 9, 12,824, 81,887 | 277, 491, 2,091 | 1, 134, 9,524 |
  | `blisk_flat` | 1, 707,990 | 665, 1,037, 30,305 | 5, 649, 26,075 |
  | `step_flat` | 8 so far: median 84,287, max 820,580 (1,592,332 in all) | none reached | 62, 1,714, 35,791 (2,780 moves) |

  The `step_flat` run was stopped by the session's two-hour limit about 62 minutes into the case, before any hidden pass. Its time goes on the drive's visible passes: they ask twice as many queries as all of `blisk_flat`'s, and each query on the STEP part costs more than one on a mesh. That corrects an earlier message of this lane to the coordinator, which put the time on the hidden passes. A pass of the drive can be a whole spiral, so a budget per pass would have to sit far above what any one move needs. A budget per move fits the numbers better: the worst move on a part that finished asked 26,075 queries (`blisk_flat`), and `step_flat`'s worst so far asked 35,791.
- **Not verified:**
  - the guide's times on an idle machine at the final head;
  - `step_flat` to its end;
  - the bull nose, tapered ball, V-bit, chamfer and custom profiles (the guide says "not measured");
  - Simulate with the check on at this head (lane SE-PERF measured it at `23fab1bd`: the worst overcut was 0.051 mm on the STEP ball blisk and 0.0522 mm on the STL flat blisk);
  - coverage of `openchuck-project`, `openchuck-app` and `openchuck-cli` (to run before the push).
- **Review of the check (29 Nov 2026).** Three independent read-only sessions reviewed the check at `6b7c7100`, at the owner's request: a review, a brainstorm, and single-point contact. With lane SE-PERF's #1014 profile, they found two faults that make the proof fail moves it cannot cure. Neither fault is in the proof:
  - On a STEP part, a flat end is placed on the import tessellation but checked against the refined one.
  - With a flat end, the fitter reads the cut at the wrong point.

  The proof does work that cannot change its answer. A cheaper proof is possible in either measure. The options and the proposed plan, with all the evidence, are in [`docs/archive/0729-review-lanes/`](../archive/0729-review-lanes/README.md). The owner approved it on 29 Nov 2026, option A, steps 1 to 4 (relayed; OI-2310). The guide's two "to be decided" cells wait for its step 2.
- **Plan step 1, built on the work branch:**
  - **`7cf4bcbb`, O1, keeps every result:**
    - The move check asks the finest growth first, then the level's own (review lane A, finding 6).
    - A gap query with a piece budget stops once its value is below the acceptance (finding 2). Test first: `req_op_12_a_budgeted_query_stops_once_its_answer_cannot_be_a_pass` fails under the old rule and passes under the new one, and the old rule took 8 times as long on that query.
    - The seed's shank check reuses the node's drop (OI-2286).
  - **`351ebfb8`, OI-2286 continued:**
    - `node_or_lost` gives the node and, where the node is lost, the shank break, both from one drop.
    - A test pose's deviation and its shank check read one drop.
    - Test first: `req_op_20_a_seed_s_shank_check_does_not_drop_the_cutting_part_again`. The drops repeated at once on the same line were 631 of 10,587 before, 214 after `7cf4bcbb`, and 0 now (9,842 drops).
  - **Not built:** lane A's finding 7, the duplicate stretch query. The child range is recomputed, so the query is not bit-identical, and skipping it could change a verdict at rounding level. It was 2 to 3% of queries.
  - **Byte-identity:** G-code identical apart from the header to `1276bb5e`, at `7cf4bcbb` and again at `351ebfb8`. That holds on all six cases with the check off, and on `lobed`, `crank_stl`, `blisk_ball`, `step_ball` and `blisk_flat` with it on. `step_flat` with the check on does not finish, so it is not compared.
  - **`be1401ca`, issue #1017, NOT byte-identical.**
    - The change: the shank checks compare the cutting part's drop and the body's on one surface, the triangles (the new `SurfaceSource::drop_tool_tessellated`).
    - Test first: `req_op_20_the_shank_check_compares_drops_on_one_surface`. Generation was refused for want of any cut before the fix; after it there is no shank break.
    - On the public case (testdata `blisk.step`, a 3 mm ball with a 3.175 mm shank, exact contact on), the path broke at 1,781 places for shank clearance, with 98 hidden areas unreached, in 93,318 lines. After the fix there is no shank-clearance warning, 15 hidden areas are unreached, and there are 95,278 lines.
    - The six cases are unchanged: their tools' shank is the cutter's diameter.
- **Plan step 2, measured before building (O2 placement, Q-PLACE C):** `step_flat`, check on, the first 3,000 checked moves, 4 threads, idle, in a scratch build:

  | Placement | Moves failing | Queries | Wall time | Mean drop |
  | --- | --- | --- | --- | --- |
  | Import tessellation (today) | 1,042 (34.7%) | 65,980 | 201 s | 6.6 µs |
  | (i) Exact outline drop | 24 (0.8%) | 43,600 | 134 s | 137 µs |
  | (ii) Refined tessellation | 28 (0.9%) | 47,502 | 64 s | — (includes building the mesh) |

  Placement against the exact drop, sampled every 25th drop (negative means deeper):
  - today's placement: median −0.0018 mm, p10 −0.0113 mm, worst −0.179 mm;
  - (ii): median −0.0002 mm, p10 −0.0021 mm, with tails at −0.0164 mm and +18.6 mm, traced below.

  The owner answered C on 29 Nov 2026 (relayed): investigate first. The trace was run the same day: the same case and build, with each sample more than 0.0035 mm from the exact drop logged with its line, both placements, the face and each contact's distance to the exact faces. The mesh was built before any drop was timed.

  | Placement | Moves failing | Gap queries | Mean drop | Check time, 3,000 moves | Whole run to the 3,000th move |
  | --- | --- | --- | --- | --- | --- |
  | (i) Exact outline drop | 26 | 42,767 | 137.9 µs | 8.9 s | 132.9 s |
  | (ii) Refined tessellation | 24 | 44,859 | 15.9 µs | 8.0 s | 64.6 s, building the mesh included |

  The difference in whole-run time before the check is measured but was not traced. (ii) against the exact drop, along the drop line, 1,581 samples: median −0.00023 mm, p10 −0.0023 mm, p90 +0.00025 mm, worst −0.0193 mm and +18.57 mm.
  - **The deep samples (−0.0164 mm, −0.0193 mm in this run)** are on drop lines that meet the face at a grazing angle. Every refined contact of the 148 logged samples lies within 0.0027 mm of the exact faces, inside the refinement bound of 0.003125 mm. For example, −0.01687 mm along the line on face 23 with the contact 0.00213 mm off the face is a line about 83° from the face's normal. The depth of the exact surface inside the tool at these poses was not measured with the checker; step 2's tests measure it.
  - **The +18.57 mm sample is a tangency tie.** At tip X 79.49, axis (0, 0.866, −0.5), the rim of the 3 mm flat end lies exactly on the edge circle of a shoulder (face 15, X 77.99). The refined mesh rests the tool on that edge (offset 9.00, its contact on the faces); the exact drop passes it and finds the far side of the part (offset −9.57). At the exact pose the mesh's contact point is 1.5000 mm from the tool's axis, the tool's radius, so it is on the tool's side, not inside it. The +0.111 mm sample (axis (0, −0.866, −0.5)) is the same edge, at 1.50001 mm. Neither placement puts the tool into the part by more than rounding.
  - **The exact drop at these ties** often finds nothing: 12 times in the exact run and 9 in the refined run, at offsets near 9.0 and 20.0, the shoulders' radii. Under (i) those drops fall back to the import tessellation. Whether the product's Exact STEP surface contact meets the same ties outside the check is OI-2298.

  **The owner answered A on 29 Nov 2026 (relayed by the coordinator):** with the Thorough gouge check on, a flat end or bull nose on a STEP part is placed on the refined tessellation, (ii). Its placement is as accurate as the refinement bound (about 0.003 mm), not exact. The switch to "always" stays separate (Q-PLACE C). Step 2 builds it, with the two tie poses and the grazing pose as regression cases against `Geometry::of_faces` and `Geometry::clearance`, and archives the raw logs. E2 (the fitter reading the cut at the face it rests on) was measured by lane SE-PERF on `blisk_flat` with the check off, against #1010:
  - **Q-THOROUGH-FLAT, answered B by the owner on 29 Nov 2026 (relayed):** the check's cost is said in measured words, from step 2's whole-job times (idle, 4 threads), in the tooltip, the command line's help, the guide and the release note: on test parts, 1.6 to 1.8 times with a ball end (`step_ball` 1.6, `blisk_ball` 1.8) and 2.5 to 19 times with a flat end (`step_flat` 2.5, with 123 areas listed and 10 unreached; `blisk_flat` 18.9); no bull nose was measured. The proposed note for a flat-bottomed tool is not built, and nothing else is shown on screen. *Limits (the options not taken):* A, keep "much longer" as it was; C, a note under the row for a flat end or bull nose with the measured factor; D, a message only when a run takes longer than a set time.
  - **Q-O2-SCOPE, answered A by the owner on 29 Nov 2026 (relayed):** as built, with the check on, every tool that Exact STEP surface contact does not place on the exact faces rests on the refined tessellation, a ball with exact contact off included, so that the shank check compares drops on one surface (#1017). *Limits (the options not taken):* B, the refined placement for a flat end or bull nose only; C, a setting of its own on each operation.
  - the same 0.0522 mm overcut at 0.1 mm cells;
  - 0.0262 mm at 23 samples at 0.025 mm cells, against #1010's 0.0286 mm at 43;
  - 402,949 samples left over 0.1 mm, against #1010's 405,081;
  - 13.2 s and 118,316 lines;
  - both of #1010's tests pass.
- **Open items:** OI-2308 (acceptance; closed 29 Nov 2026), OI-2309 (the tags) and OI-2310 (the plan, closed). The owner's questions on flat-bottomed tools and on the work limit are held in the plan.

## Verification (plan step 2: O2 and O3)

Built on `claude/lane-simul-edge-step2-placement` (draft pull request #1088, folded into #1057 at release), stacked on SE-2 at `b0880f70` with main `d9fd5ddb` merged. Machine: the lane's container, 4 threads, idle.

- **O2:** with the Thorough gouge check on, a tool on a STEP part that Exact STEP surface contact does not place rests on the tessellation refined to 0.3125 times the tolerance. That is a quarter of the gap queries' limit, the surface the check measures. The switch to "always" is `simultaneous::PLACE_ON_CHECKED_SURFACE_ALWAYS`, off.
- **O3:** a move's cut in is also read at the face the dropped tool rests on, on every pass.
- **Tests, written from the findings and each seen to fail on SE-2:**

  | Test | On SE-2 | With step 2 |
  | --- | --- | --- |
  | `simultaneous_hidden::req_op_12_req_op_20_a_flat_end_is_not_fed_through_a_blade_on_a_hidden_pass` (lane SE-PERF's, #1010) | deepest −0.1372 mm, fails | −0.0038 mm |
  | `simultaneous_hidden::req_op_12_req_op_20_a_flat_end_finishes_a_keyways_walls_and_cuts_nothing_in` (SE-PERF's) | −0.2523 mm anywhere, fails | −0.0042 mm |
  | `step_accuracy::req_op_12_with_the_check_on_a_flat_end_rests_within_the_refinement_bound_of_the_exact_faces` (kernel tests; the O2 trace's two tie poses and its grazing pose) | — | see below |
  | `simultaneous_thorough::req_op_12_the_thorough_gouge_check_is_a_setting_off_by_default` (the tooltip's new sentence) | fails | passes |

  For the placement test, the depth of the exact faces inside the tool was measured by `Geometry::clearance`:
  - at the grazing pose: 0.0051 to 0.0054 mm on the import tessellation, which fails the test; 0.0018 to 0.0023 mm on the refined one, inside the 0.003125 mm bound;
  - at both ties: within the checker's 0.0005 mm on either placement.

  The placement test takes 96 s in debug, almost all of it building the refined tessellation (0.8 s without it). It is listed in both nextest profiles.
- **Whole crates:** `cargo nextest run -p openchuck-path -p openchuck-app -p openchuck-project -p openchuck-cli`: 2,492 passed, 2 skipped at `89c040ee`, the goldens unchanged; 2,537 passed, 2 skipped at `20691aff` (main `fc03b96c` merged). `cargo fmt --all`, `cargo clippy --workspace --all-targets` and `cargo xtask deps`, `licences`, `records` and `trace` are clean there.
- **Whole-job times**, release CLI, regenerate, SE-2 (`b0880f70`) against step 2 (`0db64656`):

  | Case | Off: SE-2 | Off: step 2 | On: SE-2 | On: step 2 | Programs, off |
  | --- | --- | --- | --- | --- | --- |
  | lobed | 2.1 s | 2.1 s | 2.6 s | 2.6 s | identical (on too) |
  | crank_stl | 1.6 s | 1.5 s | 5.3 s | 5.3 s | identical (on too) |
  | blisk_flat | 6.9 s | 7.4 s | 838.6 s | 139.8 s | 98,644 → 118,316 lines |
  | blisk_ball | 35.0 s | 36.0 s | 74.0 s | 63.4 s | 129,862 → 132,508 lines |
  | step_ball | 155.0 s | 171.6 s | 344.1 s | 277.3 s | 95,277 → 97,039 lines |
  | step_flat | 126.3 s | 141.5 s | did not finish in 2 h (earlier runs) | 354.6 s | 81,087 → 99,628 lines |

  With step 2, step_flat with the check on leaves 123 areas it could not prove within the tolerance, and 10 hidden areas unreached.
- **"Always"** (a local build with the constant set; for Q-PLACE, which the owner answered A on 29 Nov 2026, relayed: the constant stays off), check off:
  - step_flat: 172.9 s against 141.5 s, and its program changes (94,523 lines);
  - step_ball: 194.6 s against 171.6 s, with the program identical. The refined tessellation is built for the reach check (`drop_tool_tessellated`) although the ball drops onto the exact faces.
- **Simulate, check off, 0.1 mm cells:**

  | Case | Deepest overcut: SE-2 → step 2 | Most material left: SE-2 → step 2 |
  | --- | --- | --- |
  | blisk_flat | 1.9884 mm (360,422 samples beyond one cell) → 0.0522 mm (none beyond) | 2.5514 → 2.5514 mm |
  | step_flat | 2.5497 mm (636,930 samples beyond) → 0.0814 mm (none beyond) | 2.5202 → 2.5255 mm |

  The number of samples left over 0.1 mm was not counted by this run; lane SE-PERF's E2 figures on `blisk_flat` are above.
- **The checker at every kept move (the plan's exit item 2).**
  - *Method:* the `step_accuracy` harness's M2 (decision 0211), with a scratch operation for the 3 mm flat end at its defaults, check off and on; `--only m2 --parts blisk --forms d` on step 2 at `89c040ee`. Form d is the application's path. The harness change is not committed; it is archived as `exit2-harness.patch` (see *Evidence*).
  - *What it measures:* the bounded checker's clearance against blisk.step's exact faces, at every fed pose and at the middle and quarter points of every move (checker tolerance 0.0005 mm).

  | 3 mm flat end | Stations | Deepest cut (proven at most) | Deepest at the poses | Within 0.01 mm |
  | --- | --- | --- | --- | --- |
  | Check off | 1,158,020 | 0.0898 mm (0.0903) | 0.0001 mm | no |
  | Check on | 1,165,820 | 0.0107 mm (0.0110) | 0.0001 mm | no |

  - *Check on: where the checker reads more than the tolerance (traced).* In the checker's tool-side measure, 5 stations are deeper than 0.01 mm (worst 0.0107 mm, proven at most 0.0110), and 15 cannot be proven within it. All of them are at a move's middle or quarter point; every pose is within 0.0001 mm.
  - *Which moves.* The moves were traced with scratch instrumentation (not committed). All 15 are moves the check passed (its own verdict: proven): none failed, none was split to its limit, and none came from the assembler's merging at walls (10,670 such moves logged; none within 0.05 mm of these).
  - *Measure C at the same moves.* The 15 moves were replayed through the move check, with the placed part saved and a scratch unit test (not committed). Asked as the check asks, with its acceptance, measure C at each move's worst pose is:
    - proven within 0.01 mm at 11 (lower bounds −0.0064 to −0.0098 mm);
    - undecided at that one pose at 4: their intervals (lower bounds −0.0102 to −0.0117 mm) reach above zero, so they are not proven within 0.01 mm either, nor shown deeper;
    - deeper at none.
  - *Reading.* The checker's excess is at points beside a convex edge, which measure C does not count: the convex-neighbour rule of the owner's answer to Q2 (26 Nov 2026, option A). It is the disagreement between the two measures that the review found, here 1.07 times at the worst, and evidence for Q-MEASURE (OI-2311) and the spike's criterion 4. At 11 of the 15 worst poses the check's measure is proven within the tolerance; at the other 4 it is neither proven within it nor shown deeper.
  - *A first reading, corrected.* A query without the acceptance had at first been read as measure C at these poses, and so as a miss of the check. That query counts the points beside convex edges that the rule leaves out.
  - *Check off.* Moves cut up to 0.09 mm between poses that are themselves within 0.0001 mm.
- **Coverage:** `cargo llvm-cov nextest --profile coverage -p openchuck-path --locked` on its own tests at `89c040ee`, 1,158 passed, 35 skipped; the instrumented build was cleaned after. Line coverage of the changed files: `simultaneous.rs` 93.6%, `brep.rs` 93.5%, `strategy.rs` 94.3% (`simultaneous/hidden.rs`, unchanged by step 2, 93.8%). Of step 2's changed lines, two stay uncovered, both in `refined_placement`: the fall-back to the schema's default when the operation stores no Thorough gouge check value, and the `None` when the tolerance has no default (a defensive branch, NFR-07).
- **Not verified:** measure C narrowed fully at the four undecided poses (a query with the acceptance stops once it cannot prove); the E2 and #1010 comparison at 0.025 mm cells beyond SE-PERF's own run.
- **Evidence:** [`docs/archive/0729-evidence-2026-11-30/`](../archive/0729-evidence-2026-11-30/README.md): the harness and trace patches, the station and move lists, the checker's output and the replay's (commit `89c040ee`).
- **Open items:** OI-2311 (Q-MEASURE, decision [0730](0730-cheaper-move-proof.md)) and OI-2298.

## Verification (the review of 1 Dec 2026)

CodeRabbit's review of pull request #1057 (head `6e4dbe1a`) gave nine Major findings and 26 Minor ones; CI's STEP kernel job failed on a lint. Each finding was checked against the code; the owner answered those that needed a choice, relayed by the coordinator on 1 and 2 Dec 2026. Every fix below was written test first, and each test was seen to fail before its fix.

| Finding | What it found | Answer | Test |
| --- | --- | --- | --- |
| CI lint | `step_accuracy`'s `Form` enum too large once `BrepSurface` grew | Both variants boxed | `cargo clippy --workspace --all-targets --features openchuck-app/kernel-tests` |
| M1 | `Findings::merge` lost the gouges of moves on tracks added by adaptive spacing: left out with no area and no warning | Fixed; the hand copy in the hidden-contour path removed | `simultaneous::tests::req_op_12_merged_findings_keep_the_gouges` |
| M2 | With the check on, a flat end or bull nose on a STEP part rests on the refined tessellation, but an operation's selection sets are the import's triangles, within 1e-4 mm: a selected face refused its own contacts, and an avoided face could miss them | Q-1057-M2 A: an operation with any selection set keeps the import's placement (`operation::placement_refinement`); the fuller fix is issue #1116, OI-2313 | `operation::tests::req_op_02_req_op_12_an_operation_with_a_selection_set_keeps_the_import_placement` (renamed `…_keeps_the_refined_placement` by the follow-up of 8 Dec 2026, which removes the workaround); `step_accuracy::req_op_02_req_op_12_with_the_check_on_a_selection_set_holds_a_flat_end_s_contact` (the public blisk; 151 s in debug, listed in both nextest profiles) |
| M3 | Refinement's longest side broke ties per triangle, so a fan of equal sides round a cone's apex was never split | Ties go to the lower vertex pair, one order for every triangle | `refine::tests::req_nfr_07_refine_splits_a_fan_whose_sides_tie` |
| M4 | The tool gap left out a tool below a triangle's layer without the triangle's error, so a tool in the represented face's layer read as clear | Q-GAPERR A: every layer exclusion, real-value search and clip choice uses the face's floor, the limit plus the triangle's error | `surface::gap_with_error_tests::req_op_12_a_tool_below_a_triangles_layer_but_within_its_faces_is_counted` |
| M5 | Face turns round the rotary axis, and a face's ring in rings, were helical finishing's turns, never proven | Q-FACETURN A: with the check on they are tracks and proven (see *Amends*); with it off, unchanged | `simultaneous_thorough::req_op_12_req_op_04_with_the_check_on_a_face_turn_on_the_axis_is_proven` (spiral and rings) |
| M6 | The proof is of the cutting part; the guide said "the whole tool" | The guide says "the whole cutting part; a wider shank is checked at the tested points"; sweeping the shank is issue #1117, OI-2314 | — (wording) |
| M7 | A cancel during the lazy refinement is seen only when it ends | Latency only: OI-2315 | — |
| Side margin | A tool within 1e-7 mm over a face's side is read as off it | Q-SIDEMARGIN (i): kept; across a side with a face, that face counts it; at an open mesh edge nothing does, by convention (OI-2316) | `surface::gap_with_error_tests::req_op_12_a_tool_within_the_side_margin_is_counted_by_the_face_across_it` |
| Testkit corner search | Quadratic in the mesh | Not changed: a test oracle (`publish = false`); its largest mesh in the tests is `blisk.stl`, 6,386 triangles | — |
| Minor: CLI | `--thorough-gouge-check` was saved when `--tool-numbers auto` saved new numbers | Applied after the numbers | `cli::req_op_12_req_gc_14_cli_a_renumbering_save_does_not_keep_the_thorough_gouge_check` (27 s in debug) |
| Minor: turn sense | With the tip on the rotary axis, a move's turn could take the wrong sign | Read from a point off the axis | `simultaneous::tests::req_op_12_a_move_s_turn_follows_the_sense_of_a_with_its_tip_on_the_axis` |
| Minor: thin wall | A joined thin-wall area kept the thinnest thickness with another sample's face | Taken together | `simultaneous::tests::req_op_12_a_joined_thin_wall_names_the_face_of_its_thinnest_place` |
| Minor: hull wording | The unproven hull case's text gives a depth | Not changed: the owner's texts of 27 Nov 2026, kept for both cases (Q-D B) | — |

- **Check off, byte identity:** release CLI, `regenerate`, 4 threads, the pushed head `6e4dbe1a` against the fixes: the programs, headers removed, are identical on lobed, crank_stl, blisk_flat, blisk_ball, step_flat and step_ball.
- **Check on, whole-job times:** the same, one run at a time: step_flat 375.9 s before, 352.4 s after; step_ball 272.1 s before, 268.8 s after (check off at the fixes: 139.5 s and 163.0 s, so 2.5 and 1.6 times, the figures the guide gives). The programs change, as M3, M4 and M5 change them: 96,847 lines against 95,948 on step_flat, 98,793 against 97,462 on step_ball, the face turns now cut as tracks. Each still lists the same number of areas left uncut, 123 and 163. The fixes' build was made before the two Minor fixes on the turn's sense and the thin wall's face: the second changes only the face a warning names, and the first changes a move's proof only where its tip is exactly on the rotary axis; whether any move on these parts has one was not checked.
- **Checks:** the commands of CI's Linux jobs, run locally on the fixes before the commit (main `0c66abb8` already merged): `cargo fmt --all --check`; `cargo xtask` deps, licences, records, testdata, publish, conflicts and trace; the changelog check of the pull request; the STEP kernel job's build, its two clippy runs with `-D warnings` and its kernel tests (import, step_exact, brep_edges_step, the four step suites, step_accuracy, step_queries, the two examples and 150 mutations); `cargo clippy --workspace --all-targets -- -D warnings`; `cargo nextest run --workspace`: 4,227 run, 4,227 passed (44 slow), 5 skipped, 3,663 s; the doc tests and three examples; the viewport render and OS clipboard tests; the UI build; a type check of the fuzz targets. `cargo publish --dry-run` of the four libraries was run again after the commit, as it refuses uncommitted files. The path suite alone, before the two Minor fixes: 1,226 run, 1,226 passed (13 slow), 1 skipped.
- **Not verified:** the remaining Minors (noted on the review for follow-up); bull nose and tapered ball with M2's fix on a STEP part (the test uses a flat end).
- **Open items:** OI-2313 to OI-2316.

### The review of 2 Dec 2026 (CodeRabbit on `1fae1f84`)

The project owner's answer Q-1057-ROUND2 B, relayed by the coordinator (decision 0049): fix the first six findings, defer three as open items, and answer three with no change.

| Finding | What was wrong | Answer | Test |
| --- | --- | --- | --- |
| Tooltip and CLI help | They said "for the whole tool" | The guide's words: "for the whole cutting part; a wider shank is checked at the tested points"; the tooltip adds "unless the operation has a selection set" | `simultaneous_thorough::req_op_12_the_thorough_gouge_check_is_a_setting_off_by_default`, `cli::req_op_12_cli_help_claims_the_whole_move_only_for_the_cutting_part` |
| Minimum piece | A search that reached the 1e-9 mm piece with nothing found, its bound within the layer, answered clear | It answers its bound, not proven (`gap::ended`), as a search out of pieces did | `gap::tests::req_op_12_a_search_that_found_nothing_within_its_bound_has_not_shown_the_tool_clear` |
| Budget with no acceptance | A budgeted query with no acceptance stopped at the first value found | The early stop needs an acceptance; no caller asked otherwise | `surface::gap_with_error_tests::req_op_12_a_budgeted_query_with_no_acceptance_is_narrowed_as_the_budget_allows` |
| Face-turn test | Counted queries of moves left out too | Also requires the cutting moves at the shoulder to turn at least 180 degrees | `simultaneous_thorough::req_op_12_req_op_04_with_the_check_on_a_face_turn_on_the_axis_is_proven` |
| Witness depth | A value found in a triangle's widened layer (`e` deeper than the face's, finding M4) was given as a real depth, though the exact face, up to `e` higher, may not count that tool point | The real value holds only where the tool reaches up to the layer less `e` below the triangle, so that every face within `e` counts a point; the gap is then at most the larger of `found + 2e` and the layer's floor, `-limit`. Elsewhere the column is measured again, and with no tool point there the answer has no real value (`Search::counted_upper`). The lower bound and the proof are unchanged | `surface::gap_with_error_tests::req_op_12_a_value_found_only_in_a_triangles_widened_layer_is_not_a_depth` |
| Thin-wall filter | A triangle is left out of the thin-wall retry by its thinnest sample | Deferred, OI-2326; the project owner accepts it as a known limit for now (a move is left out either way) | — |
| Confirmed depth at an edge | The depth is rebuilt along a mean normal | Deferred, OI-2327 (only the warning's wording depends on it) | — |
| Refinement caps | Placement on a refinement stopped at its caps says nothing | Deferred, OI-2328 (the proof checks each triangle's own error) | — |

- **Check off, byte identity:** release CLI, `regenerate`, 4 threads, `1fae1f84` against the fixes: the programs, headers removed, and the warnings are identical on lobed, crank_stl, blisk_flat, blisk_ball, step_flat and step_ball.
- **Check on:** identical, warnings included, on lobed, crank_stl, blisk_flat, blisk_ball and step_ball. On step_flat four moves are now cut as two to five shorter ones along the same path, where a search had reached the smallest piece with nothing found and the move had been kept unproven: 96,847 lines before, 96,855 after, the same 123 areas listed. That change is the minimum-piece fix alone: a build with the first four fixes and not the witness bound gives the same step_flat program as the build with all five, so the witness bound changes no program on these six parts. Whole-job times, one run at a time, before and after: step_flat 358.7 s and 363.2 s, step_ball 279.6 s and 283.5 s, blisk_flat 145.8 s and 144.7 s, blisk_ball 66.6 s and 66.4 s; with the check off, step_flat 145.0 s and 141.3 s, step_ball 166.8 s and 167.9 s.
- **Not changed, with reasons given on the review:** the cancel check in the sampling loop (a cancelled sample does no work and its result is not used), the refinement's triangle cap (a memory guard), the wall-clock limits in earlier tests.
- **Tests:** each fix was written test first, and each test was seen to fail before its fix. The witness bound was first written as `-limit + 2e` where the tool reaches through the layer; the path suite showed it too weak (a 1 mm plunge into the shouldered shaft, `tool_gap::req_op_12_tool_gap_of_a_ball_plunged_at_a_square_edge_is_a_cut`, no longer read as a cut), and it was corrected to the layer's floor, with its own test changed first to expect it. `cargo nextest run -p openchuck-path` on the fixes: 1,229 run, 1,229 passed, 1 skipped. With main `6857dc06` merged (and again, after main `4598899d` was merged, fmt, both clippy runs and the xtask checks): `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`, and again with the STEP kernel tests; `cargo xtask` deps, licences, records and trace; the changelog check of the pull request; `cargo nextest run -p openchuck-cli`: 99 run, 99 passed. Coverage of the changed lines, on the gap, Thorough and face-turn tests (47 tests): every new line is run except the branch for a value found with no face recorded, which cannot be reached, as the two are set together.
- **Not verified:** the deferred findings (OI-2326 to OI-2328); the witness bound on a STEP part's own faces beyond the tests named, which check it on a flat triangle and the shouldered shaft.
- **Open items:** OI-2326, OI-2327 and OI-2328.

### The review of 2 Dec 2026 on `ee03ad46`, and its CI run

CodeRabbit's second review that day gave one finding; CI gave one failure. The coordinator relayed the word to fix the finding. The addendum and the guide counts were accepted by the project owner on 2 Dec 2026, relayed by the coordinator (decision 0049).

| Finding | What was wrong | Answer | Test |
| --- | --- | --- | --- |
| Broken moves | With the check on, a move the pass had already left out as a link (the shank still meeting the part after every halving, a contour or shank with no tool at its middle, or a move longer than the tool reaches with no tool at its middle) was still checked; where the check failed it was listed as a place left uncut, and could be split and pieces of it fed after the break | A move broken there is a link, not a cut, and is not checked, as with the check off | `simultaneous::req_op_12_with_the_check_on_a_move_left_out_as_a_link_is_not_checked_or_fed` (issue #1009's step: before the fix one gap query swept the 4.5 mm move across it) |
| CI: a proptest's rest | `tool_gap::req_op_12_a_stretch_proven_within_no_pieces_cuts_no_deeper_at_any_pose` rested the tool by its first gap's real value; since the minimum-piece fix a search that finds none answers with no real value, and the test made a pose of NaN | Test only: a gap with no real value gives nothing to rest on, as no answer does. CI's case is kept in the test's regression file | the same test, with CI's seed |

- **Programs:** release CLI, `regenerate`, 4 threads, `ee03ad46`'s programs against the fix: identical, headers removed, on all six parts with the check off and with it on.
- **Places listed, check on:** step_flat lists 3 places it could not show within the tolerance, against 123; step_ball lists 6, against 163. The others were moves the pass had left out as links; they are now unlisted, as with the check off, where such breaks have never been listed. Shank breaks keep their own warning. The places still listed all say that no cut deeper than the tolerance was found. Hidden areas unreached: 10 on step_flat, unchanged.
- **Time:** on the keyway with the 1 mm ball on a 3.175 mm shank, with the check on, in a debug test build, 38,353 moves in 71.3 s before and 32,787 in 33.7 s after; the 57 shank breaks are the same. The whole-job times of this comparison were taken while other builds ran and are not given.
- **Not kept:** a test that the shank never meets the part with the check on, on the same keyway, passed before the fix as well (each piece fed was checked again), so it does not test the fix and was not kept.
- **Tests and checks:** `cargo nextest run -p openchuck-path`: 1,230 run, 1,230 passed, 1 skipped. With main `204bdac3` merged: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`, and again with the STEP kernel tests; `cargo xtask` deps, licences, records and trace; `cargo nextest run -p openchuck-app`: 1,109 run, 1,109 passed, 1 skipped (main's change is in that crate). The path suite ran on the fix before that merge, which changes no file of `openchuck-path`.

### The review of 2 Dec 2026 on `c7fa6a09`

CodeRabbit's third review that day gave four findings. The project owner answered the two that needed a choice, relayed by the coordinator (decision 0049): Q-1057-F2 A, and for F1 first A, then, when A proved not to work, Q-1057-F1B B. Every fix was written test first, and each test was seen to fail before its fix. This addendum was accepted by the project owner on 3 Dec 2026, relayed by the coordinator (decision 0049).

| Finding | What was wrong | Answer | Test |
| --- | --- | --- | --- |
| Face turns beyond the target | A face's turn beyond the target's ends (the part's end face beside a tab shorter than the tool's radius, issue 404) is in no drive zone, so with the check on it stayed helical finishing's turn, which nothing checked | First answer A, a track in the end zone, did not work: the turn's X is beyond the part, where the drive's ray meets nothing, so the track found no point and the turn was lost (the end face at X 0 of the short-tab part kept 2.70 mm). Answer B: such a turn stays helical finishing's turn, which drops the tool onto the end face, and with the check on each of its moves is proven as every other move is (`Plan::proven_turn`); one that fails is halved at the turn's own point in the middle (`helical::turn_point`), within the drive's limits (`MAX_DEPTH` deep, `GOUGE_SPLITS` halvings a pass), and otherwise left out and listed. With the check off, as before | `helical_faces::req_op_12_req_op_21_with_the_check_on_the_turn_beside_a_short_tab_is_checked` (with the check on, a move beyond the tabs' ends is checked, the end faces are still cleaned and the tabs not cut; it failed before the change, with no move there checked); `helical_faces::req_op_12_req_op_21_with_the_check_on_a_turn_move_not_shown_is_left_out_and_listed` (a surface that answers every check beyond the tabs with no real value: no move there is cut, the place is listed at the end face, and the checks are bounded. Written before the halving had its limit, it ran past 5 minutes; with the proof off it fails) |
| Wall thinning | Assembly merged the micro-moves at a wall into one move (decision 0050) on every pass, so with the check on it could write a move the check had not proven | A pass the check proved is marked (`Pass::proven`) and assembly keeps its points as they are; with the check off, as before | `assemble::tests::req_op_12_a_proven_pass_keeps_its_moves_at_a_wall`, `simultaneous_thorough::req_op_12_req_gc_07_with_the_check_on_every_pass_is_marked_proven` |
| An area's points | A search with no real value answers at the tool's tip, which an area left uncut then marked as a point of the part | An area marks the deepest point only when the check found one on the part; the doc of `ToolGap::at` says what it is without one | `simultaneous::tests::req_op_12_an_area_left_uncut_marks_only_points_on_the_part` |
| The broken-move test | It counted only long checks, so a check of the left-out move at a pose or in short pieces would pass it | It counts every check over the step, of any length; it fails without the fix (one check) | `simultaneous::req_op_12_with_the_check_on_a_move_left_out_as_a_link_is_not_checked_or_fed` |

- **Programs (wall thinning alone, release CLI, 4 threads, against `c7fa6a09`'s programs):** with the check off, identical on all six parts. With it on, lobed is identical, and the others keep their micro-moves at walls: crank_stl 20,501 → 20,573 lines, blisk_flat 119,544 → 123,017, blisk_ball 134,201 → 136,268, step_flat 96,855 → 100,036, step_ball 98,793 → 101,177. Whole-job times with it on, before and after: blisk_ball 64.5 and 67.5 s, step_flat 359.6 and 360.7 s, step_ball 275.1 and 276.0 s (crank_stl's and blisk_flat's before-times were taken while a build ran and are not given).
- **Programs (all four fixes, the same comparison, one run at a time):** with the check off, identical on all six parts. With it on, the same programs as with the wall-thinning fix alone: none of the six parts has a face turn beyond its target's ends, so the turn's proof changes none of them. Whole-job times with the check on, before and after: lobed 3.5 and 2.5 s, crank_stl 4.6 and 5.0 s, blisk_flat 140.5 and 140.5 s, blisk_ball 63.5 and 64.8 s, step_flat 338.8 and 334.4 s, step_ball 264.6 and 269.4 s; with it off, step_flat 139.0 and 140.3 s, step_ball 164.6 and 168.9 s.
- **Tests and checks:** with main `e96d6ae7` merged: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets -- -D warnings`, and again with the STEP kernel tests; `cargo xtask` deps, licences, records, trace, testdata, publish and conflicts; `cargo nextest run -p openchuck-path`: 1,235 run, 1,235 passed, 1 skipped; `-p openchuck-app`: 1,120 run, 1,120 passed, 1 skipped; `-p openchuck-cli`: 99 run, 99 passed. Alone, the two short-tab tests take 24 s and 50 s. Coverage of the new code on the two short-tab tests: every line of the turn's proof, its halving and its leaving out is run except the skip of an empty pass, the error returns, a middle point where the turn's drop finds nothing, and the break of a pass after moves of it were proven (in the test every move beyond the tabs fails); the same push ends every pass and is run.
- **Not verified:** a face's turn with a move the check fails on a real part (the halving and the leaving out run only on a surface that answers no check beyond the tabs); the turns on a STEP part with short tabs (the test part is a mesh with solid tabs).

## Verification (SE-3: the continuous seed)

Issue #1095; lane SIMUL-EDGE; 7 Dec 2026. What was built is described under Q1, *As built in SE-3*. The owner's answers in force (relayed by the coordinator, decision 0049): Q-SE3-NORMAL accepted (a round tip's drive is read where the tool dropped along the ray rests), Q-SE3-HIDDEN chosen (hidden-surface passes keep their seed, OI-2338), and Q-SE3-CUT answered "Investigate" (the raise past the chord, proposed by lane SIMUL-EDGE). Raw evidence is in [`docs/archive/0729-se3/`](../archive/0729-se3/).

- **Tests written first, from Q1 and the verification plan's item 3** (each failed on the old seed before the change):
  - `simultaneous::tests::req_op_05_seed_is_continuous_over_a_sharp_edge_of_a_mesh`: a square bar's corner turning under the ray, 0.01 degree steps, ball and flat end, tilt 0 and 10 degrees. The tip moves less than 0.02 mm a step; at tilt 0 the contact stays on the edge while the drive passes it; the old seed jumps further than the tool's radius there.
  - `simultaneous::tests::req_op_05_seed_is_continuous_over_a_sharp_edge_of_an_exact_part`: a shoulder's outside edge on an exact part (`shouldered_shaft`), an axial track over it. Steps under 0.1 mm; the worst step, refined 100 times, shrinks at least twice (a roll, not a jump); the ball's contact stays on the edge while it rolls off.
  - `simultaneous::tests::req_op_05_the_seed_turns_a_ball_about_its_centre_and_a_flat_end_about_its_tip`.
  - `simultaneous_seed::req_op_05_req_op_12_the_ball_rolls_round_a_sharp_edge_and_finishes_it`: a square bar finished with a 3 mm ball, the Thorough gouge check off and on. No fed ball reaches more than the tolerance into the bar; at X 4, 6 and 8 every corner is within 0.05 mm of a ball; nothing is unreached. 22 s uninstrumented.
  - The existing tests that the seed first broke, and what made them pass: the OP-06 axis tests on the lobed part and the sphere (Q-SE3-NORMAL); `req_op_05_exact_faces_drive_the_path_with_their_own_normals` (the exact face's normal at the ball's centre); OP-20's twin pins and hub-less blades (a round tip's drive exists wherever the ray-line drop rests); `req_op_12_a_short_move_with_no_tool_at_its_middle_is_kept` (where that drop finds nothing, the drive falls back to the ray's point); `req_op_20_a_lost_point_s_shank_check_does_not_drop_the_tool_again` (that fallback carries the empty drop, so the seed does not repeat it, OI-2286); and the crankshaft below.
- **The crankshaft (Q-SE3-CUT).** `simultaneous_hidden::req_op_20_req_op_12_the_crankshaft_is_finished_where_reached_and_nothing_is_cut_in` read 0.0102 mm against 0.01 mm with the seed. Traced with scratch instrumentation (not committed): a main pass's move 0.86 mm long along the web edge at X 30, at depth 15 (three raises in), read 0.0093 mm at its one test pose and cut 0.0107 mm between its ends (the cut and the fix are under Q1, *The crankshaft's web edge*). With the raise past the chord it reads 0.0053 mm (`main`: 0.0062 mm).
- **The full `openchuck-path` suite** (`cargo nextest run -p openchuck-path`, debug): 1,296 run, 1,295 passed, 1 skipped, before the last fix; the one failure was the repeated drop, fixed by `c2252a2f`, after which the 12 tests it touches pass (the seed tests, the twin pins, the crankshaft, the short move, the repeated drop, exact faces).
- **Goldens.** `testdata/golden/reference/lobed_*` were blessed (`OPENCHUCK_BLESS=1` on `reference_jobs` in `openchuck-app` and `e2e` `lobed` in `openchuck-cli`); no other golden changed. The move count is unchanged (1,818 lines); gates 1 and 2 pass on the new programs. Against the old program the tool tips move by a median of 0.24 mm (95th percentile 1.3 to 2.4 mm, depending on the sense of A the throwaway comparison assumed; `compare_paths.py.txt`), from the drive read where the ball rests and the new seed; the first position's A moves from 16.949 to 14.057 degrees.
- **Time (Q6: 2 times on smooth parts, 3 on the blisk).** Release builds of `main` `73c16fe1` and of this branch at `c2252a2f`, `regenerate --threads 4 --post linuxcnc`, uninstrumented, one run at a time, the six cases of `docs/archive/0729-se2-handover` (`timings.txt`):

  | Case | `main` | SE-3 | Ratio | Lines |
  | --- | --- | --- | --- | --- |
  | lobed | 2.6 s | 2.6 s | 1.00 | 1,818 → 1,818 |
  | crank_stl | 2.1 s | 2.6 s | 1.24 | 20,506 → 19,698 |
  | blisk_flat | 9.1 s | 8.0 s | 0.88 | 118,316 → 93,486 |
  | blisk_ball | 39.4 s | 30.9 s | 0.78 | 132,508 → 84,098 |
  | step_flat | 176.3 s | 142.8 s | 0.81 | 99,628 → 86,527 |
  | step_ball | 195.9 s | 166.8 s | 0.85 | 97,039 → 78,780 |

  Within budget everywhere; no profiling was needed (the owner's addition 2).
- **Simulation of the public blisk** (`simulate --cell 0.1`, the defaults, Thorough gouge check off; `simulate.txt`):

  | Case | Deepest overcut, `main` → SE-3 | Most material left, `main` → SE-3 | Removed, `main` → SE-3 |
  | --- | --- | --- | --- |
  | blisk_flat | 0.0522 → 0.0515 mm | 2.5514 → 2.6011 mm | 34,629.3 → 34,439.5 mm³ |
  | blisk_ball | 0.0548 → 0.0523 mm | 2.5927 → 2.6054 mm | 34,444.1 → 34,291.4 mm³ |
  | step_flat | 0.0814 → 0.0522 mm | 2.5255 → 2.5234 mm | 34,694.4 → 34,544.4 mm³ |
  | step_ball | 0.0940 → 0.0498 mm | 2.5626 → 2.5626 mm | 34,518.6 → 34,593.1 mm³ |

  The STEP ball again at a 0.05 mm cell (SE-3 only, 764 s): deepest overcut 0.0275 mm, most material left 2.5900 mm at the root corner; OI-2331 measured 0.094 mm there on `main`.

  No overcut is deeper than one cell on any case; the STEP ball's blade-tip cut (0.094 mm, OI-2331) and the STEP flat end's 0.081 mm are gone. The most material left is at the blade root corner on every case, as before (X 10 or X 38, the limit the record states). On the blisk ball, `main`'s warning "some moves leave up to 1.4744 mm of material" no longer appears. The programs are shorter and their cut length is less (blisk ball 28,029 → 12,822 mm).
- **Coverage:** `cargo llvm-cov nextest --profile coverage -p openchuck-path` on the seed, OP-06, adaptive, twin-pin, crankshaft, short-move and repeated-drop tests (58 tests; one long adaptive test stopped after 22 minutes instrumented), then cleaned. Of the 230 changed lines of `simultaneous.rs` that are instrumented, 4 are not run: the probe's return where the seed finds nothing, the drive's branch with no ray line (both defensive, NFR-07), and `raised`, which is now reached only from the Thorough check's split (not among these tests).
- **Checks:** `cargo fmt --all`; `cargo clippy --workspace --all-targets` with no warnings; `cargo xtask deps`, `licences`, `records` and `trace`.
- **Environment:** a Linux cloud container, 4 cores, Intel Xeon @ 2.30 GHz.
- **Not verified:**
  - the material left at the blade tips themselves: `simulate` reports only the largest left, which is the root corner. Three of the four cases remove a little less material than `main` (up to 190 mm³, 0.5%), which these figures do not place; the verification sweep (SE-4, item 5 of the plan) measures the tips at 0.05 and 0.025 mm cells (here only the STEP ball was run at 0.05 mm);
  - the property test over generated parts (item 4, SE-4);
  - the guide's figures of the crankshaft example (move counts and times on them may be out of date);
  - an air cut or a cut in wood (optional, through the owner checks).

## Follow-up, 8 Dec 2026: selection sets built from the exact faces with refined placement (issue #1116)

Accepted by the project owner on 11 Dec 2026, relayed by the coordinator (decision 0049). Proposed on 8 Dec 2026. Branch `claude/lane-step-performance-05-hu4359`, from `main` at `8cfae47a`, rebased on `main` at `e2d7f17f` on 11 Dec 2026 (after the continuous seed, SE-3, and the shared exact surface of #1228). Requirements OP-02 (selection sets), OP-12 (gouge protection), NFR-06 and GC-07 (determinism), NFR-12. Closes OI-2313; settles review finding M2 of 1 Dec 2026 as the owner's answer Q-1057-M2 A left it, "the fuller fix is issue #1116".

**What was wrong.** With the Thorough gouge check on, a flat end or bull nose on a STEP part rests on the tessellation refined to within a third of the tolerance of the exact faces (plan step 2, Q-O2). An operation's region, boundary, avoid and check sets on a STEP part were built on the import tessellation, or, with exact contacts, on the exact faces with no refined placement, and `RegionConstraint::allows` accepted a contact only within 1e-4 mm (plus the exact drop's tolerance) of them. A refined contact can lie up to the target off the exact faces, and up to the import's error off the import triangles (0.043 mm on `blisk.step`): a selected face would refuse its own contacts and an avoided face could miss them. Pull request #1057 avoided this by keeping the import's placement for an operation with any set (`operation::placement_refinement`).

**The change.**

1. **The sets are the exact faces, placed as the part is.** Where the part's drops are exact or placed on a refined tessellation, each set of a strategy that takes face sets as triangles (decision 0209 item 3) is `BrepSurface::with_faces` over the set's faces, with the part's exact drops and the part's refined placement (`selection::FaceTriangles::of`). Otherwise, as before, it is its import triangles. The region's *outside* surface (decision 0527) is made the same way.
2. **A set allows for the placement.** `SurfaceSource` gains a provided method, `contact_accuracy`: how far a contact `drop_tool` places may lie off the surface as `within` measures it. It defaults to `drop_accuracy`; a `BrepSurface` with a refined placement gives the largest of that, the placement's target and the error the placement's tessellation reached (its `largest`, as the tool gap takes it: more than the target where refinement stopped short at its guards on triangles, rounds or side length). `RegionConstraint::allows` measures a contact against the region, outside and avoid surfaces within `ON_SURFACE` plus their contact accuracy, and a check surface's touch within `ON_SURFACE` plus twice it; the hidden-area report's scope test (`simultaneous::hidden`, `in_scope`) does the same. `drop_accuracy` is unchanged, so the shank check's reuse of the cutting drop (OI-2286) and the watched surfaces' ties are unchanged.
3. **The workaround is removed.** `operation::placement_refinement` is the strategy's refined placement whatever sets the operation has.

*What changes for users.* Only an operation with the Thorough gouge check on, a selection set, a STEP part and a tool other than a ball with exact drops: its tool now rests on the refined surface, as it does without the set, so its program changes. Every other operation is unchanged: without a refined placement the sets are built as before and `contact_accuracy` is `drop_accuracy`. A contact on a selected face within the target of an unselected face (beside their shared edge) now counts as on both, so the band at a set's edge where a region refuses a contact widens from 1e-4 mm to about the target (0.003 mm at the default tolerance). Where refinement stops at its guards short of the target (OI-2307), a set allows for the error reached instead: a contact on a triangle left over the target is held by a region and recognised by an avoid set, so an avoided face is never missed (review of pull request #1226; allowing the target alone would have let such a contact through an avoid set).

*Not taken.* Widening `allows` by the import tessellation's error while keeping the sets as import triangles (the issue's second option): the band would be as wide as that error (0.043 mm on `blisk.step`), not the target. Changing `drop_accuracy` itself: it is also read as "the drop is exact" by the shank check, which would drop again where it now reuses the cutting drop.

**Verification.**

- Tests, written first and seen failing:
  - `openchuck-path`, `brep_drop::req_op_02_req_op_12_a_set_of_exact_faces_holds_a_contact_on_the_refined_tessellation` (integration): a bar of three cylinder bands, 96 sides, radius 10; 48 drops of a 3 mm flat end placed 3 mm off the axis so the rim meets facets inside them, on the refined tessellation (target 0.003125 mm). With the middle band's exact faces and the same placement as a region (with the other bands as its outside), every contact is held; as an avoid set every one is refused; as a check set every touch is refused; a contact on another band is outside the region and not on the avoid set. Some contacts lie more than 1e-4 mm off the exact face (the premise is asserted). Before `allows` used `contact_accuracy` it failed: "a region set refuses its own face's contact".
  - `openchuck-path`, `brep::tests::req_op_02_req_op_12_an_avoid_set_refuses_a_contact_where_refinement_stopped_short` (library): the same bar and drops with refinement capped before its first split (a test-only cap on its triangles), so drops rest on the import's chords, 0.0054 mm in, beyond the target; some contacts are more than the target off the middle band's exact face (the premise is asserted), and the band as an avoid set refuses every one. With `contact_accuracy` giving the target alone it fails: "an avoid set misses its own face's contact".
  - `openchuck-app`, `operation::tests::req_op_02_req_op_12_with_the_check_on_a_face_set_cuts_as_the_whole_part_does` (library): simultaneous finishing on the banded bar (`bar.step`, a 3 mm flat end, Thorough gouge check on, tolerance 0.01 mm) with face 1 as the region cuts only face 1, and every cutting tip over face 1, a tool's width clear of its edges, rests within the target (0.003125 mm) of the bar, as the whole part's do. With the workaround put back it fails (the tool rests on the import's chords, up to 0.0054 mm in). 11 s in debug.
  - `openchuck-app`, `operation::tests::req_op_02_req_op_12_an_operation_with_a_selection_set_keeps_the_refined_placement` (renamed from `…_keeps_the_import_placement`): with a region, boundary, avoid or check set the placement stays 0.003125 mm.
  - `openchuck-app`, `step_accuracy::req_op_02_req_op_12_with_the_check_on_a_selection_set_holds_a_flat_end_s_contact` (kernel tests; rewritten, same name, so its nextest listing stands): on the public blisk at the grazing pose, the operation with a set keeps the refined placement; its contact is off the face's import triangles by more than 1e-4 mm, and is held by the face's exact surface with the same placement as a region and refused by it as an avoid set. With the workaround its first assertion fails (no placement). 155 s in debug (151 s before; still listed as long in both nextest profiles).
- Checks, on `8cfae47a` with this change: `cargo fmt --all --check`; `cargo clippy --workspace --all-targets` (no warnings); `cargo nextest run -p openchuck-path -p openchuck-app`: 2,479 run, 2,479 passed, 2 skipped (debug, 3,612 s); the blisk test above with the STEP kernel; `cargo xtask` deps, licences, records and trace. Local coverage of the changed lines (instrumented, on the region, drop, composite, hidden-area and adaptive tests of `openchuck-path` and the two new `openchuck-app` tests): every new line runs except three delegations of `contact_accuracy` (`CompositeSurface`, adaptive spacing's counting wrapper: neither is ever a set surface today, so `allows` does not ask them) and the hidden-area scope line, which the filtered run did not reach.
- **Not verified:** a whole job's time on a real part with a face set and the check on (each set with a refined placement builds its own refined tessellation when a check or watched set is dropped on, and its `within` is measured on the exact faces); a bull nose (the same path as a flat end); a boundary set on a STEP part, which is a window, not a surface, and is not changed.

## Verification (SE-4: the verification sweep)

Issue #710 (Refs, not closed: see *The verdict on #710*); lane SIMUL-EDGE; 13 Dec 2026. Accepted by the project owner on 18 Dec 2026, relayed by the coordinator (decision 0049). Items 4, 5 and 7 of *Verification plan (for the build)* on `main` at `9ef97b6a` (the continuous seed of SE-3 and the Thorough gouge check on by default, decision 0752, both merged); no product code changes. Release builds for the simulations, a Linux cloud container with 4 cores, Intel Xeon @ 2.30 GHz. Raw evidence is in [`docs/archive/0729-se4/`](../archive/0729-se4/README.md). Nothing here verifies a program for a machine (NFR-12).

- **Item 4, written first: the property test over generated parts** (`crates/openchuck-path/tests/simultaneous_never_cuts.rs`, a module of the crate's integration binary):
  - `simultaneous_never_cuts::req_op_12_simultaneous_never_cuts_beyond_the_tolerance` (3 cases, the default run) and `…_over_many_parts` (12 cases, the nightly `long` profile). Each case is a generated part (a prism with a random star section of 3 to 7 sharp corners, or a disc with 3 to 6 random blades on a hub, built with `openchuck_testkit::parts::prism`), a ball, flat or bull end of 2 to 4 mm, the spiral or axial pattern, a stepover of 0.6 to 1.2 tool radii, and a largest tilt of 0 or up to 15 degrees, finished with the Thorough gouge check on (as a new operation has it) at a 0.01 mm tolerance. Every fed pose, and the quarter, middle and three-quarter stations of every fed move placed on the machine's straight move (`req_op_12_a_station_is_on_the_machine_s_straight_move` pins the stations), is measured with `openchuck_testkit::contact::Geometry::face_gap` (measure C: the depth below each face along its normal, clipped by its convex neighbours), and the proven deepest cut must not exceed the tolerance. A path that stayed clear of the sharp edges would pass that, so each convex corner of the section (its hull, which any tool reaches from outside) must also be touched: at its quarter, middle and three-quarter points along X, the nearest tool over the fed moves (each sampled at eight steps on the machine's straight move, measured by the test's own closed form of the tool) must be within 0.025 tool diameters (the worst measured is 0.019). That does not prove every convex edge finished: a ball that stops at a distance `d` from the edge on the faces either side is `sqrt(r^2 + d^2) - r` from the corner, so the check can still miss a band up to 0.16 diameters wide along an edge (0.64 mm for a 4 mm ball, 0.48 mm for a 3 mm one), and 0.025 diameters for a flat end resting on the face; anything wider fails. `req_op_12_a_path_that_leaves_the_convex_edges_out_fails_the_test` drops the moves of a real path that come within a tool radius of its corners, and `req_op_12_a_path_that_leaves_a_narrow_band_along_the_edges_fails_the_test` builds a 4 mm ball path that finishes each face only up to 0.9 mm from its edges (the reach of 0.05 diameters this check first had passed it); both fail the check. Concave roots are not required: whether a tool reaches one depends on its size, and what the strategy leaves out it lists (0 to 12 areas a case). The disc's blades stray at most a tenth of their spacing, so no two meet at the hub: `req_op_12_generated_disc_blades_never_overlap` checks the worst case (six 2 mm blades on a 3 mm hub, pushed together) is a simple section and a closed mesh, and that twice the jitter would cross (the first version allowed it). The runner's seed is fixed (ChaCha, no failure persistence), so the same cases run every time.
  - Results: pass. Over the 15 cases of the two runs the proven deepest cut is 0.0050 mm against 0.01 mm, and the farthest convex corner from the tool 0.071 mm (0.019 diameters; 0 on 13 of them), so no case leaves a band along a convex edge wider than the check can see. (A first run of 48 cases, with the blade jitter that could make blades cross, passed at 0.0082 mm; those cases are not counted.) Each pose's depth is asked with a coarse tolerance first and a fine one only near the limit; a small search margin (0.001 mm) keeps the checker from resolving clearances well above zero, which made one pose on a hub edge take 129 s.
  - Time, uninstrumented (`cargo nextest run`, debug): the default test 43.6 s alone; the long test 462.2 s alone, under the 10-minute flag, and listed in `.config/nextest.toml`: left out of the default and `coverage` profiles and selected by `long`, as this plan's item 4 says. The checker's cost grows with the square of the triangle count per pose (each triangle's convex neighbours), so the parts are meshed coarsely (two bands along X, hub corners at most 30 degrees apart).
- **Item 5: the public blisk simulated.** `blisk_zones` (a throwaway example, archived as text) generates each case with the Thorough gouge check on or off, simulates it at the given cell and splits the deviation samples by zone; `zones.py` gives each zone's most material left, its 99.9th percentile and the counts beyond one cell. *Tips* are the blade tips (radius over 19.8 mm, X 13 to 48 from the part's start); *corner* the samples within 2.5 mm of a sharp inside corner; *across* the faces across the axis.

  | Case, cell | Deepest overcut anywhere | Overcut beyond one cell | Tips: most left (99.9th percentile) | Root corner: most left |
  | --- | --- | --- | --- | --- |
  | STL ball, 0.1 mm, check on | 0.0523 mm | none | 0.129 (0.086) mm | 2.61 mm |
  | STL ball, 0.1 mm, tilt 0 | 0.0515 mm | none | 0.129 (0.086) mm | 2.61 mm |
  | STL flat end, 0.1 mm, check on | 0.0515 mm | none | 0.171 (0.104) mm | 2.60 mm |
  | STL flat end, 0.1 mm, tilt 0 | 0.0515 mm | none | 0.171 (0.103) mm | 2.60 mm |
  | STEP ball, 0.1 mm, check on | 0.0495 mm | none | 0.143 (0.091) mm | 2.56 mm |
  | STEP ball, 0.1 mm, tilt 0 | 0.0495 mm | none | 0.143 (0.091) mm | 2.56 mm |
  | STEP flat end, 0.1 mm, check on | 0.0484 mm | none | 0.199 (0.126) mm | 2.52 mm |
  | STEP flat end, 0.1 mm, tilt 0 | 0.0484 mm | none | 0.199 (0.126) mm | 2.52 mm |
  | STL ball, 0.05 mm, check on | 0.0269 mm | none | 0.143 (0.090) mm | 2.63 mm |
  | STEP ball, 0.05 mm, check on | 0.0294 mm | none | 0.156 (0.099) mm | 2.59 mm |

  With the check off (0.1 mm, the four cases) the figures are the same to within 0.004 mm (`zones-0.1.txt`).
  - **No overcut is deeper than one cell** on any case, at either cell. At 0.05 mm the deepest is 0.0294 mm (the STEP ball; 0.0269 mm on the STL ball), about half the cell, as the 0.1 mm runs' 0.05 mm is about half theirs: what both read is consistent with the cell's own error, but cuts of 0.027 to 0.029 mm are two to three times the 0.01 mm tolerance and cannot be told from a gouge that deep at this resolution. The simulation therefore does not show that the tips are cut no deeper than the tolerance; it shows no cut beyond a cell. The 0.025 mm window, which was to narrow that, was not run (below). Within the tolerance is what the property test proves, on its generated parts.
  - **The blade tips.** The material left on the tips is the scallop between passes, not a band the tool cannot reach: over X 20 to 40 the tips (radius over 19.8 mm) keep a median of 0.003 to 0.011 mm and a 99th percentile of 0.059 to 0.062 mm at either cell, *less* than the blade faces below them (radius 16 to 19 mm: median 0.011 to 0.032 mm, 99th percentile 0.10 to 0.16 mm) (`flank.txt`). The largest figures on the tips (0.13 to 0.20 mm) are at X 13 to 21, near the disc, where the gap between blades narrows. The record expected the tips under one cell; that holds for the bulk at 0.1 mm (99.9th percentile 0.086 to 0.126 mm, a few hundred samples of 214,735 to 283,096 beyond it) and not at 0.05 mm, where the scallop itself is over a cell. A finer stepover is the way to a smoother tip, as on any face.
  - **The root corner** keeps 2.44 to 2.63 mm, on every case, as the record states: the limit is now in the guide (*The guide*, below).
  - **The 0.025 mm region round two blade tips was not run.** At 0.05 mm the STL ball took 343 s and the STEP ball 754 s; the window's case was not set up before this session's runs were lost to two restarts of its container. The 0.05 mm figures and the scallop analysis answer what it was for (whether the tips keep a band), so it is left out rather than claimed.
- **Item 7: time.** No product code changes, so there is no before-and-after. What the Thorough gouge check costs on the STEP blisk, now that it is on by default, was measured because the sweep's contended runs suggested it was far above the guide's figures: release `openchuck-cli`, `regenerate --threads 4`, one run at a time on an idle container (`timings.txt`):

  | Case | Check off | Check on | Ratio | Lines, off → on |
  | --- | --- | --- | --- | --- |
  | STEP flat end | 50.5 s | 725.4 s | 14.4 | 84,124 → 84,645 |
  | STEP ball | 139.7 s | 496.2 s | 3.6 | 79,611 → 80,665 |

  The guide gave 1.2 to 1.3 times on one STEP part; the fixes after the review of 1 Dec 2026 measured the same cases at 334.4 s and 269.4 s with the check on and 140.3 s and 168.9 s off, and SE-3 142.8 s and 166.8 s off. Off has become faster since, and on slower (the check is now proven by separation, decision 0752). Both are over Q6's budget of 3 times on the blisk. The cause is not traced here (no product change is in scope): **OI-2347**. The guide's table now gives these two figures. The pack's STL ball takes 35 s to generate with the check on.
- **The guide.** *Operations*, Simultaneous 4-axis finishing, gains "Inside corners and faces across the axis: a bladed disk": a 3 mm tool square to the axis leaves about 2.5 mm where the blades meet the disc's face, and narrow gaps near the disc and the free end stay uncut; the **Unreached areas** warning names each place ("too narrow for this 3.000 mm tool, or deeper than its flutes or shank allow"; on the STL ball it lists X 12 to 15 and X 48 to 50), the simulation's **Most material left** points at the corner, and the workaround is face-flow finishing, swarf machining along the blade root, or a smaller tool with rest machining. The release notes gain a line under *User guide and examples*.
- **The verdict on #710.** Its exit is "the blisk finishes with a documented setting, or the limit is recorded with a clear user message and a workaround". The evidence meets both halves at the defaults, but whether the result is what the owner wanted when raising it (the warning's clarity, the guide's advice, and the look of the tips, which #1095's pack also asks) is the owner's judgement. So #710 stays open with the `owner-to-check` label and the pack `owner-checks/710-blisk-finish-and-root-corner/CHECK.md` on the `owner-checks/packs` branch; the pull request refers to it and does not close it.
- **#844 (the owner's direction of 22 Nov 2026):** assessed and left out. Its engagement measure and limit have their own decision (0755) and their own owner check (`owner-checks/844-heavy-cut-layers`); nothing in this sweep depends on it.
- **Checks** (rebased on `main` `3056ec09`): `cargo fmt --all --check`; `cargo clippy --workspace --all-targets`, no warnings; `cargo xtask deps`, `licences`, `records` and `trace`; `cargo xtask changelog check-pr`; `cargo nextest run -p openchuck-path`: 1,362 run, 1,362 passed, 2 skipped (3,360 s, debug; the long property test is left out of the default profile). Coverage: no product line changes (tests, guide and records only), so the crate's figure is unchanged.
- **The owner check's project** (the STL ball with the check on, as in the pack) was regenerated and simulated with the release command line: 35 s and 68 s; deepest overcut 0.0523 mm, most material left 2.6054 mm at X 10; the warnings are those the pack lists. Its operation file had to be marked schema 30 to carry `thorough_check` (a schema 29 file with it is refused).
- **Not verified:** the 0.025 mm window (above); the cause of the Thorough check's cost on the STEP blisk (OI-2347); an air cut or a cut in wood (the owner check's optional step).

## Follow-up, 17 Dec 2026: a set allows for the error the part's placement reached (issue #1255)

Accepted by the project owner on 18 Dec 2026, relayed by the coordinator (decision 0049). Proposed on 17 Dec 2026. Branch `claude/lane-1255-work-utm49c`, from `main` at `86e6f40`. Requirements OP-02 (selection sets), OP-12 (gouge protection), OP-20 (hidden surfaces), NFR-06 and GC-07 (determinism). Follows the follow-up of 8 Dec 2026 above (issue #1116), from the review of pull request #1226.

**What was wrong.** A contact is dropped on the **part's** placement tessellation, and `RegionConstraint::allows` measured it against each region, outside, avoid and check surface within that **set's** `contact_accuracy` (item 2 of the follow-up above). The part and each set are separate surfaces and refine on their own. Where the part's refinement stops at its caps (triangles, rounds or side length) with a triangle still over the target, and a smaller set's refinement reaches the target, the set's accuracy is the target while the contact lies up to the error the part reached off the exact faces. An avoid set could then miss a contact on its own face, and a region refuse one. The hidden-area report's scope test (`simultaneous::hidden`, `in_scope`) measured the same way.

![A contact on the part's triangles, measured against a set that refined further](0729-set-allows-for-the-part.svg)

**The change.**

1. **The constraint knows the surfaces the contacts are dropped on.** `RegionConstraint` gains a public field, `placed_on: &[&dyn SurfaceSource]`: the part and, where the operation has leave zones (decision 0034 item 4), each zone's surface, which a strategy drops on in the part's place. `allows` measures a contact against the region, outside and avoid surfaces within `ON_SURFACE` plus the largest of the set's contact accuracy and theirs, and a check surface's touch within `ON_SURFACE` plus the check surface's accuracy plus that largest value (the touch is placed on the check surface, the tip on the part or a zone). With `placed_on` empty each test is as before.
2. **The library sets it.** `generate`, `generate_in_region` and `generate_in_zones` give the strategy the host's constraint with `placed_on` set to the input's surface and each leave zone's surface where the host named none (`RegionConstraint::for_contacts_on`), so no host changes. A zone is a surface of its own (`BrepSurface::with_faces` over its faces) and refines on its own, so its refinement can stop short where the part's did not, or the reverse; the constraint does not know which surface a contact came from, so it allows for the largest (review of 18 Dec 2026). Where the part stopped short and a zone did not, a zone's contact within the part's error of a set's edge counts as on the set: the band at the edge is as wide as the coarsest surface's error, never narrower than a contact needs. Face-flow finishing, which drops on its own exact surface of the whole part, names that one. A host that calls a strategy's `passes_in_region` or `allows` itself sets the field.
3. **The hidden-area scope does the same** (`RegionConstraint::reports`, crate-private), with the input's surface as the part, and the surfaces the constraint names.

```mermaid
flowchart LR
    host["Host: region, avoid, check sets"] --> gen["generate_in_region / generate_in_zones"]
    part["StrategyInput::surface (the part)"] --> gen
    zones["LeaveZone::surface (each zone)"] --> gen
    gen -->|"placed_on = the part and the zones"| strategy["Strategy drops on the part or a zone"]
    strategy -->|"contact, tip"| allows["RegionConstraint::allows"]
    allows --> test{"within ON_SURFACE + max(set, part, zones)?"}
    test -->|"on an avoid set, or a check touch"| refuse["not cut"]
    test -->|"on the region"| cut["cut"]
```

*What changes for users.* Nothing unless the refined placement of a STEP part, or of a leave zone's faces, stops short of its target (for the part, the case simultaneous finishing already names in a Tessellation note) and the operation has a selection set whose own refinement goes further: there an avoided or checked face is no longer cut next to, and a selected face is cut. Where the part and the zones met their target, or have no refined placement, their accuracy is no more than a set's built with the same placement, each test is the same number, and programs are byte-identical.

*The field is references, not a number.* A surface's accuracy is known only once its refinement is built, which the first drop does. A number read when the constraint is made would build the refinements before the strategy starts (and record a shortfall for a strategy that then drops nothing); a reference is asked when `allows` is, after a drop. With leave zones `allows` asks every named surface, so the part's refinement is built at the first contact tested even where only a zone was dropped on; the strategies that take zones drop on the part as well (their free ends and adaptive spacing). A set's accuracy is already read the same way.

*Library API.* A new public field on a struct a host builds as a literal is a breaking change: the family goes to 0.93.0 (decision 0048). A literal that ends `..RegionConstraint::default()` needs no change.

**Verification.**

- Tests, written first and seen failing:
  - `openchuck-path`, `brep::tests::req_op_02_req_op_12_a_set_allows_for_the_error_the_part_s_placement_reached` (library; the issue's first three acceptance criteria): the banded bar and 48 drops of the follow-up above. The part's refinement is capped before its first split (the test-only cap on triangles), so its drops rest on the import's chords, 0.0054 mm in; the sets are refined with no cap and meet the target of 0.003125 mm (both premises are asserted). With the part named, the middle band as an avoid set refuses every contact, as a region (the other bands its outside) holds every one, and as a check set finds every touch; a contact on another band is allowed by the avoid set and outside the region. Some contacts lie further than the target from the face, and the same avoid set with no part named lets some through (both asserted). The scope test of the hidden-area report puts a point between the two bands on the avoid set with the part and off it with the set alone. With nothing capped, every answer of the three constraints is the same with the part named and without. Last, a leave zone (the middle band as a surface of its own) capped while the part is not: the avoid set naming the part alone lets some of the zone's contacts through, and naming the zone as well refuses every one; the region holds them; the hidden-area scope counts the named surfaces. Before the change (the field present, not read) it failed: "an avoid set misses its own face's contact". 0.26 s.
  - `openchuck-path`, `region::req_op_02_req_op_12_a_strategy_s_avoid_set_allows_for_the_part_s_contact_accuracy` (integration): helical finishing through `generate_in_region` on a cylinder, the avoid set its upper half 0.03 mm outside the triangles the tool is dropped on, the host's constraint naming no part. A part that places its contacts within 0.05 mm (a wrapper giving that `contact_accuracy`) is cut up to X 20 and not beyond; a part that answers to rounding is cut over the set as before. With `generate` not setting `placed_on` it failed: "the avoided half is cut at x = 39.9999". 4.4 s.
  - `openchuck-path`, `region::req_op_02_req_op_11_req_op_12_an_avoid_set_allows_for_a_leave_zone_s_contact_accuracy` (integration; review of 18 Dec 2026): the same cylinder and avoid set through `generate_in_zones`, the part answering to rounding and its one leave zone placing contacts within 0.05 mm: the avoided half is not cut; with a zone that answers to rounding it is cut as before. With `generate` naming the part alone it failed: "the avoided half is cut at x = 39.9999". 4.9 s.
- The existing tests: `brep::tests::req_op_02_req_op_12_an_avoid_set_refuses_a_contact_where_refinement_stopped_short` and `brep_drop::req_op_02_req_op_12_a_set_of_exact_faces_holds_a_contact_on_the_refined_tessellation` pass unchanged, as do the region, roughing-region, swarf, selection-edge, face-flow and hidden-area tests.
- Checks, on `main` at `11814e8` with this change, the leave zones included (Linux, 4 cores, rustc 1.97.0, debug): `cargo fmt --all --check`; `cargo clippy --workspace --all-targets` (no warnings); `cargo xtask` deps, licences, records, numbering, trace and fuzz-lock; `cargo xtask changelog check-pr`. `cargo nextest run -p openchuck-path`: 1,422 run, 1,422 passed, 2 skipped (3,608 s). `cargo nextest run -p openchuck-app`: 1,177 run, 1,177 passed, 1 skipped (2,297 s). `openchuck-sim`, which this change does not touch, ran on the same `main` before the leave zones were added: 123 passed. Local coverage of the changed lines (instrumented, before the leave zones were added, on the two tests then new, the region tests, the capped-refinement tests and the hidden-area boundary test): every new line of `region.rs`, `strategy.rs` and `simultaneous/hidden.rs` ran except the new field's line in the `Debug` impl; face flow's lines were not in the filtered run (its tests run them in the full suite). The lines the leave zones added are run by the two tests that name them and were not measured again.
- **Not verified:** the public blisk test (`step_accuracy::req_op_02_req_op_12_with_the_check_on_a_selection_set_holds_a_flat_end_s_contact`), which needs the STEP kernel and was not built here; it runs in CI. Its part meets the placement target, so its region and avoid constraints (built in the test with no part named) are measured as before. A real STEP part whose refinement stops at the 4,000,000 triangle cap with a selection set: the cap is reached in the tests only through the test-only cap. `cargo-semver-checks` was not run locally; the field is a known breaking change and the version is bumped for it.
- **Open items:** none added, none closed.

