// SPDX-License-Identifier: AGPL-3.0-or-later
//! A ramp starts above the material the operation's own earlier passes left
//! (OP-11, OP-12; issue #1035 B; decision record 0750, proposed). Synthetic
//! fixture: a 15 mm cylinder in 16 mm round stock, a 6 mm ball, and line
//! passes along X at chosen angles, as adaptive spacing adds a pass between
//! two already cut.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]

mod support;

use std::collections::BTreeMap;

use openchuck_path::params::names;
use openchuck_path::{GeneratedPath, MeshSurface, ParameterValue, Strategy};
use openchuck_testkit::parts::{Cylinder, RadialPart};
use openchuck_types::ir::{MoveKind, ToolPose};
use support::{Fixture, ball, generate, run};

const APPROACH: f64 = 1.0;
const STOCK: f64 = 16.0;
const PART: f64 = 15.0;

fn fixture() -> Fixture {
    let cyl = Cylinder {
        radius: PART,
        length: 40.0,
    };
    Fixture::new(
        MeshSurface::new(&cyl.mesh(3, 360)).unwrap(),
        STOCK,
        &ball(6.0),
    )
}

fn values(entry: &str) -> BTreeMap<String, ParameterValue> {
    let mut v = BTreeMap::new();
    v.insert(names::STEPOVER.into(), ParameterValue::Number(1.0));
    v.insert(names::FEED.into(), ParameterValue::Number(300.0));
    v.insert(names::PLUNGE_FEED.into(), ParameterValue::Number(100.0));
    v.insert(names::ENTRY.into(), ParameterValue::Text(entry.to_owned()));
    v.insert(names::RAMP_ANGLE.into(), ParameterValue::Number(3.0));
    v.insert(
        names::APPROACH_DISTANCE.into(),
        ParameterValue::Number(APPROACH),
    );
    v
}

/// Line passes along X, one for each `(angle, from, to)`, in order.
#[derive(Debug)]
struct Lines(Vec<(f64, f64, f64)>);

impl Strategy for Lines {
    fn name(&self) -> &str {
        "test_lines"
    }
    fn label(&self) -> &str {
        "Lines (test)"
    }
    fn description(&self) -> &str {
        "A strategy for tests."
    }
    fn schema(&self) -> openchuck_path::ParameterSchema {
        openchuck_path::ParameterSchema::with_common(Vec::new())
    }
    fn passes(
        &self,
        input: &openchuck_path::StrategyInput<'_>,
        _: &openchuck_path::Parameters,
        _: &openchuck_types::job::JobContext<'_>,
    ) -> openchuck_path::Result<Vec<openchuck_path::Pass>> {
        use openchuck_types::units::{Degrees, Millimetres};
        Ok(self
            .0
            .iter()
            .map(|&(a, from, to)| {
                let n = ((to - from) / 0.5).round() as u32;
                let points = (0..=n)
                    .filter_map(|k| {
                        let x = from + 0.5 * f64::from(k);
                        let line =
                            input
                                .rotary
                                .tool_line(Millimetres(x), Degrees(a), Millimetres(0.0));
                        input.surface.drop_tool(input.tool, &line).map(|c| {
                            openchuck_path::CutPoint {
                                tip: c.tip,
                                a: Degrees(a),
                                contact: c.contact,
                            }
                        })
                    })
                    .collect();
                openchuck_path::Pass {
                    points,
                    ..openchuck_path::Pass::default()
                }
            })
            .collect())
    }
}

/// For each entry: the pose it starts from (where the rapid down ended)
/// and the number of its `LeadIn` and `Plunge` moves.
fn entries(path: &GeneratedPath) -> Vec<(ToolPose, usize)> {
    let segs = &path.group.segments;
    let mut out = Vec::new();
    let mut prev = path.group.start;
    let mut i = 0;
    while i < segs.len() {
        if matches!(segs[i].kind, MoveKind::LeadIn | MoveKind::Plunge) {
            let before = prev;
            let mut n = 0;
            while i < segs.len() && matches!(segs[i].kind, MoveKind::LeadIn | MoveKind::Plunge) {
                prev = segs[i].end;
                n += 1;
                i += 1;
            }
            out.push((before, n));
            continue;
        }
        prev = segs[i].end;
        i += 1;
    }
    out
}

/// Passes from X 5 to 35 mm at each angle.
fn make(f: &Fixture, angles: &[f64], entry: &str) -> GeneratedPath {
    let lines: Vec<_> = angles.iter().map(|&a| (a, 5.0, 35.0)).collect();
    make_lines(f, lines, entry)
}

fn make_lines(f: &Fixture, lines: Vec<(f64, f64, f64)>, entry: &str) -> GeneratedPath {
    let input = f.input();
    run(|ctx| generate(&Lines(lines), &input, &values(entry), ctx)).unwrap()
}

fn height(f: &Fixture, p: ToolPose) -> f64 {
    f.rotary.to_axis(p.tip, p.a).height
}

/// 1 mm of arc on the part's surface.
fn one_mm() -> f64 {
    (1.0 / PART).to_degrees()
}

#[test]
fn req_op_11_a_ramp_between_cut_passes_starts_above_what_they_left() {
    // Two passes 2 mm apart round the part, then one halfway between them
    // over part of their length, as adaptive spacing adds it: the 6 mm
    // ball has cut all round it but the cusp of the 2 mm spacing,
    // 3 - sqrt(8) = 0.172 mm high over the added pass, so its ramp starts
    // the approach distance above that cusp, never below it, and not above
    // the 16 mm stock the operation was given.
    let f = fixture();
    let path = make_lines(
        &f,
        vec![
            (0.0, 5.0, 35.0),
            (2.0 * one_mm(), 5.0, 35.0),
            (one_mm(), 12.0, 28.0),
        ],
        "ramp",
    );
    let all = entries(&path);
    assert_eq!(all.len(), 3, "{all:?}");
    for (pose, _) in &all[..2] {
        let h = height(&f, *pose);
        assert!(
            (h - (STOCK + APPROACH)).abs() < 1e-6,
            "a pass with stock beside it starts above the whole stock: {h}"
        );
    }
    let added = height(&f, all[2].0);
    let cusp = 3.0 - 8.0_f64.sqrt();
    // The cylinder's facets put the tip up to 0.002 mm off the true surface,
    // and only some of the tool's cylinders are tried against each line.
    assert!(
        added < PART + cusp + 0.15 + APPROACH,
        "the added pass's ramp starts {added} mm from the axis"
    );
    assert!(added >= PART + cusp + APPROACH - 0.005, "{added}");
    assert!(all[2].1 < all[0].1, "fewer entry moves: {all:?}");
}

#[test]
fn req_op_11_req_op_12_a_ramp_beside_uncut_stock_starts_above_it() {
    // One pass 1 mm from the first: the ball's far side meets stock the
    // first pass never cut, so its ramp starts above that stock, lower
    // than the whole stock's top but higher than the cusp.
    let f = fixture();
    let path = make(&f, &[0.0, one_mm()], "ramp");
    let all = entries(&path);
    assert_eq!(all.len(), 2, "{all:?}");
    let second = height(&f, all[1].0);
    assert!(second > PART + 0.2 + APPROACH, "{second}");
    assert!(second <= STOCK + APPROACH + 1e-6, "{second}");
}

#[test]
fn req_op_11_req_op_12_a_ramp_away_from_what_was_cut_starts_above_the_stock() {
    // A pass a quarter turn from the first meets none of its cut: its ramp
    // starts the approach distance above the stock, as before.
    let f = fixture();
    let path = make(&f, &[0.0, 90.0], "ramp");
    let all = entries(&path);
    assert_eq!(all.len(), 2, "{all:?}");
    for (pose, _) in &all {
        let h = height(&f, *pose);
        assert!((h - (STOCK + APPROACH)).abs() < 1e-6, "{h}");
    }
}

#[test]
fn req_op_11_a_plunge_between_cut_passes_is_unchanged() {
    // Only a ramp counts what the operation has cut: a plunge still stops
    // the approach distance above the stock it was given.
    let f = fixture();
    let path = make(&f, &[0.0, one_mm()], "plunge");
    let all = entries(&path);
    assert_eq!(all.len(), 2, "{all:?}");
    for (pose, n) in &all {
        let h = height(&f, *pose);
        assert!((h - (STOCK + APPROACH)).abs() < 1e-6, "{h}");
        assert_eq!(*n, 1);
    }
}

/// Passes along X at A 0 over the same stretch, the tip at each height in
/// turn, as layers of a slot the tool's own width. The second field is the
/// number of moves each pass is made of.
#[derive(Debug)]
struct Slot(Vec<f64>, u32);

impl Strategy for Slot {
    fn name(&self) -> &str {
        "test_slot"
    }
    fn label(&self) -> &str {
        "Slot (test)"
    }
    fn description(&self) -> &str {
        "A strategy for tests."
    }
    fn schema(&self) -> openchuck_path::ParameterSchema {
        openchuck_path::ParameterSchema::with_common(Vec::new())
    }
    fn passes(
        &self,
        input: &openchuck_path::StrategyInput<'_>,
        _: &openchuck_path::Parameters,
        _: &openchuck_types::job::JobContext<'_>,
    ) -> openchuck_path::Result<Vec<openchuck_path::Pass>> {
        use openchuck_path::rotary::AxisPosition;
        use openchuck_types::units::Degrees;
        Ok(self
            .0
            .iter()
            .map(|&height| openchuck_path::Pass {
                points: (0..=self.1)
                    .map(|k| {
                        let tip = input.rotary.to_model(
                            AxisPosition {
                                along: 5.0 + 30.0 * f64::from(k) / f64::from(self.1),
                                across: 0.0,
                                height,
                            },
                            Degrees(0.0),
                        );
                        openchuck_path::CutPoint {
                            tip,
                            a: Degrees(0.0),
                            contact: tip,
                        }
                    })
                    .collect(),
                ..openchuck_path::Pass::default()
            })
            .collect())
    }
}

#[test]
fn req_op_11_a_ramp_down_a_slot_starts_above_its_floor_not_its_walls() {
    // Four layers of a slot the tool's own width, 2 mm deeper each, in
    // stock 16 mm from the axis (issue #786). The stock beside the slot
    // stands at 16 mm all the way down, but the tool only passes beside it:
    // each ramp starts the approach distance above the floor the layer
    // before left, and does not go back and forth down past the walls. The
    // way from the top of the walls to there is one straight move, and it is
    // fed: the rapid stays above everything the tool's edge may touch.
    let part = Cylinder {
        radius: 5.0,
        length: 40.0,
    };
    let layers = [14.0, 12.0, 10.0, 8.0];
    let flat = openchuck_types::tool::ToolShape::FlatEnd;
    // Each tool, its radius, how high its edge is above its tip and how much
    // higher than the floor its ramp may start: under a ball end, whose
    // bottom slopes, what is left is only known to a cell of the record.
    for (tool, radius, edge, higher) in [
        (ball(6.0), 3.0_f64, 3.0, 0.6),
        (ball(3.0), 1.5, 1.5, 0.3),
        (support::tool(flat.clone(), 6.0), 3.0, 0.0, 0.05),
        (support::tool(flat, 3.0), 1.5, 0.0, 0.05),
    ] {
        let f = Fixture::new(MeshSurface::new(&part.mesh(3, 72)).unwrap(), STOCK, &tool);
        let input = f.input();
        let path =
            run(|ctx| generate(&Slot(layers.to_vec(), 60), &input, &values("ramp"), ctx)).unwrap();
        let all = entries(&path);
        assert_eq!(all.len(), layers.len(), "{all:?}");
        // The round stock stands highest beside the tool's edge at the
        // slot's walls.
        let walls = (STOCK * STOCK - radius * radius).sqrt() - edge;
        for (pose, _) in &all {
            let h = height(&f, *pose);
            assert!(
                h >= walls + APPROACH - 1e-3 && h <= STOCK + APPROACH + 1e-6,
                "the rapid stops above the walls: {h}"
            );
        }
        let ramps: Vec<ToolPose> = ramp_starts(&f, &path);
        assert_eq!(ramps.len(), layers.len());
        for (k, start) in ramps.iter().enumerate() {
            let floor = if k == 0 { STOCK } else { layers[k - 1] };
            let h = height(&f, *start);
            assert!(
                h >= floor + APPROACH - 1e-6 && h < floor + APPROACH + higher,
                "layer {k} starts its ramp at {h}, the floor under it at {floor}"
            );
        }
    }
}

/// Where each entry's ramp starts: the last pose of the entry over its first
/// one, before it moves along the pass.
fn ramp_starts(f: &Fixture, path: &GeneratedPath) -> Vec<ToolPose> {
    let segs = &path.group.segments;
    let entry = |k: MoveKind| matches!(k, MoveKind::LeadIn | MoveKind::Plunge);
    let mut out = Vec::new();
    let mut prev = path.group.start;
    let mut inside = false;
    let mut moving = false;
    for s in segs {
        if entry(s.kind) {
            let (p, q) = (
                f.rotary.to_axis(prev.tip, prev.a),
                f.rotary.to_axis(s.end.tip, s.end.a),
            );
            let along = (p.along - q.along).hypot(p.across - q.across) > 1e-9
                || (prev.a.0 - s.end.a.0).abs() > 1e-9;
            if along && !moving {
                out.push(prev);
                moving = true;
            }
            inside = true;
        } else if inside {
            inside = false;
            moving = false;
        }
        prev = s.end;
    }
    out
}

/// Round stock with a step: 9 mm from the axis up to X 17, 16 mm past it,
/// as beside a blade, or beside a part of the stock an earlier operation
/// left standing.
#[derive(Debug)]
struct Stepped {
    low: openchuck_path::stock::AnalyticStock,
    high: openchuck_path::stock::AnalyticStock,
}

impl openchuck_path::stock::StockModel for Stepped {
    fn contains(&self, p: openchuck_types::geometry::Point3) -> bool {
        self.low.contains(p) || self.high.contains(p)
    }
    fn ray_entry(
        &self,
        origin: openchuck_types::geometry::Point3,
        direction: openchuck_types::geometry::UnitVec3,
        max_distance: f64,
    ) -> Option<f64> {
        let low = self.low.ray_entry(origin, direction, max_distance);
        let high = self.high.ray_entry(origin, direction, max_distance);
        match (low, high) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
    fn max_radius(&self) -> Option<f64> {
        self.high.max_radius()
    }
}

#[test]
fn req_op_11_req_op_12_a_ramp_before_taller_stock_starts_above_the_stock_it_enters() {
    // A pass along X from 5 to 35 mm at 8 mm from the axis, over stock 9 mm
    // from the axis that steps up to 16 mm at X 17 (issue #786). At 3
    // degrees a leg may be 28.6 mm long, which would reach under the step,
    // so the ramp started above it, at 17 mm. It now starts the approach
    // distance above the stock it enters, and its legs stop short of the
    // step, so no more than the outer quarter of the tool passes under it.
    let part = Cylinder {
        radius: 5.0,
        length: 40.0,
    };
    let flat = openchuck_types::tool::ToolShape::FlatEnd;
    let f = Fixture::new(
        MeshSurface::new(&part.mesh(3, 72)).unwrap(),
        STOCK,
        &support::tool(flat, 6.0),
    );
    let cylinder = |radius, x_start, x_end| openchuck_path::stock::AnalyticStock::Cylinder {
        radius,
        x_start,
        x_end,
    };
    let stock = Stepped {
        low: cylinder(9.0, -5.0, 17.0),
        high: cylinder(16.0, 17.0, 60.0),
    };
    let input = openchuck_path::StrategyInput {
        stock: &stock,
        ..f.input()
    };
    let path = run(|ctx| generate(&Slot(vec![8.0], 60), &input, &values("ramp"), ctx)).unwrap();
    let ramps = ramp_starts(&f, &path);
    assert_eq!(ramps.len(), 1);
    let h = height(&f, ramps[0]);
    assert!((h - (9.0 + APPROACH)).abs() < 1e-6, "it starts at {h}");
    let far = path
        .group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::LeadIn)
        .map(|s| s.end.tip.x)
        .fold(f64::NEG_INFINITY, f64::max);
    // At least the tool radius long, and the step no nearer the tool's axis
    // than three quarters of its radius.
    assert!(
        (8.0..=17.0 - 0.75 * 3.0 + 1e-9).contains(&far),
        "a leg reaches X {far}"
    );
}

#[test]
fn req_op_11_req_op_12_a_ramp_beside_a_shoulder_s_skin_starts_above_the_stock_under_the_tool() {
    // A pass along X from 5 mm at 8 mm from the axis, that starts with the
    // tool's side against a shoulder at X 3.5 on which roughing left a skin,
    // up to 16 mm from the axis (issue #786: the hub of a blisk). The stock
    // under the tool stands at 8.5 mm. The skin is met by the tool's edge
    // only, so the ramp starts above the stock under the tool; the rapid
    // stays above the skin, and the way between is fed. A skin thicker than a
    // quarter of the tool radius is stock under the tool: the ramp starts
    // above it.
    let part = Cylinder {
        radius: 5.0,
        length: 40.0,
    };
    let flat = openchuck_types::tool::ToolShape::FlatEnd;
    let cylinder = |radius, x_start, x_end| openchuck_path::stock::AnalyticStock::Cylinder {
        radius,
        x_start,
        x_end,
    };
    for (tool, edge) in [(ball(3.0), 1.5), (support::tool(flat, 3.0), 0.0)] {
        let f = Fixture::new(MeshSurface::new(&part.mesh(3, 72)).unwrap(), STOCK, &tool);
        for (skin, under) in [(0.3, true), (0.6, false)] {
            let stock = Stepped {
                low: cylinder(8.5, -5.0, 60.0),
                high: cylinder(16.0, -5.0, 3.5 + skin),
            };
            let input = openchuck_path::StrategyInput {
                stock: &stock,
                ..f.input()
            };
            let path =
                run(|ctx| generate(&Slot(vec![8.0], 60), &input, &values("ramp"), ctx)).unwrap();
            let all = entries(&path);
            assert_eq!(all.len(), 1);
            let rapid = height(&f, all[0].0);
            assert!(
                rapid >= 16.0 - edge + APPROACH - 1e-6,
                "a {skin} mm skin: the rapid stops at {rapid}"
            );
            let ramps = ramp_starts(&f, &path);
            assert_eq!(ramps.len(), 1);
            let start = height(&f, ramps[0]);
            if under {
                assert!(
                    (start - (8.5 + APPROACH)).abs() < 1e-6,
                    "a {skin} mm skin: the ramp starts at {start}"
                );
            } else {
                assert!(
                    start >= 16.0 - edge + APPROACH - 1e-6,
                    "a {skin} mm skin: the ramp starts at {start}"
                );
            }
        }
    }
}

#[test]
fn req_op_11_a_ramp_whose_shorter_legs_pass_the_limit_uses_the_whole_stretch() {
    // Stock 9 mm from the axis that steps up to 10 mm at X 17, over a pass
    // 30 mm long. Legs that stop short of the step are at most 12 mm long,
    // and 2 mm down at this angle would take more than the 10,000 legs
    // allowed. Legs over the whole pass take fewer, so the ramp is made with
    // them, from above the step, instead of being refused.
    let part = Cylinder {
        radius: 5.0,
        length: 40.0,
    };
    let flat = openchuck_types::tool::ToolShape::FlatEnd;
    let f = Fixture::new(
        MeshSurface::new(&part.mesh(3, 72)).unwrap(),
        STOCK,
        &support::tool(flat, 6.0),
    );
    let cylinder = |radius, x_start, x_end| openchuck_path::stock::AnalyticStock::Cylinder {
        radius,
        x_start,
        x_end,
    };
    let stock = Stepped {
        low: cylinder(9.0, -5.0, 17.0),
        high: cylinder(10.0, 17.0, 60.0),
    };
    let input = openchuck_path::StrategyInput {
        stock: &stock,
        ..f.input()
    };
    let angle = 1.5e-5_f64.atan().to_degrees();
    assert!(2.0 / (12.0 * angle.to_radians().tan()) > 10_000.0);
    let mut values = values("ramp");
    values.insert(names::RAMP_ANGLE.into(), ParameterValue::Number(angle));
    let path = run(|ctx| generate(&Slot(vec![8.0], 1), &input, &values, ctx)).unwrap();
    let ramps = ramp_starts(&f, &path);
    assert_eq!(ramps.len(), 1);
    let h = height(&f, ramps[0]);
    assert!((h - (10.0 + APPROACH)).abs() < 1e-6, "it starts at {h}");
    let far = path
        .group
        .segments
        .iter()
        .filter(|s| s.kind == MoveKind::LeadIn)
        .map(|s| s.end.tip.x)
        .fold(f64::NEG_INFINITY, f64::max);
    assert!((far - 35.0).abs() < 1e-6, "a leg reaches X {far}");
}

/// A 6 mm flat end down to 8 mm from the axis along X from 5 mm, into round
/// stock 16 mm from the axis between two places along X.
fn into_stock_between(x_start: f64, x_end: f64) -> (Fixture, GeneratedPath) {
    let part = Cylinder {
        radius: 5.0,
        length: 40.0,
    };
    let flat = openchuck_types::tool::ToolShape::FlatEnd;
    let f = Fixture::new(
        MeshSurface::new(&part.mesh(3, 72)).unwrap(),
        STOCK,
        &support::tool(flat, 6.0),
    );
    let stock = openchuck_path::stock::AnalyticStock::Cylinder {
        radius: STOCK,
        x_start,
        x_end,
    };
    let input = openchuck_path::StrategyInput {
        stock: &stock,
        ..f.input()
    };
    let path = run(|ctx| generate(&Slot(vec![8.0], 60), &input, &values("ramp"), ctx)).unwrap();
    (f, path)
}

#[test]
fn req_op_11_req_op_12_a_pass_that_runs_into_stock_at_the_tool_s_edge_is_ramped() {
    // The stock starts 2.5 mm ahead of the first point: only the outer
    // quarter of the 3 mm radius is over it there, but the pass runs into it
    // at its full depth within the first tool radius. The pass is ramped
    // from above that stock, not plunged and then cut 8 mm deep in one go.
    let (f, path) = into_stock_between(7.5, 60.0);
    let ramps = ramp_starts(&f, &path);
    assert_eq!(ramps.len(), 1, "the pass has no ramp");
    let h = height(&f, ramps[0]);
    assert!((h - (STOCK + APPROACH)).abs() < 1e-6, "it starts at {h}");
}

#[test]
fn req_op_11_a_pass_that_leaves_the_stock_at_the_tool_s_edge_is_fed_straight_down() {
    // The stock ends 2.5 mm behind the first point, so the pass runs away
    // from it: only the strip at the tool's edge is met, on the way down, at
    // the plunge feed from the approach distance above it.
    let (f, path) = into_stock_between(-5.0, 2.5);
    assert!(ramp_starts(&f, &path).is_empty(), "nothing to ramp into");
    let all = entries(&path);
    assert_eq!(all.len(), 1, "{all:?}");
    let h = height(&f, all[0].0);
    assert!(
        (h - (STOCK + APPROACH)).abs() < 1e-6,
        "the rapid stops at {h}"
    );
    assert_eq!(all[0].1, 1);
}

/// Stock with a skin standing beside the tool: `low` everywhere, and a slab
/// from `from` mm to one side of the plane of the axis, up to `top` mm along
/// the tool at A 0.
#[derive(Debug)]
struct SideSkin {
    low: openchuck_path::stock::AnalyticStock,
    up: openchuck_types::geometry::Vec3,
    side: openchuck_types::geometry::Vec3,
    from: f64,
    top: f64,
}

impl SideSkin {
    fn along(
        &self,
        p: openchuck_types::geometry::Point3,
        way: openchuck_types::geometry::Vec3,
    ) -> f64 {
        way.x * p.x + way.y * p.y + way.z * p.z
    }
}

impl openchuck_path::stock::StockModel for SideSkin {
    fn contains(&self, p: openchuck_types::geometry::Point3) -> bool {
        self.low.contains(p)
            || (self.along(p, self.side) >= self.from && self.along(p, self.up) <= self.top)
    }
    fn ray_entry(
        &self,
        origin: openchuck_types::geometry::Point3,
        direction: openchuck_types::geometry::UnitVec3,
        max_distance: f64,
    ) -> Option<f64> {
        let low = self.low.ray_entry(origin, direction, max_distance);
        // Only rays down the tool at A 0 are cast here.
        let d = (self.along(origin, self.up) - self.top).max(0.0);
        let skin = (self.along(origin, self.side) >= self.from && d <= max_distance).then_some(d);
        match (low, skin) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        }
    }
    fn max_radius(&self) -> Option<f64> {
        Some(self.top + 3.0)
    }
}

/// The deepest any entry move cuts stock standing up to `top` beside the
/// tool at the place it ends at, below the lowest the tool was there before;
/// `place` names the place.
fn deepest_visit(
    f: &Fixture,
    path: &GeneratedPath,
    top: f64,
    place: impl Fn(ToolPose) -> Option<i64>,
) -> f64 {
    let mut low: BTreeMap<i64, f64> = BTreeMap::new();
    let mut deepest = 0.0_f64;
    for s in &path.group.segments {
        if !matches!(s.kind, MoveKind::LeadIn | MoveKind::Plunge) {
            continue;
        }
        let Some(at) = place(s.end) else { continue };
        let h = height(f, s.end);
        let before = low.entry(at).or_insert(top);
        deepest = deepest.max(*before - h);
        *before = before.min(h);
    }
    deepest
}

const CAP: f64 = 0.5;

fn capped(entry: &str) -> BTreeMap<String, ParameterValue> {
    let mut v = values(entry);
    v.insert(
        names::RAMP_DEPTH_PER_TRAVERSE.into(),
        ParameterValue::Number(CAP),
    );
    v
}

/// A 6 mm flat end over a part 5 mm in radius.
fn flat_fixture() -> Fixture {
    let part = Cylinder {
        radius: 5.0,
        length: 40.0,
    };
    Fixture::new(
        MeshSurface::new(&part.mesh(3, 72)).unwrap(),
        STOCK,
        &support::tool(openchuck_types::tool::ToolShape::FlatEnd, 6.0),
    )
}

#[test]
fn req_op_11_a_skin_beside_a_ramp_is_cut_no_deeper_than_the_largest_depth_per_traverse() {
    // A skin 0.3 mm thick stands 16 mm high along the whole pass, at the
    // tool's side; the stock under the tool stands at 8.5 mm. With Largest
    // depth per traverse at 0 the tool is fed past the skin to 9.5 mm. Set
    // to 0.5 mm, no move of the entry cuts the skin deeper than that: not
    // the feed down to the ramp, nor the ramp's first leg, nor a later one.
    let f = flat_fixture();
    let origin = f.rotary.to_model(
        openchuck_path::rotary::AxisPosition {
            along: 0.0,
            across: 0.0,
            height: 0.0,
        },
        openchuck_types::units::Degrees(0.0),
    );
    let axis = |across, height| {
        f.rotary.to_model(
            openchuck_path::rotary::AxisPosition {
                along: 0.0,
                across,
                height,
            },
            openchuck_types::units::Degrees(0.0),
        ) - origin
    };
    let stock = SideSkin {
        low: openchuck_path::stock::AnalyticStock::Cylinder {
            radius: 8.5,
            x_start: -5.0,
            x_end: 60.0,
        },
        up: axis(0.0, 1.0),
        side: axis(1.0, 0.0),
        from: 2.7,
        top: 16.0,
    };
    let input = openchuck_path::StrategyInput {
        stock: &stock,
        ..f.input()
    };
    let make = |v: &BTreeMap<String, ParameterValue>| {
        run(|ctx| generate(&Slot(vec![8.0], 60), &input, v, ctx)).unwrap()
    };
    let at_x = |p: ToolPose| Some((p.tip.x * 1e6).round() as i64);
    let free = make(&values("ramp"));
    let h = height(&f, ramp_starts(&f, &free)[0]);
    assert!((h - (8.5 + APPROACH)).abs() < 1e-6, "it starts at {h}");
    let path = make(&capped("ramp"));
    assert_eq!(ramp_starts(&f, &path).len(), 1);
    let deepest = deepest_visit(&f, &path, 16.0, at_x);
    assert!(deepest <= CAP + 1e-6, "the skin is cut {deepest} mm deep");
    // No higher than the skin asks: the feed takes some of it.
    let h = height(&f, ramp_starts(&f, &path)[0]);
    assert!(h < 16.0, "it starts at {h}");
}

#[test]
fn req_op_11_a_pass_beside_a_skin_only_is_ramped_when_the_skin_passes_the_set_depth() {
    // The stock ends 2.5 mm behind the first point, so only the tool's edge
    // meets it. Fed straight down in one move with the setting at 0; set to
    // 0.5 mm the pass is ramped down through it, and set above the depth of
    // the skin (0.4 mm here) it is fed down as before.
    let f = flat_fixture();
    for (top, ramps) in [(16.0, 1), (8.4, 0)] {
        let stock = openchuck_path::stock::AnalyticStock::Cylinder {
            radius: top,
            x_start: -5.0,
            x_end: 2.5,
        };
        let input = openchuck_path::StrategyInput {
            stock: &stock,
            ..f.input()
        };
        let path = run(|ctx| generate(&Slot(vec![8.0], 60), &input, &capped("ramp"), ctx)).unwrap();
        let starts = ramp_starts(&f, &path);
        assert_eq!(starts.len(), ramps, "stock {top} mm from the axis");
        let start = starts.first().map_or(8.0, |p| height(&f, *p));
        assert!(top - start <= CAP + 1e-6, "it starts at {start}");
    }
}

/// One ring round the part at a place along X, the tip at a height above the
/// axis. `wander` gives how far it is from that place and that height at a
/// fraction of the turn.
#[derive(Debug)]
struct Ring {
    along: f64,
    height: f64,
    wander: fn(f64) -> (f64, f64),
}

/// A ring that keeps to its place and its height.
fn level(_: f64) -> (f64, f64) {
    (0.0, 0.0)
}

impl Strategy for Ring {
    fn name(&self) -> &str {
        "test_ring"
    }
    fn label(&self) -> &str {
        "Ring (test)"
    }
    fn description(&self) -> &str {
        "A strategy for tests."
    }
    fn schema(&self) -> openchuck_path::ParameterSchema {
        openchuck_path::ParameterSchema::with_common(Vec::new())
    }
    fn passes(
        &self,
        input: &openchuck_path::StrategyInput<'_>,
        _: &openchuck_path::Parameters,
        _: &openchuck_types::job::JobContext<'_>,
    ) -> openchuck_path::Result<Vec<openchuck_path::Pass>> {
        use openchuck_types::units::Degrees;
        let points = (0..=72)
            .map(|k| {
                let a = Degrees(5.0 * f64::from(k));
                let (along, up) = (self.wander)(f64::from(k) / 72.0);
                let tip = input.rotary.to_model(
                    openchuck_path::rotary::AxisPosition {
                        along: self.along + along,
                        across: 0.0,
                        height: self.height + up,
                    },
                    a,
                );
                openchuck_path::CutPoint {
                    tip,
                    a,
                    contact: tip,
                }
            })
            .collect();
        Ok(vec![openchuck_path::Pass {
            points,
            ..openchuck_path::Pass::default()
        }])
    }
}

#[test]
fn req_op_11_a_skin_beside_a_ring_is_cut_no_deeper_than_the_largest_depth_per_traverse() {
    // A ring beside a skin 10 mm from the axis, at the tool's edge, over
    // stock at 8.5 mm. At 0.5 degrees one turn goes down 0.44 mm, within the
    // setting, so the ramp goes round; at 3 degrees it goes back and forth.
    let f = flat_fixture();
    let cylinder = |radius, x_start, x_end| openchuck_path::stock::AnalyticStock::Cylinder {
        radius,
        x_start,
        x_end,
    };
    let ring = Ring {
        along: 5.0,
        height: 8.0,
        wander: level,
    };
    for low in [8.5, 7.0] {
        let stock = Stepped {
            low: cylinder(low, -5.0, 60.0),
            high: cylinder(10.0, -5.0, 2.3),
        };
        let input = openchuck_path::StrategyInput {
            stock: &stock,
            ..f.input()
        };
        for angle in [0.5, 3.0] {
            let mut v = capped("ramp");
            v.insert(names::RAMP_ANGLE.into(), ParameterValue::Number(angle));
            let path = run(|ctx| generate(&ring, &input, &v, ctx)).unwrap();
            assert_eq!(ramp_starts(&f, &path).len(), 1);
            // The places the ring's own points name.
            let deepest = deepest_visit(&f, &path, 10.0, |p| {
                Some((p.a.0.rem_euclid(360.0) * 1e4).round() as i64 % 3_600_000)
            });
            assert!(
                deepest <= CAP + 1e-6,
                "at {angle} degrees over {low} mm the skin is cut {deepest} mm deep"
            );
        }
    }
}

/// The path of `ring` beside a skin `skin` mm from the axis that ends 2.3 mm
/// along X, over stock at 8.5 mm, ramped at `angle` degrees with Largest depth
/// per traverse at `cap`; and the deepest it cuts a skin of that height.
fn ring_beside_a_skin(f: &Fixture, ring: &Ring, skin: f64, angle: f64, cap: f64) -> (f64, f64) {
    let cylinder = |radius, x_end| openchuck_path::stock::AnalyticStock::Cylinder {
        radius,
        x_start: -5.0,
        x_end,
    };
    let stock = Stepped {
        low: cylinder(8.5, 60.0),
        high: cylinder(skin, 2.3),
    };
    let input = openchuck_path::StrategyInput {
        stock: &stock,
        ..f.input()
    };
    let mut v = values("ramp");
    v.insert(names::RAMP_ANGLE.into(), ParameterValue::Number(angle));
    v.insert(
        names::RAMP_DEPTH_PER_TRAVERSE.into(),
        ParameterValue::Number(cap),
    );
    let path = run(|ctx| generate(ring, &input, &v, ctx)).unwrap();
    let starts = ramp_starts(f, &path);
    assert_eq!(starts.len(), 1);
    let deepest = deepest_visit(f, &path, skin, |p| {
        Some((p.a.0.rem_euclid(360.0) * 1e4).round() as i64 % 3_600_000)
    });
    (height(f, starts[0]), deepest)
}

#[test]
fn req_op_11_a_capped_ring_ramp_starts_one_turn_s_drop_less_the_set_depth_above_the_skin() {
    // At 0.5 degrees one turn round a ring 8 mm from the axis goes down
    // 2 pi 8 tan(0.5) = 0.439 mm. So that the first turn is 0.5 mm into a skin
    // 10 mm from the axis by its end, the ramp starts at 9.939 mm: no lower,
    // and no higher, which would only be turns in the air.
    let f = flat_fixture();
    let ring = Ring {
        along: 5.0,
        height: 8.0,
        wander: level,
    };
    let (start, deepest) = ring_beside_a_skin(&f, &ring, 10.0, 0.5, CAP);
    let turn = std::f64::consts::TAU * 8.0 * 0.5_f64.to_radians().tan();
    let want = 10.0 + turn - CAP;
    assert!((start - want).abs() < 1e-6, "it starts at {start}");
    assert!(deepest <= CAP + 1e-6, "the skin is cut {deepest} mm deep");
}

#[test]
fn req_op_11_the_first_turn_of_a_ring_that_wavers_along_x_stays_within_the_set_depth() {
    // Every other point of the ring is a little further along X, within the
    // path tolerance, so it is still one ring; the ramp travels further in a
    // turn, and goes down further, than round the circle at its mean radius.
    let f = flat_fixture();
    let ring = Ring {
        along: 5.0,
        height: 8.0,
        wander: |t| (0.004 * ((t * 72.0).round() % 2.0), 0.0),
    };
    let (start, deepest) = ring_beside_a_skin(&f, &ring, 10.0, 0.5, CAP);
    let travel = std::f64::consts::TAU * 8.0 + 72.0 * 0.004;
    let want = 10.0 + travel * 0.5_f64.to_radians().tan() - CAP;
    assert!((start - want).abs() < 1e-6, "it starts at {start}");
    assert!(deepest <= CAP + 1e-6, "the skin is cut {deepest} mm deep");
}

#[test]
fn req_op_11_the_first_turn_of_a_ring_that_changes_height_stays_within_the_set_depth() {
    // The ring climbs 1.2 mm and drops back in its last 10 degrees, faster
    // than the ramp angle: there the ramp follows the pass down, to 2.4 mm
    // below the top of the skin, so with 2 mm set it must have been round
    // there before. The other ring rises and falls gently.
    let f = flat_fixture();
    let sudden = Ring {
        along: 5.0,
        height: 8.0,
        wander: |t| {
            let last = 350.0 / 360.0;
            let up = if t <= last {
                t / last
            } else {
                (1.0 - t) / (1.0 - last)
            };
            (0.0, 1.2 * up)
        },
    };
    let (_, deepest) = ring_beside_a_skin(&f, &sudden, 10.4, 1.5, 2.0);
    assert!(deepest <= 2.0 + 1e-6, "the skin is cut {deepest} mm deep");
    let gentle = Ring {
        along: 5.0,
        height: 8.0,
        wander: |t| (0.0, 0.05 * (1.0 - (std::f64::consts::TAU * t).cos())),
    };
    let (start, deepest) = ring_beside_a_skin(&f, &gentle, 10.0, 0.5, CAP);
    assert!(deepest <= CAP + 1e-6, "the skin is cut {deepest} mm deep");
    assert!(start < 10.0, "it starts at {start}");
}

#[test]
fn req_op_11_the_feed_to_a_descent_on_the_axis_cuts_no_deeper_than_the_set_depth() {
    // A pass on the rotary axis beside a skin 10 mm from the axis at the
    // tool's edge, over stock at 2 mm, or over none. The part turns while
    // the tool goes down on the axis; before it turns, the tool is fed no
    // deeper than the setting into the skin.
    let f = flat_fixture();
    let cylinder = |radius, x_start, x_end| openchuck_path::stock::AnalyticStock::Cylinder {
        radius,
        x_start,
        x_end,
    };
    // Past the end of the part, at X 40.
    let ring = Ring {
        along: 45.0,
        height: 0.0,
        wander: level,
    };
    for low in [cylinder(2.0, -5.0, 60.0), cylinder(2.0, -5.0, 42.0)] {
        let stock = Stepped {
            low,
            high: cylinder(10.0, -5.0, 42.3),
        };
        let input = openchuck_path::StrategyInput {
            stock: &stock,
            ..f.input()
        };
        let path = run(|ctx| generate(&ring, &input, &capped("ramp"), ctx)).unwrap();
        let first_turn = path
            .group
            .segments
            .iter()
            .scan(path.group.start, |before, s| {
                let was = std::mem::replace(before, s.end);
                Some((was, s))
            })
            .find(|(was, s)| s.kind != MoveKind::Rapid && (s.end.a.0 - was.a.0).abs() > 1e-9)
            .map(|(was, _)| height(&f, was))
            .unwrap();
        assert!(
            first_turn >= 10.0 - CAP - 1e-6,
            "the tool is fed down to {first_turn} before the part turns"
        );
    }
}

/// Stock 5 mm from the axis with a ridge along X standing to 7 mm, as wide
/// round the axis as one ray: a stripe an operation leaves between two cuts.
#[derive(Debug)]
struct Ridge(openchuck_types::geometry::Vec3);

impl openchuck_path::stock::StockModel for Ridge {
    fn contains(&self, _: openchuck_types::geometry::Point3) -> bool {
        false
    }
    fn ray_entry(
        &self,
        origin: openchuck_types::geometry::Point3,
        direction: openchuck_types::geometry::UnitVec3,
        _: f64,
    ) -> Option<f64> {
        // Only lines straight at the axis are cast to build the field.
        let d = direction.get();
        let towards = -(d.x * self.0.x + d.y * self.0.y + d.z * self.0.z);
        let top = if towards > 1.0_f64.to_radians().cos() {
            7.0
        } else {
            5.0
        };
        Some(origin.y.hypot(origin.z) - top)
    }
    fn max_radius(&self) -> Option<f64> {
        Some(7.0)
    }
}

/// Passes on the plane of the axis, through points at `(X, height, A)`, that
/// carry the same field of stock, as roughing's passes do.
#[derive(Debug)]
struct OwnStock(
    Vec<Vec<(f64, f64, f64)>>,
    std::sync::Arc<openchuck_path::HeightStock>,
);

impl Strategy for OwnStock {
    fn name(&self) -> &str {
        "test_own_stock"
    }
    fn label(&self) -> &str {
        "Own stock (test)"
    }
    fn description(&self) -> &str {
        "A strategy for tests."
    }
    fn schema(&self) -> openchuck_path::ParameterSchema {
        openchuck_path::ParameterSchema::with_common(Vec::new())
    }
    fn passes(
        &self,
        input: &openchuck_path::StrategyInput<'_>,
        _: &openchuck_path::Parameters,
        _: &openchuck_types::job::JobContext<'_>,
    ) -> openchuck_path::Result<Vec<openchuck_path::Pass>> {
        use openchuck_types::units::Degrees;
        Ok(self
            .0
            .iter()
            .map(|points| openchuck_path::Pass {
                points: points
                    .iter()
                    .map(|&(along, height, a)| {
                        let tip = input.rotary.to_model(
                            openchuck_path::rotary::AxisPosition {
                                along,
                                across: 0.0,
                                height,
                            },
                            Degrees(a),
                        );
                        openchuck_path::CutPoint {
                            tip,
                            a: Degrees(a),
                            contact: tip,
                        }
                    })
                    .collect(),
                stock: Some(openchuck_path::PassStock(self.1.clone())),
                ..openchuck_path::Pass::default()
            })
            .collect())
    }
}

#[test]
fn req_op_11_req_op_12_a_ramp_starts_above_a_stripe_between_the_probe_s_lines() {
    // Review of issue #786. The stock a roughing pass carries is a field of
    // cells, here a third of the tool's radius at 16 mm from the axis, half
    // that at 7 mm. A stripe one cell wide stands 2 mm above the rest under
    // the tool, 0.1 to 1.4 mm to one side of its axis: the lines cast under
    // the tool pass either side of it. The ramp still starts the approach
    // distance above the stripe and the rapid stops no lower, for the
    // operation's first pass and for one after a pass elsewhere round the
    // part, which cut nothing here. Where an earlier pass did cut the
    // stripe, the ramp starts below its top. A ring above all the stock but
    // the stripe, whose lines so meet nothing, is ramped from above it too.
    let part = Cylinder {
        radius: 2.0,
        length: 40.0,
    };
    for shape in [
        openchuck_types::tool::ToolShape::FlatEnd,
        openchuck_types::tool::ToolShape::BallEnd,
    ] {
        let f = Fixture::new(
            MeshSurface::new(&part.mesh(3, 72)).unwrap(),
            STOCK,
            &support::tool(shape, 6.0),
        );
        // Cells of 360 / 101 degrees; the ridge is in the second.
        let cell = 360.0 / 101.0;
        let ridge = f
            .rotary
            .tool_axis(openchuck_types::units::Degrees(1.5 * cell))
            .get();
        let field = openchuck_path::HeightStock::from_stock(
            &Ridge(ridge),
            f.rotary,
            (0.0, 40.0),
            STOCK,
            0.75,
            1.0,
        )
        .unwrap();
        assert_eq!(field.cells().1, 101);
        let field = std::sync::Arc::new(field);
        let input = f.input();
        let make = |passes: Vec<Vec<(f64, f64, f64)>>| {
            let n = passes.len();
            let path = run(|ctx| {
                generate(
                    &OwnStock(passes, field.clone()),
                    &input,
                    &values("ramp"),
                    ctx,
                )
            })
            .unwrap();
            let (all, ramps) = (entries(&path), ramp_starts(&f, &path));
            assert_eq!((all.len(), ramps.len()), (n, n));
            (height(&f, all[n - 1].0), height(&f, ramps[n - 1]))
        };
        // The stripe comes within 0.15 mm of the axis, where the ball's
        // bottom is as good as flat, so both tools meet it at its top.
        let line = |a: f64, height: f64| -> Vec<(f64, f64, f64)> {
            (0..=60)
                .map(|k| (5.0 + 0.5 * f64::from(k), height, a))
                .collect()
        };
        let ring: Vec<_> = (0..=30)
            .map(|k| (20.0, 6.0, -1.0 + 12.0 * f64::from(k)))
            .collect();
        for (name, passes) in [
            ("first", vec![line(-1.0, 4.0)]),
            ("later", vec![line(180.0, 4.0), line(-1.0, 4.0)]),
            ("ring", vec![ring]),
        ] {
            let (rapid, start) = make(passes);
            assert!(
                start > 7.0 + APPROACH - 0.05 && start < 7.0 + APPROACH + 0.05,
                "{name}: the ramp starts at {start}"
            );
            assert!(rapid >= start - 1e-9, "{name}: the rapid stops at {rapid}");
        }
        let (_, start) = make(vec![line(-1.0, 4.5), line(-1.0, 4.0)]);
        assert!(start < 7.0, "the stripe is cut already: {start}");
    }
}
