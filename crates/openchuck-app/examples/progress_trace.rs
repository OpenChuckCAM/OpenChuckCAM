// SPDX-License-Identifier: AGPL-3.0-or-later
//! Records how the progress figure and the time-left estimate move against
//! the clock while a project generates (UI-09; decision record 0751 steps 3
//! and 4, OI-890): the measurement behind the progress shares' weights, and
//! the owner's check on the reference laptop.
//!
//! ```text
//! cargo run --release -p openchuck-app --example progress_trace -- PROJECT|PART.stl [THREADS] [--simulate] [--csv FILE]
//! ```
//!
//! The run is the Generate command's (with the stock simulation when the
//! project runs it, or with `--simulate`), polled every 100 ms as the status
//! bar is. It prints, every second, the time, the figure, the estimate and
//! the operation worked on, then a summary: the longest time the figure stood
//! still, how far it strayed from a straight line in time, when the estimate
//! first showed, and how far the estimate was from the time really left.
//! Given an STL file it builds the carving project of `sim_times` around it.
//! Only times, percentages and operation names are printed, never geometry.

#![allow(clippy::print_stdout, clippy::print_stderr, clippy::unwrap_used)]

use std::io::Write;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use openchuck_app::{Application, JobLog, Threads};

#[path = "support/carving.rs"]
#[allow(dead_code)]
mod carving;

/// One poll: seconds into the run, the figure (0 to 1), the estimate
/// (seconds), and the operation worked on.
struct Sample {
    at: f64,
    fraction: f64,
    left: Option<f64>,
    activity: String,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut input = None;
    let mut threads = Threads::All;
    let mut simulate = false;
    let mut csv = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--simulate" => simulate = true,
            "--csv" => csv = Some(PathBuf::from(args.next().ok_or("--csv needs a file")?)),
            _ if input.is_none() => input = Some(PathBuf::from(arg)),
            n => threads = Threads::Exactly(n.parse()?),
        }
    }
    let usage = "usage: progress_trace PROJECT|PART.stl [THREADS] [--simulate] [--csv FILE]";
    let input = input.ok_or(usage)?;
    let temporary = std::env::temp_dir().join(format!("progress-trace-{}", std::process::id()));
    let app = if input
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("stl"))
    {
        carving::carving_project(&input, &temporary, threads)?
    } else {
        Application::open(&input, threads)?
    };
    let simulate = simulate || app.simulates();
    println!("project:  {}", input.display());
    println!("threads:  {threads:?}, simulate: {simulate}");
    let started = Instant::now();
    let job = if simulate {
        app.start_simulate()
    } else {
        app.start_regenerate()
    };
    let mut log = JobLog::default();
    let mut samples = Vec::new();
    let mut printed = -1.0;
    let result = loop {
        log.update(app.drain_events());
        let at = started.elapsed().as_secs_f64();
        let fraction = log
            .get(job.id())
            .and_then(openchuck_app::JobEntry::fraction)
            .map_or(0.0, f64::from);
        let left = log.time_left(job.id()).map(|d| d.as_secs_f64());
        let activity = app.pipeline_activity().unwrap_or_default();
        if at - printed >= 1.0 {
            println!(
                "{at:7.1} s  {:5.1} %  {:>22}  {activity}",
                fraction * 100.0,
                log.time_left_text(job.id()).unwrap_or_default(),
            );
            printed = at;
        }
        samples.push(Sample {
            at,
            fraction,
            left,
            activity,
        });
        if let Some(result) = job.try_result() {
            break result;
        }
        std::thread::sleep(Duration::from_millis(100));
    };
    let total = started.elapsed().as_secs_f64();
    let run = result?;
    println!(
        "done:     {total:.1} s, {} toolpath groups",
        run.toolpath.groups.len()
    );
    summary(&samples, total);
    if let Some(path) = csv {
        let mut file = std::fs::File::create(&path)?;
        writeln!(file, "seconds,fraction,left_estimate,left_actual,activity")?;
        for s in &samples {
            writeln!(
                file,
                "{:.2},{:.4},{},{:.2},\"{}\"",
                s.at,
                s.fraction,
                s.left.map_or(String::new(), |l| format!("{l:.2}")),
                total - s.at,
                s.activity.replace('"', "'")
            )?;
        }
        println!("csv:      {}", path.display());
    }
    let _ = std::fs::remove_dir_all(&temporary);
    Ok(())
}

/// The figures the owner reads: the longest stand-still of the figure, its
/// largest distance from a straight line in time, and the estimate's error.
fn summary(samples: &[Sample], total: f64) {
    // The longest time the figure did not move, and where it stood.
    let mut still = (0.0, 0.0, 0.0);
    let mut since = (0.0, 0.0);
    for s in samples {
        if s.fraction > since.1 {
            since = (s.at, s.fraction);
        } else if s.at - since.0 > still.0 {
            still = (s.at - since.0, since.0, since.1);
        }
    }
    println!(
        "still:    longest {:.1} s ({:.0} % of the run), from {:.1} s at {:.1} %",
        still.0,
        100.0 * still.0 / total.max(1e-9),
        still.1,
        still.2 * 100.0
    );
    // How far the figure strays from the share of the time gone.
    let (ahead, behind) = samples.iter().fold((0.0_f64, 0.0_f64), |(a, b), s| {
        let line = s.at / total.max(1e-9);
        (a.max(s.fraction - line), b.max(line - s.fraction))
    });
    println!(
        "straight: at most {:.0} points ahead of the time gone, {:.0} behind",
        ahead * 100.0,
        behind * 100.0
    );
    // When the estimate first showed, and how far off it was: the error
    // relative to the time really left, over the samples that had one while
    // at least a tenth of the run was left (near the end a second's error is
    // a large share), and how often its words were the words the time really
    // left would give.
    let shown: Vec<&Sample> = samples.iter().filter(|s| s.left.is_some()).collect();
    let Some(first) = shown.first() else {
        println!("estimate: never shown (the run ended within the warm-up)");
        return;
    };
    let errors: Vec<f64> = shown
        .iter()
        .filter(|s| total - s.at >= total / 10.0)
        .map(|s| (s.left.unwrap() - (total - s.at)) / (total - s.at))
        .collect();
    #[allow(clippy::cast_precision_loss)]
    let mean = errors.iter().map(|e| e.abs()).fold(0.0, |a, e| a + e) / errors.len().max(1) as f64;
    let low = errors.iter().copied().fold(0.0_f64, f64::min);
    let high = errors.iter().copied().fold(0.0_f64, f64::max);
    let words = |seconds: f64| openchuck_app::time_left_text(Duration::from_secs_f64(seconds));
    let same = shown
        .iter()
        .filter(|s| words(s.left.unwrap()) == words(total - s.at))
        .count();
    println!(
        "estimate: first shown at {:.1} s; in {} polls while a tenth of the run or more was \
         left, off by {:.0} % on average, from {:.0} % (too short) to {:+.0} % (too long) of \
         the time really left; its words were right in {} of {} polls",
        first.at,
        errors.len(),
        mean * 100.0,
        low * 100.0,
        high * 100.0,
        same,
        shown.len()
    );
}
