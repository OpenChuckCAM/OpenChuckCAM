// SPDX-License-Identifier: AGPL-3.0-or-later
//! An end of the part that does not reach round the rotary axis, in a saved
//! project (OP-04, OP-21, SET-09, GC-16, NFR-12; issue #834; decision 0700).
//!
//! A public, synthetic part: a pin 15 mm across from X 0 to 20 whose axis is
//! 10 mm off the rotary axis, in round stock from X -10, gripped 4 mm at its
//! start, with a tab on the axis 4 mm across from the grip to X 0. The pin's
//! start end comes no nearer than 2.5 mm to the axis, so the tab does not
//! meet it. Helical finishing turns beside that end down to the tab, which
//! cuts the part free of the tab: that is said as a possible collision to
//! acknowledge before the files are written, whether or not Face free ends
//! is on. A project saved before this change gives the warning too when it is
//! opened and made again (a visible change for such projects).

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use openchuck_app::project::id::{OperationId, SetupId, ToolId};
use openchuck_app::project::{
    Item, Operation, OrderKey, ParameterValue, Placement, Setup, ToolSnapshot,
};
use openchuck_app::setup::{
    HeldRegion, Millimetres, Stock, Tab, TabLayout, TabShape, Workholding, builtin,
};
use openchuck_app::simulation::SimulationSettings;
use openchuck_app::{Application, Command, OutputGrouping, PostSelection, Threads};
use openchuck_project::StockSpec;
use openchuck_testkit::parts::revolve;
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::{ControllerMapping, CuttingData, Tool, ToolShape};
use openchuck_types::units::{FeedRate, SpindleSpeed};

/// What the warning of a tab that misses its end says.
const MISSES: &str = "has a tab past it that does not meet the face";

/// The pin, 7.5 mm in radius from X 0 to 20, its axis 10 mm along +Y.
fn pin() -> TriangleMesh {
    let mut mesh = revolve(&[(0.0, 7.5), (20.0, 7.5)], 720);
    for v in &mut mesh.vertices {
        v.y += 10.0;
    }
    mesh
}

fn write_stl(mesh: &TriangleMesh, path: &Path) {
    let mut text = String::from("solid part\n");
    for t in &mesh.triangles {
        text.push_str("facet normal 0 0 0\n outer loop\n");
        for i in t {
            let p = mesh.vertices[*i as usize];
            text.push_str(&format!("  vertex {:e} {:e} {:e}\n", p.x, p.y, p.z));
        }
        text.push_str(" endloop\nendfacet\n");
    }
    text.push_str("endsolid part\n");
    std::fs::write(path, text).unwrap();
}

/// A temporary folder this test owns, made empty before anything is set up
/// in it and removed when the test ends, also when it fails (CodeRabbit on
/// #968).
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("openchuck-offaxis-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        // Made here, not found: a folder left by another run is not reused.
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The project, in its folder; the application is dropped before the folder
/// is removed.
struct Built {
    app: Application,
    dir: PathBuf,
    _folder: Folder,
}

/// The pin in round stock 37 mm across from X -10 to 25, gripped 4 mm at
/// its start, with the tab from X -6 to 0, and helical finishing with a
/// 3.175 mm flat end mill; `parameters` are the operation's own.
fn build(name: &str, parameters: &[(&str, ParameterValue)]) -> Built {
    let folder = Folder::new(name);
    let dir = folder.0.join("project");
    let mut app = Application::create(&dir, name, Threads::Exactly(2)).unwrap();
    std::fs::create_dir_all(dir.join("models")).unwrap();
    write_stl(&pin(), &dir.join("models/part.stl"));
    let (model, _) = app.add_model(&dir.join("models/part.stl"), None).unwrap();
    let machine = builtin("makera-z1").unwrap().unwrap();
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    app.execute(Command::SetSimulation(SimulationSettings {
        cell: Millimetres(1.0),
    }))
    .unwrap();
    let setup_id = SetupId::new();
    let mut setup = Setup::new(setup_id, "Setup 1");
    setup.part = Some(model);
    setup.material = Some("oak".into());
    setup.stock = Some(StockSpec::shape(Stock::Cylinder {
        diameter: Millimetres(37.0),
        length: Millimetres(35.0),
        x_start: Millimetres(-10.0),
    }));
    setup.workholding = Workholding {
        start: Some(HeldRegion {
            length: Millimetres(4.0),
            diameter: None,
        }),
        end: None,
        tabs: vec![Tab {
            x_start: Millimetres(-6.0),
            length: Millimetres(6.0),
            shape: TabShape::Cylinder {
                diameter: Millimetres(4.0),
            },
            layout: TabLayout::OnAxis,
            auto: None,
        }],
    };
    let tool_id = ToolId::new();
    let cutting_data = BTreeMap::from([(
        "oak".to_owned(),
        CuttingData {
            spindle_speed: SpindleSpeed(12000.0),
            feed_per_tooth: Millimetres(0.02),
            plunge_feed: FeedRate(150.0),
            stepover: Millimetres(1.0),
            stepdown: Millimetres(2.0),

            largest_cut_section: None,
        },
    )]);
    let snapshot = ToolSnapshot {
        id: tool_id,
        order: OrderKey::default(),
        name: "3.175 mm flat".into(),
        tool: Tool {
            shape: ToolShape::FlatEnd,
            diameter: Millimetres(3.175),
            flute_length: Millimetres(25.0),
            overall_length: Millimetres(38.0),
            shank_diameter: Millimetres(3.175),
            flute_count: 2,
            material: None,
            centre_cutting: Some(true),
            stick_out: None,
        },
        controller: ControllerMapping {
            number: 1,
            length_offset: None,
            diameter_offset: None,
        },
        cutting_data,
    };
    let items = vec![
        Item::Setup(setup),
        Item::Tool(snapshot),
        Item::Operation(Operation {
            enabled: true,
            id: OperationId::new(),
            order: OrderKey::default(),
            name: "Helical Finishing".into(),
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
            parameters: [
                ("stepover", ParameterValue::Number(2.0)),
                ("adaptive_spacing", ParameterValue::Flag(false)),
            ]
            .into_iter()
            .chain(parameters.iter().cloned())
            .map(|(k, v)| (k.to_owned(), v))
            .collect(),
        }),
    ];
    for item in items {
        app.execute(Command::Add {
            item,
            placement: Placement::End,
        })
        .unwrap();
    }
    Built {
        app,
        dir,
        _folder: folder,
    }
}

fn post(app: &mut Application) -> openchuck_app::Regeneration {
    app.set_post(Some(PostSelection::Builtin("makera-z1".into())));
    app.set_output_grouping(OutputGrouping::Setup);
    app.regenerate().unwrap_or_else(|e| panic!("{e}"))
}

/// The possible collisions the run lists for writing that are the tab's.
fn missed(app: &Application, run: &openchuck_app::Regeneration) -> Vec<String> {
    openchuck_app::collision_warnings(app.project(), run)
        .into_iter()
        .filter(|t| t.contains(MISSES))
        .collect()
}

/// Decision record 0699 (CodeRabbit on #987): both ends of the span the part is cut free over are
/// written from the setup's work zero, so a work zero moves the span and does not widen it.
#[test]
fn req_ui_12_the_tab_miss_warning_writes_both_ends_of_its_span_from_the_work_zero() {
    let span = |zero: f64| {
        let mut built = build(&format!("zero-{zero}"), &[]);
        let mut setup = built.app.project().setups()[0].clone();
        setup.frame.work_offset.x = openchuck_types::units::Millimetres(zero);
        built
            .app
            .execute(Command::Replace(Item::Setup(setup)))
            .unwrap();
        let run = post(&mut built.app);
        let found = missed(&built.app, &run);
        assert_eq!(found.len(), 1, "{found:?}");
        let after = found[0]
            .split("cuts the part free of the tab from X ")
            .nth(1)
            .unwrap();
        let (a, rest) = after.split_once(" to ").unwrap();
        let b: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.' || *c == '-')
            .collect();
        (a.parse::<f64>().unwrap(), b.parse::<f64>().unwrap())
    };
    let ((a0, b0), (a1, b1)) = (span(0.0), span(5.0));
    assert!(
        (a0 - a1 - 5.0).abs() < 1e-9 && (b0 - b1 - 5.0).abs() < 1e-9,
        "{a0} to {b0}; {a1} to {b1}"
    );
}

#[test]
fn req_set_09_req_gc_16_a_saved_project_whose_tab_misses_an_end_asks_for_acknowledgement() {
    // A project saved with no Cutting direction (and Face free ends left at
    // its default), as one saved before the setting existed, opened again.
    let built = build("saved", &[]);
    built.app.save().unwrap();
    let mut app = Application::open(&built.dir, Threads::Exactly(3)).unwrap();
    let run = std::sync::Arc::new(post(&mut app));
    let found = missed(&app, &run);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(
        found[0].contains("Helical Finishing")
            && found[0].contains("the turn beside the face cuts the part free of the tab"),
        "{found:?}"
    );
    // Writing waits for the acknowledgement of the possible collision, and
    // then writes (decision 0344, decision 0538).
    let out = built.dir.join("out");
    let mut plan = app.prepare_output(&out, &run).unwrap();
    assert!(
        plan.collisions().iter().any(|c| c.contains(MISSES)),
        "{:?}",
        plan.collisions()
    );
    assert!(!plan.collisions_acknowledged());
    let refused = app.write_output(&plan, false);
    assert!(refused.written.is_empty());
    assert!(
        refused
            .failed
            .as_ref()
            .unwrap()
            .reason
            .contains("possible collision"),
        "{refused:?}"
    );
    plan.acknowledge_collisions();
    // The tab does not meet the end, so it holds nothing: its own tick
    // (decision 0733) comes after the collision's.
    assert!(!plan.unheld_tabs().is_empty());
    plan.acknowledge_unheld_tabs();
    let report = app.write_output(&plan, false);
    assert!(report.is_complete(), "{report:?}");
}

/// What the finding of a tab that misses the part says, in the setup's form.
const UNHELD: &str = "Tab (setup 'Setup 1'): tab 1 (diameter 4.000 mm) does not meet the part at its head end: the part's nearest point there is 2.500 mm from the axis, so the tab holds nothing there and the part may drop or shift when it is cut free. Make the tab wider or move it.";

/// Issue #963, decision 0733: a tab 4 mm across on the axis misses the pin's
/// end, which comes no nearer than 2.5 mm to the axis, so it holds nothing.
/// The run lists it for writing, and writing waits for a tick of its own: the
/// possible collision's tick does not satisfy it, nor its tick the other's.
#[test]
fn req_op_21_req_set_09_req_gc_16_a_tab_that_holds_nothing_asks_for_a_tick_of_its_own() {
    let mut built = build("unheld", &[]);
    let run = std::sync::Arc::new(post(&mut built.app));
    let app = &built.app;
    let out = built.dir.join("out");
    let mut plan = app.prepare_output(&out, &run).unwrap();
    assert_eq!(plan.unheld_tabs(), [UNHELD.to_owned()]);
    assert!(!plan.unheld_tabs_acknowledged());
    // The export checks say it, with what to do.
    let checks = app.export_checks(Some(&run), Some(&run), None);
    assert!(
        checks.checks.iter().any(|c| c.text
            == format!(
                "{}. A tab that holds nothing: acknowledge it before the files are written",
                UNHELD.trim_end_matches('.')
            )),
        "{:?}",
        checks.checks
    );
    // Its tick alone is not enough while a possible collision stands, and
    // the collision's tick alone is not enough for the tab.
    plan.acknowledge_unheld_tabs();
    let refused = app.write_output(&plan, false);
    assert!(refused.written.is_empty());
    assert!(
        refused
            .failed
            .as_ref()
            .unwrap()
            .reason
            .contains("possible collision"),
        "{refused:?}"
    );
    let mut plan = app.prepare_output(&out, &run).unwrap();
    plan.acknowledge_collisions();
    let refused = app.write_output(&plan, false);
    assert!(refused.written.is_empty());
    let reason = &refused.failed.as_ref().unwrap().reason;
    assert!(
        reason.contains(
            "1 tab that holds nothing, which must be acknowledged before the files are written"
        ) && reason.contains(UNHELD.trim_end_matches('.')),
        "{reason}"
    );
    // Both: written.
    plan.acknowledge_unheld_tabs();
    let report = app.write_output(&plan, false);
    assert!(report.is_complete(), "{report:?}");
    // A newer plan starts unacknowledged: an acknowledgement is of one plan...
    let again = app.prepare_output(&out, &run).unwrap();
    assert!(!again.unheld_tabs_acknowledged());
    // ...and a newer result, made by regenerating, starts unacknowledged too
    // (CodeRabbit on #1056; issue #1085, item 6).
    let regenerated = std::sync::Arc::new(post(&mut built.app));
    let next = built.app.prepare_output(&out, &regenerated).unwrap();
    assert_eq!(next.unheld_tabs(), [UNHELD.to_owned()]);
    assert!(!next.unheld_tabs_acknowledged());
}

/// CodeRabbit on #1056 (issue #1085, item 2): the write gate reads the tabs
/// that hold nothing from every group of a setup, not the first alone. With
/// caching off, a linked model that changes on disk between two operations of
/// one setup can give a later operation another list, which must reach the
/// acknowledgement. Groups that agree list a tab once.
#[test]
fn req_op_21_req_set_09_req_gc_16_the_tabs_of_every_group_of_a_setup_reach_the_tick() {
    let mut built = build("unheld-groups", &[]);
    let run = post(&mut built.app);
    let one = openchuck_app::unheld_tab_warnings(&run);
    assert_eq!(one.len(), 1, "{one:?}");
    // A second group of the setup that agrees adds nothing.
    let mut same = run.clone();
    same.groups.push(run.groups[0].clone());
    assert_eq!(openchuck_app::unheld_tab_warnings(&same), one);
    // A second group that found another tab adds that tab, after the first.
    let mut differs = run.clone();
    let mut later = run.groups[0].clone();
    later.unheld_tabs =
        vec!["tab 2 (diameter 1.000 mm) does not meet the part at its tail end.".to_owned()];
    differs.groups.push(later);
    let found = openchuck_app::unheld_tab_warnings(&differs);
    assert_eq!(found.len(), 2, "{found:?}");
    assert_eq!(found[0], one[0]);
    assert!(found[1].contains("tab 2 (diameter 1.000 mm)"), "{found:?}");
}

/// A tab wide enough to reach the pin's end holds it: nothing to acknowledge.
#[test]
fn req_op_21_req_set_09_a_tab_that_meets_the_end_has_no_tick() {
    let mut built = build("meets", &[]);
    let mut setup = built.app.project().setups()[0].clone();
    setup.workholding.tabs[0].shape = TabShape::Cylinder {
        diameter: Millimetres(8.0),
    };
    built
        .app
        .execute(Command::Replace(Item::Setup(setup)))
        .unwrap();
    let run = std::sync::Arc::new(post(&mut built.app));
    let plan = built
        .app
        .prepare_output(&built.dir.join("out"), &run)
        .unwrap();
    assert!(plan.unheld_tabs().is_empty(), "{:?}", plan.unheld_tabs());
    assert!(openchuck_app::unheld_tab_warnings(&run).is_empty());
}

#[test]
fn req_set_09_the_tab_warning_is_given_with_face_free_ends_off() {
    // The turn beside the face is the tab's own (decision 0297), not Face
    // free ends', so turning the setting off keeps the warning.
    let mut built = build(
        "faceoff",
        &[("face_free_ends", ParameterValue::Flag(false))],
    );
    let run = post(&mut built.app);
    let found = missed(&built.app, &run);
    assert_eq!(found.len(), 1, "{found:?}");
}

/// Issue #963: the finding is in Setup and Messages without a run, once the
/// setup checks have read the part: a warning to acknowledge, on the setup's
/// workholding, in the work frame the checks ran with; a wider tab clears it.
#[test]
fn req_op_21_req_set_09_req_ui_12_a_tab_that_holds_nothing_is_a_warning_in_messages_and_setup() {
    let mut built = build("unheld-messages", &[]);
    let found = |app: &Application| {
        let checked = app.start_checks(None).wait().unwrap();
        app.overview(Some(&checked), &openchuck_app::JobLog::default())
    };
    let overview = found(&built.app);
    let messages: Vec<_> = overview
        .messages
        .iter()
        .filter(|m| m.text.contains("does not meet the part at its head end"))
        .collect();
    assert_eq!(messages.len(), 1, "{:?}", overview.messages);
    assert_eq!(
        messages[0].severity,
        openchuck_app::overview::Severity::Warning
    );
    assert!(messages[0].to_acknowledge, "{:?}", messages[0]);
    assert_eq!(
        messages[0].text,
        "Tab (setup 'Setup 1'): tab 1 (diameter 4.000 mm) does not meet the part at its head \
         end: the part's nearest point there is 2.500 mm from the axis, so the tab holds \
         nothing there and the part may drop or shift when it is cut free. Make the tab wider \
         or move it."
    );
    assert!(
        overview
            .items
            .values()
            .any(|s| s.cause.starts_with("Needs acknowledging: ")
                && s.cause.contains("holds nothing")),
        "{:?}",
        overview.items
    );
    // A tab wide enough: no message.
    let mut setup = built.app.project().setups()[0].clone();
    setup.workholding.tabs[0].shape = TabShape::Cylinder {
        diameter: Millimetres(8.0),
    };
    built
        .app
        .execute(Command::Replace(Item::Setup(setup)))
        .unwrap();
    let overview = found(&built.app);
    assert!(
        overview
            .messages
            .iter()
            .all(|m| !m.text.contains("does not meet the part")),
        "{:?}",
        overview.messages
    );
}

/// The setup check of the command line and of `check_setups` gives the finding
/// in the one form (decision 0733).
#[test]
fn req_op_21_req_set_09_the_setup_report_lists_a_tab_that_holds_nothing() {
    let built = build("unheld-report", &[]);
    let reports = built.app.check_setups().unwrap();
    let lines = reports[0].warning_lines();
    assert!(
        lines.iter().any(|l| l.starts_with(
            "Tab (setup 'Setup 1'): tab 1 (diameter 4.000 mm) does not meet the part at its head end"
        )),
        "{lines:?}"
    );
}

/// An automatic tab (decision 0202) is placed against the end and sized for
/// ends round the axis, so it can miss an off-axis end: it is judged where it
/// is now, not at the position it was stored with.
#[test]
fn req_op_21_req_set_09_an_automatic_tab_that_misses_an_off_axis_end_is_told_of() {
    let mut built = build("unheld-auto", &[]);
    let mut setup = built.app.project().setups()[0].clone();
    // Stored far from the end it is made for; resolved against the part, it
    // lies against the pin's start end.
    setup.workholding.tabs[0].auto = Some(openchuck_app::setup::TabEnd::Head);
    setup.workholding.tabs[0].x_start = Millimetres(-9.0);
    setup.workholding.tabs[0].length = Millimetres(1.0);
    built
        .app
        .execute(Command::Replace(Item::Setup(setup)))
        .unwrap();
    let lines = built.app.check_setups().unwrap()[0].warning_lines();
    assert!(
        lines.iter().any(|l| l.contains("tab 1 (diameter 4.000 mm) does not meet the part at its head end")),
        "{lines:?}"
    );
}
