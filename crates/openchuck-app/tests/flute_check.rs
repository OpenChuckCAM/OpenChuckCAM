// SPDX-License-Identifier: AGPL-3.0-or-later
//! The flute check through the application (TL-04, SET-03, NFR-07; issue
//! #530; decision record 0509): the owner's case on the public CrankShaft
//! model in 35 x 35 mm box stock with 25 mm of flute. Finishing the blank
//! is refused; roughing it first and then finishing it is not, so the check
//! makes no new refusal of a valid job on the setup's own stock.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::collections::BTreeMap;
use std::path::PathBuf;

use openchuck_app::project::id::{OperationId, SetupId, ToolId};
use openchuck_app::project::{
    Item, Operation, OrderKey, ParameterValue, Placement, Setup, ToolSnapshot,
};
use openchuck_app::setup::{Millimetres, Stock, builtin};
use openchuck_app::simulation::SimulationSettings;
use openchuck_app::{Application, Command, Threads};
use openchuck_types::geometry::{Aabb, Point3};
use openchuck_types::tool::{ControllerMapping, CuttingData, Tool, ToolShape};
use openchuck_types::units::{FeedRate, SpindleSpeed};

/// A project of the CrankShaft model in 35 x 35 mm box stock with a 3.175
/// mm flat end mill of `flute` mm and the operations given, in order.
fn crankshaft(name: &str, flute: f64, operations: &[(&str, Vec<(&str, f64)>)]) -> Application {
    crankshaft_with(name, flute, operations, ToolShape::FlatEnd)
}

/// [`crankshaft`] with the tool's shape given.
fn crankshaft_with(
    name: &str,
    flute: f64,
    operations: &[(&str, Vec<(&str, f64)>)],
    shape: ToolShape,
) -> Application {
    let dir = std::env::temp_dir().join(format!("openchuck-flutes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = Application::create(&dir, name, Threads::Exactly(2)).unwrap();
    let stl = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/crankshaft.stl");
    let (model, _) = app.add_model(&stl, None).unwrap();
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
    setup.stock = Some(Stock::Box {
        bounds: Aabb {
            min: Point3::new(-1.0, -17.5, -17.5),
            max: Point3::new(41.0, 17.5, 17.5),
        },
    });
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
    let tool = ToolSnapshot {
        id: tool_id,
        order: OrderKey::default(),
        name: "3.175 mm flat".into(),
        tool: Tool {
            shape,
            diameter: Millimetres(3.175),
            flute_length: Millimetres(flute),
            overall_length: Millimetres(flute + 13.0),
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
    let mut items = vec![Item::Setup(setup), Item::Tool(tool)];
    for (k, (strategy, parameters)) in operations.iter().enumerate() {
        items.push(Item::Operation(Operation {
            enabled: true,
            id: OperationId::new(),
            order: OrderKey::default(),
            name: format!("Op {}", k + 1),
            setup: setup_id,
            strategy: (*strategy).into(),
            tool: Some(tool_id),
            selections: Vec::new(),
            boundary: None,
            avoid: Vec::new(),
            check: Vec::new(),
            restriction_options: Default::default(),
            spindle_speed: None,
            material: None,
            parameters: parameters
                .iter()
                .map(|(k, v)| ((*k).to_owned(), ParameterValue::Number(*v)))
                .chain([("adaptive_spacing".to_owned(), ParameterValue::Flag(false))])
                .collect(),
        }));
    }
    for item in items {
        app.execute(Command::Add {
            item,
            placement: Placement::End,
        })
        .unwrap();
    }
    app
}

fn finish() -> (&'static str, Vec<(&'static str, f64)>) {
    (
        "simultaneous_finishing",
        vec![("stepover", 2.5), ("tolerance", 0.1)],
    )
}

fn rough() -> (&'static str, Vec<(&'static str, f64)>) {
    (
        "rotary_roughing",
        vec![
            ("stock_to_leave", 0.3),
            ("stepdown", 4.0),
            ("stepover", 2.5),
        ],
    )
}

/// The flute check's warnings among the run's paths (decision record 0522).
fn flute_warnings(run: &openchuck_app::Regeneration) -> Vec<String> {
    run.groups
        .iter()
        .flat_map(|g| g.warnings.iter())
        .filter(|w| w.topic.as_deref() == Some(openchuck_path::topic::FLUTE_LENGTH))
        .map(|w| w.text.clone())
        .collect()
}

/// The flute warnings in Messages, as the user reads them.
fn flute_messages(app: &Application) -> Vec<openchuck_app::overview::Message> {
    app.overview(None, &openchuck_app::JobLog::default())
        .messages
        .into_iter()
        .filter(|m| m.text.starts_with("Flute length"))
        .collect()
}

#[test]
fn req_tl_04_req_nfr_12_finishing_the_crankshaft_blank_with_25_mm_of_flute_is_warned_by_name() {
    // The owner's case (#530): the corner of the box stands past the flutes
    // above the tip, most below the axis on the pins' sides facing it. By
    // the owner's decision of 6 Nov 2026 (decision record 0522) it is
    // made, with a warning that names the operation, the tool, the flutes
    // and the stock; never silent, never a refusal.
    let app = crankshaft("blank", 25.0, &[finish()]);
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    let warnings = flute_warnings(&run);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("25.000 mm of flute"), "{warnings:?}");
    assert!(
        warnings[0].contains("35.000 x 35.000 mm box"),
        "{warnings:?}"
    );
    let messages = flute_messages(&app);
    assert_eq!(messages.len(), 1, "{messages:?}");
    let text = &messages[0].text;
    assert!(
        text.starts_with(
            "Flute length (operation 'Op 1', tool '3.175 mm flat'): the stock stands up to "
        ),
        "{text}"
    );
    assert!(text.contains("so the shank may meet the stock"), "{text}");
    assert!(text.contains("check it before running it"), "{text}");
    assert!(!text.contains("safe"), "{text}");
    assert_eq!(
        messages[0].severity,
        openchuck_app::overview::Severity::Warning
    );
    assert!(
        messages[0].source_name.contains("Op 1"),
        "{}",
        messages[0].source_name
    );
}

#[test]
fn req_tl_04_req_set_03_roughing_then_finishing_the_crankshaft_with_25_mm_of_flute_is_not_refused()
{
    // The same tool after roughing: the roughing layers hold the Stepdown to
    // the flutes, and the finishing reads the stock roughing left, held to
    // its bound (the farthest radius left less the tip's height plus 1 mm,
    // decision record 0509): within the 25 mm of flute, so no new refusal.
    let app = crankshaft("roughed", 25.0, &[rough(), finish()]);
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    assert!(!run.toolpath.groups.is_empty());
    assert!(
        flute_warnings(&run).is_empty(),
        "{:?}",
        flute_warnings(&run)
    );
}

/// The CrankShaft project with a held start and default tabs (OP-21, SET-09;
/// issue #547): box stock from X -12 to 46, 4 mm gripped at the start,
/// roughed leaving 0.3 mm, then finished by axial finishing with a tool of
/// 8 mm of flute.
fn held_and_roughed(name: &str) -> Application {
    held_and_roughed_with(name, 8.0)
}

/// [`held_and_roughed`] with `flute` mm of flute.
fn held_and_roughed_with(name: &str, flute: f64) -> Application {
    use openchuck_app::setup::{HeldRegion, Workholding};
    let rough = (
        "rotary_roughing",
        vec![
            ("stock_to_leave", 0.3),
            ("stepdown", 4.0),
            ("stepover", 2.5),
        ],
    );
    let finish = (
        "axial_finishing",
        vec![("stepover", 2.5), ("tolerance", 0.1)],
    );
    let mut app = crankshaft(name, flute, &[rough, finish]);
    let mut setup = app.project().setups().first().unwrap().clone();
    setup.stock = Some(Stock::Box {
        bounds: Aabb {
            min: Point3::new(-12.0, -17.5, -17.5),
            max: Point3::new(46.0, 17.5, 17.5),
        },
    });
    setup.workholding = Workholding {
        start: Some(HeldRegion {
            length: Millimetres(4.0),
            diameter: None,
        }),
        end: None,
        tabs: Vec::new(),
    };
    app.execute(Command::Replace(Item::Setup(setup.clone())))
        .unwrap();
    setup.workholding.tabs = app.start_default_tabs(setup.id).wait().unwrap();
    app.execute(Command::Replace(Item::Setup(setup))).unwrap();
    app
}

#[test]
fn req_tl_04_req_nfr_12_a_finish_past_the_flutes_after_roughing_is_made_with_a_warning() {
    // The owner's case (#547) on the public CrankShaft model: the stock
    // roughing left stands past the 8 mm of flute. Before, generation
    // stopped there, with no operation named; now the finish is made and
    // the warning names it and its tool and offers Finishing layers. The
    // simulated stock is read exactly over the tool's disc (OI-2267,
    // decision record 0698), so the depth is no longer a bound.
    let app = held_and_roughed("held-roughed");
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(flute_warnings(&run).len(), 1, "{:?}", flute_warnings(&run));
    let messages = flute_messages(&app);
    assert_eq!(messages.len(), 1, "{messages:?}");
    let text = &messages[0].text;
    assert!(
        text.starts_with(
            "Flute length (operation 'Op 2', tool '3.175 mm flat'): the stock stands up to "
        ),
        "{text}"
    );
    assert!(!text.contains("(a bound, "), "{text}");
    assert!(
        text.contains("what the earlier operations in this setup left"),
        "{text}"
    );
    assert!(text.contains("or turn on Finishing layers"), "{text}");
    assert!(
        messages[0].source_name.contains("Op 2"),
        "{}",
        messages[0].source_name
    );
    // Writing the program says it too, with the operation's name, as a
    // possible collision to acknowledge (decision 0538).
    let checks = app.export_checks(Some(&run), None, None);
    let said = checks
        .checks
        .iter()
        .filter(|c| c.text.contains("Flute length"))
        .map(|c| c.text.clone())
        .collect::<Vec<_>>();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].starts_with("Flute length (operation 'Op 2', tool")
            && said[0]
                .ends_with("A possible collision: acknowledge it before the files are written"),
        "{said:?}"
    );
}

#[test]
fn req_nfr_07_a_refusal_from_generation_names_its_operation() {
    // A Stepdown past the flutes is still refused (OI-153), and the refusal
    // names the operation (#547) as well as the parameter.
    let app = crankshaft(
        "named",
        3.0,
        &[(
            "rotary_roughing",
            vec![
                ("stock_to_leave", 0.3),
                ("stepdown", 4.0),
                ("stepover", 2.5),
            ],
        )],
    );
    let e = app.simulate().map(|_| ()).unwrap_err().to_string();
    // The refusal names the operation and the setting by its label, in the
    // one form (decision record 0644).
    assert!(e.starts_with("Stepdown (operation 'Op 1'): "), "{e}");
    assert!(e.contains("3.000 mm of flute"), "{e}");
    assert!(!e.contains("parameter stepdown"), "{e}");
}

#[test]
fn req_tl_04_req_nfr_12_a_finish_with_flutes_past_the_stock_in_reach_is_not_warned_of() {
    // The same job with 21 mm of flute (decision 0524): the held start's
    // corners, 24.749 mm from the axis, are out of the finish's reach, and
    // the stock in its reach, the crank's webs beside the journals, stands
    // about 18.2 mm above the tip at most. Before, the bound from the
    // farthest material anywhere warned of 27.900 mm.
    let app = held_and_roughed_with("held-21", 21.0);
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    assert!(
        flute_warnings(&run).is_empty(),
        "{:?}",
        flute_warnings(&run)
    );
}

/// The tool-load warnings among the run's paths (SIM-16; decision record
/// 0698, TL-1).
fn tool_load_warnings(run: &openchuck_app::Regeneration) -> Vec<String> {
    run.groups
        .iter()
        .flat_map(|g| g.warnings.iter())
        .filter(|w| w.topic.as_deref() == Some(openchuck_app::lead_in::topic::TOOL_LOAD))
        .map(|w| w.text.clone())
        .collect()
}

#[test]
fn req_sim_16_req_nfr_12_finishing_the_crankshaft_blank_is_warned_of_its_tool_load() {
    // A finish run first on the blank buries the tool along its flute: the
    // simulation measures the cut and warns, naming the operation and its
    // tool, with the figures; it calls nothing safe. The guide's order
    // (roughing first) is not warned on its finish.
    let app = crankshaft("load-blank", 25.0, &[finish()]);
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    let warnings = tool_load_warnings(&run);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains(
            "the material removed per millimetre the cutting edge in the material travels"
        ),
        "{warnings:?}"
    );
    // Twice a full-width slot at the tool's 2 mm stepdown in oak.
    assert!(warnings[0].contains("above 12.70 mm²"), "{warnings:?}");
    let messages: Vec<_> = app
        .overview(None, &openchuck_app::JobLog::default())
        .messages
        .into_iter()
        .filter(|m| m.text.starts_with("Tool load"))
        .collect();
    assert_eq!(messages.len(), 1, "{messages:?}");
    let text = &messages[0].text;
    assert!(
        text.starts_with("Tool load (operation 'Op 1', tool '3.175 mm flat'): "),
        "{text}"
    );
    let own = text.trim_end_matches(openchuck_app::VERIFY_GCODE_NOTICE);
    assert!(!own.to_lowercase().contains("safe"), "{own}");
    // The operation's figures and the job's are information in Results.
    assert!(
        run.notes
            .iter()
            .any(|n| n.starts_with("Tool load (operation 'Op 1'") && n.contains("removal rate")),
        "{:?}",
        run.notes
    );
    assert!(
        run.notes
            .iter()
            .any(|n| n.starts_with("Tool load: the removal rate over the job")),
        "{:?}",
        run.notes
    );
    let simulation = run.simulation.as_ref().unwrap();
    let load = simulation.setups[0].operations[0].load.as_ref().unwrap();
    assert!(load.over > 0);
    assert!(load.heaviest.unwrap().section > 12.7);
    assert!(load.average_rate().unwrap() > 0.0);
}

#[test]
fn req_sim_16_roughing_first_leaves_the_finish_within_its_tool_load() {
    let app = crankshaft("load-roughed", 25.0, &[rough(), finish()]);
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    let finish_id = app.project().operations()[1].id;
    let finish_warned = run
        .groups
        .iter()
        .filter(|g| g.operation == finish_id)
        .flat_map(|g| g.warnings.iter())
        .any(|w| w.topic.as_deref() == Some(openchuck_app::lead_in::topic::TOOL_LOAD));
    assert!(!finish_warned, "{:?}", tool_load_warnings(&run));
}

#[test]
fn req_sim_16_the_operations_own_largest_cut_section_sets_the_limit() {
    // The operation's own value overrides the limit from the tool's cutting
    // data, as the operation's own feeds do: set high, nothing is warned.
    let (strategy, mut parameters) = finish();
    parameters.push((openchuck_app::tool_load::LARGEST_CUT_SECTION, 10_000.0));
    let mut app = crankshaft("load-own", 25.0, &[(strategy, parameters)]);
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    assert!(
        tool_load_warnings(&run).is_empty(),
        "{:?}",
        tool_load_warnings(&run)
    );
    // The form shows it in Tool and feeds, set by the operation; cleared, it
    // shows the limit from the tool's stepdown as a hint with its source.
    let id = app.project().operations()[0].id;
    let field = |app: &Application| {
        app.parameter_form(id)
            .unwrap()
            .fields
            .into_iter()
            .find(|f| f.name == openchuck_app::tool_load::LARGEST_CUT_SECTION)
            .unwrap()
    };
    let set = field(&app);
    assert_eq!(set.source, openchuck_app::form::Source::Operation);
    assert_eq!(set.section, openchuck_app::form::FormSection::ToolAndFeeds);
    app.set_parameter(id, openchuck_app::tool_load::LARGEST_CUT_SECTION, None)
        .unwrap();
    let cleared = field(&app);
    assert_eq!(cleared.set, None);
    assert_eq!(
        cleared.value,
        Some(ParameterValue::Number(2.0 * 2.0 * 3.175))
    );
    assert_eq!(
        cleared.source,
        openchuck_app::form::Source::Derived("twice the slot at the tool's stepdown")
    );
    // A value of zero or less is refused by name.
    let refused = app.set_parameter(
        id,
        openchuck_app::tool_load::LARGEST_CUT_SECTION,
        Some(ParameterValue::Number(0.0)),
    );
    assert!(refused.is_err());
}

/// The tool-load warnings of one operation's paths.
fn tool_load_warnings_of(run: &openchuck_app::Regeneration, operation: OperationId) -> Vec<String> {
    run.groups
        .iter()
        .filter(|g| g.operation == operation)
        .flat_map(|g| g.warnings.iter())
        .filter(|w| w.topic.as_deref() == Some(openchuck_app::lead_in::topic::TOOL_LOAD))
        .map(|w| w.text.clone())
        .collect()
}

/// The links Messages offers on the operation's tool-load warning.
fn tool_load_links(app: &Application) -> Vec<openchuck_app::overview::MessageAction> {
    app.overview(None, &openchuck_app::JobLog::default())
        .messages
        .into_iter()
        .filter(|m| m.text.starts_with("Tool load"))
        .flat_map(|m| m.views)
        .collect()
}

#[test]
fn req_sim_16_req_ui_08_the_tool_load_warning_offers_roughing_first_and_undo_restores_it() {
    // The finish is the first to cut in its setup and is warned: Messages
    // offers "Add roughing before this operation" (decision 0698, TL-3).
    // Taking it adds rotary roughing with the finish's tool just before it,
    // in one undoable step; the finish is then within its limit.
    let mut app = crankshaft("load-rough-first", 25.0, &[finish()]);
    app.simulate().unwrap_or_else(|e| panic!("{e}"));
    let finish_id = app.project().operations()[0].id;
    let tool = app.project().operations()[0].tool;
    let action = openchuck_app::overview::MessageAction::AddRoughingBefore(finish_id);
    assert_eq!(tool_load_links(&app), vec![action.clone()]);
    assert_eq!(action.label(), "Add roughing before this operation");
    let before = app.project().clone();
    let rough = app
        .add_roughing_before(finish_id)
        .unwrap_or_else(|e| panic!("{e}"));
    let ops = app.project().operations();
    assert_eq!(ops.len(), 2);
    assert_eq!(ops[0].id, rough);
    assert_eq!(ops[1].id, finish_id);
    assert_eq!(ops[0].strategy, "rotary_roughing");
    assert_eq!(ops[0].tool, tool);
    assert_eq!(ops[0].setup, ops[1].setup);
    assert!(ops[0].name.contains("Op 1"), "{}", ops[0].name);
    assert!(
        tool_load_links(&app).is_empty(),
        "the finish is no longer first"
    );
    // Regenerated with the guide's coarser roughing steps, to keep the test
    // short; the finish after it is within its limit.
    for (name, value) in [("stepdown", 4.0), ("stepover", 2.5)] {
        app.set_parameter(rough, name, Some(ParameterValue::Number(value)))
            .unwrap();
    }
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(tool_load_warnings_of(&run, finish_id), Vec::<String>::new());
    assert!(app.undo().unwrap());
    assert!(app.undo().unwrap());
    assert!(app.undo().unwrap());
    assert_eq!(app.project(), &before);
}

#[test]
fn req_sim_16_roughing_first_is_offered_only_to_the_first_operation_in_its_setup() {
    // A warned finish after another operation is not offered roughing
    // first: the stock it meets is already the earlier operation's.
    let (strategy, mut parameters) = rough();
    for p in &mut parameters {
        if p.0 == "stock_to_leave" {
            p.1 = 8.0;
        }
    }
    let mut app = crankshaft("load-not-first", 25.0, &[(strategy, parameters), finish()]);
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    let second = app.project().operations()[1].id;
    assert_eq!(tool_load_warnings_of(&run, second).len(), 1);
    // The roughing before it is first, but roughing is not offered
    // roughing before itself (its remedy is a smaller Stepdown).
    assert!(
        tool_load_links(&app).is_empty(),
        "{:?}",
        tool_load_links(&app)
    );
    let first = app.project().operations()[0].id;
    assert!(app.add_roughing_before(first).is_err());
    assert!(app.add_roughing_before(second).is_err());
}

#[test]
fn req_sim_16_req_nfr_07_no_roughing_is_offered_without_a_flat_end_for_the_material() {
    // With only a ball end in the project there is no tool to rough with:
    // no link, and asking anyway is refused with the reason.
    let mut app = crankshaft_with("load-no-flat", 25.0, &[finish()], ToolShape::BallEnd);
    app.simulate().unwrap_or_else(|e| panic!("{e}"));
    assert!(tool_load_links(&app).is_empty());
    let id = app.project().operations()[0].id;
    let refused = app.add_roughing_before(id).unwrap_err().to_string();
    assert!(refused.contains("flat end"), "{refused}");
}

#[test]
fn req_sim_16_the_added_roughing_leaves_at_least_the_operations_own_stock() {
    // The roughing's stock to leave is the default of decision 0205 (a
    // tenth of the 3.175 mm tool, 0.3 mm), raised to what the operation
    // itself leaves where that is more, so it never cuts below the
    // operation's target (decision record 0698, TL-3). No simulation is
    // needed to add it.
    let (strategy, mut parameters) = finish();
    parameters.push(("stock_to_leave", 0.5));
    let mut app = crankshaft("load-rough-leave", 25.0, &[(strategy, parameters)]);
    let finish_id = app.project().operations()[0].id;
    let rough = app.add_roughing_before(finish_id).unwrap();
    let leave = |app: &Application, id| {
        app.project()
            .operation(id)
            .and_then(|o| o.parameters.get("stock_to_leave").cloned())
    };
    assert_eq!(leave(&app, rough), Some(ParameterValue::Number(0.5)));
    // With the operation leaving less, the default stands.
    assert!(app.undo().unwrap());
    app.set_parameter(
        finish_id,
        "stock_to_leave",
        Some(ParameterValue::Number(0.0)),
    )
    .unwrap();
    let rough = app.add_roughing_before(finish_id).unwrap();
    assert_eq!(leave(&app, rough), Some(ParameterValue::Number(0.3)));
}

#[test]
fn req_sim_16_req_nfr_07_drilling_is_not_offered_roughing_first() {
    // Radial drilling is measured but not warned, so it is never offered
    // roughing first, and asking is refused with the reason.
    let mut app = crankshaft("load-rough-drill", 25.0, &[("radial_drilling", Vec::new())]);
    let id = app.project().operations()[0].id;
    let refused = app.add_roughing_before(id).unwrap_err().to_string();
    assert!(refused.contains("not warned"), "{refused}");
}

#[test]
fn req_sim_16_a_whole_number_stock_to_leave_is_carried_to_the_added_roughing() {
    // A stock to leave saved as a whole number (1, not 1.0) is the same
    // allowance: the roughing added before the operation leaves at least it
    // (decision record 0698, TL-3; the follow-up to #1051's review).
    let mut app = crankshaft("load-rough-whole", 25.0, &[finish()]);
    let finish_id = app.project().operations()[0].id;
    app.set_parameter(
        finish_id,
        "stock_to_leave",
        Some(ParameterValue::Integer(1)),
    )
    .unwrap();
    assert_eq!(
        app.project()
            .operation(finish_id)
            .and_then(|o| o.parameters.get("stock_to_leave").cloned()),
        Some(ParameterValue::Integer(1)),
        "the whole number is kept as it was set"
    );
    let rough = app.add_roughing_before(finish_id).unwrap();
    let leave = app
        .project()
        .operation(rough)
        .and_then(|o| o.parameters.get("stock_to_leave").cloned());
    assert_eq!(leave, Some(ParameterValue::Number(1.0)));
}

/// Helical finishing on the crankshaft blank with Limit tool load `on`.
fn helical_on_the_blank(name: &str, on: bool) -> Application {
    let mut app = crankshaft(
        name,
        25.0,
        &[(
            "helical_finishing",
            vec![("stepover", 1.0), ("tolerance", 0.1)],
        )],
    );
    let id = app.project().operations().first().unwrap().id;
    app.set_parameter(
        id,
        openchuck_path::load_relief::parameter::LIMIT_TOOL_LOAD,
        Some(ParameterValue::Flag(on)),
    )
    .unwrap();
    app
}

#[test]
fn req_op_29_the_limit_is_the_operations_tool_load_limit_and_not_a_field() {
    // The relief holds each layer to the limit the simulation measures
    // against (decision record 0698, Q3 and Q4), so the form shows no second
    // field for it, and with Limit tool load on it does not offer Finishing
    // layers (the owner's answer A).
    let mut app = helical_on_the_blank("relief-form", true);
    let id = app.project().operations().first().unwrap().id;
    let values = openchuck_app::operation::parameter_values(
        app.project(),
        app.project().operations().first().unwrap(),
        app.strategies(),
    )
    .unwrap();
    assert_eq!(
        values
            .values
            .get(openchuck_path::load_relief::parameter::TOOL_LOAD_LIMIT),
        Some(&openchuck_path::ParameterValue::Number(2.0 * 2.0 * 3.175))
    );
    let names: Vec<String> = app
        .parameter_form(id)
        .unwrap()
        .fields
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert!(names.iter().any(|n| n == "limit_tool_load"), "{names:?}");
    assert!(!names.iter().any(|n| n == "tool_load_limit"), "{names:?}");
    assert!(!names.iter().any(|n| n == "finishing_layers"), "{names:?}");
    app.set_parameter(
        id,
        openchuck_path::load_relief::parameter::LIMIT_TOOL_LOAD,
        Some(ParameterValue::Flag(false)),
    )
    .unwrap();
    let names: Vec<String> = app
        .parameter_form(id)
        .unwrap()
        .fields
        .into_iter()
        .map(|f| f.name)
        .collect();
    assert!(names.iter().any(|n| n == "finishing_layers"), "{names:?}");
}

#[test]
fn req_op_29_req_sim_16_limit_tool_load_relieves_the_finish_on_the_blank() {
    // The record's acceptance case: the crankshaft blank finished with no
    // roughing. With Limit tool load on, the heavy stretches are cut first
    // in layers, so the simulation finds far fewer stretches past the
    // limit (fewer than two thirds), and the short ones left are warned by
    // name.
    let over = |on: bool| {
        let app = helical_on_the_blank(if on { "relief-on" } else { "relief-off" }, on);
        let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
        let simulation = run.simulation.as_ref().unwrap();
        let load = simulation
            .setups
            .first()
            .unwrap()
            .operations
            .first()
            .unwrap()
            .load
            .as_ref()
            .unwrap();
        (load.over, tool_load_warnings(&run))
    };
    let (off, _) = over(false);
    let (on, warnings) = over(true);
    assert!(3 * on < 2 * off, "off {off}, on {on}");
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("shorter than three tool diameters")),
        "{warnings:?}"
    );
}

/// A new simultaneous finishing operation on the crankshaft blank, as the
/// user adds it (the new operation's defaults: the Thorough gouge check
/// and Limit tool load on), with Limit tool load then set `on`; and what
/// the simulation measures of its load.
/// The stretches past the limit, all the stretches, the heaviest cut
/// section (mm²) and the Tool load warnings.
fn new_simultaneous_on_the_blank(name: &str, on: bool) -> (usize, usize, f64, Vec<String>) {
    let mut app = crankshaft(name, 25.0, &[]);
    let setup = app.project().setups().first().unwrap().id;
    let tool = app.project().tools().first().unwrap().id;
    let id = app
        .add_operation("Finish", "simultaneous_finishing", setup, Some(tool))
        .unwrap();
    let defaults = &app.project().operation(id).unwrap().parameters;
    assert_eq!(
        defaults.get(openchuck_path::simultaneous::parameter::THOROUGH_CHECK),
        Some(&ParameterValue::Flag(true))
    );
    assert_eq!(
        defaults.get(openchuck_path::load_relief::parameter::LIMIT_TOOL_LOAD),
        Some(&ParameterValue::Flag(true))
    );
    for (k, v) in [
        ("stepover", ParameterValue::Number(2.5)),
        ("tolerance", ParameterValue::Number(0.1)),
        ("adaptive_spacing", ParameterValue::Flag(false)),
        // Links retract, as before decision 0749: proving the low links of
        // the unrelieved finish took about ten minutes of a debug test build
        // on this blank (8 Dec 2026), and the relief does not depend on how
        // passes are linked.
        (
            openchuck_path::axial::parameter::LINK_HEIGHT,
            ParameterValue::Text(openchuck_path::axial::parameter::RETRACT.into()),
        ),
        (
            openchuck_path::load_relief::parameter::LIMIT_TOOL_LOAD,
            ParameterValue::Flag(on),
        ),
    ] {
        app.set_parameter(id, k, Some(v)).unwrap();
    }
    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    let load = run
        .simulation
        .as_ref()
        .and_then(|s| s.setups.first())
        .and_then(|s| s.operations.first())
        .and_then(|o| o.load.as_ref())
        .unwrap();
    let heaviest = load.heaviest.as_ref().map_or(0.0, |h| h.section);
    (
        load.over,
        load.stretches,
        heaviest,
        tool_load_warnings(&run),
    )
}

#[test]
fn req_op_29_req_sim_16_a_new_simultaneous_finish_on_the_crankshaft_blank_is_relieved() {
    // Issue #844's case: simultaneous finishing run first on the public
    // crankshaft's blank buries the tool along its flute. A new operation
    // has Limit tool load and the Thorough gouge check on (decision records
    // 0698, Q7 A, and 0752), and its layers are proven by that check
    // (decision record 0755), so the heavy stretches are cut first in
    // layers: the simulation finds far fewer stretches past the limit than
    // with Limit tool load off.
    let (off, off_all, off_heaviest, _) = new_simultaneous_on_the_blank("sim-relief-off", false);
    let (on, on_all, on_heaviest, warnings) = new_simultaneous_on_the_blank("sim-relief-on", true);
    eprintln!(
        "off: {off} of {off_all} past, heaviest {off_heaviest:.2}; \
         on: {on} of {on_all} past, heaviest {on_heaviest:.2}; {warnings:?}"
    );
    // Measured on 8 Dec 2026: off, 907 of 2,210 stretches past the 12.70
    // mm² limit, the heaviest 92.81 mm²; on, 66 of 62,823, the heaviest
    // 26.06 mm². On 22 Dec 2026: 944 of 1,715, and 74 of 56,487.
    // On 26 Dec 2026, the layers following the stock (decision record
    // 0774): 56 of 35,571, the heaviest 21.61 mm².
    assert!(5 * on < off, "off {off}, on {on}");
    assert!(
        2.0 * on_heaviest < off_heaviest,
        "off {off_heaviest}, on {on_heaviest}"
    );
    // The short stretches the relief left lay on passes over hidden surfaces
    // that the main passes had finished, and those are no longer cut
    // (decision record 0773); what is still heavy is warned of by its load.
    assert!(
        warnings
            .iter()
            .any(|w| w.contains("stretches of the path have a cut section")),
        "{warnings:?}"
    );
    assert!(
        !warnings
            .iter()
            .any(|w| w.contains("did not cut any layers")),
        "{warnings:?}"
    );
}
