// SPDX-License-Identifier: AGPL-3.0-or-later
//! Simultaneous finishing never cuts into the part beyond the tolerance,
//! over generated parts with sharp convex and concave edges (OP-05, OP-12,
//! OP-20; decision record 0729, *Verification plan (for the build)* item 4).
//!
//! Each case is a part generated at random: a prism along the rotary axis
//! with a random star-shaped section (sharp convex corners where a corner
//! stands out from its neighbours, concave ones where it is set back), or a
//! disc with random straight blades round a hub (sharp blade tips, concave
//! roots, and flat ends facing along the axis). It is finished with a random
//! ball, flat or bull end, pattern, step and largest tilt, with the Thorough
//! gouge check on, as a new operation has it (decision record 0752).
//!
//! Every fed pose, and the quarter, middle and three-quarter points of every
//! fed move placed on the machine's straight move in X, Y, Z and A (the
//! stations of decision records 0255 and 0133), is measured by the
//! independent checker `openchuck_testkit::contact`, which shares no code
//! with the strategy, in the measure the owner chose for the check (measure
//! C, decision record 0752: the depth below each face along its own normal,
//! clipped by its convex neighbours, down to the layer). The deepest cut it
//! proves must be within the tolerance. So that a path cannot pass by
//! staying clear of the sharp edges, every convex corner of the section (on
//! its hull, which any tool reaches) must also come within a small reach of
//! the tool along its length ([`CORNER_REACH`] says what band that can still
//! miss). Concave places a tool of its size cannot reach are left out
//! and listed by the strategy, and are not required.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::panic,
    clippy::print_stderr
)]

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use openchuck_path::params::names;
use openchuck_path::simultaneous::parameter;
use openchuck_path::{GeneratedPath, MeshSurface, ParameterValue, SimultaneousFinishing};
use openchuck_testkit::contact::{ContactError, ConvexTool, Geometry, Settings};
use openchuck_types::geometry::{Point3, Vec3};
use openchuck_types::ir::ToolPose;
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::ToolShape;
use openchuck_types::units::{Degrees, Millimetres};
use proptest::prelude::*;
use proptest::test_runner::{Config, RngAlgorithm, TestCaseError, TestRng, TestRunner};
use rayon::prelude::*;

mod support;
use support::{Fixture, generate, run, tool};

/// The operation's tolerance, mm: the default.
const TOLERANCE: f64 = 0.01;

/// The depth below a face down to which the measure counts the tool, as the
/// strategy's check does: 1.25 times the tolerance (decision record 0729,
/// *Terms*: Layer).
const LAYER: f64 = 1.25 * TOLERANCE;

/// The checker's first settings. Clearances over 0.001 mm are not resolved
/// (the pose is clear: the test needs only to prove a pose no deeper than
/// the tolerance, and narrowing a clear pose's clearance costs much more
/// than proving it clear), and an answer is proven to 0.005 mm, which
/// settles most poses at little cost.
const COARSE: Settings = Settings {
    margin: 0.001,
    tolerance: 0.005,
    budget: 200_000,
};

/// The settings a pose the first answer does not settle is asked again
/// with: proven to 0.0001 mm.
const FINE: Settings = Settings {
    tolerance: 1e-4,
    budget: 2_000_000,
    ..COARSE
};

/// The fractions of a fed move the checker measures between its ends.
const STATIONS: [f64; 3] = [0.25, 0.5, 0.75];

/// A generated part.
#[derive(Debug, Clone)]
enum Part {
    /// A prism along X from 0 to `length` with a star-shaped section: one
    /// corner per `(angle, radius)`, in increasing angle.
    Prism {
        corners: Vec<(f64, f64)>,
        length: f64,
    },
    /// A disc along X from 0 to `length`: a hub of radius `hub` with blades
    /// `width` thick reaching radius `tip`, one at each angle.
    Disc {
        hub: f64,
        tip: f64,
        width: f64,
        blades: Vec<f64>,
        length: f64,
    },
}

impl Part {
    /// The section across X, counter-clockwise seen from +X, `(y, z)`.
    fn section(&self) -> Vec<(f64, f64)> {
        let at = |angle: f64, r: f64| (r * angle.cos(), r * angle.sin());
        match self {
            Self::Prism { corners, .. } => corners.iter().map(|&(a, r)| at(a, r)).collect(),
            Self::Disc {
                hub,
                tip,
                width,
                blades,
                ..
            } => {
                let half = 0.5 * width;
                // The angle a blade's side meets the hub at, from its middle.
                let root = (half / hub).asin();
                let along = (tip * tip - half * half).sqrt();
                let mut section = Vec::new();
                for (i, &a) in blades.iter().enumerate() {
                    let (c, s) = (a.cos(), a.sin());
                    let side =
                        |along: f64, across: f64| (along * c - across * s, along * s + across * c);
                    section.push(at(a - root, *hub));
                    section.push(side(along, -half));
                    section.push(side(along, half));
                    section.push(at(a + root, *hub));
                    // The hub between this blade and the next, a corner at
                    // most every 30 degrees.
                    let next = blades.get(i + 1).map_or(blades[0] + TAU, |&b| b);
                    let (from, to) = (a + root, next - root);
                    let steps = ((to - from) / 30_f64.to_radians()).ceil().max(1.0);
                    for k in 1..steps as u32 {
                        let t = from + (to - from) * f64::from(k) / steps;
                        section.push(at(t, *hub));
                    }
                }
                section
            }
        }
    }

    fn length(&self) -> f64 {
        match self {
            Self::Prism { length, .. } | Self::Disc { length, .. } => *length,
        }
    }

    /// The largest radius of the part.
    fn radius(&self) -> f64 {
        self.section()
            .iter()
            .map(|&(y, z)| y.hypot(z))
            .fold(0.0, f64::max)
    }

    /// The part's mesh: its sides in two bands along X. Few triangles keep
    /// the checker quick: its face measure finds each triangle's convex
    /// neighbours among all the others at every pose.
    fn mesh(&self) -> TriangleMesh {
        openchuck_testkit::parts::prism(&self.section(), 0.0, self.length(), 2)
    }
}

/// A random star-shaped prism: 3 to 7 corners, each at its own share of the
/// turn (jittered) and radius 3.5 to 7 mm.
fn prism() -> impl Strategy<Value = Part> {
    (3_usize..=7)
        .prop_flat_map(|n| {
            (
                proptest::collection::vec((-0.3_f64..0.3, 3.5_f64..7.0), n),
                2.0_f64..4.0,
            )
        })
        .prop_map(|(jittered, length)| {
            let n = jittered.len() as f64;
            let corners = jittered
                .iter()
                .enumerate()
                .map(|(i, &(j, r))| ((i as f64 + j) * TAU / n, r))
                .collect();
            Part::Prism { corners, length }
        })
}

/// How far a blade may stray from its even place round the turn, as a share
/// of the even spacing. Neighbouring blades are then at least
/// `(1 - 2 * DISC_JITTER)` of the spacing apart: 48 degrees with six blades,
/// more than the 38.9 degrees the widest blade (2 mm) spans at the smallest
/// hub (3 mm), `2 asin(1 / 3)`, so no two blades meet and the section is a
/// simple polygon. Blades only part further outwards: their sides are
/// parallel, and each lies on its own side of the line between them.
const DISC_JITTER: f64 = 0.1;

/// A random disc: a hub of radius 3 to 4.5 mm, 3 to 6 blades 1 to 2 mm thick
/// reaching 5.5 to 7.5 mm, spaced round the turn with jitter.
fn disc() -> impl Strategy<Value = Part> {
    (3_usize..=6)
        .prop_flat_map(|n| {
            (
                3.0_f64..4.5,
                5.5_f64..7.5,
                1.0_f64..2.0,
                proptest::collection::vec(-DISC_JITTER..DISC_JITTER, n),
                2.0_f64..4.0,
            )
        })
        .prop_map(|(hub, tip, width, jitter, length)| {
            let n = jitter.len() as f64;
            let blades = jitter
                .iter()
                .enumerate()
                .map(|(i, &j)| (i as f64 + j) * TAU / n)
                .collect();
            Part::Disc {
                hub,
                tip,
                width,
                blades,
                length,
            }
        })
}

/// A random cutter: a ball, flat or bull end of 2 to 4 mm.
fn cutter() -> impl Strategy<Value = ToolShape> {
    prop_oneof![
        Just(ToolShape::BallEnd),
        Just(ToolShape::FlatEnd),
        (0.2_f64..0.45).prop_map(|share| ToolShape::BullNose {
            // A share of the tool's radius, scaled to it in `measure`.
            corner_radius: Millimetres(share),
        }),
    ]
}

/// One case: the part, the tool, its diameter, the pattern, the step and the
/// largest tilt.
#[derive(Debug, Clone)]
struct Case {
    part: Part,
    shape: ToolShape,
    diameter: f64,
    axial: bool,
    stepover: f64,
    max_tilt: f64,
}

fn case() -> impl Strategy<Value = Case> {
    (
        prop_oneof![prism(), disc()],
        cutter(),
        2.0_f64..4.0,
        any::<bool>(),
        0.6_f64..1.2,
        prop_oneof![Just(0.0), 0.0_f64..15.0],
    )
        .prop_map(|(part, shape, diameter, axial, stepover, max_tilt)| Case {
            part,
            shape,
            diameter,
            axial,
            stepover,
            max_tilt,
        })
}

/// The deepest cut the checker proves for one pose, mm (negative when the
/// pose is clear): a bound the exact depth is at most.
fn depth(geometry: &Geometry, cutter: &ConvexTool, pose: &ToolPose) -> f64 {
    // A pose the checker cannot settle within its budget counts at the
    // lower bound it reached, which only makes the test stricter.
    let ask = |settings: &Settings| match geometry.face_gap(
        cutter,
        pose.tip,
        pose.axis.get(),
        LAYER,
        TOLERANCE,
        settings,
    ) {
        Ok(b) => {
            assert!(b.error() <= settings.tolerance + 1e-12, "{b:?}");
            -b.lower
        }
        Err(ContactError::Budget { lower, .. }) => -lower,
        Err(e) => panic!("{e}"),
    };
    let coarse = ask(&COARSE);
    if coarse <= TOLERANCE {
        coarse
    } else {
        ask(&FINE)
    }
}

/// The pose a fraction `s` along the machine's straight move from `from` to
/// `to`: X, Y, Z and A each move in proportion.
fn station(f: &Fixture, from: &ToolPose, to: &ToolPose, s: f64) -> ToolPose {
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

/// The tool's radius and its corner radius, mm, for `case` (a bull end's
/// corner is drawn as a share of the radius).
fn radii(case: &Case) -> (f64, f64) {
    let radius = 0.5 * case.diameter;
    let corner = match &case.shape {
        ToolShape::BallEnd => radius,
        ToolShape::BullNose { corner_radius } => corner_radius.0 * radius,
        _ => 0.0,
    };
    (radius, corner)
}

/// A generated case: its fixture, its path and its fed moves, `(from, to)`.
struct Generated {
    fixture: Fixture,
    path: GeneratedPath,
    moves: Vec<(ToolPose, ToolPose)>,
}

/// Generates `case`'s path.
fn generate_case(case: &Case) -> Generated {
    let (radius, corner) = radii(case);
    let shape = match &case.shape {
        ToolShape::BullNose { .. } => ToolShape::BullNose {
            corner_radius: Millimetres(corner),
        },
        other => other.clone(),
    };
    let fixture = Fixture::new(
        MeshSurface::new(&case.part.mesh()).unwrap(),
        case.part.radius() + 2.0,
        &tool(shape, 2.0 * radius),
    );
    let values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, ParameterValue::Number(case.stepover)),
        (names::TOLERANCE, ParameterValue::Number(TOLERANCE)),
        (names::FEED, ParameterValue::Number(300.0)),
        (names::PLUNGE_FEED, ParameterValue::Number(100.0)),
        (
            parameter::PATTERN,
            ParameterValue::Text(if case.axial { "axial" } else { "spiral" }.to_owned()),
        ),
        (parameter::MAX_TILT, ParameterValue::Number(case.max_tilt)),
        (parameter::THOROUGH_CHECK, ParameterValue::Flag(true)),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), x))
    .collect();
    let input = fixture.input();
    let path = run(|ctx| generate(&SimultaneousFinishing, &input, &values, ctx)).unwrap();
    let mut moves = Vec::new();
    let mut from = path.group.start;
    for segment in &path.group.segments {
        let to = segment.end;
        if segment.kind.is_fed() {
            moves.push((from, to));
        }
        from = to;
    }
    Generated {
        fixture,
        path,
        moves,
    }
}

/// The deepest cut proven over every fed pose and station of `generated`,
/// mm, with where it is, and the number of poses measured.
fn deepest_cut(case: &Case, generated: &Generated) -> (f64, Option<ToolPose>, usize) {
    let geometry = Geometry::of_mesh(&case.part.mesh()).unwrap();
    let cutter = ConvexTool::new(&generated.fixture.tool).unwrap();
    let mut poses = Vec::new();
    for (from, to) in &generated.moves {
        poses.push(*to);
        poses.extend(
            STATIONS
                .iter()
                .map(|&s| station(&generated.fixture, from, to, s)),
        );
    }
    let (deepest, worst) = poses
        .par_iter()
        .enumerate()
        .map(|(i, pose)| (depth(&geometry, &cutter, pose), i))
        .reduce(
            || (f64::NEG_INFINITY, usize::MAX),
            |a, b| match b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)) {
                std::cmp::Ordering::Greater => b,
                _ => a,
            },
        );
    (deepest, poses.get(worst).copied(), poses.len())
}

/// How far a point is from the cutting part of a tool at `pose`, mm (zero
/// inside it): a disc of radius `radius - corner` square to the axis, at
/// `corner` above the tip, grown by `corner`, and the cylinder above it.
/// Its own closed form, sharing nothing with the strategy or the checker.
fn tool_distance(pose: &ToolPose, (radius, corner): (f64, f64), point: Point3) -> f64 {
    let d = point - pose.tip;
    let up = d.dot(pose.axis.get());
    let out = (d - pose.axis.get() * up).length();
    if up >= corner {
        (out - radius).max(0.0)
    } else {
        let core = out.min(radius - corner);
        ((out - core).hypot(up - corner) - corner).max(0.0)
    }
}

/// The section's convex corners on its hull, in order: the corners any tool
/// can reach from outside, whatever its size.
fn hull(section: &[(f64, f64)]) -> Vec<(f64, f64)> {
    let mut points = section.to_vec();
    points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut lower: Vec<(f64, f64)> = Vec::new();
    for &p in &points {
        while lower.len() >= 2 && cross(lower[lower.len() - 2], lower[lower.len() - 1], p) <= 1e-9 {
            lower.pop();
        }
        lower.push(p);
    }
    let mut upper: Vec<(f64, f64)> = Vec::new();
    for &p in points.iter().rev() {
        while upper.len() >= 2 && cross(upper[upper.len() - 2], upper[upper.len() - 1], p) <= 1e-9 {
            upper.pop();
        }
        upper.push(p);
    }
    lower.pop();
    upper.pop();
    lower.extend(upper);
    lower
}

/// The farthest any convex corner of the part's section lies from the tool,
/// over its quarter, middle and three-quarter points along X, mm, with the
/// point: each point's distance is the least over the fed moves, each
/// sampled at eight steps on the machine's straight move. A sharp convex edge
/// the strategy finishes is touched there, to within the scallop the step
/// leaves; one it leaves out is a tool's width or more away.
fn farthest_corner(
    case: &Case,
    generated: &Generated,
    moves: &[(ToolPose, ToolPose)],
) -> (f64, Point3) {
    let tool = radii(case);
    let mut samples = Vec::new();
    for (from, to) in moves {
        samples.push(*from);
        samples.extend((1..=8).map(|k| station(&generated.fixture, from, to, f64::from(k) / 8.0)));
    }
    let length = case.part.length();
    let mut farthest = (0.0, Point3::new(0.0, 0.0, 0.0));
    for (y, z) in hull(&case.part.section()) {
        for share in STATIONS {
            let point = Point3::new(share * length, y, z);
            let nearest = samples
                .par_iter()
                .map(|pose| tool_distance(pose, tool, point))
                .reduce(|| f64::INFINITY, f64::min);
            if nearest > farthest.0 {
                farthest = (nearest, point);
            }
        }
    }
    farthest
}

/// The farthest a convex corner may lie from the tool, as a share of its
/// diameter. Measured over the fifteen cases of both runs: at most 0.019
/// diameters (0.071 mm), and 0 on most.
///
/// What it can still miss: a ball of radius `r` that stops at a distance
/// `d` from the edge on the faces either side is `sqrt(r^2 + d^2) - r` from
/// the corner, so a band up to `r sqrt(1.05^2 - 1) = 0.16` diameters wide
/// (0.64 mm for a 4 mm ball, 0.48 mm for a 3 mm one) passes; for a flat end
/// resting on the face the band is the reach itself, 0.025 diameters.
const CORNER_REACH: f64 = 0.025;

/// Runs `cases` generated cases and fails on the first that cuts deeper
/// than the tolerance.
fn never_cuts_beyond_the_tolerance(cases: u32) {
    // A fixed seed, so every run checks the same parts (GC-07 asks the
    // same of the strategy; a test that changes between runs could pass
    // by chance).
    let mut runner = TestRunner::new_with_rng(
        Config {
            cases,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::deterministic_rng(RngAlgorithm::ChaCha),
    );
    runner
        .run(&case(), |case| {
            let generated = generate_case(&case);
            let (deepest, worst, poses) = deepest_cut(&case, &generated);
            prop_assert!(poses > 0, "no fed pose for {case:?}");
            let left_out = generated.path.unreached.len();
            if deepest > TOLERANCE {
                return Err(TestCaseError::fail(format!(
                    "a cut {deepest:.5} mm deep (tolerance {TOLERANCE}) at {worst:?}, \
                     over {poses} poses, {left_out} area(s) left out, for {case:?}"
                )));
            }
            // The sharp convex edges are finished, not left out: a path
            // that stays clear of them would pass the depth test.
            let (away, at) = farthest_corner(&case, &generated, &generated.moves);
            if away > CORNER_REACH * case.diameter {
                return Err(TestCaseError::fail(format!(
                    "a convex edge is {away:.3} mm from the tool at {at:?} \
                     ({left_out} area(s) left out), for {case:?}"
                )));
            }
            eprintln!(
                "deepest {deepest:.5} mm over {poses} poses; farthest convex corner {away:.3} mm \
                 ({:.3} diameters); {left_out} area(s) left out",
                away / case.diameter
            );
            Ok(())
        })
        .unwrap();
}

/// The default run: a short count of cases, under a minute.
#[test]
fn req_op_12_simultaneous_never_cuts_beyond_the_tolerance() {
    never_cuts_beyond_the_tolerance(3);
}

/// The nightly run (the `long` profile of `.config/nextest.toml`): more
/// cases.
#[test]
fn req_op_12_simultaneous_never_cuts_beyond_the_tolerance_over_many_parts() {
    never_cuts_beyond_the_tolerance(12);
}

/// The station on the machine's straight move: at its ends it is the
/// move's own poses, and the tool axis is the machine's at each A.
#[test]
fn req_op_12_a_station_is_on_the_machine_s_straight_move() {
    let part = Part::Prism {
        corners: vec![(0.0, 5.0), (TAU / 3.0, 5.0), (2.0 * TAU / 3.0, 5.0)],
        length: 3.0,
    };
    let f = Fixture::new(
        MeshSurface::new(&part.mesh()).unwrap(),
        7.0,
        &tool(ToolShape::BallEnd, 3.0),
    );
    let pose = |x: f64, a: f64| {
        let line = f
            .rotary
            .tool_line(Millimetres(x), Degrees(a), Millimetres(0.0));
        ToolPose {
            tip: line.origin + line.axis.get() * 6.0,
            axis: line.axis,
            a: Degrees(a),
        }
    };
    let (from, to) = (pose(0.5, 10.0), pose(2.5, 70.0));
    for (s, end) in [(0.0, from), (1.0, to)] {
        let at = station(&f, &from, &to, s);
        assert!(at.tip.distance(end.tip) < 1e-9, "{at:?} {end:?}");
        assert!((at.axis.get() - end.axis.get()).length() < 1e-12);
    }
    // Halfway: X halfway, A halfway, and the tip 6 mm above the axis on
    // the tool's axis, as at both ends.
    let mid = station(&f, &from, &to, 0.5);
    assert!((mid.a.0 - 40.0).abs() < 1e-12);
    assert!((mid.tip.x - 1.5).abs() < 1e-9);
    let off_axis = Vec3::new(0.0, mid.tip.y, mid.tip.z);
    assert!((off_axis.length() - 6.0).abs() < 1e-9);
    assert!((off_axis.dot(mid.axis.get()) - 6.0).abs() < 1e-9, "{mid:?}");
}

/// Whether a closed polygon is simple: no two of its edges that are not
/// neighbours meet.
fn is_simple(polygon: &[(f64, f64)]) -> bool {
    let n = polygon.len();
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let edge = |i: usize| (polygon[i], polygon[(i + 1) % n]);
    for i in 0..n {
        for j in i + 2..n {
            if i == 0 && j == n - 1 {
                continue;
            }
            let ((p, q), (r, t)) = (edge(i), edge(j));
            let (d1, d2) = (cross(p, q, r), cross(p, q, t));
            let (d3, d4) = (cross(r, t, p), cross(r, t, q));
            if d1 * d2 <= 0.0 && d3 * d4 <= 0.0 {
                return false;
            }
        }
    }
    true
}

/// Whether a mesh is closed: every edge is shared by exactly two triangles,
/// once in each direction.
fn is_closed(mesh: &TriangleMesh) -> bool {
    let mut edges: BTreeMap<(u32, u32), u32> = BTreeMap::new();
    for t in &mesh.triangles {
        for k in 0..3 {
            *edges.entry((t[k], t[(k + 1) % 3])).or_default() += 1;
        }
    }
    edges
        .iter()
        .all(|(&(a, b), &n)| n == 1 && edges.get(&(b, a)) == Some(&1))
}

/// The disc generator's worst case: six of the widest blades on the smallest
/// hub, neighbours pushed together as far as the jitter allows. Its section
/// is simple and its mesh closed; with twice the jitter the blades would
/// cross.
#[test]
fn req_op_12_generated_disc_blades_never_overlap() {
    let disc = |jitter: f64| {
        let blades = (0..6)
            .map(|i| {
                let j = if i % 2 == 0 { jitter } else { -jitter };
                (f64::from(i) + j) * TAU / 6.0
            })
            .collect();
        Part::Disc {
            hub: 3.0,
            tip: 7.5,
            width: 2.0,
            blades,
            length: 3.0,
        }
    };
    let worst = disc(DISC_JITTER);
    assert!(is_simple(&worst.section()), "{worst:?}");
    assert!(is_closed(&worst.mesh()), "{worst:?}");
    // The premise: the test sees blades that cross.
    assert!(!is_simple(&disc(2.0 * DISC_JITTER).section()));
}

/// The test of the edges finished fails on a path that leaves the sharp
/// convex edges out: here the moves of a real path that come near a corner
/// are dropped, as a strategy that listed its edges as left out would.
#[test]
fn req_op_12_a_path_that_leaves_the_convex_edges_out_fails_the_test() {
    let case = Case {
        part: Part::Prism {
            corners: vec![(0.0, 5.0), (TAU / 3.0, 5.0), (2.0 * TAU / 3.0, 5.0)],
            length: 3.0,
        },
        shape: ToolShape::BallEnd,
        diameter: 3.0,
        axial: false,
        stepover: 1.0,
        max_tilt: 10.0,
    };
    let generated = generate_case(&case);
    let reach = CORNER_REACH * case.diameter;
    let (away, at) = farthest_corner(&case, &generated, &generated.moves);
    assert!(away <= reach, "the whole path: {away} mm at {at:?}");
    let corners = hull(&case.part.section());
    let near = |pose: &ToolPose| {
        corners
            .iter()
            .any(|&(y, z)| (pose.tip.y - y).hypot(pose.tip.z - z) < 0.5 * case.diameter)
    };
    let kept: Vec<_> = generated
        .moves
        .iter()
        .filter(|(from, to)| !near(from) && !near(to))
        .copied()
        .collect();
    assert!(!kept.is_empty() && kept.len() < generated.moves.len());
    let (away, _) = farthest_corner(&case, &generated, &kept);
    assert!(away > reach, "the edges left out: {away} mm");
}

/// The test of the edges finished fails on a path that stops short of the
/// sharp convex edges by a narrow band, the omission it must catch: a 4 mm
/// ball that finishes each face of a triangular bar only up to 0.9 mm from
/// its edges (moves along X, resting on the face there), with the moves of
/// a real path that come nearer the edges than that dropped. The reach of
/// 0.05 diameters it once had passed this path; the reach it has fails it.
#[test]
fn req_op_12_a_path_that_leaves_a_narrow_band_along_the_edges_fails_the_test() {
    let case = Case {
        part: Part::Prism {
            corners: vec![(0.0, 5.0), (TAU / 3.0, 5.0), (2.0 * TAU / 3.0, 5.0)],
            length: 3.0,
        },
        shape: ToolShape::BallEnd,
        diameter: 4.0,
        axial: false,
        stepover: 1.0,
        max_tilt: 10.0,
    };
    let generated = generate_case(&case);
    let f = &generated.fixture;
    let tool = radii(&case);
    let reach = CORNER_REACH * case.diameter;
    let (away, at) = farthest_corner(&case, &generated, &generated.moves);
    assert!(away <= reach, "the whole path: {away} mm at {at:?}");
    // A ball resting on the faces 0.9 mm from the edge is this far from it.
    let band = 0.9;
    let gap = tool.0.hypot(band) - tool.0;
    let section = case.part.section();
    let corners = hull(&section);
    let into_band = |pose: &ToolPose| {
        corners
            .iter()
            .any(|&(y, z)| tool_distance(pose, tool, Point3::new(pose.tip.x, y, z)) < gap)
    };
    let mut kept: Vec<_> = generated
        .moves
        .iter()
        .filter(|(from, to)| (0..=8).all(|k| !into_band(&station(f, from, to, f64::from(k) / 8.0))))
        .copied()
        .collect();
    assert!(kept.len() < generated.moves.len());
    // The machine's A whose tool axis is `normal`, from the axis at 0 and
    // 90 degrees.
    let (e0, e90) = (
        f.rotary.tool_axis(Degrees(0.0)).get(),
        f.rotary.tool_axis(Degrees(90.0)).get(),
    );
    let a_of = |normal: Vec3| Degrees(normal.dot(e90).atan2(normal.dot(e0)).to_degrees());
    let n = section.len();
    for (i, &(y, z)) in section.iter().enumerate() {
        // Each face from this corner: to the next corner, with its outward
        // normal (the section runs counter-clockwise).
        let (ny, nz) = section[(i + 1) % n];
        let length = (ny - y).hypot(nz - z);
        let (uy, uz) = ((ny - y) / length, (nz - z) / length);
        let normal = Vec3::new(0.0, uz, -uy);
        let a = a_of(normal);
        assert!((f.rotary.tool_axis(a).get() - normal).length() < 1e-9);
        for d in [band, length - band] {
            let pose = |x: f64| ToolPose {
                tip: Point3::new(x, y + uy * d, z + uz * d),
                axis: f.rotary.tool_axis(a),
                a,
            };
            kept.push((pose(0.0), pose(case.part.length())));
        }
    }
    let (away, _) = farthest_corner(&case, &generated, &kept);
    assert!(away > reach, "a band of {band} mm left out: {away} mm");
    assert!(
        away <= 0.05 * case.diameter,
        "the old reach passed it: {away} mm"
    );
}
