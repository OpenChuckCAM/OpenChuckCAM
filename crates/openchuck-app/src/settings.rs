// SPDX-License-Identifier: AGPL-3.0-or-later
//! Per-user settings on the computer, never in the project (UI-15;
//! specification section 13; slice 22 lane X2, decision record 0117).
//!
//! They live in the `[interface]` table of the same `settings.toml` as the
//! export acknowledgements ([`crate::Acknowledgements`]), in the application's
//! configuration folder (decision record 0029 item 15). This module reads and
//! writes only that table and keeps the rest of the file as it was.
//!
//! A missing file gives the defaults. A file or a table that cannot be read
//! gives the defaults and a sentence for the user, never a crash (NFR-07); a
//! value out of range is brought into range.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde::{Deserialize, Serialize};

use crate::acknowledgement::SETTINGS_FILE;
use crate::error::AppError;
use crate::output_names::FileNameTemplates;
use crate::recent::RecentProject;
use crate::tool_library::ToolLibraryView;

/// The table of `settings.toml` this module owns.
const TABLE: &str = "interface";

/// The interface scale at first start (OI-166, reopened by decision 0148).
pub const DEFAULT_SCALE: f32 = 1.0;
/// The smallest and largest interface scale (specification section 16,
/// NFR-15).
pub const SCALE_RANGE: (f32, f32) = (0.8, 2.0);
/// The smallest and largest window side kept, in logical pixels; a size
/// outside is forgotten.
pub const WINDOW_RANGE: (f32, f32) = (320.0, 16_384.0);
/// How many recent projects are kept.
pub const RECENT_KEPT: usize = 10;

/// The interface's theme (specification section 14.2). The light theme is
/// UI-20, P2; it is stored so that choosing it later needs no new file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ThemeChoice {
    /// The default.
    #[default]
    Dark,
    /// Light panels; the view stays dark.
    Light,
}

/// A side panel's or the dock's size and whether it is collapsed.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct PanelLayout {
    /// The width of a side panel or the height of the dock, in logical
    /// pixels at 100% scale.
    pub size: f32,
    /// Whether it is collapsed to its rail.
    pub collapsed: bool,
}

impl PanelLayout {
    const fn new(size: f32) -> Self {
        Self {
            size,
            collapsed: false,
        }
    }

    fn clamped(self, range: (f32, f32), default: f32) -> Self {
        Self {
            size: if self.size.is_finite() {
                self.size.clamp(range.0, range.1)
            } else {
                default
            },
            collapsed: self.collapsed,
        }
    }
}

impl Default for PanelLayout {
    fn default() -> Self {
        Self::new(0.0)
    }
}

/// How the window is shown when its size is seen (UI-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowState {
    /// A window the user sized.
    Normal,
    /// Maximised on its screen.
    Maximised,
    /// Minimised: nothing about it is kept.
    Minimised,
    /// Full screen: nothing about it is kept.
    Fullscreen,
}

/// How the window opens (UI-15, UI-16; specification section 3, "Opening
/// the window"). Its position is never kept: a normal window opens centred.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum WindowStart {
    /// Maximised, as on the first start or when it was closed maximised;
    /// `restore` is the normal size it goes back to, centred.
    Maximised {
        /// The normal size kept, if any.
        restore: Option<[f32; 2]>,
    },
    /// A window of this size, centred on the screen.
    Centred([f32; 2]),
}

/// The defaults and ranges of the window's regions (specification section 3),
/// as (default, smallest, largest).
pub mod region {
    /// The project panel's width.
    pub const PROJECT: (f32, f32, f32) = (264.0, 200.0, 400.0);
    /// The inspector's width.
    pub const INSPECTOR: (f32, f32, f32) = (340.0, 280.0, 520.0);
    /// The dock's height; its largest is half the window, which the front
    /// end applies.
    pub const DOCK: (f32, f32, f32) = (260.0, 120.0, 2000.0);
}

/// The Simulate step's choices one user keeps (decision records 0168 and
/// 0169). A settings file written before a field existed reads it as its
/// default: the table is additive and the file has no version number.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SimulateSettings {
    /// Opaque cut stock; false retains the translucent default (issue 300).
    pub cut_part_solid: bool,
    /// "Turn part with A": the tool stands upright and the part turns, as on
    /// the machine (SIM-02). On by default, also for projects made before
    /// it was (issue 203).
    pub turn_part_with_a: bool,
    /// The view's "Model" tick box (issue 204).
    pub show_model: bool,
    /// The view's "Cut part" tick box, the simulated stock (issue 204). The
    /// only one ticked by default.
    pub show_cut_part: bool,
    /// The view's "Toolpath" tick box (issue 204).
    pub show_toolpath: bool,
    /// "Hide path outside window" on the playback bar (issue 205): off, so
    /// the rest of the path is drawn faintly.
    pub hide_outside_window: bool,
    /// Whether a new project skips the stock simulation (issue 214); each
    /// project then keeps its own choice.
    pub skip_stock_simulation: bool,
    /// The most memory playback's checkpoints may hold, in MB of 2^20
    /// bytes: [`PLAYBACK_MEMORY_MB`] steps (decision record 0322, the
    /// owner's decision D1 on issue #382).
    pub playback_memory_mb: u32,
    /// "Generate playback information with toolpath generation" (decision
    /// record 0333, the owner's decision D2): keep playback's checkpoints
    /// while simulating, so the cut part plays at once. Unset, the
    /// computer's default applies: on with 16 GB of memory or more.
    pub playback_with_generation: Option<bool>,
    /// "Prepare deviation data in the background" (the owner's decision of
    /// 26 Nov 2026, issues #454 and #538): after a simulating run, while
    /// nothing else runs, the final cut part's colours are made on one
    /// thread, so they show at once when colours are turned on. Unset, the
    /// computer's default applies: on with 16 GB of memory or more, as for
    /// `playback_with_generation`.
    pub deviation_in_background: Option<bool>,
    /// "Memory for deviation data", in MB of 2^20 bytes: what the deviation
    /// points A and B may keep in all (decision 0747); [`DEVIATION_MEMORY_MB`]
    /// steps. Past it they keep only their samples.
    pub deviation_memory_mb: u32,
}

/// The memory for deviation data, MB of 2^20 bytes: the least, the default,
/// the most and the step.
pub const DEVIATION_MEMORY_MB: (u32, u32, u32, u32) = (128, 1024, 8192, 128);

/// The memory for playback checkpoints, MB of 2^20 bytes: the least, the
/// default, the most and the step.
pub const PLAYBACK_MEMORY_MB: (u32, u32, u32, u32) = (256, 1536, 8192, 256);

impl Default for SimulateSettings {
    fn default() -> Self {
        Self {
            cut_part_solid: false,
            turn_part_with_a: true,
            show_model: false,
            show_cut_part: true,
            show_toolpath: false,
            hide_outside_window: false,
            skip_stock_simulation: false,
            playback_memory_mb: PLAYBACK_MEMORY_MB.1,
            playback_with_generation: None,
            deviation_in_background: None,
            deviation_memory_mb: DEVIATION_MEMORY_MB.1,
        }
    }
}

impl SimulateSettings {
    /// The settings with at least one of the view's tick boxes on: a file
    /// with none gives "Cut part", so the view is never empty (issue 204).
    /// The playback memory is brought to the nearest allowed step.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        if !(self.show_model || self.show_cut_part || self.show_toolpath) {
            self.show_cut_part = true;
        }
        let (least, _, most, step) = PLAYBACK_MEMORY_MB;
        let steps = (self.playback_memory_mb.saturating_add(step / 2) / step).max(1);
        self.playback_memory_mb = steps.saturating_mul(step).clamp(least, most);
        let (least, _, most, step) = DEVIATION_MEMORY_MB;
        let steps = (self.deviation_memory_mb.saturating_add(step / 2) / step).max(1);
        self.deviation_memory_mb = steps.saturating_mul(step).clamp(least, most);
        self
    }
}

/// What one user keeps on one computer (specification section 13).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct UserSettings {
    /// The interface scale, 0.8 to 2.0.
    pub scale: f32,
    /// The theme.
    pub theme: ThemeChoice,
    /// How lengths and feeds are shown and typed: "mm" or "in" (UI-18;
    /// decision 0737). Values are stored in millimetres whatever this
    /// says (NFR-05); anything else reads as "mm".
    pub units: String,
    /// The window's normal (not maximised) size in logical pixels, when it
    /// has been opened before.
    pub window: Option<[f32; 2]>,
    /// Whether the window was maximised when last seen; it opens maximised
    /// again (UI-15, UI-16). A file written before the field existed reads
    /// it as not maximised.
    pub maximised: bool,
    /// The project panel.
    pub project_panel: PanelLayout,
    /// The inspector.
    pub inspector: PanelLayout,
    /// The dock.
    pub dock: PanelLayout,
    /// Project folders opened, newest first, each with when it was last
    /// opened (UI-15, UI-23). A folder that is gone stays until the user
    /// removes it (decision 0735 item 2).
    pub recent: Vec<RecentProject>,
    /// The inspector sections that are open, by kind of item ("setup",
    /// "operation").
    pub open_sections: BTreeMap<String, Vec<String>>,
    /// Whether the user's actions are recorded in the diagnostic log
    /// (NFR-18). On unless the user turns it off. A settings file written
    /// before this field existed reads as on: the field is additive and the
    /// file has no version number.
    pub record_actions: bool,
    /// Periodic recovery checkpoint interval, in whole minutes (PRJ-08).
    /// The independent interim checkpoint uses the fixed 15-second debounce.
    pub checkpoint_minutes: u16,
    /// Whether the project is saved automatically (PRJ-08; decision
    /// 0738): the title bar's switch, off by default, for every
    /// project. A file written before the field existed reads as off.
    pub auto_save: bool,
    /// How often auto-save saves while there are changes, in whole minutes
    /// from 1 to 30 (`autosave::MINUTES`).
    pub auto_save_minutes: u16,
    /// The Simulate step's choices.
    pub simulate: SimulateSettings,
    /// The tool library's folded groups and size filter (decision record
    /// 0199; issues 192 and 193). A file written before the field existed
    /// reads it as unfolded with no filter.
    pub tool_library: ToolLibraryView,
    /// The program file and setup sheet name templates (issues 308 and 310;
    /// decision record 0267), remembered across projects. A file written
    /// before the field existed reads the defaults, which give the names
    /// written before templates existed.
    pub file_names: FileNameTemplates,
    /// Which kinds of toolpath move the view draws (issue #789; decision
    /// record 0693, the owner's answer P3 A), remembered across
    /// projects. A file written before the field existed shows every kind.
    pub path_moves: crate::pathview::ShownMoves,
    /// Which kinds of Facing label the view draws (issue #881; decision
    /// decision 0702), remembered across projects. A file written before
    /// the field existed shows every kind.
    pub facing_labels: crate::facing_labels::ShownFacingLabels,
    /// "Memory a toolpath job may use": the share of the computer's memory
    /// one toolpath job may hold, percent, 10 to 90 in steps of 5 (issue
    /// #847; [`crate::memory`]). A file written before the field existed
    /// reads half.
    pub job_memory_percent: u8,
}

impl Default for UserSettings {
    fn default() -> Self {
        Self {
            scale: DEFAULT_SCALE,
            theme: ThemeChoice::Dark,
            units: "mm".to_owned(),
            window: None,
            maximised: false,
            project_panel: PanelLayout::new(region::PROJECT.0),
            inspector: PanelLayout::new(region::INSPECTOR.0),
            dock: PanelLayout::new(region::DOCK.0),
            recent: Vec::new(),
            open_sections: BTreeMap::new(),
            record_actions: true,
            checkpoint_minutes: 3,
            auto_save: false,
            auto_save_minutes: crate::autosave::MINUTES.1,
            simulate: SimulateSettings::default(),
            tool_library: ToolLibraryView::default(),
            file_names: FileNameTemplates::default(),
            path_moves: crate::pathview::ShownMoves::default(),
            facing_labels: crate::facing_labels::ShownFacingLabels::ALL,
            job_memory_percent: crate::memory::JOB_MEMORY_PERCENT.1,
        }
    }
}

impl UserSettings {
    /// The settings with every value in its range.
    #[must_use]
    pub fn clamped(mut self) -> Self {
        let d = Self::default();
        self.scale = if self.scale.is_finite() {
            self.scale.clamp(SCALE_RANGE.0, SCALE_RANGE.1)
        } else {
            d.scale
        };
        self.units = if self.units.trim().eq_ignore_ascii_case("in") {
            "in".to_owned()
        } else {
            "mm".to_owned()
        };
        self.checkpoint_minutes = self.checkpoint_minutes.clamp(1, 15);
        self.auto_save_minutes = self
            .auto_save_minutes
            .clamp(crate::autosave::MINUTES.0, crate::autosave::MINUTES.2);
        let range = |r: (f32, f32, f32)| (r.1, r.2);
        self.project_panel = self
            .project_panel
            .clamped(range(region::PROJECT), region::PROJECT.0);
        self.inspector = self
            .inspector
            .clamped(range(region::INSPECTOR), region::INSPECTOR.0);
        self.dock = self.dock.clamped(range(region::DOCK), region::DOCK.0);
        self.recent.truncate(RECENT_KEPT);
        self.simulate = self.simulate.clamped();
        self.file_names = self.file_names.clamped();
        self.job_memory_percent = crate::memory::clamp_percent(self.job_memory_percent);
        self.window = self
            .window
            .filter(|[w, h]| window_side(*w) && window_side(*h));
        self
    }

    /// Notes the window as it is now, in logical pixels, and says whether
    /// anything kept changed (UI-15). A maximised window keeps its normal
    /// size; a minimised or full-screen one, or a size out of range, changes
    /// nothing.
    pub fn window_seen(&mut self, size: [f32; 2], state: WindowState) -> bool {
        let before = (self.window, self.maximised);
        match state {
            WindowState::Normal if size.iter().all(|s| window_side(*s)) => {
                self.window = Some(size);
                self.maximised = false;
            }
            WindowState::Maximised => self.maximised = true,
            WindowState::Normal | WindowState::Minimised | WindowState::Fullscreen => {}
        }
        before != (self.window, self.maximised)
    }

    /// How the window opens: maximised the first time and when it was
    /// closed maximised, otherwise centred at its normal size (UI-15, UI-16).
    #[must_use]
    pub fn window_start(&self) -> WindowStart {
        match self.window {
            Some(size) if !self.maximised => WindowStart::Centred(size),
            restore => WindowStart::Maximised { restore },
        }
    }

    /// Puts `folder` first in the recent projects, once, opened at `at`.
    pub fn opened(&mut self, folder: &Path, at: SystemTime) {
        let folder = std::fs::canonicalize(folder).unwrap_or_else(|_| folder.to_path_buf());
        self.recent.retain(|p| p.folder != folder);
        self.recent.insert(0, RecentProject::new(folder, at));
        self.recent.truncate(RECENT_KEPT);
    }

    /// The recent project folders, newest first.
    pub fn recent_folders(&self) -> Vec<PathBuf> {
        self.recent.iter().map(|p| p.folder.clone()).collect()
    }

    /// Takes `folder` out of the recent projects, with where it was, so it
    /// can be put back ([`UserSettings::restore_recent`]). The project
    /// itself is not touched.
    pub fn remove_recent(&mut self, folder: &Path) -> Option<(usize, RecentProject)> {
        let at = self.recent.iter().position(|p| p.folder == folder)?;
        Some((at, self.recent.remove(at)))
    }

    /// Puts back entries taken out, each at the place it had, unless the
    /// folder has been listed again since; the list stays within
    /// [`RECENT_KEPT`].
    pub fn restore_recent(&mut self, removed: Vec<(usize, RecentProject)>) {
        for (at, entry) in removed {
            if self.recent.iter().any(|p| p.folder == entry.folder) {
                continue;
            }
            let at = at.min(self.recent.len());
            self.recent.insert(at, entry);
        }
        self.recent.truncate(RECENT_KEPT);
    }

    /// Replaces the entry for `from`, whose folder is gone, by the project
    /// opened at `to` (Locate…; decision 0735 item 2): `to`
    /// is first in the list and `from` is no longer in it.
    pub fn relocated(&mut self, from: &Path, to: &Path, at: SystemTime) {
        self.recent.retain(|p| p.folder != from);
        self.opened(to, at);
    }

    /// Takes every recent project out, in order, so the list can be put
    /// back with [`UserSettings::restore_recent`].
    pub fn clear_recent(&mut self) -> Vec<(usize, RecentProject)> {
        self.recent.drain(..).enumerate().collect()
    }

    /// Whether the inspector section `section` of an item of `kind` is open;
    /// `default` when the user has not chosen.
    pub fn section_open(&self, kind: &str, section: &str, default: bool) -> bool {
        match self.open_sections.get(kind) {
            Some(open) => open.iter().any(|s| s == section),
            None => default,
        }
    }

    /// Remembers whether the section `section` of an item of `kind` is open.
    /// `defaults` are the sections open by default, kept when the user first
    /// chooses for this kind.
    pub fn set_section_open(&mut self, kind: &str, section: &str, open: bool, defaults: &[&str]) {
        let list = self
            .open_sections
            .entry(kind.to_owned())
            .or_insert_with(|| defaults.iter().map(|s| (*s).to_owned()).collect());
        list.retain(|s| s != section);
        if open {
            list.push(section.to_owned());
            list.sort();
        }
    }
}

/// The folders among `folders` that exist. Each one is looked at in turn, and
/// a folder on a dead network share can take long to answer, so call this off
/// the UI thread.
#[must_use]
pub fn existing_folders(folders: &[PathBuf]) -> Vec<PathBuf> {
    folders.iter().filter(|p| p.is_dir()).cloned().collect()
}

/// The folders of `checked` that an answer of [`existing_folders`] did not
/// find: the recent projects to show as missing. They are kept, never
/// forgotten (decision 0735 item 2).
pub fn missing_in(checked: &[PathBuf], existing: &[PathBuf]) -> Vec<PathBuf> {
    checked
        .iter()
        .filter(|p| !existing.contains(p))
        .cloned()
        .collect()
}

/// The settings file of one user.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SettingsFile {
    file: PathBuf,
}

/// The settings read, and what went wrong reading them.
#[derive(Debug, Clone, PartialEq)]
pub struct Loaded {
    /// The settings; the defaults where the file could not be read.
    pub settings: UserSettings,
    /// A sentence for the user when the file could not be read.
    pub problem: Option<String>,
}

impl SettingsFile {
    /// The settings file in `folder` (the application's folder under the
    /// configuration folder). The folder may not exist yet.
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            file: folder.join(SETTINGS_FILE),
        }
    }

    /// The settings file in this computer's application configuration
    /// folder, or `None` when that folder cannot be found.
    pub fn default_location() -> Option<Self> {
        let folder = crate::library::app_folder_from(
            crate::library::Platform::current(),
            |n| std::env::var_os(n),
            crate::library::app_folder(),
        )?;
        Some(Self::in_folder(&folder))
    }

    /// The file's path.
    pub fn file(&self) -> &Path {
        &self.file
    }

    fn read_table(&self) -> Result<toml::Table, String> {
        match std::fs::read_to_string(&self.file) {
            Ok(text) => text
                .parse::<toml::Table>()
                .map_err(|e| e.message().to_owned()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(toml::Table::new()),
            Err(e) => Err(e.to_string()),
        }
    }

    /// Reads the settings. Never fails: see the module notes.
    pub fn load(&self) -> Loaded {
        match self.read_table() {
            Err(reason) => self.unreadable(reason),
            Ok(table) => self.settings_in(&table),
        }
    }

    /// The same read on the text of a settings file, with no file access: the
    /// entry point of the `settings_toml` fuzz target (NFR-07, OI-327).
    pub fn load_text(&self, text: &str) -> Loaded {
        match text.parse::<toml::Table>() {
            Err(e) => self.unreadable(e.message().to_owned()),
            Ok(table) => self.settings_in(&table),
        }
    }

    fn unreadable(&self, reason: String) -> Loaded {
        Loaded {
            settings: UserSettings::default(),
            problem: Some(format!(
                "Your settings in '{}' could not be read ({reason}), so the defaults are used.",
                self.file.display()
            )),
        }
    }

    fn settings_in(&self, table: &toml::Table) -> Loaded {
        match table.get(TABLE) {
            None => Loaded {
                settings: UserSettings::default(),
                problem: None,
            },
            Some(value) => match value.clone().try_into::<UserSettings>() {
                Ok(settings) => Loaded {
                    settings: settings.clamped(),
                    problem: None,
                },
                Err(e) => self.unreadable(e.message().to_owned()),
            },
        }
    }

    /// Writes `settings`, keeping the file's other tables. A file that cannot
    /// be read is kept beside the new one as `settings.toml.bad`, so nothing
    /// is lost.
    pub fn save(&self, settings: &UserSettings) -> Result<(), AppError> {
        let io = |path: &Path| {
            let path = path.to_path_buf();
            move |source| AppError::Io { path, source }
        };
        let mut table = match self.read_table() {
            Ok(table) => table,
            Err(_) => {
                if self.file.exists() {
                    let bad = self.file.with_extension("toml.bad");
                    std::fs::rename(&self.file, &bad).map_err(io(&bad))?;
                }
                toml::Table::new()
            }
        };
        let value = toml::Value::try_from(settings.clone().clamped())
            .map_err(|e| settings_error(&self.file, &e.to_string()))?;
        table.insert(TABLE.to_owned(), value);
        if let Some(folder) = self.file.parent() {
            std::fs::create_dir_all(folder).map_err(io(folder))?;
        }
        let text = toml::to_string_pretty(&table)
            .map_err(|e| settings_error(&self.file, &e.to_string()))?;
        let temp = self.file.with_extension("toml.part");
        std::fs::write(&temp, text)
            .and_then(|()| std::fs::rename(&temp, &self.file))
            .map_err(io(&self.file))
    }
}

/// Whether `side` is a window side that is kept.
fn window_side(side: f32) -> bool {
    (WINDOW_RANGE.0..=WINDOW_RANGE.1).contains(&side)
}

fn settings_error(file: &Path, reason: &str) -> AppError {
    AppError::Io {
        path: file.to_path_buf(),
        source: std::io::Error::other(reason.to_owned()),
    }
}
