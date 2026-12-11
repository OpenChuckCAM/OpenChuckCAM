// SPDX-License-Identifier: AGPL-3.0-or-later
//! Per-user settings (UI-15; specification section 13; verification plan
//! row UI-15; decision record 0117).

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use openchuck_app::recent::RecentProject;
use openchuck_app::settings::{
    SettingsFile, ThemeChoice, UserSettings, WindowStart, WindowState, existing_folders, missing_in,
};

/// A fixed time, in seconds since 1970.
fn at(seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(seconds)
}
use openchuck_app::{Acknowledgements, Application, Threads};

#[test]
fn req_ui_15_req_prj_08_checkpoint_interval_is_personal_and_survives_restart() {
    let config = folder("checkpoint-interval");
    let file = SettingsFile::in_folder(&config);
    assert_eq!(file.load().settings.checkpoint_minutes, 3);
    let mut settings = UserSettings {
        checkpoint_minutes: 7,
        ..UserSettings::default()
    };
    file.save(&settings).unwrap();
    assert_eq!(file.load().settings.checkpoint_minutes, 7);
    settings.checkpoint_minutes = 0;
    assert_eq!(settings.clone().clamped().checkpoint_minutes, 1);
    settings.checkpoint_minutes = u16::MAX;
    assert_eq!(settings.clamped().checkpoint_minutes, 15);
    std::fs::write(file.file(), "[interface]\nscale = 1.0\n").unwrap();
    assert_eq!(file.load().settings.checkpoint_minutes, 3);
    std::fs::remove_dir_all(config).unwrap();
}

/// Issue #789 (decision record 0693, the owner's answer P3 A): the
/// kinds of toolpath move shown are the user's, kept on the computer across
/// projects and restarts; a file from before shows every kind, and so does
/// one that leaves a kind out.
#[test]
fn req_ui_15_req_sim_01_the_move_kinds_shown_are_personal_and_survive_restart() {
    use openchuck_app::pathview::ShownMoves;
    use openchuck_types::ir::MoveKind;
    let config = folder("path-moves");
    let file = SettingsFile::in_folder(&config);
    assert_eq!(file.load().settings.path_moves, ShownMoves::default());
    let mut settings = UserSettings::default();
    settings.path_moves.set(MoveKind::Rapid, false);
    settings.path_moves.set(MoveKind::LeadOut, false);
    file.save(&settings).unwrap();
    let loaded = file.load();
    assert!(loaded.problem.is_none());
    assert_eq!(loaded.settings.path_moves, settings.path_moves);
    assert_eq!(
        loaded.settings.path_moves.hidden(),
        [MoveKind::Rapid, MoveKind::LeadOut]
    );
    // Written before the field existed, or with one kind only: every other
    // kind is shown.
    std::fs::write(file.file(), "[interface]\nscale = 1.0\n").unwrap();
    assert_eq!(file.load().settings.path_moves, ShownMoves::default());
    std::fs::write(file.file(), "[interface.path_moves]\nrapid = false\n").unwrap();
    assert_eq!(file.load().settings.path_moves.hidden(), [MoveKind::Rapid]);
    std::fs::remove_dir_all(config).unwrap();
}

/// Issue #1158: the Facing cutter sweep is hidden until the user ticks it,
/// the choice is kept on the computer, and a file that leaves it out hides
/// it. It is not a kind of move: it never makes "Show all moves" appear.
#[test]
fn req_sim_01_the_cutter_sweep_is_hidden_by_default_and_the_choice_survives_restart() {
    let config = folder("sweep");
    let file = SettingsFile::in_folder(&config);
    let fresh = file.load().settings.path_moves;
    assert!(!fresh.sweep, "hidden by default");
    assert!(fresh.all_shown(), "the moves are all shown");
    assert_eq!(fresh.hidden_text(), None, "no chip at the default");
    let mut settings = UserSettings::default();
    settings.path_moves.sweep = true;
    file.save(&settings).unwrap();
    assert!(file.load().settings.path_moves.sweep);
    std::fs::write(file.file(), "[interface.path_moves]\nrapid = false\n").unwrap();
    assert!(!file.load().settings.path_moves.sweep);
    std::fs::remove_dir_all(config).unwrap();
}

#[test]
fn req_sim_01_the_hidden_chip_names_what_is_hidden() {
    use openchuck_app::pathview::{ENTRY_NAME, ShownMoves, move_name};
    use openchuck_types::ir::MoveKind;
    let mut moves = ShownMoves::ALL;
    assert!(moves.all_shown());
    assert_eq!(moves.hidden_text(), None);
    moves.set(MoveKind::Rapid, false);
    moves.set(MoveKind::LeadOut, false);
    assert!(!moves.all_shown());
    assert_eq!(
        moves.hidden_text().as_deref(),
        Some("Hidden: Rapid, Lead-out")
    );
    // The three kinds of entry and exit hidden together read as one.
    let mut entries = ShownMoves::ALL;
    for kind in ShownMoves::ENTRY {
        entries.set(kind, false);
    }
    assert_eq!(
        entries.hidden_text().as_deref(),
        Some("Hidden: Entry and exit")
    );
    assert_eq!(ENTRY_NAME, "Entry and exit");
    let names: Vec<&str> = ShownMoves::ORDER.iter().map(|k| move_name(*k)).collect();
    assert_eq!(
        names,
        [
            "Cut",
            "Link",
            "Rapid",
            "Plunge",
            "Lead-in and ramp",
            "Lead-out"
        ]
    );
}

fn folder(name: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("openchuck-settings-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    dir
}

#[test]
fn req_ui_15_req_sim_05_cut_part_opacity_is_personal_persistent_and_translucent_by_default() {
    let config = folder("cut-part-opacity");
    let file = SettingsFile::in_folder(&config);
    let defaults = toml::Value::try_from(&file.load().settings).unwrap();
    assert_eq!(
        defaults["simulate"]
            .get("cut_part_solid")
            .and_then(toml::Value::as_bool),
        Some(false)
    );
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(file.file(), "[interface.simulate]\ncut_part_solid = true\n").unwrap();
    let loaded = file.load();
    assert!(loaded.problem.is_none());
    file.save(&loaded.settings).unwrap();
    let saved: toml::Value =
        toml::from_str(&std::fs::read_to_string(file.file()).unwrap()).unwrap();
    assert_eq!(
        saved["interface"]["simulate"]["cut_part_solid"].as_bool(),
        Some(true)
    );
    // Files written before the setting existed retain today's look.
    std::fs::write(file.file(), "[interface.simulate]\nshow_cut_part = true\n").unwrap();
    let old = toml::Value::try_from(&file.load().settings).unwrap();
    assert_eq!(old["simulate"]["cut_part_solid"].as_bool(), Some(false));
    std::fs::remove_dir_all(config).unwrap();
}

#[test]
fn req_ui_15_settings_round_trip_in_the_configuration_folder() {
    let config = folder("round-trip");
    let file = SettingsFile::in_folder(&config);
    // No file yet: the defaults, and no message.
    let loaded = file.load();
    assert_eq!(loaded.settings, UserSettings::default());
    assert!(loaded.problem.is_none());
    assert_eq!(loaded.settings.scale, 1.0);

    let mut settings = UserSettings {
        scale: 0.9,
        ..UserSettings::default()
    };
    settings.project_panel.size = 300.0;
    settings.window = Some([1366.0, 768.0]);
    settings.inspector.collapsed = true;
    settings.dock.size = 240.0;
    settings.opened(&config, at(1_800_000_000));
    settings.set_section_open("setup", "workholding", false, &["machine", "workholding"]);
    file.save(&settings).unwrap();
    let loaded = file.load();
    assert!(loaded.problem.is_none());
    assert_eq!(loaded.settings, settings);
    assert!(loaded.settings.section_open("setup", "machine", false));
    assert!(!loaded.settings.section_open("setup", "workholding", true));
    assert!(loaded.settings.section_open("operation", "geometry", true));
    let mut reopened = loaded.settings.clone();
    reopened.set_section_open("setup", "workholding", true, &[]);
    assert!(reopened.section_open("setup", "workholding", false));

    // The export acknowledgements in the same file are kept, both ways.
    let project = folder("round-trip-project");
    std::fs::create_dir_all(&project).unwrap();
    let acks = Acknowledgements::in_folder(&config);
    acks.acknowledge(&project).unwrap();
    file.save(&settings).unwrap();
    assert!(acks.lookup(&project).acknowledged);
    assert_eq!(file.load().settings, settings);
    let _ = std::fs::remove_dir_all(config);
    let _ = std::fs::remove_dir_all(project);
}

#[test]
fn req_ui_15_a_damaged_file_gives_defaults_and_a_message() {
    let config = folder("damaged");
    std::fs::create_dir_all(&config).unwrap();
    let file = SettingsFile::in_folder(&config);
    std::fs::write(file.file(), "this is [not toml").unwrap();
    let loaded = file.load();
    assert_eq!(loaded.settings, UserSettings::default());
    let problem = loaded.problem.unwrap();
    assert!(problem.contains("could not be read"), "{problem}");
    // Saving keeps the damaged file aside.
    file.save(&UserSettings::default()).unwrap();
    assert!(config.join("settings.toml.bad").exists());
    assert!(file.load().problem.is_none());

    // A table of the wrong shape: defaults and a message.
    std::fs::write(file.file(), "[interface]\nscale = \"big\"\n").unwrap();
    let loaded = file.load();
    assert_eq!(loaded.settings, UserSettings::default());
    assert!(loaded.problem.is_some());

    // Values out of range are brought into range.
    std::fs::write(
        file.file(),
        "[interface]\nscale = 9.0\ntheme = \"light\"\n[interface.project_panel]\nsize = 5.0\n",
    )
    .unwrap();
    let loaded = file.load();
    assert!(loaded.problem.is_none());
    assert_eq!(loaded.settings.scale, 2.0);
    assert_eq!(loaded.settings.theme, ThemeChoice::Light);
    assert_eq!(loaded.settings.project_panel.size, 200.0);
    assert_eq!(loaded.settings.inspector.size, 340.0);
    // A window size that cannot be right is forgotten.
    std::fs::write(file.file(), "[interface]\nwindow = [10.0, 99999.0]\n").unwrap();
    assert_eq!(file.load().settings.window, None);
    let _ = std::fs::remove_dir_all(config);
}

#[test]
fn req_ui_15_nothing_is_written_to_the_project_folder() {
    let config = folder("nothing-config");
    let project = folder("nothing-project");
    let app = Application::create(&project, "Settings", Threads::Exactly(1)).unwrap();
    app.save().unwrap();
    let listing = |dir: &PathBuf| {
        let mut names: Vec<_> = walk(dir);
        names.sort();
        names
    };
    let before = listing(&project);
    let mut settings = UserSettings {
        scale: 1.5,
        ..UserSettings::default()
    };
    settings.opened(app.location(), at(1_800_000_000));
    SettingsFile::in_folder(&config).save(&settings).unwrap();
    assert_eq!(listing(&project), before);
    assert!(!app.is_modified());
    let _ = std::fs::remove_dir_all(config);
    let _ = std::fs::remove_dir_all(project);
}

fn walk(dir: &PathBuf) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(walk(&path));
        }
        out.push(path);
    }
    out
}

#[test]
fn req_nfr_18_recording_actions_is_on_by_default_and_the_choice_is_kept() {
    let config = folder("record-actions");
    let file = SettingsFile::in_folder(&config);
    assert!(UserSettings::default().record_actions);
    assert!(file.load().settings.record_actions);
    let off = UserSettings {
        record_actions: false,
        ..UserSettings::default()
    };
    file.save(&off).unwrap();
    assert!(!file.load().settings.record_actions);
    // A file written before the field existed reads as on.
    std::fs::write(file.file(), "[interface]\nscale = 1.0\n").unwrap();
    let loaded = file.load();
    assert!(loaded.problem.is_none());
    assert!(loaded.settings.record_actions);
    let _ = std::fs::remove_dir_all(config);
}

#[test]
fn req_sim_02_turn_part_with_a_is_on_by_default_and_the_choice_is_kept() {
    // Issue 203: on for new and existing projects alike (the choice is the
    // user's, never in a project), and an untick is remembered.
    let config = folder("turn-with-a");
    let file = SettingsFile::in_folder(&config);
    assert!(UserSettings::default().simulate.turn_part_with_a);
    assert!(file.load().settings.simulate.turn_part_with_a);
    // A settings file written before the choice existed reads as on.
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(file.file(), "[interface]\nscale = 1.0\n").unwrap();
    assert!(file.load().settings.simulate.turn_part_with_a);
    let mut settings = file.load().settings;
    settings.simulate.turn_part_with_a = false;
    file.save(&settings).unwrap();
    assert!(!file.load().settings.simulate.turn_part_with_a);
    let _ = std::fs::remove_dir_all(config);
}

#[test]
fn req_sim_03_req_ui_15_the_simulate_view_choices_are_kept_and_never_empty() {
    // Issue 204: "Cut part" only by default; issue 205: the path outside the
    // window is faint unless hidden; issue 214: new projects simulate.
    let config = folder("simulate-view");
    let file = SettingsFile::in_folder(&config);
    let d = UserSettings::default().simulate;
    assert!(d.show_cut_part && !d.show_model && !d.show_toolpath);
    assert!(!d.hide_outside_window && !d.skip_stock_simulation);
    let mut settings = UserSettings::default();
    settings.simulate.show_model = true;
    settings.simulate.show_cut_part = false;
    settings.simulate.show_toolpath = true;
    settings.simulate.hide_outside_window = true;
    settings.simulate.skip_stock_simulation = true;
    file.save(&settings).unwrap();
    assert_eq!(file.load().settings.simulate, settings.simulate);
    // A file with every view box off gives "Cut part": the view is never
    // empty.
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        file.file(),
        "[interface.simulate]\nshow_model = false\nshow_cut_part = false\nshow_toolpath = false\n",
    )
    .unwrap();
    let loaded = file.load();
    assert!(loaded.problem.is_none());
    assert!(loaded.settings.simulate.show_cut_part);
    let _ = std::fs::remove_dir_all(config);
}

/// Issue #382, owner's decision D1 (decision record 0322): the memory for
/// playback checkpoints is the user's, 1,536 MB by default, 256 to 8,192 MB
/// in steps of 256, kept on this computer and never in a project.
#[test]
fn req_ui_15_req_nfr_07_the_playback_checkpoint_memory_is_personal_and_bounded() {
    let config = folder("playback-memory");
    let file = SettingsFile::in_folder(&config);
    assert_eq!(UserSettings::default().simulate.playback_memory_mb, 1536);
    // A file written before the setting existed reads the default.
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(file.file(), "[interface.simulate]\nshow_cut_part = true\n").unwrap();
    assert_eq!(file.load().settings.simulate.playback_memory_mb, 1536);
    let mut settings = UserSettings::default();
    settings.simulate.playback_memory_mb = 4096;
    file.save(&settings).unwrap();
    assert_eq!(file.load().settings.simulate.playback_memory_mb, 4096);
    // A value out of range or between steps is brought to the nearest one
    // allowed.
    for (written, read) in [
        (0, 256),
        (100, 256),
        (1000, 1024),
        (1500, 1536),
        (99_999, 8192),
    ] {
        std::fs::write(
            file.file(),
            format!("[interface.simulate]\nplayback_memory_mb = {written}\n"),
        )
        .unwrap();
        let loaded = file.load();
        assert!(loaded.problem.is_none(), "{written}");
        assert_eq!(
            loaded.settings.simulate.playback_memory_mb, read,
            "{written}"
        );
    }
    let _ = std::fs::remove_dir_all(config);
}

/// "Memory for deviation data" (decision 0747) is personal, 1 GB by
/// default, and brought to its steps.
#[test]
fn req_ui_15_req_nfr_07_the_deviation_data_memory_is_personal_and_bounded() {
    let config = folder("deviation-memory");
    let file = SettingsFile::in_folder(&config);
    assert_eq!(UserSettings::default().simulate.deviation_memory_mb, 1024);
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(file.file(), "[interface.simulate]\nshow_cut_part = true\n").unwrap();
    assert_eq!(file.load().settings.simulate.deviation_memory_mb, 1024);
    let mut settings = UserSettings::default();
    settings.simulate.deviation_memory_mb = 2048;
    file.save(&settings).unwrap();
    assert_eq!(file.load().settings.simulate.deviation_memory_mb, 2048);
    for (written, read) in [(0, 128), (100, 128), (1000, 1024), (99_999, 8192)] {
        std::fs::write(
            file.file(),
            format!("[interface.simulate]\ndeviation_memory_mb = {written}\n"),
        )
        .unwrap();
        assert_eq!(
            file.load().settings.simulate.deviation_memory_mb,
            read,
            "{written}"
        );
    }
    let _ = std::fs::remove_dir_all(config);
}

/// "Generate playback information with toolpath generation" (decision
/// record 0333) is the user's, kept on this computer: unset, the computer's
/// default applies (the front end decides it from the computer's memory),
/// and a file written before the setting existed reads it unset.
#[test]
fn req_ui_15_req_sim_04_playback_with_generation_is_personal_and_defaults_to_the_computer() {
    let config = folder("playback-with-generation");
    let file = SettingsFile::in_folder(&config);
    assert_eq!(
        UserSettings::default().simulate.playback_with_generation,
        None
    );
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(file.file(), "[interface.simulate]\nshow_cut_part = true\n").unwrap();
    assert_eq!(file.load().settings.simulate.playback_with_generation, None);
    for choice in [Some(true), Some(false), None] {
        let mut settings = UserSettings::default();
        settings.simulate.playback_with_generation = choice;
        file.save(&settings).unwrap();
        let loaded = file.load();
        assert!(loaded.problem.is_none(), "{choice:?}");
        assert_eq!(loaded.settings.simulate.playback_with_generation, choice);
    }
    let _ = std::fs::remove_dir_all(config);
}

/// Issues 308 and 310: the file name templates are the user's, kept on this
/// computer across projects, never in a project, with defaults that give the
/// names written before templates existed.
#[test]
fn req_ui_15_req_gc_05_file_name_templates_are_personal_and_kept_across_projects() {
    let config = folder("file-names");
    let file = SettingsFile::in_folder(&config);
    let defaults = file.load().settings.file_names;
    assert_eq!(defaults.gcode, "{n}-{contents}");
    assert_eq!(defaults.setup_sheet, "{project}-setup-sheet");
    let settings = UserSettings {
        file_names: openchuck_app::FileNameTemplates {
            gcode: "{project}_{n}".into(),
            setup_sheet: "{project}_sheet".into(),
        },
        ..UserSettings::default()
    };
    file.save(&settings).unwrap();
    let text = std::fs::read_to_string(file.file()).unwrap();
    assert!(text.contains("[interface.file_names]"), "{text}");
    assert_eq!(file.load().settings.file_names, settings.file_names);
    // A file written before the field existed reads the defaults.
    std::fs::write(file.file(), "[interface]\nscale = 1.0\n").unwrap();
    assert_eq!(file.load().settings.file_names, defaults);
    // An emptied template reads its default.
    std::fs::write(
        file.file(),
        "[interface.file_names]\ngcode = \"\"\nsetup_sheet = \"{project}\"\n",
    )
    .unwrap();
    let read = file.load().settings.file_names;
    assert_eq!(
        (read.gcode.as_str(), read.setup_sheet.as_str()),
        ("{n}-{contents}", "{project}")
    );
    // The project does not hold them: a project saved after they change is
    // the same bytes.
    let dir = folder("file-names-project");
    let mut app = Application::create(&dir, "Templates", Threads::Exactly(1)).unwrap();
    app.save().unwrap();
    let before = std::fs::read(dir.join("project.toml")).unwrap();
    app.set_file_name_templates(settings.file_names.clone());
    app.save().unwrap();
    assert_eq!(std::fs::read(dir.join("project.toml")).unwrap(), before);
    assert!(!String::from_utf8(before).unwrap().contains("{project}"));
    std::fs::remove_dir_all(config).unwrap();
    std::fs::remove_dir_all(dir).unwrap();
}

/// Issue 381, amended by decision 0735: the recent
/// projects are bounded, newest first, each with when it was last opened; a
/// folder that is gone is kept and reported missing, never forgotten; the
/// list is saved with its times (UI-15, UI-23).
#[test]
fn req_ui_15_req_ui_23_recent_projects_keep_their_times_and_their_missing_folders() {
    let config = folder("recent-projects");
    let mut settings = UserSettings::default();
    let names: Vec<PathBuf> = (0..openchuck_app::settings::RECENT_KEPT + 3)
        .map(|i| config.join(format!("project-{i}")))
        .collect();
    for (i, name) in names.iter().enumerate() {
        std::fs::create_dir_all(name).unwrap();
        settings.opened(name, at(1_000 + i as u64));
    }
    assert_eq!(settings.recent.len(), openchuck_app::settings::RECENT_KEPT);
    let newest = std::fs::canonicalize(names.last().unwrap()).unwrap();
    assert_eq!(settings.recent[0].folder, newest);
    assert_eq!(
        settings.recent[0].opened,
        Some(1_000 + names.len() as u64 - 1)
    );
    // Opening an older one again moves it to the front, once, with the new time.
    let again = std::fs::canonicalize(&names[names.len() - 3]).unwrap();
    settings.opened(&names[names.len() - 3], at(5_000));
    assert_eq!(settings.recent[0].folder, again);
    assert_eq!(settings.recent[0].opened, Some(5_000));
    assert_eq!(
        settings.recent.iter().filter(|p| p.folder == again).count(),
        1
    );
    // A folder that is gone is reported missing and kept, in its place.
    let folders = settings.recent_folders();
    assert!(missing_in(&folders, &existing_folders(&folders)).is_empty());
    std::fs::remove_dir_all(&newest).unwrap();
    assert_eq!(
        missing_in(&folders, &existing_folders(&folders)),
        std::slice::from_ref(&newest)
    );
    assert_eq!(settings.recent_folders(), folders, "nothing is forgotten");
    // The list is saved with its times.
    let file = SettingsFile::in_folder(&config);
    file.save(&settings).unwrap();
    assert_eq!(file.load().settings.recent, settings.recent);
    std::fs::remove_dir_all(config).unwrap();
}

/// A missing-folder answer is about the list it was asked about: a project
/// added since was never looked at, so it is never reported missing by it
/// (UI-15; owner's review of pull request 479).
#[test]
fn req_ui_15_a_folder_answer_reports_only_what_it_was_asked_about() {
    let a = PathBuf::from("/projects/a");
    let gone = PathBuf::from("/projects/gone");
    assert_eq!(
        missing_in(&[a.clone(), gone.clone()], std::slice::from_ref(&a)),
        [gone]
    );
    assert!(missing_in(std::slice::from_ref(&a), std::slice::from_ref(&a)).is_empty());
}

/// Removing one entry, or clearing the list, can be undone; Locate…
/// replaces a missing entry by the project found (UI-23; decision
/// 0735 items 2 and 5).
#[test]
fn req_ui_23_removing_and_clearing_can_be_undone_and_locate_replaces_the_entry() {
    let entry = |name: &str, t: u64| RecentProject {
        folder: PathBuf::from(format!("/cam/{name}")),
        opened: Some(t),
    };
    let mut settings = UserSettings {
        recent: vec![entry("a", 3), entry("b", 2), entry("c", 1)],
        ..UserSettings::default()
    };
    let removed = settings.remove_recent(Path::new("/cam/b")).unwrap();
    assert_eq!(removed.0, 1);
    assert_eq!(
        settings.recent_folders(),
        [PathBuf::from("/cam/a"), "/cam/c".into()]
    );
    assert!(settings.remove_recent(Path::new("/cam/none")).is_none());
    settings.restore_recent(vec![removed]);
    assert_eq!(
        settings.recent,
        [entry("a", 3), entry("b", 2), entry("c", 1)]
    );
    // Clear, then Undo, gives the same list in the same order.
    let all = settings.clear_recent();
    assert!(settings.recent.is_empty());
    settings.restore_recent(all);
    assert_eq!(
        settings.recent,
        [entry("a", 3), entry("b", 2), entry("c", 1)]
    );
    // An entry listed again since it was removed is not doubled by Undo.
    let removed = settings.remove_recent(Path::new("/cam/c")).unwrap();
    settings.opened(Path::new("/cam/c"), at(9));
    settings.restore_recent(vec![removed]);
    assert_eq!(
        settings
            .recent
            .iter()
            .filter(|p| p.folder == Path::new("/cam/c"))
            .count(),
        1
    );
    // Locate…: the missing entry is replaced by the project found.
    settings.relocated(Path::new("/cam/a"), Path::new("/cam/moved/a"), at(10));
    assert_eq!(settings.recent[0], entry("moved/a", 10));
    assert!(
        !settings
            .recent
            .iter()
            .any(|p| p.folder == Path::new("/cam/a"))
    );
}

#[test]
fn req_nfr_07_req_ui_15_the_settings_text_read_gives_defaults_and_a_message_never_a_panic() {
    // OI-327: the pure read behind the `settings_toml` fuzz target.
    let file = SettingsFile::in_folder(std::path::Path::new("config"));
    let ok = file.load_text("[interface]\ncheckpoint_minutes = 7\n");
    assert_eq!(ok.settings.checkpoint_minutes, 7);
    assert!(ok.problem.is_none());
    let none = file.load_text("");
    assert_eq!(none.settings, UserSettings::default());
    assert!(none.problem.is_none());
    for bad in [
        "not = = toml",
        "interface = 5",
        "[interface]\ncheckpoint_minutes = \"soon\"",
    ] {
        let loaded = file.load_text(bad);
        assert_eq!(loaded.settings, UserSettings::default(), "{bad}");
        assert!(
            loaded.problem.unwrap().contains("could not be read"),
            "{bad}"
        );
    }
    // A value out of range is brought into range.
    assert_eq!(
        file.load_text("[interface]\ncheckpoint_minutes = 60000")
            .settings
            .checkpoint_minutes,
        15
    );
}

/// Issue #847 (the owner's Q6 and Q7 answers): the memory a toolpath job may
/// use is the user's, a share of this computer's memory, half by default,
/// 10 to 90 % in steps of 5, kept on this computer and never in a project.
#[test]
fn req_ui_15_req_nfr_07_the_memory_a_toolpath_job_may_use_is_personal_and_bounded() {
    let config = folder("job-memory");
    let file = SettingsFile::in_folder(&config);
    assert_eq!(UserSettings::default().job_memory_percent, 50);
    // A file written before the setting existed reads half.
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(file.file(), "[interface]\nscale = 1.0\n").unwrap();
    assert_eq!(file.load().settings.job_memory_percent, 50);
    let settings = UserSettings {
        job_memory_percent: 70,
        ..UserSettings::default()
    };
    file.save(&settings).unwrap();
    assert_eq!(file.load().settings.job_memory_percent, 70);
    for (written, read) in [(0, 10), (7, 10), (52, 50), (53, 55), (95, 90), (255, 90)] {
        std::fs::write(
            file.file(),
            format!("[interface]\njob_memory_percent = {written}\n"),
        )
        .unwrap();
        let loaded = file.load();
        assert!(loaded.problem.is_none(), "{written}");
        assert_eq!(loaded.settings.job_memory_percent, read, "{written}");
    }
    let _ = std::fs::remove_dir_all(config);
}

/// The first start, with nothing kept, opens the window maximised (UI-16:
/// maximised on a 1920 by 1080 display; the owner's answer Q7 A).
#[test]
fn req_ui_15_req_ui_16_the_first_start_opens_maximised() {
    let settings = UserSettings::default();
    assert_eq!(settings.window, None);
    assert!(!settings.maximised);
    assert_eq!(
        settings.window_start(),
        WindowStart::Maximised { restore: None }
    );
}

/// A window closed at a normal size opens again at that size, centred on the
/// screen; its position is not kept (UI-15; the owner's answer Q6 A).
#[test]
fn req_ui_15_req_ui_16_a_normal_window_opens_centred_at_its_size() {
    let mut settings = UserSettings::default();
    assert!(settings.window_seen([1400.0, 900.0], WindowState::Normal));
    assert!(!settings.maximised);
    assert_eq!(settings.window, Some([1400.0, 900.0]));
    assert_eq!(
        settings.window_start(),
        WindowStart::Centred([1400.0, 900.0])
    );
    // The same size again is not a change, so nothing is written.
    assert!(!settings.window_seen([1400.0, 900.0], WindowState::Normal));
}

/// A window closed maximised opens maximised, and its normal size is not
/// replaced by the maximised one: un-maximising goes back to it, centred
/// (UI-15, UI-16). Before this, the maximised size was saved as the normal
/// size and the next start opened a screen-sized window at the system's
/// default place, off-centre and past the screen's edge.
#[test]
fn req_ui_15_req_ui_16_a_window_closed_maximised_opens_maximised_and_keeps_its_normal_size() {
    let config = folder("settings-maximised");
    let file = SettingsFile::in_folder(&config);
    let mut settings = UserSettings::default();
    settings.window_seen([1200.0, 800.0], WindowState::Normal);
    assert!(settings.window_seen([1920.0, 1009.0], WindowState::Maximised));
    assert!(settings.maximised);
    assert_eq!(settings.window, Some([1200.0, 800.0]));
    assert!(!settings.window_seen([1920.0, 1009.0], WindowState::Maximised));
    file.save(&settings).unwrap();
    let loaded = file.load();
    assert!(loaded.problem.is_none());
    assert_eq!(loaded.settings, settings);
    assert_eq!(
        loaded.settings.window_start(),
        WindowStart::Maximised {
            restore: Some([1200.0, 800.0])
        }
    );
    // Un-maximised again, it is a normal window at its own size.
    assert!(settings.window_seen([1200.0, 800.0], WindowState::Normal));
    assert!(!settings.maximised);
    assert_eq!(
        settings.window_start(),
        WindowStart::Centred([1200.0, 800.0])
    );
    let _ = std::fs::remove_dir_all(&config);
}

/// A minimised or full-screen window changes nothing that is kept, and a
/// size out of range is not kept (UI-15; NFR-07).
#[test]
fn req_ui_15_req_nfr_07_a_minimised_window_or_a_size_out_of_range_is_not_kept() {
    let mut settings = UserSettings::default();
    settings.window_seen([1400.0, 900.0], WindowState::Normal);
    let before = settings.clone();
    assert!(!settings.window_seen([0.0, 0.0], WindowState::Minimised));
    assert!(!settings.window_seen([1920.0, 1080.0], WindowState::Fullscreen));
    assert!(!settings.window_seen([100.0, 50.0], WindowState::Normal));
    assert!(!settings.window_seen([f32::NAN, 900.0], WindowState::Normal));
    assert_eq!(settings, before);
}

/// A settings file written before the maximised state was kept reads as a
/// normal window, centred at its size (UI-15: additive field, no version).
#[test]
fn req_ui_15_an_older_file_without_the_maximised_state_opens_centred() {
    let file = SettingsFile::in_folder(std::path::Path::new("config"));
    let loaded = file.load_text("[interface]\nwindow = [1920.0, 1009.0]\n");
    assert!(loaded.problem.is_none());
    assert!(!loaded.settings.maximised);
    assert_eq!(
        loaded.settings.window_start(),
        WindowStart::Centred([1920.0, 1009.0])
    );
    let maximised = file.load_text("[interface]\nmaximised = true\n");
    assert_eq!(
        maximised.settings.window_start(),
        WindowStart::Maximised { restore: None }
    );
}

#[test]
fn req_ui_18_req_ui_15_the_display_unit_is_personal_and_survives_restart() {
    let file = SettingsFile::in_folder(&folder("units"));
    let mut settings = UserSettings::default();
    assert_eq!(settings.units, "mm");
    settings.units = "in".to_owned();
    file.save(&settings).unwrap();
    let loaded = file.load();
    assert!(loaded.problem.is_none());
    assert_eq!(loaded.settings.units, "in");
    // Anything but "mm" or "in" reads as millimetres.
    settings.units = "furlongs".to_owned();
    assert_eq!(settings.clamped().units, "mm");
    let upper = UserSettings {
        units: " IN ".to_owned(),
        ..UserSettings::default()
    };
    assert_eq!(upper.clamped().units, "in");
}
