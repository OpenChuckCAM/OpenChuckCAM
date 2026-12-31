// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lowest tool tip through the application (OP-30, GC-07, NFR-12;
//! decision record 0772; issue #1309): the hub with one radial fin as a
//! mesh part, finished with a tapered ball of 4 degrees half angle. The same
//! part as a STEP file is in `step_strategies.rs`, which needs the kernel.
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
use openchuck_app::setup::{Millimetres, Stock, builtin};
use openchuck_app::{Application, Command, PostSelection, Threads};
use openchuck_path::RotaryMapping;
use openchuck_path::lowest_tip::parameter::{LIMIT_TIP_Z, LOWEST_TIP_Z};
use openchuck_testkit::parts::prism;
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::{ControllerMapping, CuttingData, Tool, ToolShape};
use openchuck_types::units::{Degrees, FeedRate, SpindleSpeed};

/// The hub's section with its fin (the test part of issue #1309): the long
/// arc of a hub of radius 10 between the fin's sides, then the fin, 2 mm
/// thick, out to Z 35; counter-clockwise seen from +X.
fn hub_fin() -> Vec<(f64, f64)> {
    let r = 10.0f64;
    let a0 = (1.0f64 / r).asin();
    let lo = std::f64::consts::FRAC_PI_2 + a0;
    let hi = std::f64::consts::TAU + std::f64::consts::FRAC_PI_2 - a0;
    let n = 120;
    let mut s: Vec<(f64, f64)> = (0..=n)
        .map(|i| {
            let t = lo + (hi - lo) * f64::from(i) / f64::from(n);
            (r * t.cos(), r * t.sin())
        })
        .collect();
    s.push((1.0, 35.0));
    s.push((-1.0, 35.0));
    s
}

fn write_stl(mesh: &TriangleMesh, path: &Path) {
    let mut text = String::from("solid part\n");
    for t in &mesh.triangles {
        let v: Vec<_> = t.iter().map(|i| mesh.vertices[*i as usize]).collect();
        let c = (v[1] - v[0]).cross(v[2] - v[0]);
        let len = c.length();
        let n = if len > 0.0 { c * (1.0 / len) } else { c };
        text.push_str(&format!(
            "facet normal {:e} {:e} {:e}\n outer loop\n",
            n.x, n.y, n.z
        ));
        for p in v {
            text.push_str(&format!("  vertex {:e} {:e} {:e}\n", p.x, p.y, p.z));
        }
        text.push_str(" endloop\nendfacet\n");
    }
    text.push_str("endsolid part\n");
    std::fs::write(path, text).unwrap();
}

/// A plain round bar of radius 2, with no fin: the tip never goes below
/// the rotary axis.
fn hub() -> Vec<(f64, f64)> {
    let n = 120;
    (0..n)
        .map(|i| {
            let t = std::f64::consts::TAU * f64::from(i) / f64::from(n);
            (2.0 * t.cos(), 2.0 * t.sin())
        })
        .collect()
}

/// The tapered ball: 0.5 mm tip radius, 4 degrees half angle, 6 mm shank,
/// 40 mm of flute, with the stick-out given.
fn tapered(stick_out: Option<f64>) -> ToolSnapshot {
    let cutting_data = BTreeMap::from([(
        "oak".to_owned(),
        CuttingData {
            spindle_speed: SpindleSpeed(12000.0),
            feed_per_tooth: Millimetres(0.02),
            plunge_feed: FeedRate(150.0),
            stepover: Millimetres(2.0),
            stepdown: Millimetres(2.0),
            largest_cut_section: None,
        },
    )]);
    ToolSnapshot {
        id: ToolId::new(),
        order: OrderKey::default(),
        name: "4 degree tapered ball".into(),
        tool: Tool {
            shape: ToolShape::TaperedBall {
                tip_radius: Millimetres(0.5),
                taper_half_angle: Degrees(4.0),
            },
            diameter: Millimetres(6.0),
            flute_length: Millimetres(40.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(6.0),
            flute_count: 2,
            material: None,
            centre_cutting: Some(true),
            stick_out: stick_out.map(Millimetres),
        },
        controller: ControllerMapping {
            number: 1,
            length_offset: None,
            diameter_offset: None,
        },
        cutting_data,
    }
}

/// A project of the hub with its fin, `length` mm long, in 72 mm stock,
/// with one simultaneous finishing operation of `parameters`.
fn project(
    tag: &str,
    length: f64,
    stick_out: Option<f64>,
    parameters: &[(&str, ParameterValue)],
) -> (PathBuf, Application) {
    project_of(tag, &hub_fin(), length, 72.0, stick_out, parameters)
}

/// [`project`] of any section in stock of any diameter.
fn project_of(
    tag: &str,
    section: &[(f64, f64)],
    length: f64,
    stock: f64,
    stick_out: Option<f64>,
    parameters: &[(&str, ParameterValue)],
) -> (PathBuf, Application) {
    let dir =
        std::env::temp_dir().join(format!("openchuck-lowest-tip-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = Application::create(&dir, tag, Threads::Exactly(2)).unwrap();
    let stl = dir.join("hub_fin.stl");
    write_stl(&prism(section, 0.0, length, length.round() as u32), &stl);
    let (model, _) = app.add_model(&stl, None).unwrap();
    let machine = builtin("makera-z1").unwrap().unwrap();
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    let setup_id = SetupId::new();
    let mut setup = Setup::new(setup_id, "Setup 1");
    setup.part = Some(model);
    setup.material = Some("oak".into());
    setup.stock = Some(Stock::Cylinder {
        diameter: Millimetres(stock),
        length: Millimetres(length + 2.0),
        x_start: Millimetres(-1.0),
    });
    let tool = tapered(stick_out);
    let tool_id = tool.id;
    let op = Operation {
        enabled: true,
        id: OperationId::new(),
        order: OrderKey::default(),
        name: "Finish".into(),
        setup: setup_id,
        strategy: "simultaneous_finishing".into(),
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
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect(),
    };
    for item in [Item::Setup(setup), Item::Tool(tool), Item::Operation(op)] {
        app.execute(Command::Add {
            item,
            placement: Placement::End,
        })
        .unwrap();
    }
    (dir, app)
}

fn limited(z: f64) -> Vec<(&'static str, ParameterValue)> {
    vec![
        (LIMIT_TIP_Z, ParameterValue::Flag(true)),
        (LOWEST_TIP_Z, ParameterValue::Number(z)),
    ]
}

/// The lowest tip of the program's moves, in machine Z from the rotary axis.
fn lowest(app: &Application, run: &openchuck_app::Regeneration) -> f64 {
    let rotary = RotaryMapping::of_profile(app.project().machine().unwrap());
    run.toolpath
        .groups
        .iter()
        .flat_map(|g| &g.segments)
        .map(|s| rotary.to_axis(s.end.tip, s.end.a).height)
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn req_op_30_the_tip_stays_at_the_lowest_tip_z_on_the_mesh_part_and_messages_say_what_is_left() {
    let (dir, app) = project("on", 30.0, None, &[]);
    let free = lowest(&app, &app.regenerate().unwrap());
    // The reproduction of #1309: 29.7 mm below the axis when measured.
    assert!(
        free < -20.0,
        "without the limit the tip reaches only {free:.3}"
    );
    std::fs::remove_dir_all(dir).unwrap();
    let (dir, app) = project("limited", 30.0, None, &limited(-5.0));
    let run = app.regenerate().unwrap();
    let low = lowest(&app, &run);
    assert!(low >= -5.0 - 1e-6, "the tip reaches {low:.6}");
    let messages: Vec<_> = app
        .overview(None, &openchuck_app::JobLog::default())
        .messages
        .into_iter()
        .filter(|m| m.text.starts_with("Lowest tip"))
        .collect();
    assert_eq!(messages.len(), 1, "{messages:?}");
    let text = &messages[0].text;
    assert!(text.contains("operation 'Finish'"), "{text}");
    assert!(text.contains("Lowest tip Z of -5.000 mm"), "{text}");
    assert!(text.contains("up to"), "{text}");
    assert!(!text.contains("safe"), "{text}");
    assert_eq!(
        messages[0].severity,
        openchuck_app::overview::Severity::Warning
    );
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_30_req_gc_07_with_the_limit_off_the_program_is_byte_identical() {
    // An operation saved before the setting existed has none of its values;
    // one with the setting turned off writes the same program.
    let z1 = || Some(PostSelection::Builtin("makera-z1".into()));
    let (dir, mut app) = project("gc07", 6.0, None, &[]);
    app.set_post(z1());
    let absent = app.regenerate().unwrap().gcode;
    assert!(!absent.is_empty(), "no program without the setting");
    std::fs::remove_dir_all(dir).unwrap();
    let off = vec![
        (LIMIT_TIP_Z, ParameterValue::Flag(false)),
        (LOWEST_TIP_Z, ParameterValue::Number(-5.0)),
    ];
    let (dir, mut app) = project("gc07", 6.0, None, &off);
    app.set_post(z1());
    let gcode = app.regenerate().unwrap().gcode;
    assert!(!gcode.is_empty(), "no program with the setting off");
    assert_eq!(gcode, absent);
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_30_req_nfr_12_the_flute_warning_suggests_a_lowest_tip_z_from_the_stick_out() {
    // The owner's answer to Q-135: off by default, and where the tool's
    // stick-out is known the warning suggests a value: the stock's 36 mm
    // radius less the 45 mm stick-out, plus 2 mm.
    let flute = |app: &Application| {
        app.overview(None, &openchuck_app::JobLog::default())
            .messages
            .into_iter()
            .find(|m| m.text.starts_with("Flute length"))
            .map(|m| m.text)
            .unwrap()
    };
    let (dir, app) = project("stick-out", 6.0, Some(45.0), &[]);
    app.regenerate().unwrap();
    let text = flute(&app);
    assert!(text.contains("turn on Limit tip depth"), "{text}");
    assert!(
        text.contains("stick-out of 45.000 mm, a Lowest tip Z of -7.000 mm or higher"),
        "{text}"
    );
    assert!(
        text.contains("the holder and collet are not checked"),
        "{text}"
    );
    std::fs::remove_dir_all(dir).unwrap();
    // Without a stick-out the warning names the setting, and no value.
    let (dir, app) = project("no-stick-out", 6.0, None, &[]);
    app.regenerate().unwrap();
    let text = flute(&app);
    assert!(text.contains("turn on Limit tip depth"), "{text}");
    assert!(!text.contains("a Lowest tip Z of"), "{text}");
    std::fs::remove_dir_all(dir).unwrap();
    // A flute warning whose tip never went below the axis (a bar of radius
    // 2 in 88 mm stock: 42 mm deep for 40 mm of flute) names
    // neither the setting nor a value, though the stick-out is known:
    // holding the tip higher would only leave material.
    let (dir, app) = project_of("high-tip", &hub(), 6.0, 88.0, Some(45.0), &[]);
    app.regenerate().unwrap();
    let text = flute(&app);
    assert!(!text.contains("Limit tip depth"), "{text}");
    assert!(!text.contains("a Lowest tip Z of"), "{text}");
    std::fs::remove_dir_all(dir).unwrap();
}
