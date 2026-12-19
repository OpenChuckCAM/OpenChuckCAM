// SPDX-License-Identifier: AGPL-3.0-or-later
//
// Evidence helper of decision 0699 (Verification of WF-3, text only), not built by the
// workspace: it saves the baluster's finial ball as the set `Finial ball` (the region
// picked by angle within 30 degrees that has 1,104 triangles, as the guide's page
// picks it) and puts it in a role of the operation `Finish`. It was run as an example
// of `openchuck-app` (copy it to `crates/openchuck-app/examples/` to build it).
// Usage: PROJECT machine|avoid
#![allow(clippy::print_stdout, clippy::print_stderr)]
use openchuck_app::{Application, RegionRequest, SelectionRole, Threads};
use std::collections::BTreeSet;
use std::path::PathBuf;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let mut app = Application::open(&PathBuf::from(&a[0]), Threads::All)?;
    let role = if a[1] == "avoid" { SelectionRole::Avoid } else { SelectionRole::Machine };
    let model = app.project().models().first().ok_or("no model")?.id;
    let mut seen: BTreeSet<u32> = BTreeSet::new();
    let mut found = None;
    let mut seed = 0u32;
    while found.is_none() {
        if !seen.contains(&seed) {
            let request = RegionRequest::FloodFillByAngle { seeds: vec![seed], max_edge_angle: 30.0 };
            let region: BTreeSet<u32> = app.select_region(model, &request)?.into_iter().collect();
            println!("seed {seed}: {} triangles", region.len());
            if region.len() == 1104 {
                found = Some(region);
            } else {
                seen.extend(region);
            }
        }
        seed += 1;
    }
    let set = app.save_selection("Finial ball", model, found.ok_or("not found")?)?;
    let finish = app.project().operations().iter().find(|o| o.name == "Finish").ok_or("no Finish")?.id;
    app.set_operation_selection(finish, role, set, true)?;
    app.save()?;
    Ok(())
}
