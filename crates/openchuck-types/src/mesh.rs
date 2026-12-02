// SPDX-License-Identifier: AGPL-3.0-or-later
//! Indexed triangle meshes.

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::geometry::{Aabb, Point3};

/// An indexed triangle mesh in millimetres.
///
/// Validity checks beyond indexing and finiteness (holes, non-manifold edges,
/// flipped normals, IMP-04) live in `openchuck-geom`.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TriangleMesh {
    /// Vertex positions.
    pub vertices: Vec<Point3>,
    /// Triangles as counter-clockwise vertex indices (outward normal by the right-hand rule).
    pub triangles: Vec<[u32; 3]>,
}

impl TriangleMesh {
    /// Fails if a vertex is not finite or a triangle refers to a missing vertex.
    pub fn validate(&self) -> Result<()> {
        for (i, v) in self.vertices.iter().enumerate() {
            v.validate(&format!("vertices[{i}]"))?;
        }
        let count = self.vertices.len();
        for (i, tri) in self.triangles.iter().enumerate() {
            for &index in tri {
                if usize::try_from(index).map_or(true, |index| index >= count) {
                    return Err(Error::invalid(
                        format!("triangles[{i}]"),
                        format!("vertex index {index} is out of range (mesh has {count} vertices)"),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The corners of triangle `index`, or `None` if it or a vertex is missing.
    pub fn triangle(&self, index: usize) -> Option<[Point3; 3]> {
        let [a, b, c] = *self.triangles.get(index)?;
        let get = |i: u32| self.vertices.get(usize::try_from(i).ok()?).copied();
        Some([get(a)?, get(b)?, get(c)?])
    }

    /// The box the vertices lie in, or `None` when the mesh has none.
    pub fn bounds(&self) -> Option<Aabb> {
        let first = *self.vertices.first()?;
        let (mut min, mut max) = (first, first);
        for v in &self.vertices {
            min = Point3::new(min.x.min(v.x), min.y.min(v.y), min.z.min(v.z));
            max = Point3::new(max.x.max(v.x), max.y.max(v.y), max.z.max(v.z));
        }
        Some(Aabb { min, max })
    }

    /// How far the farthest vertex lies from the X axis, which is the rotary
    /// axis in the model frame, or `None` when the mesh has no vertices.
    /// Less than the corner of [`TriangleMesh::bounds`] wherever the mesh
    /// does not fill that corner.
    pub fn radius_about_x(&self) -> Option<f64> {
        self.vertices
            .iter()
            .map(|v| v.y.hypot(v.z))
            .reduce(f64::max)
    }
}
