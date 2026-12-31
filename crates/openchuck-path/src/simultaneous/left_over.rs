// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the main passes left on the surfaces hidden from the drive (OP-20,
//! OP-14; issue #1167; decision record 0773).
//!
//! A surface is taken as hidden by how the drive's rays meet it, not by what
//! the tool cut: beside a thin bough, the round of the tool on a main pass
//! finishes much of what no ray meets. A pass of its own there goes over
//! finished surface again, with a lift and an entry for each. So each such
//! pass is cut back to the stretches where the main passes left more than
//! the ridge the operation's own stepover leaves between two passes.
//!
//! **The measure.** The surface is sampled along the pass, on the sections
//! at its X and at a quarter and a half of the stepover either side, which
//! is the strip the pass is there to finish. A sample is finished when what
//! stands on it, measured out along its normal, is no more than the stock to
//! leave, the ridge and the tolerance: the point that far out lies in the
//! cutting part of the tool at some pose of the main passes, with none of
//! the part between. So a tool on the other side of a thin wall, or a shank
//! above the flutes, finishes nothing. What cannot be measured counts as
//! left.
//!
//! **What is kept.** Every sample left, a tool radius either way along the
//! pass, out to the pass's own points, so every move kept is one the pass
//! had. A finished stretch shorter than a link that may stay down is cut
//! through: stepping over it would save nothing.

use openchuck_types::geometry::{Point3, UnitVec3};
use openchuck_types::tool::RevolvedProfile;

use super::hidden::{Chain, Slicer};
use crate::adaptive::{Pose, machine_poses, pose_step};
use crate::cutter;
use crate::rotary::RotaryMapping;
use crate::strategy::Pass;
use crate::surface::SurfaceSource;

/// The strip a contour finishes, as shares of the stepover either side of
/// its X; its own section is first.
const STRIP: [f64; 5] = [0.0, -0.5, -0.25, 0.25, 0.5];

/// How far from the pass, in stepovers, its strip is looked for on the
/// sections beside it: half a stepover along X on a surface that slopes up
/// to 75 degrees.
const STEEP: f64 = 2.0;

/// The samples along a contour are no farther apart than this share of the
/// tool's cutting radius.
const SAMPLE: f64 = 0.25;

/// The most samples along one move.
const MOST_SAMPLES: usize = 10_000;

/// A finished stretch shorter than this many tool radii is cut through: the
/// reach of a link that stays down ([`crate::assemble::STAY_DOWN_REACH`]).
const CUT_THROUGH: f64 = crate::assemble::STAY_DOWN_REACH;

/// The cosine of the largest angle between a facet and the exact face it was
/// made from.
const SAME_FACE: f64 = 0.7;

/// The surface as the main passes left it.
pub(super) struct LeftOver<'a> {
    rotary: RotaryMapping,
    tool: &'a RevolvedProfile,
    radius: f64,
    stepover: f64,
    leave: f64,
    /// How far a point of the triangles may lie from the part's own face, or
    /// the tolerance where that is more: nothing nearer is another wall.
    slack: f64,
    /// The most a finished point stands over the stock to leave.
    pub(super) ridge: f64,
    surface: &'a dyn SurfaceSource,
    slicer: Slicer<'a>,
    /// Every pose of the main passes, by X.
    poses: Vec<Pose>,
}

impl<'a> LeftOver<'a> {
    /// What `passes` leave on `surface`.
    pub(super) fn new<'p>(
        rotary: RotaryMapping,
        tool: &'a RevolvedProfile,
        passes: impl Iterator<Item = &'p Pass>,
        surface: &'a dyn SurfaceSource,
        (stepover, leave, tolerance): (f64, f64, f64),
    ) -> Self {
        let radius = tool.cutting_radius();
        let ridge = tolerance + cusp(radius, stepover);
        // Between two poses the tool leaves less than the tolerance.
        let step = pose_step(radius, ridge.min(5.0 * tolerance));
        let mut poses: Vec<Pose> = passes
            .flat_map(|p| machine_poses(&rotary, p, step, |tip, _| tip.x))
            .collect();
        poses.sort_by(|a, b| a.s.total_cmp(&b.s));
        Self {
            rotary,
            tool,
            radius,
            stepover,
            leave,
            slack: surface.tool_gap_accuracy().max(tolerance),
            ridge,
            surface,
            slicer: Slicer::new(surface.tessellation()),
            poses,
        }
    }

    /// Whether the main passes finished the surface at `p`, whose normal out
    /// of the material is `out`.
    fn finished(&self, p: Point3, out: UnitVec3) -> bool {
        let within = self.leave + self.ridge;
        let top = p + out.get() * within;
        let from = self.poses.partition_point(|q| q.s < top.x - self.radius);
        let to = self.poses.partition_point(|q| q.s <= top.x + self.radius);
        self.poses.get(from..to).unwrap_or(&[]).iter().any(|q| {
            // The profile goes on up as the shank does; only the flutes cut.
            (top - q.tip).dot(q.axis.get()) <= self.tool.top()
                && cutter::bound_at(self.radius, q.tip, q.axis, top) <= 0.0
                && cutter::clearance_at(self.tool, q.tip, q.axis, top) <= 0.0
        }) && self.open(p, out, within)
    }

    /// The point `q` of a facet with this normal on the part's own face, and
    /// the normal out of the material there: along the facet's by `outward`,
    /// since triangles made from exact faces may be wound the other way.
    /// Where the nearest face is another one, at an edge or on the other
    /// side of a very thin wall, it is the facet's own point and normal.
    fn out_of(&self, q: Point3, normal: UnitVec3, outward: f64) -> Option<(Point3, UnitVec3)> {
        let out = UnitVec3::new(normal.get() * outward).ok()?;
        Some(
            self.surface
                .project(q)
                .filter(|s| s.position.is_some() && s.normal.get().dot(out.get()) > SAME_FACE)
                .map_or((q, out), |s| (s.point, s.normal)),
        )
    }

    /// Whether no wall stands within `depth` of `p` along `out`.
    fn open(&self, p: Point3, out: UnitVec3, depth: f64) -> bool {
        // From past where the ray may still meet the surface it starts on.
        let mut from = self.slack;
        for _ in 0..4 {
            if from >= depth {
                return true;
            }
            let Some(hit) = self
                .surface
                .cast_ray(p + out.get() * from, out, depth - from)
            else {
                return true;
            };
            if hit.normal.get().dot(out.get()) < 0.0 {
                return false;
            }
            from += hit.distance + 1e-6;
        }
        false
    }

    fn sections(&self, x: f64) -> Vec<Vec<Chain>> {
        STRIP
            .iter()
            .map(|f| self.slicer.chains(x + f * self.stepover))
            .collect()
    }

    /// Whether the main passes finished the surface at each of `points` on
    /// the contour `on` (its X, and the way out of the material along its
    /// facets' normals), over the strip across it that a pass there would
    /// finish.
    pub(super) fn finished_at(&self, on: (f64, f64), points: &[Point3]) -> Vec<bool> {
        let sections = self.sections(on.0);
        points
            .iter()
            .map(|p| self.strip_finished(&sections, on.1, *p))
            .collect()
    }

    /// Whether the main passes finished the surface all along the move from
    /// `p` to `q` on the contour `on`.
    pub(super) fn finished_along(&self, on: (f64, f64), p: Point3, q: Point3) -> bool {
        let n = self.parts(p.distance(q));
        let points: Vec<Point3> = (0..=n)
            .map(|k| p + (q - p) * (k as f64 / n as f64))
            .collect();
        self.finished_at(on, &points).into_iter().all(|f| f)
    }

    /// The parts a stretch `length` long is sampled in.
    fn parts(&self, length: f64) -> usize {
        ((length / (SAMPLE * self.radius)).ceil().max(1.0) as usize).min(MOST_SAMPLES)
    }

    /// Whether the strip across the pass at `p` is finished on every section.
    /// A section with nothing that faces as `p` does within [`STEEP`]
    /// stepovers of it has no part of the strip: the surface ends there, or
    /// stands across the axis, and a pass at one X does not finish such a
    /// face.
    fn strip_finished(&self, sections: &[Vec<Chain>], outward: f64, p: Point3) -> bool {
        let most = STEEP * self.stepover + self.leave.abs();
        let nearest = |chains: &[Chain], facing: Option<UnitVec3>| {
            chains
                .iter()
                .filter_map(|c| c.nearest_facing(p, facing))
                .min_by(|a, b| a.2.total_cmp(&b.2))
                .filter(|(_, _, d)| *d <= most)
        };
        let finished = |(q, normal, _): (Point3, UnitVec3, f64)| {
            self.out_of(q, normal, outward)
                .is_some_and(|(q, out)| self.finished(q, out))
        };
        let mut sections = sections.iter();
        let Some(own) = sections.next().and_then(|chains| nearest(chains, None)) else {
            return false;
        };
        // The face opposite, on a thin wall, may be the nearer one beside
        // the pass's own section: only the face the pass is on is its strip.
        finished(own) && sections.all(|chains| nearest(chains, Some(own.1)).is_none_or(finished))
    }

    /// The pass of the contour `on` (as [`finished_at`](Self::finished_at))
    /// cut back to what is left to cut, in its own order: nothing where the
    /// main passes finished all of it.
    pub(super) fn cut_back(&self, on: (f64, f64), pass: &Pass) -> Vec<Pass> {
        if pass.points.len() < 2 || !(self.radius > 0.0 && self.ridge.is_finite()) {
            return vec![pass.clone()];
        }
        let sections = self.sections(on.0);
        // Where the pass's points lie along it, and the stretches to cut.
        let mut at = vec![0.0];
        let mut left: Vec<(f64, f64)> = Vec::new();
        let mut keep = |s: f64| {
            let (lo, hi) = (s - self.radius, s + self.radius);
            match left.last_mut() {
                Some(last) if lo - last.1 <= CUT_THROUGH * self.radius => last.1 = hi,
                _ => left.push((lo, hi)),
            }
        };
        let mut s = 0.0;
        for w in pass.points.windows(2) {
            let [p, q] = w else { continue };
            let length = p.contact.distance(q.contact);
            let n = self.parts(length);
            for k in 0..=n {
                let t = k as f64 / n as f64;
                let c = crate::load_relief::blend(&self.rotary, p, q, t).contact;
                if !self.strip_finished(&sections, on.1, c) {
                    keep(s + t * length);
                }
            }
            s += length;
            at.push(s);
        }
        let mut out: Vec<Pass> = Vec::new();
        let mut done = 0;
        for (lo, hi) in left {
            // Out to the pass's own points either side.
            let from = at.partition_point(|v| *v <= lo).saturating_sub(1).max(done);
            let to = at.partition_point(|v| *v < hi).min(at.len() - 1);
            let Some(points) = pass.points.get(from..=to) else {
                continue;
            };
            if points.len() < 2 {
                continue;
            }
            // Two stretches that end on one move are one.
            match out.last_mut() {
                Some(last) if from == done && done > 0 => {
                    last.points
                        .extend_from_slice(points.get(1..).unwrap_or(&[]));
                }
                _ => out.push(Pass {
                    points: points.to_vec(),
                    ..pass.clone()
                }),
            }
            done = to;
        }
        out
    }
}

/// The stretches of `passes` that Limit tip depth leaves where they are
/// (OP-30, decision record 0772): it lifts every tip below `limit` after the
/// strategy has made its passes, so what the tool would have finished there,
/// or on the way there, is no evidence that it is finished. A lift within the
/// tolerance is none. A point the limit slides along the tool's flank counts
/// as lifted too: whether it slides is known only later, and the cost is a
/// surface cut twice.
pub(super) fn not_lifted<'p>(
    rotary: &RotaryMapping,
    passes: impl Iterator<Item = &'p Pass>,
    (limit, tolerance): (f64, f64),
) -> Vec<Pass> {
    passes
        .flat_map(|pass| {
            pass.points
                .split(|p| rotary.to_axis(p.tip, p.a).height < limit - tolerance)
                .filter(|points| !points.is_empty())
                .map(|points| Pass {
                    points: points.to_vec(),
                    ..Pass::default()
                })
        })
        .collect()
}

/// The height two passes of a ball of `radius` a `stepover` apart leave
/// between them on a flat, mm; the whole radius where they do not overlap.
fn cusp(radius: f64, stepover: f64) -> f64 {
    let half = 0.5 * stepover;
    radius - (radius * radius - half * half).max(0.0).sqrt()
}

/// The length of a pass along the tool's tip, mm.
pub(super) fn length(pass: &Pass) -> f64 {
    pass.points
        .windows(2)
        .map(|w| match w {
            [a, b] => a.tip.distance(b.tip),
            _ => 0.0,
        })
        .sum()
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use openchuck_types::machine::MachineProfile;
    use openchuck_types::mesh::TriangleMesh;
    use openchuck_types::tool::{Tool, ToolShape};
    use openchuck_types::units::{Degrees, Millimetres};

    use super::*;
    use crate::MeshSurface;
    use crate::rotary::AxisPosition;
    use crate::strategy::CutPoint;

    const LEAVE: f64 = 0.2;
    const STEPOVER: f64 = 0.8;
    const TOLERANCE: f64 = 0.01;

    fn rotary() -> RotaryMapping {
        RotaryMapping::of_profile(&MachineProfile::example_x_rotary())
    }

    /// The issue's tool: a 3.175 mm ball.
    fn ball() -> RevolvedProfile {
        Tool {
            shape: ToolShape::BallEnd,
            diameter: Millimetres(3.175),
            flute_length: Millimetres(12.0),
            overall_length: Millimetres(38.0),
            shank_diameter: Millimetres(3.175),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap()
    }

    /// The point of the tool resting `over` mm over a flat 10 mm up at A 0.
    fn at(x: f64, across: f64, over: f64) -> CutPoint {
        let place = |height: f64| {
            rotary().to_model(
                AxisPosition {
                    along: x,
                    across,
                    height,
                },
                Degrees(0.0),
            )
        };
        CutPoint {
            tip: place(10.0 + over),
            a: Degrees(0.0),
            contact: place(10.0),
        }
    }

    /// A 40 mm wide block whose top is 10 mm up at A 0.
    fn block() -> TriangleMesh {
        let ring = [(-20.0, 5.0), (20.0, 5.0), (20.0, 10.0), (-20.0, 10.0)].map(|(a, h)| {
            let p = rotary().to_model(
                AxisPosition {
                    along: 0.0,
                    across: a,
                    height: h,
                },
                Degrees(0.0),
            );
            (p.y, p.z)
        });
        openchuck_testkit::parts::prism(&ring, -10.0, 10.0, 2)
    }

    /// Main passes along X a stepover apart, `over` mm off the flat, across
    /// it from `from` to `to`.
    fn main_passes(from: f64, to: f64, over: f64) -> Vec<Pass> {
        let n = ((to - from) / STEPOVER).round() as usize;
        (0..=n)
            .map(|k| {
                let across = from + STEPOVER * k as f64;
                Pass {
                    points: vec![at(-5.0, across, over), at(5.0, across, over)],
                    ..Pass::default()
                }
            })
            .collect()
    }

    /// A pass of its own across the flat at X 0, a point each 2 mm.
    fn own() -> Pass {
        Pass {
            points: (-8..=8)
                .map(|k| at(0.0, 2.0 * f64::from(k), LEAVE))
                .collect(),
            proven: true,
            ..Pass::default()
        }
    }

    fn cut_back(passes: &[Pass]) -> Vec<Pass> {
        let (surface, tool) = (MeshSurface::new(&block()).unwrap(), ball());
        LeftOver::new(
            rotary(),
            &tool,
            passes.iter(),
            &surface,
            (STEPOVER, LEAVE, TOLERANCE),
        )
        .cut_back((0.0, 1.0), &own())
    }

    fn across(p: &CutPoint) -> f64 {
        rotary().to_axis(p.tip, p.a).across
    }

    #[test]
    fn req_op_20_req_op_14_a_pass_over_what_the_main_passes_finished_is_not_cut() {
        assert_eq!(cut_back(&main_passes(-20.0, 20.0, LEAVE)), Vec::new());
    }

    #[test]
    fn req_op_20_req_op_30_a_main_pass_the_tip_limit_lifts_finishes_nothing() {
        // One pass down into a valley and out again; the limit lifts its
        // third point, so neither the move to it nor the one from it runs
        // where it was made.
        let heights = [3.0, 1.0, -2.0, 1.0, 3.0, -0.005];
        let points: Vec<CutPoint> = (0i32..)
            .zip(heights)
            .map(|(k, h)| at(f64::from(k), 0.0, h - 10.0))
            .collect();
        let pass = Pass {
            points: points.clone(),
            ..Pass::default()
        };
        let kept = |limit: f64| -> Vec<Vec<CutPoint>> {
            not_lifted(&rotary(), [&pass].into_iter(), (limit, TOLERANCE))
                .into_iter()
                .map(|p| p.points)
                .collect()
        };
        // The last point is under the limit by less than the tolerance.
        assert_eq!(kept(0.0), vec![points[..2].to_vec(), points[3..].to_vec()]);
        assert_eq!(kept(-5.0), vec![points.clone()]);
        assert_eq!(kept(5.0), Vec::<Vec<CutPoint>>::new());
    }

    #[test]
    fn req_op_20_a_pass_over_what_the_main_passes_left_is_cut_whole() {
        // None there at all, or 0.1 mm more left than the stock to leave,
        // over the 0.06 mm ridge of the stepover.
        assert_eq!(cut_back(&[]), vec![own()]);
        assert_eq!(
            cut_back(&main_passes(-20.0, 20.0, LEAVE + 0.1)),
            vec![own()]
        );
    }

    #[test]
    fn req_op_20_only_the_stretch_left_is_cut_and_a_tool_radius_beyond_it() {
        // The main passes finish the flat up to 0 across.
        let own = own();
        let kept = cut_back(&main_passes(-20.0, 0.0, LEAVE));
        assert_eq!(kept.len(), 1);
        let points = &kept[0].points;
        assert_eq!(points.last(), own.points.last());
        let from = across(&points[0]);
        assert!((-4.0..=-1.0).contains(&from), "{from}");
        // Every point is one the pass had, with what the pass says of itself.
        assert!(points.iter().all(|p| own.points.contains(p)));
        assert!(kept[0].proven);
    }

    #[test]
    fn req_op_14_a_short_finished_stretch_is_cut_through_and_a_long_one_is_not() {
        // Left bare: a strip each side of a finished one in the middle.
        let around = |half: f64| cut_back(&main_passes(-half, half, LEAVE));
        assert_eq!(around(2.4), vec![own()]);
        assert_eq!(around(8.0).len(), 2);
    }

    #[test]
    fn req_op_14_two_stretches_left_that_meet_at_a_point_stay_one_pass() {
        // Finished 8 mm either side of the middle, where the pass has its
        // only point between the ends: each stretch left is cut out to that
        // point, so parting them there would only add a lift and an entry.
        let (surface, tool) = (MeshSurface::new(&block()).unwrap(), ball());
        let main = main_passes(-8.0, 8.0, LEAVE);
        let pass = Pass {
            points: vec![
                at(0.0, -16.0, LEAVE),
                at(0.0, 0.0, LEAVE),
                at(0.0, 16.0, LEAVE),
            ],
            ..Pass::default()
        };
        let left = LeftOver::new(
            rotary(),
            &tool,
            main.iter(),
            &surface,
            (STEPOVER, LEAVE, TOLERANCE),
        );
        assert_eq!(left.cut_back((0.0, 1.0), &pass), vec![pass.clone()]);
    }

    #[test]
    fn req_nfr_07_a_long_move_is_measured_between_its_points() {
        // The pass is one move, finished at both ends and not in its middle.
        let (surface, tool) = (MeshSurface::new(&block()).unwrap(), ball());
        let mut main = main_passes(-20.0, -6.4, LEAVE);
        main.extend(main_passes(6.4, 20.0, LEAVE));
        let pass = Pass {
            points: vec![at(0.0, -16.0, LEAVE), at(0.0, 16.0, LEAVE)],
            ..Pass::default()
        };
        let left = LeftOver::new(
            rotary(),
            &tool,
            main.iter(),
            &surface,
            (STEPOVER, LEAVE, TOLERANCE),
        );
        assert_eq!(left.cut_back((0.0, 1.0), &pass), vec![pass.clone()]);
    }

    /// A prism along X from X -10 to 10 with this section, (across, height)
    /// at A 0, counter-clockwise.
    fn part(section: &[(f64, f64)]) -> MeshSurface {
        let mut ring: Vec<(f64, f64)> = section
            .iter()
            .map(|&(a, h)| {
                let p = spot(0.0, a, h);
                (p.y, p.z)
            })
            .collect();
        let area: f64 = (0..ring.len())
            .map(|i| {
                let (p, q) = (ring[i], ring[(i + 1) % ring.len()]);
                p.0 * q.1 - q.0 * p.1
            })
            .sum();
        if area < 0.0 {
            ring.reverse();
        }
        MeshSurface::new(&openchuck_testkit::parts::prism(&ring, -10.0, 10.0, 2)).unwrap()
    }

    fn spot(x: f64, across: f64, height: f64) -> Point3 {
        rotary().to_model(
            AxisPosition {
                along: x,
                across,
                height,
            },
            Degrees(0.0),
        )
    }

    /// A pass through these contacts, for what of it is kept.
    fn through(contacts: impl Iterator<Item = Point3>) -> Pass {
        Pass {
            points: contacts
                .map(|contact| CutPoint {
                    tip: contact,
                    a: Degrees(0.0),
                    contact,
                })
                .collect(),
            ..Pass::default()
        }
    }

    /// The main passes finish the top of a plate 0.1 mm thick, thinner than
    /// the ridge their stepover may leave: the face under it is as near the
    /// tool as a finished surface is, and no tool was ever on its side.
    #[test]
    fn req_op_20_req_op_14_the_far_face_of_a_thin_wall_is_not_finished_from_this_side() {
        let plate = part(&[(-20.0, 9.9), (20.0, 9.9), (20.0, 10.0), (-20.0, 10.0)]);
        let tool = ball();
        let main = main_passes(-20.0, 20.0, 0.0);
        let left = LeftOver::new(rotary(), &tool, main.iter(), &plate, (1.6, 0.0, TOLERANCE));
        assert!(left.ridge > 0.2, "{}", left.ridge);
        let face = |height: f64| through((-8..=8).map(|k| spot(0.0, 2.0 * f64::from(k), height)));
        assert_eq!(left.cut_back((0.0, 1.0), &face(9.9)), vec![face(9.9)]);
        assert_eq!(left.cut_back((0.0, 1.0), &face(10.0)), Vec::new());
    }

    /// A tool behind the next wall finishes nothing through it: the point
    /// the ridge away from the surface is in the tool, with the wall between.
    #[test]
    fn req_op_20_req_op_14_a_tool_beyond_another_wall_finishes_nothing() {
        // A floor 9 mm up under a plate 0.3 mm thick, 0.3 mm above it, open
        // at the sides; the stepover leaves a ridge of over 0.6 mm.
        let slotted = part(&[
            (-20.0, 5.0),
            (20.0, 5.0),
            (20.0, 9.4),
            (-19.0, 9.4),
            (-19.0, 9.7),
            (20.0, 9.7),
            (20.0, 10.0),
            (-20.0, 10.0),
        ]);
        let tool = ball();
        let main = main_passes(-20.0, 20.0, 0.0);
        let left = LeftOver::new(
            rotary(),
            &tool,
            main.iter(),
            &slotted,
            (2.7, 0.0, TOLERANCE),
        );
        assert!(left.ridge > 0.6, "{}", left.ridge);
        let at = |height: f64| left.finished_at((0.0, 1.0), &[spot(0.0, 0.0, height)]);
        assert_eq!(at(9.4), vec![false], "the floor of the slot");
        assert_eq!(at(10.0), vec![true], "the top");
    }

    /// A wall 16 mm deep beside a tool with 12 mm of flute: what stands
    /// beside the shank was not cut, so the pass up the wall is kept there.
    #[test]
    fn req_op_20_req_op_14_a_wall_beside_the_shank_is_not_finished() {
        let wall = part(&[(0.0, -6.0), (20.0, -6.0), (20.0, 10.0), (0.0, 10.0)]);
        let tool = ball();
        // The side of the tool on the wall, its tip 6 mm under the axis.
        let end = |x: f64| CutPoint {
            tip: spot(x, -tool.cutting_radius(), -6.0),
            a: Degrees(0.0),
            contact: spot(x, 0.0, 0.0),
        };
        let main = Pass {
            points: vec![end(-5.0), end(5.0)],
            ..Pass::default()
        };
        let left = LeftOver::new(
            rotary(),
            &tool,
            std::iter::once(&main),
            &wall,
            (STEPOVER, 0.0, TOLERANCE),
        );
        let up = through((-4..=10).map(|h| spot(0.0, 0.0, f64::from(h))));
        let kept = left.cut_back((0.0, 1.0), &up);
        assert_eq!(kept.len(), 1, "{kept:?}");
        let height = |p: &CutPoint| rotary().to_axis(p.contact, Degrees(0.0)).height;
        let points = &kept[0].points;
        // The flutes reach 6 mm up, and a tool radius is kept beyond that.
        let from = height(&points[0]);
        assert!((3.0..=5.0).contains(&from), "{from}");
        assert_eq!(points.last(), up.points.last());
    }

    /// What a hidden contour found at a place the main passes finished is
    /// not said, whether its passes are all left out or only some: nothing
    /// is left uncut there. What it found where stock is left still is.
    #[test]
    fn req_op_20_req_op_12_a_place_the_main_passes_finished_is_not_reported_uncut() {
        use crate::simultaneous::{Clash, Findings, Gouge};
        let gouge = |from: f64, to: f64| Gouge {
            points: [
                spot(0.0, from, 10.0),
                spot(0.0, to, 10.0),
                spot(0.0, 30.0, 3.0),
            ],
            a: (0.0, 0.0),
            depth: 0.05,
            width: 3.175,
            thin: None,
            found: true,
            hull: false,
        };
        let clash = |across: f64| Clash {
            at: crate::assemble::ShankBreak { x: 0.0, a: across },
            point: spot(0.0, across, 10.0),
        };
        let found = Findings {
            lean: 20.0,
            lean_at: Some((0.0, 0.0)),
            under: 0.02,
            // Finished, across the edge of what is, and left.
            gouges: vec![gouge(-12.0, -10.0), gouge(-2.0, 2.0), gouge(8.0, 10.0)],
            shank_breaks: vec![clash(-10.0), clash(10.0)],
            ..Findings::default()
        };
        let (surface, tool) = (MeshSurface::new(&block()).unwrap(), ball());
        let told = |to: f64| {
            let main = main_passes(-20.0, to, LEAVE);
            let left = LeftOver::new(
                rotary(),
                &tool,
                main.iter(),
                &surface,
                (STEPOVER, LEAVE, TOLERANCE),
            );
            let on = (0.0, 1.0);
            let none_kept = left.cut_back(on, &own()).is_empty();
            found.where_left(none_kept, |p, q| left.finished_along(on, p, q))
        };
        // The main passes finish the flat up to 0 across, then all of it.
        let half = told(0.0);
        assert_eq!(half.gouges, found.gouges[1..]);
        assert_eq!(half.shank_breaks, found.shank_breaks[1..]);
        assert_eq!((half.lean, half.under), (20.0, 0.02));
        let whole = told(20.0);
        assert_eq!((whole.gouges, whole.shank_breaks), (Vec::new(), Vec::new()));
        assert_eq!((whole.lean_at, whole.under), (None, 0.0));
    }

    /// A part with exact faces: `faces` stands for them, and its triangles
    /// lie 0.02 mm under them, wound the other way.
    #[derive(Debug)]
    struct Exact {
        faces: MeshSurface,
        triangles: TriangleMesh,
    }

    impl SurfaceSource for Exact {
        fn bounds(&self) -> openchuck_types::geometry::Aabb {
            self.faces.bounds()
        }

        fn project(&self, point: Point3) -> Option<crate::surface::SurfacePoint> {
            self.faces
                .project(point)
                .map(|s| crate::surface::SurfacePoint {
                    position: Some(crate::surface::FacePosition {
                        face: 0,
                        uv: crate::Uv { u: 0.0, v: 0.0 },
                    }),
                    ..s
                })
        }

        fn cast_ray(
            &self,
            origin: Point3,
            direction: UnitVec3,
            max_distance: f64,
        ) -> Option<crate::surface::RayHit> {
            self.faces.cast_ray(origin, direction, max_distance)
        }

        fn tessellation(&self) -> &TriangleMesh {
            &self.triangles
        }

        fn drop_tool(
            &self,
            profile: &RevolvedProfile,
            line: &crate::cutter::ToolLine,
        ) -> Option<crate::cutter::Contact> {
            self.faces.drop_tool(profile, line)
        }

        fn tool_gap_accuracy(&self) -> f64 {
            0.02
        }
    }

    /// Triangles 0.02 mm off a plate 0.03 mm thick lie nearer its other face
    /// than their own: the face under the plate is still not the one on top,
    /// which the main passes finished.
    #[test]
    fn req_op_20_req_op_14_the_opposite_face_does_not_say_which_way_is_out() {
        let plate = |lo: f64, hi: f64| part(&[(-20.0, lo), (20.0, lo), (20.0, hi), (-20.0, hi)]);
        let exact = Exact {
            faces: plate(9.97, 10.0),
            triangles: plate(9.99, 10.02).tessellation().clone(),
        };
        let tool = ball();
        let main = main_passes(-20.0, 20.0, 0.0);
        let left = LeftOver::new(rotary(), &tool, main.iter(), &exact, (1.6, 0.0, TOLERANCE));
        let at = |height: f64| left.finished_at((0.0, 1.0), &[spot(0.0, 0.0, height)]);
        assert_eq!(at(9.99), vec![false], "under the plate");
        assert_eq!(at(10.02), vec![true], "the top");
    }

    /// The triangles of exact faces are not the part: where the surface lies
    /// is read from the face, and which way is out does not hang on how they
    /// are wound, so what the main passes finished is seen as finished.
    #[test]
    fn req_op_20_req_op_14_triangles_off_the_face_and_wound_inwards_are_no_hindrance() {
        let mut triangles = part(&[(-20.0, 5.0), (20.0, 5.0), (20.0, 9.98), (-20.0, 9.98)])
            .tessellation()
            .clone();
        for t in &mut triangles.triangles {
            t.swap(1, 2);
        }
        let exact = Exact {
            faces: MeshSurface::new(&block()).unwrap(),
            triangles,
        };
        let tool = ball();
        let kept = |main: &[Pass]| {
            LeftOver::new(
                rotary(),
                &tool,
                main.iter(),
                &exact,
                (STEPOVER, LEAVE, TOLERANCE),
            )
            .cut_back((0.0, -1.0), &own())
        };
        assert_eq!(kept(&main_passes(-20.0, 20.0, LEAVE)), Vec::new());
        assert_eq!(kept(&[]), vec![own()]);
    }

    /// A part whose contours are taken as those of exact faces, and which
    /// names no face for a point (as a solid joined of several does), so the
    /// way out of the material is the facets' own.
    #[derive(Debug)]
    struct Joined {
        part: MeshSurface,
        /// The part's triangles, wound outwards or inwards.
        triangles: TriangleMesh,
        faces: crate::BrepSurface,
    }

    impl Joined {
        fn new(section: &[(f64, f64)], inward: bool) -> Self {
            let part = part(section);
            let mut triangles = part.tessellation().clone();
            if inward {
                for t in &mut triangles.triangles {
                    t.swap(1, 2);
                }
            }
            Self {
                part,
                triangles,
                faces: crate::BrepSurface::new(&openchuck_testkit::brep::shouldered_shaft(4))
                    .unwrap(),
            }
        }
    }

    impl SurfaceSource for Joined {
        fn bounds(&self) -> openchuck_types::geometry::Aabb {
            self.part.bounds()
        }

        fn project(&self, point: Point3) -> Option<crate::surface::SurfacePoint> {
            self.part.project(point)
        }

        fn cast_ray(
            &self,
            origin: Point3,
            direction: UnitVec3,
            max_distance: f64,
        ) -> Option<crate::surface::RayHit> {
            self.part.cast_ray(origin, direction, max_distance)
        }

        fn tessellation(&self) -> &TriangleMesh {
            &self.triangles
        }

        fn drop_tool(
            &self,
            profile: &RevolvedProfile,
            line: &crate::cutter::ToolLine,
        ) -> Option<crate::cutter::Contact> {
            self.part.drop_tool(profile, line)
        }

        fn exact_faces(&self) -> Vec<crate::surface::FaceRef<'_>> {
            self.faces.exact_faces()
        }
    }

    /// For each hidden contour of `surface`, in the order they are cut: which
    /// way along A 0 it runs up (`true`) or down, and whether each of its
    /// points that `which` picks (across, height) is finished by a ball that
    /// went along X with its side at `side` across, at every height from 6
    /// to 10 mm.
    fn finished_on_contours(
        surface: &dyn SurfaceSource,
        side: f64,
        which: fn(f64, f64) -> bool,
    ) -> Vec<(bool, Vec<bool>)> {
        use crate::simultaneous::tests::{Fixture, plan_of};
        let tool = ball();
        let r = tool.cutting_radius();
        let main: Vec<Pass> = (0..=10)
            .map(|k| {
                let end = |x: f64| CutPoint {
                    tip: spot(x, side - r, 6.0 + 0.4 * f64::from(k)),
                    a: Degrees(0.0),
                    contact: spot(x, side, 6.0),
                };
                Pass {
                    points: vec![end(-10.0), end(10.0)],
                    ..Pass::default()
                }
            })
            .collect();
        let left = LeftOver::new(rotary(), &tool, main.iter(), surface, (1.6, 0.0, TOLERANCE));
        let fixture = Fixture::new(12.0, -10.0, 10.0);
        let input = fixture.input(surface, &tool);
        let cancel = openchuck_types::job::CancelToken::new();
        let zones = [crate::simultaneous::section::Zone {
            x0: -10.0,
            x1: 10.0,
            centres: None,
        }];
        let plan = plan_of(&input, &zones, None, &cancel, 30.0);
        let settings = crate::simultaneous::hidden::Settings {
            stepover: 1.6,
            lead: 0.0,
            max_tilt: 0.0,
            max_lean: 90.0,
            x0: -8.0,
            x1: 8.0,
        };
        let axis = |p: Point3| {
            let at = rotary().to_axis(p, Degrees(0.0));
            (at.across, at.height)
        };
        plan.hidden(settings, &|_, points| vec![false; points.len()])
            .contours
            .iter()
            .filter_map(|c| {
                let points: Vec<Point3> = c
                    .samples
                    .iter()
                    .map(|s| s.point)
                    .filter(|p| which(axis(*p).0, axis(*p).1))
                    .collect();
                let up = axis(*points.last()?).1 > axis(*points.first()?).1;
                Some((up, left.finished_at((c.x, c.outward()), &points)))
            })
            .collect()
    }

    /// Neighbouring contours of an area are cut in opposite directions; the
    /// way out of the material does not turn with them, so a wall the main
    /// passes finished, its edge included, is finished on every one.
    #[test]
    fn req_op_20_req_op_14_a_wall_is_finished_whichever_way_its_contour_is_cut() {
        // A step 4 mm high at the axis, whose wall the drive cannot see.
        let step = [
            (-15.0, 0.0),
            (15.0, 0.0),
            (15.0, 10.0),
            (-0.05, 10.0),
            (-0.05, 6.0),
            (-15.0, 6.0),
        ];
        for inward in [false, true] {
            let step = Joined::new(&step, inward);
            let told = finished_on_contours(&step, -0.05, |across, height| {
                (across + 0.05).abs() < 1e-6 && height > 8.0
            });
            assert!(told.iter().any(|(up, _)| *up) && told.iter().any(|(up, _)| !*up));
            for (up, finished) in told {
                assert!(finished.iter().all(|f| *f), "{inward} {up}: {finished:?}");
            }
        }
    }

    /// The far face of a wall thinner than the ridge was never cut, and is
    /// not finished on a contour cut the other way round either.
    #[test]
    fn req_op_20_req_op_14_a_thin_wall_s_far_face_is_left_whichever_way_its_contour_is_cut() {
        let wall = [
            (-15.0, 0.0),
            (15.0, 0.0),
            (15.0, 6.0),
            (0.05, 6.0),
            (0.05, 10.0),
            (-0.05, 10.0),
            (-0.05, 6.0),
            (-15.0, 6.0),
        ];
        for inward in [false, true] {
            let wall = Joined::new(&wall, inward);
            let told = finished_on_contours(&wall, -0.05, |across, height| {
                (across - 0.05).abs() < 1e-6 && height > 7.0 && height < 9.9
            });
            assert!(told.iter().any(|(up, _)| *up) && told.iter().any(|(up, _)| !*up));
            for (up, finished) in told {
                assert!(finished.iter().all(|f| !*f), "{inward} {up}: {finished:?}");
            }
        }
    }
}
