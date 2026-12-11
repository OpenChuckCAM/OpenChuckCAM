// SPDX-License-Identifier: AGPL-3.0-or-later
//! Brings the example and reference projects forward to this build (PRJ-04,
//! SET-01, TL-07; issue #842). Run it through `cargo xtask examples-resave`,
//! which names the folders and the exceptions.
//!
//! ```text
//! cargo run -p openchuck-cli --example migrate_examples -- [--skip FOLDER ...] FOLDER ...
//! ```
//!
//! Each `FOLDER` is a project. It is opened and saved with this build, which
//! runs the project migrations and writes the current schema (what
//! `openchuck-cli resave` does), and each of its tool snapshots that differs
//! from the program's own default tool library is replaced by the library's
//! tool, keeping the project's tool number and offsets (`openchuck-cli tool
//! --update`). A project whose machine copy is the Makera Z1 but differs
//! from the built-in profile takes the built-in profile's values, keeping the
//! ID it records (`openchuck-cli machine --profile makera-z1`). A folder named by `--skip` is left alone. Every tool changed is
//! listed, with the fields that differed, so the change can be reviewed: the
//! values an example states are never changed silently.

// An example reports its errors on the terminal and exits.
#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use anyhow::{Context, Result};
use openchuck_app::project::Item;
use openchuck_app::setup::{MAKERA_Z1, builtin};
use openchuck_app::tools::{SnapshotStatus, ToolLibrary, compare_snapshot};
use openchuck_app::{Application, Command, Threads};

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e:#}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    let mut skip = Vec::new();
    let mut folders = Vec::new();
    let mut args = std::env::args_os().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--skip" {
            skip.push(PathBuf::from(args.next().context("--skip needs a folder")?));
        } else {
            folders.push(PathBuf::from(arg));
        }
    }
    anyhow::ensure!(
        !folders.is_empty(),
        "usage: migrate_examples [--skip FOLDER ...] FOLDER ..."
    );
    let library_dir =
        std::env::temp_dir().join(format!("openchuck-migrate-{}", std::process::id()));
    // A directory left by an interrupted run (or an earlier process with the same id) would keep
    // its old tools, so start from an empty one.
    std::fs::remove_dir_all(&library_dir).ok();
    let mut library = ToolLibrary::open(&library_dir)?;
    library.install_defaults()?;
    let result = folders
        .iter()
        .filter(|f| !skip.contains(f))
        .try_for_each(|folder| migrate(folder, &library));
    std::fs::remove_dir_all(&library_dir).ok();
    result
}

fn migrate(folder: &Path, library: &ToolLibrary) -> Result<()> {
    let mut app = Application::open(folder, Threads::Exactly(1))
        .with_context(|| format!("{}: cannot open", folder.display()))?;
    let z1 = builtin(MAKERA_Z1).context("no built-in Z1")??;
    if let Some(copy) = app
        .project()
        .machine()
        .filter(|m| m.name == z1.name && **m != z1)
    {
        let shown = |p: &openchuck_app::setup::MachineProfile| format!("{p:#?}");
        let (before, after) = (shown(copy), shown(&z1));
        let changed = changed_fields(&before, &after);
        println!(
            "{}: machine copy taken from the built-in {}; now: {}",
            folder.display(),
            z1.name,
            changed.join(" ")
        );
        let id = app.project().machine_id().map(str::to_owned);
        app.execute(Command::SetMachineFrom {
            machine: Some(Box::new(z1.clone())),
            id,
        })?;
    }
    for snapshot in app.project().tools().to_vec() {
        let SnapshotStatus::Differs(fields) = compare_snapshot(&snapshot, library) else {
            continue;
        };
        let entry = library
            .get(snapshot.id)
            .context("the library tool is missing")?;
        let mut updated = entry.snapshot(snapshot.controller);
        updated.order = snapshot.order.clone();
        println!(
            "{}: tool \"{}\" taken from the library: {}",
            folder.display(),
            snapshot.name,
            fields.join(", ")
        );
        app.execute(Command::Replace(Item::Tool(updated)))?;
    }
    app.save()?;
    println!("{}: saved", folder.display());
    Ok(())
}

/// The fields of `after` (a `{:#?}` listing) whose value is not the one the same field has in
/// `before`: a value that moved to another field counts as changed, because each line is
/// compared under the path of the field it belongs to.
fn changed_fields(before: &str, after: &str) -> Vec<String> {
    fn keyed(text: &str) -> Vec<(String, String)> {
        let mut stack: Vec<String> = Vec::new();
        let mut out = Vec::new();
        for line in text.lines() {
            let depth = line.len() - line.trim_start().len();
            stack.truncate(depth / 4);
            let body = line.trim();
            if body.starts_with('}') || body.starts_with(']') || body.starts_with(')') {
                continue;
            }
            let name = body.split(':').next().unwrap_or(body).to_owned();
            if body.ends_with('{') || body.ends_with('[') || body.ends_with('(') {
                stack.push(name);
            } else {
                out.push((format!("{}/{name}", stack.join("/")), body.to_owned()));
            }
        }
        out
    }
    let old = keyed(before);
    keyed(after)
        .into_iter()
        .filter(|entry| !old.contains(entry))
        .map(|(_, line)| line)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::changed_fields;

    /// Issue #842: a value that already appears in another field is still a change.
    #[test]
    fn req_prj_04_a_value_moved_between_fields_is_listed() {
        let before = "M {\n    spindle_to_axis: 72.0,\n    recommended_min_safe_z: 72.0,\n    min_clearance_radius: 45.0,\n}";
        let after = "M {\n    spindle_to_axis: 72.0,\n    recommended_min_safe_z: 45.0,\n    min_clearance_radius: 45.0,\n}";
        assert_eq!(
            changed_fields(before, after),
            ["recommended_min_safe_z: 45.0,"]
        );
        assert!(changed_fields(after, after).is_empty());
    }

    #[test]
    fn req_prj_04_a_field_added_under_a_section_is_listed() {
        let before = "M {\n    a: {\n        x: 1,\n    },\n}";
        let after = "M {\n    a: {\n        x: 1,\n        y: 1,\n    },\n}";
        assert_eq!(changed_fields(before, after), ["y: 1,"]);
    }
}
