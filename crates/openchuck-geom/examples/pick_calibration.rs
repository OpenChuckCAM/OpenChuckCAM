// SPDX-License-Identifier: AGPL-3.0-or-later
//! Calibration of the picking work counts (issue #700; the owner's answer to
//! the timing question, 29 Nov 2026): how long one unit of counted work takes
//! on this machine, so a work limit can stand for the decisions' time limits
//! (decision 0036: a pick at most 1 ms at the 95th percentile; decision 0066
//! for edges).
//!
//! Run it on an idle machine, in release, without coverage instrumentation:
//!
//! ```text
//! cargo run --release --locked -p openchuck-geom --example pick_calibration
//! ```
//!
//! It prints one table row per workload: the units counted (ray-triangle
//! tests for a surface pick, boxes and segments tested for an edge pick), the
//! nanoseconds per unit (the median of five passes, with the fastest and
//! slowest), and the work of a pick at the 95th percentile and at most.
#![allow(clippy::print_stdout, clippy::unwrap_used, clippy::indexing_slicing)]

use std::time::Instant;

use openchuck_geom::pick::{EdgePicker, MeshPicker, PickTolerance, PickWork};
use openchuck_testkit::parts::benchmark_model_1m;
use openchuck_testkit::picking::{
    Ray, rays_onto_the_rough_scan, rays_towards_the_axis, rough_scan_edges,
};

/// Passes over every ray; the median pass is reported.
const PASSES: usize = 5;

fn main() {
    let mesh = benchmark_model_1m();
    let surface = MeshPicker::new(&mesh).unwrap();
    let reach = PickTolerance {
        base: 0.5,
        per_distance: 0.0,
    };
    let rims = EdgePicker::new(
        openchuck_geom::display::feature_edges(&mesh, 30.0)
            .unwrap()
            .iter()
            .map(|[a, b]| vec![mesh.vertices[*a as usize], mesh.vertices[*b as usize]])
            .collect(),
    )
    .unwrap();
    let scan = EdgePicker::new(rough_scan_edges()).unwrap();

    println!(
        "| Workload | Unit | ns per unit (median, fastest to slowest) | Units per pick p95 | Most |"
    );
    println!("| --- | --- | --- | --- | --- |");
    row(
        "surface pick, benchmark model",
        "ray-triangle test",
        &rays_towards_the_axis(),
        |(o, d)| surface.pick_counted(*o, *d).unwrap().1,
    );
    row(
        "edge pick, benchmark model rims",
        "box or segment tested",
        &rays_towards_the_axis(),
        |(o, d)| rims.pick_counted(*o, *d, reach, f64::INFINITY).unwrap().1,
    );
    row(
        "edge pick, rough scan",
        "box or segment tested",
        &rays_onto_the_rough_scan(),
        |(o, d)| scan.pick_counted(*o, *d, reach, f64::INFINITY).unwrap().1,
    );
}

/// Times every ray `PASSES` times and prints the workload's row.
fn row(name: &str, unit: &str, rays: &[Ray], pick: impl Fn(&Ray) -> PickWork) {
    let mut work: Vec<u64> = rays.iter().map(|r| pick(r).tests).collect();
    let total: u64 = work.iter().sum();
    let mut per_unit: Vec<f64> = (0..PASSES)
        .map(|_| {
            let started = Instant::now();
            for r in rays {
                std::hint::black_box(pick(r));
            }
            started.elapsed().as_secs_f64() * 1e9 / total as f64
        })
        .collect();
    per_unit.sort_by(f64::total_cmp);
    work.sort_unstable();
    let p95 = work[(work.len() * 95).div_ceil(100) - 1];
    println!(
        "| {name} | {unit} | {:.2} ({:.2} to {:.2}) | {p95} | {} |",
        per_unit[PASSES / 2],
        per_unit[0],
        per_unit[PASSES - 1],
        work[work.len() - 1]
    );
}
