// SPDX-License-Identifier: AGPL-3.0-or-later
//! The part of a closed mesh between two planes across X, closed again
//! (SET-09; decision record 0748 item 5).
//!
//! The held region of imported stock is the blank itself over the gripped
//! length. [`between`] cuts the blank's mesh at the two ends of that length
//! and closes each cut with the blank's own section there, so the result is
//! a closed mesh of exactly that material, whatever the outline: a section
//! that curves inward, has a hole through it or is in several pieces is
//! closed as it is.
//!
//! **The cut.** Each triangle is clipped to the half-space past the low
//! plane and then to the one before the high plane. A point where an edge
//! crosses a plane is worked out from the edge's two ends in one order, so
//! the two triangles that share the edge get the same point, bit for bit.
//!
//! **The cap.** The clipped triangles leave, in each plane, the outline of
//! the section as directed segments. The plane is cut into strips along Y
//! at every corner of the outline. Within a strip no segment starts or
//! ends, so the segments that cross it, in order of Z, are alternately
//! where material begins and where it ends: each such pair bounds a
//! trapezoid of the section. A trapezoid's two edges along Z take every
//! corner that lies on them, from either side, and a segment of the outline
//! takes every strip boundary that crosses it, in the cap and in the
//! clipped triangle it came from alike, so every edge of the result is
//! shared by two triangles, once each way.
//!
//! Nothing here depends on threads or randomness (NFR-06), and a mesh that
//! cannot be cut is refused, never guessed at (NFR-07).

use std::collections::BTreeMap;

use openchuck_types::geometry::Point3;
use openchuck_types::mesh::TriangleMesh;

use crate::error::{PathError, Result};

/// Which of the two planes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// The plane at the lower X; the material kept is past it.
    Low,
    /// The plane at the higher X; the material kept is before it.
    High,
}

/// One corner of a clipped triangle, and the plane its edge to the next
/// corner was cut along, if it is a cut.
#[derive(Debug, Clone, Copy)]
struct Corner {
    point: Point3,
    cut: Option<End>,
}

/// One corner of a clipped triangle by its vertex in the result, and
/// whether the edge to the next corner is a cut.
type Ring = Vec<(u32, Option<End>)>;

/// The points a cut edge takes between its two ends, by the edge as the
/// clipped triangle runs along it.
type Splits = BTreeMap<(u32, u32), Vec<u32>>;

fn refuse(reason: &str) -> PathError {
    PathError::refused(
        crate::topic::STOCK,
        format!("the stock cannot be cut across the rotary axis: {reason}"),
    )
}

/// The vertices of the result, each point once.
#[derive(Default)]
struct Vertices {
    points: Vec<Point3>,
    index: BTreeMap<[u64; 3], u32>,
}

impl Vertices {
    fn id(&mut self, p: Point3) -> Result<u32> {
        // Adding zero turns -0.0 into 0.0, so the two are one point.
        let key = [p.x, p.y, p.z].map(|v| (v + 0.0).to_bits());
        if let Some(id) = self.index.get(&key) {
            return Ok(*id);
        }
        let id = u32::try_from(self.points.len()).map_err(|_| refuse("it has too many faces"))?;
        self.points.push(p);
        self.index.insert(key, id);
        Ok(id)
    }

    /// The (Y, Z) of vertex `id`.
    fn yz(&self, id: u32) -> Option<[f64; 2]> {
        let p = self.points.get(usize::try_from(id).ok()?)?;
        Some([p.y, p.z])
    }
}

/// The signed volume a mesh encloses (positive when its faces look outward)
/// and the area of its faces.
pub(crate) fn volume_and_area(mesh: &TriangleMesh) -> (f64, f64) {
    let (mut volume, mut area) = (0.0, 0.0);
    for i in 0..mesh.triangles.len() {
        let Some([a, b, c]) = mesh.triangle(i) else {
            continue;
        };
        volume += a.to_vec().dot(b.to_vec().cross(c.to_vec())) / 6.0;
        area += (b - a).cross(c - a).length() / 2.0;
    }
    (volume, area)
}

/// The part of the closed mesh `mesh` from `x_start` to `x_end` along X, as
/// a closed mesh whose faces look outward.
pub(crate) fn between(mesh: &TriangleMesh, x_start: f64, x_end: f64) -> Result<TriangleMesh> {
    mesh.validate()?;
    if !(x_start.is_finite() && x_end.is_finite() && x_end > x_start) {
        return Err(refuse("the length to keep is not above zero"));
    }
    let outward = volume_and_area(mesh).0 >= 0.0;
    let mut vertices = Vertices::default();
    let mut rings: Vec<Ring> = Vec::new();
    for i in 0..mesh.triangles.len() {
        let Some([a, b, c]) = mesh.triangle(i) else {
            continue;
        };
        let corners = if outward { [a, b, c] } else { [a, c, b] };
        let whole = corners.map(|point| Corner { point, cut: None });
        let kept = clip(&clip(&whole, x_start, End::Low), x_end, End::High);
        let mut ring: Ring = Vec::with_capacity(kept.len());
        for corner in &kept {
            let id = vertices.id(corner.point)?;
            // A corner met twice running is an edge of no length (a cut that
            // only touched a vertex): the edge on from it is the later one's.
            match ring.last_mut() {
                Some(last) if last.0 == id => last.1 = corner.cut,
                _ => ring.push((id, corner.cut)),
            }
        }
        if ring.len() > 1 && ring.first().map(|c| c.0) == ring.last().map(|c| c.0) {
            ring.pop();
        }
        if ring.len() >= 3 {
            rings.push(ring);
        }
    }
    if rings.is_empty() {
        return Err(refuse("it has no material in the length to keep"));
    }

    let mut triangles: Vec<[u32; 3]> = Vec::new();
    let mut splits = Splits::new();
    for (end, plane) in [(End::Low, x_start), (End::High, x_end)] {
        let outline: Vec<(u32, u32)> = rings
            .iter()
            .flat_map(edges)
            .filter(|(_, _, cut)| *cut == Some(end))
            .map(|(from, to, _)| (from, to))
            .collect();
        cap(
            &mut vertices,
            plane,
            end,
            &outline,
            &mut triangles,
            &mut splits,
        )?;
    }
    for ring in &rings {
        face(ring, &splits, &mut triangles);
    }
    Ok(TriangleMesh {
        vertices: vertices.points,
        triangles,
    })
}

/// Each edge of a ring: its two ends and whether it is a cut.
fn edges(ring: &Ring) -> impl Iterator<Item = (u32, u32, Option<End>)> + '_ {
    ring.iter()
        .zip(ring.iter().cycle().skip(1))
        .map(|((from, cut), (to, _))| (*from, *to, *cut))
}

/// The part of the convex polygon `polygon` on the kept side of the plane at
/// X `plane` (Sutherland-Hodgman against one plane). A corner on the plane
/// is not kept, so a face that lies in the plane goes, and the cap takes its
/// place.
fn clip(polygon: &[Corner], plane: f64, end: End) -> Vec<Corner> {
    let kept = |p: Point3| match end {
        End::Low => p.x > plane,
        End::High => p.x < plane,
    };
    let mut out = Vec::with_capacity(polygon.len() + 1);
    for (current, next) in polygon.iter().zip(polygon.iter().cycle().skip(1)) {
        match (kept(current.point), kept(next.point)) {
            (true, true) => out.push(*current),
            (true, false) => {
                out.push(*current);
                // The edge from here runs along the plane to where the
                // polygon comes back in.
                out.push(Corner {
                    point: crossing(current.point, next.point, plane),
                    cut: Some(end),
                });
            }
            (false, true) => out.push(Corner {
                point: crossing(current.point, next.point, plane),
                cut: current.cut,
            }),
            (false, false) => {}
        }
    }
    out
}

/// Where the edge between `a` and `b` meets the plane at X `plane`. Worked
/// out from the end at the lower X whichever way the edge is given, so both
/// triangles that share the edge get the same point.
fn crossing(a: Point3, b: Point3, plane: f64) -> Point3 {
    let (from, to) = if a.x <= b.x { (a, b) } else { (b, a) };
    // An end that is on the plane is the point itself, so every edge that
    // meets the plane at a shared vertex gets that vertex.
    if to.x <= plane {
        return Point3::new(plane, to.y, to.z);
    }
    if from.x >= plane {
        return Point3::new(plane, from.y, from.z);
    }
    let t = (plane - from.x) / (to.x - from.x);
    Point3::new(
        plane,
        from.y + (to.y - from.y) * t,
        from.z + (to.z - from.z) * t,
    )
}

/// A segment of the outline that crosses strips: the boundaries it runs
/// between, and its point on each of them from the first to the last.
struct Crosser {
    first: usize,
    ids: Vec<u32>,
    z: Vec<f64>,
}

/// Closes the cut in the plane at X `plane`, whose outline is `outline`,
/// with triangles that look out of the kept material, and records in
/// `splits` the points each segment of the outline takes.
fn cap(
    vertices: &mut Vertices,
    plane: f64,
    end: End,
    outline: &[(u32, u32)],
    triangles: &mut Vec<[u32; 3]>,
    splits: &mut Splits,
) -> Result<()> {
    let unread = || refuse("its section there cannot be read");
    // The strip boundaries: every Y at which the outline has a corner.
    let mut ys: Vec<f64> = Vec::with_capacity(outline.len());
    for (from, _) in outline {
        ys.push(vertices.yz(*from).ok_or_else(unread)?[0]);
    }
    ys.sort_by(f64::total_cmp);
    ys.dedup_by(|a, b| a.total_cmp(b).is_eq());
    let boundary = |y: f64| ys.binary_search_by(|v| v.total_cmp(&y)).ok();

    // Every point of the outline on each boundary, as (Z, vertex).
    let mut on: Vec<Vec<(f64, u32)>> = vec![Vec::new(); ys.len()];
    let mut crossers: Vec<Crosser> = Vec::new();
    // Segments along a boundary, which cross no strip.
    let mut along: Vec<(usize, u32, u32)> = Vec::new();
    for &(u, v) in outline {
        let (pu, pv) = (
            vertices.yz(u).ok_or_else(unread)?,
            vertices.yz(v).ok_or_else(unread)?,
        );
        let (ku, kv) = (
            boundary(pu[0]).ok_or_else(unread)?,
            boundary(pv[0]).ok_or_else(unread)?,
        );
        if ku == kv {
            along.push((ku, u, v));
            for (z, id) in [(pu[1], u), (pv[1], v)] {
                on.get_mut(ku).ok_or_else(unread)?.push((z, id));
            }
            continue;
        }
        // From its end at the lower Y, whichever way it runs.
        let (low, high, first, last, low_id, high_id) = if ku < kv {
            (pu, pv, ku, kv, u, v)
        } else {
            (pv, pu, kv, ku, v, u)
        };
        let mut crosser = Crosser {
            first,
            ids: Vec::with_capacity(last - first + 1),
            z: Vec::with_capacity(last - first + 1),
        };
        for k in first..=last {
            let (z, id) = if k == first {
                (low[1], low_id)
            } else if k == last {
                (high[1], high_id)
            } else {
                let y = *ys.get(k).ok_or_else(unread)?;
                let z = low[1] + (high[1] - low[1]) * ((y - low[0]) / (high[0] - low[0]));
                (z, vertices.id(Point3::new(plane, y, z))?)
            };
            crosser.ids.push(id);
            crosser.z.push(z);
            on.get_mut(k).ok_or_else(unread)?.push((z, id));
        }
        // The points between its ends, in the order the clipped triangle
        // runs along it.
        let mut between: Vec<u32> = crosser
            .ids
            .iter()
            .copied()
            .filter(|id| *id != u && *id != v)
            .collect();
        if low_id != u {
            between.reverse();
        }
        if !between.is_empty() {
            splits.insert((u, v), between);
        }
        crossers.push(crosser);
    }
    // Each boundary's points in order of Z, each once, and where each is.
    let mut place: Vec<BTreeMap<u32, usize>> = Vec::with_capacity(on.len());
    for points in &mut on {
        points.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        points.dedup_by_key(|p| p.1);
        place.push(points.iter().enumerate().map(|(i, p)| (p.1, i)).collect());
    }
    // The stretch of boundary `k` from vertex `from` to vertex `to`.
    let stretch = |k: usize, from: u32, to: u32| -> Option<Vec<u32>> {
        let (points, place) = (on.get(k)?, place.get(k)?);
        let (i, j) = (*place.get(&from)?, *place.get(&to)?);
        (i <= j).then(|| points.get(i..=j).map(|s| s.iter().map(|p| p.1).collect()))?
    };

    for strip in 0..ys.len().saturating_sub(1) {
        // The segments that cross this strip, with their Z and vertex on
        // its lower and its upper boundary, in order of Z.
        let mut crossing: Vec<([f64; 2], [u32; 2])> = Vec::new();
        for c in &crossers {
            let Some(at) = strip.checked_sub(c.first) else {
                continue;
            };
            if let (Some(z0), Some(z1), Some(id0), Some(id1)) = (
                c.z.get(at),
                c.z.get(at + 1),
                c.ids.get(at),
                c.ids.get(at + 1),
            ) {
                crossing.push(([*z0, *z1], [*id0, *id1]));
            }
        }
        crossing.sort_by(|a, b| {
            (a.0[0] + a.0[1])
                .total_cmp(&(b.0[0] + b.0[1]))
                .then(a.0[0].total_cmp(&b.0[0]))
                .then(a.1.cmp(&b.1))
        });
        if !crossing.len().is_multiple_of(2) {
            return Err(unread());
        }
        for pair in crossing.chunks_exact(2) {
            let [(_, enter), (_, leave)] = pair else {
                continue;
            };
            let lower = stretch(strip, enter[0], leave[0]).ok_or_else(unread)?;
            let upper = stretch(strip + 1, enter[1], leave[1]).ok_or_else(unread)?;
            // Counter-clockwise seen from +X: up the upper boundary in Z,
            // back down the lower one.
            strip_between(&upper, &lower, end == End::Low, triangles);
        }
    }
    for (k, u, v) in along {
        let (Some(i), Some(j)) = (
            place.get(k).and_then(|p| p.get(&u)),
            place.get(k).and_then(|p| p.get(&v)),
        ) else {
            return Err(unread());
        };
        let points = on.get(k).ok_or_else(unread)?;
        let mut between: Vec<u32> = points
            .get(i.min(j) + 1..*i.max(j))
            .unwrap_or(&[])
            .iter()
            .map(|p| p.1)
            .collect();
        if i > j {
            between.reverse();
        }
        if !between.is_empty() {
            splits.insert((u, v), between);
        }
    }
    Ok(())
}

/// Triangles for the polygon that runs along `a` from its first point to
/// its last and back along `b` from its last point to its first: every
/// stretch of `a` with the first point of `b`, then every stretch of `b`
/// with the last point of `a`. The two chains lie on different lines, so no
/// triangle is flat. `turned` gives them the other way round.
fn strip_between(a: &[u32], b: &[u32], turned: bool, triangles: &mut Vec<[u32; 3]>) {
    let (Some(&b_first), Some(&a_last)) = (b.first(), a.last()) else {
        return;
    };
    let mut push = |t: [u32; 3]| {
        if t[0] != t[1] && t[1] != t[2] && t[0] != t[2] {
            triangles.push(if turned { [t[0], t[2], t[1]] } else { t });
        }
    };
    for (from, to) in a.iter().zip(a.iter().skip(1)) {
        push([*from, *to, b_first]);
    }
    for (from, to) in b.iter().zip(b.iter().skip(1)) {
        push([a_last, *to, *from]);
    }
}

/// Triangles for one clipped triangle, each cut edge taking the points the
/// cap put on it.
fn face(ring: &Ring, splits: &Splits, triangles: &mut Vec<[u32; 3]>) {
    // The ring from a cut edge on, with every cut edge's points in place.
    let start = ring.iter().position(|(_, cut)| cut.is_some()).unwrap_or(0);
    let mut around: Vec<u32> = Vec::with_capacity(ring.len());
    let mut first_edge = 1;
    let all: Vec<_> = edges(ring).collect();
    for (i, &(from, to, cut)) in all.iter().cycle().skip(start).take(all.len()).enumerate() {
        around.push(from);
        if cut.is_some()
            && let Some(points) = splits.get(&(from, to))
        {
            around.extend(points);
        }
        if i == 0 {
            // The first edge with its points, and the corner it ends at.
            first_edge = around.len() + 1;
        }
    }
    let first_edge = first_edge.min(around.len());
    let (a, rest) = around.split_at(first_edge);
    let b: Vec<u32> = rest.iter().rev().copied().collect();
    if b.is_empty() {
        return;
    }
    strip_between(a, &b, false, triangles);
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]
    use super::*;

    /// A bar along X from `x0` to `x1` whose section is `outline`, (Y, Z)
    /// corners counter-clockwise seen from +X, with `holes`, each clockwise.
    /// The ends are fans, which is only right for a convex outline with no
    /// hole: a test of another section cuts its ends off.
    fn bar(outline: &[[f64; 2]], holes: &[&[[f64; 2]]], x0: f64, x1: f64) -> TriangleMesh {
        let mut mesh = TriangleMesh::default();
        let mut loops = vec![outline];
        loops.extend(holes);
        for (n, ring) in loops.iter().enumerate() {
            let base = mesh.vertices.len() as u32;
            let count = ring.len() as u32;
            for x in [x0, x1] {
                mesh.vertices
                    .extend(ring.iter().map(|p| Point3::new(x, p[0], p[1])));
            }
            for i in 0..count {
                let j = (i + 1) % count;
                mesh.triangles.push([base + i, base + j, base + count + j]);
                mesh.triangles
                    .push([base + i, base + count + j, base + count + i]);
            }
            if n == 0 && holes.is_empty() {
                for i in 1..count - 1 {
                    mesh.triangles.push([base, base + i + 1, base + i]);
                    mesh.triangles
                        .push([base + count, base + count + i, base + count + i + 1]);
                }
            }
        }
        mesh
    }

    /// Every edge of `mesh` is used once each way by exactly two triangles,
    /// and no triangle is flat.
    fn assert_closed(mesh: &TriangleMesh) {
        let mut uses = BTreeMap::new();
        for t in &mesh.triangles {
            let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
            assert!(
                (b - a).cross(c - a).length() > 1e-12,
                "a flat triangle {t:?}"
            );
            for k in 0..3 {
                *uses.entry((t[k], t[(k + 1) % 3])).or_insert(0) += 1;
            }
        }
        for (&(a, b), n) in &uses {
            assert_eq!((*n, uses.get(&(b, a))), (1, Some(&1)), "edge {a}-{b}");
        }
    }

    fn area(outline: &[[f64; 2]]) -> f64 {
        0.5 * outline
            .iter()
            .zip(outline.iter().cycle().skip(1))
            .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
            .sum::<f64>()
    }

    const OCTAGON: [[f64; 2]; 8] = [
        [19.0, -29.0],
        [29.0, -19.0],
        [29.0, 19.0],
        [19.0, 29.0],
        [-19.0, 29.0],
        [-29.0, 19.0],
        [-29.0, -19.0],
        [-19.0, -29.0],
    ];

    /// An L seen along X: a section that curves inward.
    const ELL: [[f64; 2]; 6] = [
        [0.0, 0.0],
        [30.0, 0.0],
        [30.0, 10.0],
        [10.0, 10.0],
        [10.0, 25.0],
        [0.0, 25.0],
    ];

    /// The held region of imported stock is the blank itself over the
    /// gripped length (SET-09; decision record 0748 item 5): a chamfered
    /// bar cut between two planes is the same chamfered bar, shorter, and
    /// closed.
    #[test]
    fn req_set_09_a_bar_cut_between_two_planes_is_the_bar_over_that_length() {
        let blank = bar(&OCTAGON, &[], 0.0, 60.0);
        let cut = between(&blank, 10.0, 15.0).unwrap();
        assert_closed(&cut);
        let (volume, _) = volume_and_area(&cut);
        assert!((volume - 5.0 * area(&OCTAGON)).abs() < 1e-9, "{volume}");
        assert!(cut.vertices.iter().all(|v| (10.0..=15.0).contains(&v.x)));
        // No corner of the box round it: the chamfers are still off.
        assert!(
            cut.vertices
                .iter()
                .all(|v| v.y.abs() + v.z.abs() <= 48.0 + 1e-9)
        );
    }

    /// A length that starts at the blank's own end, as a held region at the
    /// start of the stock does, and one that runs past it, keep the end as
    /// it is (SET-09).
    #[test]
    fn req_set_09_a_cut_at_or_past_the_end_of_the_blank_keeps_the_end() {
        let blank = bar(&OCTAGON, &[], 0.0, 60.0);
        for (from, to, length) in [(0.0, 5.0, 5.0), (-3.0, 5.0, 5.0), (55.0, 60.0, 5.0)] {
            let cut = between(&blank, from, to).unwrap();
            assert_closed(&cut);
            let (volume, _) = volume_and_area(&cut);
            assert!(
                (volume - length * area(&OCTAGON)).abs() < 1e-9,
                "{from} to {to}: {volume}"
            );
        }
        // The whole blank, from outside both ends.
        let whole = between(&blank, -1.0, 61.0).unwrap();
        assert_closed(&whole);
        assert!((volume_and_area(&whole).0 - 60.0 * area(&OCTAGON)).abs() < 1e-9);
    }

    /// A section that curves inward is closed as it is, not by the outline
    /// round it: the hollow of an L holds no material (SET-09; decision
    /// record 0748 item 5).
    #[test]
    fn req_set_09_a_section_that_curves_inward_is_closed_as_it_is() {
        // The bar's own ends are fans, wrong for an L, and are cut off.
        let blank = bar(&ELL, &[], -10.0, 70.0);
        let cut = between(&blank, 0.0, 8.0).unwrap();
        assert_closed(&cut);
        let (volume, _) = volume_and_area(&cut);
        assert!((volume - 8.0 * area(&ELL)).abs() < 1e-9, "{volume}");
        let stock = crate::MeshStock::new(&cut).unwrap();
        use crate::StockModel;
        assert!(stock.contains(Point3::new(4.0, 5.0, 20.0)));
        assert!(stock.contains(Point3::new(4.0, 25.0, 5.0)));
        // In the hollow of the L, inside the outline round it.
        assert!(!stock.contains(Point3::new(4.0, 20.0, 20.0)));
    }

    /// A blank with a hole through it is closed round the hole, and one
    /// whose section changes along the length keeps each section where it is
    /// (SET-09).
    #[test]
    fn req_set_09_a_hole_and_a_taper_are_kept() {
        let square = [[-20.0, -20.0], [20.0, -20.0], [20.0, 20.0], [-20.0, 20.0]];
        let hole: [[f64; 2]; 4] = [[-5.0, -5.0], [-5.0, 5.0], [5.0, 5.0], [5.0, -5.0]];
        let tube = bar(&square, &[&hole], -10.0, 70.0);
        let cut = between(&tube, 0.0, 6.0).unwrap();
        assert_closed(&cut);
        let (volume, _) = volume_and_area(&cut);
        assert!((volume - 6.0 * (1600.0 - 100.0)).abs() < 1e-9, "{volume}");

        // A square pyramid along X, 40 across at X 0 and a point at X 40.
        let mut pyramid = TriangleMesh {
            vertices: vec![
                Point3::new(0.0, -20.0, -20.0),
                Point3::new(0.0, 20.0, -20.0),
                Point3::new(0.0, 20.0, 20.0),
                Point3::new(0.0, -20.0, 20.0),
                Point3::new(40.0, 0.0, 0.0),
            ],
            triangles: vec![[0, 2, 1], [0, 3, 2]],
        };
        for i in 0..4 {
            pyramid.triangles.push([i, (i + 1) % 4, 4]);
        }
        let cut = between(&pyramid, 10.0, 20.0).unwrap();
        assert_closed(&cut);
        // The frustum from a side of 30 to a side of 20.
        let frustum = 10.0 / 3.0 * (900.0 + 400.0 + 600.0);
        let (volume, _) = volume_and_area(&cut);
        assert!((volume - frustum).abs() < 1e-9, "{volume}");
    }

    /// A mesh whose faces look inward is cut the right way out, the same
    /// each time, and a length with no material in it is refused (NFR-06,
    /// NFR-07).
    #[test]
    fn req_set_09_req_nfr_07_inside_out_and_empty_cuts() {
        let blank = bar(&OCTAGON, &[], 0.0, 60.0);
        let mut inside_out = blank.clone();
        for t in &mut inside_out.triangles {
            t.swap(1, 2);
        }
        let cut = between(&inside_out, 10.0, 15.0).unwrap();
        assert_closed(&cut);
        assert!(volume_and_area(&cut).0 > 0.0);
        assert_eq!(between(&blank, 10.0, 15.0), between(&blank, 10.0, 15.0));

        let err = between(&blank, 70.0, 80.0).unwrap_err().to_string();
        assert!(err.contains("no material"), "{err}");
        assert!(between(&blank, 5.0, 5.0).is_err());
        assert!(between(&blank, f64::NAN, 5.0).is_err());
    }
}
