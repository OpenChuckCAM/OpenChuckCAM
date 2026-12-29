# Operations and strategies

An operation is one cutting job: a strategy, a tool, a setup, the surfaces to work on, and the strategy's settings. This page lists every strategy, every setting with its default, and the warnings and errors an operation can give. [Roughing and finishing](../concepts/roughing-and-finishing.md) explains the ideas behind them.

> [!WARNING]
> Every default on this page is a starting value, not a cutting recipe tested on a machine. Generated G-code must be verified by you before it is run on a machine; see [Checking G-code before you run it](../safety/checking-gcode.md).

## The strategies

| Group | Strategy | What it does | Needs |
| --- | --- | --- | --- |
| Roughing | [Rotary roughing](#rotary-roughing) | Removes most of the stock in layers, from the outside in. | |
| Roughing | [Facing](#facing) | Flat faces, a round diameter, the free end, or box sides on the stock. | |
| Finishing | [Helical finishing](#helical-finishing) | Follows the surface in a spiral round the part. | |
| Finishing | [Axial finishing](#axial-finishing) | Passes along the part, turning it a step between passes. | |
| Finishing | [Indexed finishing](#indexed-finishing) | Passes along the part at a few fixed angles. | |
| Finishing | [Simultaneous 4-axis finishing](#simultaneous-4-axis-finishing) | Turns the part while cutting, to keep the tool near the surface normal. | |
| Finishing | [Rest machining](#rest-machining) | Cuts the material earlier operations left. | |
| Finishing | [Pencil clean-up](#pencil-clean-up) | Follows sharp inside corners. | |
| Finishing | [Face flow finishing](#face-flow-finishing) | Passes that follow a chosen edge across selected faces. | a STEP model |
| Specialist | [Edge and curve following](#edge-and-curve-following) | Engraves or carves along edges. | |
| Specialist | [Swarf (flank) machining](#swarf-flank-machining) | Cuts walls with the side of the tool. | a STEP model |
| Specialist | [Radial drilling](#radial-drilling) | Drills round holes in the side of the part. | a STEP model |

## Adding an operation

On the Operations step, open **Add operation**. Give the operation a **Name**, choose a **Strategy**, the **Setup** and a **Tool** (**From the library...** adds one to the project), and a **Material preset**. Everything else starts at the strategy's defaults.

A strategy that needs a STEP model is shown greyed out when the setup's part is a mesh (an STL file), with the reason under it. Facing, Rest machining, Pencil clean-up, Edge and curve following and Radial drilling are listed with "ignores selections": they work on the whole part, and selection sets do not limit them.

The **Material preset** fills the spindle speed, feed per tooth, plunge feed, stepover and stepdown from the tool's cutting data for one stock material. It starts at the setup's stock material. Changing one of those values drops the preset. Check the values against your tool, material and machine.

## The operations list

The project panel lists the operations in machining order. Each row shows the tool's number, such as **T1**. Rest the pointer on the number, or move to the row with <kbd>Tab</kbd>, to see the tool's name and what it is, for example "4 mm ball" and "T1 · Ball end mill · Ø4 · 2 flutes". An operation with no tool shows **No tool** in red, and its tooltip says how to fix it: choose a tool in the operation's **Tool** section.

Once an operation has been generated, its estimated time stands beside the tool number. A name that does not fit is cut short with "…", and in a narrow panel the time is left out; the tooltip of the tool number then gives the whole name and the time as well. To see more of the names, drag the panel's right edge.

## The operation inspector

Select an operation to show its settings in the Inspector, from the top:

- the name, **Delete**, and the operation's state;
- **Strategy**: the strategy's name and description, which cannot be changed here;
- a line such as "2 values are missing", with **Show first**, when a required value is empty;
- a red banner when the operation cannot be generated: export is blocked while an operation is in error, and turning it off lets the others export;
- **Result summary**, once the operation has been generated: its moves, cut length, A travel, A unwinds, programmed time and estimated time, as large numbers. Programmed time is the moves at their programmed feeds. Estimated time adds the rotary acceleration and the tool change the machine profile gives (see [Estimated machining time](../concepts/simulation.md#estimated-machining-time)). Neither is the time the machine takes. If only the machine profile's rotary acceleration or tool-change time has changed since, the estimated time alone is dimmed, under a line saying so. While the operation has changed since it was generated, the numbers are dimmed under "From the last generation; this operation has changed since";
- **Geometry**: the selection sets the operation uses (below);
- the **Tool** section: the tool, its **Tool number**, **Material preset** and **Spindle speed**, and **Update from library**, **Edit tool...** and **Save to library...**;
- the settings, in the sections **Tool and feeds**, **Pattern and tolerance**, **Tool axis and A**, **Entry, links and retract** and **Advanced**;
- the operation's notes.

Each setting's label has a tooltip that says what it does. An empty field shows the value that applies and where it comes from: "default", "from the tool's cutting data", or "required". The ↺ button returns a field to that value. A value outside the setting's range is refused with a message such as "Ramp angle: above 0, at most 89. Not applied." A setting that the last path warned about is marked; change it to remove the warning.

Each choice is shown as a row of buttons with a name for each, for example **Safe cylinder** and **Safe Z** for **Retract**. The names are the ones used on this page. Project files store a short word for each choice; you never need to type it.

## Settings every operation has

| Setting | Default | What it does |
| --- | --- | --- |
| Tolerance | 0.01 mm | How far the toolpath may be from the ideal surface. |
| Stepover | from the tool's cutting data, else required | The distance between neighbouring passes, measured as the strategy states. |
| Stock to leave | 0 mm | Material left on the surfaces for a later operation. A new rotary roughing operation starts at a tenth of the tool's diameter, rounded to 0.05 mm and kept between 0.1 and 1 mm. |
| Cutting feed | from the tool's cutting data, else required | The [feed](../glossary.md#feed) at the cutter's contact point while cutting, in mm/min. |
| Plunge feed | from the tool's cutting data, else required | The feed of the tool tip moving into the material. Rotary roughing and flat or round facing also go down into the stock inside a pass no faster than this. |
| Largest cut section | twice a full-width slot at the stepdown in the tool's cutting data, else the tool's diameter squared | The most material the tool should remove per millimetre it travels, in mm². The simulation warns of stretches of the path that remove more (see [Tool load and removal rate](../concepts/simulation.md#tool-load-and-removal-rate)). It changes no toolpath. A nominal value, not a measured limit for your tool and machine. |
| Retract | Safe cylinder | Where moves between passes go: up to the **Safe cylinder**, or to the **Safe Z**. |
| Approach distance | 1 mm | A rapid approach stops this far above the stock; the rest is a plunge at the plunge feed. |
| Entry | Plunge; Straight ramp for a new Rotary roughing or Facing operation | How the tool enters the cut. **Plunge** goes straight down: it takes the whole descent in one move on the tool's end, so its depth per traverse is the whole descent. **Tangent arc** comes in from the side, at the pass's depth, and a matching arc leaves the cut at the end of the pass. **Straight ramp** goes down at the Ramp angle, back and forth over the pass's own path to its first cut point, each traverse no deeper than the Largest depth per traverse; round a whole ring it goes down round the ring. **Descending helix** goes down round a circle at the Ramp angle. On a ring or a spiral the arcs turn with the part, in the plane of the cut at the ring's X: the tool comes down onto the cut and rises from it while the part turns, so the arcs never run along the part. A pass that is a single point is entered by a plunge instead, and a note names it. |
| Ramp angle | 3° | The slope of a ramp or helix entry, measured along the path the tool's tip really takes, above 0 and at most 89°. It sets the depth taken per millimetre of travel: a steeper angle goes down sooner and gives a shorter ramp, while each traverse of a back-and-forth ramp stays no deeper than the Largest depth per traverse. Ramp and helix use the same angle. |
| Plunge where no ramp fits | on for new operations, off for operations saved without it | Some passes have no room for a ramp: a single point (a roughing layer that only touches the part's tip, for example), a pass that starts with a stretch shorter than the shortest ramp (ten times the tolerance, never more than the tool radius), a ring or spiral near the rotary axis whose ramp would take more than 10 turns even at the Maximum ramp angle, or a pass that starts on the rotary axis of a part whose section does not surround the axis (a crankshaft's pin, say), where lowering the tool while the part turns would cut the part. With this on, the tool plunges straight into such a pass instead of refusing the operation. A plunge takes the whole descent in one move on the tool's end, so its depth per traverse is that whole descent; a note names each such pass, why, and how deep the plunge goes. A pass with room for a ramp is always ramped. The tool must be able to plunge (centre cutting). Only for ramp entry. Saved projects keep this setting: only its name changed, from **Allow single-point plunge**. |
| Back-and-forth ramp | off | No longer has an effect: shown only where an operation saved by an earlier version has it on. Every ramp now follows the pass's own path. |
| Steeper ramp near the axis | on for new operations, off for operations saved without it | Near the rotary axis a ramp round a ring, or back and forth over a spiral, needs many turns' length. With this on, a ring or spiral ramp that would need more than 10 turns at the Ramp angle uses a steeper angle, just enough to fit in 10 turns, never steeper than the Maximum ramp angle. A steeper angle takes more depth per millimetre of travel, and round a ring more depth per traverse: a heavier ramp in place of a plunge or a refusal. Lines are not affected. Only for ramp entry. |
| Maximum ramp angle | 15° | The steepest angle the steeper ramp near the axis may use, at most 45°, and so the most depth per millimetre of travel it may take there. It is also the steepest a **Limit tool load** layer of a finishing operation may go down into uncut material where the stock falls, whatever the Entry. |
| Largest depth per traverse | 0 mm | The deepest a ramp goes in one pass over the same place. A back-and-forth ramp (over a line, a partial ring or a spiral) keeps its legs short enough, at the same Ramp angle, and takes more of them instead. A whole ring whose one turn round itself would go deeper is ramped back and forth over itself in the same way. 0 uses the tool's cutting radius, and a larger value is held to it. A descent on the rotary axis is not held to it; the note gives its depth. Above 0 it also holds the straight feed down to the ramp's start, where the tool's edge may cut stock standing beside it: the ramp then starts higher. At 0 that feed is not limited. Only for ramp entry. |
| Plunge to remove face nubs | off | Roughing only. Use this where the part comes to a point near the rotary axis (a pointed or tapering end, or a pin) with stock beyond it. There, roughing in rings narrows the stock round the axis to a nub no wider than the Face nub diameter, with nothing of the part inside it; with this on, the tool plunges at the axis while the part turns, to remove the nub, instead of ramping round ever smaller rings. It has no effect anywhere else. On a flat free end roughing makes no rings near the axis: face that end with a Facing operation with the **Unheld end** shape before roughing. Only with Entry Ramp. The tool must be able to plunge (centre cutting), and it cuts with its full width. |
| Face nub diameter | 0 mm | The widest nub that is plunged; 0 uses the tool's cutting diameter, and a larger value is held to it. |
| Helix diameter | 0.75 | The diameter of the helix entry, as a fraction of the tool's diameter. |
| Lead radius | 0 mm | The radius of the lead arcs; 0 uses the tool's radius. |
| Limit tip depth | off | Keeps the tool tip at or above the **Lowest tip Z**. See [Limiting how low the tool tip goes](#limiting-how-low-the-tool-tip-goes). |
| Lowest tip Z | 0 mm | The lowest point the tool tip may reach while **Limit tip depth** is on, in machine Z from the rotary axis: 0 is the height of the axis, a negative value is below it. |

**Entries beside a selection.** On a STEP part, when an operation cuts only the faces in **Cut on**, a **Tangent arc** or **Descending helix** entry is also checked against the part's other faces that it comes near. If it would cut into one, the operation is not made, and the message names the face and says what to do: set **Entry** to **Plunge** or **Straight ramp**, or use a smaller **Lead radius** or **Helix diameter**. Where the operation's own passes already cut into that face, the message says so, and the fix is to change the selection or the stock to leave so that the passes keep clear of it. Swarf has its own check of the faces next to its face set. Selections on an STL part are not checked this way.

**Where the entry settings are.** Entry, Ramp angle and Plunge where no ramp fits are in the **Entry, links and retract** section. The other entry settings (Steeper ramp near the axis, Maximum ramp angle, Largest depth per traverse, Plunge to remove face nubs, Face nub diameter, Helix diameter and Lead radius) are under **Advanced**: most operations leave them as they are.

**A flat free end.** Where the part ends in a flat face square to the rotary axis with stock beyond it, a Facing operation with the **Unheld end** shape before roughing removes the stock past the end across Y, so roughing leaves no nub round the axis there.

The entry defaults are starting values that have not been checked on a machine. A tool that is not centre-cutting cannot plunge: choose ramp or helix entry, or say on the tool that it can plunge.

**How a ramp follows the pass.** A ramp starts the approach distance above the highest stock under the tool over the stretch of the pass it uses, and descends at no more than the ramp angle to the pass's first cut point, where the pass is cut unchanged. On a pass that starts along a line it goes back and forth over the start of the line, ending at the first cut point. On a whole ring it goes round the ring before its first point, the part turning the same way as the pass, where one turn round the ring goes down no more than the depth per traverse allows (below); on a larger ring it goes back and forth over the ring itself instead, the part turning back and forth with it during the entry only. On any other pass that turns the part, a spiral, a part of a ring, or a pass that turns along a blade or a face, it goes back and forth over the start of the pass, the part turning back and forth with it during the entry only; it never goes round the part where the pass does not cut. Because it stays over the pass's own path, it keeps clear of the part, a held region, tabs and the next ring as the pass does. It enters the first line or ring with the full width of the tool, as the pass cuts it.

**When a pass has no ramp.** Where the next pass starts close to where the last one ended and the tool can go there in the cut, it does, and the pass needs no ramp; see **Links between passes** in [Settings some strategies share](#settings-some-strategies-share).

**What a ramp counts as stock.** The stock under a ramp is the stock the operation starts from (what the earlier operations in the setup left, or the setup's stock when nothing came before), less what the operation's own earlier passes have already cut. So a pass that adaptive spacing adds between two passes already cut, where only a small ridge of material is left, starts its ramp just above that ridge, not above the top of the stock, and its ramp is short. Only material the tool's cutting part certainly went through is counted as cut, so a ramp may start higher than it needs to, never inside material. Even a strip of stock left between two cuts, narrower than anything else would find, is taken into account: where the earlier passes might have left one under the tool, the ramp starts above it. This holds whether the operation starts from the setup's stock or from what an earlier operation left.

**Stock beside the ramp, and further along.** Stock counts as under the tool where it comes within three quarters of the tool's radius of its axis. What only the outer quarter meets, such as the skin roughing leaves on a shoulder beside the pass, or the wall of a slot the layer above cut, does not raise the ramp. The rapid down still stops the approach distance above everything the tool's whole width could touch, and from there the tool is fed straight down to the ramp's start at the plunge feed, its edge cutting any such skin on the way. A thicker skin counts as under the tool, and the ramp starts above it. So does stock that is only at the tool's edge where the pass starts, if the pass runs into it within the tool's radius. Where the pass stays clear of what its edge touches, there is nothing to ramp into and the tool is fed straight down. That feed takes the skin in one move, however tall it is. To limit it, set **Largest depth per traverse** above 0: the ramp then starts high enough that neither the feed nor the ramp's first pass along it cuts deeper than that into what the tool's edge meets, and a pass with nothing but such a skin beside it is ramped too. The ramps are longer, most of all beside tall walls: where the program cannot tell a wall an earlier layer cut from a skin at the tool's edge, it takes it as a skin. Where the stock stands higher further along the pass, the ramp's legs stop short of it, as long as they stay at least the tool radius long; the pass then meets that stock as it cuts, as it would after a plunge.

Plunge, Tangent arc and Descending helix entries, and the links between passes, are measured against the stock the operation starts from, as before.

**How a ramp manages the tool's load.** A ramp is fed at the plunge feed. Two figures describe its load: the **Ramp angle**, its slope along the path the tool's tip really takes over the part, and the **depth per traverse**, how far it goes down in one pass over the same place. Its length is never shortened: it is the descent divided by the tangent of the angle. The program holds these bounds, which no setting changes except where named:

- The depth per traverse is at most the tool radius on every ramp off the rotary axis, or the **Largest depth per traverse** where that is smaller; on a spiral it is also at most one turn of a ramp round the part. On a back-and-forth ramp (over a line, a partial ring or a spiral) the legs are kept short enough, and the ramp takes more of them instead. A whole ring whose one turn round itself would go deeper (one turn takes 2π · r · tan of the angle, so a large ring at its distance r from the axis) is ramped back and forth over itself the same way, at the same Ramp angle.
- Legs are at least the tool radius long where the path and the depth per traverse allow.
- The shortest stretch a ramp goes back and forth over is ten path tolerances, never more than the tool radius. A pass that starts with a shorter stretch has no room for a ramp.
- A ramp round a ring, or back and forth over a spiral, takes at most 10 turns, or 10 turns' length. More is refused unless **Steeper ramp near the axis** fits it.

A descent on the rotary axis, where a pass starts at the end of the part, is not held to these bounds: it goes down while the part turns, its depth per turn can be more than the tool radius, and it counts in the note's deepest depth per traverse. A plunge takes the whole descent in one move, so its depth per traverse is the whole descent. A note gives each operation's Ramp angle, the most legs or turns, the deepest depth per traverse and, for the deepest back-and-forth ramp, which bound held it (the tool radius, one turn round the part or the Largest depth per traverse setting), so you can judge the load before you run the program. Where even the Maximum ramp angle does not fit a ramp in 10 turns, the pass is plunged if **Plunge where no ramp fits** is on, or Plunge or Helix is the way in. Check the program before running it on a machine.

### Limiting how low the tool tip goes

A long or tapered tool can reach down beside the part with its tip far below the rotary axis: beside a thin fin or blade, past a steep shoulder, or where its tapered side rests on an edge with nothing under the tip. A tapered ball of 4° half angle drops about 14 mm for each millimetre it sits beside an edge, so the tip can end up 20 mm or more below the axis, with the whole tapered side in the cut and the collet close to the stock. Nothing cuts into the part there, so the path is made.

**Limit tip depth** (in the **Advanced** section of every operation; off by default) stops this. With it on, wherever a pass would take the tip below the **Lowest tip Z**, the tool is lifted to that height. Where its tapered or straight side was doing the cutting, the tool also moves sideways as it rises, sliding along that side, so the side keeps cutting the same surface in the same pass: a 4° taper lifted 20 mm moves about 1.4 mm sideways. Each such place, and each move to and from it, is checked clear of the part; where a check fails, the tool is only lifted there. In swarf the side cuts a whole line of the wall at each position: the tool keeps cutting the part of that line it can still reach, and the lowest part, which the lifted side no longer reaches, is left and listed in the warning. The **Lowest tip Z** is measured in machine Z from the rotary axis, so it reads the same at every A: with round stock of radius R and a tool sticking out S from the collet, a Lowest tip Z of R − S plus a margin keeps the end of the stick-out above the stock.

Where the tip itself was doing the cutting (its ball, its corner radius or its flat end), no sideways move keeps that surface, so the tool is only lifted. That never cuts into the part, because the tool only moves away from where it touched and no tool gets narrower going up, but it leaves material. A **Lowest tip** warning lists where: each area with its X range, its A, its size and the most it leaves along the tool axis, and the viewport marks those areas. Finish them with another operation or tool, or lower the limit, and check them in the simulation before you run the program. With the setting off, an operation's program is exactly as it was before the setting existed.

The limit keeps the tip higher; it does not check the holder or the collet. Check the program in the simulation and on the machine as always.

When a required value is empty and no cutting data fills it, the operation cannot be generated, and the message says why: the setup has no stock material, the tool has no cutting data for that material, or the operation has no tool.

## Geometry: the surfaces an operation works on

Selection sets are named groups of faces, triangles or edges, made in **Selection sets**. The Geometry section puts them in four roles. With nothing in **Cut on**, the operation cuts the whole part, except Swarf (flank) machining and Face flow finishing: they cut only the faces you choose, so with no face set in **Cut on** they are not generated, and the message says so ("swarf needs a face set: ..." or "Face-flow finishing needs a face set: ..."). The Geometry section's first line says which applies to the operation's strategy.

Cut on
: The operation cuts only on these surfaces.

Contain within
: The tool may cut only inside the window of X and angle that this set spans.

Avoid
: These surfaces are never cut; the tool may pass over them.

Check
: The tool must not touch these surfaces.

Each set in a role has a line of its own under the role, with its colour, its name and **×** to take it out of the role; **Add a set…** on the role's line puts another set in it. For each set in **Avoid** or **Check**, the strategies that take selections (rotary roughing, helical, axial, indexed, simultaneous and face flow finishing, and swarf) offer three choices, just under the set's name:

Cut short
: Where the tool would break the set, the pass stops short of it and starts again after it. In rotary roughing, on a Check set, the tool is instead lifted to stay the stock to leave above the set, and the material over it is still roughed. In swarf, the tool is first lifted up the face it cuts by the least that keeps it off the set, leaving a strip of that width uncut.

Warn only
: The path is kept where the tool would break the set: the tool is not kept clear of it. A warning says how far along the path it breaks the set. On a **Check** set it is a warning to acknowledge, since a check set often stands for a clamp. It samples the path and can miss a narrow set, so no warning does not show that the tool is clear.

Ignore
: The set limits nothing. Its name is greyed and struck through in the Geometry section, and when the operation is generated, Results says so in a note.

Swarf also has two choices for a set in **Contain within**: **Limits the pass** (cut only the rulings that lie wholly inside the boundary) and **Limits the tip** (raise the tool tip so the bottom of the flank stops where a ruling enters the boundary).

The Geometry section also warns when a set cannot be used by this strategy on this part, or when a set reaches a [held region](../glossary.md#held-region) or a tab, with **Show in view** and **Edit workholding**. On a mesh part, a strategy that ignores selections cannot be generated while it has selection sets: take them out of the operation.

## Settings some strategies share

Extend past the stock
: **Neither end**, **Both ends**, **Start end** or **Far end**. Carries the passes past the chosen ends of the stock, so the tool leaves no thin skin at the stock's edge. The start end is the low X end. An end held by the chuck cannot be extended past. Rotary roughing, facing, and helical, axial and indexed finishing. On helical finishing the passes carry on past the part in their own motion: the spiral at its pitch, or rings at the ring spacing joined by the operation's **Steps between rings**, so the stock past the part's end is cut all round. That takes as many extra turns at each end as the pitch fits into the distance from the part's end to the extended end, which can be many turns at a fine pitch; the operation's note gives the turns and the length of path added.

: Past the part's end the passes run on at the height of the pass's last point; they do not go down to the rotary axis. Where the part's end is narrower than the tool can follow, such as a point or a dome, a core of stock that wide stays past the end. **Face free ends** (on by default) takes that end down to the axis. It gives a **Part cut free** warning about stock past the end only where some stock lies more than the tool's radius (plus 0.1 mm) beyond the end's ring, with no held region past it: that stock can come free and be thrown. That warning is information to read; it needs no acknowledgement. A point whose ring lies within the tool's radius of the stock's end, such as the tutorial's finial with its 1 mm of bar past the point, has none of that stock to check, so it gives no such warning, with or without the Rough operation. The warning about the part itself, given when no held region on its side holds it, is the one to acknowledge; in the tutorial the chuck holds the part, so it is not given. A Facing operation with the **Unheld end** shape also removes the stock past the end. Even then a blunt nub can stay at a point, about as wide as the core and about 1 mm long, unless **Finish to a point** is on. The simulation measures the material left on the part's surface, so its figures do not count stock past the part's end: look at the cut stock in the view.

Steps between rings
: With **Passes** set to **Rings**: **Sharp** steps along the part with A held still, a square corner at each end of the step; **Blended**, the default for new operations, moves to the next ring while A turns on by **Blend over** (default 45°, more than 0 and at most 180), so the tool eases across instead of turning into the uncut wall. Blended keeps the load nearer the stepover and makes each ring's path a little longer (about an eighth at 45°). An operation saved before this setting keeps sharp steps. Rotary roughing (continuous, around the part), round facing, helical finishing, rest machining, simultaneous finishing (spiral pattern), and face flow finishing on a face that closes round on itself. Beside a held region the rings start on a whole ring at the edge of the region the tool must keep out of.

Distance past the stock
: How far past the edge of the stock the near side of the tool goes, from 0 up to the tool's diameter. It starts at a tenth of the tool's diameter, rounded to 0.05 mm, at least 0.1 mm. A distance that takes the path beyond the machine's travel is refused.

Adaptive spacing
: On by default. Spaces the passes by the material they leave: the stepover is the widest spacing, and passes are added where more than the **Allowed excess** (default 0.01 mm) would stand between them. They are never closer than **Smallest spacing** (default 0.01 mm). Rotary roughing when its passes run along the axis, flat facing, helical, axial and indexed finishing, and simultaneous finishing with the axial pattern. See [adaptive spacing](../glossary.md#adaptive-spacing) and [Partial paths](#a-partial-path-must-be-acknowledged).

Adaptive work limit
: With **Adaptive spacing** on, in the **Advanced** section. The most geometry queries adaptive spacing may make for the operation, from 1,000,000 (the default) to 1,000,000,000. A geometry query is one drop of the tool onto the part, or one ray. Where the limit is met, the path made so far is kept as a [partial path](#a-partial-path-must-be-acknowledged). A higher limit lets adaptive spacing check and add passes in more places, but takes longer, roughly in proportion. The points and passes it may make rise in step, up to 100,000,000 points. Where the most the operation could need at the limit is more than [a toolpath job may use](settings.md#the-settings-dialog), a line under the field says so; a job that would need more is stopped with an error and nothing is made for that operation. The same limit always gives the same program.

Scallop height
: On helical and axial finishing with **Adaptive spacing** off: the largest cusp between passes for a ball-end or bull-nose tool. The passes are as close as the smaller of this and the stepover needs. 0 turns it off. With **Adaptive spacing** on, the same field is **Allowed excess**.

Exact STEP surface contact
: Only on a STEP part, in the **Advanced** section. Drops the tool on the part's exact surfaces instead of the triangles made from them. The tool then sits closer to the true surface, but generation takes longer. On by default for helical, indexed and simultaneous finishing and rest machining, where it usually costs little (simultaneous finishing on a part with many curved faces, such as a propeller, can take a few times as long with it on); off for axial finishing and pencil clean-up, where it is much slower. It does not change which corners or areas an operation cuts. Where the side of a flat end mill or another tool with a flat or tapered tip lies exactly on an edge of the part, such as beside a shoulder or at the part's end, the tool rests on that edge, where it first touches the part. Its tooltip gives the times measured on test parts. Some tool shapes always use the triangles, and a line under the field says so.

Links between passes
: **Retract to the clearance**, or **Stay low where clear**, the default for new operations: links stay the approach distance above the stock where the whole link is clear of the stock, the held regions and the part. Where the stock is what earlier operations left, or the setup's own stock, it is checked under the tool's whole path along the link, so even a thin piece of left-over stock beside the tool's centre keeps the link above it. Where the next pass starts within about four tool radii of where the last ended, the link is one straight move at the cutting feed with no lift, if it is checked clear of the part, meets no more stock than the two passes it joins do near it, and is not over a held region; a note says how many links did. A pass reached that way needs no entry, so with Entry **Ramp** or **Descending helix** it has no ramp; such a link goes down no more steeply than the ramp angle. With **Tangent arc** every pass keeps its own arc in, so its links lift. A move that cannot be shown clear of the part lifts instead, which can happen beside a steep wall that turns with the part; once the links that could not be shown clear outnumber those that stayed down by more than 16, the rest of the operation lifts. Rotary roughing links its passes the same way. A link that cannot stay low retracts, and a note says how many did. Facing (end and box shapes), helical, axial, indexed and simultaneous finishing, and rest machining.

Pass order
: **By region**, the default for new operations, cuts the turns at end faces and the passes on hidden surfaces next to the passes of their region; **After main passes** cuts them after all the main passes. The same surface is cut either way. With **By region** and **Links between passes** on **Stay low where clear**, such a pass is cut from within the main passes wherever the tool can stay down: the tool leaves the main pass as it comes by, cuts the extra pass and goes on along the main pass from about where it left, with no lift. For this a turn may start at another place on itself, a pass on a hidden surface may be cut from its other end (not with a **Lead angle**, which leans the tool the way it travels), and a few millimetres of the main pass may be cut twice. Two such passes beside each other may be cut as a pair, down one and back along the other. A note says how many passes were cut this way. The others go next to their region, each with a lift. With Entry **Tangent arc** all of them do, because every pass keeps its own arc in and out. If the **Entry** then has no room somewhere, such as a helix beside a wall or a ramp so short that the tool would plunge, or **Limit tool load** would need too many points, the operation is made again with fewer such passes, or with none and a note that says why; this takes longer to generate. Helical and simultaneous finishing, and rest machining.

Finish to a point
: On for a new operation; off for one saved before it existed, which keeps its program. Helical, axial and indexed finishing. Where the part ends in a point inside the stock (narrower than the tool at its end, such as the tutorial's finial), the finish carries on past the end, following the part down, until the tool reaches the rotary axis: a ball's centre on the axis, one tool radius past the point. Where the end is narrower than the tool but not on the axis, whole turns at that place take the tool down by the **Stepdown** to the axis. This cuts the part free of the stock past the point, so a **Part cut free** warning says so, and the part's own one is to acknowledge unless a held region on the part's side holds it. Where **Face free ends** also acts at that end, its turns are cut first. A point beside a tab or inside a held region is not cut to. With **Adaptive spacing** on, the material left past the point is measured too, and passes are added there where they are needed. **Extend past the stock** is unchanged.

Face free ends
: On by default. At each end face of the part with nothing beyond it, the tool steps down beside the face by the **Stepdown**, so the face keeps only the stock to leave. Helical and axial finishing, and rest machining. Where the end reaches round the rotary axis, the tool turns once round the axis in each layer, down to the axis. Where it does not, such as the end of a pin off the axis or of a crankshaft's web, the tool goes down beside it in arcs over the angles where the face is, each layer's arc within the one above it, down to the end's nearest point to the axis; where the face is at every angle of a layer, a whole turn is cut. An end that leans, not square to the rotary axis, is not faced: a warning says so and names a Facing operation to face it. See [A free end deeper than the flutes](#a-free-end-deeper-than-the-flutes).

Cutting direction
: **Climb** by default; **Conventional** and **Meander** are the others. Which way the tool cuts the arcs at an end that does not reach round the rotary axis: Climb and Conventional cut every arc the same way relative to the end face and the spindle, and Meander alternates them. Whole turns keep the strategy's own direction. Helical and axial finishing, and rest machining.

Finishing layers, Finish allowance, Stepdown
: **Finishing layers** (off by default) cuts in layers the **Stepdown** apart along the tool axis, the last on the finished surface. The layers stop **Finish allowance** (default 0.1 mm, less than the stepdown) above the surface, and the final pass takes the rest. **Stepdown** comes from the tool's cutting data when it is not set, and is required with finishing layers on. Helical, axial and indexed finishing. The field is hidden while **Limit tool load** is on, as it is for a new operation: that setting then cuts deep stock in layers itself. Turn **Limit tool load** off to set **Finishing layers** yourself.

Limit tool load
: **Limit tool load** (on in a new operation; off in one saved before it existed, so its program does not change until you turn it on) keeps the cut within the operation's **Largest cut section** (see [Tool load and removal rate](../concepts/simulation.md#tool-load-and-removal-rate)) where the stock over a pass is deep. Before each pass it reads the stock over the pass at points a tenth of the tool's diameter apart, and finds the stretches where the stock is deeper than the limit allows: the limit divided by the width the pass cuts (its stepover, or the whole diameter where nothing beside it has been cut yet), on a pass along the part and on one that turns about the rotary axis alike. A stretch starts where the stock passes that depth and ends only where it falls below 80 % of it; stretches less than two tool diameters apart are joined; and the stretches of neighbouring passes are made to line up, so a pass between two relieved passes is relieved too. Over each stretch, helical, axial, indexed and simultaneous finishing first cut layers above the pass, the same number all along the stretch, each starting and ending one tool diameter beyond it and going back and forth without lifting; then the pass itself. The layers share out the stock at each point equally, so they follow its height: thicker where the stock is deep, thinner where it is shallow, and not above it, except that a layer rises up to a tenth of the tool's diameter before it reaches taller stock, and runs on level where there is no stock at all. On level stock a layer goes down into the material by a ramp no steeper than the **Ramp angle**. Where the stock falls, gradually or by a step, it goes down no steeper than the **Maximum ramp angle** (under **Advanced**), and comes straight down only through what is already cut. Where the layers would cross much shallow stock, roughing the part first is quicker. Rotary roughing cuts a layer there in two halves. A heavy stretch shorter than three tool diameters is cut as it is and named in a warning, so the path never pecks at a small heavy area; where roughing's halves are still too deep, a warning says where. **Face free ends**' turns and **Finish to a point**'s turns keep stepping down by the **Stepdown**; where that is deeper than the limit allows with the whole tool cutting, a warning says so and where. **Most points for layers** (shown with Limit tool load on; 4,000,000 by default, from 100,000 to 50,000,000) is the most toolpath points the layers may add to the operation: where the layers would need more, the operation stops with an error that names the settings to change, instead of using a great deal of memory. Raise it only if the computer has the memory to spare. A stretch so deep for the limit that it would need more than 10,000 layers is refused the same way, never cut in fewer, deeper layers. In simultaneous finishing with the **Thorough gouge check** on, the check proves each move of the layers as it proves the passes; a layer move it cannot prove clear of the part is left out, the layer breaking there, and a warning says how many and where the first is. The next layer or the pass itself then cuts that stock, so the load there may be above the limit. With the check off, each layer move is tested against the part at its ends and its middle instead, and one that would cut into it (over a pass under an overhang, where the part stands over the pass) is left out the same way, with the same warning. The feed does not change. With Limit tool load on, **Finishing layers** is not offered: Limit tool load decides the layers. The depths are read from the stock as it is before the operation or the pass, so the simulation's measure afterwards is the check; it does not make a cut acceptable for your tool and machine. Helical, axial, indexed and simultaneous finishing, and rotary roughing.

## Rotary roughing

Removes most of the material from the stock in layers, from the outside in. The part can turn continuously or be held at chosen angles. Use it before finishing, with a stock to leave for the finishing tool.

| Setting | Default | What it does |
| --- | --- | --- |
| Form | Continuous | **Continuous** layers turn A as the tool cuts; **Indexed** layers hold A at fixed positions (3+1). |
| Cut direction | Usual for the form | **Along the length of the part** runs passes along X; **Around the part** wraps them round the part. The usual is around for continuous, along for indexed. |
| Stepdown | from the tool's cutting data, else required | The depth of each layer. Layers are made equal. It cannot be more than the tool's flute length. |
| Index angle | 30° | Indexed form: the angle between positions of A. |
| Start angle | 0° | A at the first index position, or at the start of the helix. |
| Largest angle step | 5° | Continuous form: the most A may turn between two points of a layer. |
| Smallest cut | 0.15 mm | Material standing less than this above the tool is treated as air. Keep it at least the simulation's cell size (0.1 mm by default). |
| Passes | Spiral | Continuous form around the part: **Spiral**, one continuous spiral per layer, or **Rings**, one full turn at a time. |

It also has **Extend past the stock**, **Limit tool load**, and **Adaptive spacing** when its passes run along the axis.

## Facing

Prepares the stock: flat faces along it, a round diameter, the end opposite the held end, or chosen box sides. It ignores selections, and keeps off the held regions and tabs: beside a held region it faces only what the tool can reach, and says what it leaves (see below).

| Setting | Default | What it does |
| --- | --- | --- |
| Shape | Flat along stock | **Flat along stock**: a flat face at each angle listed. **Round**: the stock turned down to a cylinder. **Unheld end**: the end opposite the only held end. **Box sides**: chosen standard sides and extra faces at any angle. |
| Finished size | required | Flat: how far the face is from the rotary axis. Round: the diameter to turn down to. |
| Angles | 0 | Flat and round: the A positions to face at, in degrees, separated by commas, in cutting order. |
| Coverage extent | Whole stock | **Whole stock**, **Part only** (the part's outline), or **Part plus tabs**. Beside a held region the face stops where the whole tool keeps 0.5 mm clear of the grip. |
| Extent margin | 0 mm | Extra coverage beyond each edge of the coverage. For round it is **Axial margin**, at both ends. |
| Layer distribution | Full stepdown, shorter final pass | Box sides: full layers with a shorter last one, or **Equal stepdowns**. |
| Face +Z (A 0°), +Y (A 90°), −Z (A 180°), −Y (A 270°) | off | Box sides: the standard sides to face; **All four sides** ticks them all. For each, **part plus allowance** (on) sets the face from the part and its stock to leave; clear it to type a **plane offset**. |
| Arbitrary A faces | none | Box sides: more faces at any A, each with its offset, in your order. |
| Stepdown | from the tool's cutting data, else required | The depth of each layer. For the unheld end it is **Stepdown (band along the tool)**: the spacing of the bands the tool's flank cuts, at most the flute length. |
| Largest angle step, Start angle | 5°, 0° | As for rotary roughing. |
| Smallest cut | 0.15 mm | Flat and round: as for rotary roughing. |
| Passes | Spiral | Round: **Spiral** or **Rings**. |

For the unheld end, **Stepover** is labelled **Stepover (slice thickness along X)**: the thickness of each slice taken off the end, at most the tool's cutting diameter. Where there is room beside the stock, each band is entered from the air; where there is not, at the plunge feed. Facing also has **Extend past the stock** with **Also past the sides**, and flat facing has **Adaptive spacing**.

**Round between arcs.** Where Round cuts only part of a turn, as on box stock where only the corners stand above the finished size, the tool goes from one arc to the next above everything the setup turns (the stock, the part and the held regions, measured to the corner of their outline), plus the approach distance, before it turns the part. It then comes down to the next arc. Whole turns are linked as before.

**Round where the part stands above the finished size.** Where the part with its stock to leave stands further from the rotary axis than the finished radius, Round does not cut down to the finished size there: it leaves that stretch along X unfaced (a little wider, by the stock to leave and one stepover each side) and goes past it above the setup, as between arcs. A note on the operation (a note, not a warning) names the stretches and how far the part stands out, and what to change, for example: "round facing leaves X 29.662 to 38.318 and X 47.937 to 61.044 unfaced at the finished diameter of 22.000 mm: the part with its stock to leave stands up to 11.500 mm from the rotary axis there, above the finished radius of 11.000 mm, so the tool does not cut there. To face it all, set Finished size to at least 23.000 mm, or lower Stock to leave." Where a Finished size that faced it all would be no smaller than the bar itself, the note only says to lower **Stock to leave**. The rest of the face is finished and checked as usual.

Beside a held region, Round keeps its stock to leave from the part and its tabs, not from the held region: the tool already keeps 0.5 mm clear of the held region, so the ring beside it is cut.

**Beside a held region.** No part of the tool comes over a held region, or within 0.5 mm of it, while it cuts. Where the coverage you ask for reaches that far, Facing faces what the tool can reach and leaves the rest unfaced instead of refusing. A note on the operation (a note, not a warning) says where along X the face stops, why, and how much of the coverage is left, for example: "facing at A 0.000° stops short of the held start (X -1.000 to 7.000): no part of the tool comes within 0.500 mm of it, so the face is finished from X 7.500, and X -1.000 to 7.500 (8.500 mm along X) of the requested extent is left unfaced." The positions are measured from the work zero, as in every message, so a held region that starts before the work zero has a negative X. The view marks where each face stops. Box sides and round facing are finished up to the tool's edge. Flat facing counts its face finished only from where its passes along X reach the face: their rounded ends are not counted, and the stock to leave round the held region can lift them further from it, so it stops a little further away. To face what is left, shorten the held length or face it in a setup that holds the other end. Where nothing would be left to face, the operation is refused. The unheld end is not affected: it is faced from the end away from the grip.

On a STEP part, Facing takes the part's ends, outline and radius from its exact faces, not from the triangles made from them. A part with a face it cannot read exactly, such as a cone too steep to bound, is refused: "STEP part (operation '...'): Facing cannot bound this STEP part from its exact faces (...); use the part as an STL for this setup". Export the part from your CAD program as an STL file, import that, and choose it as the setup's part: Facing then works from the triangles, and the other setups can keep the STEP model. Its bounds may lie a little outside the part, never inside it: at most 0.0005 mm for flat, cylindrical, conical, spherical and toroidal faces. A face that is a free-form surface (a B-spline) is bounded by its control points, so where the part's furthest point lies on one, Facing may stop a little short of it and leave that much more stock; the operation's notes give the figure. These figures are measured from each curved face's whole surface, and from the whole surface of a flat face whose edges have no exact curve; a flat face with exact edges is bounded from its edges. Where the part's furthest point lies on a trimmed curved face, or on a flat face whose edges have no exact curve, Facing may stop further short and leave more stock. On a STEP part, the stock of a **Bounding box** and the places of automatic tabs come from the triangles made from it, as they do everywhere else in the program, so the preview and the generated path agree.

**In the view.** Facing draws the faces, the extent and its margin, and where each face stops, with short labels that say what each number is measured from: "Face A 0°: 13.650 mm from axis" (the finished plane's distance from the rotary axis), "A 0° to A 180°: 27.300 mm apart" (the thickness between two opposite faces), "Margin: 0.500 mm past the edges" (only when the margin is not zero), and "Faced from X 7.500 (held start)" or "Faced up to X 68.000 (held end)" beside a grip; X is measured from the work zero. Until you generate, the outlines and labels are a draft, as a note on the operation says; once generated, the stop is marked where the cut stops. While a Facing operation is selected, only its labels are drawn. The legend of moves also has **Cutter sweep**, a diagram of the cutter's passes: it is hidden until you tick it there, in the **Show** menu or under **View > Toolpath moves**, it goes when the toolpaths are hidden, and the choice is kept on this computer. To hide some or all of them, use **Facing labels** in the view's **Show** menu (<kbd>V</kbd>) or **View > Facing labels**: **Faces** (End and Round labels among them), **Margin**, **Opposite faces** and **Stops beside a grip**. The outlines stay, and nothing else changes. The label beside **Show** names what is hidden, and **Show everything** in the **Show** menu shows it all again. The choice is kept on this computer for every project.

## Helical finishing

Follows the surface in a spiral round the part as the tool moves along it: a general finish for round shapes. Selections and gaps can split the spiral, and the tool may not reach tight inside corners.

| Setting | Default | What it does |
| --- | --- | --- |
| Rotation | Positive | Which way A turns as X increases. |
| Start angle | 0° | A at the lowest X of the part. |
| Largest angle step | 5° | The most A may turn between two points; points are added where the surface needs them. With **Finish to a point**, the turns down to the rotary axis past a point have at most 3600 points a turn (0.1° apart), however small this is. |
| Scallop height / Allowed excess | 0 / 0.01 mm | See [the shared settings](#settings-some-strategies-share). |
| Passes | Spiral | **Spiral** or **Rings** (one full turn at a time, at the start angle). |

Also: **Exact STEP surface contact** (on), **Extend past the stock**, **Face free ends**, **Finish to a point**, **Finishing layers**, **Limit tool load**, **Adaptive spacing**, **Pass order** and **Links between passes**.

## Axial finishing

Passes along the length of the part, turning it a small step between passes. Use it where marks along the part suit the job better than a spiral.

| Setting | Default | What it does |
| --- | --- | --- |
| Direction | Zig-zag | **Zig-zag** alternates the direction of each pass; **Climb** cuts every pass the same way. |
| Start angle | 0° | A of the first pass. |
| Scallop height / Allowed excess | 0 / 0.01 mm | See [the shared settings](#settings-some-strategies-share). |
| Largest step along X | 1 mm | The most X may advance between two points of a pass. |

Also: **Exact STEP surface contact** (off), **Links between passes**, **Extend past the stock**, **Face free ends**, **Finish to a point**, **Finishing layers**, **Limit tool load** and **Adaptive spacing**.

## Indexed finishing

Turns the part to each chosen angle, holds it still, and follows the surface along its length. It does not turn the part during a pass.

| Setting | Default | What it does |
| --- | --- | --- |
| Angles | empty | The A positions to cut at, in degrees, separated by commas, in cutting order (up to 720). Empty uses **Count**. |
| Count | 4 | How many equally spaced positions to cut at, from 1 to 720. |
| Start angle | 0° | A of the first equally spaced position. |
| Direction | Zig-zag | As for axial finishing. |
| Largest step along X | 1 mm | As for axial finishing. |

Also: **Exact STEP surface contact** (on), **Links between passes**, **Extend past the stock**, **Finish to a point**, **Finishing layers**, **Limit tool load** and **Adaptive spacing**. It has no Scallop height and no Face free ends.

## Simultaneous 4-axis finishing

Turns the part while the tool moves, so the tool meets the surface from different directions and stays close to the surface normal. Four axes cannot follow every surface direction; where it cannot follow the part it says so instead of cutting it badly. Surfaces a tool cannot reach from outside, such as the walls of a slot, get passes of their own where the main passes left more than the stock to leave and the ridge of the stepover; a note says how much of them the main passes had already finished. Also, a section of the part that is off the rotary axis, such as a crank pin, is driven round its own centre.

| Setting | Default | What it does |
| --- | --- | --- |
| Pattern | Spiral | **Spiral**: one helix round the axis, the stepover apart per turn. **Axial**: passes along the axis, the stepover apart at the part's largest radius. |
| Rotation | Positive | Which way A turns as X increases along a spiral. |
| Start angle | 0° | A at the start of the path. |
| Largest angle step | 5° | The most the path turns round the axis between two points. |
| Lead angle | 0° | From −30° to 30°. Leans the tool from the normal towards the direction of travel round the axis, for example to keep the centre of a ball, where it barely cuts, off the surface. Axial passes need 0. |
| Largest tilt | 10° | From 0° to 30°. How far the tool may lean away from the normal so that A turns smoothly. A larger value cuts with more of the tool's side. |
| Largest lean on hidden surfaces | 90° | From 0° to 90°. Where the tool is placed to reach a surface a straight approach cannot see, every 0.2 mm along each pass, it aims at the normal plus the lead and leans from that as little as the part lets it, never more than this angle from the normal itself; between those places the tool axis turns evenly. 0 keeps it on the normal there and also holds back the lead. Anything that needs more is left uncut and listed in a warning. |
| Passes | Spiral | Spiral pattern: **Spiral** or **Rings**. |
| Thorough gouge check | On in a new operation; off in one saved before it existed | In the **Advanced** section. See below. |

Also: **Exact STEP surface contact** (on), **Pass order**, **Links between passes** and **Limit tool load** (see [Settings some strategies share](#settings-some-strategies-share)), and with the axial pattern **Adaptive spacing**. It has no Extend past the stock.

**Sharp edges.** Where the surface turns sharply, such as at the tip of a blade or the edge of a square bar, the tool rolls round the edge: it stays touching the edge while its lean turns from one face's normal to the other's, and moves along the edge in small steps, so the edge is finished instead of jumped across. With a ball end, the tool's axis follows the normal of the surface where the ball touches it; on a STEP part, where the ball touches an edge, it follows the direction from that point to the ball's centre. Programs for simultaneous finishing from earlier versions differ a little from those made now, also on smooth parts and for saved operations, because each tool position is placed this way. On surfaces a straight approach cannot see, the tool is placed touching the point it finishes, as before. Where no place for the tool is found between the two sides of an edge, the move across it is split where the tool, lowered at the middle of the move, touches the part, with the **Thorough gouge check** on or off, so the edge is not cut across in one straight move. Check the edges in the simulation before running the program.

**Where a pin meets a face across the axis.** On a STEP part with a ball end, such as at the pins of a crankshaft, the ball rests in the notch between the pin and the face, and the direction the tool should point in can jump there. A short stretch of a face that slopes more than 60° along the axis does not steer the tool, and A turns quickly only where the direction jumps. In such a notch the lean can still be more than **Largest tilt**: the operation's note gives the largest tilt used, and a warning says how much material some moves may leave. See the [crankshaft example](../examples/simultaneous-finishing.md), and check those places in the simulation.

**Inside corners and faces across the axis: a bladed disk.** The tool is always square to the rotary axis, so it reaches a face that lies across the axis only with the side of its tip, and it cannot finish an inside corner sharper than its own radius. On a bladed disk (a blisk), such as the [blisk example](../examples/selection-sets.md), simultaneous finishing finishes the blades, their tips and the hub, but where the blades meet the flat face of the disc a 3 mm tool leaves about 2.5 mm of material in the corner, and the narrow gaps between the blades near the disc and near the free end stay uncut. The program says so: an **Unreached areas** warning lists each place it cannot reach ("... too narrow for this 3.000 mm tool, or deeper than its flutes or shank allow"), and the simulation's **Most material left** points at the root corner. To finish those places, add operations after it: [face-flow finishing](#face-flow-finishing) on the face across the axis, as in the [face-flow example](../examples/faceflow.md), and [swarf machining](#swarf-flank-machining) along the blade root, as in the [swarf example](../examples/swarf.md), or a smaller tool with [rest machining](#rest-machining). Then check the corner in the simulation before running the program.

**Thorough gouge check.** A new simultaneous finishing operation has it on; an operation saved before the check existed keeps it off until you turn it on (its program can still change where a move cut across a sharp edge, as described under **Sharp edges** above). Off, simultaneous finishing places the tool touching the surface at each point of a pass and checks each move at points along it; between those points nothing is checked, so a narrow feature, a sharp edge or a move from one surface to another between them can be cut into. On, it checks every move along its whole length, for the whole cutting part; a wider shank is checked at the tested points. It checks to within the tolerance. The tolerance is measured into the part, along each face's normal. Beside a sharp edge, a point of the tool can come a little nearer the surface than that: on a test part, 0.0107 mm with a tolerance of 0.01 mm. On a STEP part it also changes where the tool rests: any tool except a ball end that **Exact STEP surface contact** places on the exact faces rests on the part's surface refined to within a third of the tolerance of its exact faces (about 0.003 mm at the default 0.01 mm), the surface the check measures, rather than on the import's coarser one. So with a flat end or bull nose the tool rests close to the exact faces, not exactly on them. Where refining reaches its limits before every part of the surface is that close (on a very large or detailed part), a note in the operation's messages says how close the refined surface came: there the tool may rest up to that far from the exact faces, and the check allows for it. This holds with a selection set in **Geometry** too (the surfaces to machine, a boundary, **Avoid** or **Check**): the set is made from the exact faces it selects, so a point where the tool rests on a selected face counts as on it, and one on an **Avoid** face counts as on that face. A place it finds cut deeper is left uncut and listed as a gouge, with about how deep. A place it cannot show to stay within the tolerance is left uncut and listed as such, with no depth. A wall thinner than a quarter more than the tolerance is listed on its own, as too thin to prove. Where it can prove no move at all, nothing is cut and the operation stops with a message that says why. The command line's `--thorough-gouge-check` turns it on for one run of `regenerate` or `simulate` without saving it. Either way, check the toolpath and run the simulation before running the program: the simulation shows an overcut only beyond one cell (0.1 mm by default), much more than this check's tolerance.

It sits under **Exact STEP surface contact**, and the two do different things: the contact setting says where the tool rests at each point (on a STEP part's exact faces or on the triangles made from them), and this check says how the moves between those points are checked. Any of the four combinations can be chosen; the check measures a STEP part on its triangles, refined until each is within a quarter of the tolerance of the part, whichever contact is set.

With the check on, generation takes somewhat longer, and how much depends on the tool and the part. A move the check cannot show to stay within the tolerance is looked at again more closely, which is most of the added time, and it happens most with a tool with a flat bottom beside a wall, on surfaces a straight approach cannot see. On a STEP part, curved faces meeting at sharp edges add time, and places there are more often listed as not shown. What was measured on test parts, against the same operation with the check off:

| Tool | Extra time with the check on | Places listed as not shown |
| --- | --- | --- |
| Ball end | measured at 1.2 times on one test part made of triangles (STL) and 1.2 times on one STEP part; 3.6 times on a bladed disk read from a STEP file | 6 on the STEP part, where curved faces meet at sharp edges; no cut deeper than the tolerance was found in any of them |
| Flat end | measured at 1.8 times on one test part with surfaces hidden from a straight approach, made of triangles (STL), 1.1 times on a simpler one, and 1.3 times on one STEP part; 14 times on a bladed disk read from a STEP file, where it can add ten minutes | 3 areas on the STEP part, and 10 hidden areas it cannot reach |
| Bull nose | not measured | not measured |
| Tapered ball | not measured | not measured |
| V-bit, chamfer | not measured | not measured |
| A custom profile | not measured; a profile that is not convex is checked as its convex hull, so places it would clear can be listed | not measured |

## Rest machining

Uses the stock left by earlier operations in the same setup to find and cut what remains, for example with a smaller tool in inside corners. The remaining material comes from the stock simulation. It ignores selections. If no earlier operation in the setup has cut, the setup's whole stock counts as material left.

| Setting | Default | What it does |
| --- | --- | --- |
| Smallest material to clean | 0.15 mm | Material thinner than this above the part is taken as clean. Keep it above one and a half simulation cells. |
| Rotation, Start angle | Positive, 0° | As for helical finishing. |
| Largest angle step | 2° | The most A may turn between two points. |
| Passes | Spiral | **Spiral** or **Rings**. Either way only the places with material left are cut. |

Also: **Exact STEP surface contact** (on), **Face free ends**, **Stepdown**, **Pass order** and **Links between passes**.

## Pencil clean-up

Follows sharp inside corners to remove ridges left by other finishing operations. Use it as a final clean-up, not to cut large areas. It does not cover every inside corner. It ignores selections.

It cuts a stretch of a corner where material is left within reach of the tool as it rests there, and keeps the tool just clear of a wall it rests against. It does not cut a stretch shorter than **Shortest cut**, or a single point: a short dab is a plunge and a retract, not a cut along the corner. The operation's notes say how many stretches it left and where each starts, so you can check them in the simulation.

| Setting | Default | What it does |
| --- | --- | --- |
| Smallest material to clean | 0.15 mm | As for rest machining. |
| Crease angle | 30° | The smallest turn between two faces that counts as an inside corner. |
| Largest step | 0.5 mm | The furthest apart that points of the path are along the corner. |
| Shortest cut | **Tool diameter** for a new operation | Stretches of a corner shorter than this are not cut. A length in mm, or tick **Tool diameter** to use the operation's tool's diameter, which follows a change of tool (the field then shows the diameter it uses). Enter 0 to cut every stretch longer than a single point. An operation saved with a number keeps it. |

Also: **Exact STEP surface contact** (off).

## Face flow finishing

Finishes selected faces of a STEP model with passes that run along one edge of each face, the guide, and step across the face to the opposite side. The passes follow the face's shape rather than the machine's axes: for example the floor between the blades of a blisk. Where the two sides differ in length, the passes blend between them. It always uses the exact faces.

In its Geometry section, **Cut on** has two rows:

Cut on
: The faces to cut, each with passes along its guide. Only face sets can go here, and at least one is needed.

Guide edge
: The edges each face's passes run along. With none, each face starts from its longest side: the face's outline is split into sides where it turns by more than 30°, and the longest is the guide. The guide edges must be on the outline of the faces, joined end to end, and not the whole outline.

Each face is cut on its own, longest guide first, then the faces that share an edge with it. No pass crosses from one face to the next.

**Pattern** sets how a face's passes are laid out. **Along the guide** runs them along the guide and steps across the face, as above. **Follow the outline** runs them round the face's own edges, each pass a stepover inside the last, measured on the face, from the outline inwards: for a face with fingers, notches or holes, such as the rim of a blisk between its blades, where passes along a guide would break into many short pieces. **Automatic** follows the outline on a face whose shape would break the passes along its guide, and the guide everywhere else; the face's note says which it took ("is cut from its guide" or "follows its outline"). A face that closes round on itself keeps its rings where they go whole round it. Where some would break, as on the outside of a blisk where the blade tips run on from a band, Automatic cuts the band in rings, then each piece beyond it on its own, out along its edges and back and then down its middle, one piece after another round the rotary axis, and the note says so ("closes round on itself, so it is cut in ... rings round its band, then each of ... pieces beyond the band on its own"). A face with a piece that forks into two, or a short piece that one pass down its middle cannot reach all of, such as a lug wider round than it is long, is not cut this way: it follows its outline, and a note says why.

With a flat end or bull-nose tool, such a face's first ring or pass is the tool's flat radius in from an edge where the face turns down, so the middle of the tool stays on the face. A piece narrower than the flat end is cut in one pass down its middle, and a band narrower than it in one ring down its middle; a note names each, gives its width against the tool's, and says how far the tool reaches past each side of it.

Wherever a face's passes run the middle of the tool beyond the face's edge (more than the tolerance), a note for the face says on how many passes, how far at most and where; the tool still cuts the face with the part of its end that is over it. Check those passes in the simulation. A new operation starts with **Automatic**; an operation saved before this setting keeps **Along the guide**, so its program does not change.

A face that closes round on itself, such as the whole side of a cylinder or a cone, has no sides to step between: it is cut in rings round the face, from one end to the other. The guide is the longer end, or the end that holds the edges in **Guide edge**. Where the other end narrows to a point, such as the tip of a cone, the rings close on it. The edge along which such a face meets itself, its seam, cannot be the guide. A face with no end at all, such as a whole sphere or a whole ring, is not cut, and the message says so.

Rings never reverse: every ring runs the same way round, with **Climb** and **Conventional** the way that puts the uncut material on the side they ask for, and with **Meander** the guide's way (the face's note says so). With **Stay down between passes** on, the rings are joined as **Steps between rings** sets, as on the other ring strategies: **Sharp** steps one stepover along the seam with A held still, and the next ring starts on the seam; **Blended** moves on to the next ring while A turns on by **Blend over**, so each ring starts that much further round. Either way every ring is a whole turn, so no strip is left along the seam, and A only ever turns one way. An operation saved before this setting has sharp steps; a new one starts with Blended, 45°.

With **Stay down between passes** on, the tool goes from the end of one pass to the start of the next along the face instead of lifting: with **Meander** between passes along the guide, from one pass to the next when following the outline, and between rings as above. A new operation starts with it on; an operation saved before this setting keeps lifting, so its program does not change. Each step is a straight line across the face (a square corner at each end; A turns evenly over it) and is checked as the passes are. The tool lifts instead where a wall or another part of the model is in the way, where the step would leave the face or be longer than twice the stepover, where the tool would have to tilt more than **Maximum tilt**, or where the step would stray from the face by more than the tolerance.

A face that lies across the rotary axis, such as the flat end of a blisk's hub, can be reached only with the side of the tool's tip, as a wall is, because the tool is always square to the axis. Face flow cuts it that way: the tool rests beside the face, at most half the tolerance off it, wherever it can reach without coming down on something else, and a note names the face ("face 15 lies across the rotary axis: the tool can reach it only with the side of its tip, so the passes on it are cut that way."). Where the side of the tip cannot reach, for example within a tool radius of a floor beside the face, the face is left uncut and reported as an area not cut.

After all that, a cut from one lift to the next that is shorter than **Shortest cut** is left out. Nothing inside a longer cut is removed. Each cut left out is hatched on the part as an area not cut, and a warning lists where it is (X range, near which A), how long it was and why. Lower **Shortest cut** to keep it; 0 keeps every cut.

| Setting | Default | What it does |
| --- | --- | --- |
| Scallop height | 0 mm | The highest ridge left between passes for a ball-end or bull-nose tool; passes are put closer than the stepover where it needs it. 0 leaves the stepover alone. With other tool shapes it is ignored, and a note says so. |
| Cutting direction | Meander | **Meander** alternates the direction of the passes; **Climb** and **Conventional** cut every pass the same way relative to the uncut material. |
| Lead angle | 0° | From −30° to 30°. How far the tool leans from the normal towards the travel round the axis. Passes along the axis cannot lean. |
| Maximum tilt | 5° | From 0° to 30°. How far the tool may leave its leaned direction to smooth the turning of the part. |
| Pattern | Automatic for a new operation | **Automatic**, **Along the guide** or **Follow the outline**; see above. An operation saved before this setting keeps Along the guide. |
| Stay down between passes | on for a new operation | Joins the passes along the face instead of lifting, where the way is clear; see above. An operation saved before this setting keeps lifting. |
| Steps between rings / Blend over | Blended, 45° for a new operation | On a face that closes round on itself only; see [Steps between rings](#settings-some-strategies-share). An operation saved before this setting has sharp steps. |
| Shortest cut | **Tool diameter** for a new operation | A cut from one lift to the next shorter than this is left out and reported; 0 keeps every cut. A length in mm, or tick **Tool diameter** to use the operation's tool's diameter, which follows a change of tool (the field then shows the diameter it uses). An operation saved before this setting keeps 0, every cut. |

The notes say how many passes cut on how many faces, and, for each face, its guide and how many passes were planned across it. Where the tool can reach no part of a planned pass, the face's note says how many of its passes cut, and that number is the one in the first note. Where a neighbouring face, such as a blade wall, is in the way of the tool, or the face is too narrow for it, that stretch is left uncut and a warning lists where (up to five places, then how many more). Check those places in the simulation.

## Edge and curve following

Moves the tool along the part's edges to cut lines, for engraving or carving. It follows lines rather than clearing areas.

| Setting | Default | What it does |
| --- | --- | --- |
| Mode | Engrave | **Engrave** cuts one line along each chain of edges; **Carve** cuts a band of the **Carve width**. |
| Depth | 0.2 mm | How far below the surface the tool tip goes, along the tool axis. |
| Line width | 0 mm | Above 0, the depth is the one at which the tool cuts this width (for a V-bit). |
| Depth per pass | 0 mm | The depth of each level; 0 cuts the whole depth at once. |
| Carve width | 0 mm | Carve only: the width of the band, centred on the chain. |
| Start | As stored | Where each chain starts: **As stored**, **Reversed**, at the **Lowest X** or **Highest X**, or **Nearest the start angle** (the **Start angle** setting). |
| Start angle | 0° | From −360° to 360°, measured from +Y towards +Z. |
| Crease angle | 30° | The smallest turn between two faces that makes a mesh edge one to follow. |
| Shortest chain | 0 mm | Chains shorter than this are not cut. A length in mm, or tick **Tool diameter** to use the operation's tool's diameter, which follows a change of tool. |
| Largest step | 0.5 mm | The furthest apart that points of the path are along a chain. |

## Swarf (flank) machining

Cuts selected wall faces, such as a blade, with the side of the tool. The wall can curve along its length, but must have straight lines (rulings) across its height for the side of the tool to follow. Put a face set of the walls in **Cut on**. Faces that are not ruled, or whose rulings run along the rotary axis, are refused, and the message names them.

Some faces make the tool cut into the surface by more than the tolerance. A warning then gives the depth and the place, and says which tool or tolerance would avoid it.

| Setting | Default | What it does |
| --- | --- | --- |
| Keep off the end faces | on | Stops each pass short of the faces that meet the ends of the face, such as a wall it stands against, by the least length that keeps the tool off them. That part of the face is left uncut, and the note says how much. Off, the pass runs to the ends, and any cut into those faces is warned of. Only the faces that share an edge with the face are checked. |
| Direction | Forward | Which way along the face the tool moves. |
| Tip extension | 0 mm | How far the tool tip reaches beyond the end of the ruling it sits at. A negative value pulls the tool up the face, leaving a strip that wide uncut. |
| Tip end | Automatic | Which end of the rulings the tip sits at: **Automatic** chooses the end with less tilt, then the one nearer the axis; **Reversed** takes the other. |
| Most material left | 0 (meaning 0.1 mm) | The most material the flank may leave anywhere on the face. More than the tolerance is reported; more than this refuses the face. |

**Keep off the end faces** checks the faces next to the face against the tool's cutting part only: the shank, the holder and the rest of the part are not checked. The swarf warnings each point at the setting to change. The three below are about a cut into a face next to the face, and are warnings to acknowledge:

- The tool cuts into a face along the ends of the rulings, such as a floor, by more than the tolerance: put that face in an avoid set on **Cut short**, or set a negative **Tip extension**.
- With **Keep off the end faces** off, the tool cuts into an end face: turn the setting on, or put the face in an avoid set on **Cut short**.
- With it on, the tool still reaches an end face between the points checked: put the face in an avoid set on **Cut short**, or use a tool with a smaller radius.

If no position along the face keeps the tool off its end faces, the face is refused: use a tool with a smaller radius, turn the setting off, or take the face out of the set.

**Entry on swarf.** A lead, or a helix, is also checked against the faces next to the face. It may cut such a face no deeper than the pass itself cuts it where the lead or helix joins the pass (a ball's end in the floor, for example, which is warned of as above); deeper, the operation is refused, naming the face and **Entry**. A lead-out at a pass that stops short of an end wall would run into that wall, so on such a face use **Plunge**, **Ramp** or **Helix**. A ramp follows the pass along the face, so it cuts no deeper than the pass. The comparison is made on samples of the faces, so a lead may cut up to about 0.09 times the tool's radius (at least 0.035 mm, and more on a very large face) deeper than the pass before it is refused. Each face is compared with the pass's own cut into that face only.

Each face's note says how far the tool's end reaches past the end of the rulings at the tip (its corner radius and the **Tip extension**), after any lift clear of an avoid or check set: that it is lifted at least that far all along the face, or how far it still reaches where it is lifted least. This is information; a cut into a face that remains is the warning above.

## Radial drilling

Drills holes into the side of the part, turning the part so each hole faces the tool. It finds the round holes in a STEP model. Use a drill that matches the hole.

| Setting | Default | What it does |
| --- | --- | --- |
| Peck depth | 0 mm | The deepest one peck goes; 0 drills each hole in one move. |
| Peck mode | Full retract | Between pecks the tool goes back to the retract height (**Full retract**), or backs out a short way (**Chip break**). |
| Chip-break retract | 0.5 mm | How far the tool backs out in **Chip break** mode. |
| Retract height | 2 mm | How far above the top of the hole the tool retracts to and starts feeding from. |
| Re-entry clearance | 0.5 mm | In **Full retract** mode, a rapid back into the hole stops this far above the last peck. |
| Through allowance | 0.5 mm | How far past the end of a through hole the tool's full diameter goes. |
| Blind hole depth | Full diameter | A blind hole is drilled until the **Full diameter**, or the **Tool tip**, reaches its depth. |
| Diameter tolerance | 0.1 mm | A hole is drilled only if its diameter is within this of the tool's. |
| Axis tolerance | 0.5° | A hole tilted more than this from the plane across the axis cannot be drilled on four axes and is left out. |

Holes left out are listed in the notes with the reason. If no hole can be drilled with the tool, the operation cannot be generated. The output has no canned drilling cycles.

## Checks on every operation

### Errors, warnings and notes

Errors
: The operation cannot be generated, and the message says why. Export is blocked while an operation is in error; turn it off to export the others.

Warnings
: The path was made, but something needs your attention. The export lists each one in the same words as Messages (for example "Tool load (operation 'Finish', tool '...'): ..."). Read them before you run the program.

Warnings to acknowledge
: A warning that may be a collision of the tool, its shank or its holder with the part, the stock, a tab or a held region. The operation's mark reads "Needs acknowledging: ...", Messages lists it first among the warnings, and the export writes nothing until you tick that you have read it (see [Possible collisions must be acknowledged](#possible-collisions-must-be-acknowledged)).

Information
: Notes about what the operation did, such as how many links stayed low.

### Flute length

For strategies that do not cut in layers, the program checks the written path against the stock in the tool's reach. Where the stock stands higher above the tool's tip than the tool's flutes are long, the shank may meet the stock. This is a warning to acknowledge, "Flute length (operation '...', tool '...'): ...", and the path is kept. It gives the depth and the place, and suggests a tool with longer flutes or roughing the part first in this setup. Where the tool tip goes more than 1 mm below the rotary axis and **Limit tip depth** is off, it also suggests turning that on (see [Limiting how low the tool tip goes](#limiting-how-low-the-tool-tip-goes)), and then, where the tool's stick-out is filled in, it also suggests a **Lowest tip Z**: the stock's radius less the stick-out, plus 2 mm. Where the strategy has **Finishing layers** and **Limit tool load** is off, it also suggests turning on **Finishing layers**; with **Limit tool load** on, the stock is already cut in layers and the field is hidden.

Rotary roughing, facing and finishing layers check their own **Stepdown** instead: a stepdown deeper than the flutes is an error.

### A free end deeper than the flutes

With **Face free ends** on, where the stock beside a free end is deeper than the tool's flutes, that end is not faced. It keeps what earlier operations left, the rest of the path is made, and a "Flute length" warning says so. This warning asks for no tick: no turn is cut at that end, so the tool does not go into the deep stock there. Use a tool with longer flutes, face the end with a Facing operation, or turn off **Face free ends**.

### Tabs

An operation is checked against the tabs it can reach. A tab shorter than the tool is wide gives a note, "Tab length (operation '...', tool '...'): ...", that says whether the tool is boxed in beside it, all round the turn or over part of it, or whether the part is narrower than the tab so that only a collar of stock may be left. It is information and asks for no tick. Use a smaller tool, or make the tab longer. A tab that does not meet the part holds nothing and is a warning with a tick of its own (see [Tabs](../concepts/tabs.md)). A tab that is not wholly in the head or tail zone, between a held region or the end of the stock and the part, is an error for the operations that can reach it. See [Tabs](../concepts/tabs.md).

### A partial path must be acknowledged

Where **Adaptive spacing** cannot confirm the material left between passes before it reaches its limits, it keeps the path made so far and warns that it is not complete. The warning names the limit it met. To finish the path, raise **Adaptive work limit**, which takes longer, or make it need fewer queries: a larger **Allowed excess** or **Smallest spacing**, or a smaller **Stepover**. Before it writes any G-code, the export asks you to tick "I accept the partial path made for this result: it is not complete, and I will check the surface before running the program". Without the tick it does not write the files.

### Possible collisions must be acknowledged

These warnings may be a collision, so the export asks you to tick "I have read the possible collisions listed for this result and will check them before running the program" before it writes any G-code. The tick is separate from the partial-path tick, and holds for these files only.

| Asks for the tick | Does not |
| --- | --- |
| The stock deeper than the tool's flutes along the written path (the [Flute length](#flute-length) warning) | A swarf overcut into the face it cuts |
| Swarf cutting into a face next to it | A cut into an avoid set |
| A check set the tool touches (**Warn only**) | The ring of stock left at a faced end |
| A part that can be cut free at a free end and thrown | A move beyond the machine's travel |
| A rapid move that goes deeper than one cell into the stock, found by the simulation | Areas simultaneous finishing could not reach |
| A safe cylinder that does not enclose the stock or the part, or is inside the minimum clearance | A shank wider than the cutting part, where the path is broken |
| A tool that may be too long to clear the workholding at the safe Z | A tab shorter than the tool is wide (a note; see [Tabs](#tabs)) |
| | Material left where **Limit tip depth** held the tool tip up (the [Lowest tip](#limiting-how-low-the-tool-tip-goes) warning) |

On the command line, `openchuck-cli regenerate --out` refuses to write while there are possible collisions, unless you pass `--acknowledge-collision-warnings` (see [Command line](command-line.md#regenerating-and-writing-g-code)).

None of these checks shows that a program is right for your machine. The program does not check the chuck, a tailstock, the tool holder or the machine body against the part; see [Known limitations](../start/limitations.md).
