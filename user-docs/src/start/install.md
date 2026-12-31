# Install and first run

<!--latest-only-->
OpenChuckCAM's releases so far are early alphas. Each is on the project's [releases page](https://github.com/OpenChuckCAM/OpenChuckCAM/releases) and described in the [release notes](../release-notes.md). You can also download a development build, or build the program from its source code. For the newest released version, see the [latest release](https://github.com/OpenChuckCAM/OpenChuckCAM/releases/latest).

> [!NOTE]
> A development build has passed none of the project's release checks. Use it to learn the program and to try it on your own parts, and check every program it writes before you run it on a machine (see [Checking G-code before you run it](../safety/checking-gcode.md)).

## Download a development build

When the program's code changes, the project builds it for three systems and publishes the result as the rolling [`nightly` pre-release](https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/@@DOWNLOAD_TAG@@) on GitHub. The pre-release page lists what has changed since the last release, as does the [Development version](../release-notes.md#development-version) section of the release notes in this version of the guide. For the newest released version, see the [latest release](https://github.com/OpenChuckCAM/OpenChuckCAM/releases/latest).
<!--/latest-only-->
<!--release-only-->
OpenChuckCAM's releases so far are early alphas. This copy of the guide describes release @@RELEASE_VERSION@@. Its programs are on its [release page](https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/@@DOWNLOAD_TAG@@), and the [release notes](../release-notes.md) say what changed in it. You can also build the program from its source code. The *latest* copy of the guide, which you can reach with **Version** at the top of the page, describes the build made from the main branch each night.

> [!NOTE]
> The project's release checks are of the program, not of the programs it writes. Check every program it writes before you run it on a machine (see [Checking G-code before you run it](../safety/checking-gcode.md)).

## Download release @@RELEASE_VERSION@@ {#download-release}

The project publishes each release for three systems on its [release page](https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/@@DOWNLOAD_TAG@@) on GitHub.
<!--/release-only-->

| System | Archive | Notes |
| --- | --- | --- |
| Linux | x86-64 | Needs glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 or later), a Vulkan or OpenGL driver, and X11 or Wayland. |
| Windows | x64, a zip and an installer | Not signed: Windows SmartScreen may warn before it runs. |
| macOS | Apple silicon, macOS 11 or later | Not signed or notarised: macOS blocks it the first time (see below). |

The programs are not signed, and no release so far has been signed.

### Which to download

| You want | Download |
| --- | --- |
| Windows, with nothing installed: unpack it and run it | The zip, `openchuckcam-...-x86_64-pc-windows-msvc.zip` |
| Windows, installed for you, with a Start menu entry, an entry in Settings, Apps, and later versions updating it in place | The installer, `openchuckcam-...-x86_64-pc-windows-msvc-setup.exe` |
| Linux or macOS | The archive for your system |

The installer and the zip hold the same programs. A **release's** installer installs **OpenChuckCAM**. A **nightly build's** installer, and a release candidate's, installs **OpenChuckCAM Pre-release**, beside a release: the two have their own folders, Start menu entries and entries in Settings, Apps, and each keeps its own settings, machine profiles, tool library and log, so you can have both on one computer.

Each archive holds:

| File | What it is |
| --- | --- |
| `openchuck-ui` (on macOS, `OpenChuckCAM.app`) | The program with a window. This is the one most people use. |
| `openchuck-cli` | The command-line program, which does the same work without a window. |
| `openchuck-step-worker` | The reader for STEP files. Keep it in the same folder as the other two. On macOS the application carries its own copy inside `OpenChuckCAM.app`, and this one is for `openchuck-cli`. |
| Licence and README | The licence texts, the third-party notices, the credits for the Makera Z1 tool data, and notes for the system. |

The same page also offers `openchuckcam-...-examples.zip`, the example projects (such as the tutorial's baluster). It is not needed to run the program. Generated G-code must be verified by you before it is run on a machine.

To install it:

1. Download the archive for your system from <!--latest-only-->the [`nightly` pre-release](https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/@@DOWNLOAD_TAG@@)<!--/latest-only--><!--release-only-->the [release page](https://github.com/OpenChuckCAM/OpenChuckCAM/releases/tag/@@DOWNLOAD_TAG@@)<!--/release-only-->.
2. Unpack it into a folder of its own.
3. Start `openchuck-ui`, or on macOS open `OpenChuckCAM.app`, as below for the first time.

**macOS, the first time.** macOS says "OpenChuckCAM" Not Opened, because Apple could not check it. Click **Done**. Open **System Settings > Privacy & Security**; under **Security** there is a line about OpenChuckCAM: click **Open Anyway** and confirm with your password. After that it opens normally. Alternatively, in Terminal, in the unpacked folder, remove the download's quarantine flag:

```text
xattr -dr com.apple.quarantine OpenChuckCAM.app openchuck-cli openchuck-step-worker
```

**Windows, the first time.** If SmartScreen shows "Windows protected your PC", click **More info**, then **Run anyway**. Or, before unpacking, right-click the zip file, choose **Properties**, tick **Unblock** and click **OK**.

**The Windows installer.** The installer is not signed yet, so Windows may show "Windows protected your PC" when you run it. Choose **More info**, then **Run anyway**. It installs for you only and needs no administrator rights: the program goes in `%LOCALAPPDATA%\Programs\OpenChuckCAM` (`OpenChuckCAM Pre-release` for a nightly build), with a Start menu entry. It makes no network connection.

- **Updating.** Run the newer version's installer. It finds the version you have, replaces it in the same folder, removes the files the new version no longer has, and leaves your projects, settings, machine profiles, tool library and log alone. If OpenChuckCAM is running, the installer asks you to close it first. A release's installer will not put an older version over a newer one: remove the newer one first (below). A nightly build's installer replaces whatever nightly build or release candidate is installed, and says which; if the one installed is newer it asks you first.
- **Removing.** Open **Settings, Apps**, choose **OpenChuckCAM** (or **OpenChuckCAM Pre-release**) and **Uninstall**. This removes every file the installer put in the install folder, and the folder itself unless you keep files of your own in it. Your projects, settings, machine profiles, tool library and log stay where they are.
- If an update does not finish, the version you had is put back. Run the installer again.

**Linux.** Nothing extra: the archive has no signature to check. If the program does not start, check that your system meets the needs in the table above.

### The command line

`openchuck-cli` does the same work as the window, from a terminal: it creates a project, imports a model, sets up the machine, stock and tools, generates the toolpaths, writes the G-code and simulates. In the unpacked folder, run:

```text
./openchuck-cli --help
```

On Windows, run `openchuck-cli.exe --help`. On macOS, run the `openchuck-cli` that sits beside `OpenChuckCAM.app`. [Command line](../reference/command-line.md) describes each command.

## Build from source

The program is written in Rust. The version of Rust it needs is pinned in the repository's `rust-toolchain.toml`, and `rustup` installs it for you.

1. Install Rust with [rustup](https://rustup.rs).
2. Get the source: `git clone https://github.com/OpenChuckCAM/OpenChuckCAM.git`.
3. In the `OpenChuckCAM` folder, build and start the program:

   ```text
   cargo run --release -p openchuck-ui
   ```

4. For the command line, run `cargo run -p openchuck-cli -- --help`.

Reading STEP files needs the OpenCASCADE geometry kernel, which is not built by default and takes a long time to build the first time. The [`openchuck-import` README](https://github.com/OpenChuckCAM/OpenChuckCAM/blob/main/crates/openchuck-import/README.md) says how.

## The first time it opens

The program opens with a start card in the middle of the window: **New project...** (also **File > New project...**, <kbd>Ctrl</kbd>+<kbd>N</kbd>) and **Open project...**, then the projects you opened recently, newest first. A [project](../glossary.md#project) is a folder of plain text files that holds the model, the setup, the tools and the operations of one job.

- **Recent projects.** Each row shows the project's name, the folder it is in under it (shortened to fit, with your home folder as `~`; rest the pointer on the row for the full path) and, at the right, when you last opened it: "5 min ago", "2 h ago", "Yesterday", the day of the week within a week, then the date. Click anywhere on a row, and the **Open project** dialog opens with its folder filled in; press **OK** to open it. The five newest show; **Show all** lists the rest, up to 10. The same list is under **File > Open recent**. The list is kept on your computer, never in a project.
  - **With the keyboard,** the list is one <kbd>Tab</kbd> stop: <kbd>↑</kbd> and <kbd>↓</kbd> (and <kbd>Home</kbd>, <kbd>End</kbd>) move between rows, <kbd>Enter</kbd> opens, <kbd>Delete</kbd> removes, and <kbd>Shift</kbd>+<kbd>F10</kbd> or the menu key opens the row's menu: **Open**, **Copy path** and **Remove from the list**. A right click opens the same menu.
  - **Removing a row** (its **×**, <kbd>Delete</kbd> or the menu) takes it off the list only; the project is not touched. **Clear list** empties the list. Either way the card offers **Undo**.
  - **A project that is not where it was** (moved, renamed, deleted, or on a drive that is not connected) stays on the list, greyed, with **Folder not found**. Choose it to **Locate…** it, which opens **Open project** near where it was, or to remove it from the list. It is never dropped from the list without you, and it shows normally again when its drive is back.
- **Dropping a file.** Drag an STL or STEP file onto the window to start a new project with it: **New project** opens with the project named after the file, and after **OK** the import window opens on the file. With a project open, a dropped model opens the import window instead. Drag a project folder (or its `project.toml`) onto the window to open it. While you drag, the window says what the drop will do. Drop one file at a time: of several, only the first that can be used is taken, and **Messages** names the rest.
- **On Linux with Wayland,** dropping files does not work yet: the program sees no drop. Run it in an X11 session (or under XWayland), or use the buttons and the recent list, which work everywhere.

The program does not save by itself unless you turn on **Auto-save**, the switch at the top left beside the project's name (or **File > Save automatically**): it then saves the project as **File > Save** does, at once and every few minutes while there are changes (**File > Settings** sets how often). Otherwise use **File > Save** (<kbd>Ctrl</kbd>+<kbd>S</kbd>) as you work; the window title says when there are changes you have not saved. As a safety net the program also keeps recovery copies of an open project (**File > Settings** sets how often), and offers to recover one when the project is opened again after a crash. They do not replace saving: a recovered project is kept only until you save it, and Messages warns "Recovered checkpoint" until you do. Edits in a form take effect when you press <kbd>Enter</kbd> or leave the field, and **Edit > Undo** reverses them. **Edit > Undo history** (<kbd>Ctrl</kbd>+<kbd>H</kbd>, or the ☰ button at the right of the title bar) lists every change since the project was opened, newest first, with when you last saved; choose a change to take the project back to it, or forward again.

Next: [Your first project](../tutorial/index.md) takes you through one job from start to finish.

## Where the program keeps its log

The program writes a log file, `openchuckcam.log`, with what happened at start-up, the graphics adapter, warnings and errors. It never leaves your computer. **Help > About** has a button that opens the folder it is in.

| System | Folder, when the program's own folder cannot be written |
| --- | --- |
| Linux | `~/.local/state/openchuckcam` |
| macOS | `~/Library/Logs/OpenChuckCAM` |
| Windows | `%LOCALAPPDATA%\OpenChuckCAM\logs` |

Otherwise the log is in the program's own folder. When you report a problem, you can attach it if you choose to.

**Nightly builds.** A nightly build (the Pre-release channel) keeps its log, its settings, its machine profiles and its tool library in folders of its own, so you can have a release and a nightly build on one computer without them sharing files. In every folder this guide names, a nightly build uses `OpenChuckCAM-Prerelease` where it says `OpenChuckCAM` (and `openchuckcam-prerelease` for the log on Linux). A nightly build starts with the default settings and the default tools, and your projects are not affected: they are your own files. The first time a nightly build starts and your release has machine profiles or tools, it asks once whether to copy them: **Copy** copies the machine profiles and the tool library (never your settings) and leaves the release's files as they are, and **Start empty** copies nothing. It does not ask again. If the copy cannot be completed, or your answer cannot be kept, the files it copied are taken back and you are asked again the next time; if the default tools cannot be installed afterwards, the window says so. A nightly build's log goes first in a folder of its own beside the program, `openchuckcam-prerelease`, then in its per-user folder, and last in the temporary folder, always apart from the release's. **Help > About** names the channel of the build you are running.
