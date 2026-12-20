// SPDX-License-Identifier: AGPL-3.0-or-later
//! Probe for issue #1309 (temporary).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use openchuck_app::model::{Axis, Degrees, TransformStep};
use openchuck_app::project::id::{OperationId, SetupId, ToolId};
use openchuck_app::project::{Item, Operation, OrderKey, Placement, Setup, ToolSnapshot};
use openchuck_app::setup::{Millimetres, Stock, builtin};
use openchuck_app::{Application, Command, Threads};
use openchuck_path::RotaryMapping;
use openchuck_testkit::parts::prism;
use openchuck_types::ir::MoveKind;
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::{ControllerMapping, CuttingData, Tool, ToolShape};
use openchuck_types::units::{FeedRate, SpindleSpeed};

fn hub_fin() -> Vec<(f64, f64)> {
    let r = 10.0f64;
    let a0 = (1.0f64 / r).asin();
    let lo = std::f64::consts::FRAC_PI_2 + a0;
    let hi = std::f64::consts::TAU + std::f64::consts::FRAC_PI_2 - a0;
    let n = 120;
    let mut s = Vec::new();
    for i in 0..=n {
        let t = lo + (hi - lo) * f64::from(i) / f64::from(n);
        s.push((r * t.cos(), r * t.sin()));
    }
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

fn tapered() -> ToolSnapshot {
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
    ToolSnapshot {
        id: ToolId::new(),
        order: OrderKey::default(),
        name: "tapered ball".into(),
        tool: Tool {
            shape: ToolShape::TaperedBall {
                tip_radius: Millimetres(0.5),
                taper_half_angle: openchuck_types::units::Degrees(4.0),
            },
            diameter: Millimetres(6.0),
            flute_length: Millimetres(40.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(6.0),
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
    }
}

fn probe(tag: &str, file: &Path, transform: &[TransformStep], strategy: &str) {
    let tag = &format!("{tag}-{strategy}");
    let dir = std::env::temp_dir().join(format!("openchuck-lowest-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = Application::create(&dir, tag, Threads::Exactly(2)).unwrap();
    let (model, inspection) = app.add_model_with(file, None, transform).unwrap();
    let extent = inspection.extent.unwrap();
    eprintln!("{tag}: bounds {:?}", extent.bounds);
    let mut machine = builtin("makera-z1").unwrap().unwrap();
    machine.rotary_origin.x += 17.990_234_375;
    let rotary = RotaryMapping::of_profile(&machine);
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    let setup_id = SetupId::new();
    let mut setup = Setup::new(setup_id, "Setup 1");
    setup.part = Some(model);
    setup.material = Some("oak".into());
    setup.stock = Some(Stock::Cylinder {
        diameter: Millimetres(72.0),
        length: Millimetres(extent.bounds.max.x - extent.bounds.min.x + 2.0),
        x_start: Millimetres(extent.bounds.min.x - 1.0),
    });
    let tool = tapered();
    let tool_id = tool.id;
    let op = Operation {
        enabled: true,
        id: OperationId::new(),
        order: OrderKey::default(),
        name: "Sim".into(),
        setup: setup_id,
        strategy: strategy.into(),
        tool: Some(tool_id),
        selections: Vec::new(),
        boundary: None,
        avoid: Vec::new(),
        check: Vec::new(),
        restriction_options: Default::default(),
        spindle_speed: None,
        material: None,
        parameters: BTreeMap::new(),
    };
    for item in [Item::Setup(setup), Item::Tool(tool), Item::Operation(op)] {
        app.execute(Command::Add {
            item,
            placement: Placement::End,
        })
        .unwrap();
    }
    let run = match app.regenerate() {
        Ok(r) => r,
        Err(e) => {
            eprintln!(
                "{tag}: ERROR {}",
                e.to_string().chars().take(300).collect::<String>()
            );
            return;
        }
    };
    let mut low = Vec::new();
    for s in run.toolpath.groups.iter().flat_map(|g| &g.segments) {
        if s.kind == MoveKind::Cutting {
            let ax = rotary.to_axis(s.end.tip, s.end.a);
            low.push((ax.height, s.end.tip, s.end.a.0.rem_euclid(360.0), ax.across));
        }
    }
    low.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
    eprintln!(
        "{tag}: {} cutting moves, {} with the tip more than 5 mm below the axis",
        low.len(),
        low.iter().filter(|l| l.0 < -5.0).count()
    );
    for l in low.iter().take(4) {
        eprintln!(
            "{tag}: tip Z {:.2} at {:?} A {:.1} across {:.2}",
            l.0, l.1, l.2, l.3
        );
    }
    for w in run.groups.iter().flat_map(|g| &g.warnings) {
        eprintln!(
            "{tag}: warning {}",
            w.text.chars().take(200).collect::<String>()
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn probe_stl_and_step() {
    let dir = std::env::temp_dir().join(format!("openchuck-lowest-files-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let stl = dir.join("hub_fin.stl");
    write_stl(&prism(&hub_fin(), 0.0, 30.0, 30), &stl);
    let step =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/step/valid/hub_fin.step");
    let only =
        std::env::var("PROBE_STRATEGIES").unwrap_or_else(|_| "simultaneous_finishing".to_owned());
    for strategy in only.split(',').filter(|s| !s.is_empty()) {
        probe("stl", &stl, &[], strategy);
        let turn = [TransformStep::Rotate {
            axis: Axis::Y,
            angle: Degrees(90.0),
        }];
        probe("step", &step, &turn, strategy);
    }
}
