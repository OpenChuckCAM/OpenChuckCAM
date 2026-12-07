// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Thorough gouge check's proof of a move (OP-12, NFR-04, NFR-06; decision
//! record 0752, which amends the Layer term of record 0729 and builds on the
//! spike of record 0730, option O4b).
//!
//! A move is proven when the tool, at every pose along it, has no point
//! deeper than the allowance under any face, counted in measure C: along
//! the face's own normal, within its prism, under its convex neighbours'
//! planes, and no deeper than the layer (nothing below the layer counts,
//! which is what the independent checker of record 0255 reads).
//!
//! Each triangle's *slab* is the convex polytope of the points that measure
//! counts as a cut: from the allowance (less the triangle's error against
//! its exact face) down to the layer, inside the triangle's prism, and the
//! allowance below each convex neighbour's plane. The slabs are built once
//! per operation. A move is cut into stretches by the sagitta of the turn;
//! each stretch's swept tool, the hull of the tool at its two ends grown by
//! the sagitta, is then separated from the slabs it may meet: by a plane of
//! the slab (a certificate), else by GJK on the two convex shapes' support
//! functions. A slab GJK leaves undecided is clipped to the tool's box and
//! tried again; what is still undecided counts as not separated, so the
//! stretch is halved, and a stretch too short to halve fails the move. A
//! move that fails is then examined by the sampled check, whose answer
//! (the place, the depth, a thin wall) the callers keep.
//!
//! The tool is its convex cover, whatever the shape: the support function of
//! the revolved profile is closed-form (a line gives its ends, an arc its
//! point along the direction), so a ball, a flat end, a bull nose, a
//! tapered ball and a custom profile's hull are all one code path.

use crate::gap::SIDE_MARGIN;
use crate::parallel;
use openchuck_types::geometry::{Point3, Vec3};
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::profile::{ProfilePiece, RevolvedProfile};
use std::collections::BTreeMap;

/// The rounding margin added to a stretch's growth, mm: far under the gap
/// queries' own accuracy, over the error of the support functions.
const ROUNDING: f64 = 1e-9;

/// The share of the allowance the sagitta of a stretch may take before the
/// stretch is halved.
const SAGITTA_SHARE: f64 = 0.75;

/// The shortest stretch tried, in mm of travel: a stretch no longer than
/// this that is not proven fails the move.
const MIN_TRAVEL: f64 = 2e-3;

/// The most stretches one move is cut into.
const MAX_STRETCHES: usize = 4096;

/// The most clip planes a slab keeps; one left out only makes the slab
/// larger, so the proof stricter.
const MOST_CLIPS: usize = 16;

/// The iterations GJK is given before the pair counts as undecided.
const GJK_STEPS: usize = 200;

/// The mesh the proof is built on, with each triangle's error against the
/// exact face it stands for (0 for a mesh, which is its own surface).
#[derive(Debug, Clone)]
pub struct GapTriangles {
    /// The triangles, wound counter-clockwise seen from outside.
    pub mesh: TriangleMesh,
    /// Each triangle's error, in triangle order; a triangle with no entry
    /// has none.
    pub errors: Vec<f64>,
    /// The index of the first triangle of a second, separate surface whose
    /// triangles follow the first's (a composite's solids after its model),
    /// or the triangle count when there is none. A face is a convex
    /// neighbour of another only within one surface, as in the gap queries,
    /// which search them apart.
    pub second_from: usize,
}

/// A turn about a line.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Turn {
    /// A point of the line.
    pub point: Point3,
    /// The line's unit direction.
    pub axis: Vec3,
    /// The whole turn of the move, radians.
    pub angle: f64,
}

/// A move: the tool's tip `t0` and axis at its start, the shift of the
/// whole move, and the turn of the machine's frame over it, as seen from
/// the part (decision record 0729, Q3).
#[derive(Debug, Clone, Copy)]
pub(crate) struct Motion {
    pub t0: Point3,
    pub sweep: Vec3,
    pub axis: Vec3,
    pub turn: Option<Turn>,
    /// The furthest a tool point that may come within the layer of the part
    /// is from the turn's line, over the whole move.
    pub reach: f64,
    /// How far any tool point moves over the whole move, at most.
    pub travel: f64,
}

/// How a move was settled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Settled {
    /// No pose of the tool along it is deeper than allowed.
    Yes,
    /// Not shown: the first stretch (in the move's order) that could not be
    /// separated from a slab, at its smallest, is centred on this fraction
    /// of the move.
    No(f64),
    /// The caller cancelled.
    Cancelled,
}

/// [`Settled`] without the place, for a caller that wants only the answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg(test)]
pub(crate) enum Proven {
    Yes,
    No,
    Cancelled,
}

fn v(p: Point3) -> Vec3 {
    Vec3::new(p.x, p.y, p.z)
}

fn component(a: Vec3, k: usize) -> f64 {
    match k {
        0 => a.x,
        1 => a.y,
        _ => a.z,
    }
}

fn unit(a: Vec3) -> Option<Vec3> {
    let l = a.length();
    (l > 0.0 && l.is_finite()).then(|| a * (1.0 / l))
}

/// `a` turned by `by` about the unit direction `n`.
fn turned(a: Vec3, n: Vec3, by: f64) -> Vec3 {
    let along = n * a.dot(n);
    let (s, c) = by.sin_cos();
    along + (a - along) * c + n.cross(a) * s
}

impl Motion {
    /// The tool's tip and axis at the fraction `f` of the move.
    fn pose(&self, f: f64) -> Pose {
        let start = v(self.t0) + self.sweep * f;
        match self.turn {
            None => Pose {
                tip: start,
                axis: self.axis,
            },
            Some(t) => {
                let c = v(t.point);
                Pose {
                    tip: c + turned(start - c, t.axis, f * t.angle),
                    axis: turned(self.axis, t.axis, f * t.angle),
                }
            }
        }
    }

    /// How far a stretch of `df` of the move leaves the chord between its
    /// two ends, at most, for any tool point that can meet the part: the
    /// second derivative of a point's path is at most `θ²ρ + 2|θ||s|`.
    fn sagitta(&self, df: f64) -> f64 {
        let Some(t) = self.turn else {
            return 0.0;
        };
        let rho = self.reach;
        df * df / 8.0 * (t.angle * t.angle * rho + 2.0 * t.angle.abs() * self.sweep.length())
    }
}

/// One pose of the tool: its tip and unit axis (tip towards the spindle).
#[derive(Debug, Clone, Copy)]
struct Pose {
    tip: Vec3,
    axis: Vec3,
}

/// An arc of the tool's profile, for the closed-form support.
#[derive(Debug, Clone, Copy)]
struct ArcOf {
    centre: (f64, f64),
    radius: f64,
    /// From the centre to the arc's ends.
    start: (f64, f64),
    end: (f64, f64),
    /// Which way round the arc runs (the sign of `start x end`), 0 when it
    /// is too near a half turn or a point to tell: it then counts in every
    /// direction, which only makes the tool larger.
    sense: f64,
}

/// The tool for the proof: the support function of its cover, revolved.
#[derive(Debug, Clone)]
pub(crate) struct SupportTool {
    /// Points of the profile in (radius, height): its ends and the axis
    /// points at the tip and top.
    points: Vec<(f64, f64)>,
    arcs: Vec<ArcOf>,
}

impl SupportTool {
    /// The tool of a convex profile.
    pub(crate) fn new(profile: &RevolvedProfile) -> Self {
        let mut points = vec![(0.0, 0.0), (0.0, profile.top())];
        let mut arcs = Vec::new();
        for piece in profile.pieces() {
            match *piece {
                ProfilePiece::Line { start, end } => {
                    points.push((start.radius.0, start.height.0));
                    points.push((end.radius.0, end.height.0));
                }
                ProfilePiece::Arc {
                    start,
                    end,
                    centre,
                    radius,
                    convex,
                } => {
                    points.push((start.radius.0, start.height.0));
                    points.push((end.radius.0, end.height.0));
                    // A concave arc is not in a convex profile; its ends
                    // are all it adds.
                    if convex {
                        let c = (centre.radius.0, centre.height.0);
                        let s = (start.radius.0 - c.0, start.height.0 - c.1);
                        let e = (end.radius.0 - c.0, end.height.0 - c.1);
                        let cross = s.0 * e.1 - s.1 * e.0;
                        let sense = if cross.abs() > 1e-9 * radius * radius {
                            cross.signum()
                        } else {
                            0.0
                        };
                        arcs.push(ArcOf {
                            centre: c,
                            radius,
                            start: s,
                            end: e,
                            sense,
                        });
                    }
                }
            }
        }
        Self { points, arcs }
    }

    /// The point of the profile furthest along the direction with radial
    /// part `a` (not negative) and axial part `b`.
    fn support2(&self, a: f64, b: f64) -> (f64, f64) {
        let mut best = (0.0, 0.0);
        let mut most = f64::NEG_INFINITY;
        for &(r, z) in &self.points {
            let d = r * a + z * b;
            if d > most {
                most = d;
                best = (r, z);
            }
        }
        let l = a.hypot(b);
        if l > 0.0 {
            let (ua, ub) = (a / l, b / l);
            for arc in &self.arcs {
                let inside = arc.sense == 0.0 || {
                    let s = arc.sense;
                    s * (arc.start.0 * ub - arc.start.1 * ua) >= -1e-12 * arc.radius
                        && s * (ua * arc.end.1 - ub * arc.end.0) >= -1e-12 * arc.radius
                };
                if inside {
                    let p = (
                        arc.centre.0 + arc.radius * ua,
                        arc.centre.1 + arc.radius * ub,
                    );
                    let d = p.0 * a + p.1 * b;
                    if d > most {
                        most = d;
                        best = p;
                    }
                }
            }
        }
        best
    }

    /// The point of the tool at `pose` furthest along `d`.
    fn support(&self, pose: &Pose, d: Vec3) -> Vec3 {
        let z = d.dot(pose.axis);
        let perp = d - pose.axis * z;
        let a = perp.length();
        let (r, h) = self.support2(a, z);
        let radial = if a > 1e-300 {
            perp * (r / a)
        } else {
            Vec3::ZERO
        };
        pose.tip + pose.axis * h + radial
    }
}

/// The hull of the tool at two poses, grown by `grow`.
struct Body<'a> {
    tool: &'a SupportTool,
    a: Pose,
    b: Pose,
    grow: f64,
}

impl Body<'_> {
    fn support(&self, d: Vec3) -> Vec3 {
        let (p, q) = (self.tool.support(&self.a, d), self.tool.support(&self.b, d));
        let s = if p.dot(d) >= q.dot(d) { p } else { q };
        let l = d.length();
        if self.grow > 0.0 && l > 1e-300 {
            s + d * (self.grow / l)
        } else {
            s
        }
    }

    fn bounds(&self) -> (Vec3, Vec3) {
        let hi = Vec3::new(
            self.support(Vec3::new(1.0, 0.0, 0.0)).x,
            self.support(Vec3::new(0.0, 1.0, 0.0)).y,
            self.support(Vec3::new(0.0, 0.0, 1.0)).z,
        );
        let lo = Vec3::new(
            self.support(Vec3::new(-1.0, 0.0, 0.0)).x,
            self.support(Vec3::new(0.0, -1.0, 0.0)).y,
            self.support(Vec3::new(0.0, 0.0, -1.0)).z,
        );
        (lo, hi)
    }
}

/// How GJK ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Overlap {
    /// A plane separates the two (a certificate).
    Apart,
    /// The simplex holds the origin: the two meet.
    Meet,
    /// Not decided within the steps.
    Unknown,
}

/// GJK on the Minkowski difference whose support is `s`, from `start`.
fn gjk(s: &dyn Fn(Vec3) -> Vec3, start: Vec3) -> Overlap {
    let mut d = start;
    if d.dot(d) < 1e-300 {
        d = Vec3::new(1.0, 0.0, 0.0);
    }
    let mut simplex: Vec<Vec3> = Vec::with_capacity(4);
    let mut at = s(-d);
    simplex.push(at);
    for _ in 0..GJK_STEPS {
        let vv = at.dot(at);
        if !vv.is_finite() {
            return Overlap::Unknown;
        }
        if vv < 1e-24 {
            return Overlap::Meet;
        }
        let w = s(-at);
        if at.dot(w) > 0.0 {
            return Overlap::Apart;
        }
        if simplex.contains(&w) {
            return Overlap::Unknown;
        }
        simplex.push(w);
        let (p, kept) = closest(&simplex);
        simplex = kept;
        if simplex.len() == 4 {
            return Overlap::Meet;
        }
        at = p;
    }
    Overlap::Unknown
}

/// The point of the simplex nearest the origin, and the corners that
/// carry it.
fn closest(simplex: &[Vec3]) -> (Vec3, Vec<Vec3>) {
    match simplex {
        [a] => (*a, vec![*a]),
        [a, b] => segment(*a, *b),
        [a, b, c] => triangle(*a, *b, *c),
        [a, b, c, d] => {
            let faces = [
                (*a, *b, *c, *d),
                (*a, *c, *d, *b),
                (*a, *d, *b, *c),
                (*b, *d, *c, *a),
            ];
            let scale = [a, b, c, d]
                .iter()
                .map(|p| p.length())
                .fold(0.0, f64::max)
                .max(1e-300);
            let mut inside = true;
            let mut best: Option<(f64, Vec3, Vec<Vec3>)> = None;
            for (p, q, r, o) in faces {
                let n = (q - p).cross(r - p);
                let nl = n.length();
                let (so, sp) = ((-p).dot(n), (o - p).dot(n));
                let el = (q - p).length() * (r - p).length();
                if !(nl > 1e-6 * el
                    && sp.abs() > 1e-7 * el * (o - p).length()
                    && so.abs() > 1e-9 * el * scale
                    && so * sp > 0.0)
                {
                    inside = false;
                }
                let (x, kept) = triangle(p, q, r);
                let dd = x.dot(x);
                if best.as_ref().is_none_or(|b| dd < b.0) {
                    best = Some((dd, x, kept));
                }
            }
            if inside {
                return (Vec3::ZERO, simplex.to_vec());
            }
            match best {
                Some((_, x, kept)) => (x, kept),
                None => (Vec3::ZERO, simplex.to_vec()),
            }
        }
        _ => (Vec3::ZERO, simplex.to_vec()),
    }
}

fn segment(a: Vec3, b: Vec3) -> (Vec3, Vec<Vec3>) {
    let ab = b - a;
    let t = -a.dot(ab);
    let den = ab.dot(ab);
    if t <= 0.0 || den <= 0.0 {
        (a, vec![a])
    } else if t >= den {
        (b, vec![b])
    } else {
        (a + ab * (t / den), vec![a, b])
    }
}

fn triangle(a: Vec3, b: Vec3, c: Vec3) -> (Vec3, Vec<Vec3>) {
    let (ab, ac, ap) = (b - a, c - a, -a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, vec![a]);
    }
    let bp = -b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, vec![b]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let t = d1 / (d1 - d3);
        return (a + ab * t, vec![a, b]);
    }
    let cp = -c;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (c, vec![c]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let t = d2 / (d2 - d6);
        return (a + ac * t, vec![a, c]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let t = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (b + (c - b) * t, vec![b, c]);
    }
    let sum = va + vb + vc;
    if sum.is_nan() || sum <= 0.0 || !(1.0 / sum).is_finite() {
        let mut best = segment(a, b);
        for cand in [segment(a, c), segment(b, c)] {
            if cand.0.dot(cand.0) < best.0.dot(best.0) {
                best = cand;
            }
        }
        return best;
    }
    let den = 1.0 / sum;
    (a + ab * (vb * den) + ac * (vc * den), vec![a, b, c])
}

/// A convex item of the proof: a slab, as the half-spaces `n . p <= q`
/// that hold it and its corners.
#[derive(Debug, Clone)]
struct Slab {
    corners: Vec<Vec3>,
    planes: Vec<(Vec3, f64)>,
    lo: Vec3,
    hi: Vec3,
    /// A triangle thinner than a thousandth of its length: its slab is its prism.
    thin: bool,
}

fn support_of(corners: &[Vec3], d: Vec3) -> Vec3 {
    let mut best = corners.first().copied().unwrap_or(Vec3::ZERO);
    let mut most = best.dot(d);
    for c in corners {
        let x = c.dot(d);
        if x > most {
            most = x;
            best = *c;
        }
    }
    best
}

/// The corners of the polytope of the half-spaces `n . p <= q`, and
/// whether a triple of planes was left out for being nearly, but not
/// exactly, parallel (a sliver): the corners are then not all found.
fn vertices(planes: &[(Vec3, f64)]) -> (Vec<Vec3>, bool) {
    let mut out: Vec<Vec3> = Vec::new();
    let mut near = false;
    for (i, a) in planes.iter().enumerate() {
        for (j, b) in planes.iter().enumerate().skip(i + 1) {
            for c in planes.iter().skip(j + 1) {
                let det = a.0.dot(b.0.cross(c.0));
                if det.abs() < 1e-12 {
                    near |= det.abs() > 1e-15;
                    continue;
                }
                let x = (b.0.cross(c.0) * a.1 + c.0.cross(a.0) * b.1 + a.0.cross(b.0) * c.1)
                    * (1.0 / det);
                if planes.iter().all(|(n, q)| n.dot(x) <= q + 1e-9)
                    && !out.iter().any(|y| (*y - x).length() < 1e-12)
                {
                    out.push(x);
                }
            }
        }
    }
    (out, near)
}

fn extent(points: &[Vec3]) -> (Vec3, Vec3) {
    let mut lo = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
    let mut hi = -lo;
    for p in points {
        lo = Vec3::new(lo.x.min(p.x), lo.y.min(p.y), lo.z.min(p.z));
        hi = Vec3::new(hi.x.max(p.x), hi.y.max(p.y), hi.z.max(p.z));
    }
    (lo, hi)
}

impl Slab {
    /// The slab of the half-spaces: `None` when it is empty. When corners
    /// were left out for being those of a sliver, `fallback` (a convex
    /// hull that holds the slab) stands for its corners, so the slab is
    /// never taken smaller than it is.
    fn new(planes: Vec<(Vec3, f64)>, fallback: &[Vec3], thin: bool) -> Option<Self> {
        let (mut corners, near) = vertices(&planes);
        // Corners that cannot be found are not an empty slab: the triangle's
        // prism, which holds it, stands for them, so it is never taken
        // smaller than it is.
        if thin || near || corners.len() < 4 {
            corners = fallback.to_vec();
        }
        if corners.len() < 4 {
            return None;
        }
        let (lo, hi) = extent(&corners);
        Some(Self {
            corners,
            planes,
            lo,
            hi,
            thin,
        })
    }

    /// The slab of triangle `t` (counter-clockwise from outside) with
    /// error `e`: the points `allowed - e` or more below its plane, no
    /// more than the layer and `e` below it, inside its prism (less
    /// [`SIDE_MARGIN`]) and `allowed` below the plane of each of its
    /// convex neighbours `clips`.
    fn of(
        t: &[Point3; 3],
        e: f64,
        allowed: f64,
        layer: f64,
        clips: &[(Vec3, f64)],
    ) -> Option<Self> {
        let [a, b, c] = t.map(v);
        let n = unit((b - a).cross(c - a))?;
        let h = n.dot(a);
        let mut planes: Vec<(Vec3, f64)> =
            vec![(n, h - (allowed - e)), (-n, -(h - layer - e) - SIDE_MARGIN)];
        for (p, q) in [(a, b), (b, c), (c, a)] {
            if let Some(s) = unit(n.cross(q - p)) {
                // The side's outward normal, the margin taken inside.
                planes.push((-s, -s.dot(p) - SIDE_MARGIN));
            }
        }
        // The neighbours' planes that cut the prism's region at all, the
        // nearest first: one left out only makes the slab larger.
        let centre = (a + b + c) * (1.0 / 3.0);
        let floor = [a, b, c].map(|p| p - n * (layer + e));
        let mut relevant: Vec<(f64, Vec3, f64)> = clips
            .iter()
            .filter(|(m, q)| {
                [a, b, c]
                    .iter()
                    .chain(floor.iter())
                    .any(|p| m.dot(*p) > q + 1e-9)
            })
            .map(|(m, q)| (q - m.dot(centre), *m, *q))
            .collect();
        relevant.sort_by(|x, y| x.0.total_cmp(&y.0));
        planes.extend(
            relevant
                .into_iter()
                .take(MOST_CLIPS)
                .map(|(_, m, q)| (m, q)),
        );
        // The triangle's whole prism holds the slab, whatever the clips.
        let top = [a, b, c].map(|p| p - n * (allowed - e));
        let prism: Vec<Vec3> = top.iter().chain(floor.iter()).copied().collect();
        // A triangle thinner than a thousandth of its length has corners
        // that plane arithmetic finds only roughly: its prism is the slab.
        let longest = (b - a).length().max((c - b).length()).max((a - c).length());
        let thin = (b - a).cross(c - a).length() < 1e-3 * longest * longest;
        Self::new(planes, &prism, thin)
    }
}

#[derive(Debug, Clone)]
struct Node {
    lo: Vec3,
    hi: Vec3,
    /// The children, or the first slab and how many, for a leaf.
    kind: Kind,
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Inner(u32, u32),
    Leaf(u32, u32),
}

/// A bounding volume hierarchy over the slabs.
#[derive(Debug)]
struct Tree {
    nodes: Vec<Node>,
    slabs: Vec<Slab>,
}

impl Tree {
    fn build(mut slabs: Vec<Slab>) -> Self {
        let mut nodes = Vec::new();
        let n = slabs.len();
        if n > 0 {
            Self::split(&mut nodes, &mut slabs, 0, n);
        }
        Self { nodes, slabs }
    }

    fn split(nodes: &mut Vec<Node>, slabs: &mut [Slab], first: usize, count: usize) -> u32 {
        let mut lo = Vec3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut hi = -lo;
        for s in slabs.iter().skip(first).take(count) {
            lo = Vec3::new(lo.x.min(s.lo.x), lo.y.min(s.lo.y), lo.z.min(s.lo.z));
            hi = Vec3::new(hi.x.max(s.hi.x), hi.y.max(s.hi.y), hi.z.max(s.hi.z));
        }
        let id = u32::try_from(nodes.len()).unwrap_or(u32::MAX);
        let first32 = u32::try_from(first).unwrap_or(u32::MAX);
        let count32 = u32::try_from(count).unwrap_or(u32::MAX);
        nodes.push(Node {
            lo,
            hi,
            kind: Kind::Leaf(first32, count32),
        });
        if count > 4 {
            let size = hi - lo;
            let k = if size.x >= size.y && size.x >= size.z {
                0
            } else if size.y >= size.z {
                1
            } else {
                2
            };
            if let Some(part) = slabs.get_mut(first..first + count) {
                part.sort_by(|a, b| {
                    component(a.lo + a.hi, k).total_cmp(&component(b.lo + b.hi, k))
                });
            }
            let half = count / 2;
            let l = Self::split(nodes, slabs, first, half);
            let r = Self::split(nodes, slabs, first + half, count - half);
            if let Some(node) = nodes.get_mut(id as usize) {
                node.kind = Kind::Inner(l, r);
            }
        }
        id
    }
}

/// Whether the boxes overlap.
fn overlap(alo: Vec3, ahi: Vec3, blo: Vec3, bhi: Vec3) -> bool {
    alo.x <= bhi.x
        && ahi.x >= blo.x
        && alo.y <= bhi.y
        && ahi.y >= blo.y
        && alo.z <= bhi.z
        && ahi.z >= blo.z
}

/// The proof of the moves of one operation.
#[derive(Debug)]
pub(crate) struct MoveProof {
    tool: SupportTool,
    tree: Tree,
    /// The largest triangle error: a slab's floor lies that much deeper.
    largest_error: f64,
    allowed: f64,
}

impl MoveProof {
    /// How much deeper than the layer a slab's floor can lie.
    pub(crate) fn largest_error(&self) -> f64 {
        self.largest_error
    }

    /// The proof for the triangles `gap` with the tool `cover`, a move
    /// being within `allowed` of the surface, counting down to `layer`.
    /// Built in parallel, each triangle alone, in order (NFR-06).
    pub(crate) fn new(
        gap: &GapTriangles,
        cover: &RevolvedProfile,
        allowed: f64,
        layer: f64,
    ) -> Self {
        let neighbours = Self::neighbours(gap);
        let ids: Vec<usize> = (0..gap.mesh.triangles.len()).collect();
        let made = parallel::map_in_order(&ids, |&i| {
            let t = gap.mesh.triangle(i)?;
            let e = gap.errors.get(i).copied().unwrap_or(0.0);
            let clips: Vec<(Vec3, f64)> = neighbours
                .get(i)
                .map(|all| {
                    all.iter()
                        .filter(|(_, _, convex)| *convex)
                        .map(|(m, d, _)| (*m, d - allowed))
                        .collect()
                })
                .unwrap_or_default();
            Slab::of(&t, e, allowed, layer, &clips)
        });
        Self {
            tool: SupportTool::new(cover),
            tree: Tree::build(made.into_iter().flatten().collect()),
            largest_error: gap.errors.iter().copied().fold(0.0, f64::max),
            allowed,
        }
    }

    /// Each triangle's convex neighbours, found within its own surface.
    fn neighbours(gap: &GapTriangles) -> Vec<Vec<(Vec3, f64, bool)>> {
        let count = gap.mesh.triangles.len();
        let split = gap.second_from.min(count);
        if split == count {
            return crate::gap::convex_neighbours(&gap.mesh);
        }
        // Each group keeps only its own vertices, as the gap queries'
        // tolerance for a convex edge is taken from them alone.
        let part = |range: std::ops::Range<usize>| {
            let mut map: BTreeMap<u32, u32> = BTreeMap::new();
            let mut vertices = Vec::new();
            let mut triangles = Vec::new();
            for t in gap.mesh.triangles.get(range).unwrap_or_default() {
                let mut out = [0_u32; 3];
                for (o, i) in out.iter_mut().zip(t) {
                    *o = *map.entry(*i).or_insert_with(|| {
                        vertices.push(gap.mesh.vertices.get(*i as usize).copied());
                        u32::try_from(vertices.len() - 1).unwrap_or(u32::MAX)
                    });
                }
                triangles.push(out);
            }
            TriangleMesh {
                vertices: vertices
                    .into_iter()
                    .map(|p| p.unwrap_or(Point3::ORIGIN))
                    .collect(),
                triangles,
            }
        };
        let mut all = crate::gap::convex_neighbours(&part(0..split));
        all.extend(crate::gap::convex_neighbours(&part(split..count)));
        all
    }

    /// Whether `body` is clear of every slab it may meet.
    fn clear(&self, body: &Body<'_>) -> bool {
        let (blo, bhi) = body.bounds();
        let centre = (blo + bhi) * 0.5;
        let mut stack: Vec<u32> = if self.tree.nodes.is_empty() {
            Vec::new()
        } else {
            vec![0]
        };
        while let Some(i) = stack.pop() {
            let Some(node) = self.tree.nodes.get(i as usize) else {
                continue;
            };
            if !overlap(node.lo, node.hi, blo, bhi) {
                continue;
            }
            match node.kind {
                Kind::Inner(l, r) => {
                    stack.push(r);
                    stack.push(l);
                }
                Kind::Leaf(first, count) => {
                    let from = first as usize;
                    let Some(slabs) = self.tree.slabs.get(from..from + count as usize) else {
                        return false;
                    };
                    for slab in slabs {
                        if !Self::apart(body, slab, (blo, bhi), centre) {
                            return false;
                        }
                    }
                }
            }
        }
        true
    }

    /// Whether `body` and `slab` are apart: by a plane of the slab, else
    /// by GJK, else by GJK on the slab clipped to the body's box.
    fn apart(body: &Body<'_>, slab: &Slab, (blo, bhi): (Vec3, Vec3), centre: Vec3) -> bool {
        if !overlap(slab.lo, slab.hi, blo, bhi) {
            return true;
        }
        if slab
            .planes
            .iter()
            .any(|(n, q)| n.dot(body.support(-*n)) > q + 1e-12)
        {
            return true;
        }
        let run = |corners: &[Vec3]| {
            let s = |d: Vec3| body.support(d) - support_of(corners, -d);
            let c = corners.iter().fold(Vec3::ZERO, |acc, p| acc + *p)
                * (1.0 / corners.len().max(1) as f64);
            gjk(&s, centre - c)
        };
        match run(&slab.corners) {
            Overlap::Apart => true,
            Overlap::Meet => false,
            Overlap::Unknown => {
                // A long sliver GJK cannot decide: clip it to the body's
                // box (nothing left means apart) and decide the piece. The
                // corners of a thin triangle's clipped piece are not found
                // for certain, so it is not proven apart.
                if slab.thin {
                    return false;
                }
                let mut planes = slab.planes.clone();
                for (e, hi, lo) in [
                    (Vec3::new(1.0, 0.0, 0.0), bhi.x, blo.x),
                    (Vec3::new(0.0, 1.0, 0.0), bhi.y, blo.y),
                    (Vec3::new(0.0, 0.0, 1.0), bhi.z, blo.z),
                ] {
                    planes.push((e, hi));
                    planes.push((-e, -lo));
                }
                let (clipped, near) = vertices(&planes);
                // Too few corners may be corners missed: not read as apart.
                if clipped.len() < 4 {
                    return false;
                }
                !near && run(&clipped) == Overlap::Apart
            }
        }
    }

    /// Whether `motion` is proven within the allowance, polling `cancelled`
    /// between stretches.
    #[cfg(test)]
    pub(crate) fn proves(&self, motion: &Motion, cancelled: &dyn Fn() -> bool) -> Proven {
        match self.settle(motion, cancelled) {
            Settled::Yes => Proven::Yes,
            Settled::No(_) => Proven::No,
            Settled::Cancelled => Proven::Cancelled,
        }
    }

    /// Whether `motion` is proven within the allowance, and where it first
    /// fails when it is not.
    pub(crate) fn settle(&self, motion: &Motion, cancelled: &dyn Fn() -> bool) -> Settled {
        let mut stack = vec![(0.0_f64, 1.0_f64)];
        let mut taken = 0_usize;
        while let Some((fa, fb)) = stack.pop() {
            if cancelled() {
                return Settled::Cancelled;
            }
            let df = fb - fa;
            let e = motion.sagitta(df);
            if e > SAGITTA_SHARE * self.allowed {
                let fm = 0.5 * (fa + fb);
                stack.push((fm, fb));
                stack.push((fa, fm));
                continue;
            }
            taken += 1;
            let body = Body {
                tool: &self.tool,
                a: motion.pose(fa),
                b: motion.pose(fb),
                grow: e + ROUNDING,
            };
            if self.clear(&body) {
                continue;
            }
            if df * motion.travel < MIN_TRAVEL || taken > MAX_STRETCHES {
                return Settled::No(0.5 * (fa + fb));
            }
            let fm = 0.5 * (fa + fb);
            stack.push((fm, fb));
            stack.push((fa, fm));
        }
        Settled::Yes
    }
}

#[cfg(test)]
mod tests;
