// SPDX-License-Identifier: AGPL-3.0-or-later
//! SP-16's geometry: GJK on support functions (lane B's prototype, the
//! closest-point form, rebuilt), the swept tool, the triangle BVH with each
//! triangle's error, measure C's slabs, and the measure ratio test.

use crate::{Part, Shape, Work};

pub type V = [f64; 3];
pub fn sub(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
pub fn add(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
pub fn mul(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s, a[2] * s]
}
pub fn dot(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
pub fn cross(a: V, b: V) -> V {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}
pub fn len(a: V) -> f64 {
    dot(a, a).sqrt()
}
fn neg(a: V) -> V {
    [-a[0], -a[1], -a[2]]
}

/// One pose of the tool: its tip and its axis (tip to spindle).
#[derive(Clone, Copy)]
pub struct Pose {
    pub tip: V,
    pub axis: V,
}

impl Pose {
    /// The support of the cutting part, eroded by `r`, along `d`.
    fn support(&self, shape: Shape, r: f64, d: V) -> V {
        let rad = shape.radius - r;
        let da = dot(d, self.axis);
        let perp = sub(d, mul(self.axis, da));
        let pl = len(perp);
        let rim = |base: V| {
            if pl > 1e-12 * len(d) {
                add(base, mul(perp, rad / pl))
            } else {
                base
            }
        };
        let top = rim(add(self.tip, mul(self.axis, shape.flute)));
        let low = if shape.ball {
            let c = add(self.tip, mul(self.axis, shape.radius));
            let l = len(d);
            if l > 0.0 { add(c, mul(d, rad / l)) } else { c }
        } else {
            rim(add(self.tip, mul(self.axis, r)))
        };
        if dot(top, d) >= dot(low, d) { top } else { low }
    }
}

/// The hull of the tool at two poses, eroded by `r` (passed per test), grown
/// by `grow`.
pub struct Body {
    pub a: Pose,
    pub b: Pose,
    pub shape: Shape,
    pub grow: f64,
}

impl Body {
    fn support(&self, r: f64, d: V) -> V {
        let (p, q) = (self.a.support(self.shape, r, d), self.b.support(self.shape, r, d));
        let s = if dot(p, d) >= dot(q, d) { p } else { q };
        let l = len(d);
        if self.grow > 0.0 && l > 1e-300 { add(s, mul(d, self.grow / l)) } else { s }
    }
    fn aabb(&self, r: f64) -> (V, V) {
        let mut lo = [0.0; 3];
        let mut hi = [0.0; 3];
        for k in 0..3 {
            let mut d = [0.0; 3];
            d[k] = 1.0;
            hi[k] = self.support(r, d)[k];
            d[k] = -1.0;
            lo[k] = self.support(r, d)[k];
        }
        (lo, hi)
    }
}

/// GJK on the Minkowski difference `s`: `Some(false)` when a plane
/// separates (a certificate), `Some(true)` when the simplex holds the
/// origin, `None` when undecided within the cap.
fn gjk(s: &dyn Fn(V) -> V, start: V, iters: &mut u64) -> Option<bool> {
    let r = gjk_run(s, start, iters, false);
    if r.is_none() && std::env::var_os("SP16_GJK").is_some() {
        let mut i = 0;
        gjk_run(s, start, &mut i, true);
        std::process::exit(0);
    }
    r
}

fn gjk_run(s: &dyn Fn(V) -> V, start: V, iters: &mut u64, verbose: bool) -> Option<bool> {
    let mut d = start;
    if dot(d, d) < 1e-300 {
        d = [1.0, 0.0, 0.0];
    }
    let mut sx: Vec<V> = vec![s(neg(d))];
    let mut v = sx[0];
    for _ in 0..200 {
        *iters += 1;
        let vv = dot(v, v);
        if !vv.is_finite() {
            return None;
        }
        if vv < 1e-24 {
            return Some(true);
        }
        let w = s(neg(v));
        if verbose {
            eprintln!("v {v:?} |v| {:.3e} w {w:?} v.w {:.3e} simplex {}", vv.sqrt(), dot(v, w), sx.len());
        }
        if dot(v, w) > 0.0 {
            return Some(false);
        }
        if sx.contains(&w) {
            return None;
        }
        sx.push(w);
        let (p, kept) = closest(&sx);
        sx = kept;
        if sx.len() == 4 {
            return Some(true);
        }
        v = p;
    }
    None
}

fn closest(sx: &[V]) -> (V, Vec<V>) {
    match sx.len() {
        1 => (sx[0], vec![sx[0]]),
        2 => seg(sx[0], sx[1]),
        3 => tri3(sx[0], sx[1], sx[2]),
        _ => {
            let (a, b, c, d) = (sx[0], sx[1], sx[2], sx[3]);
            let faces = [(a, b, c, d), (a, c, d, b), (a, d, b, c), (b, d, c, a)];
            let mut inside = true;
            let mut best: Option<(f64, V, Vec<V>)> = None;
            let scale = [a, b, c, d].iter().map(|p| len(*p)).fold(0.0, f64::max).max(1e-300);
            for (p, q, r, o) in faces {
                let n = cross(sub(q, p), sub(r, p));
                let nl = len(n);
                let (so, sp) = (dot(neg(p), n), dot(sub(o, p), n));
                let el = len(sub(q, p)) * len(sub(r, p));
                if !(nl > 1e-6 * el
                    && sp.abs() > 1e-7 * el * len(sub(o, p))
                    && so.abs() > 1e-9 * el * scale
                    && so * sp > 0.0)
                {
                    inside = false;
                }
                let (x, kept) = tri3(p, q, r);
                let dd = dot(x, x);
                if best.as_ref().is_none_or(|b| dd < b.0) {
                    best = Some((dd, x, kept));
                }
            }
            if inside {
                return ([0.0; 3], sx.to_vec());
            }
            match best {
                Some((_, x, kept)) => (x, kept),
                None => ([0.0; 3], sx.to_vec()),
            }
        }
    }
}

fn seg(a: V, b: V) -> (V, Vec<V>) {
    let ab = sub(b, a);
    let t = -dot(a, ab);
    let den = dot(ab, ab);
    if t <= 0.0 || den <= 0.0 {
        (a, vec![a])
    } else if t >= den {
        (b, vec![b])
    } else {
        (add(a, mul(ab, t / den)), vec![a, b])
    }
}

fn tri3(a: V, b: V, c: V) -> (V, Vec<V>) {
    let (ab, ac, ap) = (sub(b, a), sub(c, a), neg(a));
    let (d1, d2) = (dot(ab, ap), dot(ac, ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, vec![a]);
    }
    let bp = neg(b);
    let (d3, d4) = (dot(ab, bp), dot(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, vec![b]);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let t = d1 / (d1 - d3);
        return (add(a, mul(ab, t)), vec![a, b]);
    }
    let cp = neg(c);
    let (d5, d6) = (dot(ab, cp), dot(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (c, vec![c]);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let t = d2 / (d2 - d6);
        return (add(a, mul(ac, t)), vec![a, c]);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        let t = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (add(b, mul(sub(c, b), t)), vec![b, c]);
    }
    let sum = va + vb + vc;
    if !(sum > 0.0) || !(1.0 / sum).is_finite() {
        let mut best = seg(a, b);
        for cand in [seg(a, c), seg(b, c)] {
            if dot(cand.0, cand.0) < dot(best.0, best.0) {
                best = cand;
            }
        }
        return best;
    }
    let den = 1.0 / sum;
    (add(a, add(mul(ab, vb * den), mul(ac, vc * den))), vec![a, b, c])
}

/// A convex item: its corners and the erosion its test takes off the tool.
struct Item {
    corners: Vec<V>,
    erode: f64,
    /// Half-spaces `p.x <= q` holding the item: a plane the tool lies wholly
    /// beyond separates the two exactly, with no GJK.
    planes: Vec<(V, f64)>,
}

fn support_of(corners: &[V], d: V) -> V {
    let mut best = corners[0];
    let mut m = dot(best, d);
    for c in &corners[1..] {
        let x = dot(*c, d);
        if x > m {
            m = x;
            best = *c;
        }
    }
    best
}

struct Node {
    lo: V,
    hi: V,
    left: u32,
    right: u32,
    first: u32,
    count: u32,
    /// The least erosion of the items under it (the largest tool).
    erode: f64,
}

/// A BVH over convex items.
pub struct Tree {
    nodes: Vec<Node>,
    items: Vec<Item>,
}

impl Tree {
    fn build(mut items: Vec<Item>) -> Self {
        let mut nodes = Vec::new();
        let n = items.len();
        if n > 0 {
            Self::rec(&mut nodes, &mut items, 0, n);
        }
        Tree { nodes, items }
    }
    fn rec(nodes: &mut Vec<Node>, items: &mut [Item], first: usize, count: usize) -> u32 {
        let mut lo = [f64::INFINITY; 3];
        let mut hi = [f64::NEG_INFINITY; 3];
        let mut erode = f64::INFINITY;
        for it in &items[first..first + count] {
            erode = erode.min(it.erode);
            for p in &it.corners {
                for k in 0..3 {
                    lo[k] = lo[k].min(p[k]);
                    hi[k] = hi[k].max(p[k]);
                }
            }
        }
        let id = u32::try_from(nodes.len()).unwrap();
        nodes.push(Node { lo, hi, left: 0, right: 0, first: first as u32, count: count as u32, erode });
        if count > 4 {
            let k = (0..3).max_by(|&i, &j| (hi[i] - lo[i]).total_cmp(&(hi[j] - lo[j]))).unwrap();
            let key = |it: &Item| it.corners.iter().map(|p| p[k]).sum::<f64>() / it.corners.len() as f64;
            items[first..first + count].sort_by(|a, b| key(a).total_cmp(&key(b)));
            let h = count / 2;
            let l = Self::rec(nodes, items, first, h);
            let r = Self::rec(nodes, items, first + h, count - h);
            let node = &mut nodes[id as usize];
            node.left = l;
            node.right = r;
            node.count = 0;
        }
        id
    }

    /// Whether `body` is proven clear of every item, each item's test
    /// eroding the tool by `base` less the item's own erosion share.
    fn clear(&self, body: &Body, base: f64, w: &mut Work) -> bool {
        if self.nodes.is_empty() {
            return true;
        }
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop() {
            let n = &self.nodes[i as usize];
            let r = base - n.erode;
            let (blo, bhi) = body.aabb(r);
            if (0..3).any(|k| n.lo[k] > bhi[k] || n.hi[k] < blo[k]) {
                continue;
            }
            if n.count == 0 {
                stack.push(n.right);
                stack.push(n.left);
                continue;
            }
            for it in &self.items[n.first as usize..(n.first + n.count) as usize] {
                let r = base - it.erode;
                let (blo, bhi) = body.aabb(r);
                if (0..3).any(|k| it.corners.iter().all(|p| p[k] > bhi[k]) || it.corners.iter().all(|p| p[k] < blo[k])) {
                    continue;
                }
                w.tris += 1;
                if it.planes.iter().any(|(p, q)| dot(*p, body.support(r, neg(*p))) > q + 1e-12) {
                    continue;
                }
                let centre = mul(add(blo, bhi), 0.5);
                let run = |corners: &[V], w: &mut Work| {
                    let s = |d: V| sub(body.support(r, d), support_of(corners, neg(d)));
                    let c = mul(corners.iter().fold([0.0; 3], |a, p| add(a, *p)), 1.0 / corners.len() as f64);
                    gjk(&s, sub(centre, c), &mut w.gjk)
                };
                let mut found = run(&it.corners, w);
                // A solid item (a slab) that GJK leaves undecided is clipped
                // to the tool's box: nothing left, the two are apart;
                // otherwise GJK runs again on the small piece instead of a
                // long sliver.
                let mut corners_used = it.corners.clone();
                if found.is_none() && it.planes.len() > 2 {
                    let mut planes = it.planes.clone();
                    for k in 0..3 {
                        let mut e = [0.0; 3];
                        e[k] = 1.0;
                        planes.push((e, bhi[k]));
                        planes.push((neg(e), -blo[k]));
                    }
                    let clipped = vertices(&planes);
                    if clipped.is_empty() {
                        continue;
                    }
                    found = run(&clipped, w);
                    corners_used = clipped;
                }
                match found {
                    Some(false) => {}
                    found => {
                        if found.is_none() {
                            w.undecided += 1;
                        }
                        w.last = Some((corners_used, found));
                        return false;
                    }
                }
            }
        }
        true
    }
}

/// The triangles, each eroding the tool by the allowance less its error
/// (the tool-side measure, O5a).
pub struct Bvh(Tree);

impl Bvh {
    pub fn build(part: &Part) -> Self {
        let items = (0..part.mesh.triangles.len())
            .filter_map(|i| {
                let t = part.mesh.triangle(i)?;
                let corners: Vec<V> = t.iter().map(|p| [p.x, p.y, p.z]).collect();
                let n = cross(sub(corners[1], corners[0]), sub(corners[2], corners[0]));
                let l = len(n);
                let planes = if l > 0.0 {
                    let n = mul(n, 1.0 / l);
                    let h = dot(n, corners[0]);
                    vec![(n, h), (neg(n), -h)]
                } else {
                    Vec::new()
                };
                Some(Item {
                    corners,
                    erode: part.errors.get(i).copied().unwrap_or(0.0),
                    planes,
                })
            })
            .collect();
        Bvh(Tree::build(items))
    }
    pub fn clear(&self, body: &Body, allowed: f64, w: &mut Work) -> bool {
        self.0.clear(body, allowed, w)
    }
}

/// Measure C's slabs (O4b): under each triangle, from the allowance (less
/// the triangle's error) down to the layer, inside its prism, and at least
/// the allowance below each convex neighbour's plane.
pub struct Slabs(Tree);

impl Slabs {
    pub fn build(part: &Part, allowed: f64) -> Self {
        // The slab's floor: the layer (the checker's measure C, which counts
        // nothing deeper), or with `SP16_SLAB_DEEP` far below it (the
        // product's, where a tool point deeper than the layer reads as the
        // layer: record 0729, Terms, *Layer*).
        let layer = if std::env::var_os("SP16_SLAB_DEEP").is_some() { 100.0 } else { crate::LAYER * allowed };
        let tris: Vec<[V; 3]> = (0..part.mesh.triangles.len())
            .filter_map(|i| part.mesh.triangle(i).map(|t| t.map(|p| [p.x, p.y, p.z])))
            .collect();
        let normal = |t: &[V; 3]| {
            let n = cross(sub(t[1], t[0]), sub(t[2], t[0]));
            let l = len(n);
            (l > 0.0).then(|| mul(n, 1.0 / l))
        };
        // Neighbours as `gap::convex_neighbours` finds them: every triangle
        // sharing a corner (by exact position), not parallel, convex when
        // each lies on or below the other's plane within 1e-9 of the scale.
        let key = |p: V| p.map(|x| (x + 0.0).to_bits());
        let mut at: std::collections::HashMap<[u64; 3], Vec<usize>> = std::collections::HashMap::new();
        for (i, t) in tris.iter().enumerate() {
            for p in t {
                at.entry(key(*p)).or_default().push(i);
            }
        }
        let scale = tris.iter().flatten().map(|p| p[0].abs().max(p[1].abs()).max(p[2].abs())).fold(1.0, f64::max);
        let eps = 1e-9 * scale;
        let mut items = Vec::new();
        for (i, t) in tris.iter().enumerate() {
            let Some(n) = normal(t) else { continue };
            let e = part.errors.get(i).copied().unwrap_or(0.0);
            let h = dot(n, t[0]);
            // Half-spaces p.x <= q.
            let mut planes: Vec<(V, f64)> = vec![(n, h - (allowed - e)), (neg(n), -(h - layer - e))];
            for k in 0..3 {
                let (a, b) = (t[k], t[(k + 1) % 3]);
                let s = cross(n, sub(b, a));
                let sl = len(s);
                if sl > 0.0 {
                    let s = mul(s, 1.0 / sl);
                    planes.push((neg(s), -dot(s, a)));
                }
            }
            let mut others: Vec<usize> = t.iter().filter_map(|p| at.get(&key(*p))).flatten().copied().filter(|j| *j != i).collect();
            others.sort_unstable();
            others.dedup();
            for j in others {
                let u = &tris[j];
                let Some(m) = normal(u) else { continue };
                if dot(m, n) > 1.0 - 1e-12 {
                    continue;
                }
                let below = |p: &[V; 3], nn: V, hh: f64| p.iter().all(|c| dot(nn, *c) - hh <= eps);
                let hm = dot(m, u[0]);
                if below(u, n, h) && below(t, m, hm) {
                    planes.push((m, hm - allowed));
                }
            }
            let corners = vertices(&planes);
            if corners.len() >= 4 {
                items.push(Item { corners, erode: 0.0, planes });
            }
        }
        Slabs(Tree::build(items))
    }
    pub fn clear(&self, body: &Body, w: &mut Work) -> bool {
        self.0.clear(body, 0.0, w)
    }
}

/// The corners of the polytope of half-spaces `p.x <= q`.
fn vertices(planes: &[(V, f64)]) -> Vec<V> {
    let mut out: Vec<V> = Vec::new();
    for i in 0..planes.len() {
        for j in i + 1..planes.len() {
            for k in j + 1..planes.len() {
                let (a, b, c) = (planes[i], planes[j], planes[k]);
                let det = dot(a.0, cross(b.0, c.0));
                if det.abs() < 1e-12 {
                    continue;
                }
                let x = mul(
                    add(add(mul(cross(b.0, c.0), a.1), mul(cross(c.0, a.0), b.1)), mul(cross(a.0, b.0), c.1)),
                    1.0 / det,
                );
                if planes.iter().all(|(n, q)| dot(*n, x) <= q + 1e-9) && !out.iter().any(|y| len(sub(*y, x)) < 1e-12) {
                    out.push(x);
                }
            }
        }
    }
    out
}

/// Record 0730, criterion 4: the two measures' depths for a flat end over a
/// plane at random leans and beside a 90 degree edge: the ratio of measure
/// C's depth to the tool-side one, where both show a cut.
pub fn ratio_test(args: &[String]) {
    use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
    use openchuck_types::geometry::{Point3, Vec3};
    use openchuck_types::mesh::TriangleMesh;
    let cases: usize = args.first().map_or(256, |s| s.parse().unwrap());
    let shape = Shape { ball: false, radius: 1.5, flute: 16.0 };
    let tool = ConvexTool::new(&shape.profile()).unwrap();
    let settings = Settings { margin: 1.0, tolerance: 1e-4, budget: 1_000_000 };
    // A plane z = 0 and a block with a 90 degree edge along Y at x = 0
    // (top z = 0 for x < 0, side x = 0 below), both wound outwards.
    let mesh = |v: &[[f64; 3]], t: &[[u32; 3]]| TriangleMesh {
        vertices: v.iter().map(|p| Point3::new(p[0], p[1], p[2])).collect(),
        triangles: t.to_vec(),
    };
    let s = 20.0;
    let plane = mesh(&[[-s, -s, 0.0], [s, -s, 0.0], [s, s, 0.0], [-s, s, 0.0]], &[[0, 1, 2], [0, 2, 3]]);
    let edge = mesh(
        &[[-s, -s, 0.0], [0.0, -s, 0.0], [0.0, s, 0.0], [-s, s, 0.0], [0.0, -s, -s], [0.0, s, -s]],
        &[[0, 1, 2], [0, 2, 3], [1, 4, 5], [1, 5, 2]],
    );
    let mut rng = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = move || {
        rng ^= rng << 13;
        rng ^= rng >> 7;
        rng ^= rng << 17;
        (rng >> 11) as f64 / (1u64 << 53) as f64
    };
    for (name, m) in [("plane", plane), ("90 degree edge", edge)] {
        let geom = Geometry::of_mesh(&m).unwrap();
        let (mut worst, mut n, mut over) = (0.0f64, 0usize, 0usize);
        for _ in 0..cases {
            let lean = (next() * 60.0).to_radians();
            let dir = next() * std::f64::consts::TAU;
            let axis = Vec3::new(lean.sin() * dir.cos(), lean.sin() * dir.sin(), lean.cos());
            let depth = 0.001 + next() * 0.02;
            // The tip (the bottom's centre) placed so the rim's lowest point
            // is `depth` below z = 0.
            let x = if name == "plane" { 0.0 } else { (next() - 0.5) * 3.0 };
            let tip = Point3::new(x, 0.0, -depth + 1.5 * lean.sin());
            let c = geom.face_gap(&tool, tip, axis, 1.0, 0.01, &settings);
            let t = geom.clearance(&tool, tip, axis, &settings);
            if let (Ok(c), Ok(t)) = (c, t)
                && c.upper < -1e-4
                && t.upper < -1e-4
            {
                n += 1;
                let r = c.upper / t.upper;
                worst = worst.max(r);
                if r > std::f64::consts::SQRT_2 + 1e-3 {
                    over += 1;
                }
            }
        }
        println!("ratio {name}: {n} poses with both cut; largest measure-C to tool-side depth ratio {worst:.4}; above sqrt 2: {over}");
    }
}
