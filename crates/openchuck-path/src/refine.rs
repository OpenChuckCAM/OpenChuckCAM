// SPDX-License-Identifier: AGPL-3.0-or-later
//! A STEP part's tessellation refined until every triangle lies within a
//! target of its exact face (OI-2307, as the project owner answered it on
//! 26 Nov 2026: refine at load, then re-check against the exact faces only
//! where still needed; decision record 0729, Q2).
//!
//! The importer's tessellation can lie further from the faces than its
//! stated deflection (decision 0003): on the public blisk, up to 0.043 mm
//! from its cones at a stated 0.01 mm. The tool gap takes each triangle's
//! error off its bounds, so a triangle whose error is near the tolerance
//! leaves nothing to prove a cut with. Here every triangle whose measured
//! error is over the target is split, its new points on the exact face, in
//! rounds until each is within the target.
//!
//! **No cracks.** A crack between triangles would hide part of the face from
//! the gap. Triangles are split by longest-edge bisection (Rivara's LEPP): a
//! triangle and its neighbour across its longest edge are split together at
//! that edge's midpoint, the neighbour first brought to share it as its own
//! longest edge, so the mesh stays conforming. Vertices the faces' own
//! tessellations repeat at their shared boundaries are merged first, so a
//! boundary edge is split once for both faces, at a point on both faces'
//! surfaces (found by projecting onto each in turn).
//!
//! **Determinism (NFR-06, GC-07).** Triangles are split one at a time in
//! index order. The costly parts run in parallel, each item alone and in
//! order ([`crate::parallel::map_in_order`]): the measuring of new
//! triangles, and the placing of split points on their faces (issue #990).
//! Before each batch of [`BATCH`] splits, the side each will split first is
//! found on the mesh as it stands and its point placed; a split then takes
//! the point placed for its side, or places it itself where the mesh has
//! changed since (a side made by an earlier split of the batch). A point is
//! a function of its side's ends and faces alone ([`place`]), so where it
//! was placed never changes it: the mesh is the same to the bit at any
//! thread count, and as if every point were placed at its split.

use std::collections::BTreeMap;

use openchuck_types::brep::FaceId;
use openchuck_types::geometry::Point3;
use openchuck_types::job::CancelToken;
use openchuck_types::mesh::TriangleMesh;

use crate::brep::ExactFace;

/// Splits whose points are placed together, in parallel, before they are
/// made. A fixed number, though it could not change the mesh if it varied.
const BATCH: usize = 2048;

/// The most steps of the walk that finds the side a split will split first
/// ([`Work::walk_sides`]); a longer walk is left to the split itself.
const WALK_STEPS: u32 = 64;

/// The most rounds of splitting: each round at least halves the longest
/// side of every triangle it splits, and an error shrinks with its side's
/// square, so a triangle 2^12 times over its target is within it well
/// before this.
const MAX_ROUNDS: u32 = 24;

/// A side shorter than this is not split again, mm: far below any error
/// that matters, it keeps a face the measure cannot satisfy finite.
const MIN_SIDE: f64 = 1e-5;

/// The most triangles refinement makes: a guard on memory (NFR-07). A
/// triangle left over its target keeps its measured error, which the gap
/// takes off its bounds, so stopping early costs proof, never soundness.
const MAX_TRIANGLES: usize = 4_000_000;

#[cfg(test)]
thread_local! {
    /// A lower cap than [`MAX_TRIANGLES`] for a test on this thread, so
    /// refinement stops short of its target without building millions of
    /// triangles.
    pub(crate) static TEST_MAX_TRIANGLES: std::cell::Cell<Option<usize>> =
        const { std::cell::Cell::new(None) };

    /// What a test runs at the start of each round of splitting on this
    /// thread, given the round's number (from 0), and once more with
    /// [`FINISHED`] after the last measure and the finish.
    pub(crate) static TEST_ROUND: std::cell::RefCell<Option<RoundHook>> =
        const { std::cell::RefCell::new(None) };
}

/// The round number [`TEST_ROUND`] is given once the refinement has
/// measured and finished its mesh, before it returns it.
#[cfg(test)]
pub(crate) const FINISHED: u32 = u32::MAX;

/// A test's hook at the start of each round ([`TEST_ROUND`]).
#[cfg(test)]
pub(crate) type RoundHook = Box<dyn FnMut(u32)>;

/// Runs a test's [`TEST_ROUND`] at the start of a round.
#[cfg(test)]
fn round_hook(round: u32) {
    TEST_ROUND.with(|h| {
        if let Some(f) = h.borrow_mut().as_mut() {
            f(round);
        }
    });
}

#[cfg(not(test))]
fn round_hook(_round: u32) {}

/// The most triangles refinement makes on this thread.
fn max_triangles() -> usize {
    #[cfg(test)]
    if let Some(cap) = TEST_MAX_TRIANGLES.with(std::cell::Cell::get) {
        return cap;
    }
    MAX_TRIANGLES
}

/// The most rounds of projecting a boundary edge's midpoint onto its faces
/// in turn.
const BOUNDARY_STEPS: u32 = 50;

/// The refined tessellation: its triangles, the face of each, each one's
/// measured error against its face, and the largest of them.
#[derive(Debug, Clone)]
pub(crate) struct Refined {
    pub(crate) mesh: TriangleMesh,
    // Read by the tests, which check each triangle against its face.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) faces: Vec<FaceId>,
    pub(crate) errors: Vec<f64>,
    pub(crate) largest: f64,
}

/// The tessellation `mesh` (each triangle on the face `face_of[i]`, with its
/// measured error `errors[i]`) refined until every triangle's error is at
/// most `target`, as far as [`MAX_ROUNDS`], [`MAX_TRIANGLES`] and
/// [`MIN_SIDE`] allow.
/// `fallback` is the error of a triangle with no face.
///
/// `None` once `cancel` is set (issue #1205): it is checked before the work
/// starts, at each round and before each batch of splits, so a cancel is
/// seen within one batch, and a part-made mesh is never returned.
pub(crate) fn refine(
    faces: &[ExactFace],
    mesh: &TriangleMesh,
    face_of: &[FaceId],
    errors: &[f64],
    target: f64,
    fallback: f64,
    cancel: Option<&CancelToken>,
) -> Option<Refined> {
    refine_with(faces, mesh, face_of, errors, target, fallback, true, cancel).map(|r| r.0)
}

/// Where a refinement's split points were placed: ahead of their splits,
/// in parallel, or at the split, one at a time.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Placed {
    // Read by the tests, which check that most are placed ahead.
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) ahead: usize,
    #[cfg_attr(not(test), allow(dead_code))]
    pub(crate) inline: usize,
}

/// [`refine`], placing the split points ahead of their splits in parallel
/// (`ahead`) or each at its split (the tests' reference).
#[allow(clippy::too_many_arguments)]
fn refine_with(
    faces: &[ExactFace],
    mesh: &TriangleMesh,
    face_of: &[FaceId],
    errors: &[f64],
    target: f64,
    fallback: f64,
    ahead: bool,
    cancel: Option<&CancelToken>,
) -> Option<(Refined, Placed)> {
    let cancelled = || cancel.is_some_and(CancelToken::is_cancelled);
    if cancelled() {
        return None;
    }
    let index: BTreeMap<u32, usize> = faces
        .iter()
        .enumerate()
        .map(|(i, f)| (f.number(), i))
        .collect();
    let mut work = Work::new(mesh, face_of, errors, &index);
    let max_triangles = max_triangles();
    for round in 0..MAX_ROUNDS {
        round_hook(round);
        if cancelled() {
            return None;
        }
        let todo: Vec<usize> = (0..work.tri.len())
            .filter(|&t| work.err.get(t).is_some_and(|&e| e > target))
            .collect();
        if todo.is_empty() {
            break;
        }
        for batch in todo.chunks(BATCH) {
            if cancelled() {
                return None;
            }
            if work.tri.len() >= max_triangles {
                break;
            }
            if ahead {
                work.place_ahead(batch, target, faces);
            }
            for &t in batch {
                if work.tri.len() >= max_triangles {
                    break;
                }
                // An earlier split this round may have made it a new
                // triangle, measured next round.
                if work.over(t, target) {
                    work.refine(t, faces);
                }
            }
            work.ahead.clear();
        }
        if cancelled() {
            return None;
        }
        work.measure(faces, fallback);
    }
    let placed = work.placed;
    let refined = work.finish();
    #[cfg(test)]
    round_hook(FINISHED);
    // A cancel during the last measure or the finish gives nothing too, so
    // the caller keeps nothing (issue #1205).
    if cancelled() {
        return None;
    }
    Some((refined, placed))
}

/// The mesh being refined.
struct Work<'a> {
    pos: Vec<Point3>,
    tri: Vec<[u32; 3]>,
    /// The index into the faces of each triangle's face, if it has one.
    face: Vec<Option<usize>>,
    /// Each triangle's error; NaN until a new triangle is measured.
    err: Vec<f64>,
    /// The triangles on each side, by its two vertices in order.
    sides: BTreeMap<(u32, u32), Vec<usize>>,
    index: &'a BTreeMap<u32, usize>,
    /// The points placed ahead of this batch's splits ([`Self::place_ahead`]),
    /// by side, with the faces each was placed on.
    ahead: BTreeMap<(u32, u32), (Vec<usize>, Point3)>,
    placed: Placed,
}

impl<'a> Work<'a> {
    fn new(
        mesh: &TriangleMesh,
        face_of: &[FaceId],
        errors: &[f64],
        index: &'a BTreeMap<u32, usize>,
    ) -> Self {
        // Merge the vertices the faces repeat at their boundaries.
        let mut seen: BTreeMap<[u64; 3], u32> = BTreeMap::new();
        let mut pos = Vec::new();
        let mut remap = Vec::with_capacity(mesh.vertices.len());
        for p in &mesh.vertices {
            let key = [
                (p.x + 0.0).to_bits(),
                (p.y + 0.0).to_bits(),
                (p.z + 0.0).to_bits(),
            ];
            let id = *seen.entry(key).or_insert_with(|| {
                pos.push(*p);
                u32::try_from(pos.len() - 1).unwrap_or(u32::MAX)
            });
            remap.push(id);
        }
        let mut work = Self {
            pos,
            tri: Vec::new(),
            face: Vec::new(),
            err: Vec::new(),
            sides: BTreeMap::new(),
            index,
            ahead: BTreeMap::new(),
            placed: Placed::default(),
        };
        for (i, t) in mesh.triangles.iter().enumerate() {
            let Some(t) = t
                .iter()
                .map(|v| remap.get(*v as usize).copied())
                .collect::<Option<Vec<u32>>>()
            else {
                continue;
            };
            let Ok(t) = <[u32; 3]>::try_from(t) else {
                continue;
            };
            let [v0, v1, v2] = t;
            if v0 == v1 || v1 == v2 || v2 == v0 {
                continue;
            }
            let face = face_of.get(i).and_then(|f| index.get(&f.0)).copied();
            let err = errors.get(i).copied().unwrap_or(f64::NAN);
            work.add(t, face, err);
        }
        work
    }

    /// Whether triangle `t` is over the target (an unmeasured one is not).
    fn over(&self, t: usize, target: f64) -> bool {
        self.err.get(t).is_some_and(|&e| e > target)
    }

    /// Places, in parallel, the points of the sides the triangles of
    /// `batch` over the target will split, as far as the mesh as it stands
    /// tells ([`Self::walk_sides`]).
    fn place_ahead(&mut self, batch: &[usize], target: f64, faces: &[ExactFace]) {
        let this = &*self;
        let walks = crate::parallel::map_in_order(batch, |&t| {
            if this.over(t, target) {
                this.walk_sides(t)
            } else {
                Vec::new()
            }
        });
        let sides: Vec<(u32, u32)> = walks
            .into_iter()
            .flatten()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let placed = crate::parallel::map_in_order(&sides, |&(a, b)| {
            let (Some(&pa), Some(&pb)) = (this.pos.get(a as usize), this.pos.get(b as usize))
            else {
                return None;
            };
            let on = this.side_faces((a, b), faces);
            let p = place(faces, pa, pb, &on);
            Some((on, p))
        });
        self.ahead = sides
            .into_iter()
            .zip(placed)
            .filter_map(|(side, placed)| Some((side, placed?)))
            .collect();
    }

    /// The sides, as keys, that [`Self::refine`] of `t0` will split, as far
    /// as the mesh as it stands tells: the same walk without splitting, to
    /// the side it splits first, and the longest side of each triangle on
    /// the way, split as the walk returns. Empty when the walk is longer
    /// than [`WALK_STEPS`].
    fn walk_sides(&self, t0: usize) -> Vec<(u32, u32)> {
        let mut stack = vec![t0];
        let mut steps = 0_u32;
        while let Some(&t) = stack.last() {
            steps += 1;
            if steps > WALK_STEPS {
                return Vec::new();
            }
            let ((a, b), len) = self.longest(t);
            if len < MIN_SIDE {
                stack.pop();
                continue;
            }
            match self.across(t, a, b) {
                Some(n) => stack.push(n),
                None => {
                    return stack
                        .iter()
                        .rev()
                        .map(|&t| {
                            let ((a, b), _) = self.longest(t);
                            Self::key(a, b)
                        })
                        .collect();
                }
            }
        }
        Vec::new()
    }

    /// A triangle other than `t` on the side `a b` whose longest side is
    /// another, the first in the side's list: the next step of the walk.
    fn across(&self, t: usize, a: u32, b: u32) -> Option<usize> {
        let key = Self::key(a, b);
        self.sides.get(&key)?.iter().copied().find(|&n| {
            n != t && {
                let ((p, q), _) = self.longest(n);
                Self::key(p, q) != key
            }
        })
    }

    /// The faces of the triangles on the side `key`, in face-number order,
    /// each once.
    fn side_faces(&self, key: (u32, u32), faces: &[ExactFace]) -> Vec<usize> {
        let mut on: Vec<usize> = self
            .sides
            .get(&key)
            .into_iter()
            .flatten()
            .filter_map(|&t| self.face.get(t).copied().flatten())
            .collect();
        on.sort_by_key(|&k| faces.get(k).map(ExactFace::number));
        on.dedup();
        on
    }

    fn key(a: u32, b: u32) -> (u32, u32) {
        (a.min(b), a.max(b))
    }

    /// The three sides of `t`, each as its two vertices in winding order,
    /// starting at the side from its first vertex.
    fn edges(t: [u32; 3]) -> [(u32, u32); 3] {
        let [a, b, c] = t;
        [(a, b), (b, c), (c, a)]
    }

    /// Adds a triangle and its sides.
    fn add(&mut self, t: [u32; 3], face: Option<usize>, err: f64) -> usize {
        let id = self.tri.len();
        self.tri.push(t);
        self.face.push(face);
        self.err.push(err);
        for (a, b) in Self::edges(t) {
            self.sides.entry(Self::key(a, b)).or_default().push(id);
        }
        id
    }

    /// Replaces triangle `id` with `t` (same face, unmeasured).
    fn replace(&mut self, id: usize, t: [u32; 3]) {
        let (Some(slot), Some(err)) = (self.tri.get_mut(id), self.err.get_mut(id)) else {
            return;
        };
        let old = std::mem::replace(slot, t);
        *err = f64::NAN;
        for (a, b) in Self::edges(old) {
            if let Some(list) = self.sides.get_mut(&Self::key(a, b)) {
                list.retain(|&x| x != id);
            }
        }
        for (a, b) in Self::edges(t) {
            self.sides.entry(Self::key(a, b)).or_default().push(id);
        }
    }

    /// The longest side of triangle `t`, as its two vertices in order, and
    /// its length. Sides of equal length go to the lower vertex pair, one
    /// order for every triangle, so the triangles on a side agree on it and
    /// the walk in [`Self::refine`] ends.
    fn longest(&self, t: usize) -> ((u32, u32), f64) {
        let Some(&v) = self.tri.get(t) else {
            return ((0, 0), -1.0);
        };
        let sides = Self::edges(v);
        let [first, _, _] = sides;
        let mut best = (first, -1.0);
        for (a, b) in sides {
            let (Some(pa), Some(pb)) = (self.pos.get(a as usize), self.pos.get(b as usize)) else {
                continue;
            };
            let len = pa.distance(*pb);
            let (p, q) = best.0;
            let longer = match len.total_cmp(&best.1) {
                std::cmp::Ordering::Greater => true,
                std::cmp::Ordering::Equal => Self::key(a, b) < Self::key(p, q),
                std::cmp::Ordering::Less => false,
            };
            if longer {
                best = ((a, b), len);
            }
        }
        best
    }

    /// Splits `t0` at its longest side, first splitting the neighbours
    /// across that side until they share it as their own longest (LEPP).
    fn refine(&mut self, t0: usize, faces: &[ExactFace]) {
        let mut stack = vec![t0];
        let mut steps = 0_u32;
        while let Some(&t) = stack.last() {
            steps += 1;
            if steps > 10_000 {
                return;
            }
            let ((a, b), len) = self.longest(t);
            if len < MIN_SIDE {
                stack.pop();
                continue;
            }
            if let Some(n) = self.across(t, a, b) {
                stack.push(n);
                continue;
            }
            self.split(a, b, faces);
            stack.pop();
        }
    }

    /// Splits every triangle on the side `a b` at its midpoint, placed on
    /// the triangles' faces ([`place`]): the point placed ahead for the side
    /// if it was placed on the same faces, else placed here.
    fn split(&mut self, a: u32, b: u32, faces: &[ExactFace]) {
        let key = Self::key(a, b);
        let users: Vec<usize> = self.sides.get(&key).cloned().unwrap_or_default();
        let (Some(&pa), Some(&pb)) = (self.pos.get(key.0 as usize), self.pos.get(key.1 as usize))
        else {
            return;
        };
        let on_faces = self.side_faces(key, faces);
        let on = match self.ahead.remove(&key) {
            Some((placed_on, p)) if placed_on == on_faces => {
                self.placed.ahead += 1;
                p
            }
            _ => {
                self.placed.inline += 1;
                place(faces, pa, pb, &on_faces)
            }
        };
        self.pos.push(on);
        let m = u32::try_from(self.pos.len() - 1).unwrap_or(u32::MAX);
        for t in users {
            let Some(&[v0, v1, v2]) = self.tri.get(t) else {
                continue;
            };
            // The triangle as [p, q, r] with p q the side, in its winding.
            let Some(&[p, q, r]) = [[v0, v1, v2], [v1, v2, v0], [v2, v0, v1]]
                .iter()
                .find(|[p, q, _]| Self::key(*p, *q) == Self::key(a, b))
            else {
                continue;
            };
            let face = self.face.get(t).copied().flatten();
            self.replace(t, [p, m, r]);
            self.add([m, q, r], face, f64::NAN);
        }
    }

    /// Measures every new triangle's error against its face, in parallel,
    /// each alone and in index order.
    fn measure(&mut self, faces: &[ExactFace], fallback: f64) {
        let new: Vec<usize> = (0..self.tri.len())
            .filter(|&t| self.err.get(t).is_some_and(|e| e.is_nan()))
            .collect();
        let errs = crate::parallel::map_in_order(&new, |&t| {
            let Some(&[a, b, c]) = self.tri.get(t) else {
                return fallback;
            };
            let (Some(&pa), Some(&pb), Some(&pc)) = (
                self.pos.get(a as usize),
                self.pos.get(b as usize),
                self.pos.get(c as usize),
            ) else {
                return fallback;
            };
            let corners = [pa, pb, pc];
            self.face.get(t).copied().flatten().map_or(fallback, |k| {
                faces
                    .get(k)
                    .map_or(fallback, |f| f.triangle_error(&corners))
            })
        });
        for (t, e) in new.into_iter().zip(errs) {
            if let Some(slot) = self.err.get_mut(t) {
                *slot = e;
            }
        }
    }

    fn finish(self) -> Refined {
        let numbers: BTreeMap<usize, u32> = self.index.iter().map(|(n, k)| (*k, *n)).collect();
        let faces = self
            .face
            .iter()
            .map(|f| FaceId(f.and_then(|k| numbers.get(&k).copied()).unwrap_or(u32::MAX)))
            .collect();
        let largest = self
            .err
            .iter()
            .copied()
            .filter(|e| e.is_finite())
            .fold(0.0, f64::max);
        Refined {
            mesh: TriangleMesh {
                vertices: self.pos,
                triangles: self.tri,
            },
            faces,
            errors: self.err,
            largest,
        }
    }
}

/// The point at which the side from `pa` to `pb` is split: its midpoint
/// placed on the faces `on` (indices into `faces`, in face-number order).
/// On one face, its closest point; on two or more (a boundary edge), the
/// point on all of them, by projecting onto each in turn (alternating
/// projections converge to the faces' meeting curve where they cross; a
/// midpoint on one face only would stay on the chord, off the other). A
/// projection further from the midpoint than the side is long is not taken.
///
/// A function of its arguments alone, and the same to the bit with `pa`
/// and `pb` swapped (the sum, difference and length it takes of them are),
/// so a point placed ahead of its split is the one the split would place.
fn place(faces: &[ExactFace], pa: Point3, pb: Point3, on: &[usize]) -> Point3 {
    let mid = Point3::new(
        0.5 * (pa.x + pb.x),
        0.5 * (pa.y + pb.y),
        0.5 * (pa.z + pb.z),
    );
    let reach = pa.distance(pb);
    let rounds = if on.len() > 1 { BOUNDARY_STEPS } else { 1 };
    let mut at = mid;
    for _ in 0..rounds {
        let before = at;
        for &k in on {
            if let Some(p) = faces.get(k).and_then(|f| f.on_surface(at))
                && p.is_finite()
                && p.distance(mid) <= reach
            {
                at = p;
            }
        }
        if at.distance(before) < 1e-12 {
            break;
        }
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fan round a cone's apex whose radial sides are all the same length
    /// is still split: each side's triangles choose the same longest side,
    /// so the walk to it ends (NFR-07; decision record 0729).
    #[test]
    fn req_nfr_07_refine_splits_a_fan_whose_sides_tie() {
        let mesh = TriangleMesh {
            vertices: vec![
                Point3::new(0.0, 0.0, 2.0),
                Point3::new(1.0, 0.0, 0.0),
                Point3::new(0.0, 1.0, 0.0),
                Point3::new(-1.0, 0.0, 0.0),
                Point3::new(0.0, -1.0, 0.0),
            ],
            triangles: vec![[0, 1, 2], [0, 2, 3], [0, 3, 4], [0, 4, 1]],
        };
        let index = BTreeMap::new();
        let mut work = Work::new(&mesh, &[], &[1.0; 4], &index);
        work.refine(0, &[]);
        assert!(work.tri.len() > 4, "nothing was split: {:?}", work.tri);
    }

    fn setup(
        model: &openchuck_types::brep::BrepModel,
    ) -> (Vec<ExactFace>, TriangleMesh, Vec<FaceId>, Vec<f64>) {
        let faces: Vec<ExactFace> = model
            .faces
            .iter()
            .map(|f| ExactFace::new(f).unwrap())
            .collect();
        let (mesh, face_of) = model.joined_tessellation();
        let errors = (0..mesh.triangles.len())
            .map(|i| {
                let f = faces.iter().find(|f| f.number() == face_of[i].0).unwrap();
                f.triangle_error(&mesh.triangle(i).unwrap())
            })
            .collect();
        (faces, mesh, face_of, errors)
    }

    /// The sides used by one triangle only, with their total length.
    fn open_sides(mesh: &TriangleMesh) -> (usize, f64) {
        let mut count: BTreeMap<[u64; 6], usize> = BTreeMap::new();
        let key = |a: Point3, b: Point3| {
            let (p, q) = if (a.x, a.y, a.z) <= (b.x, b.y, b.z) {
                (a, b)
            } else {
                (b, a)
            };
            [p.x, p.y, p.z, q.x, q.y, q.z].map(|v| (v + 0.0).to_bits())
        };
        let mut length = BTreeMap::new();
        for t in &mesh.triangles {
            for i in 0..3 {
                let (a, b) = (
                    mesh.vertices[t[i] as usize],
                    mesh.vertices[t[(i + 1) % 3] as usize],
                );
                *count.entry(key(a, b)).or_insert(0) += 1;
                length.insert(key(a, b), a.distance(b));
            }
        }
        let open: Vec<_> = count
            .iter()
            .filter(|(_, n)| **n == 1)
            .map(|(k, _)| *k)
            .collect();
        (open.len(), open.iter().map(|k| length[k]).sum())
    }

    #[test]
    fn req_op_12_refined_triangles_are_within_the_target_and_the_mesh_has_no_new_cracks() {
        // A shaft of cylinders, planes and a fillet (a torus), tessellated
        // coarsely: every refined triangle is within a quarter of a 0.01 mm
        // tolerance of its face, and the open boundary is the same length as
        // before (a crack would add open sides), so the refined mesh covers
        // the same surface.
        let model = openchuck_testkit::brep::shouldered_shaft(4);
        let (faces, mesh, face_of, errors) = setup(&model);
        let target = 0.0025;
        assert!(
            errors.iter().any(|e| *e > target),
            "the fixture needs refining"
        );
        let r = refine(&faces, &mesh, &face_of, &errors, target, 0.0, None).unwrap();
        assert!(r.largest <= target, "{} over {target}", r.largest);
        assert!(r.mesh.triangles.len() > mesh.triangles.len());
        // The faces' own tessellations repeat their shared corners, so the
        // original's open sides are compared after merging (as refine does).
        let merged = refine(&faces, &mesh, &face_of, &errors, f64::INFINITY, 0.0, None).unwrap();
        let (before, before_len) = open_sides(&merged.mesh);
        let (after, after_len) = open_sides(&r.mesh);
        assert!(after >= before);
        assert!(
            (after_len - before_len).abs() < 1e-6 * before_len.max(1.0),
            "{before_len} -> {after_len}"
        );
        // Each triangle keeps the winding of the one it came from: its
        // normal faces the same way as its face's normal at its centre.
        for (i, t) in r.mesh.triangles.iter().enumerate() {
            let c = t.map(|v| r.mesh.vertices[v as usize]);
            let n = (c[1] - c[0]).cross(c[2] - c[0]);
            let f = faces.iter().find(|f| f.number() == r.faces[i].0).unwrap();
            let centre = Point3::new(
                (c[0].x + c[1].x + c[2].x) / 3.0,
                (c[0].y + c[1].y + c[2].y) / 3.0,
                (c[0].z + c[1].z + c[2].z) / 3.0,
            );
            let near = f.closest_within(centre, f64::MAX).unwrap();
            assert!(
                n.dot(near.point.normal.get()) > 0.0,
                "triangle {i} turned over"
            );
        }
    }

    /// Every bit of a refinement: its vertices, triangles, faces, errors
    /// and largest error.
    type Bits = (Vec<[u64; 3]>, Vec<[u32; 3]>, Vec<u32>, Vec<u64>, u64);

    fn bits(r: &Refined) -> Bits {
        (
            r.mesh
                .vertices
                .iter()
                .map(|p| [p.x.to_bits(), p.y.to_bits(), p.z.to_bits()])
                .collect(),
            r.mesh.triangles.clone(),
            r.faces.iter().map(|f| f.0).collect(),
            r.errors.iter().map(|e| e.to_bits()).collect(),
            r.largest.to_bits(),
        )
    }

    fn in_pool<T: Send>(threads: usize, f: impl FnOnce() -> T + Send) -> T {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(f)
    }

    #[test]
    fn req_gc_07_req_nfr_06_refinement_is_byte_identical_at_1_2_and_n_threads() {
        // The split points are placed in parallel as well as the errors
        // measured (issue #990): the refined mesh is the same to the bit
        // whatever the thread count, and the same as placing every point
        // where its side is split, one at a time.
        let model = openchuck_testkit::brep::shouldered_shaft(4);
        let (faces, mesh, face_of, errors) = setup(&model);
        let one_at_a_time = in_pool(1, || {
            refine_with(&faces, &mesh, &face_of, &errors, 0.0025, 0.0, false, None).unwrap()
        });
        let want = bits(&one_at_a_time.0);
        assert!(one_at_a_time.0.mesh.triangles.len() > mesh.triangles.len());
        for threads in [1, 2, 3, 8] {
            let (r, _) = in_pool(threads, || {
                refine_with(&faces, &mesh, &face_of, &errors, 0.0025, 0.0, true, None).unwrap()
            });
            assert!(bits(&r) == want, "{threads} threads differ");
        }
    }

    #[test]
    fn req_nfr_04_most_split_points_are_placed_in_parallel_ahead_of_their_splits() {
        // Placing a split point on its face is most of refinement's work
        // (issue #990: 78 s on the public blisk on one thread). Each batch
        // of splits has its points placed in parallel first, so few are
        // left to place one at a time.
        let model = openchuck_testkit::brep::shouldered_shaft(4);
        let (faces, mesh, face_of, errors) = setup(&model);
        let (_, placed) =
            refine_with(&faces, &mesh, &face_of, &errors, 0.0025, 0.0, true, None).unwrap();
        assert!(placed.ahead + placed.inline > 0);
        assert!(
            placed.inline * 5 <= placed.ahead + placed.inline,
            "{} of {} placed one at a time",
            placed.inline,
            placed.ahead + placed.inline
        );
        // With no placing ahead, every one is placed at its split.
        let (_, serial) =
            refine_with(&faces, &mesh, &face_of, &errors, 0.0025, 0.0, false, None).unwrap();
        assert_eq!(serial.ahead, 0);
        assert_eq!(serial.inline, placed.ahead + placed.inline);
    }

    #[test]
    fn req_gc_07_req_nfr_06_refinement_is_the_same_every_time() {
        let model = openchuck_testkit::brep::shouldered_shaft(4);
        let (faces, mesh, face_of, errors) = setup(&model);
        let a = refine(&faces, &mesh, &face_of, &errors, 0.0025, 0.0, None).unwrap();
        let b = rayon::ThreadPoolBuilder::new()
            .num_threads(1)
            .build()
            .unwrap()
            .install(|| refine(&faces, &mesh, &face_of, &errors, 0.0025, 0.0, None).unwrap());
        assert_eq!(a.mesh, b.mesh);
        assert_eq!(
            a.errors.iter().map(|e| e.to_bits()).collect::<Vec<_>>(),
            b.errors.iter().map(|e| e.to_bits()).collect::<Vec<_>>()
        );
    }
}
