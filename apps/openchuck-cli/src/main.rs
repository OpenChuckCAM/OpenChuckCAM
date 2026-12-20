// SPDX-License-Identifier: AGPL-3.0-or-later
//! `openchuck-cli`: the headless front end over `openchuck-app` (GC-11, NFR-08).
//!
//! Wiring only: every action goes through the application API.

// A command-line tool reports on standard output and standard error.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use clap::{Parser, Subcommand};
use openchuck_app::model::{
    Axis, AxisDirection, Degrees, LengthUnit, ModelInspection, TransformStep, UnitConcern,
    UnitQuestion, orient_to_rotary_axis,
};
use openchuck_app::project::id::SetupId;
use openchuck_app::project::{Item, ModelCheck, ModelRef, Placement, Setup};
use openchuck_app::setup::{
    ARange, Aabb, Clearance, Confirmation, HeldRegion, MachineProfile, Millimetres, Point3,
    ProfileEntry, SetupReport, Stock, Tab, TabLayout, TabShape, WorkOffsetRegister, Workholding,
    a_direction, builtin, builtin_entry, builtin_keys, list_library, load_profile_entry,
};
use openchuck_app::simulation::{DEFAULT_CELL, SimulationSettings};
use openchuck_app::tools::{
    ControllerMapping, LibraryTool, NumberSource, SnapshotStatus, ToolLibrary, ToolNumbering,
    ToolReport, ToolSet, check_tools, default_controller, describe, describe_controller, find_tool,
    load_profile as load_tool_profile, tool_number_plan, tool_numbering_command,
    with_custom_profile,
};
use openchuck_app::{
    AppError, Application, CheckLevel, Command, ModelStorage, OutputGrouping, PostSelection, Query,
    QueryResult, SimulationReport, Threads, VERIFY_GCODE_NOTICE, inspect_file,
};

/// The setup's clearance rules.
#[derive(clap::Args, Debug)]
struct ClearanceArgs {
    /// The setup's minimum clearance radius in mm, the smallest safe
    /// cylinder that clears its chuck, jaws, headstock and tailstock, or
    /// `machine` to use the machine profile's.
    #[arg(long, allow_hyphen_values = true)]
    min_clearance: Option<String>,
    /// Clearance from stock: the margin in mm added to the stock's
    /// radius (the safe cylinder grows to it and to the minimum, and the
    /// safe Z to at least that radius), or `off`.
    #[arg(long, allow_hyphen_values = true)]
    clearance_from_stock: Option<String>,
}

/// The workholding options of `setup`.
#[derive(Debug, clap::Args)]
struct HoldingArgs {
    /// The length the workholding grips at the start (lower X end) of
    /// the stock, `LENGTH` or `LENGTH,DIAMETER` in mm, or `none`. The
    /// held region is never machined.
    #[arg(long)]
    held_start: Option<String>,
    /// As --held-start, at the end (higher X end) of the stock.
    #[arg(long)]
    held_end: Option<String>,
    /// Add a retaining tab: `cylinder=X_START,LENGTH,DIAMETER` or
    /// `frustum=X_START,LENGTH,START_DIAMETER,END_DIAMETER` (the diameters
    /// at X_START and at X_START+LENGTH), on the axis; end with
    /// `@COUNT,START_ANGLE,RADIAL_OFFSET` for COUNT tabs around the axis.
    /// Repeat for more tabs.
    #[arg(long = "tab")]
    tabs: Vec<String>,
    /// Remove all the setup's tabs first.
    #[arg(long)]
    clear_tabs: bool,
    /// Add the default tabs, computed from the part: one at the
    /// head and one at the tail, frustums with the small end on the part.
    /// For a setup with a part, stock and no tabs.
    #[arg(long, conflicts_with = "new")]
    default_tabs: bool,
}

/// What to do with the tool numbers when G-code is written.
#[derive(Debug, Clone, Copy, clap::ValueEnum)]
enum NumberChoice {
    /// Confirm the numbers as they are.
    Keep,
    /// Renumber in order of first use.
    Auto,
}

#[derive(Debug, Parser)]
#[command(
    name = "openchuck-cli",
    version,
    long_version = openchuck_buildinfo::current_text(),
    about = "OpenChuckCAM without the UI"
)]
struct Cli {
    /// Worker threads (default: one per core).
    #[arg(long, global = true)]
    threads: Option<usize>,
    /// The share of this computer's memory one toolpath job may use, in
    /// percent: 10 to 90 in steps of 5 (default 50). Adaptive spacing that
    /// would need more is stopped with an error and nothing is made for its
    /// operation; other strategies and other memory a job uses are not
    /// limited by it. It is not a guarantee that the system will not stop the
    /// program when the computer runs short of memory.
    #[arg(long, global = true, value_parser = job_memory_percent)]
    job_memory: Option<u8>,
    /// Create a project in a folder that has none, instead of asking.
    #[arg(long, global = true)]
    create: bool,
    #[command(subcommand)]
    command: Action,
}

#[derive(Debug, Subcommand)]
enum Action {
    /// Create a new, empty project folder.
    New {
        /// The project folder (created if needed).
        project: PathBuf,
        /// The project's name (default: the folder name).
        #[arg(long)]
        name: Option<String>,
    },
    /// Check that a project opens, its files are valid and its model files
    /// match their recorded hashes.
    Validate {
        /// The project folder.
        project: PathBuf,
    },
    /// Load and save a project, rewriting only files whose text changes.
    Resave {
        /// The project folder.
        project: PathBuf,
    },
    /// Regenerate every toolpath and write the G-code.
    Regenerate {
        /// The project folder.
        project: PathBuf,
        /// Folder to write G-code files into (default: print a summary only).
        /// The export checks run first: when one blocks, such as a file
        /// that fails its replay check, nothing is written.
        #[arg(long)]
        out: Option<PathBuf>,
        /// The post: a built-in id (`makera-z1`, `linuxcnc`) or a post folder.
        /// Without one only toolpaths are generated.
        #[arg(long)]
        post: Option<String>,
        /// Tool numbers for the G-code: `keep` confirms the numbers
        /// shown, `auto` renumbers in order of first use. On a terminal the
        /// numbers are shown and you are asked; otherwise this is required.
        #[arg(long, value_enum)]
        tool_numbers: Option<NumberChoice>,
        /// How the G-code is split into files: `project`, `setup` (the
        /// default), `operation` or `tool`.
        #[arg(long, default_value = "setup")]
        grouping: OutputGrouping,
        /// Also write the setup sheet as HTML and PDF into the `--out` folder.
        #[arg(long)]
        setup_sheet: bool,
        /// The unit the setup sheet's lengths are written in: `mm` (the
        /// default) or `in`. The program is in millimetres either way.
        #[arg(long, default_value = "mm")]
        sheet_units: openchuck_app::SheetUnits,
        /// Write the files of this run even though an operation's path is
        /// partial (adaptive spacing met a limit or could not confirm a
        /// place; the warning says where). It acknowledges this run only.
        #[arg(long)]
        acknowledge_partial_path: bool,
        /// Write the files of this run even though they hold possible
        /// collisions of the tool, its shank or its holder (such as stock
        /// past the flutes or a tool too long to clear the workholding; the
        /// warnings say where). It acknowledges this run only; read each
        /// warning first.
        #[arg(long)]
        acknowledge_collision_warnings: bool,
        /// Turn on the Thorough gouge check of every simultaneous finishing
        /// operation for this run (not saved), including operations saved
        /// with it off: every move is checked along its whole length for the
        /// whole cutting part; a wider shank is checked at the tested points.
        /// Places that could not be shown to stay within the tolerance are
        /// left out and listed. A new operation has the check on already.
        /// Generation takes longer: on test parts, 1.2 times with a ball end and 1.1 to 1.8 times with a flat end.
        #[arg(long)]
        thorough_gouge_check: bool,
        /// Write the files of this run even though a retaining tab does not
        /// meet the part and so holds nothing there (the warning says which
        /// tab): the part may drop or shift when it is cut free. It
        /// acknowledges this run only; read each warning first.
        #[arg(long)]
        acknowledge_unheld_tabs: bool,
    },
    /// Regenerate and simulate material removal for every operation, then
    /// compare the stock left with each setup's part. Fails when the stock
    /// is overcut beyond one cell or a rapid
    /// move removes material.
    Simulate {
        /// The project folder.
        project: PathBuf,
        /// Set the simulation cell in mm and save it in the project first
        /// (default 0.1; finer costs time and memory, down to 0.025).
        #[arg(long)]
        cell: Option<f64>,
        /// Turn on the Thorough gouge check of every simultaneous finishing
        /// operation for this run (not saved), including operations saved
        /// with it off: every move is checked along its whole length for the
        /// whole cutting part; a wider shank is checked at the tested points.
        /// Places that could not be shown to stay within the tolerance are
        /// left out and listed. A new operation has the check on already.
        /// Generation takes longer: on test parts, 1.2 times with a ball end and 1.1 to 1.8 times with a flat end.
        #[arg(long)]
        thorough_gouge_check: bool,
    },
    /// Compare a LinuxCNC simulator report with the replay of the G-code file
    /// it ran: every move must reach its position, LinuxCNC must
    /// report no fault, and the program must end where the replay says.
    GcodeSim {
        /// Original LinuxCNC file; --source-lines selects a bounded fixture's original range.
        program: PathBuf,
        /// The simulator driver's JSON report.
        report: PathBuf,
        /// Largest allowed difference per line in mm or degrees. The driver
        /// samples about once a millisecond and LinuxCNC's line number lags
        /// the motion, so a line can seem to end 0.05 degrees short at
        /// 45 degrees a second; the final position is held to 0.001.
        #[arg(long, default_value_t = 0.1)]
        tolerance: f64,
        /// Check a bounded fixture against inclusive FIRST:LAST lines of the original file.
        /// Both actual boundaries are independently checked using the full original prefix.
        #[arg(long, value_name = "FIRST:LAST")]
        source_lines: Option<String>,
    },
    /// Show the tool numbers the program will use, or change them.
    /// The choice is saved in the project.
    ToolNumbers {
        /// The project folder.
        project: PathBuf,
        /// Renumber in order of first use, from 1.
        #[arg(long)]
        auto: bool,
        /// Give a tool a number by hand: `TOOL=NUMBER` (the tool by name, ID
        /// or `T<n>`). Repeat for more tools.
        #[arg(long = "set", value_name = "TOOL=NUMBER")]
        set: Vec<String>,
        /// The largest tool number to allow (default: the machine profile's).
        #[arg(long)]
        max: Option<u32>,
    },
    /// Print a summary of a project.
    Report {
        /// The project folder.
        project: PathBuf,
    },
    /// Write one file for a bug report: the build information and
    /// the log files always; the project's own files, its model files and
    /// program files only when asked. Folder names show the home folder as
    /// "~". Nothing is sent anywhere; attach the file to your report
    /// yourself.
    BugReport {
        /// The zip file to write.
        #[arg(long)]
        out: PathBuf,
        /// The folder of the log files, as Help > About shows it. Without it,
        /// no log is included.
        #[arg(long)]
        log_folder: Option<PathBuf>,
        /// A project folder whose own files to include (not its models).
        #[arg(long)]
        project: Option<PathBuf>,
        /// Also include the project's model files.
        #[arg(long, requires = "project")]
        models: bool,
        /// A program file to include; may be given more than once.
        #[arg(long)]
        program: Vec<PathBuf>,
    },
    /// Print the summary and check report of a model file, or of every
    /// model in a project folder.
    Inspect {
        /// A model file, or a project folder.
        path: PathBuf,
        /// The unit a model file is in (um, mm, cm, m or in); millimetres if
        /// not given. Not used for a project, whose models keep their units.
        #[arg(long)]
        units: Option<String>,
    },
    /// Add a model file to a project. A file outside the project
    /// folder is copied into its models folder, so the folder can be moved,
    /// zipped or shared; the original file is not changed.
    Import {
        /// The project folder.
        project: PathBuf,
        /// The model file.
        file: PathBuf,
        /// Leave a file from outside the project folder where it is and link
        /// it by its path. If the project folder is moved without it, the
        /// model will be missing.
        #[arg(long)]
        link: bool,
        /// The unit the file is in (um, mm, cm, m or in). Without it the file
        /// is read in mm, and a terminal is asked if the file names another
        /// unit or the part's size is implausible in mm.
        #[arg(long)]
        units: Option<String>,
    },
    /// Copy models that are outside the project folder into its models
    /// folder, so the folder is self-contained. The originals are not
    /// changed, and selections and toolpaths stay as they are.
    CopyModel {
        /// The project folder.
        project: PathBuf,
        /// The model (its ID, path or name); every linked model if not
        /// given.
        model: Option<String>,
    },
    /// List the built-in machine profiles and those in a library folder.
    Machines {
        /// A folder of machine profile files.
        #[arg(long)]
        library: Option<PathBuf>,
    },
    /// Show a project's machine profile, or set it from a built-in profile
    /// (by key or name) or a profile file. The project keeps its own copy.
    Machine {
        /// The project folder.
        project: PathBuf,
        /// A built-in profile's key or name (see `machines`), or a profile
        /// file; omit to show the current one.
        profile: Option<String>,
        /// A folder of machine profile files to look in by file stem.
        #[arg(long)]
        library: Option<PathBuf>,
        /// Remove the project's machine profile.
        #[arg(long, conflicts_with = "profile")]
        clear: bool,
    },
    /// Add or edit a setup: part, stock, material, part and work offsets and
    /// clearance, then print its checks. Without
    /// options it only prints them.
    Setup {
        /// The project folder.
        project: PathBuf,
        /// The setup, by ID or name. Omit with --new.
        setup: Option<String>,
        /// Add a new setup with this name.
        #[arg(long, conflicts_with = "setup")]
        new: Option<String>,
        /// Rename the setup.
        #[arg(long)]
        name: Option<String>,
        /// The model machined in this setup, by ID or path, or `none`.
        #[arg(long)]
        part: Option<String>,
        /// `cylinder=DIAMETER,LENGTH,X_START`, `box=X0,Y0,Z0,X1,Y1,Z1`,
        /// `bbox=OFFSET` (the part's bounding box grown by OFFSET), or `none`.
        /// Millimetres. X_START, X0 and X1 are along the rotary axis, from the
        /// work zero (Zero at X, with --work-x in the same command if you give
        /// it); the others are in the model frame.
        #[arg(long)]
        stock: Option<String>,
        /// The stock material's name, or `none`.
        #[arg(long)]
        material: Option<String>,
        /// How far this setup moves the part along the rotary axis from where
        /// its placement puts it, in mm; the stock, tabs and work zero stay.
        #[arg(long, allow_hyphen_values = true)]
        part_offset: Option<f64>,
        /// The work offset register (G54 to G59).
        #[arg(long)]
        work_offset: Option<String>,
        /// Zero at X: where the work zero is on the rotary axis, measured from
        /// the machine's rotary reference point, in mm. It moves only the
        /// program's X0: the stock, the held regions and the tabs stay where
        /// they are, and the X values typed for them are from this zero.
        #[arg(long, allow_hyphen_values = true)]
        work_x: Option<f64>,
        /// `RADIUS,SAFE_Z` in mm from the rotary axis, or `machine` to use
        /// the machine profile's.
        #[arg(long)]
        clearance: Option<String>,
        #[command(flatten)]
        rules: Box<ClearanceArgs>,
        #[command(flatten)]
        holding: Box<HoldingArgs>,
    },
    /// List a project's tool snapshots with their checks, and compare them
    /// with a tool library folder. The snapshots always win;
    /// differences are only reported.
    Tools {
        /// The project folder.
        project: PathBuf,
        /// A tool library folder to compare with.
        #[arg(long)]
        library: Option<PathBuf>,
    },
    /// Show a project's tool; add one from a tool library; update a snapshot
    /// from the library; set its tool number and offsets; or remove it.
    /// The project keeps its own copy.
    Tool {
        /// The project folder.
        project: PathBuf,
        /// The tool: by ID, name or `T<number>` in the project, or with
        /// --add by ID or name in the library (or `T<number>` in the project
        /// machine's tool set).
        tool: String,
        /// Copy the tool from the library into the project. Its number comes
        /// from the machine's tool set, or is the next free one, unless
        /// --number is given.
        #[arg(long)]
        add: bool,
        /// Replace the project's snapshot with the library's version, keeping
        /// the project's tool number.
        #[arg(long, conflicts_with = "add")]
        update: bool,
        /// The tool library folder for --add and --update.
        #[arg(long)]
        library: Option<PathBuf>,
        /// Set the tool number (T).
        #[arg(long)]
        number: Option<u32>,
        /// Set the length offset register (H), or 0 to follow the tool number.
        #[arg(long)]
        length_offset: Option<u32>,
        /// Set the diameter offset register (D), or 0 to follow the tool number.
        #[arg(long)]
        diameter_offset: Option<u32>,
        /// Set how far the tool sticks out of the collet, tip to collet face,
        /// in mm, or `none` to leave it to the assumption (flute length +
        /// 5 mm). The tool-length checks use it.
        #[arg(long, value_name = "MM|none")]
        stick_out: Option<String>,
        /// Remove the tool from the project.
        #[arg(long, conflicts_with_all = ["add", "update"])]
        remove: bool,
    },
    /// Work with a tool library: a folder with one file per tool and machine
    /// tool sets in `tool-sets/`, stored separately from projects.
    Library {
        /// The tool library folder (created when first written).
        library: PathBuf,
        #[command(subcommand)]
        action: LibraryAction,
    },
    /// Set the unit a project's model is in.
    Units {
        /// The project folder.
        project: PathBuf,
        /// The model, by ID or by its path in the project.
        model: String,
        /// um, mm, cm, m or in; or `default` to unset it (read in mm, and
        /// asked again if the file suggests another unit).
        unit: String,
    },
    /// Add placement steps to a project's model, applied in the order given
    /// after its existing steps. Steps: `translate=X,Y,Z`,
    /// `rotate=AXIS:DEGREES`, `scale=FACTOR`, `mirror=AXIS`, `centre` (onto
    /// the rotary axis) and `orient=DIRECTION`, which turns the part's
    /// DIRECTION (such as +z) onto the rotary axis and centres it.
    Transform {
        /// The project folder.
        project: PathBuf,
        /// The model, by ID or by its path in the project.
        model: String,
        /// The steps to add.
        steps: Vec<String>,
        /// Remove the model's existing steps first.
        #[arg(long)]
        clear: bool,
    },
}

#[derive(Debug, Subcommand)]
enum LibraryAction {
    /// List the library's tools, tool sets and unreadable files.
    List,
    /// Copy tools from another library folder or a single tool file: new
    /// tools get new files, a tool with the same ID replaces the library's.
    Import {
        /// The library folder or tool file to read.
        from: PathBuf,
    },
    /// Write some or all of the library's tools into another folder.
    Export {
        /// The folder to write into.
        to: PathBuf,
        /// The tools, by ID or name (default: all).
        tools: Vec<String>,
    },
    /// Give a library tool the custom profile in a profile text file;
    /// its diameter becomes the profile's end radius doubled.
    Profile {
        /// The tool, by ID or name.
        tool: String,
        /// The custom profile file.
        file: PathBuf,
    },
    /// Copy a project's tool snapshot into the library, replacing the
    /// library tool with the same ID. The project's tool number stays in the
    /// project.
    Store {
        /// The project folder.
        project: PathBuf,
        /// The tool, by ID, name or `T<number>` in the project.
        tool: String,
    },
    /// Show or edit a machine's default tool set: the tool numbers a
    /// project for that machine gives library tools.
    ToolSet {
        /// The machine profile's name, for example "Makera Z1".
        machine: String,
        /// `NUMBER=TOOL` (tool by ID or name): give the tool this number,
        /// replacing whatever had the number or the tool before.
        #[arg(long = "set")]
        set: Vec<String>,
        /// Remove the tool with this number from the set.
        #[arg(long = "unset")]
        unset: Vec<u32>,
    },
}

/// Prints a run's messages on standard error, each at its own level
/// (decision 0536 section 5): each operation's warnings and the run's own as
/// `warning:`, and its information as `note:`, with one feed-limit line per
/// operation in place of the per-move notes (decision record 0430), as the
/// Results tab shows them.
fn print_run(project: &openchuck_app::project::Project, run: &openchuck_app::Regeneration) {
    for line in run_lines(project, run) {
        eprintln!("{line}");
    }
}

/// The lines [`print_run`] prints: the warnings, then the information as the
/// Results tab shows it (decision 0536 section 5).
fn run_lines(
    project: &openchuck_app::project::Project,
    run: &openchuck_app::Regeneration,
) -> Vec<String> {
    let mut lines: Vec<String> = run
        .operation_warnings(project)
        .into_iter()
        .chain(run.warnings.iter().cloned())
        .map(|w| format!("warning: {w}"))
        .collect();
    let information = openchuck_app::note_groups::information(run, project);
    lines.extend(information.summaries.iter().map(|s| format!("note: {s}")));
    // Notes about consecutive moves with the same wording are one line, as
    // in the Results tab (issue 255; decision record 0218).
    lines.extend(
        openchuck_app::note_groups::group_notes(&information.notes)
            .into_iter()
            .map(|g| format!("note: {}", g.text)),
    );
    // One line per generated operation with its five values and its
    // estimated time (SIM-13, SIM-08).
    lines.extend(project.operations().iter().filter_map(|o| {
        run.operation_summary(o.id)
            .map(|s| format!("summary: operation '{}': {}", o.name, s.line()))
    }));
    // The whole run's estimated time and what it includes (SIM-08).
    if !run.toolpath.groups.is_empty() {
        let estimate = run.machining_estimate();
        lines.push(format!(
            "estimate: {} in all. {}",
            openchuck_app::machining_time::time_text(estimate.total().total()),
            openchuck_app::machining_time::basis(&estimate)
        ));
    }
    lines
}

/// How often [`wait_showing_progress`] reads the job's progress.
const PROGRESS_POLL: std::time::Duration = std::time::Duration::from_millis(200);

/// Waits for `job`, showing on a terminal its progress and, once it can be
/// estimated, the time it has left (UI-09; decision record 0751 steps 4 and
/// 5). The line is rewritten in place on standard error and cleared when the
/// job ends. Off a terminal nothing is shown, so a script's output is as
/// before. The estimate reads the job's progress only: it never changes what
/// the job makes (GC-07).
fn wait_showing_progress(
    app: &Application,
    job: openchuck_app::JobHandle<openchuck_app::Regeneration>,
) -> std::result::Result<openchuck_app::Regeneration, AppError> {
    if !std::io::stderr().is_terminal() {
        return job.wait();
    }
    show_progress(
        &mut AppJob { app, job: &job },
        &mut std::io::stderr(),
        std::time::Instant::now,
    )
}

/// A running job as [`show_progress`] reads it: its id, the events since
/// the last read, and its result, waited for at most a while.
trait WatchedJob<T> {
    fn id(&self) -> openchuck_app::JobId;
    fn events(&mut self) -> Vec<openchuck_app::Event>;
    fn result_within(
        &mut self,
        timeout: std::time::Duration,
    ) -> Option<std::result::Result<T, AppError>>;
}

/// A job the application runs.
struct AppJob<'a, T> {
    app: &'a Application,
    job: &'a openchuck_app::JobHandle<T>,
}

impl<T> WatchedJob<T> for AppJob<'_, T> {
    fn id(&self) -> openchuck_app::JobId {
        self.job.id()
    }

    fn events(&mut self) -> Vec<openchuck_app::Event> {
        self.app.drain_events()
    }

    fn result_within(
        &mut self,
        timeout: std::time::Duration,
    ) -> Option<std::result::Result<T, AppError>> {
        self.job.wait_for(timeout)
    }
}

/// Shows `job`'s progress line on `out`, read on the clock `now`, until the
/// job ends, then clears it. It waits on the result between reads rather
/// than sleeping, so the result is handed back as soon as the job ends and
/// a time taken round the call is the job's own (the `simulated in` line).
fn show_progress<T>(
    job: &mut impl WatchedJob<T>,
    out: &mut impl std::io::Write,
    mut now: impl FnMut() -> std::time::Instant,
) -> std::result::Result<T, AppError> {
    let mut log = openchuck_app::JobLog::default();
    let mut shown = String::new();
    loop {
        let at = now();
        log.update_at(job.events(), at);
        let line = log
            .get(job.id())
            .map(|entry| {
                let left = log
                    .time_left_at(job.id(), at)
                    .map(openchuck_app::time_left_text);
                progress_line(entry, left)
            })
            .unwrap_or_default();
        if line != shown {
            // Padded to the last line's width, so none of it is left behind.
            let width = shown.chars().count();
            let _ = write!(out, "\r{line:width$}");
            let _ = out.flush();
            shown = line;
        }
        if let Some(result) = job.result_within(PROGRESS_POLL) {
            if !shown.is_empty() {
                let _ = write!(out, "\r{:width$}\r", "", width = shown.chars().count());
                let _ = out.flush();
            }
            return result;
        }
    }
}

/// The progress line of a running job: "Generating… 42 %, about 3 min
/// left", as the status bar says it (decision records 0218 and 0751).
fn progress_line(entry: &openchuck_app::JobEntry, left: Option<String>) -> String {
    let percent = entry
        .percent()
        .map(|p| format!(" {p} %"))
        .unwrap_or_default();
    let left = left.map(|l| format!(", {l}")).unwrap_or_default();
    format!("{}…{percent}{left}", entry.label)
}

fn main() -> ExitCode {
    match run(Cli::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

/// Turns the Thorough gouge check on for every simultaneous finishing
/// operation of the open project, for this run only: the project is not
/// saved after it (decision record 0729). Says how many it turned on.
fn thorough_check_on(app: &mut Application) -> Result<()> {
    use openchuck_app::path::simultaneous;
    use openchuck_app::project::ParameterValue;
    let ids: Vec<_> = app
        .project()
        .operations()
        .iter()
        .filter(|o| o.strategy == simultaneous::NAME)
        .map(|o| o.id)
        .collect();
    for &operation in &ids {
        app.execute(Command::SetParameter {
            operation,
            name: simultaneous::parameter::THOROUGH_CHECK.to_owned(),
            value: Some(ParameterValue::Flag(true)),
        })?;
    }
    eprintln!(
        "thorough gouge check on for {} (this run only, not saved)",
        openchuck_app::path::counted(
            ids.len(),
            "simultaneous finishing operation",
            "simultaneous finishing operations"
        )
    );
    Ok(())
}

/// Opens the project in `folder`. A folder with no project gives a warning
/// and an offer to create one: `--create` accepts it, a terminal is asked, and
/// anything else stops with an error so a script never carries on by accident
/// (decision record 0008 item 8).
fn open_project(
    folder: &Path,
    threads: Threads,
    create: bool,
    job_memory: u8,
) -> Result<Application> {
    let app = open_or_create(folder, threads, create)?;
    // The memory a toolpath job may use: a share of this computer's memory
    // (issue #847); no limit where the memory cannot be read.
    app.set_job_memory(openchuck_app::memory::JobMemory::of(
        job_memory,
        openchuck_app::memory::physical(),
        openchuck_app::memory::MemoryOrigin::CommandLine,
    ));
    Ok(app)
}

/// `--job-memory`: a whole percentage from 10 to 90, a multiple of 5.
fn job_memory_percent(text: &str) -> std::result::Result<u8, String> {
    let (least, _, most, step) = openchuck_app::memory::JOB_MEMORY_PERCENT;
    text.trim()
        .trim_end_matches('%')
        .parse::<u8>()
        .ok()
        .filter(|p| (least..=most).contains(p) && p % step == 0)
        .ok_or_else(|| {
            format!(
                "'{text}' is not a share of this computer's memory a job may use: give a whole \
                 percentage from {least} to {most}, in steps of {step}"
            )
        })
}

fn open_or_create(folder: &Path, threads: Threads, create: bool) -> Result<Application> {
    match Application::open(folder, threads) {
        Err(AppError::NoProject(path)) => {
            eprintln!(
                "warning: '{}' has no project.toml, so it is not a project yet",
                path.display()
            );
            let accepted = create || (std::io::stdin().is_terminal() && confirm_create());
            if !accepted {
                anyhow::bail!(
                    "no project in '{}'; run `openchuck-cli new {}` or pass --create",
                    path.display(),
                    path.display()
                );
            }
            let name = folder
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            let app = Application::create(folder, &name, threads)?;
            println!("{}: created project '{name}'", folder.display());
            Ok(app)
        }
        other => Ok(other?),
    }
}

/// Asks on the terminal whether to create a project here.
fn confirm_create() -> bool {
    eprint!("Create a project here? [y/N] ");
    let mut answer = String::new();
    std::io::stdin().read_line(&mut answer).is_ok()
        && matches!(answer.trim().to_ascii_lowercase().as_str(), "y" | "yes")
}

fn run(cli: Cli) -> Result<()> {
    let threads = cli.threads.map_or(Threads::All, Threads::Exactly);
    let create = cli.create;
    let job_memory = cli
        .job_memory
        .unwrap_or(openchuck_app::memory::JOB_MEMORY_PERCENT.1);
    match cli.command {
        Action::New { project, name } => {
            let name = name.unwrap_or_else(|| {
                project
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default()
            });
            Application::create(&project, &name, threads)?;
            println!("{}: created project '{name}'", project.display());
        }
        Action::Validate { project } => {
            let app = open_project(&project, threads, create, job_memory)?;
            let mut problems = 0;
            for (id, check) in app.check_models()? {
                let model = app.project().models().iter().find(|m| m.id == id);
                let path = model.map(ModelRef::label).unwrap_or_default();
                match check {
                    ModelCheck::Unchanged => match app.inspect_model(id) {
                        // Mesh problems are the user's to judge: warn only.
                        Ok(inspection) => {
                            if let Some(question) = &inspection.unit_question {
                                eprintln!("warning: model '{path}': {}", question.message());
                            }
                            for problem in inspection.report.problems() {
                                eprintln!("warning: model '{path}': {problem}");
                            }
                        }
                        Err(e) => {
                            problems += 1;
                            eprintln!("model '{path}' cannot be read: {e}");
                        }
                    },
                    ModelCheck::Changed { .. } => {
                        problems += 1;
                        eprintln!("model '{path}' has changed since it was added");
                    }
                    ModelCheck::Missing => {
                        problems += 1;
                        eprintln!("model '{path}' is missing");
                    }
                }
            }
            // A linked model is supported: a note, not a problem (decision
            // record 0307 item 5).
            for note in app.linked_model_notes() {
                eprintln!("note: {note}");
            }
            let long = app.project().long_order_keys();
            if !long.is_empty() {
                // A warning only: the project is valid (OI-35).
                eprintln!(
                    "warning: {} {} long order keys; renumbering their list would shorten them",
                    openchuck_app::path::counted(long.len(), "item", "items"),
                    if long.len() == 1 { "has" } else { "have" }
                );
            }
            if problems > 0 {
                anyhow::bail!("{}: {problems} model problem(s)", project.display());
            }
            // Setup problems are warnings: the user may have reasons (SET-06).
            if app.project().machine().is_none() && !app.project().setups().is_empty() {
                eprintln!(
                    "warning: the project has no machine profile; choose one with `openchuck-cli machine`"
                );
            }
            for report in app.check_setups()? {
                // In the one form, as Messages says them (decision record
                // 0644).
                for line in report.warning_lines() {
                    eprintln!("warning: {line}");
                }
                for note in report
                    .notes
                    .iter()
                    .filter(|n| !n.contains("no machine profile"))
                {
                    eprintln!("warning: {note}");
                }
            }
            for report in check_tools(app.project(), None) {
                for warning in &report.warnings {
                    eprintln!("warning: tool '{}': {warning}", report.name);
                }
            }
            print_run(app.project(), &app.regenerate()?);
            println!("{}: valid", project.display());
        }
        Action::Resave { project } => {
            let app = open_project(&project, threads, create, job_memory)?;
            app.save()?;
            println!("{}: saved", project.display());
        }
        Action::Regenerate {
            project,
            out,
            post,
            tool_numbers,
            grouping,
            setup_sheet,
            sheet_units,
            acknowledge_partial_path,
            acknowledge_collision_warnings,
            thorough_gouge_check,
            acknowledge_unheld_tabs,
        } => {
            let mut app = open_project(&project, threads, create, job_memory)?;
            if setup_sheet && out.is_none() {
                anyhow::bail!("--setup-sheet needs --out: say which folder to write it into");
            }
            if out.is_some() && post.is_none() && !setup_sheet {
                anyhow::bail!("--out needs --post: say which post to write the G-code with");
            }
            app.set_output_grouping(grouping);
            app.set_sheet_units(sheet_units);
            if post.is_some() {
                confirm_tool_numbers(&mut app, tool_numbers)?;
            }
            // After the tool numbers, which may save the project: the check
            // is for this run only.
            if thorough_gouge_check {
                thorough_check_on(&mut app)?;
            }
            app.set_post(post.as_deref().map(PostSelection::parse));
            let result = wait_showing_progress(&app, app.start_regenerate())?;
            print_run(app.project(), &result);
            if let Some((settings, sources)) = result.effective_short_blocks {
                eprintln!(
                    "short-block settings: {} ({}), {:.3} ms ({}), {} {} ({})",
                    settings.mode.label(),
                    sources.mode.as_str(),
                    settings.min_block_ms,
                    sources.min_block_ms.as_str(),
                    settings.block_window,
                    if settings.block_window == 1 {
                        "block"
                    } else {
                        "blocks"
                    },
                    sources.block_window.as_str()
                );
            }
            // The replay and G-code checks of every file, before anything is
            // written (GC-15; decision record 0540).
            for report in &result.reports {
                match &report.comparison {
                    Ok(c) => println!(
                        "  {}: {}; replay matches the toolpath (tip {:.4} mm, A {:.4} deg; cut {:.1} s, toolpath {:.1} s)",
                        report.file,
                        openchuck_app::path::counted(report.moves, "move", "moves"),
                        c.max_position_error,
                        c.max_a_error,
                        c.gcode_cut_seconds,
                        c.ir_cut_seconds
                    ),
                    Err(why) => println!(
                        "  {}: replay does not match the toolpath: {why}",
                        report.file
                    ),
                }
                for finding in &report.findings {
                    println!("  {}: check: {finding}", report.file);
                }
            }
            // The checks the export dialog makes before it writes, the same
            // ones, so the two cannot drift (GC-15; decision record 0540):
            // a blocking check writes nothing; a warning is said and the
            // files are written. A run that makes no G-code file (no
            // operation enabled) has nothing they protect, so it is not
            // checked, as before.
            let blocking = if post.is_some() && !result.gcode.is_empty() {
                let checks = app.export_checks(Some(&result), Some(&result), None);
                if !checks.checks.is_empty() {
                    eprintln!("checks before writing the G-code:");
                }
                for check in &checks.checks {
                    match check.level {
                        CheckLevel::Blocking => eprintln!("error: {}", check.text),
                        CheckLevel::Warning => eprintln!("warning: {}", check.text),
                    }
                }
                checks
                    .checks
                    .iter()
                    .filter(|c| c.level == CheckLevel::Blocking)
                    .count()
            } else {
                0
            };
            if blocking > 0 {
                // NFR-12: always printed when G-code is generated, written
                // or not.
                println!("{VERIFY_GCODE_NOTICE}");
                anyhow::bail!(
                    "{blocking} check(s) above stop the G-code from being written; nothing was written"
                );
            }
            // A partial path is written only when this run is acknowledged
            // (decision record 0239 item 10); nothing is written otherwise.
            let partial = openchuck_app::partial_operations(app.project(), &result);
            if out.is_some() && !partial.is_empty() {
                if !acknowledge_partial_path {
                    // NFR-12, decision record 0540 item 4: printed even when
                    // nothing is written (issue #645).
                    println!("{VERIFY_GCODE_NOTICE}");
                    anyhow::bail!(
                        "{} Pass --acknowledge-partial-path to write them.",
                        openchuck_app::partial_path_refusal(&partial)
                    );
                }
                eprintln!(
                    "warning: writing with the partial path of {} acknowledged for this run: \
                     it is not complete",
                    partial
                        .iter()
                        .map(|n| format!("'{n}'"))
                        .collect::<Vec<_>>()
                        .join(", ")
                );
            }
            // Possible collisions are written only when this run is
            // acknowledged (decision record 0538). A flag asks nothing, so the
            // command line still runs unattended (GC-16).
            let collisions = openchuck_app::collision_warnings(app.project(), &result);
            if out.is_some() && !collisions.is_empty() {
                if !acknowledge_collision_warnings {
                    // NFR-12, decision record 0540 item 4: printed even when
                    // nothing is written (issue #645).
                    println!("{VERIFY_GCODE_NOTICE}");
                    anyhow::bail!(
                        "{} Pass --acknowledge-collision-warnings to write them.",
                        openchuck_app::collision_refusal(&collisions)
                    );
                }
                eprintln!(
                    "warning: writing with {} possible collision{} acknowledged for this run: \
                     check each before running the program",
                    collisions.len(),
                    if collisions.len() == 1 { "" } else { "s" }
                );
            }
            // A tab that holds nothing is written only when this run is
            // acknowledged, with a flag of its own (issue #963; decision
            // 0733). A flag asks nothing (GC-16).
            let unheld = openchuck_app::unheld_tab_warnings(&result);
            if out.is_some() && !unheld.is_empty() {
                if !acknowledge_unheld_tabs {
                    println!("{VERIFY_GCODE_NOTICE}");
                    anyhow::bail!(
                        "{} Pass --acknowledge-unheld-tabs to write the files.",
                        openchuck_app::unheld_tab_refusal(&unheld)
                    );
                }
                eprintln!(
                    "warning: writing with {} tab{} that hold{} nothing acknowledged for this \
                     run: the part may drop or shift when it is cut free",
                    unheld.len(),
                    if unheld.len() == 1 { "" } else { "s" },
                    if unheld.len() == 1 { "s" } else { "" },
                );
            }
            if let Some(out) = &out {
                std::fs::create_dir_all(out)
                    .with_context(|| format!("cannot create output folder '{}'", out.display()))?;
                for (name, text) in &result.gcode {
                    let path = out.join(name);
                    std::fs::write(&path, text)
                        .with_context(|| format!("cannot write '{}'", path.display()))?;
                }
            }
            if setup_sheet && let Some(out) = &out {
                for path in app.write_setup_sheet_for_run(out, &result)? {
                    println!("wrote {}", path.display());
                }
            }
            println!(
                "{}: {} toolpath groups, {} G-code files",
                project.display(),
                result.toolpath.groups.len(),
                result.gcode.len()
            );
            // NFR-12: always printed when G-code is generated. A file whose
            // checks failed was a blocking check above, so none is written.
            println!("{VERIFY_GCODE_NOTICE}");
        }
        Action::Simulate {
            project,
            cell,
            thorough_gouge_check,
        } => {
            let mut app = open_project(&project, threads, create, job_memory)?;
            if let Some(cell) = cell {
                app.execute(Command::SetSimulation(SimulationSettings {
                    cell: Millimetres(cell),
                }))?;
                app.save()?;
            }
            // After the save: the check is for this run only.
            if thorough_gouge_check {
                thorough_check_on(&mut app)?;
            }
            let settings = app.project().simulation();
            println!(
                "{}: simulation cell {} mm (default {DEFAULT_CELL} mm; about {:.1} x the default's time and {:.1} x its memory)",
                project.display(),
                settings.cell.0,
                settings.relative_time(),
                settings.relative_memory()
            );
            let start = std::time::Instant::now();
            let result = wait_showing_progress(&app, app.start_simulate())?;
            let seconds = start.elapsed().as_secs_f64();
            print_run(app.project(), &result);
            let report = result
                .simulation
                .context("the pipeline returned no simulation report")?;
            let leaves = roughing_leaves(app.project());
            let failures = print_simulation(&report, &leaves, settings.cell.0);
            println!("simulated in {seconds:.1} s");
            if failures > 0 {
                anyhow::bail!("{failures} problem(s) found in the simulation above");
            }
        }
        Action::GcodeSim {
            program,
            report,
            tolerance,
            source_lines,
        } => {
            use openchuck_app::gcode::{
                Dialect, compare_simulator, compare_simulator_range, parse_sim_report, read, replay,
            };
            let text = std::fs::read_to_string(&program)
                .with_context(|| format!("cannot read '{}'", program.display()))?;
            let read = read(&text).map_err(|errors| {
                anyhow::anyhow!(
                    "{}: {}",
                    program.display(),
                    errors.first().map_or_else(String::new, ToString::to_string)
                )
            })?;
            let text = std::fs::read_to_string(&report)
                .with_context(|| format!("cannot read '{}'", report.display()))?;
            let sim = parse_sim_report(&text)?;
            let found = if let Some(lines) = source_lines {
                let (first, last) = lines
                    .split_once(':')
                    .context("--source-lines takes FIRST:LAST")?;
                compare_simulator_range(&read, &sim, first.parse()?..=last.parse()?, tolerance)?
            } else {
                let replayed = replay(&read, Dialect::Linuxcnc)
                    .map_err(|e| anyhow::anyhow!("{}: {e}", program.display()))?;
                compare_simulator(&replayed, &sim, tolerance)?
            };
            println!(
                "{}: the simulator reached all {} (largest difference {:.4}, {:.1} s of motion) and reported no fault",
                program.display(),
                openchuck_app::path::counted(found.moves, "move", "moves"),
                found.max_error,
                found.seconds
            );
        }
        Action::ToolNumbers {
            project,
            auto,
            set,
            max,
        } => {
            let mut app = open_project(&project, threads, create, job_memory)?;
            print_tool_numbers(&app);
            if auto || !set.is_empty() {
                let numbering = if auto {
                    if !set.is_empty() {
                        anyhow::bail!("use --auto or --set, not both");
                    }
                    ToolNumbering::InOrderOfUse { first: 1 }
                } else {
                    let mut pairs = Vec::new();
                    for item in &set {
                        let (tool, number) = item
                            .split_once('=')
                            .with_context(|| format!("--set '{item}': write TOOL=NUMBER"))?;
                        let number: u32 = number.trim().parse().with_context(|| {
                            format!("--set '{item}': '{number}' is not a tool number")
                        })?;
                        let found = find_tool(app.project(), tool).with_context(|| {
                            format!("--set '{item}': no single tool matches '{tool}'")
                        })?;
                        pairs.push((found.id, number));
                    }
                    ToolNumbering::Manual(pairs)
                };
                let max = max.or_else(|| app.project().machine().map(|m| m.max_tool_number));
                match tool_numbering_command(app.project(), &numbering, max)? {
                    Some(command) => {
                        app.execute(command)?;
                        app.save()?;
                        println!("tool numbers changed and saved:");
                        print_tool_numbers(&app);
                    }
                    None => println!("tool numbers unchanged"),
                }
            }
        }
        Action::BugReport {
            out,
            log_folder,
            project,
            models,
            program,
        } => {
            use openchuck_app::bug_report::{self, Choice, Sources};
            let logs = log_folder
                .map(|folder| {
                    // The current file and the three the program keeps.
                    (0..=3)
                        .map(|i| {
                            if i == 0 {
                                folder.join("openchuckcam.log")
                            } else {
                                folder.join(format!("openchuckcam.{i}.log"))
                            }
                        })
                        .filter(|p| p.is_file())
                        .collect()
                })
                .unwrap_or_default();
            let model_files = match (&project, models) {
                (Some(folder), true) => {
                    // Read only: a report never makes a project, so no
                    // offer to create one (NFR-20).
                    let app = match Application::open(folder, threads) {
                        Err(AppError::NoProject(path)) => anyhow::bail!(
                            "no project in '{}': --models takes a project folder",
                            path.display()
                        ),
                        other => other?,
                    };
                    app.project()
                        .models()
                        .iter()
                        .map(|m| m.path.resolve(folder))
                        .collect()
                }
                _ => Vec::new(),
            };
            let sources = Sources {
                build: openchuck_buildinfo::current_text().to_owned(),
                logs,
                project: project.clone(),
                models: model_files,
                programs: program.clone(),
                home: bug_report::home_folder(),
            };
            let entries = bug_report::entries(
                &sources,
                Choice {
                    project: project.is_some(),
                    models,
                    programs: !program.is_empty(),
                },
            );
            bug_report::write_zip(&out, &entries, bug_report::FIXED_TIME)
                .map_err(|e| anyhow::anyhow!(e))?;
            println!("{}: written; it holds:", out.display());
            for (name, size) in bug_report::preview(&entries) {
                println!("  {name} ({size} bytes)");
            }
            println!("Nothing was sent anywhere; attach the file to your report yourself.");
        }
        Action::Report { project } => {
            let app = open_project(&project, threads, create, job_memory)?;
            let summary = match app.query(Query::Summary) {
                QueryResult::Summary(summary) => summary,
                other => anyhow::bail!("unexpected answer to a summary query: {other:?}"),
            };
            println!("project:    {}", summary.location.display());
            println!("models:     {}", summary.models);
            println!("setups:     {}", summary.setups);
            println!("operations: {}", summary.operations);
            match app.project().machine() {
                Some(profile) => {
                    println!();
                    print_machine(profile);
                }
                None => println!("machine:    none"),
            }
            for report in app.check_setups()? {
                println!();
                print_setup(&app, &report);
            }
            for report in check_tools(app.project(), None) {
                println!();
                print_tool(&app, &report);
            }
        }
        Action::Inspect { path, units } => {
            if path.is_dir() {
                let app = open_or_create(&path, threads, create)?;
                let ids: Vec<_> = app.project().models().iter().map(|m| m.id).collect();
                if ids.is_empty() {
                    println!("{}: no models", path.display());
                }
                for (i, id) in ids.into_iter().enumerate() {
                    if i > 0 {
                        println!();
                    }
                    println!("id:        {id}");
                    print_inspection(&app.inspect_model(id)?);
                }
            } else {
                let units = units.as_deref().map(parse_unit).transpose()?;
                print_inspection(&inspect_file(&path, units, threads)?);
            }
        }
        Action::Import {
            project,
            file,
            link,
            units,
        } => {
            let units = units.as_deref().map(parse_unit).transpose()?;
            let mut app = open_project(&project, threads, create, job_memory)?;
            let storage = if link {
                ModelStorage::Link
            } else {
                ModelStorage::Copy
            };
            let (id, mut inspection) = app.add_model_as(&file, units, storage)?;
            println!("{}: added model {id}", project.display());
            let model = app.find_model(&id.to_string())?;
            // Where it is stored decides what is said, not whether a name was
            // recorded: a linked file reached through a link of another name
            // has one too.
            if !model.path.is_outside_project() && model.name.is_some() {
                println!(
                    "{}: copied into the project folder as {}; the original file is not changed",
                    model.display_name(),
                    model.path.as_str()
                );
            } else if model.path.is_outside_project() {
                println!(
                    "{}: linked from outside the project folder ({}). If the project folder is \
                     moved without it, the model will be missing.",
                    model.display_name(),
                    model.path.as_str()
                );
            }
            // The file names another unit, or its size is implausible in mm:
            // ask on a terminal; otherwise leave it unanswered and say how.
            if let Some(question) = &inspection.unit_question {
                if std::io::stdin().is_terminal() {
                    let answer = ask_unit(question);
                    app.execute(Command::SetModelUnits {
                        model: id,
                        units: Some(answer),
                    })?;
                    inspection = app.inspect_model(id)?;
                } else {
                    eprintln!("warning: {}", question.message());
                    eprintln!(
                        "  set it with `openchuck-cli units {} {id} <unit>`, or `mm` to keep millimetres",
                        project.display()
                    );
                }
            }
            app.save()?;
            print_inspection(&inspection);
        }
        Action::CopyModel { project, model } => {
            let mut app = open_project(&project, threads, create, job_memory)?;
            let ids = match model {
                Some(text) => vec![app.find_model(&text)?.id],
                None => app.linked_models(),
            };
            if ids.is_empty() {
                println!(
                    "{}: no models are outside the project folder",
                    project.display()
                );
            }
            // Every model that can be copied is; each refusal is reported.
            let mut refused = 0;
            for id in ids {
                match app.copy_model_into_project(id) {
                    Ok(path) => {
                        let model = app.find_model(&id.to_string())?;
                        println!(
                            "{}: copied into the project folder as {}; the original file is not \
                             changed",
                            model.display_name(),
                            path.as_str()
                        );
                    }
                    Err(e) => {
                        refused += 1;
                        eprintln!("error: {e}");
                    }
                }
            }
            app.save()?;
            if refused > 0 {
                anyhow::bail!("{}: {refused} model(s) not copied", project.display());
            }
        }
        Action::Machines { library } => {
            for key in builtin_keys() {
                let profile = builtin(key)
                    .transpose()?
                    .with_context(|| format!("no built-in {key}"))?;
                println!(
                    "{key:<16} {} (built in; {} of {} values unconfirmed)",
                    profile.name,
                    profile.unconfirmed_fields().len(),
                    profile.fields().len()
                );
            }
            if let Some(dir) = library {
                for (path, profile) in list_library(&dir)? {
                    let stem = path
                        .file_stem()
                        .map(|s| s.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    match profile {
                        Ok(p) => println!("{stem:<16} {} ({})", p.name, path.display()),
                        Err(e) => eprintln!("warning: {e}"),
                    }
                }
            }
        }
        Action::Machine {
            project,
            profile,
            library,
            clear,
        } => {
            let mut app = open_project(&project, threads, create, job_memory)?;
            if clear {
                app.execute(Command::SetMachine(None))?;
                app.save()?;
                println!("{}: machine profile removed", project.display());
            } else if let Some(text) = profile {
                // The copy keeps the profile's ID, so it can be compared with
                // its source later (OI-128).
                let entry = find_profile(&text, library.as_deref())?;
                app.execute(Command::SetMachineFrom {
                    machine: Some(Box::new(entry.profile)),
                    id: entry.id,
                })?;
                app.save()?;
            }
            match app.project().machine() {
                Some(profile) => print_machine(profile),
                None => println!("{}: no machine profile", project.display()),
            }
        }
        Action::Setup {
            project,
            setup,
            new,
            name,
            part,
            stock,
            material,
            part_offset,
            work_offset,
            work_x,
            clearance,
            rules,
            holding,
        } => {
            let ClearanceArgs {
                min_clearance,
                clearance_from_stock,
            } = *rules;
            let HoldingArgs {
                held_start,
                held_end,
                tabs,
                clear_tabs,
                default_tabs,
            } = *holding;
            let mut app = open_project(&project, threads, create, job_memory)?;
            let mut edited = match (&new, &setup) {
                (Some(name), _) => Setup::new(SetupId::new(), name.clone()),
                (None, Some(text)) => app.find_setup(text)?.clone(),
                (None, None) => anyhow::bail!("name a setup, or add one with --new NAME"),
            };
            if let Some(name) = name {
                edited.name = name;
            }
            if let Some(part) = part {
                edited.part = match part.as_str() {
                    "none" => None,
                    text => Some(app.find_model(text)?.id),
                };
            }
            // Zero at X first: the X values typed for the stock and the tabs in
            // this command are from the work zero it sets (decision 0699).
            if let Some(x) = work_x {
                edited.frame.work_offset.x = Millimetres(x);
            }
            let frame = openchuck_app::position::WorkFrame::of_setup(&edited.frame);
            if let Some(stock) = stock {
                edited.stock = parse_stock(&stock, frame)?;
            }
            if let Some(material) = material {
                edited.material = (material != "none").then_some(material);
            }
            if let Some(offset) = part_offset {
                edited.frame.part_offset = Millimetres(offset);
            }
            if let Some(register) = work_offset {
                edited.frame.work_offset.register = WorkOffsetRegister::parse(&register)
                    .with_context(|| {
                        format!("'{register}' is not a work offset; use G54 to G59")
                    })?;
            }
            if let Some(clearance) = clearance {
                edited.clearance = parse_clearance(&clearance)?;
            }
            if let Some(text) = min_clearance {
                edited.clearance_rules.min_radius =
                    parse_optional_mm(&text, "machine", "--min-clearance", false)?;
            }
            if let Some(text) = clearance_from_stock {
                edited.clearance_rules.from_stock =
                    parse_optional_mm(&text, "off", "--clearance-from-stock", true)?;
            }
            if let Some(text) = held_start {
                edited.workholding.start = parse_held(&text)?;
            }
            if let Some(text) = held_end {
                edited.workholding.end = parse_held(&text)?;
            }
            if clear_tabs {
                edited.workholding.tabs.clear();
            }
            for text in &tabs {
                edited.workholding.tabs.push(parse_tab(text, frame)?);
            }
            let id = edited.id;
            // The workholding is checked as Apply checks it: a tab outside the
            // head and tail zones is refused and nothing is stored (OI-180;
            // decision 0523 item 5); a tab shorter along X than a tool, an
            // automatic tab with no room and tabs that overlap are warnings,
            // said and stored (decisions 0523 and 0539).
            let refuse_findings = |app: &Application, setup: &Setup| -> Result<()> {
                let found = app.check_setup_workholding(setup)?;
                // The warnings are said whether or not a refusal follows: a
                // warning found with a refusal is still a warning (issue
                // #611).
                for warning in found.iter().filter(|f| !f.refuses) {
                    eprintln!("warning: {}", warning.text);
                }
                let refused: Vec<&str> = found
                    .iter()
                    .filter(|f| f.refuses)
                    .map(|f| f.text.as_str())
                    .collect();
                anyhow::ensure!(refused.is_empty(), "{}", refused.join("\n"));
                Ok(())
            };
            refuse_findings(&app, &edited)?;
            if default_tabs {
                // Computed from the setup as it stands once the other
                // options are applied (the held regions fix the zones).
                let probe = edited.clone();
                app.execute(Command::Replace(Item::Setup(probe)))?;
                // Each end that has a default tab gets it; an end that has none
                // is said, with why, and the command goes on (issue #676).
                let report = app.start_default_tabs_report(id).wait()?;
                for (end, tab) in &report.created {
                    let end_x = tab.x_start.0 + tab.length.0;
                    // From the setup's work zero (decision 0699).
                    println!(
                        "Workholding (setup '{}'): added a default tab at the {}, {}",
                        edited.name,
                        end.name(),
                        openchuck_app::position::WorkFrame::of_setup(&edited.frame)
                            .x_span(tab.x_start.0, end_x)
                    );
                }
                for (end, why) in &report.skipped {
                    eprintln!(
                        "warning: Workholding (setup '{}'): no default tab at the {}. {}. Add the tab by hand with --tab",
                        edited.name,
                        end.name(),
                        capitalised(why)
                    );
                }
                edited
                    .workholding
                    .tabs
                    .extend(report.created.into_iter().map(|(_, tab)| tab));
                refuse_findings(&app, &edited)?;
            }
            let command = if new.is_some() {
                Command::Add {
                    item: Item::Setup(edited),
                    placement: Placement::End,
                }
            } else {
                Command::Replace(Item::Setup(edited))
            };
            app.execute(command)?;
            app.save()?;
            let report = app
                .check_setups()?
                .into_iter()
                .find(|r| r.setup == id)
                .context("the setup is missing after the edit")?;
            print_setup(&app, &report);
        }
        Action::Tools { project, library } => {
            let app = open_project(&project, threads, create, job_memory)?;
            let library = open_library(library.as_deref())?;
            if app.project().tools().is_empty() {
                println!("{}: no tools", project.display());
            }
            for (i, report) in check_tools(app.project(), library.as_ref())
                .iter()
                .enumerate()
            {
                if i > 0 {
                    println!();
                }
                print_tool(&app, report);
            }
        }
        Action::Tool {
            project,
            tool,
            add,
            update,
            library,
            number,
            length_offset,
            diameter_offset,
            stick_out,
            remove,
        } => {
            let mut app = open_project(&project, threads, create, job_memory)?;
            let library = open_library(library.as_deref())?;
            let need_library = || {
                library
                    .as_ref()
                    .context("--add and --update need --library FOLDER")
            };
            let id = if add {
                let entry = find_library_tool(need_library()?, app.project(), &tool)?;
                if app.project().tools().iter().any(|t| t.id == entry.id) {
                    anyhow::bail!(
                        "the project already has \"{}\"; use --update to refresh it from the library",
                        entry.name
                    );
                }
                let (controller, source) =
                    default_controller(app.project(), library.as_ref(), entry.id);
                app.execute(Command::Add {
                    item: Item::Tool(entry.snapshot(controller)),
                    placement: Placement::End,
                })?;
                let how = match source {
                    NumberSource::ToolSet => "from the machine's tool set".to_owned(),
                    NumberSource::ToolSetTaken { wanted } => format!(
                        "the next free number; the machine's tool set gives T{wanted}, which another tool here uses"
                    ),
                    NumberSource::NextFree => "the next free number".to_owned(),
                };
                println!(
                    "{}: added tool \"{}\" as T{} ({how})",
                    project.display(),
                    entry.name,
                    controller.number
                );
                entry.id
            } else {
                find_tool(app.project(), &tool)
                    .with_context(|| format!("the project has no single tool named \"{tool}\""))?
                    .id
            };
            let snapshot = app
                .project()
                .tools()
                .iter()
                .find(|t| t.id == id)
                .context("the tool is missing from the project")?
                .clone();
            if remove {
                app.execute(Command::Remove(openchuck_app::project::ItemId::Tool(id)))?;
                app.save()?;
                println!("{}: removed tool \"{}\"", project.display(), snapshot.name);
                return Ok(());
            }
            let mut edited = snapshot.clone();
            if update {
                let entry = need_library()?.get(id).with_context(|| {
                    format!(
                        "the library has no tool with the ID of \"{}\"",
                        snapshot.name
                    )
                })?;
                edited = entry.snapshot(snapshot.controller);
                edited.order = snapshot.order.clone();
            }
            if let Some(n) = number {
                edited.controller.number = n;
            }
            if let Some(h) = length_offset {
                edited.controller.length_offset = (h != 0).then_some(h);
            }
            if let Some(d) = diameter_offset {
                edited.controller.diameter_offset = (d != 0).then_some(d);
            }
            if let Some(text) = stick_out {
                let value = if text.trim().eq_ignore_ascii_case("none") {
                    openchuck_app::project::ParameterValue::Text(String::new())
                } else {
                    openchuck_app::project::ParameterValue::Number(
                        text.trim().parse::<f64>().with_context(|| {
                            format!("--stick-out: \"{text}\" is not a number or none")
                        })?,
                    )
                };
                edited.tool = openchuck_app::tool_edit::set_tool_field(
                    &edited.tool,
                    openchuck_app::tool_edit::fields::STICK_OUT,
                    &value,
                )?;
            }
            if edited != snapshot {
                app.execute(Command::Replace(Item::Tool(edited)))?;
                if update {
                    println!(
                        "{}: updated tool \"{}\" from the library",
                        project.display(),
                        snapshot.name
                    );
                }
            }
            app.save()?;
            let report = check_tools(app.project(), library.as_ref())
                .into_iter()
                .find(|r| r.tool == id)
                .context("the tool is missing after the edit")?;
            print_tool(&app, &report);
        }
        Action::Library { library, action } => run_library(&library, action, threads, create)?,
        Action::Units {
            project,
            model,
            unit,
        } => {
            let units = match unit.as_str() {
                "default" => None,
                other => Some(parse_unit(other)?),
            };
            let mut app = open_project(&project, threads, create, job_memory)?;
            let id = app.find_model(&model)?.id;
            app.execute(Command::SetModelUnits { model: id, units })?;
            app.save()?;
            print_inspection(&app.inspect_model(id)?);
        }
        Action::Transform {
            project,
            model,
            steps,
            clear,
        } => {
            let mut app = open_project(&project, threads, create, job_memory)?;
            let reference = app.find_model(&model)?;
            let id = reference.id;
            let mut transform = if clear {
                Vec::new()
            } else {
                reference.transform.clone()
            };
            for step in &steps {
                transform.extend(parse_step(step)?);
            }
            app.execute(Command::SetModelTransform {
                model: id,
                transform,
            })?;
            app.save()?;
            print_inspection(&app.inspect_model(id)?);
        }
    }
    Ok(())
}

/// Opens the tool library folder `path`, if given, and warns about files it
/// skipped.
fn open_library(path: Option<&Path>) -> Result<Option<ToolLibrary>> {
    let Some(path) = path else {
        return Ok(None);
    };
    let library = ToolLibrary::open(path)?;
    for problem in library.problems() {
        eprintln!("warning: {problem}");
    }
    Ok(Some(library))
}

/// A library tool by ID or name, or `T<number>` in the tool set of the
/// project's machine.
fn find_library_tool<'a>(
    library: &'a ToolLibrary,
    project: &openchuck_app::project::Project,
    text: &str,
) -> Result<&'a LibraryTool> {
    let number = text
        .trim()
        .strip_prefix(['T', 't'])
        .and_then(|n| n.parse::<u32>().ok());
    if let Some(n) = number {
        let machine = project
            .machine()
            .map(|m| m.name.as_str())
            .unwrap_or_default();
        let set = library.tool_set(machine).with_context(|| {
            format!("T{n} needs a tool set for the project's machine; name the tool instead")
        })?;
        let id = set
            .tool_for(n)
            .with_context(|| format!("the {} tool set has no T{n}", set.machine))?;
        return library
            .get(id)
            .with_context(|| format!("the {} tool set's T{n} is not in the library", set.machine));
    }
    library.find(text).map_err(anyhow::Error::msg)
}

/// Runs a `library` subcommand on the tool library folder at `path` (TL-01,
/// TL-11).
/// A setup-frame point as the command line writes it: X from the work zero
/// (decision record 0699), then Y and Z, which are the same in every frame.
fn place(frame: openchuck_app::position::WorkFrame, x: f64, y: f64, z: f64) -> String {
    format!("{}, Y {y:.3}, Z {z:.3}", frame.x(x))
}

/// How many of an operation's rapid cuts fail a simulation run: those that
/// go deeper into the stock than one cell (decision record 0661, option C).
fn rapid_failures(cuts: &[openchuck_app::sim::RapidCut]) -> usize {
    cuts.iter().filter(|c| c.deeper_than_cell()).count()
}

/// Prints a simulation report and returns how many problems it shows:
/// overcut places and rapid moves that go deeper than a cell into the stock.
fn print_simulation(
    report: &SimulationReport,
    leaves: &std::collections::BTreeMap<SetupId, f64>,
    cell: f64,
) -> usize {
    let mut failures = 0;
    if report.setups.is_empty() {
        println!("  no operations to simulate");
    }
    for setup in &report.setups {
        println!(
            "  setup '{}': {} x {} columns, {:.1} MB; material {:.1} -> {:.1} mm3",
            setup.setup,
            setup.columns.0,
            setup.columns.1,
            setup.memory_bytes as f64 / 1e6,
            setup.initial_volume,
            setup.final_volume
        );
        for op in &setup.operations {
            println!(
                "    operation '{}': {}, {}, removed {:.1} mm3",
                op.operation,
                openchuck_app::path::counted(op.moves, "move", "moves"),
                openchuck_app::path::counted(op.poses, "pose", "poses"),
                op.removed_volume
            );
            // The load on the tool as the simulation measured it (SIM-16).
            if let Some(load) = &op.load {
                let rate = |r: Option<f64>| r.map_or_else(|| "-".to_owned(), |r| format!("{r:.0}"));
                println!(
                    "      tool load: heaviest cut section {} mm2 (limit {:.2}, {} past it); \
                     removal rate {} mm3/min on average over the cutting time, {} at most",
                    load.heaviest
                        .map_or_else(|| "-".to_owned(), |h| format!("{:.2}", h.section)),
                    load.limit,
                    openchuck_app::path::counted(load.over, "stretch", "stretches"),
                    rate(load.average_rate()),
                    rate(load.fastest.and_then(|f| f.rate)),
                );
            }
            // Deeper into the stock than one cell, a rapid fails the run; no
            // deeper, it is within what the simulation resolves and is
            // listed only (decision record 0661, option C).
            failures += rapid_failures(&op.rapid_cuts);
            for cut in &op.rapid_cuts {
                let within = if cut.deeper_than_cell() {
                    String::new()
                } else {
                    format!(", within the {:.3} mm cell", cut.cell)
                };
                println!(
                    "      rapid move {} goes {:.3} mm into the stock{within} and removes {:.4} \
                     mm3, ending at {}",
                    cut.segment,
                    cut.depth,
                    cut.volume,
                    place(setup.work_frame, cut.end.x, cut.end.y, cut.end.z)
                );
            }
        }
        let Some(d) = &setup.deviation else {
            continue;
        };
        // X from the setup's work zero, as the Results give it (decision
        // 0699); Y and Z are the same in every frame.
        let frame = setup.work_frame;
        let at = |p: &openchuck_app::sim::DeviationPoint| {
            format!(
                "{}{}",
                place(frame, p.point.x, p.point.y, p.point.z),
                if p.at_least { ", at least" } else { "" }
            )
        };
        println!(
            "    against the part: {} surface samples, {} counted",
            d.points.len(),
            d.points.iter().filter(|p| p.counts()).count()
        );
        match &d.worst_remaining {
            Some(p) => println!("      most material left: {:.4} mm at {}", p.value, at(p)),
            None => println!("      no material left on the part"),
        }
        match &d.worst_overcut {
            Some(p) => println!("      deepest overcut: {:.4} mm at {}", -p.value, at(p)),
            None => println!("      no overcut found at the simulation's resolution"),
        }
        if let Some(&leave) = leaves.get(&setup.id) {
            // A roughing operation ends the setup: how near its stock to
            // leave the part is (slice 14 item 7).
            let l = d.leftover(leave, 2.0 * cell);
            println!("{}", leftover_line(&l));
            if let Some(p) = &l.worst_above {
                println!("      most beyond it: {:.4} mm at {}", p.value, at(p));
            }
        }
        if d.overcut_count > 0 {
            failures += d.overcut_places.len();
            println!(
                "      OVERCUT beyond {} mm (one cell) at {}; places:",
                d.overcut_limit,
                openchuck_app::path::counted(d.overcut_count, "sample", "samples")
            );
            for p in &d.overcut_places {
                println!("        {:.4} mm at {}", -p.value, at(p));
            }
        }
    }
    failures
}

/// The stock to leave of each setup whose last enabled operation is rotary
/// roughing, by setup name.
fn roughing_leaves(
    project: &openchuck_app::project::Project,
) -> std::collections::BTreeMap<SetupId, f64> {
    let mut last: std::collections::BTreeMap<SetupId, Option<f64>> =
        std::collections::BTreeMap::new();
    for op in project.operations().iter().filter(|o| o.enabled) {
        if project.setup(op.setup).is_none() {
            continue;
        }
        let leave = (op.strategy == openchuck_app::path::roughing::NAME).then(|| {
            match op
                .parameters
                .get(openchuck_app::path::params::names::STOCK_TO_LEAVE)
            {
                Some(openchuck_app::project::ParameterValue::Number(n)) => *n,
                Some(openchuck_app::project::ParameterValue::Integer(n)) => *n as f64,
                _ => 0.0,
            }
        });
        last.insert(op.setup, leave);
    }
    last.into_iter()
        .filter_map(|(k, v)| v.map(|v| (k, v)))
        .collect()
}

/// The line `simulate` prints for a roughing leftover (slice 14 item 7).
fn leftover_line(l: &openchuck_app::sim::Leftover) -> String {
    format!(
        "    roughing leftover against {} mm to leave (within {:.2} mm): {:.1} % at it, {} above, \
         {} below; least {:.3}, mean {:.3}, most {:.3} mm",
        l.leave,
        l.tolerance,
        100.0 * l.at_leave(),
        l.above,
        l.below,
        l.least,
        l.mean,
        l.most
    )
}

fn run_library(path: &Path, action: LibraryAction, threads: Threads, create: bool) -> Result<()> {
    let mut library = open_library(Some(path))?.context("no library")?;
    match action {
        LibraryAction::List => {
            if library.tools().next().is_none() {
                println!("{}: no tools", path.display());
            }
            for t in library.tools() {
                let file = library
                    .path_of(t.id)
                    .and_then(Path::file_name)
                    .map(|f| f.to_string_lossy().into_owned())
                    .unwrap_or_default();
                println!("{} ({}, {file})", t.name, t.id);
                println!("    {}", describe(&t.tool));
                for material in t.cutting_data.keys() {
                    println!("    cutting data: {material}");
                }
            }
            for set in library.tool_sets() {
                println!();
                print_tool_set(&library, set);
            }
        }
        LibraryAction::Import { from } => {
            let report = library.import(&from)?;
            println!(
                "{}: {} added, {} replaced, {} unchanged",
                path.display(),
                report.added.len(),
                report.replaced.len(),
                report.unchanged.len()
            );
        }
        LibraryAction::Export { to, tools } => {
            let ids = tools
                .iter()
                .map(|text| library.find(text).map(|t| t.id))
                .collect::<std::result::Result<Vec<_>, String>>()
                .map_err(anyhow::Error::msg)?;
            let written = library.export(&ids, &to)?;
            println!(
                "{}: {} written",
                to.display(),
                openchuck_app::path::counted(written.len(), "tool", "tools")
            );
        }
        LibraryAction::Profile { tool, file } => {
            let profile = load_tool_profile(&file)?;
            let mut entry = library.find(&tool).map_err(anyhow::Error::msg)?.clone();
            entry.tool = with_custom_profile(&entry.tool, profile);
            let written = library.save_tool(entry.clone())?;
            println!(
                "{}: \"{}\" now has the profile from {}",
                written.display(),
                entry.name,
                file.display()
            );
            println!("    {}", describe(&entry.tool));
        }
        LibraryAction::Store { project, tool } => {
            let app = open_or_create(&project, threads, create)?;
            let snapshot = find_tool(app.project(), &tool)
                .with_context(|| format!("the project has no single tool named \"{tool}\""))?;
            let written = library.save_tool(LibraryTool::from_snapshot(snapshot))?;
            println!("{}: stored \"{}\"", written.display(), snapshot.name);
        }
        LibraryAction::ToolSet {
            machine,
            set: assignments,
            unset,
        } => {
            let mut set = library.tool_set(&machine).cloned().unwrap_or(ToolSet {
                machine: machine.trim().to_owned(),
                entries: Vec::new(),
            });
            for n in unset {
                if !set.unassign(n) {
                    anyhow::bail!("the {} tool set has no T{n}", set.machine);
                }
            }
            for text in &assignments {
                let (number, tool) = text
                    .split_once('=')
                    .with_context(|| format!("'{text}': give --set NUMBER=TOOL"))?;
                let number: u32 = number
                    .trim()
                    .trim_start_matches(['T', 't'])
                    .parse()
                    .with_context(|| format!("'{number}' is not a tool number"))?;
                let id = library.find(tool).map_err(anyhow::Error::msg)?.id;
                set.assign(id, ControllerMapping::numbered(number));
            }
            let existing = library.tool_set(&machine);
            // Showing a set that does not exist yet writes nothing.
            if existing != Some(&set) && (existing.is_some() || !set.entries.is_empty()) {
                library.save_tool_set(set.clone())?;
            }
            print_tool_set(&library, &set);
        }
    }
    Ok(())
}

/// Prints a machine's tool set (TL-11).
fn print_tool_set(library: &ToolLibrary, set: &ToolSet) {
    println!("tool set:   {}", set.machine);
    if set.entries.is_empty() {
        println!("            empty");
    }
    for e in &set.entries {
        let name = library
            .get(e.tool)
            .map_or_else(|| format!("missing tool {}", e.tool), |t| t.name.clone());
        println!("  {:<8} {name}", describe_controller(&e.controller));
    }
}

/// Prints a project tool, its controller values, cutting data and checks
/// (TL-04 to TL-07).
fn print_tool(app: &Application, report: &ToolReport) {
    let Some(t) = app.project().tools().iter().find(|t| t.id == report.tool) else {
        return;
    };
    println!("tool:       {} ({})", t.name, t.id);
    println!("shape:      {}", describe(&t.tool));
    println!("controller: {}", describe_controller(&t.controller));
    if t.cutting_data.is_empty() {
        println!("cutting:    none");
    }
    for (material, d) in &t.cutting_data {
        println!(
            "cutting:    {material}: {} rpm, {} mm per tooth ({} mm/min), plunge {} mm/min, stepover {} mm, stepdown {} mm",
            d.spindle_speed.0,
            d.feed_per_tooth.0,
            d.cutting_feed(&t.tool).0,
            d.plunge_feed.0,
            d.stepover.0,
            d.stepdown.0
        );
    }
    match &report.library {
        None => {}
        Some(SnapshotStatus::Same) => println!("library:    same as the library"),
        Some(SnapshotStatus::NotInLibrary) => println!("library:    not in the library"),
        Some(SnapshotStatus::Differs(fields)) => println!(
            "library:    differs in {}; the project keeps its own copy (update with `tool --update`)",
            fields.join(", ")
        ),
    }
    for warning in &report.warnings {
        println!("warning:    {warning}");
    }
}

/// A machine profile by built-in key or name, by file stem in `library`, or
/// from a profile file.
fn find_profile(text: &str, library: Option<&Path>) -> Result<ProfileEntry> {
    if let Some(entry) = builtin_entry(text) {
        return Ok(entry?);
    }
    if let Some(dir) = library {
        let path = dir.join(format!("{text}.toml"));
        if path.is_file() {
            return Ok(load_profile_entry(&path)?);
        }
    }
    let path = Path::new(text);
    if path.is_file() {
        return Ok(load_profile_entry(path)?);
    }
    anyhow::bail!(
        "'{text}' is not a built-in machine ({}), a profile in the library or a profile file",
        builtin_keys().join(", ")
    )
}

/// Reads the `--stock` option.
fn parse_stock(text: &str, frame: openchuck_app::position::WorkFrame) -> Result<Option<Stock>> {
    if text == "none" {
        return Ok(None);
    }
    let (kind, values) = text.split_once('=').unwrap_or((text, ""));
    let numbers = values
        .split(',')
        .map(|v| {
            v.trim()
                .parse::<f64>()
                .with_context(|| format!("'{v}' in '{text}' is not a number"))
        })
        .collect::<Result<Vec<f64>>>()?;
    let stock = match (kind, numbers.as_slice()) {
        ("cylinder", [d, l, x]) => Stock::Cylinder {
            diameter: Millimetres(*d),
            length: Millimetres(*l),
            x_start: Millimetres(frame.to_setup(*x)),
        },
        ("box", [x0, y0, z0, x1, y1, z1]) => Stock::Box {
            bounds: Aabb {
                min: Point3::new(frame.to_setup(*x0), *y0, *z0),
                max: Point3::new(frame.to_setup(*x1), *y1, *z1),
            },
        },
        ("bbox", [offset]) => Stock::OffsetBoundingBox {
            offset: Millimetres(*offset),
        },
        _ => anyhow::bail!(
            "'{text}' is not a stock: use cylinder=DIAMETER,LENGTH,X_START, box=X0,Y0,Z0,X1,Y1,Z1, \
             bbox=OFFSET or none"
        ),
    };
    Ok(Some(stock))
}

/// Reads `--held-start` and `--held-end`: `LENGTH`, `LENGTH,DIAMETER` or
/// `none`.
fn parse_held(text: &str) -> Result<Option<HeldRegion>> {
    if text == "none" {
        return Ok(None);
    }
    let numbers = parse_numbers(text, text)?;
    match numbers.as_slice() {
        [length] => Ok(Some(HeldRegion {
            length: Millimetres(*length),
            diameter: None,
        })),
        [length, diameter] => Ok(Some(HeldRegion {
            length: Millimetres(*length),
            diameter: Some(Millimetres(*diameter)),
        })),
        _ => anyhow::bail!("'{text}' is not a held region: use LENGTH, LENGTH,DIAMETER or none"),
    }
}

/// Comma-separated numbers; `whole` is the text to name in an error.
fn parse_numbers(values: &str, whole: &str) -> Result<Vec<f64>> {
    values
        .split(',')
        .map(|v| {
            v.trim()
                .parse::<f64>()
                .with_context(|| format!("'{v}' in '{whole}' is not a number"))
        })
        .collect()
}

/// Reads a `--tab`: `cylinder=X_START,LENGTH,DIAMETER` or
/// `frustum=X_START,LENGTH,START_DIAMETER,END_DIAMETER`, with an optional
/// `@COUNT,START_ANGLE,RADIAL_OFFSET` for tabs around the axis.
fn parse_tab(text: &str, frame: openchuck_app::position::WorkFrame) -> Result<Tab> {
    let usage = || {
        format!(
            "'{text}' is not a tab: use cylinder=X_START,LENGTH,DIAMETER or \
             frustum=X_START,LENGTH,START_DIAMETER,END_DIAMETER, optionally followed by \
             @COUNT,START_ANGLE,RADIAL_OFFSET"
        )
    };
    let (shape_text, around) = match text.split_once('@') {
        Some((shape, around)) => (shape, Some(around)),
        None => (text, None),
    };
    let (kind, values) = shape_text.split_once('=').with_context(usage)?;
    let numbers = parse_numbers(values, text)?;
    let (x_start, length, shape) = match (kind.trim(), numbers.as_slice()) {
        ("cylinder", [x, l, d]) => (
            *x,
            *l,
            TabShape::Cylinder {
                diameter: Millimetres(*d),
            },
        ),
        ("frustum", [x, l, a, b]) => (
            *x,
            *l,
            TabShape::Frustum {
                start_diameter: Millimetres(*a),
                end_diameter: Millimetres(*b),
            },
        ),
        _ => anyhow::bail!(usage()),
    };
    let layout = match around {
        None => TabLayout::OnAxis,
        Some(around) => match parse_numbers(around, text)?.as_slice() {
            [count, angle, offset] if *count >= 1.0 && count.fract() == 0.0 => {
                TabLayout::AroundAxis {
                    count: *count as u32,
                    start_angle: Degrees(*angle),
                    radial_offset: Millimetres(*offset),
                }
            }
            _ => anyhow::bail!(usage()),
        },
    };
    Ok(Tab {
        auto: None,
        x_start: Millimetres(frame.to_setup(x_start)),
        length: Millimetres(length),
        shape,
        layout,
    })
}

/// Reads a length in mm, or `none` (the word that leaves it unset) for
/// `None`; `zero` allows 0 (decision 0495).
fn parse_optional_mm(
    text: &str,
    none: &str,
    option: &str,
    zero: bool,
) -> Result<Option<Millimetres>> {
    if text == none {
        return Ok(None);
    }
    let v = text
        .trim()
        .parse::<f64>()
        .with_context(|| format!("'{text}': give {option} a length in mm, or `{none}`"))?;
    if !v.is_finite() || v < 0.0 || (!zero && v == 0.0) {
        anyhow::bail!(
            "'{text}': {option} must be {} mm, or `{none}`",
            if zero { "0 or more" } else { "more than 0" }
        );
    }
    Ok(Some(Millimetres(v)))
}

/// Reads the `--clearance` option.
fn parse_clearance(text: &str) -> Result<Option<Clearance>> {
    if text == "machine" {
        return Ok(None);
    }
    let parts: Vec<&str> = text.split(',').collect();
    let [radius, safe_z] = parts.as_slice() else {
        anyhow::bail!("'{text}': give --clearance RADIUS,SAFE_Z in mm, or `machine`");
    };
    let number = |v: &str| {
        v.trim()
            .parse::<f64>()
            .with_context(|| format!("'{v}' in '{text}' is not a number"))
    };
    Ok(Some(Clearance {
        radius: Millimetres(number(radius)?),
        safe_z: Millimetres(number(safe_z)?),
    }))
}

/// Prints a machine profile with where each value came from (SET-01).
fn print_machine(profile: &MachineProfile) {
    let p = profile;
    println!("machine:    {}", p.name);
    println!(
        "rotary:     about machine {}; {}",
        p.rotary_axis.name(),
        a_direction(p)
    );
    let o = p.rotary_origin;
    println!(
        "reference:  rotary reference point at machine X {} Y {} Z {}",
        o.x, o.y, o.z
    );
    match p.a_range {
        ARange::Continuous => println!("A range:    continuous"),
        ARange::Limited { min, max } => println!("A range:    {} to {} deg", min.0, max.0),
    }
    let (lo, hi) = (p.travel.min, p.travel.max);
    println!(
        "travel:     {} to {}, Y {} to {}, Z {} to {} mm",
        openchuck_app::position::machine_x(lo.x),
        openchuck_app::position::machine_x(hi.x).trim_start_matches("machine X "),
        lo.y,
        hi.y,
        lo.z,
        hi.z
    );
    let f = p.max_feeds;
    println!(
        "feeds:      X and Y {} mm/min, Z {} mm/min, A {} deg/min; rapid X and Y {}, Z {} mm/min, A {} deg/min",
        f.linear.0, f.z.0, f.rotary.0, f.rapid_linear.0, f.rapid_z.0, f.rapid_rotary.0
    );
    println!(
        "clearance:  safe cylinder radius {} mm, safe Z {} mm above the axis (default)",
        p.clearance.radius.0, p.clearance.safe_z.0
    );
    match (p.min_spindle_rpm, p.max_spindle_rpm) {
        (Some(min), Some(max)) => println!("spindle:    {} to {} rpm", min.0, max.0),
        (None, Some(max)) => println!("spindle:    up to {} rpm", max.0),
        (Some(min), None) => println!("spindle:    from {} rpm", min.0),
        (None, None) => {}
    }
    // The recommended minimum is shown whenever given, measured tool
    // lengths or not (decision record 0317).
    let minimum = p
        .recommended_min_safe_z
        .map(|m| format!("recommended minimum safe Z {} mm", m.0));
    if p.automatic_tool_length {
        let distance = p
            .spindle_to_axis
            .map_or_else(|| "not known".to_owned(), |d| format!("{} mm", d.0));
        let minimum = minimum.map_or_else(String::new, |m| format!("; {m}"));
        println!(
            "spindle height: tool lengths measured automatically; spindle to axis {distance}{minimum}"
        );
    } else if let Some(minimum) = minimum {
        println!("spindle height: {minimum}");
    }
    println!(
        "short blocks: {} ms averaged over {} {}; {}",
        p.min_block_ms,
        p.block_window,
        if p.block_window == 1 {
            "block"
        } else {
            "blocks"
        },
        p.short_block_mode.label()
    );
    for field in p.fields() {
        match p.provenance.get(&field) {
            Some(source) => {
                let state = match source.state {
                    Confirmation::Confirmed => "confirmed",
                    Confirmation::Unconfirmed => "UNCONFIRMED",
                };
                println!("  {field:<14} {state}: {}", source.source);
            }
            None => println!("  {field:<14} UNCONFIRMED: no source recorded"),
        }
    }
}

/// Prints the held regions and tabs of a setup (SET-09, OP-21). Without a
/// holding diameter a held region is the stock's own diameter on round stock,
/// else its outline (decision 0160).
fn print_workholding(
    w: &Workholding,
    stock: Option<&Stock>,
    frame: openchuck_app::position::WorkFrame,
) {
    let own = if matches!(stock, None | Some(Stock::Cylinder { .. })) {
        "the stock's diameter"
    } else {
        "the stock's outline"
    };
    if w.is_empty() {
        println!("holding:    none");
        return;
    }
    for (name, region) in [("start", &w.start), ("end", &w.end)] {
        let Some(r) = region else { continue };
        let across = r
            .diameter
            .map_or(own.to_owned(), |d| format!("diameter {} mm", d.0));
        println!(
            "holding:    held at the {name} of the stock for {} mm, {across}; never machined",
            r.length.0
        );
    }
    for (i, t) in w.tabs.iter().enumerate() {
        let shape = match t.shape {
            TabShape::Cylinder { diameter } => format!("cylinder, diameter {} mm", diameter.0),
            TabShape::Frustum {
                start_diameter,
                end_diameter,
            } => format!(
                "frustum, diameter {} mm at {} to {} mm at {}",
                start_diameter.0,
                frame.x(t.x_start.0),
                end_diameter.0,
                frame.x(t.x_start.0 + t.length.0)
            ),
            _ => "unknown shape".to_owned(),
        };
        let layout = match t.layout {
            TabLayout::OnAxis => "on the axis".to_owned(),
            TabLayout::AroundAxis {
                count,
                start_angle,
                radial_offset,
            } => format!(
                "{count} around the axis at {} mm from it, first at {} degrees",
                radial_offset.0, start_angle.0
            ),
            _ => "unknown layout".to_owned(),
        };
        println!(
            "tab {}:      {shape}, {} mm, {layout}",
            i + 1,
            frame.x_span(t.x_start.0, t.x_start.0 + t.length.0)
        );
    }
}

/// Prints a setup and its checks (SET-03, SET-05, SET-06).
fn print_setup(app: &Application, report: &SetupReport) {
    println!("setup:      {} ({})", report.name, report.setup);
    let Some(setup) = app.project().setup(report.setup) else {
        return;
    };
    let part = setup
        .part
        .and_then(|id| app.project().models().iter().find(|m| m.id == id))
        .map_or("none".to_owned(), |m| m.path.as_str().to_owned());
    println!("part:       {part}");
    let stock = match &setup.stock {
        None => "none".to_owned(),
        Some(Stock::Cylinder {
            diameter,
            length,
            x_start,
        }) => format!(
            "cylinder, diameter {} mm, length {} mm, from {}",
            diameter.0,
            length.0,
            openchuck_app::position::WorkFrame::of_setup(&setup.frame).x(x_start.0)
        ),
        Some(Stock::Box { bounds: b }) => format!(
            "box, {} mm, Y {} to {}, Z {} to {} mm",
            openchuck_app::position::WorkFrame::of_setup(&setup.frame).x_span(b.min.x, b.max.x),
            b.min.y,
            b.max.y,
            b.min.z,
            b.max.z
        ),
        Some(Stock::OffsetBoundingBox { offset }) => {
            format!("the part's bounding box plus {} mm", offset.0)
        }
        Some(_) => "imported (not available yet)".to_owned(),
    };
    println!("stock:      {stock}");
    print_workholding(
        &setup.workholding,
        setup.stock.as_ref(),
        openchuck_app::position::WorkFrame::of_setup(&setup.frame),
    );
    println!(
        "material:   {}",
        setup.material.as_deref().unwrap_or("not set")
    );
    println!(
        "position:   part moved {} mm along the rotary axis from where its placement puts it",
        setup.frame.part_offset.0
    );
    let w = setup.frame.work_offset;
    println!(
        "work zero:  {} on the rotary axis at model X {} (Y0 Z0 is the axis)",
        w.register, w.x.0
    );
    if let Some(p) = report.expected_work_offset {
        println!(
            "            set {} to machine X {:.3} Y {:.3} Z {:.3} at A 0",
            w.register, p.x, p.y, p.z
        );
    }
    match (setup.clearance, app.project().machine()) {
        (Some(c), _) => println!(
            "clearance:  safe cylinder radius {} mm, safe Z {} mm above the axis",
            c.radius.0, c.safe_z.0
        ),
        (None, Some(m)) => println!(
            "clearance:  Machine setting: safe cylinder radius {} mm, safe Z {} mm above the axis",
            m.clearance.radius.0, m.clearance.safe_z.0
        ),
        (None, None) => println!("clearance:  Machine setting (no machine chosen)"),
    }
    if let Some(m) = app.project().machine() {
        // The clearance the toolpaths, links and program use (decision 0495).
        let e = openchuck_app::setup::effective_clearance(
            m,
            setup,
            report.part.as_ref().map(|p| &p.bounds),
        );
        if let Some((minimum, source)) = e.minimum {
            println!(
                "minimum:    clearance radius {} mm ({})",
                minimum.0,
                source.name()
            );
        }
        if e.from_stock {
            println!(
                "in use:     safe cylinder radius {:.3} mm, safe Z {:.3} mm (Clearance from stock, margin {} mm)",
                e.clearance.radius.0,
                e.clearance.safe_z.0,
                setup.clearance_rules.from_stock.map_or(0.0, |m| m.0)
            );
        }
    }
    if let Some(e) = report.part {
        println!(
            "part size:  radius {:.3} mm about the rotary axis, {}",
            e.radius.0,
            report.work_frame.x_span(e.bounds.min.x, e.bounds.max.x)
        );
    }
    if report.warnings.is_empty() && report.notes.is_empty() && report.unheld_tabs.is_empty() {
        println!("checks:     no problems found");
    }
    // Each check and note in the one form, with its topic (decision
    // record 0644).
    for line in report.warning_lines() {
        println!("  - {line}");
    }
    for note in &report.notes {
        println!("note:       {note}");
    }
}

/// Asks on the terminal which unit a model is in. Enter converts from a
/// unit the file names, and keeps millimetres for a size question; a unit
/// may also be typed; anything else asks again.
fn ask_unit(question: &UnitQuestion) -> LengthUnit {
    let named = match question.concern {
        UnitConcern::FileNames(unit) => Some(unit),
        _ => None,
    };
    loop {
        match named {
            Some(unit) => eprint!("{}\nConvert from {unit} to mm? [Y/n] ", question.message()),
            None => {
                let choices: Vec<&str> = question
                    .suggestions
                    .iter()
                    .map(|u| u.short_name())
                    .collect();
                eprint!(
                    "{}\nUnit [{}/mm, Enter keeps mm]: ",
                    question.message(),
                    choices.join("/")
                );
            }
        }
        let mut answer = String::new();
        if std::io::stdin().read_line(&mut answer).is_err() {
            return LengthUnit::Millimetre;
        }
        if let Some(unit) = read_answer(named, &answer) {
            return unit;
        }
    }
}

/// Reads an answer to [`ask_unit`]; `None` asks again.
fn read_answer(named: Option<LengthUnit>, answer: &str) -> Option<LengthUnit> {
    let answer = answer.trim().to_ascii_lowercase();
    match (named, answer.as_str()) {
        (Some(unit), "" | "y" | "yes") => Some(unit),
        (Some(_), "n" | "no") | (None, "") => Some(LengthUnit::Millimetre),
        // A unit typed in full answers either question.
        (_, text) => LengthUnit::parse(text),
    }
}

fn parse_unit(text: &str) -> Result<LengthUnit> {
    Ok(text.parse::<LengthUnit>()?)
}

/// Reads one placement step as the `transform` command takes it.
fn parse_step(text: &str) -> Result<Vec<TransformStep>> {
    let (name, value) = text.split_once('=').unwrap_or((text, ""));
    let number = |v: &str| -> Result<f64> {
        v.trim()
            .parse::<f64>()
            .with_context(|| format!("'{v}' in '{text}' is not a number"))
    };
    let axis = |v: &str| {
        Axis::parse(v).with_context(|| format!("'{v}' in '{text}' is not an axis (x, y or z)"))
    };
    let step = match name {
        "translate" => {
            let parts: Vec<&str> = value.split(',').collect();
            let [x, y, z] = parts.as_slice() else {
                anyhow::bail!("'{text}': give translate=X,Y,Z in millimetres");
            };
            TransformStep::Translate {
                x: number(x)?,
                y: number(y)?,
                z: number(z)?,
            }
        }
        "rotate" => {
            let (a, angle) = value.split_once(':').with_context(|| {
                format!("'{text}': give rotate=AXIS:DEGREES, such as rotate=z:90")
            })?;
            TransformStep::Rotate {
                axis: axis(a)?,
                angle: Degrees(number(angle)?),
            }
        }
        "scale" => TransformStep::Scale {
            factor: number(value)?,
        },
        "mirror" => TransformStep::Mirror { axis: axis(value)? },
        "centre" | "center" => TransformStep::CentreOnRotaryAxis,
        "orient" => {
            let along = AxisDirection::parse(value)
                .with_context(|| format!("'{text}': give orient=DIRECTION, such as orient=+z"))?;
            return Ok(orient_to_rotary_axis(along));
        }
        _ => anyhow::bail!(
            "'{text}' is not a step: use translate=X,Y,Z, rotate=AXIS:DEGREES, scale=FACTOR, \
             mirror=AXIS, centre or orient=DIRECTION"
        ),
    };
    Ok(vec![step])
}

/// Prints the most a list shows before it is cut short.
const LIST_LIMIT: usize = 10;

fn list<T: std::fmt::Debug>(items: &[T]) -> String {
    let shown: Vec<String> = items
        .iter()
        .take(LIST_LIMIT)
        .map(|i| format!("{i:?}"))
        .collect();
    let more = items.len().saturating_sub(LIST_LIMIT);
    if more > 0 {
        format!("{} and {more} more", shown.join(", "))
    } else {
        shown.join(", ")
    }
}

/// Prints a model's summary and check report (slice 2 item 6).
fn print_inspection(inspection: &ModelInspection) {
    let summary = &inspection.summary;
    let report = &inspection.report;
    println!(
        "model:     {} ({})",
        inspection.path.display(),
        inspection.format.name()
    );
    println!("units:     {}", inspection.units.describe());
    if let Some(question) = &inspection.unit_question {
        println!("unit?      {}", question.message());
    }
    if inspection.transform.is_empty() {
        println!("placement: none");
    } else {
        let steps: Vec<String> = inspection
            .transform
            .iter()
            .map(ToString::to_string)
            .collect();
        println!("placement: {}", steps.join("; "));
    }
    println!(
        "size:      {} triangles, {} vertices, {} edges, {} piece(s)",
        summary.triangles, summary.vertices, report.edges, report.shells
    );
    if let Some(b) = summary.bounds {
        println!(
            "bounds:    {} to {}, Y {} to {}, Z {} to {} mm (model frame; X is the rotary axis)",
            openchuck_app::position::model_x(b.min.x),
            openchuck_app::position::model_x(b.max.x).trim_start_matches("model X "),
            b.min.y,
            b.max.y,
            b.min.z,
            b.max.z
        );
    }
    match report.volume {
        Some(volume) => println!(
            "area:      {:.3} mm2; closed, volume {volume:.3} mm3",
            summary.area
        ),
        None => println!(
            "area:      {:.3} mm2; not closed, so no volume",
            summary.area
        ),
    }
    let problems = report.problems();
    if problems.is_empty() {
        println!("checks:    no problems found");
    } else {
        println!("checks:    {} problem(s)", problems.len());
        for problem in &problems {
            println!("  - {problem}");
        }
        if !report.holes.is_empty() {
            let edges: Vec<[u32; 2]> = report.holes.iter().flat_map(|h| h.edges.clone()).collect();
            println!("  open edges: {}", list(&edges));
        }
        if !report.non_manifold_edges.is_empty() {
            println!("  non-manifold edges: {}", list(&report.non_manifold_edges));
        }
        if !report.flipped_triangles.is_empty() {
            println!("  flipped triangles: {}", list(&report.flipped_triangles));
        }
        if !report.normal_mismatches.is_empty() {
            println!(
                "  stated normals reversed: {}",
                list(&report.normal_mismatches)
            );
        }
        if !report.degenerate_triangles.is_empty() {
            println!(
                "  degenerate triangles: {}",
                list(&report.degenerate_triangles)
            );
        }
    }
    for note in &inspection.notes {
        println!("note:      {note}");
    }
}

fn print_tool_numbers(app: &Application) {
    let plan = tool_number_plan(app.project());
    if plan.is_empty() {
        println!("no operation uses a tool, so the program has no tool numbers");
    }
    for row in plan {
        println!("T{:<3} {}", row.number, row.name);
    }
}

/// GC-14: show the numbers the program will use and settle them before the
/// G-code is written. A terminal is asked; otherwise an option is required.
fn confirm_tool_numbers(app: &mut Application, choice: Option<NumberChoice>) -> Result<()> {
    eprintln!("The program will use these tool numbers, in order of first use:");
    for row in tool_number_plan(app.project()) {
        eprintln!("  T{:<3} {}", row.number, row.name);
    }
    let choice = match choice {
        Some(choice) => choice,
        None if std::io::stdin().is_terminal() => {
            eprint!("Keep these numbers (k), or renumber in order of use (a)? [k/a] ");
            let mut answer = String::new();
            std::io::stdin().read_line(&mut answer)?;
            if answer.trim().eq_ignore_ascii_case("a") {
                NumberChoice::Auto
            } else {
                NumberChoice::Keep
            }
        }
        None => anyhow::bail!(
            "confirm the tool numbers shown above with --tool-numbers keep, or renumber them with --tool-numbers auto"
        ),
    };
    let numbering = match choice {
        NumberChoice::Keep => ToolNumbering::Keep,
        NumberChoice::Auto => ToolNumbering::InOrderOfUse { first: 1 },
    };
    // `Keep` still checks for duplicates, so a clash is refused here.
    let max = app.project().machine().map(|m| m.max_tool_number);
    if let Some(command) = tool_numbering_command(app.project(), &numbering, max)? {
        app.execute(command)?;
        app.save()?;
        eprintln!("Tool numbers changed and saved in the project:");
        for row in tool_number_plan(app.project()) {
            eprintln!("  T{:<3} {}", row.number, row.name);
        }
    }
    Ok(())
}

/// `text` with its first letter in capitals, for the start of a sentence.
fn capitalised(text: &str) -> String {
    let mut chars = text.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(chars).collect()
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn req_ui_12_req_sim_05_a_place_gives_x_from_the_work_zero() {
        // Issue #1305 (a): the baluster example's work zero is 17.990234375;
        // a setup-frame X of 57.990 is work X 40.000, never "57.990". The
        // same writer gives the places of the deviation lines and the end of
        // a rapid move.
        let frame = openchuck_app::position::WorkFrame::new(17.990234375);
        assert_eq!(
            super::place(frame, 57.990234375, -4.7084, 4.1636),
            "X 40.000, Y -4.708, Z 4.164"
        );
        assert_eq!(
            super::place(openchuck_app::position::WorkFrame::new(0.0), 5.0, 1.0, 2.0),
            "X 5.000, Y 1.000, Z 2.000"
        );
    }

    use super::*;

    #[test]
    fn req_sim_03_req_sim_07_only_a_rapid_deeper_than_one_cell_fails_the_simulation() {
        // Decision record 0661, option C (issue #801): a rapid no deeper than
        // the simulation's cell is listed, not counted as a problem.
        let cut = |depth: f64| openchuck_app::sim::RapidCut {
            segment: 1,
            volume: 0.0004,
            end: Point3::ORIGIN,
            depth,
            cell: 0.1,
        };
        assert_eq!(rapid_failures(&[cut(0.04), cut(0.1)]), 0);
        assert_eq!(rapid_failures(&[cut(0.04), cut(0.16), cut(1.6)]), 2);
    }

    /// A job for [`show_progress`] on a stepped clock: each wait for its
    /// result moves the clock on a second and reports 1 % more, and it ends
    /// after `polls` waits.
    struct SteppedJob {
        clock: std::rc::Rc<std::cell::Cell<std::time::Instant>>,
        polls: u64,
        waited: u64,
        started: bool,
    }

    impl WatchedJob<u32> for SteppedJob {
        fn id(&self) -> openchuck_app::JobId {
            openchuck_app::JobId(1)
        }

        fn events(&mut self) -> Vec<openchuck_app::Event> {
            let mut events = Vec::new();
            if !self.started {
                self.started = true;
                events.push(openchuck_app::Event::JobStarted {
                    job: self.id(),
                    name: "regenerate".into(),
                });
            }
            events.push(openchuck_app::Event::JobProgress {
                job: self.id(),
                progress: openchuck_app::Progress {
                    stage: "regenerate".into(),
                    done: 10 * self.waited,
                    total: Some(openchuck_app::RUN_PROGRESS_TOTAL),
                },
            });
            events
        }

        fn result_within(
            &mut self,
            timeout: std::time::Duration,
        ) -> Option<std::result::Result<u32, AppError>> {
            assert_eq!(timeout, PROGRESS_POLL);
            self.waited += 1;
            self.clock
                .set(self.clock.get() + std::time::Duration::from_secs(1));
            (self.waited == self.polls).then_some(Ok(7))
        }
    }

    /// On a terminal the command line shows the job's line as the status bar
    /// says it: the percentage at once, the time left once it can be
    /// estimated (after the warm-up), worded as an estimate, and the line
    /// cleared when the job ends. Everything goes to the writer it is given
    /// (standard error), none of it to standard output (decision records
    /// 0218 and 0751).
    #[test]
    fn req_ui_09_the_terminal_line_gives_the_percentage_then_the_time_left_and_is_cleared() {
        let clock = std::rc::Rc::new(std::cell::Cell::new(std::time::Instant::now()));
        let mut job = SteppedJob {
            clock: std::rc::Rc::clone(&clock),
            polls: 30,
            waited: 0,
            started: false,
        };
        let mut out = Vec::new();
        let result = show_progress(&mut job, &mut out, || clock.get()).unwrap();
        assert_eq!(result, 7);
        let text = String::from_utf8(out).unwrap();
        let lines: Vec<&str> = text.split('\r').map(str::trim_end).collect();
        // The first lines, within the warm-up, give the percentage alone.
        assert!(lines.contains(&"Generating… 5 %"), "{lines:?}");
        assert!(!lines.iter().any(|l| l.starts_with("Generating… 5 %,")));
        // Past it: 20 % in 20 s, so 80 s left at that pace.
        assert!(
            lines.contains(&"Generating… 20 %, about 2 min left"),
            "{lines:?}"
        );
        // Cleared at the end: a carriage return, blanks, and another.
        assert!(text.ends_with('\r'));
        assert_eq!(lines.last(), Some(&""));
        assert!(lines.iter().rev().nth(1).is_some_and(|l| l.is_empty()));
        // With no total the line is the job alone.
        let mut log = openchuck_app::JobLog::default();
        log.update([openchuck_app::Event::JobStarted {
            job: openchuck_app::JobId(2),
            name: "regenerate".into(),
        }]);
        let entry = log.get(openchuck_app::JobId(2)).unwrap();
        assert_eq!(progress_line(entry, None), "Generating…");
    }

    /// The internal terms the help text must not use (decision record 0536
    /// step 4, the owner's answer (f)): a requirement ID such as "SET-09",
    /// a decision record, an open item or a verification gate.
    fn internal_terms(text: &str) -> Vec<String> {
        let mut found = Vec::new();
        let words: Vec<&str> = text
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
            .collect();
        for (i, word) in words.iter().enumerate() {
            let id = word.split_once('-').is_some_and(|(letters, digits)| {
                (2..=4).contains(&letters.len())
                    && letters.chars().all(|c| c.is_ascii_uppercase())
                    && digits.len() >= 2
                    && digits.chars().all(|c| c.is_ascii_digit())
            });
            let next = words.get(i + 1).copied().unwrap_or_default();
            let numbered = !next.is_empty() && next.chars().all(|c| c.is_ascii_digit());
            if id || (matches!(*word, "decision" | "gate" | "record") && numbered) {
                found.push(format!("{word} {next}"));
            }
        }
        found
    }

    /// Every help page: the program's and each subcommand's, at any depth.
    fn help_pages(command: &mut clap::Command, path: &str, out: &mut Vec<(String, String)>) {
        out.push((path.to_owned(), command.render_long_help().to_string()));
        for sub in command.get_subcommands_mut() {
            let name = format!("{path} {}", sub.get_name());
            help_pages(sub, &name, out);
        }
    }

    #[test]
    fn req_ui_12_the_help_text_uses_plain_words() {
        // Decision record 0536 step 4 (the owner's answer (f) of 8 Nov
        // 2026): the help text uses the same plain words as the messages and
        // the user guide, with no requirement numbers or internal terms.
        use clap::CommandFactory;
        let mut pages = Vec::new();
        help_pages(&mut Cli::command(), "openchuck-cli", &mut pages);
        assert!(pages.len() > 10, "{}", pages.len());
        let found: Vec<String> = pages
            .iter()
            .flat_map(|(page, text)| {
                internal_terms(text)
                    .into_iter()
                    .map(move |term| format!("{page}: {term}"))
            })
            .collect();
        assert!(found.is_empty(), "{found:#?}");
        // The check finds what it looks for.
        assert_eq!(
            internal_terms("held (SET-09), see decision 0495 and gate 3"),
            ["SET-09 ", "decision 0495", "gate 3"]
        );
    }

    #[test]
    fn req_ui_12_the_command_line_groups_notes_about_consecutive_moves_as_results_does() {
        // Decision 0536 section 5: the command line prints a run's messages as
        // the Results tab shows them, so notes about consecutive moves with the
        // same wording are one line (issue 255; decision record 0218), not one
        // line per move.
        let turn = |m: usize| {
            format!(
                "Rotary axis (operation 'Finish'): move {m}: A turns with the contact point at \
                 the rotary axis during this move, so the contact point barely moves and the \
                 rotary axis's speed limit sets the time taken (0.083 s); the feed set is 500.0 \
                 mm/min"
            )
        };
        let run = openchuck_app::Regeneration {
            notes: (10..=13).map(turn).collect(),
            ..openchuck_app::Regeneration::default()
        };
        let lines = run_lines(&openchuck_app::project::Project::new("p"), &run);
        assert_eq!(lines.len(), 1, "{lines:#?}");
        assert!(lines[0].starts_with("note: "), "{}", lines[0]);
        assert!(
            lines[0].starts_with(
                "note: Rotary axis (operation 'Finish'): moves 10 to 13 (4 moves): A turns"
            ) && lines[0].contains("during these moves,"),
            "{}",
            lines[0]
        );
    }

    #[test]
    fn req_imp_03_terminal_answers_to_the_unit_question() {
        let inch = Some(LengthUnit::Inch);
        assert_eq!(read_answer(inch, "\n"), inch);
        assert_eq!(read_answer(inch, "Y\n"), inch);
        assert_eq!(read_answer(inch, "no\n"), Some(LengthUnit::Millimetre));
        assert_eq!(read_answer(inch, "cm\n"), Some(LengthUnit::Centimetre));
        assert_eq!(read_answer(inch, "maybe\n"), None);
        assert_eq!(read_answer(None, "\n"), Some(LengthUnit::Millimetre));
        assert_eq!(read_answer(None, " M \n"), Some(LengthUnit::Metre));
        assert_eq!(read_answer(None, "y\n"), None);
    }

    fn operation(
        setup: SetupId,
        name: &str,
        strategy: &str,
        leave: Option<f64>,
        enabled: bool,
    ) -> openchuck_app::project::Operation {
        use openchuck_app::project::{OrderKey, ParameterValue, id::OperationId};
        openchuck_app::project::Operation {
            id: OperationId::new(),
            order: OrderKey::default(),
            name: name.to_owned(),
            setup,
            strategy: strategy.to_owned(),
            tool: None,
            selections: Vec::new(),
            boundary: None,
            avoid: Vec::new(),
            check: Vec::new(),
            restriction_options: Default::default(),
            spindle_speed: None,
            material: None,
            parameters: leave
                .map(|v| ("stock_to_leave".to_owned(), ParameterValue::Number(v)))
                .into_iter()
                .collect(),
            enabled,
        }
    }

    #[test]
    fn req_op_03_the_leftover_report_is_for_setups_that_end_in_rotary_roughing() {
        let mut project = openchuck_app::project::Project::new("p");
        let (a, b, c) = (SetupId::new(), SetupId::new(), SetupId::new());
        for (id, name) in [
            (a, "ends rough"),
            (b, "ends finish"),
            (c, "disabled finish"),
        ] {
            project
                .insert(Item::Setup(Setup::new(id, name)), Placement::End)
                .unwrap();
        }
        for op in [
            operation(a, "rough a", "rotary_roughing", Some(0.5), true),
            operation(b, "rough b", "rotary_roughing", Some(0.5), true),
            operation(b, "finish b", "helical_finishing", None, true),
            operation(c, "rough c", "rotary_roughing", None, true),
            operation(c, "finish c", "helical_finishing", None, false),
        ] {
            project.insert(Item::Operation(op), Placement::End).unwrap();
        }
        let leaves = roughing_leaves(&project);
        // A disabled operation is left out; an unset stock to leave is 0.
        assert_eq!(leaves.len(), 2);
        assert_eq!(leaves.get(&a), Some(&0.5));
        assert_eq!(leaves.get(&c), Some(&0.0));
        assert_eq!(leaves.get(&b), None);
    }

    #[test]
    fn req_op_03_setups_with_the_same_name_keep_their_own_stock_to_leave() {
        let mut project = openchuck_app::project::Project::new("p");
        let (a, b) = (SetupId::new(), SetupId::new());
        for id in [a, b] {
            project
                .insert(Item::Setup(Setup::new(id, "twin")), Placement::End)
                .unwrap();
        }
        for (id, leave) in [(a, 0.2), (b, 0.7)] {
            project
                .insert(
                    Item::Operation(operation(id, "rough", "rotary_roughing", Some(leave), true)),
                    Placement::End,
                )
                .unwrap();
        }
        let leaves = roughing_leaves(&project);
        assert_eq!((leaves.get(&a), leaves.get(&b)), (Some(&0.2), Some(&0.7)));
    }

    #[test]
    fn req_op_03_the_leftover_line_states_the_share_at_the_stock_to_leave() {
        let l = openchuck_app::sim::Leftover {
            leave: 0.5,
            tolerance: 0.2,
            samples: 10,
            mean: 0.55,
            least: 0.45,
            most: 0.9,
            below: 1,
            above: 2,
            worst_above: None,
        };
        let line = leftover_line(&l);
        for part in [
            "roughing leftover against 0.5 mm to leave",
            "within 0.20 mm",
            "70.0 % at it",
            "2 above, 1 below",
            "least 0.450, mean 0.550, most 0.900",
        ] {
            assert!(line.contains(part), "{part}: {line}");
        }
    }
}
