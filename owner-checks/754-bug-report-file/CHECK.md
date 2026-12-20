# Owner check for #754: the bug-report file on Windows

**For:** the project owner, on Windows. **Time:** about 10 minutes. **Machine:** none.

## What changed

Pull request #1087 (merged) added **Help > Save files for a bug report…** ([decision 0739](../../docs/decisions/0739-bug-report-file.md), accepted). It has not been checked on native Windows or on the GitHub form (OI-2320).

## Steps

Use a current nightly. Work on your own copy of [`project/`](project/) (the public baluster example).

1. Open the copy, then **Help > Save files for a bug report…**. **Expect** a list with the build information, the logs, the project's files and `contents.txt`, and no model file.
2. Tick **Model files**. **Expect** the model added to the list.
3. **Save…** to the Desktop. **Expect** "Saved ~\…".
4. Open the zip in Explorer. **Expect** `contents.txt` to list the same entries. In `contents.txt` and `logs\openchuckcam.log`, **expect** `~` wherever your user folder would appear.
5. On GitHub choose **New issue > Bug report**. **Expect** the note about the bug-report file, with a working link to the guide. You do not need to submit the issue; if you do, delete it afterwards.

## Report back on #754

```text
Version / commit (Help > About):        Windows version:
1 list before saving:            PASS / ...
2 model files added:             PASS / ...
3 saved message:                 PASS / ...
4 Explorer opens it, ~ used:     PASS / ...
5 form note and link:            PASS / ...
```

Do not attach your zip to the report if it holds anything you do not want public.
