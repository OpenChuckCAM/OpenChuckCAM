# Limit an operation to a region

This example saves the ball of the baluster's finial as a selection set, then runs the tutorial's finishing operation three ways: on the whole part, on the ball only, and on everything except the ball. You see the path and the numbers change each time.

> [!WARNING]
> A selection limits where the program plans the cut. It does not stop the tool from touching the rest of the part on the way in, on the way out or between cuts. Look at the whole path, simulate it, and run an [air cut](../glossary.md#air-cut) first. Generated G-code must be verified by you before it is run on a machine.

You need the tutorial's finished project, [`testdata/examples/baluster/baluster-project`](https://github.com/OpenChuckCAM/OpenChuckCAM/tree/main/testdata/examples/baluster/baluster-project). Copy it to a folder of your own and open the copy with **File > Open project**. The numbers on this page come from that project on the build named in the figures' record; your own part gives other numbers.

> [!NOTE]
> The example project places the part 18.99 mm from the headstock face (**Offset along X** and **Zero at X** in the setup): the project owner's supplied chuck is 17.99 mm long, and the stock starts there, 1 mm before the part. It is not a value for your machine: for your own parts, measure the distance from the face of the headstock body to the face of your chuck where the stock starts, with your jaws fitted and gripping as you will grip, and add the stock you leave before the part (1 mm in the example) to get **Offset along X** and **Zero at X**. See [Set up the stock](../tutorial/04-stock.md).

## What a region is

A selection set is a named group of the model's surfaces. On an STL model, such as the baluster, it is a group of triangles; on a STEP model it is a group of faces. Each operation has four places to put sets, under **Geometry** in the Inspector. The program describes each one in its tooltip:

Cut on
: "The operation cuts only on these surfaces." With nothing here, it cuts the whole part.

Contain within
: "The tool may cut only inside the window of X and angle this set spans."

Avoid
: "These surfaces are never cut; the tool may pass over them."

Check
: "The tool must not touch these surfaces."

A set in **Avoid** or **Check** has a choice just under its name: **Cut short** (the path stops where the tool would reach the set), **Warn only** (the path is kept and generation warns where it reaches the set) and **Ignore** (the set is not used for this operation). **Warn only** samples the path and can miss a narrow set.

A path limited to a selection stops at the edge between a selected surface and an unselected one: a contact on that edge counts as off the selection.

## 1. Save the ball as a set

1. In the project panel, click **+** beside **SELECTION SETS**. The pick tools open at the top left of the view.
2. Click **Front** above the view, so the part lies along the screen.
3. Keep **By angle (E)** chosen, with the angle at 30°, and click the ball at the end of the finial. The Inspector says "1,104 triangles selected": the ball's triangles, up to where the surface turns more than 30° into the neck.
4. Type `Finial ball` in the name box and press <kbd>Enter</kbd>.

<figure>
<a href="images/region/01-pick-the-ball.png"><img src="images/region/01-pick-the-ball.png" width="1920" height="1080" alt="The Operations step in the Front view with the pick tools open and By angle (E) chosen; the ball of the finial is drawn blue; the Inspector shows New selection, 1,104 triangles selected, the name Finial ball, and the buttons Save as new set and Clear, with select by angle within 30 degrees."></a>
<figcaption><b>Figure 1.</b> The ball picked by angle: one click selects the triangles that join without a sharp turn.</figcaption>
</figure>

5. Click **Save as new set**, then press <kbd>Esc</kbd> to stop picking.

"Finial ball" appears under **SELECTION SETS** with "1104 triangles", and the legend of the view gets its colour. Shift-click adds to a set and Ctrl-click takes away from it, while the set is chosen.

## 2. Before: the whole part

1. In the project panel, click **2 Finish**.
2. Click the eye beside **1 Rough** to hide its path, so the view shows the finishing path only. Hiding a path changes the view only.
3. Click **Generate** at the bottom right, and wait for generation to finish. **2 Finish** turns green and the Inspector shows "Up to date". **1 Rough** keeps a warning triangle, for the two tool-load warnings of [step 8 of the tutorial](../tutorial/08-generate.md).
4. Under the view, click **Results**, and scroll the list to its end.

<figure>
<a href="images/region/02-before.png"><img src="images/region/02-before.png" width="1920" height="1080" alt="The Front view with the helical finishing path drawn in orange over the whole baluster from the collar to the finial; 2 Finish has a green dot, 1 Rough a warning triangle, and the Inspector shows Up to date; the Results tab reads 2 operations, 49347 moves, Errors 0, Warnings 2, Information 23, and Setup 'Setup 1': stock 28503 mm³ before, 14279 mm³ after (14224 mm³ removed); Rough: 12100 mm³ removed in 29235 moves; Finish: 2124 mm³ removed in 20112 moves."></a>
<figcaption><b>Figure 2.</b> The finish over the whole part: 49,347 moves for both operations, of which the roughing is 29,235.</figcaption>
</figure>

Further up the Results list, above the volumes (scroll up from the end of the list), is a note for the finish, counted under Information: "Rotary axis (operation 'Finish'): moves 19490 to 19561 (72 moves): A turns with the contact point at the rotary axis during these moves, so the contact point barely moves and the rotary axis's speed limit sets the time taken (0.167 s); the feed ...". Click the line to read all of it.

## 3. Only the ball: Cut on

1. In the Inspector, under **Geometry**, open **Add a set…** beside **Cut on** and choose **Finial ball**.
2. Click **Generate**.

<figure>
<a href="images/region/03-cut-on.png"><img src="images/region/03-cut-on.png" width="1920" height="1080" alt="The Front view with the finishing path only on the ball of the finial; the Inspector shows Up to date and, under Cut on, a line for Finial ball with its colour dot and ×; the Results tab reads 2 operations, 32020 moves, Errors 0, Warnings 2, Information 22, and stock 28503 mm³ before, 16186 mm³ after (12317 mm³ removed); Finish: 217 mm³ removed in 2785 moves."></a>
<figcaption><b>Figure 3.</b> With <b>Cut on</b> set, the finish covers the ball and stops at its edge.</figcaption>
</figure>

The finish now has 2,785 moves instead of about 20,100, and removes 217 mm³. The rest of the part keeps what the roughing left, 0.3 mm of stock to leave.

## 4. Everything but the ball: Avoid

1. Click the **×** at the end of the **Finial ball** line under **Cut on**, so that it is empty again.
2. Open **Add a set…** beside **Avoid** and choose **Finial ball**. **Cut short** is chosen under it.
3. Click **Generate**.

<figure>
<a href="images/region/04-avoid.png"><img src="images/region/04-avoid.png" width="1920" height="1080" alt="The Front view with the finishing path over the whole baluster except the ball, which is drawn with the red hatching of Avoid; the Inspector shows Up to date and, under Avoid, a line for Finial ball with Cut short chosen under it and Warn only and Ignore beside Cut short; the Results tab reads 2 operations, 46411 moves, Errors 0, Warnings 2, Information 23, and stock 28503 mm³ before, 14439 mm³ after (14064 mm³ removed); Finish: 1964 mm³ removed in 17176 moves."></a>
<figcaption><b>Figure 4.</b> With the ball in <b>Avoid</b>, the finish stops short of it. The ball keeps the roughing's stock to leave.</figcaption>
</figure>

## Read the result

| Finish limited by | Moves, both operations | Removed, both operations |
| --- | --- | --- |
| nothing (the whole part) | 43,513 | 14,224 mm³ |
| **Cut on**: Finial ball | 26,186 | 12,317 mm³ |
| **Avoid**: Finial ball, **Cut short** | 40,577 | 14,064 mm³ |

The roughing is the same in every row: 23,401 moves and 12,100 mm³. The pictures were taken with an earlier version, whose ramps into the roughing passes were longer, so they show 5,834 moves more for the roughing and for the total.

Avoid splits the path where it stops short of the set: here the finish with the ball avoided has 17,176 moves, against 20,112 over the whole part, and a set elsewhere can make it longer. The strategy's description says that "selections and gaps can split the spiral into separate cuts". After you add a set, look at the path, the move count in the Results tab and the programmed time in **Post and export...** again, not only at the picture.

## Common mistakes

The set is lost when you click elsewhere
: Type the name, then click **Save as new set** before you click anything else. If you leave the form with a typed name, the program asks "Keep the changes or discard them?"; choose **Keep** and save.

The set takes more or less than you meant
: **By angle** stops where the surface turns more than the angle. Lower the angle to stop sooner, or Shift-click and Ctrl-click to change the set.

"Warn only samples the path and can miss a narrow set."
: The program says this under **Avoid** or **Check** when one of its sets is on **Warn only**. Use **Cut short** where the set must not be cut.

"... it is set to Ignore: the tool is not kept clear of it"
: A note in **Results**. A set in **Avoid** or **Check** with **Ignore** chosen is not used, and its name is struck through in the Geometry section. Choose **Cut short** or **Warn only** if it should limit the path.

Related: [Tabs and held regions](tabs-and-held-regions.md), [Operations and strategies](../reference/operations.md).
