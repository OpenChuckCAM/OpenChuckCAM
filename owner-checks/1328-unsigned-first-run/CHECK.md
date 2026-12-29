# Owner check for #1328: the unsigned first run of the downloaded archives

**For:** the project owner, on your own Windows PC and your Mac (Apple silicon). **Time:** about 10 minutes on each. **Machine:** none.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

The programs are not signed, so Windows and macOS may stop them the first time. The README in each archive says how to go on, but nobody has recorded what the two systems really show on a downloaded copy ([decision 0541](../../docs/decisions/0541-macos-app-bundle-linux-glibc-floor-and-release-tags.md), OI-2107). CI cannot show it: its files do not come from a browser. It is an item of the release checklist in [`docs/releasing.md`](../../docs/releasing.md).

Not in this check: the Windows installer (`-setup.exe`), which is #1335.

## Which files

Use the archives of the **2026.2 release candidate** (its page under Releases) or of the Release workflow's **dry run** (the run's page, *Artifacts*):

- Windows: `...-x86_64-pc-windows-msvc.zip`
- Mac: `...-aarch64-apple-darwin.tar.gz`

On 29 Dec 2026 neither exists yet for 2026.2. The latest nightly has the same first-run text in its READMEs, so you can rehearse with it on Windows, but the result that counts is the candidate's or the dry run's. On a Mac, read the next section first.

## What spoils the check

The warning depends on a "downloaded" mark that the browser puts on the file, and on the program not having been approved before.

- Download with a browser (Edge, Chrome, Safari), not `curl` or `gh`.
- Unpack with **Extract All** in Explorer, or by double-clicking in Finder. `tar` in Terminal and some other unpackers drop the mark.
- **Mac: use one that has never approved OpenChuckCAM**, in any version. macOS keys the **Open Anyway** approval to the bundle identifier ([`docs/releasing.md`](../../docs/releasing.md)), and every build has the same one, nightlies included. So do not rehearse with a nightly on the Mac you will use for the real check. Another user account on the same Mac may not be enough: that has not been checked.

## Windows

1. Download the zip and unpack it with **Extract All**. Do not unblock it.
2. Check the mark, in PowerShell in the unpacked folder. It should print a few lines with `ZoneId=3`; an error means the mark is missing, so start again.
   ```powershell
   Get-Content .\openchuck-ui.exe -Stream Zone.Identifier
   ```
3. Double-click `openchuck-ui.exe`. **Write down the title and the buttons of what appears** (or take a screenshot), or "no warning".
4. If it warns, follow the README: **More info**, then **Run anyway**. The program should open.
5. Close it and start it again. It should open with no warning.
6. The README's other way: delete the unpacked folder. Right-click the zip, **Properties**, tick **Unblock**, **OK**, and unpack it again. The command of step 2 should now give an error (no mark), and the program should start with no warning.

## Mac

Skip this part if you waive it for 2026.2; say so on the issue.

1. Download the archive and unpack it by double-clicking (Safari may already have unpacked it).
2. Check the mark, in Terminal in the unpacked folder. It should print one line; "No such xattr" means the mark is missing, so start again.
   ```sh
   xattr -p com.apple.quarantine OpenChuckCAM.app
   ```
   Also run `spctl --status`. It should print `assessments enabled`; if not, Gatekeeper is off and this Mac cannot show the dialog.
3. Double-click `OpenChuckCAM.app`. **Write down the title and the buttons.** The README expects "Not Opened", with **Done**. If it says the app **is damaged**, stop: that is a fail. If it opens with no dialog, stop too: this was not a first run (see *Pass or fail*).
4. Click **Done**. Open **System Settings > Privacy & Security**, find the line about OpenChuckCAM under **Security**, click **Open Anyway** and confirm. The app should open.
5. Quit it and open it again. It should open with no dialog.
6. The README's other way: delete the unpacked folder, unpack the archive again, and in Terminal in the new folder run the README's command. The second command should now say "No such xattr" (you approved the app in step 4, so a start with no dialog does not prove this by itself). The third should print the version with no dialog.
   ```sh
   xattr -dr com.apple.quarantine OpenChuckCAM.app openchuck-cli openchuck-step-worker
   xattr -p com.apple.quarantine OpenChuckCAM.app
   ./openchuck-cli --version
   ```
   Then double-click this copy of `OpenChuckCAM.app`. It should open with no dialog. Quit it.

## Pass or fail

| Result | Verdict |
| --- | --- |
| The README's steps, as written, open the desktop program both ways, and on the Mac `openchuck-cli` runs too | **Pass** |
| Windows: no warning at all, and the mark was there (step 2) | **Pass**: the README says Windows "may" warn. Record it |
| Mac: the first start shows no dialog, even with the mark there | **Not a pass**: the README says macOS blocks it, and **Open Anyway** was not tried. Record it, find the cause (an earlier approval, or Gatekeeper off) and repeat on a Mac that has not approved OpenChuckCAM |
| It opens, but a title, button or menu has another name than in the README | **Pass, with a text fix**: give the real words |
| No way on from the warning (for example no **Run anyway**), "is damaged", or the program does not start | **Fail** |

One known fault, in the text only: in the nightly of 29 Dec 2026 the Windows `README.txt` has a stray `\` at the end of the line "Generated G-code must be verified by the user before it is run on a machine." It does not affect the steps.

## What to report on #1328

Copy this and fill it in. Send nothing private: crop your user name out of screenshots.

```
Archive (file name, and the README's Commit line):
Windows version (winver) and browser:
  Mark present (step 2):      yes / no
  First start showed:         title, buttons
  More info > Run anyway:     opened / did not / not needed
  Second start:               no warning / ...
  Unblock, then unpack:       no warning / ...
macOS version and browser (or: waived for 2026.2):
  Approved here before:       no / yes, which version
  Mark present (step 2):      yes / no; spctl --status
  First start showed:         title, buttons
  Open Anyway:                opened / did not
  Second start:               no dialog / ...
  xattr command, mark gone:   yes / no
    then OpenChuckCAM.app:    opened, no dialog / ...
    then openchuck-cli:       version printed / ...
README wording that differs from the screen:
```

The result then goes into the 2026.2 verification report (#1336) and OI-2107, and any wording to fix goes into the README text, the guide's install page and `docs/releasing.md`.

## What was checked when this pack was written

On the nightly of 29 Dec 2026 (commit `b9ab133d`, 0.94.0), on Linux, by unpacking both archives: the files and commands named above are in them, both READMEs carry the steps quoted here, and the bundle's identifier is `cam.openchuck.desktop`. **Nothing was run on Windows or macOS**, and the dialogs' names come from the README, not from a screen.
