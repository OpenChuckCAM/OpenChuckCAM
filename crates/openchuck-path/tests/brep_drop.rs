// SPDX-License-Identifier: AGPL-3.0-or-later
//! Exact ball drops (lane STEPALL-X2, issue #349; OI-81; requirement IMP-02,
//! OP-02, OP-11, OP-12, OP-23, NFR-05, NFR-06, NFR-07; decision 0277), checked
//! against independent brute-force answers written here. No kernel is involved.
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

use std::f64::consts::TAU;

use openchuck_path::{
    BrepSurface, DROP_TOLERANCE, ExactFace, ParametricFace, SurfaceSource, ToolLine, Uv,
};
use openchuck_types::brep::{
    BSplinePatch, BrepFace, BrepModel, FaceId, Frame, Surface, TrimLoop, UvPoint,
};
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::profile::{ProfilePoint, ProfileSegment, RevolvedProfile, ToolProfile};

// ---- builders -------------------------------------------------------------

fn p3(x: f64, y: f64, z: f64) -> Point3 {
    Point3::new(x, y, z)
}

fn z_frame() -> Frame {
    Frame {
        origin: Point3::ORIGIN,
        x: Vec3::new(1.0, 0.0, 0.0),
        y: Vec3::new(0.0, 1.0, 0.0),
        z: Vec3::new(0.0, 0.0, 1.0),
    }
}

/// A deterministic sequence in [0, 1).
fn lcg(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 11) as f64 / (1u64 << 53) as f64
}

fn one_triangle(a: Point3, b: Point3, c: Point3) -> TriangleMesh {
    TriangleMesh {
        vertices: vec![a, b, c],
        triangles: vec![[0, 1, 2]],
    }
}

fn face(
    geometry: Surface,
    uv: [f64; 4],
    trims: &[Vec<(f64, f64)>],
    tessellation: TriangleMesh,
) -> BrepFace {
    BrepFace {
        id: FaceId(7),
        surface: geometry.kind(),
        body: 0,
        edges: vec![],
        geometry,
        reversed: false,
        uv_bounds: uv,
        trims: trims
            .iter()
            .map(|l| TrimLoop(l.iter().map(|&(u, v)| UvPoint { u, v }).collect()))
            .collect(),
        tessellation,
    }
}

/// A wavy rational bicubic patch over 6 x 5 poles with uneven knots: several
/// hills and hollows, so a point above it has several local nearest points.
fn wavy_patch() -> BSplinePatch {
    let (nu, nv) = (6usize, 5usize);
    let mut poles = Vec::new();
    let mut weights = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            let z = 6.0 * ((i as f64) * 1.7).sin() * ((j as f64) * 1.3).cos();
            poles.push(p3(8.0 * i as f64, 8.0 * j as f64, z));
            weights.push(1.0 + 0.6 * ((i + 2 * j) % 3) as f64);
        }
    }
    BSplinePatch {
        degree_u: 3,
        degree_v: 3,
        knots_u: vec![0.0, 0.0, 0.0, 0.0, 0.3, 0.45, 1.0, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 0.6, 1.0, 1.0, 1.0, 1.0],
        poles_u: 6,
        poles_v: 5,
        poles,
        weights,
    }
}

/// A polynomial patch, quadratic in u with the middle knot doubled, whose
/// poles make a sharp ridge along u = 0.5: a crease inside the face, where
/// the highest contact need not be a point the ball rests on tangentially.
fn ridge_patch() -> BSplinePatch {
    let (nu, nv) = (5usize, 4usize);
    let mut poles = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            let z = [0.0, 3.0, 9.0, 3.0, 0.0][i] + 1.5 * ((j as f64) * 1.1).sin();
            poles.push(p3(10.0 * i as f64, 12.0 * j as f64, z));
        }
    }
    BSplinePatch {
        degree_u: 2,
        degree_v: 3,
        knots_u: vec![0.0, 0.0, 0.0, 0.5, 0.5, 1.0, 1.0, 1.0],
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        poles_u: 5,
        poles_v: 4,
        poles,
        weights: vec![1.0; 20],
    }
}

/// The trimmed faces of every kind: the surface, its parameter box, and a
/// wavy outer loop with a hole, in (u, v).
/// A named face of each kind with its loops in (u, v).
type Kind<F> = (&'static str, F, Vec<Vec<(f64, f64)>>);

fn kind_faces() -> Vec<Kind<BrepFace>> {
    let cone = Surface::Cone {
        frame: z_frame(),
        radius: 6.0,
        semi_angle: 0.4,
    };
    let quad = |box_: [f64; 4]| {
        let (cu, cv) = (0.5 * (box_[0] + box_[1]), 0.5 * (box_[2] + box_[3]));
        let (ru, rv) = (0.45 * (box_[1] - box_[0]), 0.45 * (box_[3] - box_[2]));
        let outer: Vec<(f64, f64)> = (0..400)
            .map(|i| {
                let a = TAU * i as f64 / 400.0;
                let k = 1.0 + 0.08 * (5.0 * a).sin();
                (cu + ru * k * a.cos(), cv + rv * k * a.sin())
            })
            .collect();
        let hole: Vec<(f64, f64)> = (0..120)
            .rev()
            .map(|i| {
                let a = TAU * i as f64 / 120.0;
                (cu + 0.3 * ru * a.cos(), cv + 0.25 * rv * a.sin())
            })
            .collect();
        vec![outer, hole]
    };
    let tri = one_triangle(p3(0.0, 0.0, 0.0), p3(1.0, 0.0, 0.0), p3(0.0, 1.0, 0.0));
    let mut out = Vec::new();
    for (name, geometry, box_) in [
        (
            "plane",
            Surface::Plane { frame: z_frame() },
            [-10.0, 10.0, -8.0, 8.0],
        ),
        (
            "cylinder",
            Surface::Cylinder {
                frame: z_frame(),
                radius: 7.0,
            },
            [0.2, 5.5, -6.0, 6.0],
        ),
        ("cone", cone, [0.1, 6.0, -4.0, 9.0]),
        (
            "sphere",
            Surface::Sphere {
                frame: z_frame(),
                radius: 9.0,
            },
            [0.0, 6.0, -1.4, 1.4],
        ),
        (
            "torus",
            Surface::Torus {
                frame: z_frame(),
                major: 12.0,
                minor: 4.0,
            },
            [0.3, 5.9, -2.8, 2.8],
        ),
        (
            "bspline",
            Surface::BSpline(wavy_patch()),
            [0.0, 1.0, 0.0, 1.0],
        ),
        (
            "creased",
            Surface::BSpline(ridge_patch()),
            [0.0, 1.0, 0.0, 1.0],
        ),
        (
            "polynomial",
            Surface::BSpline(BSplinePatch {
                weights: vec![1.0; 30],
                ..wavy_patch()
            }),
            [0.0, 1.0, 0.0, 1.0],
        ),
    ] {
        let loops = quad(box_);
        out.push((name, face(geometry, box_, &loops, tri.clone()), loops));
    }
    out
}

fn kinds() -> Vec<Kind<ExactFace>> {
    kind_faces()
        .into_iter()
        .map(|(n, f, l)| (n, ExactFace::new(&f).unwrap(), l))
        .collect()
}

/// A ball end of radius `r` with straight flutes `4 r` long.
fn ball(r: f64) -> RevolvedProfile {
    ToolProfile {
        segments: vec![
            ProfileSegment::Arc {
                to: ProfilePoint::new(r, r),
                centre: ProfilePoint::new(0.0, r),
            },
            ProfileSegment::Line {
                to: ProfilePoint::new(r, 4.0 * r),
            },
        ],
    }
    .validate()
    .unwrap()
}

/// The highest tip offset at which the ball holds `p`, as the module
/// defines it, written out again.
fn lift(line: &ToolLine, r: f64, p: Point3) -> Option<f64> {
    let a = line.axis.get();
    let w = p - (line.origin + a * r);
    let z = w.dot(a);
    let rho2 = w.dot(w) - z * z;
    (rho2 <= r * r).then(|| z + (r * r - rho2).max(0.0).sqrt())
}

/// The highest lift of a dense sampling of the trimmed face and its loops:
/// never above the true drop.
fn sampled_drop(f: &ExactFace, loops: &[Vec<(f64, f64)>], line: &ToolLine, r: f64) -> Option<f64> {
    let (lo, hi) = f.uv_bounds();
    let mut best: Option<f64> = None;
    let mut take = |p: Point3| {
        if let Some(s) = lift(line, r, p) {
            best = Some(best.map_or(s, |b: f64| b.max(s)));
        }
    };
    let n = 250;
    for i in 0..=n {
        for j in 0..=n {
            let uv = Uv {
                u: lo.u + (hi.u - lo.u) * i as f64 / n as f64,
                v: lo.v + (hi.v - lo.v) * j as f64 / n as f64,
            };
            if f.contains(uv)
                && let Some(sp) = f.point_normal(uv)
            {
                take(sp.point);
            }
        }
    }
    for l in loops {
        for k in 0..l.len() {
            let (a, b) = (l[k], l[(k + 1) % l.len()]);
            for s in 0..=20 {
                let t = f64::from(s) / 20.0;
                let uv = Uv {
                    u: a.0 + (b.0 - a.0) * t,
                    v: a.1 + (b.1 - a.1) * t,
                };
                if let Some(sp) = f.point_normal(uv) {
                    take(sp.point);
                }
            }
        }
    }
    best
}

#[test]
fn req_op_12_exact_ball_drop_of_every_kind_is_at_or_above_brute_force() {
    let mut seed = 41;
    let r = 1.5;
    for ((name, bf, loops), (_, f, _)) in kind_faces().into_iter().zip(kinds()) {
        let model = BrepModel {
            faces: vec![bf],
            edges: vec![],
            vertices: vec![],
            tessellation: Default::default(),
        };
        let surface = BrepSurface::new(&model).unwrap();
        let b = f.bounding_box();
        let c = p3(
            0.5 * (b.min.x + b.max.x),
            0.5 * (b.min.y + b.max.y),
            0.5 * (b.min.z + b.max.z),
        );
        let size = (b.max - b.min).length();
        let mut hits = 0;
        for k in 0..60 {
            let axis = UnitVec3::new(Vec3::new(
                lcg(&mut seed) - 0.5,
                lcg(&mut seed) - 0.5,
                lcg(&mut seed) + 0.3,
            ))
            .unwrap();
            let line = ToolLine {
                origin: p3(
                    c.x + 0.6 * size * (lcg(&mut seed) - 0.5),
                    c.y + 0.6 * size * (lcg(&mut seed) - 0.5),
                    c.z + 0.6 * size * (lcg(&mut seed) - 0.5),
                ),
                axis,
            };
            let want = sampled_drop(&f, &loops, &line, r);
            let got = surface.drop_ball(&ball(r), &line);
            match (got, want) {
                (None, None) => {}
                (Some(g), Some(w)) => {
                    hits += 1;
                    let s = g.contact.offset;
                    assert!(
                        s >= w - DROP_TOLERANCE - 1e-9,
                        "{name} {k}: {s} below a sample at {w}"
                    );
                    // ...and the answer is a real contact: a point of the
                    // face the ball holds at that tip, so never above the
                    // true drop.
                    let c = g.contact.contact;
                    assert!(
                        f.closest(c).unwrap().distance < 1e-6,
                        "{name} {k}: off the face"
                    );
                    // The contact is a point of the face the ball holds.
                    let l = lift(&line, r, g.contact.contact).unwrap();
                    assert!(
                        (l - s).abs() <= DROP_TOLERANCE + 1e-9 || g.raised > 0.0,
                        "{name} {k}"
                    );
                }
                (g, w) => panic!("{name} {k}: exact {g:?}, sampled {w:?}"),
            }
        }
        assert!(hits > 5, "{name}: only {hits} lines touch");
    }
}

fn radial_line(x: f64, degrees: f64) -> ToolLine {
    let (s, c) = degrees.to_radians().sin_cos();
    ToolLine {
        origin: p3(x, 0.0, 0.0),
        axis: UnitVec3::new(Vec3::new(0.0, c, s)).unwrap(),
    }
}

#[test]
fn req_nfr_06_exact_ball_drop_is_the_same_on_every_thread_and_run() {
    let (_, bf, _) = kind_faces().into_iter().nth(6).unwrap();
    let model = BrepModel {
        faces: vec![bf],
        edges: vec![],
        vertices: vec![],
        tessellation: Default::default(),
    };
    let surface = BrepSurface::new(&model).unwrap();
    let lines: Vec<ToolLine> = (0..200)
        .map(|k| ToolLine {
            origin: p3(1.0 + 0.2 * f64::from(k), 2.0 + 0.1 * f64::from(k), 30.0),
            axis: UnitVec3::new(Vec3::new(0.1, -0.2, 1.0)).unwrap(),
        })
        .collect();
    let tool = ball(1.0);
    let once: Vec<_> = lines.iter().map(|l| surface.drop_ball(&tool, l)).collect();
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..4)
            .map(|_| {
                scope.spawn(|| {
                    lines
                        .iter()
                        .rev()
                        .map(|l| surface.drop_ball(&tool, l))
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in handles {
            let mut got = h.join().unwrap();
            got.reverse();
            assert_eq!(got, once);
        }
    });
    assert!(once.iter().filter(|d| d.is_some()).count() > 50);
}

#[test]
fn req_nfr_07_exact_ball_drop_refuses_what_it_cannot_answer() {
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let surface = BrepSurface::new(&model).unwrap().with_exact_drops(true);
    // A line that is not a number gives no answer, not a panic.
    let bad = ToolLine {
        origin: p3(f64::NAN, 0.0, 0.0),
        axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
    };
    assert!(surface.drop_ball(&ball(1.0), &bad).is_none());
    // A tool that is not a ball has no exact drop; the surface drops it on
    // the tessellation.
    let flat = ToolProfile {
        segments: vec![
            ProfileSegment::Line {
                to: ProfilePoint::new(1.0, 0.0),
            },
            ProfileSegment::Line {
                to: ProfilePoint::new(1.0, 4.0),
            },
        ],
    }
    .validate()
    .unwrap();
    assert!(openchuck_path::ball_radius(&flat).is_none());
    let line = radial_line(15.0, 30.0);
    assert!(surface.drop_ball(&flat, &line).is_none());
    // A tool with no exact drop at all, a bull nose (OI-1350), drops on the
    // tessellation; a flat end takes the outline drop on a surface with
    // exact drops (decision 0526).
    let bull = ToolProfile {
        segments: vec![
            ProfileSegment::Line {
                to: ProfilePoint::new(0.7, 0.0),
            },
            ProfileSegment::Arc {
                to: ProfilePoint::new(1.0, 0.3),
                centre: ProfilePoint::new(0.7, 0.3),
            },
            ProfileSegment::Line {
                to: ProfilePoint::new(1.0, 4.0),
            },
        ],
    }
    .validate()
    .unwrap();
    let mesh_only = BrepSurface::new(&model).unwrap();
    assert_eq!(
        surface.drop_tool(&bull, &line),
        mesh_only.drop_tool(&bull, &line)
    );
    assert_eq!(
        surface.drop_tool(&flat, &line),
        surface.drop_exact(&flat, &line).map(|d| d.contact)
    );
}

#[test]
fn req_op_11_a_ball_grown_for_stock_to_leave_drops_exactly() {
    // Stock to leave grows the ball (OP-11): the grown tool is a ball of
    // the larger radius, and drops as one.
    let grown = openchuck_path::cutter::grow_profile(&ball(1.0), 0.3).unwrap();
    let r = openchuck_path::ball_radius(&grown).unwrap();
    assert!((r - 1.3).abs() < 1e-12);
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let surface = BrepSurface::new(&model).unwrap().with_exact_drops(true);
    let mesh_only = BrepSurface::new(&model).unwrap();
    for a in [0.0, 17.0, 95.0, 200.0] {
        let line = radial_line(15.0, a);
        let exact = surface.drop_tool(&grown, &line).unwrap();
        // A ball on a cylinder of radius 10 about the line's own axis comes
        // to rest with its tip on the cylinder: 10 from the axis, so 0.3
        // beyond it for the grown tip.
        assert!(
            (exact.offset - 10.0).abs() <= DROP_TOLERANCE,
            "{}",
            exact.offset
        );
        // The tessellation lies inside the cylinder, so its drop is lower.
        let mesh = mesh_only.drop_tool(&grown, &line).unwrap();
        assert!(mesh.offset <= exact.offset + 1e-9);
        assert_eq!(surface.drop_accuracy(), DROP_TOLERANCE);
        assert_eq!(mesh_only.drop_accuracy(), 0.0);
    }
}

#[test]
fn req_op_02_req_op_23_exact_contacts_are_judged_on_exact_face_sets() {
    // OI-833 (decision 0277): exact contacts lie on the exact faces, up to
    // 0.005 mm off the triangles of a 96-facet cylinder of radius 10, so a
    // region, avoid or check set must be the exact faces as well.
    use openchuck_path::{MeshSurface, RegionConstraint};
    use openchuck_types::brep::FaceId;
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let part = BrepSurface::new(&model).unwrap().with_exact_drops(true);
    let band = |i: u32| {
        BrepSurface::with_faces(&model, &[FaceId(i)])
            .unwrap()
            .with_exact_drops(true)
    };
    let (first, middle, last) = (band(0), band(1), band(2));
    let middle_mesh = MeshSurface::new(middle.tessellation()).unwrap();
    let tool = ball(1.0);
    let region = RegionConstraint {
        region: Some(&middle),
        ..RegionConstraint::default()
    };
    let triangles = RegionConstraint {
        region: Some(&middle_mesh),
        ..RegionConstraint::default()
    };
    let avoid = RegionConstraint {
        avoid: Some(&first),
        ..RegionConstraint::default()
    };
    let check = RegionConstraint {
        check: Some(&last),
        ..RegionConstraint::default()
    };
    let mut off_triangles = 0;
    for a in (0..36).map(|k| 10.0 * f64::from(k) + 1.3) {
        for (x, in_middle) in [(5.0, false), (15.0, true), (25.0, false)] {
            let line = radial_line(x, a);
            let c = part.drop_tool(&tool, &line).unwrap();
            assert_eq!(
                region.allows(c.contact, c.tip, &tool, &line),
                in_middle,
                "x {x} a {a}"
            );
            assert_eq!(
                avoid.allows(c.contact, c.tip, &tool, &line),
                x > 10.0,
                "x {x} a {a}"
            );
            // The ball touches the last band only where it sits on it.
            assert_eq!(
                check.allows(c.contact, c.tip, &tool, &line),
                x < 20.0,
                "x {x} a {a}"
            );
            if in_middle && !triangles.allows(c.contact, c.tip, &tool, &line) {
                off_triangles += 1;
            }
        }
        // A tool resting on the edge between two bands touches both: a
        // check on the next band stops it, a region of its own allows it.
        let line = radial_line(20.0, a);
        let c = part.drop_tool(&tool, &line).unwrap();
        assert!(!check.allows(c.contact, c.tip, &tool, &line), "a {a}");
        assert!(region.allows(c.contact, c.tip, &tool, &line), "a {a}");
    }
    // Most exact contacts lie off the triangles, which is why the sets are
    // exact faces when the drops are.
    assert!(off_triangles > 18, "{off_triangles}");
}

#[test]
fn req_op_12_a_ball_rests_on_the_point_of_a_cone() {
    // The apex of a cone is a point of its own (decision 0277): a ball over
    // the point of a sharp cone rests on it, not on a wall, since the walls
    // fall away faster than the ball curves.
    let down = Frame {
        origin: Point3::ORIGIN,
        x: Vec3::new(1.0, 0.0, 0.0),
        y: Vec3::new(0.0, -1.0, 0.0),
        z: Vec3::new(0.0, 0.0, -1.0),
    };
    let cone = face(
        Surface::Cone {
            frame: down,
            radius: 0.0,
            semi_angle: 0.3,
        },
        [0.0, TAU, 0.0, 10.0],
        &[],
        one_triangle(p3(0.0, 0.0, 0.0), p3(1.0, 0.0, -3.0), p3(0.0, 1.0, -3.0)),
    );
    let model = BrepModel {
        faces: vec![cone],
        edges: vec![],
        vertices: vec![],
        tessellation: Default::default(),
    };
    let surface = BrepSurface::new(&model).unwrap();
    let r = 1.0;
    for dx in [0.0, 0.05, 0.2, 0.4] {
        let line = ToolLine {
            origin: p3(dx, 0.1 * dx, 10.0),
            axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
        };
        let got = surface.drop_ball(&ball(r), &line).unwrap();
        let want = lift(&line, r, Point3::ORIGIN).unwrap();
        assert!(
            (got.contact.offset - want).abs() < 1e-9,
            "dx {dx}: {} against {want}",
            got.contact.offset
        );
        assert!(
            got.contact.contact.distance(Point3::ORIGIN) < 1e-9,
            "dx {dx}"
        );
    }
}

#[test]
fn req_op_02_a_tessellation_contact_is_not_on_the_exact_face_set() {
    // Why a host gives exact face sets only with exact contacts (decision
    // 0277): a tool without an exact drop (anything but a ball) rests on the
    // tessellation, and a contact inside a facet lies off the exact face by
    // up to the facet's sagitta (0.005 mm on a 96-facet cylinder of radius
    // 10). Judged against the exact faces it would not be on its own face;
    // against the triangles it is.
    use openchuck_path::{MeshSurface, RegionConstraint};
    use openchuck_types::brep::FaceId;
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let middle = BrepSurface::with_faces(&model, &[FaceId(1)])
        .unwrap()
        .with_exact_drops(true);
    let triangles = MeshSurface::new(middle.tessellation()).unwrap();
    let exact = RegionConstraint {
        region: Some(&middle),
        ..RegionConstraint::default()
    };
    let mesh = RegionConstraint {
        region: Some(&triangles),
        ..RegionConstraint::default()
    };
    let tool = ball(1.0);
    let line = radial_line(15.0, 0.0);
    let t = middle.tessellation();
    let mut checked = 0;
    for tri in t.triangles.iter().step_by(7) {
        let [a, b, c] = tri.map(|i| t.vertices[i as usize]);
        let centroid = p3(
            (a.x + b.x + c.x) / 3.0,
            (a.y + b.y + c.y) / 3.0,
            (a.z + b.z + c.z) / 3.0,
        );
        // A contact in the facet's middle is on the triangles...
        assert!(mesh.allows(centroid, centroid, &tool, &line));
        // ...and well inside the exact cylinder, so not on the exact face.
        assert!(centroid.y.hypot(centroid.z) < 10.0 - 1e-3);
        assert!(!exact.allows(centroid, centroid, &tool, &line));
        checked += 1;
    }
    assert!(checked > 20);
}

/// A rational patch that closes on itself round x in one piece: degree 6
/// in u with seven poles on a ring (the first and the last the same),
/// cubic along x. A blade's section modelled as one closed curve is such a
/// piece (issue #1014).
fn ring_patch() -> BSplinePatch {
    let (nu, nv) = (7usize, 4usize);
    let mut poles = Vec::new();
    let mut weights = Vec::new();
    for i in 0..nu {
        let a = TAU * (i % 6) as f64 / 6.0;
        for j in 0..nv {
            let r = 9.0 + 0.8 * ((j as f64) * 1.3).sin();
            poles.push(p3(10.0 * j as f64, r * a.cos(), 0.6 * r * a.sin()));
            weights.push(1.0 + 0.4 * ((i % 6 + j) % 3) as f64);
        }
    }
    BSplinePatch {
        degree_u: 6,
        degree_v: 3,
        knots_u: [vec![0.0; 7], vec![1.0; 7]].concat(),
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        poles_u: 7,
        poles_v: 4,
        poles,
        weights,
    }
}

/// OP-12 (issue #1014): the exact drop settles on a B-spline face whose
/// piece closes on itself. Every search ends within its budget, so no drop
/// is raised to a bound above the contact, and the work stays far inside
/// the budget.
#[test]
fn req_op_12_exact_ball_drop_settles_on_a_piece_closed_on_itself() {
    let loops = vec![vec![(0.04, 0.08), (0.96, 0.08), (0.96, 0.92), (0.04, 0.92)]];
    let bf = face(
        Surface::BSpline(ring_patch()),
        [0.0, 1.0, 0.0, 1.0],
        &loops,
        one_triangle(p3(0.0, 0.0, 0.0), p3(1.0, 0.0, 0.0), p3(0.0, 1.0, 0.0)),
    );
    let f = ExactFace::new(&bf).unwrap();
    let model = BrepModel {
        faces: vec![bf],
        edges: vec![],
        vertices: vec![],
        tessellation: Default::default(),
    };
    let surface = BrepSurface::new(&model).unwrap();
    let r = 1.5;
    let (mut hits, mut raised, mut most) = (0, 0, 0);
    for i in 0..12 {
        for k in 0..12 {
            // Tool lines towards the x axis from all round, as a rotary
            // setup gives them.
            let a = TAU * (f64::from(k) + 0.37) / 12.0;
            let out = Vec3::new(0.0, a.cos(), a.sin());
            let line = ToolLine {
                origin: p3(3.0 + 2.1 * f64::from(i), 0.0, 0.0) + out * 20.0,
                axis: UnitVec3::new(out * -1.0).unwrap(),
            };
            let want = sampled_drop(&f, &loops, &line, r);
            let Some(got) = surface.drop_ball(&ball(r), &line) else {
                assert!(want.is_none(), "{i} {k}: no exact drop, sampled {want:?}");
                continue;
            };
            hits += 1;
            let s = got.contact.offset;
            if let Some(w) = want {
                assert!(
                    s >= w - DROP_TOLERANCE - 1e-9,
                    "{i} {k}: {s} below a sample at {w}"
                );
            }
            if got.raised > 0.0 {
                raised += 1;
            }
            most = most.max(got.looked);
        }
    }
    assert!(hits > 100, "only {hits} lines touch");
    assert_eq!(
        raised, 0,
        "{raised} of {hits} drops ran out of their budget"
    );
    assert!(most < 2000, "a drop looked at {most} cells and edge pieces");
}

/// A 3 mm flat end mill's profile.
fn flat_end() -> RevolvedProfile {
    ToolProfile {
        segments: vec![
            ProfileSegment::Line {
                to: ProfilePoint::new(1.5, 0.0),
            },
            ProfileSegment::Line {
                to: ProfilePoint::new(1.5, 16.0),
            },
        ],
    }
    .validate()
    .unwrap()
}

#[test]
fn req_op_12_a_flat_end_placed_on_the_refined_tessellation_rests_within_its_target_of_the_exact_faces()
 {
    // Decision record 0729, Q-O2 (the project owner's answer A of
    // 29 Nov 2026): with the Thorough gouge check on, a flat end rests on the
    // tessellation refined to the target the check measures, not on the
    // import's. On a cylinder of 96 sides of radius 10 the import's chords
    // are 0.0054 mm inside the face, more than the target.
    let target = 0.003125;
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let import = BrepSurface::new(&model).unwrap();
    let refined = BrepSurface::new(&model)
        .unwrap()
        .with_refined_placement(Some(target));
    assert_eq!(refined.refined_placement(), Some(target));
    let flat = flat_end();
    let (mut worst_import, mut worst_refined) = (0.0_f64, 0.0_f64);
    for i in 0..48 {
        // Across two sides of the 96, and along the length.
        let line = radial_line(4.0 + 0.5 * f64::from(i), 7.5 * f64::from(i) / 48.0);
        let exact = import.drop_exact(&flat, &line).unwrap().contact.offset;
        let on_import = import.drop_tool(&flat, &line).unwrap().offset;
        let on_refined = refined.drop_tool(&flat, &line).unwrap();
        worst_import = worst_import.max((exact - on_import).abs());
        worst_refined = worst_refined.max((exact - on_refined.offset).abs());
        // The shank check's drop is on the same triangles.
        let tessellated = refined.drop_tool_tessellated(&flat, &line, None).unwrap();
        assert_eq!(tessellated.offset, on_refined.offset, "{line:?}");
    }
    assert!(worst_import > target, "{worst_import}");
    assert!(worst_refined <= target + 1e-9, "{worst_refined}");
}

#[test]
fn req_op_12_a_ball_with_exact_drops_still_rests_on_the_exact_faces() {
    // Q-O2: the refined placement does not replace a ball's exact drop.
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let surface = BrepSurface::new(&model)
        .unwrap()
        .with_exact_drops(true)
        .with_refined_placement(Some(0.003125));
    let ball = ball(1.5);
    for i in 0..8 {
        let line = radial_line(5.0 + 2.0 * f64::from(i), 1.3 * f64::from(i));
        let exact = surface.drop_exact(&ball, &line).unwrap().contact;
        assert_eq!(surface.drop_tool(&ball, &line), Some(exact), "{line:?}");
    }
}

#[test]
fn req_op_12_req_nfr_07_a_placement_target_that_is_no_target_keeps_the_import_tessellation() {
    // A target that is not a positive number is no target; one the import's
    // triangles already meet keeps them, so drops are unchanged bit for bit.
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let import = BrepSurface::new(&model).unwrap();
    for bad in [f64::NAN, 0.0, -1.0, f64::INFINITY] {
        let s = BrepSurface::new(&model)
            .unwrap()
            .with_refined_placement(Some(bad));
        assert_eq!(s.refined_placement(), None, "{bad}");
    }
    let loose = BrepSurface::new(&model)
        .unwrap()
        .with_refined_placement(Some(1.0));
    let flat = flat_end();
    for i in 0..8 {
        let line = radial_line(5.0 + 2.0 * f64::from(i), 1.3 * f64::from(i));
        assert_eq!(
            loose.drop_tool(&flat, &line),
            import.drop_tool(&flat, &line),
            "{line:?}"
        );
        assert_eq!(
            loose.drop_tool_tessellated(&flat, &line, Some(0.0)),
            import.drop_tool_tessellated(&flat, &line, Some(0.0)),
            "{line:?}"
        );
    }
}

#[test]
fn req_op_02_req_op_12_a_set_of_exact_faces_holds_a_contact_on_the_refined_tessellation() {
    // Issue #1116: with the Thorough gouge check on, a flat end rests on the
    // tessellation refined to within its target of the exact faces, not on
    // them. A region, avoid or check set built from the same exact faces
    // with the same placement holds such a contact: it lies within the
    // placement's target of the set's faces, which the set's contact
    // accuracy allows for. On a cylinder of 96 sides of radius 10, split
    // into three bands, the middle band is the set.
    use openchuck_path::region::{ON_SURFACE, RegionConstraint};
    let target = 0.003125;
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let part = BrepSurface::new(&model)
        .unwrap()
        .with_refined_placement(Some(target));
    let ids: Vec<FaceId> = model.faces.iter().map(|f| f.id).collect();
    let set = |faces: &[FaceId]| {
        BrepSurface::with_faces(&model, faces)
            .unwrap()
            .with_refined_placement(Some(target))
    };
    let middle = set(&ids[1..2]);
    let rest = set(&[ids[0], ids[2]]);
    // A contact on the refined triangles is within the target of the faces.
    assert!(middle.contact_accuracy() >= target);
    // Without a refined placement, a set's contacts are where they were.
    let plain = BrepSurface::with_faces(&model, &ids[1..2]).unwrap();
    assert_eq!(plain.contact_accuracy(), plain.drop_accuracy());
    let region = RegionConstraint {
        region: Some(&middle),
        outside: Some(&rest),
        ..RegionConstraint::default()
    };
    let avoid = RegionConstraint {
        avoid: Some(&middle),
        ..RegionConstraint::default()
    };
    let check = RegionConstraint {
        check: Some(&middle),
        ..RegionConstraint::default()
    };
    let flat = flat_end();
    let mut off = 0;
    for i in 0..48 {
        // Along the middle band, round two of the 96 sides, each line 3 mm
        // off the bar's axis, so that the flat end's rim, not its face,
        // meets the triangles, inside them.
        let (s, c) = (7.5 * f64::from(i) / 48.0).to_radians().sin_cos();
        let line = ToolLine {
            origin: p3(12.0 + 6.0 * f64::from(i) / 48.0, -3.0 * s, 3.0 * c),
            axis: UnitVec3::new(Vec3::new(0.0, c, s)).unwrap(),
        };
        let c = part.drop_tool(&flat, &line).unwrap();
        // The premise: the contact is off the exact face by more than a set
        // allows on its own.
        if !middle.within(c.contact, ON_SURFACE) {
            off += 1;
        }
        assert!(
            region.allows(c.contact, c.tip, &flat, &line),
            "a region set refuses its own face's contact {c:?}"
        );
        assert!(
            !avoid.allows(c.contact, c.tip, &flat, &line),
            "an avoid set misses its own face's contact {c:?}"
        );
        assert!(
            !check.allows(c.contact, c.tip, &flat, &line),
            "a check set misses the tool touching it {c:?}"
        );
    }
    assert!(off > 0, "no contact was off the exact face");
    // A contact on another band is not in the set.
    let line = radial_line(5.0, 1.0);
    let c = part.drop_tool(&flat, &line).unwrap();
    assert!(!region.allows(c.contact, c.tip, &flat, &line), "{c:?}");
    assert!(avoid.allows(c.contact, c.tip, &flat, &line), "{c:?}");
}

/// Issue #1203: a flat end whose rim lies exactly on an edge of a STEP part,
/// the tool beside the face that ends there. The tool first touches the
/// part at the edge, where the rim meets it; the exact drop passed over a
/// part within 0.0001 mm of the rim, so it slid on past the edge and hung
/// beside the face, or past the part altogether (finding nothing, or the far
/// side). On the shouldered shaft the tool's side is level with the shoulder
/// at X = 12 (the edge at radius 12, the bar of radius 8 under the tool) and
/// with the bar's ends at X = 0 and 40 (the edge at radius 8, nothing under
/// the tool), its axis across the bar at angles that put the touching point
/// between the trim loop's corners. The exact drop (Exact STEP surface
/// contact on, the Thorough gouge check off) rests on the edge. The other
/// placements, on the refined tessellation (the check on) and on the
/// import's (both off), are within their own accuracy of the exact faces by
/// the independent checker: never into the part, and touching it.
#[test]
fn req_op_12_a_flat_end_whose_rim_lies_on_a_part_edge_rests_on_the_edge() {
    use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
    let model = openchuck_testkit::brep::shouldered_shaft(8);
    let tool = flat_end();
    let checker = Geometry::of_faces(&model).unwrap();
    let convex = ConvexTool::new(&tool).unwrap();
    let settings = Settings {
        margin: 0.5,
        tolerance: 0.0005,
        budget: 4_000_000,
    };
    let exact = BrepSurface::new(&model).unwrap().with_exact_drops(true);
    let target = 0.003_125;
    let refined = BrepSurface::from_base(exact.base()).with_refined_placement(Some(target));
    let import = BrepSurface::from_base(exact.base());
    // (tip X, the edge's radius): the shoulder, and the bar's two ends.
    let ties = [(10.5, 12.0), (41.5, 8.0), (-1.5, 8.0)];
    let mut found = 0;
    for (x, radius) in ties {
        for degrees in [7.3_f64, 41.0, 123.4, 200.9, 311.7] {
            let (s, c) = degrees.to_radians().sin_cos();
            let line = ToolLine {
                origin: p3(x, 0.0, 0.0),
                axis: UnitVec3::new(Vec3::new(0.0, c, s)).unwrap(),
            };
            let at = format!("tip X {x}, {degrees} degrees");
            let d = exact
                .drop_exact(&tool, &line)
                .unwrap_or_else(|| panic!("{at}: the exact drop found nothing"));
            assert!(
                (d.contact.offset - radius).abs() <= DROP_TOLERANCE,
                "{at}: the exact drop rests at {} not on the edge at {radius}",
                d.contact.offset
            );
            found += 1;
            // Through the surface as an operation drops: exact contact on
            // with the check off, the check on, and both off.
            for (name, surface, within) in [
                ("exact", &exact, DROP_TOLERANCE),
                ("refined", &refined, target),
                ("import", &import, import.tool_gap_accuracy()),
            ] {
                let rest = surface.drop_tool(&tool, &line).unwrap();
                let gap = checker
                    .clearance(&convex, rest.tip, line.axis.get(), &settings)
                    .unwrap();
                let slack = within + settings.tolerance;
                assert!(
                    gap.lower >= -slack && gap.upper <= slack,
                    "{at}: the {name} placement at {} is {gap:?} from the exact faces",
                    rest.offset
                );
            }
        }
    }
    assert_eq!(found, 15);
}

/// OP-12 (issue #1203): the rim pass raises a drop only to a part the tool
/// can reach. A flat end of radius 1.5 straight down Z rests on a plane at
/// z = 0; a wall at x = 1.5 + 5e-12, from z = 10 to 11, lies just beyond
/// the rim (outside the tool's reach, its radius widened by rounding), so
/// the tool passes beside it and the drop stays on the plane, not on the
/// wall's top bound.
#[test]
fn req_op_12_the_rim_pass_never_rests_a_flat_end_on_a_wall_beyond_its_rim() {
    let plane_face = |id: u32, frame: Frame, (u0, u1, v0, v1): (f64, f64, f64, f64)| {
        let at = |u: f64, v: f64| {
            Point3::new(
                frame.origin.x + u * frame.x.x + v * frame.y.x,
                frame.origin.y + u * frame.x.y + v * frame.y.y,
                frame.origin.z + u * frame.x.z + v * frame.y.z,
            )
        };
        BrepFace {
            id: FaceId(id),
            surface: openchuck_types::brep::SurfaceKind::Plane,
            body: 0,
            edges: Vec::new(),
            geometry: Surface::Plane { frame },
            reversed: false,
            uv_bounds: [u0, u1, v0, v1],
            trims: vec![TrimLoop(vec![
                UvPoint { u: u0, v: v0 },
                UvPoint { u: u1, v: v0 },
                UvPoint { u: u1, v: v1 },
                UvPoint { u: u0, v: v1 },
            ])],
            tessellation: TriangleMesh {
                vertices: vec![at(u0, v0), at(u1, v0), at(u1, v1), at(u0, v1)],
                triangles: vec![[0, 1, 2], [0, 2, 3]],
            },
        }
    };
    let floor = plane_face(
        0,
        Frame {
            origin: p3(0.0, 0.0, 0.0),
            x: Vec3::new(1.0, 0.0, 0.0),
            y: Vec3::new(0.0, 1.0, 0.0),
            z: Vec3::new(0.0, 0.0, 1.0),
        },
        (-5.0, 5.0, -5.0, 5.0),
    );
    let wall = plane_face(
        1,
        Frame {
            origin: p3(1.5 + 5e-12, 0.0, 0.0),
            x: Vec3::new(0.0, 1.0, 0.0),
            y: Vec3::new(0.0, 0.0, 1.0),
            z: Vec3::new(1.0, 0.0, 0.0),
        },
        (-5.0, 5.0, 10.0, 11.0),
    );
    let model = BrepModel {
        faces: vec![floor, wall],
        edges: Vec::new(),
        vertices: Vec::new(),
        tessellation: Default::default(),
    };
    let exact = BrepSurface::new(&model).unwrap().with_exact_drops(true);
    let line = ToolLine {
        origin: p3(0.0, 0.0, 0.0),
        axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
    };
    let d = exact
        .drop_exact(&flat_end(), &line)
        .expect("the tool rests on the plane");
    assert!(
        d.contact.offset.abs() <= DROP_TOLERANCE,
        "the drop rests at {}, not on the plane at 0",
        d.contact.offset
    );
}
