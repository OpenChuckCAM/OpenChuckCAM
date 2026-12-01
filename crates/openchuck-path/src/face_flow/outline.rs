// SPDX-License-Identifier: AGPL-3.0-or-later
//! Follow the outline: passes that follow a face's own edges, each the
//! stepover inside the last, measured on the face (issue #791; the owner's
//! answers of 23 Nov 2026 to Q1 to Q4).
//!
//! The face is gridded in its own (u, v), the grid's points put on the
//! exact face. Each grid point gets its distance on the part to the nearest
//! point of the face's outline (its edges, sampled finely; a seam is not
//! part of it), found by propagating the nearest outline sample from
//! neighbour to neighbour. Inside a face the nearest point of its outline is
//! always in plain sight, so this is the distance an offset of the outline
//! is measured by. The first pass is the outline itself; the others are the
//! grid's level lines at whole stepovers (marching squares). The passes are
//! cut from the outline inwards, each started at its point nearest where
//! the last ended, and the tool steps across the face from one to the next
//! where the step is clear (Stay down between passes).

mod split;

pub(super) use split::{cut_split, flat_radius};

use std::cmp::Ordering;
use std::collections::{BTreeMap, BinaryHeap};

use super::{
    Closure, Curve, Direction, FaceCut, MAX_GUIDE_SAMPLES, MAX_PASSES, PassLine, SAMPLE_SPACING,
    Stretch, Tooling, append, concat, edge_points, loops, pass_samples, split_runs, step_on,
};
use crate::brep::ExactFace;
use crate::error::{PathError, Result};
use crate::rotary::nearest_turn;
use crate::strategy::CutPoint;
use crate::surface::{ParametricFace, SurfacePoint, Uv};
use openchuck_types::brep::{BrepFace, BrepModel, EdgeId, FaceId};
use openchuck_types::geometry::{Point3, Vec3};
use openchuck_types::job::JobContext;
use openchuck_types::tool::profile::RevolvedProfile;

/// A grid point's neighbours for the distance along the face: the eight
/// round it and the knight's moves.
const NEIGHBOURS: [(isize, isize); 16] = [
    (-1, 0),
    (1, 0),
    (0, -1),
    (0, 1),
    (-1, -1),
    (1, -1),
    (-1, 1),
    (1, 1),
    (-2, -1),
    (-2, 1),
    (2, -1),
    (2, 1),
    (-1, -2),
    (1, -2),
    (-1, 2),
    (1, 2),
];

/// The grid's spacing as a share of the stepover, and its bounds in
/// millimetres.
const GRID_SHARE: f64 = 0.25;
const GRID_MIN: f64 = 0.05;
const GRID_MAX: f64 = 0.5;

/// Most grid points across a face in either direction, and in all (NFR-07).
const MAX_GRID_SIDE: usize = 1500;
const MAX_GRID: usize = 1_500_000;

// ---------------------------------------------------------------------------
// A pass along a polyline in the face's (u, v).

/// A pass following a polyline in the face's (u, v), taken by its length on
/// the part.
pub(super) struct UvLine<'a> {
    face: &'a ExactFace,
    uv: Vec<Uv>,
    cum: Vec<f64>,
    wrap: [Option<(f64, f64)>; 2],
    /// Whether a point must be inside the face's trim: so for an offset,
    /// which can cross a hole or notch between grid points; not for the
    /// outline itself, which lies on the trim.
    trimmed: bool,
}

/// `uv` where it is inside the face's trim, or a hair inside the seam
/// where it lies on the seam the face closes round at (which reads as on
/// the trim; issue #1029); `None` outside.
fn inside(face: &ExactFace, uv: Uv, wrap: [Option<(f64, f64)>; 2]) -> Option<Uv> {
    if face.contains(uv) {
        return Some(uv);
    }
    let [wu, wv] = wrap;
    let on_seam = |x: f64, w: Option<(f64, f64)>| {
        w.and_then(|(start, period)| {
            let k = ((x - start) / period).round();
            ((x - start - k * period).abs() <= 1e-9 * period).then_some(1e-9 * period)
        })
    };
    let nudged = [
        on_seam(uv.u, wu).map(|d| Uv {
            u: uv.u + d,
            v: uv.v,
        }),
        on_seam(uv.v, wv).map(|d| Uv {
            u: uv.u,
            v: uv.v + d,
        }),
    ];
    nudged.into_iter().flatten().find(|uv| face.contains(*uv))
}

fn wrap_back(x: f64, wrap: Option<(f64, f64)>) -> f64 {
    match wrap {
        Some((start, period)) if period > 0.0 => start + (x - start).rem_euclid(period),
        _ => x,
    }
}

impl<'a> UvLine<'a> {
    fn new(face: &'a ExactFace, uv: Vec<Uv>, wrap: [Option<(f64, f64)>; 2], trimmed: bool) -> Self {
        let mut line = Self {
            face,
            uv,
            cum: Vec::new(),
            wrap,
            trimmed,
        };
        let mut total = 0.0;
        let mut last: Option<Point3> = None;
        let mut cum = Vec::with_capacity(line.uv.len());
        for k in 0..line.uv.len() {
            let p = line.uv.get(k).and_then(|uv| line.point(*uv));
            if let (Some(a), Some(b)) = (last, p) {
                total += a.distance(b);
            }
            if p.is_some() {
                last = p;
            }
            cum.push(total);
        }
        line.cum = cum;
        line
    }

    fn wrapped(&self, uv: Uv) -> Uv {
        let [wu, wv] = self.wrap;
        Uv {
            u: wrap_back(uv.u, wu),
            v: wrap_back(uv.v, wv),
        }
    }

    fn point(&self, uv: Uv) -> Option<Point3> {
        self.face.point_normal(self.wrapped(uv)).map(|p| p.point)
    }

    fn length(&self) -> f64 {
        self.cum.last().copied().unwrap_or(0.0)
    }

    /// The (u, v) at fraction `s` of the length.
    fn uv_at(&self, s: f64) -> Option<Uv> {
        let total = self.length();
        let first = *self.uv.first()?;
        if total <= 0.0 {
            return Some(first);
        }
        let target = s.clamp(0.0, 1.0) * total;
        let i = self.cum.partition_point(|c| *c < target);
        if i == 0 {
            return Some(first);
        }
        let (a, b) = (*self.uv.get(i - 1)?, *self.uv.get(i)?);
        let (ca, cb) = (*self.cum.get(i - 1)?, *self.cum.get(i)?);
        let f = if cb > ca {
            (target - ca) / (cb - ca)
        } else {
            0.0
        };
        Some(Uv {
            u: a.u + (b.u - a.u) * f,
            v: a.v + (b.v - a.v) * f,
        })
    }
}

impl PassLine for UvLine<'_> {
    fn m(&self) -> usize {
        ((self.length() / SAMPLE_SPACING).ceil() as usize).clamp(16, MAX_GUIDE_SAMPLES)
    }

    fn at(&self, s: f64) -> Option<SurfacePoint> {
        let uv = self.wrapped(self.uv_at(s)?);
        let uv = if self.trimmed {
            inside(self.face, uv, self.wrap)?
        } else {
            uv
        };
        self.face.point_normal(uv)
    }
}

/// A straight line in (u, v) between two points of the face, which must
/// stay on the face: the step from one offset to the next.
struct UvStep<'a> {
    face: &'a ExactFace,
    a: Uv,
    b: Uv,
    wrap: [Option<(f64, f64)>; 2],
}

impl PassLine for UvStep<'_> {
    fn m(&self) -> usize {
        1
    }

    fn at(&self, t: f64) -> Option<SurfacePoint> {
        let [wu, wv] = self.wrap;
        let unwrap = |x: f64, near: f64, w: Option<(f64, f64)>| match w {
            Some((_, p)) if p > 0.0 => x + ((near - x) / p).round() * p,
            _ => x,
        };
        let b = Uv {
            u: unwrap(self.b.u, self.a.u, wu),
            v: unwrap(self.b.v, self.a.v, wv),
        };
        let uv = Uv {
            u: wrap_back(self.a.u + (b.u - self.a.u) * t, wu),
            v: wrap_back(self.a.v + (b.v - self.a.v) * t, wv),
        };
        self.face.point_normal(inside(self.face, uv, self.wrap)?)
    }
}

// ---------------------------------------------------------------------------
// The distance to the outline over a grid.

/// The face gridded in its (u, v): `ni` by `nj` points, each its point on the
/// face (or `None` off the face) and its distance to the outline.
struct Grid {
    ni: usize,
    nj: usize,
    /// Cells across in u and v (equal to the points in a direction the face
    /// closes in, one less otherwise).
    nu: usize,
    nv: usize,
    /// The spacing of the grid's points on the part, about.
    h: f64,
    wrap_u: bool,
    wrap_v: bool,
    lo: Uv,
    hi: Uv,
    points: Vec<Option<Point3>>,
    distance: Vec<f64>,
    /// The edge of the outline sample each point's distance is measured
    /// to, where it has one.
    edge: Vec<Option<EdgeId>>,
}

/// A grid point waiting in the propagation: its distance and index.
#[derive(Debug, Clone, Copy)]
struct Queued {
    d: f64,
    node: usize,
}

impl PartialEq for Queued {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Queued {}

impl PartialOrd for Queued {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Queued {
    // Smallest distance first, then lowest index: a deterministic order.
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .d
            .total_cmp(&self.d)
            .then_with(|| other.node.cmp(&self.node))
    }
}

impl Grid {
    fn index(&self, i: usize, j: usize) -> usize {
        j * self.ni + i
    }

    /// The (u, v) at grid coordinates (x, y), not wrapped.
    fn uv(&self, x: f64, y: f64) -> Uv {
        Uv {
            u: self.lo.u + (self.hi.u - self.lo.u) * x / self.nu as f64,
            v: self.lo.v + (self.hi.v - self.lo.v) * y / self.nv as f64,
        }
    }

    /// The grid coordinates of (u, v).
    fn coords(&self, uv: Uv) -> (f64, f64) {
        let x = (uv.u - self.lo.u) / (self.hi.u - self.lo.u) * self.nu as f64;
        let y = (uv.v - self.lo.v) / (self.hi.v - self.lo.v) * self.nv as f64;
        (x, y)
    }

    /// The point index at (i, j), wrapping where the face closes; `None`
    /// off the grid.
    fn at(&self, i: isize, j: isize) -> Option<usize> {
        let fold = |k: isize, n: usize, wrap: bool| -> Option<usize> {
            if wrap {
                Some(k.rem_euclid(n as isize) as usize)
            } else if k >= 0 && (k as usize) < n {
                Some(k as usize)
            } else {
                None
            }
        };
        Some(self.index(
            fold(i, self.ni, self.wrap_u)?,
            fold(j, self.nj, self.wrap_v)?,
        ))
    }

    /// The distance at grid coordinates (x, y), bilinear over the points on
    /// the face; `None` off it.
    fn distance_at(&self, x: f64, y: f64) -> Option<f64> {
        let (i, j) = (x.floor() as isize, y.floor() as isize);
        let (fx, fy) = (x - x.floor(), y - y.floor());
        let mut sum = 0.0;
        let mut weight = 0.0;
        for (di, dj, w) in [
            (0, 0, (1.0 - fx) * (1.0 - fy)),
            (1, 0, fx * (1.0 - fy)),
            (0, 1, (1.0 - fx) * fy),
            (1, 1, fx * fy),
        ] {
            let Some(k) = self.at(i + di, j + dj) else {
                continue;
            };
            let d = *self.distance.get(k)?;
            if d.is_finite() {
                sum += d * w;
                weight += w;
            }
        }
        (weight > 1e-9).then(|| sum / weight)
    }
}

/// The length on the face of the line of constant `v` (or `u`, `along_u`
/// false) through the face's box at `t` of the way across.
fn line_length(face: &ExactFace, lo: Uv, hi: Uv, along_u: bool, t: f64) -> f64 {
    let mut total = 0.0;
    let mut last: Option<Point3> = None;
    for k in 0..=64 {
        let f = f64::from(k) / 64.0;
        let uv = if along_u {
            Uv {
                u: lo.u + (hi.u - lo.u) * f,
                v: lo.v + (hi.v - lo.v) * t,
            }
        } else {
            Uv {
                u: lo.u + (hi.u - lo.u) * t,
                v: lo.v + (hi.v - lo.v) * f,
            }
        };
        let p = face.point_normal(uv).map(|p| p.point);
        if let (Some(a), Some(b)) = (last, p) {
            total += a.distance(b);
        }
        last = p;
    }
    total
}

/// The outline's points, no more than `h` apart, each with its edge: every
/// edge of the face but its seams.
fn outline_samples(
    model: &BrepModel,
    face: &BrepFace,
    closed: &Closure,
    h: f64,
) -> Vec<(Point3, EdgeId)> {
    let mut out = Vec::new();
    for id in &face.edges {
        if closed.seams.contains(id) {
            continue;
        }
        let Some((points, _, _)) = edge_points(model, *id) else {
            continue;
        };
        for w in points.windows(2) {
            let [a, b] = [w.first(), w.last()].map(|p| p.copied().unwrap_or(Point3::ORIGIN));
            let n = ((a.distance(b) / h).ceil() as usize).max(1);
            for k in 0..n {
                out.push((a + (b - a) * (k as f64 / n as f64), *id));
            }
        }
        out.extend(points.last().map(|p| (*p, *id)));
    }
    out
}

fn grid(
    model: &BrepModel,
    brep: &BrepFace,
    face: &ExactFace,
    closed: &Closure,
    stepover: f64,
    offset: &dyn Fn(EdgeId) -> f64,
    context: &JobContext<'_>,
) -> Result<Grid> {
    let (lo, hi) = face.uv_bounds();
    let lu = [0.25, 0.5, 0.75]
        .iter()
        .map(|t| line_length(face, lo, hi, true, *t))
        .fold(0.0, f64::max);
    let lv = [0.25, 0.5, 0.75]
        .iter()
        .map(|t| line_length(face, lo, hi, false, *t))
        .fold(0.0, f64::max);
    let mut h = (GRID_SHARE * stepover).clamp(GRID_MIN, GRID_MAX);
    let cells = |len: f64, h: f64| ((len / h).ceil() as usize).clamp(8, MAX_GRID_SIDE);
    while cells(lu, h) * cells(lv, h) > MAX_GRID {
        h *= 1.25;
    }
    let (nu, nv) = (cells(lu, h), cells(lv, h));
    let [cu, cv] = closed.period;
    let (wrap_u, wrap_v) = (cu.is_some(), cv.is_some());
    let ni = if wrap_u { nu } else { nu + 1 };
    let nj = if wrap_v { nv } else { nv + 1 };
    let mut g = Grid {
        ni,
        nj,
        nu,
        nv,
        h,
        wrap_u,
        wrap_v,
        lo,
        hi,
        points: Vec::with_capacity(ni * nj),
        distance: vec![f64::INFINITY; ni * nj],
        edge: vec![None; ni * nj],
    };
    for j in 0..nj {
        context.check_cancelled()?;
        for i in 0..ni {
            let uv = g.uv(i as f64, j as f64);
            // A point on the seam the face closes round at reads as on its
            // trim: it is taken a hair inside the seam (issue #1029).
            let nudge = |x: f64, lo: f64, hi: f64| x + 1e-9 * (hi - lo);
            let seam = [
                (wrap_u && i == 0).then(|| Uv {
                    u: nudge(uv.u, lo.u, hi.u),
                    v: uv.v,
                }),
                (wrap_v && j == 0).then(|| Uv {
                    u: uv.u,
                    v: nudge(uv.v, lo.v, hi.v),
                }),
            ];
            let inside = std::iter::once(uv)
                .chain(seam.into_iter().flatten())
                .find(|uv| face.contains(*uv));
            let p = inside.and_then(|uv| face.point_normal(uv).map(|p| p.point));
            g.points.push(p);
        }
    }
    // Seed the points beside each outline sample, then pass the nearest
    // sample on from neighbour to neighbour. An edge's samples start at its
    // offset: so the distance is measured from a line that far outside it.
    let samples = outline_samples(model, brep, closed, 0.5 * h);
    let mut seed: Vec<usize> = vec![usize::MAX; ni * nj];
    let mut heap: BinaryHeap<Queued> = BinaryHeap::new();
    let mut last_uv: Option<Uv> = None;
    for (k, (q, e)) in samples.iter().enumerate() {
        let start = offset(*e);
        let found = match last_uv {
            Some(prev) => face.closest_from(*q, prev, f64::INFINITY),
            None => face.closest(*q),
        };
        let Some(c) = found else {
            continue;
        };
        last_uv = Some(c.uv);
        let (x, y) = g.coords(c.uv);
        let (i0, j0) = (x.floor() as isize, y.floor() as isize);
        for di in -1..=2 {
            for dj in -1..=2 {
                let Some(node) = g.at(i0 + di, j0 + dj) else {
                    continue;
                };
                let Some(p) = g.points.get(node).copied().flatten() else {
                    continue;
                };
                let d = start + p.distance(*q);
                if let Some(slot) = g.distance.get_mut(node)
                    && d < *slot
                {
                    *slot = d;
                    if let Some(s) = seed.get_mut(node) {
                        *s = k;
                    }
                    heap.push(Queued { d, node });
                }
            }
        }
    }
    let mut settled = vec![false; ni * nj];
    while let Some(Queued { d, node }) = heap.pop() {
        if settled.get(node).copied().unwrap_or(true)
            || d > g.distance.get(node).copied().unwrap_or(0.0)
        {
            continue;
        }
        if let Some(s) = settled.get_mut(node) {
            *s = true;
        }
        let (i, j) = ((node % ni) as isize, (node / ni) as isize);
        let from = seed.get(node).copied().unwrap_or(usize::MAX);
        let Some(here) = g.points.get(node).copied().flatten() else {
            continue;
        };
        // The distance along the face: the shortest path through the grid's
        // points on the part, to sixteen neighbours (the eight round it and
        // the knight's moves), so a straight line across the face in any
        // direction is followed to within three per cent and never measured
        // shorter than along the face (CodeRabbit on #854: a straight line
        // through the part put offsets on a curved face too far apart).
        for (di, dj) in NEIGHBOURS {
            let Some(nb) = g.at(i + di, j + dj) else {
                continue;
            };
            let Some(p) = g.points.get(nb).copied().flatten() else {
                continue;
            };
            let candidate = d + p.distance(here);
            if let Some(slot) = g.distance.get_mut(nb)
                && candidate < *slot - 1e-12
            {
                *slot = candidate;
                if let Some(s) = seed.get_mut(nb) {
                    *s = from;
                }
                heap.push(Queued {
                    d: candidate,
                    node: nb,
                });
            }
        }
    }
    for (slot, k) in g.edge.iter_mut().zip(&seed) {
        *slot = samples.get(*k).map(|(_, e)| *e);
    }
    // Off the face, and on it where no outline sample reached: no distance.
    for (k, d) in g.distance.iter_mut().enumerate() {
        if g.points.get(k).copied().flatten().is_none() || !d.is_finite() {
            *d = f64::NAN;
        }
    }
    Ok(g)
}

// ---------------------------------------------------------------------------
// The level lines.

/// One path of a pass, in grid coordinates, and whether it closes.
#[derive(Debug, Clone)]
struct Path {
    xy: Vec<(f64, f64)>,
    closed: bool,
    level: usize,
}

/// The grid's distance at point (i, j), -1 off the face.
fn corner_value(g: &Grid, i: isize, j: isize) -> f64 {
    g.at(i, j)
        .and_then(|k| g.distance.get(k).copied())
        .filter(|d| d.is_finite())
        .unwrap_or(-1.0)
}

/// The corners of cell (i, j), counter-clockwise from its lowest.
fn cell_corners(i: usize, j: usize) -> [(isize, isize); 4] {
    let (ii, jj) = (i as isize, j as isize);
    [(ii, jj), (ii + 1, jj), (ii + 1, jj + 1), (ii, jj + 1)]
}

/// The cells of the grid each offset level crosses, level by level (level
/// `l` at `l` times `step` less half a grid spacing, as `cut_outline` takes
/// it), each level's in row order: so a level's lines are traced from the
/// cells it crosses rather than from the whole grid (CodeRabbit on #854).
fn cells_by_level(g: &Grid, step: f64, levels: usize) -> Vec<Vec<(usize, usize)>> {
    let ci = if g.wrap_u {
        g.ni
    } else {
        g.ni.saturating_sub(1)
    };
    let cj = if g.wrap_v {
        g.nj
    } else {
        g.nj.saturating_sub(1)
    };
    let mut out: Vec<Vec<(usize, usize)>> = vec![Vec::new(); levels + 2];
    for j in 0..cj {
        for i in 0..ci {
            let vals = cell_corners(i, j).map(|(a, b)| corner_value(g, a, b));
            let lo = vals.iter().copied().fold(f64::INFINITY, f64::min);
            let hi = vals.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            // A level crosses the cell where lo < its value <= hi; one more
            // on each side is kept, and the tracing checks each cell again.
            let first = ((lo + 0.5 * g.h) / step).floor().max(1.0) as usize;
            let last = ((hi + 0.5 * g.h) / step).floor() + 1.0;
            let last = if last.is_finite() && last > 0.0 {
                (last as usize).min(levels + 1)
            } else {
                0
            };
            for cells in out.iter_mut().take(last + 1).skip(first) {
                cells.push((i, j));
            }
        }
    }
    out
}

/// The level lines of the grid's distance at `value` (marching squares)
/// through `cells`: each a polyline in grid coordinates, closed or open.
fn level_lines(g: &Grid, value: f64, level: usize, cells: &[(usize, usize)]) -> Vec<Path> {
    // Each crossing is keyed by the two grid points of its edge.
    type Key = (usize, usize);
    let mut points: BTreeMap<Key, (f64, f64)> = BTreeMap::new();
    let mut segments: Vec<(Key, Key)> = Vec::new();
    {
        for &(i, j) in cells {
            let corners = cell_corners(i, j);
            let vals = corners.map(|(a, b)| corner_value(g, a, b));
            let inside = vals.map(|x| x >= value);
            let case = inside
                .iter()
                .enumerate()
                .fold(0u8, |c, (k, on)| c | (u8::from(*on) << k));
            if case == 0 || case == 15 {
                continue;
            }
            // The crossing on the edge from corner a to corner b.
            let mut crossing = |a: usize, b: usize| -> Option<Key> {
                let (pa, pb) = (*corners.get(a)?, *corners.get(b)?);
                let (ka, kb) = (g.at(pa.0, pa.1)?, g.at(pb.0, pb.1)?);
                let (va, vb) = (*vals.get(a)?, *vals.get(b)?);
                let t = if (vb - va).abs() > 1e-15 {
                    (value - va) / (vb - va)
                } else {
                    0.5
                };
                let key = (ka.min(kb), ka.max(kb));
                points.entry(key).or_insert((
                    pa.0 as f64 + (pb.0 - pa.0) as f64 * t,
                    pa.1 as f64 + (pb.1 - pa.1) as f64 * t,
                ));
                Some(key)
            };
            // Edges: 0 bottom (0-1), 1 right (1-2), 2 top (2-3), 3 left (3-0).
            let edges_of = |e: usize| match e {
                0 => (0, 1),
                1 => (1, 2),
                2 => (2, 3),
                _ => (3, 0),
            };
            let crossed: Vec<usize> = (0..4)
                .filter(|e| {
                    let (a, b) = edges_of(*e);
                    inside.get(a) != inside.get(b)
                })
                .collect();
            let pairs: Vec<(usize, usize)> = match crossed.as_slice() {
                [a, b] => vec![(*a, *b)],
                [_, _, _, _] => {
                    // A saddle: joined by the centre's side.
                    let centre = vals.iter().sum::<f64>() / 4.0;
                    let corner0_in = inside.first().copied().unwrap_or(false);
                    if (centre >= value) == corner0_in {
                        vec![(0, 1), (2, 3)]
                    } else {
                        vec![(0, 3), (1, 2)]
                    }
                }
                _ => Vec::new(),
            };
            for (ea, eb) in pairs {
                let (a0, a1) = edges_of(ea);
                let (b0, b1) = edges_of(eb);
                if let (Some(ka), Some(kb)) = (crossing(a0, a1), crossing(b0, b1))
                    && ka != kb
                {
                    segments.push((ka, kb));
                }
            }
        }
    }
    // Chain the segments end to end.
    let mut by_key: BTreeMap<Key, Vec<usize>> = BTreeMap::new();
    for (k, (a, b)) in segments.iter().enumerate() {
        by_key.entry(*a).or_default().push(k);
        by_key.entry(*b).or_default().push(k);
    }
    let mut used = vec![false; segments.len()];
    let mut out = Vec::new();
    for start in 0..segments.len() {
        if used.get(start).copied().unwrap_or(true) {
            continue;
        }
        if let Some(u) = used.get_mut(start) {
            *u = true;
        }
        let Some(&(a, b)) = segments.get(start) else {
            continue;
        };
        let mut chain: Vec<Key> = vec![a, b];
        // Forward from b, then backward from a.
        for forward in [true, false] {
            loop {
                let end = if forward {
                    *chain.last().unwrap_or(&b)
                } else {
                    *chain.first().unwrap_or(&a)
                };
                let next = by_key.get(&end).and_then(|list| {
                    list.iter()
                        .copied()
                        .find(|k| !used.get(*k).copied().unwrap_or(true))
                });
                let Some(k) = next else { break };
                if let Some(u) = used.get_mut(k) {
                    *u = true;
                }
                let Some(&(p, q)) = segments.get(k) else {
                    break;
                };
                let other = if p == end { q } else { p };
                if forward {
                    chain.push(other);
                } else {
                    chain.insert(0, other);
                }
            }
        }
        let closed = chain.len() > 2 && chain.first() == chain.last();
        if closed {
            chain.pop();
        }
        let mut xy: Vec<(f64, f64)> = chain
            .iter()
            .filter_map(|k| points.get(k).copied())
            .collect();
        unwrap_path(g, &mut xy);
        if xy.len() >= 2 {
            out.push(Path { xy, closed, level });
        }
    }
    out
}

/// Makes a path continuous across the face's seams, in grid coordinates.
fn unwrap_path(g: &Grid, xy: &mut [(f64, f64)]) {
    let (nu, nv) = (g.nu as f64, g.nv as f64);
    for k in 1..xy.len() {
        let Some(prev) = xy.get(k - 1).copied() else {
            continue;
        };
        if let Some(p) = xy.get_mut(k) {
            if g.wrap_u {
                p.0 += ((prev.0 - p.0) / nu).round() * nu;
            }
            if g.wrap_v {
                p.1 += ((prev.1 - p.1) / nv).round() * nv;
            }
        }
    }
}

/// Orients `path` with the inside of the face (the larger distance) on its
/// left in (u, v). Where one side is off the face (a hole's edge), the
/// other side is the inside; where neither side tells, other places along
/// the path are tried (CodeRabbit on #854).
fn orient(g: &Grid, path: &mut Path) {
    let n = path.xy.len();
    if n < 3 {
        return;
    }
    for k in 0..8 {
        let m = (1 + (n - 2) * (2 * k + 1) / 16).clamp(1, n - 2);
        let (Some(a), Some(b), Some(c)) = (path.xy.get(m - 1), path.xy.get(m), path.xy.get(m + 1))
        else {
            continue;
        };
        let (tx, ty) = (c.0 - a.0, c.1 - a.1);
        let len = tx.hypot(ty);
        if len <= 1e-12 {
            continue;
        }
        let (lx, ly) = (-ty / len * 0.75, tx / len * 0.75);
        let left = g.distance_at(b.0 + lx, b.1 + ly);
        let right = g.distance_at(b.0 - lx, b.1 - ly);
        let inside_left = match (left, right) {
            (Some(l), Some(r)) if (l - r).abs() > 1e-12 => l > r,
            (Some(_), None) => true,
            (None, Some(_)) => false,
            _ => continue,
        };
        if !inside_left {
            path.xy.reverse();
        }
        return;
    }
}

// ---------------------------------------------------------------------------
// The spacing for a scallop height.

/// The points across and along a face its curvature is read at.
const CURVATURE_SAMPLES: usize = 33;

/// The smallest radius the face curves away from the tool with (convex,
/// its normal towards the tool), from its points on a grid of its
/// parameters inside its trim; `None` where it nowhere does.
fn convex_radius(face: &ExactFace) -> Option<f64> {
    let (lo, hi) = face.uv_bounds();
    let n = CURVATURE_SAMPLES;
    let at = |i: usize, j: usize| {
        let uv = Uv {
            u: lo.u + (hi.u - lo.u) * i as f64 / (n - 1) as f64,
            v: lo.v + (hi.v - lo.v) * j as f64 / (n - 1) as f64,
        };
        face.contains(uv).then(|| face.point_normal(uv)).flatten()
    };
    let samples: Vec<Option<SurfacePoint>> = (0..n)
        .flat_map(|j| (0..n).map(move |i| (i, j)))
        .map(|(i, j)| at(i, j))
        .collect();
    radius_from_samples(&samples, n)
}

/// The smallest radius with which a face curves away from the tool, from a
/// grid of `n` by `n` samples (row by row along u, `None` off the face), or
/// `None` where it nowhere does.
fn radius_from_samples(samples: &[Option<SurfacePoint>], n: usize) -> Option<f64> {
    let mut most: f64 = 0.0;
    for j in 0..n {
        for i in 0..n {
            let get = |k: Option<usize>| k.and_then(|k| samples.get(k).copied().flatten());
            let Some(p) = get(Some(j * n + i)) else {
                continue;
            };
            let (qu, qv) = (
                get((i + 1 < n).then(|| j * n + i + 1)),
                get((j + 1 < n).then(|| (j + 1) * n + i)),
            );
            // Along each step the cell has, the normal's turn per length:
            // 1/R on a circle. A face trimmed narrower than one step across
            // still curves along the other (CodeRabbit on #947), so this is
            // read even where a cell lacks one of its two steps.
            for q in [qu, qv].into_iter().flatten() {
                let d = q.point - p.point;
                let d2 = d.dot(d);
                if d2 > 1e-18 {
                    let k = (q.normal.get() - p.normal.get()).dot(d) / d2;
                    if k.is_finite() {
                        most = most.max(k);
                    }
                }
            }
            let (Some(qu), Some(qv)) = (qu, qv) else {
                continue;
            };
            // The first and second fundamental forms from the cell's two
            // steps along the parameters (the normal's turn along each
            // step, positive where the face curves away from the tool):
            // the largest normal curvature in any direction is the larger
            // root of (EG - F^2) k^2 - (EN - 2FM + GL) k + (LN - M^2) = 0
            // (issue #896 item 6; along u or v alone it misses a face
            // curving most between them).
            let (du, dv) = (qu.point - p.point, qv.point - p.point);
            let (nu, nv) = (
                qu.normal.get() - p.normal.get(),
                qv.normal.get() - p.normal.get(),
            );
            let (e, f, g) = (du.dot(du), du.dot(dv), dv.dot(dv));
            let (l, m, nn) = (nu.dot(du), 0.5 * (nu.dot(dv) + nv.dot(du)), nv.dot(dv));
            let a = e * g - f * f;
            // A cell whose two steps are (nearly) parallel has no area.
            if a.is_nan() || a <= 1e-12 * e * g {
                continue;
            }
            let b = e * nn - 2.0 * f * m + g * l;
            let c = l * nn - m * m;
            let disc = (b * b - 4.0 * a * c).max(0.0);
            let k = (b + disc.sqrt()) / (2.0 * a);
            if k.is_finite() {
                most = most.max(k);
            }
        }
    }
    (most > 1e-9).then(|| 1.0 / most)
}

/// The spacing along the face between two passes of a ball of radius
/// `rho` that leaves a ridge of `height` between them: on a flat, or round
/// a face curving away from the tool with `radius`, where the balls'
/// centres are on the circle of `radius + rho` and the ridge is where their
/// spheres meet nearest the face.
fn scallop_spacing(height: f64, rho: f64, radius: Option<f64>) -> f64 {
    let flat = 2.0 * (2.0 * rho * height - height * height).sqrt();
    let Some(r) = radius else { return flat };
    let ridge = |d: f64| -> f64 {
        let big = r + rho;
        let c = (0.5 * d / r).cos();
        let disc = big * big * c * c - (big * big - rho * rho);
        if disc < 0.0 {
            f64::INFINITY
        } else {
            big * c - disc.sqrt() - r
        }
    };
    // The ridge grows with the spacing, and is above the flat's at the
    // flat's spacing: halve the gap between too close and too far.
    let (mut lo, mut hi) = (0.0, flat);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if ridge(mid) <= height {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    lo
}

// ---------------------------------------------------------------------------
// The face cut along its outline.

/// The spacing between passes along the face: the stepover, or less where
/// a scallop height asks for it.
fn spacing(settings: &super::Settings, face: &ExactFace) -> f64 {
    match settings.scallop {
        // The spacing that leaves the scallop height, for the ball or
        // bull-nose's cutting arc, where the face curves most away from the
        // tool (on a flat where it nowhere does; CodeRabbit on #854).
        Some((height, rho)) if height < rho => {
            settings
                .stepover
                .min(scallop_spacing(height, rho, convex_radius(face)))
        }
        _ => settings.stepover,
    }
}

/// The face cut along its outline: the outline itself, then its offsets
/// inwards at the stepover, in that order, each run directed and, with
/// Stay down between passes, joined to the next where the step is clear.
#[allow(clippy::too_many_arguments)]
pub(super) fn cut_outline(
    model: &BrepModel,
    brep: &BrepFace,
    id: FaceId,
    face: &ExactFace,
    closed: &Closure,
    tooling: &Tooling<'_>,
    profile: &RevolvedProfile,
    context: &JobContext<'_>,
) -> Result<FaceCut> {
    let step = spacing(&tooling.settings, face);
    let g = grid(model, brep, face, closed, step, &|_| 0.0, context)?;
    let wrap = closed.period;
    // The outline itself first: the face's loops of edges, seams left out.
    let mut paths: Vec<Path> = Vec::new();
    for l in loops(model, brep, &closed.seams)? {
        let points = concat(&l);
        let mut xy: Vec<(f64, f64)> = Vec::with_capacity(points.len());
        let mut last: Option<Uv> = None;
        for q in &points {
            let found = match last {
                Some(prev) => face.closest_from(*q, prev, f64::INFINITY),
                None => face.closest(*q),
            };
            if let Some(c) = found {
                last = Some(c.uv);
                xy.push(g.coords(c.uv));
            }
        }
        unwrap_path(&g, &mut xy);
        let closes = matches!((points.first(), points.last()), (Some(a), Some(b)) if a.distance(*b) < super::JOIN);
        if closes && xy.len() > 2 {
            xy.pop();
        }
        if xy.len() >= 2 {
            paths.push(Path {
                xy,
                closed: closes,
                level: 0,
            });
        }
    }
    let deepest = g
        .distance
        .iter()
        .copied()
        .filter(|d| d.is_finite())
        .fold(0.0, f64::max);
    // Each offset is taken half a grid spacing short of its whole stepover:
    // between two grid points the distance can peak (a ridge, where offsets
    // from both sides meet) up to that much above what the points hold, so
    // the last offset is not lost there and no pass is more than a stepover
    // from the last.
    let level_at = |level: usize| level as f64 * step - 0.5 * g.h;
    // Every level adds at least one path where it has any, so more levels
    // than the pass limit is refused before they are traced.
    let levels = ((deepest + 0.5 * g.h) / step).ceil();
    if !levels.is_finite() || levels > MAX_PASSES as f64 {
        return Err(too_many(id));
    }
    let cells = cells_by_level(&g, step, levels as usize);
    let mut level = 1;
    while level_at(level) < deepest {
        context.check_cancelled()?;
        let here = cells.get(level).map_or(&[][..], Vec::as_slice);
        paths.extend(level_lines(&g, level_at(level), level, here));
        if paths.len() > MAX_PASSES {
            return Err(too_many(id));
        }
        level += 1;
    }
    for p in &mut paths {
        orient(&g, p);
    }
    let (ordered, _) = order_paths(&g, face, wrap, paths, None);
    let groups = vec![0; ordered.len()];
    let fixed = vec![false; ordered.len()];
    let (passes, joined, stretches) = cut_paths(
        &g, face, wrap, &ordered, &groups, &fixed, step, id, tooling, profile, context,
    )?;
    let (guide_edges, guide_length) = outline_edges(model, brep, closed);
    Ok(FaceCut {
        id,
        passes,
        joined: Some(joined),
        stretches,
        guide_edges,
        guide_length,
        point_opposite: false,
        dropped_short: 0,
        spacing: step,
        outline: true,
        ring_words: String::new(),
        one_way: false,
        split: None,
        strip_notes: Vec::new(),
        beyond: Vec::new(),
        narrow: Vec::new(),
        across_axis: false,
    })
}

/// The face's outline edges (every edge but its seams) and their length.
fn outline_edges(model: &BrepModel, brep: &BrepFace, closed: &Closure) -> (Vec<EdgeId>, f64) {
    let edges: Vec<EdgeId> = brep
        .edges
        .iter()
        .copied()
        .filter(|e| !closed.seams.contains(e))
        .collect();
    let length: f64 = edges
        .iter()
        .filter_map(|e| edge_points(model, *e))
        .map(|(points, _, _)| Curve::new(points).length())
        .sum();
    (edges, length)
}

/// The paths in cutting order: level by level, each next path the one
/// nearest where the last ended (from `here`, where given), a closed one
/// started at that point and closed back to it. Returns the order and
/// where its last path ends.
fn order_paths(
    g: &Grid,
    face: &ExactFace,
    wrap: [Option<(f64, f64)>; 2],
    paths: Vec<Path>,
    mut here: Option<Point3>,
) -> (Vec<Path>, Option<Point3>) {
    let point_of = |xy: (f64, f64)| -> Option<Point3> {
        let uv = g.uv(xy.0, xy.1);
        let line = UvLine::new(face, vec![uv], wrap, false);
        line.point(uv)
    };
    let mut ordered: Vec<Path> = Vec::with_capacity(paths.len());
    let mut left: Vec<Path> = paths;
    left.sort_by(|a, b| {
        a.level
            .cmp(&b.level)
            .then_with(|| b.xy.len().cmp(&a.xy.len()))
    });
    while !left.is_empty() {
        let lowest = left.iter().map(|p| p.level).min().unwrap_or(0);
        let mut best: Option<(usize, usize, f64)> = None;
        for (k, p) in left.iter().enumerate().filter(|(_, p)| p.level == lowest) {
            let candidates: Vec<usize> = if p.closed {
                (0..p.xy.len()).collect()
            } else {
                vec![0]
            };
            for c in candidates {
                let d = match (here, p.xy.get(c).copied().and_then(point_of)) {
                    (Some(h), Some(q)) => h.distance(q),
                    _ => 0.0,
                };
                if best.is_none_or(|b| d < b.2 - 1e-12) {
                    best = Some((k, c, d));
                }
                if here.is_none() {
                    break;
                }
            }
            if here.is_none() {
                break;
            }
        }
        let Some((k, c, _)) = best else { break };
        let mut p = left.remove(k);
        if p.closed && c > 0 {
            p.xy.rotate_left(c);
            unwrap_path(g, &mut p.xy);
        }
        if p.closed
            && let Some(first) = p.xy.first().copied()
        {
            // A closed path ends where it starts.
            let n = (g.nu as f64, g.nv as f64);
            let last = p.xy.last().copied().unwrap_or(first);
            let mut end = first;
            if g.wrap_u {
                end.0 += ((last.0 - end.0) / n.0).round() * n.0;
            }
            if g.wrap_v {
                end.1 += ((last.1 - end.1) / n.1).round() * n.1;
            }
            p.xy.push(end);
        }
        here = p.xy.last().copied().and_then(point_of);
        ordered.push(p);
    }
    (ordered, here)
}

/// The cut points along the ordered paths: each path's runs, and the runs
/// in cutting order, joined across from one path to the next with Stay
/// down where the step is clear and the two paths are in the same group
/// (between groups the tool lifts).
type CutRuns = (Vec<Vec<Vec<CutPoint>>>, Vec<Vec<CutPoint>>, Vec<Stretch>);

#[allow(clippy::too_many_arguments)]
fn cut_paths(
    g: &Grid,
    face: &ExactFace,
    wrap: [Option<(f64, f64)>; 2],
    ordered: &[Path],
    groups: &[usize],
    fixed: &[bool],
    step: f64,
    id: FaceId,
    tooling: &Tooling<'_>,
    profile: &RevolvedProfile,
    context: &JobContext<'_>,
) -> Result<CutRuns> {
    let settings = tooling.settings;
    let to_uv = |xy: &[(f64, f64)]| -> Vec<Uv> { xy.iter().map(|(x, y)| g.uv(*x, *y)).collect() };
    // The direction: the inside of the face on the left in (u, v) to start
    // with; Climb and Conventional keep the material on the side they ask
    // for, and Meander alternates.
    let inside_right = ordered
        .first()
        .and_then(|p| inside_on_right(g, face, p, wrap));
    let flip_all = match (settings.direction, inside_right) {
        (Direction::Climb, Some(right)) => !right,
        (Direction::Conventional, Some(right)) => right,
        _ => false,
    };
    let diameter = 2.0 * profile.cutting_radius();
    let mut passes: Vec<Vec<Vec<CutPoint>>> = Vec::with_capacity(ordered.len());
    let mut lines: Vec<UvLine<'_>> = Vec::with_capacity(ordered.len());
    let mut spans_of: Vec<Vec<(f64, f64)>> = Vec::with_capacity(ordered.len());
    let mut stretches: Vec<Stretch> = Vec::new();
    for (k, p) in ordered.iter().enumerate() {
        context.check_cancelled()?;
        let mut uv = to_uv(&p.xy);
        // A `fixed` path (a ring, a middle pass) keeps its way round,
        // Meander or not.
        let alternate = settings.direction == Direction::Meander
            && k % 2 == 1
            && !fixed.get(k).copied().unwrap_or(false);
        if flip_all != alternate {
            uv.reverse();
        }
        let line = UvLine::new(face, uv, wrap, p.level > 0);
        let samples = pass_samples(&line, tooling);
        // A loop stands for a strip one spacing wide: its share of the
        // width given is that spacing (CodeRabbit on #854: the spacing was
        // counted twice in the area).
        let width = step.max(diameter);
        let before = stretches.len();
        let (runs, spans) = split_runs(
            samples,
            id,
            k,
            step / width,
            &|_| width,
            diameter,
            &mut stretches,
        );
        let group = groups.get(k).copied().unwrap_or(0);
        for st in stretches.iter_mut().skip(before) {
            st.group = group;
        }
        passes.push(runs);
        spans_of.push(spans);
        lines.push(line);
    }
    // The runs in order, joined across from one path to the next.
    let mut joined: Vec<Vec<CutPoint>> = Vec::new();
    let mut open: Option<Uv> = None;
    let mut last_group: Option<usize> = None;
    for (((runs, spans), line), group) in passes.iter().zip(&spans_of).zip(&lines).zip(groups) {
        if last_group != Some(*group) {
            open = None;
        }
        last_group = Some(*group);
        for (i, (points, (s0, s1))) in runs.iter().zip(spans).enumerate() {
            let start = line.uv_at(*s0);
            let steps = match (
                settings.stay_down,
                i,
                open,
                start,
                joined.last().and_then(|r| r.last()),
                points.first(),
            ) {
                (true, 0, Some(a), Some(b), Some(pa), Some(pb)) => {
                    let across = UvStep { face, a, b, wrap };
                    let end_a = nearest_turn(pb.a, pa.a);
                    step_on(
                        &across,
                        tooling,
                        0.0,
                        pa,
                        pb,
                        2.0 * settings.stepover,
                        end_a,
                    )
                    .map(|steps| (steps, end_a))
                }
                _ => None,
            };
            match (steps, joined.last_mut()) {
                (Some((steps, end_a)), Some(run)) => append(run, steps, points, end_a),
                _ => joined.push(points.clone()),
            }
            open = None;
            if i + 1 == runs.len() {
                open = line.uv_at(*s1);
            }
        }
        if runs.is_empty() {
            open = None;
        }
    }
    Ok((passes, joined, stretches))
}

/// Whether, along `path` as oriented (the inside of the face on its left in
/// (u, v)), the inside is on the tool's right looking along the feed from
/// the spindle; `None` where it cannot be told.
fn inside_on_right(
    g: &Grid,
    face: &ExactFace,
    path: &Path,
    wrap: [Option<(f64, f64)>; 2],
) -> Option<bool> {
    let m = path.xy.len() / 2;
    let a = *path.xy.get(m.checked_sub(1)?)?;
    let b = *path.xy.get(m)?;
    let c = *path.xy.get(m + 1)?;
    let (tx, ty) = (c.0 - a.0, c.1 - a.1);
    let len = tx.hypot(ty);
    if len <= 1e-12 {
        return None;
    }
    let left = (b.0 - ty / len * 0.75, b.1 + tx / len * 0.75);
    let line = UvLine::new(face, Vec::new(), wrap, false);
    let p = |xy: (f64, f64)| face.point_normal(line.wrapped(g.uv(xy.0, xy.1)));
    let (pa, pb, pc, pl) = (p(a)?, p(b)?, p(c)?, p(left)?);
    let feed: Vec3 = pc.point - pa.point;
    // The tool axis points out of the material, along the face's normal.
    let right = feed.cross(pb.normal.get());
    Some(right.dot(pl.point - pb.point) > 0.0)
}

/// The refusal of a face whose outline would need more passes than the
/// limit (NFR-07).
fn too_many(id: FaceId) -> PathError {
    PathError::refused(
        crate::topic::FACE_FLOW,
        format!(
            "face {} would need more than {} along its outline: raise the stepover",
            id.0,
            crate::counted(MAX_PASSES, "pass", "passes")
        ),
    )
    .with_setting(crate::params::names::STEPOVER)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use openchuck_types::brep::{BSplinePatch, BrepFace, FaceId, Surface, SurfaceKind};
    use openchuck_types::geometry::Point3;
    use openchuck_types::mesh::TriangleMesh;

    use super::{CURVATURE_SAMPLES, convex_radius, radius_from_samples, scallop_spacing};
    use crate::brep::ExactFace;
    use crate::surface::SurfacePoint;
    use openchuck_types::geometry::{UnitVec3, Vec3};

    /// The biquadratic Bezier face over `[0, 1]^2` whose point at (s, t) is
    /// `f(s, t)`, a polynomial of degree at most two in each: its control
    /// points from the values at 0, 1/2 and 1 (`c1 = 2 f(1/2) - (f0 + f1) / 2`
    /// in each direction).
    fn biquadratic(f: impl Fn(f64, f64) -> Point3) -> ExactFace {
        let at = [0.0, 0.5, 1.0];
        let value = |i: usize, j: usize| f(at[i], at[j]).to_vec();
        let row =
            |a: openchuck_types::geometry::Vec3,
             m: openchuck_types::geometry::Vec3,
             b: openchuck_types::geometry::Vec3| { [a, m * 2.0 - (a + b) * 0.5, b] };
        // Along t for each s value, then along s.
        let along_t: Vec<[openchuck_types::geometry::Vec3; 3]> = (0..3)
            .map(|i| row(value(i, 0), value(i, 1), value(i, 2)))
            .collect();
        let mut poles = Vec::new();
        let mut columns = [[openchuck_types::geometry::Vec3::ZERO; 3]; 3];
        for j in 0..3 {
            let c = row(along_t[0][j], along_t[1][j], along_t[2][j]);
            for i in 0..3 {
                columns[i][j] = c[i];
            }
        }
        for row in columns {
            for v in row {
                poles.push(Point3::ORIGIN + v);
            }
        }
        let face = BrepFace {
            id: FaceId(0),
            surface: SurfaceKind::BSpline,
            body: 0,
            edges: Vec::new(),
            geometry: Surface::BSpline(BSplinePatch {
                degree_u: 2,
                degree_v: 2,
                knots_u: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                knots_v: vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0],
                poles_u: 3,
                poles_v: 3,
                poles,
                weights: vec![1.0; 9],
            }),
            reversed: false,
            uv_bounds: [0.0, 1.0, 0.0, 1.0],
            trims: Vec::new(),
            tessellation: TriangleMesh::default(),
        };
        ExactFace::new(&face).unwrap()
    }

    /// Issue #896 item 6 (CodeRabbit on #854, outline.rs): on
    /// `P(u, v) = (u + v, v - u, -(u + v)^2 / 20)` the face curves away from
    /// the tool with a radius of 10 mm at the middle, along `u + v`, but
    /// along u alone and v alone it reads about 20 mm. The radius taken is
    /// the smallest in any direction (the largest principal curvature), so
    /// the scallop spacing leaves no ridge above the height asked for.
    #[test]
    fn req_op_28_the_convex_radius_is_the_smallest_in_any_direction() {
        let saddle = biquadratic(|s, t| {
            let (u, v) = (2.0 * s - 1.0, 2.0 * t - 1.0);
            Point3::new(u + v, v - u, -(u + v) * (u + v) / 20.0)
        });
        let r = convex_radius(&saddle).unwrap();
        assert!((r - 10.0).abs() < 0.25, "the face's radius read as {r} mm");
        // With it, a 3 mm ball at 0.01 mm leaves the ridge asked for (on the
        // radius read along u alone it left 0.0113 mm).
        let near = scallop_spacing(0.01, 3.0, Some(r));
        let far = scallop_spacing(0.01, 3.0, Some(20.0));
        assert!(near < far, "{near} {far}");
        // A flat face nowhere curves away from the tool.
        let flat = biquadratic(|s, t| Point3::new(10.0 * s, 10.0 * t, 0.0));
        assert_eq!(convex_radius(&flat), None);
        // A face that closes to a point along one side, as a cone does at its
        // apex, is read only where its cells have area: a flat fan reads as
        // flat, not as curving without limit at the point.
        let fan = biquadratic(|s, t| Point3::new(10.0 * s, 10.0 * s * t, 0.0));
        assert_eq!(convex_radius(&fan), None);
    }

    /// CodeRabbit on #947: a trimmed face narrower than one sample step in
    /// one direction has no cell with both forward neighbours, but it still
    /// curves along the other. Its radius is still read, from the normal's
    /// turn along that direction, so the outline is not spaced as on a flat
    /// face (which would leave a ridge above the height asked for). Here a
    /// cylinder of radius 5 mm, round its axis along u, has samples only in
    /// one column (a strip along v) or only in one row (a strip along u,
    /// which is straight, so it reads as flat).
    #[test]
    fn req_op_28_a_narrow_trim_still_reads_the_radius_it_curves_with() {
        let n = CURVATURE_SAMPLES;
        let sample = |i: usize, j: usize| {
            let x = i as f64 * 0.5;
            let a = j as f64 * 0.05;
            SurfacePoint {
                point: Point3::new(x, 5.0 * a.cos(), 5.0 * a.sin()),
                normal: UnitVec3::new(Vec3::new(0.0, a.cos(), a.sin())).unwrap(),
                position: None,
            }
        };
        let grid = |keep: &dyn Fn(usize, usize) -> bool| -> Vec<Option<SurfacePoint>> {
            (0..n)
                .flat_map(|j| (0..n).map(move |i| (i, j)))
                .map(|(i, j)| keep(i, j).then(|| sample(i, j)))
                .collect()
        };
        let column = radius_from_samples(&grid(&|i, _| i == 7), n).unwrap();
        assert!(
            (column - 5.0).abs() < 0.05,
            "a strip along v read {column} mm"
        );
        assert_eq!(radius_from_samples(&grid(&|_, j| j == 7), n), None);
        let whole = radius_from_samples(&grid(&|_, _| true), n).unwrap();
        assert!((whole - 5.0).abs() < 0.05, "{whole}");
    }
}
