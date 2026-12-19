// SPDX-License-Identifier: AGPL-3.0-or-later
//! End-to-end CLI scenarios (verification plan section 5, openchuck-cli row).

// Test code may unwrap, index and panic (NFR-07 applies to library code).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use assert_cmd::Command;

struct Outcome {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run(args: &[&std::ffi::OsStr]) -> Outcome {
    let output = Command::cargo_bin("openchuck-cli")
        .unwrap()
        .args(args)
        .output()
        .unwrap();
    Outcome {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn empty_project(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("openchuck-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let out = run(&["new".as_ref(), dir.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    dir
}

#[test]
fn req_nfr_01_cli_regenerates_an_empty_project_headless() {
    let project = empty_project("regenerate");
    let out = run(&["regenerate".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("0 toolpath groups, 0 G-code files"),
        "{}",
        out.stdout
    );
}

#[test]
fn req_op_12_req_prj_04_cli_turns_the_thorough_gouge_check_on_for_one_run_only() {
    // The Thorough gouge check (decision record 0729; the project
    // owner's answer of 29 Nov 2026): `--thorough-gouge-check` turns it on
    // for the run's simultaneous finishing operations and says so; the
    // project's files are not changed.
    let project = empty_project("thorough");
    let before = std::fs::read_to_string(project.join("project.toml")).unwrap();
    for command in ["regenerate", "simulate"] {
        let out = run(&[
            command.as_ref(),
            project.as_os_str(),
            "--thorough-gouge-check".as_ref(),
        ]);
        assert_eq!(out.code, Some(0), "{command}: {}", out.stderr);
        assert!(
            out.stderr.contains(
                "thorough gouge check on for 0 simultaneous finishing operations (this run \
                 only, not saved)"
            ),
            "{command}: {}",
            out.stderr
        );
    }
    let after = std::fs::read_to_string(project.join("project.toml")).unwrap();
    assert_eq!(after, before);
}

#[test]
fn req_op_12_cli_help_claims_the_whole_move_only_for_the_cutting_part() {
    // The help of `--thorough-gouge-check` says what the guide says (the
    // review of 1 Dec 2026, M6; the project owner's answer A, relayed): the
    // whole cutting part along every move; a wider shank at the tested
    // points.
    for command in ["regenerate", "simulate"] {
        let out = run(&[command.as_ref(), "--help".as_ref()]);
        assert_eq!(out.code, Some(0), "{command}: {}", out.stderr);
        let help = out.stdout.split_whitespace().collect::<Vec<_>>().join(" ");
        assert!(
            help.contains(
                "for the whole cutting part; a wider shank is checked at the tested points"
            ),
            "{command}: {help}"
        );
        assert!(!help.contains("whole tool"), "{command}: {help}");
    }
}

/// `--thorough-gouge-check` stays a run-only override when the same run
/// saves the project for another reason: renumbering the tools with
/// `--tool-numbers auto` saves the new numbers, not the check (decision
/// record 0729; GC-14).
#[test]
fn req_op_12_req_gc_14_cli_a_renumbering_save_does_not_keep_the_thorough_gouge_check() {
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/examples/baluster/baluster-project");
    let dir = std::env::temp_dir().join(format!("openchuck-thorough-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for entry in walk(&from) {
        let target = dir.join(entry.strip_prefix(&from).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&entry, target).unwrap();
    }
    // Only the finishing operation is kept (the run is shorter), and it
    // becomes simultaneous finishing at its defaults (the check off), so the
    // override has an operation to turn on.
    std::fs::remove_file(dir.join("operations/1a280b59-8da1-4ee1-97e9-1e2b40c356f5.toml")).unwrap();
    let finish = dir.join("operations/34e3aa5e-36cc-4614-be6d-ec39cf22f5f8.toml");
    std::fs::write(
        &finish,
        "schema = 29\n\
         id = \"34e3aa5e-36cc-4614-be6d-ec39cf22f5f8\"\n\
         order = \"W\"\n\
         name = \"Finish\"\n\
         setup = \"57ad6798-2544-4dfb-90a0-caf67ec69484\"\n\
         strategy = \"simultaneous_finishing\"\n\
         tool = \"c0de0001-0000-4000-8000-000000000204\"\n\
         selections = []\n",
    )
    .unwrap();
    let p = dir.to_str().unwrap();
    // T204, the only tool in use, renumbers to T1, which saves the project.
    let out = run(&args(&[
        "regenerate",
        p,
        "--post",
        "linuxcnc",
        "--tool-numbers",
        "auto",
        "--thorough-gouge-check",
    ]));
    assert!(
        out.stderr.contains("Tool numbers changed and saved"),
        "{}",
        out.stderr
    );
    assert!(
        out.stderr
            .contains("thorough gouge check on for 1 simultaneous finishing operation"),
        "{}",
        out.stderr
    );
    let saved = std::fs::read_to_string(&finish).unwrap();
    assert!(
        !saved.contains("thorough_check = true"),
        "the run-only check was saved:\n{saved}"
    );
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn req_nfr_12_cli_prints_the_verify_notice_on_regenerate() {
    let project = empty_project("notice");
    let out = run(&["regenerate".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("must be verified by the user"),
        "{}",
        out.stdout
    );
}

#[test]
fn req_nfr_01_cli_validates_and_reports_an_empty_project() {
    let project = empty_project("report");
    let out = run(&["validate".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&[
        "--threads".as_ref(),
        "1".as_ref(),
        "report".as_ref(),
        project.as_os_str(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.stdout.contains("operations: 0"), "{}", out.stdout);
}

#[test]
fn req_nfr_07_cli_reports_a_missing_project_clearly() {
    let out = run(&["validate".as_ref(), "definitely/not/here".as_ref()]);
    assert_eq!(out.code, Some(1));
    assert!(
        out.stderr
            .contains("project folder 'definitely/not/here' does not exist"),
        "{}",
        out.stderr
    );
}

#[test]
fn req_nfr_07_cli_rejects_a_file_as_a_project() {
    let file = std::env::temp_dir().join(format!("openchuck-file-{}.txt", std::process::id()));
    std::fs::write(&file, "not a project").unwrap();
    let out = run(&["report".as_ref(), file.as_os_str()]);
    assert_eq!(out.code, Some(1));
    assert!(
        out.stderr.contains("is not a project folder"),
        "{}",
        out.stderr
    );
}

#[test]
fn req_nfr_07_cli_rejects_unknown_arguments_without_panicking() {
    let out = run(&["regenerate".as_ref(), "--no-such-flag".as_ref()]);
    assert_eq!(out.code, Some(2));
    assert!(out.stderr.contains("unexpected argument"), "{}", out.stderr);
    assert!(!out.stderr.contains("panicked"), "{}", out.stderr);
}

#[test]
fn req_prj_01_cli_creates_validates_and_resaves_a_project() {
    let project = empty_project("resave");
    let text = std::fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        text.starts_with(&format!(
            "schema = {}\n",
            openchuck_app::project::file::SCHEMA
        )),
        "{text}"
    );
    let out = run(&["resave".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert_eq!(
        std::fs::read_to_string(project.join("project.toml")).unwrap(),
        text
    );
    // A second `new` in the same folder is refused.
    let out = run(&["new".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(1));
    assert!(out.stderr.contains("already exists"), "{}", out.stderr);
}

#[test]
fn req_prj_02_cli_validate_reports_a_changed_model() {
    let project = empty_project("model-check");
    std::fs::create_dir_all(project.join("models")).unwrap();
    std::fs::write(project.join("models/part.stl"), "solid part").unwrap();
    // A recorded hash that does not match the file, as after an edit.
    let hash = "blake3:0e8cb5af4c10b1b6c8b8f3b5c8f4c6c8b0a5e5f4a9d8b1c2e3f4a5b6c7d8e9f0";
    let file = project.join("project.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("models = []\n"), "{text}");
    let text = text.replace(
        "models = []\n",
        &format!(
            "\n[[models]]\nid = \"00000000-0000-0000-0000-000000000001\"\npath = \"models/part.stl\"\nhash = \"{hash}\"\n"
        ),
    );
    std::fs::write(&file, text).unwrap();
    let out = run(&["validate".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(1), "{}", out.stdout);
    assert!(
        out.stderr.contains("has changed since it was added"),
        "{}",
        out.stderr
    );
}

#[test]
fn req_nfr_07_cli_warns_about_a_folder_without_a_project() {
    let dir = std::env::temp_dir().join(format!("openchuck-bare-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // Not on a terminal and without --create: a warning, an error, no project.
    let out = run(&["validate".as_ref(), dir.as_os_str()]);
    assert_eq!(out.code, Some(1));
    assert!(out.stderr.contains("warning:"), "{}", out.stderr);
    assert!(out.stderr.contains("has no project.toml"), "{}", out.stderr);
    assert!(out.stderr.contains("--create"), "{}", out.stderr);
    assert!(!dir.join("project.toml").exists());
}

#[test]
fn req_prj_01_cli_create_option_makes_the_project() {
    let dir = std::env::temp_dir().join(format!("openchuck-create-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let out = run(&["--create".as_ref(), "validate".as_ref(), dir.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.stderr.contains("warning:"), "{}", out.stderr);
    assert!(out.stdout.contains("created project"), "{}", out.stdout);
    assert!(dir.join("project.toml").exists());
    // The next run finds the project and says nothing.
    let out = run(&["validate".as_ref(), dir.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(!out.stderr.contains("warning:"), "{}", out.stderr);
}

fn corpus(name: &str) -> std::path::PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/stl")
        .join(name)
}

#[test]
fn req_imp_01_imp_04_cli_inspect_prints_the_summary_and_report() {
    let out = run(&["inspect".as_ref(), corpus("cube_binary.stl").as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("12 triangles, 8 vertices"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("model X 0.000 to 10.000, Y 0 to 10, Z 0 to 10 mm"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("checks:    no problems found"),
        "{}",
        out.stdout
    );
    // The STL tessellation statement (slice 2 item 7; verification plan section 5).
    assert!(
        out.stdout
            .contains("gouge tolerance on this part is measured against this mesh"),
        "{}",
        out.stdout
    );

    // A part with defects: each problem is listed, and inspecting still succeeds.
    let out = run(&[
        "inspect".as_ref(),
        corpus("defect_non_manifold.stl").as_os_str(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("checks:    2 problem(s)"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("1 non-manifold edge(s)"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("non-manifold edges: [0, 2]"),
        "{}",
        out.stdout
    );
    let out = run(&[
        "inspect".as_ref(),
        corpus("defect_inside_out.stl").as_os_str(),
    ]);
    assert!(
        out.stdout.contains("12 flipped triangle(s)"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("and 2 more"), "{}", out.stdout);
}

#[test]
fn req_imp_03_cli_inspect_reads_mm_and_asks_about_units() {
    // The header's unit is reported as a question; the part stays in mm.
    let out = run(&["inspect".as_ref(), corpus("cube_inch.stl").as_os_str()]);
    assert!(
        out.stdout.contains("units:     mm, the default"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("unit?      the file says its unit is in, but it was read in mm"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("model X 0.000 to 1.000,"),
        "{}",
        out.stdout
    );

    // A part too small or too large in mm is asked about too.
    let out = run(&["inspect".as_ref(), corpus("cube_small.stl").as_os_str()]);
    assert!(
        out.stdout.contains("may be in in or cm or m"),
        "{}",
        out.stdout
    );
    let out = run(&["inspect".as_ref(), corpus("cube_huge.stl").as_os_str()]);
    assert!(out.stdout.contains("may be in um"), "{}", out.stdout);
    let out = run(&["inspect".as_ref(), corpus("cube_ascii.stl").as_os_str()]);
    assert!(!out.stdout.contains("unit?"), "{}", out.stdout);

    // --units answers it.
    let out = run(&[
        "inspect".as_ref(),
        corpus("cube_inch.stl").as_os_str(),
        "--units".as_ref(),
        "in".as_ref(),
    ]);
    assert!(
        out.stdout.contains("units:     in, set by the user"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("model X 0.000 to 25.400"),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("unit?"), "{}", out.stdout);
    let out = run(&[
        "inspect".as_ref(),
        corpus("cube_inch.stl").as_os_str(),
        "--units".as_ref(),
        "furlong".as_ref(),
    ]);
    assert_eq!(out.code, Some(1));
    assert!(out.stderr.contains("not a length unit"), "{}", out.stderr);
}

#[test]
fn req_imp_03_cli_import_asks_and_stores_the_answer() {
    // Not on a terminal: the model is added in mm, unanswered, with a warning
    // that says how to answer.
    let project = empty_project("unit-question");
    std::fs::create_dir_all(project.join("models")).unwrap();
    let file = project.join("models/inch.stl");
    std::fs::copy(corpus("cube_inch.stl"), &file).unwrap();
    let p = project.as_os_str();
    let out = run(&["import".as_ref(), p, file.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stderr.contains("warning: the file says its unit is in"),
        "{}",
        out.stderr
    );
    assert!(out.stderr.contains("openchuck-cli units"), "{}", out.stderr);
    let text = std::fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(!text.contains("units"), "{text}");
    let out = run(&["validate".as_ref(), p]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.stderr.contains("its unit is in"), "{}", out.stderr);

    // The answer is stored on the model and the question is settled.
    let out = run(&[
        "units".as_ref(),
        p,
        "models/inch.stl".as_ref(),
        "in".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("model X 0.000 to 25.400"),
        "{}",
        out.stdout
    );
    let text = std::fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(text.contains("units = \"in\"\n"), "{text}");
    let out = run(&["validate".as_ref(), p]);
    assert!(!out.stderr.contains("its unit is in"), "{}", out.stderr);

    // --units on import answers it up front: stored, nothing asked.
    let small = project.join("models/small.stl");
    std::fs::copy(corpus("cube_small.stl"), &small).unwrap();
    let out = run(&[
        "import".as_ref(),
        p,
        small.as_os_str(),
        "--units".as_ref(),
        "in".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(!out.stderr.contains("warning"), "{}", out.stderr);
    assert!(
        out.stdout.contains("model X 0.000 to 25.400"),
        "{}",
        out.stdout
    );

    // `default` unsets it again.
    let out = run(&[
        "units".as_ref(),
        p,
        "models/inch.stl".as_ref(),
        "default".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.stdout.contains("unit?"), "{}", out.stdout);
}

#[test]
fn req_nfr_07_cli_inspect_reports_a_damaged_file() {
    for (name, expected) in [
        ("broken_truncated_binary.stl", "it is truncated"),
        ("broken_garbage.stl", "not a valid STL file"),
        ("missing.stl", "cannot access"),
    ] {
        let out = run(&["inspect".as_ref(), corpus(name).as_os_str()]);
        assert_eq!(out.code, Some(1), "{name}");
        assert!(out.stderr.contains(expected), "{name}: {}", out.stderr);
        assert!(!out.stderr.contains("panicked"), "{name}: {}", out.stderr);
    }
}

#[test]
fn req_imp_03_imp_05_cli_import_units_and_transform_survive_save_and_load() {
    let project = empty_project("model-edit");
    std::fs::create_dir_all(project.join("models")).unwrap();
    let file = project.join("models/cube.stl");
    std::fs::copy(corpus("cube_ascii.stl"), &file).unwrap();
    let p = project.as_os_str();

    let out = run(&["import".as_ref(), p, file.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.stdout.contains("added model"), "{}", out.stdout);

    let out = run(&[
        "units".as_ref(),
        p,
        "models/cube.stl".as_ref(),
        "in".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&[
        "transform".as_ref(),
        p,
        "models/cube.stl".as_ref(),
        "orient=+z".as_ref(),
        "mirror=y".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);

    // A fresh process reads the override and the placement back from the files.
    let out = run(&["inspect".as_ref(), p]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("units:     in, set by the user"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("placement: rotate 90 deg about y; centre on the rotary axis; mirror y"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("Y -127 to 127, Z -127 to 127"),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("no problems found"), "{}", out.stdout);
    let text = std::fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(text.contains("units = \"in\"\n"), "{text}");
    let out = run(&["validate".as_ref(), p]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);

    // Back to the file's own unit, and the placement cleared.
    let out = run(&[
        "units".as_ref(),
        p,
        "models/cube.stl".as_ref(),
        "default".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&[
        "transform".as_ref(),
        p,
        "models/cube.stl".as_ref(),
        "--clear".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let text = std::fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(
        !text.contains("units") && !text.contains("transform"),
        "{text}"
    );

    // Bad input is refused with a message and leaves the project alone.
    for (args, expected) in [
        (
            vec!["transform", "models/cube.stl", "spin=3"],
            "is not a step",
        ),
        (
            vec!["transform", "models/cube.stl", "rotate=q:3"],
            "is not an axis",
        ),
        (
            vec!["transform", "models/cube.stl", "scale=0"],
            "greater than zero",
        ),
        (
            vec!["transform", "models/cube.stl", "translate=1,2"],
            "translate=X,Y,Z",
        ),
        (vec!["units", "models/other.stl", "mm"], "has no model"),
    ] {
        let mut full: Vec<&std::ffi::OsStr> = vec![args[0].as_ref(), p];
        full.extend(args[1..].iter().map(|a| std::ffi::OsStr::new(*a)));
        let out = run(&full);
        assert_eq!(out.code, Some(1), "{args:?}");
        assert!(out.stderr.contains(expected), "{args:?}: {}", out.stderr);
    }
    assert_eq!(
        std::fs::read_to_string(project.join("project.toml")).unwrap(),
        text
    );
}

#[test]
fn req_imp_04_cli_validate_warns_about_mesh_problems() {
    let project = empty_project("model-warn");
    std::fs::create_dir_all(project.join("models")).unwrap();
    let file = project.join("models/holey.stl");
    std::fs::copy(corpus("defect_hole.stl"), &file).unwrap();
    let out = run(&["import".as_ref(), project.as_os_str(), file.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&["validate".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stderr
            .contains("warning: model 'models/holey.stl': 1 hole(s)"),
        "{}",
        out.stderr
    );
    // A model damaged after it was added fails validation.
    std::fs::write(&file, b"solid broken\nfacet").unwrap();
    let out = run(&["validate".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(1));
    assert!(out.stderr.contains("has changed"), "{}", out.stderr);
}

fn args<'a>(list: &'a [&'a str]) -> Vec<&'a std::ffi::OsStr> {
    list.iter().map(|a| a.as_ref()).collect()
}

#[test]
fn req_gc_17_req_set_01_req_set_03_req_set_05_req_set_06_cli_sets_machine_and_setup() {
    let project = empty_project("setup");
    let p = project.to_str().unwrap();
    std::fs::create_dir_all(project.join("models")).unwrap();
    let cube =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/cube_ascii.stl");
    let model = project.join("models/cube.stl");
    std::fs::copy(cube, &model).unwrap();
    assert_eq!(
        run(&args(&["import", p, model.to_str().unwrap()])).code,
        Some(0)
    );
    assert_eq!(
        run(&args(&["transform", p, "models/cube.stl", "centre"])).code,
        Some(0)
    );

    let out = run(&args(&["machines"]));
    assert!(out.stdout.contains("makera-z1") && out.stdout.contains("0 of 14 values unconfirmed"));
    let out = run(&args(&["machine", p, "makera-z1"]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    // The A direction is stated from the shared kinematics, and every Z1
    // value is shown as confirmed or unconfirmed. The block-time threshold
    // joins the four machine-confirmed values; the planner window retains
    // source-based provenance. Mode is a policy, outside the confirmation count.
    assert!(out.stdout.contains("faces -Y at A 90"), "{}", out.stdout);
    assert!(
        out.stdout.contains("spindle:    4000 to 13000 rpm"),
        "{}",
        out.stdout
    );
    // The axis height is confirmed and the spindle-height values are listed
    // (decision records 0317 and 0318).
    assert!(
        out.stdout.contains(
            "spindle height: tool lengths measured automatically; spindle to axis 72 mm; recommended minimum safe Z 45 mm"
        ),
        "{}",
        out.stdout
    );
    assert_eq!(
        out.stdout.matches("UNCONFIRMED").count(),
        0,
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("short blocks: 7 ms averaged over 32 blocks; Report"),
        "{}",
        out.stdout
    );
    assert!(project.join("machine.toml").is_file());

    let out = run(&args(&[
        "setup",
        p,
        "--new",
        "Setup 1",
        "--part",
        "models/cube.stl",
        "--stock",
        // From the work zero set below (-2), so the stock is stored from X -2.
        "cylinder=20,14,0",
        "--material",
        "oak",
        "--part-offset",
        "1",
        "--work-offset",
        "g55",
        "--work-x",
        "-2",
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    // The work zero stays where it is in the setup when the part moves, so
    // the register is the rotary reference point plus the work X alone
    // (decision record 0201).
    assert!(
        out.stdout
            .contains("set G55 to machine X -200.390 Y -124.390 Z -48.600"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("position:   part moved 1 mm along the rotary axis"),
        "{}",
        out.stdout
    );
    // The Z1 profile's axis height is the owner's (45 mm above the bed, OI-60), so the safe Z
    // fits the travel. The stock starts at X -2, behind the Z1's headstock face, so that is
    // the one warning, with what to do first (decision record 0672, issue #812).
    let warnings: Vec<&str> = out
        .stdout
        .lines()
        .filter(|l| l.starts_with("  - "))
        .collect();
    assert_eq!(warnings.len(), 1, "{}", out.stdout);
    assert!(
        warnings[0].contains(
            "Stock (setup 'Setup 1'): The stock starts at X -2.000 from the rotary reference point, \
             2.000 mm inside the headstock"
        ) || warnings[0].contains(
            "Stock (setup 'Setup 1'): the stock starts at X -2.000 from the rotary reference point, \
             2.000 mm inside the headstock"
        ),
        "{}",
        out.stdout
    );
    assert!(
        warnings[0].contains("set the stock's Start X"),
        "{}",
        out.stdout
    );

    // A clearance inside the stock is a warning in `setup` and `validate`,
    // not an error.
    let out = run(&args(&["setup", p, "Setup 1", "--clearance", "6,30"]));
    assert!(
        out.stdout
            .contains("does not enclose the stock (radius 10.000 mm)"),
        "{}",
        out.stdout
    );
    let out = run(&args(&["validate", p]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stderr
            .contains("warning: Clearance (setup 'Setup 1'): the safe cylinder"),
        "{}",
        out.stderr
    );
    let out = run(&args(&["report", p]));
    assert!(out.stdout.contains("machine:    Makera Z1") && out.stdout.contains("material:   oak"));

    // The setup's minimum clearance warns when the safe cylinder is inside
    // it; Clearance from stock grows the clearance to it (decision 0495).
    let out = run(&args(&[
        "setup",
        p,
        "Setup 1",
        "--clearance",
        "machine",
        "--min-clearance",
        "50",
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    for words in [
        "minimum:    clearance radius 50 mm (set for this setup)",
        "inside the minimum clearance (radius 50.000 mm, set for this setup)",
    ] {
        assert!(out.stdout.contains(words), "{words}: {}", out.stdout);
    }
    let out = run(&args(&[
        "setup",
        p,
        "Setup 1",
        "--clearance-from-stock",
        "5",
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains(
            "in use:     safe cylinder radius 50.000 mm, safe Z 50.000 mm (Clearance from stock, margin 5 mm)"
        ),
        "{}",
        out.stdout
    );
    assert!(
        !out.stdout.contains("inside the minimum clearance"),
        "{}",
        out.stdout
    );
    for bad in [
        ["--min-clearance", "0"],
        ["--min-clearance", "x"],
        ["--clearance-from-stock", "-1"],
    ] {
        let out = run(&args(&["setup", p, "Setup 1", bad[0], bad[1]]));
        assert_ne!(out.code, Some(0), "{bad:?}");
        assert!(out.stderr.contains(bad[0]), "{bad:?}: {}", out.stderr);
    }
    let out = run(&args(&[
        "setup",
        p,
        "Setup 1",
        "--min-clearance",
        "machine",
        "--clearance-from-stock",
        "off",
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    // The Z1's own minimum (decision record 0649) applies again.
    assert!(
        out.stdout
            .contains("minimum:    clearance radius 45 mm (from the machine)"),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("in use:"), "{}", out.stdout);

    // Bad values are refused with a clear message.
    let out = run(&args(&["setup", p, "Setup 1", "--clearance", "30,6"]));
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("safe Z"), "{}", out.stderr);
    let out = run(&args(&["setup", p, "Setup 1", "--stock", "cone=1"]));
    assert!(out.stderr.contains("is not a stock"), "{}", out.stderr);
    let out = run(&args(&["machine", p, "no-such-machine"]));
    assert!(
        out.stderr.contains("is not a built-in machine"),
        "{}",
        out.stderr
    );
    let out = run(&args(&["machine", p, "--clear"]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(!project.join("machine.toml").exists());
}

#[test]
fn req_tl_01_req_tl_07_req_tl_11_cli_tool_library_and_snapshots() {
    let project = empty_project("tools");
    let corpus = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/tools");
    let library = project.with_extension("library");
    let _ = std::fs::remove_dir_all(&library);
    let lib = library.as_os_str();
    let p = project.as_os_str();

    let out = run(&[
        "library".as_ref(),
        lib,
        "import".as_ref(),
        corpus.join("library").as_os_str(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.stdout.contains("8 added"), "{}", out.stdout);
    assert!(library.join("6-mm-bull-nose-r1.toml").is_file());

    // A tool set for the project's machine gives the number (TL-11).
    let out = run(&["machine".as_ref(), p, "makera-z1".as_ref()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&[
        "library".as_ref(),
        lib,
        "tool-set".as_ref(),
        "Makera Z1".as_ref(),
        "--set".as_ref(),
        "4=6 mm bull-nose r1".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(library.join("tool-sets/makera-z1.toml").is_file());
    let out = run(&[
        "tool".as_ref(),
        p,
        "T4".as_ref(),
        "--add".as_ref(),
        "--library".as_ref(),
        lib,
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("as T4 (from the machine's tool set)"),
        "{}",
        out.stdout
    );
    let out = run(&[
        "tool".as_ref(),
        p,
        "3 mm ball".as_ref(),
        "--add".as_ref(),
        "--library".as_ref(),
        lib,
    ]);
    assert!(
        out.stdout.contains("as T1 (the next free number)"),
        "{}",
        out.stdout
    );

    // The number is the project's to change.
    let out = run(&[
        "tool".as_ref(),
        p,
        "T1".as_ref(),
        "--number".as_ref(),
        "7".as_ref(),
        "--length-offset".as_ref(),
        "17".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("controller: T7 H17 D7"),
        "{}",
        out.stdout
    );

    // Edit the library: the project keeps its copy, and the difference is reported.
    let file = library.join("6-mm-bull-nose-r1.toml");
    let text = std::fs::read_to_string(&file)
        .unwrap()
        .replace("corner_radius = 1.0", "corner_radius = 0.5");
    std::fs::write(&file, text).unwrap();
    let out = run(&["tools".as_ref(), p, "--library".as_ref(), lib]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.stdout.contains("bull-nose r1,"), "{}", out.stdout);
    assert!(
        out.stdout.contains("differs in tool.shape.corner_radius"),
        "{}",
        out.stdout
    );

    // With the library gone the project still validates and reports.
    std::fs::remove_dir_all(&library).unwrap();
    let out = run(&["validate".as_ref(), p]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&["report".as_ref(), p]);
    assert!(out.stdout.contains("6 mm bull-nose r1"), "{}", out.stdout);

    // A bad profile file is refused, naming the segment (in a fresh copy of
    // the sample library, so a regression cannot change the corpus).
    let out = run(&[
        "library".as_ref(),
        lib,
        "import".as_ref(),
        corpus.join("library").as_os_str(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&[
        "library".as_ref(),
        lib,
        "profile".as_ref(),
        "6 mm flat".as_ref(),
        corpus.join("profiles/broken_undercut.toml").as_os_str(),
    ]);
    assert_eq!(out.code, Some(1));
    assert!(out.stderr.contains("segment 2"), "{}", out.stderr);

    let out = run(&["tool".as_ref(), p, "T4".as_ref(), "--remove".as_ref()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&["tool".as_ref(), p, "T7".as_ref(), "--remove".as_ref()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&["tools".as_ref(), p]);
    assert!(out.stdout.contains("no tools"), "{}", out.stdout);
    std::fs::remove_dir_all(&library).ok();
}

#[test]
fn req_gc_14_gc_11_cli_asks_for_the_tool_numbers_before_writing_g_code() {
    let project = empty_project("tool-numbers");
    let out = run(&["tool-numbers".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("no operation uses a tool"),
        "{}",
        out.stdout
    );
    // Not on a terminal and no option: the numbers are shown and the run stops.
    let out = run(&[
        "regenerate".as_ref(),
        project.as_os_str(),
        "--post".as_ref(),
        "linuxcnc".as_ref(),
    ]);
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("--tool-numbers keep"), "{}", out.stderr);
    // With the option it goes on, and the notice is printed (NFR-12).
    let out = run(&[
        "regenerate".as_ref(),
        project.as_os_str(),
        "--post".as_ref(),
        "linuxcnc".as_ref(),
        "--tool-numbers".as_ref(),
        "keep".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.stdout.contains("0 G-code files"), "{}", out.stdout);
    // G-code without a post is refused rather than guessed.
    let out = run(&[
        "regenerate".as_ref(),
        project.as_os_str(),
        "--out".as_ref(),
        "x".as_ref(),
    ]);
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("--post"), "{}", out.stderr);
}

#[test]
fn req_gc_05_req_gc_12_cli_takes_a_grouping_and_writes_the_setup_sheet() {
    let project = empty_project("grouping");
    let out_dir = std::env::temp_dir().join(format!("openchuck-cli-sheet-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&out_dir);
    let p = project.as_os_str();
    let run_with = |grouping: &str| {
        run(&[
            "regenerate".as_ref(),
            p,
            "--post".as_ref(),
            "linuxcnc".as_ref(),
            "--tool-numbers".as_ref(),
            "keep".as_ref(),
            "--grouping".as_ref(),
            grouping.as_ref(),
            "--setup-sheet".as_ref(),
            "--out".as_ref(),
            out_dir.as_os_str(),
        ])
    };
    for grouping in ["project", "setup", "operation", "tool"] {
        let out = run_with(grouping);
        assert_eq!(out.code, Some(0), "{grouping}: {}", out.stderr);
    }
    let names: Vec<String> = std::fs::read_dir(&out_dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert!(
        names.iter().any(|n| n.ends_with("-setup-sheet.html")),
        "{names:?}"
    );
    assert!(
        names.iter().any(|n| n.ends_with("-setup-sheet.pdf")),
        "{names:?}"
    );
    let out = run_with("everything");
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("everything"), "{}", out.stderr);
    // The sheet needs a folder to go in.
    let out = run(&["regenerate".as_ref(), p, "--setup-sheet".as_ref()]);
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("--out"), "{}", out.stderr);
    std::fs::remove_dir_all(&out_dir).ok();
}

/// GC-12, UI-18, decision 0737 item 7: `--sheet-units in` writes the sheet in
/// inches, millimetres are the default, and another unit is refused.
#[test]
fn req_gc_12_req_ui_18_cli_writes_the_setup_sheet_in_the_unit_asked_for() {
    let project = empty_project("sheet-units");
    let p = project.as_os_str();
    let sheet = |units: Option<&str>| {
        let out_dir = std::env::temp_dir().join(format!(
            "openchuck-cli-units-{}-{}",
            std::process::id(),
            units.unwrap_or("default")
        ));
        let _ = std::fs::remove_dir_all(&out_dir);
        let mut args: Vec<&std::ffi::OsStr> = vec![
            "regenerate".as_ref(),
            p,
            "--setup-sheet".as_ref(),
            "--out".as_ref(),
            out_dir.as_os_str(),
        ];
        if let Some(units) = units {
            args.push("--sheet-units".as_ref());
            args.push(std::ffi::OsStr::new(units));
        }
        let out = run(&args);
        let html = std::fs::read_dir(&out_dir).ok().and_then(|dir| {
            dir.map(|e| e.unwrap().path())
                .find(|path| path.extension().is_some_and(|e| e == "html"))
                .map(|path| std::fs::read_to_string(path).unwrap())
        });
        std::fs::remove_dir_all(&out_dir).ok();
        (out, html)
    };
    let banner = "Lengths on this sheet are in inches.";
    let (out, html) = sheet(Some("in"));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(html.unwrap().contains(banner));
    for units in [None, Some("mm")] {
        let (out, html) = sheet(units);
        assert_eq!(out.code, Some(0), "{}", out.stderr);
        assert!(!html.unwrap().contains(banner), "{units:?}");
    }
    let (out, _) = sheet(Some("cm"));
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("use mm or in"), "{}", out.stderr);
}

/// The command line's worst places give X from the work zero and name each
/// axis, as the Results do (decision record 0699, WF-3; issue #1305 (a)).
#[test]
fn req_ui_12_req_sim_05_cli_simulate_gives_the_worst_places_in_the_work_frame() {
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/examples/baluster/baluster-project");
    let dir = std::env::temp_dir().join(format!("openchuck-sim-frame-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for entry in walk(&from) {
        let target = dir.join(entry.strip_prefix(&from).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&entry, target).unwrap();
    }
    // The roughing alone, so the run is short.
    std::fs::remove_file(dir.join("operations/34e3aa5e-36cc-4614-be6d-ec39cf22f5f8.toml")).unwrap();
    let out = run(&["simulate".as_ref(), dir.as_os_str()]);
    let line = out
        .stdout
        .lines()
        .find(|l| l.contains("most material left:"))
        .unwrap_or_else(|| panic!("{}{}", out.stdout, out.stderr));
    // "most material left: 1.2000 mm at X 12.345, Y -1.000, Z 3.000"
    let at = line.split(" mm at ").nth(1).unwrap();
    assert!(
        at.starts_with("X ") && at.contains(", Y ") && at.contains(", Z "),
        "{line}"
    );
    assert!(!at.starts_with('('), "{line}");
    // From the work zero (X 17.990 in this project), not the setup frame: the
    // roughing's stock ends 17.990 mm short of where a setup-frame X would put
    // the part's far end, so no place can read beyond the part's own length
    // plus the stock's end (the baluster is 100 mm or less from its zero).
    let x: f64 = at["X ".len()..].split(',').next().unwrap().parse().unwrap();
    let frame_zero = 17.990_234_375;
    let part_end = {
        let setup = std::fs::read_dir(dir.join("setups"))
            .unwrap()
            .next()
            .unwrap()
            .unwrap();
        let text = std::fs::read_to_string(setup.path()).unwrap();
        let length: f64 = text
            .lines()
            .find_map(|l| l.strip_prefix("length = "))
            .unwrap()
            .parse()
            .unwrap();
        let start: f64 = text
            .lines()
            .find_map(|l| l.strip_prefix("x_start = "))
            .unwrap()
            .parse()
            .unwrap();
        start + length - frame_zero
    };
    assert!(
        (-1.0..=part_end + 0.5).contains(&x),
        "X {x} is outside the stock in the work frame (to {part_end}): {line}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn req_sim_07_cli_sets_the_simulation_cell_and_refuses_one_out_of_range() {
    let project = empty_project("simulate");
    let out = run(&["simulate".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("simulation cell 0.1 mm"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("no operations to simulate"),
        "{}",
        out.stdout
    );
    // A finer cell is opt-in, saved in the project with its cost stated.
    let out = run(&[
        "simulate".as_ref(),
        project.as_os_str(),
        "--cell".as_ref(),
        "0.05".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout
            .contains("about 8.0 x the default's time and 4.0 x its memory"),
        "{}",
        out.stdout
    );
    let text = std::fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(text.contains("[simulation]\ncell = 0.05\n"), "{text}");
    let out = run(&[
        "simulate".as_ref(),
        project.as_os_str(),
        "--cell".as_ref(),
        "0.001".as_ref(),
    ]);
    assert_eq!(out.code, Some(1), "{}", out.stdout);
    assert!(out.stderr.contains("0.025"), "{}", out.stderr);
    assert!(!out.stderr.contains("panicked"), "{}", out.stderr);
}

#[test]
fn req_set_09_req_op_21_cli_reports_and_refuses_workholding() {
    let project = empty_project("holding");
    let p = project.to_str().unwrap();
    let out = run(&args(&[
        "setup",
        p,
        "--new",
        "Setup 1",
        "--stock",
        "cylinder=40,100,0",
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&args(&["report", p]));
    assert!(out.stdout.contains("holding:    none"), "{}", out.stdout);

    let file = std::fs::read_dir(project.join("setups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let original = std::fs::read_to_string(&file).unwrap();
    let held = "\n[workholding.start]\nlength = 15.0\n\n\
                [[workholding.tabs]]\nx_start = 80.0\nlength = 6.0\n\
                shape = { type = \"frustum\", start_diameter = 8.0, end_diameter = 3.0 }\n\
                layout = { type = \"on_axis\" }\n";
    std::fs::write(&file, format!("{original}{held}")).unwrap();
    let out = run(&args(&["validate", p]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    let out = run(&args(&["report", p]));
    assert!(
        out.stdout
            .contains("held at the start of the stock for 15 mm"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("tab 1:") && out.stdout.contains("frustum"),
        "{}",
        out.stdout
    );

    // A tab that reaches into the held region is refused, not a crash.
    std::fs::write(
        &file,
        format!("{original}{held}").replace("x_start = 80.0", "x_start = 10.0"),
    )
    .unwrap();
    let out = run(&args(&["validate", p]));
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("held region"), "{}", out.stderr);
}

#[test]
fn req_set_09_req_op_21_cli_reports_the_end_region_and_tabs_around_the_axis() {
    let project = empty_project("holding-end");
    let p = project.to_str().unwrap();
    let out = run(&args(&[
        "setup",
        p,
        "--new",
        "Setup 1",
        "--stock",
        "cylinder=40,100,0",
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let file = std::fs::read_dir(project.join("setups"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let original = std::fs::read_to_string(&file).unwrap();
    let held = "\n[workholding.end]\nlength = 12.0\ndiameter = 30.0\n\n\
                [[workholding.tabs]]\nx_start = 20.0\nlength = 5.0\n\
                shape = { type = \"cylinder\", diameter = 4.0 }\n\
                layout = { type = \"around_axis\", count = 3, start_angle = 30.0, radial_offset = 10.0 }\n";
    std::fs::write(&file, format!("{original}{held}")).unwrap();
    let out = run(&args(&["report", p]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("held at the end of the stock for 12 mm, diameter 30 mm"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("3 around the axis at 10 mm from it, first at 30 degrees"),
        "{}",
        out.stdout
    );
}

/// Decision 0699, WF-2a: the part's size line gives X from the setup's work
/// zero, and the machine's travel and the model's bounds name their own
/// frame. A work zero of 4 mm reads a part from X 0 to 10 as -4 to 6.
#[test]
fn req_ui_12_cli_gives_the_part_size_from_the_work_zero_and_labels_other_frames() {
    let project = empty_project("part-size-work-zero");
    let p = project.to_str().unwrap();
    std::fs::create_dir_all(project.join("models")).unwrap();
    std::fs::copy(corpus("cube_ascii.stl"), project.join("models/cube.stl")).unwrap();
    let out = run(&args(&[
        "import",
        p,
        project.join("models/cube.stl").to_str().unwrap(),
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("bounds:    model X 0.000 to 10.000,"),
        "{}",
        out.stdout
    );
    let out = run(&args(&["machine", p, "makera-z1"]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    let out = run(&args(&[
        "setup",
        p,
        "--new",
        "Setup 1",
        "--part",
        "models/cube.stl",
        "--stock",
        "box=-25,-15,-15,25,15,15",
        "--work-x",
        "4",
    ]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("about the rotary axis, X -4.000 to 6.000"),
        "{}",
        out.stdout
    );
}

/// Decision 0699, WF-2b (question 2): the X typed in `--stock` is from the
/// work zero and stored from the rotary reference point, so the project file
/// holds the typed number plus Zero at X; the printout reads it as typed; and
/// changing Zero at X alone moves nothing stored (only the number shown).
#[test]
fn req_ui_12_cli_takes_and_shows_the_stock_x_from_the_work_zero() {
    let project = empty_project("stock-x-work-zero");
    let p = project.to_str().unwrap();
    std::fs::create_dir_all(project.join("models")).unwrap();
    std::fs::copy(corpus("cube_ascii.stl"), project.join("models/cube.stl")).unwrap();
    let out = run(&args(&[
        "import",
        p,
        project.join("models/cube.stl").to_str().unwrap(),
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&args(&["machine", p, "makera-z1"]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    let stored = || -> String {
        let dir = project.join("setups");
        let file = std::fs::read_dir(dir)
            .unwrap()
            .next()
            .unwrap()
            .unwrap()
            .path();
        std::fs::read_to_string(file).unwrap()
    };
    // Typed -5 from a work zero of 4: stored -1, shown -5.
    let out = run(&args(&[
        "setup",
        p,
        "--new",
        "Setup 1",
        "--part",
        "models/cube.stl",
        "--stock",
        "cylinder=20,30,-5",
        "--work-x",
        "4",
    ]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("cylinder, diameter 20 mm, length 30 mm, from X -5.000"),
        "{}",
        out.stdout
    );
    assert!(stored().contains("x_start = -1.0"), "{}", stored());
    // Zero at X alone: stored -1 unchanged, shown from the new zero.
    let out = run(&args(&["setup", p, "Setup 1", "--work-x", "10"]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(out.stdout.contains("from X -11.000"), "{}", out.stdout);
    assert!(stored().contains("x_start = -1.0"), "{}", stored());
    // A box's X pair is typed from the same zero, in one command with it.
    let out = run(&args(&[
        "setup",
        p,
        "Setup 1",
        "--stock",
        "box=-25,-15,-15,25,15,15",
        "--work-x",
        "10",
    ]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("box, X -25.000 to 25.000 mm, Y -15 to 15, Z -15 to 15 mm"),
        "{}",
        out.stdout
    );
    assert!(
        stored().contains("x = -15.0") && stored().contains("x = 35.0"),
        "{}",
        stored()
    );
}

#[test]
fn req_set_09_cli_names_the_stock_outline_as_the_held_region_on_box_stock() {
    // Without a holding diameter box stock is held at its own outline
    // (decision 0160), and the summary says so rather than "diameter".
    let project = empty_project("holding-box");
    let p = project.to_str().unwrap();
    std::fs::create_dir_all(project.join("models")).unwrap();
    std::fs::copy(corpus("cube_ascii.stl"), project.join("models/cube.stl")).unwrap();
    let out = run(&args(&[
        "import",
        p,
        project.join("models/cube.stl").to_str().unwrap(),
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&args(&["transform", p, "models/cube.stl", "centre"]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&args(&[
        "setup",
        p,
        "--new",
        "Setup 1",
        "--part",
        "models/cube.stl",
        "--stock",
        "box=-25,-15,-15,25,15,15",
        "--held-start",
        "5",
        "--held-end",
        "4,20",
    ]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("held at the start of the stock for 5 mm, the stock's outline"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("held at the end of the stock for 4 mm, diameter 20 mm"),
        "{}",
        out.stdout
    );
}

/// Issue #676: `--default-tabs` adds the tab for each end that has one, says
/// what it added, and says which end it skipped and why; it refuses, naming
/// both ends, only when neither end can have one.
#[test]
fn req_op_21_cli_default_tabs_add_the_ends_that_have_one() {
    let project = empty_project("default-tabs-point");
    let p = project.to_str().unwrap();
    std::fs::create_dir_all(project.join("models")).unwrap();
    // A square pyramid along X: a 10 mm square base at X -10, its point at X 10.
    let mut stl = String::from("solid pyramid\n");
    let tri = |a: [f64; 3], b: [f64; 3], c: [f64; 3]| {
        format!(
            "facet normal 0 0 0\n outer loop\n  vertex {} {} {}\n  vertex {} {} {}\n  vertex {} {} {}\n endloop\nendfacet\n",
            a[0], a[1], a[2], b[0], b[1], b[2], c[0], c[1], c[2]
        )
    };
    let base = [
        [-10.0, -5.0, -5.0],
        [-10.0, 5.0, -5.0],
        [-10.0, 5.0, 5.0],
        [-10.0, -5.0, 5.0],
    ];
    let apex = [10.0, 0.0, 0.0];
    stl.push_str(&tri(base[0], base[2], base[1]));
    stl.push_str(&tri(base[0], base[3], base[2]));
    for i in 0..4 {
        stl.push_str(&tri(base[i], base[(i + 1) % 4], apex));
    }
    stl.push_str("endsolid pyramid\n");
    std::fs::write(project.join("models/pyramid.stl"), stl).unwrap();
    let out = run(&args(&[
        "import",
        p,
        project.join("models/pyramid.stl").to_str().unwrap(),
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&args(&[
        "setup",
        p,
        "--new",
        "Setup 1",
        "--part",
        "models/pyramid.stl",
        "--stock",
        "cylinder=30,60,-25",
        "--held-start",
        "5",
        "--held-end",
        "4,20",
    ]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    let out = run(&args(&["setup", p, "Setup 1", "--default-tabs"]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    // The head's tab is added and said, with where it is.
    assert!(
        out.stdout.contains(
            "Workholding (setup 'Setup 1'): added a default tab at the head, X -20.000 to -10.000"
        ),
        "{}",
        out.stdout
    );
    assert!(out.stdout.contains("tab 1:"), "{}", out.stdout);
    // The tail's is skipped, and said with the reason, as a warning.
    assert!(
        out.stderr.lines().any(|l| l
            .starts_with("warning: Workholding (setup 'Setup 1'): no default tab at the tail")
            && l.contains("The part comes to a point at X 10.000,")
            && l.contains("--tab")),
        "{}",
        out.stderr
    );
    assert!(!out.stdout.contains("tab 2:"), "{}", out.stdout);
    // With neither end possible, the command refuses, naming both, and stores nothing:
    // not the cleared tabs, not the held start (issue #924: the setup file is unchanged).
    let before = setup_files(&project);
    let out = run(&args(&[
        "setup",
        p,
        "Setup 1",
        "--clear-tabs",
        "--held-start",
        "20",
        "--default-tabs",
    ]));
    assert_ne!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stderr.contains("head") && out.stderr.contains("tail"),
        "{}",
        out.stderr
    );
    assert!(!out.stderr.contains("panicked"), "{}", out.stderr);
    assert!(!before.is_empty());
    assert_eq!(setup_files(&project), before);
}

/// Every file of the project's `setups` folder, by name, with its bytes.
fn setup_files(project: &std::path::Path) -> std::collections::BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(project.join("setups"))
        .unwrap()
        .map(|e| {
            let path = e.unwrap().path();
            (
                path.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(&path).unwrap(),
            )
        })
        .collect()
}

#[test]
fn req_set_09_req_op_21_cli_sets_held_regions_and_tabs() {
    let project = empty_project("holding-set");
    let p = project.to_str().unwrap();
    std::fs::create_dir_all(project.join("models")).unwrap();
    std::fs::copy(corpus("cube_ascii.stl"), project.join("models/cube.stl")).unwrap();
    let out = run(&args(&[
        "import",
        p,
        project.join("models/cube.stl").to_str().unwrap(),
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&args(&["transform", p, "models/cube.stl", "centre"]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&args(&[
        "setup",
        p,
        "--new",
        "Setup 1",
        "--part",
        "models/cube.stl",
        "--stock",
        "cylinder=30,60,-25",
        "--held-start",
        "5",
        "--held-end",
        "4,20",
        "--tab",
        "frustum=-18,6,12,6",
        "--tab",
        "cylinder=14,6,4@3,30,8",
    ]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout
            .contains("held at the start of the stock for 5 mm"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("held at the end of the stock for 4 mm, diameter 20 mm"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("tab 1:") && out.stdout.contains("frustum"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout
            .contains("3 around the axis at 8 mm from it, first at 30 degrees"),
        "{}",
        out.stdout
    );
    // The edit is stored: a fresh process reports it, and clearing removes it.
    let out = run(&args(&["report", p]));
    assert!(out.stdout.contains("tab 2:"), "{}", out.stdout);
    let out = run(&args(&[
        "setup",
        p,
        "Setup 1",
        "--clear-tabs",
        "--held-start",
        "none",
    ]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(!out.stdout.contains("tab 1:"), "{}", out.stdout);
    assert!(!out.stdout.contains("held at the start"), "{}", out.stdout);
    // A tab that is not a tab, and one that overlaps the held region, are refused.
    let out = run(&args(&["setup", p, "Setup 1", "--tab", "sphere=1,2,3"]));
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("is not a tab"), "{}", out.stderr);
    let out = run(&args(&["setup", p, "Setup 1", "--tab", "cylinder=32,2,4"]));
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("held region"), "{}", out.stderr);
    assert!(!out.stderr.contains("panicked"), "{}", out.stderr);
    // A tab across the part is outside the head and tail zones: refused when
    // editing, and nothing is stored (decision 0045 item 4).
    let out = run(&args(&["setup", p, "Setup 1", "--tab", "cylinder=-1,2,4"]));
    assert_ne!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stderr
            .contains("Tab 1 (X -1.000 to 1.000) is not wholly in the head or the tail zone"),
        "{}",
        out.stderr
    );
    assert!(!out.stderr.contains("panicked"), "{}", out.stderr);
    let out = run(&args(&["report", p]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(!out.stderr.contains("panicked"), "{}", out.stderr);
    assert!(!out.stdout.contains("tab 1:"), "{}", out.stdout);
    // The default tabs come from the part: one at the head, one at the tail.
    let out = run(&args(&["setup", p, "Setup 1", "--default-tabs"]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stdout.contains("tab 1:") && out.stdout.contains("tab 2:"),
        "{}",
        out.stdout
    );
    // A tab placed by hand over an automatic head tab is a warning, as it is
    // in the workholding section: stored, and said (decision 0539 item 4).
    // The command line places tabs by hand, so the head tab is made
    // automatic in the setup file, as the workholding section stores it.
    let setups = project.join("setups");
    let file = std::fs::read_dir(&setups)
        .unwrap()
        .map(|e| e.unwrap().path())
        .find(|f| f.extension().is_some_and(|e| e == "toml"))
        .unwrap();
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("[[workholding.tabs]]\n"), "{text}");
    std::fs::write(
        &file,
        text.replacen(
            "[[workholding.tabs]]\n",
            "[[workholding.tabs]]\nauto = \"head\"\n",
            1,
        ),
    )
    .unwrap();
    let out = run(&args(&["setup", p, "Setup 1", "--tab", "cylinder=-20,2,4"]));
    assert_eq!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stderr
            .lines()
            .any(|l| l.starts_with("warning:") && l.contains("overlaps")),
        "{}",
        out.stderr
    );
    assert!(out.stdout.contains("tab 3:"), "{}", out.stdout);
    // A refusal and a warning together: the tab across the part is refused
    // and nothing is stored, and the overlap is still said, as a warning,
    // not left out (issue #611, decision 0539).
    let out = run(&args(&["setup", p, "Setup 1", "--tab", "cylinder=-1,2,4"]));
    assert_ne!(out.code, Some(0), "{}{}", out.stdout, out.stderr);
    assert!(
        out.stderr
            .lines()
            .any(|l| l.starts_with("warning:") && l.contains("overlaps")),
        "{}",
        out.stderr
    );
    assert!(
        out.stderr
            .lines()
            .any(|l| l.starts_with("error:")
                && l.contains("is not wholly in the head or the tail zone")),
        "{}",
        out.stderr
    );
    assert!(
        !out.stderr
            .lines()
            .any(|l| l.starts_with("error:") && l.contains("overlaps")),
        "{}",
        out.stderr
    );
}

/// NFR-16: `--version` prints every build fact in plain text, in the same format the About window
/// copies (both read `openchuck_buildinfo`).
#[test]
fn req_nfr_16_cli_version_has_every_build_fact() {
    let out = run(&["--version".as_ref()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    for label in [
        "OpenChuckCAM ",
        "Channel: ",
        "Commit: ",
        "Uncommitted changes: ",
        "Built: ",
        "Rust: rustc ",
        "Target: ",
        "Crates:",
        "  openchuck-types ",
        "  openchuck-ui ",
        "  openchuck-cli ",
    ] {
        assert!(out.stdout.contains(label), "{label:?} in {}", out.stdout);
    }
    // Decision 0732: the text names the channel this binary was compiled for, not the one the
    // test's environment names.
    let channel = format!(
        "Channel: {}\n",
        openchuck_buildinfo::Channel::current().label()
    );
    assert!(out.stdout.contains(&channel), "{}", out.stdout);
    // clap names the program first; the rest is the build text.
    assert!(
        out.stdout.starts_with("openchuck-cli OpenChuckCAM "),
        "{}",
        out.stdout
    );
}

/// NFR-16: the short flag still prints one line with the version.
#[test]
fn req_nfr_16_cli_short_version_is_one_line() {
    let out = run(&["-V".as_ref()]);
    assert_eq!(out.code, Some(0));
    assert_eq!(out.stdout.lines().count(), 1, "{}", out.stdout);
    assert!(out.stdout.contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn req_gc_10_cli_checks_a_chunk_against_the_original_source_range() {
    let dir = std::env::temp_dir().join(format!("openchuck-source-range-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let source = dir.join("original.ngc");
    let report = dir.join("report.json");
    std::fs::write(
        &source,
        "G90 G21 G17 G61 G54\nT2 M6\nS9000 M3\nG0 X1 Y2 Z3 A450\nG1 X11 F60\nX21\nM5\nM30\n",
    )
    .unwrap();
    let start = r#"{"position":[11,2,3,450],"actual_position":[11,2,3,450],"gcodes":[10,170,210,540,610,900,940],"feed":60,"rpm":9000,"tool":2,"spindle_on":true,"direction":1,"g5x_offset":[0,0,0,0],"g92_offset":[0,0,0,0],"rotation_xy":0}"#;
    let end = start
        .replace("[11,2,3,450]", "[21,2,3,450]")
        .replace("\"spindle_on\":true", "\"spindle_on\":false")
        .replace("\"direction\":1", "\"direction\":0");
    let text = format!(
        r#"{{"rows":[],"errors":[],"final_position":[21,2,3,450],"path":[[11,2,3,450],[21,2,3,450]],"boundaries":[{start},{end}]}}"#
    );
    std::fs::write(&report, &text).unwrap();
    let out = run(&[
        "gcode-sim".as_ref(),
        source.as_os_str(),
        report.as_os_str(),
        "--source-lines".as_ref(),
        "6:8".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout.contains("reached all 1 move ("),
        "{}",
        out.stdout
    );
    std::fs::write(&report, text.replace("\"feed\":60", "\"feed\":61")).unwrap();
    let out = run(&[
        "gcode-sim".as_ref(),
        source.as_os_str(),
        report.as_os_str(),
        "--source-lines".as_ref(),
        "6:8".as_ref(),
    ]);
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("source boundary"), "{}", out.stderr);
    std::fs::remove_dir_all(dir).unwrap();
}

/// A model imported from outside the project folder is copied into it, so
/// the folder validates after it is moved on its own; `--link` keeps the
/// file where it is, `validate` notes it and passes, and `copy-model` makes
/// the folder self-contained later (issue 385, decision record 0307).
#[test]
fn req_prj_02_cli_import_copies_and_a_moved_folder_still_validates() {
    let root = std::env::temp_dir().join(format!("openchuck-cli-copy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("elsewhere")).unwrap();
    let cube =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/cube_ascii.stl");
    std::fs::copy(&cube, root.join("elsewhere/Cube Part.STL")).unwrap();
    std::fs::copy(&cube, root.join("elsewhere/linked.stl")).unwrap();
    let project = root.join("project");
    assert_eq!(run(&["new".as_ref(), project.as_os_str()]).code, Some(0));

    let out = run(&[
        "import".as_ref(),
        project.as_os_str(),
        root.join("elsewhere/Cube Part.STL").as_os_str(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout
            .contains("copied into the project folder as models/"),
        "{}",
        out.stdout
    );
    let text = std::fs::read_to_string(project.join("project.toml")).unwrap();
    assert!(text.contains("name = \"Cube Part.STL\""), "{text}");
    // The stored name is lower-case ASCII hex, the same on every platform.
    let stored = text
        .lines()
        .find_map(|l| l.strip_prefix("path = \"models/"))
        .unwrap()
        .trim_end_matches('"');
    assert!(
        stored.len() == 36
            && stored.ends_with(".stl")
            && stored[..32]
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
        "{stored}"
    );

    let out = run(&[
        "import".as_ref(),
        project.as_os_str(),
        root.join("elsewhere/linked.stl").as_os_str(),
        "--link".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let out = run(&["validate".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stderr.contains(
            "note: Linked model (model 'linked.stl'): the file is outside the project folder, so \
             the folder is not self-contained"
        ),
        "{}",
        out.stderr
    );

    // A linked file that has changed is refused, with what to do, and
    // nothing changes (decision record 0307 item 10).
    std::fs::write(
        root.join("elsewhere/linked.stl"),
        "solid edited\nendsolid edited\n",
    )
    .unwrap();
    let before = std::fs::read_to_string(project.join("project.toml")).unwrap();
    let out = run(&["copy-model".as_ref(), project.as_os_str()]);
    assert_eq!(out.code, Some(1), "{}", out.stdout);
    assert!(
        out.stderr.contains(
            "'linked.stl' has changed since it was added, so copying it would change the model"
        ),
        "{}",
        out.stderr
    );
    assert!(
        out.stderr.contains("1 model(s) not copied"),
        "{}",
        out.stderr
    );
    assert_eq!(
        std::fs::read_to_string(project.join("project.toml")).unwrap(),
        before
    );
    std::fs::copy(&cube, root.join("elsewhere/linked.stl")).unwrap();

    // One model named by its path.
    let out = run(&[
        "copy-model".as_ref(),
        project.as_os_str(),
        "../elsewhere/linked.stl".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout
            .contains("linked.stl: copied into the project folder as models/"),
        "{}",
        out.stdout
    );
    let again = run(&["copy-model".as_ref(), project.as_os_str()]);
    assert_eq!(again.code, Some(0), "{}", again.stderr);
    assert!(
        again.stdout.contains("no models are outside"),
        "{}",
        again.stdout
    );

    // Moved and copied ("zipped and unpacked") on its own, it still validates.
    let moved = root.join("somewhere/else");
    std::fs::create_dir_all(moved.parent().unwrap()).unwrap();
    std::fs::rename(&project, &moved).unwrap();
    std::fs::remove_dir_all(root.join("elsewhere")).unwrap();
    let out = run(&["validate".as_ref(), moved.as_os_str()]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        !out.stderr.contains("is outside the project folder"),
        "{}",
        out.stderr
    );
    std::fs::remove_dir_all(root).unwrap();
}

/// A file linked through a link of another name records that name, and is
/// still reported as linked, not copied (CodeRabbit review of pull request
/// 388).
#[cfg(unix)]
#[test]
fn req_prj_02_cli_a_file_linked_through_a_renamed_link_is_reported_as_linked() {
    let root = std::env::temp_dir().join(format!("openchuck-cli-symlink-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("elsewhere")).unwrap();
    let cube =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/cube_ascii.stl");
    std::fs::copy(&cube, root.join("elsewhere/target.stl")).unwrap();
    std::os::unix::fs::symlink(
        root.join("elsewhere/target.stl"),
        root.join("elsewhere/shown.stl"),
    )
    .unwrap();
    let project = root.join("project");
    assert_eq!(run(&["new".as_ref(), project.as_os_str()]).code, Some(0));
    let out = run(&[
        "import".as_ref(),
        project.as_os_str(),
        root.join("elsewhere/shown.stl").as_os_str(),
        "--link".as_ref(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(
        out.stdout
            .contains("linked from outside the project folder"),
        "{}",
        out.stdout
    );
    assert!(!out.stdout.contains("copied into"), "{}", out.stdout);
    std::fs::remove_dir_all(root).unwrap();
}

/// Every line the command line says at a level, or lists as a check, in the
/// one form of decision record 0536 section 3: a topic, the items in
/// brackets, a colon, then the text ending in one full stop (decision record
/// 0644). Fails on a doubled stop, a stop before a semicolon, a missing topic,
/// a missing full stop, or a requirement, decision or open-item number.
fn assert_one_form(output: &str) -> usize {
    let mut checked = 0;
    for line in output.lines() {
        let Some(text) = ["warning: ", "note: ", "error: ", "  - "]
            .iter()
            .find_map(|prefix| line.strip_prefix(prefix))
        else {
            continue;
        };
        let text = text.trim_start();
        let (lead, rest) = text
            .split_once("): ")
            .unwrap_or_else(|| panic!("no topic and items: {line}"));
        let (topic, items) = lead
            .split_once(" (")
            .unwrap_or_else(|| panic!("no items: {line}"));
        assert!(
            topic.chars().next().is_some_and(char::is_uppercase) && !topic.contains(". "),
            "not a topic: {line}"
        );
        assert!(items.contains(" '"), "no item named: {line}");
        assert!(!rest.is_empty(), "nothing said: {line}");
        assert!(text.ends_with('.'), "no full stop: {line}");
        assert!(
            !text.contains("..") && !text.contains(".;") && !text.contains(".:"),
            "a doubled stop: {line}"
        );
        assert!(!names_an_id(text), "an internal reference: {line}");
        checked += 1;
    }
    checked
}

/// Whether `text` names a requirement ("(OP-14)"), an open item ("OI-360")
/// or a decision record ("decision 0495"), which a message may not (decision
/// record 0644).
fn names_an_id(text: &str) -> bool {
    let is_word = |c: char| c.is_alphanumeric() || c == '_';
    let prefixed = [
        "COL", "GC", "IMP", "INT", "NFR", "OP", "PRJ", "SET", "SIM", "SUG", "TL", "UI", "VC", "OI",
    ]
    .iter()
    .any(|prefix| {
        let pattern = format!("{prefix}-");
        text.match_indices(&pattern).any(|(at, _)| {
            !text[..at].chars().next_back().is_some_and(is_word)
                && text[at + pattern.len()..]
                    .chars()
                    .next()
                    .is_some_and(|c| c.is_ascii_digit())
        })
    });
    let lower = text.to_lowercase();
    prefixed
        || lower.match_indices("decision ").any(|(at, word)| {
            let rest = &lower[at + word.len()..];
            let rest = rest.strip_prefix("record ").unwrap_or(rest);
            rest.chars().take(4).filter(char::is_ascii_digit).count() == 4
        })
}

#[test]
fn req_ui_12_the_guard_knows_an_internal_reference() {
    assert!(names_an_id("so links could cross it (OP-14); enlarge"));
    assert!(names_an_id("see decision 0495"));
    assert!(names_an_id("OI-360 is closed"));
    assert!(!names_an_id("a STOP-1 tool on T1-2 in 3 decisions"));
}

#[test]
fn req_ui_12_the_command_line_says_every_check_in_the_one_form() {
    let project = empty_project("one-form");
    let p = project.to_str().unwrap();
    std::fs::create_dir_all(project.join("models")).unwrap();
    let cube =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/cube_ascii.stl");
    let model = project.join("models/cube.stl");
    std::fs::copy(cube, &model).unwrap();
    assert_eq!(
        run(&args(&["import", p, model.to_str().unwrap()])).code,
        Some(0)
    );
    assert_eq!(
        run(&args(&["transform", p, "models/cube.stl", "centre"])).code,
        Some(0)
    );
    let out = run(&args(&[
        "setup",
        p,
        "--new",
        "Setup 1",
        "--part",
        "models/cube.stl",
        "--stock",
        "cylinder=20,14,-2",
    ]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    // With no machine, the setup's note says why it is not checked.
    let out = run(&args(&["report", p]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let mut checked = assert_one_form(&out.stdout) + assert_one_form(&out.stderr);
    assert!(
        out.stdout
            .contains("Machine profile (setup 'Setup 1'): the project has no machine profile"),
        "{}",
        out.stdout
    );
    // A clearance inside the stock and the part: each check on its line.
    assert_eq!(run(&args(&["machine", p, "makera-z1"])).code, Some(0));
    for command in [
        args(&["setup", p, "Setup 1", "--clearance", "6,30"]),
        args(&["validate", p]),
        args(&["report", p]),
    ] {
        let out = run(&command);
        assert_eq!(out.code, Some(0), "{}", out.stderr);
        checked += assert_one_form(&out.stdout) + assert_one_form(&out.stderr);
    }
    assert!(checked >= 4, "{checked}");
    std::fs::remove_dir_all(&project).ok();
}

/// `tool --stick-out` sets a project tool's stick-out, between its flute
/// length and its overall length, and `none` clears it; the tool line shows
/// it (TL-02, NFR-07; decision record 0673).
#[test]
fn req_tl_02_req_nfr_07_cli_sets_and_clears_a_tool_s_stick_out() {
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/examples/baluster/baluster-project");
    let dir = std::env::temp_dir().join(format!("openchuck-stick-out-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for entry in walk(&from) {
        let target = dir.join(entry.strip_prefix(&from).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&entry, target).unwrap();
    }
    let p = dir.to_str().unwrap();
    let out = run(&args(&["tool", p, "T104", "--stick-out", "28"]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(out.stdout.contains("stick-out 28 mm"), "{}", out.stdout);
    // Shorter than the 25 mm of flute: refused, naming the field.
    let out = run(&args(&["tool", p, "T104", "--stick-out", "20"]));
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("stick_out"), "{}", out.stderr);
    let out = run(&args(&["tool", p, "T104", "--stick-out", "none"]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(!out.stdout.contains("stick-out"), "{}", out.stdout);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Every file under `dir`.
fn walk(dir: &std::path::Path) -> Vec<std::path::PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(walk(&path));
        } else {
            out.push(path);
        }
    }
    out
}

/// An avoid set on Ignore limits nothing, and `regenerate` says so once as
/// a `note:` line, not a `warning:` (decision 0696 item 8, the owner's
/// D3 answer A; OP-21).
#[test]
fn req_op_21_cli_says_a_set_on_ignore_as_a_note() {
    use openchuck_app::project::{OnBreak, SelectionTarget};
    use openchuck_app::selection::SelectionRole;
    use openchuck_app::{Application, Threads};
    let from = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/examples/baluster/baluster-project");
    let dir = std::env::temp_dir().join(format!("openchuck-ignore-note-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for entry in walk(&from) {
        let target = dir.join(entry.strip_prefix(&from).unwrap());
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(&entry, target).unwrap();
    }
    {
        let mut app = Application::open(&dir, Threads::Exactly(1)).unwrap();
        let model = app.project().models()[0].id;
        let finish = app
            .project()
            .operations()
            .iter()
            .find(|o| o.name == "Finish")
            .unwrap()
            .id;
        // A few triangles of the part: on Ignore, which they are does not
        // matter.
        let ends = [0, 1, 2].into();
        let set = app
            .save_selection("End", model, SelectionTarget::Triangles(ends))
            .unwrap();
        app.set_operation_selection(finish, SelectionRole::Avoid, set, true)
            .unwrap();
        app.set_on_break(finish, SelectionRole::Avoid, set, OnBreak::Ignore)
            .unwrap();
        app.save().unwrap();
    }
    let out = run(&args(&["regenerate", dir.to_str().unwrap()]));
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    let all = format!("{}{}", out.stdout, out.stderr);
    let said = "the avoid set 'End' limits nothing, because it is set to Ignore";
    let lines: Vec<&str> = all.lines().filter(|l| l.contains(said)).collect();
    assert_eq!(lines.len(), 1, "{all}");
    assert!(lines[0].starts_with("note: "), "{all}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_nfr_07_cli_takes_the_memory_a_toolpath_job_may_use_and_refuses_nonsense() {
    // Issue #847: --job-memory is a share of this computer's memory, 10 to
    // 90 % in steps of 5 (default 50); anything else is refused with what to
    // give, before any project is opened.
    let project = empty_project("job-memory");
    for good in ["10", "50", "90", "75%"] {
        let out = run(&[
            "--job-memory".as_ref(),
            good.as_ref(),
            "regenerate".as_ref(),
            project.as_os_str(),
        ]);
        assert_eq!(out.code, Some(0), "{good}: {}", out.stderr);
    }
    for bad in ["0", "5", "52", "95", "lots"] {
        let out = run(&[
            "--job-memory".as_ref(),
            bad.as_ref(),
            "regenerate".as_ref(),
            project.as_os_str(),
        ]);
        assert_ne!(out.code, Some(0), "{bad}");
        assert!(
            out.stderr
                .contains("give a whole percentage from 10 to 90, in steps of 5"),
            "{bad}: {}",
            out.stderr
        );
    }
}

#[test]
fn req_nfr_20_cli_writes_the_bug_report_file_with_what_was_asked() {
    let project = empty_project("bug-report");
    let logs = project.with_extension("logs");
    std::fs::create_dir_all(&logs).unwrap();
    std::fs::write(logs.join("openchuckcam.log"), "0.001 INFO start\n").unwrap();
    let out_file = project.with_extension("zip");
    let out = run(&[
        "bug-report".as_ref(),
        "--out".as_ref(),
        out_file.as_os_str(),
        "--log-folder".as_ref(),
        logs.as_os_str(),
        "--project".as_ref(),
        project.as_os_str(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    // It lists what it wrote, as the dialog does, and sends nothing.
    assert!(
        out.stdout.contains("build-information.txt"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("logs/openchuckcam.log"),
        "{}",
        out.stdout
    );
    assert!(
        out.stdout.contains("project/project.toml"),
        "{}",
        out.stdout
    );
    let bytes = std::fs::read(&out_file).unwrap();
    assert_eq!(&bytes[..4], b"PK\x03\x04");
    // Without --project, no project file; the build and logs are still in.
    let bare = project.with_extension("bare.zip");
    let out = run(&[
        "bug-report".as_ref(),
        "--out".as_ref(),
        bare.as_os_str(),
        "--log-folder".as_ref(),
        logs.as_os_str(),
    ]);
    assert_eq!(out.code, Some(0), "{}", out.stderr);
    assert!(!out.stdout.contains("project/"), "{}", out.stdout);
    // A file that cannot be written is an error that says so.
    let out = run(&[
        "bug-report".as_ref(),
        "--out".as_ref(),
        "/nowhere/at/all/report.zip".as_ref(),
    ]);
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("report.zip"), "{}", out.stderr);
    // A folder with no project, with --models, is refused and stays as it
    // was: a report never makes a project (NFR-20, NFR-07).
    let plain = project.with_extension("plain");
    std::fs::create_dir_all(&plain).unwrap();
    let out = run(&[
        "bug-report".as_ref(),
        "--out".as_ref(),
        project.with_extension("plain.zip").as_os_str(),
        "--project".as_ref(),
        plain.as_os_str(),
        "--models".as_ref(),
    ]);
    assert_ne!(out.code, Some(0));
    assert!(out.stderr.contains("no project in"), "{}", out.stderr);
    assert!(!out.stderr.contains("--create"), "{}", out.stderr);
    assert!(!plain.join("project.toml").exists());
}
