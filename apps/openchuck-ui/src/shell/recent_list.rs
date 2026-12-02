// SPDX-License-Identifier: AGPL-3.0-or-later
//! The recent projects on the start card (UI-23, UI-14, UI-15; issue #706;
//! decision 0735, which amends decision 0697 item 1).
//!
//! A list, not buttons: one row per project, the whole row the target, with
//! the name, the folder that holds it (shortened to fit) and when it was last
//! opened. The list is one Tab stop; the arrow keys, Home and End move
//! between rows, Enter opens, Delete removes, and a context menu has Open,
//! Copy path and Remove from the list. Five rows show until "Show all". A
//! missing folder is kept, greyed, and asks what to do when opened. Removing
//! a row and clearing the list both offer Undo.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use eframe::egui::{self, Key, RichText};
use openchuck_app::recent::{
    LocalZone, RecentProject, folder_forms, opened_label, parent_shown, seconds, shown,
};

use super::{Dialog, Next, Shell};
use crate::focus::KeepFocus;

/// How many rows show before "Show all" (decision 0735
/// item 4).
pub(super) const SHOWN_FIRST: usize = 5;
/// A row's height, in points: two lines of text and their padding.
const ROW_HEIGHT: f32 = 40.0;
/// How tall the start card may be, and how tall it was last frame, in
/// points.
#[derive(Debug, Clone, Copy)]
pub(super) struct CardFit {
    pub(super) room: f32,
    pub(super) last: f32,
}
/// The remove cross's side, in points.
const CROSS: f32 = 22.0;

/// The list's state between frames.
#[derive(Debug, Default)]
pub(super) struct RecentUi {
    /// The row the keyboard is on, as an index into the shown rows.
    pub(super) cursor: usize,
    /// Whether every row shows, not only the first five.
    pub(super) show_all: bool,
    /// What the last removal took out, for Undo, and what the list says.
    pub(super) undo: Option<Undone>,
    /// The folders the last check did not find (kept, shown as missing).
    pub(super) missing: Vec<PathBuf>,
    /// The missing project whose folder Locate… is looking for: the project
    /// opened next replaces it in the list.
    pub(super) relocating: Option<PathBuf>,
    /// The keys moved the cursor: its row is scrolled into view.
    pub(super) scroll_to_cursor: bool,
    /// The row whose menu the keyboard opened, while it is open.
    pub(super) menu_row: Option<usize>,
    /// What the user did with the list this frame, for the action log
    /// (NFR-18: without the folder's name).
    pub(super) logged: Option<&'static str>,
}

/// Entries taken out of the list, with their places, for Undo.
#[derive(Debug, Clone)]
pub(super) struct Undone {
    pub(super) removed: Vec<(usize, RecentProject)>,
    /// Those of `removed` whose folder was found missing: Undo marks them
    /// missing again.
    pub(super) missing: Vec<PathBuf>,
    pub(super) text: String,
}

/// What a row asked for this frame.
enum Asked {
    Open(PathBuf),
    Remove(PathBuf),
    Copy(PathBuf),
    /// The menu, asked for by the keyboard (Shift F10 or the menu key).
    Menu,
}

/// The list's own id, the one Tab stop.
pub(super) fn list_id() -> egui::Id {
    egui::Id::unique("recent projects list")
}

impl Shell {
    /// The recent projects on the start card: the heading with "Clear list",
    /// the rows, "Show all" and the Undo line. Draws nothing when the list is
    /// empty and there is nothing to undo.
    ///
    /// `fit` is how tall the card may be and how tall it was last frame: the
    /// rows get what the rest of the card leaves.
    pub(super) fn recent_list(
        &mut self,
        ui: &mut egui::Ui,
        recent: &[RecentProject],
        fit: CardFit,
    ) {
        let ctx = ui.ctx().clone();
        if recent.is_empty() && self.recent_ui.undo.is_none() {
            return;
        }
        ui.add_space(12.0);
        let mut clear = false;
        // The heading at the left and "Clear list" at the rows' right edge,
        // laid out left to right so each text is where its widget is.
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("RECENT PROJECTS")
                    .small()
                    .color(ui.visuals().weak_text_color()),
            );
            if !recent.is_empty() {
                let link = egui::WidgetText::from(RichText::new("Clear list").small())
                    .into_galley(
                        ui,
                        Some(egui::TextWrapMode::Extend),
                        f32::INFINITY,
                        egui::TextStyle::Body,
                    )
                    .size()
                    .x;
                ui.add_space((ui.available_width() - link).max(0.0));
                clear = quiet_link(ui, "Clear list").clicked();
            }
        });
        let shown_count = if self.recent_ui.show_all {
            recent.len()
        } else {
            recent.len().min(SHOWN_FIRST)
        };
        let rows = recent.get(..shown_count).unwrap_or(recent);
        self.recent_ui.cursor = self.recent_ui.cursor.min(shown_count.saturating_sub(1));
        // The rows scroll inside the card when the window is too short for
        // them, so the links under them and the four steps stay in view
        // (UI-16: a smaller window is best effort, every command reachable).
        let rows_id = egui::Id::unique("recent projects rows height");
        let rows_last = ctx.data(|d| d.get_temp::<f32>(rows_id)).unwrap_or(0.0);
        let rest = (fit.last - rows_last).max(0.0);
        let room = (fit.room - rest).max(ROW_HEIGHT * 2.0);
        let scrolled = egui::ScrollArea::vertical()
            .id_salt("recent projects rows")
            .max_height(room)
            .auto_shrink([false, true])
            .show_keeping_focus(ui, |ui| self.recent_rows(ui, rows));
        let rows_height = scrolled.inner_rect.height();
        if (rows_height - rows_last).abs() > 0.5 {
            ctx.data_mut(|d| d.insert_temp(rows_id, rows_height));
            ctx.request_repaint();
        }
        let asked = scrolled.inner;
        if recent.len() > SHOWN_FIRST {
            let text = if self.recent_ui.show_all {
                "Show fewer".to_owned()
            } else {
                format!("Show all {}", recent.len())
            };
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                if quiet_link(ui, &text).clicked() {
                    self.recent_ui.show_all = !self.recent_ui.show_all;
                }
            });
        }
        if let Some(undone) = self.recent_ui.undo.clone() {
            ui.horizontal(|ui| {
                ui.add_space(8.0);
                ui.label(RichText::new(&undone.text).color(ui.visuals().weak_text_color()));
                if quiet_link(ui, "Undo").clicked() {
                    self.settings.restore_recent(undone.removed);
                    for folder in undone.missing {
                        if !self.recent_ui.missing.contains(&folder) {
                            self.recent_ui.missing.push(folder);
                        }
                    }
                    self.settings_touched();
                    self.recent_ui.undo = None;
                }
            });
        }
        if clear {
            let removed = self.settings.clear_recent();
            self.recent_ui.undo = Some(Undone {
                removed,
                missing: self.recent_ui.missing.clone(),
                text: "Recent list cleared.".to_owned(),
            });
            self.recent_ui.cursor = 0;
            self.settings_touched();
        }
        match asked {
            Some(Asked::Open(folder)) => self.open_recent_entry(&folder, &ctx),
            Some(Asked::Remove(folder)) => self.remove_recent_entry(&folder),
            Some(Asked::Copy(folder)) => ctx.copy_text(shown(&folder)),
            Some(Asked::Menu) | None => {}
        }
    }

    /// Draws the rows, and the list's one Tab stop over them; what was asked.
    fn recent_rows(&mut self, ui: &mut egui::Ui, rows: &[RecentProject]) -> Option<Asked> {
        // The rows touch: the list's rectangle is theirs exactly.
        ui.spacing_mut().item_spacing.y = 0.0;
        let width = ui.available_width();
        let top = ui.cursor().min;
        let list_rect =
            egui::Rect::from_min_size(top, egui::vec2(width, ROW_HEIGHT * rows.len() as f32));
        // The list is the one Tab stop; it takes no clicks of its own, so the
        // rows under it keep theirs.
        let list = ui.interact(list_rect, list_id(), egui::Sense::FOCUSABLE);
        list.widget_info(|| egui::WidgetInfo::labeled(egui::Role::List, true, "Recent projects"));
        let focused = list.has_focus();
        if focused {
            ui.memory_mut(|m| {
                m.set_focus_lock_filter(
                    list_id(),
                    egui::EventFilter {
                        vertical_arrows: true,
                        ..Default::default()
                    },
                );
            });
        }
        let mut asked = None;
        if focused && !rows.is_empty() {
            asked = self.recent_keys(ui, rows);
        }
        let menu_from_keys = matches!(asked, Some(Asked::Menu));
        if menu_from_keys {
            asked = None;
        }
        // Now, and the computer's time zone, once for every row.
        let now = Clock {
            now: seconds(SystemTime::now()),
            zone: LocalZone::system(),
        };
        let home = std::env::home_dir();
        for (index, entry) in rows.iter().enumerate() {
            let missing = self.recent_ui.missing.contains(&entry.folder);
            let at_cursor = focused && index == self.recent_ui.cursor;
            // The menu and the full-path tooltip share the row's popup, so
            // the tooltip waits while the menu is asked for or open.
            let menu_wanted =
                (menu_from_keys && at_cursor) || self.recent_ui.menu_row == Some(index);
            let row = recent_row(
                ui,
                entry,
                RowState {
                    missing,
                    at_cursor,
                    menu_wanted,
                },
                &now,
                home.as_deref(),
            );
            if row.cross {
                asked = Some(Asked::Remove(entry.folder.clone()));
            } else if row.response.clicked() {
                self.recent_ui.cursor = index;
                list.request_focus();
                asked = Some(Asked::Open(entry.folder.clone()));
            } else if row.response.secondary_clicked() {
                self.recent_ui.cursor = index;
                list.request_focus();
            }
            if at_cursor && std::mem::take(&mut self.recent_ui.scroll_to_cursor) {
                ui.scroll_to_rect_animation(
                    row.response.rect,
                    None,
                    egui::style::ScrollAnimation::none(),
                );
            }
            let open_now = menu_from_keys && at_cursor;
            if open_now {
                self.recent_ui.menu_row = Some(index);
            }
            // The menu: at the pointer for a right click; under the row's
            // name when the keyboard asked for it.
            let popup = if self.recent_ui.menu_row == Some(index) {
                let at = row.response.rect.left_bottom() + egui::vec2(8.0, 0.0);
                egui::Popup::menu(&row.response)
                    .at_position(at)
                    .open_memory(open_now.then_some(egui::SetOpenCommand::Bool(true)))
            } else {
                egui::Popup::context_menu(&row.response)
            };
            let id = popup.get_id();
            popup.show(|ui| {
                if ui.button("Open").clicked() {
                    asked = Some(Asked::Open(entry.folder.clone()));
                    ui.close();
                }
                if ui.button("Copy path").clicked() {
                    asked = Some(Asked::Copy(entry.folder.clone()));
                    ui.close();
                }
                if ui.button("Remove from the list").clicked() {
                    asked = Some(Asked::Remove(entry.folder.clone()));
                    ui.close();
                }
            });
            if self.recent_ui.menu_row == Some(index) && !egui::Popup::is_id_open(ui.ctx(), id) {
                self.recent_ui.menu_row = None;
            }
        }
        asked
    }

    /// The list's keys while it has the keyboard: arrows, Home, End, Enter,
    /// Delete, and the menu (Shift F10 or the context menu key).
    fn recent_keys(&mut self, ui: &egui::Ui, rows: &[RecentProject]) -> Option<Asked> {
        let last = rows.len() - 1;
        let pressed = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
        let before = self.recent_ui.cursor;
        let cursor = &mut self.recent_ui.cursor;
        if pressed(Key::ArrowDown) {
            *cursor = (*cursor + 1).min(last);
        }
        if pressed(Key::ArrowUp) {
            *cursor = cursor.saturating_sub(1);
        }
        if pressed(Key::Home) {
            *cursor = 0;
        }
        if pressed(Key::End) {
            *cursor = last;
        }
        self.recent_ui.scroll_to_cursor |= *cursor != before;
        let entry = rows.get(*cursor)?;
        if pressed(Key::Enter) {
            return Some(Asked::Open(entry.folder.clone()));
        }
        if pressed(Key::Delete) || pressed(Key::Backspace) {
            return Some(Asked::Remove(entry.folder.clone()));
        }
        let shift_f10 = ui.input_mut(|i| i.consume_key(egui::Modifiers::SHIFT, Key::F10));
        if shift_f10 || pressed(Key::Menu) {
            return Some(Asked::Menu);
        }
        None
    }

    /// Opens a recent project, or for one whose folder is missing, asks
    /// what to do (decision 0735 item 2).
    pub(super) fn open_recent_entry(&mut self, folder: &Path, ctx: &egui::Context) {
        self.recent_ui.logged = Some("Open recent project");
        if self.recent_ui.missing.iter().any(|m| m == folder) {
            self.dialog = Some(Dialog::RecentMissing(folder.to_path_buf()));
        } else {
            self.open_recent(folder, ctx);
        }
    }

    /// Takes a project out of the recent list, with Undo; the project's
    /// folder is not touched.
    pub(super) fn remove_recent_entry(&mut self, folder: &Path) {
        if let Some(removed) = self.settings.remove_recent(folder) {
            let name = removed.1.name();
            let missing: Vec<PathBuf> = self
                .recent_ui
                .missing
                .iter()
                .filter(|m| *m == folder)
                .cloned()
                .collect();
            self.recent_ui.undo = Some(Undone {
                removed: vec![removed],
                missing,
                text: format!("{name} removed from the list."),
            });
            self.recent_ui.missing.retain(|m| m != folder);
            self.recent_ui.logged = Some("Remove recent project");
            self.settings_touched();
        }
    }

    /// Locate… for a missing project: the Open dialog, and the project
    /// opened from it replaces the missing entry. The dialog starts at the
    /// folder that held it, as written: the disk is not looked at here, on
    /// the window's thread, where a drive or share that is not connected
    /// could stall it (the folder check runs off the thread, issue 381).
    pub(super) fn locate_recent(&mut self, folder: PathBuf, ctx: &egui::Context) {
        let start = folder.parent().map(super::checkpoints::shown);
        self.recent_ui.relocating = Some(folder);
        self.open_hint = start;
        self.request(Next::Open, ctx);
    }

    /// Notes the project just opened in the recent list: first, with the
    /// time; when Locate… was looking for a missing one, in its place.
    pub(super) fn note_opened(&mut self, location: &Path) {
        let now = SystemTime::now();
        match self.recent_ui.relocating.take() {
            Some(from) => {
                self.settings.relocated(&from, location, now);
                self.recent_ui.missing.retain(|m| *m != from);
            }
            None => self.settings.opened(location, now),
        }
        self.recent_ui.undo = None;
    }
}

/// A quiet link: muted text, underlined on hover, a Tab stop with the focus
/// ring.
fn quiet_link(ui: &mut egui::Ui, text: &str) -> egui::Response {
    ui.add(egui::Link::new(
        RichText::new(text)
            .small()
            .color(ui.visuals().weak_text_color()),
    ))
}

/// How a row is drawn.
struct RowState {
    /// Its folder was not found.
    missing: bool,
    /// It has the keyboard.
    at_cursor: bool,
    /// Its menu is asked for from the keyboard, or open from it.
    menu_wanted: bool,
}

/// The time the rows are drawn at, in seconds since 1970, and the zone
/// their last-opened times are said in.
struct Clock {
    now: u64,
    zone: LocalZone,
}

/// One drawn row: its response, and whether its cross was pressed.
struct Row {
    response: egui::Response,
    cross: bool,
}

/// Draws one row: the name, the shortened folder (or "Folder not found")
/// under it, the time and the cross at the right. The whole row is the
/// target; it takes no Tab stop of its own (the list has it).
fn recent_row(
    ui: &mut egui::Ui,
    entry: &RecentProject,
    state: RowState,
    now: &Clock,
    home: Option<&Path>,
) -> Row {
    let RowState {
        missing,
        at_cursor,
        menu_wanted,
    } = state;
    let width = ui.available_width();
    let (rect, response) =
        ui.allocate_exact_size(egui::vec2(width, ROW_HEIGHT), egui::Sense::CLICK);
    let name = entry.name();
    let when = entry
        .opened
        .filter(|_| !missing)
        .map(|t| opened_label(t, now.now, &now.zone));
    response.widget_info(|| {
        let mut said = format!("{name}, folder {}", parent_shown(&entry.folder));
        if missing {
            said.push_str(", folder not found");
        } else if let Some(when) = &when {
            said.push_str(&format!(", opened {}", when.to_lowercase()));
        }
        egui::WidgetInfo::labeled(egui::Role::ListItem, true, said)
    });
    let visuals = ui.visuals().clone();
    // The pointer anywhere on the row, the cross included (which is over it).
    let hovered = ui.rect_contains_pointer(rect);
    if hovered || at_cursor {
        ui.painter()
            .rect_filled(rect, 3.0, visuals.widgets.hovered.weak_bg_fill);
    }
    if at_cursor {
        ui.painter().rect_stroke(
            rect,
            3.0,
            egui::Stroke::new(2.0, crate::theme::DARK.accent),
            egui::StrokeKind::Inside,
        );
    }
    let text = visuals.text_color();
    let weak = visuals.weak_text_color();
    let body = egui::TextStyle::Body.resolve(ui.style());
    let small = egui::FontId::proportional(crate::theme::size::HEADING);
    let right_room = CROSS + 8.0 + 90.0;
    let text_width = (rect.width() - 16.0 - right_room).max(40.0);
    // The time and the cross, at the right.
    let cross_rect = egui::Rect::from_center_size(
        egui::pos2(rect.right() - 4.0 - CROSS / 2.0, rect.center().y),
        egui::vec2(CROSS, CROSS),
    );
    if let Some(when) = &when {
        ui.painter().text(
            egui::pos2(cross_rect.left() - 8.0, rect.center().y),
            egui::Align2::RIGHT_CENTER,
            when,
            small.clone(),
            weak,
        );
    }
    // The name, cut at the end if it is too wide, then the folder line.
    let name_galley = ui.painter().layout_job(single_line(
        &name,
        body,
        if missing { weak } else { text },
        text_width,
    ));
    ui.painter()
        .galley(rect.left_top() + egui::vec2(8.0, 5.0), name_galley, text);
    let folder_text = if missing {
        format!("Folder not found · {}", parent_shown(&entry.folder))
    } else {
        fitted_folder(ui, &entry.folder, home, &small, text_width)
    };
    let folder_colour = if missing { visuals.warn_fg_color } else { weak };
    let folder_galley =
        ui.painter()
            .layout_job(single_line(&folder_text, small, folder_colour, text_width));
    ui.painter().galley(
        rect.left_top() + egui::vec2(8.0, 22.0),
        folder_galley,
        folder_colour,
    );
    // The cross shows on hover and while the row has the keyboard.
    let mut cross = false;
    if hovered || at_cursor {
        let cross_response =
            ui.interact(cross_rect, response.id.with("remove"), egui::Sense::CLICK);
        cross_response.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, "Remove from the list")
        });
        if cross_response.hovered() {
            ui.painter()
                .rect_filled(cross_rect, 3.0, visuals.widgets.active.weak_bg_fill);
        }
        ui.painter().text(
            cross_rect.center(),
            egui::Align2::CENTER_CENTER,
            "×",
            egui::FontId::proportional(15.0),
            if cross_response.hovered() { text } else { weak },
        );
        crate::focus::tip_at_cursor(&cross_response, false, |ui| {
            ui.label("Remove from the list");
        });
        cross = cross_response.clicked();
    }
    // The full path, on hover and at once while the row has the keyboard.
    let menu_open = menu_wanted
        || response.secondary_clicked()
        || egui::Popup::is_id_open(ui.ctx(), egui::Popup::default_response_id(&response));
    if !menu_open {
        let full = shown(&entry.folder);
        crate::focus::tip_at_cursor(&response, at_cursor, |ui| {
            ui.label(full);
        });
    }
    Row { response, cross }
}

/// One line of text, cut with "…" at the end if wider than `width`.
fn single_line(
    text: &str,
    font: egui::FontId,
    colour: egui::Color32,
    width: f32,
) -> egui::text::LayoutJob {
    let mut job = egui::text::LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap = egui::text::TextWrapping::truncate_at_width(width);
    job
}

/// The longest form of the folder line that fits `width` (decision
/// 0735 item 6).
fn fitted_folder(
    ui: &egui::Ui,
    folder: &Path,
    home: Option<&Path>,
    font: &egui::FontId,
    width: f32,
) -> String {
    let forms = folder_forms(folder, home);
    ui.fonts_mut(|fonts| {
        forms
            .iter()
            .find(|f| {
                fonts
                    .layout_no_wrap((*f).clone(), font.clone(), egui::Color32::WHITE)
                    .size()
                    .x
                    <= width
            })
            .or(forms.last())
            .cloned()
            .unwrap_or_default()
    })
}
