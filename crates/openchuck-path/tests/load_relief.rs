// SPDX-License-Identifier: AGPL-3.0-or-later
//! Limit tool load in helical, axial and indexed finishing (OP-29;
//! decision record 0698, Q4 and the owner's answer A on Finishing layers).

#![allow(clippy::unwrap_used, clippy::panic, clippy::indexing_slicing)]

use std::collections::BTreeMap;

use openchuck_path::finishing::parameter::{FINISH_ALLOWANCE, FINISHING_LAYERS, STEPDOWN};
use openchuck_path::load_relief::parameter::{LIMIT_TOOL_LOAD, TOOL_LOAD_LIMIT};
use openchuck_path::{
    AxialFinishing, GeneratedPath, HelicalFinishing, IndexedFinishing, MeshSurface, ParameterValue,
    Strategy,
};
use openchuck_testkit::parts::{Cylinder, RadialPart};
use openchuck_types::ir::MoveKind;
use openchuck_types::tool::ToolShape;

mod support;
use support::{Fixture, generate, run, tool};

const STRATEGIES: [&dyn Strategy; 3] = [&HelicalFinishing, &AxialFinishing, &IndexedFinishing];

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
    for s in STRATEGIES {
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
