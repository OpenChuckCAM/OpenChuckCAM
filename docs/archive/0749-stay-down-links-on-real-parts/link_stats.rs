// SPDX-License-Identifier: AGPL-3.0-or-later
//! Measurement only (issue #1215): counts what `stay_down_link` came to,
//! the time spent in it and the `top_over_disc` queries it made. Not part of
//! the program; applied to a scratch checkout by `instrument.sh`.
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

pub static MADE: AtomicU64 = AtomicU64::new(0);
pub static DECLINED: AtomicU64 = AtomicU64::new(0);
pub static SKIPPED: AtomicU64 = AtomicU64::new(0);
pub static EARLIER: AtomicU64 = AtomicU64::new(0);
pub static NANOS: AtomicU64 = AtomicU64::new(0);
pub static DISCS: AtomicU64 = AtomicU64::new(0);

/// Made, declined, skipped (out of reach), links tried on stock earlier
/// operations left, nanoseconds in the check, disc queries; and resets them.
pub fn take() -> [u64; 6] {
    [&MADE, &DECLINED, &SKIPPED, &EARLIER, &NANOS, &DISCS].map(|c| c.swap(0, Relaxed))
}

/// A stock that counts the disc queries made of it.
#[derive(Debug)]
pub struct Counted<'a>(pub &'a dyn crate::stock::StockModel);

impl crate::stock::StockModel for Counted<'_> {
    fn contains(&self, point: openchuck_types::geometry::Point3) -> bool {
        self.0.contains(point)
    }
    fn ray_entry(
        &self,
        origin: openchuck_types::geometry::Point3,
        direction: openchuck_types::geometry::UnitVec3,
        max_distance: f64,
    ) -> Option<f64> {
        self.0.ray_entry(origin, direction, max_distance)
    }
    fn max_radius(&self) -> Option<f64> {
        self.0.max_radius()
    }
    fn x_extent(&self) -> Option<(f64, f64)> {
        self.0.x_extent()
    }
    fn left_by_earlier_operations(&self) -> bool {
        self.0.left_by_earlier_operations()
    }
    fn describe(&self) -> Option<String> {
        self.0.describe()
    }
    fn top_over_disc(
        &self,
        centre: openchuck_types::geometry::Point3,
        axis: openchuck_types::geometry::UnitVec3,
        radius: f64,
    ) -> Option<f64> {
        DISCS.fetch_add(1, Relaxed);
        self.0.top_over_disc(centre, axis, radius)
    }
    fn top_over_disc_margin(&self) -> f64 {
        self.0.top_over_disc_margin()
    }
    fn turns_unchanged(&self) -> bool {
        self.0.turns_unchanged()
    }
    fn reach_profile(&self) -> Option<crate::stock::ReachProfile> {
        self.0.reach_profile()
    }
}

/// Why a link was declined, by the order of the checks in `stay_down_link`:
/// the ends stand at different heights off the part; an end is below the
/// part's measure; the turn has no axis; the part is nearer in the middle
/// (the gap proof); too long to sample; the stock gives no tops over discs;
/// the stock stands higher in the middle than at the ends; the collision
/// oracle refused the move.
pub static REASONS: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];

pub fn declined(reason: usize) {
    REASONS[reason].fetch_add(1, Relaxed);
}

/// The counts of [`REASONS`]; and resets them.
pub fn take_reasons() -> [u64; 8] {
    std::array::from_fn(|k| REASONS[k].swap(0, Relaxed))
}

/// `STAY_DOWN_PATIENCE`, unless the environment variable
/// `OPENCHUCK_LINK_PATIENCE` gives another number for a measurement.
pub fn patience(default: usize) -> usize {
    std::env::var("OPENCHUCK_LINK_PATIENCE")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(default)
}

/// Whether to print, for a link declined for its stock, how far the highest
/// fine reading stands above the ends (`OPENCHUCK_LINK_DETAIL` is set).
pub fn detail() -> bool {
    std::env::var_os("OPENCHUCK_LINK_DETAIL").is_some()
}
