// SPDX-License-Identifier: AGPL-3.0-or-later
//! Times a jump in stock playback: the stock replayed from the nearest
//! checkpoint at evenly spaced points of the run (SIM-04, NFR-04; issue
//! #1183). The points are asked for from the end back to the start, so the
//! stock kept from one jump never shortens the next: each is replayed from a
//! checkpoint, as a jump back or a first jump is. Only the replay is timed,
//! not the mesh or the colours (`playback_times` times those).
//!
//! ```text
//! cargo run --release -p openchuck-app --example seek_times -- PROJECT|carving [THREADS [MEMORY_MB [on [JUMPS]]]]
//! ```
//!
//! `carving` builds the carving test piece of issue #382
//! (`CarvedRelief::STANDARD`, meshed at 0.1 mm) in a temporary folder, with
//! the project of `playback_times`. With `on`, playback information is made
//! with toolpath generation (decision record 0333). JUMPS is 200 by default,
//! at most one a move; the number measured is printed.
//! A project with no operations (the blisk's starting project) gets the
//! baluster's: rotary roughing with its first tool, then helical finishing
//! with its second. Nothing is saved.
//! Only counts, sizes and times are printed, never geometry.

#![allow(
    clippy::print_stdout,
    clippy::print_stderr,
    clippy::unwrap_used,
    clippy::indexing_slicing
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Instant;

use openchuck_app::playback::{Cursor, Timeline};
use openchuck_app::{Application, Threads};
use openchuck_testkit::parts::{CarvedRelief, RadialPart};
use openchuck_types::job::{CancelToken, JobContext, NoProgress};
use openchuck_types::mesh::TriangleMesh;

#[path = "support/carving.rs"]
mod carving;

use carving::{carving_project, peak_mb};

/// A folder this run made, removed when it is dropped (also on an error).
struct OwnedFolder(PathBuf);

impl Drop for OwnedFolder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Writes `mesh` as an ASCII STL file.
fn write_stl(mesh: &TriangleMesh, path: &Path) -> std::io::Result<()> {
    use std::fmt::Write as _;
    let mut text = String::from("solid part\n");
    for t in &mesh.triangles {
        text.push_str("facet normal 0 0 0\n outer loop\n");
        for i in t {
            let p = mesh.vertices[*i as usize];
            let _ = writeln!(text, "  vertex {:e} {:e} {:e}", p.x, p.y, p.z);
        }
        text.push_str(" endloop\nendfacet\n");
    }
    text.push_str("endsolid part\n");
    std::fs::write(path, text)
}

/// Adds rotary roughing with the first tool and helical finishing with the
/// second to the first setup, when the project has no operations.
fn add_operations(app: &mut Application) -> Result<(), Box<dyn std::error::Error>> {
    use openchuck_app::Command;
    use openchuck_project::id::OperationId;
    use openchuck_project::{Item, Operation, OrderKey, Placement};
    let project = app.project();
    if !project.operations().is_empty() {
        return Ok(());
    }
    let setup = project.setups().first().ok_or("no setup")?.id;
    let tools: Vec<_> = project.tools().iter().map(|t| t.id).collect();
    let (rough, finish) = (
        *tools.first().ok_or("no tool")?,
        *tools.get(1).ok_or("one tool only")?,
    );
    for (name, strategy, tool) in [
        ("Rough", "rotary_roughing", rough),
        ("Finish", "helical_finishing", finish),
    ] {
        app.execute(Command::Add {
            item: Item::Operation(Operation {
                enabled: true,
                id: OperationId::new(),
                order: OrderKey::default(),
                name: name.into(),
                setup,
                strategy: strategy.into(),
                tool: Some(tool),
                selections: Vec::new(),
                boundary: None,
                avoid: Vec::new(),
                check: Vec::new(),
                restriction_options: Default::default(),
                spindle_speed: None,
                material: None,
                parameters: std::collections::BTreeMap::new(),
            }),
            placement: Placement::End,
        })?;
    }
    Ok(())
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let usage = "usage: seek_times PROJECT|carving [THREADS [MEMORY_MB [on [JUMPS]]]]";
    let input = args.next().ok_or(usage)?;
    let threads = match args.next() {
        Some(n) => Threads::Exactly(n.parse()?),
        None => Threads::All,
    };
    let memory = match args.next() {
        Some(mb) => mb.parse::<usize>()? * 1024 * 1024,
        None => openchuck_app::stockplay::DEFAULT_PLAYBACK_MEMORY,
    };
    let with_generation = args.next().is_some_and(|a| a == "on");
    let jumps: usize = match args.next() {
        Some(n) => n.parse()?,
        None => 200,
    };
    // Only the carving test piece needs a folder, made here and removed on
    // the way out (an opened project is never touched).
    let mut owned = None;
    let mut app = if input == "carving" {
        // A folder of its own: `create_dir` fails if the name is taken, so
        // one this run did not make is never written to or removed, and a
        // folder a killed run left behind only moves this run on to the
        // next name.
        let temporary = (0..100_u32)
            .find_map(|attempt| {
                let name = format!("seek-times-{}-{attempt}", std::process::id());
                let folder = std::env::temp_dir().join(name);
                match std::fs::create_dir(&folder) {
                    Ok(()) => Some(Ok(folder)),
                    Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => None,
                    Err(e) => Some(Err(e)),
                }
            })
            .ok_or("no free name for the temporary folder")??;
        let temporary = &owned.insert(OwnedFolder(temporary)).0;
        let part = CarvedRelief::STANDARD;
        let spacing = 0.1;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let mesh = part.mesh(
            (part.length / spacing).round() as u32 + 1,
            (std::f64::consts::TAU * part.radius / spacing).round() as u32,
        );
        let stl = temporary.join("carving.stl");
        write_stl(&mesh, &stl)?;
        carving_project(&stl, &temporary.join("project"), threads)?
    } else {
        let mut app = Application::open(&PathBuf::from(&input), threads)?;
        add_operations(&mut app)?;
        app
    };
    if with_generation {
        app.set_playback_with_generation(Some(memory));
    }
    println!(
        "{input}: threads {threads:?}, cell {} mm, memory {} MB, with generation {}",
        app.project().simulation().cell.0,
        memory / (1024 * 1024),
        if with_generation { "on" } else { "off" }
    );

    let started = Instant::now();
    let run = Arc::new(app.simulate()?);
    println!(
        "generate and simulate: {:.1} s",
        started.elapsed().as_secs_f64()
    );
    let timeline = Arc::new(Timeline::new(app.project(), Arc::clone(&run))?);
    let started = Instant::now();
    let playback = Arc::new(
        app.start_stock_playback(Arc::clone(&timeline), memory)
            .wait()?,
    );
    println!(
        "prepare playback: {:.1} s{}, {} checkpoints holding {:.0} MB, {} moves, peak {:.0} MB",
        started.elapsed().as_secs_f64(),
        if playback.from_the_run() {
            " (from the run)"
        } else {
            ""
        },
        playback.checkpoints(),
        playback.checkpoint_bytes() as f64 / 1e6,
        timeline.move_count(),
        peak_mb()
    );

    let (cancel, progress) = (CancelToken::new(), NoProgress);
    let context = JobContext::new(&cancel, &progress);
    let n = timeline.move_count();
    // Each jump to a different move: two to the same move would replay the
    // second from the stock the first kept.
    let mut targets: Vec<usize> = (0..jumps).map(|k| n * k / jumps).collect();
    targets.dedup();
    if n == 0 {
        println!("no moves to jump to");
        return Ok(());
    }
    if targets.is_empty() {
        // JUMPS was 0: nothing to time.
        println!("0 jumps");
        return Ok(());
    }
    // Where in its move each jump lands: half-way by default, as a drag of
    // the position bar does; SEEK_FRACTION=0 times the whole moves alone.
    let fraction: f64 = std::env::var("SEEK_FRACTION")
        .ok()
        .and_then(|f| f.parse().ok())
        .unwrap_or(0.5);
    let mut times = Vec::with_capacity(targets.len());
    let mut slowest = Vec::with_capacity(targets.len());
    for &done in targets.iter().rev() {
        let cursor = Cursor { done, fraction };
        let started = Instant::now();
        drop(playback.stock_at(cursor, &context)?);
        let took = started.elapsed().as_secs_f64();
        times.push(took);
        slowest.push((took, cursor.done));
    }
    slowest.sort_by(|a, b| b.0.total_cmp(&a.0));
    if std::env::var_os("SEEK_SLOWEST").is_some() {
        for (took, done) in slowest.iter().take(8) {
            println!("  slow jump: move {done}, {took:.3} s");
        }
    }
    times.sort_by(f64::total_cmp);
    let at = |q: f64| {
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            clippy::cast_precision_loss
        )]
        let i = ((times.len() as f64 - 1.0) * q).round() as usize;
        times.get(i).copied().unwrap_or(f64::NAN)
    };
    #[allow(clippy::cast_precision_loss)]
    let mean = times.iter().sum::<f64>() / times.len().max(1) as f64;
    println!(
        "{} jumps: median {:.3} s, mean {mean:.3} s, 90% {:.3} s, worst {:.3} s",
        times.len(),
        at(0.5),
        at(0.9),
        at(1.0)
    );
    drop(owned);
    Ok(())
}
