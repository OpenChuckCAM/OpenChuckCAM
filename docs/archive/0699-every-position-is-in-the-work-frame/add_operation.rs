// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Evidence helper of decision 0699 (Verification of WF-3, text only), not built by the
// workspace: it adds an operation as the program's New operation does, so that it
// gets today's defaults. It was run as an example of `openchuck-app`
// (copy it to `crates/openchuck-app/examples/` to build it).
// Usage: PROJECT NAME STRATEGY TOOL [key=value ...]; STRATEGY `?` lists the names.
#![allow(clippy::print_stdout, clippy::print_stderr)]
use openchuck_app::{Application, Threads};
use std::path::PathBuf;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (project, name, strategy, tool) = (PathBuf::from(&a[0]), &a[1], &a[2], &a[3]);
    let mut app = Application::open(&project, Threads::All)?;
    if strategy == "?" {
        for c in app.strategy_choices() { println!("{} = {}", c.name, c.label); }
        return Ok(());
    }
    let setup = app.project().setups().first().ok_or("no setup")?.id;
    let tool = app.project().tools().iter().find(|t| &t.name == tool).map(|t| t.id);
    if tool.is_none() { eprintln!("tool not found: no tool"); }
    let id = app.add_operation(name, strategy, setup, tool)?;
    for kv in a.iter().skip(4) {
        let (k, v) = kv.split_once('=').ok_or("k=v")?;
        let value = if v == "true" || v == "false" {
            openchuck_project::ParameterValue::Flag(v == "true")
        } else if let Ok(n) = v.parse::<f64>() {
            openchuck_project::ParameterValue::Number(n)
        } else {
            openchuck_project::ParameterValue::Text(v.to_owned())
        };
        app.set_parameter(id, k, Some(value))?;
    }
    app.save()?;
    println!("added {name}");
    Ok(())
}
