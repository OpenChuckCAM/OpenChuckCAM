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
//!   tool radius apart, in the machine's coordinates, as the move is posted,
//!   except that one move is given at most `MOST_PER_MOVE` (10,000) samples,
//!   which takes precedence on a very long move with a small tool (a 0.2 mm
//!   tool, a move over 250 mm): its samples are then wider apart. What the
//!   tool sweeps between two samples is not counted, so a wider spacing
//!   only counts less as cut and a ramp can only start higher than needed.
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
//!
//! What is left is not convex: a stripe of stock between two cuts can be
//! thinner than the lines a ramp's start is probed with. [`LessCut`] so
//! also gives the highest material left over a disc across the tool axis
//! ([`StockModel::top_over_disc`]), which the probe bounds the entry with
//! as it does for stock earlier operations left. The disc is read in square
//! cells: a cell counts as cut down to a height only where the whole column
//! of it, from there up to the stock's top, lies inside one counted cylinder
//! of one position, so no material is missed, however thin.

use std::collections::BTreeMap;
use std::sync::Mutex;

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

/// The most positions sampled along one move. It bounds the record's size
/// and takes precedence over [`PER_RADIUS`]: on a move longer than
/// `MOST_PER_MOVE` quarter radii the spacing is wider, which counts less
/// as cut and so is safe (decision 0750).
const MOST_PER_MOVE: usize = 10_000;

/// The most steps along one probe line.
const MOST_STEPS: usize = 4096;

/// Cells across the tool's diameter in the grid a disc's top is read on.
const CELLS: usize = 16;

/// The least cosine between a position's tool axis and a disc's axis for
/// the position to count in the disc's cells: one leaning further holds
/// little of a column.
const LEAST_COSINE: f64 = 0.5;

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
    /// The nearest and farthest from the rotary axis that the counted
    /// cutting part of any position in each `(slice, sector)` of
    /// [`CutSoFar::index`] comes, so a query looks past those that cannot
    /// meet its window.
    bounds: BTreeMap<(i64, u16), (f64, f64)>,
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

/// Pushes the points of `profile` strictly between `from` and `to`, at radii
/// that halve the interval, until no two neighbours differ in height by
/// more than `step`. The profile does not fall outwards, so only the
/// heights need splitting; the radius never needs more than the halves.
fn subdivide(
    profile: &RevolvedProfile,
    from: (f64, f64),
    to: (f64, f64),
    step: f64,
    out: &mut Vec<(f64, f64)>,
) -> Option<()> {
    /// Halvings of one sample interval, far below any rounding of the radius.
    const DEPTH: u32 = 40;
    fn go(
        profile: &RevolvedProfile,
        from: (f64, f64),
        to: (f64, f64),
        step: f64,
        depth: u32,
        out: &mut Vec<(f64, f64)>,
    ) -> Option<()> {
        if to.1 - from.1 <= step || depth == 0 {
            return Some(());
        }
        let r = 0.5 * (from.0 + to.0);
        let mid = (r, profile.height_at(r)?);
        go(profile, from, mid, step, depth - 1, out)?;
        out.push(mid);
        go(profile, mid, to, step, depth - 1, out)
    }
    go(profile, from, to, step, DEPTH, out)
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
        let mut samples: Vec<(f64, f64)> = Vec::new();
        for i in 1..=PROFILE_SAMPLES {
            let r = radius * f64::from(i) / f64::from(PROFILE_SAMPLES);
            let next = (r, profile.height_at(r)?);
            // Near the rim of a ball the profile is almost vertical: two
            // neighbouring samples can differ in height by more than a step
            // (issue #1269), so that interval is subdivided.
            subdivide(profile, previous, next, step, &mut samples)?;
            samples.push(next);
            previous = next;
        }
        let origin = (0.0, profile.height_at(0.0)?);
        let mut previous = origin;
        for (r, floor) in samples {
            // The height of a convex profile never falls outwards; a floor
            // that did would not be within the tool.
            if floor < previous.1 - 1e-9 {
                return None;
            }
            // A cylinder that reaches the top has no height, nor has any
            // wider one (a cone full height at its rim): the narrower ones
            // are kept.
            if floor >= top {
                break;
            }
            // The first ring is measured from the origin, not from the
            // previous sample, so a steep start cannot hide a tall first step.
            let (r0, f0) = last.unwrap_or(origin);
            if r - r0 >= step || floor - f0 >= step {
                // Taken at the sample before the step is passed, so the
                // step holds.
                let at = if previous.0 <= r0 {
                    (r, floor)
                } else {
                    previous
                };
                rings.push(at);
                last = Some(at);
            }
            previous = (r, floor);
        }
        // The widest sample with height is always taken.
        if previous.0 > 0.0 && last != Some(previous) {
            rings.push(previous);
        }
        if rings.is_empty() {
            return None;
        }
        Some(Self {
            rings,
            top,
            radius,
            positions: Vec::new(),
            index: BTreeMap::new(),
            reach: BTreeMap::new(),
            bounds: BTreeMap::new(),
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
        // The counted part lies within the radius of the segment of the
        // tool's axis from its tip to the top of the cutting part.
        let near = (rho - self.radius).max(0.0);
        let far = p.tip.y.hypot(p.tip.z).max(end.y.hypot(end.z)) + self.radius;
        let sector = if reach < 0.25 {
            let sector = wrap((middle * f64::from(SECTORS)).floor() as i64);
            let most = self.reach.entry(key).or_insert(0.0);
            *most = most.max(reach);
            sector
        } else {
            EVERY
        };
        self.index
            .entry((key, sector))
            .or_default()
            .push((i, middle, reach));
        let b = self.bounds.entry((key, sector)).or_insert((near, far));
        *b = (b.0.min(near), b.1.max(far));
        self.positions.push(p);
    }

    /// For each square cell of `grid`, the lowest height up `grid.axis`
    /// from which its whole column up to `top` lies inside one
    /// counted cylinder of one position; the cell's top where none holds
    /// it. Each column, a convex prism, lies inside a cylinder when its
    /// eight corners do.
    fn certify(&self, grid: &Plane, top: f64) -> Vec<f64> {
        let n = grid.cells;
        let mut heights = vec![top; n * n];
        let size = 2.0 * grid.half / n as f64;
        let w = grid.axis;
        let reach = grid.half + self.radius;
        let (lo, hi) = (
            self.slice(grid.centre.x - reach),
            self.slice(grid.centre.x + reach),
        );
        // The columns run up `w` to `top`, from no lower than a cutting part
        // leaning as far as counts can hold, and their corners are at most
        // `half * sqrt 2` across from the centre's line: the positions that
        // can hold any of them are found by angle, as for a ray.
        let (a, b) = (
            grid.centre + w * (top - self.top / LEAST_COSINE),
            grid.centre + w * top,
        );
        let across = grid.half * std::f64::consts::SQRT_2;
        let near = nearest_to_axis(a, b);
        let query = (near > across * (1.0 + 1e-9))
            .then(|| (arc(a, b), (across / near).asin() / std::f64::consts::TAU));
        let sectors = f64::from(SECTORS);
        let mut lists: Vec<&Vec<Filed>> = Vec::new();
        for k in lo..=hi {
            let all = || self.index.range((k, 0)..=(k, EVERY)).map(|(_, v)| v);
            match query {
                Some((ray, extra)) => {
                    let most = self.reach.get(&k).copied().unwrap_or(0.0) + extra;
                    let first = ((ray.from - most) * sectors).floor() as i64;
                    let last = ((ray.from + ray.span + most) * sectors).floor() as i64;
                    if last - first + 1 >= i64::from(SECTORS) {
                        lists.extend(all());
                    } else {
                        lists.extend(
                            (first..=last)
                                .filter_map(|s| self.index.get(&(k, wrap(s))))
                                .chain(self.index.get(&(k, EVERY))),
                        );
                    }
                }
                None => lists.extend(all()),
            }
        }
        // The lowest floor of the stack: no column a position holds starts
        // lower up its axis.
        let floor = self.rings.first().map_or(0.0, |&(_, f)| f);
        let mut candidates = Vec::new();
        for list in lists {
            for &(i, middle, spread) in list {
                if let Some((ray, extra)) = query
                    && ray.distance(middle) > spread + extra + 1e-12
                {
                    continue;
                }
                let Some(p) = self.positions.get(i as usize) else {
                    continue;
                };
                let wu = w.dot(p.up);
                if wu < LEAST_COSINE {
                    continue;
                }
                let d = grid.centre - p.tip;
                // Where the tool's axis crosses the columns' top: a corner
                // there is within the radius of the axis only within
                // `radius / wu` of it across the columns, and the cutting
                // part must reach that high.
                let t = (top + d.dot(w)) / wu;
                if t > self.top {
                    continue;
                }
                let cross = p.tip + p.up * t - grid.centre;
                let (pa, pb) = (cross.dot(grid.e1), cross.dot(grid.e2));
                let spread = self.radius / wu;
                let cell = |v: f64| ((v + grid.half) / size).floor();
                let range = |p: f64| {
                    let a = cell(p - spread).max(0.0) as usize;
                    let b = cell(p + spread).min(n as f64 - 1.0);
                    (a, if b < 0.0 { None } else { Some(b as usize) })
                };
                let ((ia, Some(ib)), (ja, Some(jb))) = (range(pa), range(pb)) else {
                    continue;
                };
                // No column this position holds starts lower than this: a
                // corner is at most `across` from the centre's line, which
                // lifts it at most `across * sqrt(1 - wu^2)` up the tool.
                let lift = across * (1.0 - wu * wu).max(0.0).sqrt();
                let bound = (floor - d.dot(p.up) - lift) / wu;
                if bound >= top {
                    continue;
                }
                candidates.push((bound, i, p, wu, d, (ia, ib), (ja, jb)));
            }
        }
        // The positions that can hold columns lowest are tried first, so
        // those that cannot better a cell are passed over at once; the
        // order is by index where bounds are equal (GC-07).
        candidates.sort_by(|x, y| x.0.total_cmp(&y.0).then(x.1.cmp(&y.1)));
        for (bound, _, p, wu, d, (ia, ib), (ja, jb)) in candidates {
            for ci in ia..=ib {
                for cj in ja..=jb {
                    let k = ci * n + cj;
                    let Some(&now) = heights.get(k) else {
                        continue;
                    };
                    if bound >= now {
                        continue;
                    }
                    let a0 = -grid.half + ci as f64 * size;
                    let b0 = -grid.half + cj as f64 * size;
                    let corners = [
                        (a0, b0),
                        (a0 + size, b0),
                        (a0, b0 + size),
                        (a0 + size, b0 + size),
                    ]
                    .map(|(a, b)| d + grid.e1 * a + grid.e2 * b);
                    if let Some(h) = self.lowest(&corners, w, p.up, wu, top, now)
                        && let Some(slot) = heights.get_mut(k)
                    {
                        *slot = h;
                    }
                }
            }
        }
        heights
    }

    /// The lowest height `h` below `below` such that the prism over the
    /// `corners` (relative to the tip, at height 0 up `w`) from `h` to `top`
    /// lies inside one counted cylinder about `u`, `wu` being `w . u`.
    fn lowest(
        &self,
        corners: &[Vec3; 4],
        w: Vec3,
        u: Vec3,
        wu: f64,
        top: f64,
        below: f64,
    ) -> Option<f64> {
        let radial = |v: Vec3| {
            let h = v.dot(u);
            (v.dot(v) - h * h).max(0.0).sqrt()
        };
        let mut at_top = 0.0_f64;
        for &c in corners {
            let v = c + w * top;
            if v.dot(u) > self.top {
                return None;
            }
            at_top = at_top.max(radial(v));
        }
        let first = self.rings.partition_point(|&(r, _)| r < at_top);
        let last = self.rings.len().saturating_sub(1);
        let tried = (first..(first + NARROWEST).min(self.rings.len()))
            .chain((first + NARROWEST <= last).then_some(last));
        for k in tried {
            let &(r, floor) = self.rings.get(k)?;
            // Up the axis: every corner at `h` is no lower than the floor.
            let h = corners
                .iter()
                .map(|&c| (floor - c.dot(u)) / wu)
                .fold(f64::NEG_INFINITY, f64::max);
            if !(h < below && h < top) {
                // A wider cylinder's floor is no lower.
                return None;
            }
            // Across it: the distance from the axis along a column is
            // convex, so the two ends bound it.
            if corners.iter().all(|&c| radial(c + w * h) <= r) {
                return Some(h);
            }
        }
        None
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
        // How near to and far from the rotary axis the window comes: a
        // bucket whose positions all keep outside that is passed over.
        let (near, far) = (
            nearest_to_axis(a, b) - 1e-9,
            a.y.hypot(a.z).max(b.y.hypot(b.z)) + 1e-9,
        );
        let meets = |k: &(i64, u16)| {
            self.bounds
                .get(k)
                .is_some_and(|&(lo, hi)| lo <= far && hi >= near)
        };
        let n = f64::from(SECTORS);
        for k in key - 1..=key + 1 {
            let all = || {
                self.index
                    .range((k, 0)..=(k, EVERY))
                    .filter(|(key, _)| meets(key))
                    .map(|(_, v)| v)
                    .collect()
            };
            let lists: Vec<&Vec<Filed>> = match ray {
                Some(ray) => {
                    let most = self.reach.get(&k).copied().unwrap_or(0.0);
                    let lo = ((ray.from - most) * n).floor() as i64;
                    let hi = ((ray.from + ray.span + most) * n).floor() as i64;
                    if hi - lo + 1 >= i64::from(SECTORS) {
                        all()
                    } else {
                        (lo..=hi)
                            .map(|s| (k, wrap(s)))
                            .chain(std::iter::once((k, EVERY)))
                            .filter(|key| meets(key))
                            .filter_map(|key| self.index.get(&key))
                            .collect()
                    }
                }
                None => all(),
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

/// A square grid of cells across `axis` about `centre`, `half` from it to
/// each side, in the directions `e1` (the rotary axis) and `e2`.
#[derive(Debug, Clone, Copy)]
struct Plane {
    centre: Point3,
    axis: Vec3,
    e1: Vec3,
    e2: Vec3,
    half: f64,
    cells: usize,
}

/// The heights of the cells of a disc's grid, read once for each centre
/// and axis: a probe reads several discs about the same axis.
#[derive(Debug)]
struct Read {
    key: [u64; 6],
    half: f64,
    heights: Vec<f64>,
}

/// A stock with what [`CutSoFar`] holds taken away.
#[derive(Debug)]
pub(crate) struct LessCut<'a> {
    stock: &'a dyn StockModel,
    cut: &'a CutSoFar,
    last: Mutex<Option<Read>>,
    /// While a probe is read ([`LessCut::probe`]), the nearest the stock
    /// itself is met along its lines so far.
    own: Mutex<Option<Option<f64>>>,
}

impl<'a> LessCut<'a> {
    pub(crate) fn new(stock: &'a dyn StockModel, cut: &'a CutSoFar) -> Self {
        Self {
            stock,
            cut,
            last: Mutex::new(None),
            own: Mutex::new(None),
        }
    }

    /// Reads `lines` and also gives the nearest the stock itself is met
    /// along the lines it casts, as [`StockModel::ray_entry`] on the stock
    /// alone would: whether the record lowered what they find, with no
    /// second probe.
    pub(crate) fn probe<T>(&self, lines: impl FnOnce() -> T) -> (T, Option<f64>) {
        if let Ok(mut own) = self.own.lock() {
            *own = Some(None);
        }
        let found = lines();
        let own = self
            .own
            .lock()
            .ok()
            .and_then(|mut own| own.take())
            .flatten();
        (found, own)
    }

    /// How far from its axis a probe of the tool `profile` reads the tops
    /// over discs where a wall beside it is not to count.
    ///
    /// A cell of the disc's grid counts as cut only where all of it is
    /// inside one recorded position, so over a slot of the tool's own width
    /// the cells the tool's edge crosses never do, nor does what the edge
    /// draws in by between two positions along a move: the discs stop short
    /// of both. Where the profile is steeper than 45 degrees over a cell, as
    /// near the rim of a ball end, a cell reads the slot's own wall higher
    /// than it is wide, and the tool meets what is there with its side: the
    /// discs stop where that begins. A tool that is that steep from its tip,
    /// as an engraving cutter, keeps the whole reach, which only starts a
    /// ramp higher.
    pub(crate) fn under_reach(&self, profile: &RevolvedProfile) -> f64 {
        const STEPS: u32 = 64;
        let radius = self.cut.radius;
        let half = radius + self.stock.top_over_disc_margin().max(0.0);
        let cell = 2.0 * half / CELLS as f64 * std::f64::consts::SQRT_2;
        let along = 0.5 / PER_RADIUS;
        let edge = (radius * (1.0 - along * along).sqrt() - cell).max(0.0);
        (0..=STEPS)
            .map(|k| edge * f64::from(k) / f64::from(STEPS))
            .take_while(|&r| {
                let rise = |r: f64| profile.height_at(r.min(radius)).unwrap_or(f64::INFINITY);
                rise(r + cell) - rise(r) <= cell
            })
            .last()
            .unwrap_or(edge)
    }

    /// The stock before what the record holds is taken away.
    pub(crate) fn under(&self) -> &'a dyn StockModel {
        self.stock
    }

    /// A height up `grid.axis` from its centre that no material of the
    /// stock stands above over the grid's disc: the stock's own top over it
    /// where it gives one; otherwise from how far the stock reaches from the
    /// rotary axis. Lines cast into the stock bound nothing between them, so
    /// they are not used. `None` when the stock gives neither, and then the
    /// record lowers no top.
    fn top(&self, grid: &Plane) -> Option<f64> {
        if let Some(top) = self
            .stock
            .top_over_disc(grid.centre, unit(grid.axis)?, self.cut.radius)
            .filter(|t| t.is_finite())
        {
            return Some(top);
        }
        // Every point of the stock is within `outer` of the rotary axis, so
        // no higher up an axis across it than `outer` times the axis's part
        // across.
        let outer = self.stock.max_radius().filter(|r| r.is_finite())?;
        let w = grid.axis;
        if w.x.abs() > 1e-9 {
            return None;
        }
        let top = outer.abs() * w.y.hypot(w.z) - (grid.centre - Point3::ORIGIN).dot(w);
        top.is_finite().then_some(top)
    }

    /// The heights of the cells of the grid about `centre` across `axis`,
    /// read once for each centre and axis.
    fn heights(&self, centre: Point3, axis: Vec3) -> Option<(f64, Vec<f64>)> {
        let key = key(centre, axis);
        if let Ok(last) = self.last.lock()
            && let Some(read) = last.as_ref()
            && read.key == key
        {
            return Some((read.half, read.heights.clone()));
        }
        let e1 = Vec3::new(1.0, 0.0, 0.0);
        let e2 = axis.cross(e1);
        let e2 = e2 * (1.0 / e2.length());
        let half = self.cut.radius + self.stock.top_over_disc_margin().max(0.0);
        let grid = Plane {
            centre,
            axis,
            e1,
            e2,
            half,
            cells: CELLS,
        };
        let top = self.top(&grid)?;
        let heights = self.cut.certify(&grid, top);
        if let Ok(mut last) = self.last.lock() {
            *last = Some(Read {
                key,
                half,
                heights: heights.clone(),
            });
        }
        Some((half, heights))
    }

    /// [`StockModel::top_over_disc`] with what the record holds taken
    /// away: the highest of the cells the disc (widened by the stock's
    /// margin) reaches, and never above the stock's own answer.
    fn top_left(&self, centre: Point3, axis: UnitVec3, radius: f64) -> Option<f64> {
        let own = self.stock.top_over_disc(centre, axis, radius);
        let w = axis.get();
        let reach = radius + self.stock.top_over_disc_margin().max(0.0);
        // The grid is for discs across a tool axis (across the rotary
        // axis), no wider than the tool.
        if self.cut.is_empty()
            || !(centre.is_finite() && w.is_finite() && reach.is_finite())
            || w.x.abs() > 1e-9
            || radius < 0.0
            || reach > self.cut.radius + self.stock.top_over_disc_margin().max(0.0) + 1e-9
        {
            return own;
        }
        let (half, heights) = self.heights(centre, w)?;
        let n = CELLS;
        let size = 2.0 * half / n as f64;
        // The nearest a cell's square comes to the disc's centre.
        let near = |i: usize| {
            let (a, b) = (-half + i as f64 * size, -half + (i + 1) as f64 * size);
            if a > 0.0 {
                a
            } else if b < 0.0 {
                -b
            } else {
                0.0
            }
        };
        let mut top = f64::NEG_INFINITY;
        for i in 0..n {
            for j in 0..n {
                if near(i).hypot(near(j)) <= reach
                    && let Some(&h) = heights.get(i * n + j)
                {
                    top = top.max(h);
                }
            }
        }
        Some(own.map_or(top, |o| o.min(top)))
    }
}

/// A centre and axis, bit for bit, to find a reading by.
fn key(centre: Point3, axis: Vec3) -> [u64; 6] {
    [centre.x, centre.y, centre.z, axis.x, axis.y, axis.z].map(f64::to_bits)
}

fn unit(v: Vec3) -> Option<UnitVec3> {
    UnitVec3::new(v).ok()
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
        let first = self.stock.ray_entry(origin, direction, max_distance);
        if let Some(t) = first
            && let Ok(mut own) = self.own.lock()
            && let Some(nearest) = own.as_mut()
        {
            *nearest = Some(nearest.map_or(t, |n| n.min(t)));
        }
        if self.cut.is_empty() {
            return first;
        }
        self.entry(first?, origin, direction, max_distance)
    }

    fn max_radius(&self) -> Option<f64> {
        self.stock.max_radius()
    }

    fn x_extent(&self) -> Option<(f64, f64)> {
        self.stock.x_extent()
    }

    fn left_by_earlier_operations(&self) -> bool {
        // What is left is not convex, as stock earlier operations left is
        // not: a probe also bounds it from the tops over discs.
        true
    }

    fn top_over_disc(&self, centre: Point3, axis: UnitVec3, radius: f64) -> Option<f64> {
        self.top_left(centre, axis, radius)
    }

    fn top_over_disc_margin(&self) -> f64 {
        self.stock.top_over_disc_margin()
    }

    fn reach_profile(&self) -> Option<ReachProfile> {
        self.stock.reach_profile()
    }
}

impl LessCut<'_> {
    /// [`StockModel::ray_entry`] past what the record holds, from `first`,
    /// where the line enters the stock itself.
    fn entry(
        &self,
        first: f64,
        origin: Point3,
        direction: UnitVec3,
        max_distance: f64,
    ) -> Option<f64> {
        let mut t = first;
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

/// A stock for tests: a slab 40 mm square up model Z to `slab`, and a
/// column 0.1 mm square about `(column.0, column.1)` up to `column.2`.
#[cfg(test)]
#[derive(Debug)]
pub(crate) struct Pillar {
    pub(crate) slab: f64,
    pub(crate) column: (f64, f64, f64),
    /// What [`StockModel::max_radius`] gives.
    pub(crate) outer: Option<f64>,
    /// Whether it gives its tops over discs, as stock earlier operations
    /// left does.
    pub(crate) discs: bool,
}

#[cfg(test)]
impl Pillar {
    /// The height of the material over `(x, y)`, if any.
    fn over(&self, x: f64, y: f64) -> Option<f64> {
        let (cx, cy, ct) = self.column;
        let slab = (x.abs() <= 20.0 && y.abs() <= 20.0).then_some(self.slab);
        let column = ((x - cx).abs() <= 0.05 && (y - cy).abs() <= 0.05).then_some(ct);
        match (slab, column) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        }
    }
}

#[cfg(test)]
impl StockModel for Pillar {
    fn contains(&self, p: Point3) -> bool {
        p.z >= -20.0 && self.over(p.x, p.y).is_some_and(|h| p.z <= h)
    }

    fn ray_entry(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<f64> {
        let d = direction.get();
        if d.x.abs() < 1e-12 && d.y.abs() < 1e-12 && d.z < 0.0 {
            let h = self.over(origin.x, origin.y)?;
            let t = (origin.z - h).max(0.0);
            return (t <= max_distance && origin.z >= -20.0).then_some(t);
        }
        // Any other line is walked, a hundredth at a time.
        let mut t = 0.0;
        while t <= max_distance {
            if self.contains(origin + d * t) {
                return Some(t);
            }
            t += 0.01;
        }
        None
    }

    fn max_radius(&self) -> Option<f64> {
        self.outer
    }

    fn left_by_earlier_operations(&self) -> bool {
        self.discs
    }

    fn top_over_disc(&self, centre: Point3, axis: UnitVec3, radius: f64) -> Option<f64> {
        if !self.discs {
            return None;
        }
        assert!(axis.get().z > 1.0 - 1e-12, "discs across model Z only");
        let (cx, cy, ct) = self.column;
        let near = (cx - centre.x).abs().max(0.0) - 0.05;
        let far = (cy - centre.y).abs().max(0.0) - 0.05;
        let top = if near.max(0.0).hypot(far.max(0.0)) <= radius {
            self.slab.max(ct)
        } else {
            self.slab
        };
        Some(top - centre.z)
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
    fn req_op_12_lines_cast_into_a_stock_with_no_disc_tops_bound_nothing_between_them() {
        // Three positions of a 6 mm ball, tips at Z 0 a millimetre apart,
        // cut through Z 10, the top of the slab. A 0.1 mm column between
        // the lines a probe would cast stands to Z 10.05, above the cutting
        // part: a stock that gives no tops over discs is bounded from how
        // far it reaches from the rotary axis, never from those lines.
        let profile = ball(6.0);
        let cut = record(&profile, &[(-1.0, 0.0), (0.0, 0.0), (1.0, 0.0)]);
        let up = UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap();
        let stock = Pillar {
            slab: 10.0,
            column: (0.35, 0.35, 10.05),
            outer: Some(40.0),
            discs: false,
        };
        let less = LessCut::new(&stock, &cut);
        let top = less.top_over_disc(Point3::ORIGIN, up, 3.0).unwrap();
        assert!(top >= 10.05, "the column is still there: {top}");
        // With no bound at all, nothing is lowered.
        let stock = Pillar {
            outer: None,
            ..stock
        };
        let less = LessCut::new(&stock, &cut);
        assert_eq!(less.top_over_disc(Point3::ORIGIN, up, 3.0), None);
    }

    #[test]
    fn req_op_11_a_window_beyond_where_the_positions_reach_finds_nothing() {
        // Many positions at one place, the cutting part up to Z 10 within
        // 3 mm of its axis: a window from Z 30 down to Z 14 is passed over
        // whole, and one through the part still finds it.
        let profile = ball(6.0);
        let tips: Vec<_> = (0..2000).map(|_| (0.0, 0.0)).collect();
        let cut = record(&profile, &tips);
        assert_eq!(cut.bounds.len(), 1);
        let (near, far) = cut.bounds.values().next().copied().unwrap();
        assert!(
            near <= 0.0 && (10.0..=13.0 + 1e-9).contains(&far),
            "{near} {far}"
        );
        let mut spans = Vec::new();
        let origin = Point3::new(0.0, 0.0, 30.0);
        let down = Vec3::new(0.0, 0.0, -1.0);
        cut.covered(origin, down, (0.0, 16.0), &mut spans);
        assert!(spans.is_empty(), "{spans:?}");
        cut.covered(origin, down, (0.0, 25.0), &mut spans);
        assert!(!spans.is_empty());
    }

    #[test]
    fn req_op_11_req_op_12_a_move_is_sampled_a_quarter_radius_apart_up_to_the_cap() {
        // Issue #1270: a 0.2 mm ball is sampled every 0.025 mm, so a move of
        // 200 mm takes 8,000 samples, and one of 400 mm would take 16,000
        // but is held to the cap, the samples then wider than a quarter of
        // the radius. The module's documentation says so.
        use crate::strategy::CutPoint;
        use openchuck_types::machine::MachineProfile;
        let rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
        let profile = ball(0.2);
        let along = |x: f64| CutPoint {
            tip: rotary.to_model(
                AxisPosition {
                    along: x,
                    across: 0.0,
                    height: 0.0,
                },
                Degrees(0.0),
            ),
            a: Degrees(0.0),
            contact: Point3::new(x, 0.0, 0.0),
        };
        let mut cut = CutSoFar::new(&profile).unwrap();
        cut.add_pass(&rotary, &[along(0.0), along(200.0)], &[]);
        assert_eq!(cut.positions.len(), 1 + 8_000);
        let mut cut = CutSoFar::new(&profile).unwrap();
        cut.add_pass(&rotary, &[along(0.0), along(400.0)], &[]);
        assert_eq!(cut.positions.len(), 1 + MOST_PER_MOVE);
    }

    #[test]
    fn req_op_11_req_op_12_a_ball_ends_cylinders_differ_by_at_most_the_step_at_the_rim() {
        // Issue #1269: near a ball's rim the profile is almost vertical, so
        // two neighbouring samples of it can differ in height by more than a
        // 48th of the radius (0.066 mm against 0.0625 for a 6 mm ball).
        // The stack is refined there, and every cylinder lies in the tool.
        for diameter in [6.0, 3.0, 12.0] {
            let profile = ball(diameter);
            let cut = record(&profile, &[]);
            let step = cut.radius / 48.0 + 1e-9;
            let mut before = (0.0, profile.height_at(0.0).unwrap());
            for &(r, floor) in &cut.rings {
                assert!(r - before.0 <= step, "{diameter}: radius {before:?} {r}");
                assert!(
                    floor - before.1 <= step,
                    "{diameter}: height {before:?} {floor}"
                );
                // Within the tool: the floor is never below the tool's lowest
                // point at its radius, so the cylinder stands on material the
                // tool has certainly cut.
                assert!(floor + 1e-9 >= profile.height_at(r).unwrap());
                before = (r, floor);
            }
            // The full-radius cylinder is kept.
            assert_eq!(cut.rings.last().map(|&(r, _)| r), Some(diameter / 2.0));
        }
    }

    #[test]
    fn req_op_11_req_op_12_a_steep_linear_profiles_first_cylinder_is_within_a_step_of_its_tip() {
        // A needle-steep cone from the tip to (r 0.1, z 20): its height
        // climbs 200 mm per mm of radius. The first cylinder's floor is
        // measured from the tip's height, not from the previous sample's, so
        // it lies within one step of the tip and not 0.4 mm above it.
        use openchuck_types::tool::{ProfilePoint, ProfileSegment, ToolProfile};
        let needle = ToolProfile {
            segments: vec![ProfileSegment::Line {
                to: ProfilePoint::new(0.1, 20.0),
            }],
        }
        .validate()
        .unwrap();
        let cut = record(&needle, &[]);
        let step = cut.radius / 48.0 + 1e-9;
        let tip = needle.height_at(0.0).unwrap();
        let &(_, first) = cut.rings.first().unwrap();
        assert!(first - tip <= step, "first floor {first}, tip {tip}");
        let mut before = (0.0, tip);
        for &(r, floor) in &cut.rings {
            assert!(r - before.0 <= step, "radius {before:?} {r}");
            assert!(floor - before.1 <= step, "height {before:?} {floor}");
            before = (r, floor);
        }
    }

    #[test]
    fn req_op_11_req_op_12_a_cone_full_height_at_its_rim_keeps_its_narrower_cylinders() {
        // A cone from the tip to (r 3, z 10): the cylinder at its rim has no
        // height, so it is left out and the narrower ones are kept.
        use openchuck_types::tool::{ProfilePoint, ProfileSegment, ToolProfile};
        let cone = ToolProfile {
            segments: vec![ProfileSegment::Line {
                to: ProfilePoint::new(3.0, 10.0),
            }],
        }
        .validate()
        .unwrap();
        let cut = record(&cone, &[(0.0, 10.0)]);
        assert!(!cut.rings.is_empty());
        assert!(cut.rings.iter().all(|&(_, floor)| floor < cut.top));
        let &(widest, _) = cut.rings.last().unwrap();
        assert!(widest < 3.0 && widest > 3.0 - 0.01, "{widest}");
        // 1.5 mm off the axis the cone is 5 mm above its tip at Z 10:
        // material begins there, not at the stock's top.
        let stock = stock();
        let less = LessCut::new(&stock, &cut);
        let begins = 30.0
            - less
                .ray_entry(Point3::new(1.5, 0.0, 30.0), down(), 60.0)
                .unwrap();
        assert!(begins >= 15.0 - 1e-9, "{begins}");
        assert!(begins < 15.5, "{begins}");
        // A profile with a vertical flute above its cutting edge keeps the
        // cylinder at its cutting radius.
        let ball = ball(6.0);
        let cut = record(&ball, &[]);
        assert_eq!(cut.rings.last().map(|&(r, _)| r), Some(3.0));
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
        assert!(less.left_by_earlier_operations());
        assert_eq!(less.top_over_disc_margin(), stock.top_over_disc_margin());
        // Over a disc between the two, what is left is below the stock's
        // top, and never below the cusp.
        let up = UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap();
        let left = less
            .top_over_disc(Point3::new(0.5, 0.0, 0.0), up, 0.2)
            .unwrap();
        assert!(left >= cusp - 1e-9, "{left}");
        assert!(
            left < stock
                .top_over_disc(Point3::new(0.5, 0.0, 0.0), up, 0.2)
                .unwrap()
                - 5.0,
            "{left}"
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

    fn tool(shape: ToolShape, diameter: f64, flutes: f64) -> RevolvedProfile {
        Tool {
            shape,
            diameter: Millimetres(diameter),
            flute_length: Millimetres(flutes),
            overall_length: Millimetres(flutes + 20.0),
            shank_diameter: Millimetres(diameter),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap()
    }

    fn up() -> UnitVec3 {
        UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap()
    }

    #[test]
    fn req_op_11_req_op_12_a_thin_stripe_between_two_cuts_is_not_missed() {
        // A 6 mm flat cutter with 30 mm of flute has cut two grooves along X
        // to Z 5, centred at Y -0.689 and Y 5.433, straight up model Z.
        // Between them a stripe of stock 0.12 mm wide (Y 2.311 to 2.433)
        // stands to the stock's surface, thinner than the lines a ramp's
        // start is probed with, and none of them meets it. Over the same
        // cutter at Y 0, the stripe is found, and a ramp starts above it.
        let profile = tool(ToolShape::FlatEnd, 6.0, 30.0);
        let mut cut = CutSoFar::new(&profile).unwrap();
        for k in -80..=80 {
            for y in [-0.688_897_790_775, 5.433_306_627_675] {
                cut.insert(Position {
                    tip: Point3::new(0.05 * f64::from(k), y, 5.0),
                    up: Vec3::new(0.0, 0.0, 1.0),
                });
            }
        }
        let stock = stock();
        let less = LessCut::new(&stock, &cut);
        assert!(less.left_by_earlier_operations(), "not convex");
        // Y 2.32 is inside the stripe: the stock stands there to its surface.
        let stripe = (400.0_f64 - 2.32 * 2.32).sqrt();
        let top = less
            .top_over_disc(Point3::new(0.0, 0.0, 0.0), up(), 3.0)
            .unwrap();
        assert!(top >= stripe - 1e-9, "{top} vs {stripe}");
        let entry = crate::assemble::swept_entry(
            &less,
            &profile,
            Point3::new(0.0, 0.0, 30.0),
            down(),
            60.0,
        )
        .unwrap();
        assert!(
            entry <= 30.0 - stripe + 1e-6,
            "material met {entry} mm down, the stripe {} mm down",
            30.0 - stripe
        );
    }

    #[test]
    fn req_op_11_the_top_over_a_disc_the_tool_has_cut_is_lowered() {
        // A 6 mm ball whose tip has been at Z 10 under a disc of radius 1 mm
        // about its axis: what is left there is at most a little above the
        // ball's surface 1 mm out (0.17 mm above the tip), well below the
        // stock's top at 20.
        let profile = ball(6.0);
        let cut = record(&profile, &[(0.0, 10.0)]);
        let stock = stock();
        let less = LessCut::new(&stock, &cut);
        let top = less
            .top_over_disc(Point3::new(0.0, 0.0, 0.0), up(), 1.0)
            .unwrap();
        let surface = 10.0 + 3.0 - (9.0_f64 - 1.0).sqrt();
        assert!(top >= surface - 1e-9, "{top}");
        assert!(top < surface + 0.6, "{top}");
        // Asked again, the same answer; and over the whole cutter, the rim
        // is not cut by the tool itself, so the stock's top stands.
        assert_eq!(
            less.top_over_disc(Point3::new(0.0, 0.0, 0.0), up(), 1.0),
            Some(top)
        );
        let whole = less
            .top_over_disc(Point3::new(0.0, 0.0, 0.0), up(), 3.0)
            .unwrap();
        assert!(whole >= 20.0 - 1e-9, "{whole}");
        // Beyond the tool's reach, or off the rotary axis's cross-section,
        // only the stock answers.
        assert_eq!(
            less.top_over_disc(Point3::new(0.0, 0.0, 0.0), up(), 5.0),
            stock.top_over_disc(Point3::new(0.0, 0.0, 0.0), up(), 5.0)
        );
        let leaning = UnitVec3::new(Vec3::new(0.3, 0.0, 1.0)).unwrap();
        assert_eq!(
            less.top_over_disc(Point3::new(0.0, 0.0, 0.0), leaning, 1.0),
            stock.top_over_disc(Point3::new(0.0, 0.0, 0.0), leaning, 1.0)
        );
    }

    #[test]
    fn req_op_12_the_top_over_a_disc_is_never_below_what_is_left() {
        // Random ball positions round the rotary axis, tool axes radial as
        // the machine holds them, and random discs across the tool axis at
        // nearby angles: the top the record gives is never below the
        // highest material left, found by stepping down columns spread over
        // the disc through the true balls.
        let r = 1.5;
        let profile = tool(ToolShape::BallEnd, 2.0 * r, 8.0);
        let radial = |a: f64| Vec3::new(0.0, a.cos(), a.sin());
        let mut seed = 11_u64;
        let mut cut = CutSoFar::new(&profile).unwrap();
        let mut tips = Vec::new();
        for _ in 0..300 {
            let a = next(&mut seed) * 0.4;
            let rho = 6.0 + 4.0 * next(&mut seed);
            let x = -3.0 + 6.0 * next(&mut seed);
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
        for _ in 0..40 {
            let b = next(&mut seed) * 0.4;
            let x = -2.0 + 4.0 * next(&mut seed);
            let rho = 1.5 * next(&mut seed);
            let w = UnitVec3::new(radial(b)).unwrap();
            let centre = Point3::new(x, 0.0, 0.0);
            let side = Vec3::new(0.0, -b.sin(), b.cos());
            let found = less.top_over_disc(centre, w, rho).unwrap();
            let whole = stock.top_over_disc(centre, w, rho).unwrap();
            assert!(found <= whole + 1e-9);
            let mut truth = f64::NEG_INFINITY;
            for i in -6..=6 {
                for j in -6..=6 {
                    let (u, v) = (rho * f64::from(i) / 6.0, rho * f64::from(j) / 6.0);
                    if u.hypot(v) > rho {
                        continue;
                    }
                    let foot = centre + Vec3::new(u, 0.0, 0.0) + side * v;
                    let mut s = whole;
                    while s > 0.0 {
                        let q = foot + w.get() * s;
                        if stock.contains(q) && !inside(q) {
                            break;
                        }
                        s -= 0.002;
                    }
                    truth = truth.max(s);
                }
            }
            assert!(found >= truth - 1e-6, "found {found}, truly {truth}");
            if found < whole - 0.5 {
                lowered += 1;
            }
        }
        assert!(lowered > 5, "only {lowered} discs found cut material");
    }
}
