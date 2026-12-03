// SPDX-License-Identifier: AGPL-3.0-or-later
//! Limit tool load: where a pass needs relieving, decided per zone and
//! never per stretch, so the relief makes smooth paths and never pecks at a
//! small heavy area (OP-29; decision record 0698, Q4, the owner's
//! requirement). Rules 1 to 3 of the record: stations along the pass with
//! the depth of the stock over it, a zone where the depth passes the
//! allowed depth, ended only below 80 % of it (hysteresis), zones less than
//! two tool diameters apart merged, and a zone shorter than three tool
//! diameters after merging left as it is and named (a spike is warned,
//! never pecked).
//!
//! The thresholds are fixed, not settings (the record's text).

/// The fraction of the allowed depth a zone must fall below to end (rule 2).
pub const HYSTERESIS: f64 = 0.8;

/// Zones closer than this many tool diameters along the pass are merged
/// (rule 3).
pub const MERGE_GAP_DIAMETERS: f64 = 2.0;

/// A zone shorter than this many tool diameters after merging is not
/// relieved (rule 3).
pub const MIN_EXTENT_DIAMETERS: f64 = 3.0;

/// The stations along a pass are no further apart than this fraction of the
/// tool diameter (rule 1).
pub const STATION_FRACTION: f64 = 0.1;

/// A run of a pass, in millimetres along it, where the stock over the pass
/// is deep enough to relieve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    /// Where the zone starts along the pass, mm.
    pub start: f64,
    /// Where it ends, mm.
    pub end: f64,
    /// The deepest stock over the pass in the zone, mm.
    pub deepest: f64,
}

/// A heavy stretch too short to relieve smoothly: left as it is and named in
/// the warning (rule 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spike {
    /// Where its deepest station is along the pass, mm.
    pub at: f64,
    /// That depth, mm.
    pub depth: f64,
}

/// The zones of one pass and the heavy stretches left as they are, from
/// `stations`: (distance along the pass, depth of the stock over it), in
/// order along the pass. `allowed` is the deepest stock the pass may cut in
/// one go there (the limit over the width it cuts), `diameter` the tool's.
/// Stations that are not finite numbers are passed over (NFR-07); an
/// `allowed` or `diameter` that is not a positive finite number gives
/// nothing to relieve.
#[must_use]
pub fn zones(stations: &[(f64, f64)], allowed: f64, diameter: f64) -> (Vec<Zone>, Vec<Spike>) {
    if !(allowed.is_finite() && allowed > 0.0 && diameter.is_finite() && diameter > 0.0) {
        return (Vec::new(), Vec::new());
    }
    // Rules 1 and 2: runs that start past `allowed` and end below 80 % of it.
    let mut raw: Vec<Zone> = Vec::new();
    let mut open: Option<Zone> = None;
    for &(s, depth) in stations.iter().filter(|(s, d)| s.is_finite() && d.is_finite()) {
        match open.as_mut() {
            None if depth > allowed => {
                open = Some(Zone {
                    start: s,
                    end: s,
                    deepest: depth,
                });
            }
            None => {}
            Some(z) if depth < HYSTERESIS * allowed => {
                raw.push(*z);
                open = None;
            }
            Some(z) => {
                z.end = s;
                z.deepest = z.deepest.max(depth);
            }
        }
    }
    raw.extend(open);
    // Rule 3: merge zones less than two diameters apart.
    let mut merged: Vec<Zone> = Vec::new();
    for z in raw {
        match merged.last_mut() {
            Some(last) if z.start - last.end < MERGE_GAP_DIAMETERS * diameter => {
                last.end = z.end;
                last.deepest = last.deepest.max(z.deepest);
            }
            _ => merged.push(z),
        }
    }
    // Rule 3: a zone shorter than three diameters is left and named.
    let mut kept = Vec::new();
    let mut spikes = Vec::new();
    for z in merged {
        if z.end - z.start < MIN_EXTENT_DIAMETERS * diameter {
            let at = stations
                .iter()
                .filter(|(s, d)| s.is_finite() && d.is_finite() && *s >= z.start && *s <= z.end)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map_or(z.start, |(s, _)| *s);
            spikes.push(Spike {
                at,
                depth: z.deepest,
            });
        } else {
            kept.push(z);
        }
    }
    (kept, spikes)
}

/// The number of layers over a zone (rule 5): its deepest stock over the
/// allowed depth, rounded up, the same along the whole zone; at least one.
#[must_use]
pub fn layer_count(deepest: f64, allowed: f64) -> usize {
    if !(deepest.is_finite() && allowed.is_finite() && allowed > 0.0) {
        return 1;
    }
    let n = (deepest / allowed).ceil();
    if n <= 1.0 {
        1
    } else {
        // A count far past any pass's layers is held to a sane bound.
        n.min(10_000.0) as usize
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;

    /// Stations every tenth of a 4 mm tool along 200 mm, with the depth
    /// `depth(s)`.
    fn along(depth: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
        (0..=2000)
            .map(|k| {
                let s = f64::from(k) * 0.1;
                (s, depth(s))
            })
            .collect()
    }

    #[test]
    fn req_op_29_a_narrow_rib_is_warned_and_not_relieved() {
        // A rib 6 mm long (1.5 diameters), three times the allowed depth.
        let stations = along(|s| if (100.0..106.0).contains(&s) { 3.0 } else { 0.5 });
        let (found, spikes) = zones(&stations, 1.0, 4.0);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(spikes.len(), 1);
        assert_eq!(spikes[0].depth, 3.0);
        assert!((100.0..106.0).contains(&spikes[0].at));
    }

    #[test]
    fn req_op_29_a_broad_band_is_one_zone() {
        let stations = along(|s| if (50.0..150.0).contains(&s) { 2.5 } else { 0.5 });
        let (found, spikes) = zones(&stations, 1.0, 4.0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(spikes.is_empty());
        assert!((found[0].start - 50.0).abs() < 0.11);
        assert!((found[0].end - 149.9).abs() < 0.11);
        assert_eq!(found[0].deepest, 2.5);
        assert_eq!(layer_count(found[0].deepest, 1.0), 3);
    }

    #[test]
    fn req_op_29_a_depth_wandering_about_the_threshold_does_not_toggle() {
        // Between 0.85 and 1.15 of the allowed depth over 100 mm: one zone,
        // since it never falls below 80 % (rule 2).
        let stations = along(|s| {
            if (50.0..150.0).contains(&s) {
                1.0 + 0.15 * (s * 3.0).sin()
            } else {
                0.2
            }
        });
        let (found, _) = zones(&stations, 1.0, 4.0);
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn req_op_29_zones_less_than_two_diameters_apart_are_merged() {
        // Two 20 mm bands 5 mm apart (1.25 diameters): one zone.
        let stations = along(|s| {
            if (40.0..60.0).contains(&s) || (65.0..85.0).contains(&s) {
                2.0
            } else {
                0.1
            }
        });
        let (merged, _) = zones(&stations, 1.0, 4.0);
        assert_eq!(merged.len(), 1, "{merged:?}");
        // 20 mm apart (5 diameters): two.
        let stations = along(|s| {
            if (40.0..60.0).contains(&s) || (80.0..100.0).contains(&s) {
                2.0
            } else {
                0.1
            }
        });
        assert_eq!(zones(&stations, 1.0, 4.0).0.len(), 2);
    }

    #[test]
    fn req_op_29_req_nfr_07_nonsense_gives_nothing_to_relieve() {
        let stations = vec![(0.0, f64::NAN), (1.0, 5.0), (f64::INFINITY, 5.0)];
        assert_eq!(zones(&stations, 0.0, 4.0), (Vec::new(), Vec::new()));
        assert_eq!(zones(&stations, 1.0, f64::NAN), (Vec::new(), Vec::new()));
        assert_eq!(layer_count(f64::NAN, 1.0), 1);
        assert_eq!(layer_count(0.5, 1.0), 1);
    }
}
