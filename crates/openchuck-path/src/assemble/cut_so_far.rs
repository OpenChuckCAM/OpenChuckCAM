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
//!   every cylinder lies within the tool. Neighbouring cylinders differ by
//!   at most a 48th of the tool radius in radius and in height. Against a
//!   line, only the few narrowest cylinders the line comes within and the
//!   widest are tried (leaving one out only counts less as cut). A profile
//!   that is not convex is not counted at all.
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

/// The narrowest cylinders tested against a line, beside the widest.
const NARROWEST: usize = 3;

/// Samples of the profile, per tool radius, from which the stack is chosen.
const PROFILE_SAMPLES: u32 = 4096;

/// Positions sampled per tool radius along a cutting move.
const PER_RADIUS: f64 = 4.0;

/// The most positions sampled along one move.
const MOST_PER_MOVE: usize = 10_000;

/// The most steps along one probe line.
const MOST_STEPS: usize = 4096;

/// One tool position: its tip and the unit direction from the tip up its
/// axis.
#[derive(Debug, Clone, Copy)]
struct Position {
    tip: Point3,
    up: Vec3,
}

/// An arc of angles about the rotary axis, in turns: from `from`, `span`
/// on the way angles grow.
#[derive(Debug, Clone, Copy)]
struct Arc {
    from: f64,
    span: f64,
}

impl Arc {
    /// How far, in turns, `angle` is from the arc; 0 on it.
    fn distance(self, angle: f64) -> f64 {
        let x = (angle - self.from).rem_euclid(1.0);
        if x <= self.span {
            0.0
        } else {
            (x - self.span).min(1.0 - x)
        }
    }
}

/// The tool positions of the passes an operation has cut so far.
///
/// They are found by slices one tool radius wide along the rotary axis
/// (model X): the tool's axis is always across the rotary axis, so a
/// position reaches material only within its radius of its own X. Within a
/// slice, by sectors of angle about the rotary axis: a point within the
/// tool's radius `R` of its axis, where that axis is `ρ` from the rotary
/// axis, is within `asin(R / ρ)` of the axis's own angle. A position whose
/// axis comes within `R` of the rotary axis is in every sector.
#[derive(Debug)]
pub(crate) struct CutSoFar {
    /// `(radius, floor)` of each cylinder, widest last.
    rings: Vec<(f64, f64)>,
    /// The height of the cutting part, the top of every cylinder.
    top: f64,
    radius: f64,
    positions: Vec<Position>,
    /// Indices into `positions`, with the angle of the middle of the
    /// tool's axis and how far from it, in turns, its reach goes, by
    /// `(slice, sector)` of that middle; sector [`EVERY`] holds those that
    /// reach a quarter turn or more.
    index: BTreeMap<(i64, u16), Vec<Filed>>,
    /// The farthest reach of any position in a sector of each slice.
    reach: BTreeMap<i64, f64>,
}

/// A position as filed: its index, the angle of the middle of its axis
/// and its reach either side, in turns.
type Filed = (u32, f64, f64);

/// Sectors in a turn.
const SECTORS: u16 = 72;

/// The sector that stands for all of them.
const EVERY: u16 = u16::MAX;

/// The angle of a point about the rotary axis (model X), in turns from 0
/// to 1.
fn turns(p: Point3) -> f64 {
    p.z.atan2(p.y).rem_euclid(std::f64::consts::TAU) / std::f64::consts::TAU
}

/// The distance of the segment from `a` to `b` from the rotary axis, at
/// its nearest.
fn nearest_to_axis(a: Point3, b: Point3) -> f64 {
    let (dy, dz) = (b.y - a.y, b.z - a.z);
    let len = dy * dy + dz * dz;
    let f = if len < 1e-18 {
        0.0
    } else {
        (-(a.y * dy + a.z * dz) / len).clamp(0.0, 1.0)
    };
    (a.y + f * dy).hypot(a.z + f * dz)
}

/// The arc of angles the segment from `a` to `b` spans, the shorter way
/// round (a segment that keeps off the rotary axis turns less than a half
/// turn about it).
fn arc(a: Point3, b: Point3) -> Arc {
    let (ta, tb) = (turns(a), turns(b));
    let span = (tb - ta).rem_euclid(1.0);
    if span > 0.5 {
        Arc {
            from: tb,
            span: 1.0 - span,
        }
    } else {
        Arc { from: ta, span }
    }
}

fn wrap(sector: i64) -> u16 {
    sector.rem_euclid(i64::from(SECTORS)) as u16
}

impl CutSoFar {
    /// An empty record for `profile`, or `None` where its cutting part
    /// cannot be stood for safely (a profile that is not convex, or one
    /// with no width or height).
    pub(crate) fn new(profile: &RevolvedProfile) -> Option<Self> {
        let radius = profile.cutting_radius();
        let top = profile.top();
        if !profile.is_convex()
            || !(radius.is_finite() && radius > 0.0)
            || top.is_nan()
            || top <= 0.0
        {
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
            positions: Vec::new(),
            index: BTreeMap::new(),
            reach: BTreeMap::new(),
        })
    }

    fn slice(&self, x: f64) -> i64 {
        (x / self.radius).floor() as i64
    }

    /// True when nothing has been recorded yet.
    pub(crate) fn is_empty(&self) -> bool {
        self.positions.is_empty()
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
        self.insert(Position { tip, up });
    }

    fn insert(&mut self, p: Position) {
        let Ok(i) = u32::try_from(self.positions.len()) else {
            return;
        };
        let key = self.slice(p.tip.x);
        let end = p.tip + p.up * self.top;
        let rho = nearest_to_axis(p.tip, end);
        let along = arc(p.tip, end);
        let middle = (along.from + 0.5 * along.span).rem_euclid(1.0);
        let reach = if rho > self.radius * (1.0 + 1e-9) {
            0.5 * along.span + (self.radius / rho).asin() / std::f64::consts::TAU
        } else {
            1.0
        };
        if reach < 0.25 {
            let sector = wrap((middle * f64::from(SECTORS)).floor() as i64);
            self.index
                .entry((key, sector))
                .or_default()
                .push((i, middle, reach));
            let most = self.reach.entry(key).or_insert(0.0);
            *most = most.max(reach);
        } else {
            self.index
                .entry((key, EVERY))
                .or_default()
                .push((i, middle, reach));
        }
        self.positions.push(p);
    }

    /// The stretches `(enter, leave)` of the ray `origin + t direction`
    /// that lie inside a recorded position's counted cutting part, found
    /// among the positions that can reach the ray between `t0` and `t1`.
    /// A stretch may run on beyond them; it is whole.
    fn covered(
        &self,
        origin: Point3,
        direction: Vec3,
        (t0, t1): (f64, f64),
        out: &mut Vec<(f64, f64)>,
    ) {
        out.clear();
        let key = self.slice(origin.x);
        let reach = self.radius + 1e-9;
        let (a, b) = (origin + direction * t0, origin + direction * t1);
        // A ray across the rotary axis stays at one X: it is found by
        // angle. Any other ray, or one near the axis, looks at every sector.
        let across = direction.x.abs() < 1e-12;
        let ray = (across && nearest_to_axis(a, b) > 1e-9).then(|| arc(a, b));
        let n = f64::from(SECTORS);
        for k in key - 1..=key + 1 {
            let lists: Vec<&Vec<Filed>> = match ray {
                Some(ray) => {
                    let most = self.reach.get(&k).copied().unwrap_or(0.0);
                    let lo = ((ray.from - most) * n).floor() as i64;
                    let hi = ((ray.from + ray.span + most) * n).floor() as i64;
                    let every = self.index.get(&(k, EVERY));
                    if hi - lo + 1 >= i64::from(SECTORS) {
                        self.index
                            .range((k, 0)..=(k, EVERY))
                            .map(|(_, v)| v)
                            .collect()
                    } else {
                        (lo..=hi)
                            .filter_map(|s| self.index.get(&(k, wrap(s))))
                            .chain(every)
                            .collect()
                    }
                }
                None => self
                    .index
                    .range((k, 0)..=(k, EVERY))
                    .map(|(_, v)| v)
                    .collect(),
            };
            for &(i, middle, spread) in lists.into_iter().flatten() {
                if let Some(ray) = ray
                    && ray.distance(middle) > spread + 1e-12
                {
                    continue;
                }
                let Some(p) = self.positions.get(i as usize) else {
                    continue;
                };
                if across && (p.tip.x - origin.x).abs() > reach {
                    continue;
                }
                let w = origin - p.tip;
                // The cylinders the ray comes within in the window: those no
                // narrower than its nearest distance to the tool's axis there.
                // Of those, the few narrowest, where the floor is lowest,
                // and the widest, which reaches highest up the tool, are
                // tested: leaving one out only counts less as cut.
                // Its distance from the tool's axis at its nearest within
                // the window looked at, `|a t + b|`.
                let ax = direction - p.up * direction.dot(p.up);
                let bx = w - p.up * w.dot(p.up);
                let aa = ax.dot(ax);
                let at = if aa < 1e-18 {
                    t0
                } else {
                    (-ax.dot(bx) / aa).clamp(t0, t1)
                };
                let nearest = (ax * at + bx).length();
                let first = self.rings.partition_point(|&(r, _)| r < nearest);
                let last = self.rings.len().saturating_sub(1);
                let tested = (first..(first + NARROWEST).min(self.rings.len()))
                    .chain((first + NARROWEST <= last).then_some(last));
                for k in tested {
                    let Some(&(r, floor)) = self.rings.get(k) else {
                        continue;
                    };
                    if let Some(s) = cylinder(w, direction, p.up, r, floor, self.top) {
                        out.push(s);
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
    stock: &'a dyn StockModel,
    cut: &'a CutSoFar,
}

impl<'a> LessCut<'a> {
    pub(crate) fn new(stock: &'a dyn StockModel, cut: &'a CutSoFar) -> Self {
        Self { stock, cut }
    }
}

impl StockModel for LessCut<'_> {
    fn contains(&self, point: Point3) -> bool {
        if !self.stock.contains(point) {
            return false;
        }
        // A point is cut when a ray through it is covered there.
        let mut spans = Vec::new();
        self.cut
            .covered(point, Vec3::new(0.0, 0.0, 1.0), (0.0, 0.0), &mut spans);
        !spans.iter().any(|&(lo, hi)| lo <= 0.0 && hi >= 0.0)
    }

    fn ray_entry(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<f64> {
        if self.cut.is_empty() {
            return self.stock.ray_entry(origin, direction, max_distance);
        }
        self.entry(origin, direction, max_distance)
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

impl LessCut<'_> {
    /// [`StockModel::ray_entry`] past what the record holds.
    fn entry(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<f64> {
        let mut t = self.stock.ray_entry(origin, direction, max_distance)?;
        let d = direction.get();
        let window = self.cut.radius;
        let mut spans = Vec::new();
        let mut until = f64::NEG_INFINITY;
        // Every step moves on to the end of a covered stretch or to the next
        // entry into the stock, both strictly further along the ray; the
        // stretches are looked up a window of one tool radius at a time.
        for _ in 0..MOST_STEPS {
            if t >= until {
                until = (t + window).min(max_distance);
                self.cut.covered(origin, d, (t, until), &mut spans);
            }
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
        // Material is taken to begin where the count stopped: never below
        // where it does.
        Some(t)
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
            cut.insert(Position {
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
        let stock = stock();
        let less = LessCut::new(&stock, &cut);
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
        let stock = stock();
        let less = LessCut::new(&stock, &cut);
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
        let stock = stock();
        let less = LessCut::new(&stock, &cut);
        let begins = 30.0
            - less
                .ray_entry(Point3::new(0.5, 0.0, 30.0), down(), 60.0)
                .unwrap();
        let cusp = 10.0 + 3.0 - (9.0_f64 - 0.25).sqrt();
        assert!(begins >= cusp - 1e-9 && begins < cusp + 0.1, "{begins}");
        assert!(!less.contains(Point3::new(0.5, 0.0, 12.0)));
        assert!(less.contains(Point3::new(0.5, 0.0, 9.0)));
        assert!(
            !less.contains(Point3::new(0.5, 0.0, 25.0)),
            "outside the stock"
        );
        // What bounds the stock from outside is the stock's own: what is
        // left is never more.
        assert_eq!(less.max_radius(), stock.max_radius());
        assert_eq!(less.x_extent(), stock.x_extent());
        assert_eq!(less.reach_profile(), stock.reach_profile());
        assert!(!less.left_by_earlier_operations());
        let up = UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap();
        assert_eq!(
            less.top_over_disc(Point3::new(0.5, 0.0, 0.0), up, 1.0),
            stock.top_over_disc(Point3::new(0.5, 0.0, 0.0), up, 1.0)
        );
    }

    /// A small deterministic generator for the test below.
    fn next(seed: &mut u64) -> f64 {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (*seed >> 11) as f64 / (1_u64 << 53) as f64
    }

    #[test]
    fn req_op_12_material_is_never_found_below_where_it_begins() {
        // Random ball positions round the rotary axis, tool axes radial as
        // the machine holds them, some with the tip nearer the axis than the
        // tool's radius, and random lines down across the axis, some leaning
        // along it: where the record says material begins is never below
        // where it truly begins, found by stepping each line through the
        // true balls.
        let r = 1.5;
        let tool = Tool {
            shape: ToolShape::BallEnd,
            diameter: Millimetres(2.0 * r),
            flute_length: Millimetres(8.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(2.0 * r),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        };
        let profile = tool.profile().unwrap();
        let radial = |a: f64| Vec3::new(0.0, a.cos(), a.sin());
        let mut seed = 7_u64;
        let mut cut = CutSoFar::new(&profile).unwrap();
        let mut tips = Vec::new();
        for _ in 0..400 {
            let a = next(&mut seed) * 0.6;
            let rho = 0.5 + 8.5 * next(&mut seed);
            let x = -4.0 + 8.0 * next(&mut seed);
            let up = radial(a);
            let tip = Point3::new(x, 0.0, 0.0) + up * rho;
            cut.insert(Position { tip, up });
            tips.push((tip, up));
        }
        let stock = AnalyticStock::Cylinder {
            radius: 12.0,
            x_start: -20.0,
            x_end: 20.0,
        };
        let less = LessCut::new(&stock, &cut);
        let inside = |q: Point3| {
            tips.iter().any(|&(tip, up)| {
                let w = q - tip;
                let h = w.dot(up);
                let d = (w - up * h).length();
                d <= r && h <= 8.0 && h >= r - (r * r - d * d).max(0.0).sqrt()
            })
        };
        let mut lowered = 0;
        for k in 0..300 {
            let b = next(&mut seed) * 0.6;
            let across = -2.0 + 4.0 * next(&mut seed);
            let x = -4.0 + 8.0 * next(&mut seed);
            let out = radial(b);
            let side = Vec3::new(0.0, -b.sin(), b.cos());
            let origin = Point3::new(x, 0.0, 0.0) + out * 20.0 + side * across;
            let lean = if k % 5 == 0 { 0.2 } else { 0.0 };
            let down = UnitVec3::new(Vec3::new(lean, 0.0, 0.0) - out).unwrap();
            let found = less.ray_entry(origin, down, 40.0).unwrap();
            let mut truth = stock.ray_entry(origin, down, 40.0).unwrap();
            while truth < 40.0 && inside(origin + down.get() * truth) {
                truth += 0.001;
            }
            assert!(found <= truth + 1e-6, "found {found}, truly {truth}");
            if found > stock.ray_entry(origin, down, 40.0).unwrap() + 0.5 {
                lowered += 1;
            }
        }
        assert!(lowered > 30, "only {lowered} lines found cut material");
    }
}
