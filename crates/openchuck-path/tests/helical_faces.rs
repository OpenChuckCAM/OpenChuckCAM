// SPDX-License-Identifier: AGPL-3.0-or-later
//! Faces across the rotary axis under the helix strategies (issue 384;
//! decision record 0297; OP-03, OP-04, OP-05, OP-12, GC-07, NFR-06;
//! verification plan 4.1).
//!
//! A helix advances along the axis by its pitch every turn, so before
//! decision 0297 a face perpendicular to the axis kept a step of material up
//! to one pitch thick. The checks here measure what is left on such faces
//! independently: points on the face, and their distance to the nearest
//! tool surface over every fed pose (the tool's outline from
//! `openchuck-testkit`, none of the strategy's code).
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::print_stderr
)]

mod support;
use support::generate;

use std::collections::BTreeMap;
use std::path::PathBuf;

use openchuck_path::helical::parameter::PASS_SHAPE;
use openchuck_path::params::names;
use openchuck_path::rotary::AxisPosition;
use openchuck_path::stock::StockModel;
use openchuck_path::{
    AcceptAll, AnalyticStock, AxialFinishing, CompositeSurface, GeneratedPath, HelicalFinishing,
    IndexedFinishing, MeshSurface, ParameterValue, RestMachining, RotaryMapping, RotaryRoughing,
    SimultaneousFinishing, Solid, Strategy, StrategyInput, SurfaceSource,
};
use openchuck_testkit::gouge::{Outline, Pose};
use openchuck_testkit::parts::{Cone, RadialPart, revolve};
use openchuck_types::geometry::{Point3, Vec3};
use openchuck_types::ir::{MoveKind, ToolPose};
use openchuck_types::machine::Clearance;
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::{
    ProfilePoint, ProfileSegment, RevolvedProfile, ToolProfile, ToolShape,
};
use openchuck_types::units::{Degrees, Millimetres};
use support::{machine, read_binary_stl, run, tags, tool};

const TOLERANCE: f64 = 0.01;
/// The owner's stepover for the 3.175 mm tool (cutting data of the CrankShaft
/// project), so the step left before the fix was up to 2.22 mm.
const STEPOVER: f64 = 2.2225;
const DIAMETER: f64 = 3.175;

/// A stepped shaft: radius 6 to X 10, 10 to X 25, 7 to X 40. Its faces across
/// the axis are the annuli at X 10 (r 6 to 10, facing -X) and X 25 (r 7 to 10,
/// facing +X).
const SHAFT: [(f64, f64); 6] = [
    (0.0, 6.0),
    (10.0, 6.0),
    (10.0, 10.0),
    (25.0, 10.0),
    (25.0, 7.0),
    (40.0, 7.0),
];

/// Points on the shaft's two faces, `step` mm apart in radius and around.
fn shaft_faces(step: f64) -> Vec<Vec<Point3>> {
    [(10.0, 6.0, 10.0), (25.0, 7.0, 10.0)]
        .into_iter()
        .map(|(x, lo, hi)| {
            let nr = ((hi - lo) / step).ceil() as u32;
            let mut out = Vec::new();
            for i in 0..=nr {
                let r = lo + (hi - lo) * f64::from(i) / f64::from(nr);
                let na = (std::f64::consts::TAU * r / step).ceil() as u32;
                for j in 0..na {
                    let t = std::f64::consts::TAU * f64::from(j) / f64::from(na);
                    out.push(Point3::new(x, r * t.cos(), r * t.sin()));
                }
            }
            out
        })
        .collect()
}

/// The owner's CrankShaft as placed in its project (centred on the rotary
/// axis, X 0 to 40), tessellated by the STEP import.
fn crankshaft() -> TriangleMesh {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/crankshaft.stl");
    read_binary_stl(&path)
}

/// Points on the crankshaft's faces across the axis inside its length (its
/// end faces carry the tabs and are Facing's to cut, decision record 0252),
/// a grid of `step` mm on every triangle whose normal is along X, by face X,
/// each with the sign of its outward normal along X.
fn mesh_faces(mesh: &TriangleMesh, step: f64) -> BTreeMap<i64, Vec<(Point3, f64)>> {
    let mut out: BTreeMap<i64, Vec<(Point3, f64)>> = BTreeMap::new();
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
        let n = (b - a).cross(c - a);
        if n.length() < 1e-12 || (n.x / n.length()).abs() < 0.999 || a.x < 0.5 || a.x > 39.5 {
            continue;
        }
        let e = (b - a).length().max((c - a).length()).max((c - b).length());
        let k = (e / step).ceil().max(1.0) as u32;
        for i in 0..=k {
            for j in 0..=(k - i) {
                let (u, v) = (f64::from(i) / f64::from(k), f64::from(j) / f64::from(k));
                out.entry((a.x * 100.0).round() as i64)
                    .or_default()
                    .push((a + (b - a) * u + (c - a) * v, n.x.signum()));
            }
        }
    }
    out
}

/// The tool at the end of every cutting move and at `k - 1` points between,
/// or more where the move turns A by more than a degree a point (a tool with
/// its tip on the rotary axis turns in place), on the straight machine move.
/// The tool is vertical on the machine, so its axis in the part follows A.
fn poses_along(path: &GeneratedPath, rotary: &RotaryMapping, k: u32) -> Vec<Pose> {
    let mut out = Vec::new();
    let mut from = path.group.start;
    for s in &path.group.segments {
        if s.kind == MoveKind::Cutting {
            let a = rotary.to_axis(from.tip, from.a);
            let b = rotary.to_axis(s.end.tip, s.end.a);
            let k = k.max((s.end.a.0 - from.a.0).abs().ceil() as u32);
            for i in 1..=k {
                let t = f64::from(i) / f64::from(k);
                let lerp = |p: f64, q: f64| p + t * (q - p);
                let angle = Degrees(lerp(from.a.0, s.end.a.0));
                let tip = rotary.to_model(
                    AxisPosition {
                        along: lerp(a.along, b.along),
                        across: lerp(a.across, b.across),
                        height: lerp(a.height, b.height),
                    },
                    angle,
                );
                out.push(Pose {
                    tip,
                    axis: rotary.tool_axis(angle).get(),
                });
            }
        }
        from = s.end;
    }
    out
}

/// Poses binned by X and by the polar angle of the tool axis, for
/// [`left_on`].
struct Bins {
    poses: Vec<Pose>,
    bins: BTreeMap<(i64, i64), Vec<usize>>,
}

const BIN_X: f64 = 0.5;
const BIN_DEGREES: f64 = 2.0;
const BINS_AROUND: i64 = 180;

impl Bins {
    fn new(poses: Vec<Pose>) -> Self {
        let mut bins: BTreeMap<(i64, i64), Vec<usize>> = BTreeMap::new();
        for (k, q) in poses.iter().enumerate() {
            // By the direction of the tool axis, not the tip: a tool can
            // reach past the rotary axis, with its tip on the far side.
            let angle = q.axis.z.atan2(q.axis.y).to_degrees().rem_euclid(360.0);
            bins.entry((
                (q.tip.x / BIN_X).floor() as i64,
                (angle / BIN_DEGREES).floor() as i64,
            ))
            .or_default()
            .push(k);
        }
        Self { poses, bins }
    }
}

/// For each point, its signed distance to the nearest tool surface over the
/// poses: positive where material is left, negative where a tool cut into
/// it. Capped at `cap`. Only poses whose tip is within reach by X and, for a
/// point well off the axis, whose tool axis points near the point's polar
/// angle are looked at (the tool's axis passes near the rotary axis, so it
/// reaches a point only from near the point's angle; the window is half as
/// wide again as the reach, for a tilted or offset tool).
fn left_on(outline: &Outline, bins: &Bins, points: &[Point3], cap: f64) -> Vec<f64> {
    let reach = outline.radius() + cap;
    points
        .iter()
        .map(|p| {
            let r = p.y.hypot(p.z);
            let theta = p.z.atan2(p.y).to_degrees().rem_euclid(360.0);
            let half = if r <= 1.5 * reach {
                180.0
            } else {
                (1.5 * reach / r).asin().to_degrees() + BIN_DEGREES
            };
            let (x0, x1) = (
                ((p.x - reach) / BIN_X).floor() as i64,
                ((p.x + reach) / BIN_X).floor() as i64,
            );
            let a0 = ((theta - half) / BIN_DEGREES).floor() as i64;
            let a1 = (((theta + half) / BIN_DEGREES).floor() as i64).min(a0 + BINS_AROUND - 1);
            let mut best = cap;
            for xb in x0..=x1 {
                for ab in a0..=a1 {
                    let key = (xb, ab.rem_euclid(BINS_AROUND));
                    for k in bins.bins.get(&key).into_iter().flatten() {
                        let pose = &bins.poses[*k];
                        let d = *p - pose.tip;
                        let z = d.dot(pose.axis);
                        let radial = (d - pose.axis * z).length();
                        if radial - outline.radius() > best {
                            continue;
                        }
                        best = best.min(outline.clearance(radial, z));
                    }
                }
            }
            best
        })
        .collect()
}

fn input_for<'a>(
    surface: &'a dyn SurfaceSource,
    stock: &'a dyn StockModel,
    profile: &'a RevolvedProfile,
    tag: &'a openchuck_types::ir::PathTags,
) -> StrategyInput<'a> {
    let machine = machine();
    StrategyInput {
        surface,
        stock,
        collision: &AcceptAll,
        tool: profile,
        rotary: RotaryMapping::of_profile(&machine),
        clearance: Clearance {
            radius: Millimetres(25.0),
            safe_z: Millimetres(30.0),
        },
        max_feeds: machine.max_feeds,
        tags: tag,
        facing: None,
        keep_out: &[],
        shank: None,
    }
}

struct Job {
    surface: Box<dyn SurfaceSource>,
    stock: Box<dyn StockModel>,
    profile: RevolvedProfile,
}

impl Job {
    fn shaft(shape: ToolShape) -> Self {
        Self {
            surface: Box::new(MeshSurface::new(&revolve(&SHAFT, 720)).unwrap()),
            stock: Box::new(AnalyticStock::Cylinder {
                radius: 11.0,
                x_start: -2.0,
                x_end: 42.0,
            }),
            profile: tool(shape, DIAMETER).profile().unwrap(),
        }
    }

    fn crankshaft() -> Self {
        Self {
            surface: Box::new(MeshSurface::new(&crankshaft()).unwrap()),
            stock: Box::new(AnalyticStock::Cylinder {
                radius: 18.0,
                x_start: -2.0,
                x_end: 42.0,
            }),
            profile: tool(ToolShape::FlatEnd, DIAMETER).profile().unwrap(),
        }
    }

    fn path(&self, strategy: &dyn Strategy, extra: &[(&str, f64)]) -> GeneratedPath {
        self.path_with(strategy, extra, &[])
    }

    /// [`Self::path`] with choices as well as numbers.
    fn path_with(
        &self,
        strategy: &dyn Strategy,
        extra: &[(&str, f64)],
        words: &[(&str, &str)],
    ) -> GeneratedPath {
        self.path_kept(strategy, extra, words, &[])
    }

    /// [`Self::path_with`] beside the held regions' keep-out intervals `keep`.
    fn path_kept(
        &self,
        strategy: &dyn Strategy,
        extra: &[(&str, f64)],
        words: &[(&str, &str)],
        keep: &[(f64, f64)],
    ) -> GeneratedPath {
        self.path_framed(strategy, extra, words, keep, 0.0)
    }

    /// [`Self::path_kept`] for a setup whose work zero (Zero at X) is at
    /// setup-frame X `zero_x`: what it tells the user is written from there
    /// (decision record 0699).
    fn path_framed(
        &self,
        strategy: &dyn Strategy,
        extra: &[(&str, f64)],
        words: &[(&str, &str)],
        keep: &[(f64, f64)],
        zero_x: f64,
    ) -> GeneratedPath {
        let tag = tags();
        let mut input = input_for(
            self.surface.as_ref(),
            self.stock.as_ref(),
            &self.profile,
            &tag,
        );
        input.keep_out = keep;
        let mut values: BTreeMap<String, ParameterValue> = [
            (names::STEPOVER, STEPOVER),
            (names::FEED, 600.0),
            (names::PLUNGE_FEED, 150.0),
            (names::TOLERANCE, TOLERANCE),
        ]
        .into_iter()
        .chain(extra.iter().copied())
        .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
        .collect();
        if strategy.name() == "rotary_roughing" {
            values
                .entry("stepdown".to_owned())
                .or_insert(ParameterValue::Number(1.0));
        }
        for (k, w) in words {
            values.insert((*k).to_owned(), ParameterValue::Text((*w).to_owned()));
        }
        run(|ctx| {
            let framed = ctx.with_work_frame(openchuck_types::position::WorkFrame::new(zero_x));
            generate(strategy, &input, &values, &framed)
        })
        .unwrap()
    }

    /// What `path` leaves on each group of points, capped at `cap` mm.
    fn left(&self, path: &GeneratedPath, faces: &[Vec<Point3>], cap: f64) -> Vec<Vec<f64>> {
        let rotary = RotaryMapping::of_profile(&machine());
        let bins = Bins::new(poses_along(path, &rotary, 8));
        let outline = Outline::new(&self.profile);
        faces
            .iter()
            .map(|pts| left_on(&outline, &bins, pts, cap))
            .collect()
    }
}

fn worst(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::NEG_INFINITY, f64::max)
}

fn deepest(v: &[f64]) -> f64 {
    v.iter().copied().fold(f64::INFINITY, f64::min)
}

/// Checks the shaft's faces: left at `leave` within the tolerance, never cut
/// into, beyond `corner` of the inside corner of each face (inner radii 6
/// and 7). A sharp-cornered tool kept `leave` off both the floor and the
/// face is `leave` times root 2 from the corner itself, so with stock to
/// leave the band within `leave` of the corner is left out.
fn shaft_faces_left_at(job: &Job, path: &GeneratedPath, leave: f64, corner: f64, label: &str) {
    let faces = shaft_faces(0.1);
    for ((face, left), inner) in faces
        .iter()
        .zip(job.left(path, &faces, 3.0))
        .zip([6.0, 7.0])
    {
        let beyond: Vec<f64> = face
            .iter()
            .zip(&left)
            .filter(|(p, _)| p.y.hypot(p.z) >= inner + corner)
            .map(|(_, l)| *l)
            .collect();
        assert!(!beyond.is_empty());
        let (w, d) = (worst(&beyond), deepest(&left));
        assert!(
            w <= leave + TOLERANCE,
            "{label}, face at r {inner}: {w:.4} mm left"
        );
        assert!(
            d >= leave - TOLERANCE,
            "{label}, face at r {inner}: cut to {d:.4}"
        );
    }
}

#[test]
fn req_op_04_helical_finishing_cleans_the_faces_across_the_axis() {
    // The side of a flat end mill reaches the whole face, so it is left at
    // the stock to leave, within the tolerance (verification plan 4.1).
    // Before decision 0297 the worst was 2.07 mm.
    let job = Job::shaft(ToolShape::FlatEnd);
    for leave in [0.0, 0.3] {
        let path = job.path(&HelicalFinishing, &[(names::STOCK_TO_LEAVE, leave)]);
        let corner = if leave > 0.0 { leave + 0.05 } else { 0.0 };
        shaft_faces_left_at(&job, &path, leave, corner, &format!("leave {leave}"));
    }
}

#[test]
fn req_op_04_helical_finishing_in_rings_cleans_the_faces_in_one_cut() {
    let job = Job::shaft(ToolShape::FlatEnd);
    for leave in [0.0, 0.3] {
        let path = job.path_with(
            &HelicalFinishing,
            &[(names::STOCK_TO_LEAVE, leave)],
            &[(PASS_SHAPE, "rings")],
        );
        let corner = if leave > 0.0 { leave + 0.05 } else { 0.0 };
        shaft_faces_left_at(&job, &path, leave, corner, &format!("rings, leave {leave}"));
        // Each face's turn is a ring among the others, joined by steps, so
        // the whole part is one cut (decision record 0390 item 4). The tool
        // is grown by the stock to leave.
        let r = 0.5 * DIAMETER + leave;
        let clear = 0.1 * TOLERANCE;
        let turns = turns_in_place(&path);
        for face in [10.0 - r - clear, 25.0 + r + clear] {
            assert!(
                turns.iter().any(|x| (x - face).abs() < 1e-5),
                "leave {leave}: no ring at {face}: {turns:?}"
            );
        }
        assert!(turns.windows(2).all(|w| w[0] < w[1]), "{turns:?}");
        let cuts = path
            .group
            .segments
            .windows(2)
            .filter(|w| w[0].kind != MoveKind::Cutting && w[1].kind == MoveKind::Cutting)
            .count();
        assert_eq!(cuts, 1, "leave {leave}: {cuts} separate cuts");
    }
}

#[test]
fn req_op_04_a_ball_end_leaves_only_its_corner_on_a_face() {
    // The ball cannot reach into the corner: within its radius of the inside
    // corner the face keeps a fillet by design. Beyond that its straight side
    // reaches the face. Before decision 0297 the worst was 2.38 mm.
    let job = Job::shaft(ToolShape::BallEnd);
    let path = job.path(&HelicalFinishing, &[]);
    let faces = shaft_faces(0.1);
    let cut = job.left(&path, &faces, 3.0);
    assert!(cut.iter().all(|l| deepest(l) >= -TOLERANCE));
    shaft_faces_left_at(&job, &path, 0.0, 0.5 * DIAMETER + 0.05, "ball end");
}

#[test]
fn req_op_05_simultaneous_rings_clean_the_faces_of_a_stepped_shaft() {
    // Every section of the shaft surrounds the axis, so each face's ring is
    // its turn across the axis (decision records 0297 and 0497), among the
    // other rings in X order, and the faces are left as the spiral leaves
    // them.
    let job = Job::shaft(ToolShape::FlatEnd);
    let path = job.path_with(&SimultaneousFinishing, &[], &[(PASS_SHAPE, "rings")]);
    shaft_faces_left_at(&job, &path, 0.0, 0.0, "simultaneous rings");
    let r = 0.5 * DIAMETER;
    let clear = 0.1 * TOLERANCE;
    let turns = turns_in_place(&path);
    for face in [10.0 - r - clear, 25.0 + r + clear] {
        assert!(
            turns.iter().any(|x| (x - face).abs() < 1e-5),
            "no ring at {face}: {turns:?}"
        );
    }
}

/// Points on the shaft's round surfaces (r 6, 10 and 7), `step` mm apart
/// along X and round, kept `margin` mm from each face across the axis.
fn shaft_rounds(step: f64, margin: f64) -> Vec<Point3> {
    let mut out = Vec::new();
    for (lo, hi, r) in [(0.0, 10.0, 6.0), (10.0, 25.0, 10.0), (25.0, 40.0, 7.0)] {
        let nx = ((hi - lo - 2.0 * margin) / step).ceil() as u32;
        let na = (std::f64::consts::TAU * r / step).ceil() as u32;
        for i in 0..=nx {
            let x = lo + margin + (hi - lo - 2.0 * margin) * f64::from(i) / f64::from(nx);
            for j in 0..na {
                let t = std::f64::consts::TAU * f64::from(j) / f64::from(na);
                out.push(Point3::new(x, r * t.cos(), r * t.sin()));
            }
        }
    }
    out
}

/// Simultaneous finishing on a stepped shaft (OI-1200; decision record 0363
/// item 2): the drop height jumps where the tool's side passes a shoulder,
/// which no halving removes, and the move test read that wall as a cut and
/// refused the job ("would cut 1.9367 mm" with the flat, 1.2066 with the
/// ball). A move along the tool's own axis is a wall move and is kept, so the
/// job generates; nothing is cut into the rounds or the faces (the
/// independent check, as above), and the rounds are finished.
#[test]
fn req_op_05_req_op_12_simultaneous_finishing_crosses_the_shoulders_of_a_stepped_shaft() {
    for shape in [ToolShape::BallEnd, ToolShape::FlatEnd] {
        let flat = shape == ToolShape::FlatEnd;
        let job = Job::shaft(shape.clone());
        let path = job.path(&SimultaneousFinishing, &[]);
        let rounds = shaft_rounds(0.25, 0.5 * DIAMETER + 0.1);
        let faces = shaft_faces(0.1);
        let mut groups = faces.clone();
        groups.push(rounds);
        let left = job.left(&path, &groups, 3.0);
        for (k, l) in left.iter().enumerate() {
            assert!(
                deepest(l) >= -TOLERANCE,
                "{shape:?}, group {k}: cut to {:.4}",
                deepest(l)
            );
        }
        // The rounds: a ball leaves scallops of its stepover between turns
        // (2.2225 mm on a 3.175 mm ball is up to 0.48 mm), a flat end none.
        let cap = if flat { 0.05 } else { 0.5 };
        let w = worst(&left[faces.len()]);
        assert!(w <= cap, "{shape:?}: {w:.4} mm left on the rounds");
    }
}

#[test]
fn req_op_03_continuous_roughing_leaves_the_stock_to_leave_on_the_faces() {
    // Before decision 0297: up to 2.35 mm where 0.3 was asked for.
    let job = Job::shaft(ToolShape::FlatEnd);
    let leave = 0.3;
    let path = job.path(&RotaryRoughing, &[(names::STOCK_TO_LEAVE, leave)]);
    shaft_faces_left_at(&job, &path, leave, leave + 0.05, "roughing");
}

/// The nearest distance along the ray from `origin` along `d` (unit) at which
/// it meets one of `triangles`, beyond a small distance (Moller-Trumbore).
fn ray_hit(triangles: &[[Point3; 3]], origin: Point3, d: Vec3) -> Option<f64> {
    triangles
        .iter()
        .filter_map(|&[a, b, c]| {
            let (e1, e2) = (b - a, c - a);
            let h = d.cross(e2);
            let det = e1.dot(h);
            if det.abs() < 1e-12 {
                return None;
            }
            let s = origin - a;
            let u = s.dot(h) / det;
            if !(0.0..=1.0).contains(&u) {
                return None;
            }
            let q = s.cross(e1);
            let v = d.dot(q) / det;
            if v < 0.0 || u + v > 1.0 {
                return None;
            }
            let t = e2.dot(q) / det;
            (t > 1e-6).then_some(t)
        })
        .reduce(f64::min)
}

/// How a vertical tool's side can meet a face point in 4-axis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// The tool's body beside the point is clear of the part, and some part
    /// lies on the tool's line for a drop to stand on.
    Reached,
    /// The part covers the tool's body beside the point: no vertical tool of
    /// this size touches it.
    Blocked,
    /// The point is in the inside corner where the face meets the surface
    /// under the tool: the part under the tool's section, widened by the
    /// stock to leave, comes within the stock to leave (and the margin)
    /// below the point. A tool kept the stock
    /// to leave off both surfaces is up to root 2 times that from the corner,
    /// by design.
    Corner,
    /// The tool's body is clear, but nothing lies on its whole line: a drop
    /// has nothing to stand on, so no strategy that drops the tool places
    /// it there (the pass is split there, as it always was).
    NothingUnder,
}

/// How a vertical tool of radius `radius` meets the face point `p` (outward
/// normal `sign` along X) with its side, `leave` off the face, in 4-axis.
/// The only tool line whose side meets the face at `p` is the one along the
/// radius through `p`; its body from `p`'s height outwards must be clear of
/// the part, and for a drop to place it some part must lie on its line
/// beyond. Checked by rays from a grid over the tool's section at `p`'s
/// height, outwards and inwards along its axis; independent of the
/// strategies and of the drop-cutter. The tool is taken 0.1 mm larger for
/// the body and 0.1 mm smaller for what it stands on, so a point counts as
/// reached only where it surely is.
fn reach(triangles: &[[Point3; 3]], p: Point3, sign: f64, tool: f64, leave: f64) -> Reach {
    // A margin on the tool's radius either way, so only points the tool
    // surely reaches, or surely does not, are told apart.
    let margin = 0.1;
    let radius = tool + margin;
    let r = p.y.hypot(p.z);
    if r < 1e-9 {
        return Reach::Blocked;
    }
    let d = Vec3::new(0.0, p.y / r, p.z / r);
    let across = Vec3::new(0.0, -d.z, d.y);
    let centre = p.x + sign * (radius + leave);
    let (lo, hi) = (
        p.x.min(p.x + sign * 2.0 * (radius + leave)) + 1e-3,
        p.x.max(p.x + sign * 2.0 * (radius + leave)) - 1e-3,
    );
    // Only the triangles the tool's section can meet along its axis.
    let span = (lo - leave - margin, hi + leave + margin);
    let triangles: Vec<[Point3; 3]> = triangles
        .iter()
        .filter(|t| {
            let (a, b) = t
                .iter()
                .fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
                    (a.min(v.x), b.max(v.x))
                });
            a <= span.1 && b >= span.0
        })
        .copied()
        .collect();
    let triangles = &triangles[..];
    let n = 4;
    let mut under = false;
    let mut floor = f64::INFINITY;
    for i in -n..=n {
        for j in -n..=n {
            let (u, v) = (f64::from(i) / f64::from(n), f64::from(j) / f64::from(n));
            if u * u + v * v > 1.0 {
                continue;
            }
            // Short of the face by a little, so the face itself is not hit.
            let x = (centre + radius * u).clamp(lo, hi);
            let origin = Point3::new(x, p.y, p.z) + across * (radius * v);
            if ray_hit(triangles, origin, d).is_some() {
                return Reach::Blocked;
            }
            // The tool keeps the stock to leave off every surface, so
            // what holds it up may lie that far beyond its side.
            let wide = Point3::new(centre + (radius + leave) * u, p.y, p.z)
                + across * ((radius + leave) * v);
            if (lo - 1e-3..=hi + 1e-3).contains(&wide.x) || leave > 0.0 {
                floor = floor.min(ray_hit(triangles, wide, d * -1.0).unwrap_or(f64::INFINITY));
            }
            // Something to stand on under the tool, shrunk by `margin` so
            // that the tool itself surely meets it.
            let inner = Point3::new(
                (centre + (radius - 2.0 * margin) * u).clamp(lo, hi),
                p.y,
                p.z,
            ) + across * ((radius - 2.0 * margin) * v);
            under = under || ray_hit(triangles, inner, d * -1.0).is_some();
        }
    }
    if leave > 0.0 && floor <= leave + margin {
        Reach::Corner
    } else if under {
        Reach::Reached
    } else {
        Reach::NothingUnder
    }
}

/// The owner's CrankShaft with each helix strategy: every point of its faces
/// across the axis that a vertical tool's side surely reaches in 4-axis
/// ([`reach`]) is left at the
/// stock to leave; the rest (where the plate of the crank covers the face
/// near the axis, or the tool cannot fit beside it) cannot be reached by any
/// helix with this tool and is only counted. `extra` sets the operation's
/// parameters, its stock to leave among them.
fn crankshaft_faces_cleaned(strategy: &dyn Strategy, extra: &[(&str, f64)]) {
    crankshaft_faces_cleaned_with(strategy, extra, &[]);
}

fn crankshaft_faces_cleaned_with(
    strategy: &dyn Strategy,
    extra: &[(&str, f64)],
    words: &[(&str, &str)],
) {
    let leave = extra
        .iter()
        .find(|(k, _)| *k == names::STOCK_TO_LEAVE)
        .map_or(0.0, |(_, v)| *v);
    let mesh = crankshaft();
    let job = Job::crankshaft();
    let faces = mesh_faces(&mesh, 0.4);
    assert_eq!(
        faces.keys().copied().collect::<Vec<_>>(),
        vec![1000, 1500, 2500, 3000],
        "the crankshaft's faces across the axis"
    );
    let radius = 0.5 * DIAMETER;
    let path = job.path_with(strategy, extra, words);
    // How close to the rotary axis the tool's tip comes anywhere: the lowest
    // a cut goes, on the path itself.
    let lowest = path
        .group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting)
        .map(|s| s.end.tip.to_vec().dot(s.end.axis.get()))
        .fold(f64::INFINITY, f64::min);
    eprintln!(
        "{}: the lowest cut is {lowest:.3} mm from the axis",
        strategy.name()
    );
    let points: Vec<Vec<Point3>> = faces
        .values()
        .map(|face| face.iter().map(|(p, _)| *p).collect())
        .collect();
    let lefts = job.left(&path, &points, 1.0);
    for ((key, face), left) in faces.into_iter().zip(lefts) {
        let x = key as f64 / 100.0;
        let near: Vec<[Point3; 3]> = mesh
            .triangles
            .iter()
            .map(|t| t.map(|i| mesh.vertices[i as usize]))
            .filter(|t| {
                let lo = t.iter().map(|v| v.x).fold(f64::INFINITY, f64::min);
                let hi = t.iter().map(|v| v.x).fold(f64::NEG_INFINITY, f64::max);
                lo < x + 2.0 * DIAMETER && hi > x - 2.0 * DIAMETER
            })
            .collect();
        let (mut blocked, mut nothing_under, mut corner, mut below) = (0, 0, 0, 0);
        let (mut worst_reached, mut deepest_cut) = (f64::NEG_INFINITY, f64::INFINITY);
        for ((p, sign), l) in face.iter().zip(&left) {
            deepest_cut = deepest_cut.min(*l);
            // Only the points left over the limit need the reach check.
            if *l <= leave + TOLERANCE {
                worst_reached = worst_reached.max(*l);
                continue;
            }
            // Roughing cuts no lower than its lowest layer: a point nearer
            // the axis is left to finishing (decision record 0033).
            if p.y.hypot(p.z) < lowest {
                below += 1;
                continue;
            }
            match reach(&near, *p, *sign, radius, leave) {
                Reach::Reached => worst_reached = worst_reached.max(*l),
                Reach::Blocked => blocked += 1,
                Reach::Corner => corner += 1,
                Reach::NothingUnder => nothing_under += 1,
            }
        }
        eprintln!(
            "{} face X {x}: {} points, {blocked} blocked, {nothing_under} with nothing under \
             the tool, {corner} in the corner, {below} below the lowest cut, worst where reached {worst_reached:.4}, deepest {deepest_cut:.4}",
            strategy.name(),
            face.len()
        );
        assert!(
            worst_reached <= leave + TOLERANCE,
            "{} face X {x}: {worst_reached:.4} mm left where the tool reaches",
            strategy.name()
        );
        assert!(
            deepest_cut >= leave - TOLERANCE,
            "{} face X {x}: cut to {deepest_cut:.4}",
            strategy.name()
        );
        let out_of_reach = blocked + nothing_under;
        // The part the tool cannot reach is small: the covered corners near
        // the axis (about 9 % of each face here, at radii below 7.5 mm).
        assert!(
            out_of_reach * 6 < face.len(),
            "{} face X {x}: {out_of_reach} of {} points out of reach",
            strategy.name(),
            face.len()
        );
    }
}

#[test]
fn req_op_04_helical_finishing_cleans_the_crankshaft_faces() {
    crankshaft_faces_cleaned(&HelicalFinishing, &[]);
}

#[test]
fn req_op_04_helical_finishing_in_rings_cleans_the_crankshaft_faces() {
    // Rings at constant X reach the faces as the spiral does, with each
    // face's turn among the rings (decision record 0390 item 4).
    crankshaft_faces_cleaned_with(&HelicalFinishing, &[], &[(PASS_SHAPE, "rings")]);
}

#[test]
fn req_op_03_continuous_roughing_cleans_the_crankshaft_faces() {
    // The owner's stock to leave; layers of 3 mm rather than the owner's 1 mm
    // keep the test short, and the turn is cut in every layer either way.
    crankshaft_faces_cleaned(
        &RotaryRoughing,
        &[(names::STOCK_TO_LEAVE, 0.3), ("stepdown", 3.0)],
    );
}

#[test]
fn req_op_05_the_simultaneous_spiral_cleans_the_crankshaft_faces() {
    crankshaft_faces_cleaned(&SimultaneousFinishing, &[]);
}

#[test]
fn req_op_05_the_simultaneous_spiral_in_rings_cleans_the_crankshaft_faces() {
    // Each face's turn is one of the rings (decision record 0497).
    crankshaft_faces_cleaned_with(&SimultaneousFinishing, &[], &[(PASS_SHAPE, "rings")]);
}

/// Runs of cutting moves that turn A by at least a whole turn without moving
/// along the axis: the turns at the faces.
fn turns_in_place(path: &GeneratedPath) -> Vec<f64> {
    let mut out = Vec::new();
    let mut from = path.group.start;
    let (mut x, mut turned) = (f64::NAN, 0.0);
    for s in &path.group.segments {
        let still = s.kind == MoveKind::Cutting && (s.end.tip.x - from.tip.x).abs() < 1e-9;
        if still && (s.end.tip.x - x).abs() < 1e-9 {
            turned += (s.end.a.0 - from.a.0).abs();
        } else {
            if turned >= 359.999 {
                out.push(x);
            }
            (x, turned) = if still {
                (s.end.tip.x, (s.end.a.0 - from.a.0).abs())
            } else {
                (f64::NAN, 0.0)
            };
        }
        from = s.end;
    }
    if turned >= 359.999 {
        out.push(x);
    }
    out
}

#[test]
fn req_op_04_one_turn_at_each_face_where_the_side_touches_it() {
    let job = Job::shaft(ToolShape::FlatEnd);
    let path = job.path(&HelicalFinishing, &[]);
    let r = 0.5 * DIAMETER;
    let turns = turns_in_place(&path);
    assert_eq!(turns.len(), 2, "{turns:?}");
    // The tool's side on the face: a tool radius in front of X 10, behind X 25.
    // A tenth of the tolerance clear of the face, so the side meets it.
    let clear = 0.1 * TOLERANCE;
    assert!((turns[0] - (10.0 - r - clear)).abs() < 1e-5, "{turns:?}");
    assert!((turns[1] - (25.0 + r + clear)).abs() < 1e-5, "{turns:?}");
    // The helix, then each turn as its own cut after it, so the helix is as
    // it was (decision record 0297 item 3).
    let cuts = path
        .group
        .segments
        .windows(2)
        .filter(|w| w[0].kind != MoveKind::Cutting && w[1].kind == MoveKind::Cutting)
        .count();
    assert_eq!(cuts, 3, "{cuts} separate cuts");
}

#[test]
fn req_op_04_a_part_with_no_face_across_the_axis_gets_no_turn() {
    let cone = Cone {
        start_radius: 10.0,
        end_radius: 5.0,
        length: 30.0,
    };
    let job = Job {
        surface: Box::new(MeshSurface::new(&cone.mesh(61, 720)).unwrap()),
        ..Job::shaft(ToolShape::FlatEnd)
    };
    assert!(turns_in_place(&job.path(&HelicalFinishing, &[])).is_empty());
}

#[test]
fn req_nfr_06_req_gc_07_face_turns_are_identical_at_1_2_and_n_threads() {
    let job = Job::shaft(ToolShape::FlatEnd);
    for strategy in [&HelicalFinishing as &dyn Strategy, &RotaryRoughing] {
        let runs = openchuck_testkit::determinism::check(|| {
            format!("{:?}", job.path(strategy, &[]).group).into_bytes()
        })
        .unwrap();
        assert_eq!(runs.len(), 4);
    }
}

/// A plain cylinder of radius 10 from X 0 to X 30 with a short retaining
/// tab on the axis at each end (OP-21): radius 7.25, 0.8 mm long, so each tab
/// stands out from the part's end by less than the tool's radius. The shape
/// of the owner's blisk project at its far end (issue 404), where the turn
/// at the end face lies one tool radius beyond the face, past the tab's end.
const TAB_RADIUS: f64 = 7.25;
const TAB_LENGTH: f64 = 0.8;

fn short_tabs() -> Job {
    let along = openchuck_types::geometry::UnitVec3::new(Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let tab = |x: f64| Solid::cylinder(Point3::new(x, 0.0, 0.0), along, TAB_LENGTH, TAB_RADIUS);
    let model: std::sync::Arc<dyn SurfaceSource> =
        std::sync::Arc::new(MeshSurface::new(&revolve(&[(0.0, 10.0), (30.0, 10.0)], 720)).unwrap());
    Job {
        surface: Box::new(CompositeSurface::new(
            model,
            vec![tab(-TAB_LENGTH).unwrap(), tab(30.0).unwrap()],
        )),
        stock: Box::new(AnalyticStock::Cylinder {
            radius: 11.0,
            x_start: -TAB_LENGTH,
            x_end: 30.0 + TAB_LENGTH,
        }),
        profile: tool(ToolShape::FlatEnd, DIAMETER).profile().unwrap(),
    }
}

/// Points on the part's two end faces outside the tabs, `step` mm apart:
/// from 0.05 mm beyond the tab's radius (the corner the tool's tip stands
/// in on top of the tab) to the part's radius.
fn end_faces(step: f64) -> Vec<Vec<Point3>> {
    let lo = TAB_RADIUS + 0.05;
    [0.0, 30.0]
        .into_iter()
        .map(|x| {
            let nr = ((10.0 - lo) / step).ceil() as u32;
            let mut out = Vec::new();
            for i in 0..=nr {
                let r = lo + (10.0 - lo) * f64::from(i) / f64::from(nr);
                let na = (std::f64::consts::TAU * r / step).ceil() as u32;
                for j in 0..na {
                    let t = std::f64::consts::TAU * f64::from(j) / f64::from(na);
                    out.push(Point3::new(x, r * t.cos(), r * t.sin()));
                }
            }
            out
        })
        .collect()
}

/// Points on each tab's round side and outer end, `step` mm apart.
fn tab_surfaces(step: f64) -> Vec<Point3> {
    let mut out = Vec::new();
    let na = (std::f64::consts::TAU * TAB_RADIUS / step).ceil() as u32;
    for (x0, outer) in [(-TAB_LENGTH, -TAB_LENGTH), (30.0, 30.0 + TAB_LENGTH)] {
        let nx = (TAB_LENGTH / step).ceil() as u32;
        for i in 0..=nx {
            let x = x0 + TAB_LENGTH * f64::from(i) / f64::from(nx);
            for j in 0..na {
                let t = std::f64::consts::TAU * f64::from(j) / f64::from(na);
                out.push(Point3::new(x, TAB_RADIUS * t.cos(), TAB_RADIUS * t.sin()));
            }
        }
        let nr = (TAB_RADIUS / step).ceil() as u32;
        for i in 0..nr {
            let r = TAB_RADIUS * f64::from(i) / f64::from(nr);
            let na = ((std::f64::consts::TAU * r / step).ceil() as u32).max(1);
            for j in 0..na {
                let t = std::f64::consts::TAU * f64::from(j) / f64::from(na);
                out.push(Point3::new(outer, r * t.cos(), r * t.sin()));
            }
        }
    }
    out
}

/// Each end face of the part beside a short tab is left at the stock to
/// leave within the tolerance, never cut into, and the tabs are never cut
/// (issue 404).
fn end_faces_beside_short_tabs_cleaned(strategy: &dyn Strategy) {
    let job = short_tabs();
    let path = job.path(strategy, &[]);
    let faces = end_faces(0.1);
    for (face, left) in faces.iter().zip(job.left(&path, &faces, 3.0)) {
        let (w, d) = (worst(&left), deepest(&left));
        let x = face[0].x;
        assert!(
            w <= TOLERANCE,
            "{} end face X {x}: {w:.4} mm left",
            strategy.name()
        );
        assert!(
            d >= -TOLERANCE,
            "{} end face X {x}: cut to {d:.4}",
            strategy.name()
        );
    }
    let tabs = tab_surfaces(0.1);
    let cut = deepest(&job.left(&path, &[tabs], 3.0)[0]);
    assert!(
        cut >= -TOLERANCE,
        "{}: a tab is cut into by {cut:.4} mm",
        strategy.name()
    );
}

#[test]
fn req_op_04_req_op_21_helical_finishing_faces_the_ends_beside_a_short_tab() {
    // Before the fix the turn at each end face, one tool radius beyond it,
    // lay past the tab's end, outside the range searched, and the face kept
    // what roughing left (0.43 mm mean on the owner's blisk project).
    end_faces_beside_short_tabs_cleaned(&HelicalFinishing);
}

#[test]
fn req_op_05_req_op_21_the_simultaneous_spiral_faces_the_ends_beside_a_short_tab() {
    end_faces_beside_short_tabs_cleaned(&SimultaneousFinishing);
}

#[test]
fn req_op_12_req_op_21_with_the_check_on_a_turn_move_not_shown_is_left_out_and_listed() {
    // The same turns, where the check cannot show any of their moves within
    // the tolerance: each move is halved at the turn's own middle point a
    // bounded number of times and then left out, and its place listed, at
    // the end face it would have cut. No move beyond the tabs' ends is cut
    // (the owner's answer Q-1057-F1B B).
    let job = short_tabs();
    let range = (-TAB_LENGTH, 30.0 + TAB_LENGTH);
    let surface = GapsBeyond {
        inner: job.surface.as_ref(),
        range,
        beyond: std::sync::atomic::AtomicUsize::new(0),
        unproven: true,
    };
    let tag = tags();
    let input = input_for(&surface, job.stock.as_ref(), &job.profile, &tag);
    let mut values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, STEPOVER),
        (names::FEED, 600.0),
        (names::PLUNGE_FEED, 150.0),
        (names::TOLERANCE, TOLERANCE),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    values.insert(
        openchuck_path::simultaneous::parameter::THOROUGH_CHECK.to_owned(),
        ParameterValue::Flag(true),
    );
    let path = run(|ctx| generate(&SimultaneousFinishing, &input, &values, ctx)).unwrap();
    let beyond = |x: f64| x < range.0 - 1e-6 || x > range.1 + 1e-6;
    let cut_beyond = path
        .group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting && beyond(s.end.tip.x))
        .count();
    assert_eq!(cut_beyond, 0);
    assert!(
        path.unreached.iter().any(|u| {
            matches!(
                u.reason,
                openchuck_path::UnreachedReason::WouldGouge { found: false, .. }
            ) && [0.0, 30.0]
                .iter()
                .any(|face| u.x.0 <= face + 1.0 && u.x.1 >= face - 1.0)
        }),
        "{:?}",
        path.unreached
    );
    // Halving stops after a bounded number of tries on each pass.
    let asked = surface.beyond.load(std::sync::atomic::Ordering::Relaxed);
    assert!(asked < 20_000, "{asked} checks beyond the tabs");
}

/// A surface that answers as `inner` does and counts the gap queries asked
/// of it with the tool's tip beyond the X range `range`. With `unproven`,
/// it answers each of those with no real value, as a gap the search could
/// not show within the tolerance.
#[derive(Debug)]
struct GapsBeyond<'a> {
    inner: &'a dyn SurfaceSource,
    range: (f64, f64),
    beyond: std::sync::atomic::AtomicUsize,
    unproven: bool,
}

impl SurfaceSource for GapsBeyond<'_> {
    fn bounds(&self) -> openchuck_types::geometry::Aabb {
        self.inner.bounds()
    }
    fn project(&self, point: Point3) -> Option<openchuck_path::SurfacePoint> {
        self.inner.project(point)
    }
    fn distance(&self, point: Point3) -> Option<f64> {
        self.inner.distance(point)
    }
    fn within(&self, point: Point3, max_distance: f64) -> bool {
        self.inner.within(point, max_distance)
    }
    fn cast_ray(
        &self,
        origin: Point3,
        direction: openchuck_types::geometry::UnitVec3,
        max_distance: f64,
    ) -> Option<openchuck_path::RayHit> {
        self.inner.cast_ray(origin, direction, max_distance)
    }
    fn tessellation(&self) -> &TriangleMesh {
        self.inner.tessellation()
    }
    fn drop_tool(
        &self,
        profile: &RevolvedProfile,
        line: &openchuck_path::ToolLine,
    ) -> Option<openchuck_path::Contact> {
        self.inner.drop_tool(profile, line)
    }
    fn drop_tool_above(
        &self,
        profile: &RevolvedProfile,
        line: &openchuck_path::ToolLine,
        at_least: f64,
    ) -> Option<openchuck_path::Contact> {
        self.inner.drop_tool_above(profile, line, at_least)
    }
    fn drop_accuracy(&self) -> f64 {
        self.inner.drop_accuracy()
    }
    fn tool_gap(
        &self,
        profile: &RevolvedProfile,
        line: &openchuck_path::ToolLine,
        query: &openchuck_path::GapQuery,
    ) -> Option<openchuck_path::ToolGap> {
        let x = line.origin.x;
        if x < self.range.0 || x > self.range.1 {
            self.beyond
                .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            if self.unproven {
                return Some(openchuck_path::ToolGap {
                    lower: -query.limit,
                    upper: f64::INFINITY,
                    at: line.origin,
                    normal: None,
                });
            }
        }
        self.inner.tool_gap(profile, line, query)
    }
    fn gap_triangles(&self, limit: f64) -> Option<openchuck_path::GapTriangles> {
        // Forged answers are not geometry a proof can use: with them, the
        // moves are checked by the sampled check.
        if self.unproven {
            None
        } else {
            self.inner.gap_triangles(limit)
        }
    }
    fn tool_gap_accuracy(&self) -> f64 {
        self.inner.tool_gap_accuracy()
    }
    fn drop_on_part(
        &self,
        profile: &RevolvedProfile,
        line: &openchuck_path::ToolLine,
    ) -> Option<openchuck_path::Contact> {
        self.inner.drop_on_part(profile, line)
    }
}

#[test]
fn req_op_12_req_op_21_with_the_check_on_the_turn_beside_a_short_tab_is_checked() {
    // The turn at each end face beside a short tab lies a tool radius
    // beyond the face, past the tab's end: outside the range the drive's
    // zones cover, where the drive finds no surface. With the Thorough gouge
    // check on it is still helical finishing's turn, which drops the tool
    // onto the end face, and each of its moves is checked as every other
    // move is: before, nothing checked them (the review of 2 Dec 2026 on
    // `c7fa6a09`; the owner's answer Q-1057-F1B B). The end faces are still
    // cleaned and the tabs not cut.
    let job = short_tabs();
    let surface = GapsBeyond {
        inner: job.surface.as_ref(),
        range: (-TAB_LENGTH, 30.0 + TAB_LENGTH),
        beyond: std::sync::atomic::AtomicUsize::new(0),
        unproven: false,
    };
    let tag = tags();
    let input = input_for(&surface, job.stock.as_ref(), &job.profile, &tag);
    let mut values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, STEPOVER),
        (names::FEED, 600.0),
        (names::PLUNGE_FEED, 150.0),
        (names::TOLERANCE, TOLERANCE),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    values.insert(
        openchuck_path::simultaneous::parameter::THOROUGH_CHECK.to_owned(),
        ParameterValue::Flag(true),
    );
    let path = run(|ctx| generate(&SimultaneousFinishing, &input, &values, ctx)).unwrap();
    // The proof asks the surface nothing, so the moves are shown checked by
    // the result: the end faces are cleaned and the tabs are not cut.
    let faces = end_faces(0.1);
    for (face, left) in faces.iter().zip(job.left(&path, &faces, 3.0)) {
        let (w, d) = (worst(&left), deepest(&left));
        let x = face[0].x;
        assert!(w <= TOLERANCE, "end face X {x}: {w:.4} mm left");
        assert!(d >= -TOLERANCE, "end face X {x}: cut to {d:.4}");
    }
    let cut = deepest(&job.left(&path, &[tab_surfaces(0.1)], 3.0)[0]);
    assert!(cut >= -TOLERANCE, "a tab is cut into by {cut:.4} mm");
}

#[test]
fn req_op_09_req_op_21_rest_machining_faces_the_ends_beside_a_short_tab() {
    // Rest machining is helical finishing where material is left, so it
    // turns at the faces as helical finishing does (decision record 0297).
    end_faces_beside_short_tabs_cleaned(&RestMachining);
}

#[test]
fn req_op_04_req_op_21_axial_finishing_faces_the_ends_beside_a_short_tab() {
    // Its passes run along X over the target's own length, so the tool never
    // got down beside an end face whose tab is shorter than its radius: a
    // whole turn at each such end face, as the helix strategies make
    // (decision record 0343).
    end_faces_beside_short_tabs_cleaned(&AxialFinishing);
}

#[test]
fn req_op_04_req_op_21_indexed_finishing_faces_the_ends_beside_a_short_tab() {
    // Indexed finishing holds A at each position (default four, A 0, 90, 180
    // and 270) and cuts one pass along X there, so it reaches the end faces
    // only along those lines: points across the face from the tab to the
    // part's radius, within 0.15 mm of each line (the round side of the tool
    // stands back from the face by r - sqrt(r^2 - v^2) at v off the line, so
    // within the tolerance only for v up to sqrt(2 r tol), 0.178 mm). Its
    // passes now run on past each end of the target by the tool's radius, so
    // the tool goes down beside the face onto the tab (decision record 0343).
    let job = short_tabs();
    let path = job.path(&IndexedFinishing, &[]);
    let rotary = RotaryMapping::of_profile(&machine());
    // Each A only once: the tool is fixed while it cuts, and no extra
    // cutting angle is added (owner's choice for indexed finishing).
    let mut angles: Vec<i64> = poses_along(&path, &rotary, 1)
        .iter()
        .map(|p| (p.axis.z.atan2(p.axis.y).to_degrees() * 1000.0).round() as i64)
        .collect();
    angles.sort_unstable();
    angles.dedup();
    assert_eq!(angles.len(), 4, "{angles:?}");
    let across = 0.15;
    let lo = TAB_RADIUS + 0.05;
    let faces: Vec<Vec<Point3>> = [0.0, 30.0]
        .into_iter()
        .map(|x| {
            let mut out = Vec::new();
            for &a in &angles {
                let t = (a as f64 / 1000.0).to_radians();
                let (d, n) = (
                    Vec3::new(0.0, t.cos(), t.sin()),
                    Vec3::new(0.0, -t.sin(), t.cos()),
                );
                for i in 0..=20 {
                    let r = lo + (10.0 - lo) * f64::from(i) / 20.0;
                    for j in -4..=4 {
                        let v = across * f64::from(j) / 4.0;
                        out.push(Point3::new(x, 0.0, 0.0) + d * r + n * v);
                    }
                }
            }
            out
        })
        .collect();
    for (face, left) in faces.iter().zip(job.left(&path, &faces, 3.0)) {
        let (w, d) = (worst(&left), deepest(&left));
        assert!(w <= TOLERANCE, "end face X {}: {w:.4} mm left", face[0].x);
        assert!(d >= -TOLERANCE, "end face X {}: cut to {d:.4}", face[0].x);
    }
    let cut = deepest(&job.left(&path, &[tab_surfaces(0.1)], 3.0)[0]);
    assert!(cut >= -TOLERANCE, "a tab is cut into by {cut:.4} mm");
    // A note says the passes ran on past both ends of the part. It is
    // information, on the owner's answer (decision 0536 step 2, Q-A; P48).
    assert!(
        path.notices
            .iter()
            .any(|n| !n.is_warning() && n.text.contains("past both ends")),
        "{:?}",
        path.notices
    );
}

#[test]
fn req_op_09_req_ui_12_rest_machining_with_a_tool_that_is_not_convex_warns_of_the_walls() {
    // A concave custom profile: rest machining places no rings at walls and
    // does not check what the tool cannot reach, so uncut areas go
    // unreported, which the user must see (decision record 0536 step 2).
    let concave = tool(
        ToolShape::Custom {
            profile: ToolProfile {
                segments: vec![
                    ProfileSegment::Line {
                        to: ProfilePoint::new(1.0, 0.0),
                    },
                    ProfileSegment::Arc {
                        to: ProfilePoint::new(1.5875, 0.5875),
                        centre: ProfilePoint::new(1.5875, 0.0),
                    },
                ],
            },
        },
        DIAMETER,
    );
    let job = Job {
        profile: concave.profile().unwrap(),
        ..Job::shaft(ToolShape::FlatEnd)
    };
    let path = job.path(&RestMachining, &[]);
    let text = "this tool's profile is not convex, so rest machining places no rings at walls \
                and does not check what the tool cannot reach";
    assert!(
        path.warnings().iter().any(|w| w.text == text),
        "{:?}",
        path.notices
    );
}

#[test]
fn req_nfr_06_req_gc_07_end_faces_beside_a_short_tab_are_identical_at_1_2_and_n_threads() {
    // Axial and indexed finishing, whose end-face handling is new here; the
    // helix strategies share the face search the test above checks.
    let job = short_tabs();
    for strategy in [&AxialFinishing as &dyn Strategy, &IndexedFinishing] {
        let runs = openchuck_testkit::determinism::check(|| {
            let path = job.path(strategy, &[]);
            format!("{:?}{:?}", path.group, path.notices).into_bytes()
        })
        .unwrap();
        assert_eq!(runs.len(), 4, "{}", strategy.name());
    }
}

#[test]
fn req_set_09_req_op_04_a_face_the_held_region_keeps_the_tool_from_is_named() {
    // A held region at the far end whose keep-out (widened by the tool)
    // covers the X where the tool would turn at the part's end face: no turn
    // there, as before (decision record 0297 item 2), and the note now says
    // which face is left and why (decision record 0343).
    let job = short_tabs();
    let tag = tags();
    let keep_out = [(30.5, 40.0)];
    let input = StrategyInput {
        keep_out: &keep_out,
        ..input_for(job.surface.as_ref(), job.stock.as_ref(), &job.profile, &tag)
    };
    let values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, STEPOVER),
        (names::FEED, 600.0),
        (names::PLUNGE_FEED, 150.0),
        (names::TOLERANCE, TOLERANCE),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    let path = run(|ctx| generate(&HelicalFinishing, &input, &values, ctx)).unwrap();
    let turns = turns_in_place(&path);
    assert!(turns.iter().all(|&x| x < 30.0), "{turns:?}");
    assert!(
        path.notices.iter().any(|n| n.is_warning()
            && n.text.contains("X 31.589")
            && n.text.contains("gripped length")),
        "{:?}",
        path.notices
    );
}

/// A plain tenon of radius 7 from X 0 to X 10, then a collar of radius 8 to
/// X 20: the start of the tutorial's baluster. The setup holds it in a chuck
/// from X -1 to X 7 on round stock of radius 12, so the target (decision
/// record 0035) is the model joined to that held cylinder, whose end face at
/// X 7 stands 5 mm above the tenon.
fn held_tenon(shape: ToolShape) -> (Job, [(f64, f64); 1]) {
    let along = openchuck_types::geometry::UnitVec3::new(Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let held = Solid::cylinder(Point3::new(-1.0, 0.0, 0.0), along, 8.0, 12.0).unwrap();
    let model: std::sync::Arc<dyn SurfaceSource> = std::sync::Arc::new(
        MeshSurface::new(&revolve(
            &[(0.0, 7.0), (10.0, 7.0), (10.0, 8.0), (20.0, 8.0)],
            720,
        ))
        .unwrap(),
    );
    let job = Job {
        surface: Box::new(CompositeSurface::new(model, vec![held])),
        stock: Box::new(AnalyticStock::Cylinder {
            radius: 12.0,
            x_start: -1.0,
            x_end: 21.0,
        }),
        profile: tool(shape, DIAMETER).profile().unwrap(),
    };
    // The held region widened by the tool's radius and the 0.5 mm the
    // application adds (decision record 0161).
    let reach = 0.5 * DIAMETER + 0.5;
    (job, [(-1.0 - reach, 7.0 + reach)])
}

#[test]
fn req_set_09_req_op_04_the_held_regions_own_end_is_not_named_as_a_shoulder() {
    // Issue #765: the held cylinder's end face at X 7 is part of the target,
    // so the face search finds it, inside the keep-out. It is the held
    // region, never cut by design (SET-09), not a face of the part that the
    // keep-out stops the tool from reaching (decision record 0343 item 6):
    // it gets no warning. What the keep-out leaves beside the grip is said by
    // the held region's own note, information since the owner's answer to
    // #774 (decision record 0161 item 3).
    for shape in [ToolShape::BallEnd, ToolShape::FlatEnd] {
        let (job, keep_out) = held_tenon(shape.clone());
        let tag = tags();
        let input = StrategyInput {
            keep_out: &keep_out,
            ..input_for(job.surface.as_ref(), job.stock.as_ref(), &job.profile, &tag)
        };
        let values: BTreeMap<String, ParameterValue> = [
            (names::STEPOVER, 0.45),
            (names::FEED, 600.0),
            (names::PLUNGE_FEED, 150.0),
            (names::TOLERANCE, TOLERANCE),
        ]
        .into_iter()
        .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
        .collect();
        let path = run(|ctx| generate(&HelicalFinishing, &input, &values, ctx)).unwrap();
        let said = warnings(&path);
        assert!(
            !said.contains("does not turn at"),
            "{shape:?}: the held region's own end is named as a shoulder:\n{said}"
        );
        let noted: Vec<_> = path.notices.iter().map(|n| n.text.clone()).collect();
        assert!(
            noted
                .iter()
                .any(|n| n.starts_with("No part of the tool comes within 0.500 mm of")),
            "{shape:?}: the held region's note is missing:\n{noted:#?}"
        );
    }
}

// ---- free ends (decision record 0344) -------------------------------------

/// Stock that earlier operations left: a cylinder of radius 10.3 from X -5
/// to X 30, standing for what roughing to 0.3 mm leaves on a radius 10
/// part whose start end has 5 mm of bar past it and nothing holding it.
#[derive(Debug)]
struct Carried(AnalyticStock);

impl StockModel for Carried {
    fn contains(&self, point: Point3) -> bool {
        self.0.contains(point)
    }
    fn ray_entry(
        &self,
        origin: Point3,
        direction: openchuck_types::geometry::UnitVec3,
        max_distance: f64,
    ) -> Option<f64> {
        self.0.ray_entry(origin, direction, max_distance)
    }
    fn max_radius(&self) -> Option<f64> {
        self.0.max_radius()
    }
    fn x_extent(&self) -> Option<(f64, f64)> {
        self.0.x_extent()
    }
    // The wrapped stock's exact answer over the tool's disc (decision record
    // 0509), as the application's wrapper passes it on.
    fn top_over_disc(
        &self,
        centre: Point3,
        axis: openchuck_types::geometry::UnitVec3,
        radius: f64,
    ) -> Option<f64> {
        self.0.top_over_disc(centre, axis, radius)
    }
    fn left_by_earlier_operations(&self) -> bool {
        true
    }
}

/// A radius 10 cylinder from X 0 to X 30. Its start end is free: nothing of
/// the target lies past it, while the stock carries on to X -5. Its far end
/// is the stock's end.
fn free_end(carried: bool, flute: f64) -> Job {
    let bar = AnalyticStock::Cylinder {
        radius: 10.3,
        x_start: -5.0,
        x_end: 30.0,
    };
    let mut cutter = tool(ToolShape::FlatEnd, DIAMETER);
    cutter.flute_length = Millimetres(flute);
    Job {
        surface: Box::new(MeshSurface::new(&revolve(&[(0.0, 10.0), (30.0, 10.0)], 720)).unwrap()),
        stock: if carried {
            Box::new(Carried(bar))
        } else {
            Box::new(bar)
        },
        profile: cutter.profile().unwrap(),
    }
}

/// Points on the free end face (X 0, outward normal -X), `step` mm apart,
/// from the axis to the part's radius.
fn free_face(step: f64) -> Vec<Point3> {
    let mut out = vec![Point3::new(0.0, 0.0, 0.0)];
    let nr = (10.0 / step).ceil() as u32;
    for i in 1..=nr {
        let r = 10.0 * f64::from(i) / f64::from(nr);
        let na = (std::f64::consts::TAU * r / step).ceil() as u32;
        for j in 0..na {
            let t = std::f64::consts::TAU * f64::from(j) / f64::from(na);
            out.push(Point3::new(0.0, r * t.cos(), r * t.sin()));
        }
    }
    out
}

fn messages(path: &GeneratedPath) -> String {
    path.notices
        .iter()
        .map(|n| n.text.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

/// The warnings of `path`, one a line.
fn warnings(path: &GeneratedPath) -> String {
    path.warnings()
        .iter()
        .map(|n| n.text.clone())
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn req_op_04_req_op_09_a_free_end_is_faced_in_layers_down_to_the_axis() {
    // Decision record 0344: with Face free ends on (the default), a Stepdown
    // and stock left by earlier operations, the tool goes down beside the
    // free end face in layers of the Stepdown to the axis, a whole turn each,
    // so the face keeps only the stock to leave; the part is never cut into.
    let job = free_end(true, 12.0);
    for strategy in [
        &HelicalFinishing as &dyn Strategy,
        &AxialFinishing,
        &RestMachining,
    ] {
        let path = job.path(strategy, &[("stepdown", 2.0)]);
        let left = &job.left(&path, &[free_face(0.1)], 3.0)[0];
        let (w, d) = (worst(left), deepest(left));
        assert!(w <= TOLERANCE, "{}: {w:.4} mm left", strategy.name());
        assert!(d >= -TOLERANCE, "{}: cut to {d:.4}", strategy.name());
        // Layers at whole Stepdowns above the axis, from the first below the
        // stock's top (10.3): 10, 8, 6, 4, 2 and 0, at X -1.5885.
        let x = -(0.5 * DIAMETER) - 0.1 * TOLERANCE;
        let turns: Vec<f64> = turns_in_place(&path)
            .into_iter()
            .filter(|t| (t - x).abs() < 1e-6)
            .collect();
        assert_eq!(turns.len(), 6, "{}: {turns:?}", strategy.name());
        // The warning names the face and the depth, and says what can happen
        // to the stock past the ring (owner's choice, OI-1390).
        let text = messages(&path);
        assert!(
            text.contains("X 0.000")
                && text.contains("down to the rotary axis")
                && text.contains("cut free")
                && text.contains("check the stock and the workholding"),
            "{}: {text}",
            strategy.name()
        );
    }
}

#[test]
fn req_op_13_req_op_09_a_free_end_turn_on_the_axis_never_reads_as_a_feed_of_zero() {
    // Issue #510: rest machining's free-end layer on the rotary axis (and
    // helical finishing's) turns A with the contact point at the axis, which
    // barely moves it, and each such move said "the contact feed is 0.0
    // mm/min". Since decision 0536 step 2 (issue #600) such a move is told
    // as a turn at the rotary axis, timed by the rotary axis's limit, and
    // never as a feed of zero; every fed move keeps a positive feed, so no
    // F0 can be written.
    let job = free_end(true, 12.0);
    for strategy in [
        &HelicalFinishing as &dyn Strategy,
        &AxialFinishing,
        &RestMachining,
    ] {
        let path = job.path(strategy, &[("stepdown", 2.0)]);
        let text = messages(&path);
        assert!(!text.contains(" 0.0 mm/min"), "{}: {text}", strategy.name());
        let axis: Vec<_> = path
            .notices
            .iter()
            .filter(|n| n.topic.as_deref() == Some(openchuck_path::topic::ROTARY_AXIS))
            .collect();
        assert!(!axis.is_empty(), "{}: {text}", strategy.name());
        assert!(
            axis.iter().all(|n| !n.is_warning()
                && n.text
                    .contains("A turns with the contact point at the rotary axis")),
            "{}: {axis:?}",
            strategy.name()
        );
        for s in &path.group.segments {
            if let Some(f) = s.contact_feed {
                assert!(f.0 > 0.0, "{}: {s:?}", strategy.name());
            }
            assert!(s.duration.0 > 0.0, "{}: {s:?}", strategy.name());
        }
    }
}

#[test]
fn req_ui_12_a_free_end_in_one_layer_says_one_layer() {
    // Decision record 0644: OWNERCHECKS2 read "goes down beside it in 1
    // layers of 1 mm". A Stepdown deeper than the stock's top (10.3) faces
    // the end in one layer, on the axis, and the note says so in the
    // singular; six layers stay plural.
    let job = free_end(true, 12.0);
    let one = messages(&job.path(&HelicalFinishing, &[("stepdown", 11.0)]));
    assert!(
        one.contains("goes down beside it in 1 layer of 11 mm to the rotary axis"),
        "{one}"
    );
    let six = messages(&job.path(&HelicalFinishing, &[("stepdown", 2.0)]));
    assert!(six.contains("in 6 layers of 2 mm"), "{six}");
}

#[test]
fn req_nfr_12_req_tl_05_a_free_end_with_no_stepdown_is_left_and_said() {
    // No Stepdown on the operation and none from the tool's cutting data: the
    // free end is not faced, the rest is made, and the operation says why in
    // the Required wording (decision record 0344, C1 and C2).
    let job = free_end(true, 12.0);
    let path = job.path(&HelicalFinishing, &[]);
    let x = -(0.5 * DIAMETER) - 0.1 * TOLERANCE;
    assert!(turns_in_place(&path).iter().all(|t| (t - x).abs() > 1e-6));
    let text = messages(&path);
    assert!(
        text.contains("X 0.000")
            && text.contains(
                "Set Stepdown to the depth of each layer, or add cutting data for \
                 this tool and material in the tool library and then choose Update \
                 from library in the operation's tool section: the project keeps its \
                 own copy of the tool, so a change in the library reaches it only then."
            ),
        "{text}"
    );
}

#[test]
fn req_nfr_12_a_free_end_on_the_setups_own_stock_is_faced_and_said() {
    // With no earlier operation in the setup (a finish-only setup) the
    // setup's own stock is what is on the machine: the free end is faced
    // from it, and a note says so and that the real blank must match it
    // (decision record 0344, OI-1394).
    let job = free_end(false, 12.0);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let x = -(0.5 * DIAMETER) - 0.1 * TOLERANCE;
    let turns = turns_in_place(&path)
        .into_iter()
        .filter(|t| (t - x).abs() < 1e-6)
        .count();
    assert_eq!(turns, 6);
    // On the owner's answer to Q-C (decision 0536 step 2; P50): how the end
    // is faced is information, and that the real blank must match the
    // setup's own stock is a warning of its own.
    let note = path
        .notices
        .iter()
        .find(|n| n.text.contains("X 0.000 has nothing beyond it"))
        .unwrap_or_else(|| panic!("{:?}", path.notices));
    assert!(!note.is_warning(), "{note:?}");
    assert!(!note.text.contains("the real blank"), "{}", note.text);
    let text = warnings(&path);
    assert!(
        text.contains("X 0.000")
            && text.contains("the setup's own stock")
            && text.contains("the real blank must match it"),
        "{text}"
    );
}

/// The free-end warnings of a path (decision record 0531).
fn free_end_warnings(path: &GeneratedPath) -> Vec<String> {
    path.warnings()
        .into_iter()
        .filter(|w| {
            w.setting.as_deref() == Some("face_free_ends") && w.text.contains("mm of flute")
        })
        // The sentence, so the topic is read too (decision record 0536
        // section 3).
        .map(openchuck_path::Notice::sentence)
        .collect()
}

#[test]
fn req_nfr_07_req_nfr_12_a_free_end_deeper_than_the_flutes_is_warned_and_not_faced() {
    // Decision record 0531 (amends 0344 item 7): the face is 10.3 mm deep; a
    // tool with 8 mm of flute cannot face it, so that end is skipped with a
    // warning and the rest of the path is made, for every strategy that
    // faces free ends.
    let job = free_end(true, 8.0);
    let x = -(0.5 * DIAMETER) - 0.1 * TOLERANCE;
    for strategy in [
        &HelicalFinishing as &dyn Strategy,
        &AxialFinishing,
        &RestMachining,
    ] {
        let path = job.path(strategy, &[("stepdown", 2.0)]);
        assert!(!path.group.segments.is_empty(), "{}", strategy.name());
        // No ring is cut at that end.
        assert!(
            turns_in_place(&path).iter().all(|t| (t - x).abs() > 1e-6),
            "{}: a ring was cut",
            strategy.name()
        );
        let warnings = free_end_warnings(&path);
        assert_eq!(warnings.len(), 1, "{}: {warnings:?}", strategy.name());
        let text = &warnings[0];
        assert!(
            text.starts_with("Flute length: ")
                && text.contains("X 0.000")
                && text.contains("not faced")
                && text.contains("10.300 mm deep")
                && !text.contains("up to")
                && text.contains("8.000 mm of flute")
                && text.contains("longer flutes")
                && text.contains("Facing operation")
                && text.contains("turn off Face free ends")
                && text.contains("Check the path before you run it")
                && !text.to_lowercase().contains("safe"),
            "{}: {text}",
            strategy.name()
        );
        // Also one of its notes, and needing no acknowledgement.
        assert!(messages(&path).contains("not faced"), "{}", strategy.name());
        assert!(
            path.warnings()
                .into_iter()
                .all(|w| !w.acknowledgement.is_some())
        );
    }
}

#[test]
fn req_gc_07_a_free_end_within_the_flutes_has_no_free_end_warning() {
    // Within the flutes the end is faced as before and says nothing of depth.
    let job = free_end(true, 12.0);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    assert!(free_end_warnings(&path).is_empty());
}

#[test]
fn req_nfr_07_req_tl_04_a_free_end_flush_with_the_flutes_on_round_stock_is_faced() {
    // Decision record 0509: round stock on the axis stands 10.3 mm above
    // the axis at every A, so a tool with exactly 10.3 mm of flute faces
    // the free end down to the axis; the turn is measured exactly, not
    // refused as a bound, and quickly.
    // "Quickly" is held as a bound on the stock's readings, not a time (the
    // owner's answer to the timing question, issue #666): each step of the
    // path may take at most `READINGS_PER_STEP`, as in the flute tests.
    let mut job = free_end(false, 10.3);
    let readings = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(0));
    job.stock = Box::new(CountedStock {
        inner: job.stock,
        readings: std::sync::Arc::clone(&readings),
    });
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let (readings, steps) = (
        readings.load(std::sync::atomic::Ordering::Relaxed),
        path_steps(&path),
    );
    eprintln!("free end flush: {readings} readings over {steps} steps");
    assert!(
        readings <= READINGS_PER_STEP * steps.max(1),
        "{readings} readings over {steps} steps, past {READINGS_PER_STEP} a step"
    );
    let x = -(0.5 * DIAMETER) - 0.1 * TOLERANCE;
    let turns = turns_in_place(&path)
        .into_iter()
        .filter(|t| (t - x).abs() < 1e-6)
        .count();
    assert_eq!(turns, 6);
}

/// The budget of stock readings of one step of the flute check
/// (`openchuck_path::flutes`, `STEP_BUDGET`, decision record 0509), and the
/// most a step may take in the bounded-work tests: one budget of halvings
/// plus the readings at the step's own places (as in `tests/flutes.rs`).
const READINGS_PER_STEP: u64 = 2 * 256;

/// A stock model that counts every reading of the stock it holds (issue #666).
#[derive(Debug)]
struct CountedStock {
    inner: Box<dyn StockModel>,
    readings: std::sync::Arc<std::sync::atomic::AtomicU64>,
}

impl CountedStock {
    fn count(&self) {
        self.readings
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }
}

impl StockModel for CountedStock {
    fn contains(&self, point: Point3) -> bool {
        self.count();
        self.inner.contains(point)
    }
    fn ray_entry(
        &self,
        origin: Point3,
        direction: openchuck_types::geometry::UnitVec3,
        max_distance: f64,
    ) -> Option<f64> {
        self.count();
        self.inner.ray_entry(origin, direction, max_distance)
    }
    fn max_radius(&self) -> Option<f64> {
        self.inner.max_radius()
    }
    fn x_extent(&self) -> Option<(f64, f64)> {
        self.inner.x_extent()
    }
    fn left_by_earlier_operations(&self) -> bool {
        self.inner.left_by_earlier_operations()
    }
    fn describe(&self) -> Option<String> {
        self.inner.describe()
    }
    fn top_over_disc(
        &self,
        centre: Point3,
        axis: openchuck_types::geometry::UnitVec3,
        radius: f64,
    ) -> Option<f64> {
        self.count();
        self.inner.top_over_disc(centre, axis, radius)
    }
    fn turns_unchanged(&self) -> bool {
        self.inner.turns_unchanged()
    }
}

/// The steps of `path`'s moves as the flute check cuts them: enough that A
/// turns at most 0.5 degree and the tip moves at most 0.5 mm, at least one.
fn path_steps(path: &GeneratedPath) -> u64 {
    let mut from = path.group.start;
    let mut steps = 0;
    for s in &path.group.segments {
        let length = s.end.tip.distance(from.tip);
        let turn = (s.end.a.0 - from.a.0).abs();
        steps += ((turn / 0.5).max(length / 0.5).ceil() as u64).clamp(1, 10_000);
        from = s.end;
    }
    steps
}

/// Stock left by earlier operations with no exact answer over the tool's
/// disc (the simulation's cells): the flute check holds it to the bound from
/// its farthest radius (decision record 0509, OI-2025).
#[derive(Debug)]
struct Bounded(AnalyticStock);

impl StockModel for Bounded {
    fn contains(&self, point: Point3) -> bool {
        self.0.contains(point)
    }
    fn ray_entry(
        &self,
        origin: Point3,
        direction: openchuck_types::geometry::UnitVec3,
        max_distance: f64,
    ) -> Option<f64> {
        self.0.ray_entry(origin, direction, max_distance)
    }
    fn max_radius(&self) -> Option<f64> {
        self.0.max_radius()
    }
    fn x_extent(&self) -> Option<(f64, f64)> {
        self.0.x_extent()
    }
    fn left_by_earlier_operations(&self) -> bool {
        true
    }
}

#[test]
fn req_nfr_07_req_nfr_12_a_free_end_skipped_on_a_bound_says_it_is_a_bound() {
    // Where the free end's depth is the bound from the stock's farthest
    // radius (10.3 + 1 mm over the axis), not a measure, the warning says so
    // rather than naming it as the stock's depth.
    let mut job = free_end(true, 8.0);
    job.stock = Box::new(Bounded(AnalyticStock::Cylinder {
        radius: 10.3,
        x_start: -5.0,
        x_end: 30.0,
    }));
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let warnings = free_end_warnings(&path);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    let x = -(0.5 * DIAMETER) - 0.1 * TOLERANCE;
    assert!(turns_in_place(&path).iter().all(|t| (t - x).abs() > 1e-6));
    let text = &warnings[0];
    assert!(
        text.contains("up to 11.300 mm deep")
            && text.contains("a bound")
            && text.contains("8.000 mm of flute")
            && text.contains("not faced"),
        "{text}"
    );
}

#[test]
fn req_op_04_face_free_ends_off_leaves_the_path_as_before() {
    let job = free_end(true, 12.0);
    let on = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let tag = tags();
    let input = input_for(job.surface.as_ref(), job.stock.as_ref(), &job.profile, &tag);
    let mut values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, STEPOVER),
        (names::FEED, 600.0),
        (names::PLUNGE_FEED, 150.0),
        (names::TOLERANCE, TOLERANCE),
        ("stepdown", 2.0),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    values.insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    let off = run(|ctx| generate(&HelicalFinishing, &input, &values, ctx)).unwrap();
    assert!(on.group.segments.len() > off.group.segments.len());
    let x = -(0.5 * DIAMETER) - 0.1 * TOLERANCE;
    assert!(turns_in_place(&off).iter().all(|t| (t - x).abs() > 1e-6));
}

/// The values of a free-end job with a Stepdown of 2 mm.
fn free_end_values() -> BTreeMap<String, ParameterValue> {
    [
        (names::STEPOVER, STEPOVER),
        (names::FEED, 600.0),
        (names::PLUNGE_FEED, 150.0),
        (names::TOLERANCE, TOLERANCE),
        ("stepdown", 2.0),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect()
}

#[test]
fn req_set_09_a_free_end_ring_that_would_part_the_part_from_the_chuck_is_warned() {
    // Issue #477 (the owner's option A): the held region past the free end
    // grips the stock beyond the ring, and nothing holds the part on its
    // other side (its far end is the stock's end). The ring down to the axis
    // parts the part from the stock the chuck grips, so it is warned about,
    // and the end is still faced. Before #477 no warning was given here.
    let job = free_end(true, 12.0);
    let tag = tags();
    let keep_out = [(-20.0, -4.9)];
    let input = StrategyInput {
        keep_out: &keep_out,
        ..input_for(job.surface.as_ref(), job.stock.as_ref(), &job.profile, &tag)
    };
    for strategy in [
        &HelicalFinishing as &dyn Strategy,
        &AxialFinishing,
        &RestMachining,
    ] {
        let path = run(|ctx| generate(strategy, &input, &free_end_values(), ctx)).unwrap();
        let text = messages(&path);
        assert!(
            text.contains("in 6 layers of 2 mm"),
            "{}: {text}",
            strategy.name()
        );
        assert!(
            text.contains("X 0.000")
                && text.contains("down to the rotary axis")
                && text
                    .contains("nothing in this setup holds the part on the other side of the ring")
                && text.contains("the part can be cut free there")
                && text.contains("check the stock and the workholding"),
            "{}: {text}",
            strategy.name()
        );
        // The stock past the ring is gripped: its own warning is not given.
        assert!(
            !text.contains("the stock past the ring is not held"),
            "{}: {text}",
            strategy.name()
        );
    }
}

#[test]
fn req_set_09_rings_at_both_free_ends_leave_the_part_held_by_nothing_and_are_warned() {
    // Stock past both ends, each gripped by a held region past it: each end
    // is a free end faced down to the axis, so between the two rings the
    // part is held by nothing (issue #477). Both rings are warned about.
    let mut job = free_end(true, 12.0);
    job.stock = Box::new(Carried(AnalyticStock::Cylinder {
        radius: 10.3,
        x_start: -5.0,
        x_end: 40.0,
    }));
    let tag = tags();
    let keep_out = [(-20.0, -4.9), (34.9, 60.0)];
    let input = StrategyInput {
        keep_out: &keep_out,
        ..input_for(job.surface.as_ref(), job.stock.as_ref(), &job.profile, &tag)
    };
    let path = run(|ctx| generate(&HelicalFinishing, &input, &free_end_values(), ctx)).unwrap();
    // Each warning names its own face (the review of #490).
    let warnings: Vec<&str> = path
        .warnings()
        .into_iter()
        .map(|w| w.text.as_str())
        .filter(|m| {
            m.contains("nothing in this setup holds the part on the other side of the ring")
        })
        .collect();
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    // The part cut free can be thrown into the tool: a possible collision,
    // to acknowledge (decision record 0538, the owner's answer to question
    // 10).
    assert!(
        path.warnings()
            .into_iter()
            .filter(|w| w.text.contains("nothing in this setup holds the part"))
            .all(|w| w.acknowledgement == Some(openchuck_path::Acknowledgement::PossibleCollision))
    );
    for face in ["the end face at X 0.000", "the end face at X 30.000"] {
        assert!(
            warnings.iter().any(|m| m.contains(face)),
            "{face}: {warnings:?}"
        );
    }
}

#[test]
fn req_set_09_a_free_end_ring_with_the_part_held_past_it_gets_no_cut_free_warning() {
    // A held region grips the stock past the free end and another grips the
    // part's far end: neither side of the ring can come loose, so the end is
    // faced, with its note, and no cut-free warning is given.
    let job = free_end(true, 12.0);
    let tag = tags();
    let keep_out = [(-20.0, -4.9), (26.0, 50.0)];
    let input = StrategyInput {
        keep_out: &keep_out,
        ..input_for(job.surface.as_ref(), job.stock.as_ref(), &job.profile, &tag)
    };
    let path = run(|ctx| generate(&HelicalFinishing, &input, &free_end_values(), ctx)).unwrap();
    let text = messages(&path);
    assert!(text.contains("in 6 layers of 2 mm"), "{text}");
    assert!(!text.contains("cut free"), "{text}");
}

#[test]
fn req_op_21_the_outer_end_of_a_tab_is_not_a_free_end() {
    // A tab joins the part to the stock past it; facing beside the tab's
    // outer end down to the axis would cut it free of that stock. Only the
    // part's own ends are free ends (decision record 0344).
    let mut job = short_tabs();
    job.stock = Box::new(Carried(AnalyticStock::Cylinder {
        radius: 11.0,
        x_start: -5.0,
        x_end: 35.0,
    }));
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let text = messages(&path);
    assert!(!text.contains("nothing beyond it"), "{text}");
    let cut = deepest(&job.left(&path, &[tab_surfaces(0.1)], 3.0)[0]);
    assert!(cut >= -TOLERANCE, "a tab is cut into by {cut:.4} mm");
}

#[test]
fn req_nfr_06_req_gc_07_free_end_turns_are_identical_at_1_2_and_n_threads() {
    let job = free_end(true, 12.0);
    for strategy in [&HelicalFinishing as &dyn Strategy, &AxialFinishing] {
        let runs = openchuck_testkit::determinism::check(|| {
            let path = job.path(strategy, &[("stepdown", 2.0)]);
            format!("{:?}{:?}", path.group, path.notices).into_bytes()
        })
        .unwrap();
        assert_eq!(runs.len(), 4, "{}", strategy.name());
    }
}

/// A closed radius 10 cylinder from X 0 to X 30, with its end faces.
fn closed_bar() -> TriangleMesh {
    revolve(&[(0.0, 0.0), (0.0, 10.0), (30.0, 10.0), (30.0, 0.0)], 360)
}

/// The triangles of `mesh` whose normal lies within `degrees` of the X axis.
fn across_the_axis(mesh: &TriangleMesh, degrees: f64) -> TriangleMesh {
    let triangles = mesh
        .triangles
        .iter()
        .copied()
        .filter(|t| {
            let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
            let n = (b - a).cross(c - a);
            n.length() > 0.0 && n.x.abs() / n.length() >= degrees.to_radians().cos()
        })
        .collect();
    TriangleMesh {
        vertices: mesh.vertices.clone(),
        triangles,
    }
}

#[test]
fn req_op_04_a_region_of_faces_across_the_axis_gets_the_facing_note() {
    // Issue #471 (the owner's note N1): a region that selects only faces
    // across the rotary axis (the part's end faces) is reached by helical or
    // axial finishing only with the side of the tool; the operation says so
    // and points at Facing with Shape End. A region of the round surface
    // gets no such note.
    let bar = closed_bar();
    let surface = MeshSurface::new(&bar).unwrap();
    let ends = MeshSurface::new(&across_the_axis(&bar, 10.0)).unwrap();
    let stock = Carried(AnalyticStock::Cylinder {
        radius: 10.3,
        x_start: -5.0,
        x_end: 35.0,
    });
    let profile = tool(ToolShape::FlatEnd, DIAMETER).profile().unwrap();
    let tag = tags();
    let input = input_for(&surface, &stock, &profile, &tag);
    let values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, 2.0),
        (names::FEED, 600.0),
        (names::PLUNGE_FEED, 150.0),
        (names::TOLERANCE, TOLERANCE),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    let note = "the selected faces lie across the rotary axis";
    for strategy in [&HelicalFinishing as &dyn Strategy, &AxialFinishing] {
        let region = openchuck_path::RegionConstraint {
            region: Some(&ends),
            ..Default::default()
        };
        let path = run(|ctx| support::generate_in_region(strategy, &input, &region, &values, ctx))
            .unwrap();
        let text = messages(&path);
        assert!(
            text.contains(note)
                && text.contains("reaches such a face only with the side of the tool")
                && text.contains("use Facing with Shape End"),
            "{}: {text}",
            strategy.name()
        );
        // The selection cut in an unexpected way is a warning (decision
        // record 0536 step 2; UI-12).
        assert!(
            path.warnings().iter().any(|w| w.text.contains(note)),
            "{}: {:?}",
            strategy.name(),
            path.warnings()
        );
        let round = MeshSurface::new(&TriangleMesh {
            vertices: bar.vertices.clone(),
            triangles: bar
                .triangles
                .iter()
                .copied()
                .filter(|t| !across_the_axis(&bar, 10.0).triangles.contains(t))
                .collect(),
        })
        .unwrap();
        let region = openchuck_path::RegionConstraint {
            region: Some(&round),
            ..Default::default()
        };
        let path = run(|ctx| support::generate_in_region(strategy, &input, &region, &values, ctx))
            .unwrap();
        assert!(!messages(&path).contains(note), "{}", strategy.name());
    }
}

#[test]
fn req_op_04_a_free_end_flush_with_the_stock_says_there_is_nothing_past_it() {
    // Issue #471 (the owner's note N2): the free-end search finds the part's
    // far end, but the stock ends there, so there is nothing past it to face;
    // the operation says so instead of leaving the end in silence.
    let job = free_end(true, 12.0);
    for strategy in [
        &HelicalFinishing as &dyn Strategy,
        &AxialFinishing,
        &RestMachining,
    ] {
        let path = job.path(strategy, &[("stepdown", 2.0)]);
        // Information, on the owner's answer to Q-B (decision 0536 step 2;
        // P49): there is nothing to face.
        assert!(
            !warnings(&path).contains("the stock ends"),
            "{}",
            warnings(&path)
        );
        let text = messages(&path);
        assert!(
            text.contains(
                "the stock ends at the part's end at X 30.000: there is no stock past this \
                 end to face. If the real blank is longer, set the stock's length to match it"
            ),
            "{}: {text}",
            strategy.name()
        );
        assert!(!text.contains("at X 0.000: there is no stock"), "{text}");
    }
}

/// A pin: a cylinder of radius 7.5 whose centre line is 10 mm from the
/// rotary axis at `angle` degrees from +Y towards +Z, from X 0 to X 20, so
/// its end faces lie 2.5 to 17.5 mm from the axis and do not reach round it
/// (issue #834; the crankshaft's ends are such circles).
fn pin_at(angle: f64) -> TriangleMesh {
    let (s, c) = angle.to_radians().sin_cos();
    let mut mesh = revolve(&[(0.0, 7.5), (20.0, 7.5)], 720);
    for v in &mut mesh.vertices {
        v.y += 10.0 * c;
        v.z += 10.0 * s;
    }
    mesh
}

/// Two pins at once, at `a` and `b` degrees: an end in two pieces (lugs).
fn pins_at(a: f64, b: f64) -> TriangleMesh {
    let (mut one, two) = (pin_at(a), pin_at(b));
    let n = one.vertices.len() as u32;
    one.vertices.extend(two.vertices);
    one.triangles
        .extend(two.triangles.iter().map(|t| [t[0] + n, t[1] + n, t[2] + n]));
    one
}

/// `mesh` in stock left by earlier operations that carries on past its
/// start end to X -5 (and past its far end to X 25 when `both`), cut with a
/// flat end of 25 mm of flute.
fn off_axis_job(mesh: &TriangleMesh, both: bool) -> Job {
    let mut cutter = tool(ToolShape::FlatEnd, DIAMETER);
    cutter.flute_length = Millimetres(25.0);
    Job {
        surface: Box::new(MeshSurface::new(mesh).unwrap()),
        stock: Box::new(Carried(AnalyticStock::Cylinder {
            radius: 18.5,
            x_start: -5.0,
            x_end: if both { 25.0 } else { 20.0 },
        })),
        profile: cutter.profile().unwrap(),
    }
}

/// The pin at 90 degrees with a tab on the axis of radius `r` past its start
/// end (X -5 to 0), in stock carried on past it, left by earlier
/// operations.
fn off_axis_end_with_tab(r: f64) -> Job {
    with_tabs(&pin_at(90.0), false, &[(-5.0, r)])
}

/// `mesh` as [`off_axis_job`] makes it, with a tab on the axis of radius `r`
/// and 5 mm long from each X of `tabs`.
fn with_tabs(mesh: &TriangleMesh, both: bool, tabs: &[(f64, f64)]) -> Job {
    let mut job = off_axis_job(mesh, both);
    let along = openchuck_types::geometry::UnitVec3::new(Vec3::new(1.0, 0.0, 0.0)).unwrap();
    let model: std::sync::Arc<dyn SurfaceSource> =
        std::sync::Arc::new(MeshSurface::new(mesh).unwrap());
    job.surface = Box::new(CompositeSurface::new(
        model,
        tabs.iter()
            .map(|&(x, r)| Solid::cylinder(Point3::new(x, 0.0, 0.0), along, 5.0, r).unwrap())
            .collect(),
    ));
    job
}

/// A tube on the rotary axis from X `x0` to `x1`, `inner` to `outer` in
/// radius, with `around` vertices per ring: an end with a hole in it.
fn tube(inner: f64, outer: f64, (x0, x1): (f64, f64), around: u32) -> TriangleMesh {
    let mut vertices = Vec::new();
    for &(x, r) in &[(x0, outer), (x1, outer), (x1, inner), (x0, inner)] {
        for j in 0..around {
            let t = std::f64::consts::TAU * f64::from(j) / f64::from(around);
            vertices.push(Point3::new(x, r * t.cos(), r * t.sin()));
        }
    }
    let at = |i: u32, j: u32| i * around + j % around;
    let mut triangles = Vec::new();
    for i in 0..4 {
        let k = (i + 1) % 4;
        for j in 0..around {
            triangles.push([at(i, j), at(k, j + 1), at(k, j)]);
            triangles.push([at(i, j), at(i, j + 1), at(k, j + 1)]);
        }
    }
    TriangleMesh {
        vertices,
        triangles,
    }
}

/// The Part cut free warnings of `path` that say a tab does not meet its
/// end, and how many of them are to acknowledge.
fn tab_misses(path: &GeneratedPath) -> (usize, usize) {
    let found: Vec<_> = path
        .notices
        .iter()
        .filter(|n| n.topic.as_deref() == Some("Part cut free") && n.text.contains("does not meet"))
        .collect();
    (
        found.len(),
        found.iter().filter(|n| n.acknowledgement.is_some()).count(),
    )
}

/// Points on a pin's end face at `x`, its centre at `angle` degrees, `step`
/// mm apart.
fn pin_face(x: f64, angle: f64, step: f64) -> Vec<Point3> {
    disc_face(x, angle, 7.5, step)
}

/// Points on a disc of radius `radius` at `x` whose centre is 10 mm from
/// the rotary axis at `angle` degrees, `step` mm apart.
fn disc_face(x: f64, angle: f64, radius: f64, step: f64) -> Vec<Point3> {
    let (s, c) = angle.to_radians().sin_cos();
    let (cy, cz) = (10.0 * c, 10.0 * s);
    let mut out = vec![Point3::new(x, cy, cz)];
    let nr = (radius / step).ceil() as u32;
    for i in 1..=nr {
        let r = radius * f64::from(i) / f64::from(nr);
        let na = (std::f64::consts::TAU * r / step).ceil() as u32;
        for j in 0..na {
            let t = std::f64::consts::TAU * f64::from(j) / f64::from(na);
            out.push(Point3::new(x, cy + r * t.cos(), cz + r * t.sin()));
        }
    }
    out
}

/// X of the tool's axis beside a start end face at X 0, as Face free ends
/// stands it (a tenth of the tolerance clear).
const NEAR_END: f64 = -(0.5 * DIAMETER) - 0.1 * TOLERANCE;
/// The same beside a far end face at X 20.
const FAR_END: f64 = 20.0 + 0.5 * DIAMETER + 0.1 * TOLERANCE;

/// The cutting moves of `path` whose tool stands at X `x` from start to end
/// (the arcs and turns that face an end there), as (from, to) poses.
fn moves_at(path: &GeneratedPath, x: f64) -> Vec<(ToolPose, ToolPose)> {
    let mut out = Vec::new();
    let mut from = path.group.start;
    for s in &path.group.segments {
        if s.kind == MoveKind::Cutting
            && (from.tip.x - x).abs() < 1e-6
            && (s.end.tip.x - x).abs() < 1e-6
        {
            out.push((from, s.end));
        }
        from = s.end;
    }
    out
}

/// The arcs and turns of `path` at X `x`, each the run of cutting moves
/// there with nothing between them, in path order.
fn arcs_at(path: &GeneratedPath, x: f64) -> Vec<Vec<(ToolPose, ToolPose)>> {
    let mut out: Vec<Vec<(ToolPose, ToolPose)>> = Vec::new();
    let mut open = false;
    let mut from = path.group.start;
    for s in &path.group.segments {
        let here = s.kind == MoveKind::Cutting
            && (from.tip.x - x).abs() < 1e-6
            && (s.end.tip.x - x).abs() < 1e-6;
        if here {
            if !open {
                out.push(Vec::new());
            }
            if let Some(arc) = out.last_mut() {
                arc.push((from, s.end));
            }
        }
        open = here;
        from = s.end;
    }
    out
}

/// The tip's distance from the rotary axis along the tool axis.
fn height_of(p: &ToolPose) -> f64 {
    let rotary = RotaryMapping::of_profile(&machine());
    rotary.to_axis(p.tip, p.a).height
}

#[test]
fn req_op_04_req_op_09_an_end_that_does_not_reach_round_the_axis_is_faced_to_its_lowest_radius() {
    // Issue #834, decision record 0700 (the owner's improved B): an end
    // with nothing past it whose face does not reach round the rotary axis
    // (here 2.5 to 17.5 mm from it) is faced in layers of the Stepdown down
    // to its lowest radius, not to the axis, each layer an arc over the
    // angles where the face is, not a whole turn. The face keeps only the
    // stock to leave and is never cut into. Before, nothing was cut there
    // and nothing said so.
    let job = off_axis_job(&pin_at(90.0), false);
    for strategy in [
        &HelicalFinishing as &dyn Strategy,
        &AxialFinishing,
        &RestMachining,
    ] {
        let path = job.path(strategy, &[("stepdown", 2.0)]);
        let left = &job.left(&path, &[pin_face(0.0, 90.0, 0.25)], 3.0)[0];
        let (w, d) = (worst(left), deepest(left));
        assert!(w <= TOLERANCE, "{}: {w:.4} mm left", strategy.name());
        assert!(d >= -TOLERANCE, "{}: cut to {d:.4}", strategy.name());
        let moves = moves_at(&path, NEAR_END);
        assert!(!moves.is_empty(), "{}: no arc", strategy.name());
        // The last layer is the first whole Stepdown at or below the lowest
        // radius (2.5): 2 mm, never the axis.
        let lowest = moves
            .iter()
            .map(|(_, b)| height_of(b))
            .fold(f64::INFINITY, f64::min);
        assert!((lowest - 2.0).abs() < 1e-6, "{}: {lowest}", strategy.name());
        // Arcs, not whole turns.
        assert!(
            turns_in_place(&path)
                .iter()
                .all(|x| (x - NEAR_END).abs() > 1e-6),
            "{}: a whole turn at the end",
            strategy.name()
        );
    }
}

#[test]
fn req_op_04_an_off_axis_end_that_the_first_line_of_a_misses_is_found() {
    // Issue #834: the search began only from the gaps on the first line of
    // A, so an end that line does not cross was never considered. The pin
    // is placed at several angles round the axis.
    for angle in [0.0, 45.0, 180.0, 300.0] {
        let job = off_axis_job(&pin_at(angle), false);
        let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
        let left = &job.left(&path, &[pin_face(0.0, angle, 0.25)], 3.0)[0];
        assert!(worst(left) <= TOLERANCE, "{angle}: {:.4}", worst(left));
        assert!(deepest(left) >= -TOLERANCE, "{angle}: {:.4}", deepest(left));
    }
}

#[test]
fn req_op_04_req_set_09_an_off_axis_end_is_named_and_its_cut_free_warnings_given() {
    // Decision 0700: the end is named in the Free ends note with its lowest
    // radius, and since the arcs part the stock past the end from the part,
    // decision 0344's Part cut free warnings are given, the part's own one
    // to acknowledge.
    let job = off_axis_job(&pin_at(90.0), false);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let text = messages(&path);
    assert!(
        text.contains("the end face at X 0.000 has nothing beyond it")
            && text.contains("does not reach round the rotary axis")
            && text.contains("2.500 mm"),
        "{text}"
    );
    let cut_free: Vec<_> = path
        .notices
        .iter()
        .filter(|n| n.topic.as_deref() == Some("Part cut free"))
        .collect();
    assert_eq!(cut_free.len(), 2, "{text}");
    assert!(
        cut_free.iter().any(|n| n.acknowledgement.is_some()),
        "{text}"
    );
}

#[test]
fn req_op_25_the_arcs_follow_the_cutting_direction() {
    // Decision 0700 (the owner's J1): Cutting direction acts on the arcs.
    // Climb (the default) puts the end face on the tool's right looking
    // along the feed from the spindle (M3, decision 0213), so the A sense
    // differs at a start and a far end; conventional the opposite; meander
    // alternates arc by arc.
    let job = off_axis_job(&pin_at(90.0), true);
    let right_of = |p: &GeneratedPath, x: f64, toward: f64| -> Vec<bool> {
        moves_at(p, x)
            .iter()
            .filter(|(a, b)| (b.a.0 - a.a.0).abs() > 1e-9)
            .map(|(a, b)| {
                let feed = b.tip - a.tip;
                let right = feed.cross(b.axis.get());
                right.x * toward > 0.0
            })
            .collect()
    };
    for (word, expect) in [
        ("climb", Some(true)),
        ("conventional", Some(false)),
        ("meander", None),
    ] {
        let path = job.path_with(
            &HelicalFinishing,
            &[("stepdown", 2.0)],
            &[("free_end_direction", word)],
        );
        for (x, toward) in [(NEAR_END, 1.0), (FAR_END, -1.0)] {
            let sides = right_of(&path, x, toward);
            assert!(!sides.is_empty(), "{word} at {x}");
            match expect {
                Some(e) => assert!(sides.iter().all(|s| *s == e), "{word} at {x}: {sides:?}"),
                None => {
                    // Meander alternates arc by arc (CodeRabbit on #968):
                    // each arc cuts one way throughout, and each arc the
                    // other way from the one before it.
                    let per_arc: Vec<bool> = arcs_at(&path, x)
                        .iter()
                        .filter_map(|arc| {
                            let sides: Vec<bool> = arc
                                .iter()
                                .filter(|(a, b)| (b.a.0 - a.a.0).abs() > 1e-9)
                                .map(|(a, b)| (b.tip - a.tip).cross(b.axis.get()).x * toward > 0.0)
                                .collect();
                            let first = *sides.first()?;
                            assert!(sides.iter().all(|s| *s == first), "{word} at {x}");
                            Some(first)
                        })
                        .collect();
                    assert!(per_arc.len() >= 3, "{word} at {x}: {per_arc:?}");
                    assert!(
                        per_arc.windows(2).all(|w| w[0] != w[1]),
                        "{word} at {x}: {per_arc:?}"
                    );
                }
            }
        }
    }
    // Climb is the default: a saved operation without the setting reads it.
    let plain = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let climb = job.path_with(
        &HelicalFinishing,
        &[("stepdown", 2.0)],
        &[("free_end_direction", "climb")],
    );
    assert_eq!(plain.group.segments, climb.group.segments);
}

#[test]
fn req_op_04_each_layer_s_arc_lies_within_the_arc_above_it() {
    // Decision 0700: the arcs are nested, so no layer goes down into stock
    // the layer above it left: every angle a layer cuts is cut by the layer
    // above it too, round the circle (A taken modulo a turn) and arc by arc
    // where an end is in two pieces (CodeRabbit on #968: containment, not
    // only a narrower width).
    for mesh in [pin_at(90.0), pins_at(90.0, 270.0)] {
        let job = off_axis_job(&mesh, false);
        let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
        // Each layer's arcs, as (start, sweep) in degrees, start in [0, 360).
        let mut layers: BTreeMap<i64, Vec<(f64, f64)>> = BTreeMap::new();
        for arc in arcs_at(&path, NEAR_END) {
            let (Some(first), Some(last)) = (arc.first(), arc.last()) else {
                continue;
            };
            let h = (height_of(&first.1) * 1e6).round() as i64;
            let (a0, a1) = (first.0.a.0, last.1.a.0);
            let sweep = (a1 - a0).abs();
            layers
                .entry(h)
                .or_default()
                .push((a0.min(a1).rem_euclid(360.0), sweep));
        }
        let covers = |arcs: &[(f64, f64)], a: f64| {
            arcs.iter().any(|&(start, sweep)| {
                sweep >= 360.0 - 1e-6 || (a - start).rem_euclid(360.0) <= sweep + 1e-6
            })
        };
        let list: Vec<(i64, Vec<(f64, f64)>)> = layers.into_iter().collect();
        assert!(list.len() >= 5, "{list:?}");
        for w in list.windows(2) {
            let ((_, lower), (_, upper)) = (&w[0], &w[1]);
            for &(start, sweep) in lower {
                let steps = (sweep / 0.5).ceil().max(1.0) as usize;
                for i in 0..=steps {
                    let a = (start + sweep * i as f64 / steps as f64).rem_euclid(360.0);
                    assert!(covers(upper, a), "{a} not cut above: {list:?}");
                }
            }
        }
    }
}

#[test]
fn req_op_04_an_end_in_two_pieces_takes_an_arc_over_each() {
    // Decision 0700: lugs at one X give one arc each per layer, and both
    // faces are faced.
    let job = off_axis_job(&pins_at(90.0, 270.0), false);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let left = job.left(
        &path,
        &[pin_face(0.0, 90.0, 0.25), pin_face(0.0, 270.0, 0.25)],
        3.0,
    );
    for l in &left {
        assert!(worst(l) <= TOLERANCE, "{:.4}", worst(l));
        assert!(deepest(l) >= -TOLERANCE, "{:.4}", deepest(l));
    }
    // Each lug stops 2.5 mm from the axis, so the last layer is at 2 mm: the
    // lug opposite is not taken for material at the axis (CodeRabbit on
    // #968).
    let lowest = moves_at(&path, NEAR_END)
        .iter()
        .map(|(_, b)| height_of(b))
        .fold(f64::INFINITY, f64::min);
    assert!((lowest - 2.0).abs() < 1e-6, "{lowest}");
    assert!(
        turns_in_place(&path)
            .iter()
            .all(|x| (x - NEAR_END).abs() > 1e-6)
    );
}

#[test]
fn req_nfr_06_req_gc_07_off_axis_end_arcs_are_identical_at_1_2_and_n_threads() {
    let job = off_axis_job(&pin_at(90.0), true);
    let at = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| {
                job.path(&HelicalFinishing, &[("stepdown", 2.0)])
                    .group
                    .segments
            })
    };
    let one = at(1);
    assert_eq!(one, at(2));
    assert_eq!(one, at(8));
}

/// The pin at 90 degrees with its start end not square to the axis: the
/// end plane leans by `lean` mm of X per mm of Y across the pin.
fn leaning_pin(lean: f64) -> TriangleMesh {
    let mut mesh = pin_at(90.0);
    for v in &mut mesh.vertices {
        if v.x < 1e-9 {
            v.x = lean * v.y;
        }
    }
    mesh
}

#[test]
fn req_op_04_req_nfr_12_an_end_that_cannot_be_faced_is_warned_and_named_with_facing() {
    // Decision 0700 (the owner's answer A to Q3 on #834): an end with
    // nothing past it that Face free ends cannot face (here its face leans
    // by 4.5 mm across the pin, more than a tool radius) is warned of, never
    // left in silence, naming Facing; Shape End where it is the end opposite
    // the setup's sole held end.
    let job = off_axis_job(&leaning_pin(0.3), false);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let said: Vec<_> = path
        .warnings()
        .into_iter()
        .filter(|n| n.text.contains("is not square to the rotary axis"))
        .collect();
    assert_eq!(said.len(), 1, "{}", messages(&path));
    assert!(
        said[0].text.contains("Face it with a Facing operation,"),
        "{}",
        said[0].text
    );
    assert!(!said[0].text.contains("Shape End"), "{}", said[0].text);
    let held = job.path_kept(
        &HelicalFinishing,
        &[("stepdown", 2.0)],
        &[],
        &[(18.0, 25.0)],
    );
    let text = messages(&held);
    assert!(
        text.contains("Face it with a Facing operation, Shape End"),
        "{text}"
    );
}

/// Helical finishing's passes that stand at the start end's X alone: the
/// arcs that face an off-axis end, without the main passes, which on a part
/// to one side of the axis start near it and take their own entries.
#[derive(Debug)]
struct EndArcs;

impl Strategy for EndArcs {
    fn name(&self) -> &str {
        "test_end_arcs"
    }
    fn label(&self) -> &str {
        "End arcs (test)"
    }
    fn description(&self) -> &str {
        "A strategy for tests."
    }
    fn schema(&self) -> openchuck_path::ParameterSchema {
        HelicalFinishing.schema()
    }
    fn passes(
        &self,
        input: &StrategyInput<'_>,
        parameters: &openchuck_path::Parameters,
        context: &openchuck_types::job::JobContext<'_>,
    ) -> openchuck_path::Result<Vec<openchuck_path::Pass>> {
        let mut passes = HelicalFinishing.passes(input, parameters, context)?;
        passes.retain(|p| p.points.iter().all(|c| (c.tip.x - NEAR_END).abs() < 1e-6));
        Ok(passes)
    }
}

#[test]
fn req_op_11_the_arcs_take_the_operations_entry_as_whole_turns_do() {
    // Decision 0700: each arc is its own pass, so the operation's Entry
    // applies at its start as at any pass: Plunge, Lead and Ramp enter the
    // arcs and the face is left at the stock to leave, never cut into; Helix
    // is refused there, as at a whole turn at an end round the axis (the
    // helix has no room beside the face).
    let job = off_axis_job(&pin_at(90.0), false);
    let tag = tags();
    let input = input_for(job.surface.as_ref(), job.stock.as_ref(), &job.profile, &tag);
    for entry in ["plunge", "lead", "ramp", "helix"] {
        let values: BTreeMap<String, ParameterValue> = [
            (names::STEPOVER, ParameterValue::Number(STEPOVER)),
            (names::FEED, ParameterValue::Number(600.0)),
            (names::PLUNGE_FEED, ParameterValue::Number(150.0)),
            (names::TOLERANCE, ParameterValue::Number(TOLERANCE)),
            ("stepdown", ParameterValue::Number(2.0)),
            (names::ENTRY, ParameterValue::Text(entry.into())),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_owned(), v))
        .collect();
        let made = run(|ctx| generate(&EndArcs, &input, &values, ctx));
        if entry == "helix" {
            let text = made.unwrap_err().to_string();
            assert!(text.contains("Helix entry"), "{text}");
            continue;
        }
        let path = made.unwrap();
        let left = &job.left(&path, &[pin_face(0.0, 90.0, 0.25)], 3.0)[0];
        assert!(worst(left) <= TOLERANCE, "{entry}: {:.4}", worst(left));
        assert!(deepest(left) >= -TOLERANCE, "{entry}: {:.4}", deepest(left));
    }
}

#[test]
fn req_nfr_12_an_off_axis_end_on_the_setups_own_stock_is_faced_and_said() {
    // As for an end round the axis (OI-1394): with no earlier operation the
    // setup's own stock is what is faced, and a warning says the real blank
    // must match it.
    let mut job = off_axis_job(&pin_at(90.0), false);
    job.stock = Box::new(AnalyticStock::Cylinder {
        radius: 18.5,
        x_start: -5.0,
        x_end: 20.0,
    });
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let left = &job.left(&path, &[pin_face(0.0, 90.0, 0.25)], 3.0)[0];
    assert!(worst(left) <= TOLERANCE, "{:.4}", worst(left));
    assert!(messages(&path).contains("the real blank must match it"));
}

#[test]
fn req_set_09_an_off_axis_end_with_the_part_held_beyond_it_keeps_only_the_stock_warning() {
    // Decision 0344's two warnings hold for the arcs: with the part held at
    // its other end, only the stock past the end is said to be loose, and
    // nothing is to acknowledge.
    let job = off_axis_job(&pin_at(90.0), false);
    let path = job.path_kept(
        &HelicalFinishing,
        &[("stepdown", 2.0)],
        &[],
        &[(18.0, 25.0)],
    );
    let cut_free: Vec<_> = path
        .notices
        .iter()
        .filter(|n| n.topic.as_deref() == Some("Part cut free"))
        .collect();
    assert_eq!(cut_free.len(), 1, "{}", messages(&path));
    assert!(
        cut_free[0].text.contains("the stock past the arcs"),
        "{}",
        cut_free[0].text
    );
    assert!(cut_free[0].acknowledgement.is_none());
}

/// Points on the crankshaft's two end faces (X 0 and X 40), `step` mm apart.
fn crankshaft_ends(step: f64) -> Vec<Vec<Point3>> {
    let mesh = crankshaft();
    let mut ends = vec![Vec::new(), Vec::new()];
    for t in &mesh.triangles {
        let [a, b, c] = t.map(|i| mesh.vertices[i as usize]);
        let n = (b - a).cross(c - a);
        if n.length() < 1e-12 || (n.x / n.length()).abs() < 0.999 {
            continue;
        }
        let side = if a.x < 0.5 {
            0
        } else if a.x > 39.5 {
            1
        } else {
            continue;
        };
        let e = (b - a).length().max((c - a).length()).max((c - b).length());
        let k = (e / step).ceil().max(1.0) as u32;
        for i in 0..=k {
            for j in 0..=(k - i) {
                let (u, v) = (f64::from(i) / f64::from(k), f64::from(j) / f64::from(k));
                ends[side].push(a + (b - a) * u + (c - a) * v);
            }
        }
    }
    ends
}

#[test]
fn req_op_04_the_crankshafts_ends_are_faced() {
    // Issue #834: the crankshaft's ends do not reach round the rotary axis,
    // and Face free ends left them without a word. Now each is faced to its
    // nearest point to the axis and never cut into.
    let job = Job::crankshaft();
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let ends = crankshaft_ends(0.25);
    assert!(ends.iter().all(|e| !e.is_empty()));
    for (k, left) in job.left(&path, &ends, 3.0).iter().enumerate() {
        assert!(worst(left) <= TOLERANCE, "end {k}: {:.4}", worst(left));
        assert!(deepest(left) >= -TOLERANCE, "end {k}: {:.4}", deepest(left));
    }
}

/// Points on the pin's start end face (X 0) at least `beyond` mm from the
/// rotary axis, `step` mm apart: the face outside a tab on the axis.
fn pin_face_outside(beyond: f64, step: f64) -> Vec<Point3> {
    pin_face(0.0, 90.0, step)
        .into_iter()
        .filter(|p| p.y.hypot(p.z) >= beyond)
        .collect()
}

/// Points on the tab on the axis of radius `r` (X -5 to 0): its round side
/// and its end at the part, `step` mm apart.
fn axis_tab_surface(r: f64, step: f64) -> Vec<Point3> {
    let mut out = Vec::new();
    let na = ((std::f64::consts::TAU * r / step).ceil() as u32).max(4);
    let nx = (5.0 / step).ceil() as u32;
    for i in 0..=nx {
        let x = -5.0 + 5.0 * f64::from(i) / f64::from(nx);
        for j in 0..na {
            let t = std::f64::consts::TAU * f64::from(j) / f64::from(na);
            out.push(Point3::new(x, r * t.cos(), r * t.sin()));
        }
    }
    out
}

#[test]
fn req_op_21_an_off_axis_end_whose_tab_meets_it_is_faced_down_to_the_tab_as_before() {
    // Decision 0700 (the owner's answer on Q2, as decision 0297 already
    // builds it): an end that a tab meets is faced down to the tab by the
    // turn at the face across the axis, with its shoulder note and nothing
    // more; the tab is never cut (OP-21).
    let job = off_axis_end_with_tab(4.0);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let left = &job.left(&path, &[pin_face_outside(4.25, 0.25)], 3.0)[0];
    assert!(worst(left) <= TOLERANCE, "{:.4}", worst(left));
    assert!(deepest(left) >= -TOLERANCE, "{:.4}", deepest(left));
    let cut = deepest(&job.left(&path, &[axis_tab_surface(4.0, 0.25)], 3.0)[0]);
    assert!(cut >= -TOLERANCE, "the tab is cut into by {cut:.4} mm");
    let text = messages(&path);
    assert!(
        !text.contains("does not reach round the rotary axis"),
        "{text}"
    );
    assert!(!text.contains("does not meet"), "{text}");
    assert!(
        path.notices
            .iter()
            .all(|n| n.topic.as_deref() != Some("Part cut free")),
        "{text}"
    );
}

#[test]
fn req_set_09_req_op_21_an_end_whose_tab_misses_it_is_warned_as_cut_free() {
    // Decision 0700 (the owner's rule: tabbed only where a tab meets the
    // face): a tab on the axis narrower than the end's nearest point holds
    // nothing, so the turn down to the tab cuts the part free of it. The
    // face is faced as before, and decision 0344's Part cut free warnings
    // are given, the part's own one to acknowledge.
    let job = off_axis_end_with_tab(2.0);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let left = &job.left(&path, &[pin_face_outside(2.5, 0.25)], 3.0)[0];
    assert!(worst(left) <= TOLERANCE, "{:.4}", worst(left));
    let cut_free: Vec<_> = path
        .notices
        .iter()
        .filter(|n| n.topic.as_deref() == Some("Part cut free"))
        .collect();
    let text = messages(&path);
    assert_eq!(cut_free.len(), 2, "{text}");
    assert!(
        cut_free.iter().all(|n| n.text.contains("does not meet")),
        "{text}"
    );
    assert!(
        cut_free.iter().any(|n| n.acknowledgement.is_some()),
        "{text}"
    );
}

#[test]
fn req_set_09_req_op_21_a_tab_inside_the_hole_of_an_end_does_not_meet_it() {
    // CodeRabbit on #968: a tube's end (radius 4 to 8) with a tab of
    // radius 2 on the axis inside its hole. The turn down to the tab cuts
    // the tube free of it, so the Part cut free warnings are given: the
    // span between the outermost material is not all material.
    let job = with_tabs(&tube(4.0, 8.0, (0.0, 20.0), 720), false, &[(-5.0, 2.0)]);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    assert_eq!(tab_misses(&path), (2, 1), "{}", messages(&path));
    // A tab that fills the hole and meets the end is not warned of.
    let job = with_tabs(&tube(4.0, 8.0, (0.0, 20.0), 720), false, &[(-5.0, 5.0)]);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    assert_eq!(tab_misses(&path), (0, 0), "{}", messages(&path));
}

#[test]
fn req_set_09_req_op_21_a_tab_is_checked_against_the_end_at_its_face() {
    // CodeRabbit on #968: the pin comes 2.5 mm from the axis at its end
    // face and 1.5 mm from it 1 mm inside. A tab of radius 2 does not meet
    // the face, however near the part comes further in.
    let mut mesh = revolve(&[(0.0, 7.5), (1.0, 7.5), (1.0, 8.5), (20.0, 8.5)], 720);
    for v in &mut mesh.vertices {
        v.z += 10.0;
    }
    let job = with_tabs(&mesh, false, &[(-5.0, 2.0)]);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    assert_eq!(tab_misses(&path), (2, 1), "{}", messages(&path));
}

#[test]
fn req_set_09_req_op_21_a_hand_placed_tab_overlapping_the_part_is_still_checked_against_its_end() {
    // CodeRabbit on #968 (issue #971, item 2): a hand-placed tab of radius
    // 2 on the axis from X -4.5 to 0.5 overlaps the pin's end (2.5 mm from
    // the axis at its nearest) along X. It still does not meet the end
    // face, so the turn down to it cuts the part free of it: the part is
    // read alone just inside its face, not with the tab's material in it.
    let job = with_tabs(&pin_at(90.0), false, &[(-4.5, 2.0)]);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    assert_eq!(tab_misses(&path), (2, 1), "{}", messages(&path));
}

#[test]
fn req_op_04_req_op_09_an_end_with_a_lip_is_faced_down_to_the_lip() {
    // CodeRabbit on #968 (issue #971, item 1): the pin's end has a lip
    // 0.5 mm long of radius 8, so it comes 2 mm from the rotary axis at its
    // face, and 2.5 mm from it a tool radius in. The end's nearest point is
    // read from just inside the face to a tool radius in, so the last layer
    // reaches the lip and no stock is left beside the face unwarned.
    let mut mesh = revolve(&[(0.0, 8.0), (0.5, 8.0), (0.5, 7.5), (20.0, 7.5)], 720);
    for v in &mut mesh.vertices {
        v.z += 10.0;
    }
    let job = off_axis_job(&mesh, false);
    let path = job.path(&HelicalFinishing, &[("stepdown", 0.5)]);
    let lowest = moves_at(&path, NEAR_END)
        .iter()
        .map(|(_, b)| height_of(b))
        .fold(f64::INFINITY, f64::min);
    assert!((lowest - 2.0).abs() < 1e-6, "{lowest}");
    let left = &job.left(&path, &[disc_face(0.0, 90.0, 8.0, 0.25)], 3.0)[0];
    let (w, d) = (worst(left), deepest(left));
    assert!(w <= TOLERANCE, "{w:.4} mm left");
    assert!(d >= -TOLERANCE, "cut to {d:.4}");
}

#[test]
fn req_set_09_a_held_region_past_another_cut_does_not_hold_the_part() {
    // CodeRabbit on #968: tabs that miss both ends of the pin, each with a
    // held region past it. Each turn cuts the part free of its tab, so
    // neither held region holds the part: both of the part's warnings are
    // to acknowledge.
    let job = with_tabs(&pin_at(90.0), true, &[(-5.0, 2.0), (20.0, 2.0)]);
    let path = job.path_kept(
        &HelicalFinishing,
        &[("stepdown", 2.0)],
        &[],
        &[(-5.0, -4.0), (24.0, 25.0)],
    );
    assert_eq!(tab_misses(&path).1, 2, "{}", messages(&path));
    // With the part held directly past its other end and no cut between,
    // the held region holds it: only the stock's warning is given.
    let job = with_tabs(&pin_at(90.0), true, &[(-5.0, 2.0)]);
    let path = job.path_kept(
        &HelicalFinishing,
        &[("stepdown", 2.0)],
        &[],
        &[(15.0, 25.0)],
    );
    assert_eq!(tab_misses(&path), (1, 0), "{}", messages(&path));
}

#[test]
fn req_op_04_req_nfr_07_a_small_end_between_coarse_angle_steps_is_faced() {
    // CodeRabbit on #968: with the largest angle step at 45 degrees, a pin
    // 6 mm across centred at 22.5 degrees lies between the steps. The face
    // search finds it; the arcs find it too, so it is not skipped silently.
    let mut mesh = revolve(&[(0.0, 3.0), (20.0, 3.0)], 720);
    let (s, c) = 22.5f64.to_radians().sin_cos();
    for v in &mut mesh.vertices {
        v.y += 10.0 * c;
        v.z += 10.0 * s;
    }
    let job = off_axis_job(&mesh, false);
    let path = job.path(
        &HelicalFinishing,
        &[("stepdown", 2.0), ("max_angle_step", 45.0)],
    );
    let text = messages(&path);
    assert!(
        text.contains("does not reach round the rotary axis"),
        "{text}"
    );
    assert!(!moves_at(&path, NEAR_END).is_empty(), "{text}");
}

#[test]
fn req_nfr_07_a_stepdown_that_would_make_too_many_points_is_refused() {
    // CodeRabbit on #968: a tiny Stepdown would make millions of layers
    // beside an end. It is refused, naming the Stepdown, before any layer
    // is made: for an end that does not reach round the axis and for one
    // that does.
    for (mesh, name) in [(pin_at(90.0), "off the axis"), (pin_at_axis(), "round")] {
        let job = off_axis_job(&mesh, false);
        let tag = tags();
        let input = input_for(job.surface.as_ref(), job.stock.as_ref(), &job.profile, &tag);
        let values: BTreeMap<String, ParameterValue> = [
            (names::STEPOVER, STEPOVER),
            (names::FEED, 600.0),
            (names::PLUNGE_FEED, 150.0),
            (names::TOLERANCE, TOLERANCE),
            ("stepdown", 1.0e-5),
        ]
        .into_iter()
        .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
        .collect();
        let started = std::time::Instant::now();
        let made = run(|ctx| generate(&HelicalFinishing, &input, &values, ctx));
        let text = made.map(|_| ()).unwrap_err().to_string();
        assert!(
            text.contains("Stepdown") && text.contains("too many points"),
            "{name}: {text}"
        );
        assert!(
            started.elapsed() < openchuck_testkit::hang_limit(60),
            "{name}"
        );
    }
}

/// A pin 15 mm across on the rotary axis from X 0 to 20: a round end.
fn pin_at_axis() -> TriangleMesh {
    revolve(&[(0.0, 7.5), (20.0, 7.5)], 720)
}

#[test]
fn req_op_04_an_end_on_a_diagonal_is_faced_to_its_nearest_point() {
    // CodeRabbit on #968 (re-review): the pin at 45 degrees reaches 17.5 mm
    // from the axis along its own line, past its largest Y or Z (14.6 mm),
    // so the ray that reads the material along that line must start outside
    // the part there. The last layer is at 2 mm, as at 90 degrees, not the
    // axis.
    let job = off_axis_job(&pin_at(45.0), false);
    let path = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let lowest = moves_at(&path, NEAR_END)
        .iter()
        .map(|(_, b)| height_of(b))
        .fold(f64::INFINITY, f64::min);
    assert!((lowest - 2.0).abs() < 1e-6, "{lowest}");
}

#[test]
fn req_nfr_07_the_point_limit_beside_an_end_counts_the_arcs_own_work() {
    // CodeRabbit on #968 (re-review): at a coarse largest angle step a turn
    // has few points, but the arcs beside an end that does not reach round
    // the axis walk every sampled angle (a degree apart) in each layer and
    // add points at each arc's ends. A Stepdown whose layers would be too
    // much of that work is refused, naming the Stepdown, before any layer is
    // made: here about 50,000 layers at 45 degrees.
    let job = off_axis_job(&pin_at(90.0), false);
    let tag = tags();
    let input = input_for(job.surface.as_ref(), job.stock.as_ref(), &job.profile, &tag);
    let values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, STEPOVER),
        (names::FEED, 600.0),
        (names::PLUNGE_FEED, 150.0),
        (names::TOLERANCE, TOLERANCE),
        ("stepdown", 0.0004),
        ("max_angle_step", 45.0),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    let started = std::time::Instant::now();
    let made = run(|ctx| generate(&HelicalFinishing, &input, &values, ctx));
    let text = made.map(|_| ()).unwrap_err().to_string();
    assert!(
        text.contains("Stepdown") && text.contains("too many points"),
        "{text}"
    );
    assert!(started.elapsed() < openchuck_testkit::hang_limit(60));
}

/// Decision record 0699: what the path tells the user about a place along the
/// rotary axis is written from the setup's work zero, and only the words
/// change: the moves are the same for any Zero at X (GC-07). The end face, the
/// held region, the free end and the shoulder notes are each run with a Zero
/// at X of 0 and of 7.5.
#[test]
fn req_ui_12_req_gc_07_the_positions_in_the_notices_are_written_from_the_work_zero() {
    let same_moves = |a: &GeneratedPath, b: &GeneratedPath| {
        assert_eq!(
            format!("{:?}", a.group),
            format!("{:?}", b.group),
            "the moves do not depend on Zero at X"
        );
    };
    // The end face of an off-axis pin (the finishing end-face notes).
    let job = off_axis_job(&pin_at(90.0), false);
    let at_zero = job.path(&HelicalFinishing, &[("stepdown", 2.0)]);
    let moved = job.path_framed(&HelicalFinishing, &[("stepdown", 2.0)], &[], &[], 7.5);
    same_moves(&at_zero, &moved);
    let (plain, work) = (messages(&at_zero), messages(&moved));
    assert!(
        plain.contains("the end face at X 0.000 has nothing beyond it"),
        "{plain}"
    );
    assert!(
        work.contains("the end face at X -7.500 has nothing beyond it"),
        "{work}"
    );
    assert!(!work.contains("X 0.000 has nothing beyond it"), "{work}");

    // A free end with no Stepdown (the free end note names the face).
    let job = free_end(true, 12.0);
    let at_zero = job.path(&HelicalFinishing, &[]);
    let moved = job.path_framed(&HelicalFinishing, &[], &[], &[], 7.5);
    same_moves(&at_zero, &moved);
    assert!(messages(&at_zero).contains("X 0.000"));
    assert!(
        messages(&moved).contains("X -7.500"),
        "{}",
        messages(&moved)
    );

    // A face the held region keeps the tool from (the held-face warning).
    let job = short_tabs();
    let keep_out = [(30.5, 40.0)];
    let at_zero = job.path_kept(&HelicalFinishing, &[], &[], &keep_out);
    let moved = job.path_framed(&HelicalFinishing, &[], &[], &keep_out, 10.0);
    same_moves(&at_zero, &moved);
    assert!(
        messages(&at_zero).contains("X 31.589"),
        "{}",
        messages(&at_zero)
    );
    assert!(
        messages(&moved).contains("X 21.589"),
        "{}",
        messages(&moved)
    );
    assert!(!messages(&moved).contains("31.589"), "{}", messages(&moved));
}

/// A mesh part whose part-only rays meet nothing: the thin probe drops onto
/// it, but no ray along the tool's line gives an interval under the drop,
/// as where a boundary lies within the probe's footprint of a sampled plane
/// (CodeRabbit on #986, issue #1011).
#[derive(Debug)]
struct RayBlind(MeshSurface);

impl SurfaceSource for RayBlind {
    fn bounds(&self) -> openchuck_types::geometry::Aabb {
        self.0.bounds()
    }
    fn project(&self, p: Point3) -> Option<openchuck_path::SurfacePoint> {
        self.0.project(p)
    }
    fn cast_ray(
        &self,
        o: Point3,
        d: openchuck_types::geometry::UnitVec3,
        max: f64,
    ) -> Option<openchuck_path::RayHit> {
        self.0.cast_ray(o, d, max)
    }
    fn tessellation(&self) -> &TriangleMesh {
        self.0.tessellation()
    }
    fn drop_tool(
        &self,
        profile: &RevolvedProfile,
        line: &openchuck_path::ToolLine,
    ) -> Option<openchuck_path::Contact> {
        self.0.drop_tool(profile, line)
    }
    fn drop_tool_above(
        &self,
        profile: &RevolvedProfile,
        line: &openchuck_path::ToolLine,
        at_least: f64,
    ) -> Option<openchuck_path::Contact> {
        self.0.drop_tool_above(profile, line, at_least)
    }
    fn drop_accuracy(&self) -> f64 {
        self.0.drop_accuracy()
    }
    fn cast_ray_on_part(
        &self,
        _: Point3,
        _: openchuck_types::geometry::UnitVec3,
        _: f64,
    ) -> Option<openchuck_path::RayHit> {
        None
    }
}

#[test]
fn req_op_04_req_nfr_07_a_free_end_is_not_faced_to_the_axis_without_ray_evidence() {
    // Issue #1011: where the thin probe meets the part at a plane but the
    // ray along the tool's line finds no material under it, the end's inner
    // edge there is not taken to be the axis. The probe's drop bounds it, so
    // no layer goes below where the part was met.
    let mut job = off_axis_job(&pin_at(90.0), false);
    job.surface = Box::new(RayBlind(MeshSurface::new(&pin_at(90.0)).unwrap()));
    let path = job.path(&HelicalFinishing, &[("stepdown", 0.5)]);
    let lowest = moves_at(&path, NEAR_END)
        .iter()
        .map(|(_, b)| height_of(b))
        .fold(f64::INFINITY, f64::min);
    // The pin at 90 degrees comes no nearer the axis than its own nearest
    // point; the old fallback faced the end down to the axis.
    let nearest = pin_at(90.0)
        .vertices
        .iter()
        .filter(|v| v.x.abs() < 1e-9)
        .map(|v| v.y.hypot(v.z))
        .fold(f64::INFINITY, f64::min);
    // The end is still faced, down to where the probe met the part (the
    // pin's top along each line), never below the part's nearest point.
    assert!(lowest.is_finite(), "the end is not faced");
    assert!(lowest >= nearest - TOLERANCE, "{lowest} below {nearest}");
}

#[test]
fn req_op_04_req_nfr_07_a_free_end_met_only_by_the_probe_stays_a_stepdown_off_the_axis() {
    // Issue #1083 item 1, the owner's answer B (30 Nov 2026, relayed): where
    // the end's nearest sample comes from the probe alone (no ray under it),
    // the grid rule still sets the last layer, but it never reaches the
    // axis: with a drop under one Stepdown the last layer is one Stepdown
    // above the axis. The note says the probe met it, not that it is the
    // face's nearest point (item 2).
    let stepdown = 8.0;
    let mut job = off_axis_job(&pin_at(90.0), false);
    job.surface = Box::new(RayBlind(MeshSurface::new(&pin_at(90.0)).unwrap()));
    let path = job.path(&HelicalFinishing, &[("stepdown", stepdown)]);
    let lowest = moves_at(&path, NEAR_END)
        .iter()
        .map(|(_, b)| height_of(b))
        .fold(f64::INFINITY, f64::min);
    assert!(lowest.is_finite(), "the end is not faced");
    // Before the change the last layer here was the axis (0.000).
    assert!(
        (lowest - stepdown).abs() < 1e-6,
        "the last layer is at {lowest}, not one Stepdown ({stepdown}) above the axis: {}",
        messages(&path)
    );
    let text = messages(&path);
    assert!(
        text.contains("the probe meets it") && !text.contains("its nearest point is"),
        "{text}"
    );
}
