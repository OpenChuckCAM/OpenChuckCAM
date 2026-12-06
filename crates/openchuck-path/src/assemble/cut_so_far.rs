// SPDX-License-Identifier: AGPL-3.0-or-later
//! What an operation's own earlier passes have cut, for a ramp's start
//! (OP-11, OP-12; issue #1035 B; decision record 0750).
//!
//! The stock a pass is given is the setup's, or what earlier operations
//! left (SIM-06), or, in roughing, the material at the start of its layer
//! (decision 0033). None of them knows what this operation's earlier passes
//! have cut, so a ramp over a pass that adaptive spacing adds between two
//! wraps already cut starts above stock that is no longer there, and goes
//! back and forth down through air (decision 0543 D5, OI-2111).
//!
//! [`CutSoFar`] keeps the tool's positions along every pass already cut, and
//! [`LessCut`] is the stock with that material taken away. It only ever
//! takes away material that the tool's cutting part certainly passed
//! through, so it can see more material than is left, never less:
//!
//! - **Positions.** Each cutting move is sampled at most a quarter of the
//!   tool radius apart, in the machine's coordinates, as the move is posted.
//!   What the tool sweeps between two samples is not counted.
//! - **The tool.** Its cutting part only, up to the flute length (the
//!   profile's top), not the shank. Inside it, a stack of cylinders round
//!   the axis: the one of radius `r` starts at the profile's height at `r`.
//!   For a convex profile, whose height never falls as the radius grows,
//!   every cylinder lies within the tool. A profile that is not convex is
//!   not counted at all.
//! - **Rapids** inside a pass (`Pass::rapids`) are not counted.
//!
//! Where a probe line leaves the counted space, the material is taken to
//! begin there, even if a later sample would show it cut too.

use std::collections::BTreeMap;

use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::tool::profile::RevolvedProfile;
use openchuck_types::units::Degrees;

use crate::rotary::{AxisPosition, RotaryMapping};
use crate::stock::{ReachProfile, StockModel};
use crate::strategy::CutPoint;

/// The stack's cylinders are at most this share of the tool radius apart
/// in radius, and in the profile's height between them.
const RING_STEP: f64 = 1.0 / 48.0;

/// Samples of the profile, per tool radius, from which the stack is chosen.
const PROFILE_SAMPLES: u32 = 4096;

/// Positions sampled per tool radius along a cutting move.
const PER_RADIUS: f64 = 4.0;

/// The most positions sampled along one move.
const MOST_PER_MOVE: usize = 10_000;

/// One tool position: its tip and the unit direction from the tip up its
/// axis.
#[derive(Debug, Clone, Copy)]
struct Position {
    tip: Point3,
    up: Vec3,
}

/// The tool positions of the passes an operation has cut so far, by slices
/// one tool radius wide along the rotary axis (model X): the tool's axis is
/// always across the rotary axis, so a position reaches material only within
/// its radius of its own X.
#[derive(Debug)]
pub(crate) struct CutSoFar {
    /// `(radius, floor)` of each cylinder, widest last.
    rings: Vec<(f64, f64)>,
    /// The height of the cutting part, the top of every cylinder.
    top: f64,
    radius: f64,
    slices: BTreeMap<i64, Vec<Position>>,
}

impl CutSoFar {
    /// An empty record for `profile`, or `None` where its cutting part
    /// cannot be stood for safely (a profile that is not convex, or one
    /// with no width or height).
    pub(crate) fn new(profile: &RevolvedProfile) -> Option<Self> {
        let radius = profile.cutting_radius();
        let top = profile.top();
        if !profile.is_convex() || !(radius.is_finite() && radius > 0.0) || !(top > 0.0) {
            return None;
        }
        // Each cylinder's floor is the profile's height at its radius, so a
        // point between two radii is counted from the outer one's floor:
        // the cylinders are chosen so that no two neighbours differ by more
        // than a step in radius or in height.
        let step = RING_STEP * radius;
        let mut rings: Vec<(f64, f64)> = Vec::new();
        let mut last: Option<(f64, f64)> = None;
        let mut previous = (0.0, profile.height_at(0.0)?);
        for i in 1..=PROFILE_SAMPLES {
            let r = radius * f64::from(i) / f64::from(PROFILE_SAMPLES);
            let floor = profile.height_at(r)?;
            // The height of a convex profile never falls outwards; a floor
            // that did would not be within the tool.
            if floor < previous.1 - 1e-9 || floor >= top {
                return None;
            }
            let (r0, f0) = last.unwrap_or((0.0, previous.1));
            if i == PROFILE_SAMPLES || r - r0 >= step || floor - f0 >= step {
                // Taken at the sample before the step is passed, so the
                // step holds; the last sample is always taken.
                let at = if i == PROFILE_SAMPLES || previous.0 <= r0 {
                    (r, floor)
                } else {
                    previous
                };
                rings.push(at);
                last = Some(at);
                if at != (r, floor) && i == PROFILE_SAMPLES {
                    rings.push((r, floor));
                }
            }
            previous = (r, floor);
        }
        Some(Self {
            rings,
            top,
            radius,
            slices: BTreeMap::new(),
        })
    }

    fn slice(&self, x: f64) -> i64 {
        (x / self.radius).floor() as i64
    }

    /// True when nothing has been recorded yet.
    pub(crate) fn is_empty(&self) -> bool {
        self.slices.is_empty()
    }

    /// Records the cutting moves of a pass, `points` as placed, the moves
    /// into the indices of `rapids` left out.
    pub(crate) fn add_pass(
        &mut self,
        rotary: &RotaryMapping,
        points: &[CutPoint],
        rapids: &[usize],
    ) {
        let spacing = self.radius / PER_RADIUS;
        if let Some(first) = points.first() {
            self.add(rotary, rotary.to_axis(first.tip, first.a), first.a);
        }
        for (k, w) in points.windows(2).enumerate() {
            let [q, p] = w else { continue };
            if rapids.contains(&(k + 1)) {
                continue;
            }
            let (qa, pa) = (rotary.to_axis(q.tip, q.a), rotary.to_axis(p.tip, p.a));
            // The tip's travel: its chord in the machine, or its arc round
            // the axis where A turns, whichever is longer.
            let chord = (pa.along - qa.along)
                .hypot(pa.across - qa.across)
                .hypot(pa.height - qa.height);
            let arc = (p.a.0 - q.a.0).abs().to_radians()
                * qa.height
                    .abs()
                    .max(pa.height.abs())
                    .hypot(qa.across.abs().max(pa.across.abs()));
            let n = ((chord.max(arc) / spacing).ceil() as usize).clamp(1, MOST_PER_MOVE);
            for j in 1..=n {
                let f = j as f64 / n as f64;
                let at = AxisPosition {
                    along: qa.along + f * (pa.along - qa.along),
                    across: qa.across + f * (pa.across - qa.across),
                    height: qa.height + f * (pa.height - qa.height),
                };
                self.add(rotary, at, Degrees(q.a.0 + f * (p.a.0 - q.a.0)));
            }
        }
    }

    fn add(&mut self, rotary: &RotaryMapping, at: AxisPosition, a: Degrees) {
        let tip = rotary.to_model(at, a);
        let up = rotary.tool_axis(a).get();
        if !(tip.is_finite() && up.x.is_finite()) {
            return;
        }
        let key = self.slice(tip.x);
        self.slices
            .entry(key)
            .or_default()
            .push(Position { tip, up });
    }

    /// The stretches `(enter, leave)` of the ray `origin + t direction`
    /// that lie inside a recorded position's counted cutting part.
    fn covered(&self, origin: Point3, direction: Vec3, out: &mut Vec<(f64, f64)>) {
        out.clear();
        let key = self.slice(origin.x);
        let reach = self.radius + 1e-9;
        for k in key - 1..=key + 1 {
            let Some(positions) = self.slices.get(&k) else {
                continue;
            };
            for p in positions {
                // A ray across the rotary axis stays at one X.
                if (p.tip.x - origin.x).abs() > reach && direction.x.abs() < 1e-12 {
                    continue;
                }
                let w = origin - p.tip;
                // The widest cylinder first: missing it misses them all.
                for &(r, floor) in self.rings.iter().rev() {
                    match cylinder(w, direction, p.up, r, floor, self.top) {
                        Some(s) => out.push(s),
                        None if r >= self.radius => break,
                        None => {}
                    }
                }
            }
        }
    }
}

/// The stretch of `t` for which `w + t d` (relative to a tip) is within
/// `r` of the axis `u` and between heights `floor` and `top` up it.
fn cylinder(w: Vec3, d: Vec3, u: Vec3, r: f64, floor: f64, top: f64) -> Option<(f64, f64)> {
    let (wu, du) = (w.dot(u), d.dot(u));
    // Across the axis: |a t + b|^2 <= r^2.
    let a = d - u * du;
    let b = w - u * wu;
    let (aa, ab, bb) = (a.dot(a), a.dot(b), b.dot(b) - r * r);
    let (mut lo, mut hi) = if aa < 1e-18 {
        if bb > 0.0 {
            return None;
        }
        (f64::NEG_INFINITY, f64::INFINITY)
    } else {
        let disc = ab * ab - aa * bb;
        if disc < 0.0 {
            return None;
        }
        let root = disc.sqrt();
        ((-ab - root) / aa, (-ab + root) / aa)
    };
    // Up the axis: floor <= wu + t du <= top.
    if du.abs() < 1e-18 {
        if wu < floor || wu > top {
            return None;
        }
    } else {
        let (t0, t1) = ((floor - wu) / du, (top - wu) / du);
        lo = lo.max(t0.min(t1));
        hi = hi.min(t0.max(t1));
    }
    (lo < hi).then_some((lo, hi))
}

/// A stock with what [`CutSoFar`] holds taken away.
#[derive(Debug)]
pub(crate) struct LessCut<'a> {
    pub(crate) stock: &'a dyn StockModel,
    pub(crate) cut: &'a CutSoFar,
}

impl StockModel for LessCut<'_> {
    fn contains(&self, point: Point3) -> bool {
        if !self.stock.contains(point) {
            return false;
        }
        // A point is cut when a ray through it is covered there.
        let mut spans = Vec::new();
        self.cut
            .covered(point, Vec3::new(0.0, 0.0, 1.0), &mut spans);
        !spans.iter().any(|&(lo, hi)| lo <= 0.0 && hi >= 0.0)
    }

    fn ray_entry(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<f64> {
        let mut t = self.stock.ray_entry(origin, direction, max_distance)?;
        if self.cut.is_empty() {
            return Some(t);
        }
        let d = direction.get();
        let mut spans = Vec::new();
        self.cut.covered(origin, d, &mut spans);
        // Every step moves on to the end of a covered stretch or to the next
        // entry into the stock, both strictly further along the ray.
        for _ in 0..=spans.len() + 64 {
            let through = spans
                .iter()
                .filter(|&&(lo, hi)| lo <= t && hi > t)
                .map(|&(_, hi)| hi)
                .fold(f64::NEG_INFINITY, f64::max);
            if through > t {
                t = through;
                if t > max_distance {
                    return None;
                }
                continue;
            }
            if self.stock.contains(origin + d * t) {
                return Some(t);
            }
            // Out of the stock here: on to where the ray enters it again.
            let from = origin + d * t;
            let again = self.stock.ray_entry(from, direction, max_distance - t)?;
            if again <= 0.0 {
                return Some(t);
            }
            t += again;
        }
        Some(t)
    }

    fn max_radius(&self) -> Option<f64> {
        self.stock.max_radius()
    }

    fn x_extent(&self) -> Option<(f64, f64)> {
        self.stock.x_extent()
    }

    fn left_by_earlier_operations(&self) -> bool {
        self.stock.left_by_earlier_operations()
    }

    fn top_over_disc(&self, centre: Point3, axis: UnitVec3, radius: f64) -> Option<f64> {
        // The stock's own answer is never below what is left.
        self.stock.top_over_disc(centre, axis, radius)
    }

    fn reach_profile(&self) -> Option<ReachProfile> {
        self.stock.reach_profile()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::stock::AnalyticStock;
    use openchuck_types::tool::{Tool, ToolShape};
    use openchuck_types::units::Millimetres;

    fn ball(diameter: f64) -> RevolvedProfile {
        let tool = Tool {
            shape: ToolShape::BallEnd,
            diameter: Millimetres(diameter),
            flute_length: Millimetres(10.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(diameter),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        };
        tool.profile().unwrap()
    }

    fn stock() -> AnalyticStock {
        AnalyticStock::Cylinder {
            radius: 20.0,
            x_start: -50.0,
            x_end: 50.0,
        }
    }

    fn record(profile: &RevolvedProfile, tips: &[(f64, f64)]) -> CutSoFar {
        // Positions straight up model Z at (x, 0, z).
        let mut cut = CutSoFar::new(profile).unwrap();
        for &(x, z) in tips {
            let key = cut.slice(x);
            cut.slices.entry(key).or_default().push(Position {
                tip: Point3::new(x, 0.0, z),
                up: Vec3::new(0.0, 0.0, 1.0),
            });
        }
        cut
    }

    fn down() -> UnitVec3 {
        UnitVec3::new(Vec3::new(0.0, 0.0, -1.0)).unwrap()
    }

    #[test]
    fn req_op_11_req_op_12_material_begins_just_above_where_the_tool_has_been() {
        // A 6 mm ball whose tip has been at Z 10: down its axis, material
        // begins at the tip, and the count is never below it (a little
        // above, at the innermost cylinder's floor).
        let profile = ball(6.0);
        let cut = record(&profile, &[(0.0, 10.0)]);
        let less = LessCut {
            stock: &stock(),
            cut: &cut,
        };
        let t = less
            .ray_entry(Point3::new(0.0, 0.0, 30.0), down(), 60.0)
            .unwrap();
        let begins = 30.0 - t;
        assert!(begins >= 10.0 - 1e-9, "{begins}");
        assert!(begins < 10.05, "{begins}");
        // 1.5 mm off the axis the ball's surface is 0.402 mm above its tip.
        let t = less
            .ray_entry(Point3::new(1.5, 0.0, 30.0), down(), 60.0)
            .unwrap();
        let begins = 30.0 - t;
        let surface = 10.0 + 3.0 - (9.0_f64 - 2.25).sqrt();
        assert!(begins >= surface - 1e-9, "{begins} vs {surface}");
        assert!(begins < surface + 0.2, "{begins} vs {surface}");
    }

    #[test]
    fn req_op_11_req_op_12_above_the_flutes_and_beyond_the_tool_the_stock_is_whole() {
        // The tip at Z 5 with 10 mm of flute: the stock from 20 down to 15
        // is above the cutting part, so material begins at the stock's top.
        let profile = ball(6.0);
        let cut = record(&profile, &[(0.0, 5.0)]);
        let less = LessCut {
            stock: &stock(),
            cut: &cut,
        };
        let t = less
            .ray_entry(Point3::new(0.0, 0.0, 30.0), down(), 60.0)
            .unwrap();
        assert!((t - 10.0).abs() < 1e-9, "{t}");
        // A ray 3.5 mm along X from the tip is beyond the tool's radius.
        let t = less
            .ray_entry(Point3::new(3.5, 0.0, 30.0), down(), 60.0)
            .unwrap();
        assert!((t - 10.0).abs() < 1e-9, "{t}");
    }

    #[test]
    fn req_op_11_two_positions_side_by_side_leave_their_cusp() {
        // Two tips at Z 10, 1 mm apart along X: halfway between them the
        // material left is the cusp, 3 - sqrt(9 - 0.25) = 0.042 mm high.
        let profile = ball(6.0);
        let cut = record(&profile, &[(0.0, 10.0), (1.0, 10.0)]);
        let less = LessCut {
            stock: &stock(),
            cut: &cut,
        };
        let begins = 30.0
            - less
                .ray_entry(Point3::new(0.5, 0.0, 30.0), down(), 60.0)
                .unwrap();
        let cusp = 10.0 + 3.0 - (9.0_f64 - 0.25).sqrt();
        assert!(begins >= cusp - 1e-9 && begins < cusp + 0.1, "{begins}");
        assert!(!less.contains(Point3::new(0.5, 0.0, 12.0)));
        assert!(less.contains(Point3::new(0.5, 0.0, 9.0)));
    }
}
