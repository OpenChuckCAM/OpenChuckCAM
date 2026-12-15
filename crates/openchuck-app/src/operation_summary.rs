// SPDX-License-Identifier: AGPL-3.0-or-later
//! The summary of one generated operation (SIM-13): its moves, cut length, A
//! travel, A unwinds and programmed time, each a sum over the operation's
//! moves in the run's toolpath, and beside them the estimated time (SIM-08).
//!
//! The summary is read from the run's canonical toolpath groups, so it is the
//! figure of the generation that made them. Programmed time is the sum of
//! the moves' own durations: the moves at their programmed feeds, as
//! playback total them, not the machine's real time. The estimated time adds
//! the rotary acceleration and the tool changes the machine profile gives
//! (SIM-08, [`crate::machining_time`]).

use openchuck_project::id::OperationId;
use openchuck_types::ir::{MoveKind, ToolpathGroup};

use crate::pipeline::Regeneration;

/// What an operation's generated moves add up to (SIM-13).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct OperationSummary {
    /// Every move: rapids, links and cuts.
    pub moves: usize,
    /// The path the cutter contact travels in cutting, plunge, lead-in and
    /// lead-out moves, in millimetres.
    pub cut_length_mm: f64,
    /// The total rotation of the A axis through the moves, in degrees: the
    /// sum of the absolute change of A, from the start of each group.
    pub a_travel_deg: f64,
    /// The places a post may remove whole A turns without motion
    /// (`rotary_reset_after`).
    pub a_unwinds: usize,
    /// The sum of the moves' durations, in seconds.
    pub programmed_seconds: f64,
    /// The estimated machining time, in seconds (SIM-08): the programmed
    /// time with the rotary acceleration and tool changes the machine
    /// profile gives.
    pub estimated_seconds: f64,
}

impl OperationSummary {
    /// The summary of groups: all the groups of one operation.
    #[must_use]
    pub fn of_groups<'a>(groups: impl IntoIterator<Item = &'a ToolpathGroup>) -> Self {
        let mut sum = Self::default();
        for group in groups {
            let mut a = group.start.a.0;
            for segment in &group.segments {
                sum.moves += 1;
                if matches!(
                    segment.kind,
                    MoveKind::Cutting | MoveKind::Plunge | MoveKind::LeadIn | MoveKind::LeadOut
                ) {
                    sum.cut_length_mm += segment.contact_length.0;
                }
                sum.a_travel_deg += (segment.end.a.0 - a).abs();
                a = segment.end.a.0;
                sum.programmed_seconds += segment.duration.0;
            }
            sum.a_unwinds += group.rotary_reset_after.len();
        }
        // With no machine values the estimate is the moves' own time.
        sum.estimated_seconds = sum.programmed_seconds;
        sum
    }
}

impl OperationSummary {
    /// The programmed time as `h:mm:ss` or `m:ss`, as the setup sheet writes it.
    #[must_use]
    pub fn programmed_time_text(&self) -> String {
        crate::setup_sheet::clock(self.programmed_seconds)
    }

    /// The estimated time as `h:mm:ss` or `m:ss`, as the setup sheet writes it.
    #[must_use]
    pub fn estimated_time_text(&self) -> String {
        crate::setup_sheet::clock(self.estimated_seconds)
    }

    /// The five values and the estimated time on one line, as the
    /// command-line report prints them.
    #[must_use]
    pub fn line(&self) -> String {
        format!(
            "{}, cut length {:.1} mm, A travel {:.1} deg, {}, programmed time {}, \
             estimated time {}",
            openchuck_path::counted(self.moves, "move", "moves"),
            self.cut_length_mm,
            self.a_travel_deg,
            openchuck_path::counted(self.a_unwinds, "A unwind", "A unwinds"),
            self.programmed_time_text(),
            self.estimated_time_text()
        )
    }
}

impl Regeneration {
    /// The summary of an operation's moves in this run, or `None` when the
    /// run holds no moves of it (it was not generated, or is off).
    #[must_use]
    pub fn operation_summary(&self, operation: OperationId) -> Option<OperationSummary> {
        let groups: Vec<&ToolpathGroup> = self
            .groups
            .iter()
            .zip(&self.toolpath.groups)
            .filter(|(info, _)| info.operation == operation)
            .map(|(_, group)| group)
            .collect();
        if groups.is_empty() {
            return None;
        }
        let mut summary = OperationSummary::of_groups(groups);
        if let Some(seconds) = self.estimated_seconds(operation) {
            summary.estimated_seconds = seconds;
        }
        Some(summary)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use openchuck_types::geometry::{Point3, UnitVec3};
    use openchuck_types::ir::{PathTags, Segment, ToolPose};
    use openchuck_types::units::{Degrees, FeedRate, Millimetres, Seconds};

    fn pose(x: f64, a: f64) -> ToolPose {
        ToolPose {
            tip: Point3::new(x, 0.0, 0.0),
            axis: UnitVec3::Z,
            a: Degrees(a),
        }
    }

    fn seg(kind: MoveKind, a: f64, length: f64, seconds: f64) -> Segment {
        Segment {
            kind,
            end: pose(0.0, a),
            contact_feed: kind.is_fed().then_some(FeedRate(300.0)),
            duration: Seconds(seconds),
            contact_length: Millimetres(length),
        }
    }

    fn group(start_a: f64, segments: Vec<Segment>, resets: Vec<usize>) -> ToolpathGroup {
        ToolpathGroup {
            rotary_reset_after: resets,
            tags: PathTags {
                operation: "o".into(),
                setup: "s".into(),
                tool: "t".into(),
            },
            start: pose(0.0, start_a),
            segments,
        }
    }

    /// SIM-13: each summary value equals the sum over the operation's moves.
    #[test]
    fn req_sim_13_each_summary_value_is_the_sum_over_its_moves() {
        let first = group(
            10.0,
            vec![
                seg(MoveKind::Rapid, 10.0, 5.0, 1.0),
                seg(MoveKind::Plunge, 10.0, 2.0, 0.5),
                seg(MoveKind::Cutting, 40.0, 7.0, 2.0),
                seg(MoveKind::Linking, 30.0, 3.0, 0.25),
                seg(MoveKind::LeadOut, 30.0, 1.0, 0.25),
            ],
            vec![1, 3],
        );
        let second = group(
            0.0,
            vec![
                seg(MoveKind::LeadIn, -20.0, 4.0, 1.0),
                seg(MoveKind::Cutting, 0.0, 6.0, 1.0),
            ],
            vec![],
        );
        let s = OperationSummary::of_groups([&first, &second]);
        assert_eq!(s.moves, 7);
        // Cutting kinds only: 2 + 7 + 1 + 4 + 6.
        assert!((s.cut_length_mm - 20.0).abs() < 1e-12);
        // 0 + 0 + 30 + 10 + 0, then 20 + 20.
        assert!((s.a_travel_deg - 80.0).abs() < 1e-12);
        assert_eq!(s.a_unwinds, 2);
        assert!((s.programmed_seconds - 6.0).abs() < 1e-12);
        assert!((s.estimated_seconds - 6.0).abs() < 1e-12);
    }

    /// SIM-13: a first move that turns A counts from the group's start pose.
    #[test]
    fn req_sim_13_a_travel_starts_from_the_groups_start_pose() {
        let g = group(100.0, vec![seg(MoveKind::Cutting, 90.0, 1.0, 1.0)], vec![]);
        assert!((OperationSummary::of_groups([&g]).a_travel_deg - 10.0).abs() < 1e-12);
    }
}

#[cfg(test)]
mod line_tests {
    use super::*;

    /// SIM-13, SIM-08: the command-line line carries all five values and
    /// the estimated time.
    #[test]
    fn req_sim_13_req_sim_08_the_line_names_the_five_values_and_the_estimate() {
        let s = OperationSummary {
            moves: 3,
            cut_length_mm: 12.34,
            a_travel_deg: 720.0,
            a_unwinds: 2,
            programmed_seconds: 75.0,
            estimated_seconds: 83.0,
        };
        assert_eq!(
            s.line(),
            "3 moves, cut length 12.3 mm, A travel 720.0 deg, 2 A unwinds, programmed time 1:15, \
             estimated time 1:23"
        );
    }
}
