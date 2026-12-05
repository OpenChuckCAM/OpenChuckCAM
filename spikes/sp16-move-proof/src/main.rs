// SPDX-License-Identifier: AGPL-3.0-or-later
//! SP-16 (decision record 0730): replays moves the Thorough gouge check of
//! simultaneous finishing examined, logged by the spike's product patch
//! (`OCC_MOVELOG`), through cheaper move proofs, and judges them with
//! decision 0255's checker. Throwaway; never merged.
//!
//! Candidates:
//! - O4a (measure C): second-order stretches, each asked as one swept,
//!   turning gap query of the product, with the allowance less the
//!   stretch's sagitta.
//! - O4b (measure C): the swept tool (the hull of a stretch's two poses,
//!   grown by its sagitta) separated by GJK from per-triangle slabs.
//! - O5a (tool-side measure): the swept tool shrunk by the tolerance,
//!   separated by GJK from the triangles (lane B's prototype, rebuilt).
//! - O5b (tool-side measure): one drop of the tool shrunk by the tolerance
//!   per sample, with today's sampling rule.
#![allow(clippy::many_single_char_names, clippy::too_many_lines)]

use std::cell::RefCell;
use std::time::Instant;

thread_local! {
    static DEBUG_SURF: RefCell<Option<MeshSurface>> = const { RefCell::new(None) };
}

use openchuck_path::surface::SurfaceSource;
use openchuck_path::{GapQuery, MeshSurface, Rotation, ToolLine};
use openchuck_testkit::contact::{ConvexTool, Geometry, Settings};
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::profile::RevolvedProfile;
use openchuck_types::tool::{Tool, ToolShape};
use openchuck_types::units::Millimetres;

mod gjk;
use gjk::{V, add, cross, dot, len, mul, sub};

/// The product's layer, as a multiple of the allowance (`simultaneous::LAYER`).
const LAYER: f64 = 1.25;

/// A logged move: the motion of `simultaneous::Plan::gouges_between`.
#[derive(Clone, Debug)]
struct Move {
    allowed: f64,
    t0: V,
    sweep: V,
    axis: V,
    rp: V,
    rd: V,
    angle: f64,
    travel: f64,
    failed: bool,
    nanos: f64,
}

fn turn(v: V, n: V, a: f64) -> V {
    let along = mul(n, dot(v, n));
    let (s, c) = a.sin_cos();
    add(add(along, mul(sub(v, along), c)), mul(cross(n, v), s))
}

impl Move {
    /// The tool's tip and axis at the fraction `f` (the product's `part`).
    fn pose(&self, f: f64) -> (V, V) {
        let start = add(self.t0, mul(self.sweep, f));
        if self.angle == 0.0 {
            return (start, self.axis);
        }
        (
            add(self.rp, turn(sub(start, self.rp), self.rd, f * self.angle)),
            turn(self.axis, self.rd, f * self.angle),
        )
    }

    /// The product's line and query for the part of the move from `f0` to
    /// `f1`, with `limit` and acceptance `accept`.
    fn query(&self, f0: f64, f1: f64, limit: f64, accept: f64) -> (ToolLine, GapQuery) {
        let (tip, axis) = self.pose(f0);
        let shift = if self.angle == 0.0 {
            mul(self.sweep, f1 - f0)
        } else {
            turn(mul(self.sweep, f1 - f0), self.rd, f0 * self.angle)
        };
        let mut q = GapQuery::swept(Vec3::new(shift[0], shift[1], shift[2]), limit).accept_above(accept);
        if self.angle != 0.0 {
            q = q.rotating(Rotation {
                point: p3(self.rp),
                axis: UnitVec3::new(v3(self.rd)).unwrap(),
                angle: (f1 - f0) * self.angle,
            });
        }
        (
            ToolLine {
                origin: p3(tip),
                axis: UnitVec3::new(v3(axis)).unwrap(),
            },
            q,
        )
    }
}

fn p3(v: V) -> Point3 {
    Point3::new(v[0], v[1], v[2])
}
fn v3(v: V) -> Vec3 {
    Vec3::new(v[0], v[1], v[2])
}

fn read_moves(path: &str) -> Vec<Move> {
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .filter(|l| l.starts_with("M "))
        .map(|l| {
            let w: Vec<&str> = l.split_whitespace().collect();
            let f = |i: usize| w[i].parse::<f64>().unwrap();
            Move {
                allowed: f(1),
                t0: [f(3), f(4), f(5)],
                sweep: [f(6), f(7), f(8)],
                axis: [f(9), f(10), f(11)],
                rp: [f(12), f(13), f(14)],
                rd: [f(15), f(16), f(17)],
                angle: f(18),
                travel: f(19),
                failed: w[20] == "1",
                nanos: f(22),
            }
        })
        .collect()
}

/// A mesh and each triangle's error (zero for an STL).
struct Part {
    mesh: TriangleMesh,
    errors: Vec<f64>,
    largest: f64,
}

fn read_part(path: &str) -> Part {
    let mut mesh = TriangleMesh::default();
    let mut errors = Vec::new();
    if path.ends_with(".stl") {
        let bytes = std::fs::read(path).unwrap();
        let count = u32::from_le_bytes(bytes[80..84].try_into().unwrap()) as usize;
        for t in 0..count {
            let base = 84 + 50 * t + 12;
            let mut ids = [0u32; 3];
            for (k, id) in ids.iter_mut().enumerate() {
                let at = |o: usize| {
                    let i = base + 12 * k + o;
                    f64::from(f32::from_le_bytes(bytes[i..i + 4].try_into().unwrap()))
                };
                mesh.vertices.push(Point3::new(at(0), at(4), at(8)));
                *id = u32::try_from(mesh.vertices.len() - 1).unwrap();
            }
            mesh.triangles.push(ids);
            errors.push(0.0);
        }
    } else {
        for l in std::fs::read_to_string(path).unwrap().lines() {
            if l.starts_with('#') {
                continue;
            }
            let v: Vec<f64> = l.split_whitespace().map(|x| x.parse().unwrap()).collect();
            let mut ids = [0u32; 3];
            for (k, id) in ids.iter_mut().enumerate() {
                mesh.vertices.push(Point3::new(v[3 * k], v[3 * k + 1], v[3 * k + 2]));
                *id = u32::try_from(mesh.vertices.len() - 1).unwrap();
            }
            mesh.triangles.push(ids);
            errors.push(v[9]);
        }
    }
    let largest = errors.iter().copied().fold(0.0, f64::max);
    Part {
        mesh,
        errors,
        largest,
    }
}

/// The cutting part of a tool: a flat end or a ball, `radius` and `flute`.
#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub ball: bool,
    pub radius: f64,
    pub flute: f64,
}

impl Shape {
    fn tool(self, radius: f64, flute: f64) -> Tool {
        Tool {
            shape: if self.ball {
                ToolShape::BallEnd
            } else {
                ToolShape::FlatEnd
            },
            diameter: Millimetres(2.0 * radius),
            flute_length: Millimetres(flute),
            overall_length: Millimetres(flute + 10.0),
            shank_diameter: Millimetres(2.0 * radius),
            flute_count: 2,
            material: None,
            centre_cutting: None,
            stick_out: None,
        }
    }
    fn profile(self) -> RevolvedProfile {
        self.tool(self.radius, self.flute).profile().unwrap()
    }
}

#[derive(Default, Clone)]
struct Work {
    /// The corners of the last item a test found not separated, and how.
    last: Option<(Vec<V>, Option<bool>)>,
    stretches: u64,
    queries: u64,
    gjk: u64,
    tris: u64,
    undecided: u64,
}

/// The sagitta of a stretch `df` of `m`: how far any point of a tool within
/// `rho` of the turn's line leaves the chord between its two ends.
fn sagitta(m: &Move, df: f64, rho: f64) -> f64 {
    let s = len(m.sweep);
    df * df / 8.0 * (m.angle * m.angle * rho + 2.0 * m.angle.abs() * s)
}

/// The furthest a point of the tool that can meet the part is from the
/// turn's line: the part's reach plus the layer and the shift.
fn reach(m: &Move, part_reach: f64) -> f64 {
    part_reach + LAYER * m.allowed + len(m.sweep)
}

fn part_reach(part: &Part, rp: V, rd: V) -> f64 {
    let mut r = 0.0f64;
    for v in &part.mesh.vertices {
        let d = sub([v.x, v.y, v.z], rp);
        r = r.max(len(sub(d, mul(rd, dot(d, rd)))));
    }
    r
}

/// How much of the allowance the sagitta may take before a stretch is halved
/// (`SP16_E_SHARE`, 0.25 by default).
fn e_share() -> f64 {
    static S: std::sync::OnceLock<f64> = std::sync::OnceLock::new();
    *S.get_or_init(|| std::env::var("SP16_E_SHARE").ok().and_then(|s| s.parse().ok()).unwrap_or(0.25))
}
/// The shortest stretch a candidate halves to, in mm of travel.
const MIN_TRAVEL: f64 = 2e-3;
/// The most stretches a move may take.
const MAX_STRETCHES: u64 = 4096;

/// O4a: second-order stretches, each one swept turning query of the product.
fn o4a(m: &Move, surf: &MeshSurface, part: &Part, profile: &RevolvedProfile, rho: f64, w: &mut Work) -> bool {
    let limit = LAYER * m.allowed;
    let mut stack = vec![(0.0f64, 1.0f64)];
    let start = w.stretches;
    while let Some((fa, fb)) = stack.pop() {
        let df = fb - fa;
        let e = sagitta(m, df, rho);
        if e > e_share() * m.allowed {
            let fm = 0.5 * (fa + fb);
            stack.push((fm, fb));
            stack.push((fa, fm));
            continue;
        }
        w.stretches += 1;
        let allowance = m.allowed - e;
        let (line, q) = m.query(fa, fb, limit, -allowance);
        w.queries += 1;
        let g = surf.tool_gap_with(profile, &line, &q, &|i| part.errors.get(i as usize).copied().unwrap_or(0.0), part.largest);
        if g.is_none_or(|g| g.lower >= -allowance) {
            continue;
        }
        if df * m.travel < MIN_TRAVEL || w.stretches - start > MAX_STRETCHES {
            return false;
        }
        let fm = 0.5 * (fa + fb);
        stack.push((fm, fb));
        stack.push((fa, fm));
    }
    true
}

/// O5a: the swept tool shrunk by the allowance less each triangle's error,
/// separated from the triangles.
fn o5a(m: &Move, bvh: &gjk::Bvh, shape: Shape, rho: f64, w: &mut Work) -> bool {
    let mut stack = vec![(0.0f64, 1.0f64)];
    let start = w.stretches;
    while let Some((fa, fb)) = stack.pop() {
        let df = fb - fa;
        let e = sagitta(m, df, rho);
        if e > e_share() * m.allowed {
            let fm = 0.5 * (fa + fb);
            stack.push((fm, fb));
            stack.push((fa, fm));
            continue;
        }
        w.stretches += 1;
        let (ta, aa) = m.pose(fa);
        let (tb, ab) = m.pose(fb);
        let body = gjk::Body {
            a: gjk::Pose { tip: ta, axis: aa },
            b: gjk::Pose { tip: tb, axis: ab },
            shape,
            // The rounding margin of the record: a micrometre's thousandth.
            grow: e + 1e-9,
        };
        if bvh.clear(&body, m.allowed, w) {
            continue;
        }
        if df * m.travel < MIN_TRAVEL || w.stretches - start > MAX_STRETCHES {
            return false;
        }
        let fm = 0.5 * (fa + fb);
        stack.push((fm, fb));
        stack.push((fa, fm));
    }
    true
}

/// O4b: the swept tool, grown by the sagitta, separated from each
/// triangle's measure-C slab.
fn o4b(m: &Move, slabs: &gjk::Slabs, shape: Shape, rho: f64, w: &mut Work) -> bool {
    let mut stack = vec![(0.0f64, 1.0f64)];
    let start = w.stretches;
    while let Some((fa, fb)) = stack.pop() {
        let df = fb - fa;
        let e = sagitta(m, df, rho);
        if e > e_share() * m.allowed {
            let fm = 0.5 * (fa + fb);
            stack.push((fm, fb));
            stack.push((fa, fm));
            continue;
        }
        w.stretches += 1;
        let (ta, aa) = m.pose(fa);
        let (tb, ab) = m.pose(fb);
        let body = gjk::Body {
            a: gjk::Pose { tip: ta, axis: aa },
            b: gjk::Pose { tip: tb, axis: ab },
            shape,
            grow: e + 1e-9,
        };
        if slabs.clear(&body, w) {
            continue;
        }
        if std::env::var_os("SP16_DEBUG").is_some() {
            let (line, q) = m.query(fa, fa, LAYER * m.allowed, -m.allowed);
            let surf = DEBUG_SURF.with(|s| s.borrow().as_ref().map(|s| s.tool_gap(&shape.profile(), &line, &GapQuery::pose(q.limit))));
            eprintln!("o4b fails stretch {fa:.4}..{fb:.4} e {e:.2e}: item {:?}; product pose gap at fa {:?}", w.last, surf);
        }
        if df * m.travel < MIN_TRAVEL || w.stretches - start > MAX_STRETCHES {
            return false;
        }
        let fm = 0.5 * (fa + fb);
        stack.push((fm, fb));
        stack.push((fa, fm));
    }
    true
}

/// O5b: one drop of the tool shrunk by the allowance (less the largest
/// triangle error) per sample, spaced by today's rule: samples a share of
/// the allowance apart in travel, the shrunk tool grown back by half the
/// spacing; a failed sample is asked again finer.
fn o5b(m: &Move, surf: &MeshSurface, part: &Part, shape: Shape, w: &mut Work) -> bool {
    let room = m.allowed - part.largest;
    // Growths as the product's (a half, then each a quarter), of the room.
    let mut growth = 0.5 * room;
    let mut todo: Vec<(f64, f64)> = vec![(0.0, 1.0)];
    for _level in 0..4 {
        let erode = room - growth;
        let tool = shape.tool(shape.radius - erode, shape.flute).profile().unwrap();
        let mut next = Vec::new();
        for (f0, f1) in todo {
            let n = ((f1 - f0) * m.travel / (2.0 * growth)).ceil().max(1.0);
            let count = n as u64;
            if w.queries > 2_000_000 {
                return false;
            }
            let step = (f1 - f0) / n;
            for k in 0..count {
                let f = f0 + step * (k as f64 + 0.5);
                let (tip, axis) = m.pose(f);
                // The shrunk tool's tip is `erode` up its axis.
                let line = ToolLine {
                    origin: p3(add(tip, mul(axis, erode))),
                    axis: UnitVec3::new(v3(axis)).unwrap(),
                };
                w.queries += 1;
                let clear = surf.drop_tool(&tool, &line).is_none_or(|c| c.offset <= 0.0);
                if !clear {
                    next.push((f - 0.5 * step, f + 0.5 * step));
                }
            }
        }
        if next.is_empty() {
            return true;
        }
        todo = next;
        growth *= 0.25;
    }
    false
}

fn quantiles(mut v: Vec<f64>) -> (f64, f64, f64) {
    if v.is_empty() {
        return (0.0, 0.0, 0.0);
    }
    v.sort_by(f64::total_cmp);
    let q = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
    (q(0.5), q(0.9), q(1.0))
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("slabtest") {
        slab_test();
        return;
    }
    if args.get(1).map(String::as_str) == Some("threads") {
        threads_cmd(&args[2..]);
        return;
    }
    if args.get(1).map(String::as_str) == Some("brute") {
        brute_cmd(&args[2..]);
        return;
    }
    if args.get(1).map(String::as_str) == Some("pose") {
        pose_cmd(&args[2..]);
        return;
    }
    if args.get(1).map(String::as_str) == Some("judge") {
        judge_cmd(&args[2..]);
        return;
    }
    if args.get(1).map(String::as_str) == Some("ratio") {
        gjk::ratio_test(&args[2..]);
        return;
    }
    let (part_path, log, tool_kind, cands) = (&args[1], &args[2], &args[3], &args[4]);
    let limit: usize = args.get(5).map_or(usize::MAX, |s| s.parse().unwrap());
    let judge: usize = args.get(6).map_or(0, |s| s.parse().unwrap());
    let shape = Shape {
        ball: tool_kind == "ball",
        radius: 1.5,
        flute: 16.0,
    };
    let part = read_part(part_path);
    let mut moves = read_moves(log);
    moves.truncate(limit);
    eprintln!(
        "triangles {} largest error {:.6} moves {} (product failed {})",
        part.mesh.triangles.len(),
        part.largest,
        moves.len(),
        moves.iter().filter(|m| m.failed).count()
    );
    let (rp, rd) = moves
        .iter()
        .find(|m| m.angle != 0.0)
        .map_or(([0.0; 3], [1.0, 0.0, 0.0]), |m| (m.rp, m.rd));
    let reach0 = part_reach(&part, rp, rd);
    let surf = MeshSurface::new(&part.mesh).unwrap();
    DEBUG_SURF.with(|s| *s.borrow_mut() = MeshSurface::new(&part.mesh).ok());
    let profile = shape.profile();
    let bvh = gjk::Bvh::build(&part);
    let slabs = cands.contains("o4b").then(|| gjk::Slabs::build(&part, moves[0].allowed));
    let prod: Vec<f64> = moves.iter().map(|m| m.nanos / 1e3).collect();
    let (pm, p9, px) = quantiles(prod.clone());
    let pfail = moves.iter().filter(|m| m.failed).count();
    println!(
        "product (tier B): {} moves, failed {pfail}, {:.1} s single thread; per move median {pm:.0} us p90 {p9:.0} us max {px:.0} us",
        moves.len(),
        prod.iter().sum::<f64>() / 1e6
    );
    for cand in cands.split(',') {
        let mut verdicts = Vec::with_capacity(moves.len());
        let mut times = Vec::with_capacity(moves.len());
        let mut work = Work::default();
        let all = Instant::now();
        for m in &moves {
            let rho = reach(m, reach0);
            let t = Instant::now();
            let ok = match cand {
                "o4a" => o4a(m, &surf, &part, &profile, rho, &mut work),
                "o4b" => o4b(m, slabs.as_ref().unwrap(), shape, rho, &mut work),
                "o5a" => o5a(m, &bvh, shape, rho, &mut work),
                "o5b" => o5b(m, &surf, &part, shape, &mut work),
                _ => panic!("candidate {cand}"),
            };
            times.push(t.elapsed().as_secs_f64() * 1e6);
            verdicts.push(ok);
        }
        let secs = all.elapsed().as_secs_f64();
        let failed = verdicts.iter().filter(|v| !**v).count();
        let both = moves.iter().zip(&verdicts).filter(|(m, v)| m.failed && !**v).count();
        let only_c = moves.iter().zip(&verdicts).filter(|(m, v)| !m.failed && !**v).count();
        let only_p = moves.iter().zip(&verdicts).filter(|(m, v)| m.failed && **v).count();
        let (cm, c9, cx) = quantiles(times.clone());
        // Per move against the product on the same move.
        let ratios: Vec<f64> = times.iter().zip(&prod).map(|(c, p)| c / p.max(1e-3)).collect();
        let (rm, r9, rx) = quantiles(ratios);
        println!(
            "{cand}: {:.2} s single thread ({:.1}% of the product's); per move median {cm:.0} us p90 {c9:.0} us max {cx:.0} us; ratio to the product's per move median {rm:.3} p90 {r9:.3} max {rx:.3}",
            secs,
            100.0 * secs * 1e6 / prod.iter().sum::<f64>()
        );
        println!(
            "{cand}: failed {failed}; both failed {both}; only the candidate {only_c}; only the product {only_p}; stretches {} queries {} gjk iterations {} triangle tests {} undecided {}",
            work.stretches, work.queries, work.gjk, work.tris, work.undecided
        );
        if judge > 0 {
            judge_moves(cand, &part, shape, &moves, &verdicts, judge);
        }
        if let Ok(dir) = std::env::var("SP16_VERDICTS") {
            let lines: Vec<String> = verdicts.iter().map(|v| u8::from(*v).to_string()).collect();
            std::fs::write(format!("{dir}/{cand}.verdicts"), lines.join("\n")).unwrap();
        }
    }
}

/// Judges up to `n` moves the candidate proved and `n` it failed, spread
/// over the log, with the checker at 64 poses (record 0730, criterion 1):
/// in the candidate's own measure, measure C by `face_gap` (O4) or the
/// tool-side measure by `clearance` (O5).
fn judge_moves(cand: &str, part: &Part, shape: Shape, moves: &[Move], verdicts: &[bool], n: usize) {
    let geom = Geometry::of_mesh(&part.mesh).unwrap();
    let tool = ConvexTool::new(&shape.profile()).unwrap();
    let measure_c = cand.starts_with("o4");
    for pass in [true, false] {
        let idx: Vec<usize> = (0..moves.len()).filter(|&i| verdicts[i] == pass).collect();
        let step = (idx.len() / n.max(1)).max(1);
        let (mut checked, mut deeper, mut errs, mut worst) = (0usize, 0usize, 0usize, f64::INFINITY);
        let mut shallow = 0usize;
        let t = Instant::now();
        for &i in idx.iter().step_by(step).take(n) {
            let m = &moves[i];
            // The allowance against each measure: the STEP's triangles' error
            // is the product's to keep (it shrinks the tool by it).
            let allow = m.allowed - part.largest;
            let settings = Settings {
                margin: 1.0,
                tolerance: 2e-4,
                budget: if measure_c { 200_000 } else { 4_000_000 },
            };
            let mut deepest = f64::INFINITY;
            let mut lower = f64::INFINITY;
            for k in 0..64 {
                let (tip, axis) = m.pose(f64::from(k) / 63.0);
                let r = if measure_c {
                    geom.face_gap(&tool, p3(tip), v3(axis), LAYER * m.allowed, m.allowed, &settings)
                } else {
                    geom.clearance(&tool, p3(tip), v3(axis), &settings)
                };
                match r {
                    Ok(b) => {
                        if b.upper < deepest {
                            deepest = b.upper;
                        }
                        lower = lower.min(b.lower);
                    }
                    Err(_) => errs += 1,
                }
            }
            checked += 1;
            worst = worst.min(deepest);
            if pass {
                // A proved move with a pose shown deeper than allowed is unsound.
                if deepest < -allow - 1e-6 && lower < -allow {
                    deeper += 1;
                    println!("  UNSOUND {cand} move {i}: deepest {deepest:.6} lower {lower:.6} allowed {allow:.6}");
                }
            } else if deepest < -allow {
                deeper += 1;
            } else {
                shallow += 1;
            }
        }
        if pass {
            println!(
                "  judge {cand} proved: {checked} moves x 64 poses in {:.1} s: deepest {worst:.6}; shown deeper than allowed {deeper}; checker errors {errs}",
                t.elapsed().as_secs_f64()
            );
        } else {
            println!(
                "  judge {cand} failed: {checked} moves x 64 poses in {:.1} s: with a pose deeper than allowed {deeper}; none sampled deeper {shallow}; deepest {worst:.6}; checker errors {errs}",
                t.elapsed().as_secs_f64()
            );
        }
    }
}

/// A plane z = 0 of two triangles; a flat end and a ball at heights over
/// and under it: O4b and O5a must agree with the plain answer.
fn slab_test() {
    let s = 20.0;
    let mesh = TriangleMesh {
        vertices: [[-s, -s, 0.0], [s, -s, 0.0], [s, s, 0.0], [-s, s, 0.0]]
            .iter()
            .map(|p| Point3::new(p[0], p[1], p[2]))
            .collect(),
        triangles: vec![[0, 1, 2], [0, 2, 3]],
    };
    let part = Part { errors: vec![0.0; 2], largest: 0.0, mesh };
    let slabs = gjk::Slabs::build(&part, 0.01);
    let bvh = gjk::Bvh::build(&part);
    for ball in [false, true] {
        let shape = Shape { ball, radius: 1.5, flute: 16.0 };
        for z in [0.005, 0.0, -0.005, -0.009, -0.011, -0.02, -0.5] {
            for lean in [0.0f64, 20.0] {
                let l = lean.to_radians();
                let axis = [l.sin(), 0.0, l.cos()];
                // The lowest point of the tool at height z.
                let low = if ball { 0.0 } else { 1.5 * l.sin() };
                let tip = [0.3, 0.2, z + low];
                let p = gjk::Pose { tip, axis };
                let body = gjk::Body { a: p, b: p, shape, grow: 0.0 };
                let mut w = Work::default();
                let c = slabs.clear(&body, &mut w);
                let t = bvh.clear(&body, 0.01, &mut w);
                println!("ball {ball} lean {lean} lowest {z}: O4b clear {c}, O5a clear {t} (undecided {})", w.undecided);
            }
        }
    }
}

/// `judge <part> <moves> <flat|ball> <c|t> <verdicts> <class> <n>`: the
/// checker at 64 poses of up to `n` moves of a class, spread over the log,
/// on four threads. Classes: `pass` (the candidate proved), `pass_prodfail`
/// (proved where the product failed), `fail` (the candidate failed),
/// `fail_prodpass` (failed where the product proved).
fn judge_cmd(a: &[String]) {
    let part = read_part(&a[0]);
    let moves = read_moves(&a[1]);
    let shape = Shape { ball: a[2] == "ball", radius: 1.5, flute: 16.0 };
    let measure_c = a[3] == "c";
    // `p`: the product's own pose query (measure C, not independent).
    let by_product = a[3] == "p";
    let verdicts: Vec<bool> = std::fs::read_to_string(&a[4]).unwrap().lines().map(|l| l == "1").collect();
    let class = a[5].as_str();
    let n: usize = a[6].parse().unwrap();
    let idx: Vec<usize> = (0..verdicts.len())
        .filter(|&i| match class {
            "pass" => verdicts[i],
            "pass_prodfail" => verdicts[i] && moves[i].failed,
            "fail" => !verdicts[i],
            "fail_prodpass" => !verdicts[i] && !moves[i].failed,
            _ => panic!("class {class}"),
        })
        .collect();
    let total = idx.len();
    let step = (total / n.max(1)).max(1);
    let chosen: Vec<usize> = idx.into_iter().step_by(step).take(n).collect();
    let tool = ConvexTool::new(&shape.profile()).unwrap();
    let profile = shape.profile();
    let surf = MeshSurface::new(&part.mesh).unwrap();
    let t = Instant::now();
    let results: Vec<(usize, f64, f64, usize)> = std::thread::scope(|sc| {
        let chunks: Vec<Vec<usize>> = (0..4).map(|k| chosen.iter().copied().skip(k).step_by(4).collect()).collect();
        let hs: Vec<_> = chunks
            .into_iter()
            .map(|c| {
                let (tool, moves, part, surf, profile) = (&tool, &moves, &part, &surf, &profile);
                sc.spawn(move || {
                    c.into_iter()
                        .map(|i| {
                            let m = &moves[i];
                            // The checker gets the triangles within the tool's
                            // reach of the move (its box over the move, grown
                            // by 0.5 mm): it is independent of the candidates,
                            // and much faster than on the whole mesh.
                            let geom = if by_product { None } else { Some(Geometry::of_mesh(&crop(part, m, shape)).unwrap()) };
                            let settings = Settings { margin: 1.0, tolerance: judge_tol(), budget: if measure_c { 50_000 } else { 1_000_000 } };
                            let (mut up, mut lo, mut errs) = (f64::INFINITY, f64::INFINITY, 0usize);
                            let poses = judge_poses();
                            for k in 0..poses {
                                let (tip, axis) = m.pose(f64::from(k) / f64::from(poses - 1));
                                let r = if by_product {
                                    let line = ToolLine { origin: p3(tip), axis: UnitVec3::new(v3(axis)).unwrap() };
                                    surf.tool_gap_with(profile, &line, &GapQuery::pose(LAYER * m.allowed), &|i| part.errors.get(i as usize).copied().unwrap_or(0.0), part.largest)
                                        .map(|g| (g.upper, g.lower))
                                        .ok_or(())
                                } else if measure_c {
                                    geom.as_ref().unwrap().face_gap(tool, p3(tip), v3(axis), LAYER * m.allowed, m.allowed, &settings).map(|b| (b.upper, b.lower)).map_err(|_| ())
                                } else {
                                    geom.as_ref().unwrap().clearance(tool, p3(tip), v3(axis), &settings).map(|b| (b.upper, b.lower)).map_err(|_| ())
                                };
                                match r {
                                    Ok((u, l)) => {
                                        up = up.min(u);
                                        lo = lo.min(l);
                                    }
                                    Err(()) => errs += 1,
                                }
                            }
                            (i, up, lo, errs)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    let allow = moves.first().map_or(0.01, |m| m.allowed);
    let shown = results.iter().filter(|r| r.1 < -allow).count();
    let proven_deeper = results.iter().filter(|r| r.1 < -allow && r.2 < -allow).count();
    let within_err = results.iter().filter(|r| r.1 < -(allow - part.largest)).count();
    let errs: usize = results.iter().map(|r| r.3).sum();
    let deepest = results.iter().map(|r| r.1).fold(f64::INFINITY, f64::min);
    println!(
        "judge {} class {class}: {} of {total} moves x {} poses (checker tolerance {} mm) in {:.0} s; deepest {deepest:.6}; a pose deeper than the allowance {allow}: {shown} (both bounds {proven_deeper}); deeper than the allowance less the largest triangle error: {within_err}; checker errors {errs}",
        if by_product { "measure C (the product's pose query, not independent)" } else if measure_c { "measure C (face_gap)" } else { "tool-side (clearance)" },
        results.len(),
        judge_poses(),
        judge_tol(),
        t.elapsed().as_secs_f64()
    );
    for r in results.iter().filter(|r| r.1 < -(allow - part.largest)).take(8) {
        println!("  move {} deepest {:.6} lower {:.6}", r.0, r.1, r.2);
    }
}

fn judge_poses() -> u32 {
    std::env::var("SP16_POSES").ok().and_then(|s| s.parse().ok()).unwrap_or(64)
}
fn judge_tol() -> f64 {
    std::env::var("SP16_JUDGE_TOL").ok().and_then(|s| s.parse().ok()).unwrap_or(5e-4)
}

/// The triangles whose boxes meet the tool's box over the move, grown by
/// 0.5 mm.
fn crop(part: &Part, m: &Move, shape: Shape) -> TriangleMesh {
    let reach = shape.flute + shape.radius + 0.5;
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    for k in 0..=32 {
        let (tip, _) = m.pose(f64::from(k) / 32.0);
        for j in 0..3 {
            lo[j] = lo[j].min(tip[j] - reach);
            hi[j] = hi[j].max(tip[j] + reach);
        }
    }
    let mut out = TriangleMesh::default();
    for i in 0..part.mesh.triangles.len() {
        let Some(t) = part.mesh.triangle(i) else { continue };
        let c = |p: &Point3| [p.x, p.y, p.z];
        let out_of = (0..3).any(|j| t.iter().all(|p| c(p)[j] > hi[j]) || t.iter().all(|p| c(p)[j] < lo[j]));
        if out_of {
            continue;
        }
        let base = u32::try_from(out.vertices.len()).unwrap();
        out.vertices.extend_from_slice(&t);
        out.triangles.push([base, base + 1, base + 2]);
    }
    out
}

/// `pose <part> <moves> <flat|ball> <move>`: at 64 poses of one move, the
/// product's pose query and the checker's face_gap (whole mesh, fine).
fn pose_cmd(a: &[String]) {
    let part = read_part(&a[0]);
    let moves = read_moves(&a[1]);
    let shape = Shape { ball: a[2] == "ball", radius: 1.5, flute: 16.0 };
    let m = &moves[a[3].parse::<usize>().unwrap()];
    let profile = shape.profile();
    let surf = MeshSurface::new(&part.mesh).unwrap();
    let geom = Geometry::of_mesh(&crop(&part, m, shape)).unwrap();
    let tool = ConvexTool::new(&profile).unwrap();
    let settings = Settings { margin: 1.0, tolerance: 1e-5, budget: 2_000_000 };
    for k in 0..64 {
        let f = f64::from(k) / 63.0;
        let (tip, axis) = m.pose(f);
        let line = ToolLine { origin: p3(tip), axis: UnitVec3::new(v3(axis)).unwrap() };
        let g = surf.tool_gap_with(&profile, &line, &GapQuery::pose(LAYER * m.allowed), &|i| part.errors.get(i as usize).copied().unwrap_or(0.0), part.largest);
        let c = geom.face_gap(&tool, p3(tip), v3(axis), LAYER * m.allowed, m.allowed, &settings);
        if g.is_some_and(|g| g.upper < -m.allowed) || k % 16 == 0 {
            println!("f {f:.4}: product {:?}; checker {:?}", g.map(|g| (g.upper, g.lower, g.at)), c.map(|b| (b.upper, b.lower, b.at)));
        }
    }
}

/// `brute <part> <moves> <flat|ball> <move> <f>`: measure C at one pose by
/// brute force, with the product's clip rule (`gap::convex_neighbours`):
/// tool surface points sampled densely; for each face near the tool, the
/// deepest sample in its prism, no deeper than the layer, and at least the
/// allowance below every convex neighbour's plane. Prints the deepest faces.
fn brute_cmd(a: &[String]) {
    let part = read_part(&a[0]);
    let moves = read_moves(&a[1]);
    let shape = Shape { ball: a[2] == "ball", radius: 1.5, flute: 16.0 };
    let m = &moves[a[3].parse::<usize>().unwrap()];
    let f: f64 = a[4].parse().unwrap();
    let (tip, axis) = m.pose(f);
    let t = m.allowed;
    let layer = LAYER * t;
    // A frame round the axis.
    let u = {
        let c = if axis[0].abs() < 0.9 { [1.0, 0.0, 0.0] } else { [0.0, 1.0, 0.0] };
        let u = cross(axis, c);
        mul(u, 1.0 / len(u))
    };
    let v = cross(axis, u);
    let mut pts = Vec::new();
    let (nr, na) = (400, 1440);
    for i in 0..=nr {
        let r = shape.radius * f64::from(i) / f64::from(nr);
        for j in 0..na {
            let th = std::f64::consts::TAU * f64::from(j) / f64::from(na);
            let z = if shape.ball { shape.radius - (shape.radius * shape.radius - r * r).max(0.0).sqrt() } else { 0.0 };
            pts.push(add(add(tip, mul(axis, z)), add(mul(u, r * th.cos()), mul(v, r * th.sin()))));
        }
    }
    for i in 1..=200 {
        let z = shape.flute * f64::from(i) / 200.0;
        for j in 0..na {
            let th = std::f64::consts::TAU * f64::from(j) / f64::from(na);
            let z = if shape.ball { shape.radius + (shape.flute - shape.radius) * f64::from(i) / 200.0 } else { z };
            pts.push(add(add(tip, mul(axis, z)), add(mul(u, shape.radius * th.cos()), mul(v, shape.radius * th.sin()))));
        }
    }
    let tris: Vec<[V; 3]> = (0..part.mesh.triangles.len()).filter_map(|i| part.mesh.triangle(i).map(|t| t.map(|p| [p.x, p.y, p.z]))).collect();
    let key = |p: V| p.map(|x| (x + 0.0).to_bits());
    let mut at: std::collections::HashMap<[u64; 3], Vec<usize>> = std::collections::HashMap::new();
    for (i, tr) in tris.iter().enumerate() {
        for p in tr {
            at.entry(key(*p)).or_default().push(i);
        }
    }
    let scale = tris.iter().flatten().map(|p| p[0].abs().max(p[1].abs()).max(p[2].abs())).fold(1.0, f64::max);
    let eps = 1e-9 * scale;
    let normal = |tr: &[V; 3]| {
        let n = cross(sub(tr[1], tr[0]), sub(tr[2], tr[0]));
        let l = len(n);
        (l > 0.0).then(|| mul(n, 1.0 / l))
    };
    let mut found: Vec<(f64, usize, usize)> = Vec::new();
    for (i, tr) in tris.iter().enumerate() {
        if tr.iter().all(|p| len(sub(*p, tip)) > shape.flute + 3.0) {
            continue;
        }
        let Some(n) = normal(tr) else { continue };
        let h = dot(n, tr[0]);
        let mut clips = Vec::new();
        let mut others: Vec<usize> = tr.iter().filter_map(|p| at.get(&key(*p))).flatten().copied().filter(|j| *j != i).collect();
        others.sort_unstable();
        others.dedup();
        for j in others {
            let q = &tris[j];
            let Some(mm) = normal(q) else { continue };
            if dot(mm, n) > 1.0 - 1e-12 {
                continue;
            }
            let below = |p: &[V; 3], nn: V, hh: f64| p.iter().all(|c| dot(nn, *c) - hh <= eps);
            let hm = dot(mm, q[0]);
            if below(q, n, h) && below(tr, mm, hm) {
                clips.push((mm, hm - t));
            }
        }
        let (mut best, mut count) = (0.0f64, 0usize);
        for x in &pts {
            let d = h - dot(n, *x);
            // Deeper than the layer reads as the layer (record 0729, Terms:
            // Layer), unless `SP16_BRUTE_CAP` leaves such points out.
            if !(d > 0.0) || (std::env::var_os("SP16_BRUTE_CAP").is_some() && d > layer) {
                continue;
            }
            let d = d.min(layer);
            // In the prism.
            let inside = (0..3).all(|k| {
                let (a0, b0) = (tr[k], tr[(k + 1) % 3]);
                dot(cross(n, sub(b0, a0)), sub(*x, a0)) >= 0.0
            });
            if !inside || clips.iter().any(|(mm, b)| dot(*mm, *x) > *b) {
                continue;
            }
            count += 1;
            best = best.max(d);
        }
        if count > 0 {
            found.push((best, i, clips.len()));
        }
    }
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    println!("pose f {f}: {} tool samples; faces counting a sample: {}", pts.len(), found.len());
    for (d, i, c) in found.iter().take(8) {
        let tr = &tris[*i];
        println!("  face {i}: deepest counted {d:.6} (clips {c}) corners {:?}", tr);
    }
}

/// `threads <part> <moves> <flat|ball> <cand> <n> <out>`: the candidate's
/// verdicts with the moves shared over `n` threads (criterion 5), written
/// one a line to `out` in the log's order.
fn threads_cmd(a: &[String]) {
    let part = read_part(&a[0]);
    let moves = read_moves(&a[1]);
    let shape = Shape { ball: a[2] == "ball", radius: 1.5, flute: 16.0 };
    let cand = a[3].as_str();
    let n: usize = a[4].parse().unwrap();
    let (rp, rd) = moves.iter().find(|m| m.angle != 0.0).map_or(([0.0; 3], [1.0, 0.0, 0.0]), |m| (m.rp, m.rd));
    let reach0 = part_reach(&part, rp, rd);
    let bvh = gjk::Bvh::build(&part);
    let slabs = gjk::Slabs::build(&part, moves[0].allowed);
    let mut verdicts = vec![false; moves.len()];
    std::thread::scope(|sc| {
        let hs: Vec<_> = (0..n)
            .map(|k| {
                let (moves, bvh, slabs) = (&moves, &bvh, &slabs);
                sc.spawn(move || {
                    let mut w = Work::default();
                    (k..moves.len())
                        .step_by(n)
                        .map(|i| {
                            let m = &moves[i];
                            let rho = reach(m, reach0);
                            let ok = match cand {
                                "o4b" => o4b(m, slabs, shape, rho, &mut w),
                                "o5a" => o5a(m, bvh, shape, rho, &mut w),
                                _ => panic!("candidate {cand}"),
                            };
                            (i, ok)
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for h in hs {
            for (i, ok) in h.join().unwrap() {
                verdicts[i] = ok;
            }
        }
    });
    let lines: Vec<String> = verdicts.iter().map(|v| u8::from(*v).to_string()).collect();
    std::fs::write(&a[5], lines.join("\n")).unwrap();
}
