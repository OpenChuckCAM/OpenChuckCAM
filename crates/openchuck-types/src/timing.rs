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
//! The rotary part follows a trapezoidal speed profile, planned over the
//! group as a controller's look-ahead does: the A axis never moves faster
//! than a move's own speed, so where the speed rises it reaches the new
//! speed only after the move starts, and where it falls it has slowed
//! before the move ends. Where the ramps fit, a change from speed `lo` to
//! `hi` (same direction, `hi` the faster) loses `(hi − lo)² / (2 α hi)`
//! seconds and a reversal, through rest, `(|ω₁| + |ω₂|) / (2 α)`. A move too
//! short for its ramp never reaches its speed: it is given the time of the
//! speed it does reach, so a run of short moves is not charged a whole ramp
//! at each junction. A group starts and ends at rest. Linear accelerations
//! are not in the profile and are not modelled.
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
///
/// The speeds are planned as a controller's look-ahead does: the A speed
/// where two moves meet is at most the slower of their speeds (zero where
/// the direction reverses or one of them does not turn A), and at most what
/// the acceleration reaches over the moves before it (a forward pass) and
/// can still stop or slow from over the moves after it (a backward pass).
/// Each move then takes the time of a trapezoidal (or, where it is too short
/// to reach its speed, triangular) speed profile between those speeds, never
/// faster than its own speed; what it takes beyond its programmed time is
/// lost. A move too short for a whole ramp is so charged only for what it
/// really takes, not for the whole ramp.
#[must_use]
pub fn rotary_acceleration_seconds(group: &ToolpathGroup, acceleration: RotaryAcceleration) -> f64 {
    let alpha = acceleration.0;
    if !(alpha.is_finite() && alpha > 0.0) {
        return 0.0;
    }
    // Each timed move: its A travel (degrees), its signed speed (deg/s) and
    // its programmed time. A move that takes no time sets no speed.
    let mut moves: Vec<(f64, f64, f64)> = Vec::with_capacity(group.segments.len());
    let mut a = group.start.a.0;
    for segment in &group.segments {
        let turn = segment.end.a.0 - a;
        a = segment.end.a.0;
        let t = segment.duration.0;
        if !(t.is_finite() && t > 0.0 && turn.is_finite()) {
            continue;
        }
        moves.push((turn.abs(), turn / t, t));
    }
    // The highest speed at each junction: the first is the group's start and
    // the last its end, both at rest.
    let mut v: Vec<f64> = std::iter::once(0.0)
        .chain(moves.windows(2).map(|pair| match pair {
            [before, after] if before.1 * after.1 > 0.0 => before.1.abs().min(after.1.abs()),
            _ => 0.0,
        }))
        .chain(std::iter::once(0.0))
        .collect();
    // Forward: no faster than the moves before can reach.
    let mut before = 0.0;
    for (m, cap) in moves.iter().zip(v.iter_mut().skip(1)) {
        *cap = cap.min(reach(before, m.0, alpha));
        before = *cap;
    }
    // Backward: no faster than the moves after can still slow from.
    let mut after = 0.0;
    for (m, cap) in moves.iter().rev().zip(v.iter_mut().rev().skip(1)) {
        *cap = cap.min(reach(after, m.0, alpha));
        after = *cap;
    }
    moves
        .iter()
        .zip(v.windows(2))
        .filter(|(m, _)| m.0 > 0.0)
        .map(|(&(length, speed, t), ends)| match ends {
            [v0, v1] => (profile_seconds(length, *v0, *v1, speed.abs(), alpha) - t).max(0.0),
            _ => 0.0,
        })
        .sum()
}

/// The speed reached from `from` over `length` degrees at `alpha`.
fn reach(from: f64, length: f64, alpha: f64) -> f64 {
    (from * from + 2.0 * alpha * length).sqrt()
}

/// The time to turn `length` degrees entering at `v0` and leaving at `v1`,
/// never faster than `top`, accelerating and slowing at `alpha`; `v0` and
/// `v1` are at most `top` and reachable from each other over `length`.
fn profile_seconds(length: f64, v0: f64, v1: f64, top: f64, alpha: f64) -> f64 {
    let peak = ((2.0 * alpha * length + v0 * v0 + v1 * v1) / 2.0).sqrt();
    if peak <= top {
        // Too short to reach its speed: up to the peak and down again.
        (2.0 * peak - v0 - v1) / alpha
    } else {
        let ramps = (top * top - v0 * v0 + top * top - v1 * v1) / (2.0 * alpha);
        (top - v0) / alpha + (top - v1) / alpha + (length - ramps) / top
    }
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
    /// stop, however many moves the turn is split into; a move that takes no
    /// time leaves the speed where it was, and a linear move (no A) loses
    /// nothing.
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

    /// SIM-08: a move too short to reach its speed is charged only what it
    /// takes. Turning 1 degree in 0.01 s (100 deg/s) from rest to rest at
    /// 100 deg/s²: the axis peaks at √(100 · 1) = 10 deg/s halfway, so the
    /// move takes 2 · 10 / 100 = 0.2 s and loses 0.19 s, not the whole ramps'
    /// 100 / 200 + 100 / 200 = 1 s.
    #[test]
    fn req_sim_08_a_move_too_short_for_its_ramps_is_charged_what_it_takes() {
        let g = group(0.0, vec![turn(1.0, 0.01)]);
        let lost = rotary_acceleration_seconds(&g, RotaryAcceleration(100.0));
        assert!((lost - 0.19).abs() < 1e-9, "{lost}");
    }

    /// SIM-08: short moves alternating between 20 and 40 deg/s (0.1 degree
    /// in 5 ms, then 0.2 degree in 5 ms) at 500 deg/s². Where they meet the
    /// axis is at 20 deg/s; over 0.2 degree it peaks at
    /// √((2 · 500 · 0.2 + 20² + 20²) / 2) = √500 deg/s, so the fast move
    /// takes (2√500 − 40) / 500 s and the slow one its 5 ms. Every pair after
    /// the first takes that, and the first pair and the stop are each one
    /// ramp to or from rest. In all it is less than holding a steady 20 deg/s
    /// (15 ms a pair) with its two ramps (20 / 1000 s each), and more than
    /// the programmed 10 ms a pair: a whole ramp is not charged at each
    /// junction (that would be 30 ms a pair).
    #[test]
    fn req_sim_08_short_alternating_moves_are_not_charged_a_ramp_at_each_junction() {
        let pairs = 100;
        let mut segments = Vec::new();
        let mut a = 0.0;
        for _ in 0..pairs {
            a += 0.1;
            segments.push(turn(a, 0.005));
            a += 0.2;
            segments.push(turn(a, 0.005));
        }
        let g = group(0.0, segments);
        let alpha = 500.0;
        let lost = rotary_acceleration_seconds(&g, RotaryAcceleration(alpha));
        let total = lost + 0.01 * f64::from(pairs);
        let fast = (2.0 * 500.0_f64.sqrt() - 40.0) / alpha;
        let middle = f64::from(pairs - 2) * (fast + 0.005);
        assert!(total > middle, "{total}");
        assert!(
            total < 0.015 * f64::from(pairs) + 2.0 * 20.0 / 1000.0,
            "{total}"
        );
        assert!(total > 0.01 * f64::from(pairs), "{total}");
        // The pairs in the middle take exactly the hand figure each.
        let one_more = {
            let mut longer = g.segments.clone();
            let last = longer.last().map_or(0.0, |s| s.end.a.0);
            longer.push(turn(last + 0.1, 0.005));
            longer.push(turn(last + 0.3, 0.005));
            group(0.0, longer)
        };
        let more = rotary_acceleration_seconds(&one_more, RotaryAcceleration(alpha)) + 0.01;
        assert!(
            (more - lost - (fast + 0.005)).abs() < 1e-9,
            "{}",
            more - lost
        );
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
