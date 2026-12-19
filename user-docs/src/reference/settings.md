# Settings

The program's own settings belong to you and this computer, not to a project: opening a project on another computer does not bring them. A project's own choices, such as its machine, setups and operations, are in the project folder.

## The Settings dialog

Open it with **File > Settings...** (also **Help > Settings...**).

| Setting | Default | What it does |
| --- | --- | --- |
| Auto-save interval (minutes) | 5 | How often the project is saved while it has changes, from 1 to 30 minutes, when **Auto-save** is on. The switch is in the title bar, before the project's name, and in **File > Save automatically**; it is off until you turn it on, and remembered for every project. It saves the project's own files as **File > Save** does, never while a box holds a value you have not confirmed or a dialog is open, and not after a recovery until you have saved once yourself. If a save fails, the title bar and Messages say so once, and it tries again at the next interval. It never commits anything to Git. |
| Recovery checkpoint interval (minutes) | 3 | How often the program keeps a recovery copy of the open project, from 1 to 15 minutes. It keeps three periodic copies and one more after 15 seconds with no change. Recovery never saves over your project by itself; it does not replace **File > Save**. |
| Memory for playback checkpoints (MB) | 1536 | How much memory the simulation's playback may use, from 256 to 8192 MB in steps of 256, and at most a quarter of the computer's memory. Playback keeps a copy of the cut part about every quarter of a second of simulation, so a jump replays about that long at most; with less memory the copies are spaced further apart and a jump can wait longer. The cut part shown is the same either way. A change applies the next time the cut part is prepared. |
| Memory a toolpath job may use (%) | 50 | The share of the computer's memory one toolpath job may hold while it is made, from 10 to 90 % in steps of 5, with its size on this computer beside it. Adaptive spacing that would need more (most often in an operation whose **Adaptive work limit** is raised) is stopped with an error, nothing is made for that operation, and the project is unchanged. Other strategies, and other memory a job uses, are not limited by it. The program keeps this limit itself: it does not stop the system ending the program when the computer runs short of memory, for example because other programs are using it. Above 75 % a line warns that little may be left for anything else. Where the computer's memory cannot be read, no limit applies, and the dialog says so. |
| Generate playback information with toolpath generation | on with 16 GB of memory or more | Prepares playback while the toolpaths are generated, so it is ready sooner. Generation takes about a tenth longer. **Use this computer's default** returns to the default. |
| Memory for deviation data (MB) | 1024 | How much memory deviation points A and B may keep in all, from 128 to 8192 MB in steps of 128. Past it they keep only what they need to colour the cut part again, and it is coloured again when you go to the point. |
| Prepare deviation data in the background | on with 16 GB of memory or more | After each simulation, while nothing else runs, makes the deviation colours of the cut part at the end of the program, and the part's own, on one processor thread, so they show at once when you tick **Deviation colours**. Anything else that starts stops this work, and it starts again afterwards. Off, the colours are made when you tick **Deviation colours**, while you wait. What is shown is the same either way. **Use this computer's default** returns to the default. |
| Skip the stock simulation in new projects | off | New projects then make only their toolpaths when generating. Each project keeps its own choice, on the Simulate step. |
| Record my actions in the log | on | Adds the menu commands, buttons, dialogs and edits you use to the [log](#the-log), with item and setting names but not their values. |

Below them the dialog shows where this run's log file is.

## Remembered without a setting

The program also remembers, between runs:

- the interface scale, from 80 % to 200 %, set with **View > Scale** or <kbd>Ctrl</kbd>+<kbd>+</kbd> and <kbd>Ctrl</kbd>+<kbd>-</kbd>;
- the window size, the panel sizes and which panels are collapsed (<kbd>Ctrl</kbd>+<kbd>1</kbd>, <kbd>2</kbd> and <kbd>3</kbd>);
- the 10 most recent projects and when each was last opened, on the start card and under **File > Open recent** (**Clear recent list** empties it);
- which Inspector sections are open;
- the window being maximised;
- the Simulate view choices, such as **Turn part with A** and which of **Part**, **Cut part** and **Toolpaths** are shown;
- which kinds of toolpath move are shown (**Toolpath moves** in the view's **Show** menu), and which **Facing labels**;
- the tool library window's folded groups and size filter;
- the file name patterns for the G-code and the setup sheet;
- whether lengths are shown in millimetres or inches (see [Millimetres or inches](#millimetres-or-inches)).

**View > Projection** and **View > Display** are not remembered.

Angles are in degrees. There is no light theme yet.

## Millimetres or inches

The **mm | in** switch at the right of the bar along the bottom of the window chooses how lengths and feeds are shown and typed: in millimetres and millimetres per minute, or in inches and inches per minute. In a window too narrow for the whole bar, the switch and the tolerance beside it are left out so that the main button fits; make the window wider to see them. The number boxes follow it, with the tool library, the model's size and placement, the playback position and the tolerance at the bottom. Messages, the Results tab, the program files and the project files stay in millimetres, and the G-code is always written in millimetres (`G21`). The [setup sheet](../how-to/export.md) has its own choice of unit in the export dialog, which starts as this one. The project stores millimetres whatever you choose, so a project opened by someone who works in the other unit is unchanged.

You can type a unit after a value in any length or feed box, whichever unit is chosen: `0.005 in`, `1/8 in`, `1/8"`, `0.2 mm`, `1.5 cm`, `3 + 0.5 mm`, and in a feed box `40 in/min` or `1000 mm/min`. The box then says what it stored, for example "Stored as 0.127 mm". A box takes one unit, at the end of the value or the sum; another word is refused, with a line under the box saying which units it reads, and the last value stays.

A value shown rounded in inches is not changed by confirming it unchanged: pressing <kbd>Enter</kbd> on it stores nothing new. If you have typed in a box when you change the switch, the program first asks whether to keep or discard what you typed, as it does when you leave a form.

## Where settings are kept

All of the above is in one file, `settings.toml`:

| System | File |
| --- | --- |
| Linux | `~/.config/OpenChuckCAM/settings.toml` (or under `$XDG_CONFIG_HOME`) |
| Windows | `%APPDATA%\OpenChuckCAM\settings.toml` |
| macOS | `~/Library/Application Support/OpenChuckCAM/settings.toml` |

A nightly build uses `OpenChuckCAM-Prerelease` in place of `OpenChuckCAM`, so its settings are separate from a release's.

The same file records that you confirmed, before your first export on this computer, that you will verify the G-code before running it. The same folder holds the [tool library](tool-library.md) (`tools/`) and your [machine profiles](machine-profiles.md) (`machines/`).

Changes are saved about a second after you make them. If the file is missing, the program uses the defaults. If it cannot be read, the program says so, uses the defaults, and keeps the old file as `settings.toml.bad` when it next saves. A value outside its range is brought back into range.

Recovery copies of a project are kept in a `.openchuck-recovery` folder inside the project folder, apart from the project's own files.

## The log

The program writes a log, `openchuckcam.log`, of what happened at start-up, the graphics adapter, warnings and errors, and, if **Record my actions in the log** is on, what you did. It never leaves your computer. **Help > About** has a button that opens its folder.

The log is in the program's own folder. When that folder cannot be written, as in an installed copy, it is in:

| System | Folder |
| --- | --- |
| Linux | `~/.local/state/openchuckcam` (or under `$XDG_STATE_HOME`) |
| macOS | `~/Library/Logs/OpenChuckCAM` |
| Windows | `%LOCALAPPDATA%\OpenChuckCAM\logs` |

A nightly build keeps its log apart from a release's: first in a folder `openchuckcam-prerelease` inside the program's own folder, and when that cannot be written, in the folder above with `OpenChuckCAM-Prerelease` in place of `OpenChuckCAM` (`openchuckcam-prerelease` on Linux).

At start, a log over 1 MB is renamed `openchuckcam.1.log`, and three old logs are kept. The command line does not write a log. When you report a problem, you can attach the log if you choose to.
