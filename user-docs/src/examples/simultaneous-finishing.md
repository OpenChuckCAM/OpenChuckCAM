# Simultaneous finishing

This example finishes a part whose section does not surround the rotary axis: a small crankshaft with pins set 10 mm off the axis. You add a roughing operation and a **Simultaneous 4-axis finishing** operation, read what the program says about the off-axis pins and the surfaces it cannot see straight on, and then try the two limits that set how the tool leans: **Lead angle** and **Largest tilt**.

> [!WARNING]
> In simultaneous finishing the part turns while the tool moves, so the tool can come close to the part, the chuck and the stock from directions you do not expect. The program checks gouging against the part, but it does not check the tool holder, and it does not prove that nothing collides. Watch the whole path in the simulation and run an [air cut](../glossary.md#air-cut) first. Generated G-code must be verified by you before it is run on a machine.

You need the example project [`testdata/examples/crankshaft-simultaneous/crankshaft-project`](https://github.com/OpenChuckCAM/OpenChuckCAM/tree/main/testdata/examples/crankshaft-simultaneous/crankshaft-project). Copy it to a folder of your own and open the copy with **File > Open project**. Its part is the public model `testdata/step/valid/crankshaft.step`, and the program needs its STEP reader to open it ([Install](../start/install.md)). The numbers on this page come from that project on the build named in the figures' record; your own part gives other numbers.

A [video run through of machining the crankshaft part](https://www.youtube.com/watch?v=xiFS2iKToTM) is on YouTube (external link). It was made with version 0.55.0, so its screens may differ from the current build.

## When to use simultaneous finishing

Most finishing strategies keep the tool pointing at the rotary axis. That works on parts that are round in section, such as the tutorial's baluster. **Simultaneous 4-axis finishing** instead turns A so that the tool follows the surface's normal as it moves. Use it when:

- the part's section does not surround the rotary axis, such as an off-axis pin, a cam or a lobe;
- surfaces face each other or face sideways, so that a tool pointing at the axis would meet them at a steep angle or not at all.

On a part that is round in section, start with **Helical finishing**: it is simpler to check.

## 1. Look at the part

The project opens on the **Setup** step. The side view shows the crank: the pins at X = 0 to 10 and 30 to 40 sit above the axis and the pin at X = 15 to 25 below it. Positions are from the work zero, which the example project sets at the part's left end, 17.99 mm from the rotary reference point.

<figure>
<a href="images/simultaneous/01-setup.png"><img src="images/simultaneous/01-setup.png" width="1920" height="1080" alt="The Setup step with the side view of the crankshaft: the part's outline steps up and down across the dashed rotary axis, with the hatched held region of 6 mm at the left, stock diameter 38.000 and stock length 46.000; the Messages list says the grip at the start of the stock covers 2.000 mm of the part."></a>
<figcaption><b>Figure 1.</b> The crankshaft in its 38 mm stock. Its pins are not centred on the rotary axis.</figcaption>
</figure>

The project already has the setup (a 38 mm hardwood bar, gripped for 6 mm) and the two tools; you add the operations.

## 2. Add the operations

1. Click **Operations** at the top.
2. Click **+ New operation**, keep **Rotary roughing**, choose the tool **Z1 O-flute 3.175x25**, name it `Rough`, and click **Add**.
3. In the Inspector, set **Stepdown** to `1`.
4. Click **+ New operation** again. Under **Strategy**, choose **Simultaneous 4-axis finishing**, choose the tool **Z1 ball 3.175x22**, and name it `Finish`.

<figure>
<a href="images/simultaneous/02-add-simultaneous.png"><img src="images/simultaneous/02-add-simultaneous.png" width="1920" height="1080" alt="The Add operation dialog with the name Finish, the strategy Simultaneous 4-axis finishing and its description: Moves the tool while turning the part to approach the surface from different directions. Use it for curved shapes that need the cutting angle to change along a pass. Four-axis motion cannot follow every surface direction; check the resulting path and simulation. Tool Z1 ball 3.175x22."></a>
<figcaption><b>Figure 2.</b> The finishing operation. Its description says what it cannot do: four-axis motion cannot follow every surface direction.</figcaption>
</figure>

5. Click **Add**.

Both operations start with **Limit tool load** and **Thorough gouge check** on, as every new operation does; this example keeps them.

## 3. Generate and read the notes

1. Click the eye beside **1 Rough** to hide its path, so the view shows the finish only.
2. Click **Generate**. Both operations take a few minutes, because the roughing ramps into each pass and limits the tool's load.
3. Click **Iso** above the view, then **Results** under it. The notes are listed under **Information**.

<figure>
<a href="images/simultaneous/03-finish-path.png"><img src="images/simultaneous/03-finish-path.png" width="1920" height="1080" alt="The Iso view with the finishing path drawn in orange round each of the three pins of the crankshaft; the Results tab, with Information turned off, reads 2 operations, 105473 moves, 348.3 s to generate, Errors 0, Warnings 7, Information 40, and lists two Tool load warnings of Rough, then Material left, Inside corners, Tool holder and Tool load of Finish; the last warning is below the edge of the list."></a>
<figcaption><b>Figure 3.</b> The finishing path follows each pin round its own centre, not round the rotary axis.</figcaption>
</figure>

The finish gives these notes and five warnings. Figure 3 shows four of them; scroll the list for the last. The notes are under **Information**. Read them before you look at the simulation.

The off-axis pins
: "the part's section does not surround the rotary axis at X 4.087 to 9.960, X 15.008 to 24.953, X 30.001 to 39.946, so the path there goes round the section's own centre: the tool moves across the axis as A turns, to stay on the surface normal". Over each pin, Y and Z change as A turns, so the machine moves on all four axes at once.

How far the tool leans
: "A is smoothed within 10 degrees of the normal; the largest tilt used is 39.1 degrees from that". **Largest tilt** sets how far the tool may lean from the normal so that A turns smoothly. The note gives the largest tilt found on the path. Here it is more than the 10 degrees set, because where a pin meets a web the ball passes from the pin to the web within a step far finer than A can follow, and the tool is for a moment off the normal of the surface it touches; find those places, X 10, 15, 25 and 30 from the work zero, in the simulation before you trust the path.

The slope along the axis
: "the surface slopes along the rotary axis, which A cannot follow: the tool axis is up to 89.9 degrees from the surface normal for that reason (at X 10.000)". A can only lean the tool across the axis, so where the ball rests on a web, a face across the axis, its normal points along the axis and the tool cannot face it. The tilt note leaves such places out.

Surfaces it cannot see straight on
: "surfaces hidden from the drive (such as the walls of a slot, an undercut, or sides of the section facing each other) between X 10.160 and 29.951 are finished with passes of their own; where the tool is placed to reach them, every 0.2 mm along each pass, it is on the surface normal; between those places the tool axis turns evenly, and along the passes it is up to 2.2 degrees from the surface normal; the tool above its flutes is taken as no wider than its cutting part". The webs between the pins face each other, so they get passes of their own. The tool reaches every point of them on its normal; between the places it is put, 0.2 mm apart, the normal of the fillets turns faster than the tool axis, which turns evenly, so the axis is up to 2.2° from the normal there. A warning of its own goes with it, "Tool holder (operation 'Finish')": "the tool holder is not checked on the passes that finish the surfaces hidden from the drive between X 10.160 and 29.951, where the tool leans up to 2.2 degrees". Check the holder's clearance yourself where the tool leans.

Hidden surfaces already finished
: "the main passes already finish part of the surfaces hidden from the drive, to within 0.026 mm of the stock to leave: 594 of the 638 mm of the passes of their own there are not cut again". Hidden means that the program could not see the surface straight on when it planned the main passes, not that the ball did not cut it. Where the round of the ball finished it on the way past, it is left alone, and only the rest is cut. The 0.026 mm is the tolerance and the ridge this stepover leaves between any two passes.

Inside corners, a warning
: "Inside corners (operation 'Finish'): at X 10.000, 15.000, 25.000 and 30.000 faces across the rotary axis meet a section that does not surround the axis in an inside corner: where a corner is sharper than the tool's radius, this tool's round end (radius 1.587 mm) leaves up to about 0.66 mm across it; a flat end can finish them". A ball cannot cut a sharp inside corner; plan another operation if those corners matter.

Material left, a warning
: "Material left (operation 'Finish'): some moves leave up to 0.1217 mm of material, more than the tolerance, because the surface changes faster than the path can follow." Tick **Deviation colours** in the **Simulate** step to see where.

Tool load, two warnings
: "Tool load (operation 'Finish', tool 'Z1 ball 3.175x22'): limit tool load left 7 heavy stretches shorter than three tool diameters as they are, the deepest with the tool tip at X 16.589, A 719.6°, with 20.298 mm of stock over the pass where the largest cut section allows 2.000 mm. Relieving so short a stretch would only peck at it; rough it first or lower the stepover there." The other reads "9 stretches of the path have a cut section (the material removed per millimetre the cutting edge in the material travels) above 6.35 mm², the limit from twice a full-width slot at this tool's 1.00 mm stepdown in Hardwood. The heaviest has a cut section of 6.55 mm² with the tool tip at X 16.589": the simulation measured the cut there, beside a web, a little over the limit, with almost the whole flute in the material. The roughing has two **Tool load** warnings of its own. Read them all: they name places where the tool meets more stock than its cutting data allows for.

The finish also says that it drops the tool on "the STEP part's exact faces, to within 0.0001 mm", while the roughing uses the tessellation.

## 4. The lead and tilt limits

Scroll the Inspector down to **Tool axis and A**.

<figure>
<a href="images/simultaneous/04-tool-axis.png"><img src="images/simultaneous/04-tool-axis.png" width="1920" height="1080" alt="The Finish operation's Inspector scrolled to Pattern and tolerance and Tool axis and A: Pattern Spiral or Axial, Largest lean on hidden surfaces 90.00 default, Passes Spiral or Rings, Pass order By region, Limit tool load ticked, then under Tool axis and A, Rotation Positive, Start angle 0.00 default, Largest angle step 5.00 default, Lead angle 0.00 default and Largest tilt 10.00 default; the Results tab under the view reads 2 operations, 105473 moves, Errors 0, Warnings 7."></a>
<figcaption><b>Figure 4.</b> The settings that control how the tool leans and how A turns.</figcaption>
</figure>

Lead angle
: Leans the tool from the normal towards the way the path travels round the axis, between -30° and 30°. With a ball, a lead keeps the ball's centre, where it barely cuts, off the surface. The default is 0.

Largest tilt
: How far the tool may lean away from the normal, plus the lead, so that A turns smoothly with fewer reversals. 0 follows the normal exactly. A larger value gives a smoother A, but cuts with more of the tool's side, which changes the finish for flat, bull-nose and V tools. The default is 10°.

Largest angle step
: The largest change of A between two points of the path. The default is 5°.

Largest lean on hidden surfaces
: A limit, between 0° and 90° (the default is 90°), on how far the tool may lean from the normal itself where it is placed to reach a hidden surface, every 0.2 mm along each pass; there it aims at the normal plus the lead, within that limit. Between those places the tool axis turns evenly. 0 keeps the tool on the normal there and also holds back the lead. The note about surfaces hidden from the drive says what it did. On this example no hidden surface needs a lean, so 0 gives the same path as 90.

Now give the finish a lead:

1. Set **Lead angle** to `10` and press <kbd>Enter</kbd>.
2. Click **Generate**.

<figure>
<a href="images/simultaneous/05-lead-10.png"><img src="images/simultaneous/05-lead-10.png" width="1920" height="1080" alt="The same view after generating with Lead angle 10.00; the Results tab reads 2 operations, 108835 moves, 79.1 s to generate, Errors 0, Warnings 7, Information 42, and the Tool holder warning now says the tool leans up to 12.2 degrees."></a>
<figcaption><b>Figure 5.</b> With a 10° lead, the tool leans up to 12.2° on the hidden surfaces.</figcaption>
</figure>

The note under **Information** now reads "A is smoothed within 10 degrees of the normal plus the 10 degree lead; the largest tilt used is 39.1 degrees from that", and the tool holder warning says the tool leans "up to 12.2 degrees" on the hidden surfaces, because the lead adds to the lean. The path is much the same; what changes is the angle at which the ball meets the wood.

## 5. A lead needs the spiral pattern

A can only lean the tool round the axis. Axial passes travel along the axis, so a lead cannot apply to them:

1. Next to **Pattern**, click **Axial**, leaving **Lead angle** at 10.
2. Click **Generate**.

<figure>
<a href="images/simultaneous/06-axial-with-lead.png"><img src="images/simultaneous/06-axial-with-lead.png" width="1920" height="1080" alt="The Inspector shows This operation can't be generated: Lead angle (operation 'Finish'): axial passes travel along the rotary axis, where A cannot lean the tool; set the lead angle to 0 or use the spiral pattern; below it, Export is blocked while this operation is in error. The Results tab shows Errors 1 and the same line in red, and nothing of the earlier run; the top right reads Error to fix."></a>
<figcaption><b>Figure 6.</b> The axial pattern with a lead is refused, and the reason is given. Results shows the refusal alone, not the earlier run's figures.</figcaption>
</figure>

The operation is not generated, and the export is blocked until it is fixed. Set **Lead angle** back to `0`, or click **Spiral** again.

## Read the result

| Finish | Moves, both operations | Largest tilt used | On hidden surfaces |
| --- | --- | --- | --- |
| Defaults (lead 0, tilt 10) | 105,473 | 39.1° | on the normal where placed; up to 2.2° from it along the passes |
| **Lead angle** 10 | 108,835 | 39.1° from the normal plus the lead | on the normal plus the lead where placed; up to 12.2° from the normal along the passes |
| **Pattern** axial, **Lead angle** 10 | not generated | | |

With the defaults the finish removes 1,355 mm³ after the roughing's 34,515 mm³, and the roughing is by far the longer program: its programmed time is 4 h 21 min against the finish's 27 min. Read the simulation's own lines under **Results** for the most material left and for any overcut, and look at each place they name before you run anything.

Over the pins the machine moves Y and Z while A turns. Before you run it, play the finish in the **Simulate** step and watch the tool over each pin: the program tells you how far the tool leaned, but only the simulation and an air cut show you what the machine does.

## Common mistakes

"axial passes travel along the rotary axis, where A cannot lean the tool; set the lead angle to 0 or use the spiral pattern"
: A lead needs the spiral pattern.

A large **Largest tilt** with a flat or bull-nose tool
: The tool cuts with more of its side, and the surface finish changes. Keep it small, or use a ball.

"... the tool holder is not checked"
: The program checks the tool's cutting part and takes the tool above its flutes as no wider; it does not know the holder. Check the clearance round the pins yourself.

Expecting the inside corners to be sharp
: "this tool's round end (radius 1.587 mm) leaves up to about 0.66 mm across it; a flat end can finish them". Add an operation with a flat end mill for the corners, if they matter.

Related: [Finishing strategies](../concepts/finishing-strategies.md), [Rotary machining](../concepts/rotary-machining.md).
