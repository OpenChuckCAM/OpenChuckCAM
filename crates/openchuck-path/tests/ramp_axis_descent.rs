// SPDX-License-Identifier: AGPL-3.0-or-later
//! A ramp entry's descent on the rotary axis keeps clear of a part whose
//! section does not surround the axis (OP-11, OP-12, NFR-07; issue #1306).
//! Synthetic fixtures: a round pin off the axis in round stock, and a
//! 3.175 mm flat end mill. The tip of a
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
use openchuck_types::tool::{Tool, ToolShape};
use openchuck_types::units::Millimetres;
use support::{Fixture, generate, run, tool};

const TOOL_RADIUS: f64 = 1.5875;
const LEAVE: f64 = 0.3;
const LENGTH: f64 = 30.0;

/// A round pin of `radius` mm whose axis line is `distance` mm from the
/// rotary axis, at `angle` degrees round it, X 0 to 30, in round stock of
/// `stock` radius.
struct Pin {
    radius: f64,
    /// The length of the tool's body from its tip, mm.
    rod: f64,
    centre: (f64, f64),
}

fn fixture(radius: f64, distance: f64, angle: f64, stock: f64, flute: f64) -> (Fixture, Pin) {
    let (cy, cz) = (
        distance * angle.to_radians().cos(),
        distance * angle.to_radians().sin(),
    );
    let section: Vec<(f64, f64)> = (0..96)
        .map(|k| {
            let t = std::f64::consts::TAU * f64::from(k) / 96.0;
            (cy + radius * t.cos(), cz + radius * t.sin())
        })
        .collect();
    let mesh = prism(&section, 0.0, LENGTH, 30);
    (
        Fixture::new(
            MeshSurface::new(&mesh).unwrap(),
            stock,
            &Tool {
                flute_length: Millimetres(flute),
                overall_length: Millimetres(flute + 10.0),
                ..tool(ToolShape::FlatEnd, 2.0 * TOOL_RADIUS)
            },
        ),
        Pin {
            radius,
            rod: flute,
            centre: (cy, cz),
        },
    )
}

fn rough(f: &Fixture, plunge_where_no_ramp_fits: bool) -> Result<GeneratedPath, String> {
    rough_to(f, plunge_where_no_ramp_fits, 0.01, 2.0, 1.0)
}

fn rough_to(
    f: &Fixture,
    plunge_where_no_ramp_fits: bool,
    tolerance: f64,
    stepover: f64,
    stepdown: f64,
) -> Result<GeneratedPath, String> {
    let mut values: BTreeMap<String, ParameterValue> = [
        (names::STEPOVER, stepover),
        (names::FEED, 600.0),
        (names::PLUNGE_FEED, 150.0),
        (names::STOCK_TO_LEAVE, LEAVE),
        (names::TOLERANCE, tolerance),
        ("stepdown", stepdown),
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

/// A pose of the tool in the part's frame: its tip and axis direction.
#[derive(Clone, Copy)]
struct Pose {
    x: f64,
    y: f64,
    z: f64,
    axis_angle: f64,
}

fn pose(tip: Point3, axis: Vec3) -> Pose {
    Pose {
        x: tip.x,
        y: tip.y,
        z: tip.z,
        axis_angle: axis.z.atan2(axis.y),
    }
}

/// The angle `to` reached from `from` the short way round.
fn turn(from: f64, to: f64) -> f64 {
    let d = (to - from) % std::f64::consts::TAU;
    if d > std::f64::consts::PI {
        d - std::f64::consts::TAU
    } else if d < -std::f64::consts::PI {
        d + std::f64::consts::TAU
    } else {
        d
    }
}

/// How far the tool's body at `pose` is from the pin, negative by how deep
/// it is in the pin: the tool is a box of its width from the tip out along
/// its axis, as long as the flutes, and the pin a cylinder along X from 0 to 30. Where
/// they overlap in both X and the plane across it, the depth is the lesser
/// of the two.
fn clearance(pin: &Pin, pose: Pose) -> f64 {
    let (tip_y, tip_z) = (pose.y, pose.z);
    let (ay, az) = (pose.axis_angle.cos(), pose.axis_angle.sin());
    let (vy, vz) = (pin.centre.0 - tip_y, pin.centre.1 - tip_z);
    let along = vy * ay + vz * az;
    let across = vy * -az + vz * ay;
    let beyond = (-along).max(along - pin.rod).max(0.0);
    let beside = (across.abs() - TOOL_RADIUS).max(0.0);
    let round = beyond.hypot(beside) - pin.radius;
    let gap_x = (pose.x - TOOL_RADIUS - LENGTH).max(-(pose.x + TOOL_RADIUS));
    if gap_x < 0.0 && round < 0.0 {
        gap_x.max(round)
    } else {
        round.max(0.0).hypot(gap_x.max(0.0))
    }
}

/// The least clearance over every fed move of `path` whose tool body is
/// within reach of the pin in X, the moves' own poses and eight between each
/// and the one before it: of the plunges first (a descent on the axis is a plunge, and so is
/// the straight plunge in its place), and of the other fed moves (the
/// layers, their ramps and links) second.
fn worst(path: &GeneratedPath, pin: &Pin) -> (f64, f64) {
    let (mut entries, mut others) = (f64::INFINITY, f64::INFINITY);
    let mut before: Option<(Pose, f64)> = None;
    for s in &path.group.segments {
        let now = pose(s.end.tip, s.end.axis.into());
        if s.kind != MoveKind::Rapid {
            let mut least = clearance(pin, now);
            if let Some((was, a)) = before
                && (s.end.a.0 - a).abs() < 60.0
            {
                for i in 1..=8 {
                    let f = f64::from(i) / 8.0;
                    let mix = Pose {
                        x: was.x + (now.x - was.x) * f,
                        y: was.y + (now.y - was.y) * f,
                        z: was.z + (now.z - was.z) * f,
                        axis_angle: was.axis_angle + turn(was.axis_angle, now.axis_angle) * f,
                    };
                    least = least.min(clearance(pin, mix));
                }
            }
            if s.kind == MoveKind::Plunge {
                entries = entries.min(least);
            } else {
                others = others.min(least);
            }
        }
        before = Some((now, s.end.a.0));
    }
    (entries, others)
}

/// What the plunges must keep from the pin: the stock to leave, less 0.1 mm
/// where one stands beside the pin's end face (the stock to leave is kept
/// along the tool's axis, so at that corner the distance across is a little
/// less).
const KEPT: f64 = LEAVE - 0.1;

/// OP-11, OP-12: no move of the roughing, entries included, takes the tool
/// into the pin or the stock to leave round it, whatever the part's angle
/// under the descent (issue #1306: the descent on the axis turned the pin
/// into the tool's path and cut it 3 mm deep), at the pin's ends too.
#[test]
fn req_op_11_req_op_12_a_descent_on_the_axis_keeps_clear_of_a_part_off_the_axis() {
    let (f, pin) = fixture(3.0, 8.0, 0.0, 13.0, 40.0);
    let path = rough(&f, true).unwrap();
    let (entries, others) = worst(&path, &pin);
    assert!(
        entries >= KEPT,
        "a plunge comes {} mm too near the pin",
        KEPT - entries
    );
    // The layers, ramps and links at the pin's ends meet it at a corner,
    // where the stock to leave is kept along the tool's axis only: they
    // are held to not cutting the pin (to 0.2 mm of corner overlap).
    assert!(others >= -0.2, "a layer cuts the pin {} mm", -others);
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

/// OP-11, OP-12: a part narrower than the tool, far from the axis, between
/// the poses a descent's moves are sent to: A turns continuously between
/// them (issue #1306, review).
#[test]
fn req_op_11_req_op_12_a_thin_part_far_from_the_axis_between_a_descent_s_moves_is_not_cut() {
    // Tolerance 1 mm puts the descent's moves 80 degrees or more apart, so
    // that at 9 mm from the axis a pin 1 mm across can fall between them
    // (at 100 degrees, one does: without the poses added between the moves
    // the descent is kept and comes 0.18 mm from the pin).
    for angle in [0.0, 100.0] {
        let (f, pin) = fixture(0.5, 9.0, angle, 12.0, 4.0);
        let path = rough_to(&f, true, 1.0, 4.0, 4.0).unwrap();
        let (entries, _) = worst(&path, &pin);
        assert!(
            entries >= KEPT,
            "pin at {angle} degrees: a plunge comes {} mm too near",
            KEPT - entries
        );
        assert!(
            path.notices
                .iter()
                .any(|n| n.text.contains("rotary axis") && n.text.contains("straight plunge")),
            "pin at {angle} degrees: {:?}",
            path.notices
        );
    }
}

/// NFR-07, OP-11: with Plunge where no ramp fits off, a descent on the axis
/// that would cut the part is refused with a message that says why and
/// names the setting to turn on, not the single-point refusal and not a
/// program that cuts the part (stepdown and stepover 3 mm, so that no pass
/// before it is a single point).
#[test]
fn req_op_11_req_nfr_07_a_descent_that_would_cut_the_part_is_refused_without_the_plunge() {
    let (f, _) = fixture(3.0, 8.0, 0.0, 13.0, 40.0);
    let error = rough_to(&f, false, 0.01, 3.0, 3.0).unwrap_err();
    assert!(
        error.contains("starts on the rotary axis")
            && error.contains("would cut the finished surface"),
        "{error}"
    );
    assert!(error.contains("Plunge where no ramp fits"), "{error}");
    assert!(!error.contains("single point"), "{error}");
    // With it on, the same part generates.
    rough_to(&f, true, 0.01, 3.0, 3.0).unwrap();
}
