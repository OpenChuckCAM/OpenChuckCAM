# Owner check for #844: a new simultaneous finish run first on the bar cuts its heavy stretches in layers

**For:** the project owner. **Time:** about 15 minutes, plus two generations. **Where:** the application only, on a build with the pull request for #844 (a nightly once it merges). **Project:** the public crankshaft example, `testdata/examples/crankshaft-simultaneous/crankshaft-project`. Nothing is cut on a machine.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. A Tool load warning says a cut is heavy; no warning does not mean the load suits your tool and machine. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

#844: simultaneous finishing run first on the bar puts the whole flute in the material, with nothing to relieve it. After this change:

- a **new** operation starts with **Limit tool load** on, as does the **Thorough gouge check**;
- simultaneous finishing now makes its layers with the Thorough gouge check on, and proves each layer move with that check. Before, it made no layers and gave a warning.

The tests show this on the public crankshaft STL in a box blank, with a flat end:

| Limit tool load | Stretches past the 12.70 mm² limit | Heaviest cut section |
| --- | --- | --- |
| off | 907 of 2,210 | 92.81 mm² |
| on | 66 of 62,823 | 26.06 mm² |

On, the stretches still past the limit are short ones the relief leaves as they are, and it warns of them. The tests do not cover the STEP example in the round bar with the ball end, how the layers look in the simulation, or how long generation takes on your computer. Only the application can show those.

## What to do

1. Copy `testdata/examples/crankshaft-simultaneous/crankshaft-project` to a folder of your own and open the copy with **File > Open project**.
2. Click **Operations**, then **+ New operation**. Choose **Simultaneous 4-axis finishing** and the tool **Z1 ball 3.175x22**, name it `Finish`, and click **Add**. Do not add a roughing operation: the finish runs first on the bar on purpose.
3. In the Inspector, note whether **Limit tool load** and **Thorough gouge check** are ticked.
4. Click **Generate** and note roughly how long it takes. Then open **Simulate** and run it.
5. In **Results** and **Messages**, note:
   - the **Tool load** line for Finish (its heaviest cut section and the number of stretches past the limit);
   - the information line starting "Limit tool load cut";
   - any warning starting "Limit tool load left out".
6. In **Simulate**, play the finish over the first pin and watch the tool. It should step down in layers above the surface over the heavy stretches, then take the final pass, with no cut into the part.
7. Untick **Limit tool load**, then generate and simulate again. Note the same figures as in step 5.
8. Optional: open the tutorial's finished project (`testdata/examples/baluster/baluster-project`). Its saved operations should still have **Limit tool load** unticked.

## Expected

| Step | Expected result |
| --- | --- |
| 3 | both ticked |
| 5 | a "Limit tool load cut … heavy stretches first" line; the Tool load warning, if any, lists far fewer stretches and a lower heaviest cut section than in step 7; no "left out" warning, or one naming a place you can find in Simulate |
| 6 | layers above the surface over the heavy stretches, then the final pass; no gouge |
| 7 | the Tool load warning with many more stretches and a much higher heaviest cut section (the whole flute in the material) |
| 8 | unticked; the program as before |

Report on #844:

- the figures from steps 5 and 7, with the generation times;
- whether step 6 looks right (a screenshot if it does not);
- whether the default should stay on for new operations.

If generation takes several minutes, say so. On the test build, most of the time on this blank went on proving the links that stay down between passes, not on the layers (the record, decision 0755).
