// SPDX-License-Identifier: AGPL-3.0-or-later
//! The window's regions (specification section 3): the title bar with the
//! menus and the save state, the workflow bar with the steps (section 4),
//! the project panel, the inspector and the dock with their collapse rails
//! and splitters, the viewport with its toolbar and legend strips, the
//! footer with the primary action (sections 5 and 10), and the empty state
//! (section 11.1). The panel layout and the scale are kept per user (UI-15,
//! UI-16; decision record 0117).

use crate::focus::KeepFocus as _;
use crate::focus::Tip as _;
use std::time::{Duration, Instant};

use eframe::egui::{self, Color32, RichText, Stroke};
use openchuck_app::overview::{ItemStatus, Overview, PrimaryAction, Step, StepHealth, StepState};
use openchuck_app::settings::{SCALE_RANGE, region};
use openchuck_viewport::{DisplayMode, Projection, StandardView};

use super::{
    Dialog, EXPORT, HISTORY, IMPORT, NEW, Next, OPEN, REDO, SAVE, Selection, Shell, UNDO, marks,
};
use crate::theme::{DARK, RADIUS};
use crate::toolbar;
use crate::viewport::ViewStep;
use crate::viewport_toolbar::directions_unavailable;

/// The three regions that collapse to a rail (Ctrl 1, 2 and 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Region {
    Project,
    Inspector,
    Dock,
}

impl Region {
    pub(super) const ALL: [Self; 3] = [Self::Project, Self::Inspector, Self::Dock];

    fn name(self) -> &'static str {
        match self {
            Self::Project => "project panel",
            Self::Inspector => "inspector",
            Self::Dock => "dock",
        }
    }

    fn key(self) -> &'static str {
        match self {
            Self::Project => "Ctrl 1",
            Self::Inspector => "Ctrl 2",
            Self::Dock => "Ctrl 3",
        }
    }
}

/// Regions the small-window rule has collapsed for now, without changing
/// what the user chose (specification section 3, "Smallest window").
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct AutoCollapse {
    dock: bool,
    inspector: bool,
    /// The user opened the region the rule closed; it stays open until the
    /// window is large again.
    dock_kept_open: bool,
    inspector_kept_open: bool,
}

/// The compact-window threshold, in logical pixels: below it the dock
/// collapses first, then the inspector (UI-16; specification section 3,
/// "Window size"; decision 0706 kept it at 1366 by 768, the owner's answer
/// Q4 A).
pub(super) const COMPACT_WINDOW: egui::Vec2 = egui::vec2(1366.0, 768.0);
/// The narrowest the viewport may get before the inspector collapses too.
const NARROWEST_VIEW: f32 = 420.0;
/// The width of a collapsed side panel's rail.
const RAIL: f32 = 28.0;
/// How long the settings wait after a change before they are written.
/// The scales the View menu offers, in percent (issue 141; NFR-15).
pub(super) const UI_SCALES: [u32; 5] = [80, 90, 100, 110, 120];
const SETTINGS_DELAY: Duration = Duration::from_secs(1);

/// Heights of the bars (specification section 3).
pub(super) const TITLE_BAR: f32 = 32.0;
const WORKFLOW_BAR: f32 = 44.0;
const FOOTER: f32 = 48.0;
const LEGEND_STRIP: f32 = 36.0;

/// The keys, for Help > Keyboard shortcuts (specification section 16), each
/// key written once so the list can be checked against the section. The keys
/// the section names that are not built yet (Ctrl K, S, M and B) are
/// left out.
pub(super) const KEY_MAP: &[(&str, &str)] = &[
    ("Ctrl N, Ctrl O, Ctrl S", "New, open, save project"),
    ("Ctrl I", "Import model"),
    ("Ctrl E", "Post and export"),
    ("Ctrl Z", "Undo"),
    ("Ctrl Y, Ctrl Shift Z", "Redo"),
    ("Ctrl H", "Undo history"),
    ("Alt 1 to Alt 4", "Workflow steps"),
    ("Alt 5", "Post and export (as Ctrl E)"),
    (
        "Ctrl 1, Ctrl 2, Ctrl 3",
        "Collapse the project panel, inspector, dock",
    ),
    (
        "Ctrl +, Ctrl −, Ctrl 0",
        "Scale the interface up, down, back to 100 %",
    ),
    ("F, V", "Fit the view; show or hide"),
    (
        "1, 3, 7, 0",
        "Front, right, top, isometric view (top row or number pad)",
    ),
    ("N", "New operation"),
    ("G or F5", "Generate every stale operation"),
    (
        "Shift G or Shift F5",
        "Generate the selected operation, and the ones before it",
    ),
    (
        "Ctrl Shift G",
        "Regenerate all: make every operation again, ignoring the kept results",
    ),
    (
        "Ctrl D, Del, F2",
        "Duplicate, delete, rename the selected item",
    ),
    (
        "Alt ↑, Alt ↓",
        "Move the selected operation earlier or later",
    ),
    (
        "Q, W, E, R",
        "Select one, flood fill, by angle, same direction (while picking); on an edge, Q, W and E are select one, chain and smooth chain",
    ),
    ("Ctrl Enter", "Apply the workholding draft"),
    ("Space", "Play or pause the simulation"),
    ("←, →", "Step the simulation back or on"),
    ("Shift ←, Shift →", "Go to the previous or next operation"),
    ("[, ]", "On Simulate, go to deviation point A or B"),
    (
        "Tab, Shift Tab",
        "Move to the next or previous control; its tooltip opens with it",
    ),
    (
        "Esc",
        "Cancel the running job, leave picking, close a pop-up, or close a tool window as its Close does; on Simulate, with no job running, stop colouring the cut part",
    ),
];

/// A status chip in the words of the item's mark (specification section 8).
pub(super) fn status_chip(ui: &mut egui::Ui, status: Option<&ItemStatus>) {
    if let Some(status) = status {
        ui.horizontal(|ui| {
            marks::mark(ui, status.state, &status.cause);
            ui.label(RichText::new(status.state.name()).small());
        });
    }
}

/// A small bordered chip, measured and drawn in one rectangle so its place
/// does not depend on the layout it is in (see `field_row::chip`).
pub(crate) fn chip(ui: &mut egui::Ui, text: &str) -> egui::Response {
    let colour = ui.visuals().text_color();
    crate::field_row::chip(ui, text, colour)
}

/// The filled primary button (specification sections 5 and 14.1).
pub(crate) fn primary_button(ui: &mut egui::Ui, label: &str, enabled: bool) -> egui::Response {
    let button = egui::Button::new(RichText::new(label).color(Color32::WHITE).strong())
        .fill(DARK.primary)
        .stroke(Stroke::new(1.0, DARK.primary_border))
        .min_size(egui::vec2(0.0, 28.0));
    ui.add_enabled(enabled, button)
}

impl Shell {
    /// Reveal the operation inspector after guarded Simulate-row navigation,
    /// including when the small-window rule would otherwise close it again.
    pub(super) fn reveal_operation_inspector(&mut self) {
        self.settings.inspector.collapsed = false;
        self.auto_collapsed.inspector = false;
        self.auto_collapsed.inspector_kept_open = true;
        self.settings_touched();
    }

    /// Collapses or opens `region` (Ctrl 1, 2 and 3; the chevrons).
    pub(super) fn toggle_region(&mut self, region: Region) {
        if region == Region::Inspector && self.defer(move |s| s.toggle_region(region)) {
            return;
        }
        let layout = match region {
            Region::Project => &mut self.settings.project_panel,
            Region::Inspector => &mut self.settings.inspector,
            Region::Dock => &mut self.settings.dock,
        };
        let auto = match region {
            Region::Project => false,
            Region::Inspector => self.auto_collapsed.inspector,
            Region::Dock => self.auto_collapsed.dock,
        };
        // A region the small-window rule closed opens on the user's word.
        if auto {
            layout.collapsed = false;
            match region {
                Region::Inspector => {
                    self.auto_collapsed.inspector = false;
                    self.auto_collapsed.inspector_kept_open = true;
                }
                Region::Dock => {
                    self.auto_collapsed.dock = false;
                    self.auto_collapsed.dock_kept_open = true;
                }
                Region::Project => {}
            }
        } else {
            layout.collapsed = !layout.collapsed;
        }
        self.settings_touched();
    }

    pub(super) fn collapsed(&self, region: Region) -> bool {
        match region {
            Region::Project => self.settings.project_panel.collapsed,
            Region::Inspector => self.settings.inspector.collapsed || self.auto_collapsed.inspector,
            Region::Dock => self.settings.dock.collapsed || self.auto_collapsed.dock,
        }
    }

    /// Notes that the settings changed; they are written a moment later.
    pub(super) fn settings_touched(&mut self) {
        self.settings_changed = Some(Instant::now());
    }

    /// Writes the settings if they changed a while ago, and follows the
    /// scale the user chose with egui's own keys, within its range.
    pub(super) fn settings_frame(&mut self, ctx: &egui::Context) {
        let zoom = ctx.zoom_factor();
        let clamped = zoom.clamp(SCALE_RANGE.0, SCALE_RANGE.1);
        if (clamped - zoom).abs() > f32::EPSILON {
            ctx.set_zoom_factor(clamped);
        }
        if (clamped - self.settings.scale).abs() > 0.001 && self.bench.is_none() {
            self.settings.scale = clamped;
            self.settings_touched();
        }
        // The window's size and whether it is maximised are part of its
        // layout (UI-15); a maximised window keeps its normal size, so the
        // next start opens maximised or centred at that size (UI-16).
        if self.bench.is_none()
            && let Some((rect, state)) = ctx.input(|i| {
                let info = i.viewport();
                info.inner_rect
                    .map(|rect| (rect, crate::window_start::state(info)))
            })
        {
            // In the window's logical pixels, as the platform sizes it: egui's
            // points are those divided by the scale.
            let size = [
                (rect.width() * zoom).round(),
                (rect.height() * zoom).round(),
            ];
            if self.settings.window_seen(size, state) {
                self.settings_touched();
            }
        }
        if let Some(at) = self.settings_changed {
            if at.elapsed() >= SETTINGS_DELAY {
                self.save_settings();
            } else {
                ctx.request_repaint_after(SETTINGS_DELAY);
            }
        }
    }

    /// Writes the settings now, if they changed. A failure is a message,
    /// never a dialog: nothing the user asked for failed.
    pub(super) fn save_settings(&mut self) {
        if self.settings_changed.take().is_none() {
            return;
        }
        if let Some(file) = &self.settings_file
            && let Err(e) = file.save(&self.settings)
        {
            self.settings_problem = Some(format!(
                "Your settings could not be kept on this computer: {e}"
            ));
            self.overview_dirty = true;
        }
    }

    /// The compact-window rule: below 1366 × 768 the dock collapses, and the
    /// inspector too when the viewport would get narrower than it can use.
    fn small_window(&mut self, screen: egui::Vec2) {
        let small = screen.x < COMPACT_WINDOW.x || screen.y < COMPACT_WINDOW.y;
        if !small {
            self.auto_collapsed.dock_kept_open = false;
            self.auto_collapsed.inspector_kept_open = false;
        }
        self.auto_collapsed.dock =
            small && !self.settings.dock.collapsed && !self.auto_collapsed.dock_kept_open;
        let side =
            |l: &openchuck_app::settings::PanelLayout| if l.collapsed { RAIL } else { l.size };
        let view = screen.x - side(&self.settings.project_panel) - side(&self.settings.inspector);
        self.auto_collapsed.inspector = small
            && view < NARROWEST_VIEW
            && !self.settings.inspector.collapsed
            && !self.auto_collapsed.inspector_kept_open;
    }

    /// Lays out every region and draws it (specification section 3).
    pub(super) fn layout(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.small_window(ctx.content_rect().size());
        egui::Panel::top("title bar")
            .exact_size(TITLE_BAR)
            .frame(bar_frame())
            .show(ui, |ui| {
                crate::focus::region(ui, crate::focus::main_window::MENUS, |ui| {
                    self.title_bar(ui)
                });
            });
        egui::Panel::top("workflow bar")
            .exact_size(WORKFLOW_BAR)
            .show(ui, |ui| self.workflow_bar(ui));
        egui::Panel::bottom("footer")
            .exact_size(FOOTER)
            .frame(bar_frame())
            .show(ui, |ui| {
                crate::focus::region(ui, crate::focus::main_window::FOOTER, |ui| self.footer(ui));
            });
        self.side_panel(ui, Region::Project);
        self.side_panel(ui, Region::Inspector);
        self.viewport.set_picking(matches!(
            self.selected,
            Some(Selection::Picking | Selection::Set(_))
        ));
        self.viewport.set_pick_filter(self.selection.pick_filter());
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ui, |ui| {
                self.dock_panel(ui);
                // The view's toolbar and overlays follow the step (7.1, 7.2).
                self.viewport.set_step(Some(view_step(self.step)));
                self.viewport.set_project_has_models(
                    self.app
                        .as_ref()
                        .is_some_and(|a| !a.project().models().is_empty()),
                );
                // The Setup step shows two orthographic panes instead of the
                // 3D view (11.3).
                let panes = self.setup_panes();
                if let Some(panes) = &panes {
                    egui::Panel::bottom("legend strip")
                        .exact_size(LEGEND_STRIP)
                        .show(ui, |ui| toolbar::pane_legend(ui, &panes.legend));
                } else if toolbar::has_legend(self.step, self.viewport.view()) {
                    egui::Panel::bottom("legend strip")
                        .exact_size(LEGEND_STRIP)
                        .show(ui, |ui| toolbar::legend(ui, self.viewport.view()));
                }
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ui, |ui| {
                        crate::focus::region(ui, crate::focus::main_window::VIEW, |ui| {
                            if self.app.is_none()
                                || self
                                    .app
                                    .as_ref()
                                    .is_some_and(|a| a.project().models().is_empty())
                                    && self.import.is_none()
                            {
                                self.empty_state(ui);
                                return;
                            }
                            if let Some(panes) = &panes {
                                let (focused, selected) = self.viewport.marked_solids();
                                let marks = crate::setup_panes::Marks { focused, selected };
                                // Each setup keeps its panes' zoom and pan for
                                // the session (decision record 0203).
                                let seen = crate::setup_panes::show(
                                    ui,
                                    panes,
                                    marks,
                                    self.viewport.shows_unapplied(),
                                    egui::Id::unique(("setup panes view", self.setup)),
                                );
                                if let Some(item) = seen.clicked {
                                    self.viewport.click_solid(item);
                                }
                                return;
                            }
                            let corner = crate::selection_panel::tools_corner(ui.max_rect());
                            self.viewport.show(ui);
                            // A result that no longer matches the project says so on
                            // the result itself (issue 260).
                            self.view_banner(ui.ctx());
                            // The selection tools sit over the top left of the view.
                            if self.viewport.is_picking() {
                                self.selection.tools(ui.ctx(), corner);
                            }
                        })
                    });
            });
    }

    /// The two orthographic panes of the Setup step for the setup the view
    /// shows (11.3), or `None` on another step or with no setup to draw. They
    /// draw the draft while the workholding section has unapplied changes
    /// (7.5), as the view does.
    fn setup_panes(&self) -> Option<openchuck_app::setup_panes::SetupPanes> {
        if self.step != Step::Setup {
            return None;
        }
        let app = self.app.as_ref()?;
        let (_, solids) = self.viewport.solids();
        openchuck_app::setup_panes::setup_panes(
            app.project(),
            self.viewport.view(),
            solids,
            self.viewport.failing_solids(),
            self.viewport.offered_solids(),
        )
    }

    /// The project panel or the inspector, or its rail when collapsed.
    fn side_panel(&mut self, ui: &mut egui::Ui, region: Region) {
        let (id, (default, min, max), left) = match region {
            Region::Project => ("tree", region::PROJECT, true),
            Region::Inspector => ("properties", region::INSPECTOR, false),
            Region::Dock => return,
        };
        let panel = |id: &str| {
            if left {
                egui::Panel::left(id.to_owned())
            } else {
                egui::Panel::right(id.to_owned())
            }
        };
        if self.collapsed(region) {
            panel(&format!("{id} rail"))
                .exact_size(RAIL)
                .resizable(false)
                .show(ui, |ui| {
                    crate::focus::region(
                        ui,
                        if matches!(region, Region::Project) {
                            crate::focus::main_window::PROJECT
                        } else {
                            crate::focus::main_window::INSPECTOR
                        },
                        |ui| {
                            ui.vertical_centered(|ui| {
                                let chevron = if left { "»" } else { "«" };
                                if ui
                                    .button(chevron)
                                    .tip(format!("Open the {} ({})", region.name(), region.key()))
                                    .clicked()
                                {
                                    self.toggle_region(region);
                                }
                            });
                        },
                    )
                });
            return;
        }
        let stored = match region {
            Region::Project => self.settings.project_panel.size,
            _ => self.settings.inspector.size,
        };
        let mut builder = panel(id)
            .resizable(true)
            .default_size(stored)
            .size_range(min..=max);
        if self.reset == Some(region) {
            builder = builder.exact_size(default);
            self.reset = None;
        }
        let order = if left {
            crate::focus::main_window::PROJECT
        } else {
            crate::focus::main_window::INSPECTOR
        };
        let splitter = ui.scope_id().with(id).with("__resize");
        let response = builder.show(ui, |ui| {
            crate::focus::region(ui, order, |ui| {
                self.panel_header(ui, region);
                match region {
                    Region::Project => self.tree(ui),
                    _ => {
                        crate::theme::solid_scroll_bar(ui);
                        egui::ScrollArea::vertical()
                            .id_salt("inspector scroll")
                            // The pane's width is the user's, not the content's.
                            .auto_shrink([false, false])
                            .show_keeping_focus(ui, |ui| {
                                let ctx = ui.ctx().clone();
                                crate::pending_edits::form(
                                    &ctx,
                                    egui::Id::unique("inspector form"),
                                    || self.properties(ui),
                                );
                            });
                    }
                }
            })
        });
        // The splitter is not a Tab stop (UI-14): Tab passes over it.
        // egui's panel registers its handle as `scope_id().with(salt)` and
        // then `"__resize"`.
        crate::focus::pass_over(ui.ctx(), splitter, order);
        let rect = response.response.rect;
        let edge = if left { rect.right() } else { rect.left() };
        self.remember_size(ui, region, rect.width(), |p| (p.x - edge).abs() <= 4.0);
    }

    /// Keeps a region's size, and resets it on a double-click of its
    /// splitter (specification section 3). `on_splitter` says whether a
    /// pointer position is on the splitter.
    fn remember_size(
        &mut self,
        ui: &egui::Ui,
        region: Region,
        size: f32,
        on_splitter: impl Fn(egui::Pos2) -> bool,
    ) {
        let double = ui.input(|i| {
            i.pointer
                .button_double_clicked(egui::PointerButton::Primary)
                && i.pointer.interact_pos().is_some_and(&on_splitter)
        });
        if double {
            self.reset = Some(region);
        }
        let layout = match region {
            Region::Project => &mut self.settings.project_panel,
            Region::Inspector => &mut self.settings.inspector,
            Region::Dock => &mut self.settings.dock,
        };
        if (layout.size - size).abs() > 0.5 {
            layout.size = size;
            self.settings_changed = Some(Instant::now());
        }
    }

    /// A region's header: its title and the chevron that collapses it.
    fn panel_header(&mut self, ui: &mut egui::Ui, region: Region) {
        ui.horizontal(|ui| {
            let title = match region {
                Region::Project => "PROJECT".to_owned(),
                Region::Inspector => "INSPECTOR".to_owned(),
                Region::Dock => String::new(),
            };
            ui.label(RichText::new(title).small().strong().color(DARK.heading));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let chevron = if region == Region::Project {
                    "«"
                } else {
                    "»"
                };
                if ui
                    .small_button(chevron)
                    .tip(format!("Collapse the {} ({})", region.name(), region.key()))
                    .clicked()
                {
                    self.toggle_region(region);
                }
            });
        });
        ui.separator();
    }

    /// The dock under the view, or its rail when collapsed (specification
    /// section 9).
    fn dock_panel(&mut self, ui: &mut egui::Ui) {
        if self.collapsed(Region::Dock) {
            egui::Panel::bottom("dock rail")
                .exact_size(RAIL)
                .resizable(false)
                .show(ui, |ui| {
                    crate::focus::region(ui, crate::focus::main_window::DOCK, |ui| {
                        // The show button is at the right end, where the hide
                        // button of the open dock is (issue 433). Its width
                        // from the last frame is kept clear first, so a
                        // narrow window clips the tabs and never the button
                        // (issue 468, OI-2040); the tabs are drawn before it,
                        // so Tab reads the row left to right (UI-14; issue
                        // #868 item 2).
                        ui.horizontal_centered(|ui| {
                            let full = ui.available_rect_before_wrap();
                            let width_id = egui::Id::unique("dock rail button width");
                            let button = ui.data(|d| d.get_temp::<f32>(width_id)).unwrap_or(0.0);
                            let gap = ui.spacing().item_spacing.x;
                            let tabs = egui::Rect::from_min_max(
                                full.min,
                                egui::pos2(
                                    (full.right() - button - gap).max(full.left()),
                                    full.max.y,
                                ),
                            );
                            ui.scope_builder(
                                egui::UiBuilder::new()
                                    .max_rect(tabs)
                                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                |ui| {
                                    ui.shrink_clip_rect(tabs);
                                    self.dock_tabs(ui);
                                },
                            );
                            let place = egui::Rect::from_min_max(
                                egui::pos2((full.right() - button).max(full.left()), full.top()),
                                full.max,
                            );
                            let drawn = ui
                                .scope_builder(
                                    egui::UiBuilder::new()
                                        .max_rect(place)
                                        .layout(egui::Layout::left_to_right(egui::Align::Center)),
                                    |ui| {
                                        if ui
                                            .small_button("\u{23f6}")
                                            .tip("Open the dock (Ctrl 3)")
                                            .clicked()
                                        {
                                            self.toggle_region(Region::Dock);
                                        }
                                    },
                                )
                                .response
                                .rect
                                .width();
                            if (drawn - button).abs() > 0.5 {
                                ui.data_mut(|d| d.insert_temp(width_id, drawn));
                                ui.ctx()
                                    .request_discard("the dock rail's button was measured");
                            }
                        });
                    })
                });
            return;
        }
        let (default, min, _) = region::DOCK;
        // The limit comes from the window, not from what is left after the other panels in
        // the first frame, which can be small before the window has its size.
        let max = (ui.ctx().content_rect().height() / 2.0).max(min);
        let requested = self.settings.dock.size.min(max);
        let mut builder = egui::Panel::bottom("dock")
            .resizable(true)
            .default_size(requested)
            .size_range(min..=max);
        if self.reset == Some(Region::Dock) {
            builder = builder.exact_size(default.min(max));
            self.settings.dock.size = default;
            self.settings_touched();
            self.reset = None;
        } else if self.dock_stale {
            builder = builder.exact_size(requested);
        }
        // egui 0.37 keys a panel's state by its parent's scope id and its salt;
        // the dock's parent is the central panel's `Ui`, whose id the tests
        // cannot compute.
        #[cfg(test)]
        ui.ctx()
            .data_mut(|d| d.insert_temp(egui::Id::unique("test dock parent"), ui.scope_id()));
        let response = builder.show(ui, |ui| {
            crate::focus::region(ui, crate::focus::main_window::DOCK, |ui| self.dock(ui));
        });
        let rect = response.response.rect;
        let top = rect.top();
        let dragging = ui.input(|i| {
            i.pointer.primary_down()
                && i.pointer
                    .press_origin()
                    .is_some_and(|p| (p.y - top).abs() <= 4.0)
        });
        self.dock_stale = !dragging && (rect.height() - requested).abs() > 0.5;
        // Only a drag by the user changes the saved size: a size the window clamped is not
        // the user's choice and must not replace it (OI-359).
        let size = if dragging {
            rect.height()
        } else {
            self.settings.dock.size
        };
        self.remember_size(ui, Region::Dock, size, |p| (p.y - top).abs() <= 4.0);
    }

    /// The title bar: the menus, the project's name and save state, and
    /// Undo, Redo and the undo history (specification section 3).
    fn title_bar(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_centered(|ui| {
            // egui's menu bar takes every pixel it is offered, which left the
            // project's name, its save state and Undo and Redo outside the
            // window; it is offered the width its menus need.
            let height = ui.available_height();
            ui.allocate_ui_with_layout(
                egui::vec2(menus_width(ui), height),
                egui::Layout::left_to_right(egui::Align::Center),
                |ui| self.menu(ui),
            );
            let (name, modified) = self
                .app
                .as_ref()
                .map_or(("No project".to_owned(), false), |a| {
                    (a.project().name().to_owned(), a.is_modified())
                });
            ui.add_space(24.0);
            // The auto-save switch, before the name (decision 0738).
            if self.app.is_some() {
                self.autosave_switch(ui);
                ui.add_space(8.0);
            }
            let folder = self
                .app
                .as_ref()
                .map(|a| a.location().display().to_string());
            let state = self.app.is_some().then(|| self.save_state_text(modified));
            // The name takes the width the save state and the buttons at
            // the right leave, cut short with "…" (#1003): a name of any
            // length is allowed, and it must not push them out of the window.
            let room = (ui.available_width() - title_bar_reserve(ui, state.as_ref())).max(40.0);
            let label = ui
                .scope(|ui| {
                    ui.set_max_width(room);
                    ui.add(egui::Label::new(RichText::new(name).strong()).truncate())
                })
                .inner;
            if let Some(folder) = folder {
                label.tip(folder);
            }
            if let Some((text, colour, tip)) = state {
                // A neutral dot and "Edited", or "· saved"; amber is kept
                // for warnings (specification section 10). With auto-save
                // on, what it did or waits for.
                if colour == DARK.warning {
                    super::mark_beside(ui, openchuck_app::overview::ItemState::Warning, &text);
                } else if modified {
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(8.0, 8.0), egui::Sense::hover());
                    ui.painter().circle_filled(rect.center(), 3.5, DARK.muted);
                }
                let label = ui.label(RichText::new(text).color(colour));
                if let Some(tip) = tip {
                    label.tip(tip);
                }
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let ctx = ui.ctx().clone();
                // Right to left: the history, then Redo and Undo.
                self.history_button(ui);
                let (can_undo, can_redo) = self
                    .app
                    .as_ref()
                    .map_or((false, false), |a| (a.can_undo(), a.can_redo()));
                if ui
                    .add_enabled(can_redo, egui::Button::new("↷"))
                    .tip(format!("Redo ({})", ctx.format_shortcut(&REDO)))
                    .clicked()
                {
                    self.redo();
                }
                if ui
                    .add_enabled(can_undo, egui::Button::new("↶"))
                    .tip(format!("Undo ({})", ctx.format_shortcut(&UNDO)))
                    .clicked()
                {
                    self.undo();
                }
            });
        });
    }

    /// The footer's "mm | in" switch (UI-18; specification section 10):
    /// how lengths and feeds are shown and typed, remembered per user.
    /// Values are stored in millimetres either way (NFR-05). A box holding
    /// unconfirmed text is resolved first, as Undo is (decision 0233), so a
    /// typed number is never read in the other unit.
    fn units_switch(&mut self, ui: &mut egui::Ui) {
        let current = crate::units::Display::from_setting(&self.settings.units);
        let options = [
            crate::units::Display::Millimetres,
            crate::units::Display::Inches,
        ];
        let chosen = ui
            .scope(|ui| {
                crate::field_row::segmented(
                    ui,
                    &["mm", "in"],
                    options.iter().position(|o| *o == current),
                    true,
                )
            })
            .inner;
        if let Some(index) = chosen
            && let Some(display) = options.get(index).copied()
            && display != current
        {
            self.set_units(display);
        }
    }

    /// Shows and reads lengths and feeds in `display`'s unit from now on.
    pub(super) fn set_units(&mut self, display: crate::units::Display) {
        if self.defer(move |s| s.set_units(display)) {
            return;
        }
        display.setting().clone_into(&mut self.settings.units);
        self.settings_touched();
    }

    /// The File menu's "Open recent" submenu (issue 381; UI-15): the recent
    /// project folders, newest first, each by its folder name with the full
    /// path on hover, then "Clear recent list". A folder that is gone is
    /// kept, greyed, and asks what to do when chosen (decision
    /// 0735 item 2); Clear offers Undo on the start card. A choice goes through the ordinary
    /// Open command, so the unsaved-changes question and the recovery rules
    /// (decision 0460) apply; the Open dialog shows the folder to confirm.
    fn recent_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        ui.menu_button("Open recent", |ui| {
            let recent = self.recent_projects(ctx);
            if recent.is_empty() {
                ui.add_enabled(false, egui::Button::new("No recent projects"));
                return;
            }
            for (index, entry) in recent.iter().enumerate() {
                let folder = &entry.folder;
                let missing = self.recent_ui.missing.contains(folder);
                let mut label = RichText::new(recent_label(folder));
                if missing {
                    label = label.color(ui.visuals().weak_text_color());
                }
                let tip = if missing {
                    format!("Folder not found: {}", super::checkpoints::shown(folder))
                } else {
                    super::checkpoints::shown(folder)
                };
                let clicked = ui
                    .push_id(index, |ui| ui.button(label).tip(tip).clicked())
                    .inner;
                if clicked {
                    self.recent_clicked = Some(folder.clone());
                    let folder = folder.clone();
                    self.open_recent_entry(&folder, ctx);
                    self.recent_ui.logged = None;
                    ui.close();
                }
            }
            ui.separator();
            if ui.button("Clear recent list").clicked() {
                let removed = self.settings.clear_recent();
                self.recent_ui.undo = Some(super::recent_list::Undone {
                    removed,
                    missing: self.recent_ui.missing.clone(),
                    text: "Recent list cleared.".to_owned(),
                });
                self.settings_touched();
                ui.close();
            }
        });
    }

    /// The menus: File, Edit, View, Project, Tools and Help (specification
    /// section 3). Every command is here, with its key (UI-14).
    #[allow(clippy::too_many_lines)]
    fn menu(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let open = self.app.is_some();
        egui::MenuBar::new().ui(ui, |ui| {
            ui.menu_button("File", |ui| {
                let new =
                    egui::Button::new("New project…").shortcut_text(ctx.format_shortcut(&NEW));
                if ui.add(new).clicked() {
                    self.request(Next::New, &ctx);
                }
                let o =
                    egui::Button::new("Open project…").shortcut_text(ctx.format_shortcut(&OPEN));
                if ui.add(o).clicked() {
                    self.request(Next::Open, &ctx);
                }
                self.recent_menu(ui, &ctx);
                let import =
                    egui::Button::new("Import model…").shortcut_text(ctx.format_shortcut(&IMPORT));
                if ui
                    .add_enabled(open && self.import.is_none(), import)
                    .clicked()
                {
                    self.import_model();
                }
                let save = egui::Button::new("Save").shortcut_text(ctx.format_shortcut(&SAVE));
                if ui.add_enabled(open, save).clicked() {
                    self.save();
                }
                let mut auto = self.settings.auto_save;
                if ui
                    .add_enabled(open, egui::Checkbox::new(&mut auto, "Save automatically"))
                    .clicked()
                {
                    self.set_auto_save(auto);
                    ui.close();
                }
                let export = egui::Button::new("Post and export…")
                    .shortcut_text(ctx.format_shortcut(&EXPORT));
                let blocker = self.post_blocker();
                let response = ui.add_enabled(blocker.is_none(), export);
                let response = match blocker {
                    Some(reason) => response.on_disabled_hover_text(reason),
                    None => response,
                };
                if response.clicked() {
                    self.open_export();
                    ui.close();
                }
                ui.separator();
                if ui.button("Settings…").clicked() {
                    self.open_dialog(Dialog::Settings);
                    ui.close();
                }
                if ui.button("Quit").clicked() {
                    self.request(Next::Quit, &ctx);
                }
            });
            ui.menu_button("Edit", |ui| {
                let (can_undo, can_redo) = self
                    .app
                    .as_ref()
                    .map_or((false, false), |a| (a.can_undo(), a.can_redo()));
                let undo = egui::Button::new("Undo").shortcut_text(ctx.format_shortcut(&UNDO));
                if ui.add_enabled(can_undo, undo).clicked() {
                    self.undo();
                }
                let redo = egui::Button::new("Redo").shortcut_text(ctx.format_shortcut(&REDO));
                if ui.add_enabled(can_redo, redo).clicked() {
                    self.redo();
                }
                let history =
                    egui::Button::new("Undo history").shortcut_text(ctx.format_shortcut(&HISTORY));
                if ui.add_enabled(open, history).clicked() {
                    self.history_open = true;
                    self.history_focus = true;
                    ui.close();
                }
                ui.separator();
                let operation = match self.selected {
                    Some(Selection::Operation(id)) => Some(id),
                    _ => None,
                };
                let duplicate = egui::Button::new("Duplicate").shortcut_text("Ctrl+D");
                if ui.add_enabled(operation.is_some(), duplicate).clicked()
                    && let Some(id) = operation
                {
                    self.tree_action(super::TreeAction::Duplicate(id));
                    ui.close();
                }
                // As the Del key: the selected operation or selection set.
                let deletes = match self.selected {
                    Some(Selection::Operation(id)) => Some(super::TreeAction::Delete(id)),
                    Some(Selection::Set(id)) => Some(super::TreeAction::DeleteSet(id)),
                    _ => None,
                };
                let delete = egui::Button::new("Delete").shortcut_text("Del");
                if ui.add_enabled(deletes.is_some(), delete).clicked()
                    && let Some(action) = deletes
                {
                    self.tree_action(action);
                    ui.close();
                }
                let item = self.selected_item();
                let rename = egui::Button::new("Rename…").shortcut_text("F2");
                if ui.add_enabled(item.is_some(), rename).clicked()
                    && let Some(item) = item
                {
                    self.begin_rename(item);
                    ui.close();
                }
            });
            ui.menu_button("View", |ui| {
                for step in Step::ALL {
                    let available = self.overview.step(step).is_available();
                    let button = egui::Button::selectable(self.step == step, step.name())
                        .shortcut_text(format!("Alt+{}", step.number()));
                    let response = ui.add_enabled(available, button);
                    let response = match self.overview.step(step).unavailable {
                        Some(reason) => response.on_disabled_hover_text(reason),
                        None => response,
                    };
                    if response.clicked() {
                        self.open_step(step);
                        ui.close();
                    }
                }
                ui.separator();
                ui.menu_button("Panels", |ui| {
                    for region in Region::ALL {
                        let mut shown = !self.collapsed(region);
                        let label = match region {
                            Region::Project => "Project panel",
                            Region::Inspector => "Inspector",
                            Region::Dock => "Dock",
                        };
                        if ui
                            .checkbox(&mut shown, format!("{label}  ({})", region.key()))
                            .changed()
                        {
                            self.toggle_region(region);
                        }
                    }
                });
                // The kinds of toolpath move, as the Show menu (V) and the
                // path legend's tick boxes (issue #789; UI-14).
                ui.menu_button("Toolpath moves", |ui| {
                    let mut moves = self.viewport.shown_moves();
                    crate::viewport_toolbar::move_ticks(ui, &mut moves);
                    self.viewport.set_shown_moves(moves);
                });
                // The kinds of Facing label, as the Show menu (V) (issue
                // #881; UI-14).
                ui.menu_button(openchuck_app::facing_labels::FACING_LABELS_NAME, |ui| {
                    let mut labels = self.viewport.shown_facing_labels();
                    crate::viewport_toolbar::facing_label_ticks(ui, &mut labels);
                    self.viewport.set_shown_facing_labels(labels);
                });
                let unavailable = directions_unavailable(
                    self.setup_panes().is_some(),
                    self.viewport.project_has_models(),
                );
                ui.menu_button("View direction", |ui| {
                    for view in StandardView::ALL {
                        let response =
                            ui.add_enabled(unavailable.is_none(), egui::Button::new(view.name()));
                        let response = match unavailable {
                            Some(reason) => response.on_disabled_hover_text(reason),
                            None => response,
                        };
                        if response.clicked() {
                            self.viewport.set_view(view);
                            ui.close();
                        }
                    }
                });
                if ui.button("Fit all").clicked() {
                    self.viewport.fit();
                    ui.close();
                }
                let back = ui.add_enabled(
                    self.viewport.can_undo_camera(),
                    egui::Button::new("Previous view"),
                );
                if back
                    .tip("Back to the view before the last Fit, standard view or Show in view")
                    .clicked()
                {
                    self.viewport.undo_camera();
                    ui.close();
                }
                ui.menu_button("Projection", |ui| {
                    let mut projection = self.viewport.camera.projection;
                    ui.radio_value(&mut projection, Projection::Perspective, "Perspective");
                    ui.radio_value(&mut projection, Projection::Orthographic, "Orthographic");
                    self.viewport.set_projection(projection);
                });
                ui.menu_button("Display", |ui| {
                    for mode in DisplayMode::ALL {
                        ui.radio_value(&mut self.viewport.mode, mode, mode.name());
                    }
                });
                // Text and controls scale together, 80% to 200% (NFR-15); the
                // menu offers fixed steps, and Ctrl plus and minus the rest.
                ui.menu_button(
                    format!("Scale ({:.0} %)", ctx.zoom_factor() * 100.0),
                    |ui| {
                        for percent in UI_SCALES {
                            let scale = percent as f32 / 100.0;
                            let chosen = (ctx.zoom_factor() - scale).abs() < 0.005;
                            if ui
                                .add(egui::Button::selectable(chosen, format!("{percent} %")))
                                .clicked()
                            {
                                ctx.set_zoom_factor(scale);
                                ui.close();
                            }
                        }
                    },
                );
            });
            ui.menu_button("Project", |ui| {
                let idle = !self.run.is_running();
                let operations = self.overview.step(Step::Operations).is_available();
                let new = egui::Button::new("New operation…").shortcut_text("N");
                if ui.add_enabled(open && operations, new).clicked() {
                    self.new_operation();
                    ui.close();
                }
                // As "+ Add setup" on the Setup step's workflow bar.
                let blocked = self
                    .app
                    .as_ref()
                    .map_or(Some("Open or start a project first"), |a| {
                        openchuck_app::add_setup_blocked(a.project())
                    });
                if ui
                    .add_enabled(blocked.is_none(), egui::Button::new("Add setup"))
                    .on_disabled_hover_text(blocked.unwrap_or_default())
                    .clicked()
                {
                    self.add_setup();
                    ui.close();
                }
                ui.separator();
                let selected = matches!(self.selected, Some(Selection::Operation(_)));
                let generate = egui::Button::new("Generate selected").shortcut_text("Shift+G");
                if ui
                    .add_enabled(open && idle && selected, generate)
                    .tip("The selected operation, and the operations before it")
                    .clicked()
                {
                    self.generate_selected();
                    ui.close();
                }
                let stale = egui::Button::new("Generate stale").shortcut_text("G");
                if ui.add_enabled(open && idle, stale).clicked() {
                    self.generate(false);
                    ui.close();
                }
                let simulate = egui::Button::new("Generate and simulate");
                if ui.add_enabled(open && idle, simulate).clicked() {
                    self.generate(true);
                    ui.close();
                }
                let all = egui::Button::new("Regenerate all").shortcut_text("Ctrl+Shift+G");
                if ui
                    .add_enabled(open && idle, all)
                    .tip(
                        "Make every operation again, ignoring the results kept from earlier \
                         runs. Use it when an operation should be stale but is not: you are \
                         warned if a toolpath comes out differently.",
                    )
                    .clicked()
                {
                    self.regenerate_all();
                    ui.close();
                }
                let cancel = egui::Button::new("Cancel").shortcut_text("Esc");
                if ui.add_enabled(!idle, cancel).clicked() {
                    self.run.cancel();
                    ui.close();
                }
            });
            ui.menu_button("Tools", |ui| {
                // The tool library opens with or without a project (12.1).
                if ui.button("Tool library…").clicked() {
                    let purpose = if open {
                        super::Purpose::Add
                    } else {
                        super::Purpose::Browse
                    };
                    self.open_tool_library(purpose, None);
                    ui.close();
                }
                // The machine library too (SET-10; 12.5).
                if ui.button("Machine library…").clicked() {
                    self.open_machine_library();
                    ui.close();
                }
                ui.separator();
                let operations = self.overview.step(Step::Operations).is_available();
                if ui
                    .add_enabled(open && operations, egui::Button::new("Select on the part…"))
                    .clicked()
                {
                    self.start_picking();
                    ui.close();
                }
                let setup = self.setup;
                if ui
                    .add_enabled(setup.is_some(), egui::Button::new("Machine profile…"))
                    .clicked()
                    && let Some(setup) = setup
                {
                    self.choose_setup(setup, Some(openchuck_app::overview::SetupPart::Machine));
                    ui.close();
                }
            });
            ui.menu_button("Help", |ui| {
                if ui.button("Keyboard shortcuts…").clicked() {
                    self.open_dialog(Dialog::Keys);
                    ui.close();
                }
                if ui.button("Settings…").clicked() {
                    self.open_dialog(Dialog::Settings);
                    ui.close();
                }
                if ui.button("Save files for a bug report…").clicked() {
                    self.open_dialog(Dialog::BugReport(super::bug_report::Draft::default()));
                    ui.close();
                }
                if ui.button("About OpenChuckCAM…").clicked() {
                    self.open_dialog(Dialog::About);
                    ui.close();
                }
            });
        });
    }

    /// The workflow bar: the five steps on the left, and the actions that
    /// start something new on the right (specification sections 3 and 4).
    /// The right side is laid out first, so the steps never run under it.
    fn workflow_bar(&mut self, ui: &mut egui::Ui) {
        // The bar's colour follows the whole job's health (issue 210): a line
        // along its foot, and the badge at its right end, which also has the
        // shape (UI-11).
        // A number box holding an entry that cannot be read marks the step
        // it is in, and so the whole job, as an error to fix (UI-26).
        let unreadable = crate::field_row::unreadable_entries(ui.ctx());
        let steps = steps_with_unreadable(&self.overview, self.step, &unreadable);
        let first_problem = self.overview.first_problem().is_some();
        let health = worst(&steps);
        let foot = ui.max_rect();
        if self.app.is_some() {
            ui.painter().hline(
                foot.x_range(),
                foot.bottom() - 1.0,
                Stroke::new(2.0, marks::colour_of(health.mark())),
            );
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let badge = crate::focus::region(ui, crate::focus::main_window::BADGE, |ui| {
                self.app.is_some() && self.health_badge(ui, &steps, first_problem)
            });
            if badge {
                self.go_to_first_problem();
            }
            crate::focus::region(ui, crate::focus::main_window::ACTIONS, |ui| {
                match self.step {
                    Step::Model if self.app.is_some() => {
                        if ui
                            .add_enabled(
                                self.import.is_none(),
                                egui::Button::new("+ Import model…"),
                            )
                            .tip("Import model (Ctrl I)")
                            .clicked()
                        {
                            self.import_model();
                        }
                    }
                    Step::Setup => {
                        if let Some(app) = &self.app {
                            let blocked = openchuck_app::add_setup_blocked(app.project());
                            let tip = blocked.unwrap_or("New setup");
                            if ui
                                .add_enabled(blocked.is_none(), egui::Button::new("+ Add setup"))
                                .on_disabled_hover_text(tip)
                                .tip(tip)
                                .clicked()
                            {
                                self.add_setup();
                            }
                        }
                        ui.add(
                            egui::Label::new(
                                RichText::new("Changing a setup marks its operations stale.")
                                    .color(DARK.muted),
                            )
                            .truncate(),
                        );
                    }
                    Step::Operations => {
                        // Left to right, so Tab reads them as they stand (Q3 A).
                        crate::focus::row_at_right(ui, "operations actions", |ui| {
                            if let Some(Selection::Operation(id)) = self.selected
                                && ui.button("Duplicate").tip("Ctrl D").clicked()
                            {
                                self.tree_action(super::TreeAction::Duplicate(id));
                            }
                            if ui
                                .button("+ New operation")
                                .tip("New operation (N)")
                                .clicked()
                            {
                                self.new_operation();
                            }
                            if ui
                                .button("Tool library…")
                                .tip("Open the tool library to add, edit or import tools")
                                .clicked()
                            {
                                self.open_tool_library(super::Purpose::Add, None);
                            }
                        });
                    }
                    _ => {}
                }
            });
            ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                crate::focus::region(ui, crate::focus::main_window::STEPS, |ui| {
                    egui::ScrollArea::horizontal()
                        .id_salt("steps")
                        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
                        .show_keeping_focus(ui, |ui| {
                            ui.horizontal_centered(|ui| {
                                for step in Step::ALL {
                                    let state = steps
                                        .iter()
                                        .find(|s| s.step == step)
                                        .cloned()
                                        .unwrap_or_else(|| self.overview.step(step));
                                    let active = self.step == step;
                                    if step_tab(ui, step, active, &state).clicked() {
                                        self.open_step(step);
                                    }
                                }
                                ui.separator();
                                self.g_code_status(ui);
                            });
                        })
                });
            });
        });
    }

    /// The overall status at the right end of the step bar: the shape and
    /// the words of the job's health. Its tooltip names what needs attention
    /// in each step; clicking it goes to the first problem. Returns true when
    /// clicked.
    fn health_badge(&self, ui: &mut egui::Ui, steps: &[StepState], first_problem: bool) -> bool {
        let health = worst(steps);
        let label = health.name();
        let galley = ui.painter().layout_no_wrap(
            label.to_owned(),
            egui::FontId::proportional(13.0),
            DARK.text,
        );
        let size = egui::vec2(galley.size().x + 34.0, WORKFLOW_BAR - 12.0);
        let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
        let colour = marks::colour_of(health.mark());
        let painter = ui.painter();
        painter.rect(
            rect,
            RADIUS,
            DARK.field,
            Stroke::new(if response.has_focus() { 2.0 } else { 1.5 }, colour),
            egui::StrokeKind::Inside,
        );
        marks::paint(
            painter,
            egui::pos2(rect.left() + 14.0, rect.center().y),
            health.mark(),
            marks::SIZE,
        );
        painter.galley(
            egui::pos2(rect.left() + 26.0, rect.center().y - galley.size().y / 2.0),
            galley,
            DARK.text,
        );
        response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, format!("Overall status: {label}"))
        });
        let lines: Vec<_> = steps
            .iter()
            .filter(|s| s.health != StepHealth::Good)
            .filter_map(|s| Some((s.step, s.health, s.reason.clone()?)))
            .collect();
        let first = first_problem;
        let response = response.tip_ui(|ui| {
            ui.strong(format!("Overall status: {label}"));
            for (step, health, reason) in &lines {
                ui.horizontal(|ui| {
                    marks::mark_beside(ui, health.mark(), health.name());
                    ui.label(format!("{}: {reason}", step.name()));
                });
            }
            if first {
                ui.label(RichText::new("Click to go to the first problem").color(DARK.muted));
            }
        });
        response.clicked()
    }

    /// The footer: the job or "Ready", the step's note and the short G-code
    /// notice on the left; units, tolerance, machine warnings and the
    /// step's actions with the primary right-most (specification section 10).
    /// The right side is laid out first; the left side's text is cut to the
    /// room left.
    fn footer(&mut self, ui: &mut egui::Ui) {
        let primary = self.app.as_ref().map(|_| self.overview.primary(self.step));
        // Reading order, for Tab too (the owner's answer Q3 A): the status on
        // the left first, then the right-hand items left to right, the primary
        // button last. The right-hand items are drawn left to right in a box
        // as wide as they were last frame, at the right end; the status takes
        // the rest.
        let full = ui.available_rect_before_wrap();
        let width_id = egui::Id::unique("footer right width");
        let right = ui.data(|d| d.get_temp::<f32>(width_id)).unwrap_or(0.0);
        // Not held at the left edge: in a footer too narrow for the
        // right-hand items they start left of it and are clipped there, so
        // the first of them is cut and the primary, the last, stays whole
        // (UI-10; issue #868 item 4).
        let split = full.right() - right;
        // The width the right-hand items need with all of them drawn, kept
        // from the last frame that drew them all. In a footer narrower than
        // that, only what the user acts on is drawn (Cancel and the actions),
        // so nothing is cut off yet takes a Tab stop (UI-10, UI-14; issue
        // #1120).
        let needed_id = egui::Id::unique("footer right width needed");
        let needed = ui.data(|d| d.get_temp::<f32>(needed_id)).unwrap_or(0.0);
        // What the full row holds: when it changes, the measurement is of
        // another row, so this frame draws the full row and measures it
        // again, and the frame is drawn once more in the right mode (issue
        // #1260). Without it a compact footer kept the width of a wider row.
        let contents =
            self.footer_contents(primary.as_ref().map(|p| (&p.label, p.blocked.is_some())));
        let contents_id = egui::Id::unique("footer right contents");
        let remeasure = ui.data(|d| d.get_temp::<u64>(contents_id)) != Some(contents);
        if remeasure {
            ui.data_mut(|d| d.insert_temp(contents_id, contents));
        }
        let compact = needed > full.width() && !remeasure;
        let gap = ui.spacing().item_spacing.x;
        let left = egui::Rect::from_min_max(
            full.min,
            egui::pos2((split - gap).max(full.left()), full.max.y),
        );
        ui.scope_builder(
            egui::UiBuilder::new()
                .max_rect(left)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
            |ui| {
                // The status never draws over the right-hand items.
                ui.set_clip_rect(ui.clip_rect().intersect(left));
                // The current job, with its one percentage and the
                // operation it works on; choosing it opens the Jobs tab, with
                // every job, their history and Cancel (issue 201, the
                // owner's option C).
                let running = self.run.running_text(self.app.as_ref()).or_else(|| {
                    self.jobs.running().first().map(|e| {
                        let percent = e.percent().map(|p| format!(" {p} %")).unwrap_or_default();
                        // The time left once it can be estimated (decision
                        // record 0751 step 4).
                        let left = self
                            .jobs
                            .time_left_text(e.id)
                            .map(|l| format!(", {l}"))
                            .unwrap_or_default();
                        format!("{}…{percent}{left}", e.label)
                    })
                });
                let text = match running {
                    Some(text) => {
                        ui.spinner();
                        text + &more_jobs(self.jobs.running().len())
                    }
                    None => "Ready".to_owned(),
                };
                if ui
                    .add(egui::Label::new(text).sense(egui::Sense::click()))
                    .tip("Show the Jobs tab: every job, with its progress, the estimated time left and Cancel")
                    .clicked()
                {
                    self.show_jobs();
                }
                ui.separator();
                // D2: the short form; the full notice is at export.
                ui.label("Verify G-code before running it");
                ui.separator();
                if self
                    .workholding_panel
                    .as_ref()
                    .is_some_and(crate::workholding_panel::WorkholdingPanel::has_unapplied_changes)
                {
                    ui.label(RichText::new("Workholding changes not applied").color(DARK.warning));
                    ui.separator();
                }
                let note = primary
                    .as_ref()
                    .and_then(|p| p.blocked.clone())
                    .unwrap_or_else(|| step_note(self.step).to_owned());
                ui.add(egui::Label::new(RichText::new(note).color(DARK.muted)).truncate());
            },
        );
        let right_box = egui::Rect::from_min_max(egui::pos2(split, full.min.y), full.max);
        let drawn = ui
            .scope_builder(
                egui::UiBuilder::new()
                    .max_rect(right_box)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
                |ui| {
                    ui.set_clip_rect(ui.clip_rect().intersect(full));
                    if !compact {
                        self.units_switch(ui);
                    }
                    if let Some(tolerance) = self.footer_tolerance().filter(|_| !compact) {
                        let display = crate::units::Display::from_setting(&self.settings.units);
                        let unit = crate::units::shown_unit("mm", display);
                        let text = crate::units::shown_text(
                            &crate::field_row::number(tolerance, Some(3)),
                            "mm",
                            display,
                        );
                        ui.monospace(format!("Tol {text} {unit}"));
                    }
                    let warnings = self.overview.machine_warnings.clone();
                    let text = match warnings.as_slice() {
                        _ if compact => None,
                        [] => None,
                        [one] => Some(one.clone()),
                        many => Some(format!("{} machine values unconfirmed", many.len())),
                    };
                    if let Some(text) = text
                        && ui
                            .link(RichText::new(text).color(DARK.warning))
                            .tip(format!(
                                "{}. Open the machine in Setup.",
                                warnings.join(", ")
                            ))
                            .clicked()
                        && let Some(setup) = self.setup
                    {
                        self.open_step(Step::Setup);
                        self.choose_setup(setup, Some(openchuck_app::overview::SetupPart::Machine));
                    }
                    if !compact {
                        ui.separator();
                    }
                    if self.run.is_running() && ui.button("Cancel").tip("Esc").clicked() {
                        self.run.cancel();
                    }
                    match &primary {
                        Some(p) if self.step == Step::Simulate => {
                            // Both actions are drawn unless the footer is too
                            // narrow even for these (then only the primary).
                            let room = if compact {
                                full.width() - ui.min_rect().width() - gap
                            } else {
                                f32::INFINITY
                            };
                            self.simulate_actions(ui, p, room);
                        }
                        Some(p) => {
                            let enabled = p.blocked.is_none() && !self.run.is_running();
                            let response = primary_button(ui, &p.label, enabled);
                            let response = match &p.blocked {
                                Some(reason) => response.on_disabled_hover_text(reason),
                                None if self.run.is_running() => response.on_disabled_hover_text(
                                    "Wait for the running job, or cancel it",
                                ),
                                None => response,
                            };
                            if response.clicked() {
                                self.primary();
                            }
                            if !enabled && response.hovered() {
                                self.highlight = p.message;
                            }
                        }
                        None => {
                            if primary_button(ui, "New project…", true).clicked() {
                                let ctx = ui.ctx().clone();
                                self.request(Next::New, &ctx);
                            }
                        }
                    }
                },
            )
            .response
            .rect
            .width();
        if !compact && (drawn - needed).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(needed_id, drawn));
            if remeasure && drawn > full.width() {
                ui.ctx()
                    .request_discard("the footer's full row was measured again");
            }
        }
        if (drawn - right).abs() > 0.5 {
            ui.data_mut(|d| d.insert_temp(width_id, drawn));
            ui.ctx()
                .request_discard("the footer's right-hand items were measured");
        }
    }

    /// A fingerprint of what the footer's right-hand row holds, so the width
    /// it needs is measured again when that changes (issue #1260).
    pub(super) fn footer_contents(&self, primary: Option<(&String, bool)>) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        format!(
            "{:?}|{:?}|{:?}|{}|{:?}|{:?}|{:?}",
            self.step,
            self.overview.machine_warnings,
            self.footer_tolerance().map(f64::to_bits),
            self.run.is_running(),
            self.settings.units,
            primary,
            self.overview.simulation_action().label,
        )
        .hash(&mut hasher);
        hasher.finish()
    }

    /// Simulate's two footer actions in fixed places, in workflow order:
    /// the simulation action, then "Post and export…" right-most. Exactly
    /// one is filled, `primary`, the next required step; neither moves or
    /// changes into the other (decision record 0282 item 2). Each is put in
    /// its own place measured from the right edge, and they are made in
    /// reading order, so Tab reaches the simulation action first.
    fn simulate_actions(&mut self, ui: &mut egui::Ui, primary: &PrimaryAction, room: f32) {
        let actions = [
            self.overview.simulation_action(),
            self.overview.export_action(),
        ];
        let gap = ui.spacing().item_spacing.x;
        let widths = actions.clone().map(|a| {
            let text = egui::WidgetText::from(RichText::new(&a.label).strong()).into_galley(
                ui,
                Some(egui::TextWrapMode::Extend),
                f32::INFINITY,
                egui::TextStyle::Button,
            );
            (text.size().x + 2.0 * ui.spacing().button_padding.x).ceil()
        });
        // In a footer too narrow for both, only the primary is drawn, whole;
        // the other is not cut off and left in the Tab order (issue #1120).
        let both = widths[0] + gap + widths[1] <= room;
        let drawn = actions.clone().map(|a| both || a == *primary);
        let total = drawn
            .iter()
            .zip(widths)
            .filter(|(d, _)| **d)
            .map(|(_, w)| w)
            .sum::<f32>()
            + if both { gap } else { 0.0 };
        let (area, _) = ui.allocate_exact_size(egui::vec2(total, 28.0), egui::Sense::hover());
        let export_width = if drawn[1] { widths[1] } else { 0.0 };
        let export = egui::Rect::from_min_max(
            egui::pos2(area.right() - export_width, area.top()),
            area.max,
        );
        let simulation = egui::Rect::from_min_max(
            area.min,
            egui::pos2(
                if drawn[1] {
                    export.left() - gap
                } else {
                    area.right()
                },
                area.bottom(),
            ),
        );
        let running = self.run.is_running();
        let mut clicked = [false; 2];
        for (index, (action, place)) in actions.iter().zip([simulation, export]).enumerate() {
            if !drawn.get(index).copied().unwrap_or(false) {
                continue;
            }
            let enabled = action.blocked.is_none() && !running;
            // A child in the space allocated above: it takes no more room
            // from the footer's row.
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(place)
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            let response = if action == primary {
                primary_button(&mut child, &action.label, enabled)
            } else {
                child.add_enabled(
                    enabled,
                    egui::Button::new(&action.label).min_size(egui::vec2(0.0, 28.0)),
                )
            };
            let response = match &action.blocked {
                Some(reason) => response.on_disabled_hover_text(reason),
                None if running => {
                    response.on_disabled_hover_text("Wait for the running job, or cancel it")
                }
                // An enabled action says what it does on focus as well as
                // hover (section 16).
                None => crate::field_row::tip(response, action_tip(action.kind)),
            };
            if !enabled && response.hovered() {
                self.highlight = action.message;
            }
            // The keyboard goes back to "Post and export…" when the dialog
            // it opened closes.
            if index == 1 && self.export_from_footer && !self.export.is_open() {
                self.export_from_footer = false;
                response.request_focus();
            }
            if let Some(click) = clicked.get_mut(index) {
                *click = response.clicked();
            }
        }
        if clicked[0] {
            self.simulation();
        }
        if clicked[1] {
            self.post_and_export();
            self.export_from_footer = self.export.is_open();
        }
    }

    /// The step bar's G-code status, after the steps: whether G-code was
    /// last written, completely, from every enabled operation as it is now
    /// (decision record 0282 item 5). Not a button, and no part of the
    /// health; past write results are in Messages (decision 0240).
    fn g_code_status(&self, ui: &mut egui::Ui) {
        let written = self.app.is_some() && self.overview.g_code_written();
        let (label, tip) = if written {
            (
                "G-code written",
                "G-code was written from the project as it is now",
            )
        } else if self.overview.wrote_g_code_before() {
            (
                "G-code not written",
                "The project has changed since G-code was last written",
            )
        } else {
            (
                "G-code not written",
                "No G-code has been written in this session",
            )
        };
        let font = egui::FontId::proportional(13.0);
        let galley = ui
            .painter()
            .layout_no_wrap(label.to_owned(), font, Color32::PLACEHOLDER);
        let size = egui::vec2(galley.size().x + 40.0, WORKFLOW_BAR - 4.0);
        // A Tab stop that cannot be clicked: its tooltip says why (UI-14).
        let (rect, response) = ui.allocate_exact_size(size, crate::focus::info_sense());
        crate::focus::focus_ring(ui, &response);
        let painter = ui.painter();
        let centre = egui::pos2(rect.left() + 18.0, rect.center().y);
        let text = if written { DARK.ok } else { DARK.muted };
        if written {
            // The ring the fifth step had, round a tick.
            painter.circle_stroke(centre, 9.0, Stroke::new(2.0, DARK.ok));
            painter.line(
                vec![
                    centre + egui::vec2(-4.0, 0.0),
                    centre + egui::vec2(-1.0, 3.0),
                    centre + egui::vec2(4.5, -3.5),
                ],
                Stroke::new(2.0, DARK.ok),
            );
        } else {
            painter.circle_stroke(centre, 9.0, Stroke::new(1.0, DARK.muted));
        }
        painter.galley(
            egui::pos2(rect.left() + 32.0, rect.center().y - galley.size().y / 2.0),
            galley,
            text,
        );
        response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
        response.tip(format!(
            "{label}: {tip}.\nPast write results are in Messages."
        ));
    }

    /// The tolerance of the selected operation, for the footer.
    fn footer_tolerance(&self) -> Option<f64> {
        let app = self.app.as_ref()?;
        match self.selected? {
            Selection::Operation(id) => app.operation_tolerance(id),
            _ => None,
        }
    }

    /// The start card (specification 11.1; UI-23, decision record
    /// 0697 item 1 as amended by decision 0735): the way to
    /// start, a drop zone, the recent projects (five rows, then Show all)
    /// and the four steps. It is centred, at most 560 points wide and as
    /// tall as its content.
    fn empty_state(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let rect = ui.max_rect();
        ui.painter()
            .rect_filled(rect, 0.0, DARK.bar.gamma_multiply(0.6));
        let open = self.app.is_some();
        let recent = self.recent_projects(&ctx);
        let room = rect.shrink(16.0);
        let width = START_CARD_WIDTH.min(room.width());
        // The card's height last frame, to centre it; the first frame
        // starts at the top of the room.
        let height_id = egui::Id::unique("start card height");
        let last = ctx
            .data(|d| d.get_temp::<f32>(height_id))
            .unwrap_or(room.height());
        let top = room.center().y - last.min(room.height()) / 2.0;
        let card = egui::Rect::from_min_size(
            egui::pos2(room.center().x - width / 2.0, top.max(room.top())),
            egui::vec2(width, room.bottom() - top.max(room.top())),
        );
        let shown = ui
            .scope_builder(egui::UiBuilder::new().max_rect(card), |ui| {
                egui::Frame::group(ui.style())
                    .corner_radius(6.0)
                    .inner_margin(16.0)
                    .show(ui, |ui| {
                        ui.set_width(width - 34.0);
                        ui.label(
                            RichText::new(if open {
                                "Start with a model"
                            } else {
                                "Start a project"
                            })
                            .size(18.0)
                            .strong(),
                        );
                        ui.add_space(8.0);
                        ui.horizontal(|ui| {
                            if open {
                                if primary_button(ui, "Import model…", self.import.is_none())
                                    .clicked()
                                {
                                    self.import_model();
                                }
                            } else if primary_button(ui, "New project…", true).clicked() {
                                self.request(Next::New, &ctx);
                            }
                            if ui.button("Open project…").clicked() {
                                self.request(Next::Open, &ctx);
                            }
                        });
                        ui.add_space(10.0);
                        drop_zone(ui, open);
                        self.recent_list(
                            ui,
                            &recent,
                            super::recent_list::CardFit {
                                room: room.height(),
                                last,
                            },
                        );
                        ui.add_space(12.0);
                        for step in Step::ALL {
                            ui.label(
                                RichText::new(format!(
                                    "{}  {} — {}",
                                    step.number(),
                                    step.name(),
                                    step_purpose(step)
                                ))
                                .color(DARK.muted),
                            );
                        }
                    })
                    .response
            })
            .inner;
        ctx.data_mut(|d| d.insert_temp(egui::Id::unique("start card"), shown.rect));
        let height = shown.rect.height();
        if (height - last).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(height_id, height));
            ctx.request_repaint();
        }
    }
}

/// The start card's widest (decision record 0697 item 1).
const START_CARD_WIDTH: f32 = 560.0;

/// The start card's drop zone: a dashed box saying what a drop does. It is
/// not a control (the buttons above do the same), so it takes no Tab stop;
/// the whole window takes a drop.
fn drop_zone(ui: &mut egui::Ui, open: bool) {
    let text = if open {
        "Drop an STL or STEP file here to import it."
    } else {
        "Drop an STL or STEP file here to start a project with it, or a project folder to \
         open it."
    };
    let width = ui.available_width();
    let galley = ui.painter().layout(
        text.to_owned(),
        egui::TextStyle::Body.resolve(ui.style()),
        DARK.muted,
        width - 24.0,
    );
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(width, galley.size().y + 24.0),
        egui::Sense::hover(),
    );
    let painter = ui.painter();
    let corners = [
        rect.left_top(),
        rect.right_top(),
        rect.right_bottom(),
        rect.left_bottom(),
        rect.left_top(),
    ];
    for pair in corners.windows(2) {
        painter.extend(egui::Shape::dashed_line(
            pair,
            egui::Stroke::new(1.0, DARK.line),
            6.0,
            4.0,
        ));
    }
    painter.galley(
        egui::pos2(rect.center().x - galley.size().x / 2.0, rect.top() + 12.0),
        galley,
        DARK.muted,
    );
}

/// What the status bar adds after the current job when others run too:
/// " (and 1 more job)". Nothing when it is the only one.
fn more_jobs(running: usize) -> String {
    match running.saturating_sub(1) {
        0 => String::new(),
        1 => " (and 1 more job)".to_owned(),
        n => format!(" (and {n} more jobs)"),
    }
}

fn bar_frame() -> egui::Frame {
    egui::Frame::new()
        .fill(DARK.bar)
        .inner_margin(egui::Margin::symmetric(8, 0))
}

/// One step of the workflow bar: a numbered circle and the name, an accent
/// underline when active, a green ring when complete, dimmed with its reason
/// when unavailable (specification section 4).
/// The five steps' states with `step` marked as an error to fix while number
/// boxes in it hold entries that cannot be read (UI-26).
fn steps_with_unreadable(overview: &Overview, step: Step, unreadable: &[String]) -> Vec<StepState> {
    let mut steps = overview.steps.clone();
    if !unreadable.is_empty()
        && let Some(state) = steps.iter_mut().find(|s| s.step == step)
    {
        state.health = StepHealth::Error;
        state.reason = Some(format!("Fix {}: it cannot be read", unreadable.join(", ")));
    }
    steps
}

/// The worst health of `steps`, as the whole job's.
fn worst(steps: &[StepState]) -> StepHealth {
    steps
        .iter()
        .map(|s| s.health)
        .max()
        .unwrap_or(StepHealth::Attention)
}

fn step_tab(
    ui: &mut egui::Ui,
    step: Step,
    active: bool,
    state: &openchuck_app::overview::StepState,
) -> egui::Response {
    let available = state.is_available();
    let font = egui::FontId::proportional(13.0);
    let galley =
        ui.painter()
            .layout_no_wrap(step.name().to_owned(), font.clone(), Color32::PLACEHOLDER);
    let size = egui::vec2(galley.size().x + 68.0, WORKFLOW_BAR - 4.0);
    // A step out of reach is still a Tab stop, so a keyboard user can read
    // why on focus (UI-10, UI-14); Enter on it does nothing.
    let sense = if available {
        egui::Sense::click()
    } else {
        egui::Sense::hover() | egui::Sense::FOCUSABLE
    };
    let (rect, response) = ui.allocate_exact_size(size, sense);
    let text = if active {
        ui.visuals().strong_text_color()
    } else if available {
        DARK.muted
    } else {
        DARK.muted.gamma_multiply(0.45)
    };
    let painter = ui.painter();
    let centre = egui::pos2(rect.left() + 22.0, rect.center().y);
    if active {
        painter.circle_filled(centre, 10.0, DARK.accent);
    } else if state.complete {
        painter.circle_stroke(centre, 10.0, Stroke::new(2.0, DARK.ok));
    } else {
        painter.circle_stroke(centre, 10.0, Stroke::new(1.0, text));
    }
    if active && state.complete {
        painter.circle_stroke(centre, 11.5, Stroke::new(2.0, DARK.ok));
    }
    painter.text(
        centre,
        egui::Align2::CENTER_CENTER,
        step.number().to_string(),
        egui::FontId::proportional(11.0),
        if active { Color32::WHITE } else { text },
    );
    painter.galley(
        egui::pos2(rect.left() + 38.0, rect.center().y - galley.size().y / 2.0),
        galley,
        text,
    );
    if active {
        painter.hline(
            rect.x_range(),
            rect.bottom() - 1.0,
            Stroke::new(2.0, DARK.accent),
        );
    }
    if response.has_focus() {
        painter.rect_stroke(
            rect.shrink(1.0),
            RADIUS,
            Stroke::new(2.0, DARK.accent),
            egui::StrokeKind::Inside,
        );
    }
    // The step's own health, by shape as well as colour (issue 210; UI-11).
    // A step out of reach shows none: its reason is the tooltip.
    if available {
        marks::paint(
            painter,
            egui::pos2(rect.right() - 10.0, rect.center().y),
            state.health.mark(),
            marks::SIZE,
        );
    }
    let name = step.name();
    let health = state.health.name();
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Button,
            available,
            active,
            format!("{name}, {health}"),
        )
    });
    let mut tip = match &state.unavailable {
        Some(reason) => format!("{name}: {reason}"),
        None if state.complete => format!("{name} (Alt {}): complete", step.number()),
        None => format!("{name} (Alt {})", step.number()),
    };
    if available {
        tip.push_str(&format!("\n{health}"));
        if let Some(reason) = &state.reason {
            tip.push_str(&format!(": {reason}"));
        }
    }
    response.tip(tip)
}

/// What each step is for, for the empty state's list.
fn step_purpose(step: Step) -> &'static str {
    match step {
        Step::Model => "import, check units and mesh, place on the rotary axis",
        Step::Setup => "machine, stock, part position, work offset, clearance",
        Step::Operations => "select geometry, add operations, generate",
        Step::Simulate => "play the cut and compare stock with model; then post and export",
    }
}

/// What a footer action does, for its tooltip (section 16).
fn action_tip(kind: openchuck_app::overview::PrimaryKind) -> &'static str {
    use openchuck_app::overview::PrimaryKind;
    match kind {
        PrimaryKind::OpenExport => "Open the export dialog (Ctrl E or Alt 5)",
        PrimaryKind::RunSimulation => "Simulate the cut",
        PrimaryKind::GenerateAndSimulate(_) => "Generate the operation, then simulate the cut",
        PrimaryKind::GenerateStale(_) => "Generate the stale operations",
        PrimaryKind::Generate => "Generate the toolpaths; the stock simulation is skipped",
        PrimaryKind::ImportModel | PrimaryKind::Continue(_) => "",
    }
}

/// The footer's short note about the step (specification section 10).
fn step_note(step: Step) -> &'static str {
    match step {
        Step::Model => "Placement steps run in order; undo with Ctrl Z",
        Step::Setup | Step::Operations => {
            "Enter confirms; leaving a form asks about unconfirmed changes; undo with Ctrl Z"
        }
        Step::Simulate => "Results show the latest simulation",
    }
}

/// The view's step for a workflow step, one to one (decision record 0119).
fn view_step(step: Step) -> ViewStep {
    match step {
        Step::Model => ViewStep::Model,
        Step::Setup => ViewStep::Setup,
        Step::Operations => ViewStep::Operations,
        Step::Simulate => ViewStep::Simulate,
    }
}

/// The titles of the menus, in order (specification section 3).
const MENUS: [&str; 6] = ["File", "Edit", "View", "Project", "Tools", "Help"];

/// The width the title bar's menus need: each title as a button, with the
/// spacing between them.
fn menus_width(ui: &egui::Ui) -> f32 {
    let spacing = ui.spacing();
    MENUS
        .iter()
        .map(|title| {
            egui::WidgetText::from(*title)
                .into_galley(ui, None, f32::INFINITY, egui::TextStyle::Button)
                .size()
                .x
                + 2.0 * spacing.button_padding.x
                + spacing.item_spacing.x
        })
        .sum()
}

/// How a recent project is listed: its folder's name, or the whole path for
/// a folder with no name (such as a drive root).
pub(super) fn recent_label(folder: &std::path::Path) -> String {
    folder.file_name().map_or_else(
        || super::checkpoints::shown(folder),
        |name| name.to_string_lossy().into_owned(),
    )
}

/// The width the title bar keeps after the project's name: the save state
/// with its mark, then Undo, Redo and the history button (#1003).
fn title_bar_reserve(
    ui: &egui::Ui,
    state: Option<&(String, egui::Color32, Option<String>)>,
) -> f32 {
    let spacing = ui.spacing().item_spacing.x;
    let button = |glyph: &str| {
        let font = egui::TextStyle::Button.resolve(ui.style());
        ui.painter()
            .layout_no_wrap(glyph.to_owned(), font, egui::Color32::WHITE)
            .size()
            .x
            + 2.0 * ui.spacing().button_padding.x
            + spacing
    };
    let buttons: f32 = ["\u{2630}", "\u{21b7}", "\u{21b6}"]
        .iter()
        .map(|g| button(g))
        .sum();
    let state = state.map_or(0.0, |(text, _, _)| {
        let font = egui::TextStyle::Body.resolve(ui.style());
        // The text, the mark or dot before it (at most a line high), and
        // the spaces between.
        ui.painter()
            .layout_no_wrap(text.clone(), font.clone(), egui::Color32::WHITE)
            .size()
            .x
            + font.size
            + 3.0 * spacing
    });
    buttons + state + spacing
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_ui_09_the_status_bar_says_when_more_jobs_run() {
        // Issue 201: the status bar shows one job; the others are counted,
        // and listed in the Jobs tab.
        assert_eq!(more_jobs(0), "");
        assert_eq!(more_jobs(1), "");
        assert_eq!(more_jobs(2), " (and 1 more job)");
        assert_eq!(more_jobs(3), " (and 2 more jobs)");
    }
}
