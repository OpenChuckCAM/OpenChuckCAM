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

/// The signed distances from the exact face of points across triangle `t`,
/// positive outside the material, on a dense grid of its own (not the
/// sample grid of the error): their least and most.
fn signed_range(face: &super::ExactFace, t: &[Point3; 3]) -> (f64, f64) {
    let n = 40;
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for i in 0..=n {
        for j in 0..=(n - i) {
            let (a, b) = (f64::from(i) / f64::from(n), f64::from(j) / f64::from(n));
            let p = t[0] + (t[1] - t[0]) * a + (t[2] - t[0]) * b;
            let c = face.closest_within(p, f64::MAX).unwrap();
            let s = (p - c.point.point).dot(c.point.normal.get());
            lo = lo.min(s);
            hi = hi.max(s);
        }
    }
    (lo, hi)
}

#[test]
fn req_op_12_a_triangle_s_band_holds_its_face_on_the_side_it_bends() {
    // A blank with a hole through it: the blank's round face is convex,
    // so it bulges out past its chords and lies above its triangles only;
    // the hole's wall is concave and lies below its triangles only (the
    // owner's answer of 27 Nov 2026: the error taken one way). Every
    // triangle's band holds the face's signed distances measured densely
    // across it, and its wider side is the triangle's error.
    use openchuck_testkit::brep::{HoleSpec, drilled_blank};
    // And a shaft with a fillet (a torus, measured, not bounded).
    let (blank, _) = drilled_blank(10.0, 30.0, &[HoleSpec::through(15.0, [0.0, 1.0, 0.0], 6.0)]);
    let shaft = openchuck_testkit::brep::shouldered_shaft(4);
    let (mut convex, mut concave) = (0, 0);
    for model in [blank, shaft] {
        let faces: Vec<super::ExactFace> = model
            .faces
            .iter()
            .map(|f| super::ExactFace::new(f).unwrap())
            .collect();
        let (mesh, face_of) = model.joined_tessellation();
        for (i, f) in face_of.iter().enumerate() {
            let t = mesh.triangle(i).unwrap();
            let face = faces.iter().find(|x| x.number() == f.0).unwrap();
            let band = face.triangle_band(&t);
            let error = face.triangle_error(&t);
            assert!(
                (band.above.max(band.below) - error).abs() <= 1e-12 * (1.0 + error),
                "triangle {i}: {band:?} against {error}"
            );
            let (lo, hi) = signed_range(face, &t);
            // A point inside the material (negative) has the face above it.
            assert!(
                -lo <= band.above + 1e-9,
                "triangle {i}: {lo} beyond {band:?}"
            );
            assert!(
                hi <= band.below + 1e-9,
                "triangle {i}: {hi} beyond {band:?}"
            );
            if band.above > 1e-6 && band.below <= 1e-12 {
                convex += 1;
            }
            if band.below > 1e-6 && band.above <= 1e-12 {
                concave += 1;
            }
        }
    }
    assert!(
        convex > 0 && concave > 0,
        "{convex} convex, {concave} concave"
    );
}

/// A roof edge between two exact faces: `A` on face 0 (the top, z 0) and `B`
/// on face 1 (the side, y 0), meeting along X at a convex edge.
fn roof_edge() -> openchuck_types::mesh::TriangleMesh {
    openchuck_types::mesh::TriangleMesh {
        vertices: vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(2.0, 0.0, 0.0),
            Point3::new(1.0, -1.0, 0.0),
            Point3::new(1.0, 0.0, -1.0),
        ],
        triangles: vec![[0, 2, 1], [0, 1, 3]],
    }
}

#[test]
fn req_op_12_a_recheck_patch_keeps_the_convex_part_edges_it_came_from() {
    use openchuck_types::brep::FaceId;
    use openchuck_types::mesh::TriangleMesh;

    use crate::surface::MeshSurface;

    let source = MeshSurface::new(&roof_edge()).unwrap();
    assert_eq!(source.convex_neighbour_indices(0), vec![1]);
    // The side refined at the edge's midpoint, the new corner on the edge's
    // curve a hair outside the top's plane (as refining a curved part edge
    // leaves it): the two children share only a corner with the top, and the
    // one with the raised corner is not convex to it by the mesh alone.
    let refined = TriangleMesh {
        vertices: vec![
            Point3::new(0.0, 0.0, 0.0),
            Point3::new(2.0, 0.0, 0.0),
            Point3::new(1.0, -1.0, 0.0),
            Point3::new(1.0, 0.0, -1.0),
            Point3::new(1.0, 0.0, 0.001),
        ],
        triangles: vec![[0, 2, 1], [0, 4, 3], [4, 1, 3]],
    };
    let alone = MeshSurface::new(&refined).unwrap();
    assert!(
        !alone.convex_neighbour_indices(1).contains(&0),
        "the fixture does not lose the edge: {:?}",
        alone.convex_neighbour_indices(1)
    );
    let faces = [FaceId(0), FaceId(1), FaceId(1)];
    let patch = super::inherited(
        &source,
        &refined,
        &faces,
        &[0, 1, 1],
        crate::gap::convex_neighbours(&refined),
    )
    .unwrap();
    assert_eq!(patch.convex_neighbour_indices(0), vec![1, 2]);
    assert!(patch.convex_neighbour_indices(1).contains(&0));
    assert!(patch.convex_neighbour_indices(2).contains(&0));
    // Only a part edge is kept: the same pair on one exact face, or from
    // triangles that were not convex neighbours, reads as the mesh does.
    let one_face = [FaceId(0), FaceId(0), FaceId(0)];
    let patch = super::inherited(
        &source,
        &refined,
        &one_face,
        &[0, 1, 1],
        crate::gap::convex_neighbours(&refined),
    )
    .unwrap();
    assert_eq!(
        patch.convex_neighbour_indices(1),
        alone.convex_neighbour_indices(1)
    );
    let flat = MeshSurface::new(&TriangleMesh {
        vertices: roof_edge().vertices,
        triangles: vec![[0, 2, 1]],
    })
    .unwrap();
    let patch = super::inherited(
        &flat,
        &refined,
        &faces,
        &[0, 0, 0],
        crate::gap::convex_neighbours(&refined),
    )
    .unwrap();
    assert_eq!(
        patch.convex_neighbour_indices(1),
        alone.convex_neighbour_indices(1)
    );
}

/// [`roof_edge`] with its side refined at the edge's midpoint, the new corner
/// `lift` above the top's plane, as refining or tessellating a curved part
/// edge leaves it: triangles 1 and 2 are the side's, sharing a corner with
/// the top (0).
fn lifted_roof(lift: f64) -> openchuck_types::mesh::TriangleMesh {
    let mut m = roof_edge();
    m.vertices.push(Point3::new(1.0, 0.0, lift));
    m.triangles = vec![[0, 2, 1], [0, 4, 3], [4, 1, 3]];
    m
}

/// The roof's edge, along X at Y 0 and Z 0.
fn roof_line() -> Vec<Point3> {
    vec![Point3::new(0.0, 0.0, 0.0), Point3::new(2.0, 0.0, 0.0)]
}

fn upgraded(
    mesh: &openchuck_types::mesh::TriangleMesh,
    faces: &[u32],
    band: f64,
    pairs: &[(u32, u32)],
) -> Vec<Vec<u32>> {
    upgraded_at(mesh, faces, band, pairs, &roof_line())
}

/// As [`upgraded`], with the face pairs' shared edge along `line`.
fn upgraded_at(
    mesh: &openchuck_types::mesh::TriangleMesh,
    faces: &[u32],
    band: f64,
    pairs: &[(u32, u32)],
    line: &[Point3],
) -> Vec<Vec<u32>> {
    let mut found = crate::gap::convex_neighbours(mesh);
    let faces: Vec<_> = faces
        .iter()
        .map(|f| openchuck_types::brep::FaceId(*f))
        .collect();
    let bands = vec![
        crate::gap::Band {
            above: band,
            below: band
        };
        faces.len()
    ];
    let pairs = pairs.iter().map(|p| (*p, vec![line.to_vec()])).collect();
    super::exact_convex(mesh, &mut found, &faces, &bands, &pairs, 1e-6);
    found
        .iter()
        .map(|l| l.iter().filter(|n| n.2).map(|n| n.3).collect())
        .collect()
}

#[test]
fn req_op_12_triangles_across_an_outside_part_edge_clip_within_their_error() {
    let mesh = lifted_roof(0.001);
    // The mesh alone loses the edge: the side's raised corner is 0.001 mm
    // above the top's plane.
    assert_eq!(
        upgraded(&mesh, &[0, 1, 1], 0.0005, &[]),
        vec![Vec::<u32>::new(); 3]
    );
    // Faces 0 and 1 meet only at outside corners, and 0.001 mm is within the
    // two triangles' bands together (4 x 0.0005 mm): the edge is kept.
    assert_eq!(
        upgraded(&mesh, &[0, 1, 1], 0.0005, &[(0, 1)]),
        vec![vec![1_u32, 2], vec![0], vec![0]]
    );
}

#[test]
fn req_op_12_a_concave_part_edge_never_clips() {
    let mesh = lifted_roof(0.001);
    // Faces that do not meet only at outside corners (an inside corner, an
    // edge that turns both ways or cannot be told, or a pair with no edge)
    // are not in the pairs: concave by no more than the bands, still no
    // clip.
    assert_eq!(
        upgraded(&mesh, &[0, 1, 1], 0.0005, &[(1, 2)]),
        vec![Vec::<u32>::new(); 3]
    );
    // An outside part edge whose facets are concave by more than their
    // error (0.001 mm against 4 x 0.0002 mm) is not trusted either.
    assert_eq!(
        upgraded(&mesh, &[0, 1, 1], 0.0002, &[(0, 1)]),
        vec![Vec::<u32>::new(); 3]
    );
    // Nor a pair on one face.
    assert_eq!(
        upgraded(&mesh, &[1, 1, 1], 0.0005, &[(0, 1), (1, 1)]),
        vec![Vec::<u32>::new(); 3]
    );
    // Nor triangles of two such faces that meet only away from the edge
    // the faces share (a corner reached through a third face, or two
    // triangles welded across a sliver face; lane SE-PERF's review of
    // 28 Nov 2026): here the faces' shared edge lies 5 mm off.
    let elsewhere = [Point3::new(0.0, 5.0, 0.0), Point3::new(2.0, 5.0, 0.0)];
    assert_eq!(
        upgraded_at(&mesh, &[0, 1, 1], 0.0005, &[(0, 1)], &elsewhere),
        vec![Vec::<u32>::new(); 3]
    );
}

#[test]
fn req_op_12_an_inside_corner_of_a_part_never_clips_and_its_outside_corners_do() {
    // The shouldered shaft (testkit): faces 1 and 2 meet at its sharp
    // inside corner, faces 0 and 1 at an outside one.
    let model = openchuck_testkit::brep::shouldered_shaft(4);
    let surface = super::BrepSurface::new(&model).unwrap();
    let mesh = surface.fallback.as_ref().unwrap();
    let face = |i: u32| surface.face_of_triangle[i as usize].0;
    let (mut inside, mut outside) = (0, 0);
    for i in 0..u32::try_from(surface.face_of_triangle.len()).unwrap() {
        for j in mesh.convex_neighbour_indices(i) {
            let pair = (face(i).min(face(j)), face(i).max(face(j)));
            if pair == (1, 2) {
                inside += 1;
            }
            if pair == (0, 1) {
                outside += 1;
            }
        }
    }
    assert_eq!(inside, 0);
    assert!(outside > 0);
}
