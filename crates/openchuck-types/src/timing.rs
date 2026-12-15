// SPDX-License-Identifier: AGPL-3.0-or-later
//! The machining time of a toolpath group (SIM-08, SET-08, GC-06).
//!
//! The estimate of a group is three parts:
//!
//! - **moves:** the sum of the segments' durations, the IR's own time of each
//!   move at its feed within the machine's feed limits (the programmed time);
//! - **rotary acceleration:** where the machine profile gives the rotary
//!   axis's highest acceleration (SET-08), the time the A axis loses each time
//!   its speed changes. Unset, no limit is assumed and this part is zero;
//! - **tool change:** the profile's tool-change time, once when the group
//!   starts with a tool change. Unset, a tool change takes no time.
//!
//! The rotary part follows a trapezoidal speed profile: the A axis never
//! moves faster than a move's own speed, so where the speed rises it reaches
//! the new speed only after the move starts, and where it falls it has
//! slowed before the move ends. A change from speed `lo` to `hi` (same
//! direction, `hi` the faster) loses `(hi − lo)² / (2 α hi)` seconds; a
//! reversal passes through rest and loses `(|ω₁| + |ω₂|) / (2 α)`. A group
//! starts and ends at rest. Each change is assumed to fit within the moves
//! beside it, so a very short move between two large speed changes may be
//! given more time than the machine takes. Linear accelerations are not in
//! the profile and are not modelled.
//!
//! Every figure is a plain function of the toolpath and the profile, so the
//! same input always gives the same time (GC-07, NFR-06). It is an estimate,
//! not a promise of the machine's real time.

use crate::ir::ToolpathGroup;
use crate::machine::MachineProfile;
use crate::units::{RotaryAcceleration, Seconds};

/// The machine values the estimate uses beyond the moves' own durations.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TimeLimits {
    /// The rotary axis's highest acceleration (SET-08); `None` assumes no limit.
    pub rotary_acceleration: Option<RotaryAcceleration>,
    /// The time of one tool change; `None` counts tool changes as taking no time.
    pub tool_change: Option<Seconds>,
}

impl TimeLimits {
    /// The limits a machine profile gives.
    #[must_use]
    pub fn of(profile: &MachineProfile) -> Self {
        Self {
            rotary_acceleration: profile.max_rotary_acceleration,
            tool_change: profile.tool_change_time,
        }
    }
}

/// The estimated time of a group, in seconds, by part.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct GroupTime {
    /// The moves at their feeds within the machine's feed limits.
    pub moves: f64,
    /// The time the A axis loses accelerating and slowing (SET-08).
    pub rotary_acceleration: f64,
    /// The tool change at the start of the group, if it has one.
    pub tool_change: f64,
}

impl GroupTime {
    /// The three parts together.
    #[must_use]
    pub fn total(&self) -> f64 {
        self.moves + self.rotary_acceleration + self.tool_change
    }
}

impl std::ops::AddAssign for GroupTime {
    fn add_assign(&mut self, rhs: Self) {
        self.moves += rhs.moves;
        self.rotary_acceleration += rhs.rotary_acceleration;
        self.tool_change += rhs.tool_change;
    }
}

/// The estimated time of `group` under `limits`; `changes_tool` when the
/// program changes the tool at its start.
#[must_use]
pub fn group_time(group: &ToolpathGroup, limits: &TimeLimits, changes_tool: bool) -> GroupTime {
    GroupTime {
        moves: group.segments.iter().map(|s| s.duration.0).sum(),
        rotary_acceleration: limits
            .rotary_acceleration
            .map_or(0.0, |a| rotary_acceleration_seconds(group, a)),
        tool_change: if changes_tool {
            limits.tool_change.map_or(0.0, |t| t.0)
        } else {
            0.0
        },
    }
}

/// The time the A axis loses through `group` accelerating at most
/// `acceleration`, from rest at the group's start to rest at its end. Zero
/// for an acceleration that is not finite and positive (no limit).
#[must_use]
pub fn rotary_acceleration_seconds(group: &ToolpathGroup, acceleration: RotaryAcceleration) -> f64 {
    let alpha = acceleration.0;
    if !(alpha.is_finite() && alpha > 0.0) {
        return 0.0;
    }
    let mut lost = 0.0;
    let mut speed = 0.0;
    let mut a = group.start.a.0;
    for segment in &group.segments {
        let turn = segment.end.a.0 - a;
        a = segment.end.a.0;
        let t = segment.duration.0;
        if !(t.is_finite() && t > 0.0) {
            // A move that takes no time sets no speed.
            continue;
        }
        let next = turn / t;
        lost += speed_change_seconds(speed, next, alpha);
        speed = next;
    }
    lost + speed_change_seconds(speed, 0.0, alpha)
}

/// The time lost changing the A speed from `from` to `to` (deg/s) at `alpha`.
fn speed_change_seconds(from: f64, to: f64, alpha: f64) -> f64 {
    if !(from.is_finite() && to.is_finite()) {
        return 0.0;
    }
    if from * to < 0.0 {
        return (from.abs() + to.abs()) / (2.0 * alpha);
    }
    let (lo, hi) = if from.abs() <= to.abs() {
        (from.abs(), to.abs())
    } else {
        (to.abs(), from.abs())
    };
    if hi == 0.0 {
        return 0.0;
    }
    (hi - lo).powi(2) / (2.0 * alpha * hi)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{Point3, UnitVec3};
    use crate::ir::{MoveKind, PathTags, Segment, ToolPose};
    use crate::units::{Degrees, FeedRate, Millimetres};

    fn pose(a: f64) -> ToolPose {
        ToolPose {
            tip: Point3::new(0.0, 0.0, 10.0),
            axis: UnitVec3::Z,
            a: Degrees(a),
        }
    }

    fn turn(to: f64, seconds: f64) -> Segment {
        Segment {
            kind: MoveKind::Cutting,
            end: pose(to),
            contact_feed: Some(FeedRate(100.0)),
            duration: Seconds(seconds),
            contact_length: Millimetres(1.0),
        }
    }

    fn group(start: f64, segments: Vec<Segment>) -> ToolpathGroup {
        ToolpathGroup {
            tags: PathTags {
                operation: "o".into(),
                setup: "s".into(),
                tool: "t".into(),
            },
            start: pose(start),
            segments,
            rotary_reset_after: Vec::new(),
        }
    }

    fn limits(alpha: Option<f64>, change: Option<f64>) -> TimeLimits {
        TimeLimits {
            rotary_acceleration: alpha.map(RotaryAcceleration),
            tool_change: change.map(Seconds),
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    /// SIM-08, SET-08: one move turning A 90 degrees in 3 s (30 deg/s) at
    /// 60 deg/s²: by hand, 0.5 s to reach speed (7.5 degrees), 0.5 s to stop
    /// (7.5 degrees), 75 degrees at 30 deg/s in 2.5 s: 3.5 s, so 0.5 s lost.
    #[test]
    fn req_sim_08_req_set_08_a_single_turn_loses_its_ramps() {
        let g = group(0.0, vec![turn(90.0, 3.0)]);
        let time = group_time(&g, &limits(Some(60.0), None), false);
        assert!(close(time.moves, 3.0));
        assert!(close(time.rotary_acceleration, 0.5));
        assert!(close(time.total(), 3.5));
    }

    /// SET-08: with no acceleration in the profile no limit is assumed, so
    /// the estimate is the moves' own time.
    #[test]
    fn req_set_08_req_sim_08_no_acceleration_means_no_limit() {
        let g = group(0.0, vec![turn(90.0, 3.0), turn(0.0, 1.0)]);
        let time = group_time(&g, &TimeLimits::default(), true);
        assert!(close(time.total(), 4.0));
        assert!(close(time.rotary_acceleration, 0.0));
        assert!(close(time.tool_change, 0.0));
    }

    /// SIM-08: speeding up from 10 to 30 deg/s at 40 deg/s² loses
    /// (30 − 10)² / (2 · 40 · 30) = 1/6 s; the start from rest loses
    /// 10 / 80 s and the stop 30 / 80 s.
    #[test]
    fn req_sim_08_a_speed_change_loses_by_hand() {
        let g = group(0.0, vec![turn(20.0, 2.0), turn(80.0, 2.0)]);
        let lost = rotary_acceleration_seconds(&g, RotaryAcceleration(40.0));
        assert!(close(lost, 10.0 / 80.0 + 400.0 / 2400.0 + 30.0 / 80.0));
    }

    /// SIM-08: a reversal stops and starts again: from +30 to −30 deg/s at
    /// 60 deg/s² loses 60 / 120 = 0.5 s at the turn, plus 0.25 s at each end.
    #[test]
    fn req_sim_08_a_reversal_passes_through_rest() {
        let g = group(0.0, vec![turn(90.0, 3.0), turn(0.0, 3.0)]);
        let lost = rotary_acceleration_seconds(&g, RotaryAcceleration(60.0));
        assert!(close(lost, 0.25 + 0.5 + 0.25));
    }

    /// SIM-08: moves at one steady speed lose time only at the start and the
    /// stop, however many moves the turn is split into; a linear move (no A)
    /// and a move that takes no time leave the speed where it was.
    #[test]
    fn req_sim_08_a_steady_turn_loses_only_at_its_ends() {
        let one = group(0.0, vec![turn(90.0, 3.0)]);
        let split = group(
            0.0,
            vec![
                turn(30.0, 1.0),
                turn(30.0, 0.0),
                turn(60.0, 1.0),
                turn(90.0, 1.0),
            ],
        );
        let a = RotaryAcceleration(60.0);
        assert!(close(
            rotary_acceleration_seconds(&one, a),
            rotary_acceleration_seconds(&split, a)
        ));
        let linear = group(10.0, vec![turn(10.0, 2.0)]);
        assert!(close(rotary_acceleration_seconds(&linear, a), 0.0));
    }

    /// SIM-08: the tool change is added once, only to a group that starts
    /// with one, and only when the profile gives its time.
    #[test]
    fn req_sim_08_a_tool_change_adds_the_profiles_time() {
        let g = group(0.0, vec![turn(0.0, 2.0)]);
        let with = limits(None, Some(12.0));
        assert!(close(group_time(&g, &with, true).total(), 14.0));
        assert!(close(group_time(&g, &with, false).total(), 2.0));
        assert!(close(
            group_time(&g, &limits(None, None), true).total(),
            2.0
        ));
    }

    /// SIM-08: an acceleration that is not positive is no limit.
    #[test]
    fn req_sim_08_a_bad_acceleration_adds_nothing() {
        let g = group(0.0, vec![turn(90.0, 3.0)]);
        for alpha in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert!(close(
                rotary_acceleration_seconds(&g, RotaryAcceleration(alpha)),
                0.0
            ));
        }
    }

    /// SET-08: the limits come from the profile.
    #[test]
    fn req_set_08_the_limits_are_the_profiles() {
        let mut profile = MachineProfile::example_x_rotary();
        assert_eq!(TimeLimits::of(&profile), TimeLimits::default());
        profile.max_rotary_acceleration = Some(RotaryAcceleration(500.0));
        profile.tool_change_time = Some(Seconds(9.0));
        assert_eq!(TimeLimits::of(&profile), limits(Some(500.0), Some(9.0)));
    }

    /// SIM-08: the parts add up group by group.
    #[test]
    fn req_sim_08_group_times_add_by_part() {
        let mut sum = GroupTime::default();
        sum += GroupTime {
            moves: 1.0,
            rotary_acceleration: 2.0,
            tool_change: 3.0,
        };
        sum += GroupTime {
            moves: 1.0,
            rotary_acceleration: 0.5,
            tool_change: 0.0,
        };
        assert!(close(sum.total(), 7.5));
        assert!(close(sum.rotary_acceleration, 2.5));
    }
}
