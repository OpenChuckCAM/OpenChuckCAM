# Owner check for #676: `setup --default-tabs` when only one end has a default tab

**For:** the project owner, on the command line. **Time:** about 5 minutes. **Machine:** none; any build of `openchuck-cli` with this change, or the nightly that includes it.

> [!NOTE]
> This check looks at the command's output and the tabs it saves in a copy of your project. Nothing here shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## What changed, and what to check

The issue was that `openchuck-cli setup <project> "Setup 1" --default-tabs` refused the whole command when one end of the part comes to a point, as on the tutorial project, where there is no diameter to base a default tab on. The fix makes the command add the default tab for each end that has one, print a line for each tab it adds, and print a `warning:` line for an end it skips, with the reason and how to add that tab by hand. It still refuses, naming both ends, when neither end can have one, and it still refuses when the setup already has tabs.

The command was not run on your tutorial project in the cloud session: its models are not in the repository and its STEP part needs the STEP reader, which that session does not have. The same code path is checked on a synthetic part that comes to a point at X 10 mm, in [`run/`](run/README.md), and by the test `req_op_21_cli_default_tabs_add_the_ends_that_have_one`. Your project is the real case, so this check is on it.

## Steps

1. Make a copy of your tutorial project in a new folder, and use the copy for the rest of this check.
2. In a terminal, from the folder that holds `openchuck-cli`, run (replacing the path with your copy):

   ```
   openchuck-cli setup /path/to/copy "Setup 1" --default-tabs
   ```

   **Expect:** the command finishes with no refusal. Its output has `added a default tab at the head` (or at the tail, whichever end has one), and a line starting `warning: Workholding (setup 'Setup 1'): no default tab at the` for the end that comes to a point, which says "The part comes to a point at X ..., so there is no diameter to base a tab on" and "Add the tab by hand with --tab".

3. Run `openchuck-cli report /path/to/copy` and read the tabs of Setup 1. **Expect:** one tab, at the end that has a diameter, with the position the first output gave.
4. Optional, on the same copy: run the setup again with `--default-tabs`. **Expect:** a refusal that says the setup already has tabs, and nothing changed in the saved setup.

Do this on your own project and tell me what the output was; if it differs from the above, paste the output as it is.

## Pass and fail

- **Pass:**
  - the command exits without a refusal;
  - the tab for the end with a diameter is added and the other end is named in a `warning:` line with its reason;
  - the report shows the added tab only.
- **Fail:**
  - a refusal that names only the point, with nothing added;
  - the warning names the wrong end or gives no reason;
  - a tab added at the end that comes to a point.

## Not part of this check

- The synthetic part and its output (`src/`, `run/`) are for reference; the check is on your tutorial project.
- The Workholding panel of the interface is not changed by this pull request.
