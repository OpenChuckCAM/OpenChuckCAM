// SPDX-License-Identifier: AGPL-3.0-or-later
//! One nominal coverage/target description for viewport and Setup (0252).
//! Geometry describes the supplied placed mesh; source accuracy stays explicit.
//! It is not a sweep, clearance or completion certificate.

use openchuck_types::geometry::Point3;
use openchuck_types::units::Degrees;

use super::extents::FacingExtent;
use super::geometry::{CoverageRectangle, EndTarget, FacingEnd, FacingPlane};
use super::held::{self, Unfaced};
use super::parameter;
use super::plan::FacingSetup;
use super::selection::{ResolvedSide, SideSelection};
use crate::error::{PathError, Result};
use crate::params::{Parameters, names};
use crate::rotary::RotaryMapping;

/// An indexed plane with its requested coverage, before cutter overlap.
#[derive(Debug, Clone, PartialEq)]
pub struct FaceDescription {
    /// Nominal target plane (legacy Flat can retain protected protrusions).
    pub target: ResolvedSide,
    /// Requested rectangle, already including the user-entered margin.
    pub coverage: CoverageRectangle,
    /// What of `coverage` is left unfaced beside a held region, along X;
    /// empty when the tool reaches all of it (decision 0685).
    pub unfaced: Vec<Unfaced>,
}
impl FaceDescription {
    /// The rectangle Facing faces and its completion check proves:
    /// `coverage` less what is left unfaced beside a held region.
    pub fn faced(&self) -> CoverageRectangle {
        let [u0, _] = self.coverage.min();
        let [u1, _] = self.coverage.max();
        self.coverage.with_u(faced_span((u0, u1), &self.unfaced))
    }

    /// Four corners in winding order for both host diagrams. No guessed
    /// silhouette, projected AABB or tool-centre offset enters these points.
    pub fn corners(&self) -> Result<[Point3; 4]> {
        let [u0, v0] = self.coverage.min();
        let [u1, v1] = self.coverage.max();
        let point = |u, v| self.target.plane.point(u, v, self.target.offset);
        Ok([
            point(u0, v0)?,
            point(u1, v0)?,
            point(u1, v1)?,
            point(u0, v1)?,
        ])
    }
}

/// Nominal finished setting and requested coverage. Protected geometry and
/// intentional leftovers remain distinct from this surface in every mode.
#[derive(Debug, Clone, PartialEq)]
pub enum FacingGeometry {
    /// Legacy Flat nominal settings; the existing composite target may rise
    /// above these planes and must remain visible in completion reporting.
    Flat {
        /// In legacy angle-list order.
        faces: Vec<FaceDescription>,
    },
    /// Four selected box faces followed by ordered arbitrary A faces.
    Box {
        /// In effective cut order.
        faces: Vec<FaceDescription>,
    },
    /// End selected from actual workholding, never an inferred tip orientation.
    End {
        /// Which unheld end.
        end: FacingEnd,
        /// Model-derived X and length, excluding tabs and held stock.
        target: EndTarget,
        /// YZ rectangle at the target X.
        coverage: CoverageRectangle,
    },
    /// Legacy round target; coverage has full circumference in this X span.
    Round {
        /// Existing finished-diameter setting; margin never changes it.
        diameter: f64,
        /// Axial coverage including margin at both ends.
        x_extent: (f64, f64),
        /// What of `x_extent` is left unfaced beside a held region.
        unfaced: Vec<Unfaced>,
        /// Where the part with its stock to leave stands above the finished
        /// radius, so the face is left unfaced there (issue #996, the
        /// owner's answer O3), in X order.
        above: Vec<PartAbove>,
    },
}

/// How far past Round's finished radius the part with its stock to leave
/// may reach and still be faced at it, millimetres (issue #996): a part that
/// only touches the radius, to a float's rounding (an STL's single-precision
/// corners).
pub(crate) const TOUCH: f64 = 1e-6;

/// A stretch along X where the part with its stock to leave stands above
/// Round's finished radius (issue #996): the passes there follow the part,
/// and the face is left unfaced there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PartAbove {
    /// The stretch along X, `(low, high)`, millimetres: where the part with
    /// its stock to leave reaches past the finished radius.
    pub x: (f64, f64),
    /// The furthest the part with its stock to leave reaches from the rotary
    /// axis there, millimetres.
    pub reach: f64,
}

/// Where the part with its stock to leave (`leave`) stands further than
/// `radius` from the rotary axis (X), within `span` (issue #996): exact over
/// the part's triangles. A cross-section of a triangle is a segment whose
/// ends lie on its edges, and the distance from the axis is convex along a
/// segment, so the furthest point of a cross-section is on an edge; along
/// an edge the squared distance is a quadratic, so where it passes `radius`
/// is found in closed form. `error` is how far the source may lie outside
/// the triangles, added to their distance. A part within 1e-6 mm of the
/// radius only touches it. Stretches that touch are joined.
pub(crate) fn part_above(
    part: &openchuck_types::mesh::TriangleMesh,
    radius: f64,
    leave: f64,
    error: f64,
    span: (f64, f64),
) -> Vec<PartAbove> {
    let limit = radius - leave - error + TOUCH;
    if limit.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
        return vec![PartAbove {
            x: span,
            reach: f64::INFINITY,
        }];
    }
    let mut out: Vec<PartAbove> = Vec::new();
    let mut push = |x0: f64, x1: f64, reach: f64| {
        let (lo, hi) = (x0.min(x1).max(span.0), x0.max(x1).min(span.1));
        if lo <= hi {
            out.push(PartAbove {
                x: (lo, hi),
                reach: reach + leave + error,
            });
        }
    };
    let r = |p: Point3| p.y.hypot(p.z);
    for t in &part.triangles {
        let [t0, t1, t2] = *t;
        for (i, j) in [(t0, t1), (t1, t2), (t2, t0)] {
            let (Some(a), Some(b)) = (part.vertices.get(i as usize), part.vertices.get(j as usize))
            else {
                continue;
            };
            let (a, b) = (*a, *b);
            if r(a).max(r(b)) <= limit {
                // Convex along the edge: its furthest point is an end.
                continue;
            }
            // |(ay, az) + s (dy, dz)|^2 = limit^2, for s in [0, 1].
            let (dy, dz) = (b.y - a.y, b.z - a.z);
            let qa = dy * dy + dz * dz;
            let qb = 2.0 * (a.y * dy + a.z * dz);
            let qc = a.y * a.y + a.z * a.z - limit * limit;
            let x = |s: f64| a.x + (b.x - a.x) * s;
            let disc = qb * qb - 4.0 * qa * qc;
            if qa <= 0.0 || disc <= 0.0 {
                // Everywhere past the limit (an end is): the whole edge.
                push(a.x, b.x, r(a).max(r(b)));
                continue;
            }
            let root = disc.sqrt();
            let (s1, s2) = ((-qb - root) / (2.0 * qa), (-qb + root) / (2.0 * qa));
            // Past the limit for s < s1 and s > s2.
            if s1 > 0.0 {
                push(a.x, x(s1.min(1.0)), r(a));
            }
            if s2 < 1.0 {
                push(x(s2.max(0.0)), b.x, r(b));
            }
        }
    }
    out.sort_by(|p, q| p.x.0.total_cmp(&q.x.0));
    let mut joined: Vec<PartAbove> = Vec::new();
    for p in out {
        match joined.last_mut() {
            Some(last) if p.x.0 <= last.x.1 => {
                last.x.1 = last.x.1.max(p.x.1);
                last.reach = last.reach.max(p.reach);
            }
            _ => joined.push(p),
        }
    }
    joined
}

/// How much further than the stock to leave a stretch of part above Round's
/// finished radius is widened, millimetres (issue #996): the passes are
/// sampled along the spiral, so where they come down onto the target beside
/// such a stretch is known only to about a sample's advance along X.
pub(crate) const ROUND_EDGE: f64 = 0.05;

/// How far a stretch in `above` is widened at both ends to give what is left
/// unfaced (issue #996):
/// - the passes keep the stock to leave from the part with a tool grown by
///   it, so a cut at the target is possible only that far beyond the
///   stretch, less the check's reserve on a cut's radius;
/// - the spiral's turns are a stepover apart, so the last turn at the target
///   beside a stretch can stand up to a stepover short of where one could;
/// - the sampling of the spiral ([`ROUND_EDGE`]).
///
/// So what is left unfaced is at most a stepover more than the part itself
/// demands.
pub(crate) fn above_grow(leave: f64, stepover: f64) -> f64 {
    leave + stepover + super::validation::ROUND_RESERVE + ROUND_EDGE
}

/// `spans` less the stretches `above`, each widened by `grow` at both ends.
pub(crate) fn less_above(spans: &[(f64, f64)], above: &[PartAbove], grow: f64) -> Vec<(f64, f64)> {
    let mut out = spans.to_vec();
    for a in above {
        let (lo, hi) = (a.x.0 - grow, a.x.1 + grow);
        out = out
            .into_iter()
            .flat_map(|(s0, s1)| {
                let mut parts = Vec::new();
                if s0 < lo.min(s1) {
                    parts.push((s0, lo.min(s1)));
                }
                if hi.max(s0) < s1 {
                    parts.push((hi.max(s0), s1));
                }
                parts
            })
            .collect();
    }
    out
}

/// `requested` less the unfaced spans at its ends.
pub(crate) fn faced_span(requested: (f64, f64), unfaced: &[Unfaced]) -> (f64, f64) {
    unfaced
        .iter()
        .fold(requested, |(lo, hi), u| match u.beside {
            FacingEnd::Start => (lo.max(u.x.1), hi),
            FacingEnd::Far => (lo, hi.min(u.x.0)),
        })
}

impl FacingGeometry {
    /// Everything left unfaced beside a held region, face by face.
    pub fn unfaced(&self) -> Vec<Unfaced> {
        match self {
            Self::Flat { faces } | Self::Box { faces } => faces
                .iter()
                .flat_map(|f| f.unfaced.iter().copied())
                .collect(),
            Self::Round { unfaced, .. } => unfaced.clone(),
            Self::End { .. } => Vec::new(),
        }
    }
}

/// Coverage choices and source-bound status accompanying nominal geometry.
#[derive(Debug, Clone, PartialEq)]
pub struct FacingDescription {
    /// Requested geometry; cutter sweep is a separate generated result.
    pub geometry: FacingGeometry,
    /// The selected meaning of the bounding geometry.
    pub extent: FacingExtent,
    /// User-entered margin, separate from extension and source error.
    pub margin: f64,
    /// Bound from the placed mesh to the original source; None is unknown.
    /// Hosts must not present an unknown STEP projection as certified exact.
    pub source_projection_error: Option<f64>,
}

/// [`describe`], for a generated path: where legacy Flat passes along X
/// are lifted off the face beside a held region, its unfaced spans are read
/// from the cut in `group`, as its completion check reads them (decision
/// 0685). The other modes are described as [`describe`] does.
pub fn describe_path(
    setup: &FacingSetup<'_>,
    parameters: &Parameters,
    group: &openchuck_types::ir::ToolpathGroup,
    context: &openchuck_types::job::JobContext<'_>,
) -> Result<FacingDescription> {
    super::validation::describe_path(setup, parameters, group, context)
}

/// Describe the stored settings using whole placed geometry. This neither
/// changes targets nor grants permission to cut tabs in Part plus tabs.
pub fn describe(setup: &FacingSetup<'_>, parameters: &Parameters) -> Result<FacingDescription> {
    setup.part.validate()?;
    setup.stock.validate()?;
    setup.machine.validate()?;
    if setup
        .projection_error
        .is_some_and(|e| !e.is_finite() || e < 0.)
    {
        return Err(PathError::parameter(
            "projection error",
            "must be finite and nonnegative, or explicitly unknown",
        ));
    }
    let extent = FacingExtent::from_name(parameters.text(parameter::EXTENT)?)?;
    let margin = parameters.number(parameter::MARGIN)?;
    let rotary = RotaryMapping::of_profile(setup.machine);
    let coverage = |plane| extent.planar(plane, setup.stock, setup.part, setup.tabs, margin);
    // How far past the tool's centre each mode's completion check counts the
    // face finished at the end of its cut along X (decision 0685).
    let radius = 0.5 * setup.tool.diameter.0;
    let counted = match parameters.text(parameter::SHAPE)? {
        parameter::BOX => radius,
        parameter::ROUND => radius - super::validation::ROUND_RESERVE,
        _ => 0.,
    };
    let face = |target: ResolvedSide| -> Result<FaceDescription> {
        let coverage = coverage(target.plane)?;
        let unfaced = held::crop(setup, (coverage.min()[0], coverage.max()[0]), counted)?.unfaced;
        Ok(FaceDescription {
            coverage,
            target,
            unfaced,
        })
    };
    let geometry = match parameters.text(parameter::SHAPE)? {
        parameter::ROUND => {
            let x_extent = extent.axial(setup.stock, setup.part, setup.tabs, margin)?;
            let diameter = parameters.number(parameter::SIZE)?;
            let unfaced = held::crop(setup, x_extent, counted)?.unfaced;
            let above = part_above(
                setup.part,
                0.5 * diameter,
                parameters.number(names::STOCK_TO_LEAVE)?,
                setup.projection_error.unwrap_or(0.0),
                faced_span(x_extent, &unfaced),
            );
            FacingGeometry::Round {
                diameter,
                x_extent,
                unfaced,
                above,
            }
        }
        parameter::END => {
            let end = FacingEnd::opposite_held(setup.held[0].is_some(), setup.held[1].is_some())?;
            let part_x = FacingExtent::Part.axial(setup.stock, setup.part, &[], 0.)?;
            let target = end.target(part_x, parameters.number(names::STOCK_TO_LEAVE)?)?;
            FacingGeometry::End {
                end,
                target,
                coverage: coverage(FacingPlane::end(end))?,
            }
        }
        parameter::FLAT => {
            let offset = parameters.number(parameter::SIZE)?;
            let faces = parameters
                .angles(parameter::ANGLES)?
                .into_iter()
                .map(|angle| {
                    let angle = Degrees(angle);
                    face(ResolvedSide {
                        angle,
                        offset,
                        plane: FacingPlane::side(rotary, angle)?,
                    })
                })
                .collect::<Result<Vec<_>>>()?;
            FacingGeometry::Flat { faces }
        }
        parameter::BOX => {
            let selection = SideSelection::read(parameters)?;
            let vertices = setup
                .part
                .triangles
                .iter()
                .flatten()
                .filter_map(|i| {
                    usize::try_from(*i)
                        .ok()
                        .and_then(|i| setup.part.vertices.get(i))
                        .copied()
                })
                .collect::<Vec<_>>();
            let faces = selection
                .resolve(rotary, &vertices, parameters.number(names::STOCK_TO_LEAVE)?)?
                .into_iter()
                .map(face)
                .collect::<Result<Vec<_>>>()?;
            FacingGeometry::Box { faces }
        }
        _ => {
            return Err(PathError::parameter(
                parameter::SHAPE,
                "unknown facing mode",
            ));
        }
    };
    Ok(FacingDescription {
        geometry,
        extent,
        margin,
        source_projection_error: setup.projection_error,
    })
}
