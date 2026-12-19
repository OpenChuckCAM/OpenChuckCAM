# 8. Generate the toolpaths

1. Press **Generate stale (2)** at the bottom right. "Stale" means the operation has no up-to-date [toolpath](../glossary.md#toolpath).
2. Wait until the status bar reads **Ready** again. In the project tree **2 Finish** shows a green dot: it is up to date. **1 Rough** is up to date as well, and shows a warning triangle because of the two warnings described below. Beside each is its estimated time, 54:12 and 26:44.

The status bar shows the progress. On this part it takes a few minutes on a computer with no graphics card, and less with one. After about ten seconds the status bar also gives an estimate of the time left, such as "about 3 min left". It is worked out from the progress so far, with the last few minutes counting for more, so it can rise when the work slows down and fall when it speeds up. When a quick operation is followed by a slow one it starts too short and rises.

<figure>
  <img src="images/13-generated.png" width="1920" height="1080"
       alt="The toolpath of the Rough operation drawn in orange over the part in the front view, with the Finish path hidden by its eye icon. In the project tree 1 Rough has a warning triangle and the time 54:12, and 2 Finish a green dot and 26:44. Messages lists four warnings: the tool length, two Tool load warnings on Rough, and one below the edge of the list.">
  <figcaption><b>Figure 1.</b> The roughing toolpath in orange in the front view, with the held region hatched on the left. The Finish path is hidden.</figcaption>
</figure>

The orange lines are the roughing toolpath in the front view, with the held region hatched on the left. The eye icon beside an operation shows or hides its path in the view; hiding a path changes only the view, never what is machined.

The legend at the top left of the view names the kinds of move by colour: **Cut**, **Link**, **Rapid**, and **Entry and exit** with its three kinds, **Plunge**, **Lead-in and ramp** and **Lead-out**. Each has a tick box: untick one to hide those moves, for example the rapids while you look at the lead-ins. The same choices are in the view's **Show** menu (<kbd>V</kbd>) under **Toolpath moves**, and in **View > Toolpath moves**. On the Simulate step the legend of moves is at the top left of the view while **Toolpaths** is ticked in **Show**. While a kind is hidden, a label beside **Show** says which, such as "Hidden: Rapid". On a Facing operation the legend also has **Cutter sweep**, a diagram of the cutter's passes; it is hidden until you tick it, and it goes when the toolpaths are hidden. To show every kind again, choose **Show all moves** in **Show** or in **View > Toolpath moves**. The choice is yours and is kept on this computer for every project. It changes only what the view draws: the G-code, the simulation and the checks are the same, and in playback the tool still moves along the hidden moves.

Use the view buttons (**Front**, **Top**, **Iso**, **Fit**) and the mouse to look around.

The Messages list under the view holds four warnings, so the project chip still reads **Needs attention**. Two you have met: the tool-length warning from [step 7](07-operations.md) and the setup's grip warning from [step 5](05-hold.md). The other two are **Tool load** warnings on **1 Rough**. A new operation has **Limit tool load** on, which cuts the deepest stock in extra layers so that the tool is not overloaded. Here it says that it "left 3 heavy stretches shorter than three tool diameters as they are" and "could not keep 2 heavy stretches within the largest cut section", and where each is, with X measured from the work zero. They are a few short places where the first passes meet more stock than the tool's cutting data allows for; the path was made. In hardwood on a small machine, look at those places in the simulation, and take a smaller **Stepdown** if you want them gone. [Tool load and removal rate](../concepts/simulation.md#tool-load-and-removal-rate) explains the measure. Click a message to see what it is about. The **Results** tab also has a note on **2 Finish**: no part of the tool comes within 0.500 mm of the held region, so the surface right beside the grip is not cut. That is what this tutorial means to do: the grip leaves the plain end uncut.

Press **Continue to simulate**.
