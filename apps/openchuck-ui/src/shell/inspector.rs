// SPDX-License-Identifier: AGPL-3.0-or-later
//! The inspector: the selected item's header, error banner and sections
//! (UI-07, UI-11, UI-13, UI-25; interface specification sections 8, 11.2,
//! 11.3, 11.4 and 11.7; slice 22 lane X4, decision records 0114 C10, C14 to
//! C16 and 0123).
//!
//! The order is section 8's: the header (the name in an editable field, and
//! a status chip in the words of the status mark), the error banner when the
//! item is in error, then the sections, each collapsible with its open state
//! remembered per item kind. Every value comes from a view model in
//! `openchuck-app`; every change is one undoable command.

use crate::focus::Tip as _;
use eframe::egui::{self, RichText, Stroke};
use openchuck_app::overview::{ItemRef, ItemState, MessageAction, SetupPart, Severity, Step};
use openchuck_app::project::id::{ModelId, OperationId, SelectionSetId, SetupId, ToolId};
use openchuck_app::project::{BoundaryOptions, Item, OnBreak, Setup};
use openchuck_app::requirements::RequirementField;
use openchuck_app::selection::{SelectionRole, SelectionSummary};
use openchuck_app::setup_form::{self, SetupRow, StockShape};
use openchuck_app::step_sets::SetRefusal;
use openchuck_app::tool_library;
use openchuck_app::{Command, SetOptionsShown};

use super::{Dialog, Selection, Shell, TreeAction, frame, marks};
use crate::failure::Failure;
use crate::field_row::{self, Outcome, TextRow};
use crate::form_panel;
use crate::machine_panel::MachinePanel;
use crate::model_panel::ModelPanel;
use crate::theme::DARK;
use crate::workholding_panel::WorkholdingPanel;

/// The key of the header's name in the form state.
const NAME: &str = "\u{0}name";

/// The key of the Tool section's tool number in the form state.
const TOOL_NUMBER: &str = "\u{0}tool number";

/// The key of the Tool section's spindle speed in the form state.
const SPINDLE_SPEED: &str = "\u{0}spindle speed";

/// What the user asked of an operation's Tool section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ToolAct {
    /// Use another project tool.
    Use(ToolId),
    /// Choose a tool in the tool library window.
    Library,
    /// Set the project's tool number to the typed text.
    Number(ToolId, String),
    /// Give the operation the preset of a material, `None` for the setup's
    /// stock material (decision record 0230).
    Preset(Option<String>),
    /// Set the operation's spindle speed to the typed text (rpm).
    Spindle(String),
    /// Take the operation's own spindle speed away (↺), so the tool's
    /// cutting data applies again.
    SpindleReset,
    /// Replace the project's copy with the library tool (TL-07).
    Update(ToolId),
    /// Write the project's copy into the library, after the window's
    /// confirmation naming the fields.
    SaveToLibrary(ToolId),
    /// Edit the project's copy in the tool library window.
    Edit(ToolId),
}

/// The settings key of a setup inspector section.
pub(super) fn section_key(part: SetupPart) -> &'static str {
    match part {
        SetupPart::Machine => "machine",
        SetupPart::Stock => "stock",
        SetupPart::PartPosition => "part position",
        SetupPart::WorkOffset => "work offset",
        SetupPart::Workholding => "workholding",
    }
}

/// The setup sections open by default: all of them.
pub(super) const SECTION_KEYS: [&str; 5] = [
    "machine",
    "part position",
    "stock",
    "work offset",
    "workholding",
];

/// A setup inspector section's title (specification section 11.3).
pub(super) fn section_title(part: SetupPart) -> &'static str {
    match part {
        SetupPart::Machine => "Machine",
        SetupPart::Workholding => "Workholding and tabs",
        other => other.name(),
    }
}

/// What the error banner offers (section 8; board 3b).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BannerAction {
    /// Pick the set again on the part.
    Reselect(SelectionSetId),
    /// Show the set as it was made, in the view.
    ShowMissing(SelectionSetId),
}

/// The error banner (section 8): what cannot be done, why, and the actions
/// that fix it, in the error box's colours. Returns the action clicked.
fn banner<A: Copy>(
    ui: &mut egui::Ui,
    title: &str,
    cause: &str,
    actions: &[(&str, A)],
) -> Option<A> {
    let boxed = DARK.error_box;
    let mut clicked = None;
    egui::Frame::new()
        .fill(boxed.bg)
        .stroke(Stroke::new(1.0, boxed.border))
        .corner_radius(crate::theme::RADIUS)
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                marks::paint(
                    ui.painter(),
                    ui.cursor().min + egui::vec2(6.0, 8.0),
                    ItemState::Error,
                    marks::SIZE,
                );
                ui.add_space(16.0);
                ui.label(RichText::new(title).strong().color(boxed.text));
            });
            ui.label(RichText::new(cause).color(boxed.text));
            ui.horizontal_wrapped(|ui| {
                for (i, (label, action)) in actions.iter().enumerate() {
                    let button = if i == 0 {
                        frame::primary_button(ui, label, true)
                    } else {
                        ui.button(*label)
                    };
                    if button.clicked() {
                        clicked = Some(*action);
                    }
                }
            });
        });
    clicked
}

/// A status's cause without the state's name before it, as a sentence.
fn cause_text(cause: &str, state: ItemState) -> String {
    cause
        .strip_prefix(state.name())
        .and_then(|c| c.strip_prefix(": "))
        .unwrap_or(cause)
        .to_owned()
}

impl Shell {
    /// The inspector: the chosen item (specification section 8).
    pub(super) fn properties(&mut self, ui: &mut egui::Ui) {
        if self.step == Step::Simulate {
            self.results_inspector(ui);
            return;
        }
        match self.selected {
            Some(Selection::Operation(id)) => self.operation_properties(ui, id),
            Some(Selection::Model(id)) => self.model_properties(ui, id),
            Some(Selection::Setup(id)) => self.setup_properties(ui, id),
            Some(Selection::Set(id)) => self.set_properties(ui, id),
            Some(Selection::Picking) => {
                // New selection (12.2; decision 0215 item 3).
                if let Some(app) = &mut self.app {
                    let error = self
                        .selection
                        .new_selection(ui, app, self.viewport.view())
                        .or_else(|| self.selection.options(ui, app));
                    if let Some(error) = error {
                        self.dialog = Some(Dialog::Error(Failure::new("New selection", error)));
                    }
                }
            }
            None => {
                ui.weak("Choose an item in the project panel to see it here.");
            }
        }
    }

    /// The results inspector of the Simulate step (specification 11.5).
    fn results_inspector(&mut self, ui: &mut egui::Ui) {
        let run = self.run.last().cloned();
        self.play.show_deviation_choice(ui);
        // The viewport carries the single actionable stale message (297).
        // Keep the result identification and dimmed values here.
        let stale = self
            .out_of_date
            .reason()
            .map(|_| super::out_of_date::STALE_OPACITY);
        let Some(app) = &mut self.app else { return };
        if self.results.show(ui, app, run.as_ref(), stale) {
            self.play
                .set_colour_by(self.results.colour_by, &mut self.viewport);
            self.play
                .set_band_filter(&self.results.filter, &mut self.viewport);
        }
        // Go to on Highest or Load (issue #935).
        if let Some(go_to) = self.results.take_go_to() {
            self.play.go_to(go_to.operation, go_to.first);
        }
    }

    /// The header: the name in an editable field (when the item has a name of
    /// its own) and the status chip (section 8).
    fn header(&mut self, ui: &mut egui::Ui, item: ItemRef, name: &str, editable: bool) {
        if editable {
            if let Outcome::Commit(typed) = field_row::name_field(ui, &mut self.form, NAME, name) {
                let result = self.rename_checked(item, &typed);
                self.form.result(NAME, result);
            }
            field_row::name_problem(ui, &self.form, NAME);
        } else {
            ui.add(egui::Label::new(RichText::new(name).heading()).truncate());
        }
        frame::status_chip(ui, self.overview.status(item));
    }

    /// A selection set (12.2; decision 0215 item 4): its size, its problem
    /// and where it is used, then how to change it on the part, Pick again,
    /// its colour and the options of picking.
    fn set_properties(&mut self, ui: &mut egui::Ui, id: SelectionSetId) {
        let Some(app) = &self.app else { return };
        let summaries = app.selection_summaries(&[]);
        let Some(s) = summaries.into_iter().find(|s| s.id == id) else {
            self.selected = Some(Selection::Picking);
            return;
        };
        self.header(ui, ItemRef::SelectionSet(id), &s.name, true);
        ui.label(s.counted());
        if let Some(path) = &s.model_path {
            ui.label(RichText::new(format!("On {path}")).color(DARK.muted));
        }
        if let Some(problem) = &s.problem
            && let Some(BannerAction::Reselect(set)) = banner(
                ui,
                "This set can't be used",
                &form_panel::refusal(problem).replace(" Not applied.", ""),
                &[("Pick again", BannerAction::Reselect(id))],
            )
        {
            self.message_action(MessageAction::Reselect(set));
        }
        if s.uses.is_empty() {
            ui.label(RichText::new("No operation uses it.").color(DARK.muted));
        } else {
            for u in &s.uses {
                let roles: Vec<&str> = u.roles.iter().map(|r| r.name()).collect();
                ui.label(format!("Used by {} ({})", u.name, roles.join(", ")));
            }
        }
        ui.separator();
        // A set that is selected also turns picking on: Shift and Ctrl change
        // it, and the angles and options stay in reach here (decision 0215).
        if let Some(app) = &mut self.app {
            let error = self
                .selection
                .set_section(ui, app, &s)
                .or_else(|| self.selection.options(ui, app));
            if let Some(error) = error {
                self.dialog = Some(Dialog::Error(Failure::new("Selection set", error)));
            }
        }
    }

    /// The setup inspector: its five sections (specification section 11.3),
    /// each with its row's status mark in the header.
    fn setup_properties(&mut self, ui: &mut egui::Ui, id: SetupId) {
        let Some(app) = &self.app else { return };
        let Some(setup) = app.project().setup(id).cloned() else {
            self.selected = None;
            return;
        };
        self.header(ui, ItemRef::Setup(id), &setup.name, true);
        // Focus transfer from the name can have renamed this setup already.
        let setup = self
            .app
            .as_ref()
            .and_then(|app| app.project().setup(id))
            .cloned()
            .unwrap_or(setup);
        // What the setup still needs (issues 210 and 224): a count with a jump
        // to the first one, and the words under the section that holds it.
        let needs = self
            .app
            .as_ref()
            .map(|a| a.setup_requirements(id))
            .unwrap_or_default();
        let section_of = |field: &RequirementField| match field {
            RequirementField::Machine => SetupPart::Machine,
            RequirementField::Part => SetupPart::PartPosition,
            _ => SetupPart::Stock,
        };
        let mut jump_to = None;
        if let Some(first) = needs.first() {
            ui.horizontal(|ui| {
                marks::mark_beside(ui, ItemState::Warning, "Required values are missing");
                let text = match needs.len() {
                    1 => "1 value is missing".to_owned(),
                    n => format!("{n} values are missing"),
                };
                ui.label(RichText::new(text).color(DARK.warning));
                if ui
                    .small_button("Show first")
                    .tip(format!("Go to: {}", first.label))
                    .clicked()
                {
                    jump_to = Some(section_of(&first.field));
                }
            });
        }
        let focus = self.setup_section.take().or(jump_to);
        let mut edited: Vec<(Setup, Option<String>)> = Vec::new();
        let mut command = None;
        let mut manage_machines = false;
        let mut import_blank = false;
        for part in SetupPart::ALL {
            let setup = edited
                .last()
                .map(|(setup, _)| setup)
                .unwrap_or(&setup)
                .clone();
            let key = section_key(part);
            let open = self.settings.section_open("setup", key, true);
            let status = self.overview.status(ItemRef::SetupPart(id, part)).cloned();
            let Some(app) = &self.app else { return };
            let copy = app.project().machine().cloned();
            let chips: Vec<(String, egui::Color32)> = match part {
                SetupPart::Machine => copy
                    .as_ref()
                    .map(|_| ("copy stored in project".to_owned(), DARK.muted))
                    .into_iter()
                    .collect(),
                SetupPart::Workholding => {
                    let row = openchuck_app::overview::setup_row(app.project(), &setup, part);
                    let mut chips: Vec<_> = row.chip.map(|c| (c, DARK.muted)).into_iter().collect();
                    if chips.is_empty() {
                        chips.push(("None".to_owned(), DARK.muted));
                    }
                    if self
                        .workholding_panel
                        .as_ref()
                        .is_some_and(|p| p.setup() == id && p.has_unapplied_changes())
                    {
                        chips.push(("Not applied".to_owned(), DARK.warning));
                    }
                    chips
                }
                _ => Vec::new(),
            };
            let section = field_row::section(
                ui,
                egui::Id::unique(("setup section", key)),
                section_title(part),
                open,
                focus == Some(part),
                |ui| {
                    if let Some(s) = &status
                        && s.state != ItemState::UpToDate
                    {
                        marks::mark(ui, s.state, &s.cause);
                    }
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        for (chip, colour) in chips.iter().rev() {
                            field_row::chip(ui, chip, *colour);
                        }
                    });
                },
                |ui| {
                    if let Some(need) = needs.iter().find(|r| section_of(&r.field) == part) {
                        field_row::warning_line(ui, &need.text);
                    }
                    match part {
                        SetupPart::Machine => {
                            let panel =
                                self.machine_panel.get_or_insert_with(MachinePanel::default);
                            let copy_id = app.project().machine_id().map(str::to_owned);
                            if let Some(c) = panel.show(ui, copy.as_ref(), copy_id.as_deref()) {
                                command = Some(c);
                            }
                            if panel.take_manage_request() {
                                manage_machines = true;
                            }
                        }
                        SetupPart::Stock => {
                            let part_extent = self
                                .workholding_panel
                                .as_ref()
                                .and_then(|p| p.part_extent());
                            let known = openchuck_app::materials::known_materials(
                                Some(app.project()),
                                self.tool_library.library(),
                            );
                            edited.extend(stock_section(
                                ui,
                                &mut self.form,
                                &setup,
                                copy.as_ref(),
                                app.setup_blank(setup.id).as_deref(),
                                app.project().models(),
                                part_extent,
                                &known,
                                &mut import_blank,
                            ));
                        }
                        SetupPart::PartPosition => {
                            edited.extend(rows(
                                ui,
                                &mut self.form,
                                &setup,
                                copy.as_ref(),
                                &setup_form::part_position_rows(&setup),
                                &[],
                            ));
                            // The part as this setup places it, once the
                            // checks have read it (decision record 0201).
                            let extent = setup
                                .part
                                .and_then(|m| self.overview.model_extent(m))
                                .map(|e| e.in_setup(&setup.frame));
                            field_row::read_only_row(
                                ui,
                                "Position",
                                setup_form::POSITION_EXPLAINED,
                                setup_form::position_on_axis(&setup, extent.as_ref()),
                            );
                            field_row::note_line(
                                ui,
                                &setup_form::position_breakdown(&setup, extent.as_ref()),
                                DARK.muted,
                            );
                            field_row::read_only_row(
                                ui,
                                "Rotate about X",
                                "The model's placement steps turn it about the rotary axis.",
                                "Set by the model's placement steps",
                            );
                        }
                        SetupPart::WorkOffset => {
                            // The part as this setup places it, which
                            // bounding-box stock measures (decision 0495).
                            let extent = setup
                                .part
                                .and_then(|m| self.overview.model_extent(m))
                                .map(|e| e.in_setup(&setup.frame));
                            edited.extend(clearance_section(
                                ui,
                                &mut self.form,
                                &setup,
                                copy.as_ref(),
                                app.setup_blank(setup.id).as_deref(),
                                extent.as_ref(),
                            ));
                        }
                        SetupPart::Workholding => {
                            let context = workholding_context(&self.overview, app.project(), id);
                            let panel = self
                                .workholding_panel
                                .get_or_insert_with(|| WorkholdingPanel::new(&setup));
                            if let Some(c) = panel.show(ui, app, &setup, &context) {
                                command = Some(c);
                            }
                        }
                    }
                },
            );
            if focus == Some(part) {
                section.header.scroll_to_me(Some(egui::Align::TOP));
            }
            if section.open != open && focus != Some(part) {
                self.settings
                    .set_section_open("setup", key, section.open, &SECTION_KEYS);
                self.settings_touched();
            }
        }
        // Every value committed in this frame is in the last setup, each
        // edit made from the one before: it is stored as one undoable step,
        // so values Keep confirms together are one step (the owner's answer
        // A to Q8 of issue #870).
        let keys: Vec<String> = edited.iter().filter_map(|(_, k)| k.clone()).collect();
        let mut commands: Vec<_> = edited
            .pop()
            .map(|(setup, _)| (Command::Replace(Item::Setup(setup)), keys))
            .into_iter()
            .collect();
        commands.extend(
            command.map(|command| (command, self.pending_field.take().into_iter().collect())),
        );
        if manage_machines {
            self.open_machine_library();
        }
        if import_blank {
            self.import_blank_for(id);
        }
        let mut changed = false;
        for (command, keys) in commands {
            let Some(app) = &mut self.app else { return };
            match app.execute(command) {
                Ok(()) => {
                    for key in &keys {
                        self.form.result(key, Ok(()));
                    }
                    changed = true;
                }
                Err(e) if keys.is_empty() => {
                    self.dialog = Some(Dialog::Error(Failure::new("Change setting", e)));
                }
                Err(e) => {
                    for key in &keys {
                        self.form
                            .result(key, Err(form_panel::refusal(&e.to_string())));
                    }
                }
            }
        }
        if changed {
            self.rebuild_scene(false);
        }
    }

    fn choose_model_replacement(&mut self, id: ModelId) {
        if self.defer(move |shell| shell.choose_model_replacement(id)) {
            return;
        }
        let Some(reference) = self
            .app
            .as_ref()
            .and_then(|app| app.project().models().iter().find(|m| m.id == id))
            .cloned()
        else {
            return;
        };
        if let Some(file) = super::pick_model(reference.path.as_str(), self.app.as_ref())
            && let Some(app) = &self.app
            && let Some(panel) = self
                .model_panel
                .as_mut()
                .filter(|panel| panel.model() == id)
        {
            panel.replace_with(
                app.start_replace_model(id, std::path::Path::new(&file))
                    .map_err(|e| format!("The file was not replaced: {e}")),
            );
        }
    }

    fn open_model_report(&mut self, id: ModelId) {
        if self.defer(move |shell| shell.open_model_report(id)) {
            return;
        }
        if let Some(panel) = self
            .model_panel
            .as_mut()
            .filter(|panel| panel.model() == id)
        {
            panel.show_report();
        }
    }

    /// A model's file, units, placement and checks (IMP-03, IMP-04, IMP-05;
    /// section 11.2).
    fn model_properties(&mut self, ui: &mut egui::Ui, id: ModelId) {
        let Some(app) = &self.app else { return };
        let Some(reference) = app.project().models().iter().find(|m| m.id == id).cloned() else {
            self.selected = None;
            return;
        };
        let name = reference.display_name().to_owned();
        self.header(ui, ItemRef::Model(id), &name, false);
        let Some(app) = &mut self.app else { return };
        let panel = match &mut self.model_panel {
            Some(p) if p.model() == id => p,
            _ => self.model_panel.insert(ModelPanel::new(id)),
        };
        panel.copying = self.copy_job.is_some();
        let outcome = panel.show(ui, app, &reference, &mut self.settings);
        if outcome.settings_changed {
            self.settings_touched();
        }
        if outcome.choose_replacement {
            self.choose_model_replacement(id);
        }
        if outcome.show_report {
            self.open_model_report(id);
        }
        if outcome.copy_into_project {
            self.start_copying(&[id], Some(id));
        }
        let Some(app) = &mut self.app else { return };
        if let Some(prepared) = outcome.replaced
            && let Err(e) = app.replace_model(id, prepared)
        {
            self.dialog = Some(Dialog::Error(Failure::new("Replace model file", e)));
        }
        if let Some(command) = outcome.command {
            match app.execute(command) {
                Ok(()) => self.rebuild_scene(false),
                Err(e) => self.dialog = Some(Dialog::Error(Failure::new("Change model", e))),
            }
        } else if self
            .app
            .as_ref()
            .is_some_and(|a| a.revision() != self.overview.revision)
        {
            self.rebuild_scene(false);
        }
    }

    /// An operation's Tool section: its tool, the project's tool number and
    /// how the project's copy stands against the library (TL-06, TL-07,
    /// TL-11; decision record 0127). Tools are not in the tree, so this is
    /// where an operation's tool is seen and changed.
    fn tool_section(
        &mut self,
        ui: &mut egui::Ui,
        operation: &openchuck_app::project::Operation,
    ) -> Option<ToolAct> {
        let jump_to_tool =
            self.requirement_jump == Some(openchuck_app::requirements::RequirementField::Tool);
        let jump_to_spindle = self.requirement_jump
            == Some(openchuck_app::requirements::RequirementField::SpindleSpeed);
        let app = self.app.as_ref()?;
        let project = app.project();
        let library = self.tool_library.library();
        let shown = tool_library::operation_tool(project, library, operation.id);
        let spindle = tool_library::operation_spindle(project, operation.id);
        let preset =
            openchuck_app::preset::operation_preset(project, app.strategies(), operation.id);
        let others: Vec<(ToolId, String)> = project
            .tools()
            .iter()
            .map(|t| (t.id, format!("T{}  {}", t.controller.number, t.name)))
            .collect();
        let open = self
            .settings
            .section_open("operation", "tool section", true);
        let form = &mut self.form;
        let section = field_row::section(
            ui,
            egui::Id::unique(("operation section", "tool section")),
            "Tool",
            open,
            false,
            |_| {},
            |ui| {
                let mut act = None;
                match &shown {
                    None => {
                        if jump_to_tool {
                            ui.scroll_to_cursor(Some(egui::Align::Center));
                        }
                        field_row::warning_line(ui, "Choose a tool");
                    }
                    Some(tool) => {
                        ui.label(RichText::new(&tool.name).strong());
                        ui.label(RichText::new(&tool.description).color(DARK.muted));
                        let validate_number = |text: &str| {
                            let number = text
                                .trim()
                                .trim_start_matches(['T', 't'])
                                .parse::<u32>()
                                .map_err(|_| "Type a whole tool number. Not applied.".to_owned())?;
                            tool_library::set_project_tool_number(project, tool.id, number)
                                .map(|_| ())
                                .map_err(|e| form_panel::refusal(&e.to_string()))
                        };
                        let row = TextRow {
                            key: TOOL_NUMBER,
                            label: "Tool number",
                            compact: true,
                            description: "The project's number for this tool, used by every \
                                          operation that uses it. The post writes it \
                                          as T, with the H and D offsets.",
                            range: Some("1 or more, not another project tool's number"),
                            applied: tool.controller.number.to_string(),
                            enabled: true,
                            validate: Some(&validate_number),
                            ..TextRow::default()
                        };
                        if let Outcome::Commit(typed) = field_row::text_row(ui, form, &row) {
                            act = Some(ToolAct::Number(tool.id, typed));
                        }
                        if let Some(preset) = &preset
                            && let Some(chosen) = preset_row(ui, preset)
                        {
                            act = Some(ToolAct::Preset(chosen));
                        }
                        if let Some(spindle) = &spindle {
                            let validate_spindle = |text: &str| {
                                tool_library::set_operation_spindle(
                                    project,
                                    app.strategies(),
                                    operation.id,
                                    Some(text),
                                )
                                .map(|_| ())
                                .map_err(|e| form_panel::refusal(&e.to_string()))
                            };
                            let row = TextRow {
                                key: SPINDLE_SPEED,
                                label: "Spindle speed",
                                description: "How fast the tool turns, in revolutions per \
                                              minute (rpm). It sets the S value in the G-code. \
                                              Left empty, the tool's cutting data for the \
                                              material preset gives it: the setup's stock \
                                              material unless the operation chose another. \
                                              Check it against your \
                                              tool, material and machine before you run the \
                                              program.",
                                unit: "rpm",
                                range: Some("above 0"),
                                applied: spindle
                                    .set
                                    .map(|v| field_row::number(v, Some(0)))
                                    .unwrap_or_default(),
                                hint: spindle.from_tool.as_ref().map(|(v, material)| {
                                    format!(
                                        "{} \u{b7} from the tool's cutting data for {material}",
                                        field_row::number(*v, Some(0))
                                    )
                                }),
                                reset: spindle.set.is_some(),
                                enabled: true,
                                needs: if spindle.missing.is_some() {
                                    Some("Enter spindle speed")
                                } else {
                                    spindle
                                        .out_of_range
                                        .is_some()
                                        .then_some("Outside the machine's range")
                                },
                                scroll_to: jump_to_spindle,
                                validate: Some(&validate_spindle),
                                ..TextRow::default()
                            };
                            match field_row::text_row(ui, form, &row) {
                                Outcome::Commit(typed) => act = Some(ToolAct::Spindle(typed)),
                                Outcome::Reset => act = Some(ToolAct::SpindleReset),
                                Outcome::None => {}
                            }
                            if let Some(message) =
                                spindle.missing.as_ref().or(spindle.out_of_range.as_ref())
                            {
                                field_row::note_line(ui, message, DARK.warning);
                            }
                        }
                        if let Some((machine, number)) = &tool.tool_set_number {
                            field_row::note_line(
                                ui,
                                &format!("The {machine} tool set gives T{number}."),
                                DARK.muted,
                            );
                        }
                        let colour = match tool.copy {
                            tool_library::CopyState::Same => DARK.ok,
                            tool_library::CopyState::Differs(_) => DARK.warning,
                            _ => DARK.muted,
                        };
                        ui.label(RichText::new(tool.copy.text()).color(colour));
                        ui.horizontal_wrapped(|ui| {
                            let differs = matches!(tool.copy, tool_library::CopyState::Differs(_));
                            if ui
                                .add_enabled(differs, egui::Button::new("Update from library"))
                                .tip(
                                    "Replace the project's copy with the library's tool, \
                                     keeping the tool number (one undoable step)",
                                )
                                .clicked()
                            {
                                act = Some(ToolAct::Update(tool.id));
                            }
                            let saveable = matches!(
                                tool.copy,
                                tool_library::CopyState::Differs(_)
                                    | tool_library::CopyState::NotInLibrary
                            );
                            if ui
                                .button("Edit tool…")
                                .tip(
                                    "Edit the project's copy of the tool in the tool library window",
                                )
                                .clicked()
                            {
                                act = Some(ToolAct::Edit(tool.id));
                            }
                            if ui
                                .add_enabled(saveable, egui::Button::new("Save to library…"))
                                .tip("Write the project's copy into the tool library")
                                .clicked()
                            {
                                act = Some(ToolAct::SaveToLibrary(tool.id));
                            }
                        });
                    }
                }
                ui.horizontal(|ui| {
                    let current = shown.as_ref().map(|t| t.id);
                    let text = others
                        .iter()
                        .find(|(id, _)| Some(*id) == current)
                        .map_or("Choose…", |(_, n)| n.as_str());
                    egui::ComboBox::from_id_salt(("operation tool", operation.id))
                        .selected_text(text)
                        .show_ui(ui, |ui| {
                            for (id, name) in &others {
                                if ui.selectable_label(Some(*id) == current, name).clicked()
                                    && Some(*id) != current
                                {
                                    act = Some(ToolAct::Use(*id));
                                }
                            }
                        });
                    if ui
                        .button("From the library…")
                        .tip("Choose a tool in the tool library and use it here")
                        .clicked()
                    {
                        act = Some(ToolAct::Library);
                    }
                });
                act
            },
        );
        if section.open != open {
            self.settings.set_section_open(
                "operation",
                "tool section",
                section.open,
                &["tool section"],
            );
            self.settings_touched();
        }
        section.body.flatten()
    }

    /// Does what the Tool section asked.
    pub(super) fn tool_act(&mut self, operation: OperationId, act: ToolAct) {
        if matches!(
            act,
            ToolAct::Library | ToolAct::Edit(_) | ToolAct::SaveToLibrary(_)
        ) {
            let deferred = act.clone();
            if self.defer(move |s| s.tool_act(operation, deferred)) {
                return;
            }
        }
        if act == ToolAct::Library {
            let current = self
                .app
                .as_ref()
                .and_then(|a| a.project().operation(operation))
                .and_then(|o| o.tool);
            self.open_tool_library(
                super::Purpose::Operation(operation),
                current.map(super::Chosen::Project),
            );
            return;
        }
        let library = self.tool_library.library().cloned();
        let Some(app) = &mut self.app else { return };
        let project = app.project();
        let command = match act {
            ToolAct::Library => return,
            ToolAct::Use(tool) => tool_library::set_operation_tool(project, operation, tool),
            ToolAct::Number(tool, typed) => {
                let typed = typed.trim().trim_start_matches(['T', 't']);
                let result = match typed.parse::<u32>() {
                    Ok(n) => tool_library::set_project_tool_number(project, tool, n)
                        .and_then(|c| app.execute(c))
                        .map_err(|e| form_panel::refusal(&e.to_string())),
                    Err(_) => Err("Type a whole tool number. Not applied.".to_owned()),
                };
                self.form.result(TOOL_NUMBER, result);
                return;
            }
            ToolAct::Spindle(typed) => {
                let result = tool_library::set_operation_spindle(
                    project,
                    app.strategies(),
                    operation,
                    Some(&typed),
                )
                .and_then(|c| app.execute(c))
                .map_err(|e| form_panel::refusal(&e.to_string()));
                self.form.result(SPINDLE_SPEED, result);
                return;
            }
            ToolAct::Preset(material) => openchuck_app::preset::set_operation_preset(
                project,
                app.strategies(),
                operation,
                material.as_deref(),
            ),
            ToolAct::SpindleReset => {
                tool_library::set_operation_spindle(project, app.strategies(), operation, None)
            }
            ToolAct::Update(tool) => match &library {
                Some(lib) => match tool_library::update_from_library(project, lib, tool) {
                    Ok(Some(c)) => Ok(c),
                    Ok(None) => return,
                    Err(e) => Err(e),
                },
                None => return,
            },
            ToolAct::SaveToLibrary(tool) => {
                self.tool_library.ask_save_to_library(Some(app), tool);
                return;
            }
            ToolAct::Edit(tool) => {
                self.tool_library
                    .open(super::Purpose::Add, Some(super::Chosen::Project(tool)));
                return;
            }
        };
        if let Err(e) = command.and_then(|c| app.execute(c)) {
            self.dialog = Some(Dialog::Error(Failure::new("Change tool", e)));
        }
    }

    /// An operation's header, error banner, Geometry section and parameter
    /// sections (UI-07; sections 8 and 11.4; board 3b).
    fn operation_properties(&mut self, ui: &mut egui::Ui, id: OperationId) {
        let Some(app) = &self.app else { return };
        let Some(operation) = app.project().operation(id).cloned() else {
            self.selected = None;
            return;
        };
        let summaries = app.selection_summaries(&[]);
        let strategy = app.strategy_label(&operation.strategy);
        let strategy_text = app.strategy_description(&operation.strategy);
        let set_options = app.strategy_set_options(&operation.strategy);
        let refusals = app.set_refusals(id);
        // The summary of the last generation and whether the operation has
        // changed since (SIM-13), worked out before the header borrows self.
        let result = self.run.last().and_then(|r| {
            Some((
                r.operation_summary(id)?,
                app.operation_summary_is_outdated(r, id),
            ))
        });
        let mut delete = false;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui
                    .small_button("Delete")
                    .tip("Remove this operation (it can be undone)")
                    .clicked()
                {
                    delete = true;
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    self.header_inline(ui, ItemRef::Operation(id), &operation.name);
                });
            });
        });
        field_row::name_problem(ui, &self.form, NAME);
        frame::status_chip(ui, self.overview.status(ItemRef::Operation(id)));
        // The strategy under its own heading, apart from the operation's name
        // the user can change: its plain name and the same wrapped information
        // shown during creation. Shown only; it cannot be changed here
        // (issues 242 and 289; accepted decisions 0204 and 0237).
        ui.add_space(4.0);
        ui.label(RichText::new("Strategy").small().color(DARK.muted));
        crate::strategy_info::show(ui, &strategy, &strategy_text);
        ui.add_space(4.0);

        // What is missing, as soon as the operation exists (issue 224): a
        // count and a jump to the first one, in the same words as under the
        // fields and in the step bar.
        let needs: Vec<openchuck_app::requirements::Requirement> = self
            .overview
            .missing_for(ItemRef::Operation(id))
            .into_iter()
            .cloned()
            .collect();
        if let Some(first) = needs.first() {
            ui.horizontal(|ui| {
                marks::mark_beside(ui, ItemState::Warning, "Required values are missing");
                let text = match needs.len() {
                    1 => "1 value is missing".to_owned(),
                    n => format!("{n} values are missing"),
                };
                ui.label(RichText::new(text).color(DARK.warning));
                if ui
                    .small_button("Show first")
                    .tip(format!("Go to: {}", first.label))
                    .clicked()
                {
                    self.requirement_jump = Some(first.field.clone());
                }
            });
        }

        // The error banner (board 3b).
        let mut banner_action = None;
        if let Some(status) = self
            .overview
            .status(ItemRef::Operation(id))
            .filter(|s| s.state == ItemState::Error)
        {
            let broken: Option<&SelectionSummary> = summaries.iter().find(|s| {
                s.problem.is_some()
                    && (operation.selections.contains(&s.id)
                        || operation.boundary == Some(s.id)
                        || operation.avoid.contains(&s.id)
                        || operation.check.contains(&s.id))
            });
            let mut actions = Vec::new();
            if let Some(set) = broken {
                actions.push(("Reselect in the view", BannerAction::Reselect(set.id)));
                actions.push(("Show missing", BannerAction::ShowMissing(set.id)));
            }
            banner_action = banner(
                ui,
                "This operation can't be generated",
                &cause_text(&status.cause, ItemState::Error),
                &actions,
            );
            ui.label(
                RichText::new(
                    "Export is blocked while this operation is in error. Turning it off lets \
                     the others export.",
                )
                .color(DARK.muted),
            );
        }

        // The result summary (SIM-13): from the last generation, dimmed and
        // said so while the operation has changed since; hidden before one.
        if let Some((summary, outdated)) = result {
            result_summary(ui, id, &summary, outdated);
        }

        // The Geometry section: the roles, with the selection warnings under
        // the role that holds the set (11.7).
        let reach: Vec<String> = self
            .overview
            .messages
            .iter()
            .filter(|m| {
                m.source == Some(ItemRef::Operation(id))
                    && m.severity == Severity::Warning
                    && matches!(m.action, Some(MessageAction::EditWorkholding(_)))
            })
            .map(|m| m.text.clone())
            .collect();
        let open = self.settings.section_open("operation", "geometry", true);
        let mut role_edit = None;
        let mut reach_action = None;
        let section = field_row::section(
            ui,
            egui::Id::unique(("operation section", "geometry")),
            "Geometry",
            open,
            false,
            |_| {},
            |ui| {
                geometry(
                    ui,
                    &operation,
                    &summaries,
                    &Notes {
                        reach: &reach,
                        refusals: &refusals,
                    },
                    set_options,
                )
            },
        );
        if let Some((edit, action)) = section.body {
            role_edit = edit;
            reach_action = action;
        }
        if section.open != open {
            self.settings
                .set_section_open("operation", "geometry", section.open, &["geometry"]);
            self.settings_touched();
        }

        // The Tool section (TL-06, TL-07, TL-11; decision record 0127).
        if let Some(act) = self.tool_section(ui, &operation) {
            self.tool_act(id, act);
        }

        let Some(app) = &mut self.app else { return };
        // The settings the operation's path warns about are marked, and a
        // "Show setting" link brings the first into view once (decision
        // record 0175).
        let marks = form_panel::Marks {
            warned: app.operation_warning_settings(id),
            jump: self
                .setting_jump
                .take_if(|(op, _)| *op == id)
                .map(|(_, name)| name),
            // What the machine's feed limits did to the feed in the last run,
            // while that run's path is still the operation's current one.
            feed_note: self
                .run
                .last()
                .filter(|_| app.operation_path_is_current(id))
                .and_then(|run| {
                    // By the operation's id, not its name, so a rename or a
                    // shared name cannot mix operations up (issue 418).
                    run.feed_limits
                        .iter()
                        .find(|(operation, _)| *operation == id)
                })
                .map(|(_, limit)| limit.describe()),
        };
        let edits = match app.parameter_form(id) {
            Ok(form) => {
                let need_refs: Vec<&openchuck_app::requirements::Requirement> =
                    needs.iter().collect();
                let outcome = form_panel::show(
                    ui,
                    &form,
                    &mut self.form,
                    &mut self.settings,
                    &need_refs,
                    self.requirement_jump.as_ref(),
                    &marks,
                );
                if outcome.settings_changed {
                    self.settings_changed = Some(std::time::Instant::now());
                }
                if outcome.all_four
                    && let Err(error) = app.select_all_facing_sides(id)
                {
                    ui.colored_label(DARK.error, error.user_message());
                }
                outcome.edits
            }
            Err(e) => {
                ui.label(RichText::new(e.to_string()).color(DARK.error));
                Vec::new()
            }
        };
        // The jump has been drawn this frame.
        self.requirement_jump = None;
        let mut ask_height = None;
        for edit in edits {
            // Turning adaptive spacing on from a saved Scallop 0 asks for the
            // height first (decision record 0239 item 5).
            if edit.name == openchuck_app::path::adaptive::parameter::ADAPTIVE_SPACING
                && !edit.reset_to_default
                && edit.value == Some(openchuck_app::project::ParameterValue::Flag(true))
                && app.adaptive_spacing_needs_height(id)
            {
                ask_height = Some(id);
                continue;
            }
            let result = if edit.reset_to_default {
                app.reset_parameter(id, &edit.name)
            } else {
                app.set_parameter(id, &edit.name, edit.value)
            }
            .map_err(|e| form_panel::refusal(&e.user_message()));
            self.form.result(&edit.name, result);
        }
        if let Some(operation) = ask_height {
            self.dialog = Some(super::Dialog::AdaptiveHeight {
                operation,
                height: openchuck_app::path::adaptive::DEFAULT_ALLOWED_EXCESS.to_string(),
            });
        }
        let result = match role_edit {
            Some(GeometryEdit::Role(role, set, add)) => {
                app.set_operation_selection(id, role, set, add)
            }
            Some(GeometryEdit::Boundary(options)) => app.set_boundary_options(id, options),
            Some(GeometryEdit::OnBreak(role, set, on_break)) => {
                app.set_on_break(id, role, set, on_break)
            }
            None => Ok(()),
        };
        if let Err(e) = result {
            self.dialog = Some(Dialog::Error(Failure::new("Change selections", e)));
        }
        match banner_action {
            Some(BannerAction::Reselect(set)) => self.message_action(MessageAction::Reselect(set)),
            Some(BannerAction::ShowMissing(set)) => {
                self.selection.show_set(Some(set));
                self.viewport.fit();
            }
            None => {}
        }
        match reach_action {
            Some(ReachAction::Show(set, item)) => {
                // Selects the tab or held region (7.5) and shows the set,
                // after the selection changes, so it stays shown for it.
                self.choose_setup(operation.setup, Some(SetupPart::Workholding));
                self.selection.show_set(Some(set));
                if let Some(item) = item {
                    if let Some(panel) = &mut self.workholding_panel {
                        panel.open_item(item);
                    }
                    self.viewport.set_selected_solid(Some(item));
                }
            }
            Some(ReachAction::EditWorkholding) => {
                // An unapplied draft of this setup stays (11.7); the view
                // shows the setup the panel edits.
                self.choose_setup(operation.setup, Some(SetupPart::Workholding));
            }
            None => {}
        }
        if delete {
            self.tree_action(TreeAction::Delete(id));
        }
    }

    /// The header's name field inside a row of its own (an operation's, with
    /// Delete beside it).
    fn header_inline(&mut self, ui: &mut egui::Ui, item: ItemRef, name: &str) {
        if let Outcome::Commit(typed) = field_row::name_field(ui, &mut self.form, NAME, name) {
            let result = self.rename_checked(item, &typed);
            self.form.result(NAME, result);
        }
    }
}

/// What the workholding section shows of the rest of the project (11.7): the
/// stored workholding's error, and the selection warnings of the setup's
/// operations, each with the operation's number and name.
fn workholding_context(
    overview: &openchuck_app::overview::Overview,
    project: &openchuck_app::project::Project,
    setup: SetupId,
) -> crate::workholding_panel::Context {
    let stored_error = overview
        .status(ItemRef::SetupPart(setup, SetupPart::Workholding))
        .filter(|s| s.state == ItemState::Error)
        .map(|s| cause_text(&s.cause, ItemState::Error));
    let reach = overview
        .messages
        .iter()
        .filter(|m| m.action == Some(MessageAction::EditWorkholding(setup)))
        .filter_map(|m| match m.source {
            Some(ItemRef::Operation(op)) => project.operation(op).map(|o| {
                (
                    openchuck_app::workholding::operation_label(project, o),
                    m.text.clone(),
                )
            }),
            _ => None,
        })
        .collect();
    crate::workholding_panel::Context {
        stored_error,
        reach,
    }
}

/// What a selection warning's link asks for (11.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ReachAction {
    /// Show the set, and select the held region or tab it reaches.
    Show(SelectionSetId, Option<crate::workholding_panel::HeldItem>),
    /// Open the setup's workholding section.
    EditWorkholding,
}

/// The sets of `role` in `operation`.
fn members(
    operation: &openchuck_app::project::Operation,
    role: SelectionRole,
) -> Vec<SelectionSetId> {
    match role {
        SelectionRole::Machine => operation.selections.clone(),
        SelectionRole::Boundary => operation.boundary.into_iter().collect(),
        SelectionRole::Avoid => operation.avoid.clone(),
        SelectionRole::Check => operation.check.clone(),
        _ => Vec::new(),
    }
}

/// The "Result summary" grid of an operation (SIM-13): the five values in
/// large numbers, two by three, as the last generation made them. While the
/// operation has changed since, it is dimmed under a line saying so (UI-11).
fn result_summary(
    ui: &mut egui::Ui,
    id: OperationId,
    summary: &openchuck_app::operation_summary::OperationSummary,
    outdated: bool,
) {
    ui.label(RichText::new("Result summary").small().color(DARK.muted));
    if outdated {
        ui.label(
            RichText::new("From the last generation; this operation has changed since")
                .small()
                .color(DARK.warning),
        );
    }
    let cells: [(&str, String, &str); 5] = [
        (
            "Moves",
            summary.moves.to_string(),
            "Every move of the operation",
        ),
        (
            "Cut length",
            format!("{:.1} mm", summary.cut_length_mm),
            "The path the cutter contact travels while cutting",
        ),
        (
            "A travel",
            format!("{:.0}\u{b0}", summary.a_travel_deg),
            "The total turning of the A axis",
        ),
        (
            "A unwinds",
            summary.a_unwinds.to_string(),
            "Places where the post may remove whole A turns without motion",
        ),
        (
            "Programmed time",
            summary.programmed_time_text(),
            "The moves at their programmed feeds; not the machine's real time",
        ),
    ];
    ui.scope(|ui| {
        ui.spacing_mut().item_spacing.y = 0.0;
        if outdated {
            ui.multiply_opacity(super::out_of_date::STALE_OPACITY);
        }
        egui::Grid::new(("result summary", id))
            .num_columns(2)
            .spacing([24.0, 0.0])
            .show(ui, |ui| {
                for (i, (label, value, tip)) in cells.iter().enumerate() {
                    ui.horizontal(|ui| {
                        // A Tab stop, so the tooltip opens on keyboard focus too (UI-14).
                        let number = ui.add(
                            egui::Label::new(RichText::new(value).size(14.0).strong())
                                .sense(crate::focus::info_sense()),
                        );
                        crate::focus::focus_ring(ui, &number);
                        number.tip(*tip);
                        ui.label(RichText::new(*label).small().color(DARK.muted));
                    });
                    if i % 2 == 1 {
                        ui.end_row();
                    }
                }
            });
    });
    ui.add_space(2.0);
}

/// A change the Geometry section asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GeometryEdit {
    /// Put a set in a role (`true`) or take it out.
    Role(SelectionRole, SelectionSetId, bool),
    /// New options for the boundary set (decision record 0176).
    Boundary(BoundaryOptions),
    /// What happens where the tool would break an avoid or check set.
    OnBreak(SelectionRole, SelectionSetId, OnBreak),
}

/// The choices of an avoid or check set's option, as the Geometry section
/// names them (decision records 0176 item 3 and 0229 item 1).
const ON_BREAK: [(OnBreak, &str, &str); 3] = [
    (
        OnBreak::CutShort,
        "Cut short",
        "Where the tool would break this set, the pass stops short of it and starts again \
         after it.",
    ),
    (
        OnBreak::Warn,
        "Warn only",
        "The path is kept where the tool would break this set: the tool is not kept clear of \
         it. A warning says how far along the path it breaks the set.",
    ),
    (
        OnBreak::Ignore,
        "Ignore",
        "The set limits nothing: the tool is not kept clear of it. Results says so in a note.",
    ),
];

/// Cut short's tooltip on a check set of rotary roughing, which keeps the
/// tool above the set rather than stopping the pass (decision record 0043
/// item 3; decision record 0229 item 1).
const CUT_SHORT_LIFTS: &str = "Where the tool would touch this set, it is lifted to stay the \
                               stock to leave above it; the material over the set is still \
                               roughed.";

/// Cut short's tooltip on an avoid or check set of swarf, which first lifts
/// the tool's tip up the face clear of the set (decision record 0491 items 1
/// and 3).
const CUT_SHORT_LIFTS_TIP: &str = "Where the tip of the tool would break this set, the tool is \
                                   first lifted up the face it cuts, by the least that keeps it \
                                   off the set, and a strip that wide is left at that end of the \
                                   face. Where no lift clears the set, such as a wall the side of \
                                   the tool meets, the pass stops short of it and starts again \
                                   after it. To keep the tool off a wall at an end of the face, \
                                   put that wall in an avoid set too.";

/// The tooltip of `choice` on a set in `role` where the strategy gives it one
/// of its own: Cut short lifts the tool on swarf's avoid and check sets and
/// on rotary roughing's check sets. `None` for the shared tooltip.
fn cut_short_tip(
    choice: OnBreak,
    role: SelectionRole,
    shown: SetOptionsShown,
) -> Option<&'static str> {
    if choice != OnBreak::CutShort {
        None
    } else if shown.cut_short_lifts_tip {
        Some(CUT_SHORT_LIFTS_TIP)
    } else if role == SelectionRole::Check && shown.check_lifts_tool {
        Some(CUT_SHORT_LIFTS)
    } else {
        None
    }
}

/// The options of the role itself that the strategy takes, under the role's
/// sets: the boundary's two limits (decision record 0176 item 3), with a
/// warning when both are off; for avoid and check, Warn only's sampling
/// note, once for the role when any of its sets is on Warn only (decision
/// 0696 item 5). Each avoid or check set's own choice is under its
/// name ([`set_choice`]).
fn role_options(
    ui: &mut egui::Ui,
    operation: &openchuck_app::project::Operation,
    role: SelectionRole,
    sets: &[SelectionSetId],
    summaries: &[SelectionSummary],
    shown: SetOptionsShown,
) -> Option<GeometryEdit> {
    let mut edit = None;
    let indent = crate::field_row::label_column(ui) + ui.spacing().item_spacing.x;
    let options = &operation.restriction_options;
    match role {
        SelectionRole::Boundary if shown.boundary => {
            let id = sets.first()?;
            let mut boundary = options.boundary;
            indented_wrapped(ui, indent, |ui| {
                let pass = ui
                    .checkbox(&mut boundary.limits_pass, "Limits the pass")
                    .tip(
                        "Cut only the rulings that lie inside the boundary, whole, so the pass \
                         stops, or splits with a retract, where the rulings leave it.",
                    );
                let tip = ui.checkbox(&mut boundary.limits_tip, "Limits the tip").tip(
                    "Raise the tool tip along each ruling so the bottom of the flank stops \
                         where the ruling enters the boundary. The far end of a ruling cannot \
                         be limited.",
                );
                if pass.changed() || tip.changed() {
                    edit = Some(GeometryEdit::Boundary(boundary));
                }
            });
            if options.boundary.limits_nothing() {
                let set = summaries
                    .iter()
                    .find(|s| s.id == *id)
                    .map_or_else(|| "(missing set)".to_owned(), |s| s.name.clone());
                indented_wrapped(ui, indent, |ui| {
                    marks::mark_beside(ui, ItemState::Warning, "Warning");
                    ui.label(
                        RichText::new(format!("The set '{set}' limits nothing."))
                            .color(DARK.warning),
                    );
                });
            }
        }
        SelectionRole::Avoid | SelectionRole::Check
            if shown.avoid_and_check
                && !shown.boundary
                && sets
                    .iter()
                    .any(|id| on_break(operation, role, *id) == OnBreak::Warn) =>
        {
            // These strategies use the shared sampled measurement (OI-970).
            // Explain its limitation even without a hit, once for the role.
            indented_wrapped(ui, indent, |ui| {
                marks::mark_beside(ui, ItemState::Warning, "Warning");
                ui.label(
                    RichText::new(
                        "Warn only samples the path and can miss a narrow set. No warning \
                         does not establish clearance; verify the cut before running G-code.",
                    )
                    .color(DARK.warning),
                );
            });
        }
        _ => {}
    }
    edit
}

/// The choice of avoid or check set `id` in `role`.
fn on_break(
    operation: &openchuck_app::project::Operation,
    role: SelectionRole,
    id: SelectionSetId,
) -> OnBreak {
    let options = &operation.restriction_options;
    if role == SelectionRole::Avoid {
        options.avoid(id)
    } else {
        options.check(id)
    }
    .on_break
}

/// An avoid or check set's choice, Cut short, Warn only or Ignore, just
/// under its name in the value column (decision records 0176 item 3 and
/// 0229; decision 0696 item 3).
fn set_choice(
    ui: &mut egui::Ui,
    role: SelectionRole,
    id: SelectionSetId,
    current: OnBreak,
    shown: SetOptionsShown,
) -> Option<GeometryEdit> {
    let indent = crate::field_row::label_column(ui) + ui.spacing().item_spacing.x;
    let mut edit = None;
    indented_wrapped(ui, indent, |ui| {
        for (choice, label, tip) in ON_BREAK {
            let tip = cut_short_tip(choice, role, shown).unwrap_or(tip);
            if ui
                .selectable_label(current == choice, label)
                .tip(tip)
                .clicked()
                && current != choice
            {
                edit = Some(GeometryEdit::OnBreak(role, id, choice));
            }
        }
    });
    edit
}

/// What a set's line in the Geometry section says of it (decision
/// 0696 items 2, 4 and 7).
struct SetLine<'a> {
    name: &'a str,
    /// The colour the view draws the set in (decision 0216).
    colour: egui::Color32,
    /// Why the set cannot be used: missing, or elements not found.
    problem: Option<String>,
    /// How many of its elements were not found, for the line.
    not_found: Option<String>,
    /// The set is on Ignore: greyed and struck through.
    ignored: bool,
}

/// The tooltip and accessible state of a set on Ignore (decision 0696
/// items 4 and 7).
const IGNORED: &str = "Ignored: this set limits nothing";

/// One set's line, under its role in the value column: its colour, its
/// name, and × at the right end to take it out of the role. A set with a
/// problem keeps its red border and reason; a set on Ignore is greyed and
/// struck through, says so in its tooltip and its accessible name, and has
/// no warning line (decision 0696 items 2, 4 and 7). True when × is
/// pressed.
fn set_line(ui: &mut egui::Ui, line: &SetLine<'_>) -> bool {
    let indent = crate::field_row::label_column(ui) + ui.spacing().item_spacing.x;
    let mut remove = false;
    ui.horizontal(|ui| {
        ui.add_space(indent);
        // The name first, then ×, so Tab follows the line from left to
        // right (decision 0696 item 7; reading order, decision 0677). ×'s
        // place at the right end is kept, so a long name is cut short
        // before it.
        let gap = ui.spacing().item_spacing.x;
        let cross_size = egui::vec2(ui.spacing().interact_size.y, ui.spacing().interact_size.y);
        let name_width = (ui.available_width() - cross_size.x - 2.0 * gap).max(0.0);
        ui.allocate_ui_with_layout(
            egui::vec2(name_width, cross_size.y),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_width(name_width);
                let (dot, _) = ui.allocate_exact_size(egui::vec2(10.0, 10.0), egui::Sense::hover());
                let colour = if line.ignored {
                    DARK.muted
                } else {
                    line.colour
                };
                ui.painter().circle_filled(dot.center(), 5.0, colour);
                let text = match &line.not_found {
                    Some(count) => format!("{} \u{b7} {count} not found", line.name),
                    None => line.name.to_owned(),
                };
                let mut rich = RichText::new(text);
                if line.problem.is_some() {
                    rich = rich.color(DARK.error);
                } else if line.ignored {
                    rich = rich.strikethrough().color(DARK.muted);
                }
                let tip = if line.ignored {
                    Some(IGNORED.to_owned())
                } else {
                    line.problem
                        .as_ref()
                        .map(|p| form_panel::refusal(p).replace(" Not applied.", ""))
                };
                let mut label = egui::Label::new(rich).truncate().selectable(false);
                if tip.is_some() {
                    // A Tab stop, so the tooltip opens on keyboard focus too
                    // (decision 0677 item 3).
                    label = label.sense(crate::focus::info_sense());
                }
                let response = ui.add(label);
                let spoken = if line.ignored {
                    format!("{}, ignored: this set limits nothing", line.name)
                } else {
                    line.name.to_owned()
                };
                response
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &spoken));
                if let Some(tip) = tip {
                    crate::focus::focus_ring(ui, &response);
                    response.tip(tip);
                }
            },
        );
        let mut cross =
            egui::Button::new(RichText::new("\u{d7}").color(if line.problem.is_some() {
                DARK.error
            } else {
                DARK.text
            }))
            .small();
        if line.problem.is_some() {
            cross = cross.stroke(Stroke::new(1.0, DARK.error));
        }
        let response = ui.add_sized(cross_size, cross);
        let name = line.name.to_owned();
        response.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                format!("Take {name} out of this role"),
            )
        });
        let tip = line.problem.as_ref().map_or_else(
            || "Take it out of this role".to_owned(),
            |p| {
                format!(
                    "{}\nClick to take it out of this role.",
                    form_panel::refusal(p).replace(" Not applied.", "")
                )
            },
        );
        remove = field_row::tip(response, &tip).clicked();
    });
    remove
}

/// A row that starts `indent` in, at the value column, and whose wrapped
/// lines start there too, never left of it (issue #609; decision 0440).
fn indented_wrapped<R>(ui: &mut egui::Ui, indent: f32, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.horizontal(|ui| {
        ui.add_space(indent);
        ui.horizontal_wrapped(add).inner
    })
    .inner
}

/// What the Geometry section says under the role that holds a set.
struct Notes<'a> {
    /// The warnings of sets reaching a held region or a tab (11.7).
    reach: &'a [String],
    /// The sets the strategy cannot use on this part (decision record 0209
    /// item 10).
    refusals: &'a [SetRefusal],
}

/// The Geometry section (section 8): Cut on, Contain within, Avoid and Check,
/// the roles of decision record 0032 item 5, each with its sets, a list to
/// add from and a button to remove. A set with a problem has a red border.
/// Each set's options that the strategy takes (`with_options`), under its
/// role (decision records 0176 item 3 and 0229). Under the role that holds a set reaching a held region or a
/// tab, the warning of 11.7 with "Show in view" and "Edit workholding"; under
/// the role that holds a set the strategy cannot use on this part, the
/// warning with the reason and what to do, before anything is generated
/// (decision record 0209 item 10).
/// One row of the Geometry section: a role, or for face-flow finishing the
/// part of Cut on that holds its face sets and the part that holds its guide
/// edge sets (OP-28; decision 0525, D3 and D4), with the kinds of set it
/// offers to add (`None`: every kind).
struct GeometryRow {
    label: &'static str,
    description: &'static str,
    sets: Vec<SelectionSetId>,
    kinds: Option<&'static [&'static str]>,
}

/// The rows for `role`: one, as the role, except Cut on for face-flow
/// finishing, which shows its face sets and its guide edge sets apart. Both
/// are the operation's selections; an edge set there is the guide, and
/// with none each face starts from its longest side.
fn geometry_rows(
    operation: &openchuck_app::project::Operation,
    role: SelectionRole,
    sets: &[SelectionSetId],
    summaries: &[SelectionSummary],
) -> Vec<GeometryRow> {
    if role != SelectionRole::Machine || operation.strategy != openchuck_app::path::face_flow::NAME
    {
        return vec![GeometryRow {
            label: role.name(),
            description: role.description(),
            sets: sets.to_vec(),
            kinds: None,
        }];
    }
    let is_edges = |id: &SelectionSetId| summaries.iter().any(|s| s.id == *id && s.kind == "edges");
    vec![
        GeometryRow {
            label: role.name(),
            description: "The faces to cut, each with passes along its guide.",
            sets: sets.iter().copied().filter(|id| !is_edges(id)).collect(),
            kinds: Some(&["faces", "triangles"]),
        },
        GeometryRow {
            label: "Guide edge",
            description: "The edges each face's passes run along. With none, each face \
                          starts from its longest side.",
            sets: sets.iter().copied().filter(|id| is_edges(id)).collect(),
            kinds: Some(&["edges"]),
        },
    ]
}

fn geometry(
    ui: &mut egui::Ui,
    operation: &openchuck_app::project::Operation,
    summaries: &[SelectionSummary],
    notes: &Notes<'_>,
    with_options: SetOptionsShown,
) -> (Option<GeometryEdit>, Option<ReachAction>) {
    let reach = notes.reach;
    let mut edit = None;
    let mut action = None;
    if summaries.is_empty() {
        ui.label(
            RichText::new("No selection sets yet. Make some with the Selection sets \"+\".")
                .color(DARK.muted),
        );
        return (None, None);
    }
    ui.label(
        RichText::new(openchuck_app::operation::empty_cut_on_hint(
            &operation.strategy,
        ))
        .color(DARK.muted),
    );
    for role in SelectionRole::ALL {
        let sets = members(operation, role);
        for row in geometry_rows(operation, role, &sets, summaries) {
            let GeometryRow {
                label: row_label,
                description: row_description,
                sets: row_sets,
                kinds,
            } = row;
            // The role's line: its name in the label column and its list
            // (decision 0696 item 1).
            ui.horizontal(|ui| {
                let (rect, _) = ui.allocate_exact_size(
                    egui::vec2(
                        crate::field_row::label_column(ui),
                        ui.spacing().interact_size.y,
                    ),
                    egui::Sense::hover(),
                );
                // A Tab stop that cannot be clicked, so the role's description
                // opens on keyboard focus too (UI-14).
                let label = ui.put(
                    rect,
                    egui::Label::new(RichText::new(row_label).color(DARK.muted))
                        .sense(crate::focus::info_sense()),
                );
                crate::focus::focus_ring(ui, &label);
                label.tip(row_description);
                let free: Vec<&SelectionSummary> = summaries
                    .iter()
                    .filter(|s| !sets.contains(&s.id) && kinds.is_none_or(|k| k.contains(&s.kind)))
                    .collect();
                if !free.is_empty() {
                    egui::ComboBox::from_id_salt(("role", row_label))
                        .selected_text("Add a set\u{2026}")
                        .show_ui(ui, |ui| {
                            for s in free {
                                if ui.selectable_label(false, &s.name).clicked() {
                                    edit = Some(GeometryEdit::Role(role, s.id, true));
                                }
                            }
                        });
                }
            });
            // Each set on its own line under the role, its choice under its
            // name, then its own notes (decision 0696 items 2 to 4).
            let choices = matches!(role, SelectionRole::Avoid | SelectionRole::Check)
                && with_options.avoid_and_check;
            for id in &row_sets {
                let place = summaries.iter().position(|s| s.id == *id);
                let summary = place.and_then(|i| summaries.get(i));
                let current = choices.then(|| on_break(operation, role, *id));
                let [r, g, b] = crate::selection_panel::set_rgb(
                    summary.and_then(|s| s.colour.as_deref()),
                    place.unwrap_or_default(),
                );
                let line = SetLine {
                    name: summary.map_or("(missing set)", |s| s.name.as_str()),
                    colour: egui::Color32::from_rgb(r, g, b),
                    problem: summary.and_then(|s| s.problem.clone()),
                    not_found: summary
                        .filter(|s| s.problem.is_some())
                        .map(SelectionSummary::counted),
                    ignored: current == Some(OnBreak::Ignore),
                };
                if set_line(ui, &line) {
                    edit = Some(GeometryEdit::Role(role, *id, false));
                }
                if let Some(current) = current
                    && let Some(e) = set_choice(ui, role, *id, current, with_options)
                {
                    edit = Some(e);
                }
                // The set's warning of reaching a held region or a tab
                // (11.7), once under it.
                let Some(s) = summary else {
                    continue;
                };
                let quoted = format!("'{}'", s.name);
                for note in reach.iter().filter(|n| n.contains(&quoted)) {
                    indented_wrapped(
                        ui,
                        crate::field_row::label_column(ui) + ui.spacing().item_spacing.x,
                        |ui| {
                            marks::mark_beside(ui, ItemState::Warning, "Warning");
                            ui.label(RichText::new(note).color(DARK.warning));
                            if ui.link("Show in view").clicked() {
                                action = Some(ReachAction::Show(
                                    *id,
                                    crate::workholding_panel::reached_item(note),
                                ));
                            }
                            if ui.link("Edit workholding").clicked() {
                                action = Some(ReachAction::EditWorkholding);
                            }
                        },
                    );
                }
            }
        }
        // The role's own options, for a strategy that takes them (decision
        // record 0176).
        if let Some(e) = role_options(ui, operation, role, &sets, summaries, with_options) {
            edit = Some(e);
        }
        // A set the strategy cannot use here, under the role that holds it
        // (decision record 0209 item 10).
        for refusal in notes.refusals.iter().filter(|r| r.role == role) {
            indented_wrapped(
                ui,
                crate::field_row::label_column(ui) + ui.spacing().item_spacing.x,
                |ui| {
                    marks::mark_beside(ui, ItemState::Warning, "Warning");
                    ui.label(RichText::new(&refusal.text).color(DARK.warning));
                },
            );
        }
    }
    (edit, action)
}

/// The key of a setup row in the form state.
fn setup_key(row: &SetupRow) -> String {
    setup_field_key(row.field)
}

/// The form key of a setup row editing `field`.
pub(super) fn setup_field_key(field: openchuck_app::setup_form::SetupField) -> String {
    format!("\u{0}setup {field:?}")
}

/// The section of the setup inspector that holds `field`.
pub(super) fn setup_field_section(field: openchuck_app::setup_form::SetupField) -> SetupPart {
    use openchuck_app::setup_form::SetupField;
    match field {
        SetupField::PartOffset => SetupPart::PartPosition,
        SetupField::WorkZeroX
        | SetupField::SafeRadius
        | SetupField::SafeZ
        | SetupField::MinClearance
        | SetupField::StockMargin => SetupPart::WorkOffset,
        _ => SetupPart::Stock,
    }
}

/// Draws setup rows. Returns each setup a committed value made, in order,
/// each from the one before, with the key of the row it came from: a value
/// is committed only when the setup with it passes the checks storing it
/// makes, tabs and held regions included. A refused value stays in its field
/// with the reason (section 8); one refused because the tabs or held regions
/// would no longer fit is checked again each frame, and once they allow it
/// the field says Enter applies it (issue #870, the owner's answer A).
fn rows(
    ui: &mut egui::Ui,
    state: &mut field_row::FieldState,
    setup: &Setup,
    machine: Option<&openchuck_app::setup::MachineProfile>,
    rows: &[SetupRow],
    known_materials: &[String],
) -> Vec<(Setup, Option<String>)> {
    let mut edited: Vec<(Setup, Option<String>)> = Vec::new();
    for row in rows {
        let key = setup_key(row);
        let current = edited.last().map_or(setup, |(s, _)| s).clone();
        let whole = |text: &str| {
            let s = setup_form::apply(&current, machine, row.field, text)?;
            openchuck_app::project::check_setup_values(&s)
                .map(|()| s.clone())
                .map_err(|e| setup_form::refusal(&s, row.label, &e))
        };
        // A value refused for the tabs or held regions, or allowed since and
        // still waiting for its Enter, is checked again against the setup
        // as it is now: refused again if it no longer fits.
        let waiting = state.in_conflict(&key).map(str::to_owned).or_else(|| {
            state
                .is_forgiven(&key)
                .then(|| state.typed(&key).map(str::to_owned))
                .flatten()
        });
        if let Some(typed) = waiting {
            match whole(&typed) {
                Ok(_) => state.forgive(&key),
                Err(reason) => state.refuse_conflict(&key, &typed, reason),
            }
        }
        let ready = state.is_forgiven(&key).then_some(());
        let validate = |text: &str| setup_form::apply(setup, machine, row.field, text).map(|_| ());
        let field = row.field;
        let label = row.label;
        let machine_copy = machine.cloned();
        // The setup as it would be stored is checked once every pending
        // field is in it, with the same checks the change makes, tabs and
        // held regions included: Keep refuses before it applies any value
        // (decision record 0233 item 4; issue #870), and applies the values
        // kept together as one step (the owner's answer A to Q8).
        let preflight = crate::pending_edits::preflight_whole(
            egui::Id::unique(("setup fields", setup.id)),
            setup.clone(),
            move |setup, text| setup_form::apply(setup, machine_copy.as_ref(), field, text),
            move |setup| {
                openchuck_app::project::check_setup_values(setup)
                    .map_err(|e| setup_form::refusal(setup, label, &e))
            },
        );
        let outcome = field_row::text_row(
            ui,
            state,
            &TextRow {
                key: &key,
                label: row.label,
                description: row.description,
                unit: row.unit,
                range: row.range,
                applied: row.value.clone(),
                hint: row.hint.clone(),
                problem: None,
                reset: false,
                enabled: true,
                focus: false,
                warned: ready.map(|()| READY),
                needs: None,
                scroll_to: false,
                number: !row.unit.is_empty(),
                compact: false,
                validate: Some(&validate),
                preflight: Some(preflight),
            },
        );
        if let Outcome::Commit(typed) = outcome {
            // A material typed in another spelling of a known one takes the
            // known spelling, so the tools' cutting data is found (decision
            // 0196).
            let typed = if row.field == setup_form::SetupField::Material {
                openchuck_app::materials::canonical_material(known_materials, &typed)
            } else {
                typed
            };
            // Keep has already checked the setup with all the values it
            // confirms together; an in-between setup is not checked, so a
            // pair valid only together is kept (Q8).
            let kept = matches!(
                crate::pending_edits::mode(ui.ctx()),
                crate::pending_edits::Mode::Keep(_)
            );
            match setup_form::apply(&current, machine, row.field, &typed) {
                Ok(s) if kept => edited.push((s, Some(key))),
                Ok(_) => match whole(&typed) {
                    Ok(s) => edited.push((s, Some(key))),
                    Err(reason) => state.refuse_conflict(&key, &typed, reason),
                },
                Err(reason) => state.refuse(&key, &typed, format!("{reason} Not applied.")),
            }
        }
    }
    edited
}

/// What a value refused for the tabs or held regions says once they allow
/// it (issue #870).
const READY: &str = "The tabs and held regions now allow this value. Press Enter to apply it.";

/// The Tool section's Material preset row (issue 197; decision record
/// 0230): the list of the setup's material and the tool's other materials, a
/// warning triangle when the chosen one is not the setup's, and why no preset
/// applies when none does. Returns the material chosen this frame, `None`
/// inside for the setup's.
fn preset_row(
    ui: &mut egui::Ui,
    preset: &openchuck_app::preset::MaterialPreset,
) -> Option<Option<String>> {
    use openchuck_app::preset::PresetState;
    let labels: Vec<&str> = preset.choices.iter().map(|c| c.label.as_str()).collect();
    let dropped = preset.state == PresetState::Dropped;
    // A dropped preset has no current entry, so choosing any applies it.
    let current = (!dropped)
        .then(|| {
            preset
                .choices
                .iter()
                .position(|c| c.material == preset.chosen)
        })
        .flatten();
    let shown = match current.and_then(|i| labels.get(i)) {
        Some(label) => *label,
        None => "No preset",
    };
    // "No preset" is said in the box, with why in its tooltip, so an edit
    // that drops the preset moves no row (UI-16).
    let help = match (&preset.message, dropped) {
        (Some(message), true) => format!("{message}\n\n{}", crate::run_panel::PRESET_HELP),
        _ => crate::run_panel::PRESET_HELP.to_owned(),
    };
    let chosen = field_row::list_row(
        ui,
        "operation preset",
        "Material preset",
        &help,
        (&labels, current),
        shown,
    )
    .and_then(|i| preset.choices.get(i))
    .map(|c| c.material.clone());
    if let Some(why) = &preset.differs {
        field_row::warning_line(ui, why);
    }
    if let Some(message) = preset.message.as_ref().filter(|_| !dropped) {
        field_row::note_line(ui, message, DARK.warning);
    }
    chosen
}

/// The pick of a known material under the Material row: the names the tools
/// of the project and the library have cutting data for (decision 0196).
fn material_pick(
    ui: &mut egui::Ui,
    setup: &Setup,
    known: &[String],
) -> Option<(Setup, Option<String>)> {
    if known.is_empty() {
        return None;
    }
    let mut picked = None;
    ui.horizontal(|ui| {
        ui.add_space(crate::field_row::label_column(ui) + ui.spacing().item_spacing.x);
        egui::ComboBox::from_id_salt(("setup material pick", setup.id))
            .selected_text("Pick\u{2026}")
            .show_ui(ui, |ui| {
                for name in known {
                    let current = setup.material.as_deref() == Some(name.as_str());
                    if ui.selectable_label(current, name).clicked() && !current {
                        let mut edited = setup.clone();
                        edited.material = Some(name.clone());
                        picked = Some((edited, None));
                    }
                }
            })
            .response
            .tip(
                "Materials the project's and the library's tools have cutting data for. A \
                 material that matches one of them gets that tool's speeds and feeds.",
            );
    });
    picked
}

/// The Stock section's offer to import a blank when the project holds no
/// model but the part.
pub(super) const IMPORT_BLANK: &str = "Import the blank's model\u{2026}";

/// The Stock section (SET-03; 11.3): the shape as a segmented control, its
/// sizes, and the material.
#[allow(clippy::too_many_arguments)]
fn stock_section(
    ui: &mut egui::Ui,
    state: &mut field_row::FieldState,
    setup: &Setup,
    machine: Option<&openchuck_app::setup::MachineProfile>,
    blank: Option<&openchuck_app::setup::Stock>,
    models: &[openchuck_app::project::ModelRef],
    part: Option<openchuck_app::setup::PartExtent>,
    known_materials: &[String],
    import_blank: &mut bool,
) -> Vec<(Setup, Option<String>)> {
    let shapes: Vec<&str> = StockShape::ALL.iter().map(|s| s.name()).collect();
    let current = StockShape::of(setup.stock.as_ref())
        .and_then(|s| StockShape::ALL.iter().position(|a| *a == s));
    if setup.stock.is_none() {
        ui.label(RichText::new("No stock yet: choose its shape.").color(DARK.warning));
    }
    let mut chosen_shape = None;
    if let Some(i) = field_row::choice_row(
        ui,
        "stock shape",
        "Shape",
        "A cylinder on the rotary axis, a box, the model's bounding box plus an offset, or \
             a solid imported from one of the project's models \u{2014} a casting, or a blank \
             cut by hand.",
        &shapes,
        current,
        true,
    ) && let Some(shape) = StockShape::ALL.get(i)
    {
        chosen_shape = Some(*shape);
    }
    // Imported takes the first model that is not the part, so choosing it
    // has something to read at once; the Solid row then offers the rest.
    // With no such model there is nothing to take: the section says what
    // is needed until another shape is chosen or the blank is imported
    // (SET-04, NFR-07; decision record 0748 item 9).
    let blank_model = models
        .iter()
        .find(|m| Some(m.id) != setup.part)
        .map(|m| m.id);
    let wanted = egui::Id::unique(("imported stock wanted", setup.id));
    if let Some(shape) = chosen_shape {
        let unmet = shape == StockShape::Imported && blank_model.is_none();
        ui.data_mut(|d| d.insert_temp(wanted, unmet));
        if unmet {
            chosen_shape = None;
        }
    }
    if blank_model.is_none() && ui.data(|d| d.get_temp::<bool>(wanted).unwrap_or(false)) {
        ui.label(
            RichText::new(
                "Imported stock needs the blank's model in the project, imported as the part \
                 was.",
            )
            .color(DARK.warning),
        );
        if ui
            .button(IMPORT_BLANK)
            .tip("Choose the blank's file. Once it is added, it becomes this setup's stock.")
            .clicked()
        {
            *import_blank = true;
        }
    }
    // An imported solid has no numbers to edit, so the section says what it
    // measures instead: the blank's extent and how far it reaches from the
    // rotary axis, which is what decides whether it clears (SET-04,
    // SET-06; decision record 0748).
    if setup.stock.as_ref().is_some_and(|s| s.model().is_some()) {
        match blank {
            Some(stock) => {
                if let Some(b) = stock.bounds(None) {
                    field_row::read_only_row(
                        ui,
                        "Size",
                        "mm",
                        format!(
                            "{:.3} along the axis, {:.3} by {:.3} across",
                            b.max.x - b.min.x,
                            b.max.y - b.min.y,
                            b.max.z - b.min.z
                        ),
                    );
                }
                if let Some(r) = stock.radius(None) {
                    field_row::read_only_row(
                        ui,
                        "Reaches",
                        "mm",
                        format!("{:.3} from the rotary axis", r.0),
                    );
                }
            }
            None => {
                ui.label(
                    RichText::new("This stock's model cannot be read; the Messages say why.")
                        .color(DARK.warning),
                );
            }
        }
    }
    let mut edited: Vec<_> = rows(
        ui,
        state,
        setup,
        machine,
        &setup_form::stock_rows(models, setup),
        known_materials,
    )
    .into_iter()
    .collect();
    let picked = material_pick(ui, setup, known_materials);
    if let Some((picked, _)) = picked {
        let mut current = edited.last().map(|(s, _)| s).unwrap_or(setup).clone();
        current.material = picked.material;
        edited.push((current, None));
    }
    if let Some(shape) = chosen_shape {
        let current = edited.last().map(|(s, _)| s).unwrap_or(setup);
        edited.push((
            setup_form::with_stock_shape(current, shape, part.as_ref(), blank_model),
            None,
        ));
    }
    edited
}

/// The Work offset and clearance section (SET-05, SET-06; 11.3): the
/// register, the zero position (read-only, decision 0011 item 1), the zero's
/// X, the safe radius and the safe Z, the minimum clearance, Clearance from
/// stock with its margin, and the clearance in use (decision 0495).
fn clearance_section(
    ui: &mut egui::Ui,
    state: &mut field_row::FieldState,
    setup: &Setup,
    machine: Option<&openchuck_app::setup::MachineProfile>,
    blank: Option<&openchuck_app::setup::Stock>,
    part: Option<&openchuck_app::setup::PartExtent>,
) -> Vec<(Setup, Option<String>)> {
    let (names, current) = setup_form::registers(setup);
    let chosen_register = field_row::choice_row(
        ui,
        "work offset",
        "Work offset",
        "The controller's work offset register the program uses.",
        &names,
        Some(current),
        true,
    );
    field_row::read_only_row(
        ui,
        "Zero position",
        "The work zero lies on the rotary axis.",
        "On the A axis (Y0 Z0)",
    );
    let mut edited: Vec<_> = rows(
        ui,
        state,
        setup,
        machine,
        &setup_form::clearance_rows(setup, machine),
        &[],
    )
    .into_iter()
    .collect();
    let from_stock = field_row::flag_row(
        ui,
        "Clearance from stock",
        "Grow the safe radius to the stock's radius plus the margin, and to the minimum \
         clearance, and lift the safe Z to at least that radius. It never lowers the \
         clearance, and follows the stock when it changes.",
        setup_form::clearance_from_stock(setup),
        true,
    );
    if let Some(line) = setup_form::clearance_in_use(setup, machine, blank, part) {
        field_row::note_line(ui, &line, DARK.muted);
    }
    if let Some(on) = from_stock {
        let current = edited.last().map(|(s, _)| s).unwrap_or(setup);
        edited.push((setup_form::with_clearance_from_stock(current, on), None));
    }
    if let Some(register) = chosen_register {
        let current = edited.last().map(|(s, _)| s).unwrap_or(setup);
        edited.push((setup_form::with_register(current, register), None));
    }
    edited
}

impl Shell {
    /// Renames `item` as one undoable command, or says why not.
    pub(super) fn rename_checked(&mut self, item: ItemRef, name: &str) -> Result<(), String> {
        let Some(app) = &mut self.app else {
            return Ok(());
        };
        let name = name.trim();
        if name.is_empty() {
            return Err("A name cannot be empty. Not applied.".to_owned());
        }
        let project = app.project();
        let replaced = match item {
            ItemRef::Operation(id) => project.operation(id).cloned().map(|mut o| {
                o.name = name.to_owned();
                Item::Operation(o)
            }),
            ItemRef::Setup(id) => project.setup(id).cloned().map(|mut s| {
                s.name = name.to_owned();
                Item::Setup(s)
            }),
            ItemRef::Tool(id) => {
                project
                    .tools()
                    .iter()
                    .find(|t| t.id == id)
                    .cloned()
                    .map(|mut t| {
                        t.name = name.to_owned();
                        Item::Tool(t)
                    })
            }
            ItemRef::SelectionSet(id) => project
                .selection_sets()
                .iter()
                .find(|s| s.id == id)
                .cloned()
                .map(|mut s| {
                    s.name = name.to_owned();
                    Item::SelectionSet(s)
                }),
            ItemRef::Model(_) | ItemRef::SetupPart(..) => None,
        };
        match replaced {
            Some(item) => app
                .execute(Command::Replace(item))
                .map_err(|e| form_panel::refusal(&e.to_string())),
            // A model is named by its file, and a setup's part by the setup.
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod cut_short_tests {
    use super::{CUT_SHORT_LIFTS, CUT_SHORT_LIFTS_TIP, OnBreak, SelectionRole, cut_short_tip};
    use openchuck_app::SetOptionsShown;

    /// Decision record 0491 items 1 and 3: on swarf, Cut short's tooltip
    /// says the tip is lifted first, that a strip is left, and that a wall
    /// at an end of the face can be put in an avoid set; rotary roughing's
    /// check sets keep theirs, and every other choice and strategy the
    /// shared one.
    #[test]
    fn req_op_02_req_op_07_swarf_cut_short_says_the_tip_is_lifted_first() {
        let swarf = SetOptionsShown {
            boundary: true,
            avoid_and_check: true,
            check_lifts_tool: false,
            cut_short_lifts_tip: true,
        };
        for role in [SelectionRole::Avoid, SelectionRole::Check] {
            assert_eq!(
                cut_short_tip(OnBreak::CutShort, role, swarf),
                Some(CUT_SHORT_LIFTS_TIP)
            );
            assert_eq!(cut_short_tip(OnBreak::Warn, role, swarf), None);
            assert_eq!(cut_short_tip(OnBreak::Ignore, role, swarf), None);
        }
        assert!(CUT_SHORT_LIFTS_TIP.contains("first lifted up the face"));
        assert!(CUT_SHORT_LIFTS_TIP.contains("put that wall in an avoid set"));
        let roughing = SetOptionsShown {
            avoid_and_check: true,
            check_lifts_tool: true,
            ..SetOptionsShown::default()
        };
        assert_eq!(
            cut_short_tip(OnBreak::CutShort, SelectionRole::Check, roughing),
            Some(CUT_SHORT_LIFTS)
        );
        assert_eq!(
            cut_short_tip(OnBreak::CutShort, SelectionRole::Avoid, roughing),
            None
        );
        let helical = SetOptionsShown {
            avoid_and_check: true,
            ..SetOptionsShown::default()
        };
        assert_eq!(
            cut_short_tip(OnBreak::CutShort, SelectionRole::Check, helical),
            None
        );
    }
}

#[cfg(test)]
mod geometry_row_tests {
    use super::{GeometryRow, SelectionRole, SelectionSetId, SelectionSummary, geometry_rows};
    use openchuck_app::project::id::{ModelId, OperationId, SetupId};
    use openchuck_app::project::{Operation, OrderKey};

    fn summary(id: SelectionSetId, kind: &'static str) -> SelectionSummary {
        SelectionSummary {
            id,
            name: kind.to_owned(),
            model: ModelId::new(),
            model_path: None,
            kind,
            count: 1,
            uses: Vec::new(),
            problem: None,
            colour: None,
        }
    }

    fn operation(strategy: &str, selections: Vec<SelectionSetId>) -> Operation {
        Operation {
            enabled: true,
            id: OperationId::new(),
            order: OrderKey::default(),
            name: "Op".into(),
            setup: SetupId::new(),
            strategy: strategy.into(),
            tool: None,
            selections,
            boundary: None,
            avoid: Vec::new(),
            check: Vec::new(),
            restriction_options: Default::default(),
            spindle_speed: None,
            material: None,
            parameters: Default::default(),
        }
    }

    fn labels(rows: &[GeometryRow]) -> Vec<(&str, Vec<SelectionSetId>)> {
        rows.iter().map(|r| (r.label, r.sets.clone())).collect()
    }

    /// OP-28, decision 0525 D3 and D4: face-flow finishing's Cut on shows its
    /// face sets and, apart, its guide edge sets, each offering only its own
    /// kind; every other strategy and role keeps one row per role.
    #[test]
    fn req_op_28_face_flow_shows_its_guide_edge_sets_apart_from_its_faces() {
        let (faces, edges) = (SelectionSetId::new(), SelectionSetId::new());
        let summaries = [summary(faces, "faces"), summary(edges, "edges")];
        let sets = vec![faces, edges];
        let flow = operation(openchuck_app::path::face_flow::NAME, sets.clone());
        let rows = geometry_rows(&flow, SelectionRole::Machine, &sets, &summaries);
        assert_eq!(
            labels(&rows),
            vec![
                (SelectionRole::Machine.name(), vec![faces]),
                ("Guide edge", vec![edges])
            ]
        );
        assert_eq!(rows[1].kinds, Some(&["edges"][..]));
        assert!(rows[1].description.contains("longest side"));
        for role in [SelectionRole::Avoid, SelectionRole::Check] {
            assert_eq!(geometry_rows(&flow, role, &[], &summaries).len(), 1);
        }
        let follow = operation(openchuck_app::path::edge_following::NAME, sets.clone());
        let rows = geometry_rows(&follow, SelectionRole::Machine, &sets, &summaries);
        assert_eq!(labels(&rows), vec![(SelectionRole::Machine.name(), sets)]);
        assert_eq!(rows[0].kinds, None);
    }
}
