// SPDX-License-Identifier: AGPL-3.0-or-later
//! Automatic on a face that closes round on itself where its rings would
//! break (issue #1029; the owner's answers A and C, relayed): the face is
//! cut in rings where they go whole round it (its band), then each piece
//! beyond the band on its own, along its edges and back, one piece at a
//! time round the rotary axis. A flat end keeps its centre on the face: its
//! first pass is the flat's radius in from an edge the face turns down
//! over, and a strip narrower than the flat is cut in one pass down its
//! middle, with a note.

use std::collections::{BTreeMap, BTreeSet, VecDeque};

use super::{
    Closure, FaceCut, Grid, Path, Tooling, cut_paths, edge_points, grid, level_lines, order_paths,
    orient, outline_edges, spacing, too_many,
};
use crate::brep::ExactFace;
use crate::error::Result;
use crate::face_flow::MAX_PASSES;
use crate::strategy::CutPoint;
use crate::surface::ParametricFace;
use openchuck_types::brep::{BrepFace, BrepModel, EdgeId, FaceId};
use openchuck_types::geometry::Point3;
use openchuck_types::job::JobContext;
use openchuck_types::kinematics::axis_direction;
use openchuck_types::tool::profile::RevolvedProfile;

/// The edge samples and the reach on the next face read to tell whether
/// the face turns down over an edge.
const CONVEX_SAMPLES: usize = 16;
const CONVEX_REACH: f64 = 1.0;

/// The smallest flat end, mm: below it the tool's tip counts as a point.
const FLAT_LEAST: f64 = 1e-3;

/// The radius of the tool's flat end: the largest radius at which its
/// lowest point is still at its tip (0 for a ball).
pub(in crate::face_flow) fn flat_radius(profile: &RevolvedProfile) -> f64 {
    let flat = |r: f64| profile.height_at(r).is_some_and(|h| h <= 1e-14);
    let r = profile.cutting_radius();
    if flat(r) {
        return r;
    }
    let (mut lo, mut hi) = (0.0, r);
    for _ in 0..60 {
        let mid = 0.5 * (lo + hi);
        if flat(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    // A ball's lowest point is flat only to rounding (its height grows as
    // the square of the radius): no flat end below a micrometre.
    if lo < FLAT_LEAST { 0.0 } else { lo }
}

/// The face's edges it turns down over (convex): the faces beyond them lie
/// on or below the face's tangent plane at the edge, within `reach` of it.
/// An edge no other face shares counts as convex.
fn convex_edges(
    model: &BrepModel,
    brep: &BrepFace,
    face: &ExactFace,
    closed: &Closure,
    reach: f64,
    tolerance: f64,
) -> BTreeSet<EdgeId> {
    let mut out = BTreeSet::new();
    for e in &brep.edges {
        if closed.seams.contains(e) {
            continue;
        }
        let Some(edge) = model.edges.get(e.0 as usize) else {
            continue;
        };
        // The next faces' surfaces, sampled over their mesh's triangles
        // finely enough that a triangle wider than the reach still gives
        // points within it: a wall meshed coarsely is read as it rises,
        // not only at its mesh's vertices (CodeRabbit on #1044).
        let beyond: Vec<Point3> = edge
            .faces
            .iter()
            .filter(|f| **f != brep.id)
            .filter_map(|f| model.faces.get(f.0 as usize))
            .flat_map(|f| triangle_samples(&f.tessellation, 0.5 * reach))
            .collect();
        let n = edge.polyline.len();
        let mut highest = f64::NEG_INFINITY;
        for k in 0..CONVEX_SAMPLES.min(n) {
            let Some(q) = edge.polyline.get(k * n / CONVEX_SAMPLES.min(n)).copied() else {
                continue;
            };
            let Some(normal) = face
                .closest(q)
                .and_then(|c| face.point_normal(c.uv))
                .map(|p| p.normal.get())
            else {
                continue;
            };
            for v in &beyond {
                let d = v.distance(q);
                if d > 1e-6 && d < reach {
                    highest = highest.max((*v - q).dot(normal));
                }
            }
        }
        if highest <= tolerance.max(1e-3) {
            out.insert(*e);
        }
    }
    out
}

/// Points over each triangle of `mesh`, no more than about `spacing` apart
/// (its vertices among them), up to 32 to a side.
fn triangle_samples(mesh: &openchuck_types::mesh::TriangleMesh, spacing: f64) -> Vec<Point3> {
    let mut out = Vec::new();
    for t in &mesh.triangles {
        let [Some(a), Some(b), Some(c)] = t.map(|k| mesh.vertices.get(k as usize).copied()) else {
            continue;
        };
        let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
        let m = if spacing > 0.0 {
            ((longest / spacing).ceil() as usize).clamp(1, 32)
        } else {
            1
        };
        for i in 0..=m {
            for j in 0..=m - i {
                let (s, t) = (i as f64 / m as f64, j as f64 / m as f64);
                out.push(a + (b - a) * s + (c - a) * t);
            }
        }
    }
    out
}

/// The grid's rows along the direction the face closes round in: `a` along
/// it (wrapping), `b` across.
struct Rows<'g> {
    g: &'g Grid,
    along_u: bool,
    na: usize,
    nb: usize,
}

impl Rows<'_> {
    fn node(&self, a: usize, b: usize) -> usize {
        if self.along_u {
            self.g.index(a, b)
        } else {
            self.g.index(b, a)
        }
    }

    fn ab(&self, node: usize) -> (usize, usize) {
        let (i, j) = (node % self.g.ni, node / self.g.ni);
        if self.along_u { (i, j) } else { (j, i) }
    }

    fn xy(&self, a: f64, b: f64) -> (f64, f64) {
        if self.along_u { (a, b) } else { (b, a) }
    }

    fn on(&self, node: usize) -> bool {
        self.g.points.get(node).copied().flatten().is_some()
    }

    fn distance(&self, node: usize) -> f64 {
        self.g
            .distance
            .get(node)
            .copied()
            .filter(|d| d.is_finite())
            .unwrap_or(0.0)
    }
}

/// The longest run of rows wholly on the face.
fn band(rows: &Rows<'_>) -> Option<(usize, usize)> {
    let mut best: Option<(usize, usize)> = None;
    let mut start: Option<usize> = None;
    for b in 0..=rows.nb {
        let whole = b < rows.nb && (0..rows.na).all(|a| rows.on(rows.node(a, b)));
        match (whole, start) {
            (true, None) => start = Some(b),
            (false, Some(s)) => {
                if best.is_none_or(|(b0, b1)| b - 1 - s > b1 - b0) {
                    best = Some((s, b - 1));
                }
                start = None;
            }
            _ => {}
        }
    }
    best
}

/// A piece of the face beyond its band: its grid points, and where along
/// the rows it meets the band.
struct Piece {
    nodes: Vec<usize>,
    root: f64,
}

/// The face's points beyond the band, in connected pieces.
fn pieces(rows: &Rows<'_>, b0: usize, b1: usize) -> Vec<Piece> {
    let g = rows.g;
    let in_band = |node: usize| (b0..=b1).contains(&rows.ab(node).1);
    let mut owner = vec![usize::MAX; g.ni * g.nj];
    let mut out: Vec<Piece> = Vec::new();
    for start in 0..g.ni * g.nj {
        if !rows.on(start) || in_band(start) || owner.get(start) != Some(&usize::MAX) {
            continue;
        }
        let id = out.len();
        let mut nodes = Vec::new();
        let mut queue = VecDeque::from([start]);
        if let Some(o) = owner.get_mut(start) {
            *o = id;
        }
        while let Some(node) = queue.pop_front() {
            nodes.push(node);
            let (i, j) = ((node % g.ni) as isize, (node / g.ni) as isize);
            for (di, dj) in [
                (-1, 0),
                (1, 0),
                (0, -1),
                (0, 1),
                (-1, -1),
                (1, -1),
                (-1, 1),
                (1, 1),
            ] {
                let Some(nb) = g.at(i + di, j + dj) else {
                    continue;
                };
                if rows.on(nb)
                    && !in_band(nb)
                    && let Some(o) = owner.get_mut(nb)
                    && *o == usize::MAX
                {
                    *o = id;
                    queue.push_back(nb);
                }
            }
        }
        nodes.sort_unstable();
        // Where it meets the band: the mean place along the rows, round the
        // turn, of its points in the row nearest the band.
        let gap = |b: usize| if b < b0 { b0 - b } else { b - b1 };
        let nearest = nodes.iter().map(|n| gap(rows.ab(*n).1)).min().unwrap_or(0);
        let turn = std::f64::consts::TAU / rows.na as f64;
        let (mut sx, mut sy) = (0.0, 0.0);
        for n in &nodes {
            let (a, b) = rows.ab(*n);
            if gap(b) == nearest {
                sx += (a as f64 * turn).cos();
                sy += (a as f64 * turn).sin();
            }
        }
        let root = (sy.atan2(sx) / turn).rem_euclid(rows.na as f64);
        out.push(Piece { nodes, root });
    }
    out
}

/// The nearest point of the polyline `line` to `p`: its distance, and
/// whether it lies inside the polyline rather than at one of its ends.
fn to_polyline(p: Point3, line: &[Point3]) -> Option<(f64, bool)> {
    let last = line.len().checked_sub(1)?;
    let mut best: Option<(f64, bool)> = None;
    for (k, w) in line.windows(2).enumerate() {
        let (Some(a), Some(b)) = (w.first().copied(), w.get(1).copied()) else {
            continue;
        };
        let ab = b - a;
        let len2 = ab.dot(ab);
        let t = if len2 > 0.0 {
            ((p - a).dot(ab) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let at_end = (k == 0 && t <= 0.0) || (k + 1 == last && t >= 1.0);
        let d = p.distance(a + ab * t);
        if best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, !at_end));
        }
    }
    best
}

/// A strip's width, measured exactly across it: at each point of its middle
/// pass, its distances to its two long edges added (twice the distance to
/// one where it has one), where the nearest points are inside the edges and
/// not at their ends; the least and the most of those. `None` with no such
/// point.
fn strip_width(
    model: &BrepModel,
    edges: &[EdgeId],
    middle: impl Iterator<Item = Point3>,
) -> Option<(f64, f64)> {
    let lines: Vec<Vec<Point3>> = edges
        .iter()
        .filter_map(|e| edge_points(model, *e).map(|(points, _, _)| points))
        .collect();
    let mut widths: Vec<f64> = middle
        .filter_map(|p| {
            let across: Vec<(f64, bool)> = lines.iter().filter_map(|l| to_polyline(p, l)).collect();
            match across.as_slice() {
                [(d, true)] => Some(2.0 * d),
                [(d1, true), (d2, true)] => Some(d1 + d2),
                _ => None,
            }
        })
        .collect();
    widths.sort_by(f64::total_cmp);
    Some((*widths.first()?, *widths.last()?))
}

/// A band's width, measured exactly across it: at each point of its ring,
/// its distance to the nearest of its edges on one side added to that to
/// the nearest on the other, where both nearest points are inside their
/// edges, not at their ends; the least and the most of those. `None` with
/// no such point.
fn band_width(
    model: &BrepModel,
    low: &[EdgeId],
    high: &[EdgeId],
    points: impl Iterator<Item = Point3>,
) -> Option<(f64, f64)> {
    let lines = |ids: &[EdgeId]| -> Vec<Vec<Point3>> {
        ids.iter()
            .filter_map(|e| edge_points(model, *e).map(|(points, _, _)| points))
            .collect()
    };
    let (low, high) = (lines(low), lines(high));
    let nearest = |p: Point3, set: &[Vec<Point3>]| {
        set.iter()
            .filter_map(|l| to_polyline(p, l))
            .min_by(|x, y| x.0.total_cmp(&y.0))
    };
    let mut widths: Vec<f64> = points
        .filter_map(|p| match (nearest(p, &low), nearest(p, &high)) {
            (Some((d1, true)), Some((d2, true))) => Some(d1 + d2),
            _ => None,
        })
        .collect();
    widths.sort_by(f64::total_cmp);
    Some((*widths.first()?, *widths.last()?))
}

/// The note for a band narrower than the tool's flat end, cut in one ring
/// down its middle (the owner's answer E, in Note 1's pattern).
fn band_note(
    id: FaceId,
    low: &[EdgeId],
    high: &[EdgeId],
    at: &CutPoint,
    width: (f64, f64),
    flat: f64,
    tooling: &Tooling<'_>,
) -> String {
    let rotary = tooling.input.rotary;
    let x = at.tip.to_vec().dot(axis_direction(rotary.axis));
    let mut edges: Vec<u32> = low.iter().chain(high).map(|e| e.0).collect();
    edges.sort_unstable();
    edges.dedup();
    let (least, most) = width;
    let wide = if format!("{least:.3}") == format!("{most:.3}") {
        format!("{least:.3}")
    } else {
        format!("{least:.3} to {most:.3}")
    };
    format!(
        "face {}: the band between edges {} ({} {x:.3}, round the rotary axis) is {wide} mm \
         wide, narrower than the tool's flat end ({flat:.3} mm across), so it is cut in one ring \
         down its middle, and the tool reaches {:.3} mm past each side of it",
        id.0,
        crate::face_flow::list(edges.into_iter()),
        rotary.axis.name(),
        0.5 * (flat - least).max(0.0)
    )
}

/// A path's length on the part, about: its steps in grid spacings.
fn path_length(g: &Grid, p: &Path) -> f64 {
    let close = if p.closed {
        p.xy.first().copied()
    } else {
        None
    };
    let steps =
        p.xy.iter()
            .copied()
            .zip(p.xy.iter().copied().skip(1).chain(close));
    steps
        .map(|(a, b)| (b.0 - a.0).hypot(b.1 - a.1))
        .sum::<f64>()
        * g.h
}

/// One pass down a piece's middle, row by row out from the band: the
/// middle of its points in each row (a piece beyond the band runs out
/// across the rows). None where a row of the piece is in two parts or more
/// (a piece that forks): one pass cannot run down the middle of each
/// (CodeRabbit on #1044).
fn middle(rows: &Rows<'_>, piece: &Piece, b0: usize) -> Option<Vec<(f64, f64)>> {
    let na = rows.na as f64;
    let mut by_row: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for n in &piece.nodes {
        let (a, b) = rows.ab(*n);
        by_row.entry(b).or_default().push(a);
    }
    let mut keys: Vec<usize> = by_row.keys().copied().collect();
    if keys.first().is_some_and(|b| *b < b0) {
        keys.reverse();
    }
    let mut prev = piece.root;
    let mut xy = Vec::with_capacity(keys.len());
    for b in keys {
        let Some(list) = by_row.get(&b) else {
            continue;
        };
        let near = |a: usize| {
            let a = a as f64;
            a + ((prev - a) / na).round() * na
        };
        let mut at: Vec<f64> = list.iter().map(|a| near(*a)).collect();
        at.sort_by(f64::total_cmp);
        if at.windows(2).any(|w| matches!(w, [x, y] if y - x > 1.5)) {
            return None;
        }
        let (Some(&lo), Some(&hi)) = (at.first(), at.last()) else {
            continue;
        };
        prev = 0.5 * (lo + hi);
        xy.push(rows.xy(prev, b as f64));
    }
    Some(xy)
}

/// The note for a strip narrower than the tool's flat end, cut in one pass
/// down its middle (the owner's answer C, relayed).
fn strip_note(
    id: FaceId,
    edges: &[EdgeId],
    run: &[CutPoint],
    width: (f64, f64),
    flat: f64,
    tooling: &Tooling<'_>,
) -> String {
    let rotary = tooling.input.rotary;
    let along = axis_direction(rotary.axis);
    let (lo, hi) = run
        .iter()
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), c| {
            let x = c.tip.to_vec().dot(along);
            (lo.min(x), hi.max(x))
        });
    let a = run
        .get(run.len() / 2)
        .map_or(0.0, |c| c.a.0.rem_euclid(crate::rotary::TURN));
    let between = match edges {
        [e] => format!("along edge {}", e.0),
        [e1, e2, ..] => format!("between edges {} and {}", e1.0, e2.0),
        [] => String::new(),
    };
    // A width that varies along the strip by more than its last digit is
    // given from its narrowest to its widest (the owner's answer A to Q3);
    // the tool reaches past it by the most, at the narrowest.
    let (least, most) = width;
    let wide = if format!("{least:.3}") == format!("{most:.3}") {
        format!("{least:.3}")
    } else {
        format!("{least:.3} to {most:.3}")
    };
    format!(
        "face {}: the strip {between} ({} {lo:.3} to {hi:.3} near A {a:.0}) is {wide} mm wide, \
         narrower than the tool's flat end ({flat:.3} mm across), so it is cut in one pass down \
         its middle, and the tool reaches {:.3} mm past each side of it",
        id.0,
        rotary.axis.name(),
        0.5 * (flat - least).max(0.0)
    )
}

/// The note for a face not split for a piece beyond its band that one pass
/// down its middle cannot reach all of (CodeRabbit on #1044).
fn short_piece(id: FaceId) -> String {
    format!(
        "face {}: a piece beyond its band is too short out from it for one pass down its middle \
         to reach all of it; the face follows its outline instead",
        id.0
    )
}

/// The face cut as its band of rings and each piece beyond it on its own;
/// `None` where it has no band or nothing beyond it (it is then cut along
/// its outline).
#[allow(clippy::too_many_arguments, clippy::too_many_lines)]
pub(in crate::face_flow) fn cut_split(
    model: &BrepModel,
    brep: &BrepFace,
    id: FaceId,
    face: &ExactFace,
    closed: &Closure,
    tooling: &Tooling<'_>,
    profile: &RevolvedProfile,
    context: &JobContext<'_>,
    declined: &mut Option<String>,
) -> Result<Option<FaceCut>> {
    // Only a face that closes round one way can have a band round it:
    // asked before its edges are read or the grid is built (CodeRabbit on #1044).
    if closed.period[0].is_some() == closed.period[1].is_some() {
        return Ok(None);
    }
    let settings = tooling.settings;
    let step = spacing(&settings, face);
    let rf = flat_radius(profile);
    // A flat end's first pass is its radius in from an edge the face turns
    // down over; elsewhere (an edge where the next face rises) it is on
    // the edge, as before: such an edge starts at the flat's radius.
    let convex = if rf > 0.0 {
        convex_edges(
            model,
            brep,
            face,
            closed,
            CONVEX_REACH.max(2.0 * rf),
            settings.tolerance,
        )
    } else {
        BTreeSet::new()
    };
    let offset = |e: EdgeId| {
        if rf > 0.0 && !convex.contains(&e) {
            rf
        } else {
            0.0
        }
    };
    let g = grid(model, brep, face, closed, step, &offset, context)?;
    let along_u = match (g.wrap_u, g.wrap_v) {
        (true, false) => true,
        (false, true) => false,
        _ => return Ok(None),
    };
    let (na, nb) = if along_u { (g.ni, g.nj) } else { (g.nj, g.ni) };
    let rows = Rows {
        g: &g,
        along_u,
        na,
        nb,
    };
    let Some((b0, b1)) = band(&rows) else {
        return Ok(None);
    };
    let found = pieces(&rows, b0, b1);
    if found.is_empty() {
        return Ok(None);
    }
    let wrap = closed.period;
    let point = |node: usize| g.points.get(node).copied().flatten();

    // The band's rings, at whole stepovers or less across it.
    let mut s = vec![0.0];
    let mut least = Vec::with_capacity(b1 - b0 + 1);
    for b in b0..=b1 {
        if b > b0 {
            // The most between the two rows anywhere round, so no two rings
            // are more than a stepover apart at any place round the band
            // (CodeRabbit on #1044; the mean let them be further apart
            // where the rows are).
            let mut most: f64 = 0.0;
            for a in 0..na {
                if let (Some(p), Some(q)) = (point(rows.node(a, b)), point(rows.node(a, b - 1))) {
                    most = most.max(p.distance(q));
                }
            }
            let last = s.last().copied().unwrap_or(0.0);
            s.push(last + most);
        }
        least.push(
            (0..na)
                .map(|a| rows.distance(rows.node(a, b)))
                .fold(f64::INFINITY, f64::min),
        );
    }
    // Where across the band every point of a row is the flat's radius in.
    let cross = |k0: usize, k1: usize| -> f64 {
        let (Some(&m0), Some(&m1), Some(&s0), Some(&s1)) =
            (least.get(k0), least.get(k1), s.get(k0), s.get(k1))
        else {
            return 0.0;
        };
        let t = if (m1 - m0).abs() > 1e-12 {
            ((rf - m0) / (m1 - m0)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        s0 + (s1 - s0) * t
    };
    let last_k = b1 - b0;
    let total = s.last().copied().unwrap_or(0.0);
    // Where no row is the flat's radius in, the band is narrower than the
    // flat end: its one ring goes where it is furthest from its edges, the
    // peak of the rows' least distance, refined between rows as the apex of
    // the tent the distance makes there.
    let peak = || -> f64 {
        let k = (0..=last_k)
            .max_by(|x, y| {
                let at = |k: &usize| least.get(*k).copied().unwrap_or(0.0);
                at(x).total_cmp(&at(y)).then(y.cmp(x))
            })
            .unwrap_or(0);
        let at = |k: usize| least.get(k).copied();
        let sk = s.get(k).copied().unwrap_or(0.0);
        let (Some(m1), Some(m0), Some(m2)) = (at(k), k.checked_sub(1).and_then(at), at(k + 1))
        else {
            return sk;
        };
        let rise = m1 - m0.min(m2);
        if rise <= 1e-12 {
            return sk;
        }
        let d = ((m2 - m0) / (2.0 * rise)).clamp(-0.5, 0.5);
        let next = if d >= 0.0 {
            s.get(k + 1)
        } else {
            k.checked_sub(1).and_then(|j| s.get(j))
        };
        next.map_or(sk, |sn| sk + (sn - sk) * d.abs())
    };
    let s_lo = match (0..=last_k).find(|k| least.get(*k).is_some_and(|m| *m >= rf)) {
        Some(0) => 0.0,
        Some(k) => cross(k - 1, k),
        None => peak(),
    };
    let s_hi = match (0..=last_k)
        .rev()
        .find(|k| least.get(*k).is_some_and(|m| *m >= rf))
    {
        Some(k) if k == last_k => total,
        Some(k) => cross(k + 1, k),
        None => peak(),
    };
    let span = s_hi - s_lo;
    let mut at: Vec<f64> = if span <= 0.0 {
        vec![0.5 * (s_lo + s_hi)]
    } else {
        let n = (span / step).ceil().max(1.0);
        // Refused before the rings are laid out (CodeRabbit on #1044).
        if n >= MAX_PASSES as f64 {
            return Err(too_many(id));
        }
        let n = n as usize;
        (0..=n).map(|i| s_lo + span * i as f64 / n as f64).collect()
    };
    // From the band's open side (where the face ends along a whole row).
    let open_low = b0 == 0 || (0..na).all(|a| !rows.on(rows.node(a, b0 - 1)));
    let open_high = b1 + 1 == nb || (0..na).all(|a| !rows.on(rows.node(a, b1 + 1)));
    if open_high && !open_low {
        at.reverse();
    }
    if at.len() > MAX_PASSES {
        return Err(too_many(id));
    }
    let row_of = |t: f64| -> f64 {
        let k = s.partition_point(|x| *x <= t).clamp(1, s.len().max(2) - 1);
        let (Some(&sa), Some(&sb)) = (s.get(k - 1), s.get(k)) else {
            return b0 as f64;
        };
        let f = if sb > sa {
            ((t - sa) / (sb - sa)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (b0 + k - 1) as f64 + f
    };
    let mut rings: Vec<Path> = at
        .iter()
        .enumerate()
        .map(|(k, t)| {
            let b = if s.len() < 2 { b0 as f64 } else { row_of(*t) };
            Path {
                xy: (0..na).map(|a| rows.xy(a as f64, b)).collect(),
                closed: true,
                level: k + 1,
            }
        })
        .collect();
    // Every ring the same way round: as the first is oriented.
    if let Some(first) = rings.first() {
        let mut probe = first.clone();
        orient(&g, &mut probe);
        if probe.xy.first() != first.xy.first() || probe.xy.get(1) != first.xy.get(1) {
            for r in &mut rings {
                r.xy.reverse();
            }
        }
    }
    // A band narrower than the flat end: its one ring's row, and its edges
    // on each side of it (by where the points nearest each edge lie), for
    // its note (the owner's answer E).
    let narrow_band = (span <= 0.0 && rf > 0.0).then(|| {
        let ring = if s.len() < 2 {
            b0 as f64
        } else {
            at.first().map_or(b0 as f64, |t| row_of(*t))
        };
        let mut rows_of: BTreeMap<EdgeId, (f64, usize)> = BTreeMap::new();
        for b in b0..=b1 {
            for a in 0..na {
                if let Some(e) = g.edge.get(rows.node(a, b)).copied().flatten() {
                    let slot = rows_of.entry(e).or_insert((0.0, 0));
                    slot.0 += b as f64;
                    slot.1 += 1;
                }
            }
        }
        let (low, high): (Vec<_>, Vec<_>) = rows_of
            .into_iter()
            .partition(|(_, (sum, n))| sum / *n as f64 <= ring);
        let ids = |v: Vec<(EdgeId, (f64, usize))>| -> Vec<EdgeId> {
            v.into_iter().map(|(e, _)| e).collect()
        };
        (ring, ids(low), ids(high))
    });
    let ring_count = rings.len();
    let (mut ordered, mut here) = order_paths(&g, face, wrap, rings, None);
    let mut groups = vec![0; ordered.len()];
    let mut fixed = vec![true; ordered.len()];

    // The pieces in turn round the rotary axis, from where the band ends.
    let end_a = ordered
        .last()
        .and_then(|p| p.xy.last())
        .map_or(0.0, |xy| if along_u { xy.0 } else { xy.1 });
    let mut order: Vec<usize> = (0..found.len()).collect();
    order.sort_by(|x, y| {
        let key = |p: &Piece| (p.root - end_a).rem_euclid(na as f64);
        match (found.get(*x), found.get(*y)) {
            (Some(p), Some(q)) => key(p).total_cmp(&key(q)).then(x.cmp(y)),
            _ => x.cmp(y),
        }
    });
    let first_level = rf + 0.25 * g.h;
    let point_of = |xy: (f64, f64)| {
        let uv = g.uv(xy.0, xy.1);
        let [wu, wv] = wrap;
        let back = |x: f64, w: Option<(f64, f64)>| match w {
            Some((start, period)) if period > 0.0 => start + (x - start).rem_euclid(period),
            _ => x,
        };
        face.point_normal(crate::surface::Uv {
            u: back(uv.u, wu),
            v: back(uv.v, wv),
        })
        .map(|p| p.point)
    };
    let mut narrow: BTreeMap<usize, (Vec<EdgeId>, (f64, f64))> = BTreeMap::new();
    for (group, index) in order.iter().enumerate() {
        context.check_cancelled()?;
        let Some(piece) = found.get(*index) else {
            continue;
        };
        let mine: BTreeSet<usize> = piece.nodes.iter().copied().collect();
        let deepest = piece
            .nodes
            .iter()
            .map(|n| rows.distance(*n))
            .fold(0.0, f64::max);
        let mut paths: Vec<Path> = Vec::new();
        let narrow_piece = deepest < first_level;
        if !narrow_piece {
            // Its outline levels, evenly spaced up to its middle, traced only
            // through its own cells and the face's edge round it, so each
            // ends where it meets the band.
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
            // Only the cells with a corner on the piece, in row order (the
            // cell a node is the lower-left corner of, and the three before
            // it), not the whole grid for each piece (CodeRabbit on #1044).
            let fold = |k: isize, n: usize, wrap: bool| -> Option<usize> {
                if wrap {
                    Some(k.rem_euclid(n as isize) as usize)
                } else {
                    usize::try_from(k).ok().filter(|k| *k < n)
                }
            };
            let mut near: BTreeSet<(usize, usize)> = BTreeSet::new();
            for node in &piece.nodes {
                let (i, j) = ((node % g.ni) as isize, (node / g.ni) as isize);
                for (di, dj) in [(0, 0), (-1, 0), (0, -1), (-1, -1)] {
                    if let (Some(ci0), Some(cj0)) =
                        (fold(i + di, ci, g.wrap_u), fold(j + dj, cj, g.wrap_v))
                    {
                        near.insert((cj0, ci0));
                    }
                }
            }
            let mut cells = Vec::new();
            for (j, i) in near {
                let nodes = super::cell_corners(i, j).map(|(x, y)| g.at(x, y));
                let ok = nodes
                    .iter()
                    .all(|n| n.is_some_and(|n| mine.contains(&n) || !rows.on(n)));
                let any = nodes.iter().any(|n| n.is_some_and(|n| mine.contains(&n)));
                if ok && any {
                    cells.push((i, j));
                }
            }
            let n = ((deepest - first_level) / step).ceil().max(1.0);
            if n > MAX_PASSES as f64 {
                return Err(too_many(id));
            }
            let n = n as usize;
            for level in 0..n {
                let value = first_level + (deepest - first_level) * level as f64 / n as f64;
                paths.extend(
                    level_lines(&g, value, level + 1, &cells)
                        .into_iter()
                        // A small loop round a bump in the distance is no
                        // pass: the middle pass below cuts there.
                        .filter(|p| !p.closed || path_length(&g, p) >= step),
                );
                if paths.len() + ordered.len() > MAX_PASSES {
                    return Err(too_many(id));
                }
            }
            for p in &mut paths {
                orient(&g, p);
            }
        }
        // Down its middle, the last pass (and the only one on a strip
        // narrower than the flat end).
        // A piece that forks is not split: the face is cut along its
        // outline instead.
        let Some(xy) = middle(&rows, piece, b0) else {
            *declined = Some(format!(
                "face {}: a piece beyond its band forks in two, so one pass cannot run down its \
                 middle; the face follows its outline instead",
                id.0
            ));
            return Ok(None);
        };
        if xy.len() >= 2 {
            let level = paths.iter().map(|p| p.level).max().unwrap_or(0) + 1;
            // One pass down a narrow piece's middle must reach all of it:
            // with the flat end, or within half a stepover, to a spacing of
            // the grid the piece is found on. A piece it cannot (a lug wider
            // round than it is long out from the band) is not split: the
            // face is cut along its outline instead (CodeRabbit on #1044).
            if narrow_piece {
                let line: Vec<Point3> = xy.iter().filter_map(|q| point_of(*q)).collect();
                let reach = rf.max(0.5 * step) + g.h;
                let beyond = piece.nodes.iter().any(|n| {
                    point(*n).is_some_and(|p| to_polyline(p, &line).is_none_or(|(d, _)| d > reach))
                });
                if beyond {
                    *declined = Some(short_piece(id));
                    return Ok(None);
                }
            }
            // A ball's narrow piece is not narrower than a flat end: it
            // has none, so it gets no strip note (CodeRabbit on #1044).
            if narrow_piece && rf > 0.0 {
                let mut count: BTreeMap<EdgeId, usize> = BTreeMap::new();
                for n in &piece.nodes {
                    if let Some(e) = g.edge.get(*n).copied().flatten() {
                        *count.entry(e).or_default() += 1;
                    }
                }
                let mut most: Vec<(EdgeId, usize)> = count.into_iter().collect();
                most.sort_by(|x, y| y.1.cmp(&x.1).then(x.0.cmp(&y.0)));
                let mut edges: Vec<EdgeId> = most.iter().take(2).map(|(e, _)| *e).collect();
                edges.sort_unstable();
                let width = strip_width(model, &edges, xy.iter().filter_map(|q| point_of(*q)))
                    .unwrap_or((2.0 * deepest, 2.0 * deepest));
                // Named only where it is measured narrower than the flat
                // end: a piece found narrow on the grid can measure up to a
                // quarter grid spacing wider each side (CodeRabbit on
                // #1044).
                if width.0 < 2.0 * rf {
                    narrow.insert(ordered.len() + paths.len(), (edges, width));
                }
            }
            paths.push(Path {
                xy,
                closed: false,
                level,
            });
        }
        // A piece with no pass of its own is not split either: it would be
        // counted and left (CodeRabbit on #1044).
        if paths.is_empty() {
            *declined = Some(short_piece(id));
            return Ok(None);
        }
        let (mut cut, _) = order_paths(&g, face, wrap, paths, here);
        // The middle pass, last, starts at its end nearer where the pass
        // before it ends, and keeps that way (Meander does not turn it).
        let before = cut.len().checked_sub(2).and_then(|k| cut.get(k));
        let from = before
            .and_then(|p| p.xy.last().copied())
            .and_then(point_of)
            .or(here);
        if let (Some(from), Some(last)) = (from, cut.last_mut()) {
            let ends =
                [last.xy.first().copied(), last.xy.last().copied()].map(|e| e.and_then(point_of));
            if let [Some(a), Some(b)] = ends
                && b.distance(from) < a.distance(from)
            {
                last.xy.reverse();
            }
        }
        here = cut
            .last()
            .and_then(|p| p.xy.last().copied())
            .and_then(point_of);
        groups.extend(std::iter::repeat_n(group + 1, cut.len()));
        let n = cut.len();
        fixed.extend((0..n).map(|k| k + 1 == n));
        // A narrow piece's middle pass counts against the pass limit too
        // (CodeRabbit on #1044).
        if ordered.len() + cut.len() > MAX_PASSES {
            return Err(too_many(id));
        }
        ordered.append(&mut cut);
    }
    // A flat end's axis stays on the face's normal: any lean puts its rim
    // on the pass and its centre a flat's radius to the side, so smoothing
    // A by tilting is not used for it here (the lead angle still applies).
    let upright = Tooling {
        input: tooling.input,
        region: tooling.region,
        part: tooling.part,
        profile: tooling.profile,
        settings: crate::face_flow::Settings {
            tilt: if rf > 0.0 { 0.0 } else { settings.tilt },
            ..settings
        },
        sense: tooling.sense,
    };
    let (passes, joined, stretches) = cut_paths(
        &g, face, wrap, &ordered, &groups, &fixed, step, id, &upright, profile, context,
    )?;
    let mut strip_notes: Vec<crate::face_flow::StripNote> = Vec::new();
    let mut narrow_passes: Vec<usize> = narrow.keys().copied().collect();
    if let Some((ring, low, high)) = &narrow_band
        && let Some(run) = passes.first()
    {
        let points = (0..na).filter_map(|a| point_of(rows.xy(a as f64, *ring)));
        let run: Vec<CutPoint> = run.iter().flatten().copied().collect();
        if let (Some(width), Some(first)) = (band_width(model, low, high, points), run.first()) {
            strip_notes.push(crate::face_flow::StripNote::about(
                band_note(id, low, high, first, width, 2.0 * rf, tooling),
                &run,
            ));
            narrow_passes.insert(0, 0);
        }
    }
    strip_notes.extend(narrow.iter().filter_map(|(k, (edges, width))| {
        let run: Vec<CutPoint> = passes.get(*k)?.iter().flatten().copied().collect();
        (!run.is_empty()).then(|| {
            crate::face_flow::StripNote::about(
                strip_note(id, edges, &run, *width, 2.0 * rf, tooling),
                &run,
            )
        })
    }));
    let (guide_edges, guide_length) = outline_edges(model, brep, closed);
    Ok(Some(FaceCut {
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
        split: Some((ring_count, found.len())),
        strip_notes,
        beyond: Vec::new(),
        narrow: narrow_passes,
        across_axis: false,
    }))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::flat_radius;
    use openchuck_types::tool::{Tool, ToolShape};
    use openchuck_types::units::Millimetres;

    fn tool(shape: ToolShape) -> openchuck_types::tool::profile::RevolvedProfile {
        Tool {
            shape,
            diameter: Millimetres(3.175),
            flute_length: Millimetres(20.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(3.175),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
        .profile()
        .unwrap()
    }

    /// Issue #1029 (the owner's answer C): the flat end a first pass is
    /// inset by, and a strip is measured against, is the tool's flat
    /// radius: all of a flat end mill, a bull-nose's less its corner, and
    /// none for a ball, whose lowest point is flat only to rounding.
    #[test]
    fn req_op_28_the_flat_end_is_the_tools_flat_radius() {
        let flat = flat_radius(&tool(ToolShape::FlatEnd));
        assert!((flat - 1.5875).abs() < 1e-9, "{flat}");
        let bull = flat_radius(&tool(ToolShape::BullNose {
            corner_radius: Millimetres(0.5),
        }));
        assert!((bull - 1.0875).abs() < 1e-6, "{bull}");
        assert!(flat_radius(&tool(ToolShape::BallEnd)).abs() < f64::EPSILON);
    }
}
