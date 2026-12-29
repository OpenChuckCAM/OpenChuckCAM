# Tabs and held regions

This example gives the tutorial's baluster a [tab](../glossary.md#tab) at each end, lets the program place them, and then makes the two mistakes that tabs most often meet: a tab shorter than the tool is wide, and a tab with no room left for it. You see what the program says each time and what to change.

> [!WARNING]
> Tabs and held regions change where the tool may go, but the program does not know your chuck jaws, your tailstock or how you will cut the tabs away. A tab that is too thin can break while the part is being cut. Check every path near a tab in the simulation, and run an [air cut](../glossary.md#air-cut) first. Generated G-code must be verified by you before it is run on a machine.

You need the tutorial's finished project, [`testdata/examples/baluster/baluster-project`](https://github.com/OpenChuckCAM/OpenChuckCAM/tree/main/testdata/examples/baluster/baluster-project). Copy it to a folder of your own and open the copy with **File > Open project**. The numbers on this page come from that project and the build named in the figures' record; your own part gives other numbers.

> [!NOTE]
> The example project places the part 18.99 mm from the headstock face (**Offset along X** and **Zero at X** in the setup): the project owner's supplied chuck is 17.99 mm long, and the stock starts there, 1 mm before the part, so the work zero is at the start of the part and every X on this page is measured from there. It is not a value for your machine: for your own parts, measure the distance from the face of the headstock body to the face of your chuck where the stock starts, with your jaws fitted and gripping as you will grip, and add the stock you leave before the part (1 mm in the example) to get **Offset along X** and **Zero at X**. See [Set up the stock](../tutorial/04-stock.md).

## What you are setting

A [held region](../glossary.md#held-region) is a length of the stock that the chuck or the tailstock holds. It is never cut, and links keep clear of it. A tab is a short bridge of uncut material between the part and the stock, so that the part stays attached until you cut it free yourself. Both count as part of the finished shape: the program cuts round them as if they were part of the model.

A tab may only sit in one of two zones along the rotary axis:

Head zone
: Between the end of the held region at the start (or the start of the stock) and the start of the part.

Tail zone
: Between the end of the part and the held region at the end (or the end of the stock).

The tutorial's project grips 8 mm of stock, and the grip reaches 7 mm into the part, so there is no head zone at all. You first make room.

## 1. Make room at the head

1. Click **Setup** at the top of the window.
2. In the project panel, under **Setup 1**, click **Stock**.
3. Set **Length** to `78` and **Start X** to `-13` (millimetres), pressing <kbd>Enter</kbd> after each.
4. Under **Setup 1**, click **Workholding**.

The grip is still 8 mm long, so it now holds X −13 to −5, and the bar from X −5 to the part at X 0 is free. (**Start X** is measured from the work zero, which is at the start of the part, so −13 is 13 mm before the part and 5.99 mm from the headstock face.) The section shows the zones: "Held span X −13.000 to −5.000 mm", "Head zone X −5.000 to 0.000 mm (5.000 mm)" and "Tail zone X 61.000 to 65.000 mm (4.000 mm)".

<figure>
<a href="images/tabs_held/01-zones.png"><img src="images/tabs_held/01-zones.png" width="1920" height="1080" alt="The Setup step with the stock 78 mm long: the side view shows the hatched held region at the left, a gap, and the baluster; the Inspector shows Zero at X 18.990, Grip length 8.000, Held span X −13.000 to −5.000 mm, Kept clear to X −2.913 mm with the note No tool comes within 0.500 mm of the grip. Corners beside the grip may keep more material., Head zone X −5.000 to 0.000 mm (5.000 mm), Tail zone X 61.000 to 65.000 mm (4.000 mm), and Retaining tabs (0) with an amber line that starts No tabs are stored, a grey line about a default tab that is not added, and the buttons Add tab, Add default tabs, Head tab and Tail tab."></a>
<figcaption><b>Figure 1.</b> A 5 mm head zone and a 4 mm tail zone. The amber line under <b>Retaining tabs (0)</b> says the part stays joined to the stock at the held end.</figcaption>
</figure>

## 2. Add a head and a tail tab

1. Click **Head tab**. A cylinder tab appears in the head zone, with **Place automatically** ticked.
2. Click **Tail tab**. A second tab appears in the tail zone.

<figure>
<a href="images/tabs_held/02-head-and-tail-tabs.png"><img src="images/tabs_held/02-head-and-tail-tabs.png" width="1920" height="1080" alt="The side view with Tab 1 between the held region and the part and Tab 2 beyond the point of the finial, both drawn in tan; the Inspector lists Tab 1, Cylinder, X −5.000 to 0.000, Head, Automatic, and Tab 2, Cylinder, X 61.000 to 65.000, Tail, Automatic, each with Place automatically ticked and 6.000 mm across, with Length vs tools reading 5.000 mm and 4.000 mm, as long as every tool of the setup's operations is wide, or longer; the section's heading has a Not applied chip and the status bar says Workholding changes not applied."></a>
<figcaption><b>Figure 2.</b> Two tabs placed automatically. Each fills its zone; the "Showing unapplied workholding" chip at the top of the view says the changes are not stored yet.</figcaption>
</figure>

An automatic tab fills its zone and follows it: if you later move the part or change the stock, the tab moves with the zone. If you type a **Start X** or **Length** yourself, the tab stops being automatic and stays where you put it.

**Length vs tools** compares the tab with the tools of the setup's operations. Both tools of this project are 3.175 mm across, and both tabs are longer, so the line gives each tab's length and says it is as long as every tool of the setup's operations is wide, or longer.

3. Press **Apply** at the bottom of the section.

Nothing the view shows is used until you apply it: the toolpaths, the simulation and the G-code use the held regions and tabs stored in the setup. Until you press **Apply** or **Revert**, the Messages list says "Workholding (setup 'Setup 1'): it has changes that are not applied." and the status bar says "Workholding changes not applied". Apply runs the same checks as **Check against the part and tools** first, and stores the workholding when they finish.

4. Click **Continue to operations**, then **Generate**.

With two 5 mm and 4 mm tabs, the Messages list has no warning about tabs. Both operations show a warning triangle, because the longer bar gives each a **Tool load** warning (Figure 3 shows them): the tabs are not the cause. **2 Finish** has a note in its Results about the held region, which is information, not a warning:

> Held region (operation 'Finish'): no part of the tool comes within 0.500 mm of the held region at the start of the stock, so the surface beside it is not cut there, and corners beside it may keep more. The setup's Workholding section shows where the tools keep clear.

The held region's **Kept clear** row in the Workholding section says where that is: "to X −2.913 mm", the tool's radius and 0.500 mm past the end of the grip at X −5.000.

## 3. A tab shorter than the tool is wide

Make the tail tab shorter than the tool:

1. In the Inspector, under **Tab 2**, set **Length** to `2` and press <kbd>Enter</kbd>.

The tab is no longer automatic (you typed its length), and **Length vs tools** turns amber: "2.000 mm, shorter than the tool T204 Z1 ball 3.175x22 (3.175 mm) of 2 Finish".

<figure>
<a href="images/tabs_held/03-length-vs-tools.png"><img src="images/tabs_held/03-length-vs-tools.png" width="1920" height="1080" alt="The Operations step with the paths generated, both operations with a warning triangle and the Messages list showing Warnings 4: the Tool length warning for tool 104, a Tool load warning for 1 Rough and one for 2 Finish, and below the edge of the list the line about workholding changes that are not applied; the view has the chip Showing unapplied workholding; the Inspector shows Tab 2, Cylinder, X 61.000 to 63.000, Tail, no longer Automatic, Place automatically unticked, Start X 61.000, Length 2.000, and Length vs tools in amber: 2.000 mm, shorter than the tool T204 Z1 ball 3.175x22 (3.175 mm) of 2 Finish."></a>
<figcaption><b>Figure 3.</b> The tab is 2 mm long and the tools are 3.175 mm across. <b>Length vs tools</b> warns before you apply.</figcaption>
</figure>

2. Press **Apply**, then **Generate**.

Apply stores the change and keeps the note on the tab's row; it does not refuse a short tab. The Messages list gets a warning for each tool that is wider than the tab, here two. The first reads "Workholding (setup 'Setup 1'): tab 2 is 2.000 mm long along X, shorter than the tool T104 Z1 O-flute 3.175x25 (3.175 mm) of 1 Rough. Where the held end and the part both stand beside the tab, the tool may be unable to cut the gap to shape; where the part is narrower than the tab, only a collar of stock may be left." Generation then makes a note in the Results of each operation whose path can reach the tab, here both. The note says whether the tool is boxed in beside the tab, so it is information, not a warning to acknowledge; the setup's two warnings stay in the Messages list after generation. The roughing operation's note reads, in full:

> Tab length (operation 'Rough', tool 'Z1 O-flute 3.175x25'): tab 2 (X 61.000 to 63.000) is 2.000 mm long along X, shorter than the tool is wide (3.175 mm). The part is narrower than the tab there, so the tool is not boxed in, but a collar of stock about 2.000 mm wide may be left beside the tab. The path was made: check it before running it.

and the setup's own line on the tab's row is judged the same way, naming the tool and its operation: "Tab 2 (X 61.000 to 63.000) is 2.000 mm long along X, shorter than the tool T104 Z1 O-flute 3.175x25 (3.175 mm) of 1 Rough. The part is narrower than the tab there, so the tool is not boxed in, but a collar of stock about 2.000 mm wide may be left beside the tab".

The baluster's finial ends in a point, so the part is narrower than the tab where they meet. The part side of the gap is open, the tool is not boxed in, and at most a collar of stock is left beside the tab.

A short tab at the other end would read differently. Where the held end and the part both stand beside a tab shorter than the tool, the note says that they do, all round the turn or over part of it, "so the tool is boxed in and may be unable to cut the gap to shape". A tool cannot cut a gap narrower than itself: it cannot reach down to the part beside such a tab, so material may be left there, or the path may not come as close to the part as you expect. Either way, look at that end in the simulation before you go on.

What to change, in order of preference:

- Make the tab at least as long as the widest tool that reaches it. Here, set **Length** back to `4`, or tick **Place automatically** again so it fills the zone.
- Use a smaller tool for the operations that cut near the tab.
- If the operation only cuts part of the model, limit it to a region away from the tab: the check only counts operations whose path can reach the tab ([Limit an operation to a region](limit-to-a-region.md)).

When there is no room for the tab to sit beside the tool at all, the operation adds a **Tab clearance** warning, naming the operation and the tool, that the tool "cannot cut down beside" the tab, with the room it had, and leaves the stock round the tab above it there.

## 4. A tab with no room

An automatic tab needs its zone. Take the zone away:

1. Set **Grip length** to `14` and press <kbd>Enter</kbd>.

The held region now runs from X −13 to 1, 1 mm into the part, so the grip warning comes back ("The chuck grips 1.000 mm of the part here"), and Tab 1 has nowhere to go. The zone line already reads "Head zone: no room for a tab", before you apply, and Tab 1's row turns amber:

> No room at the head: the held region reaches the part. It keeps its last position: move the part or shorten the held region, or untick "Place automatically" and place it by hand.

<figure>
<a href="images/tabs_held/05-no-room.png"><img src="images/tabs_held/05-no-room.png" width="1920" height="1080" alt="The Operations step with the Workholding and tabs section at the top of the Inspector: Grip length 14.000, the amber warning The chuck grips 1.000 mm of the part here (X 0.000 to 1.000 mm), Held span X −13.000 to 1.000 mm, Kept clear to X 3.087 mm and Head zone: no room for a tab; the row of Tab 1, X −5.000 to 0.000, Automatic, carries an amber triangle and the text No room at the head: the held region reaches the part. It keeps its last position: move the part or shorten the held region, or untick Place automatically and place it by hand. The Messages list shows Warnings 7, starting with the Tool length line and two Tool load lines of 1 Rough."></a>
<figcaption><b>Figure 4.</b> The automatic head tab has no room once the grip reaches the part.</figcaption>
</figure>

2. Press **Apply**.

Apply stores the workholding with the 14 mm grip and keeps a warning for the tab. Tab 1 stays where it was last placed, X −5 to 0, which is now inside the held region, and the section says "Head zone: no room for a tab". The operations become stale, because the held region changed.

<figure>
<a href="images/tabs_held/06-apply-warns.png"><img src="images/tabs_held/06-apply-warns.png" width="1920" height="1080" alt="After Apply, the Inspector shows Kept clear to X 3.087 mm and Head zone: no room for a tab; Tab 1's row has an amber triangle and two amber texts, one that starts tab 1 is placed automatically at the head of the part, but there is no room there, and the No room at the head text of Figure 4; Tab 2's row has an amber triangle and its two lines about the tools of 1 Rough and 2 Finish; the Messages list shows Warnings 5, with the Tool length line, the Tab position line for tab 1 and the Held region warning that the grip covers 1.000 mm of the part (X 0.000 to 1.000); both operations have the amber stale mark and the Generate button reads Generate stale (2)."></a>
<figcaption><b>Figure 5.</b> Apply stores the workholding and warns about the tab with no room. Nothing is refused. The other two of the five warnings, below the lines shown, are the setup's lines about the short tab 2 (see section 3).</figcaption>
</figure>

The warning in the Messages list reads:

> Tab position (setup 'Setup 1'): tab 1 is placed automatically at the head of the part, but there is no room there: the held region at the start (or the start of the stock) reaches the part. It keeps its last position; move the part or shorten the held region, or untick "Place automatically" and place it by hand.

A tab with no room is a warning because the job can still be made: the tab only takes up space that the grip already holds. Read it as "this tab is not doing what you set it up to do". Apply also stores and warns when two tabs overlap.

To fix it, do one of these, then press **Apply** again:

- Shorten the grip so the zone comes back (here, `8` again).
- Move the part along the stock (**Offset along X** under **Part position**), or lengthen the stock.
- Untick **Place automatically** on the tab and place it by hand inside a zone, or remove it with **...** on its row.

## Read the result

After step 2 the stored setup has an 8 mm grip from X −13 and two tabs, X −5 to 0 and X 61 to 65, each 6 mm across. Generation treats them as part of the shape, so no path cuts into them; look at both ends in the simulation to see what is left round them. The project panel shows "1 held · 2 tabs" beside **Workholding**.

A warning about a tab is about whether the tool can cut beside it, not whether the part will hold: the program does not work out the cutting forces on a tab. Choose the tab's diameter for your material, and look at it in the simulation.

## Common mistakes

"No tabs are stored. The part stays joined to the stock at the held end."
: Not a mistake on its own: the part is held by its uncut end. Add tabs when an operation will cut the part free of the held end.

"Workholding (setup 'Setup 1'): it has changes that are not applied."
: You changed the workholding and did not press **Apply**. The view shows the change, but generation does not use it.

"Tab length (operation ...): ... shorter than the tool is wide"
: The tab is shorter than the tool. The note says whether the tool is boxed in beside it (the held end and the part both stand beside it) or the part is narrower than the tab, as at the baluster's finial. Where it is boxed in, make the tab longer, use a smaller tool, or keep the operation away from it.

"No room at the head: the held region reaches the part."
: An automatic tab has no zone. Shorten the grip, move the part, or place the tab by hand.

"The part comes to a point at X 61.000 mm, so there is no diameter to base a default tab on; add the tab by hand."
: **Add default tabs** sizes a tab from the part's diameter at its end, and the baluster's finial ends in a point. **Tail tab** still adds a tab of the default 6 mm diameter there.

The grip covers part of the model
: "The grip at the start of the stock covers 7.000 mm of the part ... which is never machined". That length stays as bar. Shorten the grip, or lengthen the stock as in step 1, if it should be cut.

Related: [Stock and the held region](../concepts/stock-and-held-region.md), [Tabs](../concepts/tabs.md).
