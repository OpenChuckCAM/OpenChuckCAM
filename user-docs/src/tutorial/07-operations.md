# 7. Add the operations

An [operation](../glossary.md#operation) is one machining job with one tool. You will add two: a [roughing](../glossary.md#roughing) operation that removes most of the material quickly, and a [finishing](../glossary.md#finishing) operation that cuts the final surface. [Roughing and finishing](../concepts/roughing-and-finishing.md) explains why there are two.

Choose **+ New operation**. The list of [strategies](../glossary.md#strategy) shows what the program can do:

<figure>
  <img src="images/11-strategy-list.png" width="1920" height="1080"
       alt="The strategy list open in the Add operation dialog: Rotary roughing and Facing under Roughing; Helical, Axial, Indexed and Simultaneous 4-axis finishing, Rest machining, Pencil clean-up and a greyed Face flow finishing under Finishing, with a note under it that it needs a STEP model. Facing, Rest machining and Pencil clean-up are marked ignores selections. The list continues below the edge of the dialog.">
  <figcaption><b>Figure 1.</b> The strategy list, grouped under Roughing and Finishing. The Specialist group is further down the list.</figcaption>
</figure>

Each entry has a one-paragraph description. Face flow finishing is greyed because it needs a STEP model, and the list says so under it; Swarf, in the Specialist group further down, is greyed for the same reason.

## Roughing

1. Name the operation **Rough** and keep **Rotary roughing** as the strategy. The setup (Setup 1), the tool (Z1 O-flute 3.175x25) and the material preset (the setup's Hardwood) are already right.
2. Press **Add**.

<figure>
  <img src="images/09-add-roughing.png" width="1920" height="1080"
       alt="The Add operation dialog with the name Rough, strategy Rotary roughing and its description, Setup 1, the tool Z1 O-flute 3.175x25 and the material preset Setup's stock material: Hardwood.">
  <figcaption><b>Figure 2.</b> The Add operation dialog for the Rough operation.</figcaption>
</figure>

3. In the Inspector, set **Stepdown** to **1** mm. This field starts empty: the program does not guess how deep a layer should be. Setting a cutting value on the operation changes its **Material preset** from the setup's Hardwood to "No preset", because the operation now has a value of its own instead of the tool's cutting data for Hardwood; that is expected here, and the other cutting values stay as the preset gave them.

<figure>
  <img src="images/10-roughing-settings.png" width="1920" height="1080"
       alt="The Rough operation's Inspector, scrolled to the Entry, links and retract section: Entry is Straight ramp, with Ramp angle 3 degrees. Above it the cutting feed is 1000 mm/min, the stepover 2.2225 mm, the stock to leave 0.3 mm and the stepdown 1 mm.">
  <figcaption><b>Figure 3.</b> The Rough operation's settings: stepover 2.2225 mm, stock to leave 0.3 mm, stepdown 1 mm and, under Entry, links and retract, a Straight ramp at 3 degrees.</figcaption>
</figure>

Messages, under the view, now warns that this tool "may be too long to clear the workholding within the Z travel": its **Stick-out** in the tool library is 29.3 mm (its overall length less the 12.7 mm a standard tool setup holds inside the collet), so on the Z1 its tip rises at most 42.7 mm above the axis, inside the 45 mm the chuck and its jaws need. On your machine, measure how far your tool sticks out and set its **Stick-out** in the tool library, set the setup's **Minimum clearance** to suit your stock and jaws, or use a tool that sticks out less. This tutorial keeps the tool, and you acknowledge the warning when you export ([step 10](10-export.md)).

The rest comes from the tool and the strategy. Three to look at:

- **Stepover 2.2225 mm** is 70 % of the tool's diameter, from the tool's cutting data.
- **Stock to leave 0.300 mm**: roughing stops 0.3 mm short of the part so that the finishing tool has a little to cut.
- **Entry Straight ramp**, under **Entry, links and retract**: a new roughing operation goes down into each layer at a shallow angle along its pass instead of plunging straight down, which is easier on the tool. It makes the program longer. Figure 3 shows it with the **Entry, links and retract** section open.

The **cutting feed** shown is the programmed [feed](../glossary.md#feed). The machine profile's own feed limits can slow moves that turn A; after a run, the Inspector says how many moves were slowed, and the export dialog in [step 10](10-export.md) reports the effective feed. [Stepover, stepdown, scallop and stock to leave](../concepts/stepover-and-stock-to-leave.md) says more about these settings.

## Finishing

1. Choose **+ New operation** again.
2. Choose **Helical finishing**, name it **Finish** and pick the tool **Z1 ball 3.175x22**.
3. Press **Add**.

<figure>
  <img src="images/12-finishing-settings.png" width="1920" height="1080"
       alt="The Finish operation's Inspector: ball tool T204, cutting feed 500 mm/min, stepover 0.453571 mm, stock to leave 0.000 mm, Allowed excess 0.010 mm, Passes Spiral, and Face free ends, Limit tool load, Finish to a point and Adaptive spacing ticked.">
  <figcaption><b>Figure 4.</b> The Finish operation's settings, with the ball tool T204, no stock to leave, and <b>Adaptive spacing</b> ticked near the end of <b>Pattern and tolerance</b>.</figcaption>
</figure>

Helical finishing follows the surface in a spiral around the part as the tool moves along it. Its stock to leave is 0, so it cuts to the model. The strategy's description warns that "the tool may not reach tight inside corners": a ball of this size cannot cut a sharper corner than its own radius.

### Turn off adaptive spacing

New finishing operations have **Adaptive spacing** ticked. The program then measures the material left between neighbouring passes and adds passes where more than the **Allowed excess** (0.01 mm by default) would be left. On this piece, with this tool, it adds 80 passes, which makes the finish about three times as long: about 52,000 moves and 76 minutes of programmed time, against about 20,000 moves and 27 minutes without it. On some parts it cannot confirm the excess everywhere before it reaches its limits; it then keeps the path made so far, marks it as partial, and asks you to accept that before it writes any G-code. This tutorial keeps the program short and its figures the same as the pictures:

1. Scroll down the Inspector to **Adaptive spacing**, near the end of **Pattern and tolerance**.
2. Untick **Adaptive spacing**.

<figure>
  <img src="images/12b-adaptive-spacing-off.png" width="1920" height="1080"
       alt="The Finish operation's Inspector scrolled to the end of the Pattern and tolerance section, with Adaptive spacing unticked, Finish to a point and Limit tool load ticked, Scallop height 0.000 mm and Passes set to Spiral.">
  <figcaption><b>Figure 5.</b> <b>Adaptive spacing</b> unticked. Further up, <b>Allowed excess</b> has become <b>Scallop height</b>, which stays at 0, so the stepover alone sets the spacing.</figcaption>
</figure>

[Adaptive spacing](../glossary.md#adaptive-spacing) is worth trying on your own parts; read its warning, if it gives one, before you use the program. **Passes** can be **Spiral** (one continuous helix, the choice here) or **Rings** (separate rings, one after the other).
