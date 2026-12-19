// SPDX-License-Identifier: AGPL-3.0-or-later
//! A ramp entry's descent on the rotary axis keeps clear of a part whose
//! section does not surround the axis (OP-11, OP-12, NFR-07; issue #1306).
//! Synthetic fixture: a round pin 3 mm in radius, its centre 8 mm from the
//! axis, in 13 mm round stock, and a 3.175 mm flat end mill. The tip of a
//! descent on the axis turns with the part, so the tool's body sweeps the
//! pin unless the descent is plunged straight down where the way is clear.
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]

mod support;

use std::collections::BTreeMap;

use openchuck_path::params::names;
use openchuck_path::{GeneratedPath, MeshSurface, ParameterValue, RotaryRoughing};
use openchuck_testkit::parts::prism;
use openchuck_types::geometry::{Point3, Vec3};
use openchuck_types::ir::MoveKind;
use openchuck_types::tool::ToolShape;
use support::{Fixture, generate, run, tool};

const PIN_CENTRE: f64 = 8.0;
const PIN_RADIUS: f64 = 3.0;
const TOOL_RADIUS: f64 = 1.5875;
const LEAVE: f64 = 0.3;

fn fixture() -> Fixture {
    let section: Vec<(f64, f64)> = (0..96)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / 96.0;
            (PIN_CENTRE + PIN_RADIUS * t.cos(), PIN_RADIUS * t.sin())
        })
        .collect();
    let mesh = prism(&section, 0.0, 30.0, 30);
    Fixture::new(
        MeshSurface::new(&mesh).unwrap(),
        13.0,
        &tool(ToolShape::FlatEnd, 2.0 * TOOL_RADIUS),
    )
}

fn rough(f: &Fixture, plunge_where_no_ramp_fits: bool) -> Result<GeneratedPath, String> {
    let mut values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, 2.0),
        (names::FEED, 600.0),
        (names::PLUNGE_FEED, 150.0),
        (names::STOCK_TO_LEAVE, LEAVE),
        ("stepdown", 1.0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), ParameterValue::Number(v)))
    .collect();
    values.insert(names::ENTRY.into(), ParameterValue::Text("ramp".into()));
    values.insert(
        names::ALLOW_SINGLE_POINT_PLUNGE.into(),
        ParameterValue::Flag(plunge_where_no_ramp_fits),
    );
    values.insert(
        names::RAMP_STEEPER_NEAR_AXIS.into(),
        ParameterValue::Flag(true),
    );
    run(|ctx| generate(&RotaryRoughing, &f.input(), &values, ctx)).map_err(|e| e.to_string())
}

/// How far the pin's axis line is from the tool's body in the plane across X
/// (the part's frame): a rectangle of the tool's width from the tip out along
/// the tool axis.
fn clearance(tip: Point3, axis: Vec3) -> f64 {
    let (vy, vz) = (PIN_CENTRE - tip.y, -tip.z);
    let along = vy * axis.y + vz * axis.z;
    let across = vy * -axis.z + vz * axis.y;
    let beyond = (-along).max(along - 40.0).max(0.0);
    let beside = (across.abs() - TOOL_RADIUS).max(0.0);
    beyond.hypot(beside)
}

/// OP-11, OP-12: no move of the roughing, entries included, takes the tool
/// into the pin or the stock to leave round it, whatever the part's angle
/// under the descent (issue #1306: the descent on the axis turned the pin
/// into the tool's path and cut it 3 mm deep).
#[test]
fn req_op_11_req_op_12_a_descent_on_the_axis_keeps_clear_of_a_part_off_the_axis() {
    let f = fixture();
    let path = rough(&f, true).unwrap();
    let least = PIN_RADIUS + LEAVE - 0.05;
    let worst = path
        .group
        .segments
        .iter()
        .filter(|s| s.kind != MoveKind::Rapid && (0.0..=30.0).contains(&s.end.tip.x))
        .map(|s| clearance(s.end.tip, s.end.axis.into()) - least)
        .fold(f64::INFINITY, f64::min);
    assert!(
        worst >= 0.0,
        "the tool comes {} mm too near the pin",
        -worst
    );
    // The descents that would have turned the pin into the tool are plunged
    // instead, and the operation says so.
    assert!(
        path.notices
            .iter()
            .any(|n| n.text.contains("rotary axis") && n.text.contains("straight plunge")),
        "{:?}",
        path.notices
    );
}
