// SPDX-License-Identifier: AGPL-3.0-or-later
//! The start card's recent projects as a list (issue #706; UI-23, UI-14,
//! UI-15, UI-16, NFR-18; decision 0735, which amends decision
//! 0697 item 1). Generated folders only.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::PathBuf;

use eframe::egui::{self, Key, Modifiers};

use super::checkpoint_tests::click;
use super::frame_tests::Rig;
use super::recent_list::list_id;
use super::start_page_tests::{rig_with_recent, text_at};
use super::{Dialog, Shell};

/// Tabs until the recent list has the keyboard; the Tab presses it took.
fn tab_to_list(rig: &mut Rig) -> usize {
    for presses in 1..=60 {
        rig.tab(false);
        if rig.focused().is_some_and(|f| f.id == list_id()) {
            return presses;
        }
    }
    panic!("Tab never reached the recent list");
}

/// Clicks the text that is exactly `text`, the last painted (a menu or a
/// dialog is painted over the card).
/// The card is centred from its height the frame before, so a change to
/// the list settles a frame later: two frames are drawn before looking.
fn click_exact(rig: &mut Rig, text: &str) {
    rig.frame(Vec::new());
    rig.frame(Vec::new());
    let at = rig
        .visible_text_rects()
        .into_iter()
        .rfind(|(t, _)| t == text)
        .unwrap_or_else(|| panic!("missing {text}: {:?}", rig.texts()))
        .1
        .center();
    rig.click(at);
}

fn press(rig: &mut Rig, key: Key) {
    rig.press(key, Modifiers::NONE);
    rig.frame(Vec::new());
}

/// The folders of the recent list, newest first.
fn folders(rig: &Rig) -> Vec<PathBuf> {
    rig.shell.settings.recent_folders()
}

/// Waits until the background folder check has answered.
fn checked(rig: &mut Rig) {
    // A check still running from before (the start-up one) is let finish
    // first, so the one asked here looks at the folders as they are now.
    settle_checks(rig);
    rig.shell.recent_checked_at = None;
    rig.frame(Vec::new());
    settle_checks(rig);
    rig.frame(Vec::new());
}

/// Waits until no folder check is running, and keeps a new one from being
/// asked by itself meanwhile (one is due every few seconds).
fn settle_checks(rig: &mut Rig) {
    let deadline = std::time::Instant::now() + crate::testing::wait_limit(10);
    loop {
        rig.shell.recent_checked_at = Some(std::time::Instant::now());
        if rig.shell.recent_check.is_none() {
            return;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "the check never ended"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.frame(Vec::new());
    }
}

/// Asks a folder check that waits on `gate` (held by the caller): no other
/// check is running when it is asked, and the one running is this one (its
/// thread holds the third reference to the gate).
fn ask_held_check(rig: &mut Rig, gate: &std::sync::Arc<std::sync::Mutex<()>>) {
    settle_checks(rig);
    rig.shell.recent_gate = Some(std::sync::Arc::clone(gate));
    rig.shell.recent_checked_at = None;
    rig.frame(Vec::new());
    assert!(rig.shell.recent_check.is_some(), "the check was asked");
    assert_eq!(
        std::sync::Arc::strong_count(gate),
        3,
        "the check running is the held one"
    );
}

/// The list is one Tab stop: no row is a Tab stop of its own, the arrow
/// keys, Home and End move between rows and keep the keyboard in the list,
/// Enter opens the row, and the next Tab leaves.
#[test]
fn req_ui_23_req_ui_14_the_list_is_one_tab_stop_moved_in_with_the_arrows() {
    let (mut rig, root, made) = rig_with_recent("list-keys", 3);
    let rows: Vec<egui::Rect> = (0..3)
        .map(|i| text_at(&rig, &format!("job-{i}")).unwrap())
        .collect();
    // Round the whole window once: the list is reached, and no stop is a
    // single row.
    let mut stops = Vec::new();
    for _ in 0..60 {
        rig.tab(false);
        if let Some(f) = rig.focused() {
            stops.push((f.id, f.rect));
        }
    }
    assert!(stops.iter().any(|(id, _)| *id == list_id()), "{stops:?}");
    for (id, rect) in &stops {
        let one_row = rows.iter().filter(|r| rect.contains_rect(**r)).count() == 1;
        assert!(!one_row || *id == list_id(), "a row is its own Tab stop");
    }
    // In the list: the first row the first time.
    tab_to_list(&mut rig);
    assert_eq!(rig.shell.recent_ui.cursor, 0);
    for (key, row) in [
        (Key::ArrowDown, 1),
        (Key::ArrowDown, 2),
        (Key::ArrowDown, 2),
        (Key::Home, 0),
        (Key::ArrowUp, 0),
        (Key::End, 2),
        (Key::ArrowUp, 1),
    ] {
        press(&mut rig, key);
        assert_eq!(rig.shell.recent_ui.cursor, row, "after {key:?}");
        assert!(
            rig.focused().is_some_and(|f| f.id == list_id()),
            "the arrows keep the keyboard in the list"
        );
    }
    // The row with the keyboard shows its full path at once.
    assert!(
        rig.shows(&super::checkpoints::shown(&made[1])),
        "{:?}",
        rig.texts()
    );
    // The next Tab leaves the list, and coming back lands on the same row.
    rig.tab(false);
    assert!(rig.focused().is_none_or(|f| f.id != list_id()));
    rig.tab(true);
    assert!(rig.focused().is_some_and(|f| f.id == list_id()));
    assert_eq!(rig.shell.recent_ui.cursor, 1);
    press(&mut rig, Key::Enter);
    match &rig.shell.dialog {
        Some(Dialog::Folder { create, folder, .. }) => {
            assert!(!create);
            assert_eq!(*folder, super::checkpoints::shown(&made[1]));
        }
        other => panic!("expected the Open dialog, got {other:?}"),
    }
    std::fs::remove_dir_all(root).ok();
}

/// The whole row is the target: a click away from its text opens it too.
#[test]
fn req_ui_23_the_whole_row_is_the_target() {
    let (mut rig, root, made) = rig_with_recent("list-row", 2);
    let name = text_at(&rig, "job-1").unwrap();
    let when = text_at(&rig, "10 min ago").unwrap();
    // On the name's line, between the name and the time, away from any
    // text. The folder line under it can be as wide as the row (a long
    // temporary folder on Windows), so the point stays on the first line.
    let texts = rig.visible_text_rects();
    let at = (1..20)
        .map(|i| {
            let x = name.right() + (when.left() - name.right()) * i as f32 / 20.0;
            egui::pos2(x, name.center().y)
        })
        .find(|p| !texts.iter().any(|(_, r)| r.contains(*p)))
        .unwrap_or_else(|| panic!("a point on no text beside {name:?}: {texts:?}"));
    rig.click(at);
    rig.frame(Vec::new());
    match &rig.shell.dialog {
        Some(Dialog::Folder { folder, .. }) => {
            assert_eq!(*folder, super::checkpoints::shown(&made[1]));
        }
        other => panic!("expected the Open dialog, got {other:?}"),
    }
    std::fs::remove_dir_all(root).ok();
}

/// Delete removes the row with the keyboard; Undo puts it back where it
/// was, with its time. The log names the command, never the folder.
#[test]
fn req_ui_23_req_nfr_18_delete_removes_a_row_and_undo_puts_it_back() {
    let (mut rig, root, made) = rig_with_recent("list-delete", 3);
    let before = rig.shell.settings.recent.clone();
    tab_to_list(&mut rig);
    press(&mut rig, Key::ArrowDown);
    rig.shell.logged_clicks.clear();
    press(&mut rig, Key::Delete);
    assert_eq!(folders(&rig), [made[0].clone(), made[2].clone()]);
    assert!(made[1].is_dir(), "the project's folder is not touched");
    assert!(
        rig.shows("job-1 removed from the list."),
        "{:?}",
        rig.texts()
    );
    assert!(
        rig.shell
            .logged_clicks
            .contains(&"click: 'Remove recent project'".to_owned()),
        "{:?}",
        rig.shell.logged_clicks
    );
    assert!(!rig.shell.logged_clicks.iter().any(|l| l.contains("job-")));
    click_exact(&mut rig, "Undo");
    rig.frame(Vec::new());
    assert_eq!(
        rig.shell.settings.recent, before,
        "back in its place, with its time"
    );
    assert!(!rig.shows("removed from the list"));
    std::fs::remove_dir_all(root).ok();
}

/// The cross shows on hover, and removes that row.
#[test]
fn req_ui_23_req_ui_14_the_cross_shows_on_hover_and_removes_the_row() {
    let (mut rig, root, made) = rig_with_recent("list-cross", 2);
    assert!(!rig.shows("×"), "no cross until hover or focus");
    let name = text_at(&rig, "job-0").unwrap();
    rig.frame(vec![egui::Event::PointerMoved(name.center())]);
    rig.frame(Vec::new());
    let cross = text_at(&rig, "×").expect("the cross shows on hover");
    assert!(
        (cross.center().y - name.bottom()).abs() < 20.0,
        "on the hovered row"
    );
    rig.click(cross.center());
    rig.frame(Vec::new());
    assert_eq!(folders(&rig), [made[1].clone()]);
    assert!(
        rig.shell.dialog.is_none(),
        "the cross does not open the row"
    );
    assert!(rig.shows("job-0 removed from the list."));
    // With the keyboard, the row at the cursor shows its cross.
    tab_to_list(&mut rig);
    assert!(rig.shows("×"));
    std::fs::remove_dir_all(root).ok();
}

/// Clear list asks nothing first and offers the same Undo.
#[test]
fn req_ui_23_req_ui_15_clear_list_asks_nothing_and_offers_undo() {
    let (mut rig, root, _) = rig_with_recent("list-clear", 3);
    let before = rig.shell.settings.recent.clone();
    click(&mut rig, "Clear list");
    rig.frame(Vec::new());
    assert!(rig.shell.dialog.is_none(), "no question first");
    assert!(rig.shell.settings.recent.is_empty());
    assert!(rig.shows("Recent list cleared."), "{:?}", rig.texts());
    assert!(!rig.shows("job-0"));
    click_exact(&mut rig, "Undo");
    rig.frame(Vec::new());
    assert_eq!(rig.shell.settings.recent, before);
    assert!(rig.shows("job-2"));
    std::fs::remove_dir_all(root).ok();
}

/// A right click, Shift F10 and the menu key open the row's menu: Open,
/// Copy path and Remove from the list.
#[test]
fn req_ui_23_req_ui_14_the_rows_menu_opens_copies_and_removes() {
    let (mut rig, root, made) = rig_with_recent("list-menu", 2);
    let name = text_at(&rig, "job-1").unwrap();
    rig.frame(vec![egui::Event::PointerMoved(name.center())]);
    for pressed in [true, false] {
        rig.frame(vec![egui::Event::PointerButton {
            pos: name.center(),
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: Modifiers::NONE,
        }]);
    }
    rig.frame(Vec::new());
    for item in ["Open", "Copy path", "Remove from the list"] {
        assert!(rig.shows(item), "{item}: {:?}", rig.texts());
    }
    click(&mut rig, "Copy path");
    let copied: Vec<String> = rig
        .commands
        .iter()
        .filter_map(|c| match c {
            egui::OutputCommand::CopyText(t) => Some(t.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(copied, [super::checkpoints::shown(&made[1])]);
    rig.frame(Vec::new());
    assert!(!rig.shows("Copy path"), "the menu closes");
    // From the keyboard: the menu at the row with the keyboard.
    tab_to_list(&mut rig);
    rig.press(Key::F10, Modifiers::SHIFT);
    rig.frame(Vec::new());
    assert!(rig.shows("Remove from the list"), "{:?}", rig.texts());
    // Tab comes back to the row that last had the keyboard: the one right
    // clicked.
    assert_eq!(rig.shell.recent_ui.cursor, 1);
    click_exact(&mut rig, "Remove from the list");
    rig.frame(Vec::new());
    assert_eq!(folders(&rig), [made[0].clone()]);
    tab_to_list(&mut rig);
    press(&mut rig, Key::Menu);
    assert!(rig.shows("Copy path"), "{:?}", rig.texts());
    click_exact(&mut rig, "Open");
    rig.frame(Vec::new());
    assert!(matches!(
        rig.shell.dialog,
        Some(Dialog::Folder { create: false, .. })
    ));
    std::fs::remove_dir_all(root).ok();
}

/// Five rows show; "Show all 10" opens the rest in place and "Show fewer"
/// closes them.
#[test]
fn req_ui_23_five_rows_show_then_show_all() {
    let (mut rig, root, _) = rig_with_recent("list-five", 10);
    rig.size = egui::vec2(1920.0, 1080.0);
    rig.frame(Vec::new());
    let shown = |rig: &Rig| (0..10).filter(|i| rig.shows(&format!("job-{i}"))).count();
    assert_eq!(shown(&rig), 5);
    assert!(rig.shows("Show all 10"));
    click_exact(&mut rig, "Show all 10");
    rig.frame(Vec::new());
    assert_eq!(shown(&rig), 10, "{:?}", rig.texts());
    click_exact(&mut rig, "Show fewer");
    rig.frame(Vec::new());
    assert_eq!(shown(&rig), 5);
    std::fs::remove_dir_all(root).ok();
}

/// At 1920 by 1080 and 1920 by 1000, with ten recent projects, the card shows its five rows
/// and "Show all 10" whole, at most 560 points wide, with its buttons, the
/// drop zone and the four steps. With all ten open the rows scroll inside
/// the card when the dock leaves too little room, and the rest stays in view
/// (UI-16: no smaller size is promised).
#[test]
fn req_ui_23_req_ui_16_the_start_card_fits_1920_by_1080_with_ten_recent_projects() {
    let (mut rig, root, _) = rig_with_recent("list-fit", 10);
    // The verified sizes of UI-16 (decision 0706).
    for (size, show_all) in crate::testing::VERIFIED_WINDOWS
        .into_iter()
        .flat_map(|size| [(size, false), (size, true)])
    {
        rig.size = size;
        rig.shell.recent_ui.show_all = show_all;
        for _ in 0..6 {
            rig.frame(Vec::new());
        }
        let link = if show_all {
            "Show fewer"
        } else {
            "Show all 10"
        };
        let card = rig
            .ctx
            .data(|d| d.get_temp::<egui::Rect>(egui::Id::unique("start card")))
            .unwrap();
        assert!(card.width() <= 560.5, "{card:?}");
        assert!(
            card.right() <= size.x && card.bottom() <= size.y,
            "{card:?} at {size:?}"
        );
        for text in [
            "Open project…",
            "New project…",
            "Clear list",
            "job-0",
            "job-4",
            link,
            "Drop an STL or STEP file here",
            "4  Simulate",
        ] {
            let rect = rig
                .visible_text_rects()
                .into_iter()
                .find(|(t, r)| t.contains(text) && card.intersects(*r))
                .unwrap_or_else(|| panic!("{text}, all {show_all} at {size:?}: {:?}", rig.texts()))
                .1;
            assert!(
                card.contains_rect(rect),
                "{text}, all {show_all} at {size:?}: {rect:?} {card:?}"
            );
            assert!(rect.height() > 9.0, "{text} is whole: {rect:?}");
        }
    }
    std::fs::remove_dir_all(root).ok();
}

/// A missing folder stays, greyed, with "Folder not found" and no time;
/// opening it asks, and Locate… opens the Open dialog near where it was.
/// The project opened from there takes its place, first in the list.
#[test]
fn req_ui_23_req_ui_15_a_missing_folder_is_kept_and_locate_replaces_it() {
    let (mut rig, root, made) = rig_with_recent("list-missing", 2);
    std::fs::remove_dir_all(&made[0]).unwrap();
    checked(&mut rig);
    assert_eq!(rig.shell.recent_ui.missing, [made[0].clone()]);
    assert_eq!(folders(&rig), made, "kept");
    assert!(rig.shows("job-0"));
    assert!(rig.shows("Folder not found · "), "{:?}", rig.texts());
    assert!(!rig.shows("5 min ago"), "a missing project shows no time");
    click(&mut rig, "job-0");
    rig.frame(Vec::new());
    assert!(
        matches!(&rig.shell.dialog, Some(Dialog::RecentMissing(f)) if *f == made[0]),
        "{:?}",
        rig.shell.dialog
    );
    for text in [
        "Project not found",
        "may have been moved, renamed or deleted",
        "Locate…",
        "Remove from the list",
        "Cancel",
    ] {
        assert!(rig.shows(text), "{text}: {:?}", rig.texts());
    }
    click(&mut rig, "Locate…");
    rig.frame(Vec::new());
    match &rig.shell.dialog {
        Some(Dialog::Folder { create, folder, .. }) => {
            assert!(!create);
            assert_eq!(
                *folder,
                super::checkpoints::shown(&root.canonicalize().unwrap())
            );
        }
        other => panic!("expected the Open dialog, got {other:?}"),
    }
    assert_eq!(rig.shell.recent_ui.relocating.as_ref(), Some(&made[0]));
    // The project, found elsewhere, is opened from the dialog.
    let moved = root.join("moved");
    Shell::with_settings(false, None, None).create(moved.join("job-0"), "Job");
    let moved = moved.join("job-0").canonicalize().unwrap();
    rig.shell.dialog = Some(Dialog::Folder {
        create: false,
        folder: super::checkpoints::shown(&moved),
        name: String::new(),
    });
    rig.shell.accept_form_dialog();
    rig.frame(Vec::new());
    assert!(rig.shell.app.is_some(), "{:?}", rig.shell.dialog);
    assert_eq!(folders(&rig), [moved, made[1].clone()]);
    assert!(rig.shell.recent_ui.missing.is_empty());
    assert!(rig.shell.recent_ui.relocating.is_none());
    std::fs::remove_dir_all(root).ok();
}

/// A folder check asked before Locate… replaced the missing project, and
/// answered after, does not mark the old folder missing again: only the
/// folders still in the list take its answer. (On a slow computer the
/// check runs again every few seconds, so such an answer can arrive at
/// any time.)
#[test]
fn req_ui_23_req_ui_15_a_late_folder_check_does_not_mark_a_relocated_project_missing() {
    let (mut rig, root, made) = rig_with_recent("list-late-relocate", 2);
    std::fs::remove_dir_all(&made[0]).unwrap();
    checked(&mut rig);
    assert_eq!(rig.shell.recent_ui.missing, [made[0].clone()]);
    // A new check of [job-0, job-1] is asked, and held.
    let gate = std::sync::Arc::new(std::sync::Mutex::new(()));
    let held = gate.lock().unwrap();
    ask_held_check(&mut rig, &gate);
    // Meanwhile Locate… finds the project somewhere else.
    rig.shell.locate_recent(made[0].clone(), &rig.ctx.clone());
    rig.frame(Vec::new());
    let moved = root.join("moved");
    Shell::with_settings(false, None, None).create(moved.join("job-0"), "Job");
    let moved = moved.join("job-0").canonicalize().unwrap();
    rig.shell.dialog = Some(Dialog::Folder {
        create: false,
        folder: super::checkpoints::shown(&moved),
        name: String::new(),
    });
    rig.shell.accept_form_dialog();
    rig.frame(Vec::new());
    assert_eq!(folders(&rig), [moved, made[1].clone()]);
    assert!(rig.shell.recent_ui.missing.is_empty());
    // The held answer, made before the move, now arrives.
    drop(held);
    let deadline = std::time::Instant::now() + crate::testing::wait_limit(10);
    while rig.shell.recent_check.is_some() {
        assert!(
            std::time::Instant::now() < deadline,
            "the check never ended"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.frame(Vec::new());
    }
    assert!(
        rig.shell.recent_ui.missing.is_empty(),
        "a folder no longer in the list is not marked: {:?}",
        rig.shell.recent_ui.missing
    );
    std::fs::remove_dir_all(root).ok();
}

/// A folder check that did not look at a project (it was out of the list
/// when the check was asked) leaves that project's mark as it is: a
/// missing project put back by Undo meanwhile stays missing.
#[test]
fn req_ui_23_a_late_folder_check_leaves_a_project_it_did_not_look_at() {
    let (mut rig, root, made) = rig_with_recent("list-late-undo", 2);
    std::fs::remove_dir_all(&made[1]).unwrap();
    checked(&mut rig);
    rig.shell.remove_recent_entry(&made[1]);
    // A check of [job-0] alone is asked, and held.
    let gate = std::sync::Arc::new(std::sync::Mutex::new(()));
    let held = gate.lock().unwrap();
    ask_held_check(&mut rig, &gate);
    click_exact(&mut rig, "Undo");
    rig.frame(Vec::new());
    assert_eq!(rig.shell.recent_ui.missing, [made[1].clone()]);
    drop(held);
    let deadline = std::time::Instant::now() + crate::testing::wait_limit(10);
    while rig.shell.recent_check.is_some() {
        assert!(
            std::time::Instant::now() < deadline,
            "the check never ended"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
        rig.frame(Vec::new());
    }
    assert_eq!(rig.shell.recent_ui.missing, [made[1].clone()]);
    std::fs::remove_dir_all(root).ok();
}

/// Remove from the list, from the missing question, takes the entry out
/// with Undo; Cancel leaves it.
#[test]
fn req_ui_23_the_missing_question_removes_or_cancels() {
    let (mut rig, root, made) = rig_with_recent("list-missing-remove", 2);
    std::fs::remove_dir_all(&made[1]).unwrap();
    checked(&mut rig);
    click(&mut rig, "job-1");
    rig.frame(Vec::new());
    click(&mut rig, "Cancel");
    rig.frame(Vec::new());
    assert!(rig.shell.dialog.is_none());
    assert_eq!(folders(&rig), made);
    click(&mut rig, "job-1");
    rig.frame(Vec::new());
    click_exact(&mut rig, "Remove from the list");
    rig.frame(Vec::new());
    assert_eq!(folders(&rig), [made[0].clone()]);
    assert!(rig.shows("job-1 removed from the list."));
    std::fs::remove_dir_all(root).ok();
}

/// A missing project removed from the list and put back with Undo is still
/// missing: greyed, and choosing it asks again.
#[test]
fn req_ui_23_undo_keeps_a_missing_project_missing() {
    let (mut rig, root, made) = rig_with_recent("list-missing-undo", 2);
    std::fs::remove_dir_all(&made[1]).unwrap();
    checked(&mut rig);
    rig.shell.remove_recent_entry(&made[1]);
    rig.frame(Vec::new());
    click_exact(&mut rig, "Undo");
    rig.frame(Vec::new());
    assert_eq!(folders(&rig), made);
    assert_eq!(rig.shell.recent_ui.missing, [made[1].clone()]);
    assert!(rig.shows("Folder not found · "), "{:?}", rig.texts());
    click(&mut rig, "job-1");
    rig.frame(Vec::new());
    assert!(
        matches!(&rig.shell.dialog, Some(Dialog::RecentMissing(f)) if *f == made[1]),
        "{:?}",
        rig.shell.dialog
    );
    std::fs::remove_dir_all(root).ok();
}

/// Locate… starts the Open dialog at the folder that held the project, as
/// written: it does not look at the disk on the window's thread, where a
/// drive or share that is not connected could stall it. Here that folder
/// is gone too, and the dialog still starts there.
#[test]
fn req_ui_23_locate_starts_at_the_folder_that_held_it_without_looking() {
    let (mut rig, root, made) = rig_with_recent("list-locate-gone", 1);
    let deep = made[0].join("inner").join("part");
    rig.shell.locate_recent(deep.clone(), &rig.ctx.clone());
    rig.frame(Vec::new());
    match &rig.shell.dialog {
        Some(Dialog::Folder { create, folder, .. }) => {
            assert!(!create);
            assert_eq!(*folder, super::checkpoints::shown(&made[0].join("inner")));
        }
        other => panic!("expected the Open dialog, got {other:?}"),
    }
    std::fs::remove_dir_all(root).ok();
}

/// Opening a project puts it first with the time now, and an Undo still
/// offered is withdrawn (the list has changed since).
#[test]
fn req_ui_23_req_ui_15_opening_a_project_puts_it_first_with_the_time_now() {
    let (mut rig, root, made) = rig_with_recent("list-opened", 2);
    click(&mut rig, "Clear list");
    rig.frame(Vec::new());
    assert!(rig.shell.recent_ui.undo.is_some());
    let project = root.join("fresh");
    rig.shell.create(project.clone(), "Fresh");
    rig.frame(Vec::new());
    let first = rig.shell.settings.recent.first().unwrap().clone();
    assert_eq!(
        first.folder,
        std::fs::canonicalize(&project).unwrap_or(project)
    );
    let now = openchuck_app::recent::seconds(std::time::SystemTime::now());
    assert!(first.opened.is_some_and(|t| now.abs_diff(t) < 60));
    assert!(rig.shell.recent_ui.undo.is_none());
    assert!(!made.is_empty());
    std::fs::remove_dir_all(root).ok();
}

/// In a window too short for all ten rows, they scroll inside the card:
/// "Show fewer" and the four steps stay in view, and the arrow keys bring
/// the row with the keyboard into view.
#[test]
fn req_ui_23_req_ui_16_in_a_short_window_the_rows_scroll_inside_the_card() {
    // 1440 by 900, and 1366 by 768 as best effort (decision 0706).
    for (i, size) in [
        egui::vec2(1440.0, 900.0),
        crate::testing::BEST_EFFORT_WINDOW,
    ]
    .into_iter()
    .enumerate()
    {
        short_window_scrolls(&format!("list-short-{i}"), size);
    }
}

fn short_window_scrolls(name: &str, size: egui::Vec2) {
    let (mut rig, root, _) = rig_with_recent(name, 10);
    rig.size = size;
    rig.shell.recent_ui.show_all = true;
    for _ in 0..4 {
        rig.frame(Vec::new());
    }
    let view = rig
        .visible_text_rects()
        .into_iter()
        .find(|(t, _)| t == "Show fewer")
        .map(|(_, r)| r)
        .unwrap_or_else(|| panic!("Show fewer is in view: {:?}", rig.texts()));
    assert!(view.height() > 5.0);
    assert!(
        rig.visible_text_rects()
            .iter()
            .any(|(t, _)| t.starts_with("4  Simulate"))
    );
    assert!(
        text_at(&rig, "job-9").is_none(),
        "the last row is scrolled away"
    );
    tab_to_list(&mut rig);
    press(&mut rig, Key::End);
    rig.frame(Vec::new());
    let last = text_at(&rig, "job-9").expect("End brings the last row into view");
    assert!(last.height() > 10.0, "{last:?}");
    std::fs::remove_dir_all(root).ok();
}
