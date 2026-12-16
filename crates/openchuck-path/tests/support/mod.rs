// SPDX-License-Identifier: AGPL-3.0-or-later
//! Test support: a stub strategy that uses only the public API (OP-16), and
//! the standard inputs.
#![allow(dead_code, clippy::unwrap_used, clippy::panic)]

use std::collections::BTreeMap;

use openchuck_path::GeneratedPath;
use openchuck_path::params::names;
use openchuck_path::{
    AcceptAll, AnalyticStock, CutPoint, MeshSurface, ParameterKind, ParameterSchema, ParameterSpec,
    ParameterValue, Parameters, Pass, Result, RotaryMapping, Strategy, StrategyInput,
    SurfaceSource, Unit, parallel,
};
use openchuck_testkit::contact::{ContactError, ConvexTool, Geometry, Settings};
use openchuck_types::ir::{PathTags, ToolPose};
use openchuck_types::job::{CancelToken, JobContext, NoProgress};
use openchuck_types::machine::{Clearance, MachineProfile};
use openchuck_types::tool::{RevolvedProfile, Tool, ToolShape};
use openchuck_types::units::{Degrees, Millimetres};
use rayon::prelude::*;

/// Rings: at X stations `stepover` apart from `x_start` to `x_end`, a full
/// turn of A with the tool `across` from the axis, dropped onto the surface
/// at each angle step. Not a product strategy: it exists to prove that a
/// strategy plugs in through the public API alone.
#[derive(Debug)]
pub struct Rings;

impl Strategy for Rings {
    fn name(&self) -> &str {
        "test_rings"
    }

    fn label(&self) -> &str {
        "Rings (test)"
    }

    fn description(&self) -> &str {
        "A strategy for tests."
    }

    fn schema(&self) -> ParameterSchema {
        let num = |name: &str, default: Option<f64>| ParameterSpec {
            name: name.to_owned(),
            label: name.to_owned(),
            description: String::new(),
            kind: ParameterKind::Number {
                unit: Unit::Millimetres,
                min: None,
                min_exclusive: false,
                max: None,
                default,
            },
        };
        ParameterSchema::with_common(vec![
            num("x_start", None),
            num("x_end", None),
            num("across", Some(0.0)),
            ParameterSpec {
                name: "angle_step".to_owned(),
                label: "Angle step".to_owned(),
                description: String::new(),
                kind: ParameterKind::Number {
                    unit: Unit::Degrees,
                    min: Some(0.0),
                    min_exclusive: true,
                    max: Some(90.0),
                    default: Some(2.0),
                },
            },
        ])
    }

    fn passes(
        &self,
        input: &StrategyInput<'_>,
        p: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<Vec<Pass>> {
        let x0 = p.number("x_start")?;
        let x1 = p.number("x_end")?;
        let across = p.number("across")?;
        let step = p.number("angle_step")?;
        let stepover = p.number(names::STEPOVER)?;
        let rings = ((x1 - x0) / stepover).round().max(0.0) as u32;
        let around = (360.0 / step).round().max(1.0) as u32;
        let mut stations = Vec::new();
        for i in 0..=rings {
            for j in 0..=around {
                stations.push((
                    x0 + f64::from(i) * stepover,
                    f64::from(j) * 360.0 / f64::from(around),
                    i,
                ));
            }
        }
        let points = parallel::map_in_order(&stations, |(x, a, ring)| {
            let line = input
                .rotary
                .tool_line(Millimetres(*x), Degrees(*a), Millimetres(across));
            input.surface.drop_tool(input.tool, &line).map(|c| {
                (
                    *ring,
                    CutPoint {
                        tip: c.tip,
                        a: Degrees(*a),
                        contact: c.contact,
                    },
                )
            })
        });
        context.check_cancelled()?;
        let mut passes: Vec<Pass> = (0..=rings).map(|_| Pass::default()).collect();
        for (ring, point) in points.into_iter().flatten() {
            if let Some(pass) = passes.get_mut(ring as usize) {
                pass.points.push(point);
            }
        }
        Ok(passes)
    }
}

pub fn ball(diameter: f64) -> Tool {
    Tool {
        shape: ToolShape::BallEnd,
        diameter: Millimetres(diameter),
        // Long enough for the fixtures' stock above the part, which the
        // flute check reads (decision record 0509): for a ball whose shank
        // is no wider, the body above the flutes is the same cylinder.
        flute_length: Millimetres(40.0),
        overall_length: Millimetres(50.0),
        shank_diameter: Millimetres(diameter),
        flute_count: 2,
        material: None,
        centre_cutting: None,
        stick_out: None,
    }
}

pub fn tool(shape: ToolShape, diameter: f64) -> Tool {
    Tool {
        shape,
        ..ball(diameter)
    }
}

pub fn machine() -> MachineProfile {
    MachineProfile::example_x_rotary()
}

pub fn tags() -> PathTags {
    PathTags {
        operation: "op".to_owned(),
        setup: "setup".to_owned(),
        tool: "tool".to_owned(),
    }
}

/// Values for the rings stub.
pub fn ring_values(
    x_start: f64,
    x_end: f64,
    stepover: f64,
    across: f64,
) -> BTreeMap<String, ParameterValue> {
    let mut v = BTreeMap::new();
    for (k, x) in [
        ("x_start", x_start),
        ("x_end", x_end),
        ("across", across),
        (names::STEPOVER, stepover),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ] {
        v.insert(k.to_owned(), ParameterValue::Number(x));
    }
    v
}

pub struct Fixture {
    pub surface: MeshSurface,
    pub stock: AnalyticStock,
    pub tool: RevolvedProfile,
    pub rotary: RotaryMapping,
    pub clearance: Clearance,
    pub tags: PathTags,
    pub machine: MachineProfile,
}

impl Fixture {
    pub fn new(surface: MeshSurface, stock_radius: f64, tool: &Tool) -> Self {
        let machine = machine();
        let b = surface.bounds();
        Self {
            surface,
            stock: AnalyticStock::Cylinder {
                radius: stock_radius,
                x_start: b.min.x - 1.0,
                x_end: b.max.x + 1.0,
            },
            tool: tool.profile().unwrap(),
            rotary: RotaryMapping::of_profile(&machine),
            clearance: Clearance {
                radius: Millimetres(stock_radius + 5.0),
                safe_z: Millimetres(stock_radius + 15.0),
            },
            tags: tags(),
            machine,
        }
    }

    pub fn input(&self) -> StrategyInput<'_> {
        StrategyInput {
            surface: &self.surface,
            stock: &self.stock,
            collision: &AcceptAll,
            tool: &self.tool,
            rotary: self.rotary,
            clearance: self.clearance,
            max_feeds: self.machine.max_feeds,
            tags: &self.tags,
            facing: None,
            keep_out: &[],
            shank: None,
        }
    }
}

pub fn run<T>(f: impl FnOnce(&JobContext<'_>) -> T) -> T {
    let cancel = CancelToken::new();
    let context = JobContext::new(&cancel, &NoProgress);
    f(&context)
}

/// Reads a binary STL as a mesh, one vertex per corner.
pub fn read_binary_stl(path: &std::path::Path) -> openchuck_types::mesh::TriangleMesh {
    use openchuck_types::geometry::Point3;
    let bytes = std::fs::read(path).unwrap();
    let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
    let mut vertices = Vec::with_capacity(3 * count);
    let mut triangles = Vec::with_capacity(count);
    for t in 0..count {
        let base = 84 + 50 * t + 12;
        for v in 0..3 {
            let at = base + 12 * v;
            let f = |k: usize| {
                f64::from(f32::from_le_bytes(
                    bytes[at + 4 * k..at + 4 * k + 4].try_into().unwrap(),
                ))
            };
            vertices.push(Point3::new(f(0), f(1), f(2)));
        }
        let i = (3 * t) as u32;
        triangles.push([i, i + 1, i + 2]);
    }
    openchuck_types::mesh::TriangleMesh {
        vertices,
        triangles,
    }
}

/// The owner's blisk (`testdata/stl/blisk.stl`; OI-311): a disc with a
/// shoulder at X 10 and ten thin, leaning blades on a conical hub, 40 mm
/// across and 50 mm long.
pub fn blisk() -> openchuck_types::mesh::TriangleMesh {
    read_binary_stl(
        &std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/blisk.stl"),
    )
}

/// `values` with adaptive spacing off where `strategy` has it and the test
/// sets none, for tests that are not about it: a new operation has it on
/// (decision record 0239), which changes the passes these tests pin.
fn spacing_off(
    strategy: &dyn Strategy,
    values: &BTreeMap<String, ParameterValue>,
) -> BTreeMap<String, ParameterValue> {
    let mut values = values.clone();
    if strategy.schema().get("adaptive_spacing").is_some() {
        values
            .entry("adaptive_spacing".to_owned())
            .or_insert(ParameterValue::Flag(false));
    }
    values
}

/// [`openchuck_path::generate`] with adaptive spacing off unless asked for.
pub fn generate(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    values: &BTreeMap<String, ParameterValue>,
    context: &JobContext<'_>,
) -> Result<openchuck_path::GeneratedPath> {
    openchuck_path::generate(strategy, input, &spacing_off(strategy, values), context)
}

/// [`openchuck_path::generate_in_region`] with adaptive spacing off unless
/// asked for.
pub fn generate_in_region(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    region: &openchuck_path::RegionConstraint<'_>,
    values: &BTreeMap<String, ParameterValue>,
    context: &JobContext<'_>,
) -> Result<openchuck_path::GeneratedPath> {
    openchuck_path::generate_in_region(
        strategy,
        input,
        region,
        &spacing_off(strategy, values),
        context,
    )
}

/// [`openchuck_path::generate_in_zones`] with adaptive spacing off unless
/// asked for.
pub fn generate_in_zones(
    strategy: &dyn Strategy,
    input: &StrategyInput<'_>,
    region: Option<&openchuck_path::RegionConstraint<'_>>,
    zones: &[openchuck_path::LeaveZone<'_>],
    values: &BTreeMap<String, ParameterValue>,
    context: &JobContext<'_>,
) -> Result<openchuck_path::GeneratedPath> {
    openchuck_path::generate_in_zones(
        strategy,
        input,
        region,
        zones,
        &spacing_off(strategy, values),
        context,
    )
}

/// Stock that earlier operations have cut back to the part: no material
/// outside it, within `radius` of the rotary axis. For a test of a tool
/// whose flutes are shorter than the setup's stock stands above the part
/// (decision record 0509).
#[derive(Debug, Clone, Copy)]
pub struct Bare {
    pub radius: f64,
}

impl openchuck_path::StockModel for Bare {
    fn contains(&self, _point: openchuck_types::geometry::Point3) -> bool {
        false
    }

    fn ray_entry(
        &self,
        _origin: openchuck_types::geometry::Point3,
        _direction: openchuck_types::geometry::UnitVec3,
        _max_distance: f64,
    ) -> Option<f64> {
        None
    }

    fn max_radius(&self) -> Option<f64> {
        Some(self.radius)
    }

    fn top_over_disc(
        &self,
        _centre: openchuck_types::geometry::Point3,
        _axis: openchuck_types::geometry::UnitVec3,
        _radius: f64,
    ) -> Option<f64> {
        // No material anywhere: known exactly.
        Some(f64::NEG_INFINITY)
    }

    fn left_by_earlier_operations(&self) -> bool {
        true
    }
}

/// The passes a note names, by number, as `passes_named` writes them:
/// "pass 3" or "passes 1, 2 and 3" in full; "12 passes, from pass 1 to pass
/// 40 (1, 2, 3 ... 38, 39, 40)" gives the six it lists and the count.
pub fn named_passes(text: &str) -> (Vec<usize>, usize) {
    let number = |w: &str| {
        w.trim_matches(|c: char| !c.is_ascii_digit())
            .parse::<usize>()
    };
    let mut words = text.split(' ');
    match words.next() {
        Some("pass") => {
            let one: Vec<usize> = words
                .next()
                .and_then(|w| number(w).ok())
                .into_iter()
                .collect();
            let n = one.len();
            (one, n)
        }
        Some("passes") => {
            let listed: Vec<usize> = words
                .take_while(|w| *w == "and" || number(w).is_ok())
                .filter_map(|w| number(w).ok())
                .collect();
            let n = listed.len();
            (listed, n)
        }
        Some(first) => {
            let count = first.parse().unwrap_or(0);
            let inside = text
                .split_once('(')
                .and_then(|(_, rest)| rest.split_once(')'))
                .map_or("", |(inside, _)| inside);
            let listed = inside.split(' ').filter_map(|w| number(w).ok()).collect();
            (listed, count)
        }
        None => (Vec::new(), 0),
    }
}

/// The entries of `path` (made from `input`) by pass: each run of `LeadIn` and `Plunge` moves
/// that ends at the first point of one of the passes `strategy` makes, with
/// that pass's number (from 1, as notes name them), the pose before the
/// run and the run's moves. The passes are matched in order, so the k-th
/// entry belongs to the pass whose first point it reaches, not merely the
/// k-th pass (issue #951, items 4 and 5).
pub fn entries_by_pass(
    input: &StrategyInput<'_>,
    strategy: &dyn Strategy,
    v: &BTreeMap<String, ParameterValue>,
    path: &openchuck_path::GeneratedPath,
) -> Vec<(usize, ToolPose, Vec<ToolPose>)> {
    use openchuck_types::ir::MoveKind;
    let parameters = strategy
        .resolve_parameters(&spacing_off(strategy, v))
        .unwrap();
    let passes = run(|ctx| strategy.passes(input, &parameters, ctx)).unwrap();
    let heads: Vec<Option<CutPoint>> = passes.iter().map(|p| p.points.first().copied()).collect();
    let segs = &path.group.segments;
    let mut out = Vec::new();
    let mut next = 0;
    let mut i = 0;
    while i < segs.len() {
        if !matches!(segs[i].kind, MoveKind::LeadIn | MoveKind::Plunge) {
            i += 1;
            continue;
        }
        let before = if i == 0 {
            path.group.start
        } else {
            segs[i - 1].end
        };
        let mut k = i;
        while k < segs.len() && matches!(segs[k].kind, MoveKind::LeadIn | MoveKind::Plunge) {
            k += 1;
        }
        let last = segs[k - 1].end;
        // The same place, at the same A to within whole turns: the program
        // keeps A as it turns on, the strategy within its own turns.
        let found = (next..heads.len()).find(|&p| {
            heads[p].is_some_and(|h| {
                let turns = (h.a.0 - last.a.0) / 360.0;
                h.tip.distance(last.tip) < 1e-6 && (turns - turns.round()).abs() < 1e-9
            })
        });
        if let Some(p) = found {
            out.push((p + 1, before, segs[i..k].iter().map(|s| s.end).collect()));
            next = p + 1;
        }
        i = k;
    }
    out
}

/// The pose a fraction `s` along the machine's straight move from `from` to
/// `to`: X, Y, Z and A each move in proportion.
pub fn station(f: &Fixture, from: &ToolPose, to: &ToolPose, s: f64) -> ToolPose {
    let (p, q) = (
        f.rotary.to_axis(from.tip, from.a),
        f.rotary.to_axis(to.tip, to.a),
    );
    let mut m = p;
    m.along += (q.along - p.along) * s;
    m.across += (q.across - p.across) * s;
    m.height += (q.height - p.height) * s;
    let a = Degrees(from.a.0 + (to.a.0 - from.a.0) * s);
    ToolPose {
        tip: f.rotary.to_model(m, a),
        axis: f.rotary.tool_axis(a),
        a,
    }
}

/// How deep the independent checker (`openchuck_testkit::contact`, measure
/// C down to 1.25 times `tolerance`) proves the tool at `pose` may cut
/// into `geometry`, mm: the lower end of its interval, so an unsettled pose
/// only makes a test stricter.
pub fn checked_depth(
    geometry: &Geometry,
    cutter: &ConvexTool,
    pose: &ToolPose,
    tolerance: f64,
) -> f64 {
    let settings = Settings {
        margin: 0.05,
        tolerance: 1e-3,
        budget: 400_000,
    };
    match geometry.face_gap(
        cutter,
        pose.tip,
        pose.axis.get(),
        1.25 * tolerance,
        tolerance,
        &settings,
    ) {
        Ok(b) => -b.lower,
        Err(ContactError::Budget { lower, .. }) => -lower,
        Err(e) => panic!("{e}"),
    }
}

/// The fed moves of `path`, `(from, to)`.
pub fn fed_moves(path: &GeneratedPath) -> Vec<(ToolPose, ToolPose)> {
    let mut out = Vec::new();
    let mut from = path.group.start;
    for s in &path.group.segments {
        if s.kind.is_fed() {
            out.push((from, s.end));
        }
        from = s.end;
    }
    out
}

/// The deepest the checker proves any of `moves` cuts into `geometry`, at
/// its end and its quarter, middle and three-quarter points, mm, and the
/// move.
pub fn deepest_of(
    f: &Fixture,
    geometry: &Geometry,
    moves: &[(ToolPose, ToolPose)],
    tolerance: f64,
) -> (f64, Option<(ToolPose, ToolPose)>) {
    let cutter = ConvexTool::new(&f.tool).unwrap();
    moves
        .par_iter()
        .map(|(from, to)| {
            let deepest = [1.0, 0.25, 0.5, 0.75]
                .iter()
                .map(|&s| checked_depth(geometry, &cutter, &station(f, from, to, s), tolerance))
                .fold(f64::NEG_INFINITY, f64::max);
            (deepest, Some((*from, *to)))
        })
        .reduce(
            || (f64::NEG_INFINITY, None),
            |a, b| if b.0 > a.0 { b } else { a },
        )
}
