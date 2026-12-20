# Tabs

When a rotary job cuts the whole length of a part, the part can come free of the stock before the job ends, and a loose part turning in the machine can be thrown. A [tab](../glossary.md#tab) is a short piece of material left between the part and the stock, so the part stays joined until you cut it away by hand, after the job. [Stock and the held region](stock-and-held-region.md) explains the held region at the chuck, which the tabs sit beside.

> [!WARNING]
> A tab that is too thin, or a part that is not held at both ends, can let the part break free while the stock turns. Check every tab against your material and your cutting forces. The program checks the tabs' positions and lengths, not whether they are strong enough.

## Where tabs go

Tabs lie in the **head zone** or the **tail zone**: the gap between the part and the held region (or the end of the stock) at each end of the part. The Workholding section of the setup shows each zone, for example "Head zone X -5.000 to 0.000 mm" (measured from the work zero, so a zone before the part is negative when the work zero is at the start of the part), or says when there is no room for a tab. A tab that is not wholly in a zone is an error, and operations that can reach it cannot be generated.

Every operation leaves the tabs uncut, and the simulation keeps them, so they show as part of the finished surface.

## The shape of a tab

A tab is a **Cylinder** or a **Frustum** (a cone with a flat end), set by:

Start X and Length
: Where it starts along the rotary axis, measured from the work zero (**Zero at X**), and how long it is.

Diameter
: Its diameter; a frustum has a **Diameter at start X** and a **Diameter at end X**.

Placement
: **On the axis**, one tab on the rotary axis; or **Around the axis**, several tabs evenly spaced round it, set by **Count**, **Start angle** and **Offset from axis**.

A tab shorter along X than a tool is wide can leave a collar of stock beside it, because the tool cannot get down into the gap. The program tells you with a note, "Tab length (operation ..., tool ...): ...", in the **Results** tab and as a `note:` line on the command line, and makes the path. The note says where the tool is boxed in: where the held end and the part both stand beside the tab, all round the turn or over about so many degrees of it, so the tool may be unable to cut the gap to shape; or, where the part is narrower than the tab (the point of a cone, for example), that the tool is not boxed in and only a collar of stock may be left. It is information, and the export does not ask you to acknowledge it. Check that end in the simulation before running the program.

A tab must also meet the part. A tab that stops short of the part's end, or that is narrower than the gap between the axis and an end that does not reach the axis (the end of a pin off the axis, for example), holds nothing there, and the part may drop or shift when it is cut free. That is a warning, "Tab (setup '...'): tab 1 (diameter 4.000 mm) does not meet the part at its head end: ...", in Setup, in Messages, in the command line's setup report and in the export's checks. Before it writes any G-code, the export asks you to tick "I have read the tabs listed for this result that hold nothing, and I know the part may drop or shift when it is cut free"; on the command line, pass `--acknowledge-unheld-tabs`. Make the tab wider or longer, or move it.

## Adding tabs

In the setup's **Workholding** section:

- **Add default tabs** adds one tab at the head and one at the tail: frustums with the small end on the part, sized from the part.
- **Head tab** or **Tail tab** adds a tab that fills the gap at that end of the part, a cylinder a quarter of the stock's diameter across. With **Place automatically** it follows the part, the stock and the held regions when they change. Where the part narrows to a small end, check the tab is not wider than the part there.
- **Add tab** adds one you place by hand.

Edits are a draft until you press **Apply**, which checks them against the part and the tools and stores them in the setup; **Revert** drops them. While a draft is not applied, Messages warns that the toolpaths, the simulation and the G-code still use the stored tabs. **Check against the part and tools** runs the same check without storing anything.

Apply refuses only a tab outside the zones: it stores nothing and marks the row with the reason. It stores, with a warning kept on the tab's row, a tab shorter than the tools are wide, an automatic tab that has no room at its end of the part (it keeps its last position), and an automatic tab that overlaps one placed by hand. Read those warnings: the part is still held, but you may want to move the part, shorten the held region or remove a tab.

A tab you placed by hand stays where it is when you change the stock, so a new **Start X**, **Length** or **Diameter** can leave it outside the stock. Such a value is refused, and the message names the tab and both ways out, for example "Workholding (setup 'Setup 1'): tab 1 (X -6.500 to -5.500) is not inside the stock (X -5.000 to 9.000). Change Start X, or move or remove tab 1 under Workholding and tabs and press Apply. Not applied." The value stays in its box and does not stop you: move or remove the tab and press **Apply**. The box then says the value is allowed now, and <kbd>Enter</kbd> applies it. A held region that would no longer fit is named the same way.

## After the job

The tabs are still there when the program ends: cut through them with a saw or a knife, and finish the marks by hand. Plan for that when you choose their size and place.
