// SPDX-License-Identifier: AGPL-3.0-or-later
//! The start card with the recent projects, and files or folders dropped
//! on the window (issue #706; UI-23, IMP-01, IMP-02, UI-14, UI-15;
//! decision record 0697, the owner's answers S1 to S3 A). Generated
//! folders and the public test cube only.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, SystemTime};

use eframe::egui;
use openchuck_app::recent::{RecentProject, folder_forms};

use super::checkpoint_tests::click;
use super::frame_tests::{Rig, temp};
use super::{Dialog, Shell};

/// A shell with no project open and `folders` recent project folders,
/// `job-0` the newest.
pub(super) fn rig_with_recent(name: &str, folders: usize) -> (Rig, PathBuf, Vec<PathBuf>) {
    let root = temp(name);
    let made: Vec<PathBuf> = (0..folders)
        .map(|i| {
            let dir = root.join(format!("job-{i}"));
            std::fs::create_dir_all(&dir).unwrap();
            dir.canonicalize().unwrap()
        })
        .collect();
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    rig.shell.settings.recent = recent_entries(&made);
    rig.frame(Vec::new());
    rig.frame(Vec::new());
    (rig, root, made)
}

/// The entries for `made`, `job-0` opened five minutes ago and each next
/// one five minutes before the last (all within the hour, so the labels
/// never depend on the time of day: "5 min ago" to "50 min ago").
pub(super) fn recent_entries(made: &[PathBuf]) -> Vec<RecentProject> {
    let now = SystemTime::now();
    made.iter()
        .enumerate()
        .map(|(i, folder)| {
            let ago = Duration::from_secs(5 * 60 + 300 * i as u64);
            RecentProject::new(folder.clone(), now - ago)
        })
        .collect()
}

/// The centre of the text `label`'s rectangle, if it is drawn.
pub(super) fn text_at(rig: &Rig, label: &str) -> Option<egui::Rect> {
    rig.visible_text_rects()
        .into_iter()
        .find(|(t, _)| t == label)
        .map(|(_, r)| r)
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// Drops `paths` on the window, in this order, and draws a frame after.
fn drop_files(rig: &mut Rig, paths: &[PathBuf]) {
    rig.raw_frame(|input| {
        input.dropped_files = paths
            .iter()
            .map(|p| Arc::new(Dropped(p.clone())) as egui::DroppedFileHandle)
            .collect();
    });
    rig.frame(Vec::new());
}

/// Drags `paths` over the window (one frame).
fn hover(rig: &mut Rig, paths: &[PathBuf]) {
    rig.raw_frame(|input| {
        input.hovered_files = paths
            .iter()
            .map(|p| egui::HoveredFile {
                path: Some(p.clone()),
                ..Default::default()
            })
            .collect();
    });
}

/// The public test cube, copied into `dir` under `name`.
fn cube_file(dir: &Path, name: &str) -> PathBuf {
    std::fs::create_dir_all(dir).unwrap();
    let cube = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/cube_ascii.stl");
    let file = dir.join(name);
    std::fs::copy(cube, &file).unwrap();
    file
}

/// The messages shown, as their text.
fn messages(rig: &Rig) -> Vec<String> {
    rig.shell
        .overview
        .messages
        .iter()
        .map(|m| m.text.clone())
        .collect()
}

#[test]
fn req_ui_23_req_ui_15_the_start_card_lists_the_recent_projects_newest_first() {
    let (rig, root, made) = rig_with_recent("start-recent", 3);
    assert!(rig.shows("Start a project"), "{:?}", rig.texts());
    assert!(rig.shows("New project…") && rig.shows("Open project…"));
    assert!(rig.shows("Drop an STL or STEP file here to start a project with it"));
    assert!(rig.shows("RECENT PROJECTS"));
    let rows: Vec<f32> = (0..3)
        .map(|i| text_at(&rig, &format!("job-{i}")).unwrap().center().y)
        .collect();
    assert!(
        rows.windows(2).all(|w| w[0] < w[1]),
        "newest first: {rows:?}"
    );
    // Under each name, the folder that holds it (shortened only if it does
    // not fit), and at the right when it was last opened.
    let forms = folder_forms(&made[1], std::env::home_dir().as_deref());
    assert!(
        forms.iter().any(|f| rig.shows(f)),
        "{forms:?} {:?}",
        rig.texts()
    );
    let name = text_at(&rig, "job-1").unwrap();
    let folder = rig
        .visible_text_rects()
        .into_iter()
        .find(|(t, r)| forms.contains(t) && r.center().y > name.center().y)
        .unwrap()
        .1;
    assert!(
        folder.center().y > name.center().y + 8.0 && (folder.left() - name.left()).abs() < 1.0,
        "the folder is under the name: {name:?} {folder:?}"
    );
    let when = text_at(&rig, "10 min ago").unwrap();
    assert!(when.left() > name.right() && (when.center().y - name.bottom()).abs() < 20.0);
    assert!(rig.shows("5 min ago") && rig.shows("15 min ago"));
    assert!(rig.shows("Clear list"));
    assert!(!rig.shows("Show all"), "three rows need no Show all");
    // The four steps stay below.
    assert!(rig.shows("Simulate"));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_with_nothing_recent_the_list_is_left_out() {
    let (rig, root, _) = rig_with_recent("start-none", 0);
    assert!(rig.shows("Start a project"));
    assert!(!rig.shows("RECENT PROJECTS"), "no empty heading");
    assert!(!rig.shows("Clear list"));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_req_prj_08_a_recent_row_opens_through_the_open_dialog() {
    let (mut rig, root, made) = rig_with_recent("start-choose", 2);
    click(&mut rig, "job-1");
    rig.frame(Vec::new());
    match &rig.shell.dialog {
        Some(Dialog::Folder { create, folder, .. }) => {
            assert!(!create);
            assert_eq!(*folder, super::checkpoints::shown(&made[1]));
        }
        other => panic!("expected the Open dialog, got {other:?}"),
    }
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_nfr_18_a_recent_row_on_the_card_is_logged_without_its_name() {
    let (mut rig, root, _) = rig_with_recent("start-log", 1);
    rig.shell.logged_clicks.clear();
    click(&mut rig, "job-0");
    rig.frame(Vec::new());
    assert!(
        rig.shell
            .logged_clicks
            .contains(&"click: 'Open recent project'".to_owned()),
        "{:?}",
        rig.shell.logged_clicks
    );
    assert!(
        !rig.shell.logged_clicks.iter().any(|l| l.contains("job-0")),
        "{:?}",
        rig.shell.logged_clicks
    );
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_a_project_open_with_no_model_shows_start_with_a_model() {
    let root = temp("start-no-model");
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    rig.shell.create(root.join("empty"), "Empty");
    rig.frame(Vec::new());
    rig.frame(Vec::new());
    assert!(rig.shows("Start with a model"), "{:?}", rig.texts());
    assert!(rig.shows("Import model…"));
    assert!(rig.shows("Drop an STL or STEP file here to import it."));
    // The recent list stays, with the project just made in it.
    assert!(rig.shows("RECENT PROJECTS"));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_req_imp_01_a_model_dropped_with_no_project_starts_one_named_after_it() {
    let root = temp("start-drop-model");
    let file = cube_file(&root, "demo-shaft.stl");
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    drop_files(&mut rig, std::slice::from_ref(&file));
    match &rig.shell.dialog {
        Some(Dialog::Folder { create, name, .. }) => {
            assert!(*create);
            assert_eq!(name, "demo-shaft");
        }
        other => panic!("expected New project, got {other:?}"),
    }
    // OK creates the project, then the import window opens on the file.
    if let Some(Dialog::Folder { folder, .. }) = &mut rig.shell.dialog {
        *folder = root.join("projects").display().to_string();
    }
    std::fs::create_dir_all(root.join("projects")).unwrap();
    rig.shell.accept_form_dialog();
    rig.frame(Vec::new());
    assert!(rig.shell.app.is_some(), "{:?}", rig.shell.dialog);
    let import = rig.shell.import.as_ref().expect("the import window opens");
    assert_eq!(import.path, file);
    // Nothing is added until Add to project.
    assert!(
        rig.shell
            .app
            .as_ref()
            .unwrap()
            .project()
            .models()
            .is_empty()
    );
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_cancelling_the_new_project_abandons_the_dropped_model() {
    let root = temp("start-drop-cancel");
    let file = cube_file(&root, "demo-shaft.stl");
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    drop_files(&mut rig, &[file]);
    click(&mut rig, "Cancel");
    rig.frame(Vec::new());
    assert!(rig.shell.dialog.is_none());
    assert!(rig.shell.app.is_none(), "nothing is created");
    assert!(rig.shell.start_import.is_none());
    // A later New project starts as usual.
    rig.shell.request(super::Next::New, &rig.ctx.clone());
    match &rig.shell.dialog {
        Some(Dialog::Folder { name, .. }) => assert_eq!(name, "Untitled"),
        other => panic!("{other:?}"),
    }
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_req_imp_01_a_model_dropped_on_an_open_project_opens_the_import_window() {
    let mut rig = Rig::cube("start-drop-import", None);
    let file = cube_file(&rig.dirs[0].join("drops"), "part.stl");
    drop_files(&mut rig, std::slice::from_ref(&file));
    assert_eq!(rig.shell.import.as_ref().unwrap().path, file);
    // Another model replaces it in the window that is open.
    let other = cube_file(&rig.dirs[0].join("drops"), "other.STL");
    drop_files(&mut rig, std::slice::from_ref(&other));
    assert_eq!(rig.shell.import.as_ref().unwrap().path, other);
}

#[test]
fn req_ui_23_a_dropped_project_folder_or_its_project_file_opens_through_open() {
    let root = temp("start-drop-project");
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    rig.shell
        .create(root.join("baluster-like"), "Baluster like");
    let folder = rig.shell.app.as_ref().unwrap().location().to_path_buf();
    // With a project open, too, and through the usual Open dialog.
    drop_files(&mut rig, std::slice::from_ref(&folder));
    match &rig.shell.dialog {
        Some(Dialog::Folder {
            create, folder: f, ..
        }) => {
            assert!(!create);
            assert_eq!(*f, super::checkpoints::shown(&folder));
        }
        other => panic!("{other:?}"),
    }
    rig.shell.dialog = None;
    drop_files(&mut rig, &[folder.join("project.toml")]);
    assert!(matches!(
        &rig.shell.dialog,
        Some(Dialog::Folder { create: false, folder: f, .. }) if *f == super::checkpoints::shown(&folder)
    ));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_req_nfr_07_several_dropped_items_use_the_first_usable_and_name_the_rest() {
    let mut rig = Rig::cube("start-drop-several", None);
    let drops = rig.dirs[0].join("drops");
    let notes = drops.join("notes.txt");
    std::fs::create_dir_all(&drops).unwrap();
    std::fs::write(&notes, "a note").unwrap();
    let a = cube_file(&drops, "a.stl");
    let b = cube_file(&drops, "b.stl");
    drop_files(&mut rig, &[notes, a.clone(), b]);
    rig.settle();
    assert_eq!(rig.shell.import.as_ref().unwrap().path, a);
    assert!(
        messages(&rig).contains(
            &"Not imported: notes.txt, b.stl. Drop or import one file at a time.".to_owned()
        ),
        "{:?}",
        messages(&rig)
    );
}

#[test]
fn req_ui_23_req_nfr_07_a_file_that_cannot_be_used_says_so_and_does_nothing() {
    let root = temp("start-drop-neither");
    std::fs::create_dir_all(&root).unwrap();
    let notes = root.join("notes.txt");
    std::fs::write(&notes, "a note").unwrap();
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    drop_files(&mut rig, &[notes]);
    rig.frame(Vec::new());
    assert!(rig.shell.dialog.is_none() && rig.shell.app.is_none());
    assert!(
        messages(&rig).contains(
            &"Dropped file: 'notes.txt' is neither a model nor a project. OpenChuckCAM imports \
              STL and STEP files and opens project folders."
                .to_owned()
        ),
        "{:?}",
        messages(&rig)
    );
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_while_files_are_dragged_over_the_window_it_says_what_the_drop_will_do() {
    let root = temp("start-hover");
    let file = cube_file(&root, "demo-shaft.step");
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    hover(&mut rig, std::slice::from_ref(&file));
    assert!(rig.shows("Drop to start a new project with demo-shaft.step"));
    let other = cube_file(&root, "b.stl");
    hover(&mut rig, &[file.clone(), other]);
    assert!(rig.shows(
        "Drop to start a new project with demo-shaft.step (1 of 2; the rest are not imported)"
    ));
    let notes = root.join("notes.txt");
    std::fs::write(&notes, "").unwrap();
    hover(&mut rig, &[notes]);
    assert!(rig.shows("OpenChuckCAM imports STL and STEP files and opens project folders"));
    // Nothing is said once the drag leaves.
    rig.frame(Vec::new());
    assert!(!rig.shows("OpenChuckCAM imports STL"));
    // With a project open, a model is imported.
    rig.shell.create(root.join("p"), "P");
    hover(&mut rig, &[file]);
    assert!(rig.shows("Drop to import demo-shaft.step"));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_a_drops_message_outlives_only_the_project_the_drop_made() {
    let root = temp("start-drop-note");
    let a = cube_file(&root, "a.stl");
    let b = cube_file(&root, "b.stl");
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    drop_files(&mut rig, &[a, b]);
    let note = "Not imported: b.stl. Drop or import one file at a time.".to_owned();
    assert!(messages(&rig).contains(&note), "{:?}", messages(&rig));
    // The project the drop starts keeps the note.
    if let Some(Dialog::Folder { folder, .. }) = &mut rig.shell.dialog {
        *folder = root.display().to_string();
    }
    rig.shell.accept_form_dialog();
    rig.settle();
    assert!(messages(&rig).contains(&note), "{:?}", messages(&rig));
    // Any later project open drops it.
    rig.shell.create(root.join("other"), "Other");
    rig.settle();
    assert!(!messages(&rig).contains(&note), "{:?}", messages(&rig));
    std::fs::remove_dir_all(root).ok();
}

/// Issue #958: a cancelled New project gives up the open the drop's note
/// was allowed to outlive, so the next, unrelated project does not show it.
#[test]
fn req_ui_23_cancelled_new_project_drops_the_not_imported_line() {
    let root = temp("start-drop-note-cancel");
    let a = cube_file(&root, "a.stl");
    let b = cube_file(&root, "b.stl");
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    drop_files(&mut rig, &[a, b]);
    let note = "Not imported: b.stl. Drop or import one file at a time.".to_owned();
    assert!(messages(&rig).contains(&note), "{:?}", messages(&rig));
    click(&mut rig, "Cancel");
    rig.frame(Vec::new());
    assert!(rig.shell.dialog.is_none() && rig.shell.app.is_none());
    rig.shell.create(root.join("other"), "Other");
    rig.settle();
    assert!(rig.shell.app.is_some());
    assert!(!messages(&rig).contains(&note), "{:?}", messages(&rig));
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_a_drag_the_system_does_not_name_says_what_is_taken() {
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    rig.raw_frame(|input| input.hovered_files = vec![egui::HoveredFile::default()]);
    assert!(rig.shows("OpenChuckCAM imports STL and STEP files and opens project folders"));
}

#[test]
fn req_ui_23_the_cards_buttons_start_open_and_import() {
    let root = temp("start-buttons");
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    click(&mut rig, "New project…");
    assert!(matches!(
        rig.shell.dialog,
        Some(Dialog::Folder { create: true, .. })
    ));
    rig.shell.dialog = None;
    click(&mut rig, "Open project…");
    assert!(matches!(
        rig.shell.dialog,
        Some(Dialog::Folder { create: false, .. })
    ));
    rig.shell.dialog = None;
    rig.shell.create(root.join("p"), "P");
    rig.frame(Vec::new());
    click(&mut rig, "Import model…");
    assert!(rig.shell.import.is_some());
    std::fs::remove_dir_all(root).ok();
}

#[test]
fn req_ui_23_cancel_abandons_the_dropped_model_in_the_same_frame() {
    // The dropped model lives only while its New project dialog is open
    // (decision 0697 item 2): Cancel abandons it at once, not one frame
    // later, so nothing that runs between the two can find it waiting
    // (CodeRabbit on #942).
    let root = temp("start-drop-cancel-now");
    let file = cube_file(&root, "demo-shaft.stl");
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    drop_files(&mut rig, &[file]);
    assert!(rig.shell.start_import.is_some());
    // `click` ends with the frame in which the release presses Cancel.
    click(&mut rig, "Cancel");
    assert!(rig.shell.dialog.is_none());
    assert!(rig.shell.start_import.is_none() && rig.shell.new_name.is_none());
    std::fs::remove_dir_all(root).ok();
}
