// SPDX-License-Identifier: AGPL-3.0-or-later
//! The machining time estimate of a toolpath, per operation and in total
//! (SIM-08; decision record 0751).
//!
//! Each group's time is [`openchuck_types::timing::group_time`]: its moves
//! at their feeds within the machine's feed limits, the time the rotary axis
//! loses to its acceleration limit where the machine profile gives one
//! (SET-08), and a tool change where the program makes one. The tool changes
//! are counted as a program for each setup makes them: at the first group of
//! each setup, and wherever the tool differs from the group before. The
//! estimate is returned as data (architecture section 5.5); it is the same
//! figure the G-code comment of each operation gives (GC-06), and the same
//! toolpath and profile always give the same estimate (GC-07, NFR-06).

use openchuck_types::ir::Toolpath;
use openchuck_types::timing::{GroupTime, TimeLimits, group_time};

/// The estimated time of one operation.
#[derive(Debug, Clone, PartialEq)]
pub struct OperationTime {
    /// The operation's tag in the toolpath.
    pub operation: String,
    /// Its time, by part, in seconds.
    pub time: GroupTime,
    /// The tool changes counted in it.
    pub tool_changes: usize,
}

/// The estimated machining time of a toolpath (SIM-08).
#[derive(Debug, Clone, PartialEq, Default)]
pub struct MachiningEstimate {
    /// Each operation with moves, in machining order (the order its first
    /// group is cut in).
    pub operations: Vec<OperationTime>,
    /// The values the estimate used.
    pub limits: TimeLimits,
}

impl MachiningEstimate {
    /// The estimate of `toolpath` under `limits`.
    #[must_use]
    pub fn of(toolpath: &Toolpath, limits: TimeLimits) -> Self {
        let mut operations: Vec<OperationTime> = Vec::new();
        let mut previous: Option<(&str, &str)> = None;
        for group in &toolpath.groups {
            let here = (group.tags.setup.as_str(), group.tags.tool.as_str());
            let changes_tool = previous != Some(here);
            previous = Some(here);
            let time = group_time(group, &limits, changes_tool);
            let entry = match operations
                .iter_mut()
                .position(|o| o.operation == group.tags.operation)
            {
                Some(i) => operations.get_mut(i),
                None => {
                    operations.push(OperationTime {
                        operation: group.tags.operation.clone(),
                        time: GroupTime::default(),
                        tool_changes: 0,
                    });
                    operations.last_mut()
                }
            };
            if let Some(entry) = entry {
                entry.time += time;
                entry.tool_changes += usize::from(changes_tool);
            }
        }
        Self { operations, limits }
    }

    /// The estimate of the operation tagged `operation`, if it has moves.
    #[must_use]
    pub fn operation(&self, operation: &str) -> Option<&OperationTime> {
        self.operations.iter().find(|o| o.operation == operation)
    }

    /// The whole toolpath's time, by part.
    #[must_use]
    pub fn total(&self) -> GroupTime {
        let mut sum = GroupTime::default();
        for o in &self.operations {
            sum += o.time;
        }
        sum
    }

    /// Every tool change counted.
    #[must_use]
    pub fn tool_changes(&self) -> usize {
        self.operations.iter().map(|o| o.tool_changes).sum()
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use super::*;
    use openchuck_types::geometry::{Point3, UnitVec3};
    use openchuck_types::ir::{MoveKind, PathTags, Segment, ToolPose, ToolpathGroup};
    use openchuck_types::units::{Degrees, FeedRate, Millimetres, RotaryAcceleration, Seconds};

    fn pose(a: f64) -> ToolPose {
        ToolPose {
            tip: Point3::new(0.0, 0.0, 10.0),
            axis: UnitVec3::Z,
            a: Degrees(a),
        }
    }

    fn group(operation: &str, setup: &str, tool: &str, turn: f64, seconds: f64) -> ToolpathGroup {
        ToolpathGroup {
            tags: PathTags {
                operation: operation.into(),
                setup: setup.into(),
                tool: tool.into(),
            },
            start: pose(0.0),
            segments: vec![Segment {
                kind: MoveKind::Cutting,
                end: pose(turn),
                contact_feed: Some(FeedRate(100.0)),
                duration: Seconds(seconds),
                contact_length: Millimetres(1.0),
            }],
            rotary_reset_after: Vec::new(),
        }
    }

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-12
    }

    /// SIM-08: per operation and in total, by hand. Setup s1: operation A
    /// with tool t1 (two groups, 10 s and 5 s, no turn), then B with tool t2
    /// (one group turning 60 degrees in 2 s, 30 deg/s). Setup s2: C with
    /// tool t2 again. Tool changes: A's first group, B, and C (a new setup's
    /// program starts with one): three, at 8 s each. At 60 deg/s² B's turn
    /// loses 30 / 120 s starting and stopping: 0.5 s. A = 15 + 8 = 23 s;
    /// B = 2 + 0.5 + 8 = 10.5 s; C = 2 + 0.5 + 8 = 10.5 s; 44 s in all.
    #[test]
    fn req_sim_08_time_per_operation_and_in_total_by_hand() {
        let toolpath = Toolpath {
            groups: vec![
                group("A", "s1", "t1", 0.0, 10.0),
                group("A", "s1", "t1", 0.0, 5.0),
                group("B", "s1", "t2", 60.0, 2.0),
                group("C", "s2", "t2", 60.0, 2.0),
            ],
        };
        let limits = TimeLimits {
            rotary_acceleration: Some(RotaryAcceleration(60.0)),
            tool_change: Some(Seconds(8.0)),
        };
        let estimate = MachiningEstimate::of(&toolpath, limits);
        let names: Vec<&str> = estimate
            .operations
            .iter()
            .map(|o| o.operation.as_str())
            .collect();
        assert_eq!(names, ["A", "B", "C"]);
        let a = estimate.operation("A").unwrap();
        assert!(close(a.time.total(), 23.0));
        assert_eq!(a.tool_changes, 1);
        assert!(close(estimate.operation("B").unwrap().time.total(), 10.5));
        assert!(close(estimate.operation("C").unwrap().time.total(), 10.5));
        assert!(close(estimate.total().total(), 44.0));
        assert!(close(estimate.total().moves, 19.0));
        assert!(close(estimate.total().rotary_acceleration, 1.0));
        assert!(close(estimate.total().tool_change, 24.0));
        assert_eq!(estimate.tool_changes(), 3);
        assert_eq!(estimate.limits, limits);
        assert!(estimate.operation("D").is_none());
    }

    /// SIM-08: without the profile's values the estimate is the moves' own
    /// time, and an empty toolpath takes none.
    #[test]
    fn req_sim_08_without_limits_the_estimate_is_the_moves() {
        let toolpath = Toolpath {
            groups: vec![
                group("A", "s1", "t1", 90.0, 3.0),
                group("B", "s1", "t2", 0.0, 4.0),
            ],
        };
        let estimate = MachiningEstimate::of(&toolpath, TimeLimits::default());
        assert!(close(estimate.total().total(), toolpath.total_duration().0));
        assert_eq!(estimate.tool_changes(), 2);
        let empty = MachiningEstimate::of(&Toolpath::default(), TimeLimits::default());
        assert!(close(empty.total().total(), 0.0));
        assert_eq!(empty.tool_changes(), 0);
    }

    /// SIM-08, GC-07, NFR-06: the same toolpath and limits give the same
    /// estimate, bit for bit.
    #[test]
    fn req_sim_08_req_gc_07_the_estimate_is_deterministic() {
        let toolpath = Toolpath {
            groups: (0..50)
                .map(|i| {
                    let i = f64::from(i);
                    group("A", "s1", "t1", i * 7.3, 0.1 + i * 0.013)
                })
                .collect(),
        };
        let limits = TimeLimits {
            rotary_acceleration: Some(RotaryAcceleration(123.0)),
            tool_change: Some(Seconds(3.0)),
        };
        let a = MachiningEstimate::of(&toolpath, limits);
        let b = MachiningEstimate::of(&toolpath.clone(), limits);
        assert_eq!(a.total().total().to_bits(), b.total().total().to_bits());
        assert_eq!(a, b);
    }
}
