// SPDX-License-Identifier: AGPL-3.0-or-later
//! Every strategy on STEP parts through the application (decision record
//! 0056 item 2: a STEP part is machined on its exact `BrepSurface`). Each
//! corpus part is added from its STEP file, placed on the rotary axis and
//! machined with a 3 mm ball in oak on the Makera Z1; each job passes gates 1
//! and 2 on both posts, gives byte-identical G-code at 1, 2 and N threads
//! (GC-07, NFR-06), and does not gouge the exact B-rep: the independent
//! checker of `openchuck_testkit::gouge` (its tool outline only) is run
//! against points sampled on the exact faces, never against the tessellation
//! the tool drops onto. Needs the kernel: `--features kernel-tests`.
#![cfg(feature = "kernel-tests")]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_precision_loss,
    clippy::print_stdout
)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use openchuck_app::model::{Axis, Degrees, TransformStep};
use openchuck_app::project::id::{OperationId, SelectionSetId, SetupId, ToolId};
use openchuck_app::project::{
    ContentHash, Item, Operation, OrderKey, ParameterValue, Placement, SelectionSet,
    SelectionTarget, Setup, ToolSnapshot,
};
use openchuck_app::setup::{Millimetres, Stock, builtin};
use openchuck_app::simulation::SimulationSettings;
use openchuck_app::{Application, Command, PostSelection, Threads};
use openchuck_geom::transform::{brep_placement, transform_brep};
use openchuck_import::step::StepImporter;
use openchuck_import::{ImportOptions, ModelImporter};
use openchuck_path::surface::{ParametricFace, Uv};
use openchuck_path::{BrepEdges, BrepSurface, CurveSource, ExactFace, SurfaceSource, ToolLine};
use openchuck_testkit::gouge::Outline;
use openchuck_types::brep::BrepModel;
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::ir::{MoveKind, Toolpath};
use openchuck_types::job::{CancelToken, JobContext, NoProgress};
use openchuck_types::model::ModelGeometry;
use openchuck_types::tool::{ControllerMapping, CuttingData, Tool, ToolShape};
use openchuck_types::units::{FeedRate, SpindleSpeed};

/// The deepest the tool may reach into the exact surface: the tessellation
/// it drops onto lies inside a convex face by up to the import's linear
/// deflection (0.01 mm), the path tolerance adds to that, and samples 0.25 mm
/// apart miss up to 0.005 mm of a 1.5 mm ball's reach.
const GOUGE_LIMIT: f64 = 0.03;

/// Spacing of the samples on the exact faces, mm.
const SAMPLE: f64 = 0.25;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/step/valid")
        .join(format!("{name}.step"))
}

/// Parts made along Z are turned onto the rotary axis and centred on it.
fn onto_axis() -> Vec<TransformStep> {
    vec![
        TransformStep::Rotate {
            axis: Axis::Y,
            angle: Degrees(90.0),
        },
        TransformStep::CentreOnRotaryAxis,
    ]
}

/// The fixture imported by the kernel and placed by `transform`, as the
/// application places it.
fn placed(name: &str, transform: &[TransformStep]) -> BrepModel {
    let bytes = std::fs::read(fixture(name)).unwrap();
    let cancel = CancelToken::new();
    let imported = StepImporter::new()
        .import(
            &bytes,
            &ImportOptions::default(),
            &JobContext::new(&cancel, &NoProgress),
        )
        .unwrap();
    let ModelGeometry::Brep(model) = imported.geometry else {
        panic!("{name} is not a B-rep");
    };
    let map = brep_placement(&model, transform).unwrap();
    transform_brep(&model, &map).unwrap()
}

fn ball() -> ToolSnapshot {
    let mut cutting_data = BTreeMap::new();
    cutting_data.insert(
        "oak".to_owned(),
        CuttingData {
            spindle_speed: SpindleSpeed(12000.0),
            feed_per_tooth: Millimetres(0.02),
            plunge_feed: FeedRate(150.0),
            stepover: Millimetres(2.0),
            stepdown: Millimetres(2.0),

            largest_cut_section: None,
        },
    );
    ToolSnapshot {
        id: ToolId::new(),
        order: OrderKey::default(),
        name: "3 mm ball".into(),
        tool: Tool {
            shape: ToolShape::BallEnd,
            diameter: Millimetres(3.0),
            flute_length: Millimetres(30.0), // reaches the stock it cuts (decision record 0509)
            overall_length: Millimetres(40.0),
            shank_diameter: Millimetres(3.0),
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

/// One job: a corpus part, its placement, and the operations of its setup.
struct Job {
    part: &'static str,
    transform: Vec<TransformStep>,
    operations: Vec<(&'static str, Vec<(&'static str, ParameterValue)>)>,
}

fn n(v: f64) -> ParameterValue {
    ParameterValue::Number(v)
}

/// Builds the job's project in a new folder: the STEP file copied into
/// `models/`, a cylinder of stock 1 mm larger in radius than the part and
/// 1 mm longer at each end, and the operations in order.
fn build(job: &Job, tag: &str) -> (PathBuf, Application, ContentHash) {
    build_with(job, tag, ball())
}

/// [`build`] with `tool` in place of the 3 mm ball.
fn build_with(job: &Job, tag: &str, tool: ToolSnapshot) -> (PathBuf, Application, ContentHash) {
    let dir = std::env::temp_dir().join(format!(
        "openchuck-step-strategy-{tag}-{}-{}-{}",
        job.part,
        job.operations.first().map_or("none", |o| o.0),
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    let mut app = Application::create(&dir, job.part, Threads::Exactly(2)).unwrap();
    std::fs::create_dir_all(dir.join("models")).unwrap();
    let file = dir.join(format!("models/{}.step", job.part));
    std::fs::copy(fixture(job.part), &file).unwrap();
    let hash = ContentHash::of_bytes(&std::fs::read(&file).unwrap());
    let (model, inspection) = app.add_model_with(&file, None, &job.transform).unwrap();
    let extent = inspection.extent.unwrap();
    // These parts are placed with model X 0 where the reference jobs put it,
    // 17.99 mm in front of the Z1's headstock face (decision record 0649):
    // the copy's reference point is put there, so the stock and links stay
    // inside the travel and the exact surfaces stay in the part's own frame.
    let mut machine = builtin("makera-z1").unwrap().unwrap();
    machine.rotary_origin.x += 17.990_234_375;
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    let setup_id = SetupId::new();
    let mut setup = Setup::new(setup_id, "Setup 1");
    setup.part = Some(model);
    setup.material = Some("oak".into());
    setup.stock = Some(Stock::Cylinder {
        diameter: Millimetres(2.0 * extent.radius.0 + 2.0),
        length: Millimetres(extent.bounds.max.x - extent.bounds.min.x + 2.0),
        x_start: Millimetres(extent.bounds.min.x - 1.0),
    });
    let tool_id = tool.id;
    let mut items = vec![Item::Setup(setup), Item::Tool(tool)];
    for (i, (strategy, parameters)) in job.operations.iter().enumerate() {
        items.push(Item::Operation(Operation {
            enabled: true,
            id: OperationId::new(),
            order: OrderKey::default(),
            name: format!("{} {i}", strategy),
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
            parameters: free_ends_off(strategy)
                .into_iter()
                .chain(parameters.iter().map(|(k, v)| ((*k).to_owned(), v.clone())))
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
    (dir, app, hash)
}

/// Points on the exact faces of `model`, about `SAMPLE` apart, inside each
/// face's trims, bucketed by a 2 mm grid for the gouge search.
struct Samples {
    cells: BTreeMap<[i64; 3], Vec<Point3>>,
}

const CELL: f64 = 2.0;

fn cell_of(p: Point3) -> [i64; 3] {
    [
        (p.x / CELL).floor() as i64,
        (p.y / CELL).floor() as i64,
        (p.z / CELL).floor() as i64,
    ]
}

impl Samples {
    fn of(model: &BrepModel) -> Self {
        let mut cells: BTreeMap<[i64; 3], Vec<Point3>> = BTreeMap::new();
        for face in &model.faces {
            let exact = ExactFace::new(face).unwrap();
            let (lo, hi) = exact.uv_bounds();
            let b = exact.bounding_box();
            let span = (b.max - b.min).length();
            let count = ((span / SAMPLE).ceil() as usize).clamp(8, 600);
            for i in 0..=count {
                for j in 0..=count {
                    let uv = Uv {
                        u: lo.u + (hi.u - lo.u) * i as f64 / count as f64,
                        v: lo.v + (hi.v - lo.v) * j as f64 / count as f64,
                    };
                    if !exact.contains(uv) {
                        continue;
                    }
                    if let Some(p) = exact.point_normal(uv) {
                        cells.entry(cell_of(p.point)).or_default().push(p.point);
                    }
                }
            }
        }
        Self { cells }
    }

    /// The deepest any sample lies inside the tool at any fed pose of
    /// `toolpath`, and where.
    fn deepest(&self, outline: &Outline, toolpath: &Toolpath) -> (f64, Point3) {
        let mut worst = (0.0, Point3::ORIGIN);
        let reach = outline.radius() + CELL;
        for segment in toolpath
            .groups
            .iter()
            .flat_map(|g| &g.segments)
            .filter(|s| s.kind.is_fed())
        {
            let (tip, axis) = (segment.end.tip, segment.end.axis.get());
            // The cells round the flutes, from the tip up the axis.
            let mut near = BTreeSet::new();
            for k in 0..=6 {
                let c = tip + axis * (f64::from(k) * CELL);
                let (a, b) = (
                    cell_of(Point3::new(c.x - reach, c.y - reach, c.z - reach)),
                    cell_of(Point3::new(c.x + reach, c.y + reach, c.z + reach)),
                );
                for x in a[0]..=b[0] {
                    for y in a[1]..=b[1] {
                        for z in a[2]..=b[2] {
                            near.insert([x, y, z]);
                        }
                    }
                }
            }
            for p in near.iter().filter_map(|c| self.cells.get(c)).flatten() {
                let off = *p - tip;
                let z = off.dot(axis);
                let r = (off - axis * z).length();
                let d = outline.depth(r, z);
                if d > worst.0 {
                    worst = (d, *p);
                }
            }
        }
        worst
    }
}

fn outline() -> Outline {
    Outline::new(&ball().tool.profile().unwrap())
}

/// Gates 1 and 2 on both posts, no gouge into the exact surface, and the
/// same G-code at 1, 2 and N threads.
fn check(job: &Job) {
    check_in(job, "check");
}

/// [`check`] in a project folder named by `tag`, so that tests checking the
/// same part with the same strategy, which run at once in one process, do
/// not share (and delete) one folder.
fn check_in(job: &Job, tag: &str) {
    let (dir, mut app, _) = build(job, tag);
    let model = placed(job.part, &job.transform);
    let samples = Samples::of(&model);
    let outline = outline();
    let mut first = None;
    for post in ["makera-z1", "linuxcnc"] {
        app.set_post(Some(PostSelection::parse(post)));
        let result = app
            .regenerate()
            .unwrap_or_else(|e| panic!("{} / {post}: {e}", job.part));
        for report in &result.reports {
            assert!(
                report.is_clean(),
                "{} / {post}: {:?} {:?}",
                job.part,
                &report.findings[..report.findings.len().min(5)],
                report.comparison
            );
        }
        let cuts = result.toolpath.groups.iter().flat_map(|g| &g.segments);
        assert!(
            cuts.filter(|s| s.kind == MoveKind::Cutting).count() > 0,
            "{}: nothing cut",
            job.part
        );
        if first.is_none() {
            let (depth, at) = samples.deepest(&outline, &result.toolpath);
            assert!(
                depth <= GOUGE_LIMIT,
                "{}: the tool reaches {depth:.4} mm into the exact surface at {at:?}",
                job.part
            );
            println!("{}: deepest {depth:.4} mm", job.part);
            first = Some(result.gcode.clone());
        }
    }
    app.set_post(Some(PostSelection::parse("makera-z1")));
    app.save().unwrap();
    for threads in openchuck_testkit::determinism::thread_counts() {
        let mut again = Application::open(&dir, Threads::Exactly(threads)).unwrap();
        again.set_post(Some(PostSelection::parse("makera-z1")));
        assert_eq!(
            again.regenerate().unwrap().gcode,
            first.clone().unwrap(),
            "{} at {threads} threads",
            job.part
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

fn helical() -> (&'static str, Vec<(&'static str, ParameterValue)>) {
    ("helical_finishing", vec![("max_angle_step", n(10.0))])
}

// The square parts with helical finishing, the revolved spline with
// simultaneous finishing and the filleted box with roughing then rest
// machining were left out until the posting defects of OI-236 were fixed
// (decision 0076): the Z1's F word counting A went above the machine's limit
// at the corners, and LinuxCNC's one-decimal F word on moves that are nearly
// all A was more than 1 % of their time.

#[test]
fn req_imp_02_req_op_04_helical_finishing_on_step_parts_does_not_gouge_the_exact_surface() {
    for (part, transform) in [
        ("cylinder", onto_axis()),
        ("cone", onto_axis()),
        ("sphere", Vec::new()),
        ("revolved_spline", onto_axis()),
        ("box", onto_axis()),
        ("filleted_box", onto_axis()),
    ] {
        check(&Job {
            part,
            transform,
            operations: vec![helical()],
        });
    }
}

#[test]
fn req_imp_02_req_op_04_axial_and_indexed_finishing_on_step_parts_do_not_gouge() {
    for part in ["cone", "box"] {
        check(&Job {
            part,
            transform: onto_axis(),
            operations: vec![("axial_finishing", vec![("max_x_step", n(3.0))])],
        });
    }
    check(&Job {
        part: "filleted_box",
        transform: onto_axis(),
        operations: vec![(
            "indexed_finishing",
            vec![
                ("angles", ParameterValue::Text("0, 90, 180, 270".into())),
                ("max_x_step", n(3.0)),
            ],
        )],
    });
}

#[test]
fn req_imp_02_req_op_05_simultaneous_finishing_on_a_step_part_does_not_gouge() {
    for part in ["cone", "revolved_spline"] {
        check(&Job {
            part,
            transform: onto_axis(),
            operations: vec![("simultaneous_finishing", vec![("max_angle_step", n(10.0))])],
        });
    }
}

#[test]
fn req_op_20_req_op_05_a_shank_wider_than_the_ball_breaks_no_pass_with_exact_contact_on() {
    // Issue #1017: with Exact STEP surface contact on, the ball rests on the
    // exact faces and the wider shank on the import's triangles. Read against
    // each other, the triangles' own distance from the faces looked like the
    // shank resting above the ball, and simultaneous finishing broke its path
    // for a shank that meets nothing. Here the shank starts 30 mm up the
    // tool, above the flutes, and 0.0875 mm wider than the ball each side: on
    // the corpus revolved spline (B-spline faces) it meets nothing, so no
    // pass may break for it. Under the rule before the fix this part broke at
    // 194 places; the cone, with analytic faces, broke at none, so it is not
    // run here.
    let part = "revolved_spline";
    let job = Job {
        part,
        transform: onto_axis(),
        operations: vec![(
            "simultaneous_finishing",
            vec![
                ("max_angle_step", n(10.0)),
                ("exact_contact", ParameterValue::Flag(true)),
            ],
        )],
    };
    let mut tool = ball();
    tool.tool.shank_diameter = Millimetres(3.175);
    let (dir, app, _) = build_with(&job, "shank", tool);
    let result = app.regenerate().unwrap_or_else(|e| panic!("{part}: {e}"));
    let cuts = result.toolpath.groups.iter().flat_map(|g| &g.segments);
    assert!(
        cuts.filter(|s| s.kind == MoveKind::Cutting).count() > 0,
        "{part}: nothing cut"
    );
    let shank: Vec<_> = result
        .groups
        .iter()
        .flat_map(|g| &g.warnings)
        .filter(|w| w.topic.as_deref() == Some(openchuck_path::topic::SHANK_CLEARANCE))
        .collect();
    assert!(shank.is_empty(), "{part}: {shank:?}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_30_req_imp_02_the_tip_stays_at_the_lowest_tip_z_on_the_step_hub_with_a_fin() {
    // Issue #1309 on its STEP part (`hub_fin.step`, the exact form of the
    // mesh in `lowest_tip.rs`), finished with a tapered ball of 4 degrees
    // half angle: without a limit its tapered side rests on the fin's outer
    // edge with the tip 35 mm below the axis; with Limit tip depth on, no
    // move takes the tip below the Lowest tip Z (OP-30; decision record
    // 0772).
    let mut tool = ball();
    tool.name = "4 degree tapered ball".into();
    tool.tool.shape = ToolShape::TaperedBall {
        tip_radius: Millimetres(0.5),
        taper_half_angle: openchuck_types::units::Degrees(4.0),
    };
    tool.tool.diameter = Millimetres(6.0);
    tool.tool.shank_diameter = Millimetres(6.0);
    tool.tool.flute_length = Millimetres(40.0);
    tool.tool.overall_length = Millimetres(50.0);
    // Made along Z with the hub on the axis: turned onto X, not centred,
    // so the hub stays on the axis.
    let transform = vec![TransformStep::Rotate {
        axis: Axis::Y,
        angle: Degrees(90.0),
    }];
    let lowest = |app: &Application, run: &openchuck_app::Regeneration| {
        let rotary = openchuck_path::RotaryMapping::of_profile(app.project().machine().unwrap());
        run.toolpath
            .groups
            .iter()
            .flat_map(|g| &g.segments)
            .map(|s| rotary.to_axis(s.end.tip, s.end.a).height)
            .fold(f64::INFINITY, f64::min)
    };
    for (limit, tag) in [(None, "free"), (Some(-5.0), "limited")] {
        let mut parameters = vec![("stepover", n(2.0))];
        if let Some(z) = limit {
            parameters.push(("limit_tip_z", ParameterValue::Flag(true)));
            parameters.push(("lowest_tip_z", n(z)));
        }
        let job = Job {
            part: "hub_fin",
            transform: transform.clone(),
            operations: vec![("simultaneous_finishing", parameters)],
        };
        let (dir, app, _) = build_with(&job, tag, tool.clone());
        let run = app.regenerate().unwrap_or_else(|e| panic!("{tag}: {e}"));
        let low = lowest(&app, &run);
        match limit {
            None => assert!(
                low < -20.0,
                "without the limit the tip reaches only {low:.3}"
            ),
            Some(z) => assert!(low >= z - 1e-6, "the tip reaches {low:.6}"),
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

#[test]
fn req_imp_02_req_op_03_req_op_09_roughing_then_rest_and_pencil_on_a_step_part_do_not_gouge() {
    for part in ["cylinder", "filleted_box"] {
        check(&Job {
            part,
            transform: onto_axis(),
            operations: vec![
                ("rotary_roughing", vec![("stock_to_leave", n(0.5))]),
                ("rest_machining", vec![("max_angle_step", n(10.0))]),
            ],
        });
    }
    // Pencil clean-up follows the part's inside corners (decision 0226): the
    // filleted box has none, its edges are all outside corners, so it says
    // so. The shouldered shaft has one (below).
    let job = Job {
        part: "filleted_box",
        transform: onto_axis(),
        operations: vec![("pencil_finishing", Vec::new())],
    };
    let (dir, app, _) = build(&job, "pencil");
    let e = app.regenerate().unwrap_err().to_string();
    assert!(e.contains("no inside corner to follow"), "{e}");
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_op_09_req_imp_02_pencil_on_a_step_part_follows_its_inside_corner_without_gouging() {
    // OI-234 (b), decision 0226: the shouldered shaft's one inside corner
    // (radius 8, the shoulder 12 mm along) is cut, with gates 1 and 2 clean
    // on both posts, no gouge into the exact faces and the same G-code at 1,
    // 2 and N threads. At a 2 degree crease angle the facets of its fillet
    // are creases in the import's tessellation; on the B-rep they are not.
    let job = Job {
        part: "shouldered_shaft",
        transform: onto_axis(),
        operations: vec![("pencil_finishing", vec![("crease_angle", n(2.0))])],
    };
    check(&job);
    let model = placed(job.part, &job.transform);
    let surface = BrepSurface::new(&model).unwrap();
    let chains = BrepEdges::concave(&model)
        .unwrap()
        .with_crease(2.0)
        .chains(&surface)
        .unwrap();
    assert_eq!(chains.len(), 1, "{chains:?}");
    let (mesh, _) = model.joined_tessellation();
    let in_facets = openchuck_path::pencil::concave_creases(&mesh, 2.0);
    println!(
        "shouldered_shaft: {} creases in the tessellation at 2 degrees, 1 on the B-rep",
        in_facets.len()
    );
    assert!(in_facets.len() > 1, "{}", in_facets.len());
    let x = chains[0].points[0].x;
    for p in &chains[0].points {
        assert!((p.x - x).abs() < 1e-6, "{p:?}");
        assert!((p.y.hypot(p.z) - 8.0).abs() < 0.011, "{p:?}");
    }
    // The 3 mm ball rests on the bar against the shoulder: its tip is on the
    // bar, a tool radius from the corner.
    let (dir, app, _) = build(&job, "pencil-corner");
    let result = app.regenerate().unwrap();
    let cuts: Vec<Point3> = result
        .toolpath
        .groups
        .iter()
        .flat_map(|g| &g.segments)
        .filter(|s| s.kind == MoveKind::Cutting)
        .map(|s| s.end.tip)
        .collect();
    assert!(!cuts.is_empty());
    for tip in &cuts {
        assert!(
            ((tip.x - x).abs() - 1.5).abs() <= 0.05,
            "a cut at X {} with the corner at {x}",
            tip.x
        );
        assert!(
            (tip.y.hypot(tip.z) - 8.0).abs() <= 0.05,
            "a cut at radius {}",
            tip.y.hypot(tip.z)
        );
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_imp_02_tool_drops_on_a_step_part_agree_with_the_exact_surface_within_tolerance() {
    // A ball dropped radially onto the cylinder (radius 10) and the sphere
    // (radius 15) touches with its tip at the radius; the drop is made on the
    // joined tessellation (decision 0017, OI-81), which lies inside the exact
    // surface by at most the import's linear deflection.
    let profile = ball().tool.profile().unwrap();
    let deflection = 0.01;
    for (part, transform, radius, xs) in [
        ("cylinder", onto_axis(), 10.0, (2.0, 48.0)),
        ("sphere", Vec::new(), 15.0, (-0.1, 0.1)),
    ] {
        let model = placed(part, &transform);
        let surface = BrepSurface::new(&model).unwrap();
        let mut worst: f64 = 0.0;
        for i in 0..=20 {
            let x = xs.0 + (xs.1 - xs.0) * f64::from(i) / 20.0;
            for k in 0..72 {
                let a = f64::from(k) * 5.0_f64.to_radians() + 0.013;
                let out = Vec3::new(0.0, a.cos(), a.sin());
                let line = ToolLine {
                    origin: Point3::new(x, 0.0, 0.0) + out * 40.0,
                    axis: UnitVec3::new(out).unwrap(),
                };
                let contact = surface.drop_tool(&profile, &line).unwrap();
                let r = contact.tip.y.hypot(contact.tip.z);
                assert!(
                    r <= radius + 1e-9 && radius - r <= deflection + 1e-6,
                    "{part}: tip at radius {r} at x {x}, angle {k}"
                );
                worst = worst.max(radius - r);
            }
        }
        println!("{part}: drops at most {worst:.5} mm inside the exact surface");
    }
}

#[test]
fn req_op_08_req_nfr_07_a_step_parts_seam_alone_is_no_edge_and_a_rim_is_followed() {
    let job = Job {
        part: "cylinder",
        transform: onto_axis(),
        operations: vec![("edge_following", vec![("depth", n(0.2))])],
    };
    let (dir, mut app, hash) = build(&job, "seam");
    let model = placed(job.part, &job.transform);
    let seam = model.edges.iter().find(|e| e.faces.len() == 1).unwrap().id;
    let rim = model.edges.iter().find(|e| e.faces.len() == 2).unwrap().id;
    let part = app.project().models()[0].id;
    let op = app.project().operations()[0].clone();
    for (edges, ok) in [([seam], false), ([rim], true)] {
        let id = SelectionSetId::new();
        app.execute(Command::Add {
            item: Item::SelectionSet(SelectionSet {
                id,
                order: OrderKey::default(),
                name: "edges".into(),
                model: part,
                model_hash: hash,
                target: SelectionTarget::Edges(edges.into_iter().collect()),
                descriptors: Vec::new(),
                stock_to_leave: None,
                colour: None,
                keep_tangent_edges: None,
            }),
            placement: Placement::End,
        })
        .unwrap();
        let mut with = op.clone();
        with.selections = vec![id];
        app.execute(Command::Replace(Item::Operation(with)))
            .unwrap();
        match (app.regenerate(), ok) {
            (Ok(result), true) => {
                let cuts: Vec<_> = result.toolpath.groups[0]
                    .segments
                    .iter()
                    .filter(|s| s.kind == MoveKind::Cutting)
                    .collect();
                assert!(!cuts.is_empty());
                // One rim: every cut is at one end of the cylinder.
                let x = cuts[0].end.tip.x;
                assert!(cuts.iter().all(|s| (s.end.tip.x - x).abs() < 0.05));
            }
            (Err(e), false) => {
                assert!(e.to_string().contains("none of the chosen edges"), "{e}");
            }
            (other, _) => panic!("{edges:?}: {:?}", other.map(|r| r.notes)),
        }
    }
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn req_nfr_07_a_damaged_step_part_is_an_error_not_a_crash() {
    let job = Job {
        part: "cylinder",
        transform: onto_axis(),
        operations: vec![helical()],
    };
    let (dir, app, _) = build(&job, "damaged");
    let broken = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../testdata/step/broken/truncated_half.step");
    std::fs::copy(broken, dir.join("models/cylinder.step")).unwrap();
    let err = app.regenerate().unwrap_err().to_string();
    assert!(err.contains("STEP"), "{err}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Runs operation `0` of `app` with `edges`, as the pipeline would.
fn run_with(
    dir: &Path,
    app: &Application,
    edges: openchuck_app::operation::EdgeOptions,
) -> Result<openchuck_app::operation::OperationPath, openchuck_app::AppError> {
    let cancel = CancelToken::new();
    let context = JobContext::new(&cancel, &NoProgress);
    openchuck_app::operation::generate_operation_with(
        dir,
        app.project(),
        app.project().operations()[0].id,
        app.strategies(),
        None,
        edges,
        &context,
    )
}

/// The chains a toolpath cut: runs of cutting moves between other moves.
fn cut_runs(path: &openchuck_app::operation::OperationPath) -> usize {
    let mut runs = 0;
    let mut cutting = false;
    for s in &path.group.segments {
        let now = s.kind == MoveKind::Cutting;
        if now && !cutting {
            runs += 1;
        }
        cutting = now;
    }
    runs
}

#[test]
fn req_op_08_keeping_tangent_edges_follows_the_fillet_boundaries_of_a_step_part() {
    use openchuck_app::operation::{EdgeOptions, edge_options};
    let job = Job {
        part: "filleted_box",
        transform: onto_axis(),
        operations: vec![("edge_following", vec![("depth", n(0.2))])],
    };
    let (dir, app, _) = build(&job, "tangent");
    // Off, the default: every edge of the filleted box is tangent (decision
    // 0053), so there is none to follow.
    let operation = &app.project().operations()[0];
    assert_eq!(
        edge_options(app.project(), operation),
        EdgeOptions::default()
    );
    let off = run_with(&dir, &app, EdgeOptions::default())
        .unwrap_err()
        .to_string();
    assert!(off.contains("no edge to follow"), "{off}");
    let err = app.regenerate().unwrap_err().to_string();
    assert!(err.contains("no edge to follow"), "{err}");
    // On: the 48 fillet boundaries, each its own chain, as the library finds
    // them at a crease angle of zero.
    let on = run_with(&dir, &app, EdgeOptions { keep_tangent: true }).unwrap();
    assert_eq!(cut_runs(&on), 48, "{:?}", on.notes);
    // Nothing of the choice is stored: a saved project reads back the same
    // and holds no new field (the stored setting is lane O's, OI-232).
    app.save().unwrap();
    let before: Vec<(PathBuf, String)> = walk(&dir);
    assert!(before.iter().all(|(_, text)| !text.contains("tangent")));
    let reopened = Application::open(&dir, Threads::Exactly(2)).unwrap();
    assert_eq!(reopened.project(), app.project());
    std::fs::remove_dir_all(dir).unwrap();
}

/// Every TOML file of a project folder, with its text.
fn walk(dir: &Path) -> Vec<(PathBuf, String)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for entry in std::fs::read_dir(&d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.extension().is_some_and(|e| e == "toml") {
                let text = std::fs::read_to_string(&path).unwrap();
                out.push((path, text));
            }
        }
    }
    out.sort();
    out
}

/// Face free ends off for the strategies that have it: these tests check the
/// strategies against the exact surface, not free ends, and their parts in
/// bar stock are deeper than the test tool's flutes, which a new operation
/// facing free ends would refuse (decision record 0344, OI-1396).
fn free_ends_off(strategy: &str) -> BTreeMap<String, ParameterValue> {
    let mut out = BTreeMap::new();
    if ["helical_finishing", "axial_finishing", "rest_machining"].contains(&strategy) {
        out.insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    }
    // Adaptive spacing off too: not what this checks, and a new operation
    // has it on (decision record 0239).
    if [
        "helical_finishing",
        "axial_finishing",
        "indexed_finishing",
        "simultaneous_finishing",
    ]
    .contains(&strategy)
    {
        out.insert("adaptive_spacing".to_owned(), ParameterValue::Flag(false));
    }
    out
}

// ---- swarf keeps off the faces at the ends of a blade (issue #442) --------

/// A model point turned about X by `degrees`.
fn turned_about_x(p: Vec3, degrees: f64) -> Vec3 {
    let (s, c) = degrees.to_radians().sin_cos();
    Vec3::new(p.x, c * p.y - s * p.z, s * p.y + c * p.z)
}

/// The tool at every pose of `path` and at the quarter, half and three
/// quarter points of each move between them, on the machine's straight
/// move in X, Y, Z and A (decision 0255 item 5), as (tip, axis) in the
/// model frame. The sense in which A turns the part is read from the poses.
fn swarf_stations(path: &openchuck_path::swarf::FacePath) -> Vec<(Point3, Vec3)> {
    let up = Vec3::new(0.0, 0.0, 1.0);
    let sense = |s: f64| {
        path.poses()
            .map(|p| (turned_about_x(p.axis.get(), s * p.a.0) - up).length())
            .fold(0.0, f64::max)
    };
    let s = if sense(1.0) < sense(-1.0) { 1.0 } else { -1.0 };
    let mut out = Vec::new();
    for run in &path.runs {
        for (i, p) in run.iter().enumerate() {
            out.push((p.tip, p.axis.get()));
            let Some(q) = run.get(i + 1) else { continue };
            let (mp, mq) = (
                turned_about_x(p.tip.to_vec(), s * p.a.0),
                turned_about_x(q.tip.to_vec(), s * q.a.0),
            );
            for f in [0.25, 0.5, 0.75] {
                let a = p.a.0 + (q.a.0 - p.a.0) * f;
                let tip = turned_about_x(mp + (mq - mp) * f, -s * a);
                out.push((Point3::new(tip.x, tip.y, tip.z), turned_about_x(up, -s * a)));
            }
        }
    }
    out
}

/// The deepest cut into face `face` of `model` by the tool at `stations`,
/// proven by the test kit's bounded checker (decision 0255): the largest
/// upper bound of the cut, mm (zero when it keeps clear).
fn bounded_cut(
    model: &BrepModel,
    face: u32,
    tool: &openchuck_types::tool::profile::RevolvedProfile,
    stations: &[(Point3, Vec3)],
) -> f64 {
    use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
    let mut one = model.clone();
    one.faces.retain(|f| f.id.0 == face);
    let geometry = Geometry::of_faces(&one).unwrap();
    let convex = ConvexTool::new(tool).unwrap();
    let settings = Settings {
        margin: 5.0,
        tolerance: 0.0005,
        budget: 4_000_000,
    };
    stations
        .iter()
        .map(|(tip, axis)| {
            let b = geometry.clearance(&convex, *tip, *axis, &settings).unwrap();
            -b.lower
        })
        .fold(0.0, f64::max)
}

#[test]
fn req_op_07_req_op_12_swarf_on_the_blisk_keeps_off_the_wall_at_the_end_of_a_twisted_blade() {
    // Issue #442 (decision 0532): on the repository's blisk, blade 9 meets
    // the disc's wall (face 2) at X = 20 obliquely and the end plane (face
    // 15) at X = 60. Before, a 3 mm flat end mill cut the wall 1.5 mm deep;
    // with the faces next to the blade given, the pass stops short of the
    // wall (by more than the tool radius, the blade being twisted) and the
    // bounded checker finds the wall and the end plane cut by no more than
    // the tolerance and the sampling of a guarded face (OI-636, OI-2078).
    // The hub (face 8), met by the ends of the rulings all along, is
    // measured and reported, not stopped short of.
    use openchuck_path::region::RegionConstraint;
    use openchuck_path::swarf::{Settings, face_path};
    use openchuck_types::brep::FaceId;
    let model = placed("blisk", &[TransformStep::CentreOnRotaryAxis]);
    let blade = FaceId(9);
    let next: Vec<FaceId> = model
        .edges
        .iter()
        .filter(|e| e.faces.contains(&blade))
        .flat_map(|e| e.faces.iter().copied())
        .filter(|f| *f != blade)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    assert!(
        next.contains(&FaceId(2)) && next.contains(&FaceId(15)),
        "{next:?}"
    );
    let selected = BrepSurface::with_faces(&model, &[blade]).unwrap();
    let face = selected.exact_faces().into_iter().next().unwrap();
    let neighbours = BrepSurface::with_faces(&model, &next).unwrap();
    let tool = Tool {
        shape: ToolShape::FlatEnd,
        diameter: openchuck_types::units::Millimetres(3.0),
        flute_length: openchuck_types::units::Millimetres(30.0),
        overall_length: openchuck_types::units::Millimetres(80.0),
        shank_diameter: openchuck_types::units::Millimetres(3.0),
        flute_count: 2,
        material: None,
        centre_cutting: None,
        stick_out: None,
    }
    .profile()
    .unwrap();
    let rotary = openchuck_path::RotaryMapping::of_profile(
        &openchuck_types::machine::MachineProfile::example_x_rotary(),
    );
    let settings = Settings {
        tolerance: 0.01,
        stock_to_leave: 0.0,
        tip_extension: 0.0,
        max_material_left: 0.1,
        reverse_tip_end: false,
        reverse_direction: false,
        keep_off_end_faces: true,
    };
    let cancel = CancelToken::new();
    let ctx = JobContext::new(&cancel, &NoProgress);
    let made = |region: &RegionConstraint<'_>| {
        face_path(face, &tool, rotary, &settings, region, &ctx).unwrap()
    };
    let before = made(&RegionConstraint::default());
    assert!(
        bounded_cut(&model, 2, &tool, &swarf_stations(&before)) > 1.4,
        "before, the wall at X = 20 is cut"
    );
    let path = made(&RegionConstraint {
        neighbours: Some(&neighbours),
        ..RegionConstraint::default()
    });
    let stations = swarf_stations(&path);
    for wall in [2, 15] {
        let cut = bounded_cut(&model, wall, &tool, &stations);
        assert!(cut <= 0.02, "face {wall} is cut {cut} mm");
    }
    let wall = path
        .limits
        .end_stops
        .iter()
        .find(|e| e.face == 2)
        .unwrap_or_else(|| panic!("{:?}", path.limits.end_stops));
    assert!(wall.length > 6.0, "{wall:?}: more than the tool radius");
    let hub = path
        .limits
        .neighbour_cuts
        .iter()
        .find(|c| c.face == 8)
        .unwrap_or_else(|| panic!("{:?}", path.limits.neighbour_cuts));
    assert!(!hub.end && hub.depth > 0.2, "{hub:?}");
    assert!(path.refusal(settings.material_left_limit()).is_none());
}

/// The blisk placed as the face-flow reference job places it (OI-2007): its
/// longest span along X, centred on the rotary axis, its end 10 mm from the
/// chuck, as `examples/swarf_floor.rs` and `examples/face_flow_blisk.rs` do.
fn blisk_on_axis() -> BrepModel {
    let raw = placed("blisk", &[]);
    let bounds = |m: &BrepModel| {
        let (t, _) = m.joined_tessellation();
        let mut lo = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in &t.vertices {
            lo = Point3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
            hi = Point3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
        }
        (lo, hi)
    };
    let (lo, hi) = bounds(&raw);
    let spans = [hi.x - lo.x, hi.y - lo.y, hi.z - lo.z];
    let mut steps = Vec::new();
    if spans[2] > spans[0] && spans[2] > spans[1] {
        steps.push(TransformStep::Rotate {
            axis: Axis::Y,
            angle: Degrees(90.0),
        });
    } else if spans[1] > spans[0] && spans[1] > spans[2] {
        steps.push(TransformStep::Rotate {
            axis: Axis::Z,
            angle: Degrees(-90.0),
        });
    }
    steps.push(TransformStep::CentreOnRotaryAxis);
    let turned = transform_brep(&raw, &brep_placement(&raw, &steps).unwrap()).unwrap();
    steps.push(TransformStep::Translate {
        x: 10.0 - bounds(&turned).0.x,
        y: 0.0,
        z: 0.0,
    });
    transform_brep(&raw, &brep_placement(&raw, &steps).unwrap()).unwrap()
}

/// The distance from `q` to the polyline `line`.
fn to_polyline(q: Point3, line: &[Point3]) -> f64 {
    line.windows(2)
        .map(|w| {
            let d = w[1] - w[0];
            let t = ((q - w[0]).dot(d) / d.dot(d)).clamp(0.0, 1.0);
            q.distance(w[0] + d * t)
        })
        .fold(f64::INFINITY, f64::min)
}

/// The face-flow reference job on the STEP blisk (OP-28; decision record
/// 0525; OI-2007, OI-2004): blade floor face 8, a cone between the roots of
/// blades 7 and 9 (edges 39 and 42), cut with the reference jobs' 3 mm ball.
/// The passes lie on the floor and run between the two blade roots; the
/// independent bounded checker (decision 0255) finds no cut into any face
/// of the blisk, the blade walls included, beyond the tolerance, at every
/// point and at the middle and quarter points of every move as the machine
/// makes it; the strip along the walls the ball cannot reach is reported,
/// not cut; and the output is the same at 1, 2 and N threads.
#[test]
fn req_op_28_face_flow_on_the_blisk_floor_runs_between_the_blade_roots_without_gouging() {
    use std::sync::Arc;

    use openchuck_path::face_flow::FaceFlow;
    use openchuck_path::params::names;
    use openchuck_path::{AcceptAll, AnalyticStock, RotaryMapping, Strategy, StrategyInput};
    use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
    use openchuck_types::brep::FaceId;
    use openchuck_types::ir::PathTags;
    use openchuck_types::machine::Clearance;

    const TOLERANCE: f64 = 0.01;
    let model = blisk_on_axis();
    let edge = |id: u32| model.edges[id as usize].polyline.clone();
    let (guide, opposite) = (edge(39), edge(42));
    assert_eq!(model.edges[39].faces.len(), 2);
    let tool = ball().tool.profile().unwrap();
    let machine = builtin("makera-z1").unwrap().unwrap();
    let rotary = RotaryMapping::of_profile(&machine);
    let surface = BrepSurface::new(&model).unwrap();
    let stock = AnalyticStock::Cylinder {
        radius: 21.0,
        x_start: 9.0,
        x_end: 61.0,
    };
    let tags = PathTags {
        operation: "op".into(),
        setup: "setup".into(),
        tool: "tool".into(),
    };
    let input = StrategyInput {
        surface: &surface,
        stock: &stock,
        collision: &AcceptAll,
        tool: &tool,
        rotary,
        clearance: Clearance {
            radius: Millimetres(26.0),
            safe_z: Millimetres(36.0),
        },
        max_feeds: machine.max_feeds,
        tags: &tags,
        facing: None,
        keep_out: &[],
        shank: None,
    };
    let values: BTreeMap<String, openchuck_path::ParameterValue> = [
        (names::STEPOVER, 0.3),
        (names::TOLERANCE, TOLERANCE),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), openchuck_path::ParameterValue::Number(v)))
    .collect();
    let strategy = FaceFlow::on_brep(Arc::new(model.clone()), vec![FaceId(8)], Vec::new());
    let parameters = strategy.resolve_parameters(&values).unwrap();
    let run = || {
        let cancel = CancelToken::new();
        strategy
            .passes_with_notes(
                &input,
                None,
                &parameters,
                &JobContext::new(&cancel, &NoProgress),
            )
            .unwrap()
    };
    let started = std::time::Instant::now();
    let out = run();
    let took = started.elapsed().as_secs_f64();

    // The guide is the longer blade root, the opposite side the other.
    let notes = out.notes().join("\n");
    assert!(
        notes.contains("face 8 is cut from its guide, edge 39"),
        "{notes}"
    );

    // The ball rests on the floor at every point (its centre one radius
    // from it; where it also touches a blade wall within the tolerance the
    // reported contact may be on the wall), at a share of the way across
    // that holds along each pass: the passes follow the blade roots.
    let floor = BrepSurface::with_faces(&model, &[FaceId(8)]).unwrap();
    let radius = tool.cutting_radius();
    for pass in &out.passes {
        let shares: Vec<f64> = pass
            .points
            .iter()
            .map(|c| {
                let centre = c.tip + rotary.tool_axis(c.a).get() * radius;
                let on = floor.project(centre).unwrap();
                let gap = on.point.distance(centre) - radius;
                assert!(
                    gap.abs() <= TOLERANCE + 0.001,
                    "the ball is {gap} mm off the floor"
                );
                let (g, o) = (
                    to_polyline(on.point, &guide),
                    to_polyline(on.point, &opposite),
                );
                g / (g + o)
            })
            .collect();
        let spread = shares.iter().fold(f64::NEG_INFINITY, |m, s| m.max(*s))
            - shares.iter().fold(f64::INFINITY, |m, s| m.min(*s));
        assert!(spread < 0.1, "a pass wanders {spread} of the way across");
    }

    // No cut into any face of the blisk beyond the tolerance, by the
    // independent bounded checker, at the points and the middle and quarter
    // points of each straight machine move.
    let exact = Geometry::of_faces(&model).unwrap();
    let ball_tool = ConvexTool::new(&tool).unwrap();
    let settings = Settings {
        margin: 0.5,
        tolerance: 0.001,
        budget: 4_000_000,
    };
    let mut deepest: f64 = 0.0;
    let mut poses = 0usize;
    let mut check = |tip: Point3, a: openchuck_types::units::Degrees| {
        let axis = rotary.tool_axis(a).get();
        let c = exact.clearance(&ball_tool, tip, axis, &settings).unwrap();
        deepest = deepest.min(c.lower);
        poses += 1;
    };
    for pass in &out.passes {
        for c in &pass.points {
            check(c.tip, c.a);
        }
        for w in pass.points.windows(2) {
            let (pa, pb) = (
                rotary.to_axis(w[0].tip, w[0].a),
                rotary.to_axis(w[1].tip, w[1].a),
            );
            let bb = openchuck_path::rotary::nearest_turn(w[1].a, w[0].a);
            for f in [0.25, 0.5, 0.75] {
                let a = openchuck_types::units::Degrees(w[0].a.0 + (bb.0 - w[0].a.0) * f);
                let tip = rotary.to_model(
                    openchuck_path::rotary::AxisPosition {
                        along: pa.along + (pb.along - pa.along) * f,
                        across: pa.across + (pb.across - pa.across) * f,
                        height: pa.height + (pb.height - pa.height) * f,
                    },
                    a,
                );
                check(tip, a);
            }
        }
    }
    assert!(
        deepest >= -(TOLERANCE + 0.001),
        "cuts {deepest} mm into the blisk"
    );

    // The strip along the blade walls the ball cannot reach is reported.
    assert!(!out.unreached.is_empty());
    let area: f64 = out.unreached.iter().map(|u| u.area).sum();
    assert!(
        out.warnings()
            .iter()
            .any(|w| w.text.contains("cannot reach"))
    );
    println!(
        "face-flow on the blisk floor: {} runs, {} points, {took:.2} s; {poses} poses checked, \
         deepest {deepest:.4} mm; unreached {} areas, {area:.1} mm2 ({:?})",
        out.passes.len(),
        out.passes.iter().map(|p| p.points.len()).sum::<usize>(),
        out.unreached.len(),
        out.unreached.iter().map(|u| u.reason).collect::<Vec<_>>()
    );

    // The same passes at 1, 2 and N threads (GC-07, NFR-06).
    let runs = openchuck_testkit::determinism::check(|| format!("{:?}", run().passes).into_bytes())
        .unwrap();
    assert_eq!(runs.len(), 4);
}

/// Issue #917, the owner's answer A: on the STEP blisk, five rays at a
/// station, one a blade, grazed the edge between two faces and missed, and
/// the zone finder took that 0.1 mm station off the axis, round its box
/// middle 1.3 mm away: simultaneous finishing's spiral was split there, its
/// path went round the false centre, and a note said the section does not
/// surround the axis. A missed ray is now tried again 0.01° either side, and
/// the axis is kept where 98% of the rays meet the part, so the blisk, whose
/// every section surrounds the axis, is driven round the axis throughout.
#[test]
fn req_op_26_req_op_05_simultaneous_finishing_on_the_step_blisk_keeps_the_axis() {
    use openchuck_path::params::names;
    use openchuck_path::simultaneous::SimultaneousFinishing;
    use openchuck_path::{AcceptAll, AnalyticStock, RotaryMapping, Strategy, StrategyInput};
    use openchuck_types::ir::PathTags;
    use openchuck_types::machine::Clearance;

    let model = blisk_on_axis();
    let tool = ball().tool.profile().unwrap();
    let machine = builtin("makera-z1").unwrap().unwrap();
    let surface = BrepSurface::new(&model).unwrap();
    let stock = AnalyticStock::Cylinder {
        radius: 21.0,
        x_start: 9.0,
        x_end: 61.0,
    };
    // Held either side of ten stations round X 47.998, where a false strip
    // was found (X 47.973 to 48.023): the path and its zones are made there
    // only, which keeps the test short (docs/ci-performance.md). The held
    // edges lie on the whole part's grid of 0.1 mm stations, so the stations
    // are where they are for the whole part.
    let bounds = surface.bounds();
    let (lo, hi) = (bounds.min.x, bounds.max.x);
    let step = (hi - lo) / ((hi - lo) / 0.1).ceil();
    let first = ((47.998 - lo) / step).floor() - 5.0;
    let keep_out = [
        (lo - 10.0, lo + first * step),
        (lo + (first + 10.0) * step, hi + 10.0),
    ];
    let tags = PathTags {
        operation: "op".into(),
        setup: "setup".into(),
        tool: "tool".into(),
    };
    let input = StrategyInput {
        surface: &surface,
        stock: &stock,
        collision: &AcceptAll,
        tool: &tool,
        rotary: RotaryMapping::of_profile(&machine),
        clearance: Clearance {
            radius: Millimetres(26.0),
            safe_z: Millimetres(36.0),
        },
        max_feeds: machine.max_feeds,
        tags: &tags,
        facing: None,
        keep_out: &keep_out,
        shank: None,
    };
    let mut values: BTreeMap<String, openchuck_path::ParameterValue> = [
        (names::STEPOVER, 1.0),
        (names::TOLERANCE, 0.01),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
        ("max_angle_step", 10.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), openchuck_path::ParameterValue::Number(v)))
    .collect();
    values.insert(
        "adaptive_spacing".to_owned(),
        openchuck_path::ParameterValue::Flag(false),
    );
    let strategy = SimultaneousFinishing;
    let parameters = strategy.resolve_parameters(&values).unwrap();
    let cancel = CancelToken::new();
    let out = strategy
        .passes_with_notes(
            &input,
            None,
            &parameters,
            &JobContext::new(&cancel, &NoProgress),
        )
        .unwrap();
    let notes = out.notes().join("\n");
    assert!(
        !notes.contains("does not surround the rotary axis"),
        "{notes}"
    );
}

/// Issue #862: face flow on the blisk's end face 15, a plane across the
/// rotary axis, at a stepover of 1 mm. The ball can reach it only with the
/// side of its tip. Before, whether each sample read contact depended on
/// rounding, so its passes broke into about 12,000 pieces, some with the
/// tool down on the hub, and an unreached area was given as "inf mm2". Now
/// the passes are whole where the ball can reach, rest beside the face, cut
/// no face of the blisk beyond the tolerance, every area is finite, the
/// owner's note says how the face is cut, and the output is the same at 1,
/// 2 and N threads.
#[test]
fn req_op_28_req_op_12_face_flow_on_the_blisk_end_face_cuts_it_with_the_side_of_the_tip() {
    use std::sync::Arc;

    use openchuck_path::face_flow::FaceFlow;
    use openchuck_path::params::names;
    use openchuck_path::{AcceptAll, AnalyticStock, RotaryMapping, Strategy, StrategyInput};
    use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
    use openchuck_types::brep::FaceId;
    use openchuck_types::ir::PathTags;
    use openchuck_types::machine::Clearance;

    const TOLERANCE: f64 = 0.01;
    let model = blisk_on_axis();
    let tool = ball().tool.profile().unwrap();
    let machine = builtin("makera-z1").unwrap().unwrap();
    let rotary = RotaryMapping::of_profile(&machine);
    let surface = BrepSurface::new(&model).unwrap();
    let stock = AnalyticStock::Cylinder {
        radius: 21.0,
        x_start: 9.0,
        x_end: 61.0,
    };
    let tags = PathTags {
        operation: "op".into(),
        setup: "setup".into(),
        tool: "tool".into(),
    };
    let input = StrategyInput {
        surface: &surface,
        stock: &stock,
        collision: &AcceptAll,
        tool: &tool,
        rotary,
        clearance: Clearance {
            radius: Millimetres(26.0),
            safe_z: Millimetres(36.0),
        },
        max_feeds: machine.max_feeds,
        tags: &tags,
        facing: None,
        keep_out: &[],
        shank: None,
    };
    let values: BTreeMap<String, openchuck_path::ParameterValue> = [
        (names::STEPOVER, 1.0),
        (names::TOLERANCE, TOLERANCE),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), openchuck_path::ParameterValue::Number(v)))
    .collect();
    let strategy = FaceFlow::on_brep(Arc::new(model.clone()), vec![FaceId(15)], Vec::new());
    let parameters = strategy.resolve_parameters(&values).unwrap();
    let run = || {
        let cancel = CancelToken::new();
        strategy
            .passes_with_notes(
                &input,
                None,
                &parameters,
                &JobContext::new(&cancel, &NoProgress),
            )
            .unwrap()
    };
    let started = std::time::Instant::now();
    let out = run();
    let took = started.elapsed().as_secs_f64();
    let points: usize = out.passes.iter().map(|p| p.points.len()).sum();
    println!(
        "face flow on the blisk's end face 15: {} runs, {points} points, {took:.2} s; {} \
         unreached areas",
        out.passes.len(),
        out.unreached.len()
    );
    let notes = out.notes().join("\n");
    assert!(
        notes.contains(
            "face 15 lies across the rotary axis: the tool can reach it only with the side of \
             its tip, so the passes on it are cut that way."
        ),
        "{notes}"
    );
    assert!(!out.passes.is_empty());
    // 127 runs, against 11,919 before (most of them pieces of 3 passes).
    const RUNS: usize = 200;
    assert!(out.passes.len() <= RUNS, "{} runs", out.passes.len());
    // Every area is finite, and so is every word about it.
    for u in &out.unreached {
        assert!(u.area.is_finite() && u.area >= 0.0, "{u:?}");
    }
    for w in out.warnings() {
        assert!(!w.text.contains("inf"), "{}", w.text);
    }
    // The ball rests beside the face: its centre one radius from it, and
    // not down on the hub.
    let end = BrepSurface::with_faces(&model, &[FaceId(15)]).unwrap();
    let radius = tool.cutting_radius();
    for pass in &out.passes {
        for c in &pass.points {
            let centre = c.tip + rotary.tool_axis(c.a).get() * radius;
            let on = end.project(centre).unwrap();
            let gap = on.point.distance(centre) - radius;
            assert!(
                gap.abs() <= TOLERANCE + 0.001,
                "the ball is {gap} mm off face 15 at {centre:?}"
            );
        }
    }
    // No cut into any face of the blisk beyond the tolerance, by the
    // independent bounded checker.
    let exact = Geometry::of_faces(&model).unwrap();
    let ball_tool = ConvexTool::new(&tool).unwrap();
    let settings = Settings {
        margin: 0.5,
        tolerance: 0.001,
        budget: 4_000_000,
    };
    let mut deepest: f64 = 0.0;
    for pass in &out.passes {
        for c in &pass.points {
            let axis = rotary.tool_axis(c.a).get();
            let clearance = exact.clearance(&ball_tool, c.tip, axis, &settings).unwrap();
            deepest = deepest.min(clearance.lower);
        }
    }
    assert!(
        deepest >= -(TOLERANCE + 0.001),
        "cuts {deepest} mm into the blisk"
    );
    // The same passes at 1, 2 and N threads (GC-07, NFR-06).
    let runs = openchuck_testkit::determinism::check(|| format!("{:?}", run().passes).into_bytes())
        .unwrap();
    assert_eq!(runs.len(), 4);
}

/// A ramp entry on a STEP part (decision 0543, the owner's answers; D10):
/// the back-and-forth ramp was refused on every STEP part, its clearance
/// certificate needing triangles with a proved error. Following the pass,
/// the ramp needs no certificate: helical finishing ramps round its rings
/// and its spiral, and roughing round its layers, without gouging the exact
/// surface, the same at 1, 2 and N threads.
#[test]
fn req_op_11_req_imp_02_a_ramp_on_a_step_part_follows_the_pass_without_gouging() {
    let ramp = |shape: &str| {
        vec![
            ("max_angle_step", n(10.0)),
            ("entry", ParameterValue::Text("ramp".into())),
            ("pass_shape", ParameterValue::Text(shape.into())),
            ("allow_single_point_plunge", ParameterValue::Flag(true)),
        ]
    };
    for (part, shape) in [("cone", "rings"), ("revolved_spline", "helix")] {
        check_in(
            &Job {
                part,
                transform: onto_axis(),
                operations: vec![("helical_finishing", ramp(shape))],
            },
            "ramp",
        );
    }
}

/// Issue #778: swarf with Entry Ramp on the public blisk, as the user
/// guide's swarf example sets it up (`blisk-start`, the blade wall, face 19,
/// the 3 mm flat end mill, the faces next to it given so the pass keeps off
/// the walls at its ends, as the application gives them). The swarf pass
/// turns A while its tip moves along the blade; its entry ramp, checked only
/// against the operation's face set, turned A round the part at the pass's
/// start and swept the tool through the other blades' tips at the far end
/// (0.946 mm deep at X 60.6 on `main` `ccc9a878`). Now it follows the pass
/// (decision record 0645). The independent bounded checker (decision 0255)
/// measures every entry move (its poses and the quarter, half and three
/// quarter points of each machine move) and every cutting move against
/// every face of the blisk, not only the face set: the entry cuts no deeper
/// than the pass itself, within the checker's tolerance.
#[test]
fn req_op_11_req_op_07_a_swarf_ramp_on_the_blisk_cuts_no_deeper_than_its_pass() {
    use openchuck_path::params::names;
    use openchuck_path::region::RegionConstraint;
    use openchuck_path::swarf::Swarf;
    use openchuck_path::{AcceptAll, AnalyticStock, RotaryMapping, StrategyInput};
    use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
    use openchuck_types::brep::FaceId;
    use openchuck_types::ir::PathTags;
    use openchuck_types::machine::Clearance;

    let model = blisk_on_axis();
    let blade = FaceId(19);
    let next: Vec<FaceId> = model
        .edges
        .iter()
        .filter(|e| e.faces.contains(&blade))
        .flat_map(|e| e.faces.iter().copied())
        .filter(|f| *f != blade)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect();
    let neighbours = BrepSurface::with_faces(&model, &next).unwrap();
    let tool = Tool {
        shape: ToolShape::FlatEnd,
        diameter: Millimetres(3.0),
        flute_length: Millimetres(16.0),
        overall_length: Millimetres(50.0),
        shank_diameter: Millimetres(3.0),
        flute_count: 2,
        material: None,
        centre_cutting: Some(true),
        stick_out: None,
    }
    .profile()
    .unwrap();
    let machine = builtin("makera-z1").unwrap().unwrap();
    let rotary = RotaryMapping::of_profile(&machine);
    let surface = BrepSurface::with_faces(&model, &[blade]).unwrap();
    let stock = AnalyticStock::Cylinder {
        radius: 21.0,
        x_start: 9.0,
        x_end: 61.0,
    };
    let tags = PathTags {
        operation: "op".into(),
        setup: "setup".into(),
        tool: "tool".into(),
    };
    let input = StrategyInput {
        surface: &surface,
        stock: &stock,
        collision: &AcceptAll,
        tool: &tool,
        rotary,
        clearance: Clearance {
            radius: Millimetres(26.0),
            safe_z: Millimetres(36.0),
        },
        max_feeds: machine.max_feeds,
        tags: &tags,
        facing: None,
        keep_out: &[],
        shank: None,
    };
    let mut values: BTreeMap<String, openchuck_path::ParameterValue> = [
        (names::TOLERANCE, 0.01),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), openchuck_path::ParameterValue::Number(v)))
    .collect();
    values.insert(
        names::ENTRY.into(),
        openchuck_path::ParameterValue::Text("ramp".into()),
    );
    let region = RegionConstraint {
        neighbours: Some(&neighbours),
        ..RegionConstraint::default()
    };
    let cancel = CancelToken::new();
    let path = openchuck_path::generate_in_region(
        &Swarf,
        &input,
        &region,
        &values,
        &JobContext::new(&cancel, &NoProgress),
    )
    .unwrap();
    let exact = Geometry::of_faces(&model).unwrap();
    let convex = ConvexTool::new(&tool).unwrap();
    let settings = Settings {
        margin: 0.5,
        tolerance: 0.001,
        budget: 4_000_000,
    };
    // The deepest cut (a negative clearance) and where, of the entry moves
    // and of the cutting moves.
    let mut entry: (f64, Point3) = (0.0, Point3::new(0.0, 0.0, 0.0));
    let mut cutting: f64 = 0.0;
    let mut entry_moves = 0usize;
    let mut prev = path.group.start;
    for s in &path.group.segments {
        let is_entry = matches!(s.kind, MoveKind::LeadIn | MoveKind::Plunge);
        if is_entry || s.kind == MoveKind::Cutting {
            entry_moves += usize::from(is_entry);
            let (pa, pb) = (
                rotary.to_axis(prev.tip, prev.a),
                rotary.to_axis(s.end.tip, s.end.a),
            );
            for f in [0.25, 0.5, 0.75, 1.0] {
                let a = openchuck_types::units::Degrees(prev.a.0 + (s.end.a.0 - prev.a.0) * f);
                let tip = rotary.to_model(
                    openchuck_path::rotary::AxisPosition {
                        along: pa.along + (pb.along - pa.along) * f,
                        across: pa.across + (pb.across - pa.across) * f,
                        height: pa.height + (pb.height - pa.height) * f,
                    },
                    a,
                );
                let c = exact
                    .clearance(&convex, tip, rotary.tool_axis(a).get(), &settings)
                    .unwrap()
                    .lower;
                if is_entry && c < entry.0 {
                    entry = (c, tip);
                } else if !is_entry {
                    cutting = cutting.min(c);
                }
            }
        }
        prev = s.end;
    }
    assert!(entry_moves > 2, "a ramp, not a plunge: {entry_moves} moves");
    assert!(
        entry.0 >= cutting.min(0.0) - 0.02,
        "the entry cuts {:.3} mm into the blisk at {:?}, the pass {:.3} mm",
        -entry.0,
        entry.1,
        -cutting
    );
    println!(
        "swarf ramp on the blisk: {entry_moves} entry moves, deepest {:.4} mm; the pass's \
         cutting moves {:.4} mm",
        -entry.0, -cutting
    );
}

/// The cutting runs of the last operation's toolpath and their moves, and
/// the tips of its cutting moves.
fn last_runs(app: &Application) -> (usize, usize, Vec<Point3>) {
    let result = app.regenerate().unwrap();
    let segments = &result.toolpath.groups.last().unwrap().segments;
    let mut runs = 0;
    let mut cutting = false;
    for s in segments {
        let now = s.kind == MoveKind::Cutting;
        runs += usize::from(now && !cutting);
        cutting = now;
    }
    let tips: Vec<Point3> = segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting)
        .map(|s| s.end.tip)
        .collect();
    (runs, tips.len(), tips)
}

#[test]
fn req_op_27_req_op_09_pencil_with_a_flat_end_cuts_the_same_passes_with_exact_contact_on_or_off() {
    // Issue #632: with no finishing operation before it, the corner has
    // material all round, and the exact drop, which moves the tool by at
    // most the tessellation's deflection, gives the same passes as the
    // tessellation, alone or after roughing. (After axial finishing with a
    // tapered ball the two once differed: decision 0676 item 4, put right by
    // decision 0684, whose own test covers that case.)
    for before in [
        Vec::new(),
        vec![("rotary_roughing", vec![("stock_to_leave", n(0.5))])],
    ] {
        let mut counts = Vec::new();
        for exact in [false, true] {
            let mut operations = before.clone();
            operations.push((
                "pencil_finishing",
                vec![("exact_contact", ParameterValue::Flag(exact))],
            ));
            let job = Job {
                part: "shouldered_shaft",
                transform: onto_axis(),
                operations,
            };
            let (dir, mut app, _) = build(&job, &format!("pencil-flat-{exact}-{}", before.len()));
            let mut tool = ball();
            tool.id = app.project().tools().first().unwrap().id;
            tool.name = "2 mm flat".into();
            tool.tool.shape = ToolShape::FlatEnd;
            tool.tool.diameter = Millimetres(2.0);
            tool.tool.shank_diameter = Millimetres(2.0);
            app.execute(Command::Replace(Item::Tool(tool))).unwrap();
            let (runs, moves, tips) = last_runs(&app);
            for tip in &tips {
                // In the corner, never into the shoulder's wall at X 12: a
                // rest is kept up to a tenth of the 0.01 mm tolerance clear of
                // it, within its resting interval (decision 0684, P1).
                let clear = 11.0 - tip.x;
                assert!(clear > -1e-6 && clear < 0.01, "a cut at X {}", tip.x);
                let r = tip.y.hypot(tip.z);
                assert!((r - 8.0).abs() <= 0.011, "a cut at radius {r}");
            }
            counts.push((runs, moves));
            std::fs::remove_dir_all(dir).unwrap();
        }
        assert_eq!(counts[0], counts[1], "off, on: {counts:?}");
        assert_eq!(counts[0].0, 1, "{counts:?}");
    }
}

/// Issue #791 (decision 0675, option A): a STEP face that closes round on
/// itself is cut in rings from one end to the other: the sides of
/// `cylinder.step` and `cone.step` in rings at constant X, the cylinder's on
/// its radius, the blisk's
/// outside cylinder (face 1, between its wavy end and the disc's edge) in
/// as many rings as its width needs; a full sphere and a full torus, which
/// have no end, are refused plainly.
#[test]
fn req_op_28_face_flow_cuts_a_step_face_that_closes_round_on_itself_in_rings() {
    use std::sync::Arc;

    use openchuck_path::face_flow::FaceFlow;
    use openchuck_path::params::names;
    use openchuck_path::{AcceptAll, AnalyticStock, RotaryMapping, Strategy, StrategyInput};
    use openchuck_types::brep::FaceId;
    use openchuck_types::ir::PathTags;
    use openchuck_types::machine::Clearance;

    let tool = ball().tool.profile().unwrap();
    let machine = builtin("makera-z1").unwrap().unwrap();
    let tags = PathTags {
        operation: "op".into(),
        setup: "setup".into(),
        tool: "tool".into(),
    };
    let values: BTreeMap<String, openchuck_path::ParameterValue> = [
        (names::STEPOVER, 1.0),
        (names::TOLERANCE, 0.01),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), openchuck_path::ParameterValue::Number(v)))
    .collect();
    let cut_with = |model: &BrepModel,
                    face: u32,
                    values: &BTreeMap<String, openchuck_path::ParameterValue>| {
        let surface = BrepSurface::new(model).unwrap();
        let stock = AnalyticStock::Cylinder {
            radius: 30.0,
            x_start: -60.0,
            x_end: 120.0,
        };
        let input = StrategyInput {
            surface: &surface,
            stock: &stock,
            collision: &AcceptAll,
            tool: &tool,
            rotary: RotaryMapping::of_profile(&machine),
            clearance: Clearance {
                radius: Millimetres(36.0),
                safe_z: Millimetres(46.0),
            },
            max_feeds: machine.max_feeds,
            tags: &tags,
            facing: None,
            keep_out: &[],
            shank: None,
        };
        let strategy = FaceFlow::on_brep(Arc::new(model.clone()), vec![FaceId(face)], Vec::new());
        let parameters = strategy.resolve_parameters(values).unwrap();
        let cancel = CancelToken::new();
        strategy.passes_with_notes(
            &input,
            None,
            &parameters,
            &JobContext::new(&cancel, &NoProgress),
        )
    };
    let cut = |model: &BrepModel, face: u32| cut_with(model, face, &values);
    let cylinder = placed("cylinder", &onto_axis());
    let out = cut(&cylinder, 0).unwrap();
    assert!(out.passes.len() > 40, "{} passes", out.passes.len());
    for pass in &out.passes {
        let x = pass.points[0].contact.x;
        for c in &pass.points {
            let q = c.contact;
            assert!((q.x - x).abs() < 1e-3, "a ring leaves X {x} at {q:?}");
            assert!(
                (q.y.hypot(q.z) - 10.0).abs() < 0.01,
                "{q:?} is off the cylinder"
            );
        }
    }
    let cone = placed("cone", &onto_axis());
    let out = cut(&cone, 0).unwrap();
    assert!(out.passes.len() > 20, "{} passes", out.passes.len());
    for pass in &out.passes {
        let x = pass.points[0].contact.x;
        assert!(
            pass.points.iter().all(|c| (c.contact.x - x).abs() < 1e-3),
            "a ring on the cone leaves X {x}"
        );
    }
    let rim = cut(&blisk_on_axis(), 1).unwrap();
    let notes = rim.notes().join("\n");
    assert!(notes.contains("cuts 52 passes on 1 face"), "{notes}");
    // Issue #854 (decision 0686 item 2), as issue #1029 amends it (the
    // owner's answer A): the blisk's outside face, whose rings break at
    // every blade, is cut with Automatic in rings round its band and then
    // each blade's tip on its own, and with Stay down between passes it is
    // a run for the band and one for each tip, not a run per piece of ring
    // as above, every contact on the face.
    use openchuck_path::face_flow::parameter as ff;
    let mut automatic = values.clone();
    automatic.insert(
        ff::PATTERN.to_owned(),
        openchuck_path::ParameterValue::Text(ff::AUTOMATIC.to_owned()),
    );
    automatic.insert(
        ff::STAY_DOWN.to_owned(),
        openchuck_path::ParameterValue::Flag(true),
    );
    let outline = cut_with(&blisk_on_axis(), 1, &automatic).unwrap();
    let notes = outline.notes().join("\n");
    assert!(
        notes.contains("face 1 closes round on itself, so it is cut in"),
        "{notes}"
    );
    assert!(outline.passes.len() <= 6, "{} runs", outline.passes.len());
    assert!(
        outline.passes.len() * 5 < rim.passes.len(),
        "{} runs against {}",
        outline.passes.len(),
        rim.passes.len()
    );
    for c in outline.passes.iter().flat_map(|p| &p.points) {
        assert!(
            (c.contact.y.hypot(c.contact.z) - 20.0).abs() < 0.01,
            "{:?} is off the face",
            c.contact
        );
    }
    for part in ["sphere", "torus"] {
        let model = placed(part, &onto_axis());
        let err = cut(&model, 0).unwrap_err().to_string();
        assert!(
            err.contains("closes round on itself with no end edge"),
            "{part}: {err}"
        );
    }
}

/// Face flow with Pattern Automatic and Stay down on the public blisk's
/// face 1 (stepover 1 mm, tolerance 0.01 mm), with `tool`: the face that
/// closes round on itself, a ring band from X 10 to 20 with the tips of the
/// five blades running on from it to X 60 (issue #1029).
fn blisk_face_1_automatic(
    tool: &openchuck_types::tool::RevolvedProfile,
) -> openchuck_path::StrategyOutput {
    blisk_face_1(tool, openchuck_path::face_flow::parameter::AUTOMATIC)
}

/// As [`blisk_face_1_automatic`], with the Pattern `pattern`.
fn blisk_face_1(
    tool: &openchuck_types::tool::RevolvedProfile,
    pattern: &str,
) -> openchuck_path::StrategyOutput {
    use std::sync::Arc;

    use openchuck_path::face_flow::FaceFlow;
    use openchuck_path::face_flow::parameter as ff;
    use openchuck_path::params::names;
    use openchuck_path::{
        AcceptAll, AnalyticStock, ParameterValue, RotaryMapping, Strategy, StrategyInput,
    };
    use openchuck_types::brep::FaceId;
    use openchuck_types::ir::PathTags;
    use openchuck_types::machine::Clearance;

    let model = blisk_on_axis();
    let machine = builtin("makera-z1").unwrap().unwrap();
    let tags = PathTags {
        operation: "op".into(),
        setup: "setup".into(),
        tool: "tool".into(),
    };
    let mut values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, 1.0),
        (names::TOLERANCE, 0.01),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), ParameterValue::Number(v)))
    .collect();
    values.insert(
        ff::PATTERN.to_owned(),
        ParameterValue::Text(pattern.to_owned()),
    );
    values.insert(ff::STAY_DOWN.to_owned(), ParameterValue::Flag(true));
    let surface = BrepSurface::new(&model).unwrap();
    let stock = AnalyticStock::Cylinder {
        radius: 30.0,
        x_start: -60.0,
        x_end: 120.0,
    };
    let input = StrategyInput {
        surface: &surface,
        stock: &stock,
        collision: &AcceptAll,
        tool,
        rotary: RotaryMapping::of_profile(&machine),
        clearance: Clearance {
            radius: Millimetres(36.0),
            safe_z: Millimetres(46.0),
        },
        max_feeds: machine.max_feeds,
        tags: &tags,
        facing: None,
        keep_out: &[],
        shank: None,
    };
    let strategy = FaceFlow::on_brep(Arc::new(model.clone()), vec![FaceId(1)], Vec::new());
    let parameters = strategy.resolve_parameters(&values).unwrap();
    let cancel = CancelToken::new();
    strategy
        .passes_with_notes(
            &input,
            None,
            &parameters,
            &JobContext::new(&cancel, &NoProgress),
        )
        .unwrap()
}

/// Issue #1029, the owner's answer A (29 Nov 2026): Automatic on a face that
/// closes round on itself, where some rings break, cuts the band where the
/// rings go whole round in rings, and then each remaining piece (each blade
/// tip) on its own, out along it and back, one tip after another in order
/// round A: no run mixes the band and a tip, or two tips, and the band comes
/// first.
#[test]
fn req_op_28_automatic_rings_the_band_then_cuts_each_tip_on_its_own() {
    let out = blisk_face_1_automatic(&ball().tool.profile().unwrap());
    // The same toolpath every time (GC-07; face flow cuts on one thread).
    let again = blisk_face_1_automatic(&ball().tool.profile().unwrap());
    assert_eq!(format!("{:?}", out.passes), format!("{:?}", again.passes));
    // Where each run is: on the band (X 10 to 20) or past it on a tip.
    const BAND_END: f64 = 20.0;
    let mut tips_started = false;
    let mut band_cut = false;
    let mut tip_starts: Vec<f64> = Vec::new();
    for (k, run) in out.passes.iter().enumerate() {
        // A ring runs up to the band's end (X 20) and a tip from it: a run
        // with points well inside both mixes them.
        let on_band = run
            .points
            .iter()
            .filter(|c| c.contact.x < BAND_END - 0.25)
            .count();
        let on_tip = run
            .points
            .iter()
            .filter(|c| c.contact.x > BAND_END + 0.25)
            .count();
        assert!(
            on_band == 0 || on_tip == 0,
            "run {k} mixes the band ({on_band} points) and the tips ({on_tip})"
        );
        if on_tip == 0 {
            assert!(!tips_started, "run {k} is on the band after a tip");
            band_cut |= on_band > 0;
            continue;
        }
        // The band is cut first, by a run with points on it (not only at
        // its end, X 20; CodeRabbit on #1044).
        assert!(band_cut, "run {k} cuts a tip before any run cuts the band");
        tips_started = true;
        // On one tip only: at each mm along X its points lie within a few
        // degrees of each other (the tips are 72 degrees apart, 2 mm wide).
        let mut by_x: BTreeMap<i64, (f64, f64)> = BTreeMap::new();
        for c in &run.points {
            let a = c.contact.z.atan2(c.contact.y).to_degrees();
            let e = by_x.entry(c.contact.x.floor() as i64).or_insert((a, a));
            let near = a + ((e.0 - a) / 360.0).round() * 360.0;
            e.0 = e.0.min(near);
            e.1 = e.1.max(near);
        }
        for (x, (lo, hi)) in &by_x {
            assert!(
                hi - lo < 20.0,
                "run {k} spans {:.1} degrees at X {x}",
                hi - lo
            );
        }
        // Where the tip leaves the band: its angle nearest X 20.
        let first = run
            .points
            .iter()
            .min_by(|a, b| a.contact.x.total_cmp(&b.contact.x))
            .unwrap();
        tip_starts.push(
            first
                .contact
                .z
                .atan2(first.contact.y)
                .to_degrees()
                .rem_euclid(360.0),
        );
    }
    assert!(tips_started, "no run on the tips");
    // One tip after another in order round A: the angle where each run meets
    // the band changes by a whole tip (72 degrees) or not at all, the same
    // way round, and never comes back to a tip already cut.
    let mut seen: Vec<f64> = Vec::new();
    for a in &tip_starts {
        let tip = seen.iter().position(|s| {
            let d = (a - s).rem_euclid(360.0);
            d.min(360.0 - d) < 20.0
        });
        match tip {
            Some(i) => assert_eq!(
                i,
                seen.len() - 1,
                "a run goes back to an earlier tip: {tip_starts:?}"
            ),
            None => seen.push(*a),
        }
    }
    assert_eq!(seen.len(), 5, "the five tips: {tip_starts:?}");
    let steps: Vec<f64> = seen
        .windows(2)
        .map(|w| (w[1] - w[0]).rem_euclid(360.0))
        .collect();
    // Each time on to the next tip, a fifth of a turn, the same way round.
    assert!(
        steps.iter().all(|d| (d - steps[0]).abs() < 20.0)
            && ((steps[0] - 72.0).abs() < 20.0 || (steps[0] - 288.0).abs() < 20.0),
        "the tips are not cut in order round A: {seen:?}"
    );
}

/// Issue #1029, the owner's answer B = C (29 Nov 2026): with a 3.175 mm flat
/// end on the blisk's face 1, the tool's centre stays on the face: inset by
/// the flat's radius from an open edge where the face is wide enough, and on
/// a strip narrower than the flat (each blade tip is 2 mm wide) one pass down
/// its middle, with a note per strip that the tool is wider than it.
#[test]
fn req_op_28_req_nfr_07_a_flat_end_keeps_its_centre_on_the_face_and_names_a_narrower_strip() {
    use openchuck_path::SurfaceSource;

    let flat = Tool {
        shape: ToolShape::FlatEnd,
        diameter: Millimetres(3.175),
        flute_length: Millimetres(25.0),
        overall_length: Millimetres(40.0),
        shank_diameter: Millimetres(3.175),
        flute_count: 2,
        material: None,
        centre_cutting: Some(true),
        stick_out: None,
    };
    let out = blisk_face_1_automatic(&flat.profile().unwrap());
    let surface = BrepSurface::new(&blisk_on_axis()).unwrap();
    let mut beyond = 0;
    let mut worst: f64 = 0.0;
    let mut all = 0;
    for c in out.passes.iter().flat_map(|p| &p.points) {
        all += 1;
        // The tool's centre, the middle of its flat end at the tip: how far
        // it is beyond face 1 along the face (its offset from the face's
        // nearest point across the normal), not how far it stands above it
        // (a lead tilts the flat end, which then touches with its rim).
        let near = surface.project(c.tip).unwrap();
        let on_face_1 = near.position.is_some_and(|q| q.face == 1);
        let off = c.tip - near.point;
        let n = near.normal.get();
        let d = (off - n * off.dot(n)).length();
        if !on_face_1 || d > 0.01 {
            beyond += 1;
            worst = worst.max(d);
        }
    }
    assert!(all > 0, "nothing cut");
    assert_eq!(
        beyond, 0,
        "{beyond} of {all} centres off face 1, up to {worst:.3} mm"
    );
    let notes = out.notes().join("\n");
    let strips = notes
        .matches("narrower than the tool's flat end (3.175 mm across), so it is cut in one pass down its middle")
        .count();
    assert_eq!(strips, 5, "{notes}");
    // The width each note gives is the strip's own, to its three decimals:
    // its least and most across it (or the one width where they round the
    // same), against the distance from one long edge's middle third to the
    // other edge.
    let model = blisk_on_axis();
    let to_line = |p: Point3, line: &[Point3]| {
        line.windows(2)
            .map(|w| {
                let ab = w[1] - w[0];
                let t = ((p - w[0]).dot(ab) / ab.dot(ab)).clamp(0.0, 1.0);
                p.distance(w[0] + ab * t)
            })
            .fold(f64::INFINITY, f64::min)
    };
    for note in out
        .notes()
        .iter()
        .filter(|n| n.contains("narrower than the tool's flat end"))
    {
        let words: Vec<&str> = note.split_whitespace().collect();
        let at = words.iter().position(|w| *w == "edges").unwrap();
        let e1: usize = words[at + 1].parse().unwrap();
        let e2: usize = words[at + 3].parse().unwrap();
        let wide = words.iter().position(|w| *w == "wide,").unwrap();
        let most: f64 = words[wide - 2].parse().unwrap();
        let least: f64 = if words[wide - 3] == "to" {
            words[wide - 4].parse().unwrap()
        } else {
            most
        };
        let (a, b) = (&model.edges[e1].polyline, &model.edges[e2].polyline);
        let across: Vec<f64> = a[a.len() / 3..2 * a.len() / 3]
            .iter()
            .map(|p| to_line(*p, b))
            .collect();
        for own in across {
            assert!(
                own > least - 0.0005 && own < most + 0.0005,
                "the strip is {own:.4} mm across, outside the note's {least:.3} to {most:.3}: {note}"
            );
        }
    }
}

/// Issue #1029, the owner's answer A to Q3: where a face's passes run the
/// tool's centre beyond the face's edge by more than the tolerance, one
/// information note for the face says on how many passes, how far at most
/// and where. Follow the outline with a flat end on the blisk's face 1 does
/// (its first offsets run along the tips' edges); Automatic, which keeps
/// the flat end's centre on the face, and a ball do not.
#[test]
fn req_op_28_req_nfr_07_a_note_names_the_tool_centre_beyond_the_face_edge() {
    use openchuck_path::face_flow::parameter as ff;

    let flat = Tool {
        shape: ToolShape::FlatEnd,
        diameter: Millimetres(3.175),
        flute_length: Millimetres(25.0),
        overall_length: Millimetres(40.0),
        shank_diameter: Millimetres(3.175),
        flute_count: 2,
        material: None,
        centre_cutting: Some(true),
        stick_out: None,
    }
    .profile()
    .unwrap();
    let out = blisk_face_1(&flat, ff::OUTLINE);
    let notes = out.notes();
    let beyond: Vec<&&str> = notes
        .iter()
        .filter(|n| n.contains("beyond the face's edge"))
        .collect();
    assert_eq!(beyond.len(), 1, "{notes:#?}");
    let note = beyond[0];
    assert!(
        note.starts_with("face 1: on ")
            && note.ends_with(
                "; the tool still cuts the face with the part of its end that is over it, and \
                 past the edge it is over the neighbouring faces or the air"
            ),
        "{note}"
    );
    // How far it says, against every centre measured here on face 1 itself
    // (its nearest point on face 1, the offset along the face), both ways
    // to the note's rounding (CodeRabbit on #1044).
    let model = blisk_on_axis();
    let face = ExactFace::new(&model.faces[1]).unwrap();
    let mut worst: f64 = 0.0;
    for c in out.passes.iter().flat_map(|p| &p.points) {
        if let Some(near) = face.closest_within(c.tip, f64::INFINITY) {
            let off = c.tip - near.point.point;
            let n = near.point.normal.get();
            worst = worst.max((off - n * off.dot(n)).length());
        }
    }
    let words: Vec<&str> = note.split_whitespace().collect();
    let at = words.iter().position(|w| *w == "to").unwrap();
    let said: f64 = words[at + 1].parse().unwrap();
    assert!(
        said > 1.0 && (said - worst).abs() <= 0.001,
        "{said} against {worst}: {note}"
    );
    for (name, out) in [
        ("automatic, flat end", blisk_face_1_automatic(&flat)),
        (
            "automatic, ball",
            blisk_face_1_automatic(&ball().tool.profile().unwrap()),
        ),
    ] {
        let notes = out.notes();
        assert!(
            !notes.iter().any(|n| n.contains("beyond the face's edge")),
            "{name}: {notes:#?}"
        );
    }
}

#[test]
fn req_op_05_req_op_06_simultaneous_finishing_follows_the_notches_of_the_crankshaft() {
    // Issue #1311: where a pin meets a face across the axis, the ball rests
    // in a notch, and the exact face nearest its centre changes with the
    // least move; the plan then followed a normal that jumped by up to 90
    // degrees and the note on the tilt used read 88.3 degrees, with
    // 0.2143 mm of material left. The normal is now the direction from the
    // contact to the ball's centre, a face along the axis is no guide to
    // the axis, and the plan is steep where the target jumps.
    let job = Job {
        part: "crankshaft",
        transform: vec![TransformStep::CentreOnRotaryAxis],
        operations: vec![("simultaneous_finishing", vec![])],
    };
    let (dir, app, _) = build(&job, "notch");
    let result = app
        .regenerate()
        .unwrap_or_else(|e| panic!("crankshaft: {e}"));
    let note = result
        .notes
        .iter()
        .find(|m| m.contains("largest tilt used"))
        .expect("the note on the tilt used");
    let tilt: f64 = note
        .split("largest tilt used is ")
        .nth(1)
        .and_then(|t| t.split(' ').next())
        .and_then(|t| t.parse().ok())
        .expect("the tilt in the note");
    assert!(tilt < 40.0, "{note}");
    let warning = result
        .groups
        .iter()
        .flat_map(|g| &g.warnings)
        .find(|w| w.text.contains("leave up to"));
    let left: f64 = match warning {
        None => 0.0,
        Some(w) => w
            .text
            .split("leave up to ")
            .nth(1)
            .and_then(|t| t.split(' ').next())
            .and_then(|t| t.parse().ok())
            .unwrap_or_else(|| panic!("the amount in the warning: {}", w.text)),
    };
    assert!(left < 0.15, "{left}");
    std::fs::remove_dir_all(dir).unwrap();
}

/// Copies the folder `from` to `to`, with everything in it.
fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let copy = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_folder(&path, &copy);
        } else {
            std::fs::copy(&path, &copy).unwrap();
        }
    }
}

#[test]
fn req_op_12_req_sim_05_the_crankshaft_example_generates_and_simulates_without_errors() {
    // Issue #1338: the user guide's simultaneous finishing example, set up as
    // its page says: a new roughing with Stepdown 1, then a new simultaneous
    // finish, both with the defaults the Add dialog gives. Its roughing cut
    // the part 3 mm deep at the end of a pin (issue #1306), which the results
    // counted as an error; the tests of that fix use synthetic round pins.
    // An error of a simulation is material cut from the part, or removed by a
    // rapid, deeper than one cell. The cell is 0.25 mm, not the default 0.1,
    // to keep the test shorter: the overcut it guards against was 3 mm.
    let dir = std::env::temp_dir().join(format!("openchuck-crank-example-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    copy_folder(
        &Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../testdata/examples/crankshaft-simultaneous/crankshaft-project"),
        &dir,
    );
    let mut app = Application::open(&dir, Threads::All).unwrap();
    app.execute(Command::SetSimulation(SimulationSettings {
        cell: Millimetres(0.25),
    }))
    .unwrap();
    let setup = app.project().setups().first().unwrap().id;
    let tool = |app: &Application, name: &str| {
        let found = app.project().tools().iter().find(|t| t.name == name);
        found.unwrap_or_else(|| panic!("no tool {name}")).id
    };
    let (flat, ball) = (
        tool(&app, "Z1 O-flute 3.175x25"),
        tool(&app, "Z1 ball 3.175x22"),
    );
    let rough = app
        .add_operation("Rough", "rotary_roughing", setup, Some(flat))
        .unwrap();
    app.set_parameter(rough, "stepdown", Some(n(1.0))).unwrap();
    app.add_operation("Finish", "simultaneous_finishing", setup, Some(ball))
        .unwrap();

    let run = app.simulate().unwrap_or_else(|e| panic!("{e}"));
    let simulation = run.simulation.as_ref().expect("the run was simulated");
    assert_eq!(simulation.setups.len(), 1);
    let setup = &simulation.setups[0];
    let names: Vec<&str> = setup
        .operations
        .iter()
        .map(|o| o.operation.as_str())
        .collect();
    assert_eq!(names, ["Rough", "Finish"]);
    for operation in &setup.operations {
        assert!(
            operation.removed_volume > 0.0,
            "{} cut nothing",
            operation.operation
        );
        let deep: Vec<_> = operation
            .rapid_cuts
            .iter()
            .filter(|c| c.deeper_than_cell())
            .collect();
        assert!(deep.is_empty(), "{}: {deep:?}", operation.operation);
    }
    let deviation = setup.deviation.as_ref().expect("compared with the part");
    assert_eq!(
        deviation.overcut_count, 0,
        "overcut beyond {} mm, the worst {:?}",
        deviation.overcut_limit, deviation.worst_overcut
    );
    std::fs::remove_dir_all(dir).unwrap();
}
