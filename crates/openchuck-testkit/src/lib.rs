// SPDX-License-Identifier: AGPL-3.0-or-later
//! Test-only support shared by the OpenChuckCAM crates.
//!
//! This crate is used only as a dev-dependency; the `xtask` dependency check
//! fails if any crate takes it as a normal dependency. It holds:
//!
//! - [`oracle`]: the independent kinematic oracle (architecture section 9,
//!   work breakdown slice 0 item 11). It shares no code with
//!   `openchuck_types::kinematics`.
//! - [`determinism`]: the 1, 2 and N thread harness (NFR-06, GC-07).
//! - [`gouge`]: the independent gouge and coverage checker (OP-12,
//!   architecture section 9), which samples exact analytic surfaces.
//! - [`contact`]: the bounded tool-contact checker (OP-12; decision 0209
//!   item 4.1 M2, issue #346), whose clearance is an interval proven to hold
//!   the exact value on B-rep faces and tessellations.
//! - [`region`]: the independent oracle for 2D offsets on an unrolled
//!   cylinder, and the corpus of awkward regions (OP-04, from spike SP-7).
//! - [`engagement`]: the independent width-of-cut check (OP-03; decision
//!   record 0545), radial dexels over the unrolled cylinder.
//! - [`golden`]: plain-text golden-file comparison (NFR-08).
//! - [`parts`]: procedurally generated analytic test parts and the
//!   1M-triangle benchmark model (NFR-08, NFR-03).
//! - [`brep`] and [`ruled`]: closed-form B-rep models for the drilling and
//!   swarf tests (OP-10, OP-07).
//! - [`picking`]: the picking workloads of the budget tests, shared with
//!   the calibration of their work counts (issue #700).
//! - [`calibration`]: time budgets that are not asserted under coverage, and
//!   the nightly check of the work units' calibrated times (issue #700).
//! - [`hang_limit`]: the wall-clock limit of a hang guard, longer in a
//!   coverage build (issue #700).

#![warn(missing_docs)]

pub mod brep;
pub mod calibration;
pub mod contact;
pub mod determinism;
pub mod engagement;
pub mod golden;
pub mod gouge;
pub mod oracle;
pub mod parts;
pub mod picking;
pub mod region;
pub mod ruled;

/// The wall-clock limit of a hang guard (issues #700 and #982): `seconds` as
/// written, and ten times that in a build instrumented for coverage
/// (`cfg(coverage)`, which cargo-llvm-cov sets), whose hot loops run 6 to 11
/// times slower. A hang guard only stops a test that would never end; it is
/// not a speed requirement, and a test's cost is timed uninstrumented
/// (AGENTS.md).
pub fn hang_limit(seconds: u64) -> std::time::Duration {
    const SLOWDOWN: u64 = if cfg!(coverage) { 10 } else { 1 };
    std::time::Duration::from_secs(seconds.saturating_mul(SLOWDOWN))
}

#[cfg(test)]
mod hang_limit_tests {
    #[test]
    fn hang_limit_is_longer_only_in_a_coverage_build() {
        let expected = if cfg!(coverage) { 600 } else { 60 };
        assert_eq!(
            super::hang_limit(60),
            std::time::Duration::from_secs(expected)
        );
    }
}
