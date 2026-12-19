// SPDX-License-Identifier: AGPL-3.0-or-later
//! Measurement only (issue #1215, decision 0749): generates a project's
//! operations one at a time and prints, for each, the generation time, the
//! links between passes that stayed down or were lifted, and a hash of the
//! toolpath. Needs the counters `instrument.sh` adds to the path core.
//!
//! ```text
//! cargo run --release -p openchuck-app --example link_measure -- LABEL PROJECT [THREADS]
//! ```
//!
//! One tab-separated line per operation: label, project, operation,
//! strategy, seconds, moves, lifts (runs of rapid moves inside the
//! operation, less the first approach), linking moves, links that stayed
//! down, declined, out of reach, tried on stock earlier operations left,
//! seconds in the stay-down check, disc queries, hash, and the declined
//! links by reason (the eight checks of `stay_down_link`, in order).

#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::Instant;

use openchuck_app::{Application, Threads};
use openchuck_types::ir::MoveKind;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: link_measure LABEL PROJECT [THREADS]";
    let label = args.next().ok_or(usage)?;
    let project = PathBuf::from(args.next().ok_or(usage)?);
    let threads = match args.next() {
        Some(n) => Threads::Exactly(n.parse()?),
        None => Threads::All,
    };
    let app = Application::open(&project, threads)?;
    let name = project
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let operations: Vec<_> = app
        .project()
        .operations()
        .iter()
        .filter(|o| o.enabled)
        .map(|o| (o.id, o.name.clone(), o.strategy.clone()))
        .collect();
    for (id, operation, strategy) in &operations {
        let _ = openchuck_path::link_stats::take();
        let started = Instant::now();
        let run = app.regenerate_until(*id)?;
        let took = started.elapsed();
        let _ = app.drain_events();
        let [made, declined, skipped, earlier, nanos, discs] = openchuck_path::link_stats::take();
        let reasons = openchuck_path::link_stats::take_reasons().map(|r| r.to_string()).join(",");
        let group = run.groups.iter().position(|g| g.operation == *id);
        let Some(group) = group.and_then(|g| run.canonical_toolpath.groups.get(g)) else {
            eprintln!("{operation}: no toolpath");
            continue;
        };
        let mut hasher = DefaultHasher::new();
        format!("{group:?}").hash(&mut hasher);
        let mut runs = 0_usize;
        let mut rapid = false;
        for s in &group.segments {
            let r = s.kind == MoveKind::Rapid;
            runs += usize::from(r && !rapid);
            rapid = r;
        }
        let linking = group
            .segments
            .iter()
            .filter(|s| s.kind == MoveKind::Linking)
            .count();
        println!(
            "{label}\t{name}\t{operation}\t{strategy}\t{:.2}\t{}\t{}\t{linking}\t{made}\t{declined}\t{skipped}\t{earlier}\t{:.2}\t{discs}\t{:016x}\t{reasons}",
            took.as_secs_f64(),
            group.segments.len(),
            runs.saturating_sub(1),
            nanos as f64 / 1e9,
            hasher.finish(),
        );
    }
    Ok(())
}
