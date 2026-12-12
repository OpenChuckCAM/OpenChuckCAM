// SPDX-License-Identifier: AGPL-3.0-or-later
//! Licence checks (NFR-10, architecture section 12): every source file
//! carries the project's SPDX identifier near its top, and every crate's
//! `license` field names the project licence.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};

use crate::Findings;

/// The project licence, as an SPDX expression.
pub const PROJECT_LICENCE: &str = "AGPL-3.0-or-later";

/// File extensions that must carry an SPDX header.
const CHECKED_EXTENSIONS: &[&str] = &["rs", "toml", "yml", "yaml"];

/// Directories never scanned.
const SKIPPED_DIRS: &[&str] = &[
    ".git",
    "target",
    "docs",
    "LICENSES",
    "testdata",
    "corpus",
    "artifacts",
];

/// Lines from the top of a file within which the header must appear.
const HEADER_LINES: usize = 5;

/// True when `text` carries the project's SPDX identifier in its first lines.
pub fn has_header(text: &str) -> bool {
    let wanted = format!("SPDX-License-Identifier: {PROJECT_LICENCE}");
    text.lines()
        .take(HEADER_LINES)
        .any(|line| line.contains(&wanted))
}

fn collect(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))? {
        let path = entry?.path();
        let name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if path.is_dir() {
            if !SKIPPED_DIRS.contains(&name) {
                collect(&path, out)?;
            }
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| CHECKED_EXTENSIONS.contains(&e))
            && name != "Cargo.lock"
        {
            out.push(path);
        }
    }
    Ok(())
}

/// Checks headers under `root` and the licence field of every workspace crate.
pub fn check(root: &Path) -> Result<Findings> {
    let mut files = Vec::new();
    collect(root, &mut files)?;
    files.sort();
    let mut findings = Findings::new();
    for file in files {
        let text = std::fs::read_to_string(&file)
            .with_context(|| format!("cannot read {}", file.display()))?;
        if !has_header(&text) {
            let shown = file.strip_prefix(root).unwrap_or(&file);
            findings.push(format!(
                "{} has no `SPDX-License-Identifier: {PROJECT_LICENCE}` in its first {HEADER_LINES} lines",
                shown.display()
            ));
        }
    }
    let metadata = cargo_metadata::MetadataCommand::new()
        .manifest_path(root.join("Cargo.toml"))
        .no_deps()
        .exec()
        .context("cannot run cargo metadata")?;
    for package in metadata.workspace_packages() {
        if package.license.as_deref() != Some(PROJECT_LICENCE) {
            findings.push(format!(
                "{} has licence {:?}; every crate is {PROJECT_LICENCE} (NFR-10)",
                package.name, package.license
            ));
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_nfr_10_missing_spdx_header_is_found() {
        assert!(has_header(
            "// SPDX-License-Identifier: AGPL-3.0-or-later\nfn main() {}\n"
        ));
        assert!(has_header(
            "#!/bin/sh\n# SPDX-License-Identifier: AGPL-3.0-or-later\n"
        ));
        assert!(!has_header("fn main() {}\n"));
        assert!(!has_header("// SPDX-License-Identifier: MIT\n"));
        assert!(!has_header(
            "\n\n\n\n\n// SPDX-License-Identifier: AGPL-3.0-or-later\n"
        ));
    }

    #[test]
    fn req_nfr_10_headerless_yaml_under_github_is_collected() {
        let root = std::env::temp_dir().join(format!("licences-collect-{}", std::process::id()));
        let github = root.join(".github");
        std::fs::create_dir_all(&github).unwrap();
        std::fs::write(github.join("FUNDING.yml"), "buy_me_a_coffee: x\n").unwrap();
        let mut files = Vec::new();
        collect(&root, &mut files).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(files.len(), 1);
        let text = "buy_me_a_coffee: x\n";
        assert!(!has_header(text));
    }

    /// The scan covers every `.yml`, so a light CI run (no Rust, no register change) must run it
    /// too: its step has no path-filter condition and the aggregator treats it as always due.
    #[test]
    fn req_nfr_10_the_licences_check_runs_on_a_light_ci_run() {
        let ci = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/ci.yml"),
        )
        .unwrap()
        // A Windows checkout may use CRLF line endings.
        .replace("\r\n", "\n");
        let step = ci
            .split("      - name: SPDX headers and crate licences (NFR-10)\n")
            .nth(1)
            .and_then(|rest| rest.split("\n      - name:").next())
            .expect("the licences step is in ci.yml");
        assert!(step.contains("run: cargo xtask licences"));
        let condition = step
            .lines()
            .find(|l| l.trim_start().starts_with("if:"))
            .expect("the step has a condition")
            .trim();
        assert_eq!(condition, "if: always()", "no path filter may turn it off");
        assert!(
            ci.contains("check \"xtask licences\" true \"$LICENCES\""),
            "the aggregator must require the check on every run"
        );
    }
}
