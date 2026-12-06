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
use openchuck_path::{AxialFinishing, GeneratedPath, MeshSurface, ParameterValue};
use openchuck_testkit::gouge::{Outline, Pose, max_gouge};
use openchuck_testkit::parts::{Cone, Cylinder, RadialPart};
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
