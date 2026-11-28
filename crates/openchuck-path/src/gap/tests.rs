// SPDX-License-Identifier: AGPL-3.0-or-later
//! The gap over a tessellation standing for an exact curved face, judged
//! against the face itself (decision record SIMUL-EDGE-1, Q2 and the
//! project owner's answers of 27 Nov 2026, relayed): a sphere, tessellated
//! with its corners on it, whose exact depth below it is in closed form.
#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::profile::{ProfilePoint, ProfileSegment, RevolvedProfile, ToolProfile};

use super::{Band, GapQuery};
use crate::cutter::ToolLine;
use crate::surface::MeshSurface;

const RADIUS: f64 = 3.5;
const TOLERANCE: f64 = 0.01;

/// A sphere of `RADIUS` about the origin: an icosahedron split `levels`
/// times, its corners pushed onto the sphere, wound outwards.
fn sphere(levels: u32) -> TriangleMesh {
    let g = 0.5 * (1.0 + 5.0_f64.sqrt());
    let mut vertices: Vec<Point3> = [
        (-1.0, g, 0.0),
        (1.0, g, 0.0),
        (-1.0, -g, 0.0),
        (1.0, -g, 0.0),
        (0.0, -1.0, g),
        (0.0, 1.0, g),
        (0.0, -1.0, -g),
        (0.0, 1.0, -g),
        (g, 0.0, -1.0),
        (g, 0.0, 1.0),
        (-g, 0.0, -1.0),
        (-g, 0.0, 1.0),
    ]
    .iter()
    .map(|&(x, y, z)| on_sphere(Vec3::new(x, y, z)))
    .collect();
    let mut triangles: Vec<[u32; 3]> = vec![
        [0, 11, 5],
        [0, 5, 1],
        [0, 1, 7],
        [0, 7, 10],
        [0, 10, 11],
        [1, 5, 9],
        [5, 11, 4],
        [11, 10, 2],
        [10, 7, 6],
        [7, 1, 8],
        [3, 9, 4],
        [3, 4, 2],
        [3, 2, 6],
        [3, 6, 8],
        [3, 8, 9],
        [4, 9, 5],
        [2, 4, 11],
        [6, 2, 10],
        [8, 6, 7],
        [9, 8, 1],
    ];
    for _ in 0..levels {
        let mut middles = std::collections::BTreeMap::new();
        let mut middle = |a: u32, b: u32, vertices: &mut Vec<Point3>| {
            *middles.entry((a.min(b), a.max(b))).or_insert_with(|| {
                let (p, q) = (vertices[a as usize], vertices[b as usize]);
                vertices.push(on_sphere((p - Point3::ORIGIN) + (q - Point3::ORIGIN)));
                u32::try_from(vertices.len() - 1).unwrap()
            })
        };
        let mut next = Vec::new();
        for [a, b, c] in triangles {
            let (ab, bc, ca) = (
                middle(a, b, &mut vertices),
                middle(b, c, &mut vertices),
                middle(c, a, &mut vertices),
            );
            next.extend([[a, ab, ca], [b, bc, ab], [c, ca, bc], [ab, bc, ca]]);
        }
        triangles = next;
    }
    TriangleMesh {
        vertices,
        triangles,
    }
}

fn on_sphere(v: Vec3) -> Point3 {
    Point3::ORIGIN + v * (RADIUS / v.length())
}

/// How far the sphere lies outside and inside each triangle: a triangle with
/// its corners on a sphere lies inside it, by at most the radius less the
/// distance of its nearest point from the centre.
fn bands(mesh: &TriangleMesh) -> Vec<Band> {
    (0..mesh.triangles.len())
        .map(|i| {
            let t = mesh.triangle(i).unwrap();
            let near =
                crate::surface::closest_on_triangle(Point3::ORIGIN, &t).distance(Point3::ORIGIN);
            Band {
                above: RADIUS - near,
                below: 0.0,
            }
        })
        .collect()
}

fn ball(radius: f64) -> RevolvedProfile {
    ToolProfile {
        segments: vec![
            ProfileSegment::Arc {
                to: ProfilePoint::new(radius, radius),
                centre: ProfilePoint::new(0.0, radius),
            },
            ProfileSegment::Line {
                to: ProfilePoint::new(radius, 4.0 * radius),
            },
        ],
    }
    .validate()
    .unwrap()
}

/// A ball of radius `r` pressed straight in towards the centre along `u`,
/// its deepest point `depth` inside the sphere (the exact depth below the
/// face along its normal, from its foot: the sphere's radius less the
/// point's distance from the centre).
fn pressed(u: Vec3, r: f64, depth: f64) -> ToolLine {
    let u = u * (1.0 / u.length());
    let centre = Point3::ORIGIN + u * (RADIUS + r - depth);
    ToolLine {
        origin: centre + u * (-r),
        axis: UnitVec3::new(u).unwrap(),
    }
}

/// The move check's question at one pose: counted to 1.25 times the
/// tolerance, answered once proven no deeper than the tolerance.
fn check(surface: &MeshSurface, mesh: &TriangleMesh, line: &ToolLine) -> super::ToolGap {
    let bands = bands(mesh);
    let largest = bands.iter().map(|b| b.most()).fold(0.0, f64::max);
    surface
        .tool_gap_with(
            &ball(1.0),
            line,
            &GapQuery::pose(1.25 * TOLERANCE).accept_above(-TOLERANCE),
            &|i| bands[i as usize],
            largest,
            &|_| Some(0),
        )
        .unwrap()
}

#[test]
fn req_op_12_a_cut_past_the_tolerance_beside_a_near_level_edge_is_not_passed() {
    // A ball pressed into the sphere at the middle of an edge between two
    // triangles, its deepest point 0.0115 mm inside the exact face: more
    // than the tolerance of 0.01 mm. Measured from the triangles the point
    // is only about 0.009 mm deep (the edge is a chord, below the face), so
    // it is less than the tolerance below both triangles' planes. With the
    // threshold the tolerance itself, neither triangle counts it and the
    // answer read no cut, less the error: a pass of a real overcut. With
    // the error in the threshold it counts, and the pose fails.
    let mesh = sphere(4);
    let surface = MeshSurface::new(&mesh).unwrap();
    let bands = bands(&mesh);
    let largest = bands.iter().map(|b| b.most()).fold(0.0, f64::max);
    assert!(
        largest > 0.25 * TOLERANCE && largest < 0.5 * TOLERANCE,
        "the fixture's error {largest}"
    );
    let [a, b, _] = mesh.triangles[0];
    let (p, q) = (mesh.vertices[a as usize], mesh.vertices[b as usize]);
    let edge = (p - Point3::ORIGIN) + (q - Point3::ORIGIN);
    let sag = RADIUS - (Point3::ORIGIN + edge * 0.5).distance(Point3::ORIGIN);
    let depth = 0.0115;
    assert!(depth - sag < TOLERANCE, "the edge's sag {sag}");
    let g = check(&surface, &mesh, &pressed(edge, 1.0, depth));
    assert!(g.lower < -TOLERANCE, "{g:?} passes a cut {depth} deep");
}

#[test]
fn req_op_12_a_cut_well_within_the_tolerance_on_a_curved_face_passes() {
    // The same places, cut less than the tolerance by more than the error:
    // the answer must pass them (no false gouge from the tessellation).
    let mesh = sphere(4);
    let surface = MeshSurface::new(&mesh).unwrap();
    let largest = bands(&mesh).iter().map(|b| b.most()).fold(0.0, f64::max);
    let [a, b, c] = mesh.triangles[0];
    let (p, q, r) = (
        mesh.vertices[a as usize] - Point3::ORIGIN,
        mesh.vertices[b as usize] - Point3::ORIGIN,
        mesh.vertices[c as usize] - Point3::ORIGIN,
    );
    for (u, name) in [
        (p + q, "an edge"),
        (p + q + r, "a triangle's middle"),
        (p, "a corner"),
    ] {
        let depth = TOLERANCE - largest - 0.001;
        let g = check(&surface, &mesh, &pressed(u, 1.0, depth));
        assert!(
            g.lower >= -TOLERANCE,
            "at {name}, {g:?} fails a cut {depth} deep"
        );
    }
}

proptest::proptest! {
    #![proptest_config(proptest::prelude::ProptestConfig::with_cases(64))]

    #[test]
    fn req_op_12_the_gap_over_a_curved_face_never_passes_a_cut_past_the_tolerance(
        x in -1.0_f64..1.0,
        y in -1.0_f64..1.0,
        z in -1.0_f64..1.0,
        depth in 0.0_f64..0.02,
        radius in 0.3_f64..1.5,
    ) {
        // A ball pressed into the sphere anywhere, to any depth up to twice
        // the tolerance, judged against the exact sphere (its depth along the
        // radius, in closed form), not the triangles.
        let u = Vec3::new(x, y, z);
        proptest::prop_assume!(u.length() > 0.1);
        let mesh = sphere(4);
        let surface = MeshSurface::new(&mesh).unwrap();
        let bands = bands(&mesh);
        let largest = bands.iter().map(|b| b.most()).fold(0.0, f64::max);
        let line = pressed(u, radius, depth);
        let g = surface
            .tool_gap_with(
                &ball(radius),
                &line,
                &GapQuery::pose(1.25 * TOLERANCE).accept_above(-TOLERANCE),
                &|i| bands[i as usize],
                largest,
                &|_| Some(0),
            )
            .unwrap();
        let passed = g.lower >= -TOLERANCE;
        if depth > TOLERANCE + 1e-9 {
            proptest::prop_assert!(!passed, "{g:?} passes a cut {depth} deep");
        }
        // Clear of the error band (the error lies outside the triangles
        // only, so the band is one error wide), it passes.
        if depth < TOLERANCE - largest - 1e-4 {
            proptest::prop_assert!(passed, "{g:?} fails a cut {depth} deep");
        }
    }
}

/// Two flat faces on ONE exact face meeting at a sharp convex crease along
/// Y: the top `z <= 0` for `x <= 0`, and a side going down from the crease
/// at `angle` degrees from the top, each a strip of triangles wound
/// outwards, all with face 0 and no error.
fn creased(angle: f64) -> TriangleMesh {
    let (s, c) = angle.to_radians().sin_cos();
    // Down the side: from (0, y, 0) along (sin, 0, -cos) rotated so the
    // side's outward normal is (cos(90-a)...): the side leaves the crease
    // at `angle` from the top's plane, turning down.
    let side = Vec3::new(c, 0.0, -s);
    let mut vertices = Vec::new();
    for y in [-3.0, 3.0] {
        vertices.push(Point3::new(-3.0, y, 0.0));
        vertices.push(Point3::new(0.0, y, 0.0));
        vertices.push(Point3::new(0.0, y, 0.0) + side * 3.0);
    }
    // 0,1,2 at y -3; 3,4,5 at y 3.
    let triangles = vec![[0, 1, 4], [0, 4, 3], [1, 2, 5], [1, 5, 4]];
    let mut mesh = TriangleMesh {
        vertices,
        triangles,
    };
    // Wind each triangle outwards: the top's normal is +Z, the side's
    // points away from the material (towards +X and up).
    for t in &mut mesh.triangles {
        let [p, q, w] = t.map(|v| mesh.vertices[v as usize]);
        let n = (q - p).cross(w - p);
        let centre = Point3::new((p.x + q.x + w.x) / 3.0, 0.0, (p.z + q.z + w.z) / 3.0);
        let out = if centre.x < -1e-9 {
            Vec3::new(0.0, 0.0, 1.0)
        } else {
            Vec3::new(s, 0.0, c)
        };
        if n.dot(out) < 0.0 {
            t.swap(1, 2);
        }
    }
    mesh
}

#[test]
fn req_op_12_a_tool_beside_a_sharp_crease_within_one_face_reads_no_false_cut() {
    // The blisk's blade tips (lane SE-PERF's replay of 28 Nov 2026): the tip
    // and the blade's side meet at a sharp crease. Where they are one exact
    // face, the same-face threshold (the tolerance times cos θ) counted a
    // tool pressed into the side within the tolerance as cut below the
    // top's plane to the layer. A crease that sharp is an edge of the part,
    // not of the tessellation: a ball pressed 0.001 mm into the side, just
    // below the crease, passes.
    let angle = 87.0;
    let mesh = creased(angle);
    let surface = MeshSurface::new(&mesh).unwrap();
    let (s, c) = angle.to_radians().sin_cos();
    let out = Vec3::new(s, 0.0, c);
    // On the side, 0.01 mm down from the crease, pressed 0.001 mm in: the
    // part pressed in reaches under the top, inside its own triangles.
    let foot = Point3::ORIGIN + Vec3::new(c, 0.0, -s) * 0.01;
    let r = 1.0;
    let centre = foot + out * (r - 0.001);
    let line = ToolLine {
        origin: centre + out * (-r),
        axis: UnitVec3::new(out).unwrap(),
    };
    let g = surface
        .tool_gap_with(
            &ball(r),
            &line,
            &GapQuery::pose(1.25 * TOLERANCE).accept_above(-TOLERANCE),
            &|_| Band::default(),
            0.0,
            &|_| Some(0),
        )
        .unwrap();
    assert!(g.lower >= -TOLERANCE, "{g:?} reads a cut beside the crease");
    // The same pressed 0.012 mm in is a cut past the tolerance.
    let centre = foot + out * (r - 0.012);
    let line = ToolLine {
        origin: centre + out * (-r),
        axis: UnitVec3::new(out).unwrap(),
    };
    let g = surface
        .tool_gap_with(
            &ball(r),
            &line,
            &GapQuery::pose(1.25 * TOLERANCE).accept_above(-TOLERANCE),
            &|_| Band::default(),
            0.0,
            &|_| Some(0),
        )
        .unwrap();
    assert!(g.lower < -TOLERANCE, "{g:?} passes a cut 0.012 deep");
}

/// A convex part edge along X between a top (face 0, `z = k x²` for
/// `y <= k x²`) and a side (face 1, `y = k x²` for `z <= k x²`), both
/// curving the concave way along the edge, as the blisk's blade side does
/// at a tip (lane SE-PERF's adjudication of 28 Nov 2026): each face's
/// facets are chords along the edge, from X -2 to 3 in steps of 1, so a
/// facet's plane extended past its own footprint passes below its face.
fn curved_edge(k: f64) -> TriangleMesh {
    let s = |x: f64| k * x * x;
    let mut vertices = Vec::new();
    for i in -2..=3 {
        let x = f64::from(i);
        vertices.push(Point3::new(x, s(x), s(x))); // the edge, 3i + 6
        vertices.push(Point3::new(x, -3.0, s(x))); // the top's far side
        vertices.push(Point3::new(x, s(x), -3.0)); // the side's foot
    }
    let at = |i: u32, k: u32| 3 * i + k;
    let mut triangles = Vec::new();
    for i in 0..5 {
        let (e0, e1) = (at(i, 0), at(i + 1, 0));
        triangles.push([at(i, 1), e0, e1]);
        triangles.push([at(i, 1), e1, at(i + 1, 1)]);
        triangles.push([e0, at(i, 2), at(i + 1, 2)]);
        triangles.push([e0, at(i + 1, 2), e1]);
    }
    let mut mesh = TriangleMesh {
        vertices,
        triangles,
    };
    for (n, t) in mesh.triangles.iter_mut().enumerate() {
        let [p, q, w] = t.map(|v| mesh.vertices[v as usize]);
        let out = if n % 4 < 2 {
            Vec3::new(0.0, 0.0, 1.0)
        } else {
            Vec3::new(0.0, 1.0, 0.0)
        };
        if (q - p).cross(w - p).dot(out) < 0.0 {
            t.swap(1, 2);
        }
    }
    mesh
}

#[test]
fn req_op_12_a_far_neighbour_at_a_concavely_curved_part_edge_hides_no_cut() {
    // The two faces' facets meeting at a corner are convex neighbours, as
    // the exact faces' outside edge makes them (brep::exact_convex) where
    // the mesh alone would not: a far facet's plane passes below its face
    // over the near facets' footprints. A ball pressed 0.011 mm into both
    // faces at X 0.5 is a cut past the tolerance by the exact faces (each
    // facet here is its face: no error), and a far facet's clip must not
    // hide it.
    let k = 0.004;
    let mesh = curved_edge(k);
    let face = |i: u32| Some(u32::from(i % 4 >= 2));
    let mut neighbours = super::convex_neighbours(&mesh);
    for (i, list) in neighbours.iter_mut().enumerate() {
        for n in list.iter_mut() {
            if face(u32::try_from(i).unwrap()) != face(n.3) {
                n.2 = true;
            }
        }
    }
    let surface = MeshSurface::new(&mesh).unwrap().with_neighbours(neighbours);
    let x = 0.5_f64;
    let edge = Point3::new(x, k * x * x, k * x * x);
    // Outward between the side's normal (-2kx, 1, 0) and the top's (-2kx,
    // 0, 1) there, so the ball's deepest point is as deep into each.
    let out = UnitVec3::new(Vec3::new(-4.0 * k * x, 1.0, 1.0))
        .unwrap()
        .get();
    let r = 0.2;
    let press = |depth: f64| {
        let centre = edge + out * (r - depth * std::f64::consts::SQRT_2);
        let line = ToolLine {
            origin: centre + out * (-r),
            axis: UnitVec3::new(out).unwrap(),
        };
        surface
            .tool_gap_with(
                &ball(r),
                &line,
                &GapQuery::pose(1.25 * TOLERANCE).accept_above(-TOLERANCE),
                &|_| Band::default(),
                0.0,
                &face,
            )
            .unwrap()
    };
    let g = press(0.011);
    assert!(
        g.lower < -TOLERANCE,
        "{g:?} hides a cut 0.011 mm into both faces"
    );
    let g = press(0.008);
    assert!(g.lower >= -TOLERANCE, "{g:?} fails a tool 0.008 mm in");
}
