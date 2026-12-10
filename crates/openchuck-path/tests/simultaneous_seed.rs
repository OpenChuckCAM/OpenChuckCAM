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
use openchuck_path::{
    Contact, GapQuery, GeneratedPath, MeshSurface, ParameterValue, RayHit, SimultaneousFinishing,
    StrategyInput, SurfacePoint, SurfaceSource, ToolGap, ToolLine,
};
use openchuck_types::geometry::{Aabb, Point3, UnitVec3};
use openchuck_types::ir::MoveKind;
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::RevolvedProfile;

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

/// A mesh whose drive rays find nothing within `near` of the square bar's
/// four long edges, while the tool dropped there rests on the bar as on the
/// mesh itself: the sliver along a sharp convex edge where an exact part's
/// trimmed faces leave the drive no surface (issue #1213, the blade tips of
/// the STEP blisk). A ray that finds nothing there leaves a move with no
/// tool at its middle, its two ends on either side of the edge.
#[derive(Debug)]
struct MissAtEdges {
    inner: MeshSurface,
    near: f64,
}

impl MissAtEdges {
    fn misses(&self, hit: &RayHit) -> bool {
        let p = hit.point;
        p.y.abs() > HALF - self.near && p.z.abs() > HALF - self.near
    }
}

impl SurfaceSource for MissAtEdges {
    fn bounds(&self) -> Aabb {
        self.inner.bounds()
    }
    fn project(&self, point: Point3) -> Option<SurfacePoint> {
        self.inner.project(point)
    }
    fn distance(&self, point: Point3) -> Option<f64> {
        self.inner.distance(point)
    }
    fn within(&self, point: Point3, max_distance: f64) -> bool {
        self.inner.within(point, max_distance)
    }
    fn cast_ray(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<RayHit> {
        self.inner
            .cast_ray(origin, direction, max_distance)
            .filter(|hit| !self.misses(hit))
    }
    fn tessellation(&self) -> &TriangleMesh {
        self.inner.tessellation()
    }
    fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.inner.drop_tool(profile, line)
    }
    fn tool_gap(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &GapQuery,
    ) -> Option<ToolGap> {
        self.inner.tool_gap(profile, line, query)
    }
}

/// The square bar of [`finish_square_bar`] on [`MissAtEdges`] with the
/// rays missing within `near` of its edges.
fn finish_square_bar_missing_edges(near: f64, thorough: bool) -> GeneratedPath {
    let square = [(-HALF, -HALF), (HALF, -HALF), (HALF, HALF), (-HALF, HALF)];
    let mesh = openchuck_testkit::parts::prism(&square, 0.0, 12.0, 24);
    let f = Fixture::new(MeshSurface::new(&mesh).unwrap(), 9.0, &ball(2.0 * RADIUS));
    let surface = MissAtEdges {
        inner: MeshSurface::new(&mesh).unwrap(),
        near,
    };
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
    let input = StrategyInput {
        surface: &surface,
        ..f.input()
    };
    run(|ctx| generate(&SimultaneousFinishing, &input, &v, ctx)).unwrap()
}

/// How far the deepest fed ball reaches into the bar, away from its ends.
fn deepest_into_bar(path: &GeneratedPath) -> f64 {
    centres(path)
        .iter()
        .filter(|c| (0.5..=11.5).contains(&c.x))
        .map(|c| RADIUS - outside_square(c.y, c.z))
        .fold(f64::NEG_INFINITY, f64::max)
}

/// How far the straight moves between fed poses reach into the bar: each
/// cutting move sampled every 0.02 mm of its ball centre's travel.
fn deepest_move_into_bar(path: &GeneratedPath) -> f64 {
    let mut deepest = f64::NEG_INFINITY;
    let mut from = path.group.start.tip + path.group.start.axis.get() * RADIUS;
    for s in &path.group.segments {
        let to = s.end.tip + s.end.axis.get() * RADIUS;
        if s.kind == MoveKind::Cutting {
            let n = ((to.distance(from) / 0.02).ceil() as u32).max(1);
            for k in 0..=n {
                let c = from + (to - from) * (f64::from(k) / f64::from(n));
                if (0.5..=11.5).contains(&c.x) {
                    deepest = deepest.max(RADIUS - outside_square(c.y, c.z));
                }
            }
        }
        from = to;
    }
    deepest
}

#[test]
fn req_op_12_a_move_with_no_tool_at_its_middle_rolls_round_a_sharp_edge() {
    // Issue #1213: where the drive finds nothing along a sharp convex edge,
    // a move has no tool at its middle and its ends rest on the two faces
    // either side of the edge. Kept as one straight move it cuts the corner
    // off the edge (with the Thorough gouge check off), or is left out and
    // listed (with it on). The move is split at the tool dropped at its
    // middle instead, so the tool rolls round the edge in short moves, with
    // the check off and on.
    for thorough in [false, true] {
        let path = finish_square_bar_missing_edges(0.3, thorough);
        let deepest = deepest_into_bar(&path).max(deepest_move_into_bar(&path));
        assert!(
            deepest <= TOLERANCE,
            "check {thorough}: a move reaches {deepest:.4} mm into the bar"
        );
        assert!(
            path.unreached.is_empty(),
            "check {thorough}: {:?}",
            path.unreached
        );
    }
}
