// SPDX-License-Identifier: AGPL-3.0-or-later
//! Posting a project's toolpath to G-code files and checking them (GC-02,
//! GC-05, GC-07, GC-08, GC-11, GC-14; decision record 0020 item 4).

// Test code may unwrap, index and panic (NFR-07 applies to library code).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use openchuck_app::model::TransformStep;
use openchuck_app::project::id::{OperationId, SetupId, ToolId};
use openchuck_app::project::{
    Item, Operation, OrderKey, ParameterValue, Placement, Setup, ToolSnapshot,
};
use openchuck_app::setup::{MachineProfile, Millimetres, Stock};
use openchuck_app::tools::{ToolNumbering, tool_number_plan, tool_numbering_command};
use openchuck_app::{Application, Command, PostSelection, Threads};
use openchuck_types::tool::{ControllerMapping, CuttingData, Tool, ToolShape};
use openchuck_types::units::{FeedRate, SpindleSpeed};

fn ball() -> Tool {
    Tool {
        shape: ToolShape::BallEnd,
        diameter: Millimetres(4.0),
        flute_length: Millimetres(10.0),
        overall_length: Millimetres(40.0),
        shank_diameter: Millimetres(4.0),
        flute_count: 2,
        material: None,
        centre_cutting: None,
        stick_out: None,
    }
}

/// A project with the corpus cube (10 mm) centred on the rotary axis, the
/// example machine, an oak cylinder of stock, a ball tool with oak cutting
/// data, and one operation using the test strategy.
fn project(name: &str) -> (PathBuf, Application, OperationId) {
    let dir = std::env::temp_dir().join(format!("openchuck-op-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = Application::create(&dir, name, Threads::Exactly(2)).unwrap();
    std::fs::create_dir_all(dir.join("models")).unwrap();
    let cube = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/cube_ascii.stl");
    std::fs::copy(cube, dir.join("models/cube.stl")).unwrap();
    let (model, _) = app.add_model(&dir.join("models/cube.stl"), None).unwrap();
    app.execute(Command::SetModelTransform {
        model,
        transform: vec![TransformStep::CentreOnRotaryAxis],
    })
    .unwrap();
    app.execute(Command::SetMachine(Some(Box::new(
        MachineProfile::example_x_rotary(),
    ))))
    .unwrap();
    let setup_id = SetupId::new();
    let mut setup = Setup::new(setup_id, "Setup 1");
    setup.part = Some(model);
    setup.material = Some("oak".into());
    setup.stock = Some(Stock::Cylinder {
        diameter: Millimetres(20.0),
        length: Millimetres(14.0),
        x_start: Millimetres(-7.0),
    });
    let tool_id = ToolId::new();
    let tool = ball();
    let mut cutting_data = BTreeMap::new();
    cutting_data.insert(
        "oak".to_owned(),
        CuttingData {
            spindle_speed: SpindleSpeed(10000.0),
            feed_per_tooth: Millimetres(0.02),
            plunge_feed: FeedRate(150.0),
            stepover: Millimetres(0.8),
            stepdown: Millimetres(1.0),

            largest_cut_section: None,
        },
    );
    let snapshot = ToolSnapshot {
        id: tool_id,
        order: OrderKey::default(),
        name: "4 mm ball".into(),
        tool,
        controller: ControllerMapping {
            number: 1,
            length_offset: None,
            diameter_offset: None,
        },
        cutting_data,
    };
    let op = OperationId::new();
    for item in [
        Item::Setup(setup),
        Item::Tool(snapshot),
        Item::Operation(Operation {
            enabled: true,
            id: op,
            order: OrderKey::default(),
            name: "Finish".into(),
            setup: setup_id,
            strategy: "helical_finishing".into(),
            tool: Some(tool_id),
            selections: Vec::new(),
            boundary: None,
            avoid: Vec::new(),
            check: Vec::new(),
            restriction_options: Default::default(),
            spindle_speed: None,
            material: None,
            // Not about free ends (decision record 0344, OI-1396).
            parameters: BTreeMap::from([
                ("face_free_ends".to_owned(), ParameterValue::Flag(false)),
                ("adaptive_spacing".to_owned(), ParameterValue::Flag(false)),
            ]),
        }),
    ] {
        app.execute(Command::Add {
            item,
            placement: Placement::End,
        })
        .unwrap();
    }
    (dir, app, op)
}

fn with_post(app: &mut Application, post: &str) {
    app.set_post(Some(PostSelection::parse(post)));
}

#[test]
fn req_gc_11_a_project_posts_to_g_code_that_passes_gates_1_and_2() {
    let (dir, mut app, _) = project("post-z1");
    for (post, ext) in [("linuxcnc", "ngc"), ("makera-z1", "nc")] {
        with_post(&mut app, post);
        let result = app.regenerate().unwrap();
        assert_eq!(result.gcode.len(), 1, "one setup, one file");
        let (name, text) = &result.gcode[0];
        assert_eq!(name, &format!("01-setup-1.{ext}"));
        assert!(text.starts_with("(post-z1 - Setup 1)\n"), "{}", &text[..60]);
        assert!(text.contains("T1 M6"), "the snapshot's tool number");
        assert!(
            text.contains("S10000 M3"),
            "spindle speed from the oak cutting data"
        );
        if std::env::var("DUMP").is_ok() {
            std::fs::write(format!("/tmp/dump-{post}.txt"), text).unwrap();
        }
        let report = &result.reports[0];
        assert!(report.is_clean(), "{post}: {report:?}");
        assert!(report.moves > 100);
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_07_the_same_project_gives_the_same_bytes_at_any_thread_count() {
    let (dir, mut app, _) = project("post-det");
    with_post(&mut app, "makera-z1");
    let first = app.regenerate().unwrap().gcode;
    app.save().unwrap();
    let again = Application::open(&dir, Threads::Exactly(1)).unwrap();
    let mut again = again;
    with_post(&mut again, "makera-z1");
    assert_eq!(again.regenerate().unwrap().gcode, first);
    let mut wide = Application::open(&dir, Threads::Exactly(4)).unwrap();
    with_post(&mut wide, "makera-z1");
    assert_eq!(wide.regenerate().unwrap().gcode, first);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Decision record 0751 step 4: the time-left estimate is the host's
/// reading of the progress a job reports, and nothing reads it back, so a run
/// whose progress is estimated at every poll gives the same bytes as one
/// that is only waited for (GC-07, NFR-06).
#[test]
fn req_ui_09_req_gc_07_the_g_code_is_byte_identical_with_the_time_left_estimate_on_or_off() {
    let (dir, mut app, _) = project("post-time-left");
    with_post(&mut app, "linuxcnc");
    app.save().unwrap();
    // Off: the run is waited for and its events are not read.
    let off = app.regenerate().unwrap().gcode;
    assert!(!off.is_empty());
    // On: a fresh application (nothing cached), its events folded into a
    // job log and the estimate read at every poll.
    let mut fresh = Application::open(&dir, Threads::Exactly(2)).unwrap();
    with_post(&mut fresh, "linuxcnc");
    let mut log = openchuck_app::JobLog::default();
    let job = fresh.start_regenerate();
    let mut polls = 0;
    let on = loop {
        log.update(fresh.drain_events());
        let _ = log.time_left(job.id());
        let _ = log.time_left_text(job.id());
        polls += 1;
        if let Some(result) = job.try_result() {
            break result.unwrap().gcode;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    };
    assert!(polls > 1, "the run was polled while it ran");
    assert_eq!(on, off);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_14_posting_uses_the_projects_tool_numbers_and_refuses_missing_cutting_data() {
    let (dir, mut app, _) = project("post-tool");
    with_post(&mut app, "linuxcnc");
    // A different material on the setup: no cutting data, so no spindle speed.
    let setup = app.project().setups()[0].clone();
    let mut changed = setup;
    changed.material = Some("pine".into());
    // Replacing the setup would also lose the feeds, so the error comes from regeneration.
    app.execute(Command::Replace(Item::Setup(changed))).unwrap();
    let e = app.regenerate().unwrap_err().to_string();
    assert!(e.contains("pine"), "{e}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_02_an_unknown_post_is_refused_naming_the_choices() {
    let (dir, mut app, _) = project("post-unknown");
    app.set_post(Some(PostSelection::Builtin("nope".into())));
    let e = app.regenerate().unwrap_err().to_string();
    assert!(
        e.contains("nope") && e.contains("makera-z1") && e.contains("linuxcnc"),
        "{e}"
    );
    app.set_post(Some(PostSelection::Folder(dir.join("missing-post"))));
    assert!(app.regenerate().is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Adds a second tool and a second operation that uses it, after the first.
fn two_tools(app: &mut Application, first_number: u32, second_number: u32) -> (ToolId, ToolId) {
    let first = app.project().tools()[0].clone();
    let mut changed = first.clone();
    changed.controller.number = first_number;
    app.execute(Command::Replace(Item::Tool(changed))).unwrap();
    let second_id = ToolId::new();
    let mut second = first.clone();
    second.id = second_id;
    second.name = "6 mm ball".into();
    second.controller.number = second_number;
    app.execute(Command::Add {
        item: Item::Tool(second),
        placement: Placement::End,
    })
    .unwrap();
    let setup = app.project().setups()[0].id;
    let op = Operation {
        enabled: true,
        id: OperationId::new(),
        order: OrderKey::default(),
        name: "Second".into(),
        setup,
        strategy: "helical_finishing".into(),
        tool: Some(second_id),
        selections: Vec::new(),
        boundary: None,
        avoid: Vec::new(),
        check: Vec::new(),
        restriction_options: Default::default(),
        spindle_speed: None,
        material: None,
        // Not about free ends (decision record 0344, OI-1396).
        parameters: BTreeMap::from([
            ("face_free_ends".to_owned(), ParameterValue::Flag(false)),
            ("adaptive_spacing".to_owned(), ParameterValue::Flag(false)),
        ]),
    };
    app.execute(Command::Add {
        item: Item::Operation(op),
        placement: Placement::End,
    })
    .unwrap();
    (first.id, second_id)
}

fn numbers(app: &Application) -> Vec<(String, u32)> {
    tool_number_plan(app.project())
        .into_iter()
        .map(|r| (r.name, r.number))
        .collect()
}

#[test]
fn req_gc_14_the_plan_lists_the_tools_in_order_of_first_use() {
    let (dir, mut app, _) = project("tn-plan");
    two_tools(&mut app, 5, 2);
    assert_eq!(
        numbers(&app),
        [("4 mm ball".to_string(), 5), ("6 mm ball".to_string(), 2)]
    );
    // A tool no operation uses is not in the program.
    let mut spare = app.project().tools()[0].clone();
    spare.id = ToolId::new();
    spare.name = "spare".into();
    spare.controller.number = 9;
    app.execute(Command::Add {
        item: Item::Tool(spare),
        placement: Placement::End,
    })
    .unwrap();
    assert_eq!(numbers(&app).len(), 2);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Tool numbers the export changed are lost unless the project is saved:
/// the warning in Messages lasts while they differ from the saved project,
/// so saving or undoing clears it (decision record 0536 section 8).
#[test]
fn req_gc_14_req_ui_12_changed_tool_numbers_read_as_unsaved_until_saved_or_undone() {
    let (dir, mut app, _) = project("tn-unsaved");
    two_tools(&mut app, 5, 2);
    app.save().unwrap();
    assert!(!app.tool_numbers_unsaved());
    let renumber = |app: &Application| {
        tool_numbering_command(
            app.project(),
            &ToolNumbering::InOrderOfUse { first: 1 },
            None,
        )
        .unwrap()
        .unwrap()
    };
    app.execute(renumber(&app)).unwrap();
    assert!(app.tool_numbers_unsaved());
    assert!(app.undo().unwrap());
    assert!(!app.tool_numbers_unsaved());
    assert!(app.redo().unwrap());
    assert!(app.tool_numbers_unsaved());
    app.save().unwrap();
    assert!(!app.tool_numbers_unsaved());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_14_confirming_keeps_the_numbers_and_auto_follows_operation_order_in_one_undo_step() {
    let (dir, mut app, _) = project("tn-auto");
    two_tools(&mut app, 5, 2);
    assert!(
        tool_numbering_command(app.project(), &ToolNumbering::Keep, None)
            .unwrap()
            .is_none()
    );
    let command = tool_numbering_command(
        app.project(),
        &ToolNumbering::InOrderOfUse { first: 1 },
        None,
    )
    .unwrap()
    .unwrap();
    app.execute(command).unwrap();
    assert_eq!(
        numbers(&app),
        [("4 mm ball".to_string(), 1), ("6 mm ball".to_string(), 2)]
    );
    assert!(app.undo().unwrap());
    assert_eq!(
        numbers(&app),
        [("4 mm ball".to_string(), 5), ("6 mm ball".to_string(), 2)]
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_14_a_number_used_twice_or_out_of_range_is_refused_and_a_swap_is_allowed() {
    let (dir, mut app, _) = project("tn-refuse");
    let (a, b) = two_tools(&mut app, 1, 2);
    let manual = |pairs: Vec<(ToolId, u32)>, max| {
        tool_numbering_command(app.project(), &ToolNumbering::Manual(pairs), max)
    };
    let e = manual(vec![(b, 1)], None).unwrap_err().to_string();
    assert!(
        e.contains("T1") && e.contains("4 mm ball") && e.contains("6 mm ball"),
        "{e}"
    );
    assert!(
        manual(vec![(a, 0)], None)
            .unwrap_err()
            .to_string()
            .contains("start at 1")
    );
    assert!(
        manual(vec![(a, 30)], Some(20))
            .unwrap_err()
            .to_string()
            .contains("largest tool number 20")
    );
    // A swap goes through, as one command.
    let swap = manual(vec![(a, 2), (b, 1)], None).unwrap().unwrap();
    app.execute(swap).unwrap();
    assert_eq!(
        numbers(&app),
        [("4 mm ball".to_string(), 2), ("6 mm ball".to_string(), 1)]
    );
    // An unused tool holding a number a used tool would take is refused.
    let mut spare = app.project().tools()[0].clone();
    spare.id = ToolId::new();
    spare.name = "spare".into();
    spare.controller.number = 7;
    app.execute(Command::Add {
        item: Item::Tool(spare),
        placement: Placement::End,
    })
    .unwrap();
    let e = tool_numbering_command(app.project(), &ToolNumbering::Manual(vec![(a, 7)]), None)
        .unwrap_err()
        .to_string();
    assert!(e.contains("T7") && e.contains("spare"), "{e}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_14_req_gc_07_a_second_post_after_renumbering_is_byte_identical() {
    let (dir, mut app, _) = project("tn-twice");
    two_tools(&mut app, 5, 2);
    let command = tool_numbering_command(
        app.project(),
        &ToolNumbering::InOrderOfUse { first: 1 },
        None,
    )
    .unwrap()
    .unwrap();
    app.execute(command).unwrap();
    app.set_post(Some(PostSelection::Builtin("makera-z1".into())));
    let first = app.regenerate().unwrap().gcode;
    assert!(
        first[0].1.contains("T1 M6") && first[0].1.contains("T2 M6"),
        "{}",
        first[0].1
    );
    app.save().unwrap();
    let mut again = Application::open(&dir, Threads::Exactly(3)).unwrap();
    again.set_post(Some(PostSelection::Builtin("makera-z1".into())));
    assert_eq!(again.regenerate().unwrap().gcode, first);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_14_a_tool_number_outside_the_machines_range_is_refused_when_posting() {
    let (dir, mut app, _) = project("tn-range");
    // The Z1 allows 1 to 1000 (OI-62).
    assert_eq!(app.project().machine().unwrap().max_tool_number, 1000);
    let mut tool = app.project().tools()[0].clone();
    tool.controller.number = 1001;
    app.execute(Command::Replace(Item::Tool(tool))).unwrap();
    app.set_post(Some(PostSelection::Builtin("linuxcnc".into())));
    let e = app.regenerate().unwrap_err().to_string();
    assert!(e.contains("T1001") && e.contains("1 to 1000"), "{e}");
    let command = tool_numbering_command(app.project(), &ToolNumbering::Keep, Some(1000))
        .unwrap_err()
        .to_string();
    assert!(command.contains("largest tool number 1000"), "{command}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_04_a_post_with_a_reversed_b_axis_still_passes_the_gate_checks() {
    // A user post that writes the rotary axis as B with the opposite sign (GC-04): the replay
    // follows the letter and turns the sign back before comparing with the toolpath.
    let (dir, mut app, _) = project("post-reversed");
    let post_dir = dir.join("my-post");
    std::fs::create_dir_all(&post_dir).unwrap();
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/openchuck-post/posts/linuxcnc");
    let manifest = std::fs::read_to_string(source.join("post.toml"))
        .unwrap()
        .replace("a_letter = \"A\"", "a_letter = \"B\"")
        .replace("a_direction = \"same\"", "a_direction = \"reversed\"");
    std::fs::write(post_dir.join("post.toml"), manifest).unwrap();
    std::fs::copy(source.join("main.post"), post_dir.join("main.post")).unwrap();
    app.set_post(Some(PostSelection::Folder(post_dir)));
    let result = app.regenerate().unwrap();
    let (_, text) = &result.gcode[0];
    assert!(
        text.contains(" B-"),
        "the rotary axis is written as B with the reversed sign"
    );
    assert!(!text.contains(" A"), "no A word is written");
    let report = &result.reports[0];
    assert!(
        report.is_clean(),
        "{:?} {:?}",
        report.findings.first(),
        report.comparison
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_11_a_toolpath_that_starts_away_from_a_zero_passes_gate_2() {
    // The first move takes A from where the controller is to the group's
    // start; the IR counts no A travel for it, and the comparison must not
    // either (decision record 0036: found on the lobed reference job).
    let (dir, mut app, op) = project("post-start-angle");
    app.execute(Command::SetParameter {
        operation: op,
        name: "start_angle".into(),
        value: Some(ParameterValue::Number(30.0)),
    })
    .unwrap();
    for post in ["linuxcnc", "makera-z1"] {
        with_post(&mut app, post);
        let result = app.regenerate().unwrap();
        assert_eq!(result.toolpath.groups[0].start.a.0, 30.0);
        let report = &result.reports[0];
        assert!(report.is_clean(), "{post}: {report:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_gc_11_two_operations_with_a_turn_between_them_pass_gate_2() {
    // The explicit connection at the start of the second group turns A in
    // both the IR and G-code; only the program's first
    // move, from wherever the controller is, counts on neither side.
    let (dir, mut app, op) = project("post-two-operations");
    let mut second = app.project().operation(op).unwrap().clone();
    second.id = OperationId::new();
    second.name = "Finish 2".into();
    second
        .parameters
        .insert("start_angle".into(), ParameterValue::Number(100.0));
    app.execute(Command::Add {
        item: Item::Operation(second),
        placement: Placement::End,
    })
    .unwrap();
    for post in ["linuxcnc", "makera-z1"] {
        with_post(&mut app, post);
        let result = app.regenerate().unwrap();
        let groups = &result.toolpath.groups;
        assert_eq!(groups.len(), 2);
        let end = groups[0].segments.last().unwrap().end.a.0;
        assert_eq!(groups[1].start.a.0, end);
        let connection = groups[1].segments.first().unwrap();
        assert_eq!(connection.kind, openchuck_types::ir::MoveKind::Rapid);
        let turn = (connection.end.a.0 - end).abs();
        assert!(
            turn > 1.0 && turn <= 180.0,
            "connection turns {turn} degrees"
        );
        assert!(connection.duration.0 > 0.0);
        let report = &result.reports[0];
        assert!(report.is_clean(), "{post}: {report:?}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The project with its setup's material changed to `material` and the
/// operation given every value cutting data would have given, so only the
/// spindle speed can be missing.
fn without_cutting_data(
    app: &mut Application,
    material: &str,
    spindle: Option<f64>,
) -> OperationId {
    let mut setup = app.project().setups()[0].clone();
    setup.material = Some(material.into());
    app.execute(Command::Replace(Item::Setup(setup))).unwrap();
    let mut op = app.project().operations()[0].clone();
    for (name, value) in [("feed", 240.0), ("plunge_feed", 150.0), ("stepover", 0.8)] {
        op.parameters
            .insert(name.into(), ParameterValue::Number(value));
    }
    op.spindle_speed = spindle.map(SpindleSpeed);
    let id = op.id;
    app.execute(Command::Replace(Item::Operation(op))).unwrap();
    id
}

#[test]
fn req_tl_05_req_gc_14_an_operations_spindle_speed_posts_when_the_tool_has_no_cutting_data() {
    let (dir, mut app, _) = project("post-op-spindle");
    with_post(&mut app, "linuxcnc");
    without_cutting_data(&mut app, "Softwood", Some(9000.0));
    let result = app.regenerate().unwrap();
    let text = &result.gcode[0].1;
    assert!(text.contains("S9000 M3"), "the operation's own speed");
    assert!(!text.contains("S10000"), "not the tool's");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_nfr_12_a_missing_spindle_speed_is_refused_with_what_to_do_and_never_written_without_s() {
    let (dir, mut app, op) = project("post-no-spindle");
    with_post(&mut app, "linuxcnc");
    without_cutting_data(&mut app, "Softwood", None);
    let needs = app.operation_requirements(op);
    assert!(
        needs
            .iter()
            .any(|r| r.field == openchuck_app::requirements::RequirementField::SpindleSpeed),
        "{needs:?}"
    );
    let e = app.regenerate().unwrap_err().to_string();
    assert!(
        e.contains("Finish")
            && e.contains("no spindle speed")
            && e.contains("Enter a spindle speed for this operation")
            && e.contains("\"Softwood\"")
            && e.contains("\"4 mm ball\"")
            && e.contains("tool library"),
        "{e}"
    );
    assert!(!e.contains("names must match exactly"), "{e}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_tl_05_a_material_name_differing_in_case_or_spacing_still_finds_the_cutting_data() {
    let (dir, mut app, op) = project("post-case");
    with_post(&mut app, "linuxcnc");
    let mut setup = app.project().setups()[0].clone();
    setup.material = Some("OAK".into());
    app.execute(Command::Replace(Item::Setup(setup))).unwrap();
    assert!(app.operation_requirements(op).is_empty());
    let result = app.regenerate().unwrap();
    assert!(result.gcode[0].1.contains("S10000 M3"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_tl_05_the_cutting_feed_follows_the_operations_spindle_speed() {
    let (dir, mut app, _) = project("post-feed-follows");
    with_post(&mut app, "linuxcnc");
    let at_tool_speed = app.regenerate().unwrap().gcode[0].1.clone();
    let mut op = app.project().operations()[0].clone();
    op.spindle_speed = Some(SpindleSpeed(5000.0));
    app.execute(Command::Replace(Item::Operation(op))).unwrap();
    let text = app.regenerate().unwrap().gcode[0].1.clone();
    assert!(text.contains("S5000 M3"));
    // The cutting moves (those that move X) halve; the plunge feed does not.
    let cutting_feeds = |gcode: &str| -> Vec<f64> {
        gcode
            .lines()
            .filter(|l| l.starts_with('X'))
            .filter_map(|l| l.rsplit_once('F'))
            .filter_map(|(_, f)| f.trim().parse().ok())
            .collect()
    };
    let (before, after) = (cutting_feeds(&at_tool_speed), cutting_feeds(&text));
    assert!(!before.is_empty() && before.len() == after.len());
    // A feed the machine's limit holds down stays; the rest halve.
    let mut halved = 0;
    for (b, a) in before.iter().zip(&after) {
        assert!(
            *a <= *b + 0.06,
            "a slower spindle never feeds faster: {b} -> {a}"
        );
        if (a - b / 2.0).abs() <= 0.06 {
            halved += 1;
        }
    }
    assert!(halved > 0, "half the speed, half the feed");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Gives the project's machine copy the spindle speed range `min` to `max`.
fn spindle_range(app: &mut Application, min: Option<f64>, max: Option<f64>) {
    let mut machine = app.project().machine().unwrap().clone();
    machine.min_spindle_rpm = min.map(SpindleSpeed);
    machine.max_spindle_rpm = max.map(SpindleSpeed);
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
}

/// A speed outside the machine's spindle speed range, from the operation or
/// from the tool's cutting data, blocks Post and export with what to do; a
/// speed inside it posts as before, and a profile with no range checks
/// nothing (decision 0231; OI-754; NFR-12).
#[test]
fn req_gc_14_req_nfr_12_a_spindle_speed_outside_the_machines_range_is_refused() {
    use openchuck_app::requirements::RequirementField;
    let (dir, mut app, op) = project("post-spindle-range");
    with_post(&mut app, "linuxcnc");
    let before = app.regenerate().unwrap().gcode[0].1.clone();
    // The tool's data gives 10000 rpm.
    spindle_range(&mut app, None, Some(8000.0));
    let needs = app.operation_requirements(op);
    assert!(
        needs
            .iter()
            .any(|r| r.field == RequirementField::SpindleSpeed),
        "{needs:?}"
    );
    let e = app.regenerate().unwrap_err().to_string();
    for part in [
        "\"Finish\"",
        "10000 rpm",
        "above",
        "highest spindle speed, 8000 rpm",
        "Lower the spindle speed",
    ] {
        assert!(e.contains(part), "{part}: {e}");
    }
    // The operation's own speed, inside the range, posts.
    let mut o = app.project().operation(op).unwrap().clone();
    o.spindle_speed = Some(SpindleSpeed(7000.0));
    app.execute(Command::Replace(Item::Operation(o.clone())))
        .unwrap();
    assert!(app.operation_requirements(op).is_empty());
    assert!(app.regenerate().unwrap().gcode[0].1.contains("S7000 M3"));
    // Below the lowest speed.
    spindle_range(&mut app, Some(7500.0), Some(12000.0));
    let e = app.regenerate().unwrap_err().to_string();
    assert!(
        e.contains("below") && e.contains("Raise the spindle speed"),
        "{e}"
    );
    // No range: as before, byte for byte.
    o.spindle_speed = None;
    app.execute(Command::Replace(Item::Operation(o))).unwrap();
    spindle_range(&mut app, None, None);
    assert_eq!(app.regenerate().unwrap().gcode[0].1, before);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_07_req_op_11_ramp_option_off_posts_identical_bytes() {
    let (dir, mut app, op) = project("ramp-off-identity");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation
        .parameters
        .insert("entry".into(), ParameterValue::Text("ramp".into()));
    operation
        .parameters
        .insert("ramp_angle".into(), ParameterValue::Number(45.0));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    for post in ["makera-z1", "linuxcnc"] {
        with_post(&mut app, post);
        app.execute(Command::SetParameter {
            operation: op,
            name: "ramp_back_and_forth".into(),
            value: None,
        })
        .unwrap();
        let absent = app.regenerate().unwrap();
        app.execute(Command::SetParameter {
            operation: op,
            name: "ramp_back_and_forth".into(),
            value: Some(ParameterValue::Flag(false)),
        })
        .unwrap();
        let off = app.regenerate().unwrap();
        assert_eq!(absent.toolpath, off.toolpath);
        assert_eq!(absent.gcode, off.gcode, "{post}");
        assert!(
            off.reports.iter().all(|r| r.is_clean()),
            "{:?}",
            off.reports
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// A ramp that follows the toolpath (decision 0543) posts cleanly on both
/// posts, and the same at 1, 2 and N threads (GC-07, NFR-06).
#[test]
fn req_op_11_req_gc_07_req_nfr_06_a_ramp_that_follows_the_toolpath_posts_from_application() {
    let (dir, mut app, op) = project("follow-ramp-post");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation
        .parameters
        .insert("entry".into(), ParameterValue::Text("ramp".into()));
    operation
        .parameters
        .insert("ramp_angle".into(), ParameterValue::Number(15.0));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    for post in ["makera-z1", "linuxcnc"] {
        with_post(&mut app, post);
        let run = app.regenerate().unwrap();
        assert!(
            run.toolpath
                .groups
                .iter()
                .flat_map(|g| &g.segments)
                .filter(|s| s.kind == openchuck_types::ir::MoveKind::LeadIn)
                .count()
                > 2
        );
        assert!(
            run.reports.iter().all(|r| r.is_clean()),
            "{:?}",
            run.reports
        );
    }
    app.save().unwrap();
    for count in [
        1,
        2,
        std::thread::available_parallelism().map_or(4, usize::from),
    ] {
        let mut fresh = Application::open(&dir, Threads::Exactly(count)).unwrap();
        for post in ["makera-z1", "linuxcnc"] {
            with_post(&mut app, post);
            with_post(&mut fresh, post);
            let expected = app.regenerate().unwrap();
            let actual = fresh.regenerate().unwrap();
            assert_eq!(expected.toolpath, actual.toolpath);
            assert_eq!(expected.gcode, actual.gcode);
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Indexed roughing's ramps follow its passes through the shared entry
/// (decision 0543).
#[test]
fn req_op_03_req_op_11_indexed_roughing_ramps_follow_its_passes() {
    let (dir, mut app, op) = project("roughing-follow-ramp");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "rotary_roughing".into();
    operation.parameters.remove("face_free_ends");
    // Not about adaptive spacing, which a new operation of the indexed form
    // has on (decision record 0239; OI-1453).
    operation
        .parameters
        .insert("adaptive_spacing".into(), ParameterValue::Flag(false));
    operation
        .parameters
        .insert("form".into(), ParameterValue::Text("indexed".into()));
    operation
        .parameters
        .insert("index_angle".into(), ParameterValue::Number(180.0));
    operation
        .parameters
        .insert("stepover".into(), ParameterValue::Number(5.0));
    operation
        .parameters
        .insert("entry".into(), ParameterValue::Text("ramp".into()));
    operation
        .parameters
        .insert("ramp_angle".into(), ParameterValue::Number(15.0));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    with_post(&mut app, "linuxcnc");
    let run = app.regenerate().unwrap();
    assert!(
        run.toolpath
            .groups
            .iter()
            .flat_map(|g| &g.segments)
            .filter(|s| s.kind == openchuck_types::ir::MoveKind::LeadIn)
            .count()
            > 2
    );
    assert!(
        run.reports.iter().all(|r| r.is_clean()),
        "{:?}",
        run.reports
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// Every ramp follows the toolpath (decision 0543 D1): a saved Back-and-forth
/// ramp setting still opens, is shown as inactive, and changes nothing, with
/// Entry set to Ramp or not.
#[test]
fn req_op_11_req_ui_07_the_back_and_forth_flag_is_inactive_and_changes_no_output() {
    let (dir, mut app, op) = project("inactive-ramp-option");
    with_post(&mut app, "linuxcnc");
    let form = app.parameter_form(op).unwrap();
    assert!(
        form.fields.iter().all(|f| f.name != "ramp_back_and_forth"),
        "the flag is not shown when it is off"
    );
    app.execute(Command::SetParameter {
        operation: op,
        name: "entry".into(),
        value: Some(ParameterValue::Text("ramp".into())),
    })
    .unwrap();
    let expected = app.regenerate().unwrap();
    app.execute(Command::SetParameter {
        operation: op,
        name: "ramp_back_and_forth".into(),
        value: Some(ParameterValue::Flag(true)),
    })
    .unwrap();
    let form = app.parameter_form(op).unwrap();
    let field = form
        .fields
        .iter()
        .find(|f| f.name == "ramp_back_and_forth")
        .unwrap();
    assert!(field.label.contains("inactive"), "{}", field.label);
    let actual = app.regenerate().unwrap();
    assert_eq!(expected.toolpath, actual.toolpath);
    assert_eq!(expected.gcode, actual.gcode);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_tl_07_req_gc_07_req_ui_08_cleanup_preserves_output_and_current_results() {
    use openchuck_app::tool_library::{remove_unused_tools, unused_project_tools};
    let (dir, mut app, op) = project("cleanup-output");
    let mut unused = app.project().tools()[0].clone();
    unused.id = ToolId::new();
    unused.name = "Unused copy".into();
    unused.controller.number = 12;
    let unused_id = unused.id;
    app.execute(Command::Add {
        item: Item::Tool(unused),
        placement: Placement::End,
    })
    .unwrap();
    with_post(&mut app, "makera-z1");
    let run = app.regenerate().unwrap();
    assert!(app.export_checks(Some(&run), None, None).can_write());
    app.save().unwrap();
    assert!(!app.is_modified());
    let reviewed = unused_project_tools(app.project());
    app.execute(
        remove_unused_tools(app.project(), &reviewed, &[unused_id])
            .unwrap()
            .unwrap(),
    )
    .unwrap();
    assert!(app.is_modified());
    assert!(app.export_checks(Some(&run), None, None).can_write());
    assert!(openchuck_app::run_is_current(app.project(), &run));
    assert!(openchuck_app::simulation_out_of_date(app.project(), &run).is_none());
    let after = app.regenerate().unwrap();
    assert_eq!(after.gcode, run.gcode);
    assert_eq!(after.reused, [op]);
    assert!(after.generated.is_empty());
    app.undo().unwrap();
    assert!(app.export_checks(Some(&run), None, None).can_write());
    assert_eq!(app.regenerate().unwrap().gcode, run.gcode);
    std::fs::remove_dir_all(dir).unwrap();
}

/// GC-17 reporting leaves motion alone and carries the effective controller
/// settings and cost into the same-run HTML/PDF setup sheets.
#[test]
fn req_gc_17_req_gc_12_report_preserves_output_and_explains_short_blocks() {
    use openchuck_types::machine::ShortBlockMode;
    let (dir, mut app, _) = project("short-block-report");
    with_post(&mut app, "makera-z1");
    let off = app.regenerate().unwrap();
    let mut machine = app.project().machine().unwrap().clone();
    machine.min_block_ms = 500.0;
    machine.block_window = 1;
    machine.short_block_mode = ShortBlockMode::Report;
    machine.provenance.insert(
        openchuck_types::machine::ProfileField::MinBlockMs,
        openchuck_types::machine::Provenance {
            state: openchuck_types::machine::Confirmation::Unconfirmed,
            source: "Fixture calibration, firmware test".into(),
        },
    );
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    let reported = app.regenerate().unwrap();
    assert_eq!(reported.toolpath, off.toolpath);
    assert_eq!(reported.gcode, off.gcode);
    assert!(!reported.short_blocks.is_empty());
    assert!(
        reported
            .short_blocks
            .iter()
            .any(|r| r.affected_windows > 0 && r.added_seconds > 0.0)
    );
    // Left in the program (Report), a warning of the run (decision 0536
    // step 2).
    assert!(
        reported
            .warnings
            .iter()
            .any(|n| n.starts_with("Short blocks (operation '") && n.contains("500"))
    );
    let checks = app.export_checks(Some(&reported), Some(&reported), None);
    assert!(
        checks
            .checks
            .iter()
            .any(|c| c.text.starts_with("Short blocks (operation '"))
    );
    // In Messages too, as a warning that marks the operation and shows the
    // post's short block setting (decision record 0536, the owner's answer
    // (e); OI-373).
    let overview = app.overview(None, &openchuck_app::JobLog::default());
    let message = overview
        .messages
        .iter()
        .find(|m| m.text.starts_with("Short blocks (operation '"))
        .unwrap_or_else(|| panic!("{:?}", overview.messages));
    assert_eq!(message.severity, openchuck_app::overview::Severity::Warning);
    let Some(openchuck_app::overview::ItemRef::Operation(op)) = message.source else {
        panic!("{message:?}");
    };
    assert_eq!(
        overview.items[&openchuck_app::overview::ItemRef::Operation(op)].state,
        openchuck_app::overview::ItemState::Warning
    );
    assert_eq!(
        message.action,
        Some(openchuck_app::overview::MessageAction::ShowSetting(
            openchuck_app::overview::SettingRef::setup_machine(app.project().setups()[0].id)
        ))
    );
    let sheet = app.setup_sheet_for_run(&reported);
    let html = sheet.to_html();
    let pdf = String::from_utf8(sheet.to_pdf()).unwrap();
    // Both the per-operation result and the effective settings use the
    // singular controller-window unit (CodeRabbit, GC-17/GC-12).
    for text in [&html, &pdf] {
        // PDF escapes parentheses in its text stream; the visible unit is shared.
        assert_eq!(text.matches("1 block").count(), 2);
        assert!(!text.contains("1 blocks"));
    }
    for text in [
        "Short blocks",
        "500",
        "machine profile",
        "Report",
        "Worst window",
        "Added time",
        "Fixture calibration, firmware test",
    ] {
        assert!(html.contains(text), "missing {text}: {html}");
        assert!(pdf.contains(text), "missing {text} in PDF");
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// Gate 2 must compare the slowed durations, retaining its normal timing
/// tolerance instead of treating an intentional slowdown as a mismatch.
#[test]
fn req_gc_17_req_gc_11_slow_down_replays_and_reports_adjusted_time() {
    use openchuck_types::machine::ShortBlockMode;
    let (dir, mut app, _) = project("short-block-slowdown");
    with_post(&mut app, "makera-z1");
    let off = app.regenerate().unwrap();
    let mut machine = app.project().machine().unwrap().clone();
    machine.min_block_ms = 500.0;
    machine.block_window = 1;
    machine.short_block_mode = ShortBlockMode::SlowDown;
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    let slowed = app.regenerate().unwrap();
    assert_eq!(
        slowed.toolpath, off.toolpath,
        "the canonical geometry and strategy time stay intact"
    );
    assert_ne!(slowed.gcode, off.gcode);
    assert!(
        slowed.reports.iter().all(|r| r.is_clean()),
        "{:?}",
        slowed.reports
    );
    let adjusted = slowed.posted_toolpath.as_ref().unwrap();
    assert!(adjusted.total_duration().0 > off.toolpath.total_duration().0);
    let comparison = slowed.reports[0].comparison.as_ref().unwrap();
    assert!(
        (comparison.ir_cut_seconds - comparison.gcode_cut_seconds).abs()
            / comparison.ir_cut_seconds
            < 0.01
    );
    let planned = app
        .planned_files(
            &slowed,
            &PostSelection::parse("makera-z1"),
            app.output_grouping(),
        )
        .unwrap();
    assert!(planned[0].programmed_seconds > off.toolpath.total_duration().0);
    // Previewing a post which explicitly disables management must recompute
    // its time, rather than reuse the first post's slowdown cost.
    let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openchuck-post/posts/makera-z1");
    let disabled = dir.join("disabled-preview-post");
    std::fs::create_dir_all(&disabled).unwrap();
    std::fs::copy(original.join("main.post"), disabled.join("main.post")).unwrap();
    let manifest = std::fs::read_to_string(original.join("post.toml")).unwrap();
    std::fs::write(
        disabled.join("post.toml"),
        manifest.replace("[options]", "[options]\nshort_block_mode = \"off\""),
    )
    .unwrap();
    let preview = app
        .planned_files(
            &slowed,
            &PostSelection::Folder(disabled),
            app.output_grouping(),
        )
        .unwrap();
    assert!((preview[0].programmed_seconds - off.toolpath.total_duration().0).abs() < 1e-6);
    assert!(
        app.setup_sheet_for_run(&slowed)
            .to_html()
            .contains("Slow down")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_17_disabled_post_override_is_visible_in_same_run_sheets() {
    use openchuck_types::machine::ShortBlockMode;
    let (dir, mut app, _) = project("short-block-disabled");
    let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openchuck-post/posts/makera-z1");
    let custom = dir.join("custom-post");
    std::fs::create_dir_all(&custom).unwrap();
    std::fs::copy(original.join("main.post"), custom.join("main.post")).unwrap();
    let manifest = std::fs::read_to_string(original.join("post.toml")).unwrap();
    let mut machine = app.project().machine().unwrap().clone();
    machine.min_block_ms = 500.0;
    machine.block_window = 32;
    machine.short_block_mode = ShortBlockMode::Report;
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    app.set_post(Some(PostSelection::Folder(custom.clone())));
    for override_text in [
        "short_block_mode = \"off\"",
        "short_block_mode = \"slow_down\"\nmin_block_ms = 0",
    ] {
        std::fs::write(
            custom.join("post.toml"),
            manifest.replace("[options]", &format!("[options]\n{override_text}")),
        )
        .unwrap();
        let run = app.regenerate().unwrap();
        assert!(run.short_blocks.is_empty());
        let (settings, sources) = run.effective_short_blocks.unwrap();
        assert_eq!(sources.mode, openchuck_post::SettingSource::Post);
        assert!(settings.mode == ShortBlockMode::Off || settings.min_block_ms == 0.0);
        let sheet = app.setup_sheet_for_run(&run);
        for text in [
            "Short-block settings",
            "post override",
            "Off; no slowdown applied",
            "32 blocks",
        ] {
            assert!(sheet.to_html().contains(text), "{text}");
            assert!(
                String::from_utf8(sheet.to_pdf()).unwrap().contains(text),
                "{text}"
            );
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_gc_17_req_gc_11_slowdown_with_max_feed_keeps_the_timing_gate() {
    use openchuck_types::machine::ShortBlockMode;
    let (dir, mut app, _) = project("short-block-clamped-gate");
    let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openchuck-post/posts/makera-z1");
    let custom = dir.join("custom-post");
    std::fs::create_dir_all(&custom).unwrap();
    let template = std::fs::read_to_string(original.join("main.post")).unwrap();
    std::fs::write(custom.join("main.post"), &template).unwrap();
    let manifest = std::fs::read_to_string(original.join("post.toml")).unwrap();
    std::fs::write(
        custom.join("post.toml"),
        manifest.replace("[options]", "[options]\nmax_feed = 10"),
    )
    .unwrap();
    let mut machine = app.project().machine().unwrap().clone();
    machine.min_block_ms = 500.0;
    machine.block_window = 1;
    machine.short_block_mode = ShortBlockMode::SlowDown;
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    app.set_post(Some(PostSelection::Folder(custom.clone())));
    let correct = app.regenerate().unwrap();
    assert!(
        correct.notes.iter().any(|n| n.contains("maximum feed")),
        "clamping is exercised"
    );
    assert!(
        correct.reports.iter().all(|r| r.is_clean()),
        "{:?}",
        correct.reports
    );
    // A faulty user template doubles each feed. Geometry remains identical;
    // the independent timing check must catch it despite max-feed clamping.
    let faulty = template.replace("it.feed.value|feed", "(it.feed.value * 2)|feed");
    assert_ne!(faulty, template);
    std::fs::write(custom.join("main.post"), faulty).unwrap();
    let wrong = app.regenerate().unwrap();
    assert!(
        wrong.reports.iter().any(|r| r.comparison.is_err()),
        "{:?}",
        wrong.reports
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// GC-08 (issue #703, decision 0656, OI-933): a post's `max_line_length` is checked on every
/// file before it is written; a longer line is a finding that names the line, so the file
/// fails its checks (which blocks export); comments are wrapped to fit, so the finding is a
/// command line. Within the limit the file stays clean.
#[test]
fn req_gc_08_a_line_longer_than_the_posts_limit_fails_the_files_checks() {
    let (dir, mut app, _) = project("post-line-length");
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/openchuck-post/posts/linuxcnc");
    let template = std::fs::read_to_string(source.join("main.post")).unwrap();
    let manifest = std::fs::read_to_string(source.join("post.toml")).unwrap();
    for (limit, clean) in [(4096, true), (20, false)] {
        let post_dir = dir.join(format!("post-{limit}"));
        std::fs::create_dir_all(&post_dir).unwrap();
        let edited = manifest.replace(
            "max_line_length = 255",
            &format!("max_line_length = {limit}"),
        );
        assert_ne!(edited, manifest);
        std::fs::write(post_dir.join("post.toml"), edited).unwrap();
        std::fs::write(post_dir.join("main.post"), &template).unwrap();
        app.set_post(Some(PostSelection::Folder(post_dir)));
        let result = app.regenerate().unwrap();
        let (_, text) = &result.gcode[0];
        let report = &result.reports[0];
        assert_eq!(report.is_clean(), clean, "{limit}: {:?}", report.findings);
        if !clean {
            let (n, longest) = text
                .lines()
                .enumerate()
                .find(|(_, l)| l.len() > 20)
                .unwrap();
            assert_eq!(
                report.findings[0],
                format!(
                    "line {}: the line has {} characters; the post allows at most 20",
                    n + 1,
                    longest.len()
                )
            );
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

/// NFR-07 and GC-10 (issue #851; decision 0681, the owner's addition of 23 Nov 2026): when
/// the post writes `_` in front of text from the project, because the text would have started
/// a comment the controller acts on, the run warns once per source, naming the field, its
/// text as written (escaped and shortened), the opening it matched and the post, so a command
/// put into a shared project or tool library can be seen. The G-code changes only by the mark;
/// the Makera Z1 post lists no openings, so it neither changes nor warns.
#[test]
fn req_gc_10_req_nfr_07_a_guarded_name_is_a_warning_naming_its_source() {
    let (dir, mut app, op) = project("guarded-names");
    app.execute(Command::RenameProject("MSG,direct title".into()))
        .unwrap();
    let guard_warnings = |result: &openchuck_app::Regeneration| -> Vec<String> {
        result
            .warnings
            .iter()
            .filter(|w| w.contains("wrote \"_\""))
            .cloned()
            .collect()
    };
    with_post(&mut app, "linuxcnc");
    let result = app.regenerate().unwrap();
    assert!(
        result.gcode[0]
            .1
            .starts_with("(_MSG,direct title - Setup 1)\n"),
        "{}",
        result.gcode[0].1
    );
    assert_eq!(
        guard_warnings(&result),
        [
            "setup 'Setup 1': the project name \"MSG,direct title\" would start a comment with \
          \"MSG,\", which the controller of the post 'LinuxCNC verification' acts on, so the \
          post wrote \"_\" in front of it; check where this text came from"
        ]
    );
    with_post(&mut app, "makera-z1");
    let result = app.regenerate().unwrap();
    assert!(
        result.gcode[0]
            .1
            .starts_with("(MSG,direct title - Setup 1)\n")
    );
    assert!(guard_warnings(&result).is_empty());

    // Names inside a wrapped operation comment, from a post folder with a limit of 20.
    let mut operation = app
        .project()
        .operations()
        .iter()
        .find(|o| o.id == op)
        .unwrap()
        .clone();
    operation.name = "rough logopen,f".into();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let mut tool = app.project().tools()[0].clone();
    tool.name = "PY,abcdefghijklmnopq\u{1b}[31m and on and on and on and on and on".into();
    app.execute(Command::Replace(Item::Tool(tool))).unwrap();
    let source =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../crates/openchuck-post/posts/linuxcnc");
    let post_dir = dir.join("post-20");
    std::fs::create_dir_all(&post_dir).unwrap();
    std::fs::write(
        post_dir.join("post.toml"),
        std::fs::read_to_string(source.join("post.toml"))
            .unwrap()
            .replace("max_line_length = 255", "max_line_length = 20"),
    )
    .unwrap();
    std::fs::copy(source.join("main.post"), post_dir.join("main.post")).unwrap();
    app.set_post(Some(PostSelection::Folder(post_dir)));
    let result = app.regenerate().unwrap();
    let warned = guard_warnings(&result);
    assert_eq!(warned.len(), 3, "{warned:#?}");
    assert!(warned[0].contains("the project name \"MSG,direct title\""));
    assert!(warned[1].contains("the operation name \"rough logopen,f\""));
    assert!(warned[1].contains("with \"LOGOPEN,\""));
    // The tool's text is escaped and cut at 48 characters, so it cannot write to the terminal.
    assert!(
        warned[2].contains(
            "the name of tool T1 \"PY,abcdefghijklmnopq\\u{1b}[31m and on and on and on a...\""
        ),
        "{}",
        warned[2]
    );
    assert!(!warned.iter().any(|w| w.contains('\u{1b}')));
    assert_eq!(result.warnings, app.regenerate().unwrap().warnings, "GC-07");
    std::fs::remove_dir_all(dir).unwrap();
}

/// NFR-07 (issue #851, CodeRabbit on #857): the guarded-name warning is said once per setup,
/// field and text in a run, even when the run writes a file per operation; and the setup name
/// in its prefix is escaped like the quoted text, so a setup name from a shared project cannot
/// write to a terminal.
#[test]
fn req_nfr_07_a_guarded_name_warns_once_per_run_with_the_setup_name_escaped() {
    let (dir, mut app, op) = project("guarded-once");
    app.execute(Command::RenameProject("MSG,x".into())).unwrap();
    let mut setup = app.project().setups()[0].clone();
    setup.name = "Set\u{1b}[2Jup".into();
    app.execute(Command::Replace(Item::Setup(setup))).unwrap();
    let mut second = app
        .project()
        .operations()
        .iter()
        .find(|o| o.id == op)
        .unwrap()
        .clone();
    second.id = OperationId::new();
    second.name = "Finish again".into();
    app.execute(Command::Add {
        item: Item::Operation(second),
        placement: Placement::End,
    })
    .unwrap();
    with_post(&mut app, "linuxcnc");
    app.set_output_grouping(openchuck_app::OutputGrouping::Operation);
    let result = app.regenerate().unwrap();
    assert_eq!(result.gcode.len(), 2, "a file per operation");
    let warned: Vec<&String> = result
        .warnings
        .iter()
        .filter(|w| w.contains("wrote \"_\""))
        .collect();
    assert_eq!(warned.len(), 1, "{warned:#?}");
    assert!(
        warned[0].starts_with("setup 'Set\\u{1b}[2Jup': the project name \"MSG,x\""),
        "{}",
        warned[0]
    );
    assert!(!warned[0].contains('\u{1b}'));
    std::fs::remove_dir_all(dir).unwrap();
}

/// Issue #698 (OI-2022): generating again with nothing changed reuses the
/// posted files instead of posting the whole program again, and posts again
/// after any change the files depend on: the project (a name the program
/// writes), the post, a post folder's files on disk and the grouping. The
/// bytes are those a fresh application posts (GC-07, NFR-04).
#[test]
fn req_gc_07_req_nfr_04_posting_again_with_nothing_changed_reuses_the_posted_files() {
    use openchuck_app::OutputGrouping;
    let (dir, mut app, op) = project("post-reuse");
    with_post(&mut app, "makera-z1");
    let first = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 1);

    // Nothing changed: the same files, reports, notes and posted toolpath,
    // and no post.
    let again = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 1, "the posted files were reused");
    assert_eq!(again.gcode, first.gcode);
    assert_eq!(again.reports, first.reports);
    assert_eq!(again.notes, first.notes);
    assert_eq!(again.warnings, first.warnings);
    assert_eq!(again.posted_toolpath, first.posted_toolpath);
    assert_eq!(again.posted_file_seconds, first.posted_file_seconds);

    // Another grouping posts again.
    app.set_output_grouping(OutputGrouping::Operation);
    let by_operation = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 2);
    assert_ne!(by_operation.gcode[0].0, first.gcode[0].0);
    app.set_output_grouping(OutputGrouping::Setup);

    // A name the program writes posts again, and the program says it.
    let mut renamed = app.project().operation(op).unwrap().clone();
    renamed.name = "Finish renamed".into();
    app.execute(Command::Replace(Item::Operation(renamed)))
        .unwrap();
    let after_rename = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 3);
    assert!(after_rename.gcode[0].1.contains("Finish renamed"));
    assert_eq!(app.regenerate().unwrap().gcode, after_rename.gcode);
    assert_eq!(app.posts_made(), 3);

    // Another post posts again.
    with_post(&mut app, "linuxcnc");
    let linuxcnc = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 4);
    assert!(linuxcnc.gcode[0].0.ends_with(".ngc"));

    // A post folder edited on disk posts again with the new files.
    let custom = dir.join("custom-post");
    std::fs::create_dir(&custom).unwrap();
    let builtin = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openchuck-post/posts/makera-z1");
    std::fs::copy(builtin.join("post.toml"), custom.join("post.toml")).unwrap();
    let template = std::fs::read_to_string(builtin.join("main.post")).unwrap();
    std::fs::write(custom.join("main.post"), &template).unwrap();
    app.set_post(Some(PostSelection::Folder(custom.clone())));
    let folder = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 5);
    std::fs::write(custom.join("main.post"), format!("{template}\n(edited)\n")).unwrap();
    let edited = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 6);
    assert_ne!(edited.gcode, folder.gcode);
    assert!(edited.gcode[0].1.contains("(edited)"));

    // The bytes reused are those a fresh application posts.
    with_post(&mut app, "makera-z1");
    let reused = app.regenerate().unwrap().gcode;
    let reused_again = app.regenerate().unwrap().gcode;
    assert_eq!(reused_again, reused);
    app.save().unwrap();
    let mut fresh = Application::open(&dir, Threads::Exactly(1)).unwrap();
    with_post(&mut fresh, "makera-z1");
    assert_eq!(fresh.regenerate().unwrap().gcode, reused_again);
    std::fs::remove_dir_all(dir).unwrap();
}

/// Issue #698: reused posted files hold nothing dated. The G-code carries no
/// clock time (GC-07); the setup sheet's generation time and a `{date}` file
/// name are read from the clock when the sheet and the names are made, so a
/// run that reuses the posted files still shows the time of that run
/// (GC-12, NFR-12).
#[test]
fn req_gc_07_req_gc_12_a_reused_post_takes_the_new_time_for_the_sheet_and_names() {
    use std::time::{Duration, UNIX_EPOCH};
    let (dir, mut app, _) = project("post-reuse-time");
    with_post(&mut app, "makera-z1");
    app.set_file_name_templates(openchuck_app::output_names::FileNameTemplates {
        gcode: "{date}-{n}-{contents}".into(),
        setup_sheet: "{project}-sheet-{date}".into(),
    });
    let day = Duration::from_secs(24 * 3600);
    let first_time = UNIX_EPOCH + Duration::from_secs(1_792_575_005);
    app.set_clock(Box::new(openchuck_app::FixedClock(first_time)));
    let first = app.regenerate().unwrap();
    let generated = |sheet: openchuck_app::SetupSheet| {
        sheet
            .sections
            .into_iter()
            .find_map(|section| match section.body {
                openchuck_app::SheetBody::Facts(facts) => facts
                    .into_iter()
                    .find(|(label, _)| label == "Generated")
                    .map(|(_, value)| value),
                _ => None,
            })
            .unwrap()
    };
    let first_sheet = generated(app.setup_sheet_for_run(&first));
    let first_names = app.output_files(&first).unwrap();

    // Two days later, nothing changed: the posted files are reused ...
    app.set_clock(Box::new(openchuck_app::FixedClock(first_time + 2 * day)));
    let again = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 1, "the posted files were reused");
    assert_eq!(again.gcode, first.gcode, "the G-code holds no clock time");
    // ... and the sheet and the names take the new time.
    let again_sheet = generated(app.setup_sheet_for_run(&again));
    let again_names = app.output_files(&again).unwrap();
    assert_ne!(again_sheet, first_sheet);
    assert!(again_sheet.starts_with("2026-10-"), "{again_sheet}");
    assert_ne!(again_names.programs[0].name, first_names.programs[0].name);
    assert!(
        again_names.programs[0].name.starts_with(&again_sheet[..10]),
        "{}",
        again_names.programs[0].name
    );
    assert_ne!(again_names.setup_sheet, first_names.setup_sheet);
    std::fs::remove_dir_all(dir).unwrap();
}

/// "Regenerate all" (decision 0711) posts again rather than take the files
/// kept for the same keys (decision 0710): a toolpath it made differently
/// under the same key must not get the files posted from the old one. The
/// files it posts are kept, so the next run with nothing changed reuses them.
#[test]
fn req_gc_07_req_ui_09_regenerate_all_posts_again_and_keeps_what_it_posted() {
    let (dir, mut app, _) = project("post-regenerate-all");
    with_post(&mut app, "makera-z1");
    let first = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 1);
    let all = app.start_regenerate_all().wait().unwrap();
    assert_eq!(app.posts_made(), 2, "regenerate all posted again");
    assert_eq!(all.gcode, first.gcode, "nothing was missed: the same bytes");
    let again = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), 2, "what it posted is reused");
    assert_eq!(again.gcode, first.gcode);
    let _ = std::fs::remove_dir_all(dir);
}

/// SIM-13, SIM-08: on a project run the operation's programmed time is the
/// sum of its moves' durations, the figure playback and the setup sheet use;
/// an operation the run holds no moves of has no summary.
#[test]
fn req_sim_13_req_sim_08_programmed_time_is_the_playback_and_setup_sheet_figure() {
    let (dir, app, op) = project("summary-run");
    let run = app.regenerate().unwrap();
    let summary = run
        .operation_summary(op)
        .expect("the operation was generated");
    let seconds: f64 = run
        .toolpath
        .groups
        .iter()
        .flat_map(|g| &g.segments)
        .map(|s| s.duration.0)
        .sum();
    assert!(seconds > 0.0);
    assert!((summary.programmed_seconds - seconds).abs() < 1e-9);
    let moves: usize = run.toolpath.groups.iter().map(|g| g.segments.len()).sum();
    assert_eq!(summary.moves, moves);
    assert!(summary.cut_length_mm > 0.0);
    assert!(run.operation_summary(OperationId::new()).is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

/// SIM-08, SET-08, GC-06: with a tool-change time and a rotary acceleration
/// in the machine profile, an operation's estimated time is its programmed
/// time, plus the tool change its program starts with, plus the time the A
/// axis loses to its acceleration, worked out group by group as the rule of
/// `openchuck_types::timing` gives it; each operation comment in the G-code
/// gives its group's estimate, and the moves are unchanged. Without those
/// values the estimate is the programmed time.
#[test]
fn req_sim_08_req_set_08_req_gc_06_the_estimate_adds_the_profiles_values() {
    use openchuck_types::timing::{TimeLimits, group_time};
    use openchuck_types::units::{RotaryAcceleration, Seconds};
    let (dir, mut app, op) = project("estimate-run");
    with_post(&mut app, "linuxcnc");
    let plain = app.regenerate().unwrap();
    let base = plain.operation_summary(op).unwrap();
    assert_eq!(base.estimated_seconds, base.programmed_seconds);

    let mut machine = MachineProfile::example_x_rotary();
    machine.tool_change_time = Some(Seconds(30.0));
    machine.max_rotary_acceleration = Some(RotaryAcceleration(100.0));
    app.execute(Command::SetMachine(Some(Box::new(machine.clone()))))
        .unwrap();
    let run = app.regenerate().unwrap();
    let limits = TimeLimits::of(&machine);
    let mut expected = 0.0;
    let mut comments = Vec::new();
    let mut tool = None;
    for group in &run.toolpath.groups {
        let changes = tool != Some(group.tags.tool.clone());
        tool = Some(group.tags.tool.clone());
        let time = group_time(group, &limits, changes);
        expected += time.total();
        comments.push(format!("about {:.0} s", time.total()));
    }
    let summary = run.operation_summary(op).unwrap();
    assert!((summary.estimated_seconds - expected).abs() < 1e-9);
    assert!(summary.estimated_seconds >= summary.programmed_seconds + 30.0);
    assert!((summary.programmed_seconds - base.programmed_seconds).abs() < 1e-9);
    assert_eq!(run.machining_estimate().tool_changes(), 1);
    let (_, gcode) = &run.gcode[0];
    let mut from = 0;
    for comment in &comments {
        let at = gcode[from..]
            .find(comment.as_str())
            .unwrap_or_else(|| panic!("{comment} not in order in {gcode}"));
        from += at + comment.len();
    }
    // The values change only the comments.
    let moves = |text: &str| -> Vec<String> {
        text.lines()
            .filter(|l| !l.contains('('))
            .map(str::to_owned)
            .collect()
    };
    assert_eq!(moves(gcode), moves(&plain.gcode[0].1));
    std::fs::remove_dir_all(dir).unwrap();
}
