// SPDX-License-Identifier: AGPL-3.0-or-later
//! Slice 7 review checklist: material removal against independent
//! references (SIM-03, SIM-05, SIM-06, SIM-07, NFR-06). The references are
//! closed forms and quadratures in `support`, not the simulator's code.

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use std::f64::consts::PI;
use std::sync::Mutex;

use openchuck_sim::{
    Checkpoint, DeviationOptions, DexelStock, Pose, SampleOn, Simulator, ToolSolid, compare,
    compare_cancellable, compare_classified, cut_spans, stock_mesh, triangle_values,
};
use openchuck_testkit::parts::{Cylinder, RadialPart};
use openchuck_types::Error;
use openchuck_types::geometry::{Aabb, Point3, UnitVec3, Vec3};
use openchuck_types::ir::{MoveKind, ToolpathGroup};
use openchuck_types::job::{CancelToken, JobContext, NoProgress, Progress, ProgressSink};
use openchuck_types::simulation::SimulationSettings;
use openchuck_types::stock::Stock;
use openchuck_types::tool::{ProfilePoint, ProfileSegment, ToolProfile, ToolShape};
use openchuck_types::units::{Degrees, Millimetres};

use support::*;

fn run(
    stock: DexelStock,
    groups: &[(&ToolpathGroup, &openchuck_types::tool::RevolvedProfile)],
) -> (Simulator, Vec<openchuck_sim::GroupResult>) {
    let cancel = CancelToken::new();
    let ctx = JobContext::new(&cancel, &NoProgress);
    let mut sim = Simulator::new(stock, &machine(), None);
    let results = groups
        .iter()
        .map(|(g, p)| sim.run_group(g, p, &ctx).unwrap())
        .collect();
    (sim, results)
}

struct TurnedCase {
    name: &'static str,
    part: Box<dyn Turned>,
    zone: (f64, f64),
}

fn turned_cases() -> Vec<TurnedCase> {
    vec![
        TurnedCase {
            name: "cylinder",
            part: Box::new(Cyl(10.0)),
            zone: (-8.0, 8.0),
        },
        TurnedCase {
            name: "cone",
            part: Box::new(ConeT(8.0, 0.25)),
            zone: (-8.0, 8.0),
        },
        TurnedCase {
            name: "sphere",
            part: Box::new(Sph(11.0)),
            zone: (-7.0, 7.0),
        },
    ]
}

/// Turns `case` at `cell` and returns (volume error, bound, worst radial
/// error, stock memory in bytes, poses).
fn turn(case: &TurnedCase, cell: f64, dx: f64, da: f64) -> (f64, f64, f64, usize, usize) {
    let m = machine();
    let profile = ball(4.0);
    let poses = turning_poses(&m, case.part.as_ref(), 2.0, case.zone, dx, da);
    let g = group(case.name, &poses, MoveKind::Cutting);
    let stock = DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, cell).unwrap();
    let (sim, results) = run(stock, &[(&g, &profile)]);
    let stock = sim.stock();
    // Inner region, clear of the zone's ends where the ball rounds off.
    let (xa, xb) = (case.zone.0 + 3.0, case.zone.1 - 3.0);
    let region = Aabb {
        min: Point3::new(xa, -20.0, -20.0),
        max: Point3::new(xb, 20.0, 20.0),
    };
    // Columns count by their centre: snap the region to whole columns.
    let (cx, _) = stock.cell();
    let x0 = stock.bounds().min.x;
    let (ia, ib) = (((xa - x0) / cx).round(), ((xb - x0) / cx).round());
    let (sa, sb) = (x0 + ia * cx, x0 + ib * cx);
    let expected = integrate(|x| PI * case.part.radius(x).powi(2), sa, sb);
    let lateral = integrate(
        |x| 2.0 * PI * case.part.radius(x) * (1.0 + case.part.slope(x).powi(2)).sqrt(),
        sa,
        sb,
    );
    let got = stock.region_volume(&region);
    // Radial probes from outside the stock towards the axis.
    let mut worst: f64 = 0.0;
    for i in 0..40 {
        let x = sa + (sb - sa) * (i as f64 + 0.5) / 40.0;
        for k in 0..36 {
            let t = (k as f64) * 10.0_f64.to_radians();
            let (c, s) = (t.cos(), t.sin());
            let start = Point3::new(x, 16.0 * c, 16.0 * s);
            let hit = stock
                .first_material(
                    start,
                    openchuck_types::geometry::Vec3::new(0.0, -c, -s),
                    16.0,
                )
                .unwrap_or(16.0);
            let r = 16.0 - hit;
            worst = worst.max((r - case.part.radius(x)).abs());
        }
    }
    (
        got - expected,
        lateral * cell,
        worst,
        stock.memory_bytes(),
        results[0].poses,
    )
}

#[test]
fn req_sim_03_turned_parts_match_the_analytic_volume_within_one_cell() {
    for case in turned_cases() {
        let (err, bound, radial, _, _) = turn(&case, 0.1, 0.5, 2.0);
        println!(
            "{}: volume error {err:+.3} mm3 (bound {bound:.3}), worst radial error {radial:.4} mm",
            case.name
        );
        assert!(err.abs() <= bound, "{}: {err} beyond {bound}", case.name);
        // Within one cell, plus the ball's scallop between 0.5 mm stations
        // (0.5^2 / 16 = 0.016 mm).
        assert!(
            radial <= 0.1 + 0.016,
            "{}: radial error {radial}",
            case.name
        );
    }
}

/// The groove cross-section of a tool dragged along X with its tip `depth`
/// below the top of a flat stock: the area between the stock top and the
/// tool's lower envelope over its width.
fn groove_area(h: impl Fn(f64) -> f64, radius: f64, depth: f64) -> f64 {
    integrate(|y| (depth - h(y.abs())).max(0.0), -radius, radius)
}

#[test]
fn req_sim_03_straight_pass_by_tool_type_matches_the_closed_form() {
    let r = 3.0;
    let depth = 2.0;
    let half_v = 45f64.to_radians();
    let custom = ToolProfile {
        segments: vec![ProfileSegment::Arc {
            to: ProfilePoint::new(3.0, 3.0),
            centre: ProfilePoint::new(0.0, 3.0),
        }],
    };
    type Envelope = Box<dyn Fn(f64) -> f64>;
    let cases: Vec<(&str, ToolShape, Envelope)> = vec![
        ("flat", ToolShape::FlatEnd, Box::new(|_| 0.0)),
        (
            "ball",
            ToolShape::BallEnd,
            Box::new(move |q: f64| r - (r * r - q * q).max(0.0).sqrt()),
        ),
        (
            "bull nose",
            ToolShape::BullNose {
                corner_radius: Millimetres(1.0),
            },
            Box::new(|q: f64| {
                if q <= 2.0 {
                    0.0
                } else {
                    1.0 - (1.0 - (q - 2.0).powi(2)).max(0.0).sqrt()
                }
            }),
        ),
        (
            "v-bit",
            ToolShape::VBit {
                included_angle: Degrees(90.0),
                tip_diameter: Millimetres(0.0),
            },
            Box::new(move |q: f64| q / half_v.tan()),
        ),
        (
            "chamfer",
            ToolShape::Chamfer {
                included_angle: Degrees(90.0),
                tip_diameter: Millimetres(1.0),
            },
            Box::new(move |q: f64| (q - 0.5).max(0.0) / half_v.tan()),
        ),
        (
            "drill",
            ToolShape::Drill {
                point_angle: Degrees(118.0),
            },
            Box::new(|q: f64| q / 59f64.to_radians().tan()),
        ),
        (
            "custom (a ball as an arc)",
            ToolShape::Custom { profile: custom },
            Box::new(move |q: f64| r - (r * r - q * q).max(0.0).sqrt()),
        ),
    ];
    let cell = 0.1;
    for (name, shape, h) in cases {
        let profile = tool(shape, 2.0 * r).profile().unwrap();
        let stock = Stock::Box {
            bounds: Aabb {
                min: Point3::new(0.0, -6.0, -5.0),
                max: Point3::new(20.0, 6.0, 0.0),
            },
        };
        let stock = DexelStock::from_stock(&stock, None, cell).unwrap();
        let before = stock.volume();
        // A pass along X at A = 0 (tool along model +Z), tip `depth` below the top.
        let at = |x: f64| openchuck_types::ir::ToolPose {
            tip: Point3::new(x, 0.0, -depth),
            axis: openchuck_types::geometry::UnitVec3::Z,
            a: Degrees(0.0),
        };
        let g = group(name, &[at(-5.0), at(25.0)], MoveKind::Cutting);
        let (sim, _) = run(stock, &[(&g, &profile)]);
        let removed = before - sim.stock().volume();
        let area = groove_area(&h, r, depth);
        let expected = area * 20.0;
        // One cell of error over the groove's wetted outline, along its length.
        let outline = 2.0 * r + 2.0 * depth;
        let bound = outline * cell * 20.0;
        println!("{name}: removed {removed:.3} mm3, expected {expected:.3} mm3, bound {bound:.3}");
        assert!(
            (removed - expected).abs() <= bound,
            "{name}: {removed} vs {expected}"
        );
    }
}

#[test]
fn req_sim_03_a_custom_profile_cuts_like_the_equivalent_standard_tool() {
    let ball_profile = ball(6.0);
    let custom = tool(
        ToolShape::Custom {
            profile: ToolProfile {
                segments: vec![ProfileSegment::Arc {
                    to: ProfilePoint::new(3.0, 3.0),
                    centre: ProfilePoint::new(0.0, 3.0),
                }],
            },
        },
        6.0,
    )
    .profile()
    .unwrap();
    let m = machine();
    let poses = turning_poses(&m, &Cyl(10.0), 3.0, (-5.0, 5.0), 1.0, 5.0);
    let g = group("op", &poses, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let (a, _) = run(make(), &[(&g, &ball_profile)]);
    let (b, _) = run(make(), &[(&g, &custom)]);
    assert_eq!(a.stock().state_hash(), b.stock().state_hash());
}

#[test]
fn req_sim_03_the_groove_does_not_depend_on_where_the_part_has_turned() {
    // A pass along X into cylinder stock at A = 0 and at A = 37 degrees: the
    // stock is round, so the removed volume is the same; the tool's axis
    // tilts in the model frame at 37.
    let m = machine();
    let profile = ball(4.0);
    let removed = |a: f64| {
        let poses = [turned_pose(&m, -3.0, 9.0, a), turned_pose(&m, 15.0, 9.0, a)];
        let g = group("op", &poses, MoveKind::Cutting);
        let stock = DexelStock::from_stock(&cylinder_stock(20.0, 0.0, 12.0), None, 0.1).unwrap();
        let before = stock.volume();
        let (sim, _) = run(stock, &[(&g, &profile)]);
        before - sim.stock().volume()
    };
    let (a0, a37) = (removed(0.0), removed(37.0));
    println!("A = 0: {a0:.4} mm3, A = 37: {a37:.4} mm3");
    assert!(a0 > 1.0);
    // One cell over the groove's outline (about 2 x 4 mm) along 12 mm.
    assert!((a0 - a37).abs() <= 8.0 * 0.1 * 12.0, "{a0} vs {a37}");
}

#[test]
fn req_sim_05_triangle_values_put_the_overcut_on_the_triangles_it_is_on() {
    let m = machine();
    let profile = ball(4.0);
    let target = Cylinder {
        radius: 10.0,
        length: 16.0,
    };
    let mut poses = turning_poses(&m, &Cyl(10.0), 2.0, (0.0, 16.0), 0.5, 3.0);
    for k in 0..40 {
        let p = &mut poses[16 * 120 + k];
        let a = p.a.0;
        *p = turned_pose(&m, 8.0, 9.5, a);
    }
    let g = group("gouge", &poses, MoveKind::Cutting);
    let stock = DexelStock::from_stock(&cylinder_stock(26.0, -2.0, 20.0), None, 0.1).unwrap();
    let (sim, _) = run(stock, &[(&g, &profile)]);
    let mesh = target.mesh(161, 180);
    let options = DeviationOptions::for_cell(0.1);
    let d = compare(sim.stock(), &mesh, &options).unwrap();
    let values = triangle_values(&d, &mesh, options.spacing).unwrap();
    assert_eq!(values.len(), mesh.triangles.len());
    // The triangles with the deepest overcut are the ones at the dip, and
    // the value is the worst of their samples.
    let (deepest, deepest_value) = values
        .iter()
        .enumerate()
        .filter_map(|(i, v)| v.map(|v| (i, v.0)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .unwrap();
    let [a, b, c] = mesh.triangle(deepest).unwrap();
    let x = (a.x + b.x + c.x) / 3.0;
    assert!((x - 8.0).abs() <= 2.0 + 0.1, "centroid x {x}");
    assert!((-deepest_value - 0.5).abs() <= 0.12, "{deepest_value}");
    assert!(
        (deepest_value - d.worst_overcut.unwrap().value).abs() < 1e-12,
        "the worst triangle carries the worst sample"
    );
    // Away from the dip no triangle is overcut beyond the limit.
    for (i, v) in values.iter().enumerate() {
        let [a, b, c] = mesh.triangle(i).unwrap();
        let x = (a.x + b.x + c.x) / 3.0;
        if let Some((value, _)) = v
            && !(3.0..=13.0).contains(&x)
            && x > 0.5
            && x < 15.5
        {
            assert!(-value <= options.overcut_limit, "{i} at x {x}: {value}");
        }
    }
    // A comparison made at another spacing does not fit this mesh.
    assert!(triangle_values(&d, &mesh, 0.01).is_err());
    assert!(triangle_values(&d, &target.mesh(20, 20), options.spacing).is_err());
}

#[test]
fn req_sim_05_a_gouging_path_is_reported_as_overcut_with_a_location() {
    let m = machine();
    let profile = ball(4.0);
    let target = Cylinder {
        radius: 10.0,
        length: 16.0,
    };
    // Shift the testkit cylinder (x 0..16) to the stock's frame by turning
    // from x = 0 to 16.
    let mut poses = turning_poses(&m, &Cyl(10.0), 2.0, (0.0, 16.0), 0.5, 3.0);
    // A dip: at the station x = 8, a third of a turn cuts 0.5 mm deep.
    let station = 16;
    let per_turn = 120;
    for k in 0..40 {
        let p = &mut poses[station * per_turn + k];
        let a = p.a.0;
        *p = turned_pose(&m, 8.0, 9.5, a);
    }
    let g = group("gouge", &poses, MoveKind::Cutting);
    let stock = DexelStock::from_stock(&cylinder_stock(26.0, -2.0, 20.0), None, 0.1).unwrap();
    let (sim, _) = run(stock, &[(&g, &profile)]);
    let mesh = target.mesh(161, 180);
    let options = DeviationOptions::for_cell(0.1);
    let d = compare(sim.stock(), &mesh, &options).unwrap();
    let worst = d.worst_overcut.unwrap();
    println!(
        "worst overcut {:.4} mm at {:?}; {} samples beyond {} mm; places {:?}",
        -worst.value,
        worst.point,
        d.overcut_count,
        d.overcut_limit,
        d.overcut_places.iter().map(|p| p.point).collect::<Vec<_>>()
    );
    assert!((-worst.value - 0.5).abs() <= 0.1 + 0.02, "{}", worst.value);
    assert!((worst.point.x - 8.0).abs() <= 2.0 + 0.1);
    assert!(!d.overcut_places.is_empty());
    for p in &d.overcut_places {
        assert!((p.point.x - 8.0).abs() <= 2.0 + 0.1, "{:?}", p.point);
    }

    // The same path without the dip: nothing beyond one cell, and the
    // material left on the surface is within a cell plus the scallop.
    let poses = turning_poses(&m, &Cyl(10.0), 2.0, (0.0, 16.0), 0.5, 3.0);
    let g = group("clean", &poses, MoveKind::Cutting);
    let stock = DexelStock::from_stock(&cylinder_stock(26.0, -2.0, 20.0), None, 0.1).unwrap();
    let (sim, _) = run(stock, &[(&g, &profile)]);
    let d = compare(sim.stock(), &mesh, &options).unwrap();
    println!(
        "clean: worst overcut {:?}, worst remaining {:?} mm (inner)",
        d.worst_overcut.map(|p| p.value),
        d.points
            .iter()
            .filter(|p| p.point.x > 3.0 && p.point.x < 13.0)
            .map(|p| p.value)
            .fold(f64::MIN, f64::max)
    );
    assert_eq!(d.overcut_count, 0);
    let inner_remaining = d
        .points
        .iter()
        .filter(|p| p.point.x > 3.0 && p.point.x < 13.0)
        .map(|p| p.value)
        .fold(f64::MIN, f64::max);
    assert!(inner_remaining <= 0.1 + 0.02, "{inner_remaining}");
}

#[test]
fn req_sim_06_operation_two_sees_the_stock_left_by_operation_one() {
    use openchuck_path::StockModel;
    let m = machine();
    let profile = ball(4.0);
    let rough = turning_poses(&m, &Cyl(11.0), 2.0, (-6.0, 6.0), 1.0, 5.0);
    let finish = turning_poses(&m, &Cyl(10.0), 2.0, (-6.0, 6.0), 1.0, 5.0);
    let g1 = group("rough", &rough, MoveKind::Cutting);
    let g2 = group("finish", &finish, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    // Finishing alone, then after roughing.
    let (_, alone) = run(make(), &[(&g2, &profile)]);
    let (sim, both) = run(make(), &[(&g1, &profile), (&g2, &profile)]);
    println!(
        "finish alone removes {:.1} mm3; after roughing {:.1} mm3 (roughing {:.1})",
        alone[0].removed_volume, both[1].removed_volume, both[0].removed_volume
    );
    assert!(both[1].removed_volume < 0.2 * alone[0].removed_volume);
    // The sum is the same material either way, within the cells it touched.
    let total = both[0].removed_volume + both[1].removed_volume;
    assert!((total - alone[0].removed_volume).abs() < 0.01 * total);
    // Later operations query the stock through the pathing port: from above
    // the part at x = 0 the material now starts near radius 10.
    let down = unit(0.0, 0.0, -1.0);
    let t = sim
        .stock()
        .ray_entry(Point3::new(0.05, 0.05, 20.0), down, 40.0)
        .unwrap();
    assert!((20.0 - t - 10.0).abs() < 0.2 + 0.05, "{t}");
}

#[test]
fn req_sim_04_req_nfr_04_jumping_from_a_kept_stock_matches_running_up_to_it() {
    let m = machine();
    let profile = ball(4.0);
    let rough = turning_poses(&m, &Cyl(11.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let finish = turning_poses(&m, &Cyl(10.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let g1 = group("rough", &rough, MoveKind::Cutting);
    let g2 = group("finish", &finish, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let cancel = CancelToken::new();
    let ctx = JobContext::new(&cancel, &NoProgress);
    let mut sim = Simulator::new(make(), &m, Some(100));
    sim.run_group(&g1, &profile, &ctx).unwrap();
    sim.run_group(&g2, &profile, &ctx).unwrap();
    let groups = [(&g1, &profile), (&g2, &profile)];
    let direct = |group_index: usize, moves: usize| {
        let mut direct = Simulator::new(make(), &m, None);
        if group_index == 1 {
            direct.run_group(&g1, &profile, &ctx).unwrap();
        }
        let mut partial = if group_index == 0 {
            g1.clone()
        } else {
            g2.clone()
        };
        partial.segments.truncate(moves);
        direct.run_group(&partial, &profile, &ctx).unwrap();
        direct.stock().state_hash()
    };
    // A stock the caller kept from an earlier jump, as playback keeps the
    // last frame's, then later points replayed from it: across the end of
    // the first group, and within the second.
    for (kept_at, later) in [
        ((0, 130), (1, 37)),
        ((1, 37), (1, 250)),
        ((1, 120), (1, 199)),
    ] {
        let kept = Checkpoint {
            group: kept_at.0,
            moves: kept_at.1,
            stock: std::sync::Arc::new(
                sim.stock_at(kept_at.0, kept_at.1, &groups, &ctx)
                    .unwrap()
                    .pack(),
            ),
        };
        let jumped = sim
            .stock_at_from(Some(&kept), later.0, later.1, &groups, &ctx)
            .unwrap();
        assert_eq!(
            jumped.state_hash(),
            direct(later.0, later.1),
            "{kept_at:?} to {later:?}"
        );
        // A kept stock after the point asked for is not used.
        let back = sim
            .stock_at_from(
                Some(&kept),
                kept_at.0,
                kept_at.1.saturating_sub(5),
                &groups,
                &ctx,
            )
            .unwrap();
        assert_eq!(
            back.state_hash(),
            direct(kept_at.0, kept_at.1.saturating_sub(5))
        );
    }
    // The stock at a kept point, or at the end of a group (the checkpoint
    // after it), is that copy: nothing is replayed, so even a cancelled job
    // gets it.
    cancel.cancel();
    let kept = Checkpoint {
        group: 1,
        moves: 37,
        stock: std::sync::Arc::new(sim.stock().pack()),
    };
    let same = sim
        .stock_at_from(Some(&kept), 1, 37, &groups, &ctx)
        .unwrap();
    assert_eq!(same.state_hash(), sim.stock().state_hash());
    let end = sim.stock_at(0, g1.segments.len(), &groups, &ctx).unwrap();
    let after_first = sim
        .checkpoints()
        .iter()
        .find(|c| (c.group, c.moves) == (1, 0))
        .unwrap();
    assert_eq!(end.state_hash(), after_first.stock.state_hash());
    let last = sim.stock_at(1, g2.segments.len(), &groups, &ctx).unwrap();
    assert_eq!(last.state_hash(), sim.stock().state_hash());
}

/// The pipeline keeps playback's checkpoints while it simulates when the
/// user asks for it (decision record 0333): the spacing is set for each
/// group as it comes, the stock is the same as without checkpoints, and a
/// simulator rebuilt from those checkpoints gives the stock at any move as
/// running up to it does. Its copies are shared, not copied, by a clone.
#[test]
fn req_sim_04_req_nfr_06_checkpoints_kept_while_simulating_replay_any_move() {
    let m = machine();
    let profile = ball(4.0);
    let rough = turning_poses(&m, &Cyl(11.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let finish = turning_poses(&m, &Cyl(10.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let g1 = group("rough", &rough, MoveKind::Cutting);
    let g2 = group("finish", &finish, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let cancel = CancelToken::new();
    let ctx = JobContext::new(&cancel, &NoProgress);
    let mut plain = Simulator::without_checkpoints(make(), &m);
    let mut kept = Simulator::new(make(), &m, None);
    // A different spacing for each group, set before it runs.
    for (g, every) in [(&g1, Some(40)), (&g2, Some(90))] {
        let a = plain.run_group(g, &profile, &ctx).unwrap();
        kept.set_checkpoint_every(every);
        let b = kept.run_group(g, &profile, &ctx).unwrap();
        assert_eq!(a.poses, b.poses);
        assert_eq!(plain.stock().state_hash(), kept.stock().state_hash());
    }
    let inside = |g: &ToolpathGroup, every: usize| g.segments.len().saturating_sub(1) / every;
    assert_eq!(
        kept.checkpoints().len(),
        1 + inside(&g1, 40) + 1 + inside(&g2, 90) + 1
    );
    // A clone shares the copies.
    let copy = kept.clone();
    for (a, b) in kept.checkpoints().iter().zip(copy.checkpoints()) {
        assert!(std::sync::Arc::ptr_eq(&a.stock, &b.stock));
    }
    // Rebuilt from the checkpoints alone, it replays any move.
    let replay = Simulator::from_checkpoints(&m, kept.checkpoints().to_vec(), 2).unwrap();
    let groups = [(&g1, &profile), (&g2, &profile)];
    let direct = |group_index: usize, moves: usize| {
        let mut direct = Simulator::without_checkpoints(make(), &m);
        if group_index == 1 {
            direct.run_group(&g1, &profile, &ctx).unwrap();
        }
        let mut partial = if group_index == 0 {
            g1.clone()
        } else {
            g2.clone()
        };
        partial.segments.truncate(moves);
        direct.run_group(&partial, &profile, &ctx).unwrap();
        direct.stock().state_hash()
    };
    for (gi, moves) in [(0, 0), (0, 41), (0, 80), (1, 0), (1, 1), (1, 91), (1, 200)] {
        let stock = replay.stock_at(gi, moves, &groups, &ctx).unwrap();
        assert_eq!(stock.state_hash(), direct(gi, moves), "{gi} {moves}");
    }
    let end = replay
        .stock_at(1, g2.segments.len(), &groups, &ctx)
        .unwrap();
    assert_eq!(end.state_hash(), plain.stock().state_hash());
    assert_eq!(replay.checkpoint_bytes(), kept.checkpoint_bytes());
    // A budget set on a simulator in use limits what it keeps from then on:
    // with none left, only the start is kept, and the stock is the same.
    let mut tight = Simulator::new(make(), &m, Some(40));
    tight.set_checkpoint_budget(Some(tight.checkpoint_bytes()));
    tight.run_group(&g1, &profile, &ctx).unwrap();
    assert_eq!(tight.checkpoints().len(), 1);
    let mut first = Simulator::without_checkpoints(make(), &m);
    first.run_group(&g1, &profile, &ctx).unwrap();
    assert_eq!(tight.stock().state_hash(), first.stock().state_hash());
    // Checkpoints that do not start at the start of the first group cannot
    // replay every move: refused.
    let late = kept.checkpoints().get(1..).unwrap().to_vec();
    assert!(Simulator::from_checkpoints(&m, late, 2).is_none());
    assert!(Simulator::from_checkpoints(&m, Vec::new(), 2).is_none());
}

/// Checkpoints inside a group are spaced by replay time as well as by moves
/// (issue #1183): one is kept only once simulating the moves since the last
/// has taken the replay time asked for, and never sooner than the spacing
/// in moves. Where they fall never changes the stock, and a jump from them
/// gives the stock at any move as running up to it does.
#[test]
fn req_sim_04_req_nfr_06_checkpoints_spaced_by_replay_time_replay_any_move() {
    use std::time::Duration;
    let m = machine();
    let profile = ball(4.0);
    let rough = turning_poses(&m, &Cyl(11.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let finish = turning_poses(&m, &Cyl(10.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let g1 = group("rough", &rough, MoveKind::Cutting);
    let g2 = group("finish", &finish, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let cancel = CancelToken::new();
    let ctx = JobContext::new(&cancel, &NoProgress);
    let groups = [(&g1, &profile), (&g2, &profile)];
    let run_both = |sim: &mut Simulator| {
        for g in [&g1, &g2] {
            sim.run_group(g, &profile, &ctx).unwrap();
        }
    };
    let mut plain = Simulator::without_checkpoints(make(), &m);
    run_both(&mut plain);
    let mut by_moves = Simulator::new(make(), &m, Some(30));
    run_both(&mut by_moves);
    // No wait: spaced by moves alone, exactly as without a replay time.
    let mut no_wait = Simulator::new(make(), &m, Some(30)).with_checkpoint_replay(Duration::ZERO);
    run_both(&mut no_wait);
    assert_eq!(no_wait.checkpoints(), by_moves.checkpoints());
    // A replay time longer than the whole run: only the start and the end
    // of each group, whatever the spacing in moves.
    let mut long =
        Simulator::new(make(), &m, Some(1)).with_checkpoint_replay(Duration::from_secs(3_600));
    run_both(&mut long);
    let places: Vec<_> = long
        .checkpoints()
        .iter()
        .map(|c| (c.group, c.moves))
        .collect();
    assert_eq!(places, [(0, 0), (1, 0), (2, 0)]);
    // A replay time set on a simulator in use, measured as it runs: every
    // gap between checkpoints inside a group is at least the spacing in
    // moves, and there are no more than the run's time allows.
    let mut timed = Simulator::new(make(), &m, Some(5));
    timed.set_checkpoint_replay(Some(Duration::from_millis(2)));
    let started = std::time::Instant::now();
    run_both(&mut timed);
    let took = started.elapsed();
    let inside: Vec<_> = timed.checkpoints().iter().filter(|c| c.moves > 0).collect();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let most = (took.as_secs_f64() / 0.002).ceil() as usize + 2;
    assert!(inside.len() <= most, "{} > {most}", inside.len());
    for pair in timed.checkpoints().windows(2) {
        if pair[1].moves > 0 && pair[0].group == pair[1].group {
            assert!(pair[1].moves - pair[0].moves >= 5, "{pair:?}");
        }
    }
    // The same stock with any of them, and the same stock at any move.
    for sim in [&by_moves, &no_wait, &long, &timed] {
        assert_eq!(sim.stock().state_hash(), plain.stock().state_hash());
    }
    for (g, moves) in [(0, 0), (0, 33), (0, 77), (1, 0), (1, 1), (1, 120), (1, 211)] {
        let expected = by_moves
            .stock_at(g, moves, &groups, &ctx)
            .unwrap()
            .state_hash();
        for sim in [&long, &timed] {
            let got = sim.stock_at(g, moves, &groups, &ctx).unwrap();
            assert_eq!(got.state_hash(), expected, "group {g}, move {moves}");
        }
    }
    // Back to moves alone.
    let mut again =
        Simulator::new(make(), &m, Some(30)).with_checkpoint_replay(Duration::from_secs(3_600));
    again.set_checkpoint_replay(None);
    run_both(&mut again);
    assert_eq!(again.checkpoints(), by_moves.checkpoints());
}

#[test]
fn req_nfr_07_req_sim_04_checkpoints_never_pass_their_memory_budget() {
    let m = machine();
    let profile = ball(4.0);
    let rough = turning_poses(&m, &Cyl(11.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let finish = turning_poses(&m, &Cyl(10.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let g1 = group("rough", &rough, MoveKind::Cutting);
    let g2 = group("finish", &finish, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let cancel = CancelToken::new();
    let ctx = JobContext::new(&cancel, &NoProgress);
    let groups = [(&g1, &profile), (&g2, &profile)];
    let held = |sim: &Simulator| -> usize {
        sim.checkpoints()
            .iter()
            .map(|c| c.stock.memory_bytes())
            .sum()
    };
    let mut free = Simulator::new(make(), &m, Some(20));
    free.run_group(&g1, &profile, &ctx).unwrap();
    free.run_group(&g2, &profile, &ctx).unwrap();
    let all = free.checkpoints().len();
    assert!(all > 6, "{all}");
    // A budget for about a third of them: never passed, at the copies' real
    // sizes, the start always kept, and the stock at every point the same.
    let budget = held(&free) / 3;
    let mut tight = Simulator::new(make(), &m, Some(20)).with_checkpoint_budget(budget);
    tight.run_group(&g1, &profile, &ctx).unwrap();
    tight.run_group(&g2, &profile, &ctx).unwrap();
    assert!(held(&tight) <= budget, "{} > {budget}", held(&tight));
    assert!(tight.checkpoints().len() < all && tight.checkpoints().len() > 1);
    assert_eq!(
        (tight.checkpoints()[0].group, tight.checkpoints()[0].moves),
        (0, 0)
    );
    assert_eq!(tight.stock().state_hash(), free.stock().state_hash());
    for (g, moves) in [(0, 0), (0, 57), (1, 0), (1, 101), (1, g2.segments.len())] {
        assert_eq!(
            tight
                .stock_at(g, moves, &groups, &ctx)
                .unwrap()
                .state_hash(),
            free.stock_at(g, moves, &groups, &ctx).unwrap().state_hash(),
            "group {g}, move {moves}"
        );
    }
    // A budget that holds them all keeps them all.
    let mut roomy = Simulator::new(make(), &m, Some(20)).with_checkpoint_budget(usize::MAX);
    roomy.run_group(&g1, &profile, &ctx).unwrap();
    roomy.run_group(&g2, &profile, &ctx).unwrap();
    assert_eq!(roomy.checkpoints(), free.checkpoints());
}

#[test]
fn req_sim_06_jumping_to_a_move_matches_running_up_to_it() {
    let m = machine();
    let profile = ball(4.0);
    let rough = turning_poses(&m, &Cyl(11.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let finish = turning_poses(&m, &Cyl(10.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let g1 = group("rough", &rough, MoveKind::Cutting);
    let g2 = group("finish", &finish, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let cancel = CancelToken::new();
    let ctx = JobContext::new(&cancel, &NoProgress);
    let mut sim = Simulator::new(make(), &m, Some(100));
    sim.run_group(&g1, &profile, &ctx).unwrap();
    sim.run_group(&g2, &profile, &ctx).unwrap();
    assert!(sim.checkpoints().len() > 3);
    let groups = [(&g1, &profile), (&g2, &profile)];
    for (group_index, moves) in [(0, 0), (0, 150), (1, 0), (1, 37), (1, 250)] {
        let jumped = sim.stock_at(group_index, moves, &groups, &ctx).unwrap();
        // The same moves run from the start.
        let mut direct = Simulator::new(make(), &m, None);
        if group_index == 1 {
            direct.run_group(&g1, &profile, &ctx).unwrap();
        }
        let g = if group_index == 0 { &g1 } else { &g2 };
        let mut partial = g.clone();
        partial.segments.truncate(moves);
        direct.run_group(&partial, &profile, &ctx).unwrap();
        assert_eq!(
            jumped.state_hash(),
            direct.stock().state_hash(),
            "group {group_index}, move {moves}"
        );
    }
}

#[test]
fn req_sim_07_finer_resolution_lowers_the_error_and_costs_more() {
    let case = &turned_cases()[1];
    assert_eq!(SimulationSettings::default().cell, Millimetres(0.1));
    let mut rows = Vec::new();
    for cell in [0.2, 0.1, 0.05] {
        let start = std::time::Instant::now();
        let (err, bound, radial, bytes, poses) = turn(case, cell, 0.5, 2.0);
        let secs = start.elapsed().as_secs_f64();
        println!(
            "cell {cell}: volume error {err:+.3} (bound {bound:.3}), radial {radial:.4} mm, \
             {:.1} MB, {poses} poses, {secs:.2} s",
            bytes as f64 / 1e6
        );
        rows.push((cell, radial, bytes, poses));
    }
    for w in rows.windows(2) {
        let (coarse, fine) = (w[0], w[1]);
        assert!(
            fine.1 < coarse.1,
            "radial error must fall: {coarse:?} -> {fine:?}"
        );
        assert!(
            fine.2 > coarse.2,
            "memory must grow: {coarse:?} -> {fine:?}"
        );
        assert!(fine.3 > coarse.3, "poses must grow: {coarse:?} -> {fine:?}");
    }
}

#[test]
fn req_sim_03_req_sim_05_finest_setting_is_within_two_hundredths_against_a_brute_force_run() {
    // Slice 7 item 7 and OI-100: a short zone at the finest supported cell,
    // against the closed form and against the default cell.
    let case = TurnedCase {
        name: "cone",
        part: Box::new(ConeT(8.0, 0.25)),
        zone: (-4.0, 4.0),
    };
    let fine = openchuck_types::simulation::FINEST_CELL;
    let (err_f, bound_f, radial_f, bytes_f, _) = turn(&case, fine, 0.25, 1.0);
    let (err_d, bound_d, radial_d, _, _) = turn(&case, 0.1, 0.25, 1.0);
    println!(
        "cell {fine}: volume error {err_f:+.3} (bound {bound_f:.3}), radial {radial_f:.4} mm, \
         {:.1} MB; cell 0.1: {err_d:+.3} (bound {bound_d:.3}), radial {radial_d:.4}",
        bytes_f as f64 / 1e6
    );
    assert!(radial_f <= 0.02, "finest cell radial error {radial_f}");
    assert!(err_f.abs() <= bound_f);
    // The default run agrees with the brute-force one within its own cell.
    assert!((err_d - err_f).abs() <= bound_d);
}

fn determinism_job() -> Vec<u8> {
    let m = machine();
    let profile = ball(4.0);
    let v = tool(
        ToolShape::VBit {
            included_angle: Degrees(60.0),
            tip_diameter: Millimetres(0.0),
        },
        4.0,
    )
    .profile()
    .unwrap();
    let a = turning_poses(&m, &ConeT(9.0, 0.2), 2.0, (-5.0, 5.0), 0.5, 4.0);
    let b = turning_poses(&m, &Cyl(9.5), 2.0, (-3.0, 3.0), 1.0, 6.0);
    let g1 = group("a", &a, MoveKind::Cutting);
    let g2 = group("b", &b, MoveKind::Cutting);
    let stock = DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.1).unwrap();
    let (sim, results) = run(stock, &[(&g1, &profile), (&g2, &v)]);
    let mut out = sim.stock().state_hash().to_le_bytes().to_vec();
    for r in results {
        out.extend(r.removed_volume.to_bits().to_le_bytes());
        out.extend((r.poses as u64).to_le_bytes());
    }
    let d = compare(
        sim.stock(),
        &Cylinder {
            radius: 9.0,
            length: 10.0,
        }
        .mesh(41, 90),
        &DeviationOptions::for_cell(0.1),
    )
    .unwrap();
    for p in d.points {
        out.extend(p.value.to_bits().to_le_bytes());
    }
    let mesh = stock_mesh(sim.stock());
    out.extend((mesh.triangles.len() as u64).to_le_bytes());
    out
}

#[test]
fn req_nfr_06_simulation_is_identical_at_1_2_and_n_threads() {
    openchuck_testkit::determinism::check(determinism_job).unwrap();
}

#[derive(Default)]
struct Recorder(Mutex<Vec<Progress>>);
impl ProgressSink for Recorder {
    fn report(&self, progress: Progress) {
        self.0.lock().unwrap().push(progress);
    }
}

/// The cut-part bar's loading fill (decision record 0322) reads a jump's
/// progress: one total, the moves to replay across every group, counted up
/// without going back, ending at the total.
#[test]
fn req_ui_09_req_sim_04_a_jump_reports_its_replay_as_one_total() {
    let m = machine();
    let profile = ball(4.0);
    let rough = turning_poses(&m, &Cyl(11.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let finish = turning_poses(&m, &Cyl(10.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let g1 = group("rough", &rough, MoveKind::Cutting);
    let g2 = group("finish", &finish, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let cancel = CancelToken::new();
    let quiet = JobContext::new(&cancel, &NoProgress);
    // Only the start is kept, so the jump replays the first group whole and
    // 37 moves of the second.
    let mut sim = Simulator::new(make(), &m, None).with_checkpoint_budget(0);
    sim.run_group(&g1, &profile, &quiet).unwrap();
    sim.run_group(&g2, &profile, &quiet).unwrap();
    assert_eq!(sim.checkpoints().len(), 1);
    let groups = [(&g1, &profile), (&g2, &profile)];
    let recorder = Recorder(Mutex::new(Vec::new()));
    let ctx = JobContext::new(&cancel, &recorder);
    sim.stock_at(1, 37, &groups, &ctx).unwrap();
    let reports = recorder.0.into_inner().unwrap();
    let total = (g1.segments.len() + 37) as u64;
    // A report at least every 256 moves, besides those after each batch.
    assert!(reports.len() as u64 >= total / 256, "{}", reports.len());
    assert!(
        reports.iter().all(|p| p.total == Some(total)),
        "{reports:?}"
    );
    assert!(reports.windows(2).all(|w| w[0].done <= w[1].done));
    assert_eq!(reports.last().map(|p| p.done), Some(total));
}

#[test]
fn req_nfr_04_simulation_reports_progress_and_can_be_cancelled() {
    let m = machine();
    let profile = ball(4.0);
    let poses = turning_poses(&m, &Cyl(10.0), 2.0, (-8.0, 8.0), 0.25, 1.0);
    let g = group("op", &poses, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let recorder = Recorder::default();
    let cancel = CancelToken::new();
    let ctx = JobContext::new(&cancel, &recorder);
    let mut sim = Simulator::new(make(), &m, None);
    let result = sim.run_group(&g, &profile, &ctx).unwrap();
    let reports = recorder.0.lock().unwrap();
    // At least one report per batch of poses, never going backwards.
    assert!(reports.len() > result.poses / openchuck_sim::BATCH_POSES);
    assert!(reports.windows(2).all(|w| w[0].done <= w[1].done));
    let last = reports.last().unwrap();
    assert_eq!(last.done, g.segments.len() as u64);
    assert_eq!(last.total, Some(g.segments.len() as u64));
    drop(reports);

    let cancelled = CancelToken::new();
    cancelled.cancel();
    let ctx = JobContext::new(&cancelled, &NoProgress);
    let mut sim = Simulator::new(make(), &m, None);
    assert_eq!(sim.run_group(&g, &profile, &ctx), Err(Error::Cancelled));
}

/// A batch of poses can take over a second to cut, so the cut watches the
/// cancel flag itself instead of waiting for the end of the batch, and so
/// does the comparison with the part (UI-09, NFR-04).
#[test]
#[allow(clippy::float_cmp)] // the same code path must give the same bits
fn req_nfr_04_cutting_and_comparing_stop_when_cancelled() {
    let profile = ball(4.0);
    let tool = ToolSolid::new(&profile);
    let poses: Vec<Pose> = (0..256)
        .map(|i| Pose {
            tip: Point3::new(-10.0 + i as f64 * 0.08, 0.0, 0.0),
            axis: Vec3::new(0.0, 0.0, 1.0),
        })
        .collect();
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();

    // Not cancelled, it cuts exactly as `cut` does.
    let free = CancelToken::new();
    let (mut watched, mut plain) = (make(), make());
    let removed = watched.cut_cancellable(&tool, &poses, &free).unwrap();
    assert!(removed > 0.0);
    assert_eq!(removed, plain.cut(&tool, &poses));
    assert_eq!(watched.volume(), plain.volume());

    // Cancelled before it starts, it gives up at once and cuts nothing.
    let cancelled = CancelToken::new();
    cancelled.cancel();
    let mut stopped = make();
    assert_eq!(
        stopped.cut_cancellable(&tool, &poses, &cancelled),
        Err(Error::Cancelled)
    );
    assert_eq!(stopped.volume(), make().volume());

    // The comparison with the part stops too.
    let target = Cylinder {
        radius: 10.0,
        length: 16.0,
    };
    let mesh = target.mesh(41, 60);
    let options = DeviationOptions::for_cell(0.2);
    let ctx = JobContext::new(&cancelled, &NoProgress);
    assert_eq!(
        compare_cancellable(&watched, &mesh, &options, &ctx),
        Err(Error::Cancelled)
    );
    let ctx = JobContext::new(&free, &NoProgress);
    assert_eq!(
        compare_cancellable(&watched, &mesh, &options, &ctx).unwrap(),
        compare(&watched, &mesh, &options).unwrap()
    );
}

#[test]
fn req_sim_03_a_rapid_through_the_stock_is_reported() {
    let m = machine();
    let profile = ball(4.0);
    let mut g = group(
        "op",
        &[
            turned_pose(&m, -20.0, 20.0, 0.0),
            turned_pose(&m, -20.0, 9.0, 0.0),
        ],
        MoveKind::Rapid,
    );
    // A rapid along X through the stock at radius 9.
    g.segments
        .push(segment(MoveKind::Rapid, turned_pose(&m, 20.0, 9.0, 0.0)));
    let stock = DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let (_, results) = run(stock, &[(&g, &profile)]);
    let cuts = &results[0].rapid_cuts;
    assert_eq!(cuts.len(), 1, "{cuts:?}");
    assert_eq!(cuts[0].segment, 1);
    assert!(cuts[0].volume > 1.0);
}

/// A rapid along X over the 30 mm stock with the tip `height` above the
/// axis, simulated at `cell`: its rapid cuts.
fn rapid_at(height: f64, cell: f64) -> Vec<openchuck_sim::RapidCut> {
    let m = machine();
    let profile = ball(4.0);
    let mut g = group(
        "op",
        &[
            turned_pose(&m, -20.0, 20.0, 0.0),
            turned_pose(&m, -20.0, height, 0.0),
        ],
        MoveKind::Rapid,
    );
    g.segments
        .push(segment(MoveKind::Rapid, turned_pose(&m, 20.0, height, 0.0)));
    let stock = DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, cell).unwrap();
    let (_, results) = run(stock, &[(&g, &profile)]);
    results[0].rapid_cuts.clone()
}

#[test]
fn req_sim_03_req_sim_07_a_rapid_no_deeper_than_one_cell_is_within_the_resolution() {
    // Decision record 0661, option C (issue #801): each rapid cut carries how
    // deep it went into the stock along any column. A rapid grazing the
    // stock by 0.03 mm at the 0.2 mm cell is within the resolution; one
    // 0.4 mm deep is not.
    let shallow = rapid_at(14.97, 0.2);
    assert_eq!(shallow.len(), 1, "{shallow:?}");
    let cut = &shallow[0];
    assert!(cut.depth > 0.0 && cut.depth <= 0.03 + 1e-6, "{cut:?}");
    assert!((cut.cell - 0.2).abs() < 1e-12, "{cut:?}");
    assert!(!cut.deeper_than_cell(), "{cut:?}");
    let deep = rapid_at(14.6, 0.2);
    assert_eq!(deep.len(), 1, "{deep:?}");
    let cut = &deep[0];
    assert!((cut.depth - 0.4).abs() < 0.01, "{cut:?}");
    assert!(cut.deeper_than_cell(), "{cut:?}");
}

#[test]
fn req_sim_03_req_sim_07_a_finer_cell_gives_a_finer_threshold() {
    // 0.15 mm into the stock: within a 0.2 mm cell, beyond a 0.1 mm one.
    let coarse = rapid_at(14.85, 0.2);
    let fine = rapid_at(14.85, 0.1);
    assert_eq!(coarse.len(), 1, "{coarse:?}");
    assert_eq!(fine.len(), 1, "{fine:?}");
    assert!(!coarse[0].deeper_than_cell(), "{:?}", coarse[0]);
    assert!(fine[0].deeper_than_cell(), "{:?}", fine[0]);
    assert!((fine[0].depth - 0.15).abs() < 0.01, "{:?}", fine[0]);
}

#[test]
fn req_sim_03_req_sim_07_a_rapid_in_the_clear_cuts_nothing() {
    // Issue #846 item 4: a rapid that misses the stock is no rapid cut. The
    // deepest tally is made only for rows the rapid cuts, so this one makes
    // none and reports nothing.
    assert!(rapid_at(15.5, 0.2).is_empty());
}

#[test]
fn req_sim_03_line_spans_follow_the_tool_tilt() {
    // A cross-check of the span solver against the closed form for a ball
    // whose axis is tilted: a line through the ball's centre crosses it over
    // one diameter.
    let solid = ToolSolid::new(&ball(4.0));
    // In the tool frame the centre is at (0, 0, 2); a line through it along
    // (sin 30, 0, cos 30) from below.
    let (s, c) = 30f64.to_radians().sin_cos();
    let o = [-10.0 * s, 0.0, 2.0 - 10.0 * c];
    let spans = cut_spans(&solid, o, [s, 0.0, c], -50.0, 50.0, 0.1);
    let span = spans.as_slice()[0];
    // Enters the ball at 10 - 2; leaves through the cylinder side (r = 2) at
    // 10 + 2 / sin 30 = 14, below the flute top.
    assert!((span.0 - 8.0).abs() < 1e-6, "{span:?}");
    assert!((span.1 - 14.0).abs() < 1e-6, "{span:?}");
}

#[test]
fn req_sim_06_a_simulator_without_checkpoints_keeps_no_copies() {
    let m = machine();
    let profile = ball(4.0);
    let poses = turning_poses(&m, &Cyl(10.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let g = group("op", &poses, MoveKind::Cutting);
    let make = || DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let cancel = CancelToken::new();
    let ctx = JobContext::new(&cancel, &NoProgress);
    let mut lean = Simulator::without_checkpoints(make(), &m);
    lean.run_group(&g, &profile, &ctx).unwrap();
    lean.run_group(&g, &profile, &ctx).unwrap();
    assert!(lean.checkpoints().is_empty());
    assert!(lean.stock_at(0, 1, &[(&g, &profile)], &ctx).is_err());
    let (full, _) = run(make(), &[(&g, &profile), (&g, &profile)]);
    assert_eq!(full.checkpoints().len(), 3);
    assert_eq!(lean.into_stock().state_hash(), full.stock().state_hash());
}

#[test]
fn req_nfr_06_a_shrunk_stock_holds_the_same_material_and_memory_as_a_copy() {
    // The memory a stock reports follows its vectors' capacities, so the
    // same stock reached by cutting or by copying a cut one (the pipeline
    // cache, decision record 0190) reports the same only once shrunk.
    let m = machine();
    let profile = ball(4.0);
    let poses = turning_poses(&m, &Cyl(10.0), 2.0, (-4.0, 4.0), 1.0, 10.0);
    let g = group("op", &poses, MoveKind::Cutting);
    let stock = DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let (sim, _) = run(stock, &[(&g, &profile)]);
    let mut cut = sim.into_stock();
    let copy = cut.clone();
    let before = cut.state_hash();
    cut.shrink_to_fit();
    assert_eq!(cut.state_hash(), before);
    assert_eq!(cut, copy);
    assert_eq!(cut.memory_bytes(), copy.memory_bytes());
    let mut again = copy.clone();
    again.shrink_to_fit();
    assert_eq!(again.memory_bytes(), copy.memory_bytes());
}

/// The stock's extent is kept between rays (issue #252: every slanted ray
/// read every column for it), so it must follow every cut: a cut that takes
/// the top off lowers it, and a copy made before the cut keeps its own.
#[test]
fn req_sim_03_the_stock_extent_follows_each_cut() {
    let profile = ball(4.0);
    let tool = ToolSolid::new(&profile);
    let mut stock = DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap();
    let before = stock.bounds();
    assert!((before.max.z - 15.0).abs() < 0.2, "{before:?}");
    let copy = stock.clone();
    // A ball 2 mm deep across the whole top, in rows 1 mm apart.
    let poses: Vec<Pose> = (0..=30)
        .flat_map(|j| {
            (0..=180).map(move |i| Pose {
                tip: Point3::new(-12.0 + f64::from(i) * 0.2, -15.0 + f64::from(j), 13.0),
                axis: Vec3::new(0.0, 0.0, 1.0),
            })
        })
        .collect();
    // A slanted ray asks for the extent, as an entry move's rays do.
    let slant = UnitVec3::new(Vec3::new(0.3, 0.0, -1.0)).unwrap();
    assert!(
        stock
            .first_material(Point3::new(0.0, 0.0, 40.0), slant.get(), 60.0)
            .is_some()
    );
    stock.cut(&tool, &poses);
    let after = stock.bounds();
    assert!(after.max.z < 13.0 + 0.2, "{after:?}");
    assert!(after.max.z > 13.0 - 0.2, "{after:?}");
    assert_eq!(copy.bounds(), before);
    // Equal stocks compare equal whether or not the extent was asked for.
    assert_eq!(
        copy,
        DexelStock::from_stock(&cylinder_stock(30.0, -12.0, 24.0), None, 0.2).unwrap()
    );
}

/// What each sample lies on decides whether it counts (SIM-05, OP-21,
/// SET-09; decision record 0194): a sample inside the finished part (under a
/// tab) never counts, one on a held region or tab counts only where it is
/// overcut, and one on the part always counts, right up to the others.
#[test]
fn req_sim_05_req_op_21_req_set_09_only_the_samples_that_count_make_the_figures() {
    let stock = DexelStock::from_stock(&cylinder_stock(20.0, 0.0, 30.0), None, 0.2).unwrap();
    let options = DeviationOptions::for_cell(0.2);
    let never = CancelToken::new();
    let context = JobContext::new(&never, &NoProgress);
    // Below X 10 inside, from 10 to 15 a held region's or tab's face, from
    // 15 the part.
    let on = |_: usize, p: Point3, _: Vec3| {
        if p.x < 10.0 {
            SampleOn::Inside
        } else if p.x < 15.0 {
            SampleOn::Workholding
        } else {
            SampleOn::Part
        }
    };

    // A target inside the stock: material left everywhere, more of it to
    // the left of X 10 (the radius there is smaller).
    let left =
        openchuck_testkit::parts::revolve(&[(1.0, 4.0), (10.0, 4.0), (10.0, 8.0), (29.0, 8.0)], 48);
    let d = compare_classified(&stock, &left, &options, &on, &context).unwrap();
    let worst = d.worst_remaining.unwrap();
    assert_eq!(worst.on, SampleOn::Part, "{worst:?}");
    assert!(worst.value < 2.5, "{worst:?}");
    assert!(
        d.points
            .iter()
            .any(|p| p.on == SampleOn::Inside && p.value > 3.0 - 1e-9)
    );
    assert!(
        d.points
            .iter()
            .any(|p| p.on == SampleOn::Workholding && p.value > 1.0)
    );
    let counted = d.points.iter().filter(|p| p.counts()).count();
    assert_eq!(d.leftover(0.0, 0.1).samples, counted);
    assert!(counted > 0 && counted < d.points.len());
    // A triangle wholly inside takes no colour.
    let values = triangle_values(&d, &left, options.spacing).unwrap();
    let mut inside = 0;
    for (t, v) in values.iter().enumerate() {
        if let Some([a, b, c]) = left.triangle(t)
            && [a, b, c].iter().all(|p| p.x < 9.0)
            && a != b
        {
            inside += 1;
            assert_eq!(*v, None, "triangle {t}");
        }
    }
    assert!(inside > 0);

    // A target outside the stock: overcut everywhere. The overcut on the
    // workholding counts (a cut into it), the one inside does not.
    let over = openchuck_testkit::parts::revolve(&[(1.0, 11.0), (29.0, 11.0)], 48);
    let d = compare_classified(&stock, &over, &options, &on, &context).unwrap();
    let expected = d
        .points
        .iter()
        .filter(|p| p.on != SampleOn::Inside && -p.value > options.overcut_limit)
        .count();
    assert!(
        d.points
            .iter()
            .any(|p| p.on == SampleOn::Workholding && p.value < -0.5)
    );
    assert_eq!(d.overcut_count, expected);
    assert!(
        d.points
            .iter()
            .any(|p| p.on == SampleOn::Inside && p.value < -0.5)
    );
    assert!(
        expected
            < d.points
                .iter()
                .filter(|p| -p.value > options.overcut_limit)
                .count()
    );

    // With every sample on the part, it is the comparison as it was.
    let plain = compare_cancellable(&stock, &over, &options, &context).unwrap();
    assert!(
        plain
            .points
            .iter()
            .all(|p| p.on == SampleOn::Part && p.counts())
    );
}

/// A flat end slotting a box along X at a known depth, in moves of 1 mm
/// taking 0.1 s each (600 mm/min), from outside the box to past its end.
fn slot(
    depth: f64,
    diameter: f64,
) -> (
    DexelStock,
    ToolpathGroup,
    openchuck_types::tool::RevolvedProfile,
) {
    let profile = tool(ToolShape::FlatEnd, diameter).profile().unwrap();
    let stock = Stock::Box {
        bounds: Aabb {
            min: Point3::new(0.0, -8.0, -10.0),
            max: Point3::new(30.0, 8.0, 0.0),
        },
    };
    let stock = DexelStock::from_stock(&stock, None, 0.1).unwrap();
    let at = |x: f64| openchuck_types::ir::ToolPose {
        tip: Point3::new(x, 0.0, -depth),
        axis: UnitVec3::Z,
        a: Degrees(0.0),
    };
    let poses: Vec<_> = (-5..=35).map(|x| at(f64::from(x))).collect();
    let mut g = group("slot", &poses, MoveKind::Cutting);
    for s in &mut g.segments {
        s.duration = openchuck_types::units::Seconds(0.1);
    }
    (stock, g, profile)
}

#[test]
fn req_sim_16_a_slot_gives_its_cut_section_engaged_length_and_rate() {
    // A 6 mm flat end slotting 2 mm deep: 12 mm² per millimetre of travel,
    // 2 mm of the edge in the material, 7200 mm³/min at 600 mm/min.
    let (depth, diameter) = (2.0, 6.0);
    let (stock, g, profile) = slot(depth, diameter);
    let (_, results) = run(stock, &[(&g, &profile)]);
    let load = &results[0].load;
    assert_eq!(load.moves.len(), g.segments.len());
    assert!((load.diameter - diameter).abs() < 1e-9);
    let summary = load.summarise(&g, 13.0);
    let cell = 0.1;
    // One cell of error over the slot's outline (both walls and the floor).
    let bound = (diameter + 2.0 * depth) * cell;
    let heaviest = summary.heaviest.unwrap();
    println!(
        "section {:.4} mm2, engaged {:.4} mm, rate {:?}",
        heaviest.section, heaviest.engaged, heaviest.rate
    );
    assert!(
        (heaviest.section - depth * diameter).abs() <= bound,
        "{heaviest:?}"
    );
    assert!((heaviest.engaged - depth).abs() <= cell, "{heaviest:?}");
    let rate = heaviest.rate.unwrap();
    assert!(
        (rate - depth * diameter * 600.0).abs() <= bound * 600.0,
        "{rate}"
    );
    assert_eq!(summary.over, 0, "under a limit above the slot's section");
    let tight = load.summarise(&g, 10.0);
    assert!(
        tight.over >= 25,
        "the slot inside the box passes 10 mm²: {}",
        tight.over
    );
    // The average over the cutting time is the slot's rate: the moves in
    // air before and after the box are left out.
    let average = summary.average_rate().unwrap();
    assert!(
        (average - depth * diameter * 600.0).abs() <= bound * 600.0 + 400.0,
        "{average}"
    );
    // The material removed by the moves is the material the stock lost.
    assert!((summary.removed - results[0].removed_volume).abs() < 1e-6 * summary.removed);
}

#[test]
fn req_sim_16_a_groove_turned_near_the_axis_measures_its_width_times_depth() {
    // Decision record 0698, the owner's ruling B on Q-TL2A-2 (TL-1c): a
    // 3 mm flat end held with its tip 2 mm from the rotary axis cuts a
    // groove 10 mm deep as the part turns. The cut section is measured at
    // the middle of the engaged flute, so it is the groove's cross-section,
    // 3 x 10 = 30 mm², not the 105 mm² per millimetre of the tip's travel
    // that the material 2 to 12 mm from the axis gives.
    let m = machine();
    let profile = tool(ToolShape::FlatEnd, 3.0).profile().unwrap();
    let stock = DexelStock::from_stock(&cylinder_stock(24.0, 0.0, 30.0), None, 0.1).unwrap();
    let poses: Vec<_> = (0..=180)
        .map(|k| turned_pose(&m, 15.0, 2.0, 2.0 * f64::from(k)))
        .collect();
    let g = group("groove", &poses, MoveKind::Cutting);
    let (_, results) = run(stock, &[(&g, &profile)]);
    // Away from the start, where the first move also takes the tool's own
    // footprint: the middle half of the turn.
    let moves = &results[0].load.moves[45..135];
    let volume: f64 = moves.iter().map(|m| m.volume).sum();
    let swept: f64 = moves.iter().map(|m| m.swept).sum();
    let tip: f64 = moves.iter().map(|m| m.travel).sum();
    let section = volume / swept;
    println!(
        "groove: {section:.3} mm2 per mm swept, {:.3} per mm of the tip",
        volume / tip
    );
    assert!((section - 30.0).abs() <= 1.5, "{section}");
    assert!(
        volume / tip > 90.0,
        "the tip's measure is the one without bound"
    );
    // A stretch of the summary, past the start, is the same.
    let summary = results[0].load.summarise(&g, 31.5);
    assert!(summary.stretches > 100);
    assert!(
        summary.over < 20,
        "only the stretches at the start: {}",
        summary.over
    );
}

#[test]
fn req_sim_16_the_travel_swept_does_not_depend_on_where_the_poses_are_cut_in_batches() {
    // CodeRabbit on #1143: the middle of the flute's travel is carried from
    // one batch of poses to the next, so the same groove cut with a flush
    // every few moves sweeps the same travel, move by move.
    let m = machine();
    let profile = tool(ToolShape::FlatEnd, 3.0).profile().unwrap();
    let poses: Vec<_> = (0..=90)
        .map(|k| turned_pose(&m, 15.0, 2.0, 2.0 * f64::from(k)))
        .collect();
    let g = group("groove", &poses, MoveKind::Cutting);
    let swept = |every: Option<usize>| {
        let cancel = CancelToken::new();
        let ctx = JobContext::new(&cancel, &NoProgress);
        let stock = DexelStock::from_stock(&cylinder_stock(24.0, 0.0, 30.0), None, 0.1).unwrap();
        let mut sim = Simulator::new(stock, &m, None);
        sim.set_checkpoint_every(every);
        let result = sim.run_group(&g, &profile, &ctx).unwrap();
        result
            .load
            .moves
            .iter()
            .map(|m| m.swept)
            .collect::<Vec<f64>>()
    };
    let whole = swept(None);
    let flushed = swept(Some(7));
    assert_eq!(whole.len(), flushed.len());
    for (k, (a, b)) in whole.iter().zip(&flushed).enumerate() {
        assert!(
            (a - b).abs() <= 1e-9 * a.max(1.0),
            "move {k}: {a} against {b}"
        );
    }
}

#[test]
fn req_sim_16_a_rapid_between_cuts_adds_nothing_to_the_travel_swept() {
    // CodeRabbit on #1143: after a move that must not cut, the next cut
    // starts its travel afresh, so the rapids' distance is not counted as
    // the flute's travel in the material.
    let m = machine();
    let profile = tool(ToolShape::FlatEnd, 3.0).profile().unwrap();
    let stock = DexelStock::from_stock(&cylinder_stock(24.0, 0.0, 30.0), None, 0.1).unwrap();
    // A turn at X 10, then up out of the stock, across to X 20 and down
    // into it again, and a turn there.
    let start = turned_pose(&m, 10.0, 2.0, 0.0);
    let mut segments: Vec<_> = (1..=45)
        .map(|k| {
            segment(
                MoveKind::Cutting,
                turned_pose(&m, 10.0, 2.0, 2.0 * f64::from(k)),
            )
        })
        .collect();
    segments.push(segment(MoveKind::Rapid, turned_pose(&m, 10.0, 15.0, 90.0)));
    segments.push(segment(MoveKind::Rapid, turned_pose(&m, 20.0, 15.0, 90.0)));
    let down = segments.len();
    segments.push(segment(MoveKind::Cutting, turned_pose(&m, 20.0, 2.0, 90.0)));
    segments.extend((46..=90).map(|k| {
        segment(
            MoveKind::Cutting,
            turned_pose(&m, 20.0, 2.0, 2.0 * f64::from(k)),
        )
    }));
    let g = ToolpathGroup {
        segments,
        ..group("groove", &[start, start], MoveKind::Cutting)
    };
    let (_, results) = run(stock, &[(&g, &profile)]);
    let moves = &results[0].load.moves;
    assert_eq!(moves.len(), g.segments.len());
    let plunge = moves[down];
    assert!(plunge.volume > 0.0, "the plunge cuts");
    // The plunge goes straight down the tool axis: the middle of what it
    // cuts travels no further than the tip, never the 10 mm across.
    assert!(
        plunge.swept <= plunge.travel + 1e-6,
        "{} swept against {} of the tip",
        plunge.swept,
        plunge.travel
    );
}

#[test]
fn req_sim_16_req_nfr_06_the_tool_load_does_not_depend_on_the_thread_count() {
    let measure = |threads: usize| {
        let (stock, g, profile) = slot(1.5, 4.0);
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        pool.install(|| run(stock, &[(&g, &profile)]).1.remove(0).load)
    };
    let one = measure(1);
    let four = measure(4);
    assert_eq!(one, four);
}

#[test]
fn req_sim_03_req_sim_07_a_rapid_exactly_one_cell_deep_is_within_the_resolution() {
    // Issue #855 (decision record 0661, option C): the check is `depth >
    // cell`, so a rapid exactly one cell deep is within what the simulation
    // resolves (a note), and the next depth up is deeper (a warning).
    let cut = |depth: f64| openchuck_sim::RapidCut {
        segment: 1,
        volume: 0.0004,
        end: openchuck_types::geometry::Point3::ORIGIN,
        depth,
        cell: 0.2,
    };
    assert!(!cut(0.2).deeper_than_cell());
    assert!(cut(0.2_f64.next_up()).deeper_than_cell());
    assert!(!cut(0.2_f64.next_down()).deeper_than_cell());
}
