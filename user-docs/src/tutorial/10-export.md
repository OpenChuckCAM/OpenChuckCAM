# 10. Post and export the G-code and the setup sheet

1. On the Simulate step, press **Post and export...** (bottom right), or choose **File > Post and export...**. The dialog opens.

<figure>
  <img src="images/16-export-dialog.png" width="1920" height="1080"
       alt="The Post and export dialog: the Makera Z1 post, One file per setup, the output folder and the file name templates on the left. On the right, the file 01-setup-1.nc with 47547 lines and 80 min 57 s of programmed time, the short-block reports for Rough and Finish, and the top of the Preview: 47547 lines, 1379648 bytes and the SHA-256 hash.">
  <figcaption><b>Figure 1.</b> The Post and export dialog. The <b>Preview</b> starts at the lower right.</figcaption>
</figure>

The dialog shows:

Post-processor
: *Makera Z1* writes [G-code](../glossary.md#g-code) for that machine (units in millimetres, A as the rotary axis, feed in units per minute). A *LinuxCNC* post is also available; it is used to check the output in a simulator.

Files
: One file for the project, per setup, per operation or per tool. Keep **One file per setup** here.

Output folder
: Where the files go. Type a folder.

File names
: The names are made from templates (`{n}-{contents}` gives `01-setup-1.nc`). The defaults are fine.

Files to write
: The list shows the file's lines (here 47,547) and programmed time (80 min 57 s). Below it, a read-only **Preview** shows the program as it will be written, with its size, its SHA-256 hash, and **Go to line** and **Find** to read it.

2. Scroll down to **Checks before writing**.

<figure>
  <img src="images/17-export-checks.png" width="1920" height="1080"
       alt="The Checks before writing part of the dialog: the end of the first Tool load warning, the second Tool load warning and the tool-length warning of tool 104; the notice Verify this G-code before you run it with the box I will verify this G-code before running it on a machine; and the list of possible collisions, which repeats the tool-length warning, with the box I have read the possible collisions listed for this result and will check them before running the program. Both boxes are unticked and Write G-code is greyed.">
  <figcaption><b>Figure 2.</b> The checks before writing: the Tool load warnings and the warning about the length of tool 104, the notice to verify the G-code, and the possible collision to acknowledge.</figcaption>
</figure>

3. Read the warnings: the two **Tool load** warnings of the Rough operation (as in [step 8](08-generate.md)), the warning about the length of tool 104 (as in [step 7](07-operations.md)), and the notice **"Verify this G-code before you run it."** If an operation had a partial path, the dialog would ask you to accept it here as well; this tutorial has none.
4. Tick **I will verify this G-code before running it on a machine** (the program asks this once per project on each computer).
5. The tool-length warning is a possible collision, so it is listed again at the end. Tick **I have read the possible collisions listed for this result and will check them before running the program**. Check the tool's clearance over the chuck and the Z travel on your machine before you run the program.
6. Press **Write G-code**.

<figure>
  <img src="images/18-export-result.png" width="1920" height="1080"
       alt="The Export result window over the dialog: Wrote 3 files, listing 01-setup-1.nc, baluster-setup-sheet.html and baluster-setup-sheet.pdf in the output folder, then the notice to verify the G-code, with Copy paths and Dismiss. Behind it, G-code written shows a tick in the row of steps.">
  <figcaption><b>Figure 3.</b> The result: three files written to the output folder.</figcaption>
</figure>

Three files are written to the output folder:

- `01-setup-1.nc`: the G-code (about 1.4 MB for this job).
- `baluster-setup-sheet.html` and `baluster-setup-sheet.pdf`: the [setup sheet](../glossary.md#setup-sheet). It lists the project, machine, stock, held length, tools, operations with their speeds and times, each program file with its **SHA-256 hash**, and the notice to verify. Compare the hash of a file on the machine with the sheet to be sure it is the file the sheet describes.

Dismiss the result and save the project with **File > Save**.
