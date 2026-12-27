// SPDX-License-Identifier: AGPL-3.0-or-later
//! Operations through the application: mapping the project to the pathing
//! library, regeneration and its errors (OP-01, OP-11, OP-16; decision
//! record 0018 items 7 and 10).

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
use std::sync::Arc;

use openchuck_app::model::TransformStep;
use openchuck_app::operation::parameter_values;
use openchuck_app::project::id::{OperationId, SetupId, ToolId};
use openchuck_app::project::{
    Item, Operation, OrderKey, ParameterValue, Placement, Setup, ToolSnapshot,
};
use openchuck_app::setup::{MachineProfile, Millimetres, Stock};
use openchuck_app::{AppError, Application, Command, Threads};
use openchuck_path::params::names;
use openchuck_path::rest::parameter;
use openchuck_path::{CutPoint, ParameterSchema, Parameters, Pass, Strategy, StrategyInput};
use openchuck_types::ir::MoveKind;
use openchuck_types::job::JobContext;
use openchuck_types::tool::{ControllerMapping, CuttingData, Tool, ToolShape};
use openchuck_types::units::{Degrees, FeedRate, SpindleSpeed};

/// One ring of cuts at model X = 0 (a test strategy, OP-16).
#[derive(Debug)]
struct OneRing;

impl Strategy for OneRing {
    fn name(&self) -> &str {
        "one_ring"
    }
    fn label(&self) -> &str {
        "One ring"
    }

    fn description(&self) -> &str {
        "A strategy for tests."
    }
    fn schema(&self) -> ParameterSchema {
        ParameterSchema::with_common(Vec::new())
    }
    fn passes(
        &self,
        input: &StrategyInput<'_>,
        _: &Parameters,
        _: &JobContext<'_>,
    ) -> openchuck_path::Result<Vec<Pass>> {
        let points = (0..=36)
            .filter_map(|i| {
                let a = Degrees(10.0 * f64::from(i));
                let line = input
                    .rotary
                    .tool_line(Millimetres(0.0), a, Millimetres(0.0));
                let c = input.surface.drop_tool(input.tool, &line)?;
                Some(CutPoint {
                    tip: c.tip,
                    a,
                    contact: c.contact,
                })
            })
            .collect();
        Ok(vec![Pass {
            turn_above: None,
            proven: false,
            helical_pass_start: false,
            low_link: false,
            points,
            stock: None,
            rapids: Vec::new(),
            plunge_fed: Vec::new(),
        }])
    }
}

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
            name: "Ring".into(),
            setup: setup_id,
            strategy: "one_ring".into(),
            tool: Some(tool_id),
            selections: Vec::new(),
            boundary: None,
            avoid: Vec::new(),
            check: Vec::new(),
            restriction_options: Default::default(),
            spindle_speed: None,
            material: None,
            parameters: BTreeMap::new(),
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

#[test]
fn req_op_01_an_operation_regenerates_identically_at_any_time() {
    let (dir, mut app, _) = project("regen");
    // Without the strategy the operation is refused by name, not skipped.
    let e = app.regenerate().unwrap_err().to_string();
    assert!(e.contains("one_ring"), "{e}");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let first = app.regenerate().unwrap();
    assert_eq!(first.toolpath.groups.len(), 1);
    let group = &first.toolpath.groups[0];
    assert!(
        group
            .segments
            .iter()
            .filter(|s| s.kind == MoveKind::Cutting)
            .count()
            > 30
    );
    // The cube's faces are 5 mm from the axis; the tip never goes inside.
    for s in group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting)
    {
        let r = s.end.tip.y.hypot(s.end.tip.z);
        assert!(r >= 5.0 - 1e-9, "{r}");
    }
    // Saved, reopened and regenerated: the same toolpath.
    app.save().unwrap();
    let mut again = Application::open(&dir, Threads::Exactly(3)).unwrap();
    again.register_strategy(Arc::new(OneRing)).unwrap();
    assert_eq!(again.regenerate().unwrap().toolpath, first.toolpath);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_11_feeds_and_stepover_default_from_the_tool_cutting_data() {
    let (dir, mut app, op) = project("defaults");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let operation = app.project().operation(op).unwrap().clone();
    let resolved = parameter_values(app.project(), &operation, app.strategies()).unwrap();
    let values = resolved.values;
    assert!(resolved.notes.is_empty(), "{:?}", resolved.notes);
    // 10000 rpm x 2 flutes x 0.02 mm.
    assert_eq!(
        values[names::FEED],
        openchuck_path::ParameterValue::Number(400.0)
    );
    assert_eq!(
        values[names::PLUNGE_FEED],
        openchuck_path::ParameterValue::Number(150.0)
    );
    assert_eq!(
        values[names::STEPOVER],
        openchuck_path::ParameterValue::Number(0.8)
    );
    let group = &app.regenerate().unwrap().toolpath.groups[0];
    let cut = group
        .segments
        .iter()
        .find(|s| s.kind == MoveKind::Cutting)
        .unwrap();
    assert_eq!(cut.contact_feed.unwrap().0, 400.0);

    // A value the operation sets wins over the cutting data, and a bad one
    // is refused naming the parameter.
    app.execute(Command::SetParameter {
        operation: op,
        name: names::FEED.into(),
        value: Some(ParameterValue::Number(250.0)),
    })
    .unwrap();
    let group = &app.regenerate().unwrap().toolpath.groups[0];
    let cut = group
        .segments
        .iter()
        .find(|s| s.kind == MoveKind::Cutting)
        .unwrap();
    assert_eq!(cut.contact_feed.unwrap().0, 250.0);
    // The override is reported, naming the value, the material and the tool;
    // an operation value equal to the material's says nothing.
    let notes = app.regenerate().unwrap().notes;
    assert_eq!(notes.len(), 1, "{notes:?}");
    // In the one form, under its topic (decision record 0536 section 3).
    assert!(
        notes[0].starts_with("Cutting data (operation 'Ring'): feed 250 set on the operation"),
        "{}",
        notes[0]
    );
    for part in ["'Ring'", "feed 250", "400", "'4 mm ball'", "'oak'"] {
        assert!(notes[0].contains(part), "{part}: {}", notes[0]);
    }
    app.execute(Command::SetParameter {
        operation: op,
        name: names::FEED.into(),
        value: Some(ParameterValue::Number(400.0)),
    })
    .unwrap();
    assert!(app.regenerate().unwrap().notes.is_empty());
    app.execute(Command::SetParameter {
        operation: op,
        name: names::TOLERANCE.into(),
        value: Some(ParameterValue::Number(-1.0)),
    })
    .unwrap();
    let e = app.regenerate().unwrap_err().to_string();
    // Named by the field's label, which Show setting opens (decision
    // record 0644).
    assert!(e.starts_with("Tolerance (operation '"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_01_missing_pieces_are_named() {
    let (dir, mut app, op) = project("missing");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.tool = None;
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let e = app.regenerate().unwrap_err();
    assert!(matches!(e, AppError::Refused { .. }), "{e}");
    assert!(
        e.to_string().contains("'Ring'") && e.to_string().contains("no tool"),
        "{e}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The first cutting move's contact feed after regenerating.
fn first_cut_feed(app: &Application) -> f64 {
    let regeneration = app.regenerate().unwrap();
    regeneration.toolpath.groups[0]
        .segments
        .iter()
        .find(|s| s.kind == MoveKind::Cutting)
        .unwrap()
        .contact_feed
        .unwrap()
        .0
}

fn set_material(app: &mut Application, material: Option<&str>) {
    let mut setup = app.find_setup("Setup 1").unwrap().clone();
    setup.material = material.map(str::to_owned);
    app.execute(Command::Replace(Item::Setup(setup))).unwrap();
}

#[test]
fn req_op_11_req_tl_05_each_material_gives_its_own_feed_and_a_missing_one_is_named() {
    let (dir, mut app, op) = project("materials");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    // Give the tool a second material with different cutting data.
    let mut snapshot = app.project().tools()[0].clone();
    snapshot.cutting_data.insert(
        "steel".into(),
        CuttingData {
            spindle_speed: SpindleSpeed(6000.0),
            feed_per_tooth: Millimetres(0.01),
            plunge_feed: FeedRate(60.0),
            stepover: Millimetres(0.3),
            stepdown: Millimetres(0.5),

            largest_cut_section: None,
        },
    );
    app.execute(Command::Replace(Item::Tool(snapshot))).unwrap();

    // 10000 x 2 x 0.02 for oak, 6000 x 2 x 0.01 for steel.
    assert_eq!(first_cut_feed(&app), 400.0);
    set_material(&mut app, Some("steel"));
    assert_eq!(first_cut_feed(&app), 120.0);
    let operation = app.project().operation(op).unwrap().clone();
    let values = parameter_values(app.project(), &operation, app.strategies())
        .unwrap()
        .values;
    assert_eq!(
        values[names::PLUNGE_FEED],
        openchuck_path::ParameterValue::Number(60.0)
    );
    assert_eq!(
        values[names::STEPOVER],
        openchuck_path::ParameterValue::Number(0.3)
    );

    // A name that differs only by case or spacing finds the same data
    // (decision 0196).
    for material in ["Steel", " STEEL "] {
        set_material(&mut app, Some(material));
        assert_eq!(first_cut_feed(&app), 120.0, "{material}");
    }

    // A material the tool has no data for is named, with the tool, and the
    // matching rule is said.
    for material in ["pine", "Stee l"] {
        set_material(&mut app, Some(material));
        let e = app.regenerate().unwrap_err();
        assert!(matches!(e, AppError::Refused { .. }), "{e}");
        let text = e.to_string();
        for part in [
            "'Ring'",
            "feed",
            "plunge_feed",
            "stepover",
            &format!("'{material}'"),
            "'4 mm ball'",
            "ignoring case",
        ] {
            assert!(text.contains(part), "{part}: {text}");
        }
    }

    // No material on the setup says so.
    set_material(&mut app, None);
    let text = app.regenerate().unwrap_err().to_string();
    assert!(text.contains("no stock material"), "{text}");

    // Setting the three values on the operation is the way out, and no note
    // is raised because no cutting data is overridden.
    for (name, value) in [
        (names::FEED, 200.0),
        (names::PLUNGE_FEED, 50.0),
        (names::STEPOVER, 0.5),
    ] {
        app.execute(Command::SetParameter {
            operation: op,
            name: name.into(),
            value: Some(ParameterValue::Number(value)),
        })
        .unwrap();
    }
    assert_eq!(first_cut_feed(&app), 200.0);
    assert!(app.regenerate().unwrap().notes.is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_05_req_op_01_simultaneous_finishing_runs_from_a_project_with_the_builtin_strategy() {
    let (dir, mut app, op) = project("simultaneous");
    assert!(app.strategies().get("simultaneous_finishing").is_ok());
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "simultaneous_finishing".into();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let result = app.regenerate().unwrap();
    let group = &result.toolpath.groups[0];
    let cutting: Vec<_> = group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting)
        .collect();
    assert!(cutting.len() > 500, "{}", cutting.len());
    assert!(group.segments.iter().all(|s| s.end.tip.is_finite()));
    // The part is a mesh, and the notes say the tolerance is judged on it.
    assert!(
        result.notes.iter().any(|n| n.contains("against the mesh")),
        "{:?}",
        result.notes
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_nfr_07_req_gc_07_an_operation_over_the_memory_a_job_may_use_is_stopped_and_named() {
    // Issue #847: with the memory a toolpath job may use set far below what
    // the helical finish's points need, regenerating stops it with an error
    // that names it and where the limit is set; nothing is made, so the
    // same project regenerates once the limit is lifted.
    use openchuck_app::memory::{JobMemory, MemoryOrigin};
    let (dir, mut app, op) = project("memory-stop");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "helical_finishing".into();
    operation
        .parameters
        .insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    operation
        .parameters
        .insert("adaptive_spacing".to_owned(), ParameterValue::Flag(true));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    // Before the first regenerate: a regenerate of an unchanged project
    // keeps the toolpaths it made.
    app.set_job_memory(Some(JobMemory {
        percent: 50,
        bytes: 1_000,
        origin: MemoryOrigin::Settings,
    }));
    assert_eq!(app.job_memory().map(|m| m.bytes), Some(1_000));
    let e = app.regenerate().unwrap_err();
    assert!(
        matches!(&e, AppError::MemoryStop { memory: Some(m), .. } if m.bytes == 1_000),
        "{e:?}"
    );
    let text = e.to_string();
    assert!(
        text.starts_with("Operation 'Ring' was stopped: it would need more memory")
            && text.contains("set in Settings, 'Memory a toolpath job may use'"),
        "{text}"
    );
    app.set_job_memory(None);
    assert!(app.regenerate().is_ok());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn req_nfr_07_a_memory_stop_recorded_on_the_operation_says_where_the_limit_is_set() {
    // Issue #1138: the failure recorded on the operation, which its status
    // shows, says where the limit is set, as the job's error does.
    use openchuck_app::memory::{JobMemory, MemoryOrigin};
    use openchuck_app::overview::{ItemRef, ItemState};
    let (dir, mut app, op) = project("memory-stop-recorded");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "helical_finishing".into();
    operation
        .parameters
        .insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    operation
        .parameters
        .insert("adaptive_spacing".to_owned(), ParameterValue::Flag(true));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    for (origin, said) in [
        (
            MemoryOrigin::Settings,
            "set in Settings, 'Memory a toolpath job may use'",
        ),
        (MemoryOrigin::CommandLine, "--job-memory"),
    ] {
        app.set_job_memory(Some(JobMemory {
            percent: 50,
            bytes: 1_000,
            origin,
        }));
        let e = app.regenerate().unwrap_err();
        assert!(e.to_string().contains(said), "{e}");
        let overview = app.overview(None, &openchuck_app::JobLog::default());
        let status = &overview.items[&ItemRef::Operation(op)];
        assert_eq!(status.state, ItemState::Error, "{status:?}");
        assert!(status.cause.contains(said), "{}", status.cause);
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn req_op_04_req_nfr_07_the_form_says_when_a_raised_work_limit_could_need_more_memory_than_allowed()
{
    // Issue #847: under Adaptive work limit, the form compares the most
    // memory the operation could need at that limit with what a toolpath
    // job may use, and says so only where it is more. It is a note, not a
    // refusal, and says nothing where the limit is unknown.
    use openchuck_app::memory::{JobMemory, MemoryOrigin};
    let (dir, mut app, op) = project("memory-note");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "helical_finishing".into();
    operation
        .parameters
        .insert("adaptive_spacing".to_owned(), ParameterValue::Flag(true));
    app.execute(Command::Replace(Item::Operation(operation.clone())))
        .unwrap();
    let note = |app: &Application| {
        app.parameter_form(op)
            .unwrap()
            .fields
            .into_iter()
            .find(|f| f.name == "adaptive_work_limit")
            .expect("the field is shown with adaptive spacing on")
            .note
    };
    const GIB: u64 = 1 << 30;
    app.set_job_memory(Some(JobMemory {
        percent: 50,
        bytes: 32 * GIB,
        origin: MemoryOrigin::Settings,
    }));
    // The default needs at most 1,000,000 points at 1.7 kB: 1.6 GB.
    assert_eq!(note(&app), None);
    operation.parameters.insert(
        "adaptive_work_limit".to_owned(),
        ParameterValue::Integer(30_000_000),
    );
    app.execute(Command::Replace(Item::Operation(operation.clone())))
        .unwrap();
    // 30,000,000 points at 1.7 kB: 47 GB, over the 32 GB allowed.
    assert_eq!(
        note(&app).as_deref(),
        Some(
            "At this limit the operation could need up to 47 GB; toolpath jobs may use 32 GB \
             on this computer (Settings). If it needs more, it is stopped with an error."
        )
    );
    app.set_job_memory(Some(JobMemory {
        percent: 50,
        bytes: 32 * GIB,
        origin: MemoryOrigin::CommandLine,
    }));
    assert!(
        note(&app).is_some_and(|n| n.contains("on this computer (--job-memory)")),
        "{:?}",
        note(&app)
    );
    // No limit where the computer's memory cannot be read: nothing to say.
    app.set_job_memory(None);
    assert_eq!(note(&app), None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn req_op_04_req_op_01_helical_finishing_runs_from_a_project_with_the_builtin_strategy() {
    let (dir, mut app, op) = project("helical");
    // The library's own strategy needs no registration.
    assert!(app.strategies().get("helical_finishing").is_ok());
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "helical_finishing".into();
    // Not about free ends (decision record 0344, OI-1396).
    operation
        .parameters
        .insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    operation
        .parameters
        .insert("adaptive_spacing".to_owned(), ParameterValue::Flag(false));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let first = app.regenerate().unwrap();
    let group = &first.toolpath.groups[0];
    // The tool's default stepover for oak (0.8 mm) is the pitch: the cube is
    // 10 mm long, so A turns 360 * 10 / 0.8 = 4500 degrees along it.
    let cutting: Vec<_> = group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting)
        .collect();
    assert!(cutting.len() > 500, "{}", cutting.len());
    let span = cutting.last().unwrap().end.a.0 - group.start.a.0;
    assert!((span - 4500.0).abs() < 1e-6, "{span}");
    assert!(cutting.iter().all(|s| s.contact_feed.unwrap().0 == 400.0));
    assert!(group.segments.iter().all(|s| s.end.tip.is_finite()));

    // Stock to leave raises the tip off the cube's faces by that much.
    let flat_tip = cutting
        .iter()
        .map(|s| s.end.tip.y.hypot(s.end.tip.z))
        .fold(f64::INFINITY, f64::min);
    app.execute(Command::SetParameter {
        operation: op,
        name: names::STOCK_TO_LEAVE.into(),
        value: Some(ParameterValue::Number(0.5)),
    })
    .unwrap();
    let left = app.regenerate().unwrap();
    let left_tip = left.toolpath.groups[0]
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting)
        .map(|s| s.end.tip.y.hypot(s.end.tip.z))
        .fold(f64::INFINITY, f64::min);
    assert!(
        (left_tip - flat_tip - 0.5).abs() < 0.02,
        "{flat_tip} {left_tip}"
    );

    // A saved and reopened project regenerates the same path at any pool size.
    app.execute(Command::SetParameter {
        operation: op,
        name: names::STOCK_TO_LEAVE.into(),
        value: None,
    })
    .unwrap();
    app.save().unwrap();
    let again = Application::open(&dir, Threads::Exactly(3)).unwrap();
    assert_eq!(again.regenerate().unwrap().toolpath, first.toolpath);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_ui_06_duplicate_and_reorder_are_undoable() {
    let (dir, mut app, op) = project("tree");
    let command = openchuck_app::duplicate_operation(app.project(), op).unwrap();
    app.execute(command).unwrap();
    let names: Vec<_> = app
        .project()
        .operations()
        .iter()
        .map(|o| o.name.clone())
        .collect();
    assert_eq!(names, ["Ring", "Ring (copy)"]);
    let (original, copy) = (
        &app.project().operations()[0],
        &app.project().operations()[1],
    );
    assert_ne!(copy.id, original.id);
    assert_eq!(
        (&copy.strategy, copy.tool, copy.setup, &copy.parameters),
        (
            &original.strategy,
            original.tool,
            original.setup,
            &original.parameters
        )
    );
    let copy_id = copy.id;

    // Reorder: the copy moves first.
    app.execute(Command::Move {
        id: openchuck_app::project::ItemId::Operation(copy_id),
        index: 0,
    })
    .unwrap();
    assert_eq!(app.project().operations()[0].id, copy_id);
    // Undo the move, then the duplicate.
    app.undo().unwrap();
    assert_eq!(app.project().operations()[1].id, copy_id);
    app.undo().unwrap();
    assert_eq!(app.project().operations().len(), 1);
    assert!(openchuck_app::duplicate_operation(app.project(), OperationId::new()).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_ui_06_disabled_operations_are_skipped_and_saved() {
    let (dir, mut app, op) = project("enable");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    app.execute(openchuck_app::duplicate_operation(app.project(), op).unwrap())
        .unwrap();
    assert_eq!(app.regenerate().unwrap().toolpath.groups.len(), 2);

    // Disabled: left out of regeneration (and so of simulation and posting).
    app.execute(Command::SetOperationEnabled {
        operation: op,
        enabled: false,
    })
    .unwrap();
    let regeneration = app.regenerate().unwrap();
    assert_eq!(regeneration.toolpath.groups.len(), 1);
    assert_ne!(
        regeneration.toolpath.groups[0].tags.operation,
        op.to_string()
    );

    // Saved as one line, written only while disabled.
    app.save().unwrap();
    let file = dir.join(format!("operations/{op}.toml"));
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("enabled = false"), "{text}");
    let reopened = Application::open(&dir, Threads::Exactly(1)).unwrap();
    assert!(!reopened.project().operation(op).unwrap().enabled);

    // Undo enables it again, and the line goes.
    app.undo().unwrap();
    assert!(app.project().operation(op).unwrap().enabled);
    app.save().unwrap();
    assert!(!std::fs::read_to_string(&file).unwrap().contains("enabled"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_ui_07_form_shows_units_defaults_and_sources() {
    use openchuck_app::form::{FieldKind, Source};
    use openchuck_app::project::ParameterValue;
    let (dir, mut app, op) = project("form");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let form = app.parameter_form(op).unwrap();
    assert_eq!(form.strategy, "one_ring");
    let field = |name: &str| form.fields.iter().find(|f| f.name == name).unwrap().clone();

    // Tolerance: millimetres, above zero, the strategy's default.
    let tolerance = field(names::TOLERANCE);
    assert!(matches!(
        tolerance.kind,
        FieldKind::Number {
            unit: "mm",
            min: Some(0.0),
            min_exclusive: true,
            ..
        }
    ));
    assert_eq!(tolerance.source, Source::Default);
    assert_eq!(tolerance.set, None);
    // Feed: from the tool's cutting data for oak, in mm/min.
    let feed = field(names::FEED);
    assert_eq!(feed.source, Source::CuttingData);
    assert!(matches!(
        feed.kind,
        FieldKind::Number { unit: "mm/min", .. }
    ));
    assert!(matches!(feed.value, Some(ParameterValue::Number(v)) if v > 0.0));
    // Retract: a choice with its default.
    let retract = field(names::RETRACT);
    assert!(matches!(&retract.kind, FieldKind::Choice { options } if options.len() == 2));
    assert_eq!(
        retract.value,
        Some(ParameterValue::Text("clearance".into()))
    );

    // A value the operation sets shows as its own.
    app.set_parameter(op, names::STEPOVER, Some(ParameterValue::Number(0.5)))
        .unwrap();
    let form = app.parameter_form(op).unwrap();
    let stepover = form
        .fields
        .iter()
        .find(|f| f.name == names::STEPOVER)
        .unwrap();
    assert_eq!(stepover.source, Source::Operation);
    assert_eq!(stepover.set, Some(ParameterValue::Number(0.5)));
    assert!(
        form.notes.iter().any(|n| n.contains("overrides")),
        "{:?}",
        form.notes
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_ui_07_invalid_parameter_is_refused_and_leaves_the_project_unchanged() {
    use openchuck_app::project::ParameterValue;
    let (dir, mut app, op) = project("invalid");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let before = app.project().clone();
    let undo_before = app.can_undo();
    for (name, value) in [
        (names::TOLERANCE, ParameterValue::Number(0.0)), // must be above zero
        (names::TOLERANCE, ParameterValue::Number(f64::NAN)),
        (names::STOCK_TO_LEAVE, ParameterValue::Number(-1.0)),
        (names::RETRACT, ParameterValue::Text("sideways".into())),
        (names::FEED, ParameterValue::Flag(true)),
        ("no_such_parameter", ParameterValue::Number(1.0)),
    ] {
        let e = app
            .set_parameter(op, name, Some(value))
            .unwrap_err()
            .to_string();
        assert!(e.contains(name), "{name}: {e}");
        assert_eq!(app.project(), &before, "{name}");
        assert_eq!(app.can_undo(), undo_before);
    }
    // A valid value is applied as one undoable step; clearing it is allowed.
    app.set_parameter(op, names::TOLERANCE, Some(ParameterValue::Number(0.02)))
        .unwrap();
    assert_ne!(app.project(), &before);
    app.set_parameter(op, names::TOLERANCE, None).unwrap();
    app.undo().unwrap();
    app.undo().unwrap();
    assert_eq!(app.project(), &before);
    assert!(app.parameter_form(OperationId::new()).is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Adds two copies of `op` after it and returns the three IDs in order.
fn three_operations(app: &mut Application, op: OperationId) -> Vec<OperationId> {
    let original = app.project().operation(op).unwrap().clone();
    let mut ids = vec![op];
    for n in 2..=3 {
        let mut copy = original.clone();
        copy.id = OperationId::new();
        copy.name = format!("Ring {n}");
        ids.push(copy.id);
        app.execute(Command::Add {
            item: Item::Operation(copy),
            placement: Placement::End,
        })
        .unwrap();
    }
    ids
}

#[test]
fn req_nfr_04_editing_operation_n_regenerates_n_and_later_operations_only() {
    let (dir, mut app, op) = project("chain");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let ids = three_operations(&mut app, op);

    let first = app.regenerate().unwrap();
    assert_eq!(first.generated, ids);
    assert!(first.reused.is_empty());

    // Nothing changed: everything is reused and the result is identical.
    let second = app.regenerate().unwrap();
    assert!(second.generated.is_empty());
    assert_eq!(second.reused, ids);
    assert_eq!(second.toolpath, first.toolpath);

    // Edit each position in turn.
    for (n, id) in ids.iter().enumerate() {
        app.execute(Command::SetParameter {
            operation: *id,
            name: names::STOCK_TO_LEAVE.into(),
            value: Some(ParameterValue::Number(0.1 * (n as f64 + 1.0))),
        })
        .unwrap();
        let r = app.regenerate().unwrap();
        assert_eq!(r.reused, ids[..n], "edit at {n}");
        assert_eq!(r.generated, ids[n..], "edit at {n}");
    }

    // Undoing the last edit returns operation 3 to an earlier state, which the
    // cache still holds (default depth), so nothing is regenerated.
    app.undo().unwrap();
    let after_undo = app.regenerate().unwrap();
    assert!(after_undo.generated.is_empty());
    assert_eq!(after_undo.reused, ids);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_nfr_04_a_shared_input_or_changed_part_file_invalidates_every_operation() {
    let (dir, mut app, op) = project("shared");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let ids = three_operations(&mut app, op);
    app.regenerate().unwrap();

    // The machine is read by every operation.
    let mut machine = MachineProfile::example_x_rotary();
    machine.clearance.safe_z = Millimetres(machine.clearance.safe_z.0 + 1.0);
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    assert_eq!(app.regenerate().unwrap().generated, ids);
    assert!(app.regenerate().unwrap().generated.is_empty());

    // So is the part file: a changed file is never served from the cache.
    let file = dir.join("models/cube.stl");
    let text = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, format!("{text}\n")).unwrap();
    assert_eq!(app.regenerate().unwrap().generated, ids);

    // A failed generation is not cached.
    app.execute(Command::SetParameter {
        operation: ids[1],
        name: "no_such_parameter".into(),
        value: Some(ParameterValue::Number(1.0)),
    })
    .unwrap();
    assert!(app.regenerate().is_err());
    assert!(app.regenerate().is_err());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_ui_09_a_cancelled_regeneration_stops_and_a_later_one_completes() {
    let (dir, mut app, op) = project("cancel");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let ids = three_operations(&mut app, op);
    let handle = app.start_regenerate();
    handle.cancel();
    // Cancelled before or during the run: an error, never a partial result.
    let _ = handle.wait();
    let done = app.regenerate().unwrap();
    assert_eq!(done.generated.len() + done.reused.len(), ids.len());
    assert_eq!(done.toolpath.groups.len(), 3);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_nfr_04_the_number_of_results_kept_per_operation_is_configurable() {
    let (dir, mut app, op) = project("depth");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    assert_eq!(app.cache_versions(), openchuck_app::DEFAULT_CACHE_VERSIONS);
    let set = |app: &mut Application, v: f64| {
        app.execute(Command::SetParameter {
            operation: op,
            name: names::STOCK_TO_LEAVE.into(),
            value: Some(ParameterValue::Number(v)),
        })
        .unwrap();
        app.regenerate().unwrap()
    };

    // Keeping one result: going back regenerates.
    app.set_cache_versions(1);
    set(&mut app, 0.1);
    set(&mut app, 0.2);
    assert_eq!(set(&mut app, 0.1).generated, [op]);

    // Keeping two: the previous state is still there.
    app.set_cache_versions(2);
    set(&mut app, 0.2);
    assert_eq!(set(&mut app, 0.1).reused, [op]);
    // Three states cycle through two slots, so the oldest is gone.
    set(&mut app, 0.3);
    assert_eq!(set(&mut app, 0.2).generated, [op]);

    // Lowering the number drops the older results at once.
    app.set_cache_versions(1);
    assert_eq!(set(&mut app, 0.3).generated, [op]);

    // Zero turns caching off.
    app.set_cache_versions(0);
    assert_eq!(app.regenerate().unwrap().generated, [op]);
    assert_eq!(app.regenerate().unwrap().generated, [op]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A strategy that changes the part file while it generates, once.
#[derive(Debug)]
struct Rewriter {
    file: PathBuf,
    done: std::sync::atomic::AtomicBool,
}

impl Strategy for Rewriter {
    fn name(&self) -> &str {
        "rewriter"
    }
    fn label(&self) -> &str {
        "Rewriter"
    }

    fn description(&self) -> &str {
        "A strategy for tests."
    }
    fn schema(&self) -> ParameterSchema {
        ParameterSchema::with_common(Vec::new())
    }
    fn passes(
        &self,
        input: &StrategyInput<'_>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> openchuck_path::Result<Vec<Pass>> {
        if !self.done.swap(true, std::sync::atomic::Ordering::SeqCst) {
            let text = std::fs::read_to_string(&self.file).unwrap();
            std::fs::write(&self.file, format!("{text}\n")).unwrap();
        }
        OneRing.passes(input, parameters, context)
    }
}

#[test]
fn req_nfr_04_a_run_in_which_the_part_file_changed_is_refused_and_not_cached() {
    let (dir, mut app, op) = project("rewrite");
    let file = dir.join("models/cube.stl");
    let original = std::fs::read(&file).unwrap();
    app.register_strategy(Arc::new(Rewriter {
        file: file.clone(),
        done: std::sync::atomic::AtomicBool::new(false),
    }))
    .unwrap();
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "rewriter".into();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();

    // The file changes during generation: the run is refused, and nothing is
    // stored.
    let e = app.regenerate().unwrap_err().to_string();
    assert!(e.contains("changed while regenerating"), "{e}");
    // Put back as it was: nothing made from the changed file may be reused.
    std::fs::write(&file, original).unwrap();
    let again = app.regenerate().unwrap();
    assert_eq!(again.generated, [op]);
    assert!(again.reused.is_empty());
    // Now stable, so it is cached.
    assert_eq!(app.regenerate().unwrap().reused, [op]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_nfr_04_a_cache_hit_is_not_mixed_with_results_from_a_changed_part_file() {
    let (dir, mut app, op) = project("mixed");
    let file = dir.join("models/cube.stl");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    app.register_strategy(Arc::new(Rewriter {
        file: file.clone(),
        done: std::sync::atomic::AtomicBool::new(false),
    }))
    .unwrap();
    // Operation 1 is cached from an earlier run.
    app.regenerate().unwrap();
    let mut second = app.project().operation(op).unwrap().clone();
    second.id = OperationId::new();
    second.name = "Rewrites".into();
    second.strategy = "rewriter".into();
    app.execute(Command::Add {
        item: Item::Operation(second),
        placement: Placement::End,
    })
    .unwrap();
    // Operation 1 hits; operation 2 changes the file while it generates, so
    // the old result for operation 1 must not be returned beside it.
    let e = app.regenerate().unwrap_err().to_string();
    assert!(e.contains("changed while regenerating"), "{e}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_nfr_04_disabling_an_operation_regenerates_those_after_it_and_enabling_reuses_them() {
    let (dir, mut app, op) = project("disable");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let ids = three_operations(&mut app, op);
    app.regenerate().unwrap();

    // The middle one leaves the chain: the one before is reused, the one
    // after is made again (the stock it sees has changed).
    app.execute(Command::SetOperationEnabled {
        operation: ids[1],
        enabled: false,
    })
    .unwrap();
    let r = app.regenerate().unwrap();
    assert_eq!(r.reused, [ids[0]]);
    assert_eq!(r.generated, [ids[2]]);

    // Enabled again: its own results were kept, so nothing is regenerated.
    app.execute(Command::SetOperationEnabled {
        operation: ids[1],
        enabled: true,
    })
    .unwrap();
    let r = app.regenerate().unwrap();
    assert!(r.generated.is_empty(), "{:?}", r.generated);
    assert_eq!(r.reused, ids);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_03_req_op_11_roughing_runs_from_a_project_and_takes_its_stepdown_from_the_cutting_data() {
    let (dir, mut app, op) = project("roughing");
    assert!(app.strategies().get("rotary_roughing").is_ok());
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "rotary_roughing".into();
    app.execute(Command::Replace(Item::Operation(operation.clone())))
        .unwrap();
    // The tool's default stepdown for oak (1.0 mm) is filled in.
    let resolved = parameter_values(app.project(), &operation, app.strategies()).unwrap();
    assert_eq!(
        resolved.values.get("stepdown"),
        Some(&openchuck_path::ParameterValue::Number(1.0))
    );
    let result = app.regenerate().unwrap();
    let group = &result.toolpath.groups[0];
    assert!(group.segments.iter().any(|s| s.kind == MoveKind::Cutting));
    assert!(group.segments.iter().all(|s| s.end.tip.is_finite()));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_09_rest_machining_says_when_no_earlier_operation_has_cut() {
    let (dir, mut app, op) = project("rest-alone");
    assert!(app.strategies().get("rest_machining").is_ok());
    assert!(app.strategies().get("pencil_finishing").is_ok());
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "rest_machining".into();
    // Not about free ends (decision record 0344, OI-1396).
    operation
        .parameters
        .insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let result = app.regenerate().unwrap();
    // A warning of the operation, said once (decision 0536 step 2, P42).
    let warnings = result.operation_warnings(app.project());
    assert!(
        warnings
            .iter()
            .any(|n| n.contains("no earlier operation of this setup has cut")),
        "{:?}",
        warnings
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_09_req_sim_06_rest_machining_after_an_operation_is_generated_on_its_stock() {
    let (dir, mut app, op) = project("rest-after");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let mut rest = app.project().operation(op).unwrap().clone();
    rest.id = OperationId::new();
    rest.name = "Rest".into();
    rest.strategy = "rest_machining".into();
    // Not about free ends (decision record 0344, OI-1396).
    rest.parameters
        .insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    app.execute(Command::Add {
        item: Item::Operation(rest),
        placement: Placement::End,
    })
    .unwrap();
    // The rest operation is made against the stock the first one left, so
    // it does not say that nothing has cut before it.
    let first = app.regenerate().unwrap();
    assert_eq!(first.generated.len(), 2);
    assert!(
        first
            .notes
            .iter()
            .any(|n| n.starts_with("Rest machining (operation ") && n.contains("material left")),
        "{:?}",
        first.notes
    );
    assert!(
        first
            .notes
            .iter()
            .all(|n| !n.contains("no earlier operation")),
        "{:?}",
        first.notes
    );

    // Ordering and dependency (slice 15 item 4): editing the operation before
    // it makes the rest operation again; editing the rest operation leaves the
    // one before it alone.
    let ids: Vec<OperationId> = app.project().operations().iter().map(|o| o.id).collect();
    app.execute(Command::SetParameter {
        operation: ids[0],
        name: names::STOCK_TO_LEAVE.into(),
        value: Some(ParameterValue::Number(0.3)),
    })
    .unwrap();
    let after_first = app.regenerate().unwrap();
    assert_eq!(after_first.generated, ids);
    app.execute(Command::SetParameter {
        operation: ids[1],
        name: parameter::MIN_REMAINING.into(),
        value: Some(ParameterValue::Number(0.2)),
    })
    .unwrap();
    let after_rest = app.regenerate().unwrap();
    assert_eq!(after_rest.reused, [ids[0]]);
    assert_eq!(after_rest.generated, [ids[1]]);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The project of [`project`] with a rest machining operation after the
/// ring: the rest operation is made against the stock the ring leaves
/// (SIM-06). Returns the two IDs in order.
fn ring_then_rest(name: &str) -> (PathBuf, Application, Vec<OperationId>) {
    let (dir, mut app, op) = project(name);
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let mut rest = app.project().operation(op).unwrap().clone();
    rest.id = OperationId::new();
    rest.name = "Rest".into();
    rest.strategy = "rest_machining".into();
    // Not about free ends (decision record 0344, OI-1396).
    rest.parameters
        .insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    app.execute(Command::Add {
        item: Item::Operation(rest),
        placement: Placement::End,
    })
    .unwrap();
    let ids = app.project().operations().iter().map(|o| o.id).collect();
    (dir, app, ids)
}

#[test]
fn req_nfr_04_req_sim_06_editing_a_later_operation_reuses_the_earlier_one_and_its_stock() {
    // Issue 239: the operation before the edited one is upstream of it. Its
    // path and the stock it leaves come from the cache: it is neither made
    // again nor run through the stock simulation again.
    let (dir, mut app, ids) = ring_then_rest("reuse-stock");
    let first = app.regenerate().unwrap();
    assert_eq!(first.generated, ids);
    // The ring's stock is needed by the rest operation; the rest operation's
    // stock is needed by nothing, so it is not simulated.
    assert_eq!(first.simulated, [ids[0]]);

    // Nothing changed: nothing is made or simulated.
    let again = app.regenerate().unwrap();
    assert_eq!(again.reused, ids);
    assert!(again.simulated.is_empty(), "{:?}", again.simulated);
    assert_eq!(again.toolpath, first.toolpath);

    app.execute(Command::SetParameter {
        operation: ids[1],
        name: parameter::MIN_REMAINING.into(),
        value: Some(ParameterValue::Number(0.2)),
    })
    .unwrap();
    let edited = app.regenerate().unwrap();
    assert_eq!(edited.reused, [ids[0]]);
    assert_eq!(edited.generated, [ids[1]]);
    assert!(edited.simulated.is_empty(), "{:?}", edited.simulated);

    // A simulation runs only the edited operation through the stock; the
    // ring's stock is taken from the cache.
    app.execute(Command::SetParameter {
        operation: ids[1],
        name: parameter::MIN_REMAINING.into(),
        value: Some(ParameterValue::Number(0.25)),
    })
    .unwrap();
    let simulated = app.simulate().unwrap();
    assert_eq!(simulated.reused, [ids[0]]);
    assert_eq!(simulated.simulated, [ids[1]]);
    let report = simulated.simulation.unwrap();
    assert_eq!(report.setups.len(), 1);
    assert_eq!(report.setups[0].operations.len(), 2);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_nfr_04_req_sim_06_editing_an_earlier_operation_makes_and_simulates_the_later_one_again() {
    // The rest operation reads the stock the ring leaves, so a change to the
    // ring makes it again on the new stock, and both are simulated again.
    let (dir, mut app, ids) = ring_then_rest("upstream-change");
    let first = app.simulate().unwrap();
    assert_eq!(first.simulated, ids);
    app.execute(Command::SetParameter {
        operation: ids[0],
        name: names::STOCK_TO_LEAVE.into(),
        value: Some(ParameterValue::Number(0.3)),
    })
    .unwrap();
    let after = app.simulate().unwrap();
    assert_eq!(after.generated, ids);
    assert!(after.reused.is_empty());
    assert_eq!(after.simulated, ids);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_nfr_04_a_cached_operation_whose_stock_was_not_kept_is_simulated_once_then_reused() {
    // A run that does not need an operation's stock leaves none in the
    // cache: generating up to the ring alone, then the whole project, runs
    // the ring through the stock once and keeps it from then on.
    let (dir, app, ids) = ring_then_rest("stock-later");
    let until = app.regenerate_until(ids[0]).unwrap();
    assert_eq!(until.generated, [ids[0]]);
    assert!(until.simulated.is_empty());
    let all = app.regenerate().unwrap();
    assert_eq!(all.reused, [ids[0]]);
    assert_eq!(all.generated, [ids[1]]);
    assert_eq!(all.simulated, [ids[0]]);
    let again = app.simulate().unwrap();
    assert_eq!(again.reused, ids);
    assert_eq!(again.simulated, [ids[1]]);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_gc_07_req_nfr_06_reused_paths_and_stock_give_byte_identical_output() {
    // Reusing the ring's cached path and the stock it leaves gives the same
    // G-code, notes and simulation as making everything again with the cache
    // off.
    let (dir, mut app, ids) = ring_then_rest("reuse-identical");
    app.set_post(Some(openchuck_app::PostSelection::Builtin(
        "makera-z1".into(),
    )));
    app.simulate().unwrap();
    app.execute(Command::SetParameter {
        operation: ids[1],
        name: parameter::MIN_REMAINING.into(),
        value: Some(ParameterValue::Number(0.2)),
    })
    .unwrap();
    let reused = app.simulate().unwrap();
    assert_eq!(reused.reused, [ids[0]]);
    assert_eq!(reused.simulated, [ids[1]]);
    assert!(!reused.gcode.is_empty());

    app.set_cache_versions(0);
    let fresh = app.simulate().unwrap();
    assert_eq!(fresh.generated, ids);
    assert_eq!(fresh.simulated, ids);
    assert_eq!(reused.gcode, fresh.gcode);
    assert_eq!(reused.notes, fresh.notes);
    assert_eq!(reused.toolpath, fresh.toolpath);
    assert_eq!(reused.simulation, fresh.simulation);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_gc_07_a_rename_after_reuse_names_the_operations_as_they_are_now() {
    // Names are not cache inputs (issue 209): a reused operation's stock
    // is reported under its current name and its setup's current name.
    let (dir, mut app, ids) = ring_then_rest("reuse-rename");
    app.simulate().unwrap();
    let mut renamed = app.project().operation(ids[0]).unwrap().clone();
    renamed.name = "Renamed ring".into();
    app.execute(Command::Replace(Item::Operation(renamed)))
        .unwrap();
    let after = app.simulate().unwrap();
    assert_eq!(after.reused, ids);
    let report = after.simulation.unwrap();
    assert_eq!(report.setups[0].operations[0].operation, "Renamed ring");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_nfr_04_req_sim_05_simulating_again_with_nothing_changed_does_not_compare_again() {
    // OI-627: the comparison of a setup's final stock with the part is kept
    // with the cached stock it was made from, under the same key, so a run
    // whose final stock comes from the cache does not compare it again.
    let (dir, mut app, ids) = ring_then_rest("reuse-compare");
    let setup = app.project().operation(ids[0]).unwrap().setup;
    let first = app.simulate().unwrap();
    assert_eq!(first.compared, [setup]);
    let deviation = first.simulation.as_ref().unwrap().setups[0]
        .deviation
        .clone();
    assert!(deviation.is_some(), "the cube is compared with its part");

    // Nothing changed: the same numbers, without comparing again.
    let again = app.simulate().unwrap();
    assert_eq!(again.reused, ids);
    assert!(again.simulated.is_empty(), "{:?}", again.simulated);
    assert!(again.compared.is_empty(), "{:?}", again.compared);
    assert_eq!(again.simulation, first.simulation);

    // A rename is not an input: still not compared, and named as it is now.
    let mut renamed = app.project().operation(ids[1]).unwrap().clone();
    renamed.name = "Renamed rest".into();
    app.execute(Command::Replace(Item::Operation(renamed)))
        .unwrap();
    let after_rename = app.simulate().unwrap();
    assert!(after_rename.compared.is_empty());
    let report = after_rename.simulation.unwrap();
    assert_eq!(report.setups[0].operations[1].operation, "Renamed rest");
    assert_eq!(report.setups[0].deviation, deviation);

    // A change to the last operation leaves a new stock, which is compared.
    app.execute(Command::SetParameter {
        operation: ids[1],
        name: parameter::MIN_REMAINING.into(),
        value: Some(ParameterValue::Number(0.2)),
    })
    .unwrap();
    let edited = app.simulate().unwrap();
    assert_eq!(edited.simulated, [ids[1]]);
    assert_eq!(edited.compared, [setup]);

    // Generating without a simulation compares nothing.
    assert!(app.regenerate().unwrap().compared.is_empty());

    // With the cache off every simulation compares, and gives the same
    // numbers as the kept comparison (NFR-06).
    let kept = app.simulate().unwrap();
    assert!(kept.compared.is_empty());
    app.set_cache_versions(0);
    let fresh = app.simulate().unwrap();
    assert_eq!(fresh.compared, [setup]);
    assert_eq!(fresh.simulation, kept.simulation);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_11_a_plunge_is_refused_for_a_tool_that_states_it_cannot_cut_straight_down() {
    let (dir, mut app, op) = project("centre-cutting");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "rotary_roughing".into();
    app.execute(Command::Replace(Item::Operation(operation.clone())))
        .unwrap();
    let mut snapshot = app
        .project()
        .tools()
        .iter()
        .find(|t| Some(t.id) == operation.tool)
        .unwrap()
        .clone();
    snapshot.tool.centre_cutting = Some(false);
    app.execute(Command::Replace(Item::Tool(snapshot))).unwrap();
    let err = app.regenerate().unwrap_err().to_string();
    assert!(err.contains("cannot cut straight down"), "{err}");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_11_a_missing_stepdown_is_explained_like_the_other_cutting_data() {
    let (dir, mut app, op) = project("stepdown-missing");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "rotary_roughing".into();
    for (name, value) in [
        (names::FEED, 400.0),
        (names::PLUNGE_FEED, 150.0),
        (names::STEPOVER, 1.0),
    ] {
        operation
            .parameters
            .insert(name.to_owned(), ParameterValue::Number(value));
    }
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    set_material(&mut app, Some("pine"));
    let text = app.regenerate().unwrap_err().to_string();
    for part in [
        "stepdown",
        "no cutting data for the material 'pine'",
        "'4 mm ball'",
    ] {
        assert!(text.contains(part), "{part}: {text}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_07_req_nfr_07_swarf_on_a_mesh_part_says_it_is_b_rep_only() {
    // Swarf reads rulings from exact faces, so it is B-rep only (decision
    // 0021, OI-96): on a mesh part the form says so before anything is run,
    // and generating names the part and what to do (OI-238).
    let (dir, mut app, op) = project("swarf-mesh");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "swarf".into();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let form = app.parameter_form(op).unwrap();
    let note = form
        .notes
        .iter()
        .find(|n| n.contains("B-rep only"))
        .unwrap_or_else(|| panic!("no B-rep only note: {:?}", form.notes));
    assert!(note.contains("STEP") && note.contains("cube.stl"), "{note}");
    let e = app.regenerate().unwrap_err();
    assert!(matches!(e, AppError::Refused { .. }), "{e}");
    let e = e.to_string();
    assert!(
        e.contains("'Ring'") && e.contains("B-rep only") && e.contains("cube.stl"),
        "{e}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_16_req_op_07_req_op_10_strategies_that_need_a_step_part_are_disabled_with_the_reason_on_an_stl_part()
 {
    // Decision 0174 (issue #206): on a setup whose part is a mesh, every
    // strategy whose registration says it needs a STEP part is listed
    // disabled with the reason, not hidden, and cannot be added; the others
    // stay available. The list without a setup marks none.
    let (dir, mut app, op) = project("brep-only-list");
    let setup = app.project().operation(op).unwrap().setup;
    let choices = app.strategy_choices_for(Some(setup));
    let unavailable: Vec<&str> = choices
        .iter()
        .filter(|c| c.unavailable.is_some())
        .map(|c| c.name.as_str())
        .collect();
    assert_eq!(unavailable, ["face_flow", "swarf", "radial_drilling"]);
    for c in &choices {
        if let Some(why) = &c.unavailable {
            assert!(
                why.starts_with("Needs a STEP model") && why.contains("cube.stl"),
                "{}: {why}",
                c.name
            );
        }
    }
    assert!(
        choices
            .iter()
            .any(|c| c.name == "edge_following" && c.unavailable.is_none())
    );
    assert_eq!(choices.len(), app.strategy_choices().len());
    assert!(
        app.strategy_choices()
            .iter()
            .all(|c| c.unavailable.is_none())
    );
    let count = app.project().operations().len();
    let e = app
        .add_operation("Walls", "swarf", setup, None)
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("needs a STEP model") && e.contains("cube.stl"),
        "{e}"
    );
    assert_eq!(app.project().operations().len(), count);
    assert!(
        app.add_operation("Edges", "edge_following", setup, None)
            .is_ok()
    );
    // An operation that already uses one (made before the rule, or its part
    // replaced since) is in error at once, before anything is generated.
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "radial_drilling".into();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let overview = app.overview(None, &openchuck_app::JobLog::default());
    let status = &overview.items[&openchuck_app::overview::ItemRef::Operation(op)];
    assert_eq!(
        status.state,
        openchuck_app::overview::ItemState::Error,
        "{status:?}"
    );
    assert!(
        status.cause.contains("B-rep only") && status.cause.contains("cube.stl"),
        "{}",
        status.cause
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_23_req_nfr_07_a_set_a_strategy_cannot_use_on_a_step_part_is_an_error_before_generating() {
    // Decision 0209 item 10: on a STEP part, a set the strategy cannot use
    // puts the operation in error at once, with the reason in Messages and
    // a Show link, from the same check generation makes; the Geometry
    // section reads it too. The part is only named as a STEP file: the
    // check reads the project, never the model.
    use openchuck_app::overview::{ItemRef, ItemState, MessageAction, Severity};
    use openchuck_app::project::{RelativePath, SelectionSet, SelectionTarget};
    use openchuck_app::selection::SelectionRole;
    let (dir, mut app, op) = project("step-set-refused");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "helical_finishing".into();
    // Not about free ends (decision record 0344, OI-1396).
    operation
        .parameters
        .insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    operation
        .parameters
        .insert("adaptive_spacing".to_owned(), ParameterValue::Flag(false));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let mut model = app.project().models()[0].clone();
    model.path = RelativePath::new("models/blade.step").unwrap();
    app.execute(Command::Replace(Item::Model(model.clone())))
        .unwrap();
    let set = openchuck_app::project::id::SelectionSetId::new();
    app.execute(Command::Add {
        item: Item::SelectionSet(SelectionSet {
            id: set,
            order: OrderKey::default(),
            name: "Rims".into(),
            model: model.id,
            model_hash: model.hash,
            target: SelectionTarget::Edges([openchuck_app::pick::EdgeId(3)].into()),
            descriptors: Vec::new(),
            stock_to_leave: None,
            colour: None,
            keep_tangent_edges: None,
        }),
        placement: Placement::End,
    })
    .unwrap();
    app.set_operation_selection(op, SelectionRole::Machine, set, true)
        .unwrap();
    let said = "Only edge following follows chosen edges, and face-flow finishing takes them as \
                its guide. Take the edge set 'Rims' out of the operation, or use one of those.";
    let refusals = app.set_refusals(op);
    assert_eq!(refusals.len(), 1);
    assert_eq!(
        (refusals[0].role, refusals[0].set, refusals[0].text.as_str()),
        (SelectionRole::Machine, set, said)
    );
    let overview = app.overview(None, &openchuck_app::JobLog::default());
    let status = &overview.items[&ItemRef::Operation(op)];
    assert_eq!(status.state, ItemState::Error, "{status:?}");
    assert!(status.cause.ends_with(said), "{}", status.cause);
    // In the one form (decision record 0536 section 3): its topic, the
    // operation, then the refusal.
    let message = overview
        .messages
        .iter()
        .find(|m| {
            m.text.split_once("): ").is_some_and(|(lead, rest)| {
                lead.starts_with("Selection set (operation '")
                    && rest.to_lowercase() == said.to_lowercase()
            })
        })
        .expect("the refusal is in Messages");
    assert_eq!(message.severity, Severity::Error);
    assert_eq!(message.source, Some(ItemRef::Operation(op)));
    assert_eq!(
        message.action,
        Some(MessageAction::Show(ItemRef::Operation(op)))
    );
    // Generating refuses with the same words.
    let e = app.start_regenerate().wait().unwrap_err().to_string();
    assert!(e.to_lowercase().contains(&said.to_lowercase()), "{e}");
    // After that generation, Messages says it once.
    let overview = app.overview(None, &openchuck_app::JobLog::default());
    assert_eq!(
        overview
            .messages
            .iter()
            .filter(|m| m.text.to_lowercase().contains(&said.to_lowercase()))
            .count(),
        1,
        "{:?}",
        overview.messages
    );
    // Taken out, nothing is refused.
    app.set_operation_selection(op, SelectionRole::Machine, set, false)
        .unwrap();
    assert!(app.set_refusals(op).is_empty());
    assert!(app.set_refusals(OperationId::new()).is_empty());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_23_req_op_24_checked_facing_on_a_step_part_is_not_refused_before_generating() {
    // Issue #800 (decision 0666, option C): the Facing modes that check
    // their cut against the part (End, Box, a Part extent or a margin) bound
    // a STEP part from its exact faces, so nothing refuses them before
    // generation any more (the interim refusal of #836 is gone). The part is
    // only named as a STEP file: the overview and the form read the project,
    // never the model.
    use openchuck_app::overview::ItemRef;
    use openchuck_app::project::RelativePath;
    let (dir, mut app, op) = project("step-facing-allowed");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "facing".into();
    operation.parameters = [
        ("shape", ParameterValue::Text("end".into())),
        ("stepover", ParameterValue::Number(1.0)),
        ("stepdown", ParameterValue::Number(1.0)),
        ("feed", ParameterValue::Number(600.0)),
        ("plunge_feed", ParameterValue::Number(200.0)),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect();
    app.execute(Command::Replace(Item::Operation(operation.clone())))
        .unwrap();
    let mut model = app.project().models()[0].clone();
    model.path = RelativePath::new("models/subby.step").unwrap();
    app.execute(Command::Replace(Item::Model(model))).unwrap();
    let interim = "does not work on a STEP part yet";
    for (shape, extent, margin) in [
        ("end", "whole_stock", 0.0),
        ("flat", "part", 0.0),
        ("round", "whole_stock", 1.0),
        ("box", "whole_stock", 0.0),
    ] {
        let mut o = operation.clone();
        o.parameters
            .insert("shape".into(), ParameterValue::Text(shape.into()));
        o.parameters
            .insert("extent".into(), ParameterValue::Text(extent.into()));
        o.parameters
            .insert("extent_margin".into(), ParameterValue::Number(margin));
        app.execute(Command::Replace(Item::Operation(o))).unwrap();
        let overview = app.overview(None, &openchuck_app::JobLog::default());
        let cause = &overview.items[&ItemRef::Operation(op)].cause;
        assert!(
            !cause.contains(interim),
            "{shape} {extent} {margin}: {cause}"
        );
        let form = app.parameter_form(op).unwrap();
        assert!(
            form.notes.iter().all(|n| !n.contains(interim)),
            "{:?}",
            form.notes
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_16_ui_06_the_strategy_list_is_ordered_and_each_entry_describes_itself() {
    // Decision 0204 (issue #195): one list, roughing first, finishing next,
    // the specialist strategies last, each with its description; the same
    // text is what the operation panel shows (issue #242).
    let (dir, app, _op) = project("strategy-list");
    let choices = app.strategy_choices();
    let groups: Vec<_> = choices.iter().map(|c| c.group).collect();
    let mut sorted = groups.clone();
    sorted.sort();
    assert_eq!(groups, sorted);
    assert_eq!(choices[0].name, "rotary_roughing");
    assert_eq!(choices.last().unwrap().name, "radial_drilling");
    for c in &choices {
        assert!(!c.description.is_empty(), "{}", c.name);
        assert_eq!(app.strategy_description(&c.name), c.description);
    }
    assert_eq!(app.strategy_description("no_such_strategy"), "");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_02_req_op_07_swarf_says_cut_short_lifts_the_tip_first() {
    // Decision 0491 item 1: on swarf, Cut short lifts the tool's tip clear
    // of an avoid or check set before it stops the pass, so the Geometry
    // section's tooltip says so for swarf only; rotary roughing keeps its
    // own (decision 0043 item 3).
    let (dir, app, _op) = project("cut-short-lifts");
    let swarf = app.strategy_set_options("swarf");
    assert!(swarf.cut_short_lifts_tip && swarf.avoid_and_check && swarf.boundary);
    assert!(!swarf.check_lifts_tool);
    let roughing = app.strategy_set_options("rotary_roughing");
    assert!(roughing.check_lifts_tool && !roughing.cut_short_lifts_tip);
    for c in app.strategy_choices() {
        assert_eq!(
            app.strategy_set_options(&c.name).cut_short_lifts_tip,
            c.name == "swarf",
            "{}",
            c.name
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_11_req_op_03_a_new_roughing_operation_starts_with_a_stock_to_leave() {
    // Decision 0205, option B (the owner's choice, issue 223): rotary
    // roughing added with a tool starts with 10 percent of the tool's
    // diameter, stored on the operation like any value the user set. The
    // 4 mm tool gives 0.4 mm; other strategies, and an operation with no
    // tool yet, start with nothing set.
    let (dir, mut app, op) = project("roughing-default");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let leave = |app: &Application, id| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get("stock_to_leave")
            .cloned()
    };
    let rough = app
        .add_operation("Rough", "rotary_roughing", setup, tool)
        .unwrap();
    assert_eq!(
        leave(&app, rough),
        Some(openchuck_app::project::ParameterValue::Number(0.4))
    );
    let finish = app
        .add_operation("Finish", "helical_finishing", setup, tool)
        .unwrap();
    assert_eq!(leave(&app, finish), None);
    let no_tool = app
        .add_operation("Rough 2", "rotary_roughing", setup, None)
        .unwrap();
    assert_eq!(leave(&app, no_tool), None);
    // One undoable step: undoing removes the operation, value and all.
    app.undo().unwrap();
    assert!(app.project().operation(no_tool).is_none());
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_14_req_sim_08_a_new_operation_cuts_extra_passes_by_region() {
    // Decision 0520 (the owner's choice, relayed, issue 469): a new
    // operation of a strategy with a pass order is written with "by
    // region", like any value the user set; an operation saved without it
    // keeps the old order (the default), and other strategies get nothing.
    let (dir, mut app, op) = project("pass-order-default");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let order = |app: &Application, id| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get(openchuck_path::order::PARAMETER)
            .cloned()
    };
    let by_region = Some(openchuck_app::project::ParameterValue::Text(
        openchuck_path::order::BY_REGION.into(),
    ));
    for strategy in [
        "helical_finishing",
        "rest_machining",
        "simultaneous_finishing",
    ] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        assert_eq!(order(&app, added), by_region, "{strategy}");
    }
    for strategy in ["rotary_roughing", "axial_finishing", "indexed_finishing"] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        assert_eq!(order(&app, added), None, "{strategy}");
    }
    // The operation made before the option has none, so its order is as
    // it was.
    assert_eq!(order(&app, op), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_14_req_sim_08_a_new_finishing_operation_keeps_its_links_low() {
    // Decision 0521 (the owner's choice, relayed, issue 469; amends 0496): a
    // new operation of a strategy with Links between passes is written with
    // "low", like any value the user set; an operation saved without it
    // keeps "retract" (the default), and other strategies get nothing.
    use openchuck_path::axial::parameter::{LINK_HEIGHT, LOW};
    let (dir, mut app, op) = project("link-height-default");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let link = |app: &Application, id| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get(LINK_HEIGHT)
            .cloned()
    };
    let low = Some(openchuck_app::project::ParameterValue::Text(LOW.into()));
    for strategy in [
        "helical_finishing",
        "rest_machining",
        "simultaneous_finishing",
        "axial_finishing",
        "indexed_finishing",
    ] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        assert_eq!(link(&app, added), low, "{strategy}");
    }
    for strategy in ["rotary_roughing", "pencil_finishing", "swarf"] {
        if let Ok(added) = app.add_operation(strategy, strategy, setup, tool) {
            assert_eq!(link(&app, added), None, "{strategy}");
        }
    }
    // The operation made before the option has none, so its links retract
    // as they did.
    assert_eq!(link(&app, op), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_14_req_gc_07_a_saved_finishing_operation_keeps_retracting() {
    // Decision 0521 (the default confirmed by the project owner on 5 Nov
    // 2026, relayed, for the strategies the record names):
    // an operation saved before the option has no `link_height`, so when its
    // project is opened again it keeps retracting, and its toolpath, and so
    // its G-code, is what it was: the same as with Retract chosen.
    use openchuck_path::axial::parameter::{LINK_HEIGHT, RETRACT};
    for strategy in [
        "helical_finishing",
        "rest_machining",
        "simultaneous_finishing",
    ] {
        let (dir, mut app, op) = project(&format!("saved-links-{strategy}"));
        // As an older version saved it: the strategy's own values only. The
        // cube's free ends are not what this test is about (decision 0344).
        let free_ends = [("face_free_ends", ParameterValue::Flag(false))];
        let values: &[(&str, ParameterValue)] = if strategy == "simultaneous_finishing" {
            &[]
        } else {
            &free_ends
        };
        set_strategy(&mut app, op, strategy, values);
        app.save().unwrap();
        drop(app);
        let mut app = Application::open(&dir, Threads::Exactly(2)).unwrap();
        assert_eq!(
            app.project()
                .operation(op)
                .unwrap()
                .parameters
                .get(LINK_HEIGHT),
            None,
            "{strategy}"
        );
        let saved = app.regenerate().unwrap();
        app.set_parameter(op, LINK_HEIGHT, Some(ParameterValue::Text(RETRACT.into())))
            .unwrap();
        let retract = app.regenerate().unwrap();
        assert!(!saved.toolpath.groups.is_empty(), "{strategy}");
        assert_eq!(saved.toolpath, retract.toolpath, "{strategy}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

#[test]
fn req_op_11_a_new_ring_operation_blends_its_steps() {
    // Decision 0545 item 1 (the owner's choice D3, relayed): a new operation
    // of every strategy with Steps between rings is written with "blended";
    // an operation saved without it keeps "sharp" (the default), and other
    // strategies get nothing.
    use openchuck_path::helical::parameter::{BLENDED, RING_STEP};
    let (dir, mut app, op) = project("ring-step-default");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let step = |app: &Application, id| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get(RING_STEP)
            .cloned()
    };
    let blended = Some(openchuck_app::project::ParameterValue::Text(BLENDED.into()));
    for strategy in [
        "helical_finishing",
        "rest_machining",
        "rotary_roughing",
        "facing",
        "simultaneous_finishing",
    ] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        assert_eq!(step(&app, added), blended, "{strategy}");
    }
    for strategy in ["axial_finishing", "indexed_finishing", "pencil_finishing"] {
        if let Ok(added) = app.add_operation(strategy, strategy, setup, tool) {
            assert_eq!(step(&app, added), None, "{strategy}");
        }
    }
    assert_eq!(step(&app, op), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_09_a_new_pencil_operation_starts_its_shortest_cut_at_tool_diameter() {
    // Issue #892 (the owner's answer A): a new pencil clean-up is written
    // with Shortest cut Tool diameter, which follows the operation's tool;
    // a number the user sets is kept, and other strategies get no value.
    use openchuck_path::pencil::pencil_parameter::MIN_LENGTH;
    let (dir, mut app, op) = project("pencil-shortest-cut");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let value = |app: &Application, id, name: &str| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get(name)
            .cloned()
    };
    let added = app
        .add_operation("pencil", openchuck_path::pencil::NAME, setup, tool)
        .unwrap();
    let word = ParameterValue::Text(openchuck_path::params::TOOL_DIAMETER.into());
    assert_eq!(value(&app, added, MIN_LENGTH), Some(word.clone()));
    // The form offers it as a length or Tool diameter, with the tool's
    // diameter to show beside it.
    let diameter = app
        .project()
        .tools()
        .iter()
        .find(|t| Some(t.id) == tool)
        .map(|t| t.tool.diameter.0)
        .unwrap();
    let form = app.parameter_form(added).unwrap();
    let field = form.fields.iter().find(|f| f.name == MIN_LENGTH).unwrap();
    assert_eq!(field.label, "Shortest cut");
    match &field.kind {
        openchuck_app::form::FieldKind::LengthOrTool {
            min, tool_diameter, ..
        } => {
            assert_eq!(*min, Some(0.0));
            assert!((tool_diameter.unwrap() - diameter).abs() < 1e-9);
        }
        other => panic!("{other:?}"),
    }
    // A number is kept as it is, and the word can be chosen again.
    app.set_parameter(added, MIN_LENGTH, Some(ParameterValue::Number(2.5)))
        .unwrap();
    assert_eq!(
        value(&app, added, MIN_LENGTH),
        Some(ParameterValue::Number(2.5))
    );
    app.set_parameter(added, MIN_LENGTH, Some(word.clone()))
        .unwrap();
    assert_eq!(value(&app, added, MIN_LENGTH), Some(word));
    let helical = app
        .add_operation("helical_finishing", "helical_finishing", setup, tool)
        .unwrap();
    assert_eq!(value(&app, helical, MIN_LENGTH), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_28_a_new_face_flow_operation_stays_down_blends_its_ring_steps_and_sets_its_shortest_cut()
{
    // Issue #854 (the owner's answers of 23 Nov 2026, Q2 and the ring
    // joins): a new face-flow operation is written with Stay down between
    // passes on and blended steps between rings, as decision 0545 D3 writes
    // blended steps; one saved without them keeps its program (both off by
    // default), and other strategies get no Stay down.
    use openchuck_path::face_flow::parameter::{AUTOMATIC, PATTERN, SHORTEST_CUT, STAY_DOWN};
    use openchuck_path::helical::parameter::{BLENDED, RING_STEP};
    let (dir, mut app, op) = project("face-flow-defaults");
    // Face flow needs a STEP part.
    let mut model = app.project().models()[0].clone();
    model.path = openchuck_app::project::RelativePath::new("models/blade.step").unwrap();
    app.execute(Command::Replace(Item::Model(model))).unwrap();
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let value = |app: &Application, id, name: &str| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get(name)
            .cloned()
    };
    let added = app
        .add_operation("face_flow", "face_flow", setup, tool)
        .unwrap();
    assert_eq!(
        value(&app, added, STAY_DOWN),
        Some(openchuck_app::project::ParameterValue::Flag(true))
    );
    assert_eq!(
        value(&app, added, RING_STEP),
        Some(openchuck_app::project::ParameterValue::Text(BLENDED.into()))
    );
    assert_eq!(
        value(&app, added, PATTERN),
        Some(openchuck_app::project::ParameterValue::Text(
            AUTOMATIC.into()
        ))
    );
    // Shortest cut starts at Tool diameter (Q3; the owner's decision of 23
    // Nov 2026: a true Tool diameter choice that follows the tool).
    assert_eq!(
        value(&app, added, SHORTEST_CUT),
        Some(openchuck_app::project::ParameterValue::Text(
            openchuck_path::params::TOOL_DIAMETER.into()
        ))
    );
    // The form offers it as a length or Tool diameter, with the tool's
    // diameter to show beside it.
    let diameter = app
        .project()
        .tools()
        .iter()
        .find(|t| Some(t.id) == tool)
        .map(|t| t.tool.diameter.0)
        .unwrap();
    let form = app.parameter_form(added).unwrap();
    let field = form.fields.iter().find(|f| f.name == SHORTEST_CUT).unwrap();
    assert_eq!(field.label, "Shortest cut");
    match &field.kind {
        openchuck_app::form::FieldKind::LengthOrTool {
            min, tool_diameter, ..
        } => {
            assert_eq!(*min, Some(0.0));
            assert!((tool_diameter.unwrap() - diameter).abs() < 1e-9);
        }
        other => panic!("{other:?}"),
    }
    // A number and the word are both accepted; another word is refused by
    // name, and the project is unchanged.
    app.set_parameter(added, SHORTEST_CUT, Some(ParameterValue::Number(2.5)))
        .unwrap();
    assert_eq!(
        value(&app, added, SHORTEST_CUT),
        Some(ParameterValue::Number(2.5))
    );
    let word = ParameterValue::Text(openchuck_path::params::TOOL_DIAMETER.into());
    app.set_parameter(added, SHORTEST_CUT, Some(word.clone()))
        .unwrap();
    assert_eq!(value(&app, added, SHORTEST_CUT), Some(word.clone()));
    let refused = app.set_parameter(
        added,
        SHORTEST_CUT,
        Some(ParameterValue::Text("wide".into())),
    );
    assert!(refused.unwrap_err().to_string().contains(SHORTEST_CUT));
    assert_eq!(value(&app, added, SHORTEST_CUT), Some(word));
    let helical = app
        .add_operation("helical_finishing", "helical_finishing", setup, tool)
        .unwrap();
    assert_eq!(value(&app, helical, STAY_DOWN), None);
    assert_eq!(value(&app, helical, SHORTEST_CUT), None);
    assert_eq!(value(&app, helical, PATTERN), None);
    assert_eq!(value(&app, op, STAY_DOWN), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_12_req_gc_07_a_new_simultaneous_operation_has_the_thorough_check_on_and_a_saved_one_keeps_it_off()
 {
    // Decision 0752 (the owner's approval of 5 Dec 2026, OI-2331): a new
    // simultaneous finishing operation is written with the Thorough gouge
    // check on, for every tool; one saved without the setting keeps it off
    // (the schema's default stays off, decision 0545 D3's pattern), so its
    // program is what it was; other strategies get no such setting.
    use openchuck_path::simultaneous::parameter::THOROUGH_CHECK;
    let (dir, mut app, op) = project("thorough-new");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let value = |app: &Application, id| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get(THOROUGH_CHECK)
            .cloned()
    };
    let added = app
        .add_operation(
            "simultaneous_finishing",
            "simultaneous_finishing",
            setup,
            tool,
        )
        .unwrap();
    assert_eq!(
        value(&app, added),
        Some(openchuck_app::project::ParameterValue::Flag(true))
    );
    // The user's own choice is kept: off, once set.
    app.set_parameter(
        added,
        THOROUGH_CHECK,
        Some(openchuck_app::project::ParameterValue::Flag(false)),
    )
    .unwrap();
    assert_eq!(
        value(&app, added),
        Some(openchuck_app::project::ParameterValue::Flag(false))
    );
    // Another strategy has no such setting, and the saved operation (the
    // fixture's, written without it) has none stored.
    let helical = app
        .add_operation("helical_finishing", "helical_finishing", setup, tool)
        .unwrap();
    assert_eq!(value(&app, helical), None);
    assert_eq!(value(&app, op), None);
    // The schema's own default stays off: an operation without the value
    // is generated with the check off.
    let schema = openchuck_path::SimultaneousFinishing.schema();
    assert!(matches!(
        schema.get(THOROUGH_CHECK).map(|p| &p.kind),
        Some(openchuck_path::ParameterKind::Flag { default: false })
    ));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_29_req_gc_07_a_new_operation_has_limit_tool_load_on_and_a_saved_one_keeps_it_off() {
    // Decision 0698, Q7 A (the owner's answer of 25 Nov 2026): Limit tool
    // load is on for a new operation of every strategy that offers it,
    // written into the operation; one saved without the setting keeps it
    // off (the schema's default stays off, decision 0545 D3's pattern), so
    // its program is what it was; a strategy without it gets none.
    use openchuck_path::load_relief::parameter::LIMIT_TOOL_LOAD;
    let (dir, mut app, op) = project("limit-tool-load-new");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let value = |app: &Application, id| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get(LIMIT_TOOL_LOAD)
            .cloned()
    };
    let on = Some(ParameterValue::Flag(true));
    for strategy in [
        "rotary_roughing",
        "helical_finishing",
        "axial_finishing",
        "indexed_finishing",
        "simultaneous_finishing",
    ] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        assert_eq!(value(&app, added), on, "{strategy}");
        let schema = app.strategies().get(strategy).unwrap().schema();
        assert!(
            matches!(
                schema.get(LIMIT_TOOL_LOAD).map(|p| &p.kind),
                Some(openchuck_path::ParameterKind::Flag { default: false })
            ),
            "{strategy}"
        );
    }
    let last = app
        .add_operation("helical_finishing", "helical_finishing", setup, tool)
        .unwrap();
    // The user's own choice is kept: off, once set.
    app.set_parameter(last, LIMIT_TOOL_LOAD, Some(ParameterValue::Flag(false)))
        .unwrap();
    assert_eq!(value(&app, last), Some(ParameterValue::Flag(false)));
    // A strategy without the setting has none, and the saved operation (the
    // fixture's, written without it) has none stored.
    let pencil = app
        .add_operation("pencil_finishing", "pencil_finishing", setup, tool)
        .unwrap();
    assert_eq!(value(&app, pencil), None);
    assert_eq!(value(&app, op), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_gc_07_a_saved_ring_operation_keeps_sharp_steps() {
    // Decision 0545 item 1: a ring operation saved before the setting has
    // no `ring_step`, so when its project is opened again its steps are
    // sharp and its toolpath, and so its G-code, is what it was: the same
    // as with Sharp chosen.
    use openchuck_path::helical::parameter::{PASS_SHAPE, RING_STEP, RINGS, SHARP};
    for strategy in ["helical_finishing", "rotary_roughing"] {
        let (dir, mut app, op) = project(&format!("saved-rings-{strategy}"));
        let rings = ParameterValue::Text(RINGS.into());
        let free_ends = ParameterValue::Flag(false);
        let values: Vec<(&str, ParameterValue)> = if strategy == "helical_finishing" {
            vec![(PASS_SHAPE, rings), ("face_free_ends", free_ends)]
        } else {
            vec![(PASS_SHAPE, rings)]
        };
        set_strategy(&mut app, op, strategy, &values);
        app.save().unwrap();
        drop(app);
        let mut app = Application::open(&dir, Threads::Exactly(2)).unwrap();
        assert_eq!(
            app.project()
                .operation(op)
                .unwrap()
                .parameters
                .get(RING_STEP),
            None,
            "{strategy}"
        );
        let saved = app.regenerate().unwrap();
        app.set_parameter(op, RING_STEP, Some(ParameterValue::Text(SHARP.into())))
            .unwrap();
        let sharp = app.regenerate().unwrap();
        assert!(!saved.toolpath.groups.is_empty(), "{strategy}");
        assert_eq!(saved.toolpath, sharp.toolpath, "{strategy}");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// `op` turned into `strategy` with the given values.
fn set_strategy(
    app: &mut Application,
    op: OperationId,
    strategy: &str,
    values: &[(&str, ParameterValue)],
) {
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = strategy.into();
    operation.parameters = values
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone()))
        .collect();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
}

#[test]
fn req_op_24_req_ui_07_facing_forms_show_only_the_selected_modes_settings() {
    let (dir, mut app, op) = project("facing-mode-form");
    set_strategy(
        &mut app,
        op,
        "facing",
        &[("shape", ParameterValue::Text("end".into()))],
    );
    let form = app.parameter_form(op).unwrap();
    assert!(!form.fields.iter().any(|f| f.name == "size"));
    assert!(!form.fields.iter().any(|f| f.name == "arbitrary_faces"));
    assert!(
        form.fields
            .iter()
            .any(|f| f.name == "stepover" && f.label == "Stepover (slice thickness along X)")
    );
    assert!(
        form.fields
            .iter()
            .any(|f| f.name == "stepdown" && f.label == "Stepdown (band along the tool)")
    );
    set_strategy(
        &mut app,
        op,
        "facing",
        &[("shape", ParameterValue::Text("box".into()))],
    );
    let form = app.parameter_form(op).unwrap();
    assert!(!form.fields.iter().any(|f| f.name == "size"));
    assert!(form.fields.iter().any(|f| f.name == "arbitrary_faces"));
    set_strategy(
        &mut app,
        op,
        "facing",
        &[("shape", ParameterValue::Text("flat".into()))],
    );
    let form = app.parameter_form(op).unwrap();
    assert!(form.fields.iter().any(|f| f.name == "size"));
    assert!(!form.fields.iter().any(|f| f.name == "layer_distribution"));
    assert!(!form.fields.iter().any(|f| f.name == "arbitrary_faces"));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_24_req_ui_07_all_four_is_one_undoable_edit_preserving_offsets_and_rows() {
    let (dir, mut app, op) = project("facing-all-four");
    let rows = r#"[{"angle":130,"offset":9},{"angle":40,"offset":null}]"#;
    set_strategy(
        &mut app,
        op,
        "facing",
        &[
            ("shape", ParameterValue::Text("box".into())),
            ("positive_z", ParameterValue::Flag(true)),
            ("positive_z_from_part", ParameterValue::Flag(false)),
            ("positive_z_offset", ParameterValue::Number(9.)),
            ("arbitrary_faces", ParameterValue::Text(rows.into())),
        ],
    );
    let before = app.project().operation(op).unwrap().clone();
    app.select_all_facing_sides(op).unwrap();
    let after = app.project().operation(op).unwrap().clone();
    for side in ["positive_z", "positive_y", "negative_z", "negative_y"] {
        assert_eq!(
            after.parameters.get(side),
            Some(&ParameterValue::Flag(true))
        );
    }
    assert_eq!(
        after.parameters.get("positive_z_offset"),
        Some(&ParameterValue::Number(9.))
    );
    assert_eq!(
        after.parameters.get("positive_z_from_part"),
        Some(&ParameterValue::Flag(false))
    );
    assert_eq!(
        after.parameters.get("arbitrary_faces"),
        Some(&ParameterValue::Text(rows.into()))
    );
    assert!(app.undo().unwrap());
    assert_eq!(app.project().operation(op), Some(&before));
    assert!(app.redo().unwrap());
    assert_eq!(app.project().operation(op), Some(&after));
    set_strategy(
        &mut app,
        op,
        "facing",
        &[("shape", ParameterValue::Text("round".into()))],
    );
    assert!(app.select_all_facing_sides(op).is_err());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_24_req_ui_07_reset_plane_restores_part_derivation_in_one_undoable_edit() {
    let (dir, mut app, op) = project("facing-reset-plane");
    set_strategy(
        &mut app,
        op,
        "facing",
        &[
            ("shape", ParameterValue::Text("box".into())),
            ("positive_z", ParameterValue::Flag(true)),
            ("positive_z_from_part", ParameterValue::Flag(false)),
            ("positive_z_offset", ParameterValue::Number(9.)),
        ],
    );
    let before = app.project().operation(op).unwrap().clone();
    // Clearing typed manual text stays a required manual draft. Reset is
    // the distinct action that returns the target to model derivation.
    app.set_parameter(op, "positive_z_offset", None).unwrap();
    assert_eq!(
        app.project()
            .operation(op)
            .unwrap()
            .parameters
            .get("positive_z_from_part"),
        Some(&ParameterValue::Flag(false))
    );
    assert!(app.undo().unwrap());
    app.reset_parameter(op, "positive_z_offset").unwrap();
    let after = app.project().operation(op).unwrap().clone();
    assert_eq!(
        after.parameters.get("positive_z_from_part"),
        Some(&ParameterValue::Flag(true))
    );
    assert!(!after.parameters.contains_key("positive_z_offset"));
    assert!(
        !app.parameter_form(op)
            .unwrap()
            .fields
            .iter()
            .any(|f| f.name == "positive_z_offset")
    );
    assert!(app.undo().unwrap());
    assert_eq!(app.project().operation(op), Some(&before));
    assert!(app.redo().unwrap());
    assert_eq!(app.project().operation(op), Some(&after));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_24_req_ui_07_standard_face_controls_show_machine_a_sense() {
    let (dir, mut app, op) = project("facing-face-a-labels");
    set_strategy(
        &mut app,
        op,
        "facing",
        &[("shape", ParameterValue::Text("box".into()))],
    );
    for (sense, angles) in [
        (
            openchuck_types::machine::ASense::Positive,
            [0, 90, 180, 270],
        ),
        (
            openchuck_types::machine::ASense::Negative,
            [0, -90, -180, -270],
        ),
    ] {
        let mut machine = MachineProfile::example_x_rotary();
        machine.a_sense = sense;
        app.execute(Command::SetMachine(Some(Box::new(machine))))
            .unwrap();
        let form = app.parameter_form(op).unwrap();
        for ((name, face), angle) in [
            ("positive_z", "+Z"),
            ("positive_y", "+Y"),
            ("negative_z", "−Z"),
            ("negative_y", "−Y"),
        ]
        .into_iter()
        .zip(angles)
        {
            let label = &form.fields.iter().find(|f| f.name == name).unwrap().label;
            assert_eq!(label, &format!("{face} (A {angle}°)"));
        }
    }
    app.execute(Command::SetMachine(None)).unwrap();
    let form = app.parameter_form(op).unwrap();
    assert!(
        !form
            .fields
            .iter()
            .find(|f| f.name == "positive_y")
            .unwrap()
            .label
            .contains("90")
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_24_req_set_09_facing_receives_whole_part_stock_and_separate_protections() {
    use openchuck_types::workholding::{HeldRegion, Tab, TabEnd, TabLayout, TabShape};
    #[derive(Debug)]
    struct InspectFacing;
    impl Strategy for InspectFacing {
        fn name(&self) -> &str {
            "facing"
        }
        fn label(&self) -> &str {
            "Facing input inspection"
        }
        fn description(&self) -> &str {
            "Requirement test of whole-setup inputs."
        }
        fn schema(&self) -> ParameterSchema {
            openchuck_path::Facing.schema()
        }
        fn passes(
            &self,
            input: &StrategyInput<'_>,
            _: &Parameters,
            _: &JobContext<'_>,
        ) -> openchuck_path::Result<Vec<Pass>> {
            let setup = input.facing.unwrap();
            // The protected composite extends to X=-7 and +17; it must not
            // replace the placed part used to derive the end target.
            let x = setup
                .part
                .vertices
                .iter()
                .map(|p| p.x)
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                    (lo.min(x), hi.max(x))
                });
            assert_eq!(x, (0., 10.));
            assert_eq!(setup.held, [Some((-7., -6.)), None]);
            assert_eq!(setup.tabs.len(), 1);
            assert_eq!(setup.protected.len(), 2);
            assert_eq!(setup.projection_error, Some(0.));
            assert_eq!(setup.tool.diameter.0, 4.);
            assert_eq!(setup.machine, &MachineProfile::example_x_rotary());
            assert!(matches!(setup.stock,Stock::Cylinder {length,..} if length.0==24.));
            assert!(input.surface.bounds().min.x < 0.);
            assert!(setup.tabs[0].contains(openchuck_types::geometry::Point3::new(16., 0., 0.)));
            Err(openchuck_path::PathError::Strategy(
                "whole facing inputs inspected".into(),
            ))
        }
    }
    let (dir, mut app, op) = project("facing-whole-inputs");
    let id = app.project().operation(op).unwrap().setup;
    let mut setup = app.project().setup(id).unwrap().clone();
    setup.stock = Some(Stock::Cylinder {
        diameter: Millimetres(20.),
        length: Millimetres(24.),
        x_start: Millimetres(-7.),
    });
    setup.workholding.start = Some(HeldRegion {
        length: Millimetres(1.),
        diameter: None,
    });
    setup.workholding.tabs = vec![Tab {
        x_start: Millimetres(100.),
        length: Millimetres(2.),
        shape: TabShape::Cylinder {
            diameter: Millimetres(6.),
        },
        layout: TabLayout::OnAxis,
        auto: Some(TabEnd::Tail),
    }];
    app.execute(Command::Replace(Item::Setup(setup))).unwrap();
    // Whole-setup proof context belongs to explicitly restricted/new Facing,
    // not legacy Whole stock/zero-margin operations.
    set_strategy(
        &mut app,
        op,
        "facing",
        &[
            ("size", ParameterValue::Number(6.)),
            ("extent", ParameterValue::Text("part".into())),
        ],
    );
    let mut registry = openchuck_path::Registry::new();
    registry.register(Arc::new(InspectFacing)).unwrap();
    let cancel = openchuck_types::job::CancelToken::new();
    let context = JobContext::new(&cancel, &openchuck_types::job::NoProgress);
    let error =
        openchuck_app::operation::generate_operation(&dir, app.project(), op, &registry, &context)
            .unwrap_err();
    assert!(
        error.to_string().contains("whole facing inputs inspected"),
        "{error}"
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_24_the_default_distance_past_the_stock_follows_the_tool() {
    use openchuck_path::extend::parameter as extend;
    let (dir, mut app, op) = project("extend-default");
    set_strategy(&mut app, op, "helical_finishing", &[]);
    // A tenth of the 4 mm ball's diameter (decision 0212 part B item 2),
    // given to the strategy and shown in the inspector as the default.
    let operation = app.project().operation(op).unwrap().clone();
    let resolved = parameter_values(app.project(), &operation, app.strategies()).unwrap();
    assert_eq!(
        resolved.values.get(extend::EXTEND_DISTANCE),
        Some(&openchuck_path::ParameterValue::Number(0.4))
    );
    let form = app.parameter_form(op).unwrap();
    let field = form
        .fields
        .iter()
        .find(|f| f.name == extend::EXTEND_DISTANCE)
        .unwrap();
    assert_eq!(field.value, Some(ParameterValue::Number(0.4)));
    assert_eq!(field.source, openchuck_app::form::Source::Default);
    // A value set on the operation wins.
    app.execute(Command::SetParameter {
        operation: op,
        name: extend::EXTEND_DISTANCE.into(),
        value: Some(ParameterValue::Number(1.5)),
    })
    .unwrap();
    let operation = app.project().operation(op).unwrap().clone();
    let resolved = parameter_values(app.project(), &operation, app.strategies()).unwrap();
    assert_eq!(
        resolved.values.get(extend::EXTEND_DISTANCE),
        Some(&openchuck_path::ParameterValue::Number(1.5))
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_24_req_nfr_12_a_path_past_the_machines_travel_is_refused() {
    use openchuck_path::extend::parameter as extend;
    use openchuck_types::kinematics::RotaryFrame;
    let (dir, mut app, op) = project("extend-travel");
    // Put the far stock edge beyond the part. The extension must be what
    // exceeds travel; the unextended part and safe boundary must still fit.
    let setup_id = app.project().operation(op).unwrap().setup;
    let mut setup = app.project().setup(setup_id).unwrap().clone();
    setup.stock = Some(Stock::Cylinder {
        diameter: Millimetres(20.0),
        length: Millimetres(24.0),
        x_start: Millimetres(-7.0),
    });
    app.execute(Command::Replace(Item::Setup(setup))).unwrap();
    let far = [(extend::EXTEND, ParameterValue::Text(extend::FAR_END.into()))];
    set_strategy(&mut app, op, "helical_finishing", &far);
    let first = app.regenerate().unwrap();
    // The furthest the extended path goes along the axis, in machine X.
    let mut machine = app.project().machine().unwrap().clone();
    let frame = RotaryFrame::of_profile(&machine);
    let furthest = first.toolpath.groups[0]
        .segments
        .iter()
        .map(|s| frame.on_axis(Millimetres(s.end.tip.x)).x)
        .fold(f64::NEG_INFINITY, f64::max);
    // A machine whose travel stops half a millimetre short of it.
    machine.travel.max.x = furthest - 0.5;
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    let e = app.regenerate().unwrap_err().to_string();
    assert!(
        e.contains("beyond the machine's travel") && e.contains("0.500 mm"),
        "{e}"
    );
    // Not extended, the same operation fits.
    set_strategy(&mut app, op, "helical_finishing", &[]);
    app.regenerate().unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Exercise the host route before Facing-specific verification context existed.
/// The already-checked legacy pass planner and normal host services are shared;
/// an alias bypasses only the Facing-context block in operation generation.
#[derive(Debug)]
struct PreScopeFacing(&'static str);
impl Strategy for PreScopeFacing {
    fn name(&self) -> &str {
        self.0
    }
    fn label(&self) -> &str {
        openchuck_path::Facing.label()
    }
    fn description(&self) -> &str {
        "Legacy Facing host route for OP-24/GC-07."
    }
    fn group(&self) -> openchuck_path::StrategyGroup {
        openchuck_path::Facing.group()
    }
    fn schema(&self) -> ParameterSchema {
        openchuck_path::Facing.schema()
    }
    fn passes(
        &self,
        input: &StrategyInput<'_>,
        p: &Parameters,
        ctx: &JobContext<'_>,
    ) -> openchuck_path::Result<Vec<Pass>> {
        assert!(input.facing.is_none());
        openchuck_path::Facing.passes(input, p, ctx)
    }
}

#[test]
fn req_op_24_req_gc_07_legacy_default_imported_stock_keeps_the_pre_scope_refusal() {
    use openchuck_types::geometry::Point3;
    use openchuck_types::mesh::TriangleMesh;
    let (dir, mut app, op) = project("facing-legacy-imported-refusal");
    app.register_strategy(Arc::new(PreScopeFacing("pre_scope_facing")))
        .unwrap();
    let id = app.project().operation(op).unwrap().setup;
    let mut setup = app.project().setup(id).unwrap().clone();
    setup.stock = Some(Stock::Imported {
        mesh: TriangleMesh {
            vertices: vec![
                Point3::new(0., 0., 0.),
                Point3::new(1., 0., 0.),
                Point3::new(0., 1., 0.),
            ],
            triangles: vec![[0, 1, 2]],
        },
    });
    let parameters = [("size", ParameterValue::Number(7.))];
    // SET-04 rejects this stock while applying the setup, before either
    // strategy can generate it. Preserve that pre-existing refusal, not a
    // newly invented ability to machine imported stock.
    set_strategy(&mut app, op, "pre_scope_facing", &parameters);
    let before = app
        .execute(Command::Replace(Item::Setup(setup.clone())))
        .unwrap_err();
    assert!(
        before
            .to_string()
            .contains("imported stock is not available yet"),
        "{before}"
    );
    set_strategy(&mut app, op, "facing", &parameters);
    let after = app
        .execute(Command::Replace(Item::Setup(setup)))
        .unwrap_err();
    assert_eq!(after.to_string(), before.to_string());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_24_req_gc_07_req_set_09_legacy_default_with_workholding_matches_pre_scope_output() {
    use openchuck_types::workholding::HeldRegion;
    let (dir, mut app, op) = project("facing-legacy-held-output");
    app.register_strategy(Arc::new(PreScopeFacing("pre_scope_facing")))
        .unwrap();
    let id = app.project().operation(op).unwrap().setup;
    let mut setup = app.project().setup(id).unwrap().clone();
    setup.workholding.start = Some(HeldRegion {
        length: Millimetres(1.),
        diameter: None,
    });
    app.execute(Command::Replace(Item::Setup(setup))).unwrap();
    let token = openchuck_types::job::CancelToken::new();
    let context = JobContext::new(&token, &openchuck_types::job::NoProgress);
    // Adaptive spacing is on for a new flat Facing operation, which changes
    // the output on purpose (decision record 0239; OI-1453); one saved
    // before it is migrated to off (project schema 25), as compared here.
    // The frozen strategy borrows Facing's schema and passes, so it is told
    // the same.
    let parameters = [
        ("size", ParameterValue::Number(7.)),
        ("angles", ParameterValue::Text("0,90".into())),
        ("adaptive_spacing", ParameterValue::Flag(false)),
    ];
    set_strategy(&mut app, op, "pre_scope_facing", &parameters);
    let before = openchuck_app::operation::generate_operation(
        &dir,
        app.project(),
        op,
        app.strategies(),
        &context,
    )
    .unwrap();
    set_strategy(&mut app, op, "facing", &parameters);
    let after = openchuck_app::operation::generate_operation(
        &dir,
        app.project(),
        op,
        app.strategies(),
        &context,
    )
    .unwrap();
    assert_eq!(after, before);
    // Observe the same Facing port through a delegating strategy. Legacy
    // defaults need neither projection bounds nor a new verification context;
    // workholding is still carried by the existing composite/keep-out route.
    let mut registry = openchuck_path::Registry::new();
    registry
        .register(Arc::new(PreScopeFacing("facing")))
        .unwrap();
    let observed =
        openchuck_app::operation::generate_operation(&dir, app.project(), op, &registry, &context)
            .unwrap();
    assert_eq!(observed, before);
    let bytes = |path: &openchuck_app::operation::OperationPath| {
        let warnings = path
            .warnings
            .iter()
            .map(|w| (&w.text, &w.setting))
            .collect::<Vec<_>>();
        let notes = path
            .notes
            .iter()
            .map(|n| (&n.topic, &n.text, n.segment))
            .collect::<Vec<_>>();
        serde_json::to_vec(&(&path.group, notes, warnings)).unwrap()
    };
    assert_eq!(bytes(&after), bytes(&before));
    assert!(after.facing.is_none());
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_04_req_ui_07_turning_adaptive_spacing_on_from_a_saved_zero_asks_for_the_height() {
    // Decision record 0239 item 5: an operation saved with Scallop 0 (which
    // meant off) asks for the height before adaptive spacing is turned on;
    // confirming sets both in one undoable step, and a refused height
    // changes nothing.
    let (dir, mut app, op) = project("adaptive-zero");
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "helical_finishing".into();
    app.execute(Command::Replace(Item::Operation(operation.clone())))
        .unwrap();
    // A new operation (no switch stored) and one with no height asks
    // nothing.
    assert!(!app.adaptive_spacing_needs_height(op));
    app.set_parameter(op, "adaptive_spacing", Some(ParameterValue::Flag(false)))
        .unwrap();
    assert!(!app.adaptive_spacing_needs_height(op));
    app.set_parameter(op, "scallop", Some(ParameterValue::Number(0.0)))
        .unwrap();
    assert!(app.adaptive_spacing_needs_height(op));
    let before = app.project().operation(op).unwrap().clone();
    // Refused: nothing changes.
    assert!(app.enable_adaptive_spacing(op, -1.0).is_err());
    assert_eq!(app.project().operation(op).unwrap(), &before);
    // Confirmed: both at once, a deliberate 0 allowed.
    for height in [0.02, 0.0] {
        app.enable_adaptive_spacing(op, height).unwrap();
        let now = app.project().operation(op).unwrap();
        assert_eq!(
            now.parameters.get("adaptive_spacing"),
            Some(&ParameterValue::Flag(true))
        );
        assert_eq!(
            now.parameters.get("scallop"),
            Some(&ParameterValue::Number(height))
        );
        assert!(!app.adaptive_spacing_needs_height(op));
        // One undo restores both.
        app.undo().unwrap();
        assert_eq!(app.project().operation(op).unwrap(), &before);
    }
    // Turning it off again keeps the chosen height as the Scallop height.
    app.enable_adaptive_spacing(op, 0.03).unwrap();
    app.set_parameter(op, "adaptive_spacing", Some(ParameterValue::Flag(false)))
        .unwrap();
    assert_eq!(
        app.project()
            .operation(op)
            .unwrap()
            .parameters
            .get("scallop"),
        Some(&ParameterValue::Number(0.03))
    );
    std::fs::remove_dir_all(dir).unwrap();
}

/// Sets Entry to `entry` in operation `op`, with the inactive Back-and-forth
/// ramp flag on (a saved operation from before decision 0543), and `extra`.
fn set_entry(
    app: &mut Application,
    op: OperationId,
    entry: &str,
    extra: &[(&str, ParameterValue)],
) {
    let mut operation = app.project().operation(op).unwrap().clone();
    operation
        .parameters
        .insert(names::ENTRY.into(), ParameterValue::Text(entry.into()));
    operation.parameters.insert(
        names::RAMP_BACK_AND_FORTH.into(),
        ParameterValue::Flag(true),
    );
    for (name, value) in extra {
        operation.parameters.insert((*name).into(), value.clone());
    }
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
}

/// Limit tool load's layers use the Maximum ramp angle whatever the Entry,
/// so the form does not call it inactive then (decision record 0774).
#[test]
fn req_op_29_req_op_11_the_maximum_ramp_angle_is_active_with_limit_tool_load() {
    let (dir, mut app, op) = project("ramp-angle-layers");
    let mut active = |on: bool, strategy: &str| {
        let limit = openchuck_path::load_relief::parameter::LIMIT_TOOL_LOAD;
        let mut operation = app.project().operation(op).unwrap().clone();
        operation.strategy = strategy.to_owned();
        app.execute(Command::Replace(Item::Operation(operation)))
            .unwrap();
        set_entry(&mut app, op, "plunge", &[(limit, ParameterValue::Flag(on))]);
        let form = app.parameter_form(op).unwrap();
        let field = form
            .fields
            .iter()
            .find(|f| f.name == names::RAMP_ANGLE_MAX)
            .unwrap();
        !field.label.ends_with("(inactive)")
    };
    assert!(active(true, "helical_finishing"));
    assert!(!active(false, "helical_finishing"));
    // Roughing's extra layer stands level and does not use it.
    assert!(!active(true, "rotary_roughing"));
    drop(dir);
}

/// A pass that only turns the part (one ring) is ramped round itself, A
/// turning the pass's way, from the application (decision 0543): the
/// back-and-forth ramp refused it (#291). The old flag is shown inactive and
/// has no problem under it.
#[test]
fn req_op_11_req_op_15_a_ring_is_ramped_round_itself_from_the_application() {
    let (dir, mut app, op) = project("ramp-ring");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    set_entry(&mut app, op, "ramp", &[]);
    let form = app.parameter_form(op).unwrap();
    let flag = form
        .fields
        .iter()
        .find(|f| f.name == names::RAMP_BACK_AND_FORTH)
        .unwrap();
    assert!(flag.label.ends_with("(inactive)"), "{}", flag.label);
    assert_eq!(flag.problem, None);
    let run = app.start_regenerate().wait().unwrap();
    let segments: Vec<_> = run
        .toolpath
        .groups
        .iter()
        .flat_map(|g| &g.segments)
        .collect();
    let ramp: Vec<_> = segments
        .iter()
        .filter(|s| s.kind == openchuck_types::ir::MoveKind::LeadIn)
        .collect();
    assert!(ramp.len() > 1, "{}", ramp.len());
    // A rises to the first cut point's A (0) only, never back.
    for w in ramp.windows(2) {
        assert!(w[1].end.a.0 >= w[0].end.a.0 - 1e-9);
    }
    assert!(ramp.last().unwrap().end.a.0.abs() < 1e-9);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A STEP part, or a shank wider than the cutter, no longer refuses a ramp
/// before generating: the clearance certificate those refusals stood for is
/// gone (decision 0543 D10), and the ramp follows the pass instead.
#[test]
fn req_op_11_req_nfr_07_a_ramp_on_a_step_part_or_with_a_wider_shank_is_not_refused_up_front() {
    use openchuck_app::overview::{ItemRef, ItemState};
    use openchuck_app::project::RelativePath;
    let (dir, mut app, op) = project("ramp-step-part");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    let mut tool = app.project().tools()[0].clone();
    tool.tool.shank_diameter = Millimetres(6.0);
    app.execute(Command::Replace(Item::Tool(tool))).unwrap();
    // With a wider shank, on the mesh part, it generates.
    set_entry(&mut app, op, "ramp", &[]);
    app.start_regenerate().wait().unwrap();
    // On a STEP part nothing is said against the ramp before generating.
    let mut model = app.project().models()[0].clone();
    model.path = RelativePath::new("models/blisk.step").unwrap();
    app.execute(Command::Replace(Item::Model(model))).unwrap();
    let flag = app
        .parameter_form(op)
        .unwrap()
        .fields
        .into_iter()
        .find(|f| f.name == names::RAMP_BACK_AND_FORTH)
        .unwrap();
    assert_eq!(flag.problem, None);
    let overview = app.overview(None, &openchuck_app::JobLog::default());
    let status = &overview.items[&ItemRef::Operation(op)];
    assert!(
        status.state != ItemState::Error || !status.cause.contains("ramp"),
        "{status:?}"
    );
    assert!(
        overview
            .messages
            .iter()
            .all(|m| !m.text.contains("back-and-forth")),
        "{:?}",
        overview.messages
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A strategy whose only pass is one cut point, as a roughing layer that just
/// touches the part's tip (decision 0204 item 4).
#[derive(Debug)]
struct OnePoint;

impl Strategy for OnePoint {
    fn name(&self) -> &str {
        "one_point"
    }
    fn label(&self) -> &str {
        "One point"
    }
    fn description(&self) -> &str {
        "A strategy for tests."
    }
    fn schema(&self) -> ParameterSchema {
        ParameterSchema::with_common(Vec::new())
    }
    fn passes(
        &self,
        input: &StrategyInput<'_>,
        _: &Parameters,
        _: &JobContext<'_>,
    ) -> openchuck_path::Result<Vec<Pass>> {
        let line = input
            .rotary
            .tool_line(Millimetres(0.0), Degrees(0.0), Millimetres(0.0));
        let c = input.surface.drop_tool(input.tool, &line).into_iter();
        Ok(vec![Pass {
            turn_above: None,
            proven: false,
            helical_pass_start: false,
            low_link: false,
            points: c
                .map(|c| CutPoint {
                    tip: c.tip,
                    a: Degrees(0.0),
                    contact: c.contact,
                })
                .collect(),
            stock: None,
            rapids: Vec::new(),
            plunge_fed: Vec::new(),
        }])
    }
}

/// Decision 0543 D7 (the owner's answer) and decision 0544 item 7: a
/// single-point pass under a ramp is refused, naming the setting, unless
/// Plunge where no ramp fits is on; on, it is plunged, with a note; a tool
/// that cannot plunge is then refused by name, under a ramp or a lead. A
/// saved operation without the setting reads it as off.
#[test]
fn req_op_11_req_nfr_07_allow_single_point_plunge_decides_a_single_point_pass() {
    let (dir, mut app, op) = project("single-point-plunge");
    app.register_strategy(Arc::new(OnePoint)).unwrap();
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "one_point".into();
    operation
        .parameters
        .insert(names::ENTRY.into(), ParameterValue::Text("ramp".into()));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    assert!(
        !app.project()
            .operation(op)
            .unwrap()
            .parameters
            .contains_key(names::ALLOW_SINGLE_POINT_PLUNGE)
    );
    let form = app.parameter_form(op).unwrap();
    let field = form
        .fields
        .iter()
        .find(|f| f.name == names::ALLOW_SINGLE_POINT_PLUNGE)
        .unwrap();
    assert_eq!(field.label, "Plunge where no ramp fits");
    assert_eq!(field.value, Some(ParameterValue::Flag(false)));
    assert_eq!(
        field.section,
        openchuck_app::form::FormSection::EntryLinksAndRetract
    );
    let e = app.start_regenerate().wait().unwrap_err().to_string();
    assert!(
        e.contains("is a single point") && e.contains("Turn on Plunge where no ramp fits"),
        "{e}"
    );
    // In the one form of decision 0536: the topic, then the operation.
    assert!(e.starts_with("Ramp entry (operation '"), "{e}");
    app.set_parameter(
        op,
        names::ALLOW_SINGLE_POINT_PLUNGE,
        Some(ParameterValue::Flag(true)),
    )
    .unwrap();
    let run = app.start_regenerate().wait().unwrap();
    assert!(
        run.toolpath
            .groups
            .iter()
            .flat_map(|g| &g.segments)
            .any(|s| s.kind == openchuck_types::ir::MoveKind::Plunge)
    );
    // A tool that cannot cut straight down is refused by name, under a ramp
    // and under a lead.
    let mut tool = app.project().tools()[0].clone();
    tool.tool.centre_cutting = Some(false);
    app.execute(Command::Replace(Item::Tool(tool))).unwrap();
    for entry in ["ramp", "lead"] {
        app.set_parameter(op, names::ENTRY, Some(ParameterValue::Text(entry.into())))
            .unwrap();
        let e = app.start_regenerate().wait().unwrap_err().to_string();
        assert!(
            e.contains("'4 mm ball' cannot cut straight down") && e.contains("single point"),
            "{entry}: {e}"
        );
        assert!(e.contains(" entry (operation '"), "{entry}: {e}");
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// One line of cuts along X at A 0, across the cube's top (a test strategy).
#[derive(Debug)]
struct OneLine;

impl Strategy for OneLine {
    fn name(&self) -> &str {
        "one_line"
    }
    fn label(&self) -> &str {
        "One line"
    }
    fn description(&self) -> &str {
        "A strategy for tests."
    }
    fn schema(&self) -> ParameterSchema {
        ParameterSchema::with_common(Vec::new())
    }
    fn passes(
        &self,
        input: &StrategyInput<'_>,
        _: &Parameters,
        _: &JobContext<'_>,
    ) -> openchuck_path::Result<Vec<Pass>> {
        let points = (-8..=8)
            .filter_map(|i| {
                let line = input.rotary.tool_line(
                    Millimetres(0.5 * f64::from(i)),
                    Degrees(0.0),
                    Millimetres(0.0),
                );
                let c = input.surface.drop_tool(input.tool, &line)?;
                Some(CutPoint {
                    tip: c.tip,
                    a: Degrees(0.0),
                    contact: c.contact,
                })
            })
            .collect();
        Ok(vec![Pass {
            turn_above: None,
            proven: false,
            helical_pass_start: false,
            low_link: false,
            points,
            stock: None,
            rapids: Vec::new(),
            plunge_fed: Vec::new(),
        }])
    }
}

/// A tool that cannot cut straight down is refused only where a pass is
/// entered by a straight plunge into the stock (a single point, a ring on
/// the rotary axis, a face nub: decision 0543 D7, decision 0544 item 7). The
/// descent through air at the approach distance that every lead-in makes is
/// not a plunge into the stock: such a tool generates a ramp on a line or
/// round a ring.
#[test]
fn req_op_11_a_tool_that_cannot_plunge_still_ramps_where_nothing_plunges_into_stock() {
    let (dir, mut app, op) = project("no-plunge-lead-ramp");
    app.register_strategy(Arc::new(OneRing)).unwrap();
    app.register_strategy(Arc::new(OneLine)).unwrap();
    let mut tool = app.project().tools()[0].clone();
    tool.tool.centre_cutting = Some(false);
    app.execute(Command::Replace(Item::Tool(tool))).unwrap();
    // A lead on a line whose descent to its arc's start goes through the
    // stock is refused for such a tool (the next test); this project's
    // stock stands above its line, so only the ramps are here.
    for (strategy, entry) in [("one_line", "ramp"), ("one_ring", "ramp")] {
        let mut operation = app.project().operation(op).unwrap().clone();
        operation.strategy = strategy.into();
        app.execute(Command::Replace(Item::Operation(operation)))
            .unwrap();
        set_entry(&mut app, op, entry, &[]);
        let run = app.start_regenerate().wait();
        assert!(
            run.is_ok(),
            "{strategy}, {entry}: {:?}",
            run.err().map(|e| e.to_string())
        );
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A lead whose descent to its arc's start goes down through the stock,
/// where the stock stands above the arc (here the stock is 20 mm across
/// round a 10 mm cube), cuts on its way down: it is refused, naming the pass
/// and the tool, for a tool that cannot cut straight down, as a Plunge
/// entry is, and generates for one that can (decision 0544, the
/// coordinator's answer of 9 Nov 2026; main never refused it). The descent
/// through air is not listed (`openchuck-path` `lead_follows.rs`).
#[test]
fn req_op_11_a_line_lead_whose_descent_goes_through_the_stock_needs_a_tool_that_can_plunge() {
    let (dir, mut app, op) = project("lead-through-stock");
    app.register_strategy(Arc::new(OneLine)).unwrap();
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "one_line".into();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    set_entry(&mut app, op, "lead", &[]);
    app.start_regenerate()
        .wait()
        .unwrap_or_else(|e| panic!("a tool that can plunge: {e}"));
    let mut tool = app.project().tools()[0].clone();
    tool.tool.centre_cutting = Some(false);
    app.execute(Command::Replace(Item::Tool(tool))).unwrap();
    let e = app.start_regenerate().wait().unwrap_err().to_string();
    assert!(
        e.contains("pass 1") && e.contains("'4 mm ball' cannot cut straight down"),
        "{e}"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Links between passes (decision 0496, issue #524): the inspector form of
/// axial and indexed finishing offers it, in the Entry, links and retract
/// section of specification section 8 (UI-07), with its choice and default.
#[test]
fn req_ui_07_req_op_14_links_between_passes_is_offered_in_entry_links_and_retract() {
    use openchuck_app::form::{FieldKind, FormSection};
    for strategy in ["axial_finishing", "indexed_finishing"] {
        let (dir, mut app, op) = project(&format!("links-{strategy}"));
        let mut operation = app.project().operation(op).unwrap().clone();
        operation.strategy = strategy.into();
        app.execute(Command::Replace(Item::Operation(operation)))
            .unwrap();
        let form = app.parameter_form(op).unwrap();
        let field = form
            .fields
            .iter()
            .find(|f| f.name == "link_height")
            .unwrap_or_else(|| panic!("{strategy}: no Links between passes field"));
        assert_eq!(field.label, "Links between passes", "{strategy}");
        assert_eq!(
            field.section,
            FormSection::EntryLinksAndRetract,
            "{strategy}"
        );
        assert!(
            matches!(&field.kind, FieldKind::Choice { options } if options == &["retract", "low"]),
            "{strategy}: {:?}",
            field.kind
        );
        assert_eq!(
            field.value,
            Some(ParameterValue::Text("retract".into())),
            "{strategy}"
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Every parameter whose name says it is about links is placed in the Entry,
/// links and retract section, whichever strategy offers it (UI-07), so a
/// strategy that adds the option later gets the same place.
#[test]
fn req_ui_07_every_link_parameter_is_in_the_links_section() {
    use openchuck_app::form::FormSection;
    let (dir, app, _) = project("links-all");
    let mut seen = 0;
    for strategy in app.strategies().iter() {
        for spec in &strategy.schema().parameters {
            if spec.name.contains("link") {
                seen += 1;
                assert_eq!(
                    FormSection::of(&spec.name),
                    FormSection::EntryLinksAndRetract,
                    "{}: {}",
                    strategy.name(),
                    spec.name
                );
            }
        }
    }
    assert!(seen >= 3, "axial, indexed and facing offer it: {seen}");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A strategy whose path depends on something the cache key does not hold:
/// a stand-in for a change that should make an operation stale but does not
/// (issue #559).
#[derive(Debug)]
struct HiddenRing(Arc<std::sync::atomic::AtomicU32>);

impl Strategy for HiddenRing {
    fn name(&self) -> &str {
        "hidden_ring"
    }
    fn label(&self) -> &str {
        "Hidden ring"
    }
    fn description(&self) -> &str {
        "A strategy for tests whose path depends on a value outside its key."
    }
    fn schema(&self) -> ParameterSchema {
        ParameterSchema::with_common(Vec::new())
    }
    fn passes(
        &self,
        input: &StrategyInput<'_>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> openchuck_path::Result<Vec<Pass>> {
        let steps = self.0.load(std::sync::atomic::Ordering::Relaxed);
        let mut passes = OneRing.passes(input, parameters, context)?;
        for pass in &mut passes {
            pass.points.truncate(37 - steps as usize);
        }
        Ok(passes)
    }
}

/// "Regenerate all" (issue #559, decision 0711) makes every operation
/// again whatever the cache holds, with the same toolpath when nothing was
/// missed (GC-07), and warns, naming the operation and what a report needs,
/// when a kept toolpath differs from the one made again: a change the key
/// did not notice. The new toolpath is the one kept from then on.
#[test]
fn req_ui_09_req_gc_07_regenerate_all_makes_every_operation_again_and_says_when_one_differs() {
    let (dir, mut app, ring) = project("regenerate-all");
    let hidden = Arc::new(std::sync::atomic::AtomicU32::new(0));
    app.register_strategy(Arc::new(OneRing)).unwrap();
    app.register_strategy(Arc::new(HiddenRing(Arc::clone(&hidden))))
        .unwrap();
    let mut second = app.project().operation(ring).unwrap().clone();
    second.id = OperationId::new();
    second.name = "Hidden".into();
    second.strategy = "hidden_ring".into();
    app.execute(Command::Add {
        item: Item::Operation(second.clone()),
        placement: Placement::End,
    })
    .unwrap();
    let first = app.regenerate().unwrap();
    assert_eq!(first.generated.len(), 2);
    assert!(app.regenerate().unwrap().generated.is_empty());

    // Nothing missed: both made again, the same toolpath, no warning.
    let all = app.start_regenerate_all().wait().unwrap();
    assert_eq!(all.generated, vec![ring, second.id]);
    assert!(all.reused.is_empty());
    assert_eq!(all.toolpath, first.toolpath);
    assert!(
        !all.warnings.iter().any(|w| w.contains("not noticed")),
        "{:?}",
        all.warnings
    );

    // A change the key does not see: generating reuses the old path ...
    hidden.store(6, std::sync::atomic::Ordering::Relaxed);
    let stale = app.regenerate().unwrap();
    assert!(stale.generated.is_empty());
    assert_eq!(stale.toolpath, first.toolpath);
    // ... and Regenerate all makes it again and says so, for that one only.
    let forced = app.start_regenerate_all().wait().unwrap();
    assert_ne!(forced.toolpath, first.toolpath);
    let said: Vec<&String> = forced
        .warnings
        .iter()
        .filter(|w| w.contains("not noticed"))
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    let warning = said[0];
    assert!(
        warning.starts_with("Regenerate all (operation 'Hidden'): "),
        "{warning}"
    );
    assert!(warning.contains("Please report it"), "{warning}");
    assert!(warning.contains(env!("CARGO_PKG_VERSION")), "{warning}");
    assert!(warning.contains("moves kept"), "{warning}");
    // The new path is the one kept from then on.
    let after = app.regenerate().unwrap();
    assert!(after.generated.is_empty());
    assert_eq!(after.toolpath, forced.toolpath);
    std::fs::remove_dir_all(&dir).unwrap();
}

/// When "Regenerate all" makes a toolpath differently under the same key,
/// the files posted from the old toolpath are dropped, with or without a post
/// chosen for that run, so posting afterwards makes them again from the new
/// one (decision 0711; GC-07). A run that makes every toolpath the same
/// drops nothing.
#[test]
fn req_gc_07_req_ui_09_a_toolpath_made_differently_drops_the_files_posted_from_the_old_one() {
    let (dir, mut app, ring) = project("regenerate-all-posted");
    let hidden = Arc::new(std::sync::atomic::AtomicU32::new(0));
    app.register_strategy(Arc::new(OneRing)).unwrap();
    app.register_strategy(Arc::new(HiddenRing(Arc::clone(&hidden))))
        .unwrap();
    let mut operation = app.project().operation(ring).unwrap().clone();
    operation.strategy = "hidden_ring".into();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let post = openchuck_app::PostSelection::parse("linuxcnc");
    app.set_post(Some(post.clone()));
    let first = app.regenerate().unwrap();
    assert!(!first.gcode.is_empty());
    let posts = app.posts_made();
    let replaced = app.toolpaths_replaced();

    // The same toolpaths: nothing dropped, the posted files reused after.
    app.set_post(None);
    app.start_regenerate_all().wait().unwrap();
    assert_eq!(app.toolpaths_replaced(), replaced);
    app.set_post(Some(post.clone()));
    assert_eq!(app.regenerate().unwrap().gcode, first.gcode);
    assert_eq!(app.posts_made(), posts, "reused");

    // A change the key does not see, made again with no post chosen ...
    hidden.store(6, std::sync::atomic::Ordering::Relaxed);
    app.set_post(None);
    let forced = app.start_regenerate_all().wait().unwrap();
    assert!(forced.gcode.is_empty());
    assert_eq!(app.toolpaths_replaced(), replaced + 1);
    // ... is not posted from the old files.
    app.set_post(Some(post));
    let again = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), posts + 1, "posted again");
    assert_ne!(again.gcode, first.gcode, "from the new toolpath");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// When "Regenerate all" makes a toolpath differently, a disabled later
/// operation's kept result, made on the old toolpath's stock under a key
/// that is still equal, is dropped, so enabling it makes it again (decision
/// 0711). When every toolpath comes out the same, nothing is dropped: the
/// disabled operation's result is reused.
#[test]
fn req_ui_09_req_gc_07_a_toolpath_made_differently_drops_a_disabled_operation_made_on_it() {
    let (dir, mut app, ring) = project("regenerate-all-disabled");
    let hidden = Arc::new(std::sync::atomic::AtomicU32::new(0));
    app.register_strategy(Arc::new(OneRing)).unwrap();
    app.register_strategy(Arc::new(HiddenRing(Arc::clone(&hidden))))
        .unwrap();
    let mut first = app.project().operation(ring).unwrap().clone();
    first.strategy = "hidden_ring".into();
    app.execute(Command::Replace(Item::Operation(first)))
        .unwrap();
    let mut later = app.project().operation(ring).unwrap().clone();
    later.id = OperationId::new();
    later.name = "Later".into();
    later.strategy = "one_ring".into();
    app.execute(Command::Add {
        item: Item::Operation(later.clone()),
        placement: Placement::End,
    })
    .unwrap();
    let set_enabled = |app: &mut Application, enabled: bool| {
        let mut op = app.project().operation(later.id).unwrap().clone();
        op.enabled = enabled;
        app.execute(Command::Replace(Item::Operation(op))).unwrap();
    };
    assert_eq!(app.regenerate().unwrap().generated.len(), 2);
    set_enabled(&mut app, false);

    // Nothing differs: the disabled operation's result is kept.
    app.start_regenerate_all().wait().unwrap();
    set_enabled(&mut app, true);
    let same = app.regenerate().unwrap();
    assert_eq!(same.reused, vec![ring, later.id], "nothing dropped");
    set_enabled(&mut app, false);

    // The first toolpath comes out differently: the later one is dropped.
    hidden.store(6, std::sync::atomic::Ordering::Relaxed);
    app.start_regenerate_all().wait().unwrap();
    set_enabled(&mut app, true);
    let after = app.regenerate().unwrap();
    assert_eq!(after.reused, vec![ring], "the new first toolpath is kept");
    assert_eq!(
        after.generated,
        vec![later.id],
        "made again on the new stock"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A "Regenerate all" with nothing kept to compare for an operation (its
/// result was dropped for newer ones) cannot say the toolpath is the same, so
/// it drops the files posted before too (decision 0711; GC-07).
#[test]
fn req_gc_07_req_ui_09_regenerate_all_with_nothing_kept_to_compare_drops_the_posted_files() {
    let (dir, mut app, ring) = project("regenerate-all-evicted");
    let hidden = Arc::new(std::sync::atomic::AtomicU32::new(0));
    app.register_strategy(Arc::new(OneRing)).unwrap();
    app.register_strategy(Arc::new(HiddenRing(Arc::clone(&hidden))))
        .unwrap();
    let mut operation = app.project().operation(ring).unwrap().clone();
    operation.strategy = "hidden_ring".into();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    app.set_cache_versions(1);
    let post = openchuck_app::PostSelection::parse("linuxcnc");
    app.set_post(Some(post.clone()));
    let first = app.regenerate().unwrap();
    let posts = app.posts_made();
    // A newer result takes the one place, then the project goes back.
    app.set_post(None);
    app.set_parameter(ring, "stepover", Some(ParameterValue::Number(1.1)))
        .unwrap();
    app.regenerate().unwrap();
    assert!(app.undo().unwrap());
    hidden.store(6, std::sync::atomic::Ordering::Relaxed);
    let replaced = app.toolpaths_replaced();
    app.start_regenerate_all().wait().unwrap();
    assert_eq!(app.toolpaths_replaced(), replaced + 1);
    app.set_post(Some(post));
    let again = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), posts + 1, "posted again");
    assert_ne!(again.gcode, first.gcode, "from the new toolpath");
    std::fs::remove_dir_all(&dir).unwrap();
}

/// A run made with caching off compares nothing, so it cannot tell that a
/// toolpath came out differently: the files posted before it are not reused
/// once caching is on again (decision 0711; GC-07).
#[test]
fn req_gc_07_files_posted_before_caching_was_off_are_not_reused_after() {
    let (dir, mut app, ring) = project("regenerate-all-uncached");
    let hidden = Arc::new(std::sync::atomic::AtomicU32::new(0));
    app.register_strategy(Arc::new(OneRing)).unwrap();
    app.register_strategy(Arc::new(HiddenRing(Arc::clone(&hidden))))
        .unwrap();
    let mut operation = app.project().operation(ring).unwrap().clone();
    operation.strategy = "hidden_ring".into();
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let post = openchuck_app::PostSelection::parse("linuxcnc");
    app.set_post(Some(post.clone()));
    let first = app.regenerate().unwrap();
    let posts = app.posts_made();
    let versions = app.cache_versions();
    app.set_cache_versions(0);
    hidden.store(6, std::sync::atomic::Ordering::Relaxed);
    app.set_post(None);
    let replaced = app.toolpaths_replaced();
    app.start_regenerate_all().wait().unwrap();
    assert_eq!(
        app.toolpaths_replaced(),
        replaced + 1,
        "it compared nothing"
    );
    app.set_cache_versions(versions);
    app.set_post(Some(post));
    let again = app.regenerate().unwrap();
    assert_eq!(app.posts_made(), posts + 1, "posted again");
    assert_ne!(again.gcode, first.gcode, "from the new toolpath");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_11_a_new_operation_allows_single_point_plunge_and_a_steeper_ramp_near_the_axis() {
    // Decision 0695, Q4 (iii), the owner's answer: a new
    // operation whose Entry offers Ramp is written with Plunge where no ramp
    // fits (stored as `allow_single_point_plunge`) and Steeper ramp near the
    // axis on, so a Ramp entry plunges only the passes with no room to
    // ramp; one saved without them keeps them off (the schema's default),
    // and so its program (decision 0545 D3's pattern). Radial drilling
    // offers only Plunge and gets neither.
    use openchuck_path::params::names::{ALLOW_SINGLE_POINT_PLUNGE, RAMP_STEEPER_NEAR_AXIS};
    let (dir, mut app, op) = project("ramp-defaults");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let value = |app: &Application, id, name: &str| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get(name)
            .cloned()
    };
    for strategy in ["rotary_roughing", "helical_finishing", "indexed_finishing"] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        for name in [ALLOW_SINGLE_POINT_PLUNGE, RAMP_STEEPER_NEAR_AXIS] {
            assert_eq!(
                value(&app, added, name),
                Some(ParameterValue::Flag(true)),
                "{strategy} {name}"
            );
        }
    }
    // Drilling needs a STEP part.
    let mut model = app.project().models()[0].clone();
    model.path = openchuck_app::project::RelativePath::new("models/part.step").unwrap();
    app.execute(Command::Replace(Item::Model(model))).unwrap();
    let drill = app
        .add_operation(
            openchuck_path::drill::NAME,
            openchuck_path::drill::NAME,
            setup,
            tool,
        )
        .unwrap();
    assert_eq!(value(&app, drill, ALLOW_SINGLE_POINT_PLUNGE), None);
    assert_eq!(value(&app, drill, RAMP_STEEPER_NEAR_AXIS), None);
    // The operation the project was made with stands for one saved before:
    // without the settings, so off.
    assert_eq!(value(&app, op, ALLOW_SINGLE_POINT_PLUNGE), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_11_new_roughing_and_facing_operations_start_with_a_ramp_entry() {
    // Issue #1035, the owner's answer D: a new rotary roughing or Facing
    // operation, which removes material in layers, is written with Entry
    // Ramp, beside Plunge where no ramp fits and Steeper ramp near the axis
    // on (decision 0695 Q4 (iii)), so its ramps spread the load of each
    // entry and plunge only where no ramp fits.
    use openchuck_path::params::names::{ALLOW_SINGLE_POINT_PLUNGE, ENTRY, RAMP_STEEPER_NEAR_AXIS};
    let (dir, mut app, op) = project("ramp-entry-defaults");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    for strategy in ["rotary_roughing", "facing"] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        let parameters = &app.project().operation(added).unwrap().parameters;
        assert_eq!(
            parameters.get(ENTRY),
            Some(&ParameterValue::Text("ramp".into())),
            "{strategy}"
        );
        for name in [ALLOW_SINGLE_POINT_PLUNGE, RAMP_STEEPER_NEAR_AXIS] {
            assert_eq!(
                parameters.get(name),
                Some(&ParameterValue::Flag(true)),
                "{strategy} {name}"
            );
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_11_new_finishing_operations_keep_a_plunge_entry() {
    // Issue #1035, the owner's answer D: every finishing strategy, edge
    // following and radial drilling start with the schema's Entry, Plunge:
    // nothing is written for it, and Lead is no default.
    use openchuck_path::params::names::ENTRY;
    let (dir, mut app, op) = project("plunge-entry-defaults");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let plunge = |app: &Application, id: OperationId, strategy: &str| {
        assert_eq!(
            app.project().operation(id).unwrap().parameters.get(ENTRY),
            None,
            "{strategy}"
        );
        let schema = app.strategies().get(strategy).unwrap().schema();
        match &schema.get(ENTRY).map(|s| &s.kind) {
            Some(openchuck_path::ParameterKind::Choice { default, .. }) => {
                assert_eq!(default, "plunge", "{strategy}");
            }
            None => {}
            other => panic!("{strategy}: {other:?}"),
        }
    };
    for strategy in [
        "helical_finishing",
        "axial_finishing",
        "indexed_finishing",
        "simultaneous_finishing",
        "rest_machining",
        "pencil_finishing",
    ] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        plunge(&app, added, strategy);
    }
    // The strategies that need a STEP part.
    let mut model = app.project().models()[0].clone();
    model.path = openchuck_app::project::RelativePath::new("models/part.step").unwrap();
    app.execute(Command::Replace(Item::Model(model))).unwrap();
    for strategy in [
        openchuck_path::face_flow::NAME,
        openchuck_path::swarf::NAME,
        openchuck_path::edge_following::NAME,
        openchuck_path::drill::NAME,
    ] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        plunge(&app, added, strategy);
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_11_a_saved_roughing_operation_keeps_its_entry_and_its_program() {
    // Issue #1035, the owner's answer D: no saved operation changes. One
    // saved without Entry reads the schema's default, Plunge, and makes the
    // program it made before (decision 0545 D3's pattern); a new roughing
    // operation on the same part, with Ramp, generates and is not refused.
    use openchuck_path::params::names::ENTRY;
    let (dir, mut app, op) = project("saved-entry");
    set_strategy(&mut app, op, "rotary_roughing", &[]);
    assert_eq!(
        app.project().operation(op).unwrap().parameters.get(ENTRY),
        None
    );
    let registry = openchuck_path::Registry::builtin();
    let cancel = openchuck_types::job::CancelToken::new();
    let context = JobContext::new(&cancel, &openchuck_types::job::NoProgress);
    let saved =
        openchuck_app::operation::generate_operation(&dir, app.project(), op, &registry, &context)
            .unwrap();
    let mut plunge = app.project().operation(op).unwrap().clone();
    plunge
        .parameters
        .insert(ENTRY.to_owned(), ParameterValue::Text("plunge".into()));
    app.execute(Command::Replace(Item::Operation(plunge)))
        .unwrap();
    let written =
        openchuck_app::operation::generate_operation(&dir, app.project(), op, &registry, &context)
            .unwrap();
    assert_eq!(
        format!("{:?}", saved.group),
        format!("{:?}", written.group),
        "a saved operation without Entry is a Plunge"
    );
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    app.execute(Command::Replace(Item::Operation({
        let mut off = app.project().operation(op).unwrap().clone();
        off.enabled = false;
        off
    })))
    .unwrap();
    let added = app
        .add_operation("Rough with a ramp", "rotary_roughing", setup, tool)
        .unwrap();
    let ramped = openchuck_app::operation::generate_operation(
        &dir,
        app.project(),
        added,
        &registry,
        &context,
    )
    .unwrap_or_else(|e| panic!("a new roughing operation is refused: {e}"));
    // The same new operation with Plunge written in: only its entry differs
    // (the toolpath's tags carry the operation's ID; CodeRabbit on #1069).
    let mut plunged = app.project().operation(added).unwrap().clone();
    plunged
        .parameters
        .insert(ENTRY.to_owned(), ParameterValue::Text("plunge".into()));
    app.execute(Command::Replace(Item::Operation(plunged)))
        .unwrap();
    let plain = openchuck_app::operation::generate_operation(
        &dir,
        app.project(),
        added,
        &registry,
        &context,
    )
    .unwrap();
    assert_ne!(
        format!("{:?}", ramped.group),
        format!("{:?}", plain.group),
        "the new operation ramps"
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_04_finish_to_a_point_is_on_for_a_new_operation_and_off_for_a_saved_one() {
    // Decision 0695, Q2 (a) A, the owner's answer: a new helical, axial or
    // indexed finishing operation is written with Finish to a point on, so
    // a part that ends in a point is cut to the point; one saved without
    // it reads the schema's default, off, and keeps its program (decision
    // 0545 D3's pattern). Strategies without the setting get none.
    use openchuck_path::finishing::parameter::FINISH_TO_A_POINT;
    let (dir, mut app, op) = project("point-defaults");
    let setup = app.project().operation(op).unwrap().setup;
    let tool = app.project().operation(op).unwrap().tool;
    let value = |app: &Application, id, name: &str| {
        app.project()
            .operation(id)
            .unwrap()
            .parameters
            .get(name)
            .cloned()
    };
    for strategy in ["helical_finishing", "axial_finishing", "indexed_finishing"] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        assert_eq!(
            value(&app, added, FINISH_TO_A_POINT),
            Some(ParameterValue::Flag(true)),
            "{strategy}"
        );
    }
    for strategy in [
        "rotary_roughing",
        "simultaneous_finishing",
        "rest_machining",
    ] {
        let added = app.add_operation(strategy, strategy, setup, tool).unwrap();
        assert_eq!(value(&app, added, FINISH_TO_A_POINT), None, "{strategy}");
    }
    // The operation the project was made with stands for one saved before:
    // without the setting, so off.
    assert_eq!(value(&app, op, FINISH_TO_A_POINT), None);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn req_op_04_req_gc_07_a_saved_finishing_operation_without_finish_to_a_point_keeps_its_program() {
    // Issue #959, item 1 (CodeRabbit on #956; decision 0545 D3's pattern):
    // a helical, axial or indexed finishing operation saved before Finish to
    // a point existed has no such setting. Opened again, it reads the
    // setting as off and makes the same program as with it set off; set on,
    // its program changes, so the part (a cylinder ending in a cone to a
    // point inside the stock) is one the setting acts on.
    use openchuck_path::finishing::parameter::FINISH_TO_A_POINT;
    let profile = [(0.0, 5.0), (10.0, 5.0), (14.0, 0.0)];
    for strategy in ["helical_finishing", "axial_finishing", "indexed_finishing"] {
        // Face free ends off where the strategy has it, so the point is
        // what changes the program.
        let mut parameters: BTreeMap<String, ParameterValue> =
            [("adaptive_spacing".to_owned(), ParameterValue::Flag(false))].into();
        if strategy != "indexed_finishing" {
            parameters.insert("face_free_ends".into(), ParameterValue::Flag(false));
        }
        let (dir, app) =
            super::walls::build_with(strategy, &profile, (5.0, 6.0), strategy, parameters);
        app.save().unwrap();
        let mut app = Application::open(&dir, Threads::Exactly(2)).unwrap();
        app.set_post(Some(openchuck_app::PostSelection::parse("linuxcnc")));
        let op = app.project().operations()[0].id;
        let saved = app.project().operation(op).unwrap().clone();
        assert_eq!(saved.parameters.get(FINISH_TO_A_POINT), None, "{strategy}");
        let program = |app: &Application| app.regenerate().unwrap().gcode;
        let before = program(&app);
        assert!(!before.is_empty(), "{strategy}: a program");
        let set = |app: &mut Application, on: bool| {
            let mut changed = saved.clone();
            changed
                .parameters
                .insert(FINISH_TO_A_POINT.into(), ParameterValue::Flag(on));
            app.execute(Command::Replace(Item::Operation(changed)))
                .unwrap();
        };
        set(&mut app, false);
        assert_eq!(program(&app), before, "{strategy}: off is as saved");
        set(&mut app, true);
        assert_ne!(program(&app), before, "{strategy}: on acts on this part");
        std::fs::remove_dir_all(&dir).unwrap();
    }
}

/// Decision 0695, Q9 (the owner's answer B, with A's
/// regrouping): the basic entry settings (Entry, Ramp angle and Plunge where
/// no ramp fits, stored as before as `allow_single_point_plunge`) stay in
/// the Entry, links and retract section; the rest of the ramp, helix and
/// lead settings, with the new Largest depth per traverse (0, the tool
/// radius, by default), are in Advanced (UI-07).
#[test]
fn req_op_11_req_ui_07_the_basic_entry_settings_stay_in_entry_and_the_rest_are_in_advanced() {
    use openchuck_app::form::{FormSection, Source};
    let (dir, mut app, op) = project("entry-groups");
    app.register_strategy(Arc::new(OneLine)).unwrap();
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "one_line".into();
    operation
        .parameters
        .insert(names::ENTRY.into(), ParameterValue::Text("ramp".into()));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let form = app.parameter_form(op).unwrap();
    let field = |name: &str| {
        form.fields
            .iter()
            .find(|f| f.name == name)
            .unwrap_or_else(|| panic!("no {name}"))
    };
    for name in [
        names::ENTRY,
        names::RAMP_ANGLE,
        names::ALLOW_SINGLE_POINT_PLUNGE,
    ] {
        assert_eq!(
            field(name).section,
            FormSection::EntryLinksAndRetract,
            "{name}"
        );
    }
    assert_eq!(
        names::ALLOW_SINGLE_POINT_PLUNGE,
        "allow_single_point_plunge"
    );
    assert_eq!(
        field(names::ALLOW_SINGLE_POINT_PLUNGE).label,
        "Plunge where no ramp fits"
    );
    for name in [
        names::RAMP_STEEPER_NEAR_AXIS,
        names::RAMP_ANGLE_MAX,
        names::PLUNGE_FACE_NUBS,
        names::FACE_NUB_DIAMETER,
        names::HELIX_DIAMETER,
        names::LEAD_RADIUS,
        names::RAMP_DEPTH_PER_TRAVERSE,
    ] {
        assert_eq!(field(name).section, FormSection::Advanced, "{name}");
    }
    let depth = field(names::RAMP_DEPTH_PER_TRAVERSE);
    assert_eq!(depth.label, "Largest depth per traverse");
    assert_eq!(depth.value, Some(ParameterValue::Number(0.0)));
    assert_eq!(depth.source, Source::Default);
    assert!(
        depth
            .description
            .contains("0 uses the tool's cutting radius")
            && depth.description.contains("a larger value is held to it")
            && depth
                .description
                .contains("A whole ring whose one turn round itself would go deeper is ramped back and forth over itself")
            && depth
                .description
                .contains("A descent on the rotary axis is not held to it"),
        "{}",
        depth.description
    );
    std::fs::remove_dir_all(&dir).unwrap();
}

/// Decision 0695, Q9: an operation saved before Largest
/// depth per traverse existed opens without it, reads the default (the tool
/// radius) and keeps its program, the same as one that sets 0; a value
/// below the radius changes the ramp (GC-07).
#[test]
fn req_op_11_req_gc_07_a_saved_operation_without_largest_depth_per_traverse_keeps_its_program() {
    let (dir, mut app, op) = project("depth-saved");
    app.register_strategy(Arc::new(OneLine)).unwrap();
    let mut operation = app.project().operation(op).unwrap().clone();
    operation.strategy = "one_line".into();
    operation
        .parameters
        .insert(names::ENTRY.into(), ParameterValue::Text("ramp".into()));
    app.execute(Command::Replace(Item::Operation(operation)))
        .unwrap();
    let saved = app.start_regenerate().wait().unwrap().toolpath;
    app.save().unwrap();
    let mut again = Application::open(&dir, Threads::Exactly(3)).unwrap();
    again.register_strategy(Arc::new(OneLine)).unwrap();
    assert!(
        !again
            .project()
            .operation(op)
            .unwrap()
            .parameters
            .contains_key(names::RAMP_DEPTH_PER_TRAVERSE)
    );
    assert_eq!(again.start_regenerate().wait().unwrap().toolpath, saved);
    again
        .set_parameter(
            op,
            names::RAMP_DEPTH_PER_TRAVERSE,
            Some(ParameterValue::Number(0.0)),
        )
        .unwrap();
    assert_eq!(again.start_regenerate().wait().unwrap().toolpath, saved);
    again
        .set_parameter(
            op,
            names::RAMP_DEPTH_PER_TRAVERSE,
            Some(ParameterValue::Number(0.2)),
        )
        .unwrap();
    assert_ne!(again.start_regenerate().wait().unwrap().toolpath, saved);
    std::fs::remove_dir_all(&dir).unwrap();
}
