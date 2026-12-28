// SPDX-License-Identifier: AGPL-3.0-or-later
//! The order of the passes (OP-12, OP-14, OP-15, SET-09, SIM-08, GC-07,
//! NFR-06; issue #469; decision record 0520): with "by region" the turns at
//! faces across the axis and the passes on hidden surfaces are cut beside
//! the passes of their region instead of after them all. The checks are on
//! the crankshaft (`stl/crankshaft.stl`), whose webs have faces across the
//! axis and surfaces hidden from the drive. With links that stay low those
//! passes are cut from within the main ones (issue #1167; decision record
//! 0775).
#![allow(
    clippy::unwrap_used,
    clippy::float_cmp,
    clippy::indexing_slicing,
    clippy::cast_possible_truncation
)]

mod support;

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use openchuck_path::axial::parameter::{LINK_HEIGHT, LOW};
use openchuck_path::params::names;
use openchuck_path::{
    GeneratedPath, HelicalFinishing, MeshSurface, ParameterValue, RotaryMapping,
    SimultaneousFinishing, Strategy, order,
};
use openchuck_types::ir::{MoveKind, ToolPose};
use openchuck_types::mesh::TriangleMesh;
use support::{Fixture, ball, generate, read_binary_stl, run};

const DIAMETER: f64 = 3.175;

fn crankshaft() -> TriangleMesh {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../testdata/stl/crankshaft.stl");
    read_binary_stl(&path)
}

fn values(pass_order: &str) -> BTreeMap<String, ParameterValue> {
    [
        // At 1 mm the main passes of simultaneous finishing finish all but
        // 25 mm of the hidden surfaces to the ridge of the stepover
        // (decision record 0773), which leaves too little to order.
        (names::STEPOVER, ParameterValue::Number(0.5)),
        (names::FEED, ParameterValue::Number(600.0)),
        (names::PLUNGE_FEED, ParameterValue::Number(150.0)),
        (names::TOLERANCE, ParameterValue::Number(0.02)),
        (
            order::PARAMETER,
            ParameterValue::Text(pass_order.to_owned()),
        ),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v))
    .collect()
}

/// The cuts: each run of fed moves that are not links, as its tips and A
/// (by whole turns, as the assembly places them), rounded, in order.
fn cuts(path: &GeneratedPath) -> Vec<Vec<[i64; 4]>> {
    let mut out = Vec::new();
    let mut open: Option<Vec<[i64; 4]>> = None;
    for s in &path.group.segments {
        if matches!(s.kind, MoveKind::Rapid | MoveKind::Linking) {
            out.extend(open.take());
            continue;
        }
        let r = |v: f64| (v * 1e4).round() as i64;
        let a = s.end.a.0.rem_euclid(360.0);
        let a = if a > 360.0 - 5e-5 { 0.0 } else { a };
        open.get_or_insert_with(Vec::new).push([
            r(s.end.tip.x),
            r(s.end.tip.y),
            r(s.end.tip.z),
            r(a),
        ]);
    }
    out.extend(open);
    out
}

fn duration(path: &GeneratedPath) -> f64 {
    path.group.segments.iter().map(|s| s.duration.0).sum()
}

/// Generates `strategy` on the crankshaft with the tool kept out of X below
/// 2 (a held region at the start, SET-09) in both orders.
fn both(strategy: &dyn Strategy) -> (GeneratedPath, GeneratedPath) {
    let f = Fixture::new(
        MeshSurface::new(&crankshaft()).unwrap(),
        18.0,
        &ball(DIAMETER),
    );
    let keep_out = [(-20.0, 2.0)];
    let input = openchuck_path::StrategyInput {
        keep_out: &keep_out,
        ..f.input()
    };
    let get = |o: &str| run(|ctx| generate(strategy, &input, &values(o), ctx)).unwrap();
    (get(order::AFTER_MAIN), get(order::BY_REGION))
}

/// Same cuts, each unchanged and in its own direction, whatever the order
/// (OP-12: the material left is the same; OP-15: no cut reversed), none of
/// them in the held region (SET-09).
fn assert_same_cuts(after: &GeneratedPath, by_region: &GeneratedPath) {
    let (mut a, mut b) = (cuts(after), cuts(by_region));
    assert!(a.len() > 4, "{}", a.len());
    // The order did change: the turns are not all after the main passes.
    assert_ne!(a, b);
    a.sort();
    b.sort();
    assert_eq!(a, b);
    for s in &by_region.group.segments {
        if s.kind.is_fed() {
            assert!(s.end.tip.x >= 2.0 - 1e-6, "{:?}", s.end.tip);
        }
    }
}

#[test]
fn req_op_12_req_op_15_req_set_09_simultaneous_cuts_are_the_same_in_either_order() {
    let (after, by_region) = both(&SimultaneousFinishing);
    assert_same_cuts(&after, &by_region);
    eprintln!(
        "simultaneous: {:.1} s after the main passes, {:.1} s by region",
        duration(&after),
        duration(&by_region)
    );
}

#[test]
fn req_op_12_req_op_15_req_set_09_helical_cuts_are_the_same_in_either_order() {
    let (after, by_region) = both(&HelicalFinishing);
    assert_same_cuts(&after, &by_region);
    eprintln!(
        "helical: {:.1} s after the main passes, {:.1} s by region",
        duration(&after),
        duration(&by_region)
    );
}

#[test]
fn req_gc_07_req_nfr_06_by_region_is_identical_at_1_2_and_n_threads() {
    let f = Fixture::new(
        MeshSurface::new(&crankshaft()).unwrap(),
        18.0,
        &ball(DIAMETER),
    );
    let v = values(order::BY_REGION);
    let runs = openchuck_testkit::determinism::check(|| {
        let path = run(|ctx| generate(&SimultaneousFinishing, &f.input(), &v, ctx)).unwrap();
        format!("{:?} {:?}", path.group, path.notices).into_bytes()
    })
    .unwrap();
    assert_eq!(runs.len(), 4);
}

/// How far the cuts' X centres travel from one cut to the next.
fn sweep(path: &GeneratedPath) -> f64 {
    let centres: Vec<f64> = cuts(path)
        .iter()
        .map(|c| {
            let (lo, hi) = c
                .iter()
                .fold((i64::MAX, i64::MIN), |(l, h), p| (l.min(p[0]), h.max(p[0])));
            0.5 * (lo + hi) as f64 * 1e-4
        })
        .collect();
    centres.windows(2).map(|w| (w[1] - w[0]).abs()).sum()
}

#[test]
fn req_op_14_req_sim_08_the_crankshaft_extra_passes_are_cut_beside_their_region() {
    // The owner's choice (decision record 0520): by region the tool goes
    // back along the part less, and the estimated time is at most one per
    // cent longer.
    for strategy in [
        &SimultaneousFinishing as &dyn Strategy,
        &HelicalFinishing as &dyn Strategy,
    ] {
        let (after, by_region) = both(strategy);
        let (s0, s1) = (sweep(&after), sweep(&by_region));
        let (t0, t1) = (duration(&after), duration(&by_region));
        eprintln!(
            "{}: X sweep {s0:.1} -> {s1:.1} mm, time {t0:.1} -> {t1:.1} s",
            strategy.name()
        );
        assert!(s1 < 0.8 * s0, "{s0} {s1}");
        assert!(t1 <= 1.01 * t0, "{t0} {t1}");
        // The user is told, and the old order says nothing new.
        let told = |p: &GeneratedPath| {
            p.notices
                .iter()
                .any(|n| n.text.contains("pass order by region"))
        };
        assert!(told(&by_region), "{:?}", by_region.notices);
        assert!(!told(&after));
    }
}

/// [`values`] with links that stay low where the way is clear.
fn low(pass_order: &str) -> BTreeMap<String, ParameterValue> {
    let mut v = values(pass_order);
    v.insert(LINK_HEIGHT.to_owned(), ParameterValue::Text(LOW.to_owned()));
    v
}

/// `strategy` on the crankshaft with low links, after the main passes and by
/// region.
fn both_low(strategy: &dyn Strategy) -> (GeneratedPath, GeneratedPath) {
    let f = Fixture::new(
        MeshSurface::new(&crankshaft()).unwrap(),
        18.0,
        &ball(DIAMETER),
    );
    let get = |o: &str| run(|ctx| generate(strategy, &f.input(), &low(o), ctx)).unwrap();
    (get(order::AFTER_MAIN), get(order::BY_REGION))
}

/// A cutting move's two ends, the tip and A on the machine's axes: a move is a
/// straight line there, not in the part's frame, which turns with A.
type Span = [[f64; 4]; 2];

/// Every cutting move, the place it starts from included. A plunge starts
/// above the surface and is no cut of it, nor is a link or a rapid.
fn spans(path: &GeneratedPath) -> Vec<Span> {
    let rotary = RotaryMapping::of_profile(&support::machine());
    let place = |p: &ToolPose| {
        let tip = rotary.to_axis(p.tip, p.a);
        [tip.along, tip.across, tip.height, p.a.0]
    };
    let mut out = Vec::new();
    let mut from = path.group.start;
    for s in &path.group.segments {
        if s.kind == MoveKind::Cutting {
            out.push([place(&from), place(&s.end)]);
        }
        from = s.end;
    }
    out
}

/// How far apart two places may be and still be the same one, mm and degrees.
const SAME: f64 = 1e-4;

/// The spans of `old` that `new` does not cut from end to end, whichever way
/// and however many whole turns of A away. One may be cut in parts, each
/// going on along the span from where another ends; that both its ends are
/// cut at is not enough.
fn uncut(old: &[Span], new: &[Span]) -> Vec<Span> {
    let cell = |v: f64| (v / SAME).floor() as i64;
    // The spans of `new` by the cell of the tip at each end, that end first.
    let mut from: BTreeMap<[i64; 3], Vec<Span>> = BTreeMap::new();
    for &[p, q] in new {
        for span in [[p, q], [q, p]] {
            let key = [0, 1, 2].map(|i| cell(span[0][i]));
            from.entry(key).or_default().push(span);
        }
    }
    let near = |p: [f64; 4]| {
        let c = [0, 1, 2].map(|i| cell(p[i]));
        let cells =
            (0..27).map(move |k| [c[0] + k / 9 - 1, c[1] + k / 3 % 3 - 1, c[2] + k % 3 - 1]);
        cells.filter_map(|c| from.get(&c)).flatten()
    };
    let same = |p: [f64; 4], q: [f64; 4]| (0..4).all(|i| (p[i] - q[i]).abs() <= SAME);
    let cut = |[p, q]: Span| {
        let along: [f64; 4] = std::array::from_fn(|i| q[i] - p[i]);
        let square: f64 = along.iter().map(|d| d * d).sum();
        // Goes on from each place reached to those further along the span.
        let mut reached = vec![(p, 0.0)];
        while let Some((at, t)) = reached.pop() {
            if same(at, q) {
                return true;
            }
            for [start, end] in near(at) {
                let turns = ((at[3] - start[3]) / 360.0).round() * 360.0;
                let moved = |e: &[f64; 4]| [e[0], e[1], e[2], e[3] + turns];
                let (start, end) = (moved(start), moved(end));
                let u = (0..4).map(|i| (end[i] - p[i]) * along[i]).sum::<f64>() / square;
                let on = std::array::from_fn(|i| p[i] + u * along[i]);
                if same(start, at) && same(end, on) && u > t && (u <= 1.0 || same(end, q)) {
                    reached.push((end, u));
                }
            }
        }
        false
    };
    old.iter()
        .copied()
        .filter(|&s| !same(s[0], s[1]) && !cut(s))
        .collect()
}

/// Whether a note says that passes were cut from within the main ones.
fn says_joined(path: &GeneratedPath) -> bool {
    path.notices
        .iter()
        .any(|n| n.text.contains("from within the main passes"))
}

/// How often the tool leaves the cut at the machine's rapid rate.
fn lifts(path: &GeneratedPath) -> usize {
    path.group
        .segments
        .windows(2)
        .filter(|w| w[0].kind != MoveKind::Rapid && w[1].kind == MoveKind::Rapid)
        .count()
}

#[test]
fn req_op_12_a_move_counts_as_cut_only_from_end_to_end() {
    let at = |x: f64| [x, 1.0, 5.0, 30.0 * x];
    let old = [[at(0.0), at(1.0)], [at(1.0), at(2.0)], [at(2.0), at(3.0)]];
    let missing = |new: &[Span]| uncut(&old, new);
    assert!(missing(&old).is_empty());
    // Both ends of the second are cut at, but not the way between them.
    assert_eq!(missing(&[old[0], old[2]]), [old[1]]);
    // In parts, one of them back to front, a turn on, and one cut twice.
    let turned = |p: [f64; 4]| [p[0], p[1], p[2], p[3] + 360.0];
    let (first, second) = ([at(1.0), at(1.4)], [turned(at(2.0)), turned(at(1.4))]);
    assert!(missing(&[old[0], first, first, second, old[2]]).is_empty());
    // Not with a gap between the parts, nor by a way round, nor with A
    // turned the other way.
    let short = [at(1.5), at(2.0)];
    assert_eq!(missing(&[old[0], first, short, old[2]]), [old[1]]);
    let aside = [1.5, 1.1, 5.0, 45.0];
    let round = [[at(1.0), aside], [aside, at(2.0)]];
    assert_eq!(missing(&[old[0], round[0], round[1], old[2]]), [old[1]]);
    let mut back = old[1];
    back[1][3] -= 360.0;
    assert_eq!(missing(&[old[0], back, old[2]]), [old[1]]);
}

#[test]
fn req_op_14_req_op_12_req_sim_08_low_links_cut_the_extra_passes_from_within_the_main_ones() {
    for strategy in [
        &SimultaneousFinishing as &dyn Strategy,
        &HelicalFinishing as &dyn Strategy,
    ] {
        let (after, by_region) = both_low(strategy);
        // Every move the tool cuts along in the old order it still cuts
        // along, so the material left is the same (OP-12).
        let (old, new) = (spans(&after), spans(&by_region));
        let missing = uncut(&old, &new);
        let (l0, l1) = (lifts(&after), lifts(&by_region));
        let (t0, t1) = (duration(&after), duration(&by_region));
        eprintln!(
            "{}: {l0} -> {l1} lifts, {t0:.1} -> {t1:.1} s, {} of {} cutting moves missing",
            strategy.name(),
            missing.len(),
            old.len()
        );
        assert!(missing.is_empty(), "{missing:?}");
        // The check sees one move in the middle of the path not cut, though
        // both its ends still are.
        let gone =
            |cut: Span, missing: &[Span]| missing.len() == 1 && uncut(missing, &[cut]).is_empty();
        let only = |i: &usize| {
            let mut others = new.clone();
            let cut = others.remove(*i);
            gone(cut, &uncut(&old, &others))
        };
        let middle = (new.len() / 2..new.len()).find(only).unwrap();
        for kind in [MoveKind::Rapid, MoveKind::Linking] {
            let mut broken = by_region.clone();
            let segments = broken.group.segments.iter_mut();
            let mut cuts = segments.filter(|s| s.kind == MoveKind::Cutting);
            cuts.nth(middle).unwrap().kind = kind;
            let missing = uncut(&old, &spans(&broken));
            assert!(gone(new[middle], &missing), "{kind:?} {missing:?}");
        }
        assert!(l1 < l0, "{l0} {l1}");
        assert!(t1 < t0, "{t0} {t1}");
        // The user is told. Helical finishing's turns here are arcs between
        // the webs: going back to the helix from their far end would cut
        // most of a turn twice, so they are cut beside it as before.
        if strategy.name() == SimultaneousFinishing.name() {
            assert!(says_joined(&by_region), "{:?}", by_region.notices);
        }
    }
}

#[test]
fn req_gc_07_req_nfr_06_joined_passes_are_identical_at_1_2_and_n_threads() {
    let f = Fixture::new(
        MeshSurface::new(&crankshaft()).unwrap(),
        18.0,
        &ball(DIAMETER),
    );
    let v = low(order::BY_REGION);
    let runs = openchuck_testkit::determinism::check(|| {
        let path = run(|ctx| generate(&SimultaneousFinishing, &f.input(), &v, ctx)).unwrap();
        format!("{:?} {:?}", path.group, path.notices).into_bytes()
    })
    .unwrap();
    assert_eq!(runs.len(), 4);
}

/// A shaft with two shoulders: each has a whole turn, which starts and ends
/// beside the helix.
fn shaft() -> TriangleMesh {
    openchuck_testkit::parts::revolve(
        &[
            (0.0, 5.0),
            (15.0, 5.0),
            (15.0, 9.0),
            (30.0, 9.0),
            (30.0, 6.0),
            (45.0, 6.0),
        ],
        90,
    )
}

#[test]
fn req_op_14_req_op_04_a_turn_at_a_shoulder_is_cut_as_the_helix_comes_by() {
    let f = Fixture::new(MeshSurface::new(&shaft()).unwrap(), 12.0, &ball(DIAMETER));
    let get = |o: &str| run(|ctx| generate(&HelicalFinishing, &f.input(), &low(o), ctx)).unwrap();
    let (after, by_region) = (get(order::AFTER_MAIN), get(order::BY_REGION));
    assert!(says_joined(&by_region), "{:?}", by_region.notices);
    assert!(!says_joined(&after));
    assert!(lifts(&by_region) < lifts(&after));
    assert!(duration(&by_region) < duration(&after));
    // Turned the same way all along (OP-15): A never goes back while it cuts.
    let mut a = by_region.group.start.a.0;
    for s in &by_region.group.segments {
        if s.kind == MoveKind::Cutting {
            assert!(s.end.a.0 >= a - 1e-9, "{a} {:?}", s.end.a);
        }
        a = s.end.a.0;
    }
}

#[test]
fn req_op_14_req_op_11_no_main_pass_is_interrupted_with_tangent_arc_entry() {
    // With a tangent arc every pass keeps its own arc in and out, so every
    // link lifts and a joined pass would cost a lift and two arcs more.
    let f = Fixture::new(MeshSurface::new(&shaft()).unwrap(), 12.0, &ball(DIAMETER));
    for strategy in [
        &HelicalFinishing as &dyn Strategy,
        &SimultaneousFinishing as &dyn Strategy,
    ] {
        let get = |o: &str| {
            let mut v = low(o);
            v.insert(
                names::ENTRY.to_owned(),
                ParameterValue::Text("lead".to_owned()),
            );
            run(|ctx| generate(strategy, &f.input(), &v, ctx)).unwrap()
        };
        let (after, by_region) = (get(order::AFTER_MAIN), get(order::BY_REGION));
        assert!(!says_joined(&by_region), "{:?}", by_region.notices);
        assert_eq!(lifts(&by_region), lifts(&after), "{}", strategy.name());
    }
}

#[test]
fn req_op_15_req_op_20_a_contour_with_a_lead_angle_is_not_turned_round() {
    // The lead leans the tool towards its travel, so a contour cut from its
    // other end would lean it away.
    // A round bar with a slot along it, whose walls are hidden.
    let mut section: Vec<(f64, f64)> = (8..=82)
        .map(|k| {
            let t = (90.0 + 4.0 * f64::from(k)).to_radians();
            (10.0 * t.cos(), 10.0 * t.sin())
        })
        .collect();
    let (y, _) = section[0];
    section.extend([(-y, 3.0), (y, 3.0)]);
    let part = openchuck_testkit::parts::prism(&section, 0.0, 20.0, 4);
    let f = Fixture::new(MeshSurface::new(&part).unwrap(), 12.0, &ball(DIAMETER));
    let reversed = |lead: f64| {
        let get = |o: &str| {
            let mut v = low(o);
            v.insert("lead_angle".to_owned(), ParameterValue::Number(lead));
            run(|ctx| generate(&SimultaneousFinishing, &f.input(), &v, ctx)).unwrap()
        };
        let (after, by_region) = (get(order::AFTER_MAIN), get(order::BY_REGION));
        let moves = |p: &GeneratedPath| -> BTreeSet<[[i64; 4]; 2]> {
            cuts(p)
                .iter()
                .flat_map(|c| c.windows(2).map(|w| [w[0], w[1]]).collect::<Vec<_>>())
                .collect()
        };
        let new = moves(&by_region);
        moves(&after)
            .iter()
            .filter(|m| !new.contains(*m) && new.contains(&[m[1], m[0]]))
            .count()
    };
    // Without a lead some are, or this would show nothing.
    assert!(reversed(0.0) > 0);
    assert_eq!(reversed(10.0), 0);
}

#[test]
fn req_sim_08_req_op_20_the_hidden_surfaces_note_agrees_with_the_order() {
    let (_, by_region) = both_low(&SimultaneousFinishing);
    assert!(says_joined(&by_region));
    let note = by_region
        .notices
        .iter()
        .find(|n| n.text.starts_with("surfaces hidden from the drive"))
        .unwrap();
    assert!(note.text.contains("passes of their own"), "{}", note.text);
    assert!(!note.text.contains("after the main"), "{}", note.text);
}

#[test]
fn req_op_11_req_nfr_07_a_turn_no_helix_fits_into_is_cut_in_the_cut() {
    // No helix fits beside a shoulder, so by itself its turn is refused. From
    // within the main pass the tool goes on to it in the cut, with no entry.
    let f = Fixture::new(MeshSurface::new(&shaft()).unwrap(), 12.0, &ball(DIAMETER));
    let get = |o: &str| {
        let mut v = low(o);
        v.insert(
            names::ENTRY.to_owned(),
            ParameterValue::Text("helix".to_owned()),
        );
        run(|ctx| generate(&HelicalFinishing, &f.input(), &v, ctx))
    };
    let refused = get(order::AFTER_MAIN).unwrap_err().to_string();
    assert!(refused.starts_with("Helix entry"), "{refused}");
    assert!(says_joined(&get(order::BY_REGION).unwrap()));
}
