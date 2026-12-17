// SPDX-License-Identifier: AGPL-3.0-or-later
//! Links between adjacent passes that stay down (OP-14, OP-12, SET-09,
//! NFR-07, NFR-12, GC-07, NFR-06; issues #1171 and #1160). Where the next
//! pass starts a short way from where the last ended, and a straight move
//! between them neither gouges the part nor cuts deeper into the stock than
//! the passes do at its ends, the link is one move at feed, with no lift.
//! Otherwise the link is as before. Retract-to-clearance links are never
//! changed.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]

mod support;
use support::generate;

use std::collections::BTreeMap;

use openchuck_path::axial::parameter;
use openchuck_path::params::names;
use openchuck_path::{
    AnalyticStock, AxialFinishing, GeneratedPath, MeshSurface, ParameterValue, StockModel,
};
use openchuck_testkit::gouge::{Outline, Pose, max_gouge};
use openchuck_testkit::parts::{Cone, Cylinder, RadialPart};
use openchuck_types::geometry::{Point3, UnitVec3};
use openchuck_types::ir::MoveKind;
use support::{Fixture, ball, run};

const PART: f64 = 15.0;

fn num(x: f64) -> ParameterValue {
    ParameterValue::Number(x)
}

fn values(stepover: f64, link: &str) -> BTreeMap<String, ParameterValue> {
    let mut v: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, stepover),
        (names::FEED, 300.0),
        (names::PLUNGE_FEED, 100.0),
    ]
    .into_iter()
    .map(|(k, x)| (k.to_owned(), num(x)))
    .collect();
    v.insert(
        openchuck_path::finishing::parameter::FACE_FREE_ENDS.to_owned(),
        ParameterValue::Flag(false),
    );
    v.insert(
        parameter::LINK_HEIGHT.to_owned(),
        ParameterValue::Text(link.to_owned()),
    );
    v
}

fn fixture(part: &dyn RadialPart, stock: f64) -> Fixture {
    let surface = MeshSurface::new(&part.mesh(3, 360)).unwrap();
    let mut f = Fixture::new(surface, stock, &ball(6.0));
    f.clearance.radius = openchuck_types::units::Millimetres(PART + 6.0);
    f.clearance.safe_z = openchuck_types::units::Millimetres(PART + 16.0);
    f
}

fn cylinder() -> Cylinder {
    Cylinder {
        radius: PART,
        length: 20.0,
    }
}

fn axial(f: &Fixture, v: &BTreeMap<String, ParameterValue>) -> GeneratedPath {
    run(|ctx| generate(&AxialFinishing, &f.input(), v, ctx)).unwrap()
}

/// The moves between the first and the last cut that are not cuts.
fn links(p: &GeneratedPath) -> Vec<(MoveKind, f64)> {
    let segs = &p.group.segments;
    let first = segs
        .iter()
        .position(|s| s.kind == MoveKind::Cutting)
        .unwrap();
    let last = segs
        .iter()
        .rposition(|s| s.kind == MoveKind::Cutting)
        .unwrap();
    segs[first..=last]
        .iter()
        .filter(|s| s.kind != MoveKind::Cutting)
        .map(|s| (s.kind, s.end.tip.y.hypot(s.end.tip.z)))
        .collect()
}

fn passes(p: &GeneratedPath) -> usize {
    let mut n = 0;
    let mut cutting = false;
    for s in &p.group.segments {
        let now = s.kind == MoveKind::Cutting;
        if now && !cutting {
            n += 1;
        }
        cutting = now;
    }
    n
}

#[test]
fn req_op_14_adjacent_passes_are_linked_without_lifting_or_a_rapid() {
    // Blank one millimetre over the part: the tool is in the stock at both
    // ends of a link, so a link at the surface cuts no deeper than they do.
    let f = fixture(&cylinder(), PART + 1.0);
    let path = axial(&f, &values(3.0, parameter::LOW));
    assert!(passes(&path) > 4, "{} passes", passes(&path));
    let l = links(&path);
    assert!(!l.is_empty());
    for (kind, radius) in &l {
        assert_ne!(*kind, MoveKind::Rapid, "a rapid between adjacent passes");
        assert!(*radius <= PART + 0.05, "a link lifted to {radius}");
    }
}

#[test]
fn req_op_14_stay_down_links_are_one_feed_move_with_the_same_cuts() {
    let f = fixture(&cylinder(), PART + 1.0);
    let retract = axial(&f, &values(3.0, parameter::RETRACT));
    let low = axial(&f, &values(3.0, parameter::LOW));
    let cuts = |p: &GeneratedPath| {
        p.group
            .segments
            .iter()
            .filter(|s| s.kind == MoveKind::Cutting)
            .map(|s| format!("{:?}", s.end))
            .collect::<Vec<_>>()
    };
    assert_eq!(cuts(&retract), cuts(&low));
    assert!(low.group.segments.len() < retract.group.segments.len());
    assert!(
        low.notices.iter().any(|n| n.text.contains("stayed down")),
        "{:?}",
        low.notices
    );
}

#[test]
fn req_op_14_retract_links_are_unchanged() {
    // The option off: every link goes to the clearance cylinder.
    let f = fixture(&cylinder(), PART + 1.0);
    let path = axial(&f, &values(3.0, parameter::RETRACT));
    let top = links(&path).into_iter().fold(0.0_f64, |m, (_, r)| m.max(r));
    assert!((top - (PART + 6.0)).abs() < 1e-6, "{top}");
    assert!(!path.notices.iter().any(|n| n.text.contains("stayed down")));
}

#[test]
fn req_op_14_a_link_beyond_the_reach_is_not_kept_down() {
    // Passes more than a few tool radii apart: the link lifts as before.
    let f = fixture(&cylinder(), PART + 1.0);
    let path = axial(&f, &values(30.0, parameter::LOW));
    assert!(passes(&path) >= 2);
    assert!(
        links(&path).iter().any(|(_, r)| *r > PART + 0.5),
        "{:?}",
        links(&path)
    );
    assert!(!path.notices.iter().any(|n| n.text.contains("stayed down")));
}

#[test]
fn req_set_09_a_link_over_a_held_region_is_not_kept_down() {
    let f = fixture(&cylinder(), PART + 1.0);
    let keep = [(9.0, 11.0)];
    let mut input = f.input();
    input.keep_out = &keep;
    let path =
        run(|ctx| generate(&AxialFinishing, &input, &values(3.0, parameter::LOW), ctx)).unwrap();
    let clearance = PART + 6.0;
    let mut prev = path.group.start;
    let mut crossed = 0;
    for s in &path.group.segments {
        let (lo, hi) = (prev.tip.x.min(s.end.tip.x), prev.tip.x.max(s.end.tip.x));
        if s.kind == MoveKind::Linking && lo < 11.0 && hi > 9.0 {
            panic!("a stay-down link crosses the held region: {s:?}");
        }
        if s.kind == MoveKind::Rapid && lo < 11.0 && hi > 9.0 {
            crossed += 1;
            assert!(s.end.tip.y.hypot(s.end.tip.z) >= clearance - 1e-6);
        }
        prev = s.end;
    }
    assert!(crossed > 0);
}

#[test]
fn req_op_12_req_nfr_12_stay_down_links_never_gouge_a_cone() {
    let part = Cone {
        start_radius: 15.0,
        end_radius: 6.0,
        length: 20.0,
    };
    let f = fixture(&part, 16.0);
    let path = axial(&f, &values(3.0, parameter::LOW));
    let poses: Vec<Pose> = path
        .group
        .segments
        .iter()
        .filter(|s| s.kind != MoveKind::Rapid)
        .map(|s| Pose {
            tip: s.end.tip,
            axis: s.end.axis.get(),
        })
        .collect();
    let outline = Outline::new(&f.tool);
    let g = max_gouge(&outline, &part, &poses, 0.15);
    assert!(g.depth <= 0.01, "gouge {}", g.depth);
}

#[test]
fn req_gc_07_req_nfr_06_stay_down_links_are_identical_at_1_2_and_n_threads() {
    let f = fixture(&cylinder(), PART + 1.0);
    let v = values(3.0, parameter::LOW);
    let runs =
        openchuck_testkit::determinism::check(|| format!("{:?}", axial(&f, &v).group).into_bytes())
            .unwrap();
    assert_eq!(runs.len(), 4);
}

/// Stock that earlier operations left, as a round bar cut down to the part
/// with, optionally, a thin radial column left standing: a hundredth of the
/// tool's radius wide, far thinner than the spacing of the rays a footprint
/// is read with, so only the model's tops over discs of the cutter see it
/// (decision 0749; issue #801).
#[derive(Debug)]
struct Left {
    bar: AnalyticStock,
    /// The column: its model X, its direction across the axis in (y, z), and
    /// its radial extent from the axis.
    column: Option<Column>,
    discs: bool,
}

/// A column's model X, direction across the axis and radial extent.
type Column = (f64, (f64, f64), (f64, f64));

const WIDTH: f64 = 0.05;

impl Left {
    fn in_column(&self, p: Point3) -> bool {
        let Some((x, (dy, dz), (lo, hi))) = self.column else {
            return false;
        };
        let t = p.y * dy + p.z * dz;
        (p.x - x).abs() <= WIDTH
            && (lo..=hi).contains(&t)
            && (p.y - dy * t).hypot(p.z - dz * t) <= WIDTH
    }
}

impl StockModel for Left {
    fn contains(&self, p: Point3) -> bool {
        self.bar.contains(p) || self.in_column(p)
    }

    fn ray_entry(&self, origin: Point3, direction: UnitVec3, max: f64) -> Option<f64> {
        let bar = self.bar.ray_entry(origin, direction, max);
        let d = direction.get();
        let mut t = 0.0;
        while t <= bar.unwrap_or(max).min(max) {
            if self.in_column(origin + d * t) {
                return Some(t);
            }
            t += 0.01;
        }
        bar
    }

    fn max_radius(&self) -> Option<f64> {
        Some(PART + 2.0)
    }

    fn x_extent(&self) -> Option<(f64, f64)> {
        self.bar.x_extent()
    }

    fn left_by_earlier_operations(&self) -> bool {
        true
    }

    fn top_over_disc(&self, centre: Point3, axis: UnitVec3, radius: f64) -> Option<f64> {
        if !self.discs {
            return None;
        }
        let bar = self.bar.top_over_disc(centre, axis, radius)?;
        let Some((x, (dy, dz), (lo, hi))) = self.column else {
            return Some(bar);
        };
        let a = axis.get();
        let mut top = bar;
        for t in [lo, hi] {
            let v = Point3::new(x, dy * t, dz * t) - centre;
            let along = v.dot(a);
            if (v - a * along).length() <= radius {
                top = top.max(along);
            }
        }
        Some(top)
    }
}

/// The first link of a path: where it starts and where it ends.
fn first_link(p: &GeneratedPath) -> (Point3, Point3) {
    let mut prev = p.group.start;
    let mut seen_cut = false;
    for s in &p.group.segments {
        seen_cut |= s.kind == MoveKind::Cutting;
        if seen_cut && s.kind != MoveKind::Cutting {
            return (prev.tip, s.end.tip);
        }
        prev = s.end;
    }
    panic!("no link");
}

fn on_a_bar(f: &Fixture, left: &Left) -> GeneratedPath {
    let mut input = f.input();
    input.stock = left;
    run(|ctx| generate(&AxialFinishing, &input, &values(3.0, parameter::LOW), ctx)).unwrap()
}

#[test]
fn req_op_14_req_op_11_req_sim_06_a_thin_column_between_the_rays_stops_a_link_staying_down() {
    let f = fixture(&cylinder(), PART);
    let bar = |column| Left {
        bar: f.stock,
        column,
        discs: true,
    };
    // Without the column the link stays down at the surface.
    let clear = on_a_bar(&f, &bar(None));
    assert!(
        links(&clear).iter().all(|(_, r)| *r <= PART + 0.05),
        "{:?}",
        links(&clear)
    );
    // The column stands at the middle of that first link, a third of a tool
    // radius beside the tool's line: between the rays of the footprint.
    let (a, b) = first_link(&clear);
    let (t0, t1) = (a.z.atan2(a.y), b.z.atan2(b.y));
    let turn =
        (t1 - t0 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    let mid = t0 + 0.5 * turn;
    let column = Some((b.x + 1.0, (mid.cos(), mid.sin()), (PART - 1.0, PART + 1.5)));
    let blocked = on_a_bar(&f, &bar(column));
    assert!(
        links(&blocked).iter().any(|(_, r)| *r > PART + 0.5),
        "the link ran through the column: {:?}",
        links(&blocked)
    );
    // A model that gives no tops over discs cannot bound the stock: the
    // links are made as before the stay-down rule.
    let unbounded = on_a_bar(
        &f,
        &Left {
            discs: false,
            ..bar(None)
        },
    );
    assert!(links(&unbounded).iter().any(|(_, r)| *r > PART + 0.5));
}

#[test]
fn req_op_14_req_op_12_req_sim_06_a_column_the_ends_clear_but_the_middle_cuts_stops_a_link_staying_down()
 {
    // Issue #1215: a column 0.05 mm over the bar, a fifth of the way along
    // the first link, 0.6 mm from its start. The ball's profile there is
    // 0.06 mm above its tip, so the start clears the column, and the tool
    // cuts 0.05 mm of it where it passes. The tops over discs, read in bands
    // of about 0.1 mm of the profile's rise, put the column in the start's
    // first band and read the start as cutting 0.05 mm as well, so the
    // link was kept down. The ends are held to what the rays certainly find
    // there, which is nothing.
    let f = fixture(&cylinder(), PART);
    let bar = |column| Left {
        bar: f.stock,
        column,
        discs: true,
    };
    let clear = on_a_bar(&f, &bar(None));
    assert!(
        links(&clear).iter().all(|(_, r)| *r <= PART + 0.05),
        "{:?}",
        links(&clear)
    );
    let (a, b) = first_link(&clear);
    let (t0, t1) = (a.z.atan2(a.y), b.z.atan2(b.y));
    let turn =
        (t1 - t0 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    let at = t0 + 0.2 * turn;
    let column = Some((b.x, (at.cos(), at.sin()), (PART - 1.0, PART + 0.05)));
    // The column is what makes the middle cut more than the ends: the ball
    // (radius 3) stands 0.05 mm or more clear of it at both ends, by its
    // profile at their distances along the arc, and touches it where the
    // tool passes over it.
    let ball_rise = |d: f64| 3.0 - (9.0_f64 - d * d).sqrt();
    let (to_start, to_end) = (0.2 * turn.abs() * PART, 0.8 * turn.abs() * PART);
    assert!(ball_rise(to_start) >= 0.05 && ball_rise(to_end) >= 0.05);
    assert!(ball_rise(0.0) < 0.05);
    let blocked = on_a_bar(&f, &bar(column));
    // That link, and no other, is lifted; the rest stay down as with no
    // column.
    let lifted = |p: &GeneratedPath| {
        let mut groups = 0;
        let mut up = false;
        for (_, r) in links(p) {
            let now = r > PART + 0.5;
            groups += usize::from(now && !up);
            up = now;
        }
        groups
    };
    assert_eq!(lifted(&clear), 0);
    assert_eq!(lifted(&blocked), 1, "{:?}", links(&blocked));
    assert!(
        links(&blocked)
            .first()
            .is_some_and(|(_, r)| *r > PART + 0.5),
        "the first link is the one lifted: {:?}",
        links(&blocked)
    );
    let (from, _) = first_link(&blocked);
    assert_eq!(from, a, "the first link starts where it did");
}

#[test]
fn req_op_14_req_sim_06_a_link_on_uneven_stock_that_cuts_no_more_in_the_middle_stays_down() {
    // Issue #1215: the same 0.05 mm column, now 0.1 mm from the start of
    // the first link, where the tool cuts it. The middle cuts no more than the start
    // does, so the link stays down: the ends are read with bands a fraction
    // of the tolerance high, not 0.1 mm, so uneven stock does not refuse a
    // link only for the width of the bands.
    let f = fixture(&cylinder(), PART);
    let bar = |column| Left {
        bar: f.stock,
        column,
        discs: true,
    };
    let clear = on_a_bar(&f, &bar(None));
    let (a, b) = first_link(&clear);
    // 0.1 mm along the arc from the start, between the rays of its footprint.
    let at = a.z.atan2(a.y) - 0.1 / PART;
    let column = Some((b.x, (at.cos(), at.sin()), (PART - 1.0, PART + 0.05)));
    let on_it = on_a_bar(&f, &bar(column));
    assert!(
        links(&on_it).iter().all(|(_, r)| *r <= PART + 0.05),
        "{:?}",
        links(&on_it)
    );
}

#[test]
fn req_op_14_req_sim_06_stock_beside_the_path_that_the_cutter_never_reaches_does_not_lift_the_link()
{
    // Issue #1215: a column 0.1 mm over the bar, a millimetre beside the
    // first link, in the middle of it. The ball (radius 3) rises 0.17 mm
    // within a millimetre of its axis, so it never reaches the column, and
    // the link stays down. Allowing for the cutter between two samples by
    // widening every disc all round (half the spacing, 0.75 mm) took the
    // column for stock the cutter reaches, and lifted the link; a doubtful
    // sample is read again at closer positions along the move.
    let f = fixture(&cylinder(), PART);
    let bar = |column| Left {
        bar: f.stock,
        column,
        discs: true,
    };
    let clear = on_a_bar(&f, &bar(None));
    let (a, b) = first_link(&clear);
    let (t0, t1) = (a.z.atan2(a.y), b.z.atan2(b.y));
    let turn =
        (t1 - t0 + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI;
    let mid = t0 + 0.5 * turn;
    let column = Some((b.x + 1.0, (mid.cos(), mid.sin()), (PART - 1.0, PART + 0.1)));
    let beside = on_a_bar(&f, &bar(column));
    assert!(
        links(&beside).iter().all(|(_, r)| *r <= PART + 0.05),
        "{:?}",
        links(&beside)
    );
}
