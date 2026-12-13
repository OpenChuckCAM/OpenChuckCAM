// SPDX-License-Identifier: AGPL-3.0-or-later
//! Rotary roughing along the length past thin blades whose corners lie on a
//! pass's line (OP-03, OP-12; issue #1235): no move of the path, links
//! included, may enter a blade, whatever the start angle.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

mod support;

use std::collections::BTreeMap;

use openchuck_path::params::names;
use openchuck_path::rotary::AxisPosition;
use openchuck_path::roughing::parameter;
use openchuck_path::surface::SurfaceSource;
use openchuck_path::{GeneratedPath, MeshSurface, ParameterValue, RotaryMapping, RotaryRoughing};
use openchuck_testkit::parts::{join, revolve};
use openchuck_types::geometry::{Point3, Vec3};
use openchuck_types::ir::MoveKind;
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::{Tool, ToolShape};
use openchuck_types::units::{Degrees, Millimetres};
use support::{Fixture, generate, run, tool};

/// The blades' tips, from the rotary axis.
const TIP: f64 = 11.75;
/// The blades' thickness.
const THICK: f64 = 0.8;
/// The X of the blades' back ends.
const BACK: f64 = 6.0;
const HUB: f64 = 6.0;
const BLADES: usize = 6;

/// A flat blade leaning 45 degrees to the rotary axis, its back corner (at
/// X [`BACK`], radius [`TIP`]) in the direction `radial` from the axis.
fn blade(radial: Vec3) -> (TriangleMesh, Vec<Point3>) {
    let x = Vec3::new(1.0, 0.0, 0.0);
    let tangent = x.cross(radial);
    let s = std::f64::consts::FRAC_1_SQRT_2;
    let w = x * s + tangent * s;
    let n = radial.cross(w);
    let span = 6.0 / s;
    let origin = Point3::new(BACK, 0.0, 0.0);
    let corner =
        |r: f64, t: f64, side: f64| origin + radial * r + w * (-t) + n * (0.5 * THICK * side);
    let r0 = HUB - 0.5;
    // Corners: r0/TIP x 0/span x -/+.
    let mut v = Vec::new();
    for &r in &[r0, TIP] {
        for &t in &[0.0, span] {
            for &side in &[-1.0, 1.0] {
                v.push(corner(r, t, side));
            }
        }
    }
    // Index: r (0,1) * 4 + t (0,1) * 2 + side (0,1).
    let id = |r: u32, t: u32, side: u32| r * 4 + t * 2 + side;
    let quads = [
        // Each face as four corners, in order round it.
        [id(0, 0, 0), id(0, 1, 0), id(1, 1, 0), id(1, 0, 0)],
        [id(0, 0, 1), id(1, 0, 1), id(1, 1, 1), id(0, 1, 1)],
        [id(0, 0, 0), id(1, 0, 0), id(1, 0, 1), id(0, 0, 1)],
        [id(0, 1, 0), id(0, 1, 1), id(1, 1, 1), id(1, 1, 0)],
        [id(0, 0, 0), id(0, 0, 1), id(0, 1, 1), id(0, 1, 0)],
        [id(1, 0, 0), id(1, 1, 0), id(1, 1, 1), id(1, 0, 1)],
    ];
    // Each face wound outwards: its normal points away from the centre.
    let centre = v.iter().fold(Vec3::ZERO, |sum, p| sum + p.to_vec()) * (1.0 / v.len() as f64);
    let mut triangles = Vec::new();
    for [a, b, c, d] in quads {
        let at = |i: u32| v[i as usize];
        let normal = (at(b) - at(a)).cross(at(c) - at(a));
        let out = normal.dot(at(a).to_vec() - centre) > 0.0;
        let (b, d) = if out { (b, d) } else { (d, b) };
        triangles.push([a, b, c]);
        triangles.push([a, c, d]);
    }
    // Points inside the blade, for the gouge check: a grid over its outer
    // part, a hair inside each face.
    let mut inside = Vec::new();
    let steps = 40;
    for i in 0..=steps {
        let r = HUB + (TIP - 0.02 - HUB) * f64::from(i) / f64::from(steps);
        for j in 0..=steps {
            let t = 0.02 + (span - 0.04) * f64::from(j) / f64::from(steps);
            for side in [-0.9, 0.0, 0.9] {
                inside.push(corner(r, t, side));
            }
        }
    }
    (
        TriangleMesh {
            vertices: v,
            triangles,
        },
        inside,
    )
}

/// A hub with six blades, one blade's back corner on the line of the pass
/// along X at A `aligned`.
fn bladed(aligned: f64) -> (TriangleMesh, Vec<Point3>) {
    let line = RotaryMapping::of_profile(&support::machine()).tool_line(
        Millimetres(BACK),
        Degrees(aligned),
        Millimetres(0.0),
    );
    let up = line.axis.get();
    let up = Vec3::new(0.0, up.y, up.z) * (1.0 / up.y.hypot(up.z));
    let hub = revolve(&[(-2.0, HUB), (14.0, HUB)], 180);
    let mut meshes = vec![hub];
    let mut inside = Vec::new();
    for k in 0..BLADES {
        let turn = std::f64::consts::TAU * k as f64 / BLADES as f64;
        let (s, c) = turn.sin_cos();
        let radial = Vec3::new(0.0, up.y * c - up.z * s, up.y * s + up.z * c);
        let (mesh, points) = blade(radial);
        meshes.push(mesh);
        inside.extend(points);
    }
    (join(&meshes), inside)
}

fn values(start: f64) -> BTreeMap<String, ParameterValue> {
    let num = ParameterValue::Number;
    let text = |s: &str| ParameterValue::Text(s.to_owned());
    [
        (names::STEPOVER, num(2.2225)),
        (names::FEED, num(500.0)),
        (names::PLUNGE_FEED, num(150.0)),
        (names::STOCK_TO_LEAVE, num(0.3)),
        (parameter::STEPDOWN, num(1.0)),
        (parameter::START_ANGLE, num(start)),
        (parameter::FORM, text("continuous")),
        (parameter::DIRECTION, text(parameter::ALONG)),
        (names::ENTRY, text("plunge")),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}

fn flat(d: f64) -> Tool {
    tool(ToolShape::FlatEnd, d)
}

/// The deepest any point of `inside` (sorted by X) is in the flat tool of
/// radius `radius` at any place along the path's moves, rapids and links
/// included, sampled every `step` mm (A turns counted at the furthest point
/// from the rotary axis), with where.
fn deepest(
    f: &Fixture,
    path: &GeneratedPath,
    inside: &[Point3],
    radius: f64,
    step: f64,
) -> (f64, String) {
    // The furthest any point is from the rotary axis (X): the leaning
    // blades' outer corners reach well past their tips' radius.
    let outer = inside
        .iter()
        .map(|p| p.y.hypot(p.z))
        .fold(0.0_f64, f64::max);
    let mut worst = (0.0, String::new());
    let mut previous: Option<openchuck_types::ir::ToolPose> = None;
    for (i, s) in path.group.segments.iter().enumerate() {
        let end = s.end;
        let Some(start) = previous.replace(end) else {
            continue;
        };
        let p0 = f.rotary.to_axis(start.tip, start.a);
        let p1 = f.rotary.to_axis(end.tip, end.a);
        let reach = (p1.along - p0.along)
            .hypot(p1.across - p0.across)
            .hypot(p1.height - p0.height)
            + (end.a.0 - start.a.0).abs().to_radians() * outer;
        let n = ((reach / step).ceil() as usize).max(1);
        for k in 0..=n {
            let t = k as f64 / n as f64;
            let a = Degrees(start.a.0 + t * (end.a.0 - start.a.0));
            let pos = AxisPosition {
                along: p0.along + t * (p1.along - p0.along),
                across: p0.across + t * (p1.across - p0.across),
                height: p0.height + t * (p1.height - p0.height),
            };
            let tip = f.rotary.to_model(pos, a);
            let axis = f.rotary.tool_axis(a).get();
            // The tool axis is square to the rotary axis (X), so a point in
            // the tool is within its radius of the tip in X, and further from
            // the rotary axis than the tip is along the tool axis: no point
            // is in a tool whose tip is that far out beyond `outer`.
            assert!(axis.x.abs() < 1e-9);
            if tip.y * axis.y + tip.z * axis.z >= outer {
                continue;
            }
            let lo = inside.partition_point(|p| p.x <= tip.x - radius);
            let hi = inside.partition_point(|p| p.x < tip.x + radius);
            for p in &inside[lo..hi] {
                let d = *p - tip;
                let h = d.dot(axis);
                if h <= 0.0 {
                    continue;
                }
                let r = (d - axis * h).length();
                if r >= radius {
                    continue;
                }
                let depth = h.min(radius - r);
                if depth > worst.0 {
                    worst = (
                        depth,
                        format!(
                            "move {i} ({:?}) at X {:.3} A {:.3} height {:.3}",
                            s.kind, pos.along, a.0, pos.height
                        ),
                    );
                }
            }
        }
    }
    worst
}

/// The deepest the roughing with start angle `start` goes into a blade of
/// the part with a blade's back corner under the pass at A `aligned`.
fn into_blades(start: f64, aligned: f64) -> (f64, String) {
    let cutter = flat(3.175);
    let (mesh, mut inside) = bladed(aligned);
    inside.sort_by(|p, q| p.x.total_cmp(&q.x));
    let f = Fixture::new(MeshSurface::new(&mesh).unwrap(), 12.5, &cutter);
    let path = run(|ctx| generate(&RotaryRoughing, &f.input(), &values(start), ctx)).unwrap();
    assert!(
        path.group
            .segments
            .iter()
            .any(|s| s.kind == MoveKind::Cutting)
    );
    deepest(&f, &path, &inside, 0.5 * 3.175, 0.05)
}

/// Issue #1235: the passes along X start at A 0 and every sixth one runs over
/// a blade's back corner, where the ends of two runs on the line lie on
/// either side of the blade.
#[test]
fn req_op_12_roughing_along_never_cuts_a_blade_whose_corner_is_on_a_pass() {
    let (depth, at) = into_blades(0.0, 0.0);
    assert!(depth < 0.05, "{depth:.3} mm into a blade at {at}");
}

/// Issue #1235: the same at start angles across one stepover of A (the
/// passes are 10 degrees apart), with the corners on a pass at each end.
#[test]
fn req_op_12_roughing_along_never_cuts_a_blade_at_any_start_angle() {
    for start in [1.25, 2.5, 5.0, 7.5] {
        let (depth, at) = into_blades(start, 0.0);
        assert!(
            depth < 0.05,
            "start {start}: {depth:.3} mm into a blade at {at}"
        );
    }
}

/// The macOS failure of the test above, here on every platform: with the
/// passes from A 0.75 and a blade's back corner on the pass at A 300.75, the
/// tool's axis at X [`BACK`] lies in the plane of the blade's back face. The
/// tool dropped there must still meet the blade's tip, not miss the part.
#[test]
fn req_op_12_a_tool_whose_axis_lies_in_a_blades_face_meets_the_blade() {
    let (mesh, _) = bladed(0.75);
    let surface = MeshSurface::new(&mesh).unwrap();
    let profile = flat(3.175).profile().unwrap();
    let rotary = RotaryMapping::of_profile(&support::machine());
    for x in [BACK - 1e-7, BACK, BACK + 1e-7] {
        let a = Degrees(300.75);
        let line = rotary.tool_line(Millimetres(x), a, Millimetres(0.0));
        let contact = surface.drop_tool(&profile, &line);
        let height = contact.map(|c| rotary.to_axis(c.tip, a).height);
        assert!(
            height.is_some_and(|h| (h - TIP).abs() < 1e-6),
            "X {x}: the tool stops at {height:?}, not on the blade's tip at {TIP}"
        );
    }
}

/// The roughing of that part: no move enters a blade.
#[test]
fn req_op_12_roughing_along_never_cuts_a_blade_whose_face_holds_the_tool_axis() {
    let (depth, at) = into_blades(0.75, 0.75);
    assert!(depth < 0.05, "{depth:.3} mm into a blade at {at}");
}
