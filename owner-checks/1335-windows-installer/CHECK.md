# Owner check for #1335: the Windows installer on a real Windows machine

**For:** the project owner. **Time:** about 25 minutes. **Machine:** a Windows 10 or 11 PC you use as yourself, not as an administrator. **Needs:** two installers of the same channel (below) and the examples zip.

> [!WARNING]
> Nothing in this check shows that a program is safe to run. Generated G-code is yours to verify before it runs on a machine.

## Why a check is needed

You installed and updated the pre-release installer by hand on 8 Dec 2026 (#697), and it worked. Two things are still open for 2026.2:

- **What SmartScreen showed** was not recorded. The install page of the guide names its screen and buttons from memory.
- **The Release channel's installer** ("OpenChuckCAM", which a dry run builds) has not been run on a person's computer. The 8 Dec check was of "OpenChuckCAM Pre-release".

## Which two installers

The second must be the **same channel** as the first. If it is not, the two install side by side with two entries, which is correct but is not an update.

| Route | First | Second ("the next version") | Name in Settings, Apps |
| --- | --- | --- | --- |
| **A, Release channel (preferred)** | the first dry run's `-setup.exe` | a later dry run's | OpenChuckCAM |
| **B, Pre-release channel** | a nightly's, or release candidate 1's | release candidate 1's, or 2's | OpenChuckCAM Pre-release |

- A dry run's installer is on its run page (**Actions**, **Release**, the run, **Artifacts**), a candidate's on its release page. On 29 Dec 2026 neither exists yet: the last Release run was on 26 Nov 2026, before the installer was added.
- **The final release does not update a candidate.** It installs beside it.
- **Only one dry run?** Run the same installer a second time in part 3. That proves a reinstall, not an update to a new version: say so in the report.
- **To rehearse now** (this does not tick the item), use two nightlies: [23 Dec, 0.93.0](https://github.com/OpenChuckCAM/OpenChuckCAM/actions/runs/51280276421) (the artifact is kept until 22 Jan 2027), then [the current nightly](https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/nightly).

## Part 1: prepare (5 min)

1. Close OpenChuckCAM. Unpack the examples zip and copy its `baluster` project folder to `Documents\installer-check\baluster`.
2. Open **PowerShell** (not as administrator), paste this whole block, and keep the window open until the end. It only reads, except for the backup its last line makes.

```powershell
$channel = 'OpenChuckCAM'               # route A. For route B: 'OpenChuckCAM-Prerelease'
$project = "$([Environment]::GetFolderPath('MyDocuments'))\installer-check\baluster"
$data    = "$env:APPDATA\$channel"      # settings, machine profiles and tool library

function Get-Snap {                     # the SHA-256 of every file in the data and project folders
  foreach ($root in $data, $project) {
    $files = @(if (Test-Path -LiteralPath $root) { Get-ChildItem -LiteralPath $root -Recurse -File -Force })
    if ($files.Count -eq 0) { "MISSING, or no files in it: $root" }
    $files | Sort-Object FullName |
      ForEach-Object { "$((Get-FileHash -LiteralPath $_.FullName).Hash)  $($_.FullName)" }
  }
}
function Compare-Snap($before) {        # says what changed since $before
  $old = @($before | Where-Object { $_ }); $now = @(Get-Snap)
  if ($old.Count -eq 0) { return 'FAIL: $before is empty. Run  $before = Get-Snap  first' }
  $gone = @(@($old) + @($now) | Where-Object { $_ -like 'MISSING*' } | Select-Object -Unique)
  $diff = @(Compare-Object $old $now)
  if ($gone.Count -eq 0 -and $diff.Count -eq 0) { return "UNCHANGED: $($old.Count) files in $data and $project" }
  $gone | ForEach-Object { "FAIL: $_" }
  $diff | ForEach-Object { $(if ($_.SideIndicator -eq '<=') { 'BEFORE ' } else { 'NOW    ' }) + $_.InputObject }
}
function Show-Install {                 # the Settings, Apps entries and the Start menu entries
  Get-ItemProperty 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\*' |
    Where-Object DisplayName -like 'OpenChuckCAM*' |
    Format-List DisplayName, DisplayVersion, InstallLocation
  Get-ChildItem "$env:APPDATA\Microsoft\Windows\Start Menu\Programs" -Filter 'OpenChuckCAM*' |
    Select-Object -ExpandProperty Name
}
$backup = "$data-backup-1335"
if ((Test-Path $data) -and -not (Test-Path $backup)) { Copy-Item $data $backup -Recurse }
```

3. Run `Show-Install` and note what is already installed. If this channel is already there, remove it first (**Settings, Apps**), so that part 2 is a first install.

The backup matters on route A: a dry run uses the **same settings and tool library as your everyday release**. To go back afterwards, close the program and put the `-backup-1335` folder back in place of the original.

## Part 2: the first installer, as downloaded (8 min)

1. Download it with your usual browser. Do not unblock it. **Write down** anything the browser said.
2. Check that Windows still marks it as downloaded: `Get-Content <path to the setup.exe> -Stream Zone.Identifier` shows `ZoneId=3`. Without that line, SmartScreen may stay quiet, and the result does not count.
3. Double-click it. **Take a screenshot of each Windows screen before the installer's own window**, and of what **More info** shows. If nothing appeared, write that down.
4. Install with the offered folder, and let the last page start the program.
5. In the program, look at **Help > About**: write down the version and the `Commit` line.
6. Leave some marks: change one setting in **File > Settings**, add one tool to the tool library (**New tool** or **Duplicate**), then open the `baluster` project, change something small and save. Close the program.
7. Run `$before = Get-Snap; $before`, then `Show-Install`. The list must name `settings.toml` in your route's data folder (route A: `...\Roaming\OpenChuckCAM\`, route B: `...\Roaming\OpenChuckCAM-Prerelease\`) and the files of the `baluster` project. **Stop if a line says `MISSING`, or if the data folder is the other route's:** the check would watch the wrong place. Correct `$channel` or `$project` in the block of part 1, paste the whole block again and repeat this step.

## Part 3: the next version over it (7 min)

1. Run the second installer. On its last page **untick "Start ..."**, so that nothing but the installer has run.
2. Run `Compare-Snap $before`, then `Show-Install`. A changed file shows as two lines, `BEFORE` and `NOW`; a new or missing file shows as one. A line with `FAIL` means that a whole folder is missing or empty: that is never a pass.
3. Start the program from the Start menu. Look at **Help > About**, the setting you changed, the tool you added and the `baluster` project. Close it.

## Part 4: remove it (5 min)

1. Run `$before = Get-Snap; $before` again (the program may have written its own files in part 3). As before, no line may say `MISSING`.
2. In **Settings, Apps**, find the entry and choose **Uninstall**.
3. Run `Compare-Snap $before`, then `Show-Install`, and look in the install folder.

## Expected

| Step | Expected result |
| --- | --- |
| 2.3 | As the guide says: "Windows protected your PC", then **More info**, then **Run anyway**. Anything else is a finding for the guide, not a fault in the installer |
| 2.4 | No administrator prompt. The folder offered is `%LOCALAPPDATA%\Programs\OpenChuckCAM` (route B: `...\OpenChuckCAM Pre-release`). The program starts |
| 2.7 | No `MISSING` line, and the data folder is your route's. One entry for the channel, and one Start menu entry |
| 3.1 | No folder page: it goes where the first one is |
| 3.2 | `UNCHANGED`, naming your route's data folder and the project. Still **one** entry for the channel, the same `InstallLocation`, and `DisplayVersion` names the second build: "dry run (0.94.0)", "release candidate 1" or "nightly 20261229 (b9ab133dd)" |
| 3.3 | `Commit` is the second build's. Your setting, tool and project are as you left them |
| 4.2 | A message says that your projects, settings, machine profiles, tool library and log were left |
| 4.3 | `UNCHANGED`, naming the same two folders. The channel's entry and Start menu entry are gone |
| 4.3, the install folder | The programs are gone, but the folder **stays with the log in it**: `openchuckcam.log` (route B: in a folder `openchuckcam-prerelease`). An installed copy writes its log beside the program, and removal deletes only what the installer put there |

- Two dry runs of the same version have the **same** `DisplayVersion`. Tell them apart by the `Commit` line in **Help > About**.
- If Windows blocks the installer with **no** way to run it (Smart App Control on some Windows 11 PCs), stop and take a screenshot. Do not turn the protection off for this check.
- If an installer stops with a message, its log is `%TEMP%\OpenChuckCAM-setup.log` (route B: `OpenChuckCAM-Prerelease-setup.log`).

## What to report on #1335

Copy this, fill it in, and attach the SmartScreen screenshots (crop out your user name). The same lines go in the 2026.2 verification report.

```text
Windows version (winver):
Route (A or B), first and second installer file names:
Browser, and what it said about the download:
SmartScreen: the title, the text, the buttons, what More info showed (or "nothing appeared"):
Part 2, install and start:            pass / fail
Part 3, update:                       pass / fail   (Compare-Snap said: )
Part 3, one entry, its version:       pass / fail
Part 3, setting, tool and project:    pass / fail
Part 4, removal:                      pass / fail   (Compare-Snap said: ; left in the folder: )
Is it fine that the log stays in the install folder after removal?  yes / no
```

The item passes when every line passes and the SmartScreen line is filled in. The issue stays open until then.

## Where this comes from

The steps follow the checklist of [docs/releasing.md on `main`](https://github.com/OpenChuckCAM/OpenChuckCAM/blob/main/docs/releasing.md#each-application-release) and [decision 0718](https://github.com/OpenChuckCAM/OpenChuckCAM/blob/main/docs/decisions/0718-windows-installer.md). The expected results were read from the installer script, the release workflow and the program's log code on `main` at `b9ab133dd` (0.94.0), 29 Dec 2026. `Get-Snap` and `Compare-Snap` were tried in PowerShell 7.4 on Linux with made-up folders: unchanged, changed, new, deleted, missing and empty. `Show-Install`, the installers and everything about SmartScreen were not run on Windows for this pack.
