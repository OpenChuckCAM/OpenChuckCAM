// SPDX-License-Identifier: AGPL-3.0-or-later
//! The slice 7 budget (decision record 0022 item 4): the SP-6 reference job
//! (a 16.7 degree cone turned out of Ø50 x 40 stock with a Ø4 ball at 0.25 mm
//! stations, one full turn of A in 1 degree steps at each, 52,200 moves) at
//! the default 0.1 mm cell finishes in no more than 30 s on 4 threads and
//! 120 s on one, in no more than 256 MB.
//!
//! Two ways to run it (the owner's answer to the timing question, 29 Nov
//! 2026; decision record CI-HYGIENE-E):
//!
//! - By hand, in release on a quiet machine (decision record 0025): the times
//!   are asserted against the budget.
//!   `cargo nextest run --release -p openchuck-sim --test budget --run-ignored all --no-capture`
//!   (or `cargo test --release -p openchuck-sim --test budget -- --nocapture`).
//! - In the nightly `long` profile (an unoptimised build on the hosted
//!   runner, about 70 s): the times are compared with the runner's recorded
//!   values and drift past the margin is flagged, not failed (one issue).
//!
//! The memory limit and the equal results at 1 and 4 threads are asserted in
//! both. The pull request and coverage runs leave it out (`.config/nextest.toml`).

#![allow(clippy::unwrap_used, clippy::indexing_slicing)]

mod support;

use std::time::{Duration, Instant};

use openchuck_sim::{DexelStock, Simulator};
use openchuck_testkit::calibration::{assert_time_budget, check_unit};
use openchuck_types::ir::MoveKind;
use openchuck_types::job::{CancelToken, JobContext, NoProgress};
use openchuck_types::tool::ToolShape;

use support::*;

#[test]
fn req_sim_03_req_nfr_04_reference_job_meets_the_budget() {
    let m = machine();
    let mut t = tool(ToolShape::BallEnd, 4.0);
    t.flute_length = openchuck_types::units::Millimetres(30.0);
    let profile = t.profile().unwrap();
    let poses = turning_poses(&m, &ConeT(8.0, 0.3), 2.0, (2.0, 38.0), 0.25, 1.0);
    assert_eq!(poses.len(), 52_200);
    let g = group("cone", &poses, MoveKind::Cutting);
    let mut times = Vec::new();
    for threads in [4, 1] {
        let pool = rayon::ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap();
        let stock = DexelStock::from_stock(&cylinder_stock(50.0, 0.0, 40.0), None, 0.1).unwrap();
        let start = Instant::now();
        let (bytes, poses, hash) = pool.install(|| {
            let cancel = CancelToken::new();
            let ctx = JobContext::new(&cancel, &NoProgress);
            let mut sim = Simulator::new(stock, &m, None);
            let r = sim.run_group(&g, &profile, &ctx).unwrap();
            (
                sim.stock().memory_bytes() * sim.checkpoints().len().max(1),
                r.poses,
                sim.stock().state_hash(),
            )
        });
        let secs = start.elapsed().as_secs_f64();
        println!(
            "{threads} thread(s): {secs:.1} s, {poses} poses, stock and checkpoints {:.1} MB, hash {hash:016x}",
            bytes as f64 / 1e6
        );
        times.push((threads, secs, bytes, hash));
    }
    assert_eq!(times[0].3, times[1].3);
    assert!(times[0].2 <= 256 * 1024 * 1024);
    if cfg!(debug_assertions) {
        // The nightly long profile: compared with the runner's recorded times.
        check_unit(
            "the reference job on 4 threads",
            "s",
            times[0].1,
            RUNNER_SECONDS.0,
        );
        check_unit(
            "the reference job on 1 thread",
            "s",
            times[1].1,
            RUNNER_SECONDS.1,
        );
    } else {
        assert_time_budget(
            "4 threads",
            Duration::from_secs_f64(times[0].1),
            Duration::from_secs(30),
        );
        assert_time_budget(
            "1 thread",
            Duration::from_secs_f64(times[1].1),
            Duration::from_secs(120),
        );
    }
}

/// The reference job's time on 4 threads and on 1, in seconds, as the hosted
/// Ubuntu runner measures it in the nightly long profile's build: pending the
/// first nightly run, which prints it. On the lane's 4-core container the
/// same build took 23.2 s and 48.2 s (29 Nov 2026).
const RUNNER_SECONDS: (Option<f64>, Option<f64>) = (None, None);
