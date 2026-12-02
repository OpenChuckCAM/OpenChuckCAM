// SPDX-License-Identifier: AGPL-3.0-or-later
//! The simulated stock of an imported solid (SET-04, SIM-03, NFR-07;
//! decision record 0748).
#![allow(clippy::unwrap_used, clippy::panic, clippy::float_cmp)]

use openchuck_sim::DexelStock;
use openchuck_types::geometry::Point3;
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::stock::Stock;

/// A closed box from `min` to `max`, wound outward.
fn box_mesh(min: Point3, max: Point3) -> TriangleMesh {
    let v = |i: usize| {
        Point3::new(
            if i & 1 == 0 { min.x } else { max.x },
            if i & 2 == 0 { min.y } else { max.y },
            if i & 4 == 0 { min.z } else { max.z },
        )
    };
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
    let mut vertices = Vec::new();
    for x in [x0, x1] {
        for (y, z) in section {
            vertices.push(Point3::new(x, y, z));
        }
    }
    let n = section.len() as u32;
    let mut triangles = Vec::new();
    for i in 0..n {
        let j = (i + 1) % n;
        triangles.push([i, j, j + n]);
        triangles.push([i, j + n, i + n]);
    }
    for i in 1..n - 1 {
        triangles.push([0, i + 1, i]);
        triangles.push([n, n + i, n + i + 1]);
    }
    TriangleMesh {
        vertices,
        triangles,
    }
}

/// A box imported as stock fills the same material as the same box given as
/// `Stock::Box`: the simulation starts from the mesh (SET-04, SIM-03).
#[test]
fn req_set_04_req_sim_03_an_imported_box_matches_the_same_box_as_stock() {
    let (min, max) = (Point3::new(0.0, -10.0, -5.0), Point3::new(40.0, 10.0, 5.0));
    let cell = 0.5;
    let imported = DexelStock::from_stock(
        &Stock::Imported {
            mesh: box_mesh(min, max),
        },
        None,
        cell,
    )
    .unwrap();
    let plain = DexelStock::from_stock(
        &Stock::Box {
            bounds: openchuck_types::geometry::Aabb { min, max },
        },
        None,
        cell,
    )
    .unwrap();
    let want = 40.0 * 20.0 * 10.0;
    assert!(
        (imported.volume() - want).abs() / want < 0.01,
        "imported {} against {want}",
        imported.volume()
    );
    assert!(
        (imported.volume() - plain.volume()).abs() / want < 0.01,
        "imported {} against box {}",
        imported.volume(),
        plain.volume()
    );
    assert!(imported.contains_point(Point3::new(20.0, 0.0, 0.0)));
    assert!(!imported.contains_point(Point3::new(20.0, 0.0, 9.0)));
}

/// The simulated stock of a chamfered blank has no material where the
/// chamfer took the corner off, which is the whole reason the owner
/// chamfers it (SET-04, decision record 0748).
#[test]
fn req_set_04_the_simulated_blank_has_no_material_at_a_chamfered_corner() {
    let stock = DexelStock::from_stock(
        &Stock::Imported {
            mesh: chamfered_bar(33.4, 10.0, 0.0, 60.0),
        },
        None,
        0.5,
    )
    .unwrap();
    // Well inside the section: material.
    assert!(stock.contains_point(Point3::new(30.0, 0.0, 0.0)));
    assert!(stock.contains_point(Point3::new(30.0, 30.0, 0.0)));
    // The corner the chamfer removed: none.
    assert!(!stock.contains_point(Point3::new(30.0, 31.0, 31.0)));
    // A square bar of the same half-width has it.
    let square = DexelStock::from_stock(
        &Stock::Imported {
            mesh: box_mesh(
                Point3::new(0.0, -33.4, -33.4),
                Point3::new(60.0, 33.4, 33.4),
            ),
        },
        None,
        0.5,
    )
    .unwrap();
    assert!(square.contains_point(Point3::new(30.0, 31.0, 31.0)));
    // The chamfers take eight prisms off the square bar.
    let taken = 8.0 * 0.5 * 10.0 * 10.0 * 60.0 / 2.0;
    let want = square.volume() - taken;
    assert!(
        (stock.volume() - want).abs() / want < 0.02,
        "chamfered {} against {want}",
        stock.volume()
    );
}

/// A mesh that is not a closed solid is refused with a message, never taken
/// as whatever the rays happen to say (NFR-07; decision record 0748 item 4).
#[test]
fn req_set_04_req_nfr_07_a_mesh_that_is_not_closed_is_refused() {
    // The same box with its top face dropped.
    let mut open = box_mesh(Point3::new(0.0, -5.0, -5.0), Point3::new(20.0, 5.0, 5.0));
    open.triangles.truncate(open.triangles.len() - 2);
    let err = DexelStock::from_stock(&Stock::Imported { mesh: open }, None, 0.5).unwrap_err();
    let said = err.to_string();
    assert!(said.contains("closed"), "{said}");

    // And a mesh with nothing in it at all.
    let empty = TriangleMesh {
        vertices: vec![],
        triangles: vec![],
    };
    assert!(DexelStock::from_stock(&Stock::Imported { mesh: empty }, None, 0.5).is_err());
}
