# Owner check for #706: the recent projects list

**For:** the project owner, on Windows. **Time:** about 15 minutes. **Machine:** none.

> [!NOTE]
> This replaces the look of the list in [the first #706 pack](../706-start-page-and-drops/CHECK.md), which showed each project as a button. Its drag-and-drop steps 4 to 9 still apply.

## What changed

After your comment on the first list, pull request #1050 (merged) rebuilt it as a two-line list ([decision 0735](../../docs/decisions/0735-recent-projects-list.md), accepted). This is the check of OI-2325.

## Steps

Use a current nightly. Make a few copies of [`project/`](project/) in made-up folders (one with a long folder name) and open each once.

1. Close the project (or start the program). Expected: the card lists the projects newest first, two lines a row: the name, and under it the folder that holds it, muted, shortened with "…" if it is long; "Just now" or "N min ago" at the right. Rest the pointer on a row: the full path shows. A long folder keeps its drive and its last folder.
2. Click on empty space in a row (not on its text). Expected: the Open project dialog with that folder filled in.
3. With seven or more projects in the list: five rows, then "Show all N". Click it. Expected: every row, then "Show fewer".
4. Keyboard alone: Tab until the list has the ring. Expected: one Tab stop for the list; Up and Down move the ring, Home and End jump, the full path shows beside the row at once, Enter opens. Shift F10 (or the menu key) opens Open, Copy path, Remove from the list. The next Tab leaves the list.
5. Hover a row and click its ×. Expected: the row goes, "<name> removed from the list." with Undo; Undo puts it back in its place with its time. The folder on disk is untouched.
6. Click "Clear list". Expected: no question; "Recent list cleared." with Undo; Undo brings the whole list back.
7. Rename or move one project folder in Explorer, then come back to the card (or open File > Open recent). Expected: within a few seconds its row is greyed, "Folder not found · <folder>", no time; it is not removed. Click it: "Project not found" with Locate…, Remove from the list and Cancel. Locate… opens Open project near where it was; open the moved folder: it takes the row's place, first in the list.
8. An older settings file (from a build before this one) still loads: the projects show with no time until opened again.
9. With ten projects in the list and the dock open, at 1920 by 1080, click "Show all 10". Expected: the rows scroll inside the card by about one row; the buttons, the drop zone, "Show fewer" and the four steps stay in view. Say if you would rather have 36-point rows, which fit all ten without scrolling.
10. On a native Windows build, the times: open a project, then set the computer's clock or time zone (Settings, Time and language) so that the project was opened just before midnight local time, and look at the card again. Expected: under an hour, "N min ago"; across midnight and more than an hour back, "Yesterday"; a few days back, the weekday; a week or more, the date ("12 Nov"). Change the Windows time zone (for example to UTC+9) and look again: the labels follow the new local day. Set it back afterwards.
11. A real drag and drop, with projects in the list: drag a model file (for example the baluster's STL) from Explorer onto the card. Expected: the drop zone above the list says what the drop will do, and the drop starts New project with the model, as before.

## Report back on #706

```text
Version / commit (Help > About):        Windows version:
Steps 1 to 11: PASS, or the step number, what happened and a screenshot
Row height: keep, or 36-point rows
```
