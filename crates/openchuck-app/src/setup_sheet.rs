// SPDX-License-Identifier: AGPL-3.0-or-later
//! The setup sheet (GC-12; decision record 0028 items 3 to 5): the tools,
//! operations and stock of a project as one printable page, written as HTML or
//! PDF.
//!
//! [`SetupSheet::new`] reads the project (and, for the times, the toolpath)
//! into a small document of facts and tables. [`SetupSheet::to_html`] and
//! [`SetupSheet::to_pdf`] write that one document, so the two formats always
//! say the same. Both are byte-for-byte repeatable (GC-07): no date, no
//! random identifier, no clock.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use openchuck_path::Registry;
use openchuck_project::{ModelRef, Operation, Project, Setup, StockSpec, ToolSnapshot};
use openchuck_types::ir::Toolpath;
use openchuck_types::notice::VERIFY_GCODE_NOTICE;
use openchuck_types::position::WorkFrame;
use openchuck_types::setup::PartExtent;
use openchuck_types::stock::Stock;
use openchuck_types::workholding::{HeldRegion, Tab, TabLayout, TabShape, Workholding};

use crate::output_names::{ProgramFile, file_hash};

/// The unit the sheet's lengths are written in (GC-12, UI-18; decision 0737
/// item 7). The program is in millimetres whatever this says (G21), and the
/// project stores millimetres (NFR-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SheetUnits {
    /// Millimetres, as the sheet has always been written.
    #[default]
    Millimetres,
    /// Inches. The values the operator enters at the machine also give their
    /// millimetres in brackets.
    Inches,
}

const MM_PER_INCH: f64 = 25.4;

/// The rotary axis's letter. The positions written with it are always
/// converted by [`WorkFrame::to_work`] first, so they read from the work zero
/// like every other position (decision 0699); `WorkFrame` itself writes only
/// millimetres, to three places.
const AXIS: &str = "X";

impl std::str::FromStr for SheetUnits {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, String> {
        Self::from_text(value).ok_or_else(|| format!("unknown sheet unit '{value}' (use mm or in)"))
    }
}

impl SheetUnits {
    /// The unit as the command line and the user's settings spell it.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Millimetres => "mm",
            Self::Inches => "in",
        }
    }

    /// The unit a spelling names: `mm` or `in`, letter case ignored.
    pub fn from_text(text: &str) -> Option<Self> {
        match text.trim().to_ascii_lowercase().as_str() {
            "mm" => Some(Self::Millimetres),
            "in" => Some(Self::Inches),
            _ => None,
        }
    }

    /// The sentence an inch sheet opens with, so a reader knows which unit
    /// the page uses and which the program uses.
    pub const BANNER: &'static str =
        "Lengths on this sheet are in inches. The program is in millimetres (G21).";

    /// `mm` as inches to four places, "0.0394".
    fn inches(mm: f64) -> String {
        let text = format!("{:.4}", mm / MM_PER_INCH);
        if text == "-0.0000" {
            "0.0000".to_owned()
        } else {
            text
        }
    }

    /// A length with its unit: "4 mm" or "0.1575 in".
    fn len(self, mm_value: f64) -> String {
        match self {
            Self::Millimetres => format!("{} mm", mm(mm_value)),
            Self::Inches => format!("{} in", Self::inches(mm_value)),
        }
    }

    /// A value entered at the machine: in inches it also gives its
    /// millimetres, "0.7500 in (19.050 mm)".
    fn entered(self, mm_value: f64) -> String {
        match self {
            Self::Millimetres => self.len(mm_value),
            Self::Inches => format!("{} ({:.3} mm)", self.len(mm_value), mm_value),
        }
    }

    /// A column heading: "Dia mm" in millimetres, "Dia" in inches, where
    /// each value carries its own unit.
    fn heading(self, name: &str) -> String {
        match self {
            Self::Millimetres => format!("{name} mm"),
            Self::Inches => name.to_owned(),
        }
    }

    /// A value of a table column: bare in millimetres, with its unit and its
    /// millimetres in inches.
    fn cell(self, mm_value: f64) -> String {
        match self {
            Self::Millimetres => mm(mm_value),
            Self::Inches => self.entered(mm_value),
        }
    }

    /// A work-frame X with its unit, "X 21.203 mm" or "X 0.8348 in"; with
    /// `entered` an inch value also gives its millimetres.
    fn x(self, frame: WorkFrame, setup_x: f64, entered: bool) -> String {
        match self {
            Self::Millimetres => format!("{} mm", frame.x(setup_x)),
            Self::Inches => {
                let inches = format!("{AXIS} {} in", Self::inches(frame.to_work(setup_x)));
                if entered {
                    format!("{inches} ({} mm)", frame.x(setup_x))
                } else {
                    inches
                }
            }
        }
    }

    /// A span of work-frame X with its unit: "X 1.000 to 2.500 mm".
    fn x_span(self, frame: WorkFrame, low: f64, high: f64) -> String {
        match self {
            Self::Millimetres => format!("{} mm", frame.x_span(low, high)),
            Self::Inches => {
                let (a, b) = (
                    Self::inches(frame.to_work(low)),
                    Self::inches(frame.to_work(high)),
                );
                if a == b {
                    format!("{AXIS} {a} in")
                } else {
                    format!("{AXIS} {a} to {b} in")
                }
            }
        }
    }

    /// A work-frame X as a bare table cell: "21.203", or "0.8348 in".
    fn x_cell(self, frame: WorkFrame, setup_x: f64) -> String {
        match self {
            Self::Millimetres => frame.number(setup_x),
            Self::Inches => format!("{} in", Self::inches(frame.to_work(setup_x))),
        }
    }

    /// A feed with its unit, "1500 mm/min" or "59.06 in/min (1500 mm/min)".
    fn feed(self, mm_per_min: f64) -> String {
        match self {
            Self::Millimetres => format!("{} mm/min", plain(mm_per_min, 3)),
            Self::Inches => format!(
                "{} in/min ({} mm/min)",
                plain(mm_per_min / MM_PER_INCH, 2),
                plain(mm_per_min, 3)
            ),
        }
    }
}

/// What a section holds.
#[derive(Debug, Clone, PartialEq)]
pub enum SheetBody {
    /// Labelled values.
    Facts(Vec<(String, String)>),
    /// A table with a header row.
    Table {
        /// Column headings.
        headers: Vec<String>,
        /// Rows of cells, each as long as `headers`.
        rows: Vec<Vec<String>>,
    },
    /// A paragraph.
    Text(String),
}

/// A headed part of the sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct SheetSection {
    /// The heading.
    pub heading: String,
    /// The content.
    pub body: SheetBody,
}

/// A project's setup sheet.
#[derive(Debug, Clone, PartialEq)]
pub struct SetupSheet {
    /// The sheet's title.
    pub title: String,
    /// The sections, in reading order.
    pub sections: Vec<SheetSection>,
    /// The unit the lengths are written in.
    pub units: SheetUnits,
}

/// Where the sheet reads the time it was generated from (decision 0110 item
/// 2). The system clock is read only when a sheet is written; a test passes a
/// [`FixedClock`] so a snapshot of the sheet is the same every run.
pub trait Clock: fmt::Debug + Send + Sync {
    /// The current time.
    fn now(&self) -> SystemTime;
}

/// The system clock.
#[derive(Debug, Clone, Copy, Default)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> SystemTime {
        SystemTime::now()
    }
}

/// A clock that always reads the same time.
#[derive(Debug, Clone, Copy)]
pub struct FixedClock(pub SystemTime);

impl Clock for FixedClock {
    fn now(&self) -> SystemTime {
        self.0
    }
}

/// `time` as ISO 8601 in UTC to the second, for example
/// `2026-10-21T09:30:05Z`. UTC keeps the sheet the same on every computer;
/// the `Z` is its time zone. A time before 1970 reads as 1970.
pub fn iso8601_utc(time: SystemTime) -> String {
    let seconds = time
        .duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs();
    let (days, rest) = (seconds / 86_400, seconds % 86_400);
    // Civil date from days since 1970-01-01 (proleptic Gregorian).
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + u64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest % 3_600 / 60,
        rest % 60
    )
}

/// What ties a printed sheet to the files it came from and to the moment it
/// was made (GC-12, decision 0110). Each field is the text the sheet shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Traceability {
    /// When the sheet was generated, ISO 8601 with the time zone.
    pub generated: String,
    /// When the project was last saved (its files' modification time), or
    /// "not saved yet".
    pub saved: String,
    /// The software version that made the sheet.
    pub version: String,
    /// A hash of the saved project files, or "not saved yet".
    pub fingerprint: String,
    /// The version-control line.
    pub version_control: String,
}

impl Traceability {
    /// The version-control line until `openchuck-vcs` exists.
    pub const NOT_TRACKED: &'static str = "not tracked";
    /// What the saved time and the fingerprint read when no project file has
    /// been saved.
    pub const NOT_SAVED: &'static str = "not saved yet";

    /// The sheet's Traceability section.
    pub fn section(&self) -> SheetSection {
        SheetSection {
            heading: "Traceability".into(),
            body: SheetBody::Facts(vec![
                ("Generated".into(), self.generated.clone()),
                ("Project last saved".into(), self.saved.clone()),
                ("Software version".into(), self.version.clone()),
                ("Project fingerprint".into(), self.fingerprint.clone()),
                ("Version control".into(), self.version_control.clone()),
            ]),
        }
    }
}

/// `value` in millimetres with up to three decimals and no trailing zeros.
fn mm(value: f64) -> String {
    plain(value, 3)
}

fn plain(value: f64, decimals: usize) -> String {
    let text = format!("{value:.decimals$}");
    let text = if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    };
    if text == "-0" { "0".to_string() } else { text }
}

/// Seconds as `h:mm:ss` or `m:ss`.
pub(crate) fn clock(seconds: f64) -> String {
    let total = seconds.max(0.0).round() as u64;
    let (h, m, s) = (total / 3600, total / 60 % 60, total % 60);
    if h > 0 {
        format!("{h}:{m:02}:{s:02}")
    } else {
        format!("{m}:{s:02}")
    }
}

/// The work offset in words: the register and the work zero, which is
/// measured from the rotary reference point (decision 0699, question 3).
fn work_offset_text(
    register: openchuck_types::setup::WorkOffsetRegister,
    zero_at_x: f64,
    units: SheetUnits,
) -> String {
    format!(
        "{register:?}, work zero {} from the rotary reference point, on the rotary axis",
        units.entered(zero_at_x)
    )
}

/// The stock in words, its X from the setup's work zero (decision 0699).
fn describe_stock(stock: &Stock, frame: WorkFrame, units: SheetUnits) -> String {
    match stock {
        Stock::Cylinder {
            diameter,
            length,
            x_start,
        } => format!(
            "cylinder, diameter {}, length {}, from {}",
            units.entered(diameter.0),
            units.entered(length.0),
            units.x(frame, x_start.0, true)
        ),
        Stock::Box { bounds } => match units {
            SheetUnits::Millimetres => format!(
                "box, {} mm, Y {} to {}, Z {} to {} mm",
                frame.x_span(bounds.min.x, bounds.max.x),
                mm(bounds.min.y),
                mm(bounds.max.y),
                mm(bounds.min.z),
                mm(bounds.max.z)
            ),
            SheetUnits::Inches => format!(
                "box, {}, Y {} to {} in, Z {} to {} in ({AXIS} {} to {}, Y {} to {}, Z {} to {} mm)",
                units.x_span(frame, bounds.min.x, bounds.max.x),
                SheetUnits::inches(bounds.min.y),
                SheetUnits::inches(bounds.max.y),
                SheetUnits::inches(bounds.min.z),
                SheetUnits::inches(bounds.max.z),
                format_args!("{:.3}", frame.to_work(bounds.min.x)),
                format_args!("{:.3}", frame.to_work(bounds.max.x)),
                mm(bounds.min.y),
                mm(bounds.max.y),
                mm(bounds.min.z),
                mm(bounds.max.z)
            ),
        },
        Stock::OffsetBoundingBox { offset } => {
            format!(
                "the part's bounding box grown by {} all round",
                units.entered(offset.0)
            )
        }
        Stock::Imported { mesh } => format!("imported solid, {} triangles", mesh.triangles.len()),
        _ => "stock of a kind this sheet does not describe".to_string(),
    }
}

fn describe_shape(tool: &ToolSnapshot, units: SheetUnits) -> String {
    use openchuck_types::tool::ToolShape;
    let name = tool.tool.shape.type_name().replace('_', " ");
    // The radii read without a unit in millimetres, as they always have.
    let radius = |value: f64| match units {
        SheetUnits::Millimetres => mm(value),
        SheetUnits::Inches => units.entered(value),
    };
    match &tool.tool.shape {
        ToolShape::BullNose { corner_radius } => {
            format!("{name}, corner R{}", radius(corner_radius.0))
        }
        ToolShape::TaperedBall {
            tip_radius,
            taper_half_angle,
        } => format!(
            "{name}, tip R{}, half angle {} deg",
            radius(tip_radius.0),
            plain(taper_half_angle.0, 2)
        ),
        ToolShape::VBit {
            included_angle,
            tip_diameter,
        }
        | ToolShape::Chamfer {
            included_angle,
            tip_diameter,
        } => format!(
            "{name}, {} deg, tip {}",
            plain(included_angle.0, 2),
            units.entered(tip_diameter.0)
        ),
        _ => name,
    }
}

impl SetupSheet {
    /// Records effective controller settings even when the check is disabled.
    #[must_use]
    pub fn with_short_block_configuration(
        mut self,
        settings: openchuck_post::ShortBlockSettings,
        sources: openchuck_post::ShortBlockSources,
    ) -> Self {
        self.sections.push(SheetSection {
            heading: "Short-block settings".into(),
            body: SheetBody::Facts(vec![
                (
                    "Mode".into(),
                    format!("{} ({})", settings.mode.label(), sources.mode.as_str()),
                ),
                (
                    "Minimum average block time".into(),
                    format!(
                        "{} ms ({})",
                        plain(settings.min_block_ms, 3),
                        sources.min_block_ms.as_str()
                    ),
                ),
                (
                    "Block window".into(),
                    format!(
                        "{} block{} ({})",
                        settings.block_window,
                        if settings.block_window == 1 { "" } else { "s" },
                        sources.block_window.as_str()
                    ),
                ),
                (
                    "Check".into(),
                    if settings.min_block_ms == 0.0
                        || settings.mode == openchuck_types::machine::ShortBlockMode::Off
                    {
                        "Off; no slowdown applied"
                    } else {
                        "Enabled"
                    }
                    .into(),
                ),
            ]),
        });
        self
    }

    /// Adds the selected post's effective short-block settings and results.
    /// Report lists the possible slowdown cost; Slow down lists the applied
    /// cost. Both formats render these same facts (GC-17, GC-12).
    #[must_use]
    pub fn with_short_blocks(
        mut self,
        project: &Project,
        reports: &[openchuck_post::ShortBlockReport],
    ) -> Self {
        use openchuck_types::machine::ShortBlockMode;
        for report in reports {
            let operation = project
                .operations()
                .iter()
                .find(|o| o.id.to_string() == report.operation)
                .map_or(report.operation.as_str(), |o| o.name.as_str());
            let mode = match report.settings.mode {
                ShortBlockMode::Off => "Off",
                ShortBlockMode::Report => "Report",
                ShortBlockMode::SlowDown => "Slow down",
            };
            let mut facts = vec![
                (
                    "Mode".into(),
                    format!("{mode} ({})", report.sources.mode.as_str()),
                ),
                (
                    "Minimum average block time".into(),
                    format!(
                        "{} ms ({})",
                        plain(report.settings.min_block_ms, 3),
                        report.sources.min_block_ms.as_str()
                    ),
                ),
                (
                    "Block window".into(),
                    format!(
                        "{} block{} ({})",
                        report.settings.block_window,
                        if report.settings.block_window == 1 {
                            ""
                        } else {
                            "s"
                        },
                        report.sources.block_window.as_str()
                    ),
                ),
                (
                    "Moves below the limit".into(),
                    report.short_moves.to_string(),
                ),
                (
                    "Longest run below the limit".into(),
                    openchuck_path::counted(report.longest_run, "move", "moves"),
                ),
                (
                    "Affected windows".into(),
                    report.affected_windows.to_string(),
                ),
                (
                    "Worst window".into(),
                    format!(
                        "{} ms average before slowdown",
                        plain(report.worst_window_ms, 3)
                    ),
                ),
                (
                    "Effective feed".into(),
                    self.units.feed(report.effective_feed),
                ),
                (
                    "Added time".into(),
                    format!(
                        "{} s ({})",
                        plain(report.added_seconds, 3),
                        if report.settings.mode == ShortBlockMode::SlowDown {
                            "applied"
                        } else {
                            "if Slow down is selected"
                        }
                    ),
                ),
                (
                    if report.settings.mode == ShortBlockMode::SlowDown {
                        "Slowed moves"
                    } else {
                        "Moves to slow"
                    }
                    .into(),
                    report.slowed_moves.to_string(),
                ),
            ];
            if report.sources.min_block_ms == openchuck_post::SettingSource::Profile
                && let Some(provenance) = project.machine().and_then(|m| {
                    m.provenance
                        .get(&openchuck_types::machine::ProfileField::MinBlockMs)
                })
            {
                facts.push(("Threshold evidence".into(), provenance.source.clone()));
            }
            self.sections.push(SheetSection {
                heading: format!("Short blocks: {operation}"),
                body: SheetBody::Facts(facts),
            });
        }
        self
    }
    /// Add the selected post's GC-17 report to the shared HTML/PDF document.
    pub(crate) fn with_block_time(
        mut self,
        project: &Project,
        path: Option<&Toolpath>,
        options: Result<Option<openchuck_post::PostOptions>, String>,
    ) -> Self {
        let (Some(path), Some(machine)) = (path, project.machine()) else {
            return self;
        };
        let profile = openchuck_post::BlockTimeSettings {
            min_block_ms: machine.min_block_ms,
            // The application's validated profile caps the window at 4096.
            block_window: machine.block_window as u32,
            mode: machine.short_block_mode,
        };
        let report = options.and_then(|options| {
            // The label sits beside the minimum block time, so it names that
            // setting's source only (OI-1063: the window and mode have none).
            let source = if options.as_ref().is_some_and(|o| o.min_block_ms.is_some()) {
                "post"
            } else {
                "profile"
            };
            let settings = options.as_ref().map_or(profile, |o| o.block_time(profile));
            openchuck_post::block_time_reports(path, settings)
                .map(|reports| {
                    (
                        reports,
                        source,
                        settings.mode == openchuck_types::machine::ShortBlockMode::SlowDown,
                    )
                })
                .map_err(|e| e.to_string())
        });
        let facts = match report {
            Ok((reports, source, preview)) => {
                let mut facts = reports
                    .into_iter()
                    .map(|r| {
                        let name = project
                            .operations()
                            .iter()
                            .find(|o| o.id.to_string() == r.operation)
                            .map_or_else(|| r.operation.clone(), |o| o.name.clone());
                        let summary = if preview {
                            let mean = if r.windows == 0 {
                                "no complete window".to_owned()
                            } else {
                                format!("worst mean {:.3} ms, effective feed in longest run {:.3} mm/min", r.worst_mean_ms, r.effective_feed)
                            };
                            format!("minimum block time {:.3} ms ({source}), window {}; {} affected blocks, longest run {}; {mean}; estimated slow-down adds {:.3} s.", r.settings.min_block_ms, r.settings.block_window, r.affected_blocks, r.longest_run, r.seconds_added)
                        } else {
                            r.summary(source)
                        };
                        (name, summary)
                    })
                    .collect::<Vec<_>>();
                if preview {
                    facts.push(("Preview".into(), "Toolpath-only preview; selected Slow down has not been applied. Use the same-run setup sheet for posted feeds and times.".into()));
                }
                facts
            }
            Err(error) => vec![("Report unavailable".into(), error)],
        };
        if !facts.is_empty() {
            self.sections.push(SheetSection {
                heading: "Minimum block time".into(),
                body: SheetBody::Facts(facts),
            });
        }
        self
    }

    /// The sheet with the program files it is written with, before its
    /// Notes (issue 309): for each file in the order they run, its name as
    /// written, its setup, its size and the hash of its exact bytes, then
    /// its operations, tools and tool changes in the order the program runs
    /// them. With no files the sheet says that none were written with it.
    #[must_use]
    pub fn with_program_files(mut self, files: &[(&ProgramFile, &[u8])]) -> Self {
        let mut sections = Vec::new();
        if files.is_empty() {
            sections.push(SheetSection {
                heading: "Program files".into(),
                body: SheetBody::Text(
                    "No program files were written with this sheet, so none are listed. \
                     Check each program against the setup sheet written with it."
                        .into(),
                ),
            });
        } else {
            sections.push(SheetSection {
                heading: "Program files".into(),
                body: SheetBody::Text(format!(
                    "{} written with this sheet, in the order they run. {}",
                    match files.len() {
                        1 => "One program file was".to_owned(),
                        n => format!("{n} program files were"),
                    },
                    file_hash::CHECK
                )),
            });
            for (index, (file, bytes)) in files.iter().enumerate() {
                sections.push(SheetSection {
                    heading: format!("File {}: {}", index + 1, file.name),
                    body: SheetBody::Facts(vec![
                        (
                            "Setup".into(),
                            format!("{}: {}", file.setup_number, file.setup),
                        ),
                        (
                            "Size".into(),
                            format!(
                                "{} byte{}",
                                bytes.len(),
                                if bytes.len() == 1 { "" } else { "s" }
                            ),
                        ),
                        (file_hash::LABEL.into(), file_hash::hex(bytes)),
                    ]),
                });
                sections.push(SheetSection {
                    heading: format!("File {}: operations in order", index + 1),
                    body: SheetBody::Table {
                        headers: ["Step", "No", "Operation", "Tool", "Tool change"]
                            .map(String::from)
                            .to_vec(),
                        rows: file
                            .steps
                            .iter()
                            .enumerate()
                            .map(|(i, step)| {
                                let tool = match (step.tool_number, &step.tool) {
                                    (Some(n), Some(name)) => format!("T{n} {name}"),
                                    (Some(n), None) => format!("T{n}"),
                                    _ => "-".to_owned(),
                                };
                                vec![
                                    (i + 1).to_string(),
                                    step.operation_number.to_string(),
                                    step.operation.clone(),
                                    tool,
                                    match step.tool_number {
                                        Some(n) if step.tool_change => format!("Change to T{n}"),
                                        _ => "No change".to_owned(),
                                    },
                                ]
                            })
                            .collect(),
                    },
                });
            }
        }
        self.insert_before_notes(sections);
        self
    }

    /// The sheet saying why its program files could not be listed: a file
    /// name template could not name them (issue 308). Nothing is written
    /// in that case; the sheet says so if it is shown.
    #[must_use]
    pub fn with_unnamed_program_files(mut self, reason: &str) -> Self {
        self.insert_before_notes(vec![SheetSection {
            heading: "Program files".into(),
            body: SheetBody::Text(format!(
                "The program files could not be named, so none are listed. {reason}"
            )),
        }]);
        self
    }

    fn insert_before_notes(&mut self, sections: Vec<SheetSection>) {
        let at = self
            .sections
            .iter()
            .position(|s| s.heading == "Notes")
            .unwrap_or(self.sections.len());
        self.sections.splice(at..at, sections);
    }

    /// The sheet with the Traceability section added after the Notes, where
    /// a printed copy ends (GC-12, decision 0110).
    #[must_use]
    pub fn with_traceability(mut self, traceability: &Traceability) -> Self {
        self.sections.push(traceability.section());
        self
    }

    /// Reads the sheet from `project`. With a `toolpath` (a regeneration's),
    /// each operation shows its programmed time; without one the time column
    /// is a dash.
    ///
    /// The time is the sum of the toolpath's move durations: each move at the
    /// feed the strategy gave it, with no acceleration, no tool change and no
    /// rapid-traverse settling. It is not the SIM-08 estimate, which comes
    /// with the machine simulation, and the sheet says so (decision record
    /// 0028 item 4).
    ///
    /// Each operation's tolerance is the one it is generated with, its own
    /// value or its strategy's default from `registry`, so a user checking
    /// the program sees the limit a warning was measured against (decision
    /// record 0175).
    pub fn new(project: &Project, registry: &Registry, toolpath: Option<&Toolpath>) -> Self {
        // A shape needs no file read; an imported blank, which does, is
        // given by the host through `with_parts` (decision record 0748).
        Self::with_parts(project, registry, toolpath, &|_| None, &|setup| {
            setup
                .stock
                .as_ref()
                .and_then(StockSpec::as_shape)
                .cloned()
                .map(std::sync::Arc::new)
        })
    }

    /// [`SetupSheet::new`], with `part` giving each setup's part as the setup
    /// places it, so the tabs placed automatically are shown where the part,
    /// the stock and the held regions put them (decision record 0202). Without
    /// a part a tab is shown where it was last stored.
    pub fn with_parts(
        project: &Project,
        registry: &Registry,
        toolpath: Option<&Toolpath>,
        part: &dyn Fn(&Setup) -> Option<PartExtent>,
        stock: &dyn Fn(&Setup) -> Option<std::sync::Arc<Stock>>,
    ) -> Self {
        Self::with_parts_in(
            project,
            registry,
            toolpath,
            part,
            stock,
            SheetUnits::Millimetres,
        )
    }

    /// [`SetupSheet::with_parts`], with the lengths written in `units`. The
    /// unit is an input of the sheet: the same project, version and unit
    /// give the same bytes (GC-07). An inch sheet opens with a section that
    /// says so, and its values give their millimetres where they are entered
    /// at the machine (decision 0737 item 7).
    pub fn with_parts_in(
        project: &Project,
        registry: &Registry,
        toolpath: Option<&Toolpath>,
        part: &dyn Fn(&Setup) -> Option<PartExtent>,
        stock: &dyn Fn(&Setup) -> Option<std::sync::Arc<Stock>>,
        units: SheetUnits,
    ) -> Self {
        let mut times: BTreeMap<String, f64> = BTreeMap::new();
        if let Some(toolpath) = toolpath {
            for group in &toolpath.groups {
                let seconds: f64 = group.segments.iter().map(|s| s.duration.0).sum();
                *times.entry(group.tags.operation.clone()).or_default() += seconds;
            }
        }
        let mut sections = Vec::new();
        if units == SheetUnits::Inches {
            sections.push(SheetSection {
                heading: "Units".into(),
                body: SheetBody::Text(SheetUnits::BANNER.into()),
            });
        }

        let used: Vec<&ToolSnapshot> = used_tools(project);
        let mut job = vec![
            ("Project".to_string(), project.name().to_string()),
            (
                "Machine".to_string(),
                project
                    .machine()
                    .map_or_else(|| "none chosen".to_string(), |m| m.name.clone()),
            ),
            ("Setups".to_string(), project.setups().len().to_string()),
            (
                "Operations".to_string(),
                project
                    .operations()
                    .iter()
                    .filter(|o| o.enabled)
                    .count()
                    .to_string(),
            ),
            ("Tools used".to_string(), used.len().to_string()),
        ];
        if toolpath.is_some() {
            let total: f64 = project
                .operations()
                .iter()
                .filter(|o| o.enabled)
                .filter_map(|o| times.get(&o.id.to_string()))
                .sum();
            job.push(("Programmed time".to_string(), clock(total)));
        }
        sections.push(SheetSection {
            heading: "Job".into(),
            body: SheetBody::Facts(job),
        });

        for setup in project.setups() {
            // The held regions and tabs the toolpath was made with (SET-09,
            // OP-21; OI-918), so the stock can be loaded from the sheet.
            // The part is inspected only when something needs it: an
            // automatic tab, or a held region or Clearance from stock on
            // offset-stock, whose extent comes from the part (decision 0495:
            // the sheet gives the clearance the program uses).
            let held = setup.workholding.start.is_some() || setup.workholding.end.is_some();
            let from_stock = setup.clearance_rules.from_stock.is_some();
            let needs_part = setup.workholding.tabs.iter().any(|t| t.auto.is_some())
                || ((held || from_stock)
                    && matches!(
                        setup.stock.as_ref().and_then(StockSpec::as_shape),
                        Some(Stock::OffsetBoundingBox { .. })
                    ));
            let extent = if needs_part { part(setup) } else { None };
            // The blank as the libraries measure it: an imported solid is
            // the model it names (SET-04; decision record 0748).
            let blank = stock(setup);
            let workholding = setup
                .workholding
                .resolved(blank.as_deref(), extent.as_ref());
            let mut facts = setup_facts(project, setup, blank.as_deref(), extent.as_ref(), units);
            facts.extend(workholding_facts(
                setup,
                blank.as_deref(),
                &workholding,
                extent.as_ref(),
                units,
            ));
            sections.push(SheetSection {
                heading: format!("Setup: {}", setup.name),
                body: SheetBody::Facts(facts),
            });
            if !workholding.tabs.is_empty() {
                sections.push(SheetSection {
                    heading: tabs_heading(setup),
                    body: SheetBody::Table {
                        headers: [
                            "Tab".to_owned(),
                            "X from".to_owned(),
                            "X to".to_owned(),
                            "Shape".to_owned(),
                            units.heading("Dia"),
                            "Layout".to_owned(),
                            "Placed".to_owned(),
                        ]
                        .to_vec(),
                        rows: workholding
                            .tabs
                            .iter()
                            .enumerate()
                            .map(|(i, tab)| {
                                tab_row(i, tab, WorkFrame::of_setup(&setup.frame), units)
                            })
                            .collect(),
                    },
                });
            }
        }

        sections.push(SheetSection {
            heading: "Tools".into(),
            body: SheetBody::Table {
                headers: vec![
                    "Tool".to_owned(),
                    "Name".to_owned(),
                    "Type".to_owned(),
                    units.heading("Dia"),
                    "Flutes".to_owned(),
                    units.heading("Flute"),
                    units.heading("Overall"),
                    units.heading("Shank"),
                    "Used in".to_owned(),
                ],
                rows: used
                    .iter()
                    .map(|t| {
                        let setups: Vec<&str> = project
                            .operations()
                            .iter()
                            .filter(|o| o.enabled && o.tool == Some(t.id))
                            .filter_map(|o| project.setup(o.setup))
                            .map(|s| s.name.as_str())
                            .fold(Vec::new(), |mut names, name| {
                                if !names.contains(&name) {
                                    names.push(name);
                                }
                                names
                            });
                        vec![
                            format!("T{}", t.controller.number),
                            t.name.clone(),
                            describe_shape(t, units),
                            units.cell(t.tool.diameter.0),
                            t.tool.flute_count.to_string(),
                            units.cell(t.tool.flute_length.0),
                            units.cell(t.tool.overall_length.0),
                            units.cell(t.tool.shank_diameter.0),
                            setups.join(", "),
                        ]
                    })
                    .collect(),
            },
        });

        sections.push(SheetSection {
            heading: "Operations".into(),
            body: SheetBody::Table {
                headers: [
                    "No",
                    "Operation",
                    "Strategy",
                    "Setup",
                    "Tool",
                    "Spindle rpm",
                    "Speed from",
                    "Tolerance",
                    "Time",
                ]
                .map(String::from)
                .to_vec(),
                rows: project
                    .operations()
                    .iter()
                    .filter(|o| o.enabled)
                    .enumerate()
                    .map(|(i, o)| {
                        operation_row(project, registry, i, o, &times, toolpath.is_some(), units)
                    })
                    .collect(),
            },
        });

        sections.push(SheetSection {
            heading: "Notes".into(),
            body: SheetBody::Text(format!(
                "Time is the sum of the toolpath's move durations at their programmed feeds. \
                 It leaves out acceleration, tool changes and fixturing, and is not the \
                 simulated estimate. {VERIFY_GCODE_NOTICE}"
            )),
        });

        Self {
            title: format!("Setup sheet: {}", project.name()),
            sections,
            units,
        }
    }

    /// The sheet as one self-contained HTML page: no script, no external
    /// file or font, so it opens offline and prints on white paper.
    pub fn to_html(&self) -> String {
        let mut out = String::new();
        out.push_str("<!DOCTYPE html>\n<html lang=\"en\">\n<head>\n<meta charset=\"utf-8\">\n");
        out.push_str("<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n");
        let _ = writeln!(out, "<title>{}</title>", escape(&self.title));
        out.push_str(STYLE);
        out.push_str("</head>\n<body>\n<main>\n");
        let _ = writeln!(out, "<h1>{}</h1>", escape(&self.title));
        for section in &self.sections {
            out.push_str("<section>\n");
            let _ = writeln!(out, "<h2>{}</h2>", escape(&section.heading));
            match &section.body {
                SheetBody::Facts(facts) => {
                    out.push_str("<dl>\n");
                    for (label, value) in facts {
                        let _ =
                            writeln!(out, "<dt>{}</dt><dd>{}</dd>", escape(label), escape(value));
                    }
                    out.push_str("</dl>\n");
                }
                SheetBody::Table { headers, rows } => {
                    out.push_str("<table>\n<thead><tr>");
                    for h in headers {
                        let _ = write!(out, "<th>{}</th>", escape(h));
                    }
                    out.push_str("</tr></thead>\n<tbody>\n");
                    for row in rows {
                        out.push_str("<tr>");
                        for cell in row {
                            let _ = write!(out, "<td>{}</td>", escape(cell));
                        }
                        out.push_str("</tr>\n");
                    }
                    out.push_str("</tbody>\n</table>\n");
                }
                SheetBody::Text(text) => {
                    let _ = writeln!(out, "<p>{}</p>", escape(text));
                }
            }
            out.push_str("</section>\n");
        }
        out.push_str("</main>\n</body>\n</html>\n");
        out
    }

    /// The sheet as a PDF on A4 pages in a fixed-width font, so a column
    /// always fits the width worked out for it. Characters outside ASCII are
    /// written as `?` (the PDF's built-in font has no others).
    pub fn to_pdf(&self) -> Vec<u8> {
        pdf::render(&self.title, &self.pdf_lines())
    }

    fn pdf_lines(&self) -> Vec<pdf::Line> {
        let mut lines = pdf::Line::title(&self.title);
        lines.push(pdf::Line::blank());
        for section in &self.sections {
            lines.extend(pdf::Line::heading(&section.heading));
            match &section.body {
                SheetBody::Facts(facts) => {
                    let width = facts
                        .iter()
                        .map(|(l, _)| l.chars().count())
                        .max()
                        .unwrap_or(0);
                    let room = pdf::COLUMNS.saturating_sub(width + 2).max(10);
                    for (label, value) in facts {
                        for (i, part) in pdf::wrap(value, room).iter().enumerate() {
                            let label = if i == 0 { label.as_str() } else { "" };
                            lines.push(pdf::Line::body(&format!("{label:<width$}  {part}")));
                        }
                    }
                }
                SheetBody::Table { headers, rows } => {
                    lines.extend(pdf::table(headers, rows));
                }
                SheetBody::Text(text) => {
                    lines.extend(
                        pdf::wrap(text, pdf::COLUMNS)
                            .iter()
                            .map(|l| pdf::Line::body(l)),
                    );
                }
            }
            lines.push(pdf::Line::blank());
        }
        lines
    }
}

/// Tools that at least one enabled operation cuts with (a disabled operation
/// is not in the program, UI-06), in the project's tool order.
fn used_tools(project: &Project) -> Vec<&ToolSnapshot> {
    project
        .tools()
        .iter()
        .filter(|t| {
            project
                .operations()
                .iter()
                .any(|o| o.enabled && o.tool == Some(t.id))
        })
        .collect()
}

fn setup_facts(
    project: &Project,
    setup: &Setup,
    blank: Option<&Stock>,
    extent: Option<&PartExtent>,
    units: SheetUnits,
) -> Vec<(String, String)> {
    let part = setup
        .part
        .and_then(|id| project.models().iter().find(|m| m.id == id))
        .map_or_else(|| "none chosen".to_string(), ModelRef::label);
    let frame = WorkFrame::of_setup(&setup.frame);
    // An imported blank is named by the model it is read from, as the part
    // is, and then measured (SET-04).
    let stock = match (setup.stock.as_ref().and_then(StockSpec::model), blank) {
        (Some(id), measured) => {
            let named = project.models().iter().find(|m| m.id == id).map_or_else(
                || "a model the project no longer holds".to_owned(),
                ModelRef::label,
            );
            match measured {
                Some(stock) => format!("{named}, {}", describe_stock(stock, frame, units)),
                None => format!("{named} (it could not be read)"),
            }
        }
        (None, Some(stock)) => describe_stock(stock, frame, units),
        (None, None) => "none chosen".to_string(),
    };
    let mut facts = vec![
        ("Part".to_string(), part),
        ("Stock".to_string(), stock),
        (
            "Stock material".to_string(),
            setup
                .material
                .clone()
                .unwrap_or_else(|| "none chosen".to_string()),
        ),
        (
            "Work offset".to_string(),
            work_offset_text(
                setup.frame.work_offset.register,
                setup.frame.work_offset.x.0,
                units,
            ),
        ),
        (
            "Part offset".to_string(),
            format!(
                "part moved {} along the rotary axis from where its placement puts it",
                units.entered(setup.frame.part_offset.0)
            ),
        ),
    ];
    if let Some(c) = setup.clearance {
        facts.push((
            "Clearance".to_string(),
            format!(
                "radius {}, safe Z {}",
                units.entered(c.radius.0),
                units.entered(c.safe_z.0)
            ),
        ));
    }
    // The clearance the program uses and the minimum it is checked against,
    // only when the setup sets either rule, so an older sheet is unchanged
    // (decision record 0495).
    if !setup.clearance_rules.is_default()
        && let Some(machine) = project.machine()
    {
        let e = crate::setup::effective_clearance(machine, setup, blank, extent.map(|p| &p.bounds));
        if let Some((minimum, source)) = e.minimum {
            facts.push((
                "Minimum clearance".to_string(),
                format!("radius {} ({})", units.entered(minimum.0), source.name()),
            ));
        }
        if e.from_stock {
            // Bounding-box stock is measured from the part; without it the
            // stock's radius is not known, so no clearance is stated as the
            // one in use (CodeRabbit on #458).
            let in_use = |note: &str| {
                format!(
                    "radius {}, safe Z {} (Clearance from stock{note})",
                    units.entered(e.clearance.radius.0),
                    units.entered(e.clearance.safe_z.0)
                )
            };
            let value = match blank {
                // With no stock the clearance is the base and the minimum,
                // which are known (CodeRabbit on #495).
                None => in_use("; no stock is set"),
                Some(stock) if stock.radius(extent).is_some() => in_use(""),
                Some(_) => "not known: the stock's size comes from the part, whose extent is \
                            not available (Clearance from stock)"
                    .to_string(),
            };
            facts.push(("Clearance in use".to_string(), value));
        }
    }
    facts
}

fn tabs_heading(setup: &Setup) -> String {
    format!("Tabs: {}", setup.name)
}

/// The setup's grips and a count of its tabs, in plain words.
fn workholding_facts(
    setup: &Setup,
    blank: Option<&Stock>,
    workholding: &Workholding,
    part: Option<&PartExtent>,
    units: SheetUnits,
) -> Vec<(String, String)> {
    let stock_x = blank
        .and_then(|s| s.bounds(part))
        .map(|b| (b.min.x, b.max.x));
    let (start, end) = stock_x.map_or((None, None), |x| workholding.held_intervals(x));
    let held = |region: Option<HeldRegion>, span: Option<(f64, f64)>| match region {
        None => "none".to_string(),
        Some(region) => {
            let mut text = format!("{} of the stock", units.len(region.length.0));
            if let Some((lo, hi)) = span {
                let _ = write!(
                    text,
                    ", {}",
                    units.x_span(WorkFrame::of_setup(&setup.frame), lo, hi)
                );
            }
            match region.diameter {
                Some(d) => {
                    let _ = write!(text, ", at diameter {}", units.len(d.0));
                }
                None => text.push_str(", at the stock's own section"),
            }
            text
        }
    };
    let tabs = match workholding.tabs.len() {
        0 => "none".to_string(),
        n => format!("{n}, listed under {}", tabs_heading(setup)),
    };
    vec![
        (
            "Held at the start".to_string(),
            held(workholding.start, start),
        ),
        ("Held at the end".to_string(), held(workholding.end, end)),
        ("Tabs".to_string(), tabs),
    ]
}

/// One row of a setup's tab table.
fn tab_row(index: usize, tab: &Tab, frame: WorkFrame, units: SheetUnits) -> Vec<String> {
    let (shape, diameter) = match tab.shape {
        TabShape::Cylinder { diameter } => ("cylinder", units.cell(diameter.0)),
        TabShape::Frustum {
            start_diameter,
            end_diameter,
        } => (
            "frustum",
            format!(
                "{} to {}",
                units.cell(start_diameter.0),
                units.cell(end_diameter.0)
            ),
        ),
        _ => ("of a kind this sheet does not describe", "-".to_string()),
    };
    let layout = match tab.layout {
        TabLayout::OnAxis => "on the axis".to_string(),
        TabLayout::AroundAxis {
            count,
            start_angle,
            radial_offset,
        } => format!(
            "{count} around the axis, {} from it, the first at {} deg",
            units.len(radial_offset.0),
            plain(start_angle.0, 3)
        ),
        _ => "of a kind this sheet does not describe".to_string(),
    };
    let placed = match tab.auto {
        Some(end) => format!("automatically, at the {} of the part", end.name()),
        None => "by hand".to_string(),
    };
    vec![
        (index + 1).to_string(),
        units.x_cell(frame, tab.x_start.0),
        units.x_cell(frame, tab.x_start.0 + tab.length.0),
        shape.to_string(),
        diameter,
        layout,
        placed,
    ]
}

fn operation_row(
    project: &Project,
    registry: &Registry,
    index: usize,
    operation: &Operation,
    times: &BTreeMap<String, f64>,
    with_times: bool,
    units: SheetUnits,
) -> Vec<String> {
    let setup = project
        .setup(operation.setup)
        .map_or_else(String::new, |s| s.name.clone());
    let snapshot = operation
        .tool
        .and_then(|id| project.tools().iter().find(|t| t.id == id));
    let tool = snapshot.map_or_else(
        || "none".to_string(),
        |t| format!("T{} {}", t.controller.number, t.name),
    );
    let (rpm, speed_from) = match crate::requirements::spindle_speed(project, operation) {
        Some((speed, source)) => (plain(speed.0, 3), speed_source(project, operation, source)),
        None => ("-".to_string(), "none".to_string()),
    };
    let time = if with_times {
        times
            .get(&operation.id.to_string())
            .map_or_else(|| "-".to_string(), |s| clock(*s))
    } else {
        "-".to_string()
    };
    let tolerance = crate::form::parameter_form(project, registry, operation.id)
        .ok()
        .and_then(|form| {
            form.fields
                .into_iter()
                .find(|f| f.name == openchuck_path::params::names::TOLERANCE)
        })
        .and_then(|f| match f.value {
            // As set, not rounded: the sheet records the tolerance used.
            Some(openchuck_project::ParameterValue::Number(n)) => Some(tolerance_text(n, units)),
            // A whole number is stored without a decimal point (decision 0008).
            Some(openchuck_project::ParameterValue::Integer(i)) => {
                Some(tolerance_text(i as f64, units))
            }
            _ => None,
        })
        .unwrap_or_else(|| "-".to_string());
    vec![
        (index + 1).to_string(),
        operation.name.clone(),
        registry
            .get(&operation.strategy)
            .map_or_else(|_| operation.strategy.clone(), |s| s.label().to_string()),
        setup,
        tool,
        rpm,
        speed_from,
        tolerance,
        time,
    ]
}

/// A tolerance as set, not rounded. In inches it reads to five places, since
/// a tolerance of a few thousandths of a millimetre is a few hundred
/// thousandths of an inch, and it gives its millimetres as set.
fn tolerance_text(mm_value: f64, units: SheetUnits) -> String {
    match units {
        SheetUnits::Millimetres => format!("{mm_value} mm"),
        SheetUnits::Inches => {
            format!("{} in ({mm_value} mm)", plain(mm_value / MM_PER_INCH, 5))
        }
    }
}

/// Where a spindle speed came from, in plain words (decision 0196, OI-755).
fn speed_source(
    project: &Project,
    operation: &Operation,
    source: crate::requirements::SpindleSource,
) -> String {
    match source {
        crate::requirements::SpindleSource::Operation => "operation".to_string(),
        crate::requirements::SpindleSource::ToolData => {
            let material = crate::preset::material_of(project, operation).unwrap_or_default();
            format!("tool data: {material}")
        }
    }
}

/// HTML text escaping for element content.
fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            c if c.is_control() && c != '\n' => out.push(' '),
            c => out.push(c),
        }
    }
    out
}

const STYLE: &str = "<style>
:root { color-scheme: light; }
body { margin: 0; background: #fff; color: #111; font: 14px/1.45 system-ui, -apple-system, \"Segoe UI\", Helvetica, Arial, sans-serif; }
main { max-width: 960px; margin: 0 auto; padding: 24px 16px; }
h1 { font-size: 22px; margin: 0 0 16px; }
h2 { font-size: 16px; margin: 24px 0 8px; border-bottom: 1px solid #888; padding-bottom: 2px; }
dl { display: grid; grid-template-columns: max-content 1fr; gap: 2px 16px; margin: 0; }
dt { font-weight: 600; }
dd { margin: 0; overflow-wrap: anywhere; }
table { border-collapse: collapse; width: 100%; }
th, td { border: 1px solid #888; padding: 3px 6px; text-align: left; vertical-align: top; overflow-wrap: anywhere; }
th { background: #eee; }
section { break-inside: avoid; }
@media print { main { max-width: none; padding: 0; } body { font-size: 11px; } }
@page { size: A4; margin: 15mm; }
</style>
";

/// A minimal PDF writer for the sheet: A4 pages of fixed-width text in the
/// built-in Courier fonts. No fonts are embedded, nothing is compressed, and
/// the file holds no date or identifier, so the same sheet is the same bytes.
mod pdf {
    use std::fmt::Write as _;

    /// Characters per line: the printable width over the width of one glyph.
    pub const COLUMNS: usize = 100;
    const PAGE_WIDTH: f64 = 595.0;
    const PAGE_HEIGHT: f64 = 842.0;
    const MARGIN: f64 = 40.0;
    const BODY_SIZE: f64 = 8.5;
    const LEADING: f64 = 11.0;
    const LINES_PER_PAGE: usize = ((PAGE_HEIGHT - 2.0 * MARGIN - LEADING) / LEADING) as usize;

    #[derive(Debug, Clone, PartialEq)]
    pub struct Line {
        text: String,
        bold: bool,
        size: f64,
    }

    impl Line {
        pub fn blank() -> Self {
            Self::body("")
        }
        #[cfg(test)]
        pub fn text(&self) -> &str {
            &self.text
        }
        pub fn body(text: &str) -> Self {
            Self {
                text: text.to_string(),
                bold: false,
                size: BODY_SIZE,
            }
        }
        /// A heading, wrapped over as many lines as its width needs.
        pub fn heading(text: &str) -> Vec<Self> {
            Self::wrapped(text, COLUMNS * 3 / 4, 11.0)
        }
        /// The title, wrapped over as many lines as its width needs.
        pub fn title(text: &str) -> Vec<Self> {
            Self::wrapped(text, COLUMNS / 2, 14.0)
        }
        fn wrapped(text: &str, width: usize, size: f64) -> Vec<Self> {
            wrap(text, width)
                .into_iter()
                .map(|text| Self {
                    text,
                    bold: true,
                    size,
                })
                .collect()
        }
    }

    /// Splits `text` into lines of at most `width` characters at spaces,
    /// breaking a word that is longer than a line.
    pub fn wrap(text: &str, width: usize) -> Vec<String> {
        let width = width.max(1);
        let mut lines = Vec::new();
        let mut current = String::new();
        for word in text.split_whitespace() {
            let mut word: Vec<char> = word.chars().collect();
            loop {
                let used = current.chars().count();
                let gap = usize::from(used > 0);
                if used + gap + word.len() <= width {
                    if gap == 1 {
                        current.push(' ');
                    }
                    current.extend(word.iter());
                    break;
                }
                if used > 0 {
                    lines.push(std::mem::take(&mut current));
                    continue;
                }
                current.extend(word.drain(..width));
                lines.push(std::mem::take(&mut current));
            }
        }
        if !current.is_empty() || lines.is_empty() {
            lines.push(current);
        }
        lines
    }

    /// A table as text lines: columns as wide as their longest cell, the
    /// widest shrunk (and their cells wrapped) until the table fits.
    pub fn table(headers: &[String], rows: &[Vec<String>]) -> Vec<Line> {
        const GAP: usize = 2;
        let columns = headers.len();
        let mut widths: Vec<usize> = (0..columns)
            .map(|c| {
                std::iter::once(headers.get(c))
                    .chain(rows.iter().map(|r| r.get(c)))
                    .map(|cell| cell.map_or(0, |t| t.chars().count()))
                    .max()
                    .unwrap_or(0)
                    .max(1)
            })
            .collect();
        let total = |w: &[usize]| w.iter().sum::<usize>() + GAP * columns.saturating_sub(1);
        // Shrink the widest column first. A column keeps the width of its
        // longest word while any other can still shrink, so a cell breaks
        // between words, not inside one (OI-842); only a table that cannot
        // otherwise fit cuts words, down to a few characters.
        let longest_word = |c: usize| {
            std::iter::once(headers.get(c))
                .chain(rows.iter().map(|r| r.get(c)))
                .flatten()
                .flat_map(|t| t.split_whitespace())
                .map(|w| w.chars().count())
                .max()
                .unwrap_or(1)
        };
        let floors: Vec<usize> = (0..columns).map(longest_word).collect();
        for use_words in [true, false] {
            while total(&widths) > COLUMNS {
                let Some((widest, _)) = widths
                    .iter()
                    .enumerate()
                    .filter(|(i, w)| {
                        **w > if use_words {
                            floors.get(*i).copied().unwrap_or(6)
                        } else {
                            6
                        }
                    })
                    .max_by_key(|(i, w)| (**w, std::cmp::Reverse(*i)))
                else {
                    break;
                };
                if let Some(w) = widths.get_mut(widest) {
                    *w -= 1;
                }
            }
        }
        let render = |cells: &[String]| -> Vec<Line> {
            let wrapped: Vec<Vec<String>> = (0..columns)
                .zip(&widths)
                .map(|(c, w)| wrap(cells.get(c).map_or("", String::as_str), *w))
                .collect();
            let height = wrapped.iter().map(Vec::len).max().unwrap_or(1);
            (0..height)
                .map(|i| {
                    let mut text = String::new();
                    for (c, cell) in wrapped.iter().enumerate() {
                        let part = cell.get(i).map_or("", String::as_str);
                        if c + 1 < columns {
                            let w = widths.get(c).copied().unwrap_or(0);
                            let _ = write!(text, "{part:<w$}{:GAP$}", "");
                        } else {
                            text.push_str(part);
                        }
                    }
                    Line::body(text.trim_end())
                })
                .collect()
        };
        let mut lines = render(headers);
        for line in &mut lines {
            line.bold = true;
        }
        let rule: usize = total(&widths).min(COLUMNS);
        lines.push(Line::body(&"-".repeat(rule)));
        for row in rows {
            lines.extend(render(row));
        }
        lines
    }

    fn ascii(text: &str) -> String {
        let mut out = String::with_capacity(text.len());
        for c in text.chars() {
            match c {
                '\\' | '(' | ')' => {
                    out.push('\\');
                    out.push(c);
                }
                c if c.is_ascii() && !c.is_ascii_control() => out.push(c),
                c if c.is_control() => out.push(' '),
                _ => out.push('?'),
            }
        }
        out
    }

    /// Writes `lines` as pages of a PDF 1.4 file.
    pub fn render(title: &str, lines: &[Line]) -> Vec<u8> {
        let pages: Vec<&[Line]> = if lines.is_empty() {
            vec![&[]]
        } else {
            lines.chunks(LINES_PER_PAGE).collect()
        };
        // Objects: 1 catalog, 2 pages, 3 and 4 fonts, 5 info, then a page and
        // its content stream for each page.
        let first_page = 6;
        let mut objects: Vec<String> = Vec::new();
        objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
        let kids: Vec<String> = (0..pages.len())
            .map(|i| format!("{} 0 R", first_page + 2 * i))
            .collect();
        objects.push(format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            kids.join(" "),
            pages.len()
        ));
        objects.push(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Courier /Encoding /WinAnsiEncoding >>"
                .to_string(),
        );
        objects.push(
            "<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold /Encoding /WinAnsiEncoding >>"
                .to_string(),
        );
        objects.push(format!(
            "<< /Title ({}) /Producer (OpenChuckCAM) >>",
            ascii(title)
        ));
        let count = pages.len();
        for (n, page) in pages.iter().enumerate() {
            let content_id = first_page + 2 * n + 1;
            objects.push(format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {PAGE_WIDTH} {PAGE_HEIGHT}] \
                 /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_id} 0 R >>"
            ));
            let mut stream = String::new();
            let mut y = PAGE_HEIGHT - MARGIN - BODY_SIZE;
            for line in *page {
                if !line.text.is_empty() {
                    let font = if line.bold { "F2" } else { "F1" };
                    let _ = writeln!(
                        stream,
                        "BT /{font} {} Tf {MARGIN} {y:.2} Td ({}) Tj ET",
                        line.size,
                        ascii(&line.text)
                    );
                }
                y -= LEADING;
            }
            let _ = writeln!(
                stream,
                "BT /F1 {BODY_SIZE} Tf {MARGIN} {:.2} Td (Page {} of {count}) Tj ET",
                MARGIN / 2.0,
                n + 1
            );
            objects.push(format!(
                "<< /Length {} >>\nstream\n{stream}endstream",
                stream.len()
            ));
        }
        let mut out = String::from("%PDF-1.4\n");
        let mut offsets = Vec::new();
        for (i, body) in objects.iter().enumerate() {
            offsets.push(out.len());
            let _ = write!(out, "{} 0 obj\n{body}\nendobj\n", i + 1);
        }
        let xref = out.len();
        let _ = writeln!(out, "xref\n0 {}", objects.len() + 1);
        out.push_str("0000000000 65535 f \n");
        for offset in &offsets {
            let _ = writeln!(out, "{offset:010} 00000 n ");
        }
        let _ = write!(
            out,
            "trailer\n<< /Size {} /Root 1 0 R /Info 5 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        );
        out.into_bytes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn req_gc_12_req_op_21_tabs_around_the_axis_say_how_many_where_and_how_far() {
        let tab = Tab {
            x_start: openchuck_types::units::Millimetres(2.0),
            length: openchuck_types::units::Millimetres(1.5),
            shape: TabShape::Cylinder {
                diameter: openchuck_types::units::Millimetres(3.0),
            },
            layout: TabLayout::AroundAxis {
                count: 3,
                start_angle: openchuck_types::units::Degrees(30.0),
                radial_offset: openchuck_types::units::Millimetres(6.0),
            },
            auto: None,
        };
        assert_eq!(
            tab_row(1, &tab, WorkFrame::default(), SheetUnits::Millimetres),
            [
                "2",
                "2.000",
                "3.500",
                "cylinder",
                "3",
                "3 around the axis, 6 mm from it, the first at 30 deg",
                "by hand"
            ]
        );
    }

    /// Decision 0699, WF-2a: the sheet is read at the machine, so the stock,
    /// the grips and the tabs give X from the setup's work zero; the work zero
    /// itself is said to be measured from the rotary reference point.
    #[test]
    fn req_ui_12_req_gc_12_the_sheet_gives_stock_grips_and_tabs_from_the_work_zero() {
        let frame = WorkFrame::new(10.0);
        let cylinder = Stock::Cylinder {
            diameter: openchuck_types::units::Millimetres(20.0),
            length: openchuck_types::units::Millimetres(50.0),
            x_start: openchuck_types::units::Millimetres(4.0),
        };
        assert_eq!(
            describe_stock(&cylinder, frame, SheetUnits::Millimetres),
            "cylinder, diameter 20 mm, length 50 mm, from X -6.000 mm"
        );
        let tab = Tab {
            x_start: openchuck_types::units::Millimetres(12.0),
            length: openchuck_types::units::Millimetres(3.0),
            shape: TabShape::Cylinder {
                diameter: openchuck_types::units::Millimetres(4.0),
            },
            layout: TabLayout::OnAxis,
            auto: None,
        };
        let row = tab_row(0, &tab, frame, SheetUnits::Millimetres);
        assert_eq!(&row[1..3], ["2.000", "5.000"]);
        assert_eq!(
            work_offset_text(
                openchuck_types::setup::WorkOffsetRegister::G54,
                10.0,
                SheetUnits::Millimetres
            ),
            "G54, work zero 10 mm from the rotary reference point, on the rotary axis"
        );
    }

    #[test]
    fn req_gc_12_the_generation_time_is_iso_8601_in_utc() {
        assert_eq!(iso8601_utc(at(0)), "1970-01-01T00:00:00Z");
        assert_eq!(iso8601_utc(at(951_827_696)), "2000-02-29T12:34:56Z");
        assert_eq!(iso8601_utc(at(1_792_575_005)), "2026-10-21T09:30:05Z");
        assert_eq!(iso8601_utc(at(4_102_444_799)), "2099-12-31T23:59:59Z");
        // A time before 1970 reads as 1970 rather than failing (NFR-07).
        assert_eq!(
            iso8601_utc(UNIX_EPOCH - Duration::from_secs(5)),
            "1970-01-01T00:00:00Z"
        );
    }

    /// A narrow table wraps a cell at its spaces only: no column shrinks below
    /// its longest word, so a strategy name is never cut inside a word
    /// (OI-842; GC-12).
    #[test]
    fn req_gc_12_a_table_breaks_lines_only_between_words() {
        let mut headers: Vec<String> = vec!["Operation".into(), "Strategy".into()];
        let mut row: Vec<String> = vec![
            "Finish the blade surfaces".into(),
            "Helical finishing".into(),
        ];
        // Many wide cells, so the table is over the line width.
        for i in 0..8 {
            headers.push(format!("Column {i}"));
            row.push("a b c d e f g h".into());
        }
        let rows = vec![row];
        let lines = pdf::table(&headers, &rows);
        let text: Vec<&str> = lines.iter().map(pdf::Line::text).collect();
        let all = text.join("\n");
        for word in ["Helical", "finishing", "Operation", "surfaces"] {
            assert!(all.contains(word), "{word} was cut:\n{all}");
        }
        assert!(text.iter().all(|l| l.chars().count() <= pdf::COLUMNS));
        // The same table gives the same lines (GC-07).
        assert_eq!(lines, pdf::table(&headers, &rows));
    }

    #[test]
    fn req_gc_12_the_clocks_read_the_time_they_are_given() {
        assert_eq!(FixedClock(at(7)).now(), at(7));
        assert!(SystemClock.now() > at(1_700_000_000));
    }

    /// Issue 309: each step says whether the program changes tool before it;
    /// a step without a tool shows a dash.
    #[test]
    fn req_gc_12_the_operations_table_marks_each_tool_change() {
        use crate::output_names::ProgramStep;
        let step = |no: usize, tool: Option<u32>, name: Option<&str>, change: bool| ProgramStep {
            operation_number: no,
            operation: format!("Op {no}"),
            tool_number: tool,
            tool: name.map(str::to_owned),
            tool_change: change,
        };
        let file = ProgramFile {
            posted_name: "01-a.nc".into(),
            name: "a.nc".into(),
            setup_number: 2,
            setup: "Side".into(),
            steps: vec![
                step(1, Some(3), Some("6 mm flat"), true),
                step(2, Some(3), Some("6 mm flat"), false),
                step(3, Some(4), None, true),
                step(4, None, None, false),
            ],
        };
        let sheet = SetupSheet {
            units: SheetUnits::Millimetres,
            title: "t".into(),
            sections: vec![SheetSection {
                heading: "Notes".into(),
                body: SheetBody::Text("n".into()),
            }],
        }
        .with_program_files(&[(&file, b"x")]);
        let headings: Vec<&str> = sheet.sections.iter().map(|s| s.heading.as_str()).collect();
        assert_eq!(
            headings,
            [
                "Program files",
                "File 1: a.nc",
                "File 1: operations in order",
                "Notes"
            ]
        );
        assert!(sheet.to_html().contains("<dt>Size</dt><dd>1 byte</dd>"));
        let SheetBody::Table { rows, .. } = &sheet.sections[2].body else {
            panic!("a table")
        };
        let cells: Vec<(&str, &str)> = rows
            .iter()
            .map(|r| (r[3].as_str(), r[4].as_str()))
            .collect();
        assert_eq!(
            cells,
            [
                ("T3 6 mm flat", "Change to T3"),
                ("T3 6 mm flat", "No change"),
                ("T4", "Change to T4"),
                ("-", "No change"),
            ]
        );
        assert!(
            matches!(&sheet.sections[0].body, SheetBody::Text(t) if t.starts_with("One program file was"))
        );
    }

    /// The setup sheet names the minimum clearance and the clearance in use
    /// only when the setup sets a clearance rule, so an older project's
    /// sheet is unchanged (decision 0495; GC-12, GC-07).
    #[test]
    fn req_gc_12_req_set_06_the_sheet_gives_the_clearance_in_use_only_with_rules() {
        use openchuck_types::setup::ClearanceRules;
        use openchuck_types::units::Millimetres;
        let mut project = Project::new("sheet");
        let mut machine = openchuck_types::machine::MachineProfile::example_x_rotary();
        machine.min_clearance_radius = Some(Millimetres(45.0));
        project.set_machine(Some(machine)).unwrap();
        let mut setup = Setup::new(openchuck_project::id::SetupId::from_u128(1), "S");
        setup.stock = Some(StockSpec::shape(openchuck_types::stock::Stock::Cylinder {
            diameter: Millimetres(100.0),
            length: Millimetres(20.0),
            x_start: Millimetres(0.0),
        }));
        let names = |facts: Vec<(String, String)>| -> Vec<String> {
            facts.into_iter().map(|(name, _)| name).collect()
        };
        let plain = names(setup_facts(
            &project,
            &setup,
            setup.stock.as_ref().and_then(StockSpec::as_shape),
            None,
            SheetUnits::Millimetres,
        ));
        assert!(!plain.iter().any(|n| n.contains("lear")), "{plain:?}");
        setup.clearance_rules = ClearanceRules {
            min_radius: None,
            from_stock: Some(Millimetres(5.0)),
        };
        let facts = setup_facts(
            &project,
            &setup,
            setup.stock.as_ref().and_then(StockSpec::as_shape),
            None,
            SheetUnits::Millimetres,
        );
        let get = |name: &str| {
            facts
                .iter()
                .find(|(n, _)| n == name)
                .map(|(_, v)| v.clone())
                .unwrap()
        };
        assert_eq!(get("Minimum clearance"), "radius 45 mm (from the machine)");
        assert_eq!(
            get("Clearance in use"),
            "radius 55 mm, safe Z 55 mm (Clearance from stock)"
        );
        // Bounding-box stock with no part to measure: the clearance in use is
        // not known, and the sheet does not state the base one as in use.
        setup.stock = Some(StockSpec::shape(
            openchuck_types::stock::Stock::OffsetBoundingBox {
                offset: Millimetres(1.0),
            },
        ));
        let facts = setup_facts(
            &project,
            &setup,
            setup.stock.as_ref().and_then(StockSpec::as_shape),
            None,
            SheetUnits::Millimetres,
        );
        let in_use = &facts
            .iter()
            .find(|(n, _)| n == "Clearance in use")
            .unwrap()
            .1;
        assert!(in_use.starts_with("not known"), "{in_use}");
        // No stock: the base clearance and the minimum are known and given,
        // saying that no stock is set.
        setup.stock = None;
        let facts = setup_facts(
            &project,
            &setup,
            setup.stock.as_ref().and_then(StockSpec::as_shape),
            None,
            SheetUnits::Millimetres,
        );
        let in_use = &facts
            .iter()
            .find(|(n, _)| n == "Clearance in use")
            .unwrap()
            .1;
        assert_eq!(
            in_use,
            "radius 45 mm, safe Z 50 mm (Clearance from stock; no stock is set)"
        );
    }

    /// GC-12, UI-18, decision 0737 item 7: a value entered at the machine
    /// gives its millimetres in brackets on an inch sheet, and a length that
    /// is not entered there gives only inches. A millimetre sheet is as it
    /// always was.
    #[test]
    fn req_gc_12_req_ui_18_an_inch_sheet_gives_entered_values_with_their_millimetres() {
        let inches = SheetUnits::Inches;
        assert_eq!(inches.entered(19.05), "0.7500 in (19.050 mm)");
        assert_eq!(inches.len(19.05), "0.7500 in");
        assert_eq!(inches.len(-0.0001), "0.0000 in", "never -0.0000");
        let millimetres = SheetUnits::Millimetres;
        assert_eq!(millimetres.entered(19.05), "19.05 mm");
        assert_eq!(millimetres.len(4.0), "4 mm");
        assert_eq!(inches.heading("Dia"), "Dia");
        assert_eq!(millimetres.heading("Dia"), "Dia mm");
        assert_eq!(inches.feed(1500.0), "59.06 in/min (1500 mm/min)");
        assert_eq!(millimetres.feed(1500.0), "1500 mm/min");
        assert_eq!(
            work_offset_text(
                openchuck_types::setup::WorkOffsetRegister::G54,
                19.05,
                inches
            ),
            "G54, work zero 0.7500 in (19.050 mm) from the rotary reference point, \
             on the rotary axis"
        );
    }

    /// GC-12, UI-18: the unit is read from the command line's and the
    /// settings' spelling.
    #[test]
    fn req_gc_12_req_ui_18_the_sheet_unit_reads_mm_or_in() {
        assert_eq!(SheetUnits::from_text("mm"), Some(SheetUnits::Millimetres));
        assert_eq!(SheetUnits::from_text(" IN "), Some(SheetUnits::Inches));
        assert_eq!(SheetUnits::from_text("cm"), None);
        for units in [SheetUnits::Millimetres, SheetUnits::Inches] {
            assert_eq!(SheetUnits::from_text(units.as_str()), Some(units));
        }
    }

    /// GC-12, UI-18: stock, tabs and tolerance in inches.
    #[test]
    fn req_gc_12_req_ui_18_stock_tabs_and_tolerance_read_in_inches() {
        use openchuck_types::units::Millimetres;
        let inches = SheetUnits::Inches;
        let frame = WorkFrame::new(10.0);
        let cylinder = Stock::Cylinder {
            diameter: Millimetres(25.4),
            length: Millimetres(50.8),
            x_start: Millimetres(12.7),
        };
        assert_eq!(
            describe_stock(&cylinder, frame, inches),
            "cylinder, diameter 1.0000 in (25.400 mm), length 2.0000 in (50.800 mm), \
             from X 0.1063 in (X 2.700 mm)"
        );
        assert_eq!(
            describe_stock(
                &Stock::OffsetBoundingBox {
                    offset: Millimetres(2.54)
                },
                frame,
                inches
            ),
            "the part's bounding box grown by 0.1000 in (2.540 mm) all round"
        );
        assert_eq!(tolerance_text(0.01, inches), "0.00039 in (0.01 mm)");
        assert_eq!(tolerance_text(0.01, SheetUnits::Millimetres), "0.01 mm");
        let tab = Tab {
            x_start: Millimetres(12.7),
            length: Millimetres(2.54),
            shape: TabShape::Cylinder {
                diameter: Millimetres(6.35),
            },
            layout: TabLayout::AroundAxis {
                count: 2,
                start_angle: openchuck_types::units::Degrees(0.0),
                radial_offset: Millimetres(1.27),
            },
            auto: None,
        };
        let row = tab_row(0, &tab, frame, inches);
        assert_eq!(row[1], "0.1063 in");
        assert_eq!(row[2], "0.2063 in");
        assert_eq!(row[4], "0.2500 in (6.350 mm)");
        assert_eq!(
            row[5],
            "2 around the axis, 0.0500 in from it, the first at 0 deg"
        );
    }
}
