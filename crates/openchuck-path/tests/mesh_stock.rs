// SPDX-License-Identifier: AGPL-3.0-or-later
//! Imported stock as a `StockModel` (SET-04, NFR-07; decision record 0748).
#![allow(clippy::unwrap_used, clippy::panic, clippy::float_cmp)]

use openchuck_path::{MeshStock, StockModel};
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::mesh::TriangleMesh;

/// A closed box from `min` to `max`, wound outward.
fn box_mesh(min: Point3, max: Point3) -> TriangleMesh {
    let v = |i: usize| {
        Point3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        )
    };
    // Each face's corners counter-clockwise seen from outside.
    let faces: [[u32; 4]; 6] = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];
    let mut triangles = Vec::new();
    for f in faces {
        triangles.push([f[0], f[1], f[2]]);
        triangles.push([f[0], f[2], f[3]]);
    }
    TriangleMesh {
        vertices: (0..8).map(v).collect(),
        triangles,
    }
}

/// A square bar along X with a chamfer off each corner: the owner's blank.
/// Half-width `half`, chamfer `chamfer`, from `x0` to `x1`.
fn chamfered_bar(half: f64, chamfer: f64, x0: f64, x1: f64) -> TriangleMesh {
    let s = half - chamfer;
    let section = [
        (s, half),
        (-s, half),
        (-half, s),
        (-half, -s),
        (-s, -half),
        (s, -half),
        (half, -s),
        (half, s),
    ];
    prism(&section, x0, x1)
}

/// A bar along X from `x0` to `x1` whose section is the convex outline
/// `section`, as (Y, Z) corners counter-clockwise seen from +X.
fn prism(section: &[(f64, f64)], x0: f64, x1: f64) -> TriangleMesh {
    let mut vertices = Vec::new();
    for x in [x0, x1] {
        for &(y, z) in section {
            vertices.push(Point3::new(x, y, z));
        }
    }
    let n = section.len() as u32;
    let mut triangles = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        // The side between the two ends.
        triangles.push([i, j, j + n]);
        triangles.push([i, j + n, i + n]);
    }
    // The two ends, as fans from corner 0 of each.
    for i in 1..n - 1 {
        triangles.push([0, i + 1, i]);
        triangles.push([n, n + i, n + i + 1]);
    }
    TriangleMesh {
        vertices,
        triangles,
    }
}

fn down() -> UnitVec3 {
    UnitVec3::new(Vec3::new(0.0, 0.0, -1.0)).unwrap()
}

/// The material of a mesh is inside it and not outside it, and a ray from
/// outside enters where the surface is (SET-04).
#[test]
fn req_set_04_a_mesh_stock_holds_its_own_material() {
    let stock = MeshStock::new(&box_mesh(
        Point3::new(0.0, -10.0, -5.0),
        Point3::new(50.0, 10.0, 5.0),
    ))
    .unwrap();
    assert!(stock.contains(Point3::new(25.0, 0.0, 0.0)));
    assert!(stock.contains(Point3::new(1.0, -9.0, 4.0)));
    assert!(!stock.contains(Point3::new(25.0, 0.0, 9.0)));
    assert!(!stock.contains(Point3::new(-1.0, 0.0, 0.0)));
    assert!(!stock.contains(Point3::new(51.0, 0.0, 0.0)));

    // Straight down on to the top face at Z = 5, from Z = 20.
    let entry = stock
        .ray_entry(Point3::new(25.0, 0.0, 20.0), down(), 100.0)
        .expect("the ray enters the box");
    assert!((entry - 15.0).abs() < 1e-9, "{entry}");
    // A ray that misses it entirely.
    assert_eq!(
        stock.ray_entry(Point3::new(25.0, 40.0, 20.0), down(), 100.0),
        None
    );
    // A ray that starts inside enters at once.
    assert_eq!(
        stock.ray_entry(Point3::new(25.0, 0.0, 0.0), down(), 100.0),
        Some(0.0)
    );
    // And one whose reach stops short of the material.
    assert_eq!(
        stock.ray_entry(Point3::new(25.0, 0.0, 20.0), down(), 5.0),
        None
    );
}

/// The extent and the radius come from the material, not from the bounding
/// box: that is the whole reason the owner chamfers the blank (SET-04,
/// SET-06; decision record 0748).
#[test]
fn req_set_04_req_set_06_the_radius_follows_the_chamfer_not_the_box() {
    let plain = MeshStock::new(&box_mesh(
        Point3::new(0.0, -33.4, -33.4),
        Point3::new(100.0, 33.4, 33.4),
    ))
    .unwrap();
    let chamfered = MeshStock::new(&chamfered_bar(33.4, 10.0, 0.0, 100.0)).unwrap();

    let square_corner = 33.4_f64.hypot(33.4);
    assert!((plain.max_radius().unwrap() - square_corner).abs() < 1e-9);
    // The chamfer cuts the corner back to a vertex at (23.4, 33.4).
    let chamfer_corner = 23.4_f64.hypot(33.4);
    assert!(
        (chamfered.max_radius().unwrap() - chamfer_corner).abs() < 1e-9,
        "{:?}",
        chamfered.max_radius()
    );
    // 47.2 mm is outside the Makera Z1's 45 mm safe cylinder, and 40.8 is
    // inside it.
    assert!(square_corner > 45.0 && chamfer_corner < 45.0);

    assert_eq!(chamfered.x_extent(), Some((0.0, 100.0)));
    // The corner the chamfer took off is no longer material.
    assert!(!chamfered.contains(Point3::new(50.0, 31.0, 31.0)));
    assert!(chamfered.contains(Point3::new(50.0, 20.0, 20.0)));
}

/// The reach profile bounds the material slice by slice and sector by
/// sector, so the flute check sees a chamfered blank as lower over a corner
/// than a square one (decision record 0509, issue #547).
#[test]
fn req_set_04_the_reach_profile_bounds_the_material() {
    let chamfered = MeshStock::new(&chamfered_bar(33.4, 10.0, 0.0, 100.0)).unwrap();
    let reach = chamfered.reach_profile().expect("a mesh stock has a reach");
    let mesh = chamfered_bar(33.4, 10.0, 0.0, 100.0);
    // The profile must bound the material: looking straight at any vertex,
    // nothing may stand lower than that vertex does.
    for v in &mesh.vertices {
        let r = v.y.hypot(v.z);
        let towards = v.z.atan2(v.y);
        let bound = reach.highest([v.x, v.x], towards, 0.0);
        assert!(bound >= r - 1e-9, "at {v:?}: bound {bound} < material {r}");
    }
    // And it must be useful, not just safe. Its value is along the rotary
    // axis (issue #547): where the stock is, the bound is finite; past the
    // end of it there is no material at all, so a tool out there is not
    // held to the farthest radius of the whole blank.
    let within = reach.highest([40.0, 60.0], 0.0, 0.0);
    assert!(within.is_finite(), "over the middle of the bar: {within}");
    let past = reach.highest([120.0, 130.0], 0.0, 0.0);
    assert_eq!(past, f64::NEG_INFINITY, "past the end of the bar");

    // What it cannot do, so that this stays written down: the bound comes
    // from each triangle's box, so a triangle lying across a chamfer is
    // recorded at the square corner its box reaches, not at the chamfer
    // (OI-2329). It is never less than the material, which is what the
    // flute check needs, and `flutes::depth_at` takes the smaller of this
    // and the bound from `max_radius`, so a loose reading never makes the
    // check worse.
    let corner = reach.highest([50.0, 50.0], std::f64::consts::FRAC_PI_4, 0.0);
    assert!(corner >= 40.0, "the bound must hold the material: {corner}");
}

/// A mesh that is not usable geometry is refused with a message, never
/// taken as empty space (NFR-07).
#[test]
fn req_set_04_req_nfr_07_an_unusable_mesh_is_refused() {
    let empty = TriangleMesh {
        vertices: vec![],
        triangles: vec![],
    };
    assert!(MeshStock::new(&empty).is_err());
    let bad_index = TriangleMesh {
        vertices: vec![Point3::new(0.0, 0.0, 0.0)],
        triangles: vec![[0, 1, 2]],
    };
    assert!(MeshStock::new(&bad_index).is_err());
    let not_finite = TriangleMesh {
        vertices: vec![
            Point3::new(f64::NAN, 0.0, 0.0),
            Point3::new(1.0, 0.0, 0.0),
            Point3::new(0.0, 1.0, 0.0),
        ],
        triangles: vec![[0, 1, 2]],
    };
    assert!(MeshStock::new(&not_finite).is_err());
}

/// The stock says what it is, for the messages that name it (decision
/// record 0509).
#[test]
fn req_set_04_a_mesh_stock_describes_itself() {
    let stock = MeshStock::new(&chamfered_bar(33.4, 10.0, 0.0, 100.0)).unwrap();
    let said = stock.describe().expect("a mesh stock describes itself");
    assert!(said.contains("imported"), "{said}");
    assert!(said.contains("40.781"), "{said}");
    assert!(said.contains("triangles"), "{said}");
    // It is not round about the axis, so a turn can change what is over the
    // tool (decision record 0509).
    assert!(!stock.turns_unchanged());
    // It is the setup's own stock, not what an earlier operation left.
    assert!(!stock.left_by_earlier_operations());
}

/// A surface that does not enclose a solid is refused, saying how many of
/// its edges are open and where one is: the material along a line cannot be
/// read from it, and it is never guessed at (NFR-07; decision record 0748
/// item 4). A face turned inside out is refused too, since its neighbours
/// then disagree about which side is out.
#[test]
fn req_set_04_req_nfr_07_a_surface_that_is_not_closed_is_refused() {
    let whole = box_mesh(Point3::new(0.0, -10.0, -5.0), Point3::new(50.0, 10.0, 5.0));
    MeshStock::new(&whole).unwrap();

    // The last face (two triangles) left off: a four-sided hole.
    let mut holed = whole.clone();
    holed.triangles.truncate(10);
    let err = MeshStock::new(&holed).unwrap_err().to_string();
    assert!(err.contains("not closed"), "{err}");
    assert!(err.contains("4 of its edges"), "{err}");
    assert!(err.contains("the edge at ("), "{err}");

    let mut flipped = whole.clone();
    flipped.triangles[0].swap(1, 2);
    let err = MeshStock::new(&flipped).unwrap_err().to_string();
    assert!(err.contains("not closed"), "{err}");

    // Two boxes that touch along one edge share it four ways, and still
    // enclose a solid.
    let mut pair = whole.clone();
    let other = box_mesh(Point3::new(0.0, 10.0, 5.0), Point3::new(50.0, 30.0, 15.0));
    // The other box's corners 0 and 1 (its low Y, low Z edge along X) are
    // this one's corners 6 and 7.
    let index = |i: u32| match i {
        0 => 6,
        1 => 7,
        other => other + 6,
    };
    pair.vertices.extend(other.vertices.iter().skip(2));
    pair.triangles
        .extend(other.triangles.iter().map(|t| t.map(index)));
    MeshStock::new(&pair).unwrap();
}

/// The material along a ray is each stretch of it inside the solid, wherever
/// the ray starts and ends (SET-04, SIM-03).
#[test]
fn req_set_04_req_sim_03_the_material_along_a_ray_is_each_stretch_inside() {
    let stock = MeshStock::new(&box_mesh(
        Point3::new(0.0, -10.0, -10.0),
        Point3::new(50.0, 10.0, 10.0),
    ))
    .unwrap();
    let close = |spans: &[[f64; 2]], want: &[[f64; 2]]| {
        assert_eq!(spans.len(), want.len(), "{spans:?}");
        for (s, w) in spans.iter().zip(want) {
            assert!(
                (s[0] - w[0]).abs() < 1e-6 && (s[1] - w[1]).abs() < 1e-6,
                "{spans:?}"
            );
        }
    };
    let from_above = Point3::new(25.0, 0.0, 30.0);
    // Right through: in at Z 10, out at Z -10.
    close(
        &stock.spans_along(from_above, down(), 60.0).unwrap(),
        &[[20.0, 40.0]],
    );
    // Ending inside, at the axis: the stretch runs to the ray's end.
    close(
        &stock.spans_along(from_above, down(), 30.0).unwrap(),
        &[[20.0, 30.0]],
    );
    // Starting inside: the stretch runs from the ray's start.
    close(
        &stock
            .spans_along(Point3::new(25.0, 0.0, 0.0), down(), 60.0)
            .unwrap(),
        &[[0.0, 10.0]],
    );
    // Inside from end to end, with no crossing at all.
    close(
        &stock
            .spans_along(Point3::new(25.0, 0.0, 5.0), down(), 10.0)
            .unwrap(),
        &[[0.0, 10.0]],
    );
    // Missing it.
    close(
        &stock
            .spans_along(Point3::new(25.0, 40.0, 30.0), down(), 60.0)
            .unwrap(),
        &[],
    );
}

/// A ray that touches an edge of the solid on its way past reads a crossing
/// that is neither in nor out. The material after it is still read as it
/// is: counting crossings in pairs would take the air between for material
/// (SET-04, SIM-03, NFR-07).
#[test]
fn req_set_04_req_nfr_07_a_ray_that_grazes_an_edge_still_reads_the_material_after_it() {
    // A bar of diamond section above a box, as one mesh of two solids. The
    // ray comes straight down the line that touches the diamond's side
    // corner at Z 20, then passes through the box from Z 5 to Z -5.
    let diamond = prism(
        &[(10.0, 20.0), (0.0, 30.0), (-10.0, 20.0), (0.0, 10.0)],
        0.0,
        50.0,
    );
    let below = box_mesh(Point3::new(0.0, 5.0, -5.0), Point3::new(50.0, 15.0, 5.0));
    let offset = diamond.vertices.len() as u32;
    let mut both = diamond;
    both.vertices.extend(&below.vertices);
    both.triangles
        .extend(below.triangles.iter().map(|t| t.map(|i| i + offset)));
    let stock = MeshStock::new(&both).unwrap();
    let spans = stock
        .spans_along(Point3::new(25.0, 10.0, 40.0), down(), 60.0)
        .unwrap();
    assert_eq!(spans.len(), 1, "{spans:?}");
    assert!(
        (spans[0][0] - 35.0).abs() < 1e-6 && (spans[0][1] - 45.0).abs() < 1e-6,
        "{spans:?}"
    );
}
