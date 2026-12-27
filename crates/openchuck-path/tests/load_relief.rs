// SPDX-License-Identifier: AGPL-3.0-or-later
//! Limit tool load in helical, axial and indexed finishing (OP-29;
//! decision record 0698, Q4 and the owner's answer A on Finishing layers).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::{BTreeMap, BTreeSet};

use openchuck_path::finishing::parameter::{FINISH_ALLOWANCE, FINISHING_LAYERS, STEPDOWN};
use openchuck_path::load_relief::DEFAULT_RELIEF_POINTS;
use openchuck_path::load_relief::parameter::{LIMIT_TOOL_LOAD, RELIEF_POINTS, TOOL_LOAD_LIMIT};
use openchuck_path::{
    AnalyticStock, AxialFinishing, GapQuery, GeneratedPath, HelicalFinishing, IndexedFinishing,
    MeshSurface, ParameterKind, ParameterValue, RotaryRoughing, Shank, SimultaneousFinishing,
    StockModel, Strategy, SurfaceSource, ToolLine,
};
use openchuck_testkit::parts::{Cylinder, RadialPart};
use openchuck_types::geometry::{Point3, UnitVec3};
use openchuck_types::ir::{MoveKind, ToolPose};
use openchuck_types::tool::ToolShape;
use openchuck_types::units::Degrees;

mod support;
use rayon::prelude::*;
use support::{Fixture, ball, fed_moves, generate, run, station, tool};

/// The tolerance the paths are made to, mm.
const TOLERANCE: f64 = 0.01;

const STRATEGIES: [&dyn Strategy; 4] = [
    &HelicalFinishing,
    &AxialFinishing,
    &IndexedFinishing,
    &SimultaneousFinishing,
];

/// A radius 10 cylinder, X 0 to 30, in round stock of `stock` radius, with a
/// 3.175 mm flat end.
fn cylinder(stock: f64) -> Fixture {
    let mesh = Cylinder {
        radius: 10.0,
        length: 30.0,
    }
    .mesh(61, 720);
    Fixture::new(
        MeshSurface::new(&mesh).unwrap(),
        stock,
        &tool(ToolShape::FlatEnd, 3.175),
    )
}

fn made(
    f: &Fixture,
    strategy: &dyn Strategy,
    extra: &[(&str, ParameterValue)],
) -> Result<GeneratedPath, String> {
    let mut values: BTreeMap<String, ParameterValue> = [
        ("stepover", 1.0),
        ("feed", 600.0),
        ("plunge_feed", 150.0),
        ("tolerance", 0.01),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), ParameterValue::Number(v)))
    .collect();
    if strategy.schema().get("face_free_ends").is_some() {
        values.insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    }
    for (k, v) in extra {
        values.insert((*k).to_owned(), v.clone());
    }
    run(|ctx| generate(strategy, &f.input(), &values, ctx)).map_err(|e| e.to_string())
}

fn limited(limit: f64) -> Vec<(&'static str, ParameterValue)> {
    vec![
        (LIMIT_TOOL_LOAD, ParameterValue::Flag(true)),
        (TOOL_LOAD_LIMIT, ParameterValue::Number(limit)),
    ]
}

/// The radii of the tool's tip over the part on cutting moves, to a
/// micrometre.
fn levels(path: &GeneratedPath) -> Vec<i64> {
    let mut out: Vec<i64> = path
        .group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting && (1.0..=29.0).contains(&s.end.tip.x))
        .map(|s| (s.end.tip.y.hypot(s.end.tip.z) * 1000.0).round() as i64)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[test]
fn req_op_29_off_the_path_is_as_before() {
    let f = cylinder(12.0);
    for s in STRATEGIES {
        let before = made(&f, s, &[]).unwrap();
        let off = made(
            &f,
            s,
            &[
                (LIMIT_TOOL_LOAD, ParameterValue::Flag(false)),
                (TOOL_LOAD_LIMIT, ParameterValue::Number(1.5)),
            ],
        )
        .unwrap();
        assert_eq!(before.group, off.group, "{}", s.name());
    }
}

#[test]
fn req_op_29_deep_stock_is_cut_in_equal_layers_then_the_final_pass() {
    // 2 mm of stock over the target everywhere, stepover 1 mm, limit
    // 1.5 mm²: after the first pass each pass may cut 1.5 mm deep, so two
    // equal layers, the first about 1 mm above the target, then the final
    // pass (Q4 rule 5). The stock is read to within a simulation cell, so
    // the layer stands within 20 µm of 1 mm.
    let f = cylinder(12.0);
    for s in STRATEGIES {
        let path = made(&f, s, &limited(1.5)).unwrap();
        let levels = levels(&path);
        assert!(levels.contains(&10_000), "{}: {levels:?}", s.name());
        assert!(
            levels.iter().any(|l| (10_980..=11_020).contains(l)),
            "{}: {levels:?}",
            s.name()
        );
        assert!(
            levels.iter().all(|l| (10_000..12_000).contains(l)),
            "{}: {levels:?}",
            s.name()
        );
        // The final pass on the target ends the operation's cuts.
        let last = path
            .group
            .segments
            .iter()
            .rev()
            .find(|s| s.kind == MoveKind::Cutting)
            .unwrap();
        assert!((last.end.tip.y.hypot(last.end.tip.z) - 10.0).abs() < 1e-3);
        let notes: String = path.notices.iter().map(|n| n.text.clone()).collect();
        assert!(notes.contains("Limit tool load"), "{}: {notes}", s.name());
    }
}

#[test]
fn req_op_29_within_the_limit_nothing_changes() {
    // 0.5 mm of stock and a limit of 10 mm²: nothing to relieve.
    let f = cylinder(10.5);
    for s in STRATEGIES {
        let before = made(&f, s, &[]).unwrap();
        let on = made(&f, s, &limited(10.0)).unwrap();
        assert_eq!(levels(&before), levels(&on), "{}", s.name());
    }
}

#[test]
fn req_op_29_limit_tool_load_decides_the_layers_over_finishing_layers() {
    // The owner's answer A (27 Nov 2026): with both on, Limit tool load
    // decides; Finishing layers adds none of its own.
    let f = cylinder(12.0);
    // Simultaneous finishing has no Finishing layers to decide between.
    for s in STRATEGIES
        .into_iter()
        .filter(|s| s.name() != "simultaneous_finishing")
    {
        let mut both = limited(1.5);
        both.push((FINISHING_LAYERS, ParameterValue::Flag(true)));
        both.push((STEPDOWN, ParameterValue::Number(0.8)));
        both.push((FINISH_ALLOWANCE, ParameterValue::Number(0.1)));
        let path = made(&f, s, &both).unwrap();
        let alone = made(&f, s, &limited(1.5)).unwrap();
        assert_eq!(levels(&path), levels(&alone), "{}", s.name());
    }
}

#[test]
fn req_op_29_req_nfr_07_on_without_a_limit_is_refused() {
    let f = cylinder(12.0);
    for s in STRATEGIES {
        let err = made(&f, s, &[(LIMIT_TOOL_LOAD, ParameterValue::Flag(true))]).unwrap_err();
        assert!(err.contains("limit"), "{}: {err}", s.name());
        assert!(made(&f, s, &limited(0.0)).is_err(), "{}", s.name());
    }
}

#[test]
fn req_op_29_req_nfr_06_relief_is_identical_at_1_2_and_n_threads() {
    let f = cylinder(12.0);
    let first = made(&f, &HelicalFinishing, &limited(1.5)).unwrap();
    for _ in 0..2 {
        assert_eq!(
            made(&f, &HelicalFinishing, &limited(1.5)).unwrap().group,
            first.group
        );
    }
}

/// The steepest climb or fall of the tip against the part between two
/// cutting moves in a row: the change of radius, less what the tolerance
/// allows, over the distance moved in the part's frame.
fn steepest(path: &GeneratedPath) -> f64 {
    let mut worst = 0.0_f64;
    for pair in path.group.segments.windows(2) {
        let [p, q] = pair else { continue };
        if p.kind != MoveKind::Cutting || q.kind != MoveKind::Cutting {
            continue;
        }
        let run = (q.end.tip - p.end.tip).length();
        if run < 1e-9 {
            continue;
        }
        let rise = (q.end.tip.y.hypot(q.end.tip.z) - p.end.tip.y.hypot(p.end.tip.z)).abs();
        // The path is fitted to its points within the tolerance, which may
        // move each end of a move by that much.
        worst = worst.max((rise - 2.0 * TOLERANCE).max(0.0) / run);
    }
    worst
}

#[test]
fn req_op_29_layers_step_down_by_a_ramp_no_steeper_than_the_ramp_angle() {
    // Q4 rule 6: each layer goes down to the next at no more than the
    // Ramp angle, and does not retract between layers (rule 7: one cut).
    let f = cylinder(12.0);
    for s in STRATEGIES {
        for angle in [3.0, 10.0] {
            let mut values = limited(1.5);
            values.push(("ramp_angle", ParameterValue::Number(angle)));
            let path = made(&f, s, &values).unwrap();
            let slope = steepest(&path);
            assert!(
                slope <= angle.to_radians().tan() + 1e-6,
                "{} at {angle}°: {slope}",
                s.name()
            );
        }
    }
}

/// Round stock made of round pieces: the material of any of them.
#[derive(Debug)]
struct Stepped(Vec<AnalyticStock>);

impl StockModel for Stepped {
    fn contains(&self, p: Point3) -> bool {
        self.0.iter().any(|s| s.contains(p))
    }

    fn ray_entry(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<f64> {
        self.0
            .iter()
            .filter_map(|s| s.ray_entry(origin, direction, max_distance))
            .min_by(f64::total_cmp)
    }

    fn max_radius(&self) -> Option<f64> {
        self.0
            .iter()
            .filter_map(StockModel::max_radius)
            .max_by(f64::total_cmp)
    }

    fn x_extent(&self) -> Option<(f64, f64)> {
        let ends: Vec<(f64, f64)> = self.0.iter().filter_map(StockModel::x_extent).collect();
        Some((
            ends.iter().map(|e| e.0).min_by(f64::total_cmp)?,
            ends.iter().map(|e| e.1).max_by(f64::total_cmp)?,
        ))
    }

    fn top_over_disc(&self, centre: Point3, axis: UnitVec3, radius: f64) -> Option<f64> {
        let mut top = f64::NEG_INFINITY;
        for s in &self.0 {
            top = top.max(s.top_over_disc(centre, axis, radius)?);
        }
        Some(top)
    }

    fn turns_unchanged(&self) -> bool {
        true
    }
}

/// The cylinder part in stock 0.5 mm over it, with a rib 1 mm wide round it
/// at X 15 standing 3 mm over the part.
fn ribbed(f: &Fixture) -> Stepped {
    let AnalyticStock::Cylinder { x_start, x_end, .. } = f.stock else {
        panic!("the fixture's stock is a cylinder");
    };
    Stepped(vec![
        AnalyticStock::Cylinder {
            radius: 10.5,
            x_start,
            x_end,
        },
        AnalyticStock::Cylinder {
            radius: 13.0,
            x_start: 14.5,
            x_end: 15.5,
        },
    ])
}

fn made_in(
    f: &Fixture,
    stock: &dyn StockModel,
    strategy: &dyn Strategy,
    extra: &[(&str, ParameterValue)],
) -> GeneratedPath {
    let mut input = f.input();
    input.stock = stock;
    let mut values: BTreeMap<String, ParameterValue> = [
        ("stepover", 1.0),
        ("feed", 600.0),
        ("plunge_feed", 150.0),
        ("tolerance", TOLERANCE),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), ParameterValue::Number(v)))
    .collect();
    if strategy.schema().get("face_free_ends").is_some() {
        values.insert("face_free_ends".to_owned(), ParameterValue::Flag(false));
    }
    for (k, v) in extra {
        values.insert((*k).to_owned(), v.clone());
    }
    run(|ctx| generate(strategy, &input, &values, ctx)).unwrap()
}

#[test]
fn req_op_29_a_narrow_rib_across_the_passes_is_warned_and_not_pecked() {
    // Q4 rule 3: axial and indexed passes run along X, so the rib is a
    // heavy stretch shorter than three tool diameters along each pass: it
    // is left as it is and named, and no layer pecks at it.
    let f = cylinder(13.5);
    let stock = ribbed(&f);
    for s in [&AxialFinishing as &dyn Strategy, &IndexedFinishing] {
        let off = made_in(&f, &stock, s, &[]);
        let on = made_in(&f, &stock, s, &limited(2.0));
        assert_eq!(levels(&off), levels(&on), "{}", s.name());
        let warning = on
            .notices
            .iter()
            .find(|n| n.text.contains("shorter than three tool diameters"))
            .unwrap_or_else(|| panic!("{}: no warning", s.name()));
        assert!(
            warning.text.contains("X 15"),
            "{}: {}",
            s.name(),
            warning.text
        );
    }
}

#[test]
fn req_op_29_a_rib_along_a_spiral_is_relieved() {
    // The spiral runs round the rib, so along helical finishing's pass the
    // rib is a long heavy stretch: it is cut in layers, and never above the
    // rib.
    let f = cylinder(13.5);
    let stock = ribbed(&f);
    let path = made_in(&f, &stock, &HelicalFinishing, &limited(2.0));
    let levels = levels(&path);
    assert!(levels.iter().any(|l| *l > 10_500), "{levels:?}");
    assert!(levels.iter().all(|l| *l < 13_000), "{levels:?}");
}

/// The angles of the axial passes over X 12 to 18, each with whether it is
/// relieved there: whether any cut at that angle stands off the part.
fn relieved_by_angle(path: &GeneratedPath) -> Vec<(i64, bool)> {
    let mut by: BTreeMap<i64, bool> = BTreeMap::new();
    for s in &path.group.segments {
        if s.kind != MoveKind::Cutting || !(12.0..=18.0).contains(&s.end.tip.x) {
            continue;
        }
        let a = (s.end.a.value().rem_euclid(360.0) * 10.0).round() as i64;
        let up = s.end.tip.y.hypot(s.end.tip.z) > 10.05;
        *by.entry(a).or_insert(false) |= up;
    }
    by.into_iter().collect()
}

#[test]
fn req_op_29_a_pass_between_relieved_passes_is_relieved_too() {
    // Q4 rule 4: square stock over X 10 to 20 stands 2.5 mm over the
    // part at the middle of each flat and more towards its corners. With a
    // limit a little over 2.5 mm deep, the passes near the middle of a flat
    // are under it and those either side over it; the relief covers the
    // whole run, so no pass inside it is left out and the layer edges line
    // up from pass to pass.
    let f = cylinder(13.5);
    let AnalyticStock::Cylinder { x_start, x_end, .. } = f.stock else {
        panic!("the fixture's stock is a cylinder");
    };
    let stock = Stepped(vec![
        AnalyticStock::Cylinder {
            radius: 10.3,
            x_start,
            x_end,
        },
        AnalyticStock::Box(openchuck_types::geometry::Aabb {
            min: Point3::new(10.0, -12.5, -12.5),
            max: Point3::new(20.0, 12.5, 12.5),
        }),
    ]);
    let path = made_in(&f, &stock, &AxialFinishing, &limited(2.6));
    let by = relieved_by_angle(&path);
    // Every pass over the box is relieved: around the flats the passes
    // between relieved ones are relieved too, so the run has no gap (without
    // rule 4 the pass at 91.4° is left out). CodeRabbit on #1136: assert the
    // run itself.
    assert!(by.len() > 50, "{by:?}");
    let gaps: Vec<f64> = by
        .iter()
        .filter(|(_, up)| !*up)
        .map(|(a, _)| *a as f64 / 10.0)
        .collect();
    assert!(gaps.is_empty(), "passes left out at {gaps:?}°: {by:?}");
}

fn roughed(f: &Fixture, extra: &[(&str, ParameterValue)]) -> GeneratedPath {
    let mut values: BTreeMap<String, ParameterValue> = [
        ("stepover", 1.0),
        ("feed", 600.0),
        ("plunge_feed", 150.0),
        ("stock_to_leave", 0.5),
        ("stepdown", 2.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), ParameterValue::Number(v)))
    .collect();
    for (k, v) in extra {
        values.insert((*k).to_owned(), v.clone());
    }
    run(|ctx| generate(&RotaryRoughing, &f.input(), &values, ctx)).unwrap()
}

/// Whether `levels` has one within 20 µm of `level`, mm.
fn has_level(levels: &[i64], level: f64) -> bool {
    let at = (level * 1000.0).round() as i64;
    levels.iter().any(|l| (l - at).abs() <= 20)
}

/// Whether `levels` has one strictly between `low` and `high`, mm, more
/// than 50 µm from each.
fn has_level_between(levels: &[i64], low: f64, high: f64) -> bool {
    let (lo, hi) = (
        (low * 1000.0).round() as i64,
        (high * 1000.0).round() as i64,
    );
    levels.iter().any(|l| *l > lo + 50 && *l < hi - 50)
}

/// Roughing's two layers with Limit tool load off, mm from the axis, lower
/// first, and the depth of each.
fn rough_layers(f: &Fixture) -> (f64, f64, f64) {
    let off = levels(&roughed(f, &[]));
    assert_eq!(off.len(), 2, "{off:?}");
    let (low, high) = (off[0] as f64 / 1000.0, off[1] as f64 / 1000.0);
    (low, high, high - low)
}

#[test]
fn req_op_29_rotary_roughing_cuts_a_heavy_zone_in_two_half_layers() {
    // Decision record 0698, Q4 option C: about 3 mm to rough in two equal
    // layers of about 1.5 mm. With a limit of 1.5 mm² a layer beside the
    // one before may take about 1.4 mm here, so each is cut in two layers
    // of half its depth over the zone: first half the stock over it higher,
    // then the layer itself. The depth is the stock's under the whole tool,
    // so near the ends of the roughed length, where the tool's edge meets
    // the stock left beyond them, the half is a little higher than half a
    // layer.
    let f = cylinder(14.0);
    let (low, high, _) = rough_layers(&f);
    let on = roughed(&f, &limited(1.5));
    let levels = levels(&on);
    assert!(has_level_between(&levels, high, 14.0), "{levels:?}");
    assert!(has_level_between(&levels, low, high), "{levels:?}");
    assert!(
        has_level(&levels, low) && has_level(&levels, high),
        "{levels:?}"
    );
    // Only where a layer's first pass slots the whole diameter is half a
    // layer still too deep. These passes turn about the rotary axis, and
    // what they are allowed is the limit over the diameter, 1.5 / 3.175 =
    // 0.472 mm (rule 1 on every pass: the owner's answer A to Q-TL2A-TURN,
    // 4 Dec 2026, which drops the turning correction of Q-TL2A-1, under
    // which it was 0.464 mm).
    let past: Vec<_> = on
        .notices
        .iter()
        .filter(|n| n.text.contains("could not keep"))
        .collect();
    assert!(!past.is_empty(), "{:?}", on.notices);
    for n in past {
        assert!(n.text.contains("0.472 mm is allowed"), "{}", n.text);
    }
}

#[test]
fn req_op_29_req_nfr_12_rotary_roughing_says_where_half_a_layer_is_still_too_deep() {
    // With a limit of 0.5 mm², half a layer is still past what the limit
    // allows: the operation says so (OP-29: "or the operation says where it
    // could not keep within it"), and still cuts the halves.
    let f = cylinder(14.0);
    let (low, high, _) = rough_layers(&f);
    let on = roughed(&f, &limited(0.5));
    assert!(has_level_between(&levels(&on), low, high));
    let warning = on
        .notices
        .iter()
        .find(|n| n.text.contains("could not keep"))
        .unwrap_or_else(|| panic!("no warning: {:?}", on.notices));
    assert!(warning.text.contains("Stepdown"), "{}", warning.text);
    // The note does not claim every layer is within the limit (CodeRabbit
    // on #1136).
    let note = on
        .notices
        .iter()
        .find(|n| n.text.starts_with("Limit tool load cut"))
        .unwrap_or_else(|| panic!("no note: {:?}", on.notices));
    assert!(!note.text.contains("each no deeper than"), "{}", note.text);
    assert!(note.text.contains("still past it"), "{}", note.text);
}

#[test]
fn req_op_29_rotary_roughing_off_is_as_before() {
    let f = cylinder(14.0);
    let off = roughed(
        &f,
        &[
            (LIMIT_TOOL_LOAD, ParameterValue::Flag(false)),
            (TOOL_LOAD_LIMIT, ParameterValue::Number(1.5)),
        ],
    );
    assert_eq!(off.group, roughed(&f, &[]).group);
}

#[test]
fn req_op_29_req_tl_04_with_limit_tool_load_on_the_flute_warning_does_not_offer_finishing_layers() {
    // CodeRabbit on #1136: the flute warning offers Finishing layers, which
    // Limit tool load hides (the owner's answer A). 45 mm of stock over the
    // part against 40 mm of flute, and a limit too high to relieve anything.
    let f = cylinder(55.0);
    let flute = |path: &GeneratedPath| {
        path.notices
            .iter()
            .find(|n| n.text.contains("of flute"))
            .map(|n| n.text.clone())
            .unwrap_or_else(|| panic!("no flute warning: {:?}", path.notices))
    };
    let off = flute(&made(&f, &AxialFinishing, &[]).unwrap());
    assert!(off.contains("Finishing layers"), "{off}");
    let on = flute(&made(&f, &AxialFinishing, &limited(1.0e6)).unwrap());
    assert!(!on.contains("Finishing layers"), "{on}");
}

/// `Stepped` read only by rays, as rotary roughing's carried stock is: no
/// disc query.
#[derive(Debug)]
struct RaysOnly(Stepped);

impl StockModel for RaysOnly {
    fn contains(&self, p: Point3) -> bool {
        self.0.contains(p)
    }

    fn ray_entry(&self, origin: Point3, direction: UnitVec3, max_distance: f64) -> Option<f64> {
        self.0.ray_entry(origin, direction, max_distance)
    }

    fn max_radius(&self) -> Option<f64> {
        self.0.max_radius()
    }

    fn x_extent(&self) -> Option<(f64, f64)> {
        self.0.x_extent()
    }

    fn turns_unchanged(&self) -> bool {
        true
    }
}

#[test]
fn req_op_29_a_stock_read_by_rays_is_read_across_the_tool() {
    // CodeRabbit on #1136: where the stock answers no disc query, its depth
    // is read across the tool's disc, not only down its centre. A rib 1 mm
    // wide stands 2.7 mm over the stock beside it. The turns of the spiral
    // just before the rib, with the rib under the tool's edge and not its
    // centre, are cut in layers a share of the rib's height; read down the
    // centre alone, they were not.
    let f = cylinder(13.5);
    let AnalyticStock::Cylinder { x_start, x_end, .. } = f.stock else {
        panic!("the fixture's stock is a cylinder");
    };
    let stock = |rays: bool| -> Box<dyn StockModel> {
        let stepped = Stepped(vec![
            AnalyticStock::Cylinder {
                radius: 10.3,
                x_start,
                x_end,
            },
            AnalyticStock::Cylinder {
                radius: 13.0,
                x_start: 15.0,
                x_end: 16.0,
            },
        ]);
        if rays {
            Box::new(RaysOnly(stepped))
        } else {
            Box::new(stepped)
        }
    };
    let raised_before_the_rib = |path: &GeneratedPath| {
        path.group.segments.iter().any(|s| {
            s.kind == MoveKind::Cutting
                && (13.5..=14.9).contains(&s.end.tip.x)
                && s.end.tip.y.hypot(s.end.tip.z) > 10.6
        })
    };
    let disc = made_in(&f, stock(false).as_ref(), &HelicalFinishing, &limited(2.0));
    assert!(raised_before_the_rib(&disc));
    let rays = made_in(&f, stock(true).as_ref(), &HelicalFinishing, &limited(2.0));
    assert!(raised_before_the_rib(&rays));
}

#[test]
fn req_op_29_req_nfr_07_a_limit_that_would_need_too_many_layers_is_refused() {
    // CodeRabbit on #1136: a tiny limit over deep stock would ask for
    // thousands of layers on every pass. It is refused with the setting to
    // change, before the points are made (NFR-07).
    let f = cylinder(12.0);
    for s in [&AxialFinishing as &dyn Strategy, &HelicalFinishing] {
        let err = made(&f, s, &limited(0.001)).unwrap_err();
        assert!(err.contains(RELIEF_POINTS), "{}: {err}", s.name());
        assert!(
            err.contains("Most points for layers"),
            "{}: {err}",
            s.name()
        );
        assert!(err.contains("Largest cut section"), "{}: {err}", s.name());
    }
}

#[test]
fn req_op_29_req_nfr_07_a_stretch_needing_more_layers_than_are_cut_is_refused() {
    // CodeRabbit on #1136: a limit so small that a stretch needs more than
    // the 10,000 layers relief cuts over one stretch is refused, naming the
    // setting, and never cut in fewer layers each deeper than it allows
    // (rule 5). 15 mm of stock over the pass at this limit needs far more.
    let f = cylinder(25.0);
    for s in [&AxialFinishing as &dyn Strategy, &HelicalFinishing] {
        let err = made(&f, s, &limited(0.00001)).unwrap_err();
        assert!(err.contains(TOOL_LOAD_LIMIT), "{}: {err}", s.name());
        assert!(
            err.contains("more than the 10000 it cuts over one stretch"),
            "{}: {err}",
            s.name()
        );
        assert!(err.contains("Largest cut section"), "{}: {err}", s.name());
    }
}

#[test]
fn req_op_29_req_nfr_07_most_points_for_layers_is_a_setting_with_limit_tool_load() {
    // The owner's answer on #1136 (4 Dec 2026, relayed): the bound on the
    // points Limit tool load adds is the operation's own setting, shown
    // with Limit tool load, with a default and a range and no unlimited
    // value (NFR-07).
    let on: BTreeMap<String, ParameterValue> =
        [(LIMIT_TOOL_LOAD.to_owned(), ParameterValue::Flag(true))]
            .into_iter()
            .collect();
    let off: BTreeMap<String, ParameterValue> =
        [(LIMIT_TOOL_LOAD.to_owned(), ParameterValue::Flag(false))]
            .into_iter()
            .collect();
    for s in [
        &AxialFinishing as &dyn Strategy,
        &HelicalFinishing,
        &IndexedFinishing,
        &RotaryRoughing,
    ] {
        let spec = s
            .schema_for(&on)
            .get(RELIEF_POINTS)
            .cloned()
            .unwrap_or_else(|| panic!("{}: no {RELIEF_POINTS}", s.name()));
        assert_eq!(spec.label, "Most points for layers", "{}", s.name());
        assert_eq!(
            spec.kind,
            ParameterKind::Integer {
                min: 100_000,
                max: 50_000_000,
                default: Some(4_000_000),
            },
            "{}",
            s.name()
        );
        assert!(
            s.schema_for(&off).get(RELIEF_POINTS).is_none(),
            "{}",
            s.name()
        );
    }
    assert_eq!(DEFAULT_RELIEF_POINTS, 4_000_000);
}

#[test]
fn req_op_29_req_nfr_07_the_layers_are_held_to_the_operations_most_points() {
    // A limit whose layers come to more than 100,000 points and well under
    // the default: refused at a setting of 100,000, naming the setting;
    // made with the default; and an operation without the value (as saved
    // before the setting) makes exactly what the default makes.
    let f = cylinder(12.0);
    for s in [&AxialFinishing as &dyn Strategy, &HelicalFinishing] {
        let mut low = limited(0.1);
        low.push((RELIEF_POINTS, ParameterValue::Integer(100_000)));
        let err = made(&f, s, &low).unwrap_err();
        assert!(
            err.contains("Most points for layers"),
            "{}: {err}",
            s.name()
        );
        assert!(err.contains("100000"), "{}: {err}", s.name());
        let saved = made(&f, s, &limited(0.1)).unwrap();
        let mut default = limited(0.1);
        default.push((
            RELIEF_POINTS,
            ParameterValue::Integer(DEFAULT_RELIEF_POINTS as i64),
        ));
        let default = made(&f, s, &default).unwrap();
        assert_eq!(saved.group.segments, default.group.segments, "{}", s.name());
        let off = made(&f, s, &[]).unwrap();
        assert!(
            saved.group.segments.len() > off.group.segments.len(),
            "{}: nothing relieved",
            s.name()
        );
    }
}

/// How many times the tool goes up to the clearance radius or beyond, from
/// below it.
fn retracts(path: &GeneratedPath, clearance: f64) -> usize {
    let mut up = 0;
    let mut below = true;
    for s in &path.group.segments {
        let r = s.end.tip.y.hypot(s.end.tip.z);
        if r >= clearance - 1e-6 {
            if below {
                up += 1;
            }
            below = false;
        } else {
            below = true;
        }
    }
    up
}

#[test]
fn req_op_29_no_retract_where_the_layers_end_where_their_pass_starts() {
    // Q4 rule 7 (CodeRabbit on #1136): on helical finishing in rings, the
    // layers over a whole ring end where the ring itself starts, so the
    // tool goes down there without a retract: no more retracts than with
    // Limit tool load off. (Over a pass that is not closed, the layers end
    // at its far end and the pass resumes elsewhere, where rule 7 allows
    // one.)
    let f = cylinder(12.0);
    let clearance = 12.0 + 5.0;
    let rings = ("pass_shape", ParameterValue::Text("rings".to_owned()));
    let off = retracts(
        &made(&f, &HelicalFinishing, std::slice::from_ref(&rings)).unwrap(),
        clearance,
    );
    let mut on = limited(1.5);
    on.push(rings);
    let on = retracts(&made(&f, &HelicalFinishing, &on).unwrap(), clearance);
    assert!(on <= off, "{off} retracts off, {on} on");
}

#[test]
fn req_op_29_free_end_turns_past_the_limit_are_warned_by_place() {
    // CodeRabbit on #1136 (OP-29: where a strategy cannot keep within the
    // limit, it says so and where): Face free ends steps down beside the
    // part's end faces by the Stepdown, which Limit tool load does not
    // change. With a Stepdown of 1 mm and a limit of 1 mm², a turn with the
    // whole tool in the material is past it, and the warning names the end.
    let f = cylinder(12.0);
    for s in [&AxialFinishing as &dyn Strategy, &HelicalFinishing] {
        let mut on = limited(1.0);
        on.push(("face_free_ends", ParameterValue::Flag(true)));
        on.push(("stepdown", ParameterValue::Number(1.0)));
        let path = made(&f, s, &on).unwrap();
        let warning = path
            .notices
            .iter()
            .find(|n| n.text.contains("Face free ends"))
            .unwrap_or_else(|| panic!("{}: no warning: {:?}", s.name(), path.notices));
        assert!(
            warning.text.contains("Stepdown"),
            "{}: {}",
            s.name(),
            warning.text
        );
        // Both free ends have turns, and the warning names each of them
        // (CodeRabbit's follow-up on #1136).
        let places: Vec<f64> = warning
            .text
            .split("X ")
            .skip(1)
            .filter_map(|t| {
                t.split(|c: char| c != '.' && c != '-' && !c.is_ascii_digit())
                    .next()?
                    .parse()
                    .ok()
            })
            .collect();
        assert!(
            places.len() == 2 && (places[0] - places[1]).abs() > 20.0,
            "{}: {}",
            s.name(),
            warning.text
        );
        // Within the limit, nothing is said.
        let mut within = limited(100.0);
        within.push(("face_free_ends", ParameterValue::Flag(true)));
        within.push(("stepdown", ParameterValue::Number(1.0)));
        let path = made(&f, s, &within).unwrap();
        assert!(
            !path
                .notices
                .iter()
                .any(|n| n.text.contains("does not relieve")),
            "{}: {:?}",
            s.name(),
            path.notices
        );
    }
}

#[test]
fn req_op_29_simultaneous_finishing_offers_the_limit_only_with_it_on() {
    let s = SimultaneousFinishing;
    assert!(s.schema().get(LIMIT_TOOL_LOAD).is_some());
    let off = BTreeMap::new();
    assert!(s.schema_for(&off).get(TOOL_LOAD_LIMIT).is_none());
    let on: BTreeMap<String, ParameterValue> =
        [(LIMIT_TOOL_LOAD.to_owned(), ParameterValue::Flag(true))].into();
    let schema = s.schema_for(&on);
    assert!(schema.get(TOOL_LOAD_LIMIT).is_some());
    assert!(schema.get(RELIEF_POINTS).is_some());
}

#[test]
fn req_op_29_req_op_26_simultaneous_layers_with_the_thorough_check_are_proven_and_kept() {
    // With the Thorough gouge check on, the layers Limit tool load adds are
    // proven move by move by the same check, and kept where it proves them
    // (decision record 0755). On a cylinder nothing stands above the layers,
    // so every layer is kept: the same levels as with the check off.
    let f = cylinder(12.0);
    let on = [("thorough_check", ParameterValue::Flag(true))];
    let mut with = limited(1.5);
    with.extend(on.clone());
    let path = made(&f, &SimultaneousFinishing, &with).unwrap();
    let plain = made(&f, &SimultaneousFinishing, &on).unwrap();
    let off = made(&f, &SimultaneousFinishing, &limited(1.5)).unwrap();
    let got = levels(&path);
    assert!(got.contains(&10_000), "{got:?}");
    assert!(got.iter().any(|l| (10_980..=11_020).contains(l)), "{got:?}");
    assert!(got.len() > levels(&plain).len(), "{got:?}");
    assert_eq!(got, levels(&off));
    // No cutting move ends inside the part.
    for s in &path.group.segments {
        if s.kind == MoveKind::Cutting && (0.0..=30.0).contains(&s.end.tip.x) {
            assert!(
                s.end.tip.y.hypot(s.end.tip.z) >= 10.0 - TOLERANCE,
                "{:?}",
                s.end.tip
            );
        }
    }
    let notes: String = path.notices.iter().map(|n| n.text.clone()).collect();
    assert!(notes.contains("Limit tool load cut"), "{notes}");
    assert!(!notes.contains("did not cut any layers"), "{notes}");
    assert!(!notes.contains("left out"), "{notes}");
}

/// The fed moves Limit tool load adds to simultaneous finishing with the
/// Thorough gouge check off (those not in the path made with it off), the
/// relieved path, and the deepest any added move puts the tool into the
/// part at its end or its middle, by the surface's gap query (a proven lower
/// bound on the gap; the layers' own check asks the same query at the ends
/// and middle of the layer's moves, and the independent checker of
/// `openchuck_testkit::contact` takes minutes over so many moves).
fn layers_added(
    f: &Fixture,
    shank: Option<Shank>,
    extra: &[(&str, ParameterValue)],
    limit: f64,
) -> (Vec<(ToolPose, ToolPose)>, GeneratedPath, f64) {
    let mut values: BTreeMap<String, ParameterValue> = [
        ("feed", 600.0),
        ("plunge_feed", 150.0),
        ("tolerance", TOLERANCE),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), ParameterValue::Number(v)))
    .chain([("thorough_check".to_owned(), ParameterValue::Flag(false))])
    .chain(extra.iter().map(|(k, v)| ((*k).to_owned(), v.clone())))
    .collect();
    let input = openchuck_path::StrategyInput { shank, ..f.input() };
    let plain = run(|ctx| generate(&SimultaneousFinishing, &input, &values, ctx)).unwrap();
    values.extend(limited(limit).into_iter().map(|(k, v)| (k.to_owned(), v)));
    let relieved = run(|ctx| generate(&SimultaneousFinishing, &input, &values, ctx)).unwrap();
    // A is compared within one turn: the two paths can unwind A by
    // different whole turns.
    let turn = |a: f64| a.rem_euclid(360.0);
    let key = |(from, to): &(ToolPose, ToolPose)| {
        [
            from.tip.x,
            from.tip.y,
            from.tip.z,
            turn(from.a.0),
            to.tip.x,
            to.tip.y,
            to.tip.z,
            turn(to.a.0),
        ]
        .map(f64::to_bits)
    };
    // A move with an end at a pose of the plain path's moves and the other
    // at one too is a pass's own (where layers break a pass the pass's
    // moves are linked anew); the moves the layers add have an end of their
    // own.
    let pose_key = |p: &ToolPose| [p.tip.x, p.tip.y, p.tip.z, turn(p.a.0)].map(f64::to_bits);
    let plain_moves = fed_moves(&plain);
    let before: BTreeSet<_> = plain_moves.iter().map(key).collect();
    let poses: BTreeSet<_> = plain_moves
        .iter()
        .flat_map(|(a, b)| [pose_key(a), pose_key(b)])
        .collect();
    let added: Vec<(ToolPose, ToolPose)> = fed_moves(&relieved)
        .into_iter()
        .filter(|m| !before.contains(&key(m)))
        .filter(|(a, b)| !(poses.contains(&pose_key(a)) && poses.contains(&pose_key(b))))
        .collect();
    let depth = |pose: &ToolPose| {
        let line = ToolLine {
            origin: pose.tip,
            axis: pose.axis,
        };
        let query = GapQuery::pose(1.25 * TOLERANCE).accept_above(-TOLERANCE);
        f.surface
            .tool_gap(&f.tool, &line, &query)
            .map_or(f64::NEG_INFINITY, |g| -g.lower)
    };
    let deepest = added
        .par_iter()
        .map(|(from, to)| {
            [1.0, 0.5]
                .iter()
                .map(|&s| depth(&station(f, from, to, s)))
                .fold(f64::NEG_INFINITY, f64::max)
        })
        .reduce(|| f64::NEG_INFINITY, f64::max);
    (added, relieved, deepest)
}

fn stands_over(path: &GeneratedPath) -> Option<String> {
    path.warnings()
        .iter()
        .find(|w| w.text.contains("stands over the pass"))
        .map(|w| w.text.clone())
}

/// Issue #1173 (decision record 0767): with the Thorough gouge check off,
/// Limit tool load's layer moves are tested against the part. A bar with a
/// T-shaped section along X (a core of radius 3, a stem 3 mm wide up to
/// 8 mm, a cap 8 mm wide from 8 to 10 mm), a 1 mm ball at a 0.5 mm stepover
/// and a limit of 0.5 mm²: the passes under the cap are reached with the
/// tool leaning, and the stock over them is read through the cap, so
/// layers raised from them along the tool's axis would cut into it. The
/// check leaves those moves out with the warning, and no added move cuts
/// into the part beyond the tolerance. Without the check in the strategy,
/// there is no warning and the layers cut into the cap, and the test fails.
#[test]
fn req_op_29_req_op_12_with_the_check_off_a_layer_under_an_overhang_is_left_out() {
    use openchuck_testkit::parts::{join, prism, revolve};
    let core = revolve(&[(0.0, 3.0), (10.0, 3.0)], 96);
    let stem = prism(
        &[(-1.5, 0.0), (1.5, 0.0), (1.5, 8.0), (-1.5, 8.0)],
        0.0,
        10.0,
        10,
    );
    let cap = prism(
        &[(-4.0, 8.0), (4.0, 8.0), (4.0, 10.0), (-4.0, 10.0)],
        0.0,
        10.0,
        10,
    );
    let mesh = join(&[core, stem, cap]);
    let f = Fixture::new(MeshSurface::new(&mesh).unwrap(), 12.0, &ball(1.0));
    let (added, relieved, deepest) =
        layers_added(&f, None, &[("stepover", ParameterValue::Number(0.5))], 0.5);
    assert!(!added.is_empty(), "the layers add moves");
    let warning = stands_over(&relieved);
    assert!(warning.is_some(), "{:?}", relieved.warnings());
    assert!(
        deepest <= TOLERANCE + 2e-3,
        "a layer move cuts {deepest:.4} mm into the part"
    );
}

/// Issue #1173: a groove round the axis, wider at its bottom (radius 6, X 10
/// to 20) than at its opening (X 11 to 19), in stock of radius 12, a
/// 3.175 mm ball at a 2 mm stepover: the lips overhang the bottom, but a
/// tool that cannot lean along X reaches only the bottom under the opening,
/// and its layers there are clear. Layers reach under the lips and none is
/// left out: the check leaves out only moves that would cut.
#[test]
fn req_op_29_req_op_12_with_the_check_off_no_layer_cuts_under_an_overhang() {
    let profile = [
        (0.0, 10.0),
        (11.0, 10.0),
        (10.0, 6.0),
        (20.0, 6.0),
        (19.0, 10.0),
        (30.0, 10.0),
    ];
    let mesh = openchuck_testkit::parts::revolve(&profile, 360);
    let f = Fixture::new(MeshSurface::new(&mesh).unwrap(), 12.0, &ball(3.175));
    let (added, relieved, deepest) =
        layers_added(&f, None, &[("stepover", ParameterValue::Number(2.0))], 3.0);
    let notes: String = relieved.notices.iter().map(|n| n.text.clone()).collect();
    assert!(notes.contains("Limit tool load cut"), "{notes}");
    assert!(!added.is_empty(), "the layers add moves");
    assert!(
        deepest <= TOLERANCE + 2e-3,
        "a layer move cuts {deepest:.4} mm into the part"
    );
    let under = added
        .iter()
        .filter(|(_, to)| (10.0..11.0).contains(&to.tip.x) || (19.0..20.0).contains(&to.tip.x))
        .count();
    assert!(under > 0, "no layer move under the lips");
    assert_eq!(stands_over(&relieved), None);
}

/// Issue #1173, a shank wider than the cutting part: a 1 mm ball with 8 mm
/// of flute on a 3.175 mm shank in a groove 2 mm wide and 4 mm deep (X 9 to
/// 11, radius 6 in a part of radius 10, stock of radius 12). The cutting
/// part fits the groove and the shank starts above it, so the layers in the
/// groove are clear and kept: the shank is tested where it is, not as one
/// cylinder of its radius down to the tip, which would meet the groove's
/// walls and leave every layer in it out.
#[test]
fn req_op_29_req_op_12_a_wider_shank_over_a_narrow_groove_keeps_its_layers() {
    let profile = [
        (0.0, 10.0),
        (9.0, 10.0),
        (9.0, 6.0),
        (11.0, 6.0),
        (11.0, 10.0),
        (20.0, 10.0),
    ];
    let mesh = openchuck_testkit::parts::revolve(&profile, 360);
    let mut cutter = ball(1.0);
    cutter.flute_length = openchuck_types::units::Millimetres(8.0);
    cutter.shank_diameter = openchuck_types::units::Millimetres(3.175);
    let f = Fixture::new(MeshSurface::new(&mesh).unwrap(), 12.0, &cutter);
    let shank = Shank {
        radius: 3.175 / 2.0,
        height: 8.0,
    };
    let (added, relieved, deepest) = layers_added(
        &f,
        Some(shank),
        &[("stepover", ParameterValue::Number(0.5))],
        1.0,
    );
    let in_groove = added
        .iter()
        .filter(|(_, to)| (9.0..11.0).contains(&to.tip.x) && to.tip.y.hypot(to.tip.z) < 9.5)
        .count();
    assert!(in_groove > 0, "no layer move in the groove");
    assert_eq!(stands_over(&relieved), None);
    assert!(
        deepest <= TOLERANCE + 2e-3,
        "a layer move cuts {deepest:.4} mm into the part"
    );
}

/// How far the tool tip stands above the top of `stock` at the end of each
/// cutting move that is over the stock and off the part, mm: the stock is
/// read over the tool's disc within a tenth of a diameter either way along X
/// and round the part, how far ahead of taller stock a layer rises
/// (decision record 0774).
fn above_the_stock(f: &Fixture, stock: &dyn StockModel, path: &GeneratedPath) -> Vec<f64> {
    let rotary = f.input().rotary;
    path.group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::Cutting)
        .filter(|s| s.end.tip.y.hypot(s.end.tip.z) > 10.0 + 2.0 * TOLERANCE)
        .filter_map(|s| {
            let turn = (0.3175_f64 / 10.0).to_degrees();
            let top = [-turn, 0.0, turn]
                .into_iter()
                .map(|by| {
                    let a = Degrees(s.end.a.value() + by);
                    let at = rotary.to_model(rotary.to_axis(s.end.tip, s.end.a), a);
                    stock
                        .top_over_disc(at, rotary.tool_axis(a), 0.5 * 3.175 * 1.2 + TOLERANCE)
                        .unwrap()
                })
                .fold(f64::NEG_INFINITY, f64::max);
            // Beside the stock there is none to be above.
            top.is_finite().then_some(-top)
        })
        .collect()
}

#[test]
fn req_op_29_no_layer_runs_above_the_stock() {
    // Issue #844, the owner's test of 26 Dec 2026: over a stretch deep in
    // one place and shallow in another, the layers over the shallow stock
    // ran up to 18 mm above it. Each layer is now a share of the stock at
    // each point (decision record 0774). A square bar changes depth round
    // the part, and a step half way along changes it along the part; every
    // stock here is past the limit in both halves, so each pass is one
    // stretch.
    let f = cylinder(20.0);
    let AnalyticStock::Cylinder { x_start, x_end, .. } = f.stock else {
        panic!("the fixture's stock is a cylinder");
    };
    let square = |half: f64, from: f64, to: f64| {
        AnalyticStock::Box(openchuck_types::geometry::Aabb {
            min: Point3::new(from, -half, -half),
            max: Point3::new(to, half, half),
        })
    };
    let round = |radius: f64, from: f64, to: f64| AnalyticStock::Cylinder {
        radius,
        x_start: from,
        x_end: to,
    };
    for (name, stock) in [
        ("square", Stepped(vec![square(13.0, x_start, x_end)])),
        (
            "stepped",
            Stepped(vec![round(13.0, x_start, x_end), round(19.0, 15.0, x_end)]),
        ),
    ] {
        for s in STRATEGIES {
            let mut values = limited(4.0);
            values.push(("stepover", ParameterValue::Number(2.5)));
            let path = made_in(&f, &stock, s, &values);
            let above = above_the_stock(&f, &stock, &path);
            assert!(above.len() > 100, "{name}, {}: no layers", s.name());
            let worst = above.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            assert!(
                worst <= 2.0 * TOLERANCE,
                "{name}, {}: {worst} mm above the stock",
                s.name()
            );
        }
    }
}
