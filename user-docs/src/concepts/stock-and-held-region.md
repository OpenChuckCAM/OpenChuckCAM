# Stock and the held region

## Stock

The [stock](../glossary.md#stock) is the material you start with: on a rotary machine, usually a round bar or a square block. The program cuts the part out of the stock, so it needs to know the stock's shape, size and position along the axis. With that it knows where material is, where the cutter can move fast through air, and how much each pass removes.

In the program's Setup step you choose the stock's shape:

| Shape | Use it for |
| --- | --- |
| Cylinder | A round bar. You give its diameter and length. |
| Box | A square or rectangular block. |
| Bounding box | A box that just surrounds the part, with an allowance you set. |

The program can fill in a size that surrounds the part with a small allowance. Measure your real stock and enter its true size: if the real stock is larger than the project's, the first passes cut more than the program planned.

You also choose the stock's [material](../glossary.md#material). The tool library holds cutting data for each material, which the operations use for their speeds and feeds.

## Where things sit along X

A setup has two origins along the rotary axis.

The **rotary reference point** is a point on the machine. The [machine profile](../reference/machine-profiles.md#rotary-axis) gives its place as **Rotary reference X**, a machine coordinate. On the Makera Z1 it is the centre of the headstock face, the face the chuck is mounted on. On a machine of your own it is wherever its profile says; the program does not know what is there.

The **work zero** is the program's X0, the origin the view marks. **Zero at X** says where it is, measured from the rotary reference point, and you set it on the machine as the work offset (G54).

Every position you type or read in a setup is measured from the work zero: where the stock starts, the held regions, the tabs and the part's **Position**. So is every position in a message, in the **Results** tab and in the G-code, so you can compare them directly. A position before the work zero is negative. Only **Zero at X** itself is measured from the rotary reference point, and only the machine profile's values are machine coordinates; a message that gives one of those [labels it](../reference/messages.md#positions-along-the-axis).

Four values place things along X, and each moves only one thing:

| Value | Where | Measured from | What it moves |
| --- | --- | --- | --- |
| **Start X** (**X from** and **X to** for a box) | Stock | The work zero | The stock, with its held regions and the tabs placed from them. Tabs you placed by hand stay where they are on the part. |
| **Offset along X** | Part position | Nothing: it is a distance | The part only, within the stock, from where its placement in the Model step puts it. **Position** shows where the part is then, from the work zero. |
| **Zero at X** | Work offset and clearance | The rotary reference point | The work zero only. The stock, the held regions and the tabs stay where they are on the machine, so the numbers shown for them change by the same amount the other way. |
| **Rotary reference X** | Machine profile | The machine's own zero (machine X) | Where the rotary reference point is on the machine. It is the machine's, not the setup's. |

The machine X of a position is **Rotary reference X** plus **Zero at X** plus the position. The program uses it to check the stock, the part, the work zero and every move against the machine's X travel.

<figure>
<svg viewBox="0 0 720 300" width="720" height="300" role="img" aria-labelledby="along-t along-d" style="max-width:100%;height:auto">
<title id="along-t">Where things sit along X</title>
<desc id="along-d">A side view along the rotary axis. At the left is the headstock; its face, where the chuck is mounted, is the rotary reference point. The chuck and its jaws stand in front of the face. The stock starts past the chuck, and the jaws grip its first length, the held region. The part sits inside the stock, moved along by Offset along X. The work zero, the program's X0, is in the part, at Zero at X from the rotary reference point. Start X is measured from the work zero back to the start of the stock, so it is negative here. Below, a bar shows the machine's X travel, which reaches a little behind the headstock face.</desc>
<g fill="none" stroke="currentColor" stroke-width="1.5">
<rect x="20" y="60" width="70" height="140"/>
<line x1="90" y1="40" x2="90" y2="225" stroke-dasharray="4 3"/>
<rect x="90" y="85" width="60" height="90"/>
<line x1="150" y1="100" x2="190" y2="100"/><line x1="150" y1="160" x2="190" y2="160"/>
<rect x="160" y="102" width="420" height="56"/>
<path d="M160 102 l30 56 M175 102 l15 28 M160 130 l15 28" stroke-width="1"/>
<rect x="215" y="110" width="300" height="40" rx="12"/>
<line x1="10" y1="130" x2="700" y2="130" stroke-dasharray="10 4 2 4"/>
<line x1="230" y1="60" x2="230" y2="275" stroke-dasharray="2 3"/>
<line x1="90" y1="250" x2="230" y2="250"/><path d="M230 250 l-7 -4 v8 z"/>
<line x1="230" y1="270" x2="160" y2="270"/><path d="M160 270 l7 -4 v8 z"/>
<line x1="90" y1="290" x2="215" y2="290"/><path d="M215 290 l-7 -4 v8 z"/>
<line x1="40" y1="232" x2="690" y2="232" stroke-width="4"/>
</g>
<g fill="currentColor" font-size="13" font-family="inherit">
<text x="22" y="54">Headstock</text>
<text x="96" y="34">Rotary reference point</text>
<text x="96" y="80">Chuck</text>
<text x="163" y="182">Held</text>
<text x="330" y="96">Part</text>
<text x="530" y="96">Stock</text>
<text x="236" y="72">Work zero (program X0)</text>
<text x="560" y="224">Machine X travel</text>
<text x="238" y="254">Zero at X, from the rotary reference point</text>
<text x="238" y="274">Start X, from the work zero (negative here)</text>
<text x="223" y="294">Offset along X, a distance</text>
</g>
</svg>
<figcaption><b>Figure 1.</b> Along the rotary axis. The rotary reference point is on the Makera Z1 the headstock face. Zero at X is measured from it to the work zero, the program's X0. Start X is measured from the work zero to the start of the stock, here back towards the chuck, so it is negative. Offset along X is how far the part is moved. The machine's X travel is a range of machine X.</figcaption>
</figure>

### A worked example on the Makera Z1

The Z1's **Rotary reference X** is −198.39 and its X travel is −207.000 to −1.000. Take a setup whose **Zero at X** is 17.990, as in the guide's example projects: the work zero is 17.990 mm from the headstock face, at machine X −180.400.

- A stock with **Start X** −1.000 starts 1 mm before the work zero, 16.990 mm from the headstock face, at machine X −198.390 + 17.990 + (−1.000) = −181.400. That is inside the travel.
- A stock with **Start X** −82.760 starts at machine X −198.390 + 17.990 + (−82.760) = −263.160. That is 56.160 mm past the travel, and the setup checks say so, with the position from the work zero and the machine's own X, each labelled: "the start of the stock, at X −82.760 (machine X −263.160), is 56.160 mm past the machine's X travel, which reaches machine X −207.000 to −1.000 …".
- Any **Start X** of −26.600 or more is inside the travel, but anything below −17.990 is behind the headstock face. On a copy of the built-in Makera Z1 the setup checks warn about that too, and give the position from the rotary reference point, labelled: "the stock starts at X −1.000 from the rotary reference point, 1.000 mm inside the headstock …" for a **Start X** of −18.990.
- To be clear of the chuck, the stock must start at least the chuck's length from the headstock face. That length depends on your chuck and on how the jaws are fitted and grip, so measure it, on your machine, from the headstock face to where the jaws grip the stock. The stock starts **Zero at X** plus **Start X** from the headstock face, so make that sum at least the length you measured. A **Start X** (**X from**, for a box) below 0 starts the stock before the work zero, so it takes that much away from the sum: with the work zero at the start of the part, set **Offset along X** and **Zero at X** to the length you measured plus the stock you leave before the part. For a chuck 18 mm long and **Start X** -1, that is 19 or more. A **Bounding box** stock has no **Start X**: it follows the part, so move the part (**Offset along X**) until the stock starts at least that far along, and the work zero with it. Its held regions move with it; the automatic tabs are recalculated between the part and the held region, or the stock end where there is no held region, and tabs you placed by hand stay where they are.

The warning for a stock behind the rotary reference point is given only on a copy of the built-in Makera Z1, whose rotary reference point is known to be the headstock face. On another machine's profile it may be the chuck face, where a gripped stock rightly starts behind it, so no such warning is given there: check it yourself. No check covers the chuck itself.

## The held region

The chuck grips a length at one end of the stock. That length must never be cut, and no toolpath may go there. In OpenChuckCAM it is the [held region](../glossary.md#held-region): you tick **Held at the start** and set the **Grip length**, the length the jaws cover.

If you also support the far end, for example with a [tailstock](../glossary.md#tailstock), tick **Held at the end** in the same way.

No tool comes within 0.500 mm of a held region: every tool keeps its own radius (or its shank's, if that is wider) and 0.500 mm from the grip, so the surface right beside the grip is not cut, and an inside corner beside it may keep more. Each held region's **Kept clear** row says where the tools' tips stay clear to, for the widest tool of the setup's operations, for example "to X −1.500 mm". An operation cut short there says so in a note.

> [!WARNING]
> A held region is a length along the axis, not a solid body. OpenChuckCAM does not model the chuck, its jaws or a tailstock, and does not check them against the tool or the holder. Check these clearances yourself, on the machine, before you run a program.

## When the part comes free

When the last material joining the part to the held stock is cut, the part comes free and can fall or be caught by the cutter. If your job cuts the part free, leave [tabs](tabs.md): small bridges of material, cut through by hand afterwards. Many turned parts never come free, because one end stays joined to the held bar; the program warns you when it cannot tell.
