// SPDX-License-Identifier: AGPL-3.0-or-later
//! What the main passes left on the surfaces hidden from the drive (OP-20,
//! OP-14; issue #1167; decision record 0771).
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
//! is the strip the pass is there to finish. A sample is finished when the
//! tool at some pose of the main passes came within the stock to leave, the
//! ridge and the tolerance of it. What cannot be measured counts as left.
//!
//! **What is kept.** Every sample left, a tool radius either way along the
//! pass, out to the pass's own points, so every move kept is one the pass
//! had. A finished stretch shorter than a link that may stay down is cut
//! through: stepping over it would save nothing.

use openchuck_types::geometry::Point3;
use openchuck_types::tool::RevolvedProfile;

use super::hidden::{Chain, Slicer};
use crate::adaptive::{Pose, machine_poses, pose_step};
use crate::cutter;
use crate::rotary::RotaryMapping;
use crate::strategy::Pass;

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

/// The surface as the main passes left it.
pub(super) struct LeftOver<'a> {
    rotary: RotaryMapping,
    tool: &'a RevolvedProfile,
    radius: f64,
    stepover: f64,
    leave: f64,
    /// The most a finished point stands over the stock to leave.
    pub(super) ridge: f64,
    slicer: Slicer<'a>,
    /// Every pose of the main passes, by X.
    poses: Vec<Pose>,
}

impl<'a> LeftOver<'a> {
    /// What `passes` leave on the surface `slicer` cuts across.
    pub(super) fn new<'p>(
        rotary: RotaryMapping,
        tool: &'a RevolvedProfile,
        passes: impl Iterator<Item = &'p Pass>,
        slicer: Slicer<'a>,
        (stepover, leave, tolerance): (f64, f64, f64),
    ) -> Self {
        let radius = tool.cutting_radius();
        let ridge = tolerance + stepover * stepover / (8.0 * radius);
        let step = pose_step(radius, ridge);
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
            ridge,
            slicer,
            poses,
        }
    }

    /// Whether the main passes finished the surface at `p`.
    fn finished(&self, p: Point3) -> bool {
        let within = self.leave + self.ridge;
        let reach = self.radius + within.max(0.0);
        let from = self.poses.partition_point(|q| q.s < p.x - reach);
        let to = self.poses.partition_point(|q| q.s <= p.x + reach);
        self.poses.get(from..to).unwrap_or(&[]).iter().any(|q| {
            cutter::bound_at(self.radius, q.tip, q.axis, p) <= within
                && cutter::clearance_at(self.tool, q.tip, q.axis, p) <= within
        })
    }

    /// Whether the strip across the pass at `p` is finished on every section.
    /// A section with nothing within [`STEEP`] stepovers of `p` has no part
    /// of the strip: the surface ends there, or stands across the axis, and
    /// a pass at one X does not finish such a face.
    fn strip_finished(&self, sections: &[Vec<Chain>], p: Point3) -> bool {
        let most = STEEP * self.stepover + self.leave.abs();
        sections.iter().enumerate().all(|(k, chains)| {
            chains
                .iter()
                .filter_map(|c| c.nearest(p))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .filter(|(_, d)| *d <= most)
                .map_or(k > 0, |(q, _)| self.finished(q))
        })
    }

    /// The pass of the contour at `x` cut back to what is left to cut, in
    /// its own order: nothing where the main passes finished all of it.
    pub(super) fn cut_back(&self, x: f64, pass: &Pass) -> Vec<Pass> {
        if pass.points.len() < 2 || !(self.radius > 0.0 && self.ridge.is_finite()) {
            return vec![pass.clone()];
        }
        let sections: Vec<Vec<Chain>> = STRIP
            .iter()
            .map(|f| self.slicer.chains(x + f * self.stepover))
            .collect();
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
            let n = ((length / (SAMPLE * self.radius)).ceil().max(1.0) as usize).min(MOST_SAMPLES);
            for k in 0..=n {
                let t = k as f64 / n as f64;
                let c = crate::load_relief::blend(&self.rotary, p, q, t).contact;
                if !self.strip_finished(&sections, c) {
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
        let (mesh, tool) = (block(), ball());
        LeftOver::new(
            rotary(),
            &tool,
            passes.iter(),
            Slicer::new(&mesh),
            (STEPOVER, LEAVE, TOLERANCE),
        )
        .cut_back(0.0, &own())
    }

    fn across(p: &CutPoint) -> f64 {
        rotary().to_axis(p.tip, p.a).across
    }

    #[test]
    fn req_op_20_req_op_14_a_pass_over_what_the_main_passes_finished_is_not_cut() {
        assert_eq!(cut_back(&main_passes(-20.0, 20.0, LEAVE)), Vec::new());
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
        let (mesh, tool) = (block(), ball());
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
            Slicer::new(&mesh),
            (STEPOVER, LEAVE, TOLERANCE),
        );
        assert_eq!(left.cut_back(0.0, &pass), vec![pass.clone()]);
    }

    #[test]
    fn req_nfr_07_a_long_move_is_measured_between_its_points() {
        // The pass is one move, finished at both ends and not in its middle.
        let (mesh, tool) = (block(), ball());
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
            Slicer::new(&mesh),
            (STEPOVER, LEAVE, TOLERANCE),
        );
        assert_eq!(left.cut_back(0.0, &pass), vec![pass.clone()]);
    }
}
