// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tests of the move proof (decision record 0752), each from the requirement
//! or the record it names: soundness against the independent checker of
//! decision 0255 (`face_gap`, measure C), decision 0211's flat-cutter
//! counterexample, the closed forms of 0255, the slabs' own reading of a
//! plane for every tool shape, and determinism at every thread count.

use super::*;
use openchuck_testkit::contact::{ContactError, ConvexTool, Geometry, Settings};
use openchuck_types::tool::{Tool, ToolShape};
use openchuck_types::units::{Degrees, Millimetres};
use proptest::prelude::*;

const LAYER_FACTOR: f64 = 1.25;

fn tool(shape: ToolShape, radius: f64) -> RevolvedProfile {
    Tool {
        shape,
        diameter: Millimetres(2.0 * radius),
        flute_length: Millimetres(16.0),
        overall_length: Millimetres(30.0),
        shank_diameter: Millimetres(2.0 * radius),
        flute_count: 2,
        material: None,
        centre_cutting: None,
        stick_out: None,
    }
    .profile()
    .unwrap()
}

/// The five shapes the proof is checked on, at the radius given.
fn shapes(radius: f64) -> Vec<(&'static str, RevolvedProfile)> {
    vec![
        ("ball", tool(ToolShape::BallEnd, radius)),
        ("flat", tool(ToolShape::FlatEnd, radius)),
        (
            "bull nose",
            tool(
                ToolShape::BullNose {
                    corner_radius: Millimetres(0.4 * radius),
                },
                radius,
            ),
        ),
        (
            "tapered ball",
            tool(
                ToolShape::TaperedBall {
                    tip_radius: Millimetres(0.5 * radius),
                    taper_half_angle: Degrees(5.0),
                },
                radius,
            ),
        ),
        (
            "tapered ball, wide",
            tool(
                ToolShape::TaperedBall {
                    tip_radius: Millimetres(0.3 * radius),
                    taper_half_angle: Degrees(15.0),
                },
                radius,
            ),
        ),
    ]
}

fn cover(profile: &RevolvedProfile) -> RevolvedProfile {
    crate::cutter::convex_cover(profile).unwrap()
}

fn mesh(vertices: &[[f64; 3]], triangles: &[[u32; 3]]) -> GapTriangles {
    GapTriangles {
        mesh: TriangleMesh {
            vertices: vertices
                .iter()
                .map(|p| Point3::new(p[0], p[1], p[2]))
                .collect(),
            triangles: triangles.to_vec(),
        },
        errors: Vec::new(),
        second_from: usize::MAX,
    }
}

/// The plane z = 0, facing up.
fn plane() -> GapTriangles {
    let s = 20.0;
    mesh(
        &[[-s, -s, 0.0], [s, -s, 0.0], [s, s, 0.0], [-s, s, 0.0]],
        &[[0, 1, 2], [0, 2, 3]],
    )
}

/// A block's top (z = 0 for x < 0) and its side (x = 0, below): a 90 degree
/// convex edge along Y.
fn edge() -> GapTriangles {
    let s = 20.0;
    mesh(
        &[
            [-s, -s, 0.0],
            [0.0, -s, 0.0],
            [0.0, s, 0.0],
            [-s, s, 0.0],
            [0.0, -s, -s],
            [0.0, s, -s],
        ],
        &[[0, 1, 2], [0, 2, 3], [1, 4, 5], [1, 5, 2]],
    )
}

fn settings() -> Settings {
    Settings {
        // Only a reading near the allowance matters; a clearance beyond this is
        // not resolved, which keeps a far pose from taking minutes.
        margin: 0.1,
        // The assertions allow 2e-3, so the checker need not settle finer.
        tolerance: 1e-3,
        budget: 2_000_000,
    }
}

fn never() -> bool {
    false
}

fn straight(tip: Point3, axis: Vec3, sweep: Vec3) -> Motion {
    Motion {
        t0: tip,
        sweep,
        axis,
        turn: None,
        reach: 0.0,
        travel: sweep.length(),
    }
}

/// The tool's pose at the fraction `f` of `m`, for the checker.
fn at(m: &Motion, f: f64) -> (Point3, Vec3) {
    let p = m.pose(f);
    (Point3::new(p.tip.x, p.tip.y, p.tip.z), p.axis)
}

/// The deepest cut the checker reads at a pose: measure C, down to the
/// layer, the allowance below each convex neighbour.
fn checker_depth(
    geometry: &Geometry,
    convex: &ConvexTool,
    m: &Motion,
    f: f64,
    allowed: f64,
) -> f64 {
    let (tip, axis) = at(m, f);
    // A pose the checker cannot settle within its cell budget gives the
    // lower bound it reached (a gap of at least that), as it does in the
    // plan's own check.
    let lower = match geometry.face_gap(
        convex,
        tip,
        axis,
        LAYER_FACTOR * allowed,
        allowed,
        &settings(),
    ) {
        Ok(b) => b.lower,
        Err(openchuck_testkit::contact::ContactError::Budget { lower, .. }) => lower,
        Err(e) => panic!("the checker failed: {e:?}"),
    };
    -lower.min(0.0)
}

/// OP-12: a ball end 0.5 mm above a plane, moving across it, is proven;
/// one cutting the plane by the allowance is proven, one a hair deeper
/// than it is not.
#[test]
fn req_op_12_ball_over_a_plane() {
    let proof = MoveProof::new(
        &plane(),
        &cover(&tool(ToolShape::BallEnd, 1.5)),
        0.01,
        0.0125,
    );
    let on = |z: f64| {
        straight(
            Point3::new(-5.0, 0.0, z),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(10.0, 0.0, 0.0),
        )
    };
    assert_eq!(proof.proves(&on(0.5), &never), Proven::Yes);
    assert_eq!(proof.proves(&on(-0.05), &never), Proven::No);
    assert_eq!(proof.proves(&on(0.0), &never), Proven::Yes);
    assert_eq!(proof.proves(&on(-0.0099), &never), Proven::Yes);
    assert_eq!(proof.proves(&on(-0.0101), &never), Proven::No);
}

/// OP-12: two separate surfaces (a model and its solids, which the gap
/// queries search apart) do not clip one another. A model facet 0.005 mm
/// wide ends at the corner a solid's wall starts from; read as one surface
/// the wall's plane clips the facet's whole slab away, and a tiny tool
/// cutting the facet by more than the allowance would pass.
#[test]
fn req_op_12_surfaces_searched_apart_do_not_clip_each_other() {
    let w = 0.005;
    let mut g = mesh(
        &[
            [-w, -1.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 1.0, 0.0],
            [-w, 1.0, 0.0],
            [0.0, -1.0, -1.0],
            [0.0, 1.0, -1.0],
        ],
        &[[0, 1, 2], [0, 2, 3], [1, 4, 5], [1, 5, 2]],
    );
    let tiny = cover(&tool(ToolShape::BallEnd, 0.004));
    let cut = straight(
        Point3::new(-w / 2.0, -0.5, -0.05),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 0.5, 0.0),
    );
    // As one surface, the wall's plane clips the facet's slab away.
    g.second_from = usize::MAX;
    let merged = MoveProof::new(&g, &tiny, 0.01, 0.0125);
    assert_eq!(merged.proves(&cut, &never), Proven::Yes);
    // As two, the facet keeps its slab and the cut is not proven.
    g.second_from = 2;
    let apart = MoveProof::new(&g, &tiny, 0.01, 0.0125);
    assert_eq!(apart.proves(&cut, &never), Proven::No);
}

/// OP-12, NFR-07: a sliver whose slab's corners cannot all be found is not
/// read as empty: a tool that may meet it is not proven.
#[test]
fn req_op_12_a_sliver_whose_slab_cannot_be_built_is_not_proven_clear() {
    // A triangle a million times longer than it is wide, facing up.
    let g = mesh(
        &[[0.0, 0.0, 0.0], [1.0e6, -2e-7, 0.0], [1.0e6, 2e-7, 0.0]],
        &[[0, 1, 2]],
    );
    let proof = MoveProof::new(&g, &cover(&tool(ToolShape::BallEnd, 1.5)), 0.01, 0.0125);
    let cut = straight(
        Point3::new(750_000.0, -1.0, -0.011),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 2.0, 0.0),
    );
    assert_eq!(proof.proves(&cut, &never), Proven::No);
}

/// OP-12, NFR-07: a thin triangle of a real model (nearly a line, 21 mm
/// long) whose slab the corner search misses is not read as empty.
#[test]
fn req_op_12_a_thin_real_triangle_is_not_read_as_empty() {
    let g = mesh(
        &[
            [67.0, 96.0, 40.0],
            [51.0, 111.0, 34.0],
            [57.399_699_999_999_996, 105.0004, 36.399_899_999_999_995],
        ],
        &[[0, 1, 2]],
    );
    let proof = MoveProof::new(&g, &cover(&tool(ToolShape::BallEnd, 1.5)), 0.01, 0.0125);
    // The triangle faces down; the tip 0.011 mm inside it from its centroid,
    // against its outward normal.
    let n = Vec3::new(0.426_162_35, 0.094_702_74, -0.899_676_08);
    let tip = Point3::new(58.466_566_67, 104.000_133_33, 36.799_966_67);
    let cut = straight(
        Point3::new(
            tip.x - n.x * 0.011,
            tip.y - n.y * 0.011,
            tip.z - n.z * 0.011,
        ),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.5, 0.0, 0.0),
    );
    assert_eq!(proof.proves(&cut, &never), Proven::No);
}

/// OP-12, NFR-07: the slab of a thin triangle is never taken smaller than
/// it is: a tool inside it, anywhere along the triangle, is not proven.
#[test]
fn req_op_12_a_thin_triangle_slab_holds_every_point_under_it() {
    let a = Vec3::new(
        -356.618_141_029_881,
        453.449_852_097_853_4,
        -383.704_840_471_713_06,
    );
    let b = Vec3::new(
        -319.040_002_760_055_5,
        453.110_433_049_451_96,
        -374.897_072_838_032_95,
    );
    let c = Vec3::new(
        -328.963_929_720_236_65,
        453.200_040_460_293_7,
        -377.222_978_325_532_04,
    );
    let g = mesh(
        &[[a.x, a.y, a.z], [b.x, b.y, b.z], [c.x, c.y, c.z]],
        &[[0, 1, 2]],
    );
    let proof = MoveProof::new(&g, &cover(&tool(ToolShape::BallEnd, 1.5)), 0.01, 0.0125);
    let n = (b - a).cross(c - a);
    let n = n * (1.0 / n.length());
    for (u, w) in [
        (0.05, 0.05),
        (0.3, 0.3),
        (0.5, 0.45),
        (0.9, 0.05),
        (0.02, 0.9),
    ] {
        let p = a + (b - a) * u + (c - a) * w - n * 0.011;
        let cut = straight(
            Point3::new(p.x, p.y, p.z),
            Vec3::new(0.0, 0.0, 1.0),
            Vec3::new(0.001, 0.0, 0.0),
        );
        assert_eq!(proof.proves(&cut, &never), Proven::No, "u {u}, w {w}");
    }
}

/// OP-12, decision 0211's counterexample: a 2 mm flat end on the plane
/// z = x - 0.98 over 0.95 <= x <= 1.05, tip at the origin. The sampled
/// readings of 0211 missed the 0.01 mm the tool reaches inside the
/// plane's face; measured along the face's normal (measure C) the depth is
/// 0.01 sqrt 2 = 0.014142 mm. The proof passes the move just inside that
/// depth and fails it just outside.
#[test]
fn req_op_12_the_counterexample_inside_and_outside() {
    let n = 0.5_f64.sqrt();
    let g = mesh(
        &[
            [0.95, -0.05, -0.03],
            [1.05, -0.05, 0.07],
            [1.05, 0.05, 0.07],
            [0.95, 0.05, -0.03],
        ],
        &[[0, 1, 2], [0, 2, 3]],
    );
    // Wound counter-clockwise seen from outside (towards -x, +z).
    let normal = (g.mesh.triangle(0).unwrap()[1] - g.mesh.triangle(0).unwrap()[0])
        .cross(g.mesh.triangle(0).unwrap()[2] - g.mesh.triangle(0).unwrap()[0]);
    assert!((normal.x / normal.length() + n).abs() < 1e-12 && normal.z > 0.0);
    let flat = cover(&tool(ToolShape::FlatEnd, 1.0));
    let depth = 0.01 * 2.0_f64.sqrt();
    let still = straight(
        Point3::ORIGIN,
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, 0.0),
    );
    let proof = |allowed: f64| MoveProof::new(&g, &flat, allowed, LAYER_FACTOR * allowed);
    assert_eq!(proof(depth + 1e-5).proves(&still, &never), Proven::Yes);
    assert_eq!(proof(depth - 1e-5).proves(&still, &never), Proven::No);
    // The tool-side reading the sampled check of 0211 meant, 0.01 mm, is
    // the shallower of the two measures: both readings fail 0.009 mm.
    assert_eq!(proof(0.009).proves(&still, &never), Proven::No);
}

/// OP-12, decision 0255's closed forms: a tool of every shape resting at
/// a lean on a plane reads the depth of its lowest point, and the proof's
/// verdict turns at it: proven at the allowance 1 % over the depth, not at
/// 1 % under it. The depth is the checker's (`face_gap`), which evaluates
/// the tool from its profile alone.
#[test]
fn req_op_12_the_slabs_read_a_plane_as_the_checker_does_for_every_shape() {
    let geometry = Geometry::of_mesh(&plane().mesh).unwrap();
    for (name, profile) in shapes(1.5) {
        let convex = ConvexTool::new(&profile).unwrap();
        let cover = cover(&profile);
        for lean in [0.0_f64, 20.0, 45.0] {
            let l = lean.to_radians();
            let axis = Vec3::new(l.sin(), 0.0, l.cos());
            for depth in [0.05, 0.4] {
                // The tip's height at which the checker reads `depth` (the
                // reading falls as the tool is raised): by bisection.
                let at_z = |z: f64| Motion {
                    t0: Point3::new(0.0, 0.0, z),
                    ..straight(Point3::ORIGIN, axis, Vec3::ZERO)
                };
                let (mut lo, mut hi) = (-4.0_f64, 4.0_f64);
                for _ in 0..30 {
                    let mid = 0.5 * (lo + hi);
                    if checker_depth(&geometry, &convex, &at_z(mid), 0.0, 100.0) > depth {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                let m = at_z(0.5 * (lo + hi));
                let read = checker_depth(&geometry, &convex, &m, 0.0, 100.0);
                assert!(
                    (read - depth).abs() < 2e-3,
                    "{name} {lean}: {read} for {depth}"
                );
                for (allowed, want) in [(read * 1.01, Proven::Yes), (read * 0.99, Proven::No)] {
                    let layer = (LAYER_FACTOR * allowed).max(read * 1.1);
                    let proof = MoveProof::new(&plane(), &cover, allowed, layer);
                    assert_eq!(
                        proof.proves(&m, &never),
                        want,
                        "{name} at {lean} degrees, depth {read}, allowance {allowed}"
                    );
                }
            }
        }
    }
}

/// A tool whose tip lies below the layer under a face counts nothing
/// there (decision record 0752: the layer's floor reads as the checker's
/// does): a move that cuts the plane by far more than the layer, over the
/// plane's whole extent, is not proven (the tool is cutting the layer), but
/// a tool wholly below the layer is, as the checker counts nothing there.
#[test]
fn req_op_12_nothing_deeper_than_the_layer_counts() {
    let proof = MoveProof::new(
        &plane(),
        &cover(&tool(ToolShape::FlatEnd, 1.0)),
        0.01,
        0.0125,
    );
    let flat_axis = Vec3::new(0.0, 0.0, 1.0);
    // The flute is 16 mm long: a tool lowered 30 mm is wholly below the
    // plane's layer, the checker's reading is "no cut".
    let low = straight(Point3::new(0.0, 0.0, -30.0), flat_axis, Vec3::ZERO);
    let geometry = Geometry::of_mesh(&plane().mesh).unwrap();
    let convex = ConvexTool::new(&tool(ToolShape::FlatEnd, 1.0)).unwrap();
    assert!(checker_depth(&geometry, &convex, &low, 0.0, 0.01) == 0.0);
    assert_eq!(proof.proves(&low, &never), Proven::Yes);
    // Straddling the layer it is a cut.
    let across = straight(Point3::new(0.0, 0.0, -8.0), flat_axis, Vec3::ZERO);
    assert_eq!(proof.proves(&across, &never), Proven::No);
}

/// OP-12: beside a sharp convex edge the neighbour's plane clips the
/// face's slab, so a ball resting on the top face beside the edge is
/// proven where a ball past the edge is not counted as cutting the top
/// face's layer (the checker's convex-neighbour rule, record 0729 Q2).
#[test]
fn req_op_12_a_convex_edge_clips_the_slab_of_each_face() {
    let g = edge();
    let ball = cover(&tool(ToolShape::BallEnd, 1.5));
    let proof = MoveProof::new(&g, &ball, 0.01, 0.0125);
    let geometry = Geometry::of_mesh(&g.mesh).unwrap();
    let convex = ConvexTool::new(&tool(ToolShape::BallEnd, 1.5)).unwrap();
    let axis = Vec3::new(0.0, 0.0, 1.0);
    for x in [-3.0, -1.0, -0.2, 0.0, 0.2, 1.0, 3.0] {
        for z in [0.5, 0.0, -0.005, -0.02, -0.5, -1.0] {
            let m = straight(Point3::new(x, 0.0, z), axis, Vec3::ZERO);
            let read = checker_depth(&geometry, &convex, &m, 0.0, 0.01);
            let got = proof.proves(&m, &never);
            if read <= 0.01 - 1e-3 {
                assert_eq!(got, Proven::Yes, "x {x} z {z}: the checker reads {read}");
            }
            if read >= 0.01 + 1e-3 {
                assert_eq!(got, Proven::No, "x {x} z {z}: the checker reads {read}");
            }
        }
    }
}

/// The part for the turned moves: a shaft with a shoulder, on the rotary
/// axis X, as the simultaneous finish drives (a convex edge ring).
fn shaft() -> GapTriangles {
    GapTriangles {
        mesh: openchuck_testkit::parts::revolve(
            &[(0.0, 5.0), (10.0, 5.0), (10.0, 8.0), (20.0, 8.0)],
            90,
        ),
        errors: Vec::new(),
        second_from: usize::MAX,
    }
}

fn shaft_reach(allowed: f64, sweep: f64) -> f64 {
    8.0 + LAYER_FACTOR * allowed + sweep
}

fn turn_about_x(angle: f64) -> Turn {
    Turn {
        point: Point3::ORIGIN,
        axis: Vec3::new(1.0, 0.0, 0.0),
        angle,
    }
}

fn pick_shape(k: usize, radius: f64) -> RevolvedProfile {
    shapes(radius)
        .into_iter()
        .nth(k % 5)
        .map(|(_, p)| p)
        .unwrap()
}

/// How much deeper than the allowance a reading may be before it counts as
/// deeper, mm: the checker's own interval (its settings' tolerance, 1e-3)
/// with room to spare.
const READING_SLACK: f64 = 2e-3;

/// The poses read along each proven move: its ends and 23 between.
const POSES_PER_MOVE: u32 = 24;

/// The most pieces the checker examines for one pose of the soundness test
/// before it answers with the interval it has (issue #1200). A pose of a
/// flat end tilted over a curved wall can take the checker minutes to
/// settle; a budget, unlike a clock, gives the same answer on every
/// machine, and one pose that reaches it is counted unsettled without
/// keeping the others of its move from being read.
const POSE_BUDGET: usize = 200_000;

/// The share of the poses read that may end unsettled across a run of the
/// soundness test (issue #1200): more fails the test, so poses are never
/// left out of it unnoticed in numbers.
const MOST_UNSETTLED: f64 = 0.05;

/// What the checker reads at one pose of a move the proof proves.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Reading {
    /// No deeper than the allowance and [`READING_SLACK`]: settled.
    Within,
    /// Deeper than that: the checker read this depth, mm (for a pose it
    /// settled, the most its interval allows; for one it did not, a point it
    /// found that deep inside the tool).
    Deeper(f64),
    /// Not settled within [`POSE_BUDGET`]: the depth lies between these,
    /// mm, an interval that holds the allowance.
    Unsettled(f64, f64),
}

/// What the checker reads at the pose a fraction `f` along `m`, with at most
/// `budget` pieces: measure C, down to the layer, the allowance below each
/// convex neighbour (decision 0255's `face_gap`). A pose it settles is
/// judged on the lower end of its interval, as [`checker_depth`] reads it;
/// one it does not is deeper only if a point it found is deeper.
fn checker_reading(
    geometry: &Geometry,
    convex: &ConvexTool,
    m: &Motion,
    f: f64,
    allowed: f64,
    budget: usize,
) -> Reading {
    let (tip, axis) = at(m, f);
    let limit = allowed + READING_SLACK;
    let settings = Settings {
        budget,
        ..settings()
    };
    match geometry.face_gap(
        convex,
        tip,
        axis,
        LAYER_FACTOR * allowed,
        allowed,
        &settings,
    ) {
        Ok(b) if -b.lower <= limit => Reading::Within,
        Ok(b) => Reading::Deeper(-b.lower),
        Err(ContactError::Budget { lower, .. }) if -lower <= limit => Reading::Within,
        Err(ContactError::Budget { upper, .. }) if -upper > limit => Reading::Deeper(-upper),
        Err(ContactError::Budget { lower, upper, .. }) => Reading::Unsettled(-upper, -lower),
        Err(e) => panic!("the checker failed: {e:?}"),
    }
}

/// One case of the soundness test: a shaft with a shoulder, a tool of one of
/// the five shapes, and a move with a shift and a turn about the rotary
/// axis, as [`soundness_cases`] draws them.
#[derive(Debug, Clone)]
struct SoundnessCase {
    shape: usize,
    radius: f64,
    x: f64,
    height: f64,
    around: f64,
    lean: f64,
    sweep_x: f64,
    sweep_h: f64,
    angle: f64,
}

fn soundness_cases() -> impl Strategy<Value = SoundnessCase> {
    (
        0usize..5,
        0.5f64..2.5,
        // Clear of the open ends of the shaft, whatever the sweep and the
        // tool's radius: past an end the checker takes minutes to bound the
        // gap.
        5.0f64..15.0,
        -0.03f64..0.6,
        0.0f64..std::f64::consts::TAU,
        0.0f64..0.9,
        -2.0f64..2.0,
        -0.3f64..0.3,
        -0.25f64..0.25,
    )
        .prop_map(
            |(shape, radius, x, height, around, lean, sweep_x, sweep_h, angle)| SoundnessCase {
                shape,
                radius,
                x,
                height,
                around,
                lean,
                sweep_x,
                sweep_h,
                angle,
            },
        )
}

/// How many poses a run of the soundness test read, and how many of them the
/// checker did not settle within its budget.
#[derive(Debug, Default)]
struct Read {
    poses: usize,
    unsettled: usize,
}

/// One case of the soundness test: when the proof proves the move, every
/// one of its poses is read on its own, each within [`POSE_BUDGET`], and
/// none may be read deeper than the allowance. Gives the poses read and
/// those left unsettled (none when the move is not proven).
fn sound_case(c: &SoundnessCase, budget: usize) -> std::result::Result<Read, TestCaseError> {
    use rayon::prelude::*;
    let allowed = 0.01;
    let profile = pick_shape(c.shape, c.radius);
    let proof = MoveProof::new(&shaft(), &cover(&profile), allowed, LAYER_FACTOR * allowed);
    // The tip above the shaft's radius at `x`, at the angle `around` about
    // X, the axis leaning along its radial direction.
    let r = if c.x < 10.0 { 5.0 } else { 8.0 };
    let radial = Vec3::new(0.0, c.around.cos(), c.around.sin());
    let tangent = Vec3::new(0.0, -c.around.sin(), c.around.cos());
    let axis = unit(
        radial * c.lean.cos()
            + tangent * c.lean.sin() * 0.7
            + Vec3::new(c.lean.sin() * 0.3, 0.0, 0.0),
    )
    .unwrap();
    let tip = Point3::new(c.x, 0.0, 0.0) + radial * (r + c.height);
    let sweep = Vec3::new(c.sweep_x, 0.0, 0.0) + radial * c.sweep_h;
    let m = Motion {
        t0: tip,
        sweep,
        axis,
        turn: Some(turn_about_x(c.angle)),
        reach: shaft_reach(allowed, sweep.length()),
        travel: sweep.length() + c.angle.abs() * (r + 2.0 * c.radius + 16.0),
    };
    if proof.proves(&m, &never) != Proven::Yes {
        return Ok(Read::default());
    }
    let convex = ConvexTool::new(&profile).unwrap();
    let geometry = Geometry::of_mesh(&shaft().mesh).unwrap();
    // Each pose on its own: one the checker cannot settle keeps none of
    // the others from being read. A panic in the checker fails the test.
    let readings: Vec<(u32, Reading)> = (0..=POSES_PER_MOVE)
        .into_par_iter()
        .map(|k| {
            let f = f64::from(k) / f64::from(POSES_PER_MOVE);
            (
                k,
                checker_reading(&geometry, &convex, &m, f, allowed, budget),
            )
        })
        .collect();
    tally(c, &readings, budget)
}

/// The readings of the poses of one proven move, in order: every pose is
/// counted, one not settled is printed and counted, and one read deeper than
/// the allowance fails the case, whatever was read before it.
fn tally(
    c: &SoundnessCase,
    readings: &[(u32, Reading)],
    budget: usize,
) -> std::result::Result<Read, TestCaseError> {
    let mut read = Read::default();
    for &(k, reading) in readings {
        read.poses += 1;
        match reading {
            Reading::Within => {}
            Reading::Deeper(depth) => {
                return Err(TestCaseError::fail(format!(
                    "{c:?} pose {k}/{POSES_PER_MOVE}: the checker reads {depth}"
                )));
            }
            Reading::Unsettled(low, high) => {
                eprintln!(
                    "{c:?} pose {k}/{POSES_PER_MOVE}: not settled within {budget} pieces, \
                     between {low} and {high} mm deep"
                );
                read.unsettled += 1;
            }
        }
    }
    Ok(read)
}

/// OP-12, soundness (decision record 0752): of the moves the proof proves,
/// none has a pose the independent checker reads deeper than the allowance
/// in measure C (decision 0255's `face_gap`), within the checker's
/// interval. A shaft with a shoulder, tools of every shape, a move with a
/// shift and a turn about the rotary axis, 24 cases from a fixed seed (so
/// every run reads the same poses). Every pose of a proven move is read
/// (issue #1200): each within a budget of work rather than a deadline, one
/// that is not settled in it does not stop the others being read, the
/// unsettled poses are printed and counted, and the test fails if more than
/// [`MOST_UNSETTLED`] of the poses read are unsettled or if none was read.
#[test]
fn req_op_12_a_proven_move_has_no_pose_the_checker_reads_deeper() {
    use proptest::test_runner::{Config, RngAlgorithm, TestRng, TestRunner};
    let mut runner = TestRunner::new_with_rng(
        Config {
            cases: 24,
            failure_persistence: None,
            ..Config::default()
        },
        TestRng::deterministic_rng(RngAlgorithm::ChaCha),
    );
    let total = std::cell::RefCell::new(Read::default());
    runner
        .run(&soundness_cases(), |c| {
            let read = sound_case(&c, POSE_BUDGET)?;
            let mut total = total.borrow_mut();
            total.poses += read.poses;
            total.unsettled += read.unsettled;
            Ok(())
        })
        .unwrap();
    let total = total.into_inner();
    eprintln!(
        "{} poses of proven moves read, {} not settled within {POSE_BUDGET} pieces",
        total.poses, total.unsettled
    );
    if let Err(why) = judged(&total) {
        panic!("{why}");
    }
}

/// The run's verdict on what it read (issue #1200): it fails when no pose
/// was read, or more than [`MOST_UNSETTLED`] of those read were not settled.
fn judged(total: &Read) -> std::result::Result<(), String> {
    if total.poses == 0 {
        return Err("no proven move was read".to_owned());
    }
    if total.unsettled as f64 > MOST_UNSETTLED * total.poses as f64 {
        return Err(format!(
            "{} of {} poses were not settled within the budget",
            total.unsettled, total.poses
        ));
    }
    Ok(())
}

/// Issue #1200, with the real checker: a ball of radius 1 on the shaft
/// (radius 5) at X 5, its axis leaning 0.6 rad from the radial direction,
/// its tip on the surface, so its side dips into the part past the
/// allowance. With a budget of one piece the checker stops with its budget
/// error before it has settled the interval, and the reading is unsettled,
/// not within: every pose of the move is read, each is counted unsettled,
/// and the run's verdict fails. With the soundness test's budget it settles
/// and is read deeper, which fails the case. So a pose the checker does not
/// finish neither passes silently nor stops the others being read.
#[test]
fn req_op_12_a_pose_the_checker_does_not_settle_is_counted_and_fails_the_run() {
    let allowed = 0.01;
    let profile = pick_shape(0, 1.0);
    let convex = ConvexTool::new(&profile).unwrap();
    let geometry = Geometry::of_mesh(&shaft().mesh).unwrap();
    let lean: f64 = 0.6;
    let m = Motion {
        t0: Point3::new(5.0, 0.0, 5.0),
        sweep: Vec3::new(0.0, 0.0, 0.0),
        axis: unit(Vec3::new(lean.sin() * 0.3, -lean.sin() * 0.95, lean.cos())).unwrap(),
        turn: None,
        reach: shaft_reach(allowed, 0.0),
        travel: 0.0,
    };
    let read = |budget: usize| -> Vec<(u32, Reading)> {
        (0..=POSES_PER_MOVE)
            .map(|k| {
                let f = f64::from(k) / f64::from(POSES_PER_MOVE);
                (
                    k,
                    checker_reading(&geometry, &convex, &m, f, allowed, budget),
                )
            })
            .collect()
    };
    let case = SoundnessCase {
        shape: 0,
        radius: 1.0,
        x: 5.0,
        height: 0.0,
        around: std::f64::consts::FRAC_PI_2,
        lean,
        sweep_x: 0.0,
        sweep_h: 0.0,
        angle: 0.0,
    };
    let starved = read(1);
    assert!(
        starved
            .iter()
            .all(|(_, r)| matches!(r, Reading::Unsettled(..))),
        "{starved:?}"
    );
    let counted = tally(&case, &starved, 1).unwrap();
    assert_eq!(
        (counted.poses, counted.unsettled),
        (POSES_PER_MOVE as usize + 1, POSES_PER_MOVE as usize + 1)
    );
    assert!(judged(&counted).is_err());
    let full = read(POSE_BUDGET);
    assert!(
        full.iter().all(|(_, r)| matches!(r, Reading::Deeper(_))),
        "{full:?}"
    );
    assert!(tally(&case, &full, POSE_BUDGET).is_err());
}

/// Issue #1200: a pose the checker cannot settle within its budget is
/// counted unsettled, not passed and not failed, and the poses after it are
/// still read and judged: one read deeper after it still fails the case.
/// And every pose of a proven move is read: a move the seeded run draws
/// (rounded) gives a reading for each of its poses.
#[test]
fn req_op_12_an_unsettled_pose_is_counted_and_the_rest_are_still_read() {
    let c = SoundnessCase {
        shape: 4,
        radius: 2.22,
        x: 14.45,
        height: 0.008,
        around: 5.36,
        lean: 0.15,
        sweep_x: -0.62,
        sweep_h: 0.22,
        angle: 0.21,
    };
    let full = sound_case(&c, POSE_BUDGET).unwrap();
    assert_eq!(full.poses, POSES_PER_MOVE as usize + 1, "{full:?}");
    let readings = [
        (0, Reading::Within),
        (1, Reading::Unsettled(-0.02, 0.03)),
        (2, Reading::Within),
        (3, Reading::Unsettled(-0.01, 0.05)),
        (4, Reading::Within),
    ];
    let read = tally(&c, &readings, 1).unwrap();
    assert_eq!((read.poses, read.unsettled), (5, 2), "{read:?}");
    let mut deeper = readings.to_vec();
    deeper.push((5, Reading::Deeper(0.04)));
    assert!(tally(&c, &deeper, 1).is_err());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(24))]

    /// OP-12: a move the checker reads clear by a margin at every sampled
    /// pose over a plane is proven, whatever the shape (the proof is not
    /// vacuous), and the same move lowered to cut the plane is not.
    #[test]
    fn req_op_12_a_move_clear_of_a_plane_is_proven_and_a_cutting_one_is_not(
        shape in 0usize..5,
        radius in 0.5f64..2.5,
        lean in 0.0f64..0.7,
        around in 0.0f64..std::f64::consts::TAU,
        sweep in 0.5f64..6.0,
    ) {
        let allowed = 0.01;
        let profile = pick_shape(shape, radius);
        let proof = MoveProof::new(&plane(), &cover(&profile), allowed, LAYER_FACTOR * allowed);
        let axis = Vec3::new(lean.sin() * around.cos(), lean.sin() * around.sin(), lean.cos());
        let dir = Vec3::new(around.sin(), -around.cos(), 0.0);
        let low = |z: f64| straight(Point3::new(0.0, 0.0, z), axis, dir * sweep);
        // 2 mm above the plane's highest reach of a tool of this size.
        prop_assert_eq!(proof.proves(&low(2.0 + 3.0 * radius), &never), Proven::Yes);
        // 0.2 mm below the plane.
        prop_assert_eq!(proof.proves(&low(-0.2 - radius * lean.sin()), &never), Proven::No);
    }
}

/// OP-12, NFR-07: a move that cannot be settled (a cut) says so within the
/// stretch budget, and never loops: one that cuts the plane over its whole
/// length fails at its first stretch.
#[test]
fn req_op_12_req_nfr_07_a_move_that_cuts_fails_without_looping() {
    let proof = MoveProof::new(
        &plane(),
        &cover(&tool(ToolShape::BallEnd, 1.5)),
        0.01,
        0.0125,
    );
    let m = straight(
        Point3::new(-10.0, 0.0, -0.5),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(20.0, 0.0, 0.0),
    );
    assert_eq!(proof.proves(&m, &never), Proven::No);
}

/// NFR-07: a move whose end the caller cancelled is not asked further.
#[test]
fn req_nfr_07_a_cancelled_proof_stops() {
    let proof = MoveProof::new(
        &plane(),
        &cover(&tool(ToolShape::BallEnd, 1.5)),
        0.01,
        0.0125,
    );
    let m = straight(
        Point3::new(-10.0, 0.0, 1.0),
        Vec3::new(0.0, 0.0, 1.0),
        Vec3::new(20.0, 0.0, 0.0),
    );
    assert_eq!(proof.proves(&m, &|| true), Proven::Cancelled);
}

/// GC-07, NFR-06: the slabs and the verdicts are the same at one thread, two
/// and every thread the machine has.
#[test]
fn req_gc_07_req_nfr_06_the_proof_is_the_same_at_every_thread_count() {
    let allowed = 0.01;
    let moves: Vec<Motion> = (0..60)
        .map(|k| {
            let t = f64::from(k);
            let r = 5.0;
            let around = t * 0.37;
            let radial = Vec3::new(0.0, around.cos(), around.sin());
            Motion {
                t0: Point3::new(2.0 + t * 0.25, 0.0, 0.0) + radial * (r + 0.4 - t * 0.012),
                sweep: Vec3::new(1.5, 0.0, 0.0) + radial * 0.05,
                axis: radial,
                turn: Some(turn_about_x(0.2 - t * 0.005)),
                reach: shaft_reach(allowed, 1.6),
                travel: 1.6 + 0.2 * 30.0,
            }
        })
        .collect();
    let run = |threads: usize| {
        rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(|| {
                let proof = MoveProof::new(
                    &shaft(),
                    &cover(&tool(
                        ToolShape::BullNose {
                            corner_radius: Millimetres(0.4),
                        },
                        1.5,
                    )),
                    allowed,
                    LAYER_FACTOR * allowed,
                );
                let slabs: Vec<u64> = proof
                    .tree
                    .slabs
                    .iter()
                    .flat_map(|s| {
                        s.corners
                            .iter()
                            .flat_map(|c| [c.x.to_bits(), c.y.to_bits(), c.z.to_bits()])
                    })
                    .collect();
                let verdicts: Vec<Proven> = moves.iter().map(|m| proof.proves(m, &never)).collect();
                (slabs, verdicts)
            })
    };
    let one = run(1);
    assert!(
        one.1.contains(&Proven::Yes) && one.1.contains(&Proven::No),
        "{:?}",
        one.1
    );
    assert_eq!(run(2), one);
    assert_eq!(run(rayon::current_num_threads().max(3)), one);
}

/// OP-12: a tool of any shape has the closed-form support function of its
/// profile: the point furthest along a direction is as far along it as any
/// point of a dense sample of the revolved profile.
#[test]
fn req_op_12_the_support_function_is_the_furthest_point_of_the_profile() {
    for (name, profile) in shapes(1.5) {
        let tool = SupportTool::new(&cover(&profile));
        let pose = Pose {
            tip: Vec3::new(0.3, -0.2, 0.1),
            axis: unit(Vec3::new(0.2, 0.1, 1.0)).unwrap(),
        };
        // A dense sample of the revolved surface: each envelope piece at
        // 200 radii, each revolved 72 times.
        let mut cloud = Vec::new();
        let (u, w) = {
            let a = pose.axis;
            let u = unit(a.cross(Vec3::new(1.0, 0.0, 0.0))).unwrap();
            (u, a.cross(u))
        };
        let cover = cover(&profile);
        for i in 0..=200 {
            let r = cover.cutting_radius() * f64::from(i) / 200.0;
            let h = cover.height_at(r).unwrap();
            for top in [h, cover.top()] {
                for k in 0..72 {
                    let a = f64::from(k) * std::f64::consts::TAU / 72.0;
                    cloud.push(pose.tip + pose.axis * top + (u * a.cos() + w * a.sin()) * r);
                }
            }
        }
        for k in 0..60 {
            let t = f64::from(k);
            let d = unit(Vec3::new(
                (t * 1.3).sin(),
                (t * 0.7).cos(),
                (t * 2.1).sin() + 0.3,
            ))
            .unwrap();
            let got = tool.support(&pose, d).dot(d);
            let best = cloud
                .iter()
                .map(|p| p.dot(d))
                .fold(f64::NEG_INFINITY, f64::max);
            assert!(
                got >= best - 1e-9,
                "{name} direction {k}: {got} under {best}"
            );
            assert!(
                got <= best + 0.02,
                "{name} direction {k}: {got} over {best}"
            );
        }
    }
}
