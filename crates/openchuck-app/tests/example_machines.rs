// SPDX-License-Identifier: AGPL-3.0-or-later
//! The public example projects follow the built-in Makera Z1 (SET-01,
//! decision 0649 item 11): each one's machine copy is the built-in profile
//! value for value, the minimum clearance radius and its provenance
//! included, so a setup in them gets the same checks as a new Z1 project
//! (issue #809, decision 0674). The blisk example's generator writes the
//! committed copy byte for byte, so running it again cannot put an old value
//! back, such as the A limit of 3600 deg/min (issue #797, decision 0647).
#![allow(clippy::unwrap_used, clippy::panic)]

use std::path::{Path, PathBuf};

use openchuck_project::machines::{MAKERA_Z1, builtin};

fn repo(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path)
}

/// Every example project of `testdata/examples` holds a copy of the
/// built-in Z1 equal to it, at a project schema that holds the minimum
/// clearance radius (SET-01; issue #809: the baluster example was schema 25,
/// whose copy could not hold it).
#[test]
fn req_set_01_req_set_06_the_example_projects_hold_the_builtin_z1() {
    let z1 = builtin(MAKERA_Z1).unwrap().unwrap();
    assert_eq!(z1.min_clearance_radius.map(|r| r.0), Some(45.0));
    for folder in [
        "testdata/examples/baluster/baluster-project",
        "testdata/examples/blisk-start/blisk-project",
        "testdata/examples/crankshaft-simultaneous/crankshaft-project",
    ] {
        let project = openchuck_project::file::load(&repo(folder)).unwrap();
        let copy = project.machine().unwrap();
        assert_eq!(
            copy, &z1,
            "{folder}: the machine copy differs from the built-in Z1"
        );
        // Schema 26 added the minimum clearance radius (decision 0495).
        let text = std::fs::read_to_string(repo(folder).join("project.toml")).unwrap();
        let schema: i64 = text
            .strip_prefix("schema = ")
            .and_then(|t| t.lines().next())
            .and_then(|n| n.parse().ok())
            .unwrap();
        assert!(
            (26..=openchuck_project::file::SCHEMA).contains(&schema),
            "{folder}: schema {schema} cannot hold the minimum clearance radius"
        );
    }
}

/// `generate.py` of the blisk example embeds the machine text it writes;
/// it must be the committed `machine.toml`, byte for byte (issue #797).
#[test]
fn req_set_01_the_blisk_generator_writes_the_committed_machine_copy() {
    let script =
        std::fs::read_to_string(repo("testdata/examples/blisk-start/generate.py")).unwrap();
    let start = script.find("MACHINE = \"\"\"").unwrap() + "MACHINE = \"\"\"".len();
    let len = script[start..].find("\"\"\"").unwrap();
    let embedded = &script[start..start + len];
    let committed = std::fs::read_to_string(repo(
        "testdata/examples/blisk-start/blisk-project/machine.toml",
    ))
    .unwrap();
    assert_eq!(embedded, committed);
    assert!(!embedded.contains("rotary = 3600"), "the old A limit");
}

/// No sample or example project starts its stock behind X 0, the Makera
/// Z1's headstock face: each was laid out past the chuck (decision 0649
/// item 12), so none gets the warning of decision 0672 (SET-05, SET-06).
#[test]
fn req_set_05_req_set_06_no_sample_starts_its_stock_behind_the_headstock() {
    let mut folders = vec![
        repo("testdata/examples/baluster/baluster-project"),
        repo("testdata/examples/blisk-start/blisk-project"),
        repo("testdata/examples/crankshaft-simultaneous/crankshaft-project"),
    ];
    for entry in std::fs::read_dir(repo("testdata/projects")).unwrap() {
        let path = entry.unwrap().path();
        if path.join("project.toml").is_file() {
            folders.push(path);
        }
    }
    folders.sort();
    assert!(folders.len() >= 14, "{folders:?}");
    let rules = openchuck_app::setup::ClearanceRules::default();
    for folder in &folders {
        let project = openchuck_project::file::load(folder).unwrap();
        let profile = project.machine().unwrap();
        assert!(
            openchuck_app::setup::reference_is_headstock_face(project.machine_id(), profile),
            "{folder:?}: not a current copy of the built-in Z1"
        );
        for setup in project.setups() {
            let found = openchuck_app::setup::check_setup(
                project.machine_id(),
                &openchuck_types::setup::SetupCheck {
                    profile,
                    frame: &setup.frame,
                    stock: setup.stock.as_ref(),
                    clearance: setup.clearance.as_ref(),
                    rules: &rules,
                    part: None,
                },
            );
            assert!(
                !found.iter().any(|w| matches!(
                    w.kind,
                    openchuck_app::setup::SetupWarningKind::StartsBehindReference { .. }
                )),
                "{folder:?} {}: {found:?}",
                setup.name
            );
        }
    }
}

/// Every project folder under `testdata/examples` and `testdata/projects`
/// (a folder holding a `project.toml`), sorted.
fn project_folders() -> Vec<PathBuf> {
    fn visit(dir: &Path, out: &mut Vec<PathBuf>) {
        if dir.join("project.toml").is_file() {
            out.push(dir.to_path_buf());
            return;
        }
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(&path, out);
            }
        }
    }
    let mut out = Vec::new();
    visit(&repo("testdata/examples"), &mut out);
    visit(&repo("testdata/projects"), &mut out);
    out.sort();
    out
}

/// A project listed in `testdata/migration-exceptions.toml` is one that
/// stays behind on purpose (a test of the migration itself, issue #842).
fn excepted(folder: &Path) -> bool {
    let text = std::fs::read_to_string(repo("testdata/migration-exceptions.toml")).unwrap();
    let table: toml::Table = text.parse().unwrap();
    table
        .get("project")
        .and_then(toml::Value::as_array)
        .is_some_and(|list| {
            list.iter().any(|e| {
                e.get("path")
                    .and_then(toml::Value::as_str)
                    .is_some_and(|p| repo(p) == folder)
            })
        })
}

/// Every example and reference project is saved at the current project
/// schema (PRJ-04, issue #842): opening and saving it with this build
/// changes nothing, so no migration step is left to run on load. The
/// release step is `cargo xtask examples-resave`.
#[test]
fn req_prj_04_every_example_and_reference_project_is_saved_at_the_current_schema() {
    let folders = project_folders();
    assert!(folders.len() >= 15, "{folders:?}");
    for folder in folders.iter().filter(|f| !excepted(f)) {
        let text = std::fs::read_to_string(folder.join("project.toml")).unwrap();
        let schema: i64 = text
            .strip_prefix("schema = ")
            .and_then(|t| t.lines().next())
            .and_then(|n| n.parse().ok())
            .unwrap();
        assert_eq!(
            schema,
            openchuck_project::file::SCHEMA,
            "{folder:?}: run `cargo xtask examples-resave`"
        );
    }
}

/// Every example and reference project holds the built-in machine it names
/// and the library's current copy of each ready-made tool it uses (SET-01,
/// TL-07, issue #842), so none shows "differs from the library" for a field
/// the library now has, such as the stick-out (OI-2188).
#[test]
fn req_set_01_req_tl_07_the_example_projects_hold_the_current_machine_and_tools() {
    use openchuck_project::tools::{SnapshotStatus, ToolLibrary, compare_snapshot};
    let dir = std::env::temp_dir().join(format!("openchuck-example-tools-{}", std::process::id()));
    // A directory left by an earlier run would keep its old tools, so start empty.
    clear_dir(&dir).unwrap_or_else(|e| panic!("cannot clear {}: {e}", dir.display()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut library = ToolLibrary::open(&dir).unwrap();
    library.install_defaults().unwrap();
    for folder in project_folders().iter().filter(|f| !excepted(f)) {
        let project = openchuck_project::file::load(folder).unwrap();
        assert_eq!(
            project.machine().unwrap(),
            &builtin(MAKERA_Z1).unwrap().unwrap(),
            "{folder:?}: the machine copy differs from the built-in Z1"
        );
        for tool in project.tools() {
            let status = compare_snapshot(tool, &library);
            assert!(
                matches!(status, SnapshotStatus::Same | SnapshotStatus::NotInLibrary),
                "{folder:?}: tool {} differs from the library: {status:?}",
                tool.name
            );
        }
    }
    clear_dir(&dir).unwrap_or_else(|e| panic!("cannot clear {}: {e}", dir.display()));
}

/// Removes `dir` and all it holds. A directory that is not there is cleared already; any other
/// failure is an error, because a part-cleared library would let the tool comparison pass
/// without comparing (`NotInLibrary`).
fn clear_dir(dir: &std::path::Path) -> std::io::Result<()> {
    match std::fs::remove_dir_all(dir) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// An incomplete clear of the temporary tool library is an error, not a pass (issue #1258).
#[test]
fn req_tl_07_clearing_the_temporary_tool_library_fails_when_it_cannot_complete() {
    let base = std::env::temp_dir().join(format!("openchuck-clear-dir-{}", std::process::id()));
    std::fs::create_dir_all(&base).unwrap();
    // Nothing there: cleared already.
    assert!(clear_dir(&base.join("absent")).is_ok());
    // A directory with files is removed.
    let full = base.join("full");
    std::fs::create_dir_all(&full).unwrap();
    std::fs::write(full.join("tool.json"), "{}").unwrap();
    assert!(clear_dir(&full).is_ok());
    assert!(!full.exists());
    // A path that is a file cannot be cleared as a directory: an error, not ignored.
    let file = base.join("file");
    std::fs::write(&file, "x").unwrap();
    assert!(clear_dir(&file).is_err());
    std::fs::remove_dir_all(&base).unwrap();
}
