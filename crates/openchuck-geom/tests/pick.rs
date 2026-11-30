// SPDX-License-Identifier: AGPL-3.0-or-later
//! Ray-cast picking on meshes with known answers, and its time budget (UI-04;
//! verification plan sections 4.3 and 5; decision record 0036, OI-12). No
//! window is needed.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing,
    clippy::float_cmp
)]

use std::time::{Duration, Instant};

use openchuck_geom::pick::{EdgePicker, MeshPicker, PickTolerance};
use openchuck_testkit::calibration::{MARGIN, assert_time_budget};
use openchuck_testkit::parts::{Cylinder, RadialPart, Sphere, benchmark_model_1m};
use openchuck_testkit::picking::{
    rays_onto_the_rough_scan, rays_towards_the_axis, rough_scan_edges,
};
use openchuck_types::geometry::{Point3, Vec3};
use openchuck_types::mesh::TriangleMesh;

/// A closed 10 mm cube; faces are triangle pairs: bottom 0-1, top 2-3,
/// front (-y) 4-5, back (+y) 6-7, right (+x) 8-9, left (-x) 10-11.
fn cube() -> TriangleMesh {
    let v = |x: f64, y: f64, z: f64| Point3::new(x * 10.0, y * 10.0, z * 10.0);
    TriangleMesh {
        vertices: vec![
            v(0.0, 0.0, 0.0),
            v(1.0, 0.0, 0.0),
            v(1.0, 1.0, 0.0),
            v(0.0, 1.0, 0.0),
            v(0.0, 0.0, 1.0),
            v(1.0, 0.0, 1.0),
            v(1.0, 1.0, 1.0),
            v(0.0, 1.0, 1.0),
        ],
        triangles: vec![
            [0, 2, 1],
            [0, 3, 2],
            [4, 5, 6],
            [4, 6, 7],
            [0, 1, 5],
            [0, 5, 4],
            [2, 3, 7],
            [2, 7, 6],
            [1, 2, 6],
            [1, 6, 5],
            [0, 4, 7],
            [0, 7, 3],
        ],
    }
}

fn p(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn v(x: f64, y: f64, z: f64) -> Vec3 {
    Vec3 { x, y, z }
}

#[test]
fn req_ui_04_a_ray_picks_the_face_it_meets_from_each_side() {
    let picker = MeshPicker::new(&cube()).unwrap();
    // Aimed at a point of each face that is clear of the diagonal.
    let cases = [
        (p(2.0, 3.0, 20.0), v(0.0, 0.0, -1.0), [2, 3], 10.0),
        (p(2.0, 3.0, -20.0), v(0.0, 0.0, 1.0), [0, 1], 20.0),
        (p(3.0, -20.0, 7.0), v(0.0, 1.0, 0.0), [4, 5], 20.0),
        (p(3.0, 30.0, 7.0), v(0.0, -1.0, 0.0), [6, 7], 20.0),
        (p(30.0, 3.0, 7.0), v(-1.0, 0.0, 0.0), [8, 9], 20.0),
        (p(-20.0, 3.0, 7.0), v(1.0, 0.0, 0.0), [10, 11], 10.0 + 10.0),
    ];
    for (origin, direction, faces, distance) in cases {
        let hit = picker.pick(origin, direction).unwrap().unwrap();
        assert!(faces.contains(&hit.triangle), "{origin:?} hit {hit:?}");
        assert!((hit.distance - distance).abs() < 1e-9, "{hit:?}");
        let along = origin + direction * hit.distance;
        assert!(hit.point.distance(along) < 1e-9);
    }
}

#[test]
fn req_ui_04_a_ray_that_misses_or_points_away_picks_nothing() {
    let picker = MeshPicker::new(&cube()).unwrap();
    assert_eq!(
        picker.pick(p(50.0, 50.0, 20.0), v(0.0, 0.0, -1.0)).unwrap(),
        None
    );
    // Pointing away from the part.
    assert_eq!(
        picker.pick(p(5.0, 5.0, 20.0), v(0.0, 0.0, 1.0)).unwrap(),
        None
    );
}

#[test]
fn req_ui_04_the_nearest_surface_wins_and_a_ray_from_inside_meets_the_wall() {
    let picker = MeshPicker::new(&cube()).unwrap();
    // From above the first hit is the top face, not the bottom behind it.
    let hit = picker.pick(p(2.0, 3.0, 50.0), v(0.0, 0.0, -1.0)).unwrap();
    assert!([2, 3].contains(&hit.unwrap().triangle));
    // From inside the cube, looking up, it is the top face again.
    let inside = picker
        .pick(p(2.0, 3.0, 5.0), v(0.0, 0.0, 1.0))
        .unwrap()
        .unwrap();
    assert!([2, 3].contains(&inside.triangle));
    assert!((inside.distance - 5.0).abs() < 1e-9);
}

#[test]
fn req_ui_04_the_direction_need_not_be_a_unit_vector() {
    let picker = MeshPicker::new(&cube()).unwrap();
    let unit = picker.pick(p(2.0, 3.0, 20.0), v(0.0, 0.0, -1.0)).unwrap();
    let long = picker.pick(p(2.0, 3.0, 20.0), v(0.0, 0.0, -250.0)).unwrap();
    assert_eq!(unit, long);
    assert!((unit.unwrap().distance - 10.0).abs() < 1e-9);
}

#[test]
fn req_ui_04_a_ray_through_an_edge_gives_the_same_triangle_every_run() {
    let picker = MeshPicker::new(&cube()).unwrap();
    // Straight down the diagonal of the top face: two triangles share the line.
    let first = picker.pick(p(4.0, 4.0, 30.0), v(0.0, 0.0, -1.0)).unwrap();
    for _ in 0..20 {
        let again = MeshPicker::new(&cube())
            .unwrap()
            .pick(p(4.0, 4.0, 30.0), v(0.0, 0.0, -1.0))
            .unwrap();
        assert_eq!(first, again);
    }
    assert!([2, 3].contains(&first.unwrap().triangle));
}

#[test]
fn req_ui_04_bad_rays_and_meshes_are_errors_not_crashes() {
    let picker = MeshPicker::new(&cube()).unwrap();
    assert!(picker.pick(p(0.0, 0.0, 0.0), v(0.0, 0.0, 0.0)).is_err());
    assert!(
        picker
            .pick(p(f64::NAN, 0.0, 0.0), v(0.0, 0.0, 1.0))
            .is_err()
    );
    assert!(
        picker
            .pick(p(0.0, 0.0, 0.0), v(f64::INFINITY, 0.0, 1.0))
            .is_err()
    );
    let empty = TriangleMesh {
        vertices: vec![p(0.0, 0.0, 0.0)],
        triangles: Vec::new(),
    };
    assert!(MeshPicker::new(&empty).is_err());
    let bad_index = TriangleMesh {
        vertices: vec![p(0.0, 0.0, 0.0), p(1.0, 0.0, 0.0), p(0.0, 1.0, 0.0)],
        triangles: vec![[0, 1, 7]],
    };
    assert!(MeshPicker::new(&bad_index).is_err());
}

#[test]
fn req_ui_04_hits_lie_on_the_analytic_surface() {
    // A cylinder of radius 12.5 about X, 40 around: the facets lie inside the
    // true surface by at most r (1 - cos(pi / 40)), and a ray from above meets
    // them there.
    let cylinder = Cylinder {
        radius: 12.5,
        length: 80.0,
    };
    let mesh = cylinder.mesh(81, 40);
    let picker = MeshPicker::new(&mesh).unwrap();
    let sagitta = 12.5 * (1.0 - (std::f64::consts::PI / 40.0).cos());
    for i in 1..79 {
        let x = f64::from(i);
        let hit = picker
            .pick(p(x + 0.123, 0.0, 50.0), v(0.0, 0.0, -1.0))
            .unwrap()
            .unwrap();
        let radius = hit.point.y.hypot(hit.point.z);
        assert!(
            radius <= 12.5 + 1e-9 && radius >= 12.5 - sagitta - 1e-9,
            "{hit:?}"
        );
        // The hit is on the triangle it names.
        let [a, b, c] = mesh.triangle(hit.triangle as usize).unwrap();
        let n = (b - a).cross(c - a);
        let off = (hit.point - a).dot(n) / n.length();
        assert!(off.abs() < 1e-9, "{off}");
    }
    let sphere = Sphere { radius: 20.0 }.mesh(90, 180);
    let picker = MeshPicker::new(&sphere).unwrap();
    let hit = picker
        .pick(p(0.1, 0.2, 100.0), v(0.0, 0.0, -1.0))
        .unwrap()
        .unwrap();
    assert!((hit.point.z - 20.0).abs() < 0.05, "{hit:?}");
}

#[test]
fn req_ui_04_the_hierarchy_agrees_with_testing_every_triangle() {
    let mesh = Sphere { radius: 20.0 }.mesh(24, 48);
    let picker = MeshPicker::new(&mesh).unwrap();
    // A fixed grid of directions at the centre and from outside.
    let mut checked = 0;
    for i in 0..30 {
        for j in 0..30 {
            let a = f64::from(i) * 0.21 + 0.01;
            let b = f64::from(j) * 0.2 + 0.013;
            let d = v(a.sin() * b.cos(), a.sin() * b.sin(), a.cos());
            for origin in [p(0.0, 0.0, 0.0), p(60.0, 5.0, -3.0)] {
                let want = brute_force(&mesh, origin, d);
                let got = picker.pick(origin, d).unwrap();
                match (want, got) {
                    (None, None) => {}
                    (Some((_, distance)), Some(hit)) => {
                        assert!((distance - hit.distance).abs() < 1e-9);
                        checked += 1;
                    }
                    other => panic!("{origin:?} {d:?}: {other:?}"),
                }
            }
        }
    }
    assert!(checked > 600, "{checked}");
}

fn brute_force(mesh: &TriangleMesh, o: Point3, d: Vec3) -> Option<(usize, f64)> {
    let mut best: Option<(usize, f64)> = None;
    for i in 0..mesh.triangles.len() {
        let [a, b, c] = mesh.triangle(i)?;
        let e1 = b - a;
        let e2 = c - a;
        let pv = d.cross(e2);
        let det = e1.dot(pv);
        if det.abs() < 1e-300 {
            continue;
        }
        let s = o - a;
        let u = s.dot(pv) / det;
        let q = s.cross(e1);
        let w = d.dot(q) / det;
        if !(-1e-12..=1.0 + 1e-12).contains(&u) || w < -1e-12 || u + w > 1.0 + 1e-12 {
            continue;
        }
        let t = e2.dot(q) / det;
        if t >= 0.0 && best.is_none_or(|(_, bt)| t < bt) {
            best = Some((i, t));
        }
    }
    best
}

/// The pick budget (verification plan 4.3, decision record 0036): on a model
/// of one million triangles, a ray cast takes at most 1 ms at the 95th
/// percentile and building the hierarchy at most 2 s. Hosted CI runners are
/// noisy, so the limits are five times larger there (`CI` set); the strict
/// figures are checked locally and on the reference machines.
#[test]
fn req_ui_04_picking_a_million_triangles_stays_within_its_budget() {
    let relax = if std::env::var_os("CI").is_some() {
        5.0
    } else {
        1.0
    };
    let mesh = benchmark_model_1m();
    assert!(mesh.triangles.len() >= 1_000_000);

    let started = Instant::now();
    let picker = MeshPicker::new(&mesh).unwrap();
    let build = started.elapsed().as_secs_f64();
    assert_time_budget(
        "building the hierarchy",
        Duration::from_secs_f64(build),
        Duration::from_secs_f64(2.0 * relax),
    );

    // 1,024 rays on a fixed grid, from outside the part towards its axis.
    let mut times = Vec::with_capacity(1024);
    let mut hits = 0;
    for (origin, direction) in rays_towards_the_axis() {
        let t = Instant::now();
        let hit = picker.pick(origin, direction).unwrap();
        times.push(t.elapsed().as_secs_f64());
        if let Some(hit) = hit {
            hits += 1;
            let radius = hit.point.y.hypot(hit.point.z);
            assert!((radius - 25.0).abs() < 0.01, "{hit:?}");
        }
    }
    assert!(hits > 900, "{hits} of 1024 rays hit the part");
    times.sort_by(f64::total_cmp);
    let p95 = times[(times.len() * 95).div_ceil(100) - 1];
    eprintln!(
        "pick budget: build {build:.3} s, ray cast p95 {:.1} us over {} rays on {} triangles",
        p95 * 1e6,
        times.len(),
        mesh.triangles.len()
    );
    assert_time_budget(
        "p95 ray cast",
        Duration::from_secs_f64(p95),
        Duration::from_secs_f64(1e-3 * relax),
    );
}

/// The twelve edges of the 10 mm cube as two-point polylines, in a fixed
/// order: the four bottom edges, the four top edges, then the four verticals.
fn cube_edges() -> Vec<Vec<Point3>> {
    let v = |x: f64, y: f64, z: f64| Point3::new(x * 10.0, y * 10.0, z * 10.0);
    let square = |z: f64| {
        [
            v(0.0, 0.0, z),
            v(1.0, 0.0, z),
            v(1.0, 1.0, z),
            v(0.0, 1.0, z),
        ]
    };
    let mut lines = Vec::new();
    for z in [0.0, 1.0] {
        let s = square(z);
        for i in 0..4 {
            lines.push(vec![s[i], s[(i + 1) % 4]]);
        }
    }
    for (b, t) in square(0.0).into_iter().zip(square(1.0)) {
        lines.push(vec![b, t]);
    }
    lines
}

#[test]
fn req_ui_04_the_edge_nearest_the_ray_within_the_reach_is_picked() {
    let picker = EdgePicker::new(cube_edges()).unwrap();
    let down = Vec3::new(0.0, 0.0, -2.0);
    let reach = PickTolerance {
        base: 0.5,
        per_distance: 0.0,
    };
    // Straight down, 0.3 mm inside the top front edge (y = 0, z = 10).
    let hit = picker
        .pick(Point3::new(4.0, 0.3, 30.0), down, reach, f64::INFINITY)
        .unwrap()
        .unwrap();
    assert_eq!((hit.edge, hit.segment), (4, 0));
    assert!((hit.offset - 0.3).abs() < 1e-12, "{hit:?}");
    assert!((hit.distance - 20.0).abs() < 1e-12, "{hit:?}");
    assert!(hit.point.distance(Point3::new(4.0, 0.0, 10.0)) < 1e-12);

    // Too far from every edge: nothing.
    let miss = picker
        .pick(Point3::new(4.0, 0.7, 30.0), down, reach, f64::INFINITY)
        .unwrap();
    assert_eq!(miss, None);

    // Nearer the right edge than the front one at a corner: the right one.
    let hit = picker
        .pick(Point3::new(9.8, 0.4, 30.0), down, reach, f64::INFINITY)
        .unwrap()
        .unwrap();
    assert_eq!(hit.edge, 5, "{hit:?}");

    // Along X past the two front verticals: the nearer one wins the tie.
    // Stopping the ray at a surface hit leaves out what lies beyond it, so an
    // edge is never picked through the part.
    let side = Vec3::new(1.0, 0.0, 0.0);
    let low = Point3::new(-20.0, 0.2, 5.0);
    let hit = picker
        .pick(low, side, reach, f64::INFINITY)
        .unwrap()
        .unwrap();
    assert_eq!(hit.edge, 8, "the vertical at x = 0, y = 0: {hit:?}");
    let hit = picker.pick(low, side, reach, 19.0).unwrap();
    assert_eq!(hit, None);
}

#[test]
fn req_ui_04_the_reach_grows_with_distance_for_a_perspective_view() {
    let picker = EdgePicker::new(cube_edges()).unwrap();
    // 0.02 mm of reach per millimetre: 0.4 mm at the top edge 20 mm away.
    let cone = PickTolerance {
        base: 0.0,
        per_distance: 0.02,
    };
    let down = Vec3::new(0.0, 0.0, -1.0);
    assert!(
        picker
            .pick(Point3::new(4.0, 0.35, 30.0), down, cone, f64::INFINITY)
            .unwrap()
            .is_some()
    );
    // The same offset from 10 mm away is outside the 0.2 mm reach there (the
    // ray stops at the top face, so the bottom edge, where the reach is 0.4
    // mm, is not considered).
    assert!(
        picker
            .pick(Point3::new(4.0, 0.35, 20.0), down, cone, 10.0)
            .unwrap()
            .is_none()
    );
}

#[test]
fn req_nfr_07_a_bad_ray_tolerance_or_edge_is_an_error() {
    let picker = EdgePicker::new(cube_edges()).unwrap();
    let o = Point3::new(0.0, 0.0, 30.0);
    let d = Vec3::new(0.0, 0.0, -1.0);
    let ok = PickTolerance {
        base: 1.0,
        per_distance: 0.0,
    };
    for bad in [
        PickTolerance {
            base: 0.0,
            per_distance: 0.0,
        },
        PickTolerance {
            base: -1.0,
            per_distance: 0.0,
        },
        PickTolerance {
            base: f64::NAN,
            per_distance: 0.0,
        },
    ] {
        assert!(picker.pick(o, d, bad, f64::INFINITY).is_err(), "{bad:?}");
    }
    assert!(picker.pick(o, Vec3::new(0.0, 0.0, 0.0), ok, 1.0).is_err());
    assert!(picker.pick(o, d, ok, -1.0).is_err());
    assert!(EdgePicker::new(vec![vec![Point3::new(f64::NAN, 0.0, 0.0)]]).is_err());
    // A polyline of one point is kept but never picked.
    let lonely = EdgePicker::new(vec![vec![Point3::new(0.0, 0.0, 0.0)]]).unwrap();
    assert_eq!(lonely.pick(o, d, ok, f64::INFINITY).unwrap(), None);
}

/// The edge-pick budget (OI-243, decision record 0066 item 5; verification
/// plan 4.3): one pick against the drawn edges of a large part takes at most
/// 1 ms at the 95th percentile (1,024 rays on a fixed grid), the same figure
/// as the surface pick, and the picker is built in at most 2 s. Two parts:
/// the 1M-triangle benchmark model (only its rims are feature edges) and a
/// rough scan whose lattice of 720,000 edges are all feature edges, the
/// worst case the open item names. Hosted CI relaxes the limits five times,
/// as for the surface pick.
#[test]
fn req_ui_04_picking_edges_of_a_million_triangle_part_stays_within_its_budget() {
    let relax = if std::env::var_os("CI").is_some() {
        5.0
    } else {
        1.0
    };
    let reach = PickTolerance {
        base: 0.5,
        per_distance: 0.0,
    };

    // The benchmark model's feature edges, as the scene draws them.
    let mesh = benchmark_model_1m();
    let lines: Vec<Vec<Point3>> = openchuck_geom::display::feature_edges(&mesh, 30.0)
        .unwrap()
        .iter()
        .map(|[a, b]| vec![mesh.vertices[*a as usize], mesh.vertices[*b as usize]])
        .collect();
    edge_budget(
        "benchmark model",
        lines,
        rays_towards_the_axis(),
        reach,
        PickCheck::Time(relax),
    );

    // A rough scan whose 720,000 lattice edges all turn and are drawn.
    edge_budget(
        "rough scan",
        rough_scan_edges(),
        rays_onto_the_rough_scan(),
        reach,
        PickCheck::Work(rough_scan_work_limit()),
    );
}

#[allow(clippy::print_stderr)]
fn edge_budget(
    what: &str,
    lines: Vec<Vec<Point3>>,
    rays: Vec<(Point3, Vec3)>,
    reach: PickTolerance,
    check: PickCheck,
) {
    let count = lines.len();
    let started = Instant::now();
    let picker = EdgePicker::new(lines).unwrap();
    let build = started.elapsed().as_secs_f64();
    let relax = match check {
        PickCheck::Time(relax) => relax,
        PickCheck::Work(_) => 1.0,
    };
    assert_time_budget(
        &format!("{what}: building the edge hierarchy"),
        Duration::from_secs_f64(build),
        Duration::from_secs_f64(2.0 * relax),
    );
    let mut times = Vec::with_capacity(rays.len());
    let mut work = Vec::with_capacity(rays.len());
    let mut hits = 0;
    for (origin, direction) in &rays {
        let t = Instant::now();
        let (hit, done) = picker
            .pick_counted(*origin, *direction, reach, f64::INFINITY)
            .unwrap();
        times.push(t.elapsed().as_secs_f64());
        work.push(done.tests);
        hits += usize::from(hit.is_some());
    }
    times.sort_by(f64::total_cmp);
    work.sort_unstable();
    let p95 = times[(times.len() * 95).div_ceil(100) - 1];
    let p95_work = work[(work.len() * 95).div_ceil(100) - 1];
    eprintln!(
        "edge pick budget, {what}: {count} edges, build {build:.3} s, p95 {:.1} us ({p95_work} boxes and segments), max {:.1} us, {hits} of {} rays hit",
        p95 * 1e6,
        times[times.len() - 1] * 1e6,
        rays.len()
    );
    match check {
        PickCheck::Time(relax) => assert_time_budget(
            &format!("{what}: p95 edge pick"),
            Duration::from_secs_f64(p95),
            Duration::from_secs_f64(1e-3 * relax),
        ),
        PickCheck::Work(limit) => assert!(
            p95_work <= limit,
            "{what}: p95 edge pick tested {p95_work} boxes and segments, past {limit}"
        ),
    }
}

/// How a picking budget is checked (the owner's answers to the timing
/// question, 29 Nov 2026; decision record 0725).
#[derive(Debug, Clone, Copy)]
enum PickCheck {
    /// The time, with this relax factor (5 on hosted CI): the work of these
    /// picks cannot be counted, or is too little to stand for their time.
    Time(f64),
    /// The work of a pick at the 95th percentile, at most this many boxes and
    /// segments tested.
    Work(u64),
}

/// One box or segment tested by an edge pick on the rough scan, in
/// nanoseconds: the calibration of 29 Nov 2026 (`pick_calibration`, release,
/// the owner's reference machine, Windows 11 Home on an Intel Core i5-8265U:
/// 78.37 ns, 75.38 to 80.68 over five passes; the lane's 4-core container gave
/// 70.31 ns). The record lists both.
const NS_PER_EDGE_UNIT: f64 = 78.37;

/// The rough scan's work limit: the 1 ms budget (decision record 0066 item 5)
/// in units of [`NS_PER_EDGE_UNIT`], with the margin of 2: 6,379 boxes and
/// segments tested at the 95th percentile.
fn rough_scan_work_limit() -> u64 {
    (1e6 / NS_PER_EDGE_UNIT / MARGIN) as u64
}

/// Issue #700: the work a pick counts is the same on every run, for both
/// pickers, and a counted pick gives the same hit as a plain one, so a work
/// limit can stand for a time limit (the time per unit is calibrated in the
/// decision record).
#[test]
fn req_ui_04_req_nfr_06_a_pick_counts_the_same_work_every_time() {
    let mesh = Cylinder {
        radius: 25.0,
        length: 100.0,
    }
    .mesh(200, 400);
    let surface = MeshPicker::new(&mesh).unwrap();
    let again = MeshPicker::new(&mesh).unwrap();
    let edges = EdgePicker::new(rough_scan_edges()).unwrap();
    let reach = PickTolerance {
        base: 0.5,
        per_distance: 0.0,
    };
    for (origin, direction) in rays_towards_the_axis().into_iter().take(64) {
        let (hit, work) = surface.pick_counted(origin, direction).unwrap();
        assert!(work.tests > 0);
        assert_eq!(again.pick_counted(origin, direction).unwrap(), (hit, work));
        assert_eq!(surface.pick(origin, direction).unwrap(), hit);
    }
    for (origin, direction) in rays_onto_the_rough_scan().into_iter().take(64) {
        let counted = edges
            .pick_counted(origin, direction, reach, f64::INFINITY)
            .unwrap();
        assert!(counted.1.tests > 0);
        assert_eq!(
            edges
                .pick_counted(origin, direction, reach, f64::INFINITY)
                .unwrap(),
            counted
        );
        assert_eq!(
            edges.pick(origin, direction, reach, f64::INFINITY).unwrap(),
            counted.0
        );
    }
}

/// The hierarchy changes how fast an edge is found, not which: on a lattice
/// with polylines of several segments, a tolerance that grows with distance
/// and a limit on how far the hit may be, every ray gives what testing the
/// polylines one at a time gives, nearest share first, then the nearer, then
/// the lower edge and segment (OI-243, NFR-06).
#[test]
fn req_ui_04_req_nfr_06_the_edge_hierarchy_agrees_with_testing_every_edge() {
    let mut lines = Vec::new();
    for i in 0..40 {
        for j in 0..40 {
            let (x, y) = (f64::from(i) * 2.5, f64::from(j) * 2.5);
            let z = f64::from((i * 7 + j * 13) % 11) * 0.3;
            // A bent polyline of three segments, and a short degenerate one.
            lines.push(vec![
                p(x, y, z),
                p(x + 2.0, y + 0.5, z + 0.4),
                p(x + 2.2, y + 2.0, z),
                p(x, y + 2.3, z + 0.2),
            ]);
            lines.push(vec![p(x, y, z)]);
        }
    }
    let picker = EdgePicker::new(lines.clone()).unwrap();
    let singles: Vec<EdgePicker> = lines
        .iter()
        .map(|l| EdgePicker::new(vec![l.clone()]).unwrap())
        .collect();
    let reach = PickTolerance {
        base: 0.2,
        per_distance: 0.004,
    };
    let mut agreed_hits = 0;
    for k in 0..400_u32 {
        let origin = p(
            f64::from(k % 20) * 5.0 + 0.31,
            f64::from(k / 20) * 5.0 + 0.77,
            40.0 + f64::from(k % 7),
        );
        let direction = v(
            f64::from(k % 5) * 0.05 - 0.1,
            f64::from(k % 3) * 0.05 - 0.05,
            -1.0,
        );
        for limit in [f64::INFINITY, 38.0] {
            let mut expected: Option<(f64, openchuck_geom::pick::EdgeHit)> = None;
            for (edge, single) in singles.iter().enumerate() {
                if let Some(mut hit) = single.pick(origin, direction, reach, limit).unwrap() {
                    hit.edge = edge;
                    let share = hit.offset / reach.at(hit.distance);
                    let better = expected.is_none_or(|(s, h)| {
                        share
                            .total_cmp(&s)
                            .then(hit.distance.total_cmp(&h.distance))
                            .then(hit.edge.cmp(&h.edge))
                            .then(hit.segment.cmp(&h.segment))
                            .is_lt()
                    });
                    if better {
                        expected = Some((share, hit));
                    }
                }
            }
            let got = picker.pick(origin, direction, reach, limit).unwrap();
            assert_eq!(got, expected.map(|(_, h)| h), "ray {k}, limit {limit}");
            agreed_hits += usize::from(got.is_some());
        }
    }
    assert!(agreed_hits > 100, "{agreed_hits} rays hit an edge");
}

/// The nightly check that the counted work units keep the time they were
/// calibrated at (issue #700; decision record 0725). It runs in the
/// nightly `long` profile only, uninstrumented, and never fails on drift: it
/// writes it to the report the nightly job turns into one issue.
mod calibration {
    use super::*;
    use openchuck_testkit::calibration::check_unit;

    /// One box or segment tested by an edge pick on the rough scan, as the
    /// hosted Ubuntu runner measures it in the nightly long profile's build:
    /// pending the first nightly run, which prints it.
    const RUNNER_NS_PER_EDGE_UNIT: Option<f64> = None;

    #[test]
    fn req_ui_04_work_units_keep_their_calibrated_time() {
        let picker = EdgePicker::new(rough_scan_edges()).unwrap();
        let rays = rays_onto_the_rough_scan();
        let reach = PickTolerance {
            base: 0.5,
            per_distance: 0.0,
        };
        let pick = |(o, d): &(Point3, Vec3)| {
            picker
                .pick_counted(*o, *d, reach, f64::INFINITY)
                .unwrap()
                .1
                .tests
        };
        let units: u64 = rays.iter().map(pick).sum();
        let mut per_unit: Vec<f64> = (0..5)
            .map(|_| {
                let started = Instant::now();
                for r in &rays {
                    std::hint::black_box(pick(r));
                }
                started.elapsed().as_secs_f64() * 1e9 / units as f64
            })
            .collect();
        per_unit.sort_by(f64::total_cmp);
        check_unit(
            "edge pick, rough scan: a box or segment tested",
            "ns",
            per_unit[2],
            RUNNER_NS_PER_EDGE_UNIT,
        );
    }
}
