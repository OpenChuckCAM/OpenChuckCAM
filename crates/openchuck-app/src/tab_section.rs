// SPDX-License-Identifier: AGPL-3.0-or-later
//! The part's cross-section at one X, as the tab checks need it (OP-21,
//! SET-09; decision record 0733).
//!
//! A tab joins the part to the stock or a held region at one end. Whether
//! the tool is boxed in beside it, and whether it meets the part at all,
//! depend on where the part stands round the rotary axis at the end face. This
//! cuts the placed part's mesh with the plane at one X and keeps the cut as
//! segments in (Y, Z), with the rotary axis at the origin, so that the checks
//! ask two things of it: how far from the axis the part reaches at each
//! degree of the turn, and how near to the axis it comes.
//!
//! Angles are in degrees from model +Y towards +Z, as a tab's start angle is
//! (`TabLayout::AroundAxis`). Everything is in double precision and in a
//! fixed order, so the result is the same at any thread count (NFR-06).

use openchuck_types::mesh::TriangleMesh;

/// Bins the turn is divided into: one degree each, the measure's resolution
/// (decision record 0733, Limits).
pub(crate) const BINS: usize = 360;

/// How far inside a face, mm, its section is taken: a plane exactly on a
/// face of the mesh cuts it in no segment worth the name, one a hair inside
/// cuts the face's own outline.
pub(crate) const INSIDE_FACE: f64 = 1e-3;

/// A segment of the cut, as two (Y, Z) points.
type Segment = [(f64, f64); 2];

/// The cut of a part's mesh by a plane square to the rotary axis.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Section {
    segments: Vec<Segment>,
}

impl Section {
    /// The section of `mesh` at model X `x`. A triangle with a vertex exactly
    /// on the plane counts that vertex as on the high side, so a plane
    /// through a vertex does not cut a triangle twice.
    pub(crate) fn of(mesh: &TriangleMesh, x: f64) -> Self {
        let mut segments = Vec::new();
        for index in 0..mesh.triangles.len() {
            let Some(corners) = mesh.triangle(index) else {
                continue;
            };
            let [a, b, c] = corners;
            let (high_a, high_b, high_c) = (a.x >= x, b.x >= x, c.x >= x);
            if (high_a && high_b && high_c) || !(high_a || high_b || high_c) {
                continue;
            }
            let mut cuts = Vec::with_capacity(2);
            for ((p, high_p), (q, high_q)) in [
                ((a, high_a), (b, high_b)),
                ((b, high_b), (c, high_c)),
                ((c, high_c), (a, high_a)),
            ] {
                if high_p != high_q {
                    let t = (x - p.x) / (q.x - p.x);
                    cuts.push((p.y + t * (q.y - p.y), p.z + t * (q.z - p.z)));
                }
            }
            if let [first, second] = cuts[..]
                && first.0.is_finite()
                && first.1.is_finite()
                && second.0.is_finite()
                && second.1.is_finite()
            {
                segments.push([first, second]);
            }
        }
        Self { segments }
    }

    /// True when the plane cuts nothing: it misses the part.
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.segments.is_empty()
    }

    /// How far from the rotary axis the part reaches at each degree of the
    /// turn: the largest radius of the cut within the bin, 0 where it has
    /// none. Each segment is split where it crosses a bin's edge and the
    /// larger end of each piece is taken, which is its farthest point
    /// (distance along a straight line is largest at an end).
    pub(crate) fn reach_by_angle(&self) -> Vec<f64> {
        let mut reach = vec![0.0_f64; BINS];
        for &[from, to] in &self.segments {
            // A vertex of the section is a point of the bin it stands in,
            // even where the pieces that end at it lie in the bin before.
            for end in [from, to] {
                if let Some(slot) = reach.get_mut(bin_of(end)) {
                    *slot = slot.max(end.0.hypot(end.1));
                }
            }
            let mut cuts = vec![0.0_f64];
            cuts.extend(edge_crossings(from, to));
            cuts.push(1.0);
            cuts.sort_by(f64::total_cmp);
            for pair in cuts.windows(2) {
                let &[t0, t1] = pair else {
                    continue;
                };
                let point = |t: f64| (from.0 + t * (to.0 - from.0), from.1 + t * (to.1 - from.1));
                let (p0, p1) = (point(t0), point(t1));
                let middle = point(0.5 * (t0 + t1));
                let bin = bin_of(middle);
                let r = p0.0.hypot(p0.1).max(p1.0.hypot(p1.1));
                if let Some(slot) = reach.get_mut(bin)
                    && r > *slot
                {
                    *slot = r;
                }
            }
        }
        reach
    }

    /// The distance from the rotary axis to the nearest point of the part's
    /// section, 0 when the axis lies in it, or `None` when the plane misses
    /// the part.
    #[cfg(test)]
    pub(crate) fn nearest(&self) -> Option<f64> {
        self.distance_from((0.0, 0.0))
    }

    /// The distance from the (Y, Z) point `from` to the nearest point of the
    /// section, 0 when the point lies in it, or `None` when the plane misses
    /// the part. A section of a closed mesh is closed, so the point is in it
    /// when a ray from it crosses the outline an odd number of times.
    pub(crate) fn distance_from(&self, from: (f64, f64)) -> Option<f64> {
        if self.segments.is_empty() {
            return None;
        }
        let moved = |p: (f64, f64)| (p.0 - from.0, p.1 - from.1);
        let mut crossings = 0usize;
        let mut nearest = f64::INFINITY;
        for &[a, b] in &self.segments {
            let (a, b) = (moved(a), moved(b));
            nearest = nearest.min(distance_to_segment(a, b));
            // Half-open in Z, so a vertex on the ray is counted once.
            if (a.1 > 0.0) != (b.1 > 0.0) {
                let t = a.1 / (a.1 - b.1);
                if a.0 + t * (b.0 - a.0) > 0.0 {
                    crossings += 1;
                }
            }
        }
        Some(if crossings % 2 == 1 { 0.0 } else { nearest })
    }
}

/// The bin an (Y, Z) point lies in: degrees from +Y towards +Z, 0 up to 360.
pub(crate) fn bin_of(point: (f64, f64)) -> usize {
    let degrees = point.1.atan2(point.0).to_degrees().rem_euclid(360.0);
    // `rem_euclid` of a value just under 0 can give exactly 360.0.
    (degrees as usize).min(BINS - 1)
}

/// The parameters in (0, 1) where the segment from `from` to `to` crosses an
/// edge between two bins, a ray from the axis at a whole number of degrees.
fn edge_crossings(from: (f64, f64), to: (f64, f64)) -> Vec<f64> {
    let angle = |p: (f64, f64)| p.1.atan2(p.0).to_degrees();
    let (a0, a1) = (angle(from), angle(to));
    // The sweep is the short way round, which a segment that does not pass
    // through the axis takes.
    let mut sweep = a1 - a0;
    if sweep > 180.0 {
        sweep -= 360.0;
    } else if sweep < -180.0 {
        sweep += 360.0;
    }
    let (lo, hi) = (a0.min(a0 + sweep), a0.max(a0 + sweep));
    let d = (to.0 - from.0, to.1 - from.1);
    let mut out = Vec::new();
    let mut edge = lo.ceil();
    while edge < hi {
        let u = (edge.to_radians().cos(), edge.to_radians().sin());
        // The point from + t d lies on the ray when its cross product with u
        // is zero.
        let denominator = d.0 * u.1 - d.1 * u.0;
        if denominator.abs() > 1e-15 {
            let t = -(from.0 * u.1 - from.1 * u.0) / denominator;
            if t > 0.0 && t < 1.0 {
                out.push(t);
            }
        }
        edge += 1.0;
    }
    out
}

/// The distance from the origin to the segment `a` to `b`.
fn distance_to_segment(a: (f64, f64), b: (f64, f64)) -> f64 {
    let d = (b.0 - a.0, b.1 - a.1);
    let length_squared = d.0 * d.0 + d.1 * d.1;
    let t = if length_squared > 0.0 {
        (-(a.0 * d.0 + a.1 * d.1) / length_squared).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a.0 + t * d.0).hypot(a.1 + t * d.1)
}

/// Meshes the tests of the tab checks cut.
#[cfg(test)]
pub(crate) mod fixtures {
    use openchuck_types::geometry::Point3;
    use openchuck_types::mesh::TriangleMesh;

    /// A closed prism of `sides` sides about the line parallel to X through
    /// (`cy`, `cz`), from `x0` to `x1`, with radius `r0` at `x0` and `r1` at
    /// `x1`: a cylinder or a frustum.
    pub(crate) fn prism(
        x0: f64,
        x1: f64,
        r0: f64,
        r1: f64,
        centre: (f64, f64),
        sides: usize,
    ) -> TriangleMesh {
        let mut vertices = Vec::new();
        for (x, r) in [(x0, r0), (x1, r1)] {
            for i in 0..sides {
                let a = std::f64::consts::TAU * i as f64 / sides as f64;
                vertices.push(Point3 {
                    x,
                    y: centre.0 + r * a.cos(),
                    z: centre.1 + r * a.sin(),
                });
            }
        }
        let n = sides as u32;
        let mut triangles = Vec::new();
        for i in 0..n {
            let j = (i + 1) % n;
            triangles.push([i, j, n + j]);
            triangles.push([i, n + j, n + i]);
        }
        // Caps as fans from a centre vertex each.
        for (end, x) in [(0u32, x0), (n, x1)] {
            let c = vertices.len() as u32;
            vertices.push(Point3 {
                x,
                y: centre.0,
                z: centre.1,
            });
            for i in 0..n {
                let j = (i + 1) % n;
                if end == 0 {
                    triangles.push([c, j, i]);
                } else {
                    triangles.push([c, end + i, end + j]);
                }
            }
        }
        TriangleMesh {
            vertices,
            triangles,
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::fixtures::prism;
    use super::*;
    use openchuck_types::geometry::Point3;

    #[test]
    fn req_op_21_a_cylinder_about_the_axis_reaches_its_radius_at_every_degree() {
        let mesh = prism(0.0, 20.0, 5.0, 5.0, (0.0, 0.0), 720);
        let section = Section::of(&mesh, 10.0);
        let reach = section.reach_by_angle();
        assert_eq!(reach.len(), BINS);
        assert!(
            reach.iter().all(|r| (r - 5.0).abs() < 1e-6),
            "{:?}",
            reach.iter().cloned().fold(f64::NAN, f64::min)
        );
        assert_eq!(section.nearest(), Some(0.0), "the axis is inside it");
    }

    #[test]
    fn req_op_21_a_frustum_is_narrower_nearer_its_small_end() {
        // 10 mm radius at X 0 to a 1 mm point-like end at X 20.
        let mesh = prism(0.0, 20.0, 10.0, 1.0, (0.0, 0.0), 720);
        let near_small = Section::of(&mesh, 20.0 - INSIDE_FACE).reach_by_angle();
        assert!(
            near_small.iter().all(|r| *r < 1.01 && *r > 0.99),
            "{near_small:?}"
        );
        let middle = Section::of(&mesh, 10.0).reach_by_angle();
        assert!(middle.iter().all(|r| (r - 5.5).abs() < 0.01));
    }

    #[test]
    fn req_op_21_an_off_axis_pin_reaches_only_the_angles_it_lies_in() {
        // A 6 mm radius pin whose axis is 10 mm from the rotary axis along
        // +Y: its section lies between 4 and 16 mm from the axis, in the
        // angles up to asin(6 / 10) = 36.87 degrees either side of +Y.
        let mesh = prism(0.0, 20.0, 6.0, 6.0, (10.0, 0.0), 720);
        let section = Section::of(&mesh, 10.0);
        let reach = section.reach_by_angle();
        let at = |degrees: usize| reach[degrees % BINS];
        assert!((at(0) - 16.0).abs() < 0.05, "straight along +Y: {}", at(0));
        assert!(at(30) > 10.0, "{}", at(30));
        assert_eq!(at(60), 0.0, "past the pin's angles");
        assert_eq!(at(180), 0.0, "the far side");
        assert_eq!(at(300), 0.0);
        assert!(at(359) > 10.0, "just below +Y");
        let near = section.nearest().unwrap();
        assert!(
            (near - 4.0).abs() < 0.02,
            "nearest point is 4 mm out: {near}"
        );
    }

    #[test]
    fn req_op_21_a_plane_that_misses_the_part_has_no_section() {
        let mesh = prism(0.0, 20.0, 5.0, 5.0, (0.0, 0.0), 64);
        for x in [-1.0, 21.0] {
            let section = Section::of(&mesh, x);
            assert!(section.is_empty());
            assert_eq!(section.nearest(), None);
            assert!(section.reach_by_angle().iter().all(|r| *r == 0.0));
        }
    }

    #[test]
    fn req_op_21_a_plane_through_a_vertex_does_not_cut_a_triangle_twice() {
        // The plane at X 0 lies on the whole of the start cap: cut a hair
        // inside, it gives the cap's outline once.
        let mesh = prism(0.0, 20.0, 5.0, 5.0, (0.0, 0.0), 64);
        let inside = Section::of(&mesh, INSIDE_FACE);
        let on = Section::of(&mesh, 0.0);
        assert_eq!(inside.segments.len(), 128, "two triangles per side");
        assert!(on.segments.len() <= inside.segments.len());
    }

    /// CodeRabbit on #1056 (issue #1085, item 3): a vertex of the section
    /// raises the reach of the bin it stands in, even where both segments
    /// that end at it come from the bin before: (8, 0) is at 0 degrees, the
    /// edge of bin 0.
    #[test]
    fn req_op_21_a_vertex_on_a_bin_edge_raises_its_own_bins_reach() {
        let section = Section {
            segments: vec![
                [(8.0, 0.0), (6.0, -1.0)],
                [(8.0, 0.0), (7.0, -1.0)],
                [(6.0, -1.0), (7.0, -1.0)],
            ],
        };
        let reach = section.reach_by_angle();
        assert_eq!(bin_of((8.0, 0.0)), 0);
        assert_eq!(reach[0], 8.0, "the vertex's own bin");
        // The bins the segments run through keep their own (smaller) reach.
        assert!(
            reach[BINS - 1] >= 7.0 && reach[BINS - 1] <= 8.0,
            "{}",
            reach[BINS - 1]
        );
    }

    #[test]
    fn req_nfr_07_a_triangle_with_a_missing_vertex_is_skipped() {
        let mesh = TriangleMesh {
            vertices: vec![
                Point3 {
                    x: 0.0,
                    y: 0.0,
                    z: 0.0,
                },
                Point3 {
                    x: 1.0,
                    y: 1.0,
                    z: 0.0,
                },
            ],
            triangles: vec![[0, 1, 9]],
        };
        assert!(Section::of(&mesh, 0.5).is_empty());
    }

    /// A triangle that lies in the cutting plane, a flat one with valid
    /// vertices, is on the high side at every corner and cuts nothing.
    #[test]
    fn req_nfr_07_a_triangle_lying_in_the_plane_is_skipped() {
        let corner = |y: f64, z: f64| Point3 { x: 0.5, y, z };
        let mesh = TriangleMesh {
            vertices: vec![corner(0.0, 0.0), corner(1.0, 0.0), corner(0.0, 1.0)],
            triangles: vec![[0, 1, 2]],
        };
        assert!(Section::of(&mesh, 0.5).is_empty());
    }

    #[test]
    fn req_nfr_06_the_section_is_the_same_each_time() {
        let mesh = prism(0.0, 20.0, 6.0, 6.0, (10.0, 3.0), 360);
        let a = Section::of(&mesh, 7.5);
        let b = Section::of(&mesh, 7.5);
        assert_eq!(a, b);
        assert_eq!(a.reach_by_angle(), b.reach_by_angle());
    }
}
