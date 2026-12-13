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
//! proves must be within the tolerance. Places the strategy leaves out and
//! lists are not cut, so they do not enter the test.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use openchuck_path::params::names;
use openchuck_path::simultaneous::parameter;
use openchuck_path::{GeneratedPath, MeshSurface, ParameterValue, SimultaneousFinishing};
use openchuck_testkit::contact::{ContactError, ConvexTool, Geometry, Settings};
use openchuck_types::geometry::Vec3;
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

/// A random disc: a hub of radius 3 to 4.5 mm, 3 to 6 blades 1 to 2 mm thick
/// reaching 5.5 to 7.5 mm, spaced round the turn with jitter.
fn disc() -> impl Strategy<Value = Part> {
    (3_usize..=6)
        .prop_flat_map(|n| {
            (
                3.0_f64..4.5,
                5.5_f64..7.5,
                1.0_f64..2.0,
                proptest::collection::vec(-0.2_f64..0.2, n),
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

/// Generates `case` and measures it: the deepest cut proven over every fed
/// pose and station, mm, with where it is, and the number of poses.
fn measure(case: &Case) -> (f64, Option<ToolPose>, usize, GeneratedPath) {
    let mesh = case.part.mesh();
    let geometry = Geometry::of_mesh(&mesh).unwrap();
    let shape = match &case.shape {
        ToolShape::BullNose { corner_radius } => ToolShape::BullNose {
            corner_radius: Millimetres(corner_radius.0 * 0.5 * case.diameter),
        },
        other => other.clone(),
    };
    let f = Fixture::new(
        MeshSurface::new(&mesh).unwrap(),
        case.part.radius() + 2.0,
        &tool(shape, case.diameter),
    );
    let cutter = ConvexTool::new(&f.tool).unwrap();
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
    let input = f.input();
    let path = run(|ctx| generate(&SimultaneousFinishing, &input, &values, ctx)).unwrap();
    let mut poses = Vec::new();
    let mut from = path.group.start;
    for segment in &path.group.segments {
        let to = segment.end;
        if segment.kind.is_fed() {
            poses.push(to);
            poses.extend(STATIONS.iter().map(|&s| station(&f, &from, &to, s)));
        }
        from = to;
    }
    let (deepest, worst) = poses
        .par_iter()
        .enumerate()
        .map(|(i, pose)| (depth(&geometry, &cutter, pose), i))
        .reduce(
            || (f64::NEG_INFINITY, usize::MAX),
            |a, b| {
                if b.0 > a.0 || (b.0 == a.0 && b.1 < a.1) {
                    b
                } else {
                    a
                }
            },
        );
    (deepest, poses.get(worst).copied(), poses.len(), path)
}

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
            let (deepest, worst, poses, path) = measure(&case);
            prop_assert!(poses > 0, "no fed pose for {case:?}");
            if deepest > TOLERANCE {
                return Err(TestCaseError::fail(format!(
                    "a cut {deepest:.5} mm deep (tolerance {TOLERANCE}) at {worst:?}, \
                     over {poses} poses, {} area(s) left out, for {case:?}",
                    path.unreached.len()
                )));
            }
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
