// SPDX-License-Identifier: AGPL-3.0-or-later
//! Time budgets and the calibration of work units (issue #700; the owner's
//! answers to the timing questions, 29 Nov 2026, decision record CI-HYGIENE-E).
//!
//! - [`assert_time_budget`]: a test that keeps a time check asserts it, except
//!   in a build instrumented for coverage (`cfg(coverage)`), where it prints
//!   the time: instrumentation slows the work 6 to 11 times, so a time there
//!   says nothing about the requirement.
//! - [`check_unit`]: the nightly long-profile check that a work unit still
//!   takes about the time it was calibrated at, so a work limit keeps standing
//!   for the time it was derived from. Drift past [`MARGIN`] is written to the
//!   report named by `OPENCHUCK_CALIBRATION_REPORT` (the nightly job turns it
//!   into one issue) and never fails the test.

// Printing is the point of these helpers: the test output is their report.
#![allow(clippy::print_stderr)]

use std::io::Write as _;
use std::time::Duration;

/// The margin between a unit's calibrated time and the limit derived from it,
/// and the drift the nightly check allows (the owner's answer, x2).
pub const MARGIN: f64 = 2.0;

/// The environment variable naming the drift report file.
pub const REPORT_VARIABLE: &str = "OPENCHUCK_CALIBRATION_REPORT";

/// Asserts that `took` is within `limit`, or, in a coverage build, prints it.
pub fn assert_time_budget(what: &str, took: Duration, limit: Duration) {
    if cfg!(coverage) {
        eprintln!("{what}: {took:?} (limit {limit:?}; not asserted in a coverage build)");
        return;
    }
    assert!(
        took <= limit,
        "{what}: {took:?}, over its limit of {limit:?}"
    );
}

/// The result of one calibration check.
#[derive(Debug, Clone, PartialEq)]
pub enum Calibration {
    /// No runner value is recorded yet: the measured value is to be recorded.
    Pending,
    /// Within [`MARGIN`] of the recorded value.
    Within,
    /// Past [`MARGIN`] of the recorded value: written to the drift report.
    Drifted,
}

/// Compares `measured` (the time of one unit, in `unit_of_time`, as this
/// build on this machine measures it) with the value `recorded` for the
/// hosted runner, prints both, and writes a row to the drift report when it
/// is more than [`MARGIN`] times slower. Never panics on drift.
pub fn check_unit(
    unit: &str,
    unit_of_time: &str,
    measured: f64,
    recorded: Option<f64>,
) -> Calibration {
    let outcome = match recorded {
        None => Calibration::Pending,
        Some(r) if measured > r * MARGIN => Calibration::Drifted,
        Some(_) => Calibration::Within,
    };
    eprintln!(
        "calibration: {unit}: {measured:.3} {unit_of_time} measured, {} recorded: {outcome:?}",
        recorded.map_or("none".to_owned(), |r| format!("{r:.3} {unit_of_time}"))
    );
    if outcome == Calibration::Drifted
        && let Some(path) = std::env::var_os(REPORT_VARIABLE)
    {
        let row = format!(
            "| {unit} | {:.3} {unit_of_time} | {measured:.3} {unit_of_time} | x{MARGIN} |\n",
            recorded.unwrap_or_default()
        );
        let written = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
            .and_then(|mut f| f.write_all(row.as_bytes()));
        if let Err(e) = written {
            eprintln!("calibration: cannot write the drift report: {e}");
        }
    }
    outcome
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calibration_within_the_margin_drifts_only_past_it() {
        assert_eq!(check_unit("u", "ns", 5.0, None), Calibration::Pending);
        assert_eq!(check_unit("u", "ns", 5.0, Some(3.0)), Calibration::Within);
        assert_eq!(check_unit("u", "ns", 6.0, Some(3.0)), Calibration::Within);
        assert_eq!(check_unit("u", "ns", 6.1, Some(3.0)), Calibration::Drifted);
    }

    #[test]
    fn calibration_a_time_within_its_budget_passes() {
        assert_time_budget("x", Duration::from_millis(1), Duration::from_millis(2));
    }

    #[test]
    #[cfg_attr(coverage, ignore = "a coverage build prints the time instead")]
    #[should_panic(expected = "over its limit")]
    fn calibration_a_time_past_its_budget_fails_outside_coverage() {
        assert_time_budget("x", Duration::from_millis(3), Duration::from_millis(2));
    }
}
