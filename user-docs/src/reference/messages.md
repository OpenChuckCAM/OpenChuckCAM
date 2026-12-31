# Messages and item states

The program tells you about problems in three places: the marks on the items in the project panel, the overall status at the top right, and the **Messages** tab of the dock. This page says what each means and what to do. None of them says that a program is right for your machine: generated G-code must be verified by you before it is run on a machine.

## Message levels

Error
: A red triangle. The item cannot be used as it is: an operation cannot be generated, a selection set cannot be used, a file failed its check. Export is blocked while an enabled operation is in error. Read the message, fix the cause it names, and generate again. To export the other operations meanwhile, turn the failed one off.

Warning
: An amber triangle. The item can be used, with a caveat: a path made with a warning, an operation not simulated, unconfirmed machine values. The export goes ahead and lists the warnings, so read each one and decide whether it matters for your job.

Warning to acknowledge
: An amber triangle whose tooltip starts "Needs acknowledging:". A warning that may be a collision of the tool, its shank or its holder with the part, the stock, a tab or a held region: the stock deeper than the tool's flutes, swarf cutting into a face next to it, a check set the tool touches, a part that can be cut free and thrown, a rapid move that removes material, a safe cylinder that does not clear the stock, or a tool too long to clear the workholding. Messages lists these first among the warnings. The export writes nothing until you tick that you have read them, and the command line until you pass `--acknowledge-collision-warnings`. A partial path is accepted with a tick of its own, and so is a tab that does not meet the part and so holds nothing (the command line needs `--acknowledge-unheld-tabs`). [Operations and strategies](operations.md) lists which checks ask for the tick.

Information
: A blue "i". A note about what the program did, such as how many links stayed low or that an STL file has only triangles. Nothing to do, but worth reading once.

## How a message reads

Every message starts with what it is about, then says what happened, why and what to change:

```text
Flute length (operation 'Finish', tool 'Z1 ball 3.175x22'): the stock stands up to 27.249 mm above the tool's tip …
```

The first words name the check ("Flute length", "Held region", "Feed limit"), the same in Messages, the **Results** tab, the export checks and on the command line. The brackets name the items it is about as they are called now: the operation, and the tool when its size or flutes matter; or the setup, the model or the tool. Rename an operation, a setup or a model and its messages follow. A few more examples:

```text
Clearance (setup 'Setup 1'): the safe cylinder (radius 15.000 mm) does not enclose the stock (radius 200.000 mm).
Model file (model 'part.stl'): the file has changed since it was added. The toolpaths will use the file as it is now.
Rapid cut (operation 'Rough'): move 9 is a rapid that goes 0.250 mm into the stock, deeper than the simulation's cell of 0.100 mm, and removes 0.123 mm³ of material.
Tool load (operation 'Finish', tool '3.175 mm flat'): 892 stretches of the path have a cut section (the material removed per millimetre the cutting edge in the material travels) above 12.70 mm², …
```

### Positions along the axis

A position along the rotary axis with no label, such as "X 21.203" or "X 12.990 to 17.990", is measured from the setup's work zero (**Zero at X**), the origin the view marks. It is the X the G-code, the playback position and the setup's own fields use, so you can compare a message with the program directly. A position before the work zero is negative. Three labels mark a position measured from somewhere else:

"machine X"
: The machine's own coordinates: the travel limits and **Rotary reference X** of the [machine profile](machine-profiles.md). A message about the travel gives both, for example "at X -82.760 (machine X -263.160)".

"from the rotary reference point"
: Measured from the machine's rotary reference point, on the Makera Z1 the headstock face. **Zero at X** itself is given this way, and so is where the stock starts when it starts inside the headstock.

"model X"
: A position on the model before any setup: an imported model's size and its placement.

A length, a distance or an angle has no label: it is the same wherever it is measured from. [Where things sit along X](../concepts/stock-and-held-region.md#where-things-sit-along-x) has a drawing.

An operation that cannot be generated reads the same way, by the check that refused it: "End facing (operation 'Face'): …", "Stepover (operation 'Rough'): must be above 0 mm." (a setting is named as the operation shows it), "Tool (operation 'Finish'): it has no tool."

## The Messages tab

The **Messages** tab of the dock lists every current message; its name shows how many errors and warnings there are, for example "Messages (3)". The chips **Errors**, **Warnings** and **Information** show or hide each level.

Information in Messages is about the project, not a run: a model's file notes, a model linked from outside the project folder, and a finished export. It is not counted in the tab's name and does not change the item's mark. What a run found at the information level is in the **Results** tab.

A rapid move that goes deeper into the stock than one cell of the simulation is a warning to acknowledge before the files are written (one no deeper is information in the **Results** tab), and short blocks left in the program (the machine's short-block mode is Report) are a warning. Both mark the operation while its path is current.

Each message has up to two links:

- the name of the item it is about, which selects the item in the project panel and the view;
- an action, which goes straight to the fix.

| Action | What it does |
| --- | --- |
| **Show** | Selects the item. |
| **Show setting** | Opens the item at the setting the message names, brings it into view and marks it, whether it is a number, a tick box or a list: an operation's setting in its inspector, a setup's (its clearance radius, safe Z or machine) in the Setup step, a tool's in the tool library. The mark stays until you enter a value there. |
| **Show in view 1** (2, 3 ...) | On the warning of simultaneous finishing or rest machining that lists the areas the tool cannot reach: turns the view to that area, up to the five largest. |
| **Review setup** | Opens the Setup step on that setup. |
| **Edit workholding** | Opens the setup's Workholding section. |
| **Reselect** | Starts picking the selection set again. |
| **Generate** | Generates the out-of-date operations. |
| **Add roughing before this operation** | On a **Tool load** warning: adds a rotary roughing operation before the one the warning is about, so that it meets less stock (see [Tool load and removal rate](../concepts/simulation.md#tool-load-and-removal-rate)). |
| **Show result** | Opens a kept export result again. |
| **Save** | Saves the project, for changes that are lost unless saved. |
| **Undo** | Undoes the change the warning is about, as **Edit > Undo** does. |
| **Open project** | On a recovery message about a project in another folder: opens that project, where its recovery copy is offered. |
| **Locate folder** | On a recovery message about a project that is not where it was: asks for its new folder, or lets you forget the project (see [Troubleshooting](../troubleshooting.md#messages-about-recovery-copies)). |

### Work that is lost unless you save

Some warnings stay until you save the project, because the work they are about is kept only in memory:

- "Recovered checkpoint: ..." after you recover a project from a recovery copy. The recovered changes are lost when the project closes unless you save it. Click **Save**.
- "Tool numbers: ..." after the export changed the tool numbers. The program you wrote uses the new numbers, but the project reopens with the old ones until you save it, and the next program would not match your tool table. Click **Save** to keep them, or **Undo** to put them back.

A recovery copy that could not be written is an error, "Recovery checkpoint: ...": the changes since the last copy are not protected if the program closes unexpectedly. Save the project, and see [Troubleshooting](../troubleshooting.md). The other recovery notices, led by "Recovery:", are warnings.

A pick that was dropped because the part changed before it was added is an error, "Pick: ...", on the selection set or the setup's workholding, until you pick again.

### When a command fails

A command you gave that fails outright (a save, an undo, an import) opens a dialog. Its title names what failed, for example "Save failed", and its text starts with the same words: "Save: the folder cannot be written."

### The time left of a running job

While a job runs, the status bar and the **Jobs** tab show its progress as one percentage, which never goes back. Once the job has run for about ten seconds, they also show an estimate of the time left, such as "Generating… 42 %, about 3 min left". It is worked out from the progress so far, with the last few minutes counting for more, and rounded up: the longer the job has left, the more it is rounded. Between steps of the work it counts down. It can rise while the work slows down or the percentage stands still for longer than the job's steps usually take, and fall when it speeds up. It is only as even as the percentage: when a quick operation is followed by a slow one, it starts too short and rises over the first few minutes of the slow one. It is only an estimate, and it changes nothing that is made: the toolpaths and the G-code are the same whether you watch it or not. A cancelled or finished job has none.

### What you did is in the Jobs tab

"Saved ...", "Opened ...", "Added ..." and "Copied 2 models into the project folder" are not messages. They are listed in the **Jobs** tab with how long ago they happened, and no count includes them.

The **Results** tab holds the full text of the last run, grouped by operation, with the same three level chips. Each line takes its message's level, and a warning appears once. The moves the machine's feed limits slowed are one line for each operation, and notes about consecutive moves that say the same thing are one line. **Copy all** copies every line, with the build information, for a bug report.

On the Setup step, the **Setup checks** tab lists the checks of the selected setup.

## Item states

Each item in the project panel has a mark; the legend under the panel names them, and the mark's tooltip says why.

| Mark | State | Means |
| --- | --- | --- |
| Green circle | Up to date | Generated, and nothing it reads has changed since. |
| Amber diamond | Stale | Something it reads changed, or it was never generated. Generate again. |
| Blue ring | Running | A job is working on it. |
| Half-filled blue circle | Finalising | Its own work is done; the run it is part of has not finished. |
| Amber triangle | Warning | It can be used, with a caveat (above). A tooltip that starts "Needs acknowledging:" is a possible collision the export asks you to acknowledge. |
| Red triangle | Error | It cannot be used (above). |
| Grey ring, name struck through | Off | You turned it off; it is not generated or written. |

## The overall status

At the right end of the bar along the top, one badge sums up the project: "Nothing to report", "Needs attention" or "Error to fix", the worst of the four steps. Its tooltip lists what is not right on each step. Click it to go to the first problem: a missing value, then an error, then an out-of-date operation, then a warning.

"Nothing to report" means only that the program found nothing more to report. It does not mean the program is right for your machine.

The status bar at the bottom also shows how many machine values are not confirmed, as a link to the machine section (in a window too narrow for the whole bar, the link is left out; make the window wider to see it); see [Confirm machine profile values](../how-to/confirm-machine-values.md).

## On the command line

`openchuck-cli` prints errors as `error: ...`, warnings as `warning: ...` and information as `note: ...` on standard error, and ends with exit code 1 on an error. The notes are those of the **Results** tab: one line for each operation the machine's feed limits slowed, and one line for notes about consecutive moves that say the same thing. See [Command line](command-line.md).
