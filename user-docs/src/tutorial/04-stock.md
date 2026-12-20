# 4. Set up the stock

On the Makera Z1, positions along the axis start from the face of the headstock, where the chuck is mounted: the program calls that point the rotary reference point. The part must start beyond the chuck, so move it along X first, together with the [work offset](../glossary.md#work-offset)'s zero, before you choose the stock. This tutorial uses 19 mm.

> [!WARNING]
> The 19 mm in this example puts the stock 18 mm from the headstock face, the length of the project owner's supplied chuck with its jaws as they were used, and the part 1 mm further. It is not a value for your machine. Measure, on your machine, the distance from the face of the headstock body to the face of your chuck where the stock starts, with your jaws fitted and gripping as you will grip, and add the 1 mm of stock the program leaves before the part: for a chuck 18 mm long, set **Offset along X** and **Zero at X** to 19, so that **Start X** −1.000 lands at the chuck face. A value that is too small puts the stock, and the tool's path, inside the chuck; the program does not check this. The program's X0 is set on the machine with the controller's work offset (G54), so set it there at the same place, and check the program before you cut.

1. In the project tree on the left, choose **Stock** under **Setup 1** (or scroll the Inspector to **Stock**).
2. Under **Part position**, set **Offset along X** to **19** (millimetres) and press <kbd>Enter</kbd>. **Position** now reads X 19.000 to 80.000 mm.
3. Under **Work offset and clearance**, set **Zero at X** to **19** and press <kbd>Enter</kbd>, so that the program's zero is at the start of the part. Positions in the setup are measured from this zero, so **Position** now reads X 0.000 to 61.000 mm: the part has not moved.
4. Under **Stock**, choose the **Cylinder** shape. The program fills in a diameter and length that surround the part with a small allowance: a 24 mm diameter, 63 mm long bar with **Start X** −1.000, which is 1 mm before the part and 18 mm from the headstock face. Leave them.
5. Under **Material**, pick **Hardwood**.

<figure>
  <img src="images/05-stock.png" width="1920" height="1080"
       alt="The Setup step with the Stock section of the Inspector: Shape Cylinder, Diameter 24.000 mm, Length 63.000 mm, Start X −1.000 mm and Material Hardwood. Below it, Offset along X 19.000 mm, Position X 0.000 to 61.000 mm and Zero at X 19.000 mm. In the view the stock is a dashed outline around the part, and the setup checks raise no warnings.">
  <figcaption><b>Figure 1.</b> A cylinder of stock, 24 mm across and 63 mm long, drawn as a dashed outline around the part. The part position and the work offset are both at 19 mm, so <b>Start X</b> reads −1.000 and <b>Position</b> X 0.000 to 61.000 mm.</figcaption>
</figure>

The stock appears as the dashed outline around the part. With **Offset along X** and **Zero at X** left at 0, the stock would start inside the headstock, and the setup checks would say so; they cannot tell where your chuck ends, so they do not check that the stock is clear of the chuck. On your own parts, place the part so that the stock starts at least the chuck's length from the headstock face. [Where things sit along X](../concepts/stock-and-held-region.md#where-things-sit-along-x) shows how these values add up. The [material](../glossary.md#material) choice matters because the tool library has cutting data for each material, which the operations use later. [Stock and the held region](../concepts/stock-and-held-region.md) says more about the stock.
