# Owner check for #702: auto-save on Windows

**For:** the project owner, on Windows. **Time:** about 10 minutes. **Machine:** none.

> [!NOTE]
> This check is about saving project files only. Nothing here says G-code is safe to run.

## What changed

Pull request #1087 (merged) added Auto-save ([decision 0738](../../docs/decisions/0738-auto-save.md), accepted). It has not been checked on native Windows (OI-2322).

## Steps

Use a current nightly. Work on your own copy of [`project/`](project/) (the public baluster example).

1. Open the copy. **Expect** "Auto-save", a switch and "Off" before the project's name. **Tab** to the switch: its tooltip shows. **Space** turns it on; press it again to turn it off.
2. Rename an operation (F2), then turn the switch on. **Expect** a save at once ("✓ Saved automatically just now") and changed files in the folder.
3. In Settings set the Auto-save interval to 1. Type `0.5` in an operation's Stepover and wait over a minute without pressing Enter. **Expect** no save, and a line saying it waits for the typed value. Press **Enter**. **Expect** it saves.
4. Make `project.toml` read-only (file Properties), change something in the project settings or rename an operation, and wait a minute. **Expect** amber "Auto-save failed · see Messages", one warning in Messages, and the switch still on. Make the file writable again. **Expect** the next try to save.
5. In a copy of the folder run `git init`, `git add .`, `git commit -m start`. Open it, make a change, let it save, then run `git status` and `git log`. **Expect** changed files and no new commit.

If step 4 saves despite the read-only file, keep `project.toml` open in a program that locks it, or deny yourself write access to the folder, and say which you used.

## Report back on #702

```text
Version / commit (Help > About):        Windows version:
1 switch and keyboard:           PASS / ...
2 save at once:                  PASS / ...
3 waits for the typed value:     PASS / ...
4 failed save is said once:      PASS / ...
5 Git: changed, not committed:   PASS / ...
```
