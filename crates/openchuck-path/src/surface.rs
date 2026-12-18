// SPDX-License-Identifier: AGPL-3.0-or-later
//! The `SurfaceSource` port and the library's mesh implementation
//! (architecture section 5.2; decision records 0012 and 0015).
//!
//! A [`SurfaceSource`] answers the geometric questions the strategies ask of
//! the selected surfaces, all in the model frame: the closest point with its
//! normal, the first hit of a ray, the distance from a point, and where a tool
//! dropped along a line first touches (tool-centre solving, decision record
//! 0012 item 4). [`MeshSurface`] implements it for triangle meshes on a
//! `parry3d-f64` bounding volume hierarchy (decision record 0015 item 1); no
//! parry type appears in this crate's public API.
//!
//! # B-rep faces (spike SP-9, decision record 0017)
//!
//! Exact faces reach the library as plain data and are evaluated in pure Rust.
//! The face record is `openchuck_types::brep::BrepFace`; the evaluators
//! ([`crate::brep::ExactFace`], a [`ParametricFace`]) and the B-rep source
//! ([`crate::brep::BrepSurface`]) live in [`crate::brep`] (work breakdown
//! slice 11). A B-rep `SurfaceSource` holds its faces as [`ParametricFace`]s, answers
//! [`SurfaceSource::project`] and [`SurfaceSource::cast_ray`] by taking the
//! nearest point and the first trimmed hit over its faces (each answer
//! carries the face and its (u, v) in [`FacePosition`]), and offers its
//! tessellation through [`SurfaceSource::tessellation`] for display, mesh
//! checks and fallback. The five queries of decision record 0017 item 3 are
//! these: point and normal at (u, v) ([`ParametricFace::point_normal`]),
//! closest point ([`ParametricFace::closest`]), trimmed ray hits
//! ([`ParametricFace::ray_hits`]), the trim test
//! ([`ParametricFace::contains`]) and the tessellation. Tool-centre solving
//! on exact faces ([`SurfaceSource::drop_tool`]) is not settled by SP-9 and
//! stays open (OI-81); [`MeshSurface`] answers it on triangles.
//!
//! A host with its own geometry kernel can implement either trait directly
//! for exact evaluation.

use openchuck_types::geometry::{Aabb, Point3, UnitVec3, Vec3};

use crate::gap::{GapQuery, ToolGap};
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::profile::RevolvedProfile;
use parry3d_f64::math::Vector;
use parry3d_f64::partitioning::BvhNode;
use parry3d_f64::query::{PointQuery, Ray};
use parry3d_f64::shape::TriMesh;

use crate::cutter::{self, Contact, ToolLine};
use crate::error::{PathError, Result};
use crate::holes::Hole;

/// A position in a face's parameter space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Uv {
    /// First surface parameter.
    pub u: f64,
    /// Second surface parameter.
    pub v: f64,
}

/// Where on an exact surface an answer lies: the face, by its index in the
/// source, and the parameters on it. Meshes carry none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FacePosition {
    /// The face's number: its `FaceId`, the deterministic number the import
    /// gave it (decision record 0003), not a position in a selection.
    pub face: u32,
    /// The parameters on that face.
    pub uv: Uv,
}

/// A point on the surface with the outward normal there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfacePoint {
    /// The point, in the model frame.
    pub point: Point3,
    /// The outward unit normal at the point.
    pub normal: UnitVec3,
    /// The face and parameters, for exact surfaces; `None` for a mesh.
    pub position: Option<FacePosition>,
}

/// Where a ray first meets the surface.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RayHit {
    /// Distance from the ray's origin along its unit direction.
    pub distance: f64,
    /// The hit point.
    pub point: Point3,
    /// The outward unit normal there.
    pub normal: UnitVec3,
    /// The face and parameters, for exact surfaces; `None` for a mesh.
    pub position: Option<FacePosition>,
}

/// One exact face of a surface, as a strategy that reads the faces
/// themselves sees it (swarf reads their rulings, OP-07; decision record
/// 0061): the face's number and its evaluator.
#[derive(Debug, Clone, Copy)]
pub struct FaceRef<'a> {
    /// The face's number: its `FaceId`, as [`FacePosition::face`].
    pub number: u32,
    /// The face.
    pub face: &'a dyn ParametricFace,
}

/// The closest point of one face to a point.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FaceClosest {
    /// The parameters of the closest point.
    pub uv: Uv,
    /// The closest point and its normal (the face's orientation applied).
    pub point: SurfacePoint,
    /// The distance to it.
    pub distance: f64,
}

/// One trimmed face of an exact surface (spike SP-9, decision record 0017
/// item 3). Everything is in the model frame; the normal has the face's
/// orientation applied, so it points out of the material.
pub trait ParametricFace: Send + Sync + std::fmt::Debug {
    /// The parameter box `(min, max)` the face's surface is defined on.
    fn uv_bounds(&self) -> (Uv, Uv);

    /// The point and unit normal at `uv`; `None` outside the parameter box
    /// or where the normal is undefined (a singular point).
    fn point_normal(&self, uv: Uv) -> Option<SurfacePoint>;

    /// The closest point of the trimmed face to `point`.
    fn closest(&self, point: Point3) -> Option<FaceClosest>;

    /// Every hit of the ray with the trimmed face no further than
    /// `max_distance`, nearest first.
    fn ray_hits(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Vec<RayHit>;

    /// The trim test: whether `uv` lies on the face, inside its boundary
    /// loops.
    fn contains(&self, uv: Uv) -> bool;

    /// A box that holds the whole face, however it curves between any
    /// points sampled on it, where the face can give one cheaply (an exact
    /// face: its control hull, or its speed bound); `None` where it cannot.
    fn bounds(&self) -> Option<Aabb> {
        None
    }
}

/// A refined placement that stopped short of its target
/// ([`SurfaceSource::placement_shortfall`]), mm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacementShortfall {
    /// The error each triangle of the placement's tessellation was to be
    /// within of its face.
    pub target: f64,
    /// The largest error a triangle of it reached, above `target`.
    pub reached: f64,
}

/// The selected surfaces of a part, as the strategies see them.
///
/// Every query is in the model frame, whose X axis is the rotary axis.
/// Implementations must be deterministic: the same query gives the same
/// answer on any thread (NFR-06).
pub trait SurfaceSource: Send + Sync + std::fmt::Debug {
    /// A box that holds every point of the surface.
    fn bounds(&self) -> Aabb;

    /// The closest surface point to `point`, with its normal; `None` for an
    /// empty surface.
    fn project(&self, point: Point3) -> Option<SurfacePoint>;

    /// The distance from `point` to the surface.
    fn distance(&self, point: Point3) -> Option<f64> {
        self.project(point).map(|p| p.point.distance(point))
    }

    /// Whether `point` lies within `max_distance` of the surface. The same
    /// as comparing [`distance`](Self::distance), which a source may answer
    /// more cheaply by searching only within the limit.
    fn within(&self, point: Point3, max_distance: f64) -> bool {
        self.distance(point).is_some_and(|d| d <= max_distance)
    }

    /// The first surface point on the ray from `origin` along `direction`,
    /// no further than `max_distance`.
    fn cast_ray(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<RayHit>;

    /// The surface as triangles: the whole surface for a mesh, the display
    /// and fallback form for exact faces.
    fn tessellation(&self) -> &TriangleMesh;

    /// Drops the tool described by `profile` along `line` from the spindle
    /// side, and returns where it first touches: the tip and the contact
    /// point. `None` when the tool would not touch the surface anywhere on
    /// the line.
    fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact>;

    /// [`drop_tool`](Self::drop_tool) on a line where the tool is known to
    /// touch the surface at `at_least` along it from its origin, so that
    /// its answer is there or higher: a source may pass over what lies
    /// lower. The answer is the same. Simultaneous finishing places its
    /// tool touching a hidden wall, on a line that may miss the surface,
    /// where nothing else bounds the drop (OP-20; decision record 0368).
    fn drop_tool_above(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: f64,
    ) -> Option<Contact> {
        let _ = at_least;
        self.drop_tool(profile, line)
    }

    /// [`drop_tool`](Self::drop_tool) (or, with `at_least`,
    /// [`drop_tool_above`](Self::drop_tool_above)) onto the surface's
    /// triangles alone, whatever exact faces the source would drop onto:
    /// the same as those for a source with no exact drops. Two tools of
    /// which only one has an exact drop are compared like with like on it,
    /// as the shank check of simultaneous finishing does (issue #1017).
    /// A source with exact drops overrides it; a wrapper forwards it.
    fn drop_tool_tessellated(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: Option<f64>,
    ) -> Option<Contact> {
        match at_least {
            Some(floor) => self.drop_tool_above(profile, line, floor),
            None => self.drop_tool(profile, line),
        }
    }

    /// How far, in millimetres, a [`drop_tool`](Self::drop_tool) answer may
    /// lie below the highest contact on this surface: 0 for a drop solved
    /// to rounding (a mesh, which is its own surface), the exact drop's
    /// tolerance for a B-rep source dropping onto its exact faces (decision
    /// 0277). Tests that compare two drops, or a contact with a surface,
    /// accept differences within it (OI-833).
    fn drop_accuracy(&self) -> f64 {
        0.0
    }

    /// How far, in millimetres, a contact [`drop_tool`](Self::drop_tool)
    /// places may lie off this surface as [`within`](Self::within) measures
    /// it: the [`drop_accuracy`](Self::drop_accuracy), or, for a B-rep source
    /// that places its drops on a tessellation refined to a target error,
    /// that target where it is the larger (decision record 0729, Q-O2;
    /// issue #1116). A region, avoid or check set built from the same faces
    /// with the same placement allows for it, so a contact on a selected
    /// face is held and one on an avoided face is recognised; it allows
    /// for the part's and a leave zone's as well, where that is the larger
    /// ([`RegionConstraint::placed_on`](crate::RegionConstraint::placed_on);
    /// issue #1255).
    fn contact_accuracy(&self) -> f64 {
        self.drop_accuracy()
    }

    /// For a source that places its drops on a tessellation refined to a
    /// target error (decision record 0729, Q-O2), whether that refinement
    /// stopped at its limits (on triangles, rounds or side length) with a
    /// triangle still further from its face than the target: the target
    /// and the error reached (issue #1204). `None` when the refinement met
    /// its target, when the source places no drops so, or when no such
    /// refinement has been built; asking builds none. A strategy that drops
    /// on the source says so in a note after its drops. A wrapper forwards
    /// it.
    fn placement_shortfall(&self) -> Option<PlacementShortfall> {
        None
    }

    /// The tool gap (decision record 0729, Q2; OP-12): how far the
    /// tool described by `profile`, its tip at `line.origin` and its axis
    /// along `line.axis`, is above this surface, each face measured along
    /// its own outward normal over itself, over every pose as the tool
    /// moves along `query.sweep` and turns with `query.rotation` (one pose
    /// when both are none). Negative by the depth the tool cuts below a
    /// face. A face counts no tool point deeper than `query.limit` below
    /// it, so the gap is never below `-query.limit`, and a tool beyond the
    /// far side of a wall thicker than that counts nothing there. The tool
    /// is its cutting part, revolved and capped at the top of its profile;
    /// a profile that is not convex is taken as the cylinder of its cutting
    /// radius, which holds it. Faces are triangles, wound counter-clockwise
    /// seen from outside the material.
    ///
    /// The answer is an interval ([`ToolGap`]) whose `lower` is proven
    /// against the surface this source answers on, its tessellation for an
    /// exact source (see [`tool_gap_accuracy`](Self::tool_gap_accuracy)).
    /// `None` when the gap is more than `query.limit`. With
    /// [`GapQuery::accept_above`] the search stops once the gap is proven
    /// above what the caller accepts; otherwise `upper - lower` is at most
    /// [`GAP_ACCURACY`](crate::GAP_ACCURACY) unless the search's budget
    /// runs out. The default answers on [`tessellation`](Self::tessellation),
    /// testing every triangle; a source with a search structure answers
    /// faster.
    fn tool_gap(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &GapQuery,
    ) -> Option<ToolGap> {
        crate::gap::on_mesh(self.tessellation(), profile, line, query, &|_| 0.0, 0.0)
    }

    /// The triangles [`tool_gap`](Self::tool_gap) answers on for queries
    /// with the limit `limit`, each with its error against the part's own
    /// surface, for the Thorough gouge check's proof of a move (decision
    /// record 0752), which separates the tool from them. The default is the
    /// tessellation with no errors, a mesh being its own surface; an exact
    /// source gives the (refined) triangles its gap queries use. A source
    /// whose `tool_gap` answers on other geometry gives `None`, and its
    /// moves are checked by the sampled check alone.
    fn gap_triangles(&self, limit: f64) -> Option<crate::GapTriangles> {
        let _ = limit;
        let mesh = self.tessellation().clone();
        Some(crate::GapTriangles {
            second_from: mesh.triangles.len(),
            mesh,
            errors: Vec::new(),
        })
    }

    /// The largest distance, in millimetres, of a triangle
    /// [`tool_gap`](Self::tool_gap) answers on from the part's own surface:
    /// 0 for a mesh, which is its own surface; for an exact (B-rep) source,
    /// the largest of its triangles' errors against their faces, measured
    /// when the source is built (exact on planes, spheres and cylinders,
    /// sampled with a safety factor on other faces; OI-2307); the largest
    /// chord error of the tessellated solids for a part joined to held
    /// regions or tabs. `tool_gap` already takes each triangle's own error
    /// off its answer (decision record 0729, Q2 and OI-2307), so a
    /// caller does not take this off its tolerance; it says how far the
    /// answer may be from the triangles' own.
    fn tool_gap_accuracy(&self) -> f64 {
        0.0
    }

    /// [`drop_tool`](Self::drop_tool) onto the part alone, leaving out any
    /// held region or retaining tab joined to it (a [`crate::CompositeSurface`]);
    /// the same as `drop_tool` for a surface that is only the part. Tells a
    /// free end of the part from the end of a tab (decision record 0344).
    fn drop_on_part(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.drop_tool(profile, line)
    }

    /// [`cast_ray`](Self::cast_ray) onto the part alone, leaving out any
    /// held region or retaining tab joined to it (a
    /// [`crate::CompositeSurface`]); the same as `cast_ray` for a surface
    /// that is only the part. The ray analogue of
    /// [`drop_on_part`](Self::drop_on_part): reads the part's own material
    /// along a line where a tab placed by hand overlaps it (issue #971).
    fn cast_ray_on_part(
        &self,
        origin: Point3,
        direction: UnitVec3,
        max_distance: f64,
    ) -> Option<RayHit> {
        self.cast_ray(origin, direction, max_distance)
    }

    /// The round holes of the selected surfaces, found from their cylindrical
    /// faces (OP-10; decision record 0051). Only an exact (B-rep) surface has
    /// any: a mesh answers with none.
    fn holes(&self) -> &[Hole] {
        &[]
    }

    /// The exact faces of the selected surfaces, in face order, for a
    /// strategy that reads the faces themselves (swarf fits rulings on each,
    /// OP-07; decision record 0061). Only an exact (B-rep) surface has any:
    /// a mesh answers with none, and such a strategy refuses it.
    fn exact_faces(&self) -> Vec<FaceRef<'_>> {
        Vec::new()
    }
}

/// A triangle mesh with a bounding volume hierarchy, as a [`SurfaceSource`].
///
/// Normals are facet normals, taken outward from the triangle's winding
/// (counter-clockwise seen from outside, as the mesh checks of IMP-04
/// expect). The mesh's own error against the true surface is not known
/// here; it is the import's or the user's (decision record 0015 item 5).
pub struct MeshSurface {
    bvh: TriMesh,
    mesh: TriangleMesh,
    normals: Vec<Option<UnitVec3>>,
    bounds: Aabb,
    /// Two distances within this are equal up to rounding: see
    /// [`PROJECT_TIE`].
    tie: f64,
    /// The material behind each triangle, measured when first asked
    /// ([`MeshSurface::wall_at`]).
    walls: std::sync::OnceLock<Vec<f64>>,
    /// The planes of the faces meeting each triangle at a corner, found
    /// when first asked ([`crate::gap::convex_neighbours`]).
    neighbours: std::sync::OnceLock<Vec<Vec<(Vec3, f64, bool)>>>,
}

/// The fraction of the mesh's size within which two distances from a point
/// to two triangles count as equal (decision record 0113). A point on a mesh
/// edge or at a vertex is as close to every facet that meets there, up to
/// rounding; which facet a nearest-point search finds first then turns on
/// the platform's last bit (OI-319). [`SurfaceSource::project`] takes every
/// facet within this of the nearest and answers the same from either side.
/// One part in a thousand million of the mesh's diagonal is far above the
/// rounding of any coordinate and far below the written resolution.
pub const PROJECT_TIE: f64 = 1e-9;

impl std::fmt::Debug for MeshSurface {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MeshSurface")
            .field("triangles", &self.mesh.triangles.len())
            .field("bounds", &self.bounds)
            .finish_non_exhaustive()
    }
}

fn to_vector(p: Point3) -> Vector {
    Vector::new(p.x, p.y, p.z)
}

impl MeshSurface {
    /// Builds the hierarchy for `mesh`. Fails when the mesh has no triangles,
    /// an index out of range or a coordinate that is not finite.
    pub fn new(mesh: &TriangleMesh) -> Result<Self> {
        mesh.validate()?;
        if mesh.triangles.is_empty() {
            return Err(PathError::Surface("the mesh has no triangles".to_owned()));
        }
        let mut triangles = Vec::with_capacity(mesh.triangles.len());
        for i in 0..mesh.triangles.len() {
            let t = mesh.triangle(i).ok_or_else(|| {
                PathError::Surface(format!("triangle {i} refers to a missing vertex"))
            })?;
            triangles.push(t);
        }
        let normals = triangles
            .iter()
            .map(|[a, b, c]| UnitVec3::new((*b - *a).cross(*c - *a)).ok())
            .collect();
        let vertices = mesh.vertices.iter().map(|p| to_vector(*p)).collect();
        let bvh = TriMesh::new(vertices, mesh.triangles.clone())
            .map_err(|e| PathError::Surface(format!("cannot index the mesh: {e}")))?;
        let mut min = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut max = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in triangles.iter().flatten() {
            min = Point3::new(min.x.min(p.x), min.y.min(p.y), min.z.min(p.z));
            max = Point3::new(max.x.max(p.x), max.y.max(p.y), max.z.max(p.z));
        }
        let tie = PROJECT_TIE * (max - min).length().max(1.0);
        Ok(Self {
            bvh,
            mesh: mesh.clone(),
            normals,
            bounds: Aabb { min, max },
            tie,
            walls: std::sync::OnceLock::new(),
            neighbours: std::sync::OnceLock::new(),
        })
    }

    /// Number of triangles.
    pub fn triangle_count(&self) -> usize {
        self.mesh.triangles.len()
    }

    /// The triangles that could lift a tool dropped along `line` above
    /// `floor` (a tip height along the line that is certainly reached, or
    /// `None`): those whose bounding box comes within the tool's cutting
    /// radius of the line and whose best possible tip, the box's highest
    /// point less the lowest the profile gets at the box's nearest distance
    /// from the axis, is not below the floor. Conservative: it may return
    /// triangles that cannot lift the tool, never fewer. Index order, in
    /// `found`, which is emptied first.
    pub(crate) fn triangles_for_drop(
        &self,
        line: &ToolLine,
        profile: &RevolvedProfile,
        floor: Option<f64>,
        found: &mut Vec<u32>,
    ) {
        let origin = line.origin;
        let axis = line.axis.get();
        let near = |node: &BvhNode| {
            let (lo, hi) = (node.mins(), node.maxs());
            let centre = Point3::new(
                0.5 * (lo.x + hi.x),
                0.5 * (lo.y + hi.y),
                0.5 * (lo.z + hi.z),
            );
            let half = Vec3::new(
                0.5 * (hi.x - lo.x),
                0.5 * (hi.y - lo.y),
                0.5 * (hi.z - lo.z),
            );
            let w = centre - origin;
            let off = w - axis * w.dot(axis);
            let nearest = (off.length() - half.length()).max(0.0);
            let Some(lowest) = profile.height_at(nearest) else {
                return false; // beyond the cutting radius
            };
            let reach = axis.x.abs() * half.x + axis.y.abs() * half.y + axis.z.abs() * half.z;
            let top = w.dot(axis) + reach;
            // Slightly below the floor is kept, so ties are decided as before.
            floor.is_none_or(|f| top - lowest >= f - 1e-9)
        };
        found.clear();
        found.extend(self.bvh.bvh().leaves(near));
        found.sort_unstable();
    }

    /// The highest point of the surface on the infinite line, as a position
    /// along the line from its origin; `None` when the line misses the surface.
    pub(crate) fn highest_on_line(&self, line: &ToolLine) -> Option<f64> {
        let b = self.bounds;
        let size = (b.max - b.min).length() + (line.origin - b.min).length() + 1.0;
        let from = line.origin + line.axis.get() * size;
        let down = UnitVec3::new(-line.axis.get()).ok()?;
        let hit = self.cast_ray(from, down, 2.0 * size)?;
        Some((hit.point - line.origin).dot(line.axis.get()))
    }

    /// Triangle `i` and its normal, if `i` is in range.
    pub(crate) fn triangle(&self, i: u32) -> Option<[Point3; 3]> {
        self.mesh.triangle(i as usize)
    }

    fn normal(&self, i: u32, fallback: Vec3) -> UnitVec3 {
        self.normals
            .get(i as usize)
            .copied()
            .flatten()
            .or_else(|| UnitVec3::new(fallback).ok())
            .unwrap_or(UnitVec3::Z)
    }
}

impl SurfaceSource for MeshSurface {
    fn bounds(&self) -> Aabb {
        self.bounds
    }

    fn project(&self, point: Point3) -> Option<SurfacePoint> {
        let query = to_vector(point);
        let (_, (nearest, _)) = self.bvh.bvh().find_best(
            f64::MAX,
            |node: &BvhNode, _| node.aabb().distance_to_local_point(query, true),
            |i, _| {
                let tri = self.triangle(i)?;
                let q = closest_on_triangle(point, &tri);
                Some((q.distance(point), q))
            },
        )?;
        // Every triangle as near as the nearest, up to rounding: a point on
        // an edge or at a vertex is as close to each facet meeting there, and
        // which the search found first must not decide the answer (decision
        // record 0113, OI-319). The lowest-numbered gives the point, and the
        // normal is the mean of all their normals, the same from either side.
        let limit = nearest + self.tie;
        let mut tied: Vec<(u32, Point3)> = self
            .bvh
            .bvh()
            .leaves(|node: &BvhNode| node.aabb().distance_to_local_point(query, true) <= limit)
            .filter_map(|i| {
                let tri = self.triangle(i)?;
                let q = closest_on_triangle(point, &tri);
                (q.distance(point) <= limit).then_some((i, q))
            })
            .collect();
        tied.sort_unstable_by_key(|(i, _)| *i);
        let (first, closest) = *tied.first()?;
        let sum = tied.iter().fold(Vec3::ZERO, |acc, (i, q)| {
            acc + self.normal(*i, point - *q).get()
        });
        let normal = UnitVec3::new(sum).unwrap_or_else(|_| self.normal(first, point - closest));
        Some(SurfacePoint {
            point: closest,
            normal,
            position: None,
        })
    }

    fn cast_ray(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<RayHit> {
        let d = direction.get();
        let ray = Ray::new(to_vector(origin), Vector::new(d.x, d.y, d.z));
        let (i, t) = self.bvh.bvh().cast_ray(&ray, max_distance, |i, best| {
            let tri = self.triangle(i)?;
            ray_triangle(origin, d, &tri).filter(|t| *t <= best)
        })?;
        Some(RayHit {
            distance: t,
            point: origin + d * t,
            normal: self.normal(i, -d),
            position: None,
        })
    }

    fn tessellation(&self) -> &TriangleMesh {
        &self.mesh
    }

    fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        cutter::drop_on_mesh(self, profile, line)
    }

    fn drop_tool_above(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: f64,
    ) -> Option<Contact> {
        // A hair below, so a tie with the bound is decided as without it.
        cutter::drop_on_mesh_above(self, profile, line, Some(at_least - 1e-7))
    }

    fn tool_gap(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &GapQuery,
    ) -> Option<ToolGap> {
        self.tool_gap_with(profile, line, query, &|_| 0.0, 0.0)
    }
}

impl MeshSurface {
    /// How thick the material is behind a point `p` of a face with outward
    /// normal `n`: the distance along `-n` to the first face met, when that
    /// face opposes it (its outward normal more than 60 degrees against the
    /// ray: the back of a wall); infinite when the first face met is a side
    /// (the material turns a convex edge) or none is met.
    pub(crate) fn wall_at(&self, p: Point3, n: UnitVec3) -> f64 {
        let d = -n.get();
        let step = self.tie + 1e-9;
        let origin = p + d * step;
        let ray = Ray::new(to_vector(origin), Vector::new(d.x, d.y, d.z));
        let hit = self.bvh.bvh().cast_ray(&ray, f64::MAX, |i, best| {
            let tri = self.triangle(i)?;
            ray_triangle(origin, d, &tri).filter(|t| *t <= best)
        });
        match hit {
            Some((i, t)) => match self.normals.get(i as usize).copied().flatten() {
                Some(m) if m.get().dot(d) > 0.5 => t + step,
                _ => f64::INFINITY,
            },
            None => f64::INFINITY,
        }
    }

    /// The thinnest material behind each triangle, sampled at its centre
    /// and halfway from there to each corner ([`Self::wall_at`]), measured
    /// once, in parallel, each alone and in order (NFR-06). A sample is no
    /// bound: it serves only to name a thin wall (decision record
    /// 0729, Terms: *Thin wall*), never to keep a move.
    fn walls(&self) -> &[f64] {
        if let Some(done) = self.walls.get() {
            return done;
        }
        // Measured outside the cell's initialiser: the work is parallel, and
        // a worker waiting for it may take up another gap query over this
        // same surface, which would enter the cell again on the same thread
        // and never return. Threads that miss together each measure, in the
        // same order, and the first published is kept.
        #[cfg(test)]
        reenter_hook();
        let ids: Vec<u32> = (0..self.mesh.triangles.len())
            .map(|i| u32::try_from(i).unwrap_or(u32::MAX))
            .collect();
        let measured = crate::parallel::map_in_order(&ids, |&i| {
            let (Some(t), Some(Some(n))) =
                (self.triangle(i), self.normals.get(i as usize).copied())
            else {
                return f64::INFINITY;
            };
            let c = Point3::new(
                (t[0].x + t[1].x + t[2].x) / 3.0,
                (t[0].y + t[1].y + t[2].y) / 3.0,
                (t[0].z + t[1].z + t[2].z) / 3.0,
            );
            std::iter::once(c)
                .chain(t.iter().map(|p| c + (*p - c) * 0.5))
                .map(|p| self.wall_at(p, n))
                .fold(f64::INFINITY, f64::min)
        });
        self.walls.get_or_init(|| measured)
    }

    /// The tool gap over this mesh standing for a surface each triangle
    /// lies within `error` of (by its index), `largest` the most of them:
    /// each triangle's bounds and values are taken that much lower, so the
    /// answer holds the surface's gap ([`SurfaceSource::tool_gap`]).
    pub(crate) fn tool_gap_with(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &GapQuery,
        error: &dyn Fn(u32) -> f64,
        largest: f64,
    ) -> Option<ToolGap> {
        if !line.origin.is_finite() || !query.limit.is_finite() {
            return None;
        }
        let outline = crate::gap::Outline::new(profile);
        let body = crate::gap::Body::new(&outline, line, query);
        let reach = query.limit + largest;
        let near = body.bounds(reach);
        let mut found: Vec<u32> = self
            .bvh
            .bvh()
            .leaves(|node: &BvhNode| {
                let (lo, hi) = (node.mins(), node.maxs());
                let b = Aabb {
                    min: Point3::new(lo.x, lo.y, lo.z),
                    max: Point3::new(hi.x, hi.y, hi.z),
                };
                crate::gap::overlaps(&near, &b) && body.near(&b, reach)
            })
            .filter(|i| {
                self.triangle(*i)
                    .is_some_and(|t| body.far_from(&t) <= reach)
            })
            .collect();
        found.sort_unstable();
        if let Some(wall) = query.skip_walls_thinner_than {
            let walls = self.walls();
            found.retain(|&i| walls.get(i as usize).is_none_or(|w| *w >= wall));
        }
        let triangles = found
            .into_iter()
            .filter_map(|i| self.triangle(i).map(|t| (i, t)));
        let neighbours = self
            .neighbours
            .get_or_init(|| crate::gap::convex_neighbours(&self.mesh));
        crate::gap::search(
            &body,
            triangles,
            query.limit,
            query.accept,
            query.pieces,
            error,
            &|i| neighbours.get(i as usize).cloned().unwrap_or_default(),
        )
    }
}

/// The closest point of triangle `t` to `p` (Ericson, Real-Time Collision
/// Detection, 5.1.5), evaluated directly in double precision.
pub(crate) fn closest_on_triangle(p: Point3, t: &[Point3; 3]) -> Point3 {
    let [a, b, c] = *t;
    let ab = b - a;
    let ac = c - a;
    let ap = p - a;
    let d1 = ab.dot(ap);
    let d2 = ac.dot(ap);
    if d1 <= 0.0 && d2 <= 0.0 {
        return a;
    }
    let bp = p - b;
    let d3 = ab.dot(bp);
    let d4 = ac.dot(bp);
    if d3 >= 0.0 && d4 <= d3 {
        return b;
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let v = d1 / (d1 - d3);
        return a + ab * v;
    }
    let cp = p - c;
    let d5 = ab.dot(cp);
    let d6 = ac.dot(cp);
    if d6 >= 0.0 && d5 <= d6 {
        return c;
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let w = d2 / (d2 - d6);
        return a + ac * w;
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let w = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return b + (c - b) * w;
    }
    let denom = va + vb + vc;
    if denom.abs() <= f64::MIN_POSITIVE {
        // Degenerate triangle: the closest of its three edges.
        let candidates = [
            closest_on_segment(p, a, b),
            closest_on_segment(p, b, c),
            closest_on_segment(p, c, a),
        ];
        return candidates
            .into_iter()
            .min_by(|x, y| x.distance(p).total_cmp(&y.distance(p)))
            .unwrap_or(a);
    }
    let v = vb / denom;
    let w = vc / denom;
    a + ab * v + ac * w
}

fn closest_on_segment(p: Point3, a: Point3, b: Point3) -> Point3 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    if l2 <= f64::MIN_POSITIVE {
        return a;
    }
    a + ab * ((p - a).dot(ab) / l2).clamp(0.0, 1.0)
}

/// Möller and Trumbore's ray and triangle test: the distance along the unit
/// direction `d`, or `None`. Both sides of the triangle are hit.
pub(crate) fn ray_triangle(o: Point3, d: Vec3, t: &[Point3; 3]) -> Option<f64> {
    let [a, b, c] = *t;
    let e1 = b - a;
    let e2 = c - a;
    let p = d.cross(e2);
    let det = e1.dot(p);
    // A ray parallel to the triangle's plane, to within rounding, misses it:
    // from such a `det` the hit lands anywhere along the ray (issue #1235, a
    // ray lying in a blade's face was taken to hit 10 mm above the part). The
    // rounding is of the order of the edges' lengths' product, and of the
    // corners' rounding, as far from the origin as they are, times the
    // edges' lengths: on a fine mesh far along the axis the second is the
    // larger. A ray in the plane of a face of a closed mesh meets the faces
    // beside it there.
    let (l1, l2) = (e1.length(), e2.length());
    let far = [a, b, c]
        .iter()
        .flat_map(|v| [v.x.abs(), v.y.abs(), v.z.abs()])
        .fold(0.0, f64::max);
    if det.abs() <= 1e-12 * l1 * l2 + 64.0 * f64::EPSILON * far * (l1 + l2) {
        return None;
    }
    let inv = 1.0 / det;
    let s = o - a;
    let u = s.dot(p) * inv;
    if !(-1e-12..=1.0 + 1e-12).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = d.dot(q) * inv;
    if v < -1e-12 || u + v > 1.0 + 1e-12 {
        return None;
    }
    let dist = e2.dot(q) * inv;
    (dist >= 0.0).then_some(dist)
}

#[cfg(test)]
thread_local! {
    /// What a test runs once, on the thread, as the wall distances begin to
    /// be measured: the query a waiting worker takes up (see `walls`).
    static REENTER: std::cell::RefCell<Option<Box<dyn FnOnce()>>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
fn reenter_hook() {
    if let Some(job) = REENTER.with(|h| h.borrow_mut().take()) {
        job();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod gap_with_error_tests {
    use super::*;
    use crate::gap::GAP_ACCURACY;
    use openchuck_types::tool::profile::{ProfilePoint, ProfileSegment, ToolProfile};

    /// Four uneven triangles (the tool-gap tests' `uneven`, seed 0.3, 0.7,
    /// 0.2, 0.9).
    fn uneven() -> MeshSurface {
        let v = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
        MeshSurface::new(&TriangleMesh {
            vertices: vec![
                v(-4.0, -4.0, -1.7),
                v(0.21, -4.0, 0.0),
                v(4.0, -4.0, -0.8),
                v(-4.0, 4.0, -1.1),
                v(-0.21, 4.0, 0.06),
                v(4.0, 4.0, -1.4),
            ],
            triangles: vec![[0, 1, 4], [0, 4, 3], [1, 2, 5], [1, 5, 4]],
        })
        .unwrap()
    }

    /// A bull nose of radius 1.5 and corner 0.4, 10 mm of flute.
    fn bull() -> RevolvedProfile {
        ToolProfile {
            segments: vec![
                ProfileSegment::Line {
                    to: ProfilePoint::new(1.1, 0.0),
                },
                ProfileSegment::Arc {
                    to: ProfilePoint::new(1.5, 0.4),
                    centre: ProfilePoint::new(1.1, 0.4),
                },
                ProfileSegment::Line {
                    to: ProfilePoint::new(1.5, 10.0),
                },
            ],
        }
        .validate()
        .unwrap()
    }

    /// A flat end of radius 1.5, 10 mm of flute.
    fn flat() -> RevolvedProfile {
        ToolProfile {
            segments: vec![
                ProfileSegment::Line {
                    to: ProfilePoint::new(1.5, 0.0),
                },
                ProfileSegment::Line {
                    to: ProfilePoint::new(1.5, 10.0),
                },
            ],
        }
        .validate()
        .unwrap()
    }

    #[test]
    fn req_op_12_a_tool_below_a_triangles_layer_but_within_its_faces_is_counted() {
        // A triangle stands for a face within its error `e`, so the face's
        // layer reaches `e` lower than the triangle's. A tool whose whole
        // cutting part is between the two floors is in the face's material
        // there: the answer must count it, not read it as clear (the review
        // of 1 Dec 2026, finding M4; the owner's answer Q-GAPERR A).
        let v = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
        let surface = MeshSurface::new(&TriangleMesh {
            vertices: vec![v(-50.0, -50.0, 0.0), v(50.0, -50.0, 0.0), v(0.0, 50.0, 0.0)],
            triangles: vec![[0, 1, 2]],
        })
        .unwrap();
        let (limit, e) = (0.0125, 0.005);
        let top = -(limit + 0.5 * e);
        let line = ToolLine {
            origin: Point3::new(0.0, 0.0, top - 10.0),
            axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
        };
        for query in [
            GapQuery::pose(limit),
            GapQuery::pose(limit).accept_above(-0.01).within_pieces(0),
            GapQuery::swept(Vec3::new(2.0, 0.0, 0.0), limit),
            GapQuery::swept(Vec3::new(2.0, 0.0, 0.0), limit)
                .accept_above(-0.01)
                .within_pieces(0),
        ] {
            let gap = surface.tool_gap_with(&flat(), &line, &query, &|_| e, e);
            let Some(gap) = gap else {
                panic!("{query:?}: read as clear, below the triangle's layer");
            };
            assert!(gap.lower <= top + e, "{query:?}: {gap:?}");
        }
    }

    #[test]
    fn req_op_12_a_value_found_only_in_a_triangles_widened_layer_is_not_a_depth() {
        // A triangle stands for a face within its error `e`, so its layer
        // is searched `e` deeper than the face's (finding M4). A tool point
        // found in that extra band may be counted by the triangle and not
        // by the face: the face may be `e` higher, and the point then more
        // than the layer below it. Such a value proves no depth: the answer
        // keeps its proven bound and has no real value above it. A value
        // found within the layer less the error is counted by the face
        // wherever it is, and gives the interval (the review of 2 Dec 2026,
        // the witness finding; the owner's answer Q-1057-ROUND2 B).
        let v = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
        let surface = MeshSurface::new(&TriangleMesh {
            vertices: vec![v(-50.0, -50.0, 0.0), v(50.0, -50.0, 0.0), v(0.0, 50.0, 0.0)],
            triangles: vec![[0, 1, 2]],
        })
        .unwrap();
        let (limit, e) = (0.0125, 0.005);
        let at = |top: f64| ToolLine {
            origin: Point3::new(0.0, 0.0, top - 10.0),
            axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
        };
        let query = GapQuery::pose(limit);
        // In the band: 0.010 mm below the triangle, which may stand for a
        // face 0.005 mm above it, 0.015 mm below that.
        let band = surface
            .tool_gap_with(&flat(), &at(-0.010), &query, &|_| e, e)
            .expect("within the widened layer");
        assert!(band.lower <= -0.010, "{band:?}");
        assert!(band.upper.is_infinite() && band.upper > 0.0, "{band:?}");
        // Reaching up into the layer less the error, 0.0075 mm below the
        // triangle, the tool has a point every face within the error
        // counts, and it reaches down through each such face's whole layer:
        // the gap is the layer's depth whichever the face is, a real value.
        let inside = surface
            .tool_gap_with(&flat(), &at(-0.005), &query, &|_| e, e)
            .unwrap();
        assert!((inside.upper + limit).abs() < 1e-9, "{inside:?}");
        assert!(inside.lower <= -limit, "{inside:?}");
        // With no error, the layer is the face's: the value found at its
        // floor is the gap, as before.
        let exact = surface
            .tool_gap_with(&flat(), &at(-0.010), &query, &|_| 0.0, 0.0)
            .unwrap();
        assert!((exact.upper + limit).abs() < 1e-9, "{exact:?}");
    }

    #[test]
    fn req_op_12_a_tool_within_the_side_margin_is_counted_by_the_face_across_it() {
        // A face's side margin (`gap::SIDE_MARGIN`, 1e-7 mm) takes a tool
        // that far over the side as off the face. Where another face is
        // across the side, that face counts it, whatever the edge: a flat
        // end cutting 0.02 mm below a face at z = 0 and over its side at
        // x = 0 by 5e-8 mm is read as cutting with a coplanar neighbour or
        // one sloping away at 45 degrees, and at its true depth into the
        // material, 5e-8 mm, beside a wall going down (the review of 1 Dec
        // 2026, the side-margin finding; the owner's answer Q-SIDEMARGIN
        // (i): at an open mesh edge, with no face across, nothing is
        // counted by convention, OI-2316).
        let v = |x: f64, y: f64, z: f64| Point3::new(x, y, z);
        let (a, b, c) = (v(-50.0, -50.0, 0.0), v(0.0, -50.0, 0.0), v(0.0, 50.0, 0.0));
        let limit = 0.0125;
        let line = ToolLine {
            origin: Point3::new(1.5 - 5e-8, 0.0, -0.02),
            axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
        };
        for (name, d, e, at_most) in [
            (
                "coplanar",
                v(50.0, -50.0, 0.0),
                v(50.0, 50.0, 0.0),
                -limit + 1e-9,
            ),
            (
                "convex, 45 degrees",
                v(50.0, -50.0, -50.0),
                v(50.0, 50.0, -50.0),
                -limit + 1e-9,
            ),
            (
                "convex, a wall down",
                v(0.0, -50.0, -50.0),
                v(0.0, 50.0, -50.0),
                -4e-8,
            ),
        ] {
            let surface = MeshSurface::new(&TriangleMesh {
                vertices: vec![a, b, c, d, e],
                triangles: vec![[0, 1, 2], [1, 3, 4], [1, 4, 2]],
            })
            .unwrap();
            for query in [
                GapQuery::pose(limit),
                GapQuery::pose(limit).accept_above(-0.01).within_pieces(0),
                GapQuery::pose(limit)
                    .accept_above(-0.01)
                    .within_pieces(4096),
            ] {
                let gap = surface.tool_gap(&flat(), &line, &query);
                let Some(gap) = gap else {
                    panic!("{name} {query:?}: read as clear");
                };
                assert!(gap.lower <= at_most, "{name} {query:?}: {gap:?}");
                assert!(gap.lower >= -limit - 1e-9, "{name} {query:?}: {gap:?}");
            }
        }
    }

    #[test]
    fn req_op_12_a_budgeted_query_with_no_acceptance_is_narrowed_as_the_budget_allows() {
        // Only a query with an acceptance stops at the first value found
        // below it: one given a number of pieces and no acceptance has no
        // pass to settle, so it narrows its answer as far as the pieces
        // allow, as a query with no budget does (the review of 2 Dec 2026,
        // the budgeted early-exit finding).
        let surface = uneven();
        let tool = bull();
        let line = ToolLine {
            origin: Point3::new(0.3, -0.2, -0.3),
            axis: UnitVec3::new(Vec3::new(0.3, 0.2, 1.0)).unwrap(),
        };
        let query = GapQuery::pose(4.0);
        let exact = surface.tool_gap(&tool, &line, &query).unwrap();
        let budgeted = surface
            .tool_gap(&tool, &line, &query.within_pieces(4096))
            .unwrap();
        assert!(
            budgeted.upper - budgeted.lower <= exact.upper - exact.lower + GAP_ACCURACY,
            "{budgeted:?} against {exact:?}"
        );
    }

    #[test]
    fn req_op_12_a_budgeted_query_stops_once_its_answer_cannot_be_a_pass() {
        // A caller that gives the search a number of pieces only asks
        // whether the gap is above its acceptance. Where each triangle
        // stands for its face within a stated error, a value found less
        // that error below the acceptance already decides it: the answer's
        // lower bound is at most that value, so the search stops there
        // instead of narrowing (the review of 29 Nov 2026, lane A finding
        // 2). The error is chosen so that the value found is below the
        // acceptance while the value plus twice the error is above it:
        // no real point is confirmed below the acceptance, but none can
        // be proven above it either.
        let surface = uneven();
        let tool = bull();
        let line = ToolLine {
            origin: Point3::new(0.3, -0.2, -0.3),
            axis: UnitVec3::new(Vec3::new(0.3, 0.2, 1.0)).unwrap(),
        };
        let accept = -0.01;
        let query = GapQuery::pose(4.0).accept_above(accept);
        let exact = surface.tool_gap(&tool, &line, &query).unwrap();
        assert!(exact.upper < accept, "{exact:?}");
        // value = gap - error < accept < gap + error.
        let error = accept - exact.upper + 1e-3;
        let short = surface
            .tool_gap_with(&tool, &line, &query.within_pieces(4096), &|_| error, error)
            .unwrap();
        assert!(short.lower < accept, "{short:?}");
        // The value found is the answer's upper less twice the error; a
        // search narrowed to the accuracy has its lower within that of it.
        let found = short.upper - 2.0 * error;
        assert!(
            found - short.lower > 10.0 * GAP_ACCURACY,
            "{short:?} was narrowed although it could not pass (error {error}, exact {exact:?})"
        );
    }

    /// The wall distances are measured in parallel, and a worker waiting for
    /// that may take up another query over the same surface (the shared
    /// surfaces of issue #1161 make that likely). The cell is only published
    /// into, so the second query's own measurement, begun on the same thread
    /// in the middle of the first, finishes: on a pool of one thread both
    /// return, with the same distances.
    #[test]
    fn req_nfr_04_a_query_taken_up_while_the_walls_are_measured_finishes() {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let pool = rayon::ThreadPoolBuilder::new()
                .num_threads(1)
                .build()
                .unwrap();
            let out = pool.install(|| {
                let surface = std::sync::Arc::new(uneven());
                let inner = std::sync::Arc::clone(&surface);
                REENTER.with(|h| {
                    *h.borrow_mut() = Some(Box::new(move || {
                        inner.walls();
                    }));
                });
                surface.walls().to_vec()
            });
            let _ = tx.send(out);
        });
        let walls = rx
            .recv_timeout(std::time::Duration::from_secs(60))
            .expect("the wall measurement did not finish: it was entered again on the same thread");
        assert_eq!(walls.len(), 4);
    }
}

#[cfg(test)]
mod ray_tests {
    use super::*;

    /// A ray lying in a triangle's plane (a pass along the rotary axis over
    /// the corner of a thin blade, whose back face contains the tool axis)
    /// meets the triangle nowhere but on it: rounding leaves such a ray a
    /// hair off parallel, and the hit must not land far down the ray, where
    /// the drop would take it for the top of the part (issue #1235, the
    /// macOS failure of the blade-corner roughing test).
    #[test]
    fn req_op_12_a_ray_in_a_triangles_plane_hits_it_only_on_it() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        let origin = Point3::new(6.0, 0.0, 0.0);
        for k in 0..1440 {
            let (s, c) = (f64::from(k) * 0.25).to_radians().sin_cos();
            let radial = Vec3::new(0.0, c, s);
            // A blade leaning 45 degrees: its back face holds `radial` and
            // the face's normal is along the blade.
            let lean = (x + x.cross(radial)) * std::f64::consts::FRAC_1_SQRT_2;
            let n = radial.cross(lean);
            let at = |r: f64, side: f64| origin + radial * r + n * (0.4 * side);
            for tri in [
                [at(5.5, -1.0), at(11.75, -1.0), at(11.75, 1.0)],
                [at(5.5, -1.0), at(11.75, 1.0), at(5.5, 1.0)],
            ] {
                let from = origin + radial * 40.0;
                if let Some(t) = ray_triangle(from, -radial, &tri) {
                    let p = from + radial * (-t);
                    let off = closest_on_triangle(p, &tri).distance(p);
                    assert!(
                        off < 1e-9,
                        "A {}: a hit {off} mm off the triangle",
                        f64::from(k) * 0.25
                    );
                }
            }
        }
    }

    /// The same for a fine face far from the origin (edges of 10 and 1
    /// micrometres at X 100 to 200 mm on a long part), cast from as far off as the drop casts
    /// its ray: the rounding of the corners there, not of the edges, sets
    /// how near parallel the ray can read.
    #[test]
    fn req_op_12_a_ray_in_a_fine_far_triangles_plane_hits_it_only_on_it() {
        let x = Vec3::new(1.0, 0.0, 0.0);
        for (i, edge) in (0..400_u32).map(|i| (i / 2, if i % 2 == 0 { 0.01 } else { 0.001 })) {
            let along = 100.0 + 0.5 * f64::from(i) + 0.123_456_789;
            for k in 0..72 {
                let angle = f64::from(k) * 5.0 + 0.37 * f64::from(i);
                let (s, c) = angle.to_radians().sin_cos();
                let radial = Vec3::new(0.0, c, s);
                let lean = (x + x.cross(radial)) * std::f64::consts::FRAC_1_SQRT_2;
                let n = radial.cross(lean);
                let origin = Point3::new(along, 0.0, 0.0);
                let at = |r: f64, side: f64| origin + radial * r + n * (0.5 * edge * side);
                let tip = 11.75 + 0.001 * f64::from(k);
                for tri in [
                    [at(tip - edge, -1.0), at(tip, -1.0), at(tip, 1.0)],
                    [at(tip - edge, -1.0), at(tip, 1.0), at(tip - edge, 1.0)],
                ] {
                    // A ray square to the face still meets it.
                    let mid = tri[0] + ((tri[1] - tri[0]) + (tri[2] - tri[0])) * (1.0 / 3.0);
                    assert!(
                        ray_triangle(mid + lean * 450.0, -lean, &tri).is_some(),
                        "X {along} A {angle}: a ray square to the face misses it"
                    );
                    let from = origin + radial * 450.0;
                    if let Some(t) = ray_triangle(from, -radial, &tri) {
                        let p = from + radial * (-t);
                        let off = closest_on_triangle(p, &tri).distance(p);
                        assert!(
                            off < 1e-6,
                            "X {along} A {angle}: a hit {off} mm off the triangle"
                        );
                    }
                }
            }
        }
    }
}
