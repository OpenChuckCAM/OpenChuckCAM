// SPDX-License-Identifier: AGPL-3.0-or-later
//! The lowest tool tip (OP-30; decision record 0772; issue #1309): a hub
//! with one radial fin, finished with a tapered ball of 4 degrees half
//! angle. Without a limit the tool reaches down beside the hub, its tip far
//! below the rotary axis; with Limit tip depth on, no move takes the tip
//! below the Lowest tip Z, the places that leaves are listed, and off, the
//! path is the one made before the setting existed.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

mod support;
use support::{Fixture, generate, generate_in_zones, run, tool};

use std::collections::BTreeMap;

use openchuck_path::assemble::UnreachedReason;
use openchuck_path::lowest_tip::parameter::{LIMIT_TIP_Z, LOWEST_TIP_Z};
use openchuck_path::params::names;
use openchuck_path::{
    GeneratedPath, HelicalFinishing, IndexedFinishing, LeaveZone, MeshSurface, ParameterValue,
    SimultaneousFinishing, Strategy, topic,
};
use openchuck_testkit::gouge::{Outline, Pose, max_gouge, min_clearance};
use openchuck_testkit::parts::{RadialPart, prism};
use openchuck_types::geometry::Point3;
use openchuck_types::ir::MoveKind;
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::ToolShape;
use openchuck_types::units::{Degrees, Millimetres};

/// The section of the hub with its fin, counter-clockwise seen from +X: the
/// long arc of a hub of radius 10 between the fin's sides, then the fin, 2
/// mm thick, out to Z 35 (the test part of issue #1309).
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

/// The part from X 0 to `length`, in 72 mm stock, with the tapered ball:
/// 0.5 mm tip radius, 4 degrees half angle, 6 mm shank, 40 mm of flute.
fn fixture(length: f64) -> Fixture {
    let mesh = prism(&hub_fin(), 0.0, length, length.round() as u32);
    let t = tool(
        ToolShape::TaperedBall {
            tip_radius: Millimetres(0.5),
            taper_half_angle: Degrees(4.0),
        },
        6.0,
    );
    Fixture::new(MeshSurface::new(&mesh).unwrap(), 36.0, &t)
}

fn values(stepover: f64, limit: Option<f64>) -> BTreeMap<String, ParameterValue> {
    let mut v: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, stepover),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    if let Some(z) = limit {
        v.insert(LIMIT_TIP_Z.to_owned(), ParameterValue::Flag(true));
        v.insert(LOWEST_TIP_Z.to_owned(), ParameterValue::Number(z));
    }
    v
}

fn path(
    f: &Fixture,
    strategy: &dyn Strategy,
    v: &BTreeMap<String, ParameterValue>,
) -> GeneratedPath {
    run(|ctx| generate(strategy, &f.input(), v, ctx)).unwrap()
}

/// The lowest tip of every move of `path`, in machine Z from the rotary
/// axis, with the move's kind.
fn lowest(f: &Fixture, path: &GeneratedPath) -> (f64, String) {
    path.group
        .segments
        .iter()
        .map(|s| {
            (
                f.rotary.to_axis(s.end.tip, s.end.a).height,
                format!("{:?} at {:?} A {:?}", s.kind, s.end.tip, s.end.a),
            )
        })
        .fold((f64::INFINITY, String::new()), |m, x| {
            if x.0 < m.0 { x } else { m }
        })
}

/// The limit the tests set, mm from the axis.
const LIMIT: f64 = -5.0;

/// Slack for rounding in the lift, far below the written resolution.
const SLACK: f64 = 1e-6;

#[test]
fn req_op_30_no_move_of_simultaneous_or_indexed_finishing_takes_the_tip_below_the_limit() {
    // The reproduction of #1309 first: without the limit both strategies
    // reach far below the axis on this part (29.7 mm and 26.2 mm when
    // measured). With it, no move does, links and entries included.
    let f = fixture(30.0);
    for strategy in [&SimultaneousFinishing as &dyn Strategy, &IndexedFinishing] {
        let name = strategy.name();
        let (free, at) = lowest(&f, &path(&f, strategy, &values(1.0, None)));
        assert!(
            free < -20.0,
            "{name}: without a limit the tip reaches only {free:.3} ({at})"
        );
        let limited = path(&f, strategy, &values(1.0, Some(LIMIT)));
        let (low, at) = lowest(&f, &limited);
        assert!(
            low >= LIMIT - SLACK,
            "{name}: the tip reaches {low:.6} ({at})"
        );
        // It still cuts: the limit lifts the tool, it does not drop the
        // passes (indexed finishing at its defaults makes 216 cutting moves
        // here, with or without the limit).
        let cuts = limited
            .group
            .segments
            .iter()
            .filter(|s| s.kind == openchuck_types::ir::MoveKind::Cutting)
            .count();
        assert!(cuts > 100, "{name}: {cuts} cutting moves");
    }
}

#[test]
fn req_op_30_req_gc_07_off_the_path_is_the_one_made_without_the_setting() {
    // Off by default: no setting, the setting off with a value, and a limit
    // below every move give the same path, move for move.
    let f = fixture(10.0);
    let none = path(&f, &SimultaneousFinishing, &values(2.0, None));
    let mut off = values(2.0, Some(LIMIT));
    off.insert(LIMIT_TIP_Z.to_owned(), ParameterValue::Flag(false));
    let off = path(&f, &SimultaneousFinishing, &off);
    let below = path(&f, &SimultaneousFinishing, &values(2.0, Some(-100.0)));
    assert_eq!(none.group, off.group);
    assert_eq!(none.group, below.group);
    assert_eq!(none.notices, off.notices);
    assert!(
        below
            .unreached
            .iter()
            .all(|u| !matches!(u.reason, UnreachedReason::BelowLowestTip { .. }))
    );
}

#[test]
fn req_op_30_the_places_the_limit_leaves_are_listed_with_how_much() {
    // Each lifted stretch is an unreached area with the largest lift in it,
    // and a warning lists them. The deepest cut point is lifted by the
    // depth it had below the limit, so the largest lift is that depth.
    let f = fixture(30.0);
    let free = path(&f, &SimultaneousFinishing, &values(1.0, None));
    let (deepest, _) = lowest(&f, &free);
    let limited = path(&f, &SimultaneousFinishing, &values(1.0, Some(LIMIT)));
    let lifts: Vec<f64> = limited
        .unreached
        .iter()
        .filter_map(|u| match u.reason {
            UnreachedReason::BelowLowestTip { lift } => Some(lift),
            _ => None,
        })
        .collect();
    assert!(!lifts.is_empty(), "no area listed");
    let largest = lifts.iter().copied().fold(0.0, f64::max);
    let expected = LIMIT - deepest;
    assert!(
        (largest - expected).abs() < 1.0,
        "largest lift {largest:.3}, the deepest tip was {expected:.3} below the limit"
    );
    for u in limited
        .unreached
        .iter()
        .filter(|u| matches!(u.reason, UnreachedReason::BelowLowestTip { .. }))
    {
        // On the part, and marked by the surface points left.
        assert!(u.x.0 >= -0.5 && u.x.1 <= 30.5, "{:?}", u.x);
        assert!(u.area > 0.0 && !u.points.is_empty(), "{u:?}");
        assert!(
            u.points
                .iter()
                .all(|p| (p.y * p.y + p.z * p.z).sqrt() <= 35.0 + 0.1),
            "a point off the part: {u:?}"
        );
    }
    let warnings: Vec<_> = limited
        .notices
        .iter()
        .filter(|n| n.topic.as_deref() == Some(topic::LOWEST_TIP))
        .collect();
    assert_eq!(warnings.len(), 1, "{:?}", limited.notices);
    let text = &warnings[0].text;
    assert!(warnings[0].is_warning(), "{text}");
    assert!(text.contains("Lowest tip Z of -5.000 mm"), "{text}");
    assert!(text.contains("check them in the simulation"), "{text}");
    assert_eq!(warnings[0].setting.as_deref(), Some(LOWEST_TIP_Z));
}

#[test]
fn req_op_30_the_flute_warning_offers_the_limit_only_while_it_is_off() {
    // The stock stands past the 40 mm of flute above the deep tip: the
    // flute warning names Limit tip depth while it is off (the owner's
    // answer to Q-135), and not once it is on.
    let f = fixture(10.0);
    let flute = |p: &GeneratedPath| {
        p.notices
            .iter()
            .find(|n| n.topic.as_deref() == Some(topic::FLUTE_LENGTH))
            .map(|n| n.text.clone())
    };
    let off = flute(&path(&f, &SimultaneousFinishing, &values(2.0, None))).unwrap();
    assert!(
        off.contains("turn on Limit tip depth to keep the tip higher"),
        "{off}"
    );
    // The limited tip still goes past the flutes here, so the warning is
    // there, without the way out the operation already takes.
    let on = flute(&path(&f, &SimultaneousFinishing, &values(2.0, Some(LIMIT)))).unwrap();
    assert!(!on.contains("Limit tip depth"), "{on}");
}

#[test]
fn req_op_30_req_nfr_06_the_limited_path_is_identical_at_1_2_and_n_threads() {
    let f = fixture(8.0);
    let v = values(2.0, Some(LIMIT));
    let runs = openchuck_testkit::determinism::check(|| {
        let p = path(&f, &SimultaneousFinishing, &v);
        format!("{:?} {:?} {:?}", p.group, p.notices, p.unreached).into_bytes()
    })
    .unwrap();
    assert_eq!(runs.len(), 4);
}

#[test]
fn req_op_30_req_op_16_every_strategy_offers_the_limit_off_by_default() {
    for strategy in openchuck_path::Registry::builtin().iter() {
        let schema = strategy.schema();
        let name = strategy.name();
        let flag = schema
            .get(LIMIT_TIP_Z)
            .unwrap_or_else(|| panic!("{name}: no {LIMIT_TIP_Z}"));
        assert!(
            matches!(
                flag.kind,
                openchuck_path::ParameterKind::Flag { default: false }
            ),
            "{name}: {flag:?}"
        );
        assert!(
            schema.get(LOWEST_TIP_Z).is_some(),
            "{name}: no {LOWEST_TIP_Z}"
        );
    }
}

/// The hub with its fin as an exact radial part, for the independent
/// checker: along a ray at `angle` from +Y towards +Z the material runs
/// from the axis to the hub's radius, or, near the fin's direction (+Z),
/// out to where the ray leaves the fin's side or its end face.
struct HubFin {
    length: f64,
}

impl RadialPart for HubFin {
    fn name(&self) -> &'static str {
        "hub with a fin"
    }

    fn x_range(&self) -> (f64, f64) {
        (0.0, self.length)
    }

    fn radius_at(&self, _x: f64, angle: f64) -> f64 {
        let t = (angle - std::f64::consts::FRAC_PI_2 + std::f64::consts::PI)
            .rem_euclid(std::f64::consts::TAU)
            - std::f64::consts::PI;
        if t.abs() >= std::f64::consts::FRAC_PI_2 {
            return 10.0;
        }
        let side = if t.sin().abs() > 0.0 {
            1.0 / t.sin().abs()
        } else {
            f64::INFINITY
        };
        let end = 35.0 / t.cos();
        side.min(end).max(10.0)
    }
}

#[test]
fn req_op_30_req_op_12_where_the_flank_cut_it_the_tool_keeps_cutting_and_cuts_nothing_else() {
    // The owner's answer to Q-138: where the tool is lifted to the Lowest
    // tip Z and its straight flank was cutting, the tool also moves across
    // so the flank still cuts the same surface; every moved place is
    // checked clear of the part. Checked here by the independent checker
    // against the exact part, not the mesh the path was made on.
    let length = 10.0;
    let f = fixture(length);
    let part = HubFin { length };
    let outline = Outline::new(&f.tool);
    let limited = path(&f, &SimultaneousFinishing, &values(2.0, Some(LIMIT)));
    let ends: Vec<_> = limited
        .group
        .segments
        .iter()
        .filter(|s| matches!(s.kind, MoveKind::Cutting | MoveKind::Plunge))
        .filter(|s| (1.0..length - 1.0).contains(&s.end.tip.x))
        .collect();
    let pose = |s: &&openchuck_types::ir::Segment| Pose {
        tip: s.end.tip,
        axis: s.end.axis.get(),
    };
    let cuts: Vec<Pose> = ends.iter().map(pose).collect();
    // The tips held at the limit.
    let held: Vec<Pose> = ends
        .iter()
        .filter(|s| (f.rotary.to_axis(s.end.tip, s.end.a).height - LIMIT).abs() < 1e-6)
        .map(pose)
        .collect();
    // The default tolerance, and the mesh's chord error on the hub (120
    // segments of radius 10: 0.0034 mm).
    let allowed = 0.01 + 0.004;
    let touching = held
        .iter()
        .filter(|p| min_clearance(&outline, &part, p, 0.05).abs() <= allowed)
        .count();
    assert!(
        touching > 50,
        "only {touching} of the {} tips held at the limit still cut the part",
        held.len()
    );
    let g = max_gouge(&outline, &part, &cuts, 0.1);
    assert!(
        g.depth <= allowed,
        "the tool cuts {:.4} mm into the part at {:?}",
        g.depth,
        g.at
    );
}

/// The poses along every fed move of `path`, the machine's X, Y, Z and A
/// moving together, no more than `spacing` mm of tool travel apart: far
/// finer than the quarter of the tool's radius the slide check samples at.
fn along_moves(f: &Fixture, path: &GeneratedPath, spacing: f64, x: (f64, f64)) -> Vec<Pose> {
    let mut out = Vec::new();
    let mut from = path.group.start;
    for s in &path.group.segments {
        let to = s.end;
        if matches!(
            s.kind,
            MoveKind::Cutting | MoveKind::Plunge | MoveKind::LeadIn
        ) {
            let (p0, p1) = (
                f.rotary.to_axis(from.tip, from.a),
                f.rotary.to_axis(to.tip, to.a),
            );
            let far = p0.across.hypot(p0.height).max(p1.across.hypot(p1.height)) + 3.0;
            let travel = (p1.along - p0.along)
                .hypot(p1.across - p0.across)
                .hypot(p1.height - p0.height)
                + (to.a.0 - from.a.0).to_radians().abs() * far;
            let n = ((travel / spacing).ceil() as usize).clamp(1, 400);
            for k in 1..=n {
                let t = k as f64 / n as f64;
                let a = Degrees(from.a.0 + (to.a.0 - from.a.0) * t);
                let at = openchuck_path::rotary::AxisPosition {
                    along: p0.along + (p1.along - p0.along) * t,
                    across: p0.across + (p1.across - p0.across) * t,
                    height: p0.height + (p1.height - p0.height) * t,
                };
                let tip = f.rotary.to_model(at, a);
                if (x.0..x.1).contains(&tip.x) {
                    out.push(Pose {
                        tip,
                        axis: f.rotary.tool_axis(a).get(),
                    });
                }
            }
        }
        from = to;
    }
    out
}

#[test]
fn req_op_30_req_op_12_between_the_slide_checks_samples_the_path_cuts_nothing_either() {
    // The slide check samples poses along a move at most a quarter of the
    // tool's radius (0.75 mm here) apart. The independent checker looks
    // every 0.1 mm of tool travel, between those samples, against the
    // exact part.
    let length = 10.0;
    let f = fixture(length);
    let part = HubFin { length };
    let outline = Outline::new(&f.tool);
    let free = path(&f, &SimultaneousFinishing, &values(2.0, None));
    let held = path(&f, &SimultaneousFinishing, &values(2.0, Some(LIMIT)));
    let allowed: f64 = 0.01 + 0.004;
    let fine_free = along_moves(&f, &free, 0.1, (1.0, length - 1.0));
    let fine_held = along_moves(&f, &held, 0.1, (1.0, length - 1.0));
    assert!(fine_held.len() > 1000, "{} poses", fine_held.len());
    let own = max_gouge(&outline, &part, &fine_free, 0.2).depth;
    let now = max_gouge(&outline, &part, &fine_held, 0.2);
    assert!(
        now.depth <= allowed.max(own),
        "between samples the tool cuts {:.4} mm into the part at {:?} (without the limit {own:.4})",
        now.depth,
        now.at
    );
}

/// The hub with its fin and a ridge along X on both faces of the fin, 1 mm
/// thick about `zr` and reaching `yr` from the fin's middle plane: a step
/// beside the tool where it rests its taper on the fin.
fn ridged(yr: f64, zr: f64) -> TriangleMesh {
    let mut section = hub_fin();
    section.truncate(section.len() - 2);
    section.extend([
        (1.0, zr - 0.5),
        (yr, zr - 0.5),
        (yr, zr + 0.5),
        (1.0, zr + 0.5),
        (1.0, 35.0),
        (-1.0, 35.0),
        (-1.0, zr + 0.5),
        (-yr, zr + 0.5),
        (-yr, zr - 0.5),
        (-1.0, zr - 0.5),
    ]);
    prism(&section, 0.0, 6.0, 6)
}

/// The triangles of `mesh` whose corners all pass `keep`.
fn part_of(mesh: &TriangleMesh, keep: impl Fn(Point3) -> bool) -> TriangleMesh {
    let triangles = (0..mesh.triangles.len())
        .filter(|&t| mesh.triangle(t).unwrap().into_iter().all(&keep))
        .map(|t| mesh.triangles[t])
        .collect();
    TriangleMesh {
        vertices: mesh.vertices.clone(),
        triangles,
    }
}

/// Points of `mesh`'s surface no more than 0.3 mm apart, sorted along X:
/// the clearance to them is the tool's to the part, wherever on the tool.
fn samples(mesh: &TriangleMesh) -> Vec<Point3> {
    let mut out = Vec::new();
    for t in 0..mesh.triangles.len() {
        let [a, b, c] = mesh.triangle(t).unwrap();
        let longest = (b - a).length().max((c - a).length()).max((c - b).length());
        let n = (longest / 0.3).ceil().max(1.0) as usize;
        for u in 0..=n {
            for w in 0..=n - u {
                out.push(a + (b - a) * (u as f64 / n as f64) + (c - a) * (w as f64 / n as f64));
            }
        }
    }
    out.sort_by(|a, b| a.x.total_cmp(&b.x));
    out
}

/// The clearance of the tool at `pose` to the sampled surface near it.
fn clearance(outline: &Outline, samples: &[Point3], pose: &Pose) -> f64 {
    let lo = samples.partition_point(|s| s.x < pose.tip.x - 4.0);
    let hi = samples.partition_point(|s| s.x <= pose.tip.x + 4.0);
    samples[lo..hi].iter().fold(f64::INFINITY, |least, s| {
        let d = *s - pose.tip;
        let z = d.dot(pose.axis);
        let v = d - pose.axis * z;
        if z < -2.0 || v.dot(v) > 25.0 {
            least
        } else {
            least.min(outline.clearance(v.length(), z))
        }
    })
}

/// Helical finishing of `mesh` with leave zones, each a part of it with its
/// own stock to leave, at a Lowest tip Z of -12 mm. Every point's contact is
/// the one the strategy gives (off the part by about the zone's amount).
/// Asserts that no move comes closer to a zone than its amount allows, and
/// returns, for each zone, how many tips held at the limit still cut its
/// surface to that amount: the flank cuts kept.
fn zoned_keeps(mesh: &TriangleMesh, operation: f64, zones: &[(TriangleMesh, f64)]) -> Vec<usize> {
    const HELD: f64 = -12.0;
    let taper = tool(
        ToolShape::TaperedBall {
            tip_radius: Millimetres(0.5),
            taper_half_angle: Degrees(4.0),
        },
        6.0,
    );
    let f = Fixture::new(MeshSurface::new(mesh).unwrap(), 36.0, &taper);
    let outline = Outline::new(&f.tool);
    let surfaces: Vec<MeshSurface> = zones
        .iter()
        .map(|(m, _)| MeshSurface::new(m).unwrap())
        .collect();
    let leave_zones: Vec<LeaveZone<'_>> = surfaces
        .iter()
        .zip(zones)
        .map(|(surface, (_, leave))| LeaveZone {
            surface,
            leave: *leave,
        })
        .collect();
    let mut v = values(1.0, Some(HELD));
    v.insert(
        names::STOCK_TO_LEAVE.to_owned(),
        ParameterValue::Number(operation),
    );
    let input = f.input();
    let path = run(|ctx| generate_in_zones(&HelicalFinishing, &input, None, &leave_zones, &v, ctx))
        .unwrap();
    let near: Vec<(Vec<Point3>, f64)> = zones.iter().map(|(m, l)| (samples(m), *l)).collect();
    // The default tolerance and the mesh's chord error, as above.
    let allowed = 0.015;
    let poses = along_moves(&f, &path, 1.0, (-100.0, 100.0));
    for (points, leave) in &near {
        let least = poses
            .iter()
            .map(|p| clearance(&outline, points, p))
            .fold(f64::INFINITY, f64::min);
        assert!(
            least >= leave - allowed,
            "the tool comes {least:.4} mm from a zone left {leave} mm"
        );
    }
    let held: Vec<Pose> = path
        .group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting)
        .filter(|s| (f.rotary.to_axis(s.end.tip, s.end.a).height - HELD).abs() < 1e-6)
        .map(|s| Pose {
            tip: s.end.tip,
            axis: s.end.axis.get(),
        })
        .collect();
    near.iter()
        .map(|(points, leave)| {
            held.iter()
                .filter(|p| (clearance(&outline, points, p) - leave).abs() < 0.03)
                .count()
        })
        .collect()
}

#[test]
fn req_op_30_req_op_11_a_zone_with_stock_to_leave_keeps_its_allowance_beside_a_step() {
    // The operation leaves nothing and one zone 0.5 mm: a slide checked with
    // the ungrown tool would end 0.09 mm from the ridge.
    let mesh = ridged(3.5, 25.0);
    let kept = zoned_keeps(&mesh, 0.0, &[(mesh.clone(), 0.5)]);
    assert!(kept[0] > 50, "only {kept:?} flank cuts kept");
}

#[test]
fn req_op_30_req_op_11_a_zone_with_less_stock_than_the_operation_keeps_its_flank_cuts() {
    // The operation leaves 0.5 mm and the hub 0.2 mm; the flank cuts kept
    // on this part are the hub's. A slide checked with the tool grown by
    // 0.5 mm would read the hub's own surface as cut and only lift, leaving
    // it uncut.
    let mesh = ridged(2.5, 25.0);
    let hub = part_of(&mesh, |p| p.z <= 12.0);
    let mut rest = mesh.clone();
    rest.triangles.retain(|t| !hub.triangles.contains(t));
    let kept = zoned_keeps(&mesh, 0.5, &[(hub, 0.2), (rest, 0.5)]);
    assert!(kept[0] > 50, "only {kept:?} flank cuts kept on the hub");
}

#[test]
fn req_op_30_req_op_11_a_slide_on_one_zone_leaves_the_next_zones_allowance() {
    // The fin's wall is left nothing and its ridge 0.5 mm: a slide checked
    // only with the wall's amount would cut 0.4 mm into the ridge's.
    let mesh = ridged(3.5, 25.0);
    let ridge = part_of(&mesh, |p| {
        p.y.abs() >= 1.0 - 1e-9 && (24.5 - 1e-9..=25.5 + 1e-9).contains(&p.z)
    });
    assert!(!ridge.triangles.is_empty());
    let mut rest = mesh.clone();
    rest.triangles.retain(|t| !ridge.triangles.contains(t));
    zoned_keeps(&mesh, 0.0, &[(ridge, 0.5), (rest, 0.0)]);
}
