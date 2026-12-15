// SPDX-License-Identifier: AGPL-3.0-or-later
//! The machining time estimate of a run, per operation and in total (SIM-08;
//! decision record 0751), and the words that say what it includes.
//!
//! The estimate is [`openchuck_sim::MachiningEstimate`] of the run's
//! toolpath under the machine profile the run was made with: the moves at
//! their feeds within the machine's feed limits, the rotary acceleration
//! where the profile gives one (SET-08), and the tool-change time for each
//! tool change where the profile gives one. It is the figure each
//! operation's G-code comment gives (GC-06) for a program of one setup, and
//! the setup sheet's (GC-12). It is an estimate, not the machine's real time.

use openchuck_project::id::OperationId;
use openchuck_sim::MachiningEstimate;
use openchuck_types::timing::TimeLimits;
/// The units of the machine's estimate values (SET-08), for the UI.
pub use openchuck_types::units::{RotaryAcceleration, Seconds};

use crate::pipeline::Regeneration;

impl Regeneration {
    /// The machining time estimate of this run's toolpath, under the machine
    /// profile the run was made with (no limits without one).
    #[must_use]
    pub fn machining_estimate(&self) -> MachiningEstimate {
        estimate(&self.toolpath, limits_of(&self.project))
    }

    /// The estimated time of an operation in this run, in seconds, or `None`
    /// when the run holds no moves of it.
    #[must_use]
    pub fn estimated_seconds(&self, operation: OperationId) -> Option<f64> {
        self.machining_estimate()
            .operation(&operation.to_string())
            .map(|o| o.time.total())
    }
}

impl crate::Application {
    /// Whether the machine's estimate values (rotary acceleration and
    /// tool-change time, SET-08) have changed since `run` was made. They are
    /// not inputs to any path, so changing them leaves every operation up to
    /// date, but `run`'s estimate was worked out with the old values.
    #[must_use]
    pub fn estimate_limits_changed(&self, run: &Regeneration) -> bool {
        limits_of(self.project()) != limits_of(&run.project)
    }

    /// Whether `run`'s estimate of `operation` is out of date: the operation
    /// or something before it has changed since the run (as its summary,
    /// SIM-13), or the machine's estimate values have.
    #[must_use]
    pub fn estimated_time_is_outdated(&self, run: &Regeneration, operation: OperationId) -> bool {
        self.estimate_limits_changed(run) || self.operation_summary_is_outdated(run, operation)
    }

    /// Whether `run`'s estimated total no longer holds for the project as it
    /// is: an operation was added, deleted, turned on or off, or changed
    /// since the run, or the machine's estimate values were.
    #[must_use]
    pub fn estimated_total_is_outdated(&self, run: &Regeneration) -> bool {
        let enabled = |p: &openchuck_project::Project| -> Vec<OperationId> {
            p.operations()
                .iter()
                .filter(|o| o.enabled)
                .map(|o| o.id)
                .collect()
        };
        let now = enabled(self.project());
        now != enabled(&run.project)
            || self.estimate_limits_changed(run)
            || now
                .iter()
                .any(|id| self.operation_summary_is_outdated(run, *id))
    }
}

/// The estimate values of `project`'s machine (none without one).
fn limits_of(project: &openchuck_project::Project) -> Option<TimeLimits> {
    project.machine().map(TimeLimits::of)
}

/// The estimate of `toolpath` under `limits` (none: no limits).
#[must_use]
pub fn estimate(
    toolpath: &openchuck_types::ir::Toolpath,
    limits: Option<TimeLimits>,
) -> MachiningEstimate {
    MachiningEstimate::of(toolpath, limits.unwrap_or_default())
}

/// What the estimate includes, in one paragraph for a tooltip, the setup
/// sheet and the user guide's wording: the moves, the rotary acceleration
/// and the tool changes, each with the value used or why there is none.
#[must_use]
pub fn basis(estimate: &MachiningEstimate) -> String {
    let rotary = match estimate.limits.rotary_acceleration {
        Some(a) => format!(
            "the A axis accelerating at up to {} \u{b0}/s\u{b2}",
            plain(a.0)
        ),
        None => {
            "no limit on the A axis's acceleration, as the machine profile gives none".to_owned()
        }
    };
    let changes = estimate.tool_changes();
    let tools = match estimate.limits.tool_change {
        Some(t) => format!(
            "{} at {} s each",
            openchuck_path::counted(changes, "tool change", "tool changes"),
            plain(t.0)
        ),
        None => format!(
            "{} taking no time, as the machine profile gives no tool-change time",
            openchuck_path::counted(changes, "tool change", "tool changes")
        ),
    };
    format!(
        "Estimated time: the moves at their feeds within the machine's feed limits, with \
         {rotary}, and {tools}. It leaves out the linear axes' acceleration and fixturing. \
         It is an estimate, not the machine's real time."
    )
}

/// A time as the setup sheet writes it, `h:mm:ss` or `m:ss`.
#[must_use]
pub fn time_text(seconds: f64) -> String {
    crate::setup_sheet::clock(seconds)
}

/// A value without trailing zeros.
fn plain(v: f64) -> String {
    let text = format!("{v:.3}");
    text.trim_end_matches('0').trim_end_matches('.').to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;
    use openchuck_types::units::{RotaryAcceleration, Seconds};

    /// SIM-08: the basis names each part and the value used, or says the
    /// profile gives none.
    #[test]
    fn req_sim_08_the_basis_says_what_the_estimate_includes() {
        let mut estimate = MachiningEstimate::default();
        let none = basis(&estimate);
        assert!(none.contains("no limit on the A axis"), "{none}");
        assert!(none.contains("0 tool changes taking no time"), "{none}");
        assert!(none.contains("not the machine's real time"), "{none}");
        estimate.limits = TimeLimits {
            rotary_acceleration: Some(RotaryAcceleration(600.0)),
            tool_change: Some(Seconds(12.5)),
        };
        let some = basis(&estimate);
        assert!(some.contains("up to 600 \u{b0}/s\u{b2}"), "{some}");
        assert!(some.contains("0 tool changes at 12.5 s each"), "{some}");
    }
}
