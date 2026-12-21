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
/// turn, as layers of a slot the tool's own width.
#[derive(Debug)]
struct Slot(Vec<f64>);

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
                points: (0..=60)
                    .map(|k| {
                        let tip = input.rotary.to_model(
                            AxisPosition {
                                along: 5.0 + 0.5 * f64::from(k),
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
            run(|ctx| generate(&Slot(layers.to_vec()), &input, &values("ramp"), ctx)).unwrap();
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
