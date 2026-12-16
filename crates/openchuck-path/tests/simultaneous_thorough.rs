// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Thorough gouge check of simultaneous finishing (OP-12; decision
//! record 0729, the project owner's answer of 29 Nov 2026): an
//! Advanced setting, off by default. Off, the strategy is as it was before
//! the check: it asks the surface no gap and reports no gouge or thin wall.
//! On, every kept move is proven within the tolerance for the whole cutting part,
//! and the places that cannot be are left out and listed.
#![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::panic)]

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};

use openchuck_path::params::names;
use openchuck_path::simultaneous::parameter;
use openchuck_path::{
    Contact, GapQuery, GeneratedPath, MeshSurface, ParameterKind, ParameterValue, RayHit,
    SimultaneousFinishing, Strategy, StrategyInput, SurfacePoint, SurfaceSource, ToolGap, ToolLine,
    UnreachedReason,
};
use openchuck_types::geometry::{Aabb, Point3, UnitVec3, Vec3};
use openchuck_types::ir::MoveKind;
use openchuck_types::ir::ToolPose;
use openchuck_types::job::{CancelToken, JobContext, NoProgress};
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::RevolvedProfile;
use rayon::prelude::*;

mod support;
use support::{Fixture, ball, fed_moves, generate, run, station};

const TOLERANCE: f64 = 0.01;

/// A mesh surface that counts the gap queries asked of it and answers
/// every query as the mesh does. With `cancel` set, it cancels the token
/// when the given number of queries have been asked, and counts those
/// asked after that.
#[derive(Debug)]
struct Counted {
    inner: MeshSurface,
    gaps: AtomicU64,
    cancel: Option<(u64, CancelToken)>,
    after: AtomicU64,
    /// Where each gap query put the tool's tip.
    tips: std::sync::Mutex<Vec<Point3>>,
}

impl Counted {
    fn new(inner: MeshSurface, cancel: Option<(u64, CancelToken)>) -> Self {
        Self {
            inner,
            gaps: AtomicU64::new(0),
            cancel,
            after: AtomicU64::new(0),
            tips: std::sync::Mutex::new(Vec::new()),
        }
    }
}

impl SurfaceSource for Counted {
    fn bounds(&self) -> Aabb {
        self.inner.bounds()
    }
    fn project(&self, point: Point3) -> Option<SurfacePoint> {
        self.inner.project(point)
    }
    fn distance(&self, point: Point3) -> Option<f64> {
        self.inner.distance(point)
    }
    fn within(&self, point: Point3, max_distance: f64) -> bool {
        self.inner.within(point, max_distance)
    }
    fn cast_ray(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<RayHit> {
        self.inner.cast_ray(origin, direction, max_distance)
    }
    fn tessellation(&self) -> &TriangleMesh {
        self.inner.tessellation()
    }
    fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.inner.drop_tool(profile, line)
    }
    fn drop_tool_above(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: f64,
    ) -> Option<Contact> {
        self.inner.drop_tool_above(profile, line, at_least)
    }
    fn drop_accuracy(&self) -> f64 {
        self.inner.drop_accuracy()
    }
    fn tool_gap(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &GapQuery,
    ) -> Option<ToolGap> {
        let asked = self.gaps.fetch_add(1, Ordering::Relaxed) + 1;
        self.tips.lock().unwrap().push(line.origin);
        if let Some((at, token)) = &self.cancel {
            if token.is_cancelled() {
                self.after.fetch_add(1, Ordering::Relaxed);
            } else if asked >= *at {
                token.cancel();
            }
        }
        self.inner.tool_gap(profile, line, query)
    }
    fn tool_gap_accuracy(&self) -> f64 {
        self.inner.tool_gap_accuracy()
    }
    fn drop_on_part(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.inner.drop_on_part(profile, line)
    }
}

/// A tube along X from 0 to 2: outer radius 8, wall `wall` thick, its ends
/// closed by rings, 96 facets round, wound counter-clockwise seen from
/// outside the material.
fn tube(wall: f64) -> TriangleMesh {
    let (outer, length, around) = (8.0, 2.0, 96_u32);
    let inner = outer - wall;
    let mut vertices = Vec::new();
    for (r, x) in [(outer, 0.0), (outer, length), (inner, 0.0), (inner, length)] {
        for i in 0..around {
            let t = std::f64::consts::TAU * f64::from(i) / f64::from(around);
            vertices.push(Point3::new(x, r * t.cos(), r * t.sin()));
        }
    }
    let at = |ring: u32, i: u32| ring * around + i % around;
    let mut triangles = Vec::new();
    for i in 0..around {
        let j = i + 1;
        triangles.push([at(0, i), at(0, j), at(1, j)]);
        triangles.push([at(0, i), at(1, j), at(1, i)]);
        triangles.push([at(2, i), at(3, j), at(2, j)]);
        triangles.push([at(2, i), at(3, i), at(3, j)]);
        triangles.push([at(0, i), at(2, j), at(0, j)]);
        triangles.push([at(0, i), at(2, i), at(2, j)]);
        triangles.push([at(1, i), at(1, j), at(3, j)]);
        triangles.push([at(1, i), at(3, j), at(3, i)]);
    }
    TriangleMesh {
        vertices,
        triangles,
    }
}

/// The tube beside a solid bar (X 4 to 6, radius 8), so that with the check
/// on some moves (the bar's) are proven and the operation cuts: where no
/// move can be proven the operation is refused (decision record 0767).
fn tube_and_bar(wall: f64) -> TriangleMesh {
    openchuck_testkit::parts::join(&[
        tube(wall),
        openchuck_testkit::parts::revolve(&[(4.0, 8.0), (6.0, 8.0)], 96),
    ])
}

/// The tube with a wall 0.004 mm thick, beside a bar, finished on its outside with the
/// check as `thorough` says (`None`: not set), and how many gaps it asked.
fn finish(thorough: Option<bool>) -> (GeneratedPath, u64) {
    let f = Fixture::new(
        MeshSurface::new(&tube_and_bar(0.004)).unwrap(),
        9.0,
        &ball(3.0),
    );
    let counted = Counted::new(MeshSurface::new(&tube_and_bar(0.004)).unwrap(), None);
    let input = StrategyInput {
        surface: &counted,
        ..f.input()
    };
    let mut v: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, 2.0),
        (names::TOLERANCE, TOLERANCE),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    if let Some(on) = thorough {
        v.insert(
            parameter::THOROUGH_CHECK.to_owned(),
            ParameterValue::Flag(on),
        );
    }
    let path = run(|ctx| generate(&SimultaneousFinishing, &input, &v, ctx)).unwrap();
    (path, counted.gaps.load(Ordering::Relaxed))
}

fn checked_areas(path: &GeneratedPath) -> usize {
    path.unreached
        .iter()
        .filter(|u| {
            matches!(
                u.reason,
                UnreachedReason::ThinWall { .. } | UnreachedReason::WouldGouge { .. }
            )
        })
        .count()
}

#[test]
fn req_op_12_the_thorough_gouge_check_is_a_setting_off_by_default() {
    let schema = SimultaneousFinishing.schema();
    let spec = schema
        .parameters
        .iter()
        .find(|p| p.name == parameter::THOROUGH_CHECK)
        .expect("simultaneous finishing offers the Thorough gouge check");
    assert_eq!(spec.label, "Thorough gouge check");
    assert!(
        matches!(spec.kind, ParameterKind::Flag { default: false }),
        "{:?}",
        spec.kind
    );
    // The description says what it costs and makes no safety claim (NFR-12).
    let text = spec.description.to_lowercase();
    assert!(text.contains("longer"), "{text}");
    assert!(!text.contains("safe"), "{text}");
    // It claims a whole move only for the cutting part: a wider shank is
    // checked at the tested points (the review of 1 Dec 2026, M6; the
    // project owner's answer A, relayed), and it names no other "whole tool".
    assert!(
        text.contains("for the whole cutting part; a wider shank is checked at the tested points"),
        "{text}"
    );
    assert!(!text.contains("whole tool"), "{text}");
    // It says which measure the tolerance is in, and that beside a sharp edge
    // the tool can come nearer by another (the project owner's answer to
    // Q-WORDING, A, of 30 Nov 2026, relayed; until Q-MEASURE is answered).
    assert!(
        text.contains("to within the tolerance measured into the part along each face's normal"),
        "{text}"
    );
    assert!(
        text.contains(
            "beside a sharp edge, the tool can come a little nearer than the tolerance \
             measured another way"
        ),
        "{text}"
    );
    // It sits right after Exact STEP surface contact, its sibling, and each
    // says what the other does (the coordinator's agreement of 29 Nov 2026):
    // the contact says where the tool rests, the check how the moves between
    // rests are checked.
    let names: Vec<&str> = schema.parameters.iter().map(|p| p.name.as_str()).collect();
    let contact = names
        .iter()
        .position(|n| *n == openchuck_path::contact::parameter::EXACT_CONTACT)
        .unwrap();
    assert_eq!(
        names.get(contact + 1),
        Some(&parameter::THOROUGH_CHECK),
        "{names:?}"
    );
    assert!(
        spec.description
            .contains("Exact STEP surface contact says where the tool rests"),
        "{}",
        spec.description
    );
    // With the check on, a tool the contact does not place rests close to
    // the exact faces, not on them (decision record 0729, Q-O2; the
    // project owner's answer A of 29 Nov 2026, relayed).
    assert!(
        spec.description
            .contains("within a third of the tolerance of the exact faces"),
        "{}",
        spec.description
    );
    // An operation with a selection set keeps the import's placement (the
    // review of 1 Dec 2026, M2; the project owner's answer A, relayed).
    assert!(
        spec.description
            .contains("unless the operation has a selection set"),
        "{}",
        spec.description
    );
    // Its cost is said in measured words, with no separate note for a
    // flat-bottomed tool (decision record 0729, Q-THOROUGH-FLAT; the
    // project owner's answer B of 29 Nov 2026, relayed).
    for words in [
        "1.2 times with a ball end",
        "1.1 to 1.8 times with a flat end",
        "no other tool was measured",
    ] {
        assert!(
            spec.description.contains(words),
            "{words}: {}",
            spec.description
        );
    }
    assert!(
        !spec.description.contains("much longer"),
        "{}",
        spec.description
    );
    let exact = &schema.parameters[contact].description;
    assert!(
        exact.contains("Thorough gouge check says how the moves between those places are checked"),
        "{exact}"
    );
}

#[test]
fn req_op_12_req_gc_07_with_the_check_on_every_pass_is_marked_proven() {
    // Assembly merges the micro-moves at a wall into one move, which the
    // check did not prove, unless a pass is marked proven (decision record
    // 0729, the review of 2 Dec 2026 on `c7fa6a09`, the wall-thinning
    // finding; the owner's answer Q-1057-F2 A). With the check on every pass
    // is marked; with it off none is, and assembly is as before.
    let f = Fixture::new(MeshSurface::new(&tube(1.0)).unwrap(), 9.0, &ball(3.0));
    for on in [false, true] {
        let mut v: BTreeMap<String, ParameterValue> = [
            (names::STEPOVER, 2.0),
            (names::TOLERANCE, TOLERANCE),
            (names::FEED, 300.0),
            (names::PLUNGE_FEED, 100.0),
        ]
        .into_iter()
        .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
        .collect();
        v.insert(
            parameter::THOROUGH_CHECK.to_owned(),
            ParameterValue::Flag(on),
        );
        let parameters = SimultaneousFinishing.resolve_parameters(&v).unwrap();
        let passes = run(|ctx| SimultaneousFinishing.passes(&f.input(), &parameters, ctx)).unwrap();
        assert!(!passes.is_empty());
        assert!(passes.iter().all(|p| p.proven == on), "check {on}");
    }
}

#[test]
fn req_op_12_req_gc_07_with_the_check_off_no_move_is_proven_and_nothing_is_reported() {
    // Off, as before the check: no gap is asked, and the outside of a tube
    // too thin to prove is cut with no gouge or thin-wall area. Not set and
    // set off are the same path.
    let (unset, gaps) = finish(None);
    assert_eq!(gaps, 0, "the check is off by default");
    assert_eq!(checked_areas(&unset), 0, "{:?}", unset.unreached);
    let (off, gaps) = finish(Some(false));
    assert_eq!(gaps, 0);
    assert_eq!(off, unset);
}

#[test]
fn req_op_12_with_the_check_on_every_move_is_proven_or_listed() {
    // On, the same tube's outside cannot be proven clear of the bore within
    // the layer, so its moves are left out and listed as thin walls.
    let (on, gaps) = finish(Some(true));
    assert!(gaps > 0);
    assert!(checked_areas(&on) > 0, "{:?}", on.unreached);
}

#[test]
fn req_op_12_req_nfr_07_a_cancel_stops_the_thorough_check_within_one_gap_query() {
    // The check can run for a long time on one pass, so a cancel must not
    // wait for the pass to end (the coordinator's agreement of 29 Nov 2026,
    // item a): once the token is set, each thread finishes at most the gap
    // query it is in, and generation ends with Cancelled. Cancelled half
    // way through the queries a whole run asks.
    let (_, total) = finish(Some(true));
    assert!(total > 8, "{total}");
    let f = Fixture::new(
        MeshSurface::new(&tube_and_bar(0.004)).unwrap(),
        9.0,
        &ball(3.0),
    );
    let token = CancelToken::new();
    let counted = Counted::new(
        MeshSurface::new(&tube_and_bar(0.004)).unwrap(),
        Some((total / 2, token.clone())),
    );
    let input = StrategyInput {
        surface: &counted,
        ..f.input()
    };
    let v: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, ParameterValue::Number(2.0)),
        (names::TOLERANCE, ParameterValue::Number(TOLERANCE)),
        (names::FEED, ParameterValue::Number(300.0)),
        (names::PLUNGE_FEED, ParameterValue::Number(100.0)),
        (parameter::THOROUGH_CHECK, ParameterValue::Flag(true)),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), x))
    .collect();
    let context = JobContext::new(&token, &NoProgress);
    let result = generate(&SimultaneousFinishing, &input, &v, &context);
    assert!(
        matches!(result, Err(openchuck_path::PathError::Cancelled)),
        "{result:?}"
    );
    // A query already running on another thread when the token was set may
    // still ask its gaps; no thread starts a new one.
    let after = counted.after.load(Ordering::Relaxed);
    let threads = rayon::current_num_threads() as u64;
    assert!(
        after <= threads,
        "{after} gap queries after the cancel, {threads} threads"
    );
}

/// The tube of `finish` with a wall 3 mm thick and, standing on its
/// outside along X from 0.5 to 1.5 at A 0, a fin `width` wide and `height`
/// tall, a closed box of its own.
fn finned(width: f64, height: f64) -> TriangleMesh {
    let mut mesh = tube(3.0);
    let base = u32::try_from(mesh.vertices.len()).unwrap();
    let (x0, x1, y0, y1, z0, z1) = (0.5, 1.5, -0.5 * width, 0.5 * width, 7.9, 8.0 + height);
    for &(x, y, z) in &[
        (x0, y0, z0),
        (x1, y0, z0),
        (x1, y1, z0),
        (x0, y1, z0),
        (x0, y0, z1),
        (x1, y0, z1),
        (x1, y1, z1),
        (x0, y1, z1),
    ] {
        mesh.vertices.push(Point3::new(x, y, z));
    }
    for t in [
        [0, 2, 1],
        [0, 3, 2],
        [4, 5, 6],
        [4, 6, 7],
        [0, 1, 5],
        [0, 5, 4],
        [1, 2, 6],
        [1, 6, 5],
        [2, 3, 7],
        [2, 7, 6],
        [3, 0, 4],
        [3, 4, 7],
    ] {
        mesh.triangles.push([base + t[0], base + t[1], base + t[2]]);
    }
    mesh
}

/// The finned tube finished with a 3 mm flat end mill, the check as
/// `thorough` says.
fn finish_fin(thorough: bool) -> GeneratedPath {
    let tool = support::tool(openchuck_types::tool::ToolShape::FlatEnd, 3.0);
    let f = Fixture::new(MeshSurface::new(&finned(0.3, 0.6)).unwrap(), 9.5, &tool);
    let v: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, ParameterValue::Number(2.0)),
        (names::TOLERANCE, ParameterValue::Number(TOLERANCE)),
        (names::FEED, ParameterValue::Number(300.0)),
        (names::PLUNGE_FEED, ParameterValue::Number(100.0)),
        (parameter::THOROUGH_CHECK, ParameterValue::Flag(thorough)),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), x))
    .collect();
    let input = f.input();
    run(|ctx| generate(&SimultaneousFinishing, &input, &v, ctx)).unwrap()
}

#[test]
fn req_op_12_with_the_check_on_a_move_that_cuts_in_is_split_and_kept_where_its_halves_hold() {
    // A flat end's corner over a narrow fin: a move between two poses that
    // each touch the part cuts into the fin's edge. With the check on it is
    // halved, or raised at its middle, and checked again (decision record
    // 0729, Q3 and Q4), so the path differs from the default's, and
    // here every half holds: no area is left out.
    let on = finish_fin(true);
    assert_eq!(checked_areas(&on), 0, "{:?}", on.unreached);
    let off = finish_fin(false);
    assert_ne!(
        on.group, off.group,
        "the check changes the moves over the fin"
    );
}

/// A mesh surface that answers like a STEP part with exact contact on: the
/// cutting part (a ball, with an exact drop) rests on "exact faces" that
/// lie `below` under the triangles, while the wider body (no exact drop)
/// drops onto the triangles. Its tessellated drop is the triangles' for
/// both.
#[derive(Debug)]
struct ExactBelow {
    inner: MeshSurface,
    below: f64,
}

impl ExactBelow {
    fn lowered(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        c: Option<Contact>,
    ) -> Option<Contact> {
        if profile.cutting_radius() > 2.0 {
            return c;
        }
        c.map(|c| Contact {
            tip: c.tip + (-line.axis.get()) * self.below,
            offset: c.offset - self.below,
            ..c
        })
    }
}

impl SurfaceSource for ExactBelow {
    fn bounds(&self) -> Aabb {
        self.inner.bounds()
    }
    fn project(&self, point: Point3) -> Option<SurfacePoint> {
        self.inner.project(point)
    }
    fn distance(&self, point: Point3) -> Option<f64> {
        self.inner.distance(point)
    }
    fn within(&self, point: Point3, max_distance: f64) -> bool {
        self.inner.within(point, max_distance)
    }
    fn cast_ray(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<RayHit> {
        self.inner.cast_ray(origin, direction, max_distance)
    }
    fn tessellation(&self) -> &TriangleMesh {
        self.inner.tessellation()
    }
    fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.lowered(profile, line, self.inner.drop_tool(profile, line))
    }
    fn drop_tool_above(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: f64,
    ) -> Option<Contact> {
        self.lowered(
            profile,
            line,
            self.inner.drop_tool_above(profile, line, at_least),
        )
    }
    fn drop_tool_tessellated(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: Option<f64>,
    ) -> Option<Contact> {
        self.inner.drop_tool_tessellated(profile, line, at_least)
    }
    fn drop_accuracy(&self) -> f64 {
        1e-4
    }
}

#[test]
fn req_op_20_the_shank_check_compares_drops_on_one_surface() {
    // Issue #1017: with exact contact on, the cutting part rests on the
    // exact faces and the shank on the triangles, which lie up to the
    // tessellation's error above them. Read against each other, that
    // difference looked like the shank resting above the cutting part, and
    // the pass broke for a shank that meets nothing. The shank check
    // compares the two drops on one surface. Here the shank is far above
    // the part, so no pass breaks for it.
    let f = Fixture::new(MeshSurface::new(&tube(3.0)).unwrap(), 9.0, &ball(3.0));
    let surface = ExactBelow {
        inner: MeshSurface::new(&tube(3.0)).unwrap(),
        below: 0.005,
    };
    // A shank of 6 mm from 20 mm above the tip: the tube's outside is 8 mm
    // from the axis, so it meets nothing.
    let input = StrategyInput {
        surface: &surface,
        shank: Some(openchuck_path::Shank {
            radius: 3.0,
            height: 20.0,
        }),
        ..f.input()
    };
    let v: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, 2.0),
        (names::TOLERANCE, TOLERANCE),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    let path = run(|ctx| generate(&SimultaneousFinishing, &input, &v, ctx)).unwrap();
    assert!(path.shank_breaks.is_empty(), "{:?}", path.shank_breaks);
}

thread_local! {
    /// The cutting-part drop this thread asked last ([`Drops`]).
    static LAST_DROP: std::cell::Cell<Option<[u64; 8]>> = const { std::cell::Cell::new(None) };
}

/// A mesh surface that counts the drops of the cutting part (a profile no
/// wider than 2 mm), and those that repeat, bit for bit, the drop the same
/// thread asked just before.
#[derive(Debug)]
struct Drops {
    inner: MeshSurface,
    drops: AtomicU64,
    again: AtomicU64,
    body: AtomicU64,
}

impl Drops {
    fn note(&self, profile: &RevolvedProfile, line: &ToolLine, floor: Option<f64>) {
        if profile.cutting_radius() > 2.0 {
            self.body.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let (o, a) = (line.origin, line.axis.get());
        let key = [
            o.x.to_bits(),
            o.y.to_bits(),
            o.z.to_bits(),
            a.x.to_bits(),
            a.y.to_bits(),
            a.z.to_bits(),
            floor.map_or(u64::MAX, f64::to_bits),
            profile.cutting_radius().to_bits(),
        ];
        self.drops.fetch_add(1, Ordering::Relaxed);
        let before = LAST_DROP.with(|last| last.replace(Some(key)));
        if before == Some(key) {
            self.again.fetch_add(1, Ordering::Relaxed);
        }
    }
}

impl SurfaceSource for Drops {
    fn bounds(&self) -> Aabb {
        self.inner.bounds()
    }
    fn project(&self, point: Point3) -> Option<SurfacePoint> {
        self.inner.project(point)
    }
    fn distance(&self, point: Point3) -> Option<f64> {
        self.inner.distance(point)
    }
    fn within(&self, point: Point3, max_distance: f64) -> bool {
        self.inner.within(point, max_distance)
    }
    fn cast_ray(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<RayHit> {
        self.inner.cast_ray(origin, direction, max_distance)
    }
    fn tessellation(&self) -> &TriangleMesh {
        self.inner.tessellation()
    }
    fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.note(profile, line, None);
        self.inner.drop_tool(profile, line)
    }
    fn drop_tool_above(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: f64,
    ) -> Option<Contact> {
        self.note(profile, line, Some(at_least));
        self.inner.drop_tool_above(profile, line, at_least)
    }
    fn drop_tool_tessellated(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: Option<f64>,
    ) -> Option<Contact> {
        self.note(profile, line, at_least);
        self.inner.drop_tool_tessellated(profile, line, at_least)
    }
    fn drop_accuracy(&self) -> f64 {
        self.inner.drop_accuracy()
    }
    fn tool_gap(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &GapQuery,
    ) -> Option<ToolGap> {
        self.inner.tool_gap(profile, line, query)
    }
    fn tool_gap_accuracy(&self) -> f64 {
        self.inner.tool_gap_accuracy()
    }
    fn drop_on_part(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.inner.drop_on_part(profile, line)
    }
}

#[test]
fn req_op_20_a_seed_s_shank_check_does_not_drop_the_cutting_part_again() {
    // The seed drops the cutting part on its line, then checks that the
    // wider shank does not rest above it there; the check reuses that drop
    // rather than dropping the cutting part on the same line again (OI-2286,
    // lane SE-PERF's profile: 47% of a STEP part's ball drops were such
    // repeats). The shank is far above the tube, so the check runs at every
    // seed and never breaks the pass.
    let f = Fixture::new(MeshSurface::new(&tube(3.0)).unwrap(), 9.0, &ball(3.0));
    let surface = Drops {
        inner: MeshSurface::new(&tube(3.0)).unwrap(),
        drops: AtomicU64::new(0),
        again: AtomicU64::new(0),
        body: AtomicU64::new(0),
    };
    let input = StrategyInput {
        surface: &surface,
        shank: Some(openchuck_path::Shank {
            radius: 3.0,
            height: 20.0,
        }),
        ..f.input()
    };
    let v: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, 2.0),
        (names::TOLERANCE, TOLERANCE),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
    .collect();
    let path = run(|ctx| generate(&SimultaneousFinishing, &input, &v, ctx)).unwrap();
    assert!(path.shank_breaks.is_empty(), "{:?}", path.shank_breaks);
    let bodies = surface.body.load(Ordering::Relaxed);
    let drops = surface.drops.load(Ordering::Relaxed);
    let again = surface.again.load(Ordering::Relaxed);
    eprintln!("cutting-part drops {drops}, asked again at once {again}; body drops {bodies}");
    assert!(bodies > 0, "the shank check ran");
    assert_eq!(
        again, 0,
        "{again} of {drops} cutting-part drops repeat the one just made on the same line"
    );
}

#[test]
fn req_op_12_the_refined_placement_is_asked_for_only_with_the_check_on() {
    // Decision record 0729, Q-O2 and Q-PLACE (the project owner's
    // answers of 29 Nov 2026): a STEP part's drops are placed on the surface
    // the check measures, refined to a quarter of its limit (1.25 times the
    // tolerance), only with the Thorough gouge check on.
    use openchuck_path::params::ParameterValue;
    use openchuck_path::strategy::Strategy;
    let strategy = openchuck_path::SimultaneousFinishing;
    let with = |pairs: &[(&str, ParameterValue)]| {
        let values: BTreeMap<String, ParameterValue> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), v.clone()))
            .collect();
        strategy.refined_placement(&values)
    };
    let on = (parameter::THOROUGH_CHECK, ParameterValue::Flag(true));
    // Off by default, and off when stored off.
    assert_eq!(with(&[]), None);
    assert_eq!(
        with(&[(parameter::THOROUGH_CHECK, ParameterValue::Flag(false))]),
        None
    );
    // (The owner's answer A: the switch to "always" stays off.)
    const { assert!(!openchuck_path::simultaneous::PLACE_ON_CHECKED_SURFACE_ALWAYS) };
    // On, from the stored tolerance, or the default 0.01 mm.
    let close = |got: Option<f64>, want: f64| {
        assert!(
            got.is_some_and(|g| (g - want).abs() < 1e-12),
            "{got:?} for {want}"
        );
    };
    close(with(std::slice::from_ref(&on)), 0.003125);
    close(
        with(&[on.clone(), (names::TOLERANCE, ParameterValue::Number(0.02))]),
        0.00625,
    );
    close(
        with(&[on.clone(), (names::TOLERANCE, ParameterValue::Integer(1))]),
        0.3125,
    );
    // A tolerance that is no tolerance asks for nothing.
    assert_eq!(
        with(&[on.clone(), (names::TOLERANCE, ParameterValue::Number(-1.0))]),
        None
    );
    // Another strategy asks for nothing.
    assert_eq!(
        openchuck_path::HelicalFinishing.refined_placement(&BTreeMap::new()),
        None
    );
}

#[test]
fn req_op_12_req_op_04_with_the_check_on_a_face_turn_on_the_axis_is_proven() {
    // A stepped shaft on the rotary axis: its shoulder at X 10 is a face
    // the tool turns at, a whole ring at one X, in the spiral pattern and
    // in rings. With the Thorough gouge check on, those moves are proven
    // too, as every other move is (the review of 1 Dec 2026, finding M5;
    // the owner's answer Q-FACETURN A): the turn's tips share one X and go
    // round the axis, where a pass along the shaft crosses any one X at one
    // angle a turn.
    let shaft = openchuck_testkit::parts::revolve(
        &[(0.0, 5.0), (10.0, 5.0), (10.0, 8.0), (20.0, 8.0)],
        180,
    );
    let f = Fixture::new(MeshSurface::new(&shaft).unwrap(), 18.0, &ball(3.0));
    for pattern in [
        openchuck_path::helical::parameter::HELIX,
        openchuck_path::helical::parameter::RINGS,
    ] {
        let counted = Counted::new(MeshSurface::new(&shaft).unwrap(), None);
        let input = StrategyInput {
            surface: &counted,
            ..f.input()
        };
        let v: BTreeMap<String, ParameterValue> = [
            (names::STEPOVER, ParameterValue::Number(1.0)),
            (names::TOLERANCE, ParameterValue::Number(TOLERANCE)),
            (names::FEED, ParameterValue::Number(300.0)),
            (names::PLUNGE_FEED, ParameterValue::Number(100.0)),
            (parameter::THOROUGH_CHECK, ParameterValue::Flag(true)),
            (
                parameter::PASS_SHAPE,
                ParameterValue::Text(pattern.to_owned()),
            ),
        ]
        .into_iter()
        .map(|(k, x)| (k.to_owned(), x))
        .collect();
        let path = run(|ctx| generate(&SimultaneousFinishing, &input, &v, ctx)).unwrap();
        assert!(!path.group.segments.is_empty(), "{pattern}");
        // The proof of a move separates the tool from the part's slabs and
        // asks the surface nothing (decision record 0752), so the turn's
        // proof is read from what it keeps: below.
        // And the proven turn is kept: the cutting moves at the shoulder's
        // X, links left out, go at least half way round (the review of 2 Dec
        // 2026, on this test).
        let mut from = path.group.start;
        let mut turned = 0.0;
        for s in &path.group.segments {
            if s.kind == MoveKind::Cutting
                && (from.tip.x - 8.5).abs() < 0.1
                && (s.end.tip.x - 8.5).abs() < 0.1
            {
                turned += (s.end.a.0 - from.a.0).abs();
            }
            from = s.end;
        }
        assert!(
            turned >= 180.0,
            "{pattern}: the cutting moves at the shoulder turn {turned:.1} degrees"
        );
    }
}

/// A part whose tool drops do not see all of it: drops, rays and
/// projections answer on `seen`, while the gap queries and the triangles
/// the proof of a move separates the tool from answer on `whole`. So a path
/// made by dropping the tool runs through what only `whole` has, and only
/// the Thorough gouge check can keep it off (issue #1193).
#[derive(Debug)]
struct Unseen {
    seen: MeshSurface,
    whole: MeshSurface,
}

impl SurfaceSource for Unseen {
    fn bounds(&self) -> Aabb {
        self.seen.bounds()
    }
    fn project(&self, point: Point3) -> Option<SurfacePoint> {
        self.seen.project(point)
    }
    fn distance(&self, point: Point3) -> Option<f64> {
        self.seen.distance(point)
    }
    fn within(&self, point: Point3, max_distance: f64) -> bool {
        self.seen.within(point, max_distance)
    }
    fn cast_ray(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<RayHit> {
        self.seen.cast_ray(origin, direction, max_distance)
    }
    fn tessellation(&self) -> &TriangleMesh {
        self.whole.tessellation()
    }
    fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.seen.drop_tool(profile, line)
    }
    fn drop_tool_above(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: f64,
    ) -> Option<Contact> {
        self.seen.drop_tool_above(profile, line, at_least)
    }
    fn tool_gap(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &GapQuery,
    ) -> Option<ToolGap> {
        self.whole.tool_gap(profile, line, query)
    }
    fn gap_triangles(&self, limit: f64) -> Option<openchuck_path::GapTriangles> {
        self.whole.gap_triangles(limit)
    }
}

/// Issue #1193 (OP-12, OP-04; the owner's answer Q-FACETURN A): with the
/// Thorough gouge check on, the moves of a face's turn are checked, not
/// only kept. The stepped shaft of the test above, with a small block 0.2
/// mm proud of the small diameter where the tool turns at the shoulder (X
/// 8.2 to 8.8, 40 to 50 degrees round), which the tool's drops do not see:
/// the turn, made by dropping the tool, runs through it. The depth of the
/// ball in the block is read in closed form (points of the ball, each by its
/// distances inside the block's six planes), sharing nothing with the
/// strategy. With the check off, a move of the turn (both its ends at the
/// turn's X) puts the ball more than 0.1 mm into the block, so the case
/// reaches the turn. With it on, no fed move of the path puts it in deeper
/// than the tolerance: the turn's moves through the block are split or left
/// out, and the place is listed. If face turns were kept without the check,
/// the turn's move through the block would be kept and this test fails (it
/// does with the proof skipped on a turn's track). It also failed before a
/// lone point between two moves left out stopped being kept as a pass of
/// its own: the tool was plunged to it, 0.18 mm into the block, unchecked.
#[test]
fn req_op_12_req_op_04_with_the_check_on_a_face_turn_move_into_the_part_is_not_kept() {
    let profile = [(0.0, 5.0), (10.0, 5.0), (10.0, 8.0), (20.0, 8.0)];
    let shaft = openchuck_testkit::parts::revolve(&profile, 180);
    let corner = |r: f64, deg: f64| {
        let t = deg.to_radians();
        (r * t.cos(), r * t.sin())
    };
    let block = openchuck_testkit::parts::prism(
        &[
            corner(4.5, 40.0),
            corner(5.2, 40.0),
            corner(5.2, 50.0),
            corner(4.5, 50.0),
        ],
        8.2,
        8.8,
        2,
    );
    let whole = openchuck_testkit::parts::join(&[shaft.clone(), block]);
    let f = Fixture::new(MeshSurface::new(&shaft).unwrap(), 18.0, &ball(3.0));
    let make = |thorough: bool| {
        let surface = Unseen {
            seen: MeshSurface::new(&shaft).unwrap(),
            whole: MeshSurface::new(&whole).unwrap(),
        };
        let input = StrategyInput {
            surface: &surface,
            ..f.input()
        };
        let v: BTreeMap<String, ParameterValue> = [
            (names::STEPOVER, ParameterValue::Number(1.0)),
            (names::TOLERANCE, ParameterValue::Number(TOLERANCE)),
            (names::FEED, ParameterValue::Number(300.0)),
            (names::PLUNGE_FEED, ParameterValue::Number(100.0)),
            (parameter::THOROUGH_CHECK, ParameterValue::Flag(thorough)),
        ]
        .into_iter()
        .map(|(k, x)| (k.to_owned(), x))
        .collect();
        run(|ctx| generate(&SimultaneousFinishing, &input, &v, ctx)).unwrap()
    };
    let at_turn =
        |m: &(ToolPose, ToolPose)| (m.0.tip.x - 8.5).abs() < 0.1 && (m.1.tip.x - 8.5).abs() < 0.1;
    // Off: the turn runs through the block.
    let off = make(false);
    let turn: Vec<_> = fed_moves(&off).into_iter().filter(at_turn).collect();
    assert!(!turn.is_empty(), "the path turns at the shoulder");
    // Read in closed form: the deepest a point of the ball (radius 1.5,
    // centre 1.5 up the axis from the tip) lies inside the block, a convex
    // prism, is the least of its distances inside the prism's six planes.
    let block_depth = |p: Point3| {
        let (y, z) = (p.y, p.z);
        let inside_line = |(ay, az): (f64, f64), (by, bz): (f64, f64)| {
            // The section is counter-clockwise: inside is to the left.
            let (dy, dz) = (by - ay, bz - az);
            (dy * (z - az) - dz * (y - ay)) / dy.hypot(dz)
        };
        let ring = [
            corner(4.5, 40.0),
            corner(5.2, 40.0),
            corner(5.2, 50.0),
            corner(4.5, 50.0),
        ];
        (0..4)
            .map(|k| inside_line(ring[k], ring[(k + 1) % 4]))
            .fold(f64::min(p.x - 8.2, 8.8 - p.x), f64::min)
    };
    // The deepest any of `moves` puts the ball into the block, at its
    // quarter, middle, three-quarter and end points.
    let into_block = |moves: &[(ToolPose, ToolPose)]| {
        moves
            .par_iter()
            .flat_map_iter(|(from, to)| [0.25, 0.5, 0.75, 1.0].map(|s| station(&f, from, to, s)))
            .map(|pose| {
                let centre = pose.tip + pose.axis.get() * 1.5;
                let mut deepest = f64::NEG_INFINITY;
                for i in 0..=40 {
                    for j in 0..80 {
                        let polar = std::f64::consts::PI * f64::from(i) / 40.0;
                        let around = std::f64::consts::TAU * f64::from(j) / 80.0;
                        let d = Vec3::new(
                            polar.cos(),
                            polar.sin() * around.cos(),
                            polar.sin() * around.sin(),
                        );
                        deepest = deepest.max(block_depth(centre + d * 1.5));
                    }
                }
                deepest
            })
            .reduce(|| f64::NEG_INFINITY, f64::max)
    };
    let deepest = into_block(&turn);
    assert!(
        deepest > 0.1,
        "with the check off the turn cuts {deepest:.4} mm into the block"
    );
    // On: nothing kept cuts into the block, and the turn is still cut
    // either side of it.
    let on = make(true);
    let moves = fed_moves(&on);
    let deepest = into_block(&moves);
    assert!(
        deepest <= TOLERANCE,
        "with the check on a kept move puts the tool {deepest:.4} mm into the block"
    );
    let turned: f64 = moves
        .iter()
        .filter(|m| at_turn(m))
        .map(|(from, to)| (to.a.0 - from.a.0).abs())
        .sum();
    assert!(turned >= 180.0, "the turn goes {turned:.1} degrees round");
    assert!(
        on.unreached
            .iter()
            .any(|u| u.points.iter().any(|p| (p.x - 8.5).abs() < 1.5)),
        "the block's place is listed: {:?}",
        on.unreached
    );
}

/// The tube as a surface whose drops are placed on a tessellation refined
/// to a target that the refinement stopped short of (issue #1204), as a
/// STEP part's is where refining reached its limits.
#[derive(Debug)]
struct ShortOfTarget {
    inner: MeshSurface,
    short: Option<openchuck_path::surface::PlacementShortfall>,
}

impl SurfaceSource for ShortOfTarget {
    fn bounds(&self) -> Aabb {
        self.inner.bounds()
    }
    fn project(&self, point: Point3) -> Option<SurfacePoint> {
        self.inner.project(point)
    }
    fn distance(&self, point: Point3) -> Option<f64> {
        self.inner.distance(point)
    }
    fn within(&self, point: Point3, max_distance: f64) -> bool {
        self.inner.within(point, max_distance)
    }
    fn cast_ray(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<RayHit> {
        self.inner.cast_ray(origin, direction, max_distance)
    }
    fn tessellation(&self) -> &TriangleMesh {
        self.inner.tessellation()
    }
    fn drop_tool(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.inner.drop_tool(profile, line)
    }
    fn drop_tool_above(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        at_least: f64,
    ) -> Option<Contact> {
        self.inner.drop_tool_above(profile, line, at_least)
    }
    fn tool_gap(
        &self,
        profile: &RevolvedProfile,
        line: &ToolLine,
        query: &GapQuery,
    ) -> Option<ToolGap> {
        self.inner.tool_gap(profile, line, query)
    }
    fn drop_on_part(&self, profile: &RevolvedProfile, line: &ToolLine) -> Option<Contact> {
        self.inner.drop_on_part(profile, line)
    }
    fn placement_shortfall(&self) -> Option<openchuck_path::surface::PlacementShortfall> {
        self.short
    }
}

#[test]
fn req_op_12_a_refinement_stopped_short_of_its_target_is_reported() {
    // Issue #1204: with the Thorough gouge check on, a flat end or bull nose
    // on a STEP part rests on the part refined to within a target of its
    // exact faces. Where refining stops at its limits first, the operation
    // says how close the refined surface came, so the user is not told the
    // tool rests closer than it does. A surface that met its target, or
    // has none, adds nothing.
    use openchuck_path::surface::PlacementShortfall;
    let generate_on = |short: Option<PlacementShortfall>| {
        let f = Fixture::new(MeshSurface::new(&tube(1.0)).unwrap(), 9.0, &ball(3.0));
        let surface = ShortOfTarget {
            inner: MeshSurface::new(&tube(1.0)).unwrap(),
            short,
        };
        let input = StrategyInput {
            surface: &surface,
            ..f.input()
        };
        let mut v: BTreeMap<String, ParameterValue> = [
            (names::STEPOVER, 2.0),
            (names::TOLERANCE, TOLERANCE),
            (names::FEED, 300.0),
            (names::PLUNGE_FEED, 100.0),
        ]
        .into_iter()
        .map(|(k, x)| (k.to_owned(), ParameterValue::Number(x)))
        .collect();
        v.insert(
            parameter::THOROUGH_CHECK.to_owned(),
            ParameterValue::Flag(true),
        );
        run(|ctx| generate(&SimultaneousFinishing, &input, &v, ctx)).unwrap()
    };
    let about = |path: &GeneratedPath| {
        path.notices
            .iter()
            .filter(|n| n.text.contains("refined"))
            .map(|n| n.text.clone())
            .collect::<Vec<_>>()
    };
    let short = generate_on(Some(PlacementShortfall {
        target: 0.003_125,
        reached: 0.0054,
    }));
    let said = about(&short);
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("0.0054 mm") && said[0].contains("0.0031 mm"),
        "{}",
        said[0]
    );
    assert!(about(&generate_on(None)).is_empty());
}
