// SPDX-License-Identifier: AGPL-3.0-or-later
//! The continuous seed of simultaneous finishing (OP-05, OP-12; decision
//! record 0729, Q1 A; OI-337 item 1): the tool is dropped along the drive's
//! ray, turned about its centre to the planned axis and dropped again, so
//! it rolls round a sharp convex edge and finishes it, instead of jumping
//! across it (and cutting into it, or leaving it).
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use openchuck_path::params::names;
use openchuck_path::simultaneous::parameter;
use openchuck_path::{GeneratedPath, MeshSurface, ParameterValue, SimultaneousFinishing};
use openchuck_types::geometry::Point3;
use openchuck_types::ir::MoveKind;

mod support;
use support::{Fixture, ball, generate, run};

const TOLERANCE: f64 = 0.01;
const HALF: f64 = 5.0;
const RADIUS: f64 = 1.5;

/// A square bar 10 mm across along X from 0 to 12, its four long edges
/// sharp (90 degrees), finished with a 3 mm ball, the Thorough gouge check
/// as `thorough` says.
fn finish_square_bar(thorough: bool) -> GeneratedPath {
    let square = [(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)];
    let mesh = openchuck_testkit::parts::prism(&square, 0.0, 12.0, 24);
    let f = Fixture::new(MeshSurface::new(&mesh).unwrap(), 9.0, &ball(2.0 * RADIUS));
    let v: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, ParameterValue::Number(0.5)),
        (names::TOLERANCE, ParameterValue::Number(TOLERANCE)),
        (names::FEED, ParameterValue::Number(300.0)),
        (names::PLUNGE_FEED, ParameterValue::Number(100.0)),
        (parameter::THOROUGH_CHECK, ParameterValue::Flag(thorough)),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), x))
    .collect();
    let input = f.input();
    run(|ctx| generate(&SimultaneousFinishing, &input, &v, ctx)).unwrap()
}

/// The ball's centre at every fed pose.
fn centres(path: &GeneratedPath) -> Vec<Point3> {
    path.group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting)
        .map(|s| s.end.tip + s.end.axis.get() * RADIUS)
        .collect()
}

/// How far the point `(y, z)` is outside the square section (negative
/// inside).
fn outside_square(y: f64, z: f64) -> f64 {
    let (dy, dz) = (y.abs() - HALF, z.abs() - HALF);
    if dy > 0.0 && dz > 0.0 {
        dy.hypot(dz)
    } else {
        dy.max(dz)
    }
}

#[test]
fn req_op_05_req_op_12_the_ball_rolls_round_a_sharp_edge_and_finishes_it() {
    for thorough in [false, true] {
        let path = finish_square_bar(thorough);
        let centres = centres(&path);
        assert!(!centres.is_empty());
        // Never into the bar: every fed pose's ball is outside it, within the
        // tolerance.
        let deepest = centres
            .iter()
            .filter(|c| (0.5..=11.5).contains(&c.x))
            .map(|c| RADIUS - outside_square(c.y, c.z))
            .fold(f64::NEG_INFINITY, f64::max);
        assert!(
            deepest <= TOLERANCE,
            "check {thorough}: a ball reaches {deepest:.4} mm into the bar"
        );
        // Each edge is finished: at X 4, 6 and 8 the ball comes within a
        // scallop of every corner.
        for x in [4.0, 6.0, 8.0] {
            for (y, z) in [(HALF, HALF), (-HALF, HALF), (-HALF, -HALF), (HALF, -HALF)] {
                let corner = Point3::new(x, y, z);
                let nearest = centres
                    .iter()
                    .map(|c| c.distance(corner) - RADIUS)
                    .fold(f64::INFINITY, f64::min);
                assert!(
                    nearest <= 0.05,
                    "check {thorough}: the edge at X {x}, Y {y}, Z {z} is left {nearest:.4} mm \
                     from the nearest ball"
                );
            }
        }
        // Nothing is left out round the edges.
        assert!(
            path.unreached.is_empty(),
            "check {thorough}: {:?}",
            path.unreached
        );
    }
}
