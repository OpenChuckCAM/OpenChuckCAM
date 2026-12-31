// SPDX-License-Identifier: AGPL-3.0-or-later
//! Measurement only (issues #1035 and #1167): generates a project's
//! operations one at a time and prints, for each, the ramps, plunges, lifts,
//! links that stayed down, machining time by kind of move and the time to
//! generate. Reads the toolpath alone: needs no counters in the path core.
//!
//! cargo run --release -p openchuck-app --example entry_measure -- LABEL PROJECT...

#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::PathBuf;
use std::time::Instant;

use openchuck_app::{Application, Threads};
use openchuck_types::ir::MoveKind;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let label = args.next().ok_or("usage: entry_measure LABEL PROJECT...")?;
    for project in args.map(PathBuf::from) {
        let app = Application::open(&project, Threads::All)?;
        let name = project
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let operations: Vec<_> = app
            .project()
            .operations()
            .iter()
            .filter(|o| o.enabled)
            .map(|o| (o.id, o.name.clone()))
            .collect();
        for (id, operation) in &operations {
            let started = Instant::now();
            let run = match app.regenerate_until(*id) {
                Ok(run) => run,
                Err(e) => {
                    println!("{label}\t{name}\t{operation}\tFAILED {e}");
                    continue;
                }
            };
            let took = started.elapsed().as_secs_f64();
            let _ = app.drain_events();
            let group = run.groups.iter().position(|g| g.operation == *id);
            let Some(group) = group.and_then(|g| run.canonical_toolpath.groups.get(g)) else {
                eprintln!("{operation}: no toolpath");
                continue;
            };
            let mut hasher = DefaultHasher::new();
            format!("{group:?}").hash(&mut hasher);
            let mut time = [0.0_f64; 5];
            let (mut ramps, mut plunges, mut lifts, mut down) = (0, 0, 0, 0);
            let mut runs: Vec<(MoveKind, usize)> = Vec::new();
            for s in &group.segments {
                let k = match s.kind {
                    MoveKind::Cutting => 0,
                    MoveKind::LeadIn | MoveKind::Plunge => 1,
                    MoveKind::Linking => 2,
                    MoveKind::Rapid => 3,
                    _ => 4,
                };
                time[k] += s.duration.0;
                match runs.last_mut() {
                    Some((kind, n)) if *kind == s.kind => *n += 1,
                    _ => runs.push((s.kind, 1)),
                }
            }
            for (i, (kind, _)) in runs.iter().enumerate() {
                match kind {
                    MoveKind::LeadIn => ramps += 1,
                    MoveKind::Plunge => plunges += 1,
                    MoveKind::Rapid => lifts += 1,
                    MoveKind::Linking
                        if i > 0
                            && runs[i - 1].0 == MoveKind::Cutting
                            && runs.get(i + 1).is_some_and(|r| r.0 == MoveKind::Cutting) =>
                    {
                        down += 1;
                    }
                    _ => {}
                }
            }
            // How far the tool travels along X between cuts, and how often it
            // turns back along X by 10 mm or more.
            let (mut hops, mut sweeps) = (0.0_f64, 0);
            let mut from = group.start.tip.x;
            let (mut low, mut high, mut way) = (from, from, 0);
            for s in &group.segments {
                let x = s.end.tip.x;
                if s.kind == MoveKind::Rapid {
                    hops += (x - from).abs();
                }
                from = x;
                (low, high) = (low.min(x), high.max(x));
                if way <= 0 && x - low >= 10.0 {
                    (sweeps, way, high) = (sweeps + 1, 1, x);
                } else if way >= 0 && high - x >= 10.0 {
                    (sweeps, way, low) = (sweeps + 1, -1, x);
                }
            }
            println!(
                "{label}\t{name}\t{operation}\tgen {took:.1}\tmoves {}\tramps {ramps}\tplunges {plunges}\tlifts {}\tdown {down}\ttotal {:.0}\tcut {:.0}\tentry {:.0}\tlink {:.0}\trapid {:.0}\tother {:.0}\thops {hops:.0}\tsweeps {sweeps}\t{:016x}",
                group.segments.len(),
                lifts - 1,
                time.iter().sum::<f64>(),
                time[0],
                time[1],
                time[2],
                time[3],
                time[4],
                hasher.finish(),
            );
        }
    }
    Ok(())
}
