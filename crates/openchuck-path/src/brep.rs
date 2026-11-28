// SPDX-License-Identifier: AGPL-3.0-or-later
//! Exact B-rep faces as a [`SurfaceSource`] (requirement IMP-02; spike SP-9,
//! decision record 0017 items 2 and 3; work breakdown slice 11).
//!
//! An [`ExactFace`] is built from an [`openchuck_types::brep::BrepFace`] and
//! implements [`ParametricFace`] in pure Rust: closed forms for the plane,
//! cylinder, cone, sphere and torus, and a clamped rational B-spline
//! evaluator for everything else. [`BrepSurface`] holds the faces of a
//! [`BrepModel`] (all of them, or a selection) and implements
//! [`SurfaceSource`]. No kernel type is involved.
//!
//! # Conventions
//!
//! - Analytic faces use the parametrisation in the `openchuck_types::brep`
//!   module documentation. The frame's `y` is used exactly as given, never
//!   recomputed as `z x x`, so mirrored (left-handed) frames work: the
//!   surface normal is `du x dv`, which points inward for a mirrored frame,
//!   and is flipped when the face is `reversed`.
//! - The trim test is even-odd over the trim loops in (u, v). Periodic
//!   parameters (u of every revolved surface, v of the torus) are wrapped
//!   into the face's parameter box, and the loops are also tested shifted by
//!   one period, so a face that straddles the seam is classified correctly.
//!   A face with no loops is its whole parameter box. The loop segments
//!   are bucketed in strips of v, so a test reads only its strip's segments
//!   (the `trim` module; lane STEPALL-X1, decision 0260).
//! - The closest point of a trimmed face is the closed-form or searched
//!   closest point of the surface when that lies on the face, otherwise the
//!   nearer of the face's inside points and the closest point on the trim
//!   loops (the polylines, mapped to the surface: as accurate as the
//!   polylines are, which is the import's tolerance). The loops are searched
//!   by a branch and bound on each segment image's bounds (a ball from the
//!   surface's speed bounds and a capsule about its chord from its second
//!   derivative bounds), which cannot pick the wrong end of a segment that
//!   closes on itself (OI-839).
//! - B-spline closest points are a branch and bound over a tree of Bezier
//!   cells (the `hull` module), each held by the boxes of its control points,
//!   to [`SEARCH_TOLERANCE`]; a damped (Levenberg-Marquardt) Gauss-Newton
//!   from promising cells tightens the bound, and the answer is refined by it
//!   and, near a pole, by a derivative-free pattern search and the parameter
//!   grid's seeds (OI-72: undamped Gauss-Newton stalled there, worst 0.48
//!   mm). A seed only speeds the search up; the cells decide the answer.
//! - Face bounding boxes are conservative: the control-point hull for
//!   B-splines, a sampled box widened by 2 % of its diagonal or by half a
//!   sampling step weighted by the speed bounds, whichever is more, for
//!   analytic faces. They only prune; answers do not depend on them.
//! - Everything is deterministic and single-threaded (NFR-06).
//!
//! # Tool drops
//!
//! Tool-centre solving on exact faces is not settled by SP-9 (open item
//! OI-81). [`BrepSurface::drop_tool`](SurfaceSource::drop_tool) therefore
//! drops the tool onto the joined tessellation through [`MeshSurface`]; its
//! error is the tessellation's.

mod bound;
mod drop;
mod enclosure;
mod hull;
mod outline;
#[cfg(test)]
mod tests;
mod trim;

pub use drop::DROP_TOLERANCE;
pub use enclosure::{ANALYTIC_EXCESS, Enclosure, SPLINE_TARGET, enclose};

use std::borrow::Cow;
use std::cmp::Ordering;
use std::collections::BinaryHeap;

use std::f64::consts::{PI, TAU};

use openchuck_types::brep::{BSplinePatch, BrepFace, BrepModel, FaceId, Frame, Surface};
use openchuck_types::geometry::{Aabb, Point3, UnitVec3, Vec3};
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::profile::{ProfilePiece, RevolvedProfile};

use crate::cutter::{Contact, ToolLine};
use crate::error::{PathError, Result};
use crate::holes::{Hole, find_holes};
use crate::surface::{
    FaceClosest, FacePosition, FaceRef, MeshSurface, ParametricFace, RayHit, SurfacePoint,
    SurfaceSource, Uv,
};

fn bad(face: u32, what: impl std::fmt::Display) -> PathError {
    PathError::Surface(format!("face {face}: {what}"))
}

fn dist2(a: Point3, b: Point3) -> f64 {
    let d = a - b;
    d.dot(d)
}

fn at(s: &[f64], i: usize) -> f64 {
    s.get(i).copied().unwrap_or(f64::NAN)
}

fn put(s: &mut [f64], i: usize, v: f64) {
    if let Some(x) = s.get_mut(i) {
        *x = v;
    }
}

fn same(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-12 * (1.0 + a.abs())
}

fn wrap(x: f64, lo: f64, period: f64) -> f64 {
    lo + (x - lo).rem_euclid(period)
}

// ---------------------------------------------------------------------------
// Real roots of a polynomial and a stable quadratic.

fn quad_roots(a: f64, b: f64, c: f64, out: &mut Vec<f64>) {
    if a.abs() < 1e-14 {
        if b.abs() > 1e-14 {
            out.push(-c / b);
        }
        return;
    }
    let disc = b * b - 4.0 * a * c;
    if disc < 0.0 {
        return;
    }
    let s = disc.sqrt();
    let q = -0.5 * (b + if b < 0.0 { -s } else { s });
    out.push(q / a);
    if q.abs() > 0.0 {
        out.push(c / q);
    }
}

fn poly_eval(c: &[f64], x: f64) -> (f64, f64) {
    let mut v = 0.0;
    let mut mag = 0.0;
    for k in c.iter().rev() {
        v = v * x + k;
        mag = mag * x.abs() + k.abs();
    }
    (v, mag)
}

/// Real roots of `c[0] + c[1] x + ...` (ascending), by isolating them between
/// the roots of the derivative. Double roots (grazing contacts) are kept.
fn real_roots(c: &[f64]) -> Vec<f64> {
    let top = c.iter().fold(0.0_f64, |m, k| m.max(k.abs()));
    let mut n = c.len();
    while n > 0 && at(c, n - 1).abs() <= 1e-14 * top {
        n -= 1;
    }
    let c = c.get(..n).unwrap_or(&[]);
    match n {
        0 | 1 => Vec::new(),
        2 => vec![-at(c, 0) / at(c, 1)],
        3 => {
            let mut out = Vec::new();
            quad_roots(at(c, 2), at(c, 1), at(c, 0), &mut out);
            out.sort_by(f64::total_cmp);
            out
        }
        _ => {
            let deriv: Vec<f64> = c
                .iter()
                .enumerate()
                .skip(1)
                .map(|(i, k)| k * i as f64)
                .collect();
            let crit = real_roots(&deriv);
            let lead = at(c, n - 1);
            let bound = 1.0
                + c.iter()
                    .take(n - 1)
                    .fold(0.0_f64, |m, k| m.max((k / lead).abs()));
            let mut pts = vec![-bound];
            pts.extend(crit.iter().copied().filter(|x| x.abs() < bound));
            pts.push(bound);
            let mut out = Vec::new();
            for (i, w) in pts.windows(2).enumerate() {
                let (a, b) = (at(w, 0), at(w, 1));
                let (fa, _) = poly_eval(c, a);
                let (fb, _) = poly_eval(c, b);
                if i > 0 {
                    let (f, mag) = poly_eval(c, a);
                    if f.abs() <= 1e-13 * mag && f.abs() > 0.0 {
                        out.push(a); // a grazing (double) root at a critical point
                    }
                }
                if fa.abs() <= 0.0 {
                    out.push(a);
                } else if fa * fb < 0.0 {
                    let (mut lo, mut hi, mut flo) = (a, b, fa);
                    for _ in 0..200 {
                        let mid = 0.5 * (lo + hi);
                        if mid <= lo || mid >= hi {
                            break;
                        }
                        let (fm, _) = poly_eval(c, mid);
                        if fm * flo <= 0.0 {
                            hi = mid;
                        } else {
                            lo = mid;
                            flo = fm;
                        }
                    }
                    out.push(0.5 * (lo + hi));
                }
            }
            out.sort_by(f64::total_cmp);
            out.dedup_by(|a, b| (*a - *b).abs() <= 1e-12 * (1.0 + b.abs()));
            out
        }
    }
}

// ---------------------------------------------------------------------------
// Small dense solves.

fn solve2(a: [[f64; 2]; 2], b: [f64; 2]) -> Option<[f64; 2]> {
    let [[a00, a01], [a10, a11]] = a;
    let det = a00 * a11 - a01 * a10;
    if !det.is_finite() || det.abs() <= 1e-300 {
        return None;
    }
    let [b0, b1] = b;
    Some([(b0 * a11 - a01 * b1) / det, (a00 * b1 - a10 * b0) / det])
}

fn solve3(a: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let [[a, b_, c], [d, e, f], [g, h, i]] = a;
    let [b0, b1, b2] = b;
    let det = a * (e * i - f * h) - b_ * (d * i - f * g) + c * (d * h - e * g);
    if !det.is_finite() || det.abs() <= 1e-300 {
        return None;
    }
    let x = b0 * (e * i - f * h) - b_ * (b1 * i - f * b2) + c * (b1 * h - e * b2);
    let y = a * (b1 * i - f * b2) - b0 * (d * i - f * g) + c * (d * b2 - b1 * g);
    let z = a * (e * b2 - b1 * h) - b_ * (d * b2 - b1 * g) + b0 * (d * h - e * g);
    Some([x / det, y / det, z / det])
}

// ---------------------------------------------------------------------------
// Analytic surfaces.

#[derive(Debug, Clone, Copy)]
struct Axes {
    o: Point3,
    x: Vec3,
    y: Vec3,
    z: Vec3,
    /// +1 for a right-handed frame, -1 for a mirrored one.
    hand: f64,
}

impl Axes {
    fn new(face: u32, f: &Frame) -> Result<Self> {
        let ok = |v: Vec3| v.is_finite() && (v.length() - 1.0).abs() < 1e-6;
        if !f.origin.is_finite() || !ok(f.x) || !ok(f.y) || !ok(f.z) {
            return Err(bad(face, "the frame must be finite with unit axes"));
        }
        if f.x.dot(f.y).abs() > 1e-6 || f.x.dot(f.z).abs() > 1e-6 || f.y.dot(f.z).abs() > 1e-6 {
            return Err(bad(face, "the frame axes must be orthogonal"));
        }
        let hand = if f.x.cross(f.y).dot(f.z) >= 0.0 {
            1.0
        } else {
            -1.0
        };
        Ok(Self {
            o: f.origin,
            x: f.x,
            y: f.y,
            z: f.z,
            hand,
        })
    }

    fn radial(&self, u: f64) -> Vec3 {
        self.x * u.cos() + self.y * u.sin()
    }

    fn dradial(&self, u: f64) -> Vec3 {
        self.x * (-u.sin()) + self.y * u.cos()
    }

    fn local(&self, p: Point3) -> (f64, f64, f64) {
        let d = p - self.o;
        (d.dot(self.x), d.dot(self.y), d.dot(self.z))
    }
}

#[derive(Debug, Clone, Copy)]
enum Quad {
    Plane,
    Cylinder { r: f64 },
    Cone { r: f64, a: f64 },
    Sphere { r: f64 },
    Torus { major: f64, minor: f64 },
}

#[derive(Debug, Clone, Copy)]
struct Analytic {
    ax: Axes,
    quad: Quad,
}

impl Analytic {
    fn revolved(&self) -> bool {
        !matches!(self.quad, Quad::Plane)
    }

    fn periods(&self) -> (Option<f64>, Option<f64>) {
        match self.quad {
            Quad::Plane => (None, None),
            Quad::Torus { .. } => (Some(TAU), Some(TAU)),
            _ => (Some(TAU), None),
        }
    }

    fn d1(&self, u: f64, v: f64) -> (Point3, Vec3, Vec3) {
        let ax = &self.ax;
        let (rad, drad) = (ax.radial(u), ax.dradial(u));
        match self.quad {
            Quad::Plane => (ax.o + ax.x * u + ax.y * v, ax.x, ax.y),
            Quad::Cylinder { r } => (ax.o + rad * r + ax.z * v, drad * r, ax.z),
            Quad::Cone { r, a } => {
                let (s, c) = a.sin_cos();
                let w = r + v * s;
                (
                    ax.o + rad * w + ax.z * (v * c),
                    drad * w,
                    rad * s + ax.z * c,
                )
            }
            Quad::Sphere { r } => {
                let (s, c) = v.sin_cos();
                (
                    ax.o + rad * (r * c) + ax.z * (r * s),
                    drad * (r * c),
                    rad * (-r * s) + ax.z * (r * c),
                )
            }
            Quad::Torus { major, minor } => {
                let (s, c) = v.sin_cos();
                let w = major + minor * c;
                (
                    ax.o + rad * w + ax.z * (minor * s),
                    drad * w,
                    rad * (-minor * s) + ax.z * (minor * c),
                )
            }
        }
    }

    /// `du x dv` as a unit vector in closed form, defined at the sphere's
    /// poles; `None` at a cone's apex.
    fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        let ax = &self.ax;
        let n = match self.quad {
            Quad::Plane => ax.z,
            Quad::Cylinder { .. } => ax.radial(u),
            Quad::Cone { r, a } => {
                let (s, c) = a.sin_cos();
                let w = r + v * s;
                if w.abs() <= 1e-12 * (1.0 + r.abs()) {
                    return None;
                }
                (ax.radial(u) * c - ax.z * s) * w.signum()
            }
            Quad::Sphere { .. } => {
                let (s, c) = v.sin_cos();
                let n = ax.radial(u) * c + ax.z * s;
                if c < -1e-9 { -n } else { n }
            }
            Quad::Torus { major, minor } => {
                let (s, c) = v.sin_cos();
                let w = major + minor * c;
                (ax.radial(u) * c + ax.z * s) * if w < 0.0 { -1.0 } else { 1.0 }
            }
        };
        Some(n * self.ax.hand)
    }

    /// (u, v) of a point known to lie on the surface.
    fn uv_of(&self, p: Point3) -> (f64, f64) {
        let (lx, ly, lz) = self.ax.local(p);
        let u = ly.atan2(lx);
        let rho = lx.hypot(ly);
        match self.quad {
            Quad::Plane => (lx, ly),
            Quad::Cylinder { .. } => (u, lz),
            Quad::Cone { r, a } => {
                let (s, c) = a.sin_cos();
                let v = lz / c;
                if r + v * s < 0.0 { (u + PI, v) } else { (u, v) }
            }
            Quad::Sphere { .. } => (u, lz.atan2(rho)),
            Quad::Torus { major, .. } => (u, lz.atan2(rho - major)),
        }
    }

    /// Closest-point candidates of the whole surface, as (u, v); and whether
    /// the point is on the axis (u arbitrary).
    fn project(&self, p: Point3, scale: f64) -> (Vec<(f64, f64)>, bool) {
        let (lx, ly, lz) = self.ax.local(p);
        let u = ly.atan2(lx);
        let rho = lx.hypot(ly);
        let on_axis = self.revolved() && rho <= 1e-10 * (1.0 + scale);
        let c = match self.quad {
            Quad::Plane => vec![(lx, ly)],
            Quad::Cylinder { .. } => vec![(u, lz)],
            Quad::Cone { r, a } => {
                let (s, c) = a.sin_cos();
                vec![
                    (u, (rho - r) * s + lz * c),
                    (u + PI, -(rho + r) * s + lz * c),
                ]
            }
            Quad::Sphere { .. } => vec![(u, lz.atan2(rho))],
            Quad::Torus { major, .. } => vec![(u, lz.atan2(rho - major))],
        };
        (c, on_axis)
    }

    /// Parameters t of every intersection of the ray with the (untrimmed)
    /// surface, unsorted and unfiltered.
    fn ray_ts(&self, o: Point3, d: Vec3) -> Vec<f64> {
        let (px, py, pz) = self.ax.local(o);
        let dx = d.dot(self.ax.x);
        let dy = d.dot(self.ax.y);
        let dz = d.dot(self.ax.z);
        let mut ts = Vec::new();
        match self.quad {
            Quad::Plane => {
                if dz.abs() > 1e-14 {
                    ts.push(-pz / dz);
                }
            }
            Quad::Cylinder { r } => quad_roots(
                dx * dx + dy * dy,
                2.0 * (px * dx + py * dy),
                px * px + py * py - r * r,
                &mut ts,
            ),
            Quad::Cone { r, a } => {
                let k = a.tan();
                let c0 = r + k * pz;
                quad_roots(
                    dx * dx + dy * dy - k * k * dz * dz,
                    2.0 * (px * dx + py * dy - c0 * k * dz),
                    px * px + py * py - c0 * c0,
                    &mut ts,
                );
            }
            Quad::Sphere { r } => quad_roots(
                1.0,
                2.0 * (px * dx + py * dy + pz * dz),
                px * px + py * py + pz * pz - r * r,
                &mut ts,
            ),
            Quad::Torus { major, minor } => {
                // (|x|^2 + R^2 - r^2)^2 = 4 R^2 (x^2 + y^2), a quartic in t.
                let a2 = dx * dx + dy * dy + dz * dz;
                let a1 = 2.0 * (px * dx + py * dy + pz * dz);
                let a0 = px * px + py * py + pz * pz + major * major - minor * minor;
                let k = 4.0 * major * major;
                let c = [
                    a0 * a0 - k * (px * px + py * py),
                    2.0 * a1 * a0 - k * 2.0 * (px * dx + py * dy),
                    a1 * a1 + 2.0 * a2 * a0 - k * (dx * dx + dy * dy),
                    2.0 * a2 * a1,
                    a2 * a2,
                ];
                ts = real_roots(&c);
            }
        }
        ts
    }
}

// ---------------------------------------------------------------------------
// Rational B-splines.

#[derive(Debug, Clone)]
struct Nurbs {
    pu: usize,
    pv: usize,
    nu: usize,
    nv: usize,
    uk: Vec<f64>,
    vk: Vec<f64>,
    poles: Vec<Point3>,
    w: Vec<f64>,
    /// Typical lengths of the first derivatives, for the degeneracy tests.
    scale_u: f64,
    scale_v: f64,
    /// Bounds on the first and second derivatives over the whole patch.
    bounds: bound::Derivatives,
    /// The crease knots in u and in v (see [`Nurbs::creases`]).
    creases_u: Vec<f64>,
    creases_v: Vec<f64>,
}

impl Nurbs {
    /// The interior knots of `k` (degree `deg`, `n` poles) repeated at
    /// least `deg` times: where the patch may have a crease (it is only
    /// continuous there), so its normal jumps.
    fn creases(k: &[f64], deg: usize, n: usize) -> Vec<f64> {
        let (lo, hi) = (at(k, deg), at(k, n));
        let mut out: Vec<f64> = Vec::new();
        let mut i = deg + 1;
        while i < n {
            let x = at(k, i);
            let mut m = 1;
            while i + m < n && same(at(k, i + m), x) {
                m += 1;
            }
            if m >= deg && x > lo && x < hi {
                out.push(x);
            }
            i += m;
        }
        out
    }

    /// Whether the parameter box `[u0, u1, v0, v1]` has an edge on a crease
    /// line of the patch.
    fn touches_crease(&self, b: [f64; 4]) -> bool {
        let on = |x: f64, creases: &[f64]| creases.iter().any(|c| same(*c, x));
        on(b[0], &self.creases_u)
            || on(b[1], &self.creases_u)
            || on(b[2], &self.creases_v)
            || on(b[3], &self.creases_v)
    }
}

fn span(k: &[f64], deg: usize, n: usize, u: f64) -> usize {
    if u >= at(k, n) {
        return n - 1;
    }
    if u <= at(k, deg) {
        return deg;
    }
    let (mut lo, mut hi) = (deg, n);
    while hi - lo > 1 {
        let mid = (lo + hi) / 2;
        if u < at(k, mid) {
            hi = mid;
        } else {
            lo = mid;
        }
    }
    lo
}

/// The most basis functions of one span: degree 24 and below.
const MAX_ORDER: usize = 25;

/// The non-zero basis functions at `u` and their derivatives (Piegl and
/// Tiller A2.2, with the derivative from the degree `deg - 1` functions the
/// same pass leaves one step before the end), on the stack.
fn basis(k: &[f64], deg: usize, sp: usize, u: f64) -> ([f64; MAX_ORDER], [f64; MAX_ORDER]) {
    let deg = deg.min(MAX_ORDER - 1);
    let mut n = [0.0; MAX_ORDER];
    let mut lower = [0.0; MAX_ORDER];
    let mut left = [0.0; MAX_ORDER];
    let mut right = [0.0; MAX_ORDER];
    put(&mut n, 0, 1.0);
    for j in 1..=deg {
        if j == deg {
            lower = n;
        }
        put(&mut left, j, u - at(k, sp + 1 - j));
        put(&mut right, j, at(k, sp + j) - u);
        let mut saved = 0.0;
        for r in 0..j {
            let t = at(&n, r) / (at(&right, r + 1) + at(&left, j - r));
            put(&mut n, r, saved + at(&right, r + 1) * t);
            saved = at(&left, j - r) * t;
        }
        put(&mut n, j, saved);
    }
    let mut d1 = [0.0; MAX_ORDER];
    if deg > 0 {
        for r in 0..=deg {
            let i = sp + r - deg;
            let mut d = 0.0;
            if r >= 1 {
                let den = at(k, i + deg) - at(k, i);
                if den > 0.0 {
                    d += at(&lower, r - 1) / den;
                }
            }
            if r < deg {
                let den = at(k, i + deg + 1) - at(k, i + 1);
                if den > 0.0 {
                    d -= at(&lower, r) / den;
                }
            }
            put(&mut d1, r, d * deg as f64);
        }
    }
    (n, d1)
}

impl Nurbs {
    fn new(face: u32, p: &BSplinePatch) -> Result<Self> {
        p.validate().map_err(|e| bad(face, e))?;
        let (pu, pv) = (p.degree_u as usize, p.degree_v as usize);
        let (nu, nv) = (p.poles_u as usize, p.poles_v as usize);
        if pu > 24 || pv > 24 {
            return Err(bad(face, "b-spline degree above 24 is not supported"));
        }
        let clamped = |k: &[f64], deg: usize, n: usize| {
            k.iter().take(deg + 1).all(|x| same(*x, at(k, 0)))
                && (n..n + deg + 1).all(|i| same(at(k, i), at(k, n)))
                && at(k, n) > at(k, deg)
        };
        if !clamped(&p.knots_u, pu, nu) || !clamped(&p.knots_v, pv, nv) {
            return Err(bad(
                face,
                "the knot vectors must be clamped with a non-empty domain",
            ));
        }
        let mut n = Self {
            pu,
            pv,
            nu,
            nv,
            uk: p.knots_u.clone(),
            vk: p.knots_v.clone(),
            poles: p.poles.clone(),
            w: p.weights.clone(),
            scale_u: 1.0,
            scale_v: 1.0,
            bounds: bound::Derivatives::default(),
            creases_u: Self::creases(&p.knots_u, pu, nu),
            creases_v: Self::creases(&p.knots_v, pv, nv),
        };
        let hull = Self::hull(&n.poles);
        let diag = (hull.max - hull.min).length().max(1e-12);
        let (u0, u1) = n.u_domain();
        let (v0, v1) = n.v_domain();
        n.scale_u = diag / (u1 - u0);
        n.scale_v = diag / (v1 - v0);
        let hom: Vec<[f64; 4]> = n
            .poles
            .iter()
            .zip(&n.w)
            .map(|(p, &w)| [p.x * w, p.y * w, p.z * w, w])
            .collect();
        n.bounds = bound::derivatives((pu, pv), (nu, nv), (&n.uk, &n.vk), &hom);
        Ok(n)
    }

    fn hull(points: &[Point3]) -> Aabb {
        let mut min = Point3::new(f64::INFINITY, f64::INFINITY, f64::INFINITY);
        let mut max = Point3::new(f64::NEG_INFINITY, f64::NEG_INFINITY, f64::NEG_INFINITY);
        for p in points {
            min = Point3::new(min.x.min(p.x), min.y.min(p.y), min.z.min(p.z));
            max = Point3::new(max.x.max(p.x), max.y.max(p.y), max.z.max(p.z));
        }
        Aabb { min, max }
    }

    fn u_domain(&self) -> (f64, f64) {
        (at(&self.uk, self.pu), at(&self.uk, self.nu))
    }

    fn v_domain(&self) -> (f64, f64) {
        (at(&self.vk, self.pv), at(&self.vk, self.nv))
    }

    /// Point and first partial derivatives (parameters clamped to the domain).
    fn d1(&self, u: f64, v: f64) -> Option<(Point3, Vec3, Vec3)> {
        let (u0, u1) = self.u_domain();
        let (v0, v1) = self.v_domain();
        let (u, v) = (u.clamp(u0, u1), v.clamp(v0, v1));
        if !u.is_finite() || !v.is_finite() {
            return None;
        }
        let su = span(&self.uk, self.pu, self.nu, u);
        let sv = span(&self.vk, self.pv, self.nv, v);
        let (bu, dbu) = basis(&self.uk, self.pu, su, u);
        let (bv, dbv) = basis(&self.vk, self.pv, sv, v);
        let (mut a, mut au, mut av) = (Vec3::ZERO, Vec3::ZERO, Vec3::ZERO);
        let (mut w, mut wu, mut wv) = (0.0, 0.0, 0.0);
        let (bu0, bv0) = (su.checked_sub(self.pu)?, sv.checked_sub(self.pv)?);
        for i in 0..=self.pu {
            for j in 0..=self.pv {
                let idx = (bu0 + i) * self.nv + (bv0 + j);
                let p = self.poles.get(idx)?.to_vec();
                let wt = *self.w.get(idx)?;
                let n = at(&bu, i) * at(&bv, j) * wt;
                let nu_ = at(&dbu, i) * at(&bv, j) * wt;
                let nv_ = at(&bu, i) * at(&dbv, j) * wt;
                a = a + p * n;
                au = au + p * nu_;
                av = av + p * nv_;
                w += n;
                wu += nu_;
                wv += nv_;
            }
        }
        if !(w.is_finite() && w > 0.0) {
            return None;
        }
        let s = a * (1.0 / w);
        let d_u = (au - s * wu) * (1.0 / w);
        let d_v = (av - s * wv) * (1.0 / w);
        let p = Point3::new(s.x, s.y, s.z);
        (p.is_finite() && d_u.is_finite() && d_v.is_finite()).then_some((p, d_u, d_v))
    }

    /// The unit normal `du x dv`, or `None` where the parametrisation is
    /// degenerate (a zero-length derivative or parallel derivatives).
    fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        let (_, du, dv) = self.d1(u, v)?;
        let c = du.cross(dv);
        let (lu, lv, lc) = (du.length(), dv.length(), c.length());
        if lu <= 1e-9 * self.scale_u || lv <= 1e-9 * self.scale_v || lc <= 1e-9 * lu * lv {
            return None;
        }
        Some(c * (1.0 / lc))
    }
}

/// A cached grid of surface points over the effective parameter box.
#[derive(Debug, Clone)]
struct Grid {
    nu: usize,
    nv: usize,
    pts: Vec<Point3>,
    /// The largest distance to a grid neighbour, per point.
    reach: Vec<f64>,
    singular: Vec<bool>,
}

// ---------------------------------------------------------------------------
// The face.

#[derive(Debug, Clone)]
enum Geometry {
    Quad(Analytic),
    Nurbs(Box<Nurbs>, Grid),
}

/// One exact trimmed face, evaluated in pure Rust (IMP-02).
#[derive(Debug, Clone)]
pub struct ExactFace {
    number: u32,
    geometry: Geometry,
    reversed: bool,
    /// The parameter box `[u_min, u_max, v_min, v_max]`.
    bounds: [f64; 4],
    /// The box the iterations may use (the box within the B-spline's domain).
    search: [f64; 4],
    loops: Vec<Vec<(f64, f64)>>,
    /// The loops (or the box) indexed for the trim test and boundary search.
    trim: trim::TrimIndex,
    /// The cells of a B-spline face, for the closest-point search.
    hull: Option<hull::HullTree>,
    period_u: Option<f64>,
    period_v: Option<f64>,
    vertices: Vec<Point3>,
    bbox: Aabb,
    scale: f64,
}

const TOL: f64 = 1e-12;

/// The factor a sampled tessellation error is multiplied by (OI-9974: a
/// cone's, a torus's or a B-spline face's triangles are measured, not
/// bounded): the largest error lies between the samples, and on a smooth
/// face it is less than twice the largest sampled one when the samples are
/// as close as [`SAMPLE_STEPS`] puts them.
pub(crate) const SAMPLED_SAFETY: f64 = 2.0;

/// The mesh surface over a recheck's patch `mesh`, each triangle on face
/// `faces[i]` and from triangle `origin[i]` of `source`. Two triangles on
/// different exact faces whose triangles in `source` meet at a convex edge
/// or corner are convex neighbours here too, as the part edge between them
/// is: refining a curved edge leaves children that share only a midpoint,
/// and a corner on the edge's curve can lie a hair outside a curved
/// neighbour's chord, so the mesh alone would lose the edge and its clip,
/// and count the tool beyond the edge (the blisk's blade tips, 28 Nov 2026).
/// The clips keep the children's own planes.
fn inherited(
    source: &MeshSurface,
    mesh: &TriangleMesh,
    faces: &[FaceId],
    origin: &[u32],
    mut neighbours: Vec<Vec<crate::gap::Neighbour>>,
) -> Option<MeshSurface> {
    let mut convex_in_source: std::collections::BTreeMap<u32, Vec<u32>> =
        std::collections::BTreeMap::new();
    for (t, list) in neighbours.iter_mut().enumerate() {
        let (Some(&from), Some(face)) = (origin.get(t), faces.get(t)) else {
            continue;
        };
        let convex = convex_in_source
            .entry(from)
            .or_insert_with(|| source.convex_neighbour_indices(from));
        for entry in list.iter_mut() {
            let j = entry.3 as usize;
            if entry.2 {
                continue;
            }
            if let (Some(&other), Some(other_face)) = (origin.get(j), faces.get(j))
                && other != from
                && other_face != face
                && convex.contains(&other)
            {
                entry.2 = true;
            }
        }
    }
    Some(MeshSurface::new(mesh).ok()?.with_neighbours(neighbours))
}

/// Marks convex each pair of `mesh`'s triangles that the mesh alone does
/// not, but that lie on two different exact faces meeting only at outside
/// corners (`pairs`, from [`crate::brep_edges::outside_pairs`]), share a
/// corner within `near` of an edge those faces share (so they meet at that
/// edge, not at a point reached through a third face or welded across a
/// sliver; lane SE-PERF's review of 28 Nov 2026), and whose own concavity
/// is within their tessellation error: no corner of either is above the
/// other's plane by more than the two triangles' bands together
/// (`faces[i]` and `bands[i]` are triangle `i`'s). The clip then allows for
/// that rise ([`crate::gap::clip_depth`]). At a curved
/// part edge the facets' corners lie on the edge's curve, a hair outside a
/// curved neighbour's chord, so the mesh alone loses the edge and its clip,
/// and counts the tool beyond the edge (the blisk's blade tips, lane
/// SE-PERF's trace of 28 Nov 2026). A pair on one face, on faces that meet
/// at any edge not outward throughout or at no edge, or concave by more
/// than its error, reads as the mesh does: no clip, which counts more,
/// never less. The clips keep the triangles' own planes and bands
/// ([`crate::gap::clip_depth`]).
pub(crate) fn exact_convex(
    mesh: &TriangleMesh,
    neighbours: &mut [Vec<crate::gap::Neighbour>],
    faces: &[FaceId],
    bands: &[crate::gap::Band],
    pairs: &crate::brep_edges::PartEdges,
    near: f64,
) {
    if pairs.is_empty() && !crate::gap::se2_experiment(1) {
        return;
    }
    let on_edge = |p: Point3, lines: &[Vec<Point3>]| {
        lines.iter().any(|line| {
            line.windows(2).any(|w| match w {
                [a, b] => distance_to_segment(p, *a, *b) <= near,
                _ => false,
            })
        })
    };
    let plane = |i: usize| {
        let t = mesh.triangle(i)?;
        let n = UnitVec3::new((t[1] - t[0]).cross(t[2] - t[0])).ok()?.get();
        Some((t, n, n.dot(t[0] - Point3::ORIGIN)))
    };
    let above = |t: &[Point3; 3], n: Vec3, d: f64| {
        t.iter()
            .map(|p| n.dot(*p - Point3::ORIGIN) - d)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    let width = |i: usize| bands.get(i).map_or(f64::INFINITY, |b| b.above + b.below);
    for (i, list) in neighbours.iter_mut().enumerate() {
        let (Some(face), Some((t, n, d))) = (faces.get(i), plane(i)) else {
            continue;
        };
        for entry in list.iter_mut() {
            let j = entry.3 as usize;
            let (Some(other), Some((q, _, _))) = (faces.get(j), plane(j)) else {
                continue;
            };
            // SE2-SWITCH experiment 1: a same-face pair concave by no more
            // than its error is upgraded too (no edge to meet at).
            if entry.2 {
                continue;
            }
            if other == face {
                let error = width(i) + width(j);
                if crate::gap::se2_experiment(1)
                    && error.is_finite()
                    && above(&q, n, d) <= error
                    && above(&t, entry.0, entry.1) <= error
                {
                    entry.2 = true;
                }
                continue;
            }
            let key = (face.0.min(other.0), face.0.max(other.0));
            let error = width(i) + width(j);
            let Some(lines) = pairs.get(&key) else {
                continue;
            };
            let shared_on_edge = t
                .iter()
                .filter(|p| q.iter().any(|r| same_point(*r, **p)))
                .any(|p| on_edge(*p, lines));
            if shared_on_edge
                && error.is_finite()
                && above(&q, n, d) <= error
                && above(&t, entry.0, entry.1) <= error
            {
                entry.2 = true;
            }
        }
    }
}

/// Whether `a` and `b` are the same corner, as
/// [`crate::gap::convex_neighbours`] matches them (bit for bit, with -0 as
/// 0).
fn same_point(a: Point3, b: Point3) -> bool {
    let bits = |p: Point3| {
        [
            (p.x + 0.0).to_bits(),
            (p.y + 0.0).to_bits(),
            (p.z + 0.0).to_bits(),
        ]
    };
    bits(a) == bits(b)
}

/// The distance from `p` to the segment from `a` to `b`.
fn distance_to_segment(p: Point3, a: Point3, b: Point3) -> f64 {
    let ab = b - a;
    let length = ab.dot(ab);
    let s = if length > 0.0 {
        ((p - a).dot(ab) / length).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(a + ab * s)
}

/// The tessellation with each triangle wound counter-clockwise seen from
/// outside its exact face (its outward normal at the face point nearest the
/// triangle's centre): the gap counts the tool below each triangle's own
/// outward side, so a tessellation wound the other way, as an importer or a
/// hand-built model may give it, would turn the part inside out (found by
/// lane SE-PERF). A triangle whose face or nearest point is not found keeps
/// its winding. Each triangle alone, in order (NFR-06).
fn oriented(faces: &[ExactFace], mut mesh: TriangleMesh, face_of: &[FaceId]) -> TriangleMesh {
    let by_number: std::collections::BTreeMap<u32, &ExactFace> =
        faces.iter().map(|f| (f.number(), f)).collect();
    let indices: Vec<usize> = (0..mesh.triangles.len()).collect();
    let turn = crate::parallel::map_in_order(&indices, |&i| {
        let (Some(t), Some(face)) = (
            mesh.triangle(i),
            face_of.get(i).and_then(|f| by_number.get(&f.0)),
        ) else {
            return false;
        };
        let n = (t[1] - t[0]).cross(t[2] - t[0]);
        let centre = Point3::new(
            (t[0].x + t[1].x + t[2].x) / 3.0,
            (t[0].y + t[1].y + t[2].y) / 3.0,
            (t[0].z + t[1].z + t[2].z) / 3.0,
        );
        face.closest_within(centre, f64::MAX)
            .is_some_and(|c| n.dot(c.point.normal.get()) < 0.0)
    });
    for (t, turn) in mesh.triangles.iter_mut().zip(turn) {
        if turn {
            t.swap(1, 2);
        }
    }
    mesh
}

/// How wide, mm, a failed pose's triangles are refined to be off their
/// faces (both ways together) before it is checked again: the band within
/// which a cut is left out because of the tessellation, not of the cut (the
/// project owner's answer of 27 Nov 2026, Q-B; the figure proposed to him,
/// 0.0001 mm, the search's own accuracy).
pub(crate) const RECHECK_BAND: f64 = 1e-4;

/// The most triangles a failed pose's recheck refines (NFR-07: a guard on
/// time and memory); a pose with more keeps its first answer.
pub(crate) const RECHECK_TRIANGLES: usize = 2_000;

/// The most rounds of a failed pose's recheck, each refining the triangles
/// the last left short to a quarter of their widest band: eight rounds
/// take a band of a quarter of the layer down past [`RECHECK_BAND`].
pub(crate) const RECHECK_ROUNDS: usize = 8;

/// The most triangles a recheck's patch may grow to; past it the pose keeps
/// the last round's answer (NFR-07: a guard on time and memory).
pub(crate) const RECHECK_PATCH: usize = 20_000;

/// Steps along each side of a triangle between the points its error is
/// sampled at.
const SAMPLE_STEPS: u32 = 6;

/// The most of `|f|` at points spread over the triangle `t`
/// ([`SAMPLE_STEPS`] along each side).
/// The least and most of `f` at the sample points of [`sampled`].
fn sampled_range(t: &[Point3; 3], f: impl Fn(Point3) -> f64) -> (f64, f64) {
    let n = SAMPLE_STEPS;
    let (mut lo, mut hi) = (0.0_f64, 0.0_f64);
    for i in 0..=n {
        for j in 0..=(n - i) {
            let (a, b) = (f64::from(i) / f64::from(n), f64::from(j) / f64::from(n));
            let p = t[0] + (t[1] - t[0]) * a + (t[2] - t[0]) * b;
            let v = f(p);
            lo = lo.min(v);
            hi = hi.max(v);
        }
    }
    (lo, hi)
}

fn sampled(t: &[Point3; 3], f: impl Fn(Point3) -> f64) -> f64 {
    let n = SAMPLE_STEPS;
    let mut most = 0.0_f64;
    for i in 0..=n {
        for j in 0..=(n - i) {
            let (a, b) = (f64::from(i) / f64::from(n), f64::from(j) / f64::from(n));
            let p = t[0] + (t[1] - t[0]) * a + (t[2] - t[0]) * b;
            most = most.max(f(p).abs());
        }
    }
    most
}

/// The least of the convex function `f` over `[a, b]`, by golden-section
/// search to the last bit that matters.
fn golden_least(f: impl Fn(f64) -> f64, mut a: f64, mut b: f64) -> f64 {
    let g = 0.5 * (5.0_f64.sqrt() - 1.0);
    let mut c = b - g * (b - a);
    let mut d = a + g * (b - a);
    let (mut fc, mut fd) = (f(c), f(d));
    for _ in 0..60 {
        if fc <= fd {
            b = d;
            d = c;
            fd = fc;
            c = b - g * (b - a);
            fc = f(c);
        } else {
            a = c;
            c = d;
            fc = fd;
            d = a + g * (b - a);
            fd = f(d);
        }
    }
    fc.min(fd).min(f(a)).min(f(b))
}

/// The distance from `p` to the triangle `t`, which may be degenerate (a
/// cylinder's triangle seen along its axis): the nearest of its sides, or
/// zero inside it.
fn distance_to_triangle(p: Point3, t: &[Point3; 3]) -> f64 {
    let side = |a: Point3, b: Point3| {
        let d = b - a;
        let len = d.dot(d);
        let s = if len > 0.0 {
            ((p - a).dot(d) / len).clamp(0.0, 1.0)
        } else {
            0.0
        };
        p.distance(a + d * s)
    };
    let edges = side(t[0], t[1]).min(side(t[1], t[2])).min(side(t[2], t[0]));
    let n = (t[1] - t[0]).cross(t[2] - t[0]);
    let area = n.length();
    if area <= 1e-15 {
        return edges;
    }
    let n = n * (1.0 / area);
    let h = (p - t[0]).dot(n);
    let q = p + n * (-h);
    let [t0, t1, t2] = *t;
    let inside = [(t0, t1), (t1, t2), (t2, t0)]
        .iter()
        .all(|&(a, b)| (b - a).cross(q - a).dot(n) >= 0.0);
    if inside { h.abs() } else { edges }
}

/// The closest-point search on a B-spline face answers within this distance,
/// mm, of the nearest point of the face's cells (lane STEPALL-X1).
pub const SEARCH_TOLERANCE: f64 = 1e-6;

/// The stored cells of a B-spline face are split until no larger than the
/// face's size over this, at most [`LEAF_DEPTH`] times a Bezier piece.
const LEAF_CELLS: f64 = 32.0;
const LEAF_DEPTH: usize = 10;

/// Beyond the stored cells the search splits at most this many times more.
const SEARCH_DEPTH: usize = 40;

/// The most cells one search looks at. A point at or near a focal point of
/// the face (the centre of a sphere) is almost equally far from a whole
/// region of it, which no bound can separate cell by cell; there the search
/// stops with an answer no further than the nearest remaining bound plus
/// that region's spread.
const SEARCH_CELLS: usize = 4096;

/// A piece waiting in a branch and bound, nearest bound first.
struct Pending<T> {
    lower: f64,
    order: u64,
    item: T,
}

/// A boundary search's answer: distance, (u, v) and the segment's parameter.
type Found = (f64, f64, f64, f64);

/// A piece of a segment: its parameter range and the images of its ends and
/// middle.
type Piece = (f64, f64, Point3, Point3, Point3);

enum Cell {
    Stored(u32),
    /// A piece split off a stored cell: its net, the splits left and its size.
    Split(hull::Net, usize, f64),
}

impl<T> PartialEq for Pending<T> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<T> Eq for Pending<T> {}

impl<T> PartialOrd for Pending<T> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<T> Ord for Pending<T> {
    // Reversed, for a min-heap on the bound; ties by the order pushed.
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .lower
            .total_cmp(&self.lower)
            .then(other.order.cmp(&self.order))
    }
}

impl ExactFace {
    /// Builds the evaluator for `face`. Fails, with a message naming the face,
    /// when its frame, sizes, B-spline data, parameter box, trim loops or
    /// tessellation are invalid (NFR-07).
    pub fn new(face: &BrepFace) -> Result<Self> {
        let n = face.id.0;
        let b = face.uv_bounds;
        if b.iter().any(|x| !x.is_finite()) || b[0] >= b[1] || b[2] >= b[3] {
            return Err(bad(n, "the parameter box must be finite and non-empty"));
        }
        face.tessellation.validate().map_err(|e| bad(n, e))?;
        let mut loops = Vec::new();
        for l in &face.trims {
            if l.0.iter().any(|p| !p.u.is_finite() || !p.v.is_finite()) {
                return Err(bad(n, "a trim loop has a coordinate that is not finite"));
            }
            if l.0.len() < 3 {
                return Err(bad(n, "a trim loop needs at least three points"));
            }
            loops.push(l.0.iter().map(|p| (p.u, p.v)).collect::<Vec<_>>());
        }
        let positive = |x: f64, what: &str| {
            if x.is_finite() && x > 0.0 {
                Ok(x)
            } else {
                Err(bad(n, format!("the {what} must be positive and finite")))
            }
        };
        let quad = |frame: &Frame, quad: Quad| -> Result<Analytic> {
            Ok(Analytic {
                ax: Axes::new(n, frame)?,
                quad,
            })
        };
        let analytic = match &face.geometry {
            Surface::Plane { frame } => Some(quad(frame, Quad::Plane)?),
            Surface::Cylinder { frame, radius } => Some(quad(
                frame,
                Quad::Cylinder {
                    r: positive(*radius, "radius")?,
                },
            )?),
            Surface::Cone {
                frame,
                radius,
                semi_angle,
            } => {
                if !radius.is_finite() || !semi_angle.is_finite() || semi_angle.abs() >= 1.5 {
                    return Err(bad(
                        n,
                        "the cone needs a finite radius and |semi-angle| < 1.5",
                    ));
                }
                Some(quad(
                    frame,
                    Quad::Cone {
                        r: *radius,
                        a: *semi_angle,
                    },
                )?)
            }
            Surface::Sphere { frame, radius } => Some(quad(
                frame,
                Quad::Sphere {
                    r: positive(*radius, "radius")?,
                },
            )?),
            Surface::Torus {
                frame,
                major,
                minor,
            } => Some(quad(
                frame,
                Quad::Torus {
                    major: positive(*major, "major radius")?,
                    minor: positive(*minor, "minor radius")?,
                },
            )?),
            Surface::BSpline(_) => None,
            _ => return Err(bad(n, "unsupported surface kind")),
        };
        let (geometry, period_u, period_v, search) = match (analytic, &face.geometry) {
            (Some(a), _) => {
                let (pu, pv) = a.periods();
                (Geometry::Quad(a), pu, pv, b)
            }
            (None, Surface::BSpline(p)) => {
                let nurbs = Nurbs::new(n, p)?;
                let (u0, u1) = nurbs.u_domain();
                let (v0, v1) = nurbs.v_domain();
                let s = [b[0].max(u0), b[1].min(u1), b[2].max(v0), b[3].min(v1)];
                if s[0] >= s[1] || s[2] >= s[3] {
                    return Err(bad(n, "the parameter box lies outside the patch's domain"));
                }
                let grid = Self::build_grid(&nurbs, s)?;
                (Geometry::Nurbs(Box::new(nurbs), grid), None, None, s)
            }
            _ => return Err(bad(n, "unsupported surface")),
        };
        let mut out = Self {
            number: n,
            geometry,
            reversed: face.reversed,
            bounds: b,
            search,
            loops,
            trim: trim::TrimIndex::new(Vec::new()),
            hull: None,
            period_u,
            period_v,
            vertices: face.tessellation.vertices.clone(),
            bbox: Aabb {
                min: Point3::ORIGIN,
                max: Point3::ORIGIN,
            },
            scale: 1.0,
        };
        out.bbox = out.compute_bbox(&face.tessellation)?;
        out.scale = (out.bbox.max - out.bbox.min).length().max(1e-12);
        out.trim = out.index_loops()?;
        if let Geometry::Nurbs(n, _) = &out.geometry {
            out.hull = hull::HullTree::new(
                (n.pu, n.pv),
                (n.nu, n.nv),
                (&n.uk, &n.vk),
                &n.poles,
                &n.w,
                out.search,
                out.scale / LEAF_CELLS,
                LEAF_DEPTH,
            );
        }
        Ok(out)
    }

    /// Bounds on the speeds `|S_u|` and `|S_v|` over the (u, v) box spanned
    /// by `a` and `b`: closed forms for the analytic kinds (with a margin
    /// for frame axes that are unit only to 1e-6), the patch-wide bound for
    /// a B-spline.
    fn speeds(&self, a: (f64, f64), b: (f64, f64)) -> (f64, f64) {
        let margin = 1.0 + 1e-5;
        match &self.geometry {
            Geometry::Nurbs(n, _) => (n.bounds.u, n.bounds.v),
            Geometry::Quad(q) => {
                let (su, sv) = match q.quad {
                    Quad::Plane => (1.0, 1.0),
                    Quad::Cylinder { r } => (r, 1.0),
                    Quad::Cone { r, a: angle } => {
                        let s = angle.sin();
                        ((r + a.1 * s).abs().max((r + b.1 * s).abs()), 1.0)
                    }
                    Quad::Sphere { r } => (r, r),
                    Quad::Torus { major, minor } => (major + minor, minor),
                };
                (su * margin, sv * margin)
            }
        }
    }

    /// A bound on `|d2 S / dt2|` along the (u, v) segment from `a` to `b`
    /// (`t` from 0 to 1): closed forms for the analytic kinds, the patch-wide
    /// derivative bounds for a B-spline. Infinite for a B-spline segment that
    /// leaves the search box, whose clamped image has corners.
    fn bend(&self, a: (f64, f64), b: (f64, f64)) -> f64 {
        let (du, dv) = ((b.0 - a.0).abs(), (b.1 - a.1).abs());
        let margin = 1.0 + 1e-5;
        match &self.geometry {
            Geometry::Nurbs(n, _) => {
                let s = self.search;
                let within =
                    |p: (f64, f64)| p.0 >= s[0] && p.0 <= s[1] && p.1 >= s[2] && p.1 <= s[3];
                if !(within(a) && within(b)) {
                    return f64::INFINITY;
                }
                let d = &n.bounds;
                d.uu * du * du + 2.0 * d.uv * du * dv + d.vv * dv * dv
            }
            Geometry::Quad(q) => {
                let m = match q.quad {
                    Quad::Plane => 0.0,
                    Quad::Cylinder { r } => r * du * du,
                    Quad::Cone { r, a: angle } => {
                        let s = angle.sin();
                        let w = (r + a.1 * s).abs().max((r + b.1 * s).abs());
                        w * du * du + 2.0 * s.abs() * du * dv
                    }
                    Quad::Sphere { r } => r * (du + dv) * (du + dv),
                    Quad::Torus { major, minor } => {
                        (major + minor) * du * du + 2.0 * minor * du * dv + minor * dv * dv
                    }
                };
                m * margin
            }
        }
    }

    /// The boundary loops as indexed segments, each with the ball that holds
    /// its image on the surface (see the `trim` module).
    fn index_loops(&self) -> Result<trim::TrimIndex> {
        let mut segments = Vec::new();
        for l in self.boundary_loops() {
            let Some(&last) = l.last() else { continue };
            let mut prev = last;
            for &here in &l {
                let (a, b) = (prev, here);
                prev = here;
                let (mu, mv) = self.clamp_search_if_nurbs(0.5 * (a.0 + b.0), 0.5 * (a.1 + b.1));
                let centre = self
                    .eval(mu, mv)
                    .filter(|p| p.is_finite())
                    .ok_or_else(|| bad(self.number, "a trim loop cannot be evaluated"))?;
                let (su, sv) = self.speeds(a, b);
                let reach = su * (b.0 - a.0).abs() + sv * (b.1 - a.1).abs();
                let radius = 0.5 * reach * (1.0 + 1e-9) + 1e-12 * (1.0 + centre.to_vec().length());
                if !radius.is_finite() {
                    return Err(bad(self.number, "a trim loop is too long to bound"));
                }
                let ends = (
                    self.eval_clamped(a)
                        .ok_or_else(|| bad(self.number, "a trim loop cannot be evaluated"))?,
                    self.eval_clamped(b)
                        .ok_or_else(|| bad(self.number, "a trim loop cannot be evaluated"))?,
                );
                segments.push(trim::Segment {
                    a,
                    b,
                    centre,
                    radius,
                    ends,
                    bend: self.bend(a, b),
                });
            }
        }
        Ok(trim::TrimIndex::new(segments))
    }

    fn build_grid(n: &Nurbs, s: [f64; 4]) -> Result<Grid> {
        let gu = (4 * n.nu).clamp(16, 48) + 1;
        let gv = (4 * n.nv).clamp(16, 48) + 1;
        let mut pts = Vec::with_capacity(gu * gv);
        let mut singular = Vec::with_capacity(gu * gv);
        for i in 0..gu {
            for j in 0..gv {
                let u = s[0] + (s[1] - s[0]) * i as f64 / (gu - 1) as f64;
                let v = s[2] + (s[3] - s[2]) * j as f64 / (gv - 1) as f64;
                let (p, du, dv) = n
                    .d1(u, v)
                    .ok_or_else(|| PathError::Surface("b-spline cannot be evaluated".to_owned()))?;
                pts.push(p);
                singular.push(du.length() <= 1e-6 * n.scale_u || dv.length() <= 1e-6 * n.scale_v);
            }
        }
        let mut reach = vec![0.0; pts.len()];
        for i in 0..gu {
            for j in 0..gv {
                let here = pts.get(i * gv + j).copied().unwrap_or(Point3::ORIGIN);
                let mut m = 0.0_f64;
                for (a, b) in [(1, 0), (0, 1)] {
                    for (si, sj) in [(i + a, j + b), (i.wrapping_sub(a), j.wrapping_sub(b))] {
                        if si < gu && sj < gv {
                            let q = pts.get(si * gv + sj).copied().unwrap_or(here);
                            m = m.max(here.distance(q));
                        }
                    }
                }
                put(&mut reach, i * gv + j, m);
            }
        }
        Ok(Grid {
            nu: gu,
            nv: gv,
            pts,
            reach,
            singular,
        })
    }

    fn compute_bbox(&self, tess: &TriangleMesh) -> Result<Aabb> {
        let mut pts: Vec<Point3> = tess.vertices.clone();
        match &self.geometry {
            Geometry::Nurbs(n, _) => pts.extend(n.poles.iter().copied()),
            Geometry::Quad(a) => {
                let b = self.bounds;
                let g = 32;
                for i in 0..=g {
                    for j in 0..=g {
                        let u = b[0] + (b[1] - b[0]) * i as f64 / g as f64;
                        let v = b[2] + (b[3] - b[2]) * j as f64 / g as f64;
                        pts.push(a.d1(u, v).0);
                    }
                }
            }
        }
        if pts.is_empty() || pts.iter().any(|p| !p.is_finite()) {
            return Err(bad(self.number, "the face has no finite extent"));
        }
        let h = Nurbs::hull(&pts);
        // A B-spline lies in its control hull. An analytic face's points lie
        // within half a grid step, weighted by the speeds, of a grid point:
        // that margin makes its box hold the face, not only the samples.
        let margin = match self.geometry {
            Geometry::Nurbs(..) => 1e-9,
            Geometry::Quad(_) => {
                let b = self.bounds;
                let (su, sv) = self.speeds((b[0], b[2]), (b[1], b[3]));
                let step = 0.5 * (su * (b[1] - b[0]) + sv * (b[3] - b[2])) / 32.0;
                (0.02 * (h.max - h.min).length()).max(step * (1.0 + 1e-9)) + 1e-9
            }
        };
        let m = Vec3::new(margin, margin, margin);
        Ok(Aabb {
            min: Point3::new(h.min.x - m.x, h.min.y - m.y, h.min.z - m.z),
            max: Point3::new(h.max.x + m.x, h.max.y + m.y, h.max.z + m.z),
        })
    }

    /// The largest distance of a point of the triangle `t`, whose corners
    /// lie on this face, from the face's surface (OI-9974, as the owner
    /// answered it on 26 Nov 2026). Exact for a plane (the corners'
    /// distances), a sphere and a cylinder (the radius against the
    /// triangle's nearest and farthest points from the centre or the axis:
    /// the distance from them is convex, so the farthest is at a corner),
    /// and a cone (see below). For a torus (its own closed-form distance)
    /// and a B-spline face it is measured at points across the triangle and
    /// multiplied by [`SAMPLED_SAFETY`]: a measurement, not a proof.
    #[cfg(test)]
    pub(crate) fn triangle_error(&self, t: &[Point3; 3]) -> f64 {
        self.triangle_band(t).most()
    }

    /// How far this face lies outside and inside the triangle `t`, whose
    /// corners lie on it, along its outward normal (the project owner's
    /// answer of 27 Nov 2026: the error taken one way): a convex face bulges
    /// past its chords and lies outside them only, a concave one inside.
    /// The wider side is [`Self::triangle_error`]. From the signed distance
    /// of the triangle's points from the face, positive outside the
    /// material: exact for a plane, a sphere, a cylinder and a cone, whose
    /// signed distance is a sign times the same convex function the error
    /// bounds; measured for a torus and a B-spline face (times
    /// [`SAMPLED_SAFETY`]). With no outward side to be found, both ways are
    /// the error.
    pub(crate) fn triangle_band(&self, t: &[Point3; 3]) -> crate::gap::Band {
        match self.signed_extent(t) {
            Some((lo, hi)) if lo.is_finite() && hi.is_finite() => crate::gap::Band {
                above: (-lo).max(0.0),
                below: hi.max(0.0),
            },
            _ => crate::gap::Band::even(self.unsigned_error(t)),
        }
    }

    /// The least and most signed distance from this face of a point of the
    /// triangle `t`, positive outside the material (see
    /// [`Self::triangle_band`]); `None` where the outward side is not found.
    fn signed_extent(&self, t: &[Point3; 3]) -> Option<(f64, f64)> {
        let centre = Point3::new(
            (t[0].x + t[1].x + t[2].x) / 3.0,
            (t[0].y + t[1].y + t[2].y) / 3.0,
            (t[0].z + t[1].z + t[2].z) / 3.0,
        );
        let near = self.closest_within(centre, f64::MAX)?;
        let out = near.point.normal.get();
        let foot = near.point.point;
        // The sign that makes an implicit value `g` (zero on the surface)
        // positive outside: the way `g` grows along the outward normal.
        let side = |g: &dyn Fn(Point3) -> f64| {
            let step = 1e-6 * (1.0 + foot.distance(Point3::ORIGIN));
            let grows = g(foot + out * step) - g(foot + out * (-step));
            if grows > 0.0 {
                Some(1.0)
            } else if grows < 0.0 {
                Some(-1.0)
            } else {
                None
            }
        };
        let signed = |sign: f64, lo: f64, hi: f64| {
            if sign > 0.0 { (lo, hi) } else { (-hi, -lo) }
        };
        if let Geometry::Quad(a) = &self.geometry {
            let ax = &a.ax;
            // The least and most distance from `centre` of a point of `tri`:
            // the distance from a point is convex, so its most is at a
            // corner.
            let reach = |centre: Point3, tri: &[Point3; 3]| {
                let near = distance_to_triangle(centre, tri);
                let far = tri.iter().map(|p| p.distance(centre)).fold(0.0, f64::max);
                (near, far)
            };
            match a.quad {
                Quad::Plane => {
                    let g = |p: Point3| (p - ax.o).dot(ax.z);
                    let sign = side(&g)?;
                    let values = t.map(g);
                    let lo = values.iter().copied().fold(f64::INFINITY, f64::min);
                    let hi = values.iter().copied().fold(f64::NEG_INFINITY, f64::max);
                    return Some(signed(sign, lo, hi));
                }
                Quad::Sphere { r } => {
                    let sign = side(&|p: Point3| p.distance(ax.o) - r)?;
                    let (near, far) = reach(ax.o, t);
                    return Some(signed(sign, near - r, far - r));
                }
                Quad::Cylinder { r } => {
                    let flat = |p: Point3| {
                        let d = p - ax.o;
                        p + ax.z * (-d.dot(ax.z))
                    };
                    let sign = side(&|p: Point3| flat(p).distance(ax.o) - r)?;
                    let (near, far) = reach(ax.o, &t.map(flat));
                    return Some(signed(sign, near - r, far - r));
                }
                Quad::Cone { r, a: half } => {
                    // As in `unsigned_error`: g is convex, its most at a
                    // corner and its least by nested golden-section searches;
                    // a point's distance from the cone is |g| cos a.
                    let tan = half.tan();
                    let g = |p: Point3| {
                        let d = p - ax.o;
                        let h = d.dot(ax.z);
                        (d - ax.z * h).length() - (r + h * tan)
                    };
                    let sign = side(&g)?;
                    let most = t.iter().map(|p| g(*p)).fold(f64::NEG_INFINITY, f64::max);
                    let at = |s: f64, u: f64| {
                        let (a, b) = (s * (1.0 - u), s * u);
                        g(t[0] + (t[1] - t[0]) * a + (t[2] - t[0]) * b)
                    };
                    let inner = |s: f64| golden_least(|u| at(s, u), 0.0, 1.0);
                    let least = golden_least(inner, 0.0, 1.0).min(most);
                    let c = half.cos();
                    return Some(signed(sign, least * c, most * c));
                }
                Quad::Torus { major, minor } => {
                    let g = |p: Point3| {
                        let d = p - ax.o;
                        let h = d.dot(ax.z);
                        ((d - ax.z * h).length() - major).hypot(h) - minor
                    };
                    let sign = side(&g)?;
                    let (lo, hi) = sampled_range(t, g);
                    return Some(signed(sign, lo * SAMPLED_SAFETY, hi * SAMPLED_SAFETY));
                }
            }
        }
        // A B-spline face: each sample's distance from its closest point,
        // signed by the side of the face it is on.
        let seed = near.uv;
        let (lo, hi) = sampled_range(t, |p| {
            self.closest_from(p, seed, f64::MAX).map_or(0.0, |c| {
                let s = (p - c.point.point).dot(c.point.normal.get());
                if s < 0.0 { -c.distance } else { c.distance }
            })
        });
        Some((lo * SAMPLED_SAFETY, hi * SAMPLED_SAFETY))
    }

    /// The largest distance of a point of the triangle from the face, with
    /// no side: what a triangle whose outward side is not found is taken to
    /// be off its face both ways.
    fn unsigned_error(&self, t: &[Point3; 3]) -> f64 {
        if let Geometry::Quad(a) = &self.geometry {
            let ax = &a.ax;
            let spread = |centre: Point3, tri: &[Point3; 3], r: f64| {
                let near = distance_to_triangle(centre, tri);
                let far = tri.iter().map(|p| p.distance(centre)).fold(0.0, f64::max);
                (r - near).abs().max((far - r).abs())
            };
            match a.quad {
                Quad::Plane => {
                    return t
                        .iter()
                        .map(|p| (*p - ax.o).dot(ax.z).abs())
                        .fold(0.0, f64::max);
                }
                Quad::Sphere { r } => return spread(ax.o, t, r),
                Quad::Cylinder { r } => {
                    let flat = t.map(|p| {
                        let d = p - ax.o;
                        p + ax.z * (-d.dot(ax.z))
                    });
                    return spread(ax.o, &flat, r);
                }
                Quad::Cone { r, a: half } => {
                    // The radial distance less the cone's radius at the
                    // height, g = ρ - (r + h tan a), is convex (ρ is), so its
                    // most over the triangle is at a corner and its least is
                    // found by golden-section searches nested along the two
                    // barycentric directions (a convex function's least
                    // along a line is convex in the line's position). A
                    // point's distance from the cone is |g| cos a.
                    let tan = half.tan();
                    let g = |p: Point3| {
                        let d = p - ax.o;
                        let h = d.dot(ax.z);
                        (d - ax.z * h).length() - (r + h * tan)
                    };
                    let most = t.iter().map(|p| g(*p)).fold(f64::NEG_INFINITY, f64::max);
                    let at = |s: f64, u: f64| {
                        let (a, b) = (s * (1.0 - u), s * u);
                        g(t[0] + (t[1] - t[0]) * a + (t[2] - t[0]) * b)
                    };
                    let inner = |s: f64| golden_least(|u| at(s, u), 0.0, 1.0);
                    let least = golden_least(inner, 0.0, 1.0).min(most);
                    return most.abs().max(least.abs()) * half.cos();
                }
                Quad::Torus { major, minor } => {
                    return sampled(t, |p| {
                        let d = p - ax.o;
                        let h = d.dot(ax.z);
                        ((d - ax.z * h).length() - major).hypot(h) - minor
                    })
                    .abs()
                        * SAMPLED_SAFETY;
                }
            }
        }
        // A B-spline face: the closest point to the triangle's centre found
        // over the face, then each sample's from there (the samples are a
        // fraction of a millimetre apart, so the search starts beside its
        // answer).
        let centre = Point3::new(
            (t[0].x + t[1].x + t[2].x) / 3.0,
            (t[0].y + t[1].y + t[2].y) / 3.0,
            (t[0].z + t[1].z + t[2].z) / 3.0,
        );
        let Some(seed) = self.closest_within(centre, f64::MAX).map(|c| c.uv) else {
            return sampled(t, |p| self.surface_distance(p).unwrap_or(0.0)) * SAMPLED_SAFETY;
        };
        sampled(t, |p| {
            self.closest_from(p, seed, f64::MAX)
                .map_or(0.0, |c| c.distance)
        }) * SAMPLED_SAFETY
    }

    /// The distance from `p` to the face's surface, its trims left out: a
    /// tessellation triangle may reach a hair past a trim, where the
    /// distance to the trimmed face would be to its boundary, not its
    /// surface.
    fn surface_distance(&self, p: Point3) -> Option<f64> {
        let cands = match &self.geometry {
            Geometry::Quad(a) => self.quad_candidates(a, p),
            Geometry::Nurbs(n, g) => self.nurbs_candidates(n, g, p),
        };
        cands
            .iter()
            .map(|c| c.0)
            .filter(|d| d.is_finite())
            .min_by(f64::total_cmp)
    }

    /// The closest point to `p` on the face's surface, ignoring its trim
    /// (refinement places new points on a boundary edge on both faces'
    /// surfaces; a polygonal trim would hold such a point off the curve).
    pub(crate) fn on_surface(&self, p: Point3) -> Option<Point3> {
        let cands = match &self.geometry {
            Geometry::Quad(a) => self.quad_candidates(a, p),
            Geometry::Nurbs(n, g) => self.nurbs_candidates(n, g, p),
        };
        cands
            .iter()
            .filter(|c| c.0.is_finite())
            .min_by(|a, b| a.0.total_cmp(&b.0))
            .and_then(|c| self.eval(c.1, c.2))
    }

    /// The face number given by the importer (`BrepFace::id`).
    pub fn number(&self) -> u32 {
        self.number
    }

    /// A box that holds the whole face (it may be larger than the face).
    pub fn bounding_box(&self) -> Aabb {
        self.bbox
    }

    fn d1(&self, u: f64, v: f64) -> Option<(Point3, Vec3, Vec3)> {
        match &self.geometry {
            Geometry::Quad(a) => Some(a.d1(u, v)),
            Geometry::Nurbs(n, _) => n.d1(u, v),
        }
    }

    fn eval(&self, u: f64, v: f64) -> Option<Point3> {
        match &self.geometry {
            Geometry::Quad(a) => Some(a.d1(u, v).0),
            Geometry::Nurbs(n, _) => n.d1(u, v).map(|d| d.0),
        }
    }

    /// The outward unit normal at (u, v), with a fallback direction for a
    /// degenerate point.
    fn normal(&self, u: f64, v: f64) -> Option<Vec3> {
        let n = match &self.geometry {
            Geometry::Quad(a) => a.normal(u, v),
            Geometry::Nurbs(n, _) => n.normal(u, v).or_else(|| {
                // At a pole: the limit, taken a hair towards the box centre.
                let (cu, cv) = (
                    0.5 * (self.search[0] + self.search[1]),
                    0.5 * (self.search[2] + self.search[3]),
                );
                [1e-7, 1e-5, 1e-3]
                    .into_iter()
                    .find_map(|k| n.normal(u + (cu - u) * k, v + (cv - v) * k))
            }),
        }?;
        Some(if self.reversed { -n } else { n })
    }

    fn surface_point(&self, u: f64, v: f64, fallback: Vec3) -> Option<SurfacePoint> {
        let point = self.eval(u, v)?;
        let normal = self
            .normal(u, v)
            .and_then(|n| UnitVec3::new(n).ok())
            .or_else(|| UnitVec3::new(fallback).ok())
            .unwrap_or(UnitVec3::Z);
        Some(SurfacePoint {
            point,
            normal,
            position: Some(FacePosition {
                face: self.number,
                uv: Uv { u, v },
            }),
        })
    }

    fn wrapped(&self, uv: Uv) -> (f64, f64) {
        let u = self
            .period_u
            .map_or(uv.u, |p| wrap(uv.u, self.bounds[0], p));
        let v = self
            .period_v
            .map_or(uv.v, |p| wrap(uv.v, self.bounds[2], p));
        (u, v)
    }

    fn in_box(&self, u: f64, v: f64) -> bool {
        let b = self.bounds;
        let (tu, tv) = (TOL * (1.0 + b[1] - b[0]), TOL * (1.0 + b[3] - b[2]));
        u >= b[0] - tu && u <= b[1] + tu && v >= b[2] - tv && v <= b[3] + tv
    }

    fn inside_one(&self, u: f64, v: f64) -> bool {
        if self.loops.is_empty() {
            return self.in_box(u, v);
        }
        self.trim.inside(u, v)
    }

    /// The loops used for boundary searches: the trims, or the box.
    fn boundary_loops(&self) -> Vec<Vec<(f64, f64)>> {
        if self.loops.is_empty() {
            let b = self.bounds;
            vec![vec![(b[0], b[2]), (b[1], b[2]), (b[1], b[3]), (b[0], b[3])]]
        } else {
            self.loops.clone()
        }
    }

    fn clamp_search(&self, u: f64, v: f64) -> (f64, f64) {
        let s = self.search;
        (u.clamp(s[0], s[1]), v.clamp(s[2], s[3]))
    }

    /// Distance squared from `q` to the surface at (u, v); infinite when it
    /// cannot be evaluated.
    fn d2_at(&self, q: Point3, u: f64, v: f64) -> f64 {
        self.eval(u, v).map_or(f64::INFINITY, |p| dist2(p, q))
    }

    // ---- closest point ----------------------------------------------------

    /// The closest point of the trimmed face to `point` when it is no
    /// further than `max_distance`, otherwise `None`. A search for the
    /// nearest of several faces passes the best distance so far, so a face
    /// that cannot beat it is passed over at the cost of its bounds.
    pub fn closest_within(&self, point: Point3, max_distance: f64) -> Option<FaceClosest> {
        self.closest_query(point, max_distance, None)
    }

    /// As [`closest_within`](Self::closest_within), starting the search of a
    /// B-spline face from `seed` (for example the face position of the
    /// tessellation's contact, or of the previous answer along a tool line).
    /// The answer is the same as without the seed: the seed only gives the
    /// search a near answer early, so it passes over more of the face.
    pub fn closest_from(&self, point: Point3, seed: Uv, max_distance: f64) -> Option<FaceClosest> {
        self.closest_query(point, max_distance, Some(seed))
    }

    fn closest_query(&self, point: Point3, limit: f64, seed: Option<Uv>) -> Option<FaceClosest> {
        if !point.is_finite() || limit.is_nan() || limit < 0.0 {
            return None;
        }
        let inside = |c: &(f64, f64, f64)| self.contains(Uv { u: c.1, v: c.2 });
        // The searches pass over what cannot beat their bound by the
        // tolerance: searching to the limit plus the tolerance keeps every
        // answer within the limit.
        let reported = limit;
        let limit = limit + SEARCH_TOLERANCE;
        let best = match (&self.geometry, &self.hull) {
            (Geometry::Quad(a), _) => {
                let mut cands = self.quad_candidates(a, point);
                cands.retain(|c| c.0.is_finite());
                cands.sort_by(|a, b| a.0.total_cmp(&b.0));
                match cands.first() {
                    Some(first) if inside(first) => Some(*first),
                    _ => {
                        let interior = cands.iter().find(|c| inside(c)).copied();
                        let bound = interior.map_or(limit, |c| c.0.min(limit));
                        let edge = self.boundary_closest(point, bound);
                        match (interior, edge) {
                            (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
                            (a, b) => a.or(b),
                        }
                    }
                }
            }
            (Geometry::Nurbs(n, _), Some(tree)) => {
                // The boundary first: where the surface's own nearest point
                // lies outside the trims, its answer is what lets the cells
                // along the boundary be passed over.
                let edge = self.boundary_closest(point, limit);
                let bound = edge.map_or(limit, |c| c.0.min(limit));
                let interior = self.nurbs_search(n, tree, point, bound, seed);
                match (interior, edge) {
                    (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
                    (a, b) => a.or(b),
                }
                .map(|c| self.refine(n, point, c))
            }
            (Geometry::Nurbs(n, g), None) => {
                let mut cands = self.nurbs_candidates(n, g, point);
                cands.retain(|c| c.0.is_finite());
                cands.sort_by(|a, b| a.0.total_cmp(&b.0));
                match cands.first() {
                    Some(first) if inside(first) => Some(*first),
                    _ => {
                        let interior = cands.iter().find(|c| inside(c)).copied();
                        let edge = self.boundary_closest(point, f64::INFINITY);
                        match (interior, edge) {
                            (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
                            (a, b) => a.or(b),
                        }
                    }
                }
            }
        }?;
        let (d, u, v) = best;
        if d > reported {
            return None;
        }
        let eval = self.eval(u, v)?;
        let sp = self.surface_point(u, v, point - eval)?;
        Some(FaceClosest {
            uv: Uv { u, v },
            distance: d,
            point: sp,
        })
    }

    /// The searches' answer `(distance, u, v)` is good to their tolerance: a
    /// Newton search from it, and near a singular point of the
    /// parametrisation (a pole, where Newton stalls: OI-72) the pattern
    /// search, pin it down, kept where they gain and stay on the face.
    fn refine(&self, n: &Nurbs, q: Point3, c: (f64, f64, f64)) -> (f64, f64, f64) {
        let mut best = c;
        let keep = |d: f64, u: f64, v: f64, best: &mut (f64, f64, f64)| {
            if d < best.0 && self.contains(Uv { u, v }) {
                *best = (d, u, v);
            }
        };
        let (u, v, d) = self.lm_closest(n, q, best.1, best.2);
        keep(d, u, v, &mut best);
        let near_pole = n.d1(best.1, best.2).is_none_or(|(_, du, dv)| {
            du.length() <= 1e-2 * n.scale_u || dv.length() <= 1e-2 * n.scale_v
        });
        if near_pole {
            let (u, v, d) = self.polish(q, best.1, best.2);
            keep(d, u, v, &mut best);
            // From the grid's seeds as well, which reach the pole from the
            // side of the nearest regular points.
            if let Geometry::Nurbs(_, g) = &self.geometry {
                for (d, u, v) in self.nurbs_candidates(n, g, q) {
                    keep(d, u, v, &mut best);
                }
            }
        }
        best
    }

    /// The nearest point of a B-spline face's inside (within its trims) to
    /// `q`, no further than `limit`: a branch and bound over the face's
    /// cells. A cell is passed over when its lower bound is within
    /// [`SEARCH_TOLERANCE`] of the best answer, when it lies wholly outside
    /// the trims, or when it is no larger than the tolerance; otherwise its
    /// middle is tried, a damped Newton search starts there when the middle
    /// beats the best answer, and the cell is split in two. Nothing is
    /// skipped on a guess, so the answer is within the tolerance of the
    /// nearest inside point, whatever the seed.
    fn nurbs_search(
        &self,
        n: &Nurbs,
        tree: &hull::HullTree,
        q: Point3,
        limit: f64,
        seed: Option<Uv>,
    ) -> Option<(f64, f64, f64)> {
        let mut best: (f64, f64, f64) = (limit, f64::NAN, f64::NAN);
        let trimmed = !self.loops.is_empty();
        // (u, v) stay not-a-number until something on the face is found.
        let offer = |d: f64, u: f64, v: f64, best: &mut (f64, f64, f64)| {
            if d < best.0 && d.is_finite() && self.contains(Uv { u, v }) {
                *best = (d, u, v);
            }
        };
        if let Some(s) = seed
            && s.u.is_finite()
            && s.v.is_finite()
        {
            let (u, v) = self.clamp_search(s.u, s.v);
            let (u, v, d) = self.lm_closest(n, q, u, v);
            offer(d, u, v, &mut best);
        }
        let mut heap = BinaryHeap::new();
        let mut order = 0u64;
        if let Some(root) = tree.nodes.get(tree.root as usize) {
            heap.push(Pending {
                lower: root.bound.lower(q),
                order,
                item: Cell::Stored(tree.root),
            });
        }
        let mut looked = 0;
        let mut settled: Vec<(f64, f64)> = Vec::new();
        while let Some(Pending {
            lower, item: cell, ..
        }) = heap.pop()
        {
            if lower >= best.0 - SEARCH_TOLERANCE || looked >= SEARCH_CELLS {
                break;
            }
            looked += 1;
            let (net, depth, size) = match cell {
                Cell::Stored(i) => {
                    let Some(node) = tree.nodes.get(i as usize) else {
                        continue;
                    };
                    if trimmed && self.trim.box_side(node.uv) == Some(false) {
                        continue;
                    }
                    if let Some((a, b)) = node.children {
                        for c in [a, b] {
                            if let Some(child) = tree.nodes.get(c as usize) {
                                order += 1;
                                heap.push(Pending {
                                    lower: child.bound.lower(q),
                                    order,
                                    item: Cell::Stored(c),
                                });
                            }
                        }
                        continue;
                    }
                    let Some(net) = node.net.and_then(|k| tree.nets.get(k as usize)) else {
                        continue;
                    };
                    (Cow::Borrowed(net), SEARCH_DEPTH, node.bound.size())
                }
                Cell::Split(net, depth, size) => {
                    if trimmed && self.trim.box_side(net.uv) == Some(false) {
                        continue;
                    }
                    (Cow::Owned(net), depth, size)
                }
            };
            let [u0, u1, v0, v1] = net.uv;
            let (cu, cv) = (0.5 * (u0 + u1), 0.5 * (v0 + v1));
            let middle = net.centre().distance(q);
            // A Newton search only tightens the bound, so it is spent where
            // it can: from a middle that beats the best answer and lies on
            // the face, in a cell where no earlier search ended.
            let tried = settled
                .iter()
                .any(|&(u, v)| u >= u0 && u <= u1 && v >= v0 && v <= v1);
            if middle < best.0 && !tried && self.contains(Uv { u: cu, v: cv }) {
                let (u, v, d) = self.lm_closest(n, q, cu, cv);
                offer(d, u, v, &mut best);
                settled.push((u, v));
            }
            offer(middle, cu, cv, &mut best);
            if depth == 0 || size <= SEARCH_TOLERANCE {
                continue;
            }
            let (a, b) = net.split(net.longer_in_u());
            for half in [a, b] {
                let bound = half.bound();
                if bound.lower(q) >= best.0 - SEARCH_TOLERANCE {
                    continue;
                }
                order += 1;
                heap.push(Pending {
                    lower: bound.lower(q),
                    order,
                    item: Cell::Split(half, depth - 1, bound.size()),
                });
            }
        }
        if best.1.is_nan() {
            return None;
        }
        Some(best)
    }

    /// The closest point on the trim loops (the box for an untrimmed face)
    /// no further than `limit`, within [`SEARCH_TOLERANCE`]: segments whose
    /// bound is no nearer than the best answer so far are skipped (see the
    /// `trim` module), and each segment left is searched by its own bound.
    fn boundary_closest(&self, q: Point3, limit: f64) -> Option<(f64, f64, f64)> {
        // The image of the nearest segment middle is a point of the
        // boundary: the answer to beat, and the answer if nothing does.
        let mut best: Option<(Found, &trim::Segment)> = None;
        if let Some((d, i)) = self.trim.nearest_centre(q)
            && d <= limit
            && let Some(seg) = self.trim.segments.get(i)
        {
            let (u, v) =
                self.clamp_search_if_nurbs(0.5 * (seg.a.0 + seg.b.0), 0.5 * (seg.a.1 + seg.b.1));
            best = Some(((d, u, v, 0.5), seg));
        }
        for (lower, i) in self.trim.candidates(q, limit) {
            let bound = best.map_or(limit, |b| b.0.0);
            if lower >= bound - SEARCH_TOLERANCE {
                break;
            }
            let Some(seg) = self.trim.segments.get(i) else {
                continue;
            };
            if let Some(c) = self.segment_closest(q, seg, bound)
                && best.is_none_or(|b| c.0 < b.0.0)
            {
                best = Some((c, seg));
            }
        }
        best.map(|(c, seg)| self.polish_segment(q, seg, c))
    }

    /// The closest point of one loop segment's image to `q` when nearer than
    /// `limit`: distance and (u, v).
    ///
    /// A branch and bound over the segment's parameter `t`: the image moves
    /// at most `speed` per unit of `t` (the segment's speed bound), so a
    /// piece of length `w` about a middle at distance `d` comes no nearer
    /// than `d - speed w / 2`. Pieces that cannot beat the best answer by the
    /// tolerance are dropped, the others halved. This finds the nearest point
    /// of a segment whose image closes on itself (a whole circle, as a seam
    /// face's rim is: OI-839), where comparing samples picked the wrong end.
    /// A few Newton steps then pin the position down.
    fn segment_closest(&self, q: Point3, seg: &trim::Segment, limit: f64) -> Option<Found> {
        let ((px, py), (x, y)) = (seg.a, seg.b);
        let speed = 2.0 * seg.radius;
        let at_t = |t: f64| {
            let (u, v) = self.clamp_search_if_nurbs(px + t * (x - px), py + t * (y - py));
            let p = self
                .eval(u, v)
                .unwrap_or(Point3::new(f64::NAN, f64::NAN, f64::NAN));
            (q.distance(p), u, v, p)
        };
        // The best (distance, u, v, t), which also bounds what pieces must beat.
        let mut best: Option<Found> = None;
        let mut bound = limit;
        for (t, p) in [(0.0, seg.ends.0), (1.0, seg.ends.1)] {
            let d = q.distance(p);
            if d < bound {
                let (u, v) = self.clamp_search_if_nurbs(px + t * (x - px), py + t * (y - py));
                (best, bound) = (Some((d, u, v, t)), d);
            }
        }
        // Pieces (lo, hi) with the images of their ends and middle.
        let mut heap: BinaryHeap<Pending<Piece>> = BinaryHeap::new();
        let mut order = 0u64;
        let mut fresh = vec![(0.0, 1.0, seg.ends.0, seg.ends.1)];
        let mut looked = 0;
        loop {
            for (lo, hi, plo, phi) in fresh.drain(..) {
                let m = 0.5 * (lo + hi);
                let (d, u, v, pm) = at_t(m);
                if d < bound {
                    (best, bound) = (Some((d, u, v, m)), d);
                }
                let w = hi - lo;
                let lower = trim::piece_lower(q, pm, 0.5 * speed * w, (plo, phi), seg.bend * w * w);
                if lower < bound - SEARCH_TOLERANCE && speed * w > SEARCH_TOLERANCE {
                    order += 1;
                    heap.push(Pending {
                        lower,
                        order,
                        item: (lo, hi, plo, phi, pm),
                    });
                }
            }
            let Some(Pending {
                lower,
                item: (lo, hi, plo, phi, pm),
                ..
            }) = heap.pop()
            else {
                break;
            };
            if lower >= bound - SEARCH_TOLERANCE || looked >= SEARCH_CELLS {
                break;
            }
            looked += 1;
            let m = 0.5 * (lo + hi);
            fresh.extend([(lo, m, plo, pm), (m, hi, pm, phi)]);
        }
        best
    }

    /// A few Newton steps from the boundary search's answer `(distance, u,
    /// v, t)` on `seg`, kept only where they gain: they pin the position
    /// down beyond the search's tolerance.
    fn polish_segment(&self, q: Point3, seg: &trim::Segment, c: Found) -> (f64, f64, f64) {
        let ((px, py), (x, y)) = (seg.a, seg.b);
        let at_t = |t: f64| {
            let (u, v) = self.clamp_search_if_nurbs(px + t * (x - px), py + t * (y - py));
            (self.d2_at(q, u, v).sqrt(), u, v)
        };
        let (d0, u0, v0, mut t) = c;
        // Newton on the stationarity condition (S - q) . dS/dt = 0 with a
        // differenced slope, kept only where it gains.
        let g = |t: f64| -> Option<f64> {
            let (uu, vv) = (px + t * (x - px), py + t * (y - py));
            let (sp, su, sv) = self.d1(uu, vv)?;
            Some((sp - q).dot(su * (x - px) + sv * (y - py)))
        };
        let mut out = (d0, u0, v0);
        for _ in 0..12 {
            let h = 1e-6;
            let (t1, t2) = ((t - h).max(0.0), (t + h).min(1.0));
            let (Some(g0), Some(g1), Some(g2)) = (g(t), g(t1), g(t2)) else {
                break;
            };
            let slope = (g2 - g1) / (t2 - t1);
            if slope.is_nan() || slope <= 0.0 {
                break;
            }
            let nt = (t - g0 / slope).clamp(0.0, 1.0);
            if (nt - t).abs() <= 1e-15 {
                break;
            }
            let c = at_t(nt);
            if c.0 <= out.0 * (1.0 + 1e-13) {
                t = nt;
                out = c;
            } else {
                break;
            }
        }
        out
    }

    /// The distance from `q` to a point of the face's boundary (the image
    /// of a loop segment's middle): no nearer than the face's answer.
    fn boundary_bound(&self, q: Point3) -> f64 {
        self.trim.nearest_centre(q).map_or(f64::INFINITY, |c| c.0)
    }

    /// The surface point at (u, v), clamped to the search box for a
    /// B-spline (as the boundary search evaluates loops).
    fn eval_clamped(&self, (u, v): (f64, f64)) -> Option<Point3> {
        let (u, v) = self.clamp_search_if_nurbs(u, v);
        self.eval(u, v).filter(|p| p.is_finite())
    }

    fn clamp_search_if_nurbs(&self, u: f64, v: f64) -> (f64, f64) {
        match self.geometry {
            Geometry::Nurbs(..) => self.clamp_search(u, v),
            Geometry::Quad(_) => (u, v),
        }
    }

    fn quad_candidates(&self, a: &Analytic, q: Point3) -> Vec<(f64, f64, f64)> {
        let (cands, on_axis) = a.project(q, self.scale);
        let mut out = Vec::new();
        for (u, v) in cands {
            let (u, v) = self.wrapped(Uv { u, v });
            if on_axis {
                let width = (self.bounds[1] - self.bounds[0]).min(self.period_u.unwrap_or(TAU));
                for k in 0..64 {
                    let uu = self.bounds[0] + width * k as f64 / 63.0;
                    out.push((self.d2_at(q, uu, v).sqrt(), uu, v));
                }
            } else {
                out.push((self.d2_at(q, u, v).sqrt(), u, v));
            }
        }
        out
    }

    /// `r . S_uu`, `r . S_uv` and `r . S_vv` by central differences of the
    /// first derivatives over a small step (one-sided at the box edge).
    fn curvature_terms(&self, n: &Nurbs, u: f64, v: f64, r: Vec3) -> (f64, f64, f64) {
        let s = self.search;
        let (hu, hv) = (1e-6 * (s[1] - s[0]), 1e-6 * (s[3] - s[2]));
        let (up, um) = ((u + hu).min(s[1]), (u - hu).max(s[0]));
        let (vp, vm) = ((v + hv).min(s[3]), (v - hv).max(s[2]));
        let (du, dv) = (up - um, vp - vm);
        let (Some(a), Some(b), Some(c), Some(d)) =
            (n.d1(up, v), n.d1(um, v), n.d1(u, vp), n.d1(u, vm))
        else {
            return (0.0, 0.0, 0.0);
        };
        let ok = du > 0.0 && dv > 0.0;
        if !ok {
            return (0.0, 0.0, 0.0);
        }
        let suu = (a.1 - b.1) * (1.0 / du);
        let suv = (c.1 - d.1) * (1.0 / dv);
        let svv = (c.2 - d.2) * (1.0 / dv);
        (r.dot(suu), r.dot(suv), r.dot(svv))
    }

    /// Damped Newton on `|S(u, v) - q|^2`, clamped to the search box.
    fn lm_closest(&self, n: &Nurbs, q: Point3, mut u: f64, mut v: f64) -> (f64, f64, f64) {
        let mut lambda = 1e-3;
        let mut f = self.d2_at(q, u, v);
        for _ in 0..80 {
            let Some((p, su, sv)) = n.d1(u, v) else { break };
            let r = p - q;
            let (a, b, c) = (su.dot(su), su.dot(sv), sv.dot(sv));
            let (g1, g2) = (r.dot(su), r.dot(sv));
            // The curvature term r . S_ij, from differences of the first
            // derivatives. Without it the iteration converges only linearly
            // (or not at all) from far away on a convex surface.
            let (huu, huv, hvv) = self.curvature_terms(n, u, v, r);
            let (a, b, c) = (a + huu, b + huv, c + hvv);
            let mu = 1e-12 * (a.abs() + c.abs()) + 1e-300;
            let mut accepted = false;
            for _ in 0..20 {
                // A parameter held on the box edge by its gradient is fixed;
                // the other is solved alone (a projected Newton step).
                let sb = self.search;
                let fix_u = (u <= sb[0] && g1 > 0.0) || (u >= sb[1] && g1 < 0.0);
                let fix_v = (v <= sb[2] && g2 > 0.0) || (v >= sb[3] && g2 < 0.0);
                let (haa, hcc) = (a + lambda * (a.abs() + mu), c + lambda * (c.abs() + mu));
                let step = match (fix_u, fix_v) {
                    (true, true) => Some([0.0, 0.0]),
                    (true, false) => (hcc > 0.0).then(|| [0.0, -g2 / hcc]),
                    (false, true) => (haa > 0.0).then(|| [-g1 / haa, 0.0]),
                    (false, false) => solve2([[haa, b], [b, hcc]], [-g1, -g2]),
                };
                let Some([du, dv]) = step else {
                    lambda *= 4.0;
                    continue;
                };
                let (nu, nv) = self.clamp_search(u + du, v + dv);
                let fn_ = self.d2_at(q, nu, nv);
                // Equal to rounding counts: near the minimum the distance is
                // flat, and the step is what pins the position down.
                if fn_ <= f * (1.0 + 1e-13) {
                    let moved = (nu - u).abs() + (nv - v).abs();
                    (u, v, f) = (nu, nv, fn_);
                    lambda = (lambda * 0.2).max(1e-12);
                    accepted = moved > 1e-14;
                    break;
                }
                lambda *= 4.0;
            }
            if !accepted {
                break;
            }
        }
        (u, v, f.sqrt())
    }

    /// A derivative-free pattern search from (u, v), shrinking from one grid
    /// cell; it moves off the stalls a gradient method has at singular points.
    fn polish(&self, q: Point3, mut u: f64, mut v: f64) -> (f64, f64, f64) {
        let s = self.search;
        let (mut hu, mut hv) = ((s[1] - s[0]) / 16.0, (s[3] - s[2]) / 16.0);
        let mut f = self.d2_at(q, u, v);
        for _ in 0..40 {
            let mut best = (f, u, v);
            for (du, dv) in [
                (1.0, 0.0),
                (-1.0, 0.0),
                (0.0, 1.0),
                (0.0, -1.0),
                (1.0, 1.0),
                (1.0, -1.0),
                (-1.0, 1.0),
                (-1.0, -1.0),
            ] {
                let (nu, nv) = self.clamp_search(u + du * hu, v + dv * hv);
                let d = self.d2_at(q, nu, nv);
                if d < best.0 {
                    best = (d, nu, nv);
                }
            }
            if best.0 < f {
                (f, u, v) = best;
            } else {
                hu *= 0.5;
                hv *= 0.5;
            }
        }
        (u, v, f.sqrt())
    }

    fn nurbs_candidates(&self, n: &Nurbs, g: &Grid, q: Point3) -> Vec<(f64, f64, f64)> {
        let s = self.search;
        let uv_of = |idx: usize| {
            let (i, j) = (idx / g.nv, idx % g.nv);
            (
                s[0] + (s[1] - s[0]) * i as f64 / (g.nu - 1) as f64,
                s[2] + (s[3] - s[2]) * j as f64 / (g.nv - 1) as f64,
            )
        };
        let d_of = |idx: usize| g.pts.get(idx).map_or(f64::INFINITY, |p| dist2(*p, q));
        let mut ranked: Vec<(f64, usize)> = (0..g.pts.len()).map(|i| (d_of(i), i)).collect();
        ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut seeds: Vec<usize> = Vec::new();
        // The nearest regular grid points.
        for &(_, i) in &ranked {
            if seeds.len() >= 2 {
                break;
            }
            if !g.singular.get(i).copied().unwrap_or(false) {
                seeds.push(i);
            }
        }
        // The grid's local minima, nearest first.
        let mut minima = 0;
        for &(d, i) in &ranked {
            if minima >= 4 {
                break;
            }
            let (gi, gj) = (i / g.nv, i % g.nv);
            let mut is_min = true;
            for (di, dj) in [
                (-1i64, -1i64),
                (-1, 0),
                (-1, 1),
                (0, -1),
                (0, 1),
                (1, -1),
                (1, 0),
                (1, 1),
            ] {
                let (ni, nj) = (gi as i64 + di, gj as i64 + dj);
                if ni < 0 || nj < 0 || ni as usize >= g.nu || nj as usize >= g.nv {
                    continue;
                }
                let k = ni as usize * g.nv + nj as usize;
                let dk = d_of(k);
                if dk < d || (dk <= d && k < i) {
                    is_min = false;
                    break;
                }
            }
            if is_min {
                minima += 1;
                if !seeds.contains(&i) {
                    seeds.push(i);
                }
            }
        }
        // The grid point nearest the nearest tessellation vertex.
        let near_vertex = self
            .vertices
            .iter()
            .min_by(|a, b| dist2(**a, q).total_cmp(&dist2(**b, q)));
        if let Some(tv) = near_vertex
            && let Some(&(_, i)) = ranked.iter().min_by(|a, b| {
                let da = g.pts.get(a.1).map_or(f64::INFINITY, |p| dist2(*p, *tv));
                let db = g.pts.get(b.1).map_or(f64::INFINITY, |p| dist2(*p, *tv));
                da.total_cmp(&db).then(a.1.cmp(&b.1))
            })
            && !seeds.contains(&i)
        {
            seeds.push(i);
        }
        let mut found: Vec<(f64, f64, f64)> = seeds
            .iter()
            .map(|&i| {
                let (u, v) = uv_of(i);
                let (u, v, d) = self.lm_closest(n, q, u, v);
                (d, u, v)
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        found
            .into_iter()
            .enumerate()
            .map(|(k, (d, u, v))| {
                if k < 2 {
                    let (pu, pv, pd) = self.polish(q, u, v);
                    // Only a real gain beats the Gauss-Newton answer, whose position is
                    // better pinned down than the search's.
                    if pd < d * (1.0 - 1e-9) {
                        (pd, pu, pv)
                    } else {
                        (d, u, v)
                    }
                } else {
                    (d, u, v)
                }
            })
            .collect()
    }

    // ---- rays -------------------------------------------------------------

    fn make_hit(&self, t: f64, u: f64, v: f64, p: Point3, dir: Vec3) -> Option<RayHit> {
        let sp = self.surface_point(u, v, -dir)?;
        Some(RayHit {
            distance: t,
            point: p,
            normal: sp.normal,
            position: sp.position,
        })
    }

    fn nurbs_ray(
        &self,
        n: &Nurbs,
        g: &Grid,
        o: Point3,
        d: Vec3,
        max: f64,
    ) -> Vec<(f64, f64, f64, Point3)> {
        let s = self.search;
        let tol = 1e-10 + 1e-12 * self.scale;
        let mut hits: Vec<(f64, f64, f64, Point3)> = Vec::new();
        for (idx, p) in g.pts.iter().enumerate() {
            let reach = g.reach.get(idx).copied().unwrap_or(0.0);
            let w = *p - o;
            let t0 = w.dot(d);
            let off = (w - d * t0).length();
            if off > 1.25 * reach + 1e-9 || t0 < -reach - 1e-9 || t0 > max + reach + 1e-9 {
                continue;
            }
            let (i, j) = (idx / g.nv, idx % g.nv);
            let u = s[0] + (s[1] - s[0]) * i as f64 / (g.nu - 1) as f64;
            let v = s[2] + (s[3] - s[2]) * j as f64 / (g.nv - 1) as f64;
            let Some((u, v, _)) = self.lm_ray(n, o, d, (u, v, t0), tol) else {
                continue;
            };
            let Some((p, _, _)) = n.d1(u, v) else {
                continue;
            };
            let t = (p - o).dot(d);
            if !(-1e-9..=max + 1e-9).contains(&t) {
                continue;
            }
            let t = t.max(0.0);
            if hits
                .iter()
                .any(|h| (h.0 - t).abs() < 1e-7 && h.3.distance(p) < 1e-7)
            {
                continue;
            }
            hits.push((t, u, v, p));
        }
        hits
    }

    /// Damped Newton on `S(u, v) - o - t d = 0`, clamped to the search box.
    fn lm_ray(
        &self,
        n: &Nurbs,
        o: Point3,
        d: Vec3,
        start: (f64, f64, f64),
        tol: f64,
    ) -> Option<(f64, f64, f64)> {
        let (mut u, mut v, mut t) = start;
        let resid = |u: f64, v: f64, t: f64| n.d1(u, v).map(|(p, su, sv)| (p - o - d * t, su, sv));
        let (mut r, mut su, mut sv) = resid(u, v, t)?;
        let mut f = r.length();
        let mut lambda = 1e-4;
        for _ in 0..120 {
            if f <= tol {
                return Some((u, v, t));
            }
            let cols = [su, sv, -d];
            let mut jtj = [[0.0; 3]; 3];
            let mut g = [0.0; 3];
            for (i, ci) in cols.iter().enumerate() {
                for (j, cj) in cols.iter().enumerate() {
                    if let Some(x) = jtj.get_mut(i).and_then(|row| row.get_mut(j)) {
                        *x = ci.dot(*cj);
                    }
                }
                put(&mut g, i, ci.dot(r));
            }
            let diag_max = jtj[0][0].max(jtj[1][1]).max(jtj[2][2]);
            let mu = 1e-12 * diag_max + 1e-300;
            let mut accepted = false;
            for _ in 0..20 {
                let mut m = jtj;
                for k in 0..3 {
                    if let Some(x) = m.get_mut(k).and_then(|row| row.get_mut(k)) {
                        *x += lambda * (*x + mu);
                    }
                }
                let Some([du, dv, dt]) = solve3(m, [-g[0], -g[1], -g[2]]) else {
                    lambda *= 4.0;
                    continue;
                };
                let (nu, nv) = self.clamp_search(u + du, v + dv);
                let nt = t + dt;
                if let Some((nr, nsu, nsv)) = resid(nu, nv, nt) {
                    let nf = nr.length();
                    if nf < f {
                        (u, v, t, r, su, sv, f) = (nu, nv, nt, nr, nsu, nsv, nf);
                        lambda = (lambda * 0.2).max(1e-12);
                        accepted = true;
                        break;
                    }
                }
                lambda *= 4.0;
            }
            if !accepted {
                break;
            }
        }
        (f <= tol).then_some((u, v, t))
    }
}

impl ParametricFace for ExactFace {
    fn uv_bounds(&self) -> (Uv, Uv) {
        (
            Uv {
                u: self.bounds[0],
                v: self.bounds[2],
            },
            Uv {
                u: self.bounds[1],
                v: self.bounds[3],
            },
        )
    }

    fn point_normal(&self, uv: Uv) -> Option<SurfacePoint> {
        if !uv.u.is_finite() || !uv.v.is_finite() {
            return None;
        }
        let (u, v) = self.wrapped(uv);
        if !self.in_box(u, v) {
            return None;
        }
        let sp = self.surface_point(u, v, Vec3::ZERO)?;
        // Without a normal there is no answer, not a made-up one.
        self.normal(u, v)?;
        Some(sp)
    }

    fn closest(&self, point: Point3) -> Option<FaceClosest> {
        self.closest_within(point, f64::INFINITY)
    }

    fn ray_hits(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Vec<RayHit> {
        let d = direction.get();
        if !origin.is_finite() || max_distance.is_nan() || max_distance < 0.0 {
            return Vec::new();
        }
        let mut out = Vec::new();
        match &self.geometry {
            Geometry::Quad(a) => {
                let mut ts = a.ray_ts(origin, d);
                ts.retain(|t| t.is_finite() && *t >= 0.0 && *t <= max_distance);
                ts.sort_by(f64::total_cmp);
                for t in ts {
                    let p = origin + d * t;
                    let (u, v) = a.uv_of(p);
                    let (u, v) = self.wrapped(Uv { u, v });
                    if self.contains(Uv { u, v })
                        && let Some(h) = self.make_hit(t, u, v, p, d)
                    {
                        out.push(h);
                    }
                }
            }
            Geometry::Nurbs(n, g) => {
                let mut hits = self.nurbs_ray(n, g, origin, d, max_distance);
                hits.sort_by(|a, b| a.0.total_cmp(&b.0));
                for (t, u, v, p) in hits {
                    if self.contains(Uv { u, v })
                        && let Some(h) = self.make_hit(t, u, v, p, d)
                    {
                        out.push(h);
                    }
                }
            }
        }
        out
    }

    fn contains(&self, uv: Uv) -> bool {
        if !uv.u.is_finite() || !uv.v.is_finite() {
            return false;
        }
        let (u, v) = self.wrapped(uv);
        let shifts = |x: f64, period: Option<f64>| match period {
            Some(p) => ([x, x - p, x + p], 3),
            None => ([x, x, x], 1),
        };
        let (us, nu) = shifts(u, self.period_u);
        let (vs, nv) = shifts(v, self.period_v);
        us.iter()
            .take(nu)
            .any(|&x| vs.iter().take(nv).any(|&y| self.inside_one(x, y)))
    }
}

// ---------------------------------------------------------------------------
// The source.

/// The faces of a B-rep model as a [`SurfaceSource`] (IMP-02).
///
/// [`SurfaceSource::project`] is the nearest point over the faces and
/// [`SurfaceSource::cast_ray`] the first trimmed hit; answers carry the
/// face's number (`BrepFace::id`) and (u, v) in a [`FacePosition`]. Faces are
/// visited nearest bounding box first with ties by face order, so answers are
/// deterministic. The tessellation is the faces' tessellations joined, and
/// tool drops fall back to it (OI-81 stays open).
#[derive(Debug)]
pub struct BrepSurface {
    faces: Vec<ExactFace>,
    mesh: TriangleMesh,
    face_of_triangle: Vec<FaceId>,
    fallback: Option<MeshSurface>,
    bounds: Aabb,
    holes: Vec<Hole>,
    /// Whether ball drops use the exact faces (decision 0277).
    exact_drops: bool,
    /// The tessellation's stated largest deviation from the faces, mm (the
    /// import's linear deflection).
    deflection: f64,
    /// Each tessellation triangle's measured error against its face
    /// ([`ExactFace::triangle_error`]), and the largest of them.
    triangle_bands: Vec<crate::gap::Band>,
    largest_error: f64,
    /// The pairs of exact faces that meet only at outside corners
    /// ([`crate::brep_edges::outside_pairs`]): their triangles clip each
    /// other where the mesh alone would not ([`exact_convex`]).
    outside_pairs: std::sync::Arc<crate::brep_edges::PartEdges>,
    /// The tessellation refined for a target error, kept per target (the
    /// bits of the target): built on the first gap query that needs it.
    refined: std::sync::Mutex<Vec<(u64, RefinedSurface)>>,
}

/// A refined tessellation and the mesh surface over it, shared by queries.
type RefinedSurface = std::sync::Arc<(crate::refine::Refined, MeshSurface)>;

impl BrepSurface {
    /// All faces of `model`. Fails when there are none or one is invalid.
    pub fn new(model: &BrepModel) -> Result<Self> {
        let faces = model
            .faces
            .iter()
            .map(ExactFace::new)
            .collect::<Result<Vec<_>>>()?;
        let (mesh, face_of_triangle) = model.joined_tessellation();
        Self::assemble(faces, mesh, face_of_triangle, find_holes(model)).map(|s| {
            s.with_outside_pairs(model)
                .with_deflection(model.tessellation.linear)
        })
    }

    /// Only the faces named in `ids` (the user's face selection). Fails when
    /// an ID is not in the model or the selection is empty.
    pub fn with_faces(model: &BrepModel, ids: &[FaceId]) -> Result<Self> {
        for id in ids {
            if !model.faces.iter().any(|f| f.id == *id) {
                return Err(PathError::Surface(format!(
                    "face {} is not in the model",
                    id.0
                )));
            }
        }
        let chosen: Vec<&BrepFace> = model.faces.iter().filter(|f| ids.contains(&f.id)).collect();
        let faces = chosen
            .iter()
            .map(|f| ExactFace::new(f))
            .collect::<Result<Vec<_>>>()?;
        let mut mesh = TriangleMesh::default();
        let mut face_of_triangle = Vec::new();
        for f in chosen {
            let base = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
            mesh.vertices.extend_from_slice(&f.tessellation.vertices);
            for t in &f.tessellation.triangles {
                mesh.triangles.push(t.map(|i| i.saturating_add(base)));
                face_of_triangle.push(f.id);
            }
        }
        // A hole is selected by any face of its wall (decision record 0051
        // item 2); its ends are found in the whole model.
        let holes = find_holes(model)
            .into_iter()
            .filter(|h| h.faces.iter().any(|f| ids.contains(f)))
            .collect();
        Self::assemble(faces, mesh, face_of_triangle, holes).map(|s| {
            s.with_outside_pairs(model)
                .with_deflection(model.tessellation.linear)
        })
    }

    /// This source with the pairs of its faces that meet only at outside
    /// corners of `model`'s edges.
    fn with_outside_pairs(mut self, model: &BrepModel) -> Self {
        self.outside_pairs =
            std::sync::Arc::new(crate::brep_edges::outside_pairs(model, &self.faces));
        self
    }

    /// The rule that marks convex the triangles on faces meeting at an
    /// outside corner ([`exact_convex`]), for a mesh whose triangle `i` is on
    /// `faces[i]` with band `bands[i]`.
    fn convex_rule(
        &self,
        faces: Vec<FaceId>,
        bands: Vec<crate::gap::Band>,
    ) -> crate::surface::NeighbourRule {
        let (pairs, near) = (
            std::sync::Arc::clone(&self.outside_pairs),
            self.edge_reach(),
        );
        std::sync::Arc::new(move |mesh, neighbours| {
            exact_convex(mesh, neighbours, &faces, &bands, &pairs, near);
        })
    }

    /// How far a tessellation corner on a part edge may be from the edge's
    /// points: the edge is sampled at the model's tolerance, and its faces'
    /// tessellations are within it, so twice the stated deviation, and a
    /// micrometre more.
    fn edge_reach(&self) -> f64 {
        2.0 * self.deflection + 1e-3
    }

    /// This source with the tessellation's stated deviation; a value that
    /// is not a positive finite number counts as none.
    fn with_deflection(mut self, linear: f64) -> Self {
        self.deflection = if linear.is_finite() && linear > 0.0 {
            linear
        } else {
            0.0
        };
        self.with_errors()
    }

    fn assemble(
        faces: Vec<ExactFace>,
        mesh: TriangleMesh,
        face_of_triangle: Vec<FaceId>,
        holes: Vec<Hole>,
    ) -> Result<Self> {
        let mut it = faces.iter().map(ExactFace::bounding_box);
        let first = it
            .next()
            .ok_or_else(|| PathError::Surface("the model has no faces".to_owned()))?;
        let bounds = it.fold(first, |a, b| Aabb {
            min: Point3::new(
                a.min.x.min(b.min.x),
                a.min.y.min(b.min.y),
                a.min.z.min(b.min.z),
            ),
            max: Point3::new(
                a.max.x.max(b.max.x),
                a.max.y.max(b.max.y),
                a.max.z.max(b.max.z),
            ),
        });
        let mesh = oriented(&faces, mesh, &face_of_triangle);
        let fallback = if mesh.triangles.is_empty() {
            None
        } else {
            Some(MeshSurface::new(&mesh)?)
        };
        Ok(Self {
            faces,
            mesh,
            face_of_triangle,
            fallback,
            bounds,
            holes,
            exact_drops: false,
            deflection: 0.0,
            triangle_bands: Vec::new(),
            largest_error: 0.0,
            outside_pairs: std::sync::Arc::default(),
            refined: std::sync::Mutex::new(Vec::new()),
        })
    }

    /// The gap of `profile` at `line` on the triangles of `surface` its first
    /// search left `short` and their convex neighbours (each with its band
    /// and face), refined against their exact faces until each band is
    /// within [`RECHECK_BAND`]; `None` when there are more than
    /// [`RECHECK_TRIANGLES`] of them or the refined patch cannot be indexed.
    #[allow(clippy::too_many_arguments)]
    fn recheck(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &crate::gap::GapQuery,
        surface: &MeshSurface,
        bands: &[crate::gap::Band],
        faces: &[FaceId],
        short: &[u32],
    ) -> Option<crate::gap::ToolGap> {
        // Only the triangles the first search left short, and the convex
        // neighbours whose planes clip them: every other triangle was proven
        // at least the acceptance by its own bound, and each triangle's bound
        // is sound alone (it holds its own exact face's depth over its own
        // footprint), so the pose passes if these do (lane SE-PERF measured
        // rechecking every triangle near the tool as too slow). A neighbour
        // left out only loses its clip, which counts more, never less.
        let mut near: Vec<u32> = short
            .iter()
            .flat_map(|&t| std::iter::once(t).chain(surface.convex_neighbour_indices(t)))
            .collect();
        near.sort_unstable();
        near.dedup();
        if near.is_empty() || near.len() > RECHECK_TRIANGLES {
            return None;
        }
        let mesh = surface.tessellation();
        let mut index: std::collections::BTreeMap<u32, u32> = std::collections::BTreeMap::new();
        let mut patch = TriangleMesh {
            vertices: Vec::new(),
            triangles: Vec::new(),
        };
        let (mut face_of, mut patch_bands) = (Vec::new(), Vec::new());
        for &i in &near {
            let Some(t) = mesh.triangles.get(i as usize) else {
                continue;
            };
            let mut corners = [0_u32; 3];
            for (slot, v) in corners.iter_mut().zip(t) {
                let next = u32::try_from(patch.vertices.len()).ok()?;
                *slot = *index.entry(*v).or_insert_with(|| {
                    patch.vertices.push(
                        mesh.vertices
                            .get(*v as usize)
                            .copied()
                            .unwrap_or(Point3::ORIGIN),
                    );
                    next
                });
            }
            patch.triangles.push(corners);
            face_of.push(faces.get(i as usize).copied().unwrap_or(FaceId(u32::MAX)));
            patch_bands.push(
                bands
                    .get(i as usize)
                    .copied()
                    .unwrap_or(crate::gap::Band::even(self.deflection)),
            );
        }
        // Rounds: ask the patch, then refine only the triangles it left short
        // whose band is wider than RECHECK_BAND (the wider side to at most
        // half of it, so both sides together are within it), until the pose
        // passes, no such triangle is left, or the patch grows past
        // RECHECK_PATCH triangles. Refining only the triangles that decide
        // the answer keeps the patch small (lane SE-PERF measured refining
        // all of them as far too slow).
        let even = crate::gap::Band::even(self.deflection);
        let accept = query.accept.unwrap_or(f64::NEG_INFINITY);
        let (mut mesh, mut face_of, mut bands) = (patch, face_of, patch_bands);
        // Each patch triangle's triangle in `surface`, through every round.
        let mut origin: Vec<u32> = near.clone();
        let mut answer = None;
        for _ in 0..RECHECK_ROUNDS {
            let mut found = crate::gap::convex_neighbours(&mesh);
            exact_convex(
                &mesh,
                &mut found,
                &face_of,
                &bands,
                &self.outside_pairs,
                self.edge_reach(),
            );
            let fine = inherited(surface, &mesh, &face_of, &origin, found)?;
            let largest = bands.iter().map(|b| b.most()).fold(0.0, f64::max);
            let (g, short) = crate::gap::collect_short(|| {
                fine.tool_gap_with(
                    profile,
                    line,
                    query,
                    &|i| bands.get(i as usize).copied().unwrap_or(even),
                    largest,
                    &|i| face_of.get(i as usize).map(|f| f.0),
                )
            });
            let Some(g) = g else {
                break;
            };
            answer = Some(g);
            if g.lower >= accept {
                break;
            }
            let wide = |i: usize| {
                bands
                    .get(i)
                    .is_some_and(|b| b.above + b.below > RECHECK_BAND)
            };
            // The short triangles and their convex neighbours: a neighbour's
            // band sets how deep below its plane a point must be for the
            // short triangle to count it (gap::clip_depth), so a wide one
            // can leave a triangle with no error of its own short (lane
            // SE-PERF's trace of 28 Nov 2026: the blisk's planar blade side
            // clipped by the curved tip's triangles).
            // SE2-SWITCH experiment 2: the clipping neighbours refined to a
            // tenth of RECHECK_BAND.
            let finer = crate::gap::se2_experiment(2);
            let short_set: std::collections::BTreeSet<u32> = short.iter().copied().collect();
            let neighbour_wide = |i: usize| {
                bands
                    .get(i)
                    .is_some_and(|b| b.above + b.below > 0.1 * RECHECK_BAND)
            };
            let wanted: std::collections::BTreeSet<usize> = short
                .iter()
                .flat_map(|&t| std::iter::once(t).chain(fine.convex_neighbour_indices(t)))
                .map(|t| t as usize)
                .filter(|&t| {
                    let own = u32::try_from(t).is_ok_and(|t| short_set.contains(&t));
                    wide(t) || (finer && !own && neighbour_wide(t))
                })
                .collect();
            if wanted.is_empty() {
                break;
            }
            let floor = if finer
                && wanted
                    .iter()
                    .any(|&t| !u32::try_from(t).is_ok_and(|t| short_set.contains(&t)) && !wide(t))
            {
                0.05 * RECHECK_BAND
            } else {
                0.5 * RECHECK_BAND
            };
            // A quarter of the widest wanted band each round (about one
            // halving of each side), down to RECHECK_BAND: a pose a little
            // short passes after a round or two, without refining all the
            // way down (lane SE-PERF measured that as the recheck's cost).
            let widest = wanted
                .iter()
                .filter_map(|&i| bands.get(i))
                .map(|b| b.most())
                .fold(0.0, f64::max);
            let target = (0.25 * widest).max(floor);
            let r = crate::refine::refine_only(
                &self.faces,
                &mesh,
                &face_of,
                &bands,
                target,
                self.deflection,
                &|i| wanted.contains(&i),
            );
            if r.mesh.triangles.len() > RECHECK_PATCH {
                break;
            }
            origin = r
                .parents
                .iter()
                .map(|&p| origin.get(p).copied().unwrap_or(u32::MAX))
                .collect();
            (mesh, face_of, bands) = (r.mesh, r.faces, r.bands);
        }
        if std::env::var_os("OPENCHUCK_SE2_STATS").is_some() {
            #[allow(clippy::print_stderr)]
            {
                eprintln!("SE2PATCH {}", mesh.triangles.len());
            }
        }
        answer
    }

    /// The tessellation refined until each triangle is within `target` of
    /// its face ([`crate::refine`]), built once per target and kept; `None`
    /// when the refined mesh cannot be indexed.
    fn refined_for(
        &self,
        target: f64,
    ) -> Option<std::sync::Arc<(crate::refine::Refined, MeshSurface)>> {
        let key = target.to_bits();
        let mut kept = self.refined.lock().ok()?;
        if let Some((_, r)) = kept.iter().find(|(k, _)| *k == key) {
            return Some(std::sync::Arc::clone(r));
        }
        let r = crate::refine::refine(
            &self.faces,
            &self.mesh,
            &self.face_of_triangle,
            &self.triangle_bands,
            target,
            self.deflection,
        );
        let surface = MeshSurface::new(&r.mesh)
            .ok()?
            .with_neighbour_rule(self.convex_rule(r.faces.clone(), r.bands.clone()));
        let made = std::sync::Arc::new((r, surface));
        kept.push((key, std::sync::Arc::clone(&made)));
        Some(made)
    }

    /// This source with each triangle's error against its face measured.
    fn with_errors(mut self) -> Self {
        let by_number: std::collections::BTreeMap<u32, usize> = self
            .faces
            .iter()
            .enumerate()
            .map(|(i, f)| (f.number(), i))
            .collect();
        // Each triangle alone, in input order (NFR-06).
        let indices: Vec<usize> = (0..self.mesh.triangles.len()).collect();
        self.triangle_bands = crate::parallel::map_in_order(&indices, |&i| {
            let face = self
                .face_of_triangle
                .get(i)
                .and_then(|id| by_number.get(&id.0))
                .and_then(|&k| self.faces.get(k));
            match (face, self.mesh.triangle(i)) {
                (Some(f), Some(t)) => f.triangle_band(&t),
                _ => crate::gap::Band::even(self.deflection),
            }
        });
        self.largest_error = self
            .triangle_bands
            .iter()
            .map(|b| b.most())
            .fold(0.0, f64::max);
        if let Some(fallback) = self.fallback.take() {
            let rule = self.convex_rule(self.face_of_triangle.clone(), self.triangle_bands.clone());
            self.fallback = Some(fallback.with_neighbour_rule(rule));
        }
        self
    }

    /// This source with drops onto the exact faces (`true`) or onto the
    /// tessellation (`false`, the default): [`SurfaceSource::drop_tool`]
    /// then answers with [`drop_exact`](Self::drop_exact) for a tool that has
    /// an exact drop ([`has_exact_drop`]) and the tessellation for any other
    /// (decisions 0277, 0338 and 0526). A host sets it where the operation's
    /// Exact STEP surface contact is on and applies to its tool
    /// ([`contact::exact_drops`](crate::contact::exact_drops)), on every
    /// surface of the operation alike.
    #[must_use]
    pub fn with_exact_drops(mut self, exact: bool) -> Self {
        self.exact_drops = exact;
        self
    }

    /// Whether drops use the exact faces.
    pub fn exact_drops(&self) -> bool {
        self.exact_drops
    }

    /// The faces, in model order.
    pub fn faces(&self) -> &[ExactFace] {
        &self.faces
    }

    /// The face of each triangle of [`SurfaceSource::tessellation`].
    pub fn face_of_triangle(&self) -> &[FaceId] {
        &self.face_of_triangle
    }

    /// The closest surface point to `point` when it is no further than
    /// `max_distance`, otherwise `None`: [`SurfaceSource::project`] limited to
    /// the faces whose box is within reach. Faces are tried nearest box
    /// first, each passed the best distance so far, so a face that cannot
    /// beat it is passed over at the cost of its bounds.
    pub fn project_within(&self, point: Point3, max_distance: f64) -> Option<SurfacePoint> {
        self.nearest(point, max_distance, None).map(|c| c.point)
    }

    /// As [`project_within`](Self::project_within), asking the face of `hint`
    /// first, from the hint's (u, v): for example the face position of the
    /// tessellation's contact or of the previous answer along a tool line.
    /// The answer is the same as without the hint; a good hint makes it
    /// cheaper.
    pub fn project_from(
        &self,
        point: Point3,
        hint: FacePosition,
        max_distance: f64,
    ) -> Option<SurfacePoint> {
        self.nearest(point, max_distance, Some(hint))
            .map(|c| c.point)
    }

    /// The faces (indices into [`faces`](Self::faces)) whose box comes
    /// within `reach` of `point`: every face with a point within `reach` is
    /// among them, since each face lies in its box.
    pub fn faces_near(&self, point: Point3, reach: f64) -> Vec<usize> {
        if !point.is_finite() || reach.is_nan() {
            return Vec::new();
        }
        self.faces
            .iter()
            .enumerate()
            .filter(|(_, f)| box_distance(&f.bounding_box(), point) <= reach)
            .map(|(i, _)| i)
            .collect()
    }

    /// The faces (indices into [`faces`](Self::faces)) the tool of `profile`
    /// can touch anywhere along `line`: those whose box comes within the
    /// tool's largest radius of the line. The tool lies within that radius
    /// of its axis and each face within its box, so a face left out cannot
    /// be touched at any position on the line.
    pub fn faces_in_reach(&self, profile: &RevolvedProfile, line: &ToolLine) -> Vec<usize> {
        let reach = tool_radius(profile);
        if !line.origin.is_finite() || !reach.is_finite() {
            return Vec::new();
        }
        self.faces
            .iter()
            .enumerate()
            .filter(|(_, f)| {
                let b = f.bounding_box();
                let size = (b.max - b.min).length() + b.max.to_vec().length();
                line_box_distance(&b, line.origin, line.axis.get()) <= reach + 1e-12 * (1.0 + size)
            })
            .map(|(i, _)| i)
            .collect()
    }

    /// The tool dropped along `line` onto the exact faces, when the tool's
    /// lower envelope is a ball (a ball end, or one grown for stock to
    /// leave): within [`DROP_TOLERANCE`] of the highest contact, or, when a
    /// search ran out of its budget, at the bound it stopped at, which is
    /// never below the contact (lane STEPALL-X2, OI-81). `None` for another
    /// profile, or when a face has no exact drop; the caller then drops onto
    /// the tessellation.
    pub fn drop_ball(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<ExactDrop> {
        let r = ball_radius(profile)?;
        if !line.origin.is_finite() {
            return None;
        }
        let ball = drop::Ball::new(line, r);
        let mut order: Vec<(f64, usize)> = self
            .faces
            .iter()
            .enumerate()
            .filter_map(|(i, f)| f.drop_top(&ball).map(|t| (t, i)))
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut search = drop::Search::new(ball);
        for (top, i) in order {
            if top <= search.floor() {
                break;
            }
            if let Some(f) = self.faces.get(i) {
                f.drop_ball(&mut search);
            }
            if search.unsupported {
                return None;
            }
        }
        let best = search.best?;
        let offset = best.s.max(search.unresolved);
        Some(ExactDrop {
            contact: Contact {
                tip: line.at(offset),
                contact: best.point,
                offset,
            },
            position: FacePosition {
                face: best.face,
                uv: best.uv,
            },
            raised: (search.unresolved - best.s).max(0.0),
            looked: search.looked,
        })
    }

    /// The tool dropped along `line` onto the exact faces, when the tool has
    /// an exact drop ([`has_exact_drop`]): a ball by
    /// [`drop_ball`](Self::drop_ball), any other outline of the family by the
    /// outline drop (lane STEPALL-X3, decision 0338), within
    /// [`DROP_TOLERANCE`] of the highest contact along the line, and passing
    /// over only parts that reach the tool within [`DROP_TOLERANCE`] of its
    /// rim; or, when a search ran out of its budget, at the bound it stopped
    /// at, which is never below the contact. `None` for a tool without an
    /// exact drop, or when a face has none; the caller then drops onto the
    /// tessellation. The outline drop is several times slower than a drop on
    /// the tessellation, so it is off by default where a strategy offers it
    /// (OI-1351, decision 0526).
    pub fn drop_exact(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<ExactDrop> {
        if ball_radius(profile).is_some() {
            return self.drop_ball(profile, line);
        }
        let tool = outline::Outline::new(profile)?;
        self.drop_outline(&tool, line)
    }

    fn drop_outline(&self, tool: &outline::Outline, line: &ToolLine) -> Option<ExactDrop> {
        if !line.origin.is_finite() || !line.axis.get().is_finite() {
            return None;
        }
        let mut search = outline::Search::new(tool, line);
        let mut order: Vec<(f64, usize)> = self
            .faces
            .iter()
            .enumerate()
            .filter_map(|(i, f)| f.outline_top(&search).map(|t| (t, i)))
            .collect();
        order.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        for (top, i) in order {
            if top <= search.floor() {
                break;
            }
            if let Some(f) = self.faces.get(i) {
                f.drop_outline(&mut search);
            }
            if search.unsupported {
                return None;
            }
        }
        let best = search.best?;
        let offset = best.s.max(search.unresolved);
        Some(ExactDrop {
            contact: Contact {
                tip: line.at(offset),
                contact: best.point,
                offset,
            },
            position: FacePosition {
                face: best.face,
                uv: best.uv,
            },
            raised: (search.unresolved - best.s).max(0.0),
            looked: search.looked,
        })
    }

    fn nearest(
        &self,
        point: Point3,
        limit: f64,
        hint: Option<FacePosition>,
    ) -> Option<FaceClosest> {
        if !point.is_finite() || limit.is_nan() {
            return None;
        }
        let mut best: Option<FaceClosest> = None;
        let mut first = None;
        if let Some(h) = hint
            && let Some(i) = self.faces.iter().position(|f| f.number() == h.face)
        {
            first = Some(i);
            best = self
                .faces
                .get(i)
                .and_then(|f| f.closest_from(point, h.uv, limit));
        }
        let mut order: Vec<(f64, usize)> = self
            .faces
            .iter()
            .enumerate()
            .filter(|(i, _)| Some(*i) != first)
            .map(|(i, f)| (box_distance(&f.bounding_box(), point), i))
            .filter(|(d, _)| *d <= limit)
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        // The boundary points of the faces (trim loop middles) bound the
        // answer before any face is searched, so a far face met first is
        // passed over at its bounds. A trim loop can stray off its face's
        // surface box, so when nothing is found within that bound the faces
        // are searched again within the caller's limit.
        let mut tight = limit;
        for &(lower, i) in &order {
            if lower > tight {
                break;
            }
            // Never below the face's own box distance, so the face whose
            // boundary gave the bound is searched and can answer it.
            if let Some(f) = self.faces.get(i) {
                tight = tight.min(f.boundary_bound(point).max(lower));
            }
        }
        for pass_limit in [tight, limit] {
            for &(lower, i) in &order {
                let bound = best
                    .as_ref()
                    .map_or(pass_limit, |b| b.distance.min(pass_limit));
                if lower > bound {
                    break;
                }
                if let Some(c) = self
                    .faces
                    .get(i)
                    .and_then(|f| f.closest_within(point, bound))
                    && best.as_ref().is_none_or(|b| c.distance < b.distance)
                {
                    best = Some(c);
                }
            }
            if best.is_some() || tight >= limit {
                break;
            }
        }
        best
    }
}

/// An exact ball drop's answer.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ExactDrop {
    /// The contact, as [`SurfaceSource::drop_tool`] gives it.
    pub contact: Contact,
    /// Where on the faces the contact lies.
    pub position: FacePosition,
    /// How far the tip was raised above the best contact found to the bound
    /// a search stopped at (0 when every search settled to the tolerance).
    pub raised: f64,
    /// Cells and boundary pieces looked at.
    pub looked: usize,
}

/// Whether the tool has an exact drop on the faces
/// ([`BrepSurface::drop_exact`]): a ball ([`ball_radius`]), or an outline
/// whose lower envelope is convex, made of lines of finite slope and arcs
/// centred on the axis that end before they turn upright, and level at the
/// axis: the flat end, the tapered ball (also grown for stock to leave), and
/// a V-bit or chamfer with a flat at the tip (decision 0338). A bull nose, a
/// flat end grown for stock to leave, a sharp V-bit and a concave profile
/// have none (OI-1350). [`SurfaceSource::drop_tool`] uses it on a surface
/// with exact drops (decision 0526).
pub fn has_exact_drop(profile: &RevolvedProfile) -> bool {
    ball_radius(profile).is_some() || outline::Outline::new(profile).is_some()
}

/// The radius of the ball that is the profile's lower envelope, or `None`
/// when its envelope is not a ball centred on the axis one radius above the
/// tip.
pub fn ball_radius(profile: &RevolvedProfile) -> Option<f64> {
    let [e] = profile.envelope() else {
        return None;
    };
    let ProfilePiece::Arc {
        centre,
        radius,
        convex: true,
        ..
    } = e.piece
    else {
        return None;
    };
    let tie = 1e-9 * (1.0 + radius.abs());
    (radius > 0.0
        && centre.radius.0.abs() <= tie
        && (centre.height.0 - radius).abs() <= tie
        && e.r_start <= tie
        && (e.r_end - radius).abs() <= tie)
        .then_some(radius)
}

/// The largest distance of any point of the tool from its axis.
fn tool_radius(profile: &RevolvedProfile) -> f64 {
    profile
        .pieces()
        .iter()
        .map(|p| {
            let ends = p.start().radius.0.abs().max(p.end().radius.0.abs());
            match *p {
                ProfilePiece::Line { .. } => ends,
                ProfilePiece::Arc { centre, radius, .. } => {
                    ends.max(centre.radius.0.abs() + radius.abs())
                }
            }
        })
        .fold(profile.cutting_radius().abs(), f64::max)
}

/// The distance from the line through `o` along the unit `d` to the box: the
/// distance from the line's trace to the box's shadow, both projected along
/// `d` (a convex polygon, the hull of the eight projected corners).
fn line_box_distance(b: &Aabb, o: Point3, d: Vec3) -> f64 {
    // A frame of the plane across the line.
    let a = if d.x.abs() < 0.9 {
        Vec3::new(1.0, 0.0, 0.0)
    } else {
        Vec3::new(0.0, 1.0, 0.0)
    };
    let e1 = a - d * a.dot(d);
    let e1 = e1 * (1.0 / e1.length());
    let e2 = d.cross(e1);
    let mut pts: Vec<(f64, f64)> = (0..8)
        .map(|k| {
            let c = Point3::new(
                if k & 1 == 0 { b.min.x } else { b.max.x },
                if k & 2 == 0 { b.min.y } else { b.max.y },
                if k & 4 == 0 { b.min.z } else { b.max.z },
            ) - o;
            (c.dot(e1), c.dot(e2))
        })
        .collect();
    // The hull, by Andrew's monotone chain.
    pts.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
    let cross = |o: (f64, f64), a: (f64, f64), b: (f64, f64)| {
        (a.0 - o.0) * (b.1 - o.1) - (a.1 - o.1) * (b.0 - o.0)
    };
    let mut hull: Vec<(f64, f64)> = Vec::new();
    for pass in 0..2 {
        let start = hull.len();
        let iter: Box<dyn Iterator<Item = &(f64, f64)>> = if pass == 0 {
            Box::new(pts.iter())
        } else {
            Box::new(pts.iter().rev())
        };
        for &p in iter {
            while hull.len() >= start + 2
                && let [.., a, b] = hull.as_slice()
                && cross(*a, *b, p) <= 0.0
            {
                hull.pop();
            }
            hull.push(p);
        }
        hull.pop();
    }
    if hull.len() < 3 {
        // A box seen edge on: the distance to its shadow's segment or point.
        return pts
            .windows(2)
            .filter_map(|w| match w {
                [a, b] => Some(seg_distance_2d((0.0, 0.0), *a, *b)),
                _ => None,
            })
            .fold(f64::INFINITY, f64::min)
            .min(
                pts.iter()
                    .map(|p| p.0.hypot(p.1))
                    .fold(f64::INFINITY, f64::min),
            );
    }
    let edges = || hull.iter().zip(hull.iter().cycle().skip(1));
    if edges().all(|(a, b)| cross(*a, *b, (0.0, 0.0)) >= 0.0) {
        return 0.0;
    }
    edges()
        .map(|(a, b)| seg_distance_2d((0.0, 0.0), *a, *b))
        .fold(f64::INFINITY, f64::min)
}

fn seg_distance_2d(p: (f64, f64), a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p.0 - a.0) * dx + (p.1 - a.1) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p.0 - a.0 - t * dx).hypot(p.1 - a.1 - t * dy)
}

fn box_distance(b: &Aabb, p: Point3) -> f64 {
    let dx = (b.min.x - p.x).max(p.x - b.max.x).max(0.0);
    let dy = (b.min.y - p.y).max(p.y - b.max.y).max(0.0);
    let dz = (b.min.z - p.z).max(p.z - b.max.z).max(0.0);
    (dx * dx + dy * dy + dz * dz).sqrt()
}

/// Entry distance of the ray into the box, `None` on a miss.
fn box_entry(b: &Aabb, o: Point3, d: Vec3, max: f64) -> Option<f64> {
    let (mut t0, mut t1) = (0.0_f64, max);
    for (lo, hi, oo, dd) in [
        (b.min.x, b.max.x, o.x, d.x),
        (b.min.y, b.max.y, o.y, d.y),
        (b.min.z, b.max.z, o.z, d.z),
    ] {
        if dd.abs() < 1e-300 {
            if oo < lo || oo > hi {
                return None;
            }
        } else {
            let (a, c) = ((lo - oo) / dd, (hi - oo) / dd);
            t0 = t0.max(a.min(c));
            t1 = t1.min(a.max(c));
        }
    }
    (t0 <= t1).then_some(t0)
}

impl SurfaceSource for BrepSurface {
    fn bounds(&self) -> Aabb {
        self.bounds
    }

    fn holes(&self) -> &[Hole] {
        &self.holes
    }

    fn exact_faces(&self) -> Vec<FaceRef<'_>> {
        self.faces
            .iter()
            .map(|f| FaceRef {
                number: f.number(),
                face: f,
            })
            .collect()
    }

    fn project(&self, point: Point3) -> Option<SurfacePoint> {
        self.nearest(point, f64::INFINITY, None).map(|c| c.point)
    }

    fn within(&self, point: Point3, max_distance: f64) -> bool {
        self.nearest(point, max_distance, None).is_some()
    }

    fn cast_ray(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<RayHit> {
        let d = direction.get();
        let mut order: Vec<(f64, usize)> = self
            .faces
            .iter()
            .enumerate()
            .filter_map(|(i, f)| {
                box_entry(&f.bounding_box(), origin, d, max_distance).map(|t| (t, i))
            })
            .collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let mut best: Option<RayHit> = None;
        for (entry, i) in order {
            if best.as_ref().is_some_and(|b| entry > b.distance) {
                break;
            }
            let hit = self.faces.get(i).and_then(|f| {
                f.ray_hits(origin, direction, max_distance)
                    .into_iter()
                    .next()
            });
            if let Some(h) = hit
                && best.as_ref().is_none_or(|b| h.distance < b.distance)
            {
                best = Some(h);
            }
        }
        best
    }

    fn tessellation(&self) -> &TriangleMesh {
        &self.mesh
    }

    fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        // A tool with an exact drop drops onto the exact faces when the host
        // asked for it (decisions 0277, 0338 and 0526): the host asks only
        // where the operation's Exact STEP surface contact is on and applies
        // to the tool (`contact::exact_drops`). Any other tool, or a face
        // without an exact drop, drops onto the tessellation (OI-81, OI-1350).
        if self.exact_drops
            && let Some(d) = self.drop_exact(profile, line)
        {
            return Some(d.contact);
        }
        self.fallback.as_ref()?.drop_tool(profile, line)
    }

    fn tool_gap(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &crate::gap::GapQuery,
    ) -> Option<crate::gap::ToolGap> {
        // A quarter of the limit (the caller's tolerance) is what each
        // triangle may be from its face (OI-9974, the owner's answer of 26
        // Nov 2026): a tessellation further than that is refined first.
        let target = 0.25 * query.limit;
        let even = crate::gap::Band::even(self.deflection);
        let refined = (target.is_finite() && target > 0.0 && self.largest_error > target)
            .then(|| self.refined_for(target))
            .flatten();
        let (surface, bands, faces, largest): (
            &MeshSurface,
            &[crate::gap::Band],
            Vec<FaceId>,
            f64,
        ) = match &refined {
            Some(r) => (&r.1, &r.0.bands, r.0.faces.clone(), r.0.largest),
            None => (
                self.fallback.as_ref()?,
                &self.triangle_bands,
                self.face_of_triangle.clone(),
                self.largest_error,
            ),
        };
        let (g, short) = crate::gap::collect_short(|| {
            surface.tool_gap_with(
                profile,
                line,
                query,
                &|i| bands.get(i as usize).copied().unwrap_or(even),
                largest,
                &|i| faces.get(i as usize).map(|f| f.0),
            )
        });
        let g = g?;
        // A pose that fails only within the triangles' error is checked
        // again on triangles refined, near the tool only, until each one's
        // band is within [`RECHECK_BAND`] (the project owner's answer of 27
        // Nov 2026, Q-B): the answer is as sound as the first, its bands
        // measured the same way, and tighter.
        // Only a failure the triangles' error could explain: the band takes
        // at most the error off the bound and at most the error off each
        // clip's threshold, so a pose further short than twice the error is
        // short for another reason and refining cannot pass it (lane
        // SE-PERF measured the cost of rechecking every failure). A query
        // given a piece budget is a first look that a fuller one follows,
        // and is not rechecked either.
        let fails = query.accept.is_some_and(|a| {
            a.is_finite() && g.lower < a && g.lower >= a - 2.0 * largest - crate::gap::GAP_ACCURACY
        });
        let single = query.sweep.length() <= 0.0 && query.rotation.is_none();
        if fails
            && !crate::gap::old_rule()
            && query.pieces.is_none()
            && single
            && query.skip_walls_thinner_than.is_none()
            && largest > 0.5 * RECHECK_BAND
        {
            let since = std::time::Instant::now();
            crate::gap::IN_RECHECK.with(|c| c.set(true));
            let better = self.recheck(profile, line, query, surface, bands, &faces, &short);
            crate::gap::IN_RECHECK.with(|c| c.set(false));
            crate::gap::se2_stat(0, since);
            if let Some(better) = better {
                return Some(better);
            }
        }
        Some(g)
    }

    fn tool_gap_accuracy(&self) -> f64 {
        self.largest_error
    }

    fn drop_accuracy(&self) -> f64 {
        if self.exact_drops {
            DROP_TOLERANCE
        } else {
            0.0
        }
    }
}
