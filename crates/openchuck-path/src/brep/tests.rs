// SPDX-License-Identifier: AGPL-3.0-or-later
//! The bounds the exact queries rely on (lane STEPALL-X1, issue #348;
//! requirement IMP-02, NFR-05): each is checked against the surface it
//! bounds, evaluated independently, on rational patches with uneven knots.
#![allow(
    clippy::unwrap_used,
    clippy::indexing_slicing,
    clippy::cast_precision_loss
)]

use openchuck_types::brep::BSplinePatch;
use openchuck_types::geometry::Point3;

use super::{Nurbs, hull};

/// A deterministic sequence in [0, 1).
fn lcg(seed: &mut u64) -> f64 {
    *seed = seed
        .wrapping_mul(6_364_136_223_846_793_005)
        .wrapping_add(1_442_695_040_888_963_407);
    (*seed >> 11) as f64 / (1u64 << 53) as f64
}

/// A clamped knot vector of `n` poles and degree `p` with uneven interior
/// knots, one of them doubled when `p` allows.
fn knots(n: usize, p: usize, seed: &mut u64) -> Vec<f64> {
    let inner = n - p - 1;
    let mut k: Vec<f64> = (0..inner).map(|_| 0.05 + 0.9 * lcg(seed)).collect();
    k.sort_by(f64::total_cmp);
    if p >= 2 && inner >= 2 {
        k[1] = k[0];
    }
    let mut out = vec![0.0; p + 1];
    out.extend(k);
    out.extend(vec![1.0; p + 1]);
    out
}

fn patch(seed: &mut u64) -> BSplinePatch {
    let pu = 1 + (lcg(seed) * 4.0) as usize;
    let pv = 1 + (lcg(seed) * 4.0) as usize;
    let nu = pu + 1 + (lcg(seed) * 4.0) as usize;
    let nv = pv + 1 + (lcg(seed) * 4.0) as usize;
    let mut poles = Vec::new();
    let mut weights = Vec::new();
    for i in 0..nu {
        for j in 0..nv {
            poles.push(Point3::new(
                10.0 * i as f64 + 3.0 * lcg(seed),
                10.0 * j as f64 + 3.0 * lcg(seed),
                8.0 * lcg(seed),
            ));
            weights.push(0.3 + 2.0 * lcg(seed));
        }
    }
    BSplinePatch {
        degree_u: u32::try_from(pu).unwrap(),
        degree_v: u32::try_from(pv).unwrap(),
        knots_u: knots(nu, pu, seed),
        knots_v: knots(nv, pv, seed),
        poles_u: u32::try_from(nu).unwrap(),
        poles_v: u32::try_from(nv).unwrap(),
        poles,
        weights,
    }
}

/// IMP-02, GC-07 (issue #1014): a B-spline point evaluated alone is the
/// point evaluated with the derivatives, bit for bit, on rational patches
/// with uneven and doubled knots, a ring closed in one piece and a patch of
/// degree 14, at the knots, the domain's ends and beyond them (clamped).
#[test]
fn req_imp_02_a_b_spline_point_alone_is_the_point_with_its_derivatives() {
    let mut seed = 29;
    let mut patches: Vec<BSplinePatch> = (0..60).map(|_| patch(&mut seed)).collect();
    patches.push(ring());
    let mut high = patch(&mut seed);
    high.degree_u = 14;
    high.poles_u = 15;
    high.knots_u = knots(15, 14, &mut seed);
    high.poles = (0..15 * high.poles_v as usize)
        .map(|i| Point3::new(i as f64, (i * i % 7) as f64, lcg(&mut seed)))
        .collect();
    high.weights = (0..high.poles.len())
        .map(|_| 0.5 + lcg(&mut seed))
        .collect();
    patches.push(high);
    let mut checked = 0;
    for p in &patches {
        let n = Nurbs::new(0, p).unwrap();
        let mut us: Vec<f64> = p.knots_u.clone();
        let mut vs: Vec<f64> = p.knots_v.clone();
        us.extend([-0.5, 1.5, f64::MIN_POSITIVE, 1.0 - f64::EPSILON]);
        vs.extend([-0.5, 1.5, f64::MIN_POSITIVE, 1.0 - f64::EPSILON]);
        for _ in 0..40 {
            us.push(lcg(&mut seed));
            vs.push(lcg(&mut seed));
        }
        for &u in &us {
            for &v in &vs {
                let alone = n.point(u, v).map(|q| [q.x, q.y, q.z].map(f64::to_bits));
                let with = n.d1(u, v).map(|d| [d.0.x, d.0.y, d.0.z].map(f64::to_bits));
                assert_eq!(alone, with, "at ({u}, {v})");
                checked += 1;
            }
        }
    }
    // Neither evaluates where the parameters are not numbers.
    let n = Nurbs::new(0, &patches[0]).unwrap();
    assert!(n.point(f64::NAN, 0.5).is_none() && n.d1(f64::NAN, 0.5).is_none());
    assert!(checked > 100_000, "{checked}");
}

#[test]
fn req_imp_02_derivative_bounds_hold_over_the_patch() {
    let mut seed = 3;
    for _ in 0..40 {
        let p = patch(&mut seed);
        let n = Nurbs::new(0, &p).unwrap();
        let b = n.bounds;
        let h = 1e-6;
        let (mut su, mut sv, mut suu, mut suv, mut svv) =
            (0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64, 0.0_f64);
        for i in 0..=40 {
            for j in 0..=40 {
                let (u, v) = (
                    h + (1.0 - 2.0 * h) * i as f64 / 40.0,
                    h + (1.0 - 2.0 * h) * j as f64 / 40.0,
                );
                let (_, du, dv) = n.d1(u, v).unwrap();
                let (_, du1, dv1) = n.d1(u + h, v).unwrap();
                let (_, du0, dv0) = n.d1(u - h, v).unwrap();
                let (_, du2, _) = n.d1(u, v + h).unwrap();
                let (_, du3, _) = n.d1(u, v - h).unwrap();
                let (_, _, dv2) = n.d1(u, v + h).unwrap();
                let (_, _, dv3) = n.d1(u, v - h).unwrap();
                su = su.max(du.length());
                sv = sv.max(dv.length());
                suu = suu.max(((du1 - du0) * (0.5 / h)).length());
                suv = suv
                    .max(((du2 - du3) * (0.5 / h)).length())
                    .max(((dv1 - dv0) * (0.5 / h)).length());
                svv = svv.max(((dv2 - dv3) * (0.5 / h)).length());
            }
        }
        // Differences across a knot can exceed the one-sided derivatives by
        // their rounding: allow a hair.
        let ok = |got: f64, bound: f64| got <= bound * (1.0 + 1e-6) + 1e-6;
        assert!(ok(su, b.u), "|S_u| {su} over {}", b.u);
        assert!(ok(sv, b.v), "|S_v| {sv} over {}", b.v);
        assert!(ok(suu, b.uu), "|S_uu| {suu} over {}", b.uu);
        assert!(ok(suv, b.uv), "|S_uv| {suv} over {}", b.uv);
        assert!(ok(svv, b.vv), "|S_vv| {svv} over {}", b.vv);
    }
}

#[test]
fn req_imp_02_hull_cells_tile_the_box_and_hold_the_surface() {
    let mut seed = 17;
    for _ in 0..30 {
        let p = patch(&mut seed);
        let n = Nurbs::new(0, &p).unwrap();
        let clip = [
            0.1 + 0.2 * lcg(&mut seed),
            0.7 + 0.3 * lcg(&mut seed),
            0.0,
            0.6 + 0.4 * lcg(&mut seed),
        ];
        let tree = hull::HullTree::new(
            (n.pu, n.pv),
            (n.nu, n.nv),
            (&n.uk, &n.vk),
            &n.poles,
            &n.w,
            clip,
            5.0,
            6,
        )
        .unwrap();
        let mut area = 0.0;
        for node in tree.nodes.iter().filter(|x| x.net.is_some()) {
            let [u0, u1, v0, v1] = node.uv;
            assert!(u0 >= clip[0] - 1e-15 && u1 <= clip[1] + 1e-15);
            assert!(v0 >= clip[2] - 1e-15 && v1 <= clip[3] + 1e-15);
            area += (u1 - u0) * (v1 - v0);
            let net = &tree.nets[node.net.unwrap() as usize];
            for i in 0..=6 {
                for j in 0..=6 {
                    let (u, v) = (
                        u0 + (u1 - u0) * i as f64 / 6.0,
                        v0 + (v1 - v0) * j as f64 / 6.0,
                    );
                    let (s, _, _) = n.d1(u, v).unwrap();
                    // On the cell: its bounds and its parents' put it at no
                    // distance.
                    assert!(
                        node.bound.lower(s) <= 1e-9,
                        "a cell's bound misses its surface"
                    );
                    assert!(net.bound().lower(s) <= 1e-9);
                }
            }
            // The cell's own middle is the surface's.
            let (s, _, _) = n.d1(0.5 * (u0 + u1), 0.5 * (v0 + v1)).unwrap();
            assert!(net.centre().distance(s) < 1e-9);
        }
        let want = (clip[1] - clip[0]) * (clip[3] - clip[2]);
        assert!((area - want).abs() < 1e-12, "{area} against {want}");
        // An inner node's box holds its children's.
        for node in &tree.nodes {
            if let Some((a, b)) = node.children {
                for c in [a, b] {
                    let (outer, inner) = (node.bound.aabb, tree.nodes[c as usize].bound.aabb);
                    assert!(
                        outer.min.x <= inner.min.x
                            && outer.min.y <= inner.min.y
                            && outer.min.z <= inner.min.z
                    );
                    assert!(
                        outer.max.x >= inner.max.x
                            && outer.max.y >= inner.max.y
                            && outer.max.z >= inner.max.z
                    );
                }
            }
        }
    }
}

/// The patch of [`patch`] with every weight 1: a polynomial patch.
fn polynomial(seed: &mut u64) -> BSplinePatch {
    let p = patch(seed);
    BSplinePatch {
        weights: vec![1.0; p.weights.len()],
        ..p
    }
}

/// IMP-02 (issue #1014): a piece that closes on itself is cut across. Its
/// corners coincide across the closed direction, so the distance between
/// them says nothing of its length there.
#[test]
fn req_imp_02_a_piece_closed_on_itself_is_cut_across() {
    use std::f64::consts::TAU;
    let (nu, nv) = (7usize, 4usize);
    let mut poles = Vec::new();
    let mut weights = Vec::new();
    for i in 0..nu {
        let a = TAU * (i % 6) as f64 / 6.0;
        for j in 0..nv {
            poles.push(Point3::new(10.0 * j as f64, 9.0 * a.cos(), 5.0 * a.sin()));
            weights.push(1.0 + 0.4 * ((i % 6 + j) % 3) as f64);
        }
    }
    let p = BSplinePatch {
        degree_u: 6,
        degree_v: 3,
        knots_u: [vec![0.0; 7], vec![1.0; 7]].concat(),
        knots_v: vec![0.0, 0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0],
        poles_u: 7,
        poles_v: 4,
        poles,
        weights,
    };
    let n = Nurbs::new(0, &p).unwrap();
    let tree = hull::HullTree::new(
        (n.pu, n.pv),
        (n.nu, n.nv),
        (&n.uk, &n.vk),
        &n.poles,
        &n.w,
        [0.0, 1.0, 0.0, 1.0],
        1.0,
        10,
    )
    .unwrap();
    let whole = tree.nodes[tree.root as usize].bound.size();
    for node in tree.nodes.iter().filter(|x| x.net.is_some()) {
        assert!(
            node.bound.size() < 0.25 * whole,
            "a leaf of {:.2} mm on a piece of {whole:.2} mm, over {:?}",
            node.bound.size(),
            node.uv
        );
    }
    // And the halves a search splits off get as small as the search needs.
    let mut net = tree.nets[0].clone();
    for _ in 0..40 {
        net = net.split(net.longer_in_u()).0;
    }
    assert!(net.bound().size() < 1e-3, "{} mm", net.bound().size());
}

/// A rational patch closed on itself in one piece (issue #1014).
fn ring() -> BSplinePatch {
    use std::f64::consts::TAU;
    let (nu, nv) = (7usize, 4usize);
    let mut poles = Vec::new();
    let mut weights = Vec::new();
    for i in 0..nu {
        let a = TAU * (i % 6) as f64 / 6.0;
        for j in 0..nv {
            let r = 9.0 + 0.8 * ((j as f64) * 1.3).sin();
            poles.push(Point3::new(10.0 * j as f64, r * a.cos(), 0.6 * r * a.sin()));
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

/// A trimmed face of `p`: a wavy loop of `n` segments about the middle of
/// the unit parameter box.
fn trimmed(p: BSplinePatch, n: usize) -> super::ExactFace {
    use openchuck_types::brep::{BrepFace, FaceId, Surface, TrimLoop, UvPoint};
    use std::f64::consts::TAU;
    let geometry = Surface::BSpline(p);
    let outer = (0..n)
        .map(|i| {
            let a = TAU * i as f64 / n as f64;
            let k = 0.42 * (1.0 + 0.08 * (5.0 * a).sin());
            UvPoint {
                u: 0.5 + k * a.cos(),
                v: 0.5 + k * a.sin(),
            }
        })
        .collect();
    super::ExactFace::new(&BrepFace {
        id: FaceId(7),
        surface: geometry.kind(),
        body: 0,
        edges: vec![],
        geometry,
        reversed: false,
        uv_bounds: [0.0, 1.0, 0.0, 1.0],
        trims: vec![TrimLoop(outer)],
        tessellation: openchuck_types::mesh::TriangleMesh {
            vertices: vec![
                Point3::new(0.0, 0.0, 0.0),
                Point3::new(1.0, 0.0, 0.0),
                Point3::new(0.0, 1.0, 0.0),
            ],
            triangles: vec![[0, 1, 2]],
        },
    })
    .unwrap()
}

/// The image of a loop segment at `t` of its length.
fn image(f: &super::ExactFace, s: &super::trim::Segment, t: f64) -> Point3 {
    f.eval(s.a.0 + t * (s.b.0 - s.a.0), s.a.1 + t * (s.b.1 - s.a.1))
        .unwrap()
}

/// IMP-02 (OI-2285): the ball and the bend that bound a trim segment's
/// image hold it, whichever cells the bounds were taken from.
#[test]
fn req_imp_02_trim_segment_bounds_hold_their_images() {
    let mut seed = 29;
    let mut faces = vec![trimmed(ring(), 90)];
    for _ in 0..25 {
        faces.push(trimmed(patch(&mut seed), 60));
    }
    for f in &faces {
        for s in &f.trim.segments {
            let chord = |t: f64| s.ends.0 + (s.ends.1 - s.ends.0) * t;
            for k in 0..=32 {
                let t = f64::from(k) / 32.0;
                let p = image(f, s, t);
                assert!(
                    p.distance(s.centre) <= s.radius * (1.0 + 1e-9) + 1e-9,
                    "a point {} from the middle of a ball of radius {}",
                    p.distance(s.centre),
                    s.radius
                );
                if s.bend.is_finite() {
                    assert!(
                        p.distance(chord(t)) <= s.bend / 8.0 * (1.0 + 1e-9) + 1e-9,
                        "a point {} off the chord, bend bound {}",
                        p.distance(chord(t)),
                        s.bend / 8.0
                    );
                }
            }
        }
    }
}

/// IMP-02 (OI-2285): a trim segment's ball is of the segment's own size.
/// Bounds taken over the whole patch made it many times larger on a
/// rational patch, so the boundary search could pass over almost nothing.
#[test]
fn req_imp_02_trim_segment_bounds_are_of_the_segments_own_size() {
    let f = trimmed(ring(), 90);
    let (mut balls, mut lengths) = (0.0, 0.0);
    for s in &f.trim.segments {
        balls += 2.0 * s.radius;
        lengths += (0..32)
            .map(|k| {
                image(&f, s, f64::from(k) / 32.0).distance(image(&f, s, f64::from(k + 1) / 32.0))
            })
            .sum::<f64>();
    }
    assert!(
        balls < 3.0 * lengths,
        "balls {balls:.1} mm across for {lengths:.1} mm of edge"
    );
}

/// IMP-02 (OI-2285): a cell's own derivative bounds hold over the cell.
#[test]
fn req_imp_02_cell_derivative_bounds_hold_over_the_cell() {
    let mut seed = 5;
    let mut patches = vec![ring()];
    for _ in 0..12 {
        patches.push(patch(&mut seed));
    }
    for p in patches {
        let n = Nurbs::new(0, &p).unwrap();
        let tree = hull::HullTree::new(
            (n.pu, n.pv),
            (n.nu, n.nv),
            (&n.uk, &n.vk),
            &n.poles,
            &n.w,
            [0.0, 1.0, 0.0, 1.0],
            4.0,
            5,
        )
        .unwrap();
        for net in tree.nets.iter().step_by(3) {
            let b = net.derivatives();
            let [u0, u1, v0, v1] = net.uv;
            let h = 1e-6 * (u1 - u0).min(v1 - v0);
            let ok = |got: f64, bound: f64| got <= bound * (1.0 + 1e-5) + 1e-6;
            for i in 0..=8 {
                for j in 0..=8 {
                    let t = |k: usize| 0.02 + 0.96 * k as f64 / 8.0;
                    let (u, v) = (u0 + (u1 - u0) * t(i), v0 + (v1 - v0) * t(j));
                    let (_, du, dv) = n.d1(u, v).unwrap();
                    let (_, du1, dv1) = n.d1(u + h, v).unwrap();
                    let (_, du0, dv0) = n.d1(u - h, v).unwrap();
                    let (_, du2, dv2) = n.d1(u, v + h).unwrap();
                    let (_, du3, dv3) = n.d1(u, v - h).unwrap();
                    assert!(ok(du.length(), b.u), "|S_u| {} over {}", du.length(), b.u);
                    assert!(ok(dv.length(), b.v), "|S_v| {} over {}", dv.length(), b.v);
                    let suu = ((du1 - du0) * (0.5 / h)).length();
                    let suv = ((du2 - du3) * (0.5 / h))
                        .length()
                        .max(((dv1 - dv0) * (0.5 / h)).length());
                    let svv = ((dv2 - dv3) * (0.5 / h)).length();
                    assert!(ok(suu, b.uu), "|S_uu| {suu} over {}", b.uu);
                    assert!(ok(suv, b.uv), "|S_uv| {suv} over {}", b.uv);
                    assert!(ok(svv, b.vv), "|S_vv| {svv} over {}", b.vv);
                }
            }
        }
    }
}

/// Where the ray from `o` along `d` crosses the triangle, as its distance
/// along the ray (Moller and Trumbore).
fn crosses(o: Point3, d: openchuck_types::geometry::Vec3, t: [Point3; 3]) -> Option<f64> {
    let (e1, e2) = (t[1] - t[0], t[2] - t[0]);
    let p = d.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-14 {
        return None;
    }
    let s = o - t[0];
    let u = s.dot(p) / det;
    let q = s.cross(e1);
    let v = d.dot(q) / det;
    (u >= 0.0 && v >= 0.0 && u + v <= 1.0).then(|| e2.dot(q) / det)
}

/// Rays at the B-spline faces of the ray tests: 60 a face, aimed within the
/// middle of its box from all round, as many again aimed beside it, and 24
/// along the axes (a ray parallel to a box's sides), at a ring face closed
/// in one piece and eight random rational patches.
/// Calls `each` with the face, the ray and its length.
fn rays_at_faces(
    mut each: impl FnMut(&super::ExactFace, Point3, openchuck_types::geometry::Vec3, f64),
) {
    use openchuck_types::geometry::Vec3;
    let mut seed = 71;
    let mut faces = vec![trimmed(ring(), 90)];
    for _ in 0..8 {
        faces.push(trimmed(patch(&mut seed), 60));
    }
    for f in &faces {
        let b = f.bounding_box();
        let centre = Point3::new(
            0.5 * (b.min.x + b.max.x),
            0.5 * (b.min.y + b.max.y),
            0.5 * (b.min.z + b.max.z),
        );
        let size = (b.max - b.min).length();
        for k in 0..144 {
            let dir = if k < 120 {
                Vec3::new(
                    lcg(&mut seed) - 0.5,
                    lcg(&mut seed) - 0.5,
                    lcg(&mut seed) - 0.5,
                )
            } else {
                let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
                match (k / 2) % 3 {
                    0 => Vec3::new(sign, 0.0, 0.0),
                    1 => Vec3::new(0.0, sign, 0.0),
                    _ => Vec3::new(0.0, 0.0, sign),
                }
            };
            let dir = dir * (1.0 / dir.length());
            let spread = if (60..120).contains(&k) { 1.4 } else { 0.4 };
            let aim = centre
                + Vec3::new(
                    lcg(&mut seed) - 0.5,
                    lcg(&mut seed) - 0.5,
                    lcg(&mut seed) - 0.5,
                ) * (spread * size);
            each(f, aim + dir * (-1.5 * size), dir, 3.0 * size);
        }
    }
}

/// IMP-02, GC-07 (issue #1014): a ray cast on a B-spline face gives the
/// crossings the solves from the face's grid give, bit for bit, whether or
/// not it was found to miss the face's cells.
#[test]
fn req_imp_02_a_ray_cast_on_a_b_spline_face_gives_the_grids_crossings() {
    let (mut rays, mut crossed, mut missed) = (0usize, 0usize, 0usize);
    rays_at_faces(|f, o, dir, max| {
        let super::Geometry::Nurbs(n, g) = &f.geometry else {
            panic!("a B-spline face");
        };
        let got = f.nurbs_ray(n, g, o, dir, max);
        let grid = f.nurbs_ray_from_grid(n, g, o, dir, max);
        let bits = |v: &[(f64, f64, f64, Point3)]| {
            v.iter()
                .map(|h| [h.0, h.1, h.2, h.3.x, h.3.y, h.3.z].map(f64::to_bits))
                .collect::<Vec<_>>()
        };
        assert_eq!(bits(&got), bits(&grid), "a ray from {o:?} along {dir:?}");
        rays += 1;
        crossed += usize::from(!grid.is_empty());
        let tree = f.hull.as_ref().expect("a B-spline face has cells");
        missed += usize::from(!tree.meets_ray(o, dir, max, f.ray_tolerance()));
    });
    // Both kinds of ray are asked about.
    assert!(crossed > 150, "only {crossed} of {rays} rays cross a face");
    assert!(missed > 150, "only {missed} of {rays} rays miss the cells");
}

/// IMP-02 (issue #1014): a ray that passes beside a B-spline face without
/// crossing it starts no solve. On the STEP blisk 12 ray casts in 13 crossed
/// nothing, each having started a solve from every grid point near the ray.
#[test]
fn req_imp_02_a_ray_beside_a_b_spline_face_starts_no_solve() {
    let (mut rays, mut wasted) = (0usize, 0usize);
    rays_at_faces(|f, o, dir, max| {
        let super::Geometry::Nurbs(n, g) = &f.geometry else {
            panic!("a B-spline face");
        };
        let tree = f.hull.as_ref().expect("a B-spline face has cells");
        if tree.meets_ray(o, dir, max, f.ray_tolerance()) {
            return;
        }
        rays += 1;
        let before = super::RAY_SOLVES.with(std::cell::Cell::get);
        assert!(f.nurbs_ray(n, g, o, dir, max).is_empty());
        wasted += super::RAY_SOLVES.with(std::cell::Cell::get) - before;
    });
    assert!(rays > 150, "only {rays} rays beside the faces");
    assert_eq!(
        wasted, 0,
        "{wasted} solves for {rays} rays that cross nothing"
    );
}

/// IMP-02 (issue #1014): a ray found to miss a face's cells crosses no part
/// of the surface: checked against an independent fine mesh of it, built
/// from the surface's own evaluation, every crossing of which lies on a ray
/// found to meet the cells.
#[test]
fn req_imp_02_a_ray_that_misses_the_cells_misses_the_surface() {
    let mut checked = 0usize;
    rays_at_faces(|f, o, dir, max| {
        let tree = f.hull.as_ref().expect("a B-spline face has cells");
        if tree.meets_ray(o, dir, max, f.ray_tolerance()) {
            return;
        }
        let m = 64;
        let at = |i: usize, j: usize| f.eval(i as f64 / m as f64, j as f64 / m as f64).unwrap();
        for i in 0..m {
            for j in 0..m {
                let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
                for tri in [[a, b, c], [a, c, d]] {
                    if let Some(t) = crosses(o, dir, tri) {
                        assert!(
                            !(0.0..=max).contains(&t),
                            "a ray found to miss the cells crosses the surface at {t}"
                        );
                    }
                }
            }
        }
        checked += 1;
    });
    assert!(checked > 150, "only {checked} rays checked");
}

#[test]
fn req_imp_02_normal_cone_holds_the_normals_of_every_cell() {
    // Lane STEPALL-X2, decision 0277: the exact drop passes over a cell
    // whose normal cone keeps the ball off it, so the cone must hold every
    // normal `S_u x S_v` of the cell, split cells included.
    let mut seed = 29;
    let mut cones = 0;
    for _ in 0..30 {
        let p = polynomial(&mut seed);
        let n = Nurbs::new(0, &p).unwrap();
        let tree = hull::HullTree::new(
            (n.pu, n.pv),
            (n.nu, n.nv),
            (&n.uk, &n.vk),
            &n.poles,
            &n.w,
            [0.0, 1.0, 0.0, 1.0],
            5.0,
            6,
        )
        .unwrap();
        let mut nets: Vec<hull::Net> = tree.nets.clone();
        // And the halves a search splits off.
        for net in tree.nets.iter().take(4) {
            let (a, b) = net.split(net.longer_in_u());
            let (c, d) = a.split(!a.longer_in_u());
            nets.extend([b, c, d]);
        }
        for net in &nets {
            let Some((axis, sin_half)) = net.normal_cone() else {
                continue;
            };
            cones += 1;
            assert!((axis.length() - 1.0).abs() < 1e-12);
            let cos = 1.0 - 2.0 * sin_half * sin_half;
            let [u0, u1, v0, v1] = net.uv;
            for i in 0..=8 {
                for j in 0..=8 {
                    // Inside the cell: on a knot the derivatives are one
                    // piece's or the next's.
                    let t = |k: usize| (k as f64 + 0.5) / 9.0;
                    let (u, v) = (u0 + (u1 - u0) * t(i), v0 + (v1 - v0) * t(j));
                    let (_, du, dv) = n.d1(u, v).unwrap();
                    let c = du.cross(dv);
                    if c.length() <= 1e-9 * du.length() * dv.length() {
                        continue;
                    }
                    let got = c.dot(axis) / c.length();
                    assert!(
                        got >= cos - 1e-9,
                        "a normal at {got} leaves a cone of {cos}"
                    );
                }
            }
        }
    }
    assert!(cones > 100, "only {cones} cells had a cone");
}

#[test]
fn req_imp_02_a_rational_cell_has_no_normal_cone() {
    // Weights that differ make S_u no positive combination of the net's
    // differences, so no cone is claimed (decision 0277).
    let mut seed = 31;
    let p = patch(&mut seed);
    let n = Nurbs::new(0, &p).unwrap();
    let tree = hull::HullTree::new(
        (n.pu, n.pv),
        (n.nu, n.nv),
        (&n.uk, &n.vk),
        &n.poles,
        &n.w,
        [0.0, 1.0, 0.0, 1.0],
        5.0,
        6,
    )
    .unwrap();
    let varied = tree.nets.iter().filter(|net| {
        let w: Vec<f64> = net.pts.iter().map(|h| h[3]).collect();
        w.iter().any(|x| (x - w[0]).abs() > 1e-6)
    });
    let mut seen = 0;
    for net in varied {
        seen += 1;
        assert!(net.normal_cone().is_none());
    }
    assert!(seen > 0);
}

#[test]
fn req_imp_02_cell_distance_gradient_is_a_lower_bound_with_its_slope() {
    // The exact drop bounds a cell by Newton steps on this distance, so it
    // must never exceed the distance to the cell, and its gradient must be
    // its slope (decision 0277).
    let mut seed = 37;
    for _ in 0..10 {
        let p = patch(&mut seed);
        let n = Nurbs::new(0, &p).unwrap();
        let tree = hull::HullTree::new(
            (n.pu, n.pv),
            (n.nu, n.nv),
            (&n.uk, &n.vk),
            &n.poles,
            &n.w,
            [0.0, 1.0, 0.0, 1.0],
            5.0,
            6,
        )
        .unwrap();
        for net in tree.nets.iter().take(8) {
            let bound = net.bound();
            let [u0, u1, v0, v1] = net.uv;
            for _ in 0..20 {
                let q = Point3::new(
                    60.0 * lcg(&mut seed) - 10.0,
                    60.0 * lcg(&mut seed) - 10.0,
                    30.0 * lcg(&mut seed) - 10.0,
                );
                let (d, g) = bound.distance_gradient(q);
                let mut nearest = f64::INFINITY;
                for i in 0..=10 {
                    for j in 0..=10 {
                        let (s, _, _) = n
                            .d1(
                                u0 + (u1 - u0) * i as f64 / 10.0,
                                v0 + (v1 - v0) * j as f64 / 10.0,
                            )
                            .unwrap();
                        nearest = nearest.min(s.distance(q));
                    }
                }
                assert!(d <= nearest + 1e-9, "{d} above a cell point at {nearest}");
                assert!(d >= bound.lower(q) - 1e-9);
                if d > 1e-3 {
                    let h = 1e-6;
                    for e in [
                        openchuck_types::geometry::Vec3::new(1.0, 0.0, 0.0),
                        openchuck_types::geometry::Vec3::new(0.0, 1.0, 0.0),
                        openchuck_types::geometry::Vec3::new(0.0, 0.0, 1.0),
                    ] {
                        let slope = (bound.distance_gradient(q + e * h).0
                            - bound.distance_gradient(q + e * -h).0)
                            / (2.0 * h);
                        assert!(
                            (slope - g.dot(e)).abs() < 1e-4,
                            "slope {slope} gradient {}",
                            g.dot(e)
                        );
                    }
                }
            }
        }
    }
}

/// The outlines of decision 0338 as profiles: a tapered ball, a flat end,
/// and a V-bit with a flat at its tip.
fn outlines() -> Vec<openchuck_types::tool::profile::RevolvedProfile> {
    use openchuck_types::tool::profile::{ProfilePoint, ProfileSegment, ToolProfile};
    let p = |segments| ToolProfile { segments }.validate().unwrap();
    let a = 5.0_f64.to_radians();
    let (tr, tz) = (0.25 * a.cos(), 0.25 * (1.0 - a.sin()));
    vec![
        p(vec![
            ProfileSegment::Arc {
                to: ProfilePoint::new(tr, tz),
                centre: ProfilePoint::new(0.0, 0.25),
            },
            ProfileSegment::Line {
                to: ProfilePoint::new(1.5875, tz + (1.5875 - tr) / a.tan()),
            },
        ]),
        p(vec![
            ProfileSegment::Line {
                to: ProfilePoint::new(1.0, 0.0),
            },
            ProfileSegment::Line {
                to: ProfilePoint::new(1.0, 4.0),
            },
        ]),
        p(vec![
            ProfileSegment::Line {
                to: ProfilePoint::new(0.4, 0.0),
            },
            ProfileSegment::Line {
                to: ProfilePoint::new(2.0, 1.9),
            },
        ]),
    ]
}

#[test]
fn req_op_12_the_outline_bound_is_never_below_a_lift_in_its_box() {
    // Decision 0338: the outline drop passes over a box only on a proven
    // bound, so the bound must hold every point of the box the tool can
    // reach; and it should be close for a small box (it is exact for the
    // box), which is what lets the search settle.
    use super::hull::Para;
    use super::outline::{Outline, Search};
    use crate::cutter::ToolLine;
    use openchuck_types::geometry::{UnitVec3, Vec3};
    let mut seed = 5;
    for profile in outlines() {
        let tool = Outline::new(&profile).unwrap();
        let mut close = 0;
        for _ in 0..400 {
            let axis = UnitVec3::new(Vec3::new(
                lcg(&mut seed) - 0.5,
                lcg(&mut seed) - 0.5,
                lcg(&mut seed) - 0.5,
            ))
            .unwrap();
            let line = ToolLine {
                origin: Point3::new(lcg(&mut seed), lcg(&mut seed), lcg(&mut seed)),
                axis,
            };
            let search = Search::new(&tool, &line);
            // A box of random size and turn near the line.
            let size = 10f64.powf(-3.0 + 3.5 * lcg(&mut seed));
            let x = UnitVec3::new(Vec3::new(
                lcg(&mut seed) - 0.5,
                lcg(&mut seed) - 0.5,
                lcg(&mut seed) - 0.5,
            ))
            .unwrap()
            .get();
            let s = Vec3::new(0.3, 0.9, -0.2);
            let y = UnitVec3::new(s - x * s.dot(x)).unwrap().get();
            let b = Para {
                centre: Point3::new(
                    2.0 * lcg(&mut seed) - 0.5,
                    2.0 * lcg(&mut seed) - 0.5,
                    2.0 * lcg(&mut seed) - 0.5,
                ),
                axes: [x, y, x.cross(y)],
                half: [
                    size * lcg(&mut seed),
                    size * lcg(&mut seed),
                    size * lcg(&mut seed) * 0.2,
                ],
            };
            let top = search.top_for_test(&b);
            let n = 14;
            for i in 0..=n {
                for j in 0..=n {
                    for k in 0..=n {
                        let t = |m: usize| 2.0 * m as f64 / n as f64 - 1.0;
                        let p = b.centre
                            + b.axes[0] * (t(i) * b.half[0])
                            + b.axes[1] * (t(j) * b.half[1])
                            + b.axes[2] * (t(k) * b.half[2]);
                        if let Some(l) = search.lift_for_test(p) {
                            let top = top.unwrap_or_else(|| panic!("no bound, lift {l}"));
                            assert!(top >= l - 1e-12, "bound {top} below lift {l}");
                        }
                    }
                }
            }
            // The bound is exact for the box (the minimax theorem): a box
            // shrunk to its middle has the middle's lift for its bound.
            let point = Para {
                half: [0.0; 3],
                ..b
            };
            if let Some(l) = search.lift_for_test(b.centre) {
                let t = search.top_for_test(&point).unwrap();
                assert!(t >= l - 1e-12 && t - l <= 1e-9, "point bound {t}, lift {l}");
                close += 1;
            }
        }
        assert!(close > 40, "{close}");
    }
}

/// A trim segment from `a` to `b`; only (u, v) matters to the loop tests.
fn seg(a: (f64, f64), b: (f64, f64)) -> super::trim::Segment {
    super::trim::Segment {
        a,
        b,
        centre: Point3::ORIGIN,
        radius: 0.0,
        ends: (Point3::ORIGIN, Point3::ORIGIN),
        bend: 0.0,
    }
}

/// A thin loop: the rectangle u 0 to 1, v 0 to `h`, its long sides one
/// segment each and its short sides `n` segments each, so the v strips are
/// far thinner than the tolerance the edge test may use.
fn thin_loop(h: f64, n: usize) -> Vec<super::trim::Segment> {
    let mut out = vec![seg((0.0, 0.0), (1.0, 0.0))];
    out.extend((0..n).map(|k| {
        let (v0, v1) = (h * k as f64 / n as f64, h * (k + 1) as f64 / n as f64);
        seg((1.0, v0), (1.0, v1))
    }));
    out.push(seg((1.0, h), (0.0, h)));
    out.extend((0..n).map(|k| {
        let (v0, v1) = (
            h * (n - k) as f64 / n as f64,
            h * (n - k - 1) as f64 / n as f64,
        );
        seg((0.0, v0), (0.0, v1))
    }));
    out
}

/// The edge test over every segment, with no index.
fn on_a_loop_by_every_segment(
    segments: &[super::trim::Segment],
    (u, v): (f64, f64),
    (tu, tv): (f64, f64),
) -> bool {
    segments.iter().any(|s| {
        let (x, y) = ((u - s.a.0) / tu, (v - s.a.1) / tv);
        let (ex, ey) = ((s.b.0 - s.a.0) / tu, (s.b.1 - s.a.1) / tv);
        let l2 = ex * ex + ey * ey;
        let t = if l2 > 0.0 {
            ((x * ex + y * ey) / l2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (x - t * ex).hypot(y - t * ey) <= 1.0
    })
}

/// IMP-02 (issue #1139): a point within the tolerance band of a loop's edge
/// is on the loop when that band spans several v strips, as on a thin loop
/// whose strips are thinner than the tolerance. Only the point's own strip
/// was searched, so the long edge a few strips away was missed.
#[test]
fn req_imp_02_a_thin_loop_s_edge_is_found_across_the_whole_tolerance_band() {
    let (h, n) = (1e-3, 200);
    let index = super::trim::TrimIndex::new(thin_loop(h, n));
    // 402 segments make 100 strips, each h / 100 high.
    let dv = h / 100.0;
    // Three strips above the long edge at v 0, with a tolerance of five.
    assert!(index.on_a_loop(0.5, 3.0 * dv, 1e-3, 5.0 * dv));
    // And three strips below the long edge at v h.
    assert!(index.on_a_loop(0.5, h - 3.0 * dv, 1e-3, 5.0 * dv));
    // Beyond the band it is not on the loop.
    assert!(!index.on_a_loop(0.5, 6.0 * dv, 1e-3, 5.0 * dv));
}

/// IMP-02 (issue #1139): the indexed edge test gives the answer that
/// testing every segment gives, whatever the tolerance's size against the
/// strips, inside the loops' v range and beyond it.
#[test]
fn req_imp_02_the_edge_test_matches_every_segment_whatever_the_tolerance() {
    let mut seed = 1139;
    for &(h, n) in &[(1e-3, 200), (1.0, 40), (1e-6, 1000)] {
        let segments = thin_loop(h, n);
        let index = super::trim::TrimIndex::new(segments.clone());
        for _ in 0..2000 {
            let u = -0.2 + 1.4 * lcg(&mut seed);
            let v = h * (-0.5 + 2.0 * lcg(&mut seed));
            let tu = 1e-4 + 0.1 * lcg(&mut seed);
            let tv = h * (1e-4 + 0.5 * lcg(&mut seed));
            assert_eq!(
                index.on_a_loop(u, v, tu, tv),
                on_a_loop_by_every_segment(&segments, (u, v), (tu, tv)),
                "at ({u}, {v}) with tolerances ({tu}, {tv}), h {h}"
            );
        }
    }
}

/// The exact-face error of a part's triangles is the one long cost of a STEP
/// part's Thorough gouge check (issue #1161: about three minutes on the
/// owner's tree, built again for each operation). Surfaces made over one
/// base share it, whatever each one's own drop settings.
#[test]
fn req_nfr_04_surfaces_over_one_base_build_the_gap_data_once() {
    use super::BrepSurface;
    use crate::surface::SurfaceSource;
    let model = openchuck_testkit::brep::shouldered_shaft(4);
    let first = BrepSurface::new(&model).unwrap();
    let second = BrepSurface::from_base(first.base())
        .with_exact_drops(true)
        .with_refined_placement(Some(0.05));
    assert!(!first.exact_drops());
    assert!(second.exact_drops());
    assert_eq!(first.refined_placement(), None);
    assert_eq!(second.refined_placement(), Some(0.05));
    let one = first.tool_gap_accuracy();
    assert_eq!(first.gap_data_builds(), 1);
    let two = second.tool_gap_accuracy();
    assert_eq!(one.to_bits(), two.to_bits());
    assert_eq!(second.gap_data_builds(), 1, "the second reused the first's");
    // A surface built alone has its own.
    let alone = BrepSurface::new(&model).unwrap();
    assert_eq!(alone.gap_data_builds(), 0);
    assert_eq!(alone.tool_gap_accuracy().to_bits(), one.to_bits());
}

/// Runs `f` on a pool of `threads` threads, failing the test instead of hanging
/// when it does not return.
fn on_pool<R: Send + 'static>(threads: usize, f: impl FnOnce() -> R + Send + 'static) -> R {
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let _ = tx.send(pool.install(f));
    });
    rx.recv_timeout(std::time::Duration::from_secs(120))
        .expect("the work on a small pool did not finish: a worker waiting inside the gap or refinement build took up a job over the same base and re-entered it")
}

/// A worker waiting for a parallel build may take up another queued job, and
/// since issue #1161 that job can share the same base. The gap data is built
/// outside its `OnceLock` initialiser, so the second job's own build, begun
/// on the same thread in the middle of the first, finishes: on a pool of one
/// thread both return, with one build published.
#[test]
fn req_nfr_04_a_job_taken_up_during_the_gap_build_over_the_same_base_finishes() {
    use super::{BrepSurface, REENTER};
    use crate::surface::SurfaceSource;
    let model = openchuck_testkit::brep::shouldered_shaft(8);
    let first = BrepSurface::new(&model).unwrap();
    let second = BrepSurface::from_base(first.base());
    let (one, builds) = on_pool(1, move || {
        REENTER.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                second.tool_gap_accuracy();
            }));
        });
        (first.tool_gap_accuracy(), first.gap_data_builds())
    });
    assert!(one > 0.0);
    assert_eq!(builds, 1, "one build published");
}

/// The same for a refinement: a job taken up while one is built, asking for
/// the same target, does not meet the lock the first holds.
#[test]
fn req_nfr_04_a_job_taken_up_during_a_refinement_over_the_same_base_finishes() {
    use super::{BrepSurface, REENTER};
    let model = openchuck_testkit::brep::shouldered_shaft(8);
    let first = BrepSurface::new(&model).unwrap();
    let second = BrepSurface::from_base(first.base());
    // The gap data first, so the hook fires in the refinement alone.
    first.gap_data();
    let (a, kept) = on_pool(1, move || {
        REENTER.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                assert!(second.refined_for(0.05).is_some());
            }));
        });
        let a = first.refined_for(0.05);
        (a.is_some(), first.shared.refined.lock().unwrap().len())
    });
    assert!(a);
    assert_eq!(kept, 1, "one refinement kept for the one target");
}
/// A base keeps only the last few refined tessellations; one still in use
/// stays alive through its `Arc`, and asking again for a dropped target
/// builds it again.
#[test]
fn req_nfr_04_a_base_keeps_a_bounded_number_of_refinements() {
    use super::{BrepSurface, KEPT_REFINEMENTS};
    let model = openchuck_testkit::brep::shouldered_shaft(4);
    let surface = BrepSurface::new(&model).unwrap();
    let targets: Vec<f64> = (1..=KEPT_REFINEMENTS + 3)
        .map(|k| 0.01 * k as f64)
        .collect();
    let first = surface.refined_for(targets[0]).unwrap();
    for &t in &targets[1..] {
        assert!(surface.refined_for(t).is_some());
        assert!(surface.shared.refined.lock().unwrap().len() <= KEPT_REFINEMENTS);
    }
    assert_eq!(
        surface.shared.refined.lock().unwrap().len(),
        KEPT_REFINEMENTS
    );
    // The oldest was dropped from the base but its holder still has it.
    assert!(!first.0.mesh.triangles.is_empty());
    let again = surface.refined_for(targets[0]).unwrap();
    assert!(!std::sync::Arc::ptr_eq(&first, &again), "built again");
}

/// Issue #1116, review: refinement can stop short of its placement target
/// (its caps on triangles and rounds), leaving triangles further from their
/// faces than the target. A flat end placed on such a triangle rests further
/// from the exact face than the target, so a set must allow for the error
/// the placement reached, not the target alone: otherwise an Avoid set
/// misses its own face and the cut is allowed. The cap here stops
/// refinement before its first split, so drops rest on the import's
/// chords, 0.0054 mm inside a cylinder of 96 sides of radius 10.
#[test]
fn req_op_02_req_op_12_an_avoid_set_refuses_a_contact_where_refinement_stopped_short() {
    use super::BrepSurface;
    use crate::cutter::ToolLine;
    use crate::refine::TEST_MAX_TRIANGLES;
    use crate::region::{ON_SURFACE, RegionConstraint};
    use crate::surface::SurfaceSource;
    use openchuck_types::brep::FaceId;
    use openchuck_types::geometry::{UnitVec3, Vec3};
    use openchuck_types::tool::profile::{ProfilePoint, ProfileSegment, ToolProfile};
    let target = 0.003_125;
    TEST_MAX_TRIANGLES.with(|c| c.set(Some(0)));
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let part = BrepSurface::new(&model)
        .unwrap()
        .with_refined_placement(Some(target));
    let ids: Vec<FaceId> = model.faces.iter().map(|f| f.id).collect();
    let middle = BrepSurface::with_faces(&model, &ids[1..2])
        .unwrap()
        .with_refined_placement(Some(target));
    // The premise: refinement stopped with its triangles over the target.
    let reached = middle
        .placement_mesh()
        .map_or_else(|| middle.gap_data().largest, |r| r.0.largest);
    assert!(reached > target, "refinement met its target: {reached}");
    let avoid = RegionConstraint {
        avoid: Some(&middle),
        ..RegionConstraint::default()
    };
    let flat = ToolProfile {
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
    .unwrap();
    let mut over = 0;
    for i in 0..48 {
        // Along the middle band, round two of the 96 sides, each line 3 mm
        // off the bar's axis, so that the flat end's rim meets the triangles
        // inside them.
        let (s, c) = (7.5 * f64::from(i) / 48.0).to_radians().sin_cos();
        let line = ToolLine {
            origin: Point3::new(12.0 + 6.0 * f64::from(i) / 48.0, -3.0 * s, 3.0 * c),
            axis: UnitVec3::new(Vec3::new(0.0, c, s)).unwrap(),
        };
        let c = part.drop_tool(&flat, &line).unwrap();
        // A contact further from the face than the target allows.
        if !middle.within(c.contact, ON_SURFACE + target) {
            over += 1;
        }
        assert!(
            !avoid.allows(c.contact, c.tip, &flat, &line),
            "an avoid set misses its own face's contact {c:?}"
        );
    }
    assert!(
        over > 0,
        "no contact was further than the target from its face"
    );
    assert!(middle.contact_accuracy() >= reached);
    TEST_MAX_TRIANGLES.with(|c| c.set(None));
}

/// OP-02, OP-12 (issue #1255): the part and a set refine on their own, so
/// the part's refinement can stop short of the target (its caps) while the
/// smaller set's reaches it. A contact dropped on the part then lies up to
/// the error the **part** reached off the exact faces, and the set's own
/// accuracy, the target, does not cover it. A constraint told which surface
/// the contacts were dropped on allows for that surface's accuracy too: an
/// avoid set refuses its face's contacts, a region holds them and a check
/// set's touch is found. The part here is capped before its first split
/// (the import's chords, 0.0054 mm inside a cylinder of 96 sides of radius
/// 10); the set is not capped and meets the target of 0.003125 mm.
#[test]
fn req_op_02_req_op_12_a_set_allows_for_the_error_the_part_s_placement_reached() {
    use super::BrepSurface;
    use crate::cutter::ToolLine;
    use crate::refine::TEST_MAX_TRIANGLES;
    use crate::region::{ON_SURFACE, RegionConstraint};
    use crate::surface::SurfaceSource;
    use openchuck_types::brep::FaceId;
    use openchuck_types::geometry::{UnitVec3, Vec3};
    use openchuck_types::tool::profile::{ProfilePoint, ProfileSegment, ToolProfile};
    let target = 0.003_125;
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let ids: Vec<FaceId> = model.faces.iter().map(|f| f.id).collect();
    let flat = ToolProfile {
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
    .unwrap();
    // Along the middle band, round two of the 96 sides, each line 3 mm off
    // the bar's axis, so that the flat end's rim meets the triangles inside
    // them.
    let lines: Vec<ToolLine> = (0..48)
        .map(|i| {
            let (s, c) = (7.5 * f64::from(i) / 48.0).to_radians().sin_cos();
            ToolLine {
                origin: Point3::new(12.0 + 6.0 * f64::from(i) / 48.0, -3.0 * s, 3.0 * c),
                axis: UnitVec3::new(Vec3::new(0.0, c, s)).unwrap(),
            }
        })
        .collect();
    let surfaces = |cap: Option<usize>| {
        // The part is refined under the cap (its first drop builds the
        // refinement), the set with none.
        TEST_MAX_TRIANGLES.with(|c| c.set(cap));
        let part = BrepSurface::new(&model)
            .unwrap()
            .with_refined_placement(Some(target));
        let part_accuracy = part.contact_accuracy();
        TEST_MAX_TRIANGLES.with(|c| c.set(None));
        let middle = BrepSurface::with_faces(&model, &ids[1..2])
            .unwrap()
            .with_refined_placement(Some(target));
        let rest = BrepSurface::with_faces(&model, &[ids[0], ids[2]])
            .unwrap()
            .with_refined_placement(Some(target));
        // The premise: the set met its target, whatever the part did.
        assert!(middle.contact_accuracy().to_bits() == target.to_bits());
        assert!(rest.contact_accuracy().to_bits() == target.to_bits());
        (part, part_accuracy, middle, rest)
    };

    // The part stopped short; the set did not.
    let (part, part_accuracy, middle, rest) = surfaces(Some(0));
    assert!(part_accuracy > target, "the part met its target");
    let on_part: [&dyn SurfaceSource; 1] = [&part];
    let sets_alone = RegionConstraint {
        avoid: Some(&middle),
        ..RegionConstraint::default()
    };
    let avoid = RegionConstraint {
        placed_on: &on_part,
        ..sets_alone
    };
    let region = RegionConstraint {
        region: Some(&middle),
        outside: Some(&rest),
        placed_on: &on_part,
        ..RegionConstraint::default()
    };
    let check = RegionConstraint {
        check: Some(&middle),
        placed_on: &on_part,
        ..RegionConstraint::default()
    };
    let (mut over, mut missed) = (0, 0);
    for line in &lines {
        let c = part.drop_tool(&flat, line).unwrap();
        // A contact further from the face than the set's accuracy allows.
        if !middle.within(c.contact, ON_SURFACE + target) {
            over += 1;
        }
        // The set's accuracy alone lets it through the avoid set.
        if sets_alone.allows(c.contact, c.tip, &flat, line) {
            missed += 1;
        }
        assert!(
            !avoid.allows(c.contact, c.tip, &flat, line),
            "an avoid set misses its own face's contact {c:?}"
        );
        assert!(
            region.allows(c.contact, c.tip, &flat, line),
            "a region set refuses its own face's contact {c:?}"
        );
        assert!(
            !check.allows(c.contact, c.tip, &flat, line),
            "a check set misses the tool's touch {c:?}"
        );
    }
    assert!(
        over > 0,
        "no contact was further than the target from its face"
    );
    assert!(missed > 0, "the set's own accuracy refused every contact");
    // A contact on another band is neither in the region nor on the avoid
    // set.
    let line = ToolLine {
        origin: Point3::new(5.0, 0.0, 3.0),
        axis: UnitVec3::new(Vec3::new(0.0, 1.0, 0.0)).unwrap(),
    };
    let c = part.drop_tool(&flat, &line).unwrap();
    assert!(avoid.allows(c.contact, c.tip, &flat, &line));
    assert!(!region.allows(c.contact, c.tip, &flat, &line));
    // The scope of the hidden-area report allows for the part as well: a
    // point of the part's surface as far off the avoided face as the part's
    // error is on it, and a point further off is not.
    let slack = 0.1;
    let off = |by: f64| Point3::new(15.0, 0.0, 10.0 + by);
    assert!(part_accuracy - target > 1e-3, "{part_accuracy}");
    let between = off(slack + ON_SURFACE + target + 1e-3);
    assert!(sets_alone.reports(between, slack + ON_SURFACE, &middle));
    assert!(!sets_alone.reports(between, slack + ON_SURFACE, &part));
    assert!(sets_alone.reports(
        off(slack + ON_SURFACE + part_accuracy + 1e-3),
        slack + ON_SURFACE,
        &part
    ));
    let held = RegionConstraint {
        region: Some(&middle),
        ..RegionConstraint::default()
    };
    assert!(!held.reports(between, slack + ON_SURFACE, &middle));
    assert!(held.reports(between, slack + ON_SURFACE, &part));

    // Neither stopped short: naming the part changes no answer.
    let (part, part_accuracy, middle, rest) = surfaces(None);
    assert!(part_accuracy.to_bits() == target.to_bits());

    // A leave zone is a surface of its own that the tool is dropped on in
    // the part's place. Here the part met its target and the zone, the
    // middle band again, stopped short: naming the part alone lets a
    // contact dropped on the zone through the avoid set; naming the zone
    // as well refuses every one, and the region holds them.
    TEST_MAX_TRIANGLES.with(|c| c.set(Some(0)));
    let zone = BrepSurface::with_faces(&model, &ids[1..2])
        .unwrap()
        .with_refined_placement(Some(target));
    assert!(zone.contact_accuracy() > target, "the zone met its target");
    TEST_MAX_TRIANGLES.with(|c| c.set(None));
    let on_part: [&dyn SurfaceSource; 1] = [&part];
    let on_both: [&dyn SurfaceSource; 2] = [&part, &zone];
    let avoid = |placed_on| RegionConstraint {
        avoid: Some(&middle),
        placed_on,
        ..RegionConstraint::default()
    };
    let region = RegionConstraint {
        region: Some(&middle),
        outside: Some(&rest),
        placed_on: &on_both,
        ..RegionConstraint::default()
    };
    let mut missed = 0;
    for line in &lines {
        let c = zone.drop_tool(&flat, line).unwrap();
        if avoid(&on_part).allows(c.contact, c.tip, &flat, line) {
            missed += 1;
        }
        assert!(
            !avoid(&on_both).allows(c.contact, c.tip, &flat, line),
            "an avoid set misses a contact dropped on a zone {c:?}"
        );
        assert!(
            region.allows(c.contact, c.tip, &flat, line),
            "a region set refuses a contact dropped on a zone {c:?}"
        );
    }
    assert!(missed > 0, "the part's accuracy refused every zone contact");
    // The hidden-area scope counts the named surfaces with the part.
    assert!(avoid(&on_part).reports(between, slack + ON_SURFACE, &part));
    assert!(!avoid(&on_both).reports(between, slack + ON_SURFACE, &part));
    for (with, without) in [
        RegionConstraint {
            avoid: Some(&middle),
            ..RegionConstraint::default()
        },
        RegionConstraint {
            region: Some(&middle),
            outside: Some(&rest),
            ..RegionConstraint::default()
        },
        RegionConstraint {
            check: Some(&middle),
            ..RegionConstraint::default()
        },
    ]
    .map(|c| {
        (
            RegionConstraint {
                placed_on: &on_part,
                ..c
            },
            c,
        )
    }) {
        for line in &lines {
            let c = part.drop_tool(&flat, line).unwrap();
            assert_eq!(
                with.allows(c.contact, c.tip, &flat, line),
                without.allows(c.contact, c.tip, &flat, line),
                "{c:?}"
            );
        }
    }
}

/// IMP-02, GC-07 (issue #1217): the ray cull pads every box by the grid
/// solve's own tolerance. On a face 100,000 mm across with a 0.01 mm knot
/// span at its corner, the solve accepts a crossing whose residual is up to
/// about 1.4e-7 mm (its tolerance grows with the face), while the corner
/// cell's boxes were padded by only about 2e-9 mm (they grow with the cell).
/// A ray passing 7e-8 mm beside the corner was culled although the grid
/// solve finds it crossing: the culled query gives the grid's crossings.
#[test]
fn req_imp_02_the_ray_cull_keeps_a_near_miss_the_solve_accepts_on_a_large_face() {
    use openchuck_types::brep::{BrepFace, FaceId, Surface};
    use openchuck_types::geometry::Vec3;
    let side = 100_000.0;
    // A plane at z = 0, of degree 1, with a knot 0.01 mm in from its corner
    // along both directions.
    let at = [0.0, 0.01, side];
    let mut poles = Vec::new();
    for x in at {
        for y in at {
            poles.push(Point3::new(x, y, 0.0));
        }
    }
    let knots = vec![0.0, 0.0, 0.01 / side, 1.0, 1.0];
    let geometry = Surface::BSpline(BSplinePatch {
        degree_u: 1,
        degree_v: 1,
        knots_u: knots.clone(),
        knots_v: knots,
        poles_u: 3,
        poles_v: 3,
        poles,
        weights: vec![1.0; 9],
    });
    let face = super::ExactFace::new(&BrepFace {
        id: FaceId(3),
        surface: geometry.kind(),
        body: 0,
        edges: vec![],
        geometry,
        reversed: false,
        uv_bounds: [0.0, 1.0, 0.0, 1.0],
        trims: vec![],
        tessellation: openchuck_types::mesh::TriangleMesh {
            vertices: vec![
                Point3::new(0.0, 0.0, 0.0),
                Point3::new(side, 0.0, 0.0),
                Point3::new(side, side, 0.0),
                Point3::new(0.0, side, 0.0),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3]],
        },
    })
    .unwrap();
    let super::Geometry::Nurbs(n, g) = &face.geometry else {
        panic!("a B-spline face");
    };
    // Down past the corner, 5e-8 mm outside both of its edges.
    let miss = 5e-8;
    let (o, dir, max) = (
        Point3::new(-miss, -miss, 1.0),
        Vec3::new(0.0, 0.0, -1.0),
        2.0,
    );
    let grid = face.nurbs_ray_from_grid(n, g, o, dir, max);
    // The premise: the grid's solve takes the near miss as a crossing.
    assert_eq!(grid.len(), 1, "the grid's solve finds {grid:?}");
    assert!(face.ray_tolerance() > miss * std::f64::consts::SQRT_2);
    let got = face.nurbs_ray(n, g, o, dir, max);
    let bits = |v: &[(f64, f64, f64, Point3)]| {
        v.iter()
            .map(|h| [h.0, h.1, h.2, h.3.x, h.3.y, h.3.z].map(f64::to_bits))
            .collect::<Vec<_>>()
    };
    assert_eq!(bits(&got), bits(&grid), "the culled query differs");
}

/// UI-09 (issue #1205): a cancel while a STEP part's refined tessellation is
/// built is seen within the refinement, not when it ends: the refinement
/// stops at the next round (or batch of splits), gives nothing, and keeps
/// nothing, so a later job over the same base builds the whole mesh, the
/// same as one never cancelled.
#[test]
fn req_ui_09_a_cancel_during_a_refinement_stops_it_and_keeps_nothing() {
    use super::BrepSurface;
    use crate::refine::{RoundHook, TEST_ROUND};
    use openchuck_types::job::CancelToken;
    use std::cell::Cell;
    use std::rc::Rc;
    let model = openchuck_testkit::brep::shouldered_shaft(8);
    let target = 0.0025;
    let rounds = Rc::new(Cell::new(0_u32));
    let counted = Rc::clone(&rounds);
    let set_hook = |f: Option<RoundHook>| TEST_ROUND.with(|h| *h.borrow_mut() = f);
    // The reference, never cancelled, and how many rounds it takes.
    set_hook(Some(Box::new(move |_| counted.set(counted.get() + 1))));
    let whole = BrepSurface::new(&model)
        .unwrap()
        .refined_for(target)
        .unwrap();
    set_hook(None);
    let full_rounds = rounds.get();
    assert!(
        full_rounds >= 3,
        "the fixture refines in {full_rounds} rounds"
    );
    // A job cancelled as its second round starts.
    let cancel = CancelToken::new();
    let surface = BrepSurface::new(&model)
        .unwrap()
        .with_cancel(cancel.clone());
    let later = BrepSurface::from_base(surface.base());
    surface.gap_data();
    rounds.set(0);
    let counted = Rc::clone(&rounds);
    set_hook(Some(Box::new(move |round| {
        counted.set(counted.get() + 1);
        if round == 1 {
            cancel.cancel();
        }
    })));
    let got = surface.refined_for(target);
    set_hook(None);
    assert!(got.is_none(), "a cancelled refinement gave a mesh");
    assert_eq!(rounds.get(), 2, "it went on after the cancel");
    assert!(
        surface.shared.refined.lock().unwrap().is_empty(),
        "a cancelled refinement was kept"
    );
    // Asked again once cancelled, it starts no work.
    rounds.set(0);
    let counted = Rc::clone(&rounds);
    set_hook(Some(Box::new(move |_| counted.set(counted.get() + 1))));
    assert!(surface.refined_for(target).is_none());
    set_hook(None);
    assert_eq!(rounds.get(), 0);
    // A later job over the same base builds the whole mesh.
    let again = later.refined_for(target).unwrap();
    assert_eq!(again.0.mesh, whole.0.mesh);
    assert_eq!(
        again
            .0
            .errors
            .iter()
            .map(|e| e.to_bits())
            .collect::<Vec<_>>(),
        whole
            .0
            .errors
            .iter()
            .map(|e| e.to_bits())
            .collect::<Vec<_>>()
    );
}

/// Issue #1204: where refinement stops at its caps with a triangle still
/// further from its face than the placement's target, the surface says so,
/// with the error the refined tessellation reached; once refined within the
/// target, or before any refinement was built, it says nothing. Asking
/// builds nothing.
#[test]
fn req_op_12_a_placement_refinement_stopped_at_its_caps_says_how_close_it_came() {
    use super::BrepSurface;
    use crate::cutter::ToolLine;
    use crate::refine::TEST_MAX_TRIANGLES;
    use crate::surface::SurfaceSource;
    use openchuck_types::geometry::{UnitVec3, Vec3};
    use openchuck_types::tool::profile::{ProfilePoint, ProfileSegment, ToolProfile};
    let target = 0.003_125;
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let flat = ToolProfile {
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
    .unwrap();
    let line = ToolLine {
        origin: Point3::new(15.0, 0.0, 30.0),
        axis: UnitVec3::new(Vec3::new(0.0, 0.0, -1.0)).unwrap(),
    };
    let with_cap = |cap: Option<usize>| {
        TEST_MAX_TRIANGLES.with(|c| c.set(cap));
        let part = BrepSurface::new(&model)
            .unwrap()
            .with_refined_placement(Some(target));
        let before = part.placement_shortfall();
        assert!(part.drop_tool(&flat, &line).is_some());
        let after = part.placement_shortfall();
        TEST_MAX_TRIANGLES.with(|c| c.set(None));
        (part, before, after)
    };
    // Capped before the first split: the import's chords, 0.0054 mm inside
    // a cylinder of 96 sides of radius 10.
    let (part, before, after) = with_cap(Some(0));
    assert_eq!(before, None, "nothing was refined yet");
    let short = after.expect("refinement stopped short and said nothing");
    assert!(short.target.to_bits() == target.to_bits());
    assert!(short.reached > target, "{short:?}");
    assert!(part.contact_accuracy() >= short.reached);
    // Uncapped, the same part meets its target and says nothing.
    let (_, _, after) = with_cap(None);
    assert_eq!(after, None);
    // With no refined placement there is nothing to say.
    assert_eq!(
        BrepSurface::new(&model).unwrap().placement_shortfall(),
        None
    );
}

/// Issue #1204: the shortfall is still reported once the placement's
/// refinement has left the base's cache (the gap queries of this or another
/// operation over the same base refine to their own targets, and the base
/// keeps only the last few), and asking for it builds nothing again.
#[test]
fn req_op_12_a_placement_shortfall_outlives_its_refinement_in_the_cache() {
    use super::{BrepSurface, KEPT_REFINEMENTS};
    use crate::cutter::ToolLine;
    use crate::refine::{TEST_MAX_TRIANGLES, TEST_ROUND};
    use crate::surface::SurfaceSource;
    use openchuck_types::geometry::{UnitVec3, Vec3};
    use openchuck_types::tool::profile::{ProfilePoint, ProfileSegment, ToolProfile};
    let target = 0.003_125;
    let model = openchuck_testkit::brep::banded_cylinder(10.0, 30.0, &[10.0, 20.0]);
    let flat = ToolProfile {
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
    .unwrap();
    let line = ToolLine {
        origin: Point3::new(15.0, 0.0, 30.0),
        axis: UnitVec3::new(Vec3::new(0.0, 0.0, -1.0)).unwrap(),
    };
    TEST_MAX_TRIANGLES.with(|c| c.set(Some(0)));
    let part = BrepSurface::new(&model)
        .unwrap()
        .with_refined_placement(Some(target));
    assert!(part.drop_tool(&flat, &line).is_some());
    // Another surface over the same base refines to other targets, as the
    // gap queries do, until the placement's refinement is dropped.
    let other = BrepSurface::from_base(part.base());
    for k in 0..KEPT_REFINEMENTS {
        assert!(other.refined_for(0.002 / (k as f64 + 1.0)).is_some());
    }
    assert!(
        !part
            .shared
            .refined
            .lock()
            .unwrap()
            .iter()
            .any(|(k, _)| *k == target.to_bits()),
        "the placement's refinement is still kept"
    );
    let rounds = std::rc::Rc::new(std::cell::Cell::new(0_u32));
    let seen = std::rc::Rc::clone(&rounds);
    TEST_ROUND.with(|h| *h.borrow_mut() = Some(Box::new(move |_| seen.set(seen.get() + 1))));
    let short = part.placement_shortfall();
    TEST_ROUND.with(|h| *h.borrow_mut() = None);
    TEST_MAX_TRIANGLES.with(|c| c.set(None));
    let short = short.expect("the shortfall was lost with the cached refinement");
    assert!(short.reached > target, "{short:?}");
    assert_eq!(rounds.get(), 0, "asking refined again");
}

/// UI-09 (issue #1205): a cancel that comes while the refinement measures
/// its last round or finishes its mesh gives nothing too, and nothing is
/// kept; with no cancel the same refinement is kept as before.
#[test]
fn req_ui_09_a_cancel_during_the_last_measure_keeps_nothing() {
    use super::BrepSurface;
    use crate::refine::{FINISHED, TEST_ROUND};
    use openchuck_types::job::CancelToken;
    let model = openchuck_testkit::brep::shouldered_shaft(8);
    let target = 0.0025;
    let cancel = CancelToken::new();
    let surface = BrepSurface::new(&model)
        .unwrap()
        .with_cancel(cancel.clone());
    let later = BrepSurface::from_base(surface.base());
    let finished = std::rc::Rc::new(std::cell::Cell::new(false));
    let seen = std::rc::Rc::clone(&finished);
    TEST_ROUND.with(|h| {
        *h.borrow_mut() = Some(Box::new(move |round| {
            if round == FINISHED {
                seen.set(true);
                cancel.cancel();
            }
        }));
    });
    let got = surface.refined_for(target);
    TEST_ROUND.with(|h| *h.borrow_mut() = None);
    assert!(finished.get(), "the refinement never finished");
    assert!(
        got.is_none(),
        "a refinement cancelled as it finished gave a mesh"
    );
    assert!(
        surface.shared.refined.lock().unwrap().is_empty(),
        "a refinement cancelled as it finished was kept"
    );
    // With no cancel flag, the refinement is kept.
    assert!(later.refined_for(target).is_some());
    let kept = later.shared.refined.lock().unwrap();
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].0, target.to_bits());
}
