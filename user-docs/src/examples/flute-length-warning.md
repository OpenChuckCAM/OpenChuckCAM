# The flute-length warning

This example gives the tutorial's finishing tool flutes only 3 mm long, so that the program warns that they may not reach the deepest cut. You read the two warnings it gives, then try each of the changes they suggest.

> [!WARNING]
> The flute-length warning is a warning, not a collision check. It compares the tool's flute length with how deep the stock stands along the tool's axis, measured over the tool from the stock as the earlier operations left it; where it cannot measure the stock across the tool, it uses a bound and says so. No warning does not mean that the shank, the holder or the spindle clears the stock, the chuck or the part. Check the path in the simulation, and run an [air cut](../glossary.md#air-cut) first. Generated G-code must be verified by you before it is run on a machine.

You need the tutorial's finished project, [`testdata/examples/baluster/baluster-project`](https://github.com/OpenChuckCAM/OpenChuckCAM/tree/main/testdata/examples/baluster/baluster-project). Copy it to a folder of your own and open the copy with **File > Open project**. The numbers on this page come from that project on the build named in the figures' record; your own part gives other numbers.

> [!NOTE]
> The example project places the part 18.99 mm from the headstock face (**Offset along X** and **Zero at X** in the setup): the project owner's supplied chuck is 17.99 mm long, and the stock starts there, 1 mm before the part. It is not a value for your machine: for your own parts, measure the distance from the face of the headstock body to the face of your chuck where the stock starts, with your jaws fitted and gripping as you will grip, and add the stock you leave before the part (1 mm in the example) to get **Offset along X** and **Zero at X**. See [Set up the stock](../tutorial/04-stock.md).


> [!NOTE]
> The tutorial's finished project now also saves **Limit tool load** and **Finish to a point** on its Finish, its Rough gives two **Tool load** warnings of its own, and its Finish gives a **Part cut free** warning whenever the end is not faced (with **Face free ends** unticked, or flutes too short to face it). The Results tab lists them besides the flute-length warnings counted here.

## What the warning means

The flutes are the cutting length of the tool. Above them is the shank, which does not cut. When the stock stands higher above the tool's tip, along the tool's axis, than the flutes are long, the shank may rub or push against the stock. The program checks every operation for this after it makes the path. If the stock may stand too high, it still makes the path, and it warns.

A tool that fits within the flutes can still be too short in other ways: the holder, the collet and the spindle are not checked against the stock by this warning.

Because the shank may meet the stock, the program treats this warning as a possible collision: you must acknowledge it before the G-code is written. Section 3 shows where.

## 1. Shorten the flutes

1. In the project panel, click **2 Finish**.
2. In the Inspector, under **Tool**, click **Edit tool...**. The tool library opens on the project's own copy of the tool, T204.
3. Set **Name** to `Short-flute ball 3.175x3`, so the copy is not mistaken for the library's tool.
4. Set **Flute length** to `3`.

<figure>
<a href="images/flutes/01-short-flutes.png"><img src="images/flutes/01-short-flutes.png" width="1920" height="1080" alt="The Tool library window on the project's copy of T204: the note The project's copy: each change can be undone, Name Short-flute ball 3.175x3, Type Ball end mill, Diameter 3.175, Flute length 3.000, Overall length 38.000, Stick-out 25.300, Shank diameter 3.175, 2 flutes, carbide; on the right, Differs from the library: name, flute length."></a>
<figcaption><b>Figure 1.</b> The project's copy of the finishing tool, with 3 mm of flute. The library's tool is not changed.</figcaption>
</figure>

5. Click **Close**, then **Generate stale (2)** at the bottom right.

## 2. Read the two warnings

<figure>
<a href="images/flutes/02-flute-warnings.png"><img src="images/flutes/02-flute-warnings.png" width="1920" height="1080" alt="The Operations step after generating: 2 Finish has a warning triangle; the Messages list shows Warnings 7, the first starting Flute length (operation 'Finish', tool 'Short-flute ball 3.175x3') with the links 2 Finish and Show setting, the second about the length of tool 104; the others are below the edge of the list."></a>
<figcaption><b>Figure 2.</b> The first of the finish's two flute-length warnings, at the top of the list; scroll down for the other. The path was made: the operation shows a warning, not an error.</figcaption>
</figure>

The first warning is about the passes over the part:

> Flute length (operation 'Finish', tool 'Short-flute ball 3.175x3'): the stock stands up to 6.111 mm above the tool's tip along its axis (at X 62.587, A 142.5), more than the tool's 3.000 mm of flute, so the shank may meet the stock; the stock is what the earlier operations in this setup left. The path was made: check it before running it. Use a tool with longer flutes, or rough the part first in this setup, or turn on Limit tip depth to keep the tip higher. With this tool's stick-out of 25.300 mm, a Lowest tip Z of -11.300 mm or higher keeps the end of the stick-out 2 mm above the stock's 12.000 mm radius from the rotary axis; the holder and collet are not checked, so check them in the simulation.

Read it in parts:

- "stands up to 6.111 mm": the deepest the stock stands over the tool, measured across the tool from the simulated stock. Where the program cannot measure it, the warning says "may stand" and gives the depth as a bound.
- "(at X 62.587, A 142.5)": the place along the part, from the work zero, and the angle where it is deepest. Here it is just past the point of the finial, where the finish follows the part down to the rotary axis.
- "the stock is what the earlier operations in this setup left": the check reads the simulated stock after the roughing, not the bare bar.
- "turn on Limit tip depth": the tip goes more than 1 mm below the rotary axis here, so the warning offers the setting that keeps it higher, with a value worked out from the tool's **Stick-out**. It leaves material where the tip itself was cutting; see [Limiting how low the tool tip goes](../reference/operations.md#limiting-how-low-the-tool-tip-goes).

The second warning is about the end of the part:

> Flute length (operation 'Finish', tool 'Short-flute ball 3.175x3'): the end face at X 61.000 has nothing beyond it and is not faced: the stock beside it is 4.523 mm deep, more than the tool's 3.000 mm of flute, so no turn is cut there and the end keeps what earlier operations left; the stock is what the earlier operations in this setup left. Use a tool with longer flutes, or face it with a Facing operation, or turn off Face free ends for this operation. Check the path before you run it.

A finishing operation with **Face free ends** ticked steps down beside each end face that has nothing beyond it, such as the point of the finial, and turns round there. When the stock beside the face is deeper than the flutes, it leaves that end out, and says so. Unlike the first warning, this one changes the path: the end is not cut, so it is not a possible collision and needs no acknowledgement.

## 3. Acknowledge the possible collision

Hold the mouse over the warning mark beside **2 Finish** in the project panel:

<figure>
<a href="images/flutes/03-needs-acknowledging.png"><img src="images/flutes/03-needs-acknowledging.png" width="1920" height="1080" alt="The project panel with the mouse on the amber warning mark of 2 Finish; its tooltip reads Needs acknowledging: Flute length (operation 'Finish', tool 'Short-flute ball 3.175x3'): the stock stands up to 6.111 mm above the tool's tip along its axis ..."></a>
<figcaption><b>Figure 3.</b> The mark of an operation with a possible collision starts "Needs acknowledging".</figcaption>
</figure>

Click **Continue to simulate**, then **Post and export...**, and scroll the dialog down to its checks:

<figure>
<a href="images/flutes/04-export-acknowledge.png"><img src="images/flutes/04-export-acknowledge.png" width="1920" height="1080" alt="The Post and export dialog scrolled to its checks: the end of the Flute length warning, then Warning: Tool length (tool 'Z1 O-flute 3.175x25', setup 'Setup 1'): tool 104 may be too long to clear the workholding within the Z travel ... A possible collision: acknowledge it before the files are written; the note that machine values not confirmed on the machine give warnings; the box Verify this G-code before you run it with the unticked box I will verify this G-code before running it on a machine; then These files hold possible collisions of the tool, its shank or its holder with the part, the stock, a tab or a held region. Read each one, here and in Messages, and check it before running the program, the flute-length warning and the tool-length warning, and the unticked box I have read the possible collisions listed for this result and will check them before running the program; Write G-code is greyed out."></a>
<figcaption><b>Figure 4.</b> <b>Write G-code</b> is greyed out. Besides "I will verify this G-code before running it on a machine", it waits for a second tick: "I have read the possible collisions listed for this result and will check them before running the program".</figcaption>
</figure>

The checks give the warning in the same words as Messages, "Flute length (operation 'Finish', tool '…'): …", ending "A possible collision: acknowledge it before the files are written", and list it under "These files hold possible collisions of the tool, its shank or its holder with the part, the stock, a tab or a held region. Read each one, here and in Messages, and check it before running the program". The tick says that you have read them and will check them; it does not make the path any different. The list also holds the warning about the roughing tool, "Tool length (tool 'Z1 O-flute 3.175x25', setup 'Setup 1'): tool 104 may be too long to clear the workholding within the Z travel: …", which the [tutorial](../tutorial/07-operations.md) explains; the one tick covers both. On the command line, `openchuck-cli regenerate` writes the files only with `--acknowledge-collision-warnings`.

Close the dialog with the **×** at its top right: here, you fix the cause instead.

## 4. What to change

Three changes help here. Try them in this order. The first warning also names **Limit tip depth**: it keeps the tool higher, and leaves material where it does (see [Limiting how low the tool tip goes](../reference/operations.md#limiting-how-low-the-tool-tip-goes)).

### A tool with longer flutes

This is the first thing to try. Set **Flute length** back to `22`, or choose the library's **Z1 ball 3.175x22** for the operation, and generate again: both warnings go.

### Finishing layers

**Finishing layers** cuts the finish in layers along the tool's axis, so no one pass is deeper than the **Stepdown**. **Limit tool load** cuts deep places in layers too, but it goes by the load and not by the flutes, and while it is on **Finishing layers** is hidden, so turn it off first.

1. Click **Operations** at the top and **2 Finish** in the project panel, and scroll the Inspector down to **Face free ends** and **Limit tool load**. **Show setting** beside a warning in the Messages list also takes you to the operation.
2. Untick **Limit tool load**. **Finishing layers** appears above **Stepdown**.
3. Tick **Finishing layers**.
4. Set **Stepdown** to `2`, less than the 3 mm of flute, and click **Generate**.

<figure>
<a href="images/flutes/05-finishing-layers.png"><img src="images/flutes/05-finishing-layers.png" width="1920" height="1080" alt="The finish generated in layers: more rapid moves round the part in the view; the Inspector shows Cutting feed 500 and Plunge feed 200 set on the operation, Face free ends ticked with the note The last path was made with a warning about this setting (see Messages): change it to accept or remove the warning, Cutting direction Climb, Finish allowance 0.100 default, Finishing layers ticked, Stepdown 2.000 and Limit tool load unticked; Finish to a point ticked with the same note; the Messages list shows Warnings 6, starting with the one about the length of tool 104 and two about the roughing's tool load."></a>
<figcaption><b>Figure 5.</b> With finishing layers of 2 mm, the warning about the passes is gone. The warning about the end face remains, lower down the list.</figcaption>
</figure>

The Results tab now says: "Finishing layers (operation 'Finish'): up to 3 layers of 2 mm above a finish allowance of 0.1 mm, then the final pass on the surface; the layers start from the stock the earlier operations left, known to a simulation cell, so the depth of each cut is not uniform and no engagement is promised".

Setting **Stepdown** also sets **Material preset** to "No preset", and the Results tab says "stepdown 2 set on the operation overrides 1 from the cutting data of 'Short-flute ball 3.175x3' for 'Hardwood'". The operation now keeps its own feeds and speeds, each with a button to go back to the tool's value.

### Face free ends

The end-face warning remains, because the stock beside the end is still deeper than the flutes. If you do not need this operation to face that end (for example because a facing operation, or the cut that parts the piece off, does it), turn it off:

1. Untick **Face free ends** and click **Generate**.

<figure>
<a href="images/flutes/06-face-free-ends-off.png"><img src="images/flutes/06-face-free-ends-off.png" width="1920" height="1080" alt="The Operations step with the Results tab open and Information turned off: 2 operations, 60793 moves, 20.4 s to generate, Errors 0, Warnings 3, Information 23: two Tool load warnings of 1 Rough and Part cut free for 2 Finish; the Inspector shows Face free ends unticked, Finishing layers ticked, Stepdown 2.000 and Limit tool load unticked."></a>
<figcaption><b>Figure 6.</b> With <b>Face free ends</b> unticked, no flute-length warning is left. With <b>Finish to a point</b> saved on the example's Finish, the operation still has a <b>Part cut free</b> warning, because the tool cuts the end down to the axis. The other two warnings are about the roughing's tool load.</figcaption>
</figure>

## Read the result

| Finish | Flute-length warnings |
| --- | --- |
| 22 mm flutes (the tutorial's tool) | 0 |
| 3 mm flutes | 2 |
| 3 mm flutes, layers of 2 mm | 1 (the end face) |
| 3 mm flutes, layers of 2 mm, **Face free ends** off | 0 |

The finish in layers takes 37,400 moves, against 19,955 for the tutorial's finish.

With every flute-length warning gone, no warning says the end is unfinished. With **Finish to a point** on, as the example's Finish has it, the tool cuts the end down to the rotary axis and the program warns instead (**Part cut free**: the stock past the point is not held by anything in this setup and can be cut free there). With it off, the end keeps what the roughing left. No flute-length warning means the program found nothing to warn about along the path; it does not mean that the end is finished, or that nothing touches the stock.

A longer-flute tool is the change that keeps the path the same. Layers make the path longer, and turning off **Face free ends** stops the end being faced; with **Finish to a point** on, the tool still finishes the end down to the axis, and the **Part cut free** warning says so.

## Common mistakes

Reading the warning as a collision report
: The flute-length check is about the flutes. It does not check the holder or the spindle, and where it cannot measure the stock across the tool its depth is a bound.

Ticking the acknowledgement to make the warning go away
: The tick lets the files be written; the possible collision is still there. Check it in the simulation, or change the tool or the operation so the warning goes.

Changing the library's tool to make the warning go
: Edit the project's copy only when your tool really is different. Do not raise the flute length above what your cutter has.

"Use a tool with longer flutes, or rough the part first in this setup, or turn on Limit tip depth to keep the tip higher"
: The roughing operation must be in the same setup, before the finish, for the check to read what it left.

"... and is not faced ... so no turn is cut there and the end keeps what earlier operations left"
: Face the end with a **Facing** operation, use a tool with longer flutes, or turn off **Face free ends** and finish the end another way.

Related: [Rest machining](rest-machining.md), [Stepover, stock to leave and scallop](stepover-and-scallop.md), [Tool library](../reference/tool-library.md).
