// SPDX-License-Identifier: AGPL-3.0-or-later
//! The fuzz workspace's dependencies follow the product's (issue #876).
//!
//! `fuzz/` is a separate workspace (cargo-fuzz needs nightly), with its own
//! `Cargo.toml` and `Cargo.lock`. So that the fuzz targets run on the
//! dependencies the product ships with, [`check`] (run by `cargo xtask
//! records`) finds:
//!
//! 1. a registry crate in `fuzz/Cargo.lock` at a version `Cargo.lock` does not
//!    hold (crates only the fuzz workspace uses, such as `libfuzzer-sys` and
//!    `arbitrary`, are skipped);
//! 2. a project crate (`openchuck-*`, but not `openchuck-fuzz` itself) in
//!    `fuzz/Cargo.lock` at another version than the workspace's;
//! 3. an exact pin (`=x.y.z`) in `fuzz/Cargo.toml` that differs from the same
//!    crate's pin in `[workspace.dependencies]`.
//!
//! [`refresh`] (`cargo xtask fuzz-lock`) makes the fuzz lock agree: it updates
//! the fuzz workspace's own crates, then moves each drifted crate, one at a
//! time, to the product's version with `cargo update --precise`, reading the
//! lock again after each, and ends with the check.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};
use toml::Value;

use crate::Findings;

/// What to run to make the fuzz lock agree.
const FIX: &str = "run `cargo xtask fuzz-lock`";

/// The fuzz workspace's own package, which the main workspace does not have.
const FUZZ_PACKAGE: &str = "openchuck-fuzz";

/// The crates of a lock file, by name, with every version it holds.
pub fn lock_versions(text: &str) -> Result<BTreeMap<String, Vec<String>>> {
    let lock: toml::Table = toml::from_str(text).context("cannot parse a Cargo.lock")?;
    let mut versions: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for package in lock
        .get("package")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
    {
        if let (Some(name), Some(version)) = (
            package.get("name").and_then(Value::as_str),
            package.get("version").and_then(Value::as_str),
        ) {
            versions
                .entry(name.to_owned())
                .or_default()
                .push(version.to_owned());
        }
    }
    Ok(versions)
}

/// A crate of the fuzz lock that the main lock holds at other versions: its
/// name, its version in the fuzz lock and the main lock's versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drift {
    /// The crate.
    pub name: String,
    /// Its version in `fuzz/Cargo.lock`.
    pub fuzz: String,
    /// The versions `Cargo.lock` holds.
    pub main: Vec<String>,
}

/// Checks 1 and 2: the registry crates the fuzz lock shares with the main
/// lock are at versions the main lock holds, and the project crates at
/// `workspace_version`. Returns the findings and the drifted registry crates.
pub fn check_locks(
    main: &str,
    fuzz: &str,
    workspace_version: &str,
) -> Result<(Findings, Vec<Drift>)> {
    let main = lock_versions(main)?;
    let mut findings = Findings::new();
    let mut drifted = Vec::new();
    for (name, versions) in lock_versions(fuzz)? {
        for version in &versions {
            if name.starts_with("openchuck-") {
                if name != FUZZ_PACKAGE && version != workspace_version {
                    findings.push(format!(
                        "fuzz/Cargo.lock: {name} is at {version}, not the workspace version \
                         {workspace_version}; {FIX}"
                    ));
                }
                continue;
            }
            let Some(known) = main.get(&name) else {
                // Only the fuzz workspace uses it (libfuzzer-sys, arbitrary).
                continue;
            };
            if !known.contains(version) {
                findings.push(format!(
                    "fuzz/Cargo.lock: {name} {version} is not a version Cargo.lock has ({}); {FIX}",
                    known.join(", ")
                ));
                drifted.push(Drift {
                    name: name.clone(),
                    fuzz: version.clone(),
                    main: known.clone(),
                });
            }
        }
    }
    Ok((findings, drifted))
}

/// Check 3: every exact pin of the fuzz manifest equals the workspace's pin of
/// the same crate.
pub fn check_pins(workspace: &toml::Table, fuzz: &toml::Table) -> Findings {
    let exact = |value: &Value| {
        let text = match value {
            Value::String(v) => Some(v.as_str()),
            Value::Table(t) => t.get("version").and_then(Value::as_str),
            _ => None,
        };
        text.and_then(|v| v.strip_prefix('='))
            .map(ToOwned::to_owned)
    };
    let mut findings = Findings::new();
    for table in ["dependencies", "dev-dependencies", "build-dependencies"] {
        for (name, value) in fuzz
            .get(table)
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
        {
            let (Some(pin), Some(product)) = (exact(value), workspace.get(name).and_then(exact))
            else {
                continue;
            };
            if pin != product {
                findings.push(format!(
                    "fuzz/Cargo.toml: {name} is pinned to {pin} but [workspace.dependencies] pins \
                     {product}; pin the same version in both, then {FIX}"
                ));
            }
        }
    }
    findings
}

/// The repository's files the checks read.
struct Files {
    main_lock: String,
    fuzz_lock: String,
    workspace: toml::Table,
    fuzz: toml::Table,
    version: String,
}

fn read(root: &Path) -> Result<Files> {
    let text = |name: &str| {
        std::fs::read_to_string(root.join(name)).with_context(|| format!("cannot read {name}"))
    };
    let manifest: toml::Table =
        toml::from_str(&text("Cargo.toml")?).context("cannot parse Cargo.toml")?;
    let workspace = manifest.get("workspace").and_then(Value::as_table);
    let deps = workspace
        .and_then(|w| w.get("dependencies"))
        .and_then(Value::as_table)
        .cloned()
        .context("Cargo.toml has no [workspace.dependencies]")?;
    let version = workspace
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(Value::as_str)
        .context("Cargo.toml has no [workspace.package] version")?
        .to_owned();
    Ok(Files {
        main_lock: text("Cargo.lock")?,
        fuzz_lock: text("fuzz/Cargo.lock")?,
        workspace: deps,
        fuzz: toml::from_str(&text("fuzz/Cargo.toml")?).context("cannot parse fuzz/Cargo.toml")?,
        version,
    })
}

/// All three checks on the repository at `root`; nothing when it has no fuzz
/// workspace.
pub fn check(root: &Path) -> Result<Findings> {
    if !root.join("fuzz/Cargo.toml").is_file() {
        return Ok(Findings::new());
    }
    let files = read(root)?;
    let (mut findings, _) = check_locks(&files.main_lock, &files.fuzz_lock, &files.version)?;
    findings.extend(check_pins(&files.workspace, &files.fuzz));
    Ok(findings)
}

/// Runs `cargo` in the fuzz workspace with `args`.
fn cargo_in_fuzz(root: &Path, args: &[&str]) -> Result<()> {
    let status = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()))
        .args(args)
        .arg("--manifest-path")
        .arg(root.join("fuzz/Cargo.toml"))
        .status()
        .context("cannot run cargo")?;
    if !status.success() {
        bail!("cargo {} failed", args.join(" "));
    }
    Ok(())
}

/// `cargo xtask fuzz-lock`: makes `fuzz/Cargo.lock` agree with the product,
/// then checks it.
pub fn refresh(root: &Path) -> Result<Findings> {
    cargo_in_fuzz(root, &["update", "--workspace"])?;
    // One crate at a time: moving one can move another, so the lock is read
    // again after each. A crate the product holds at several versions is left
    // to the check, which names it.
    for _ in 0..200 {
        let files = read(root)?;
        let (_, drifted) = check_locks(&files.main_lock, &files.fuzz_lock, &files.version)?;
        let Some((next, to)) = drifted.iter().find_map(|d| match d.main.as_slice() {
            [only] => Some((d, only)),
            _ => None,
        }) else {
            break;
        };
        let spec = format!("{}@{}", next.name, next.fuzz);
        println!("fuzz-lock: {} {} -> {to}", next.name, next.fuzz);
        cargo_in_fuzz(root, &["update", "-p", &spec, "--precise", to])?;
    }
    check(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: &str = "version = 4\n\n[[package]]\nname = \"cc\"\nversion = \"1.11.3\"\n\n\
        [[package]]\nname = \"log\"\nversion = \"0.4.35\"\n\n\
        [[package]]\nname = \"openchuck-types\"\nversion = \"0.79.0\"\n";

    fn fuzz_lock(entries: &[(&str, &str)]) -> String {
        let mut text = "version = 4\n".to_owned();
        for (name, version) in entries {
            text.push_str(&format!(
                "\n[[package]]\nname = \"{name}\"\nversion = \"{version}\"\n"
            ));
        }
        text
    }

    #[test]
    fn req_nfr_14_a_fuzz_lock_on_the_product_versions_passes() {
        let fuzz = fuzz_lock(&[
            ("cc", "1.11.3"),
            ("libfuzzer-sys", "0.4.13"),
            ("arbitrary", "1.5.0"),
            ("openchuck-types", "0.79.0"),
            ("openchuck-fuzz", "0.1.0"),
        ]);
        let (findings, drifted) = check_locks(MAIN, &fuzz, "0.79.0").unwrap();
        assert!(findings.is_empty() && drifted.is_empty(), "{findings:?}");
    }

    #[test]
    fn req_nfr_14_a_registry_crate_behind_the_product_is_found_with_its_fix() {
        let fuzz = fuzz_lock(&[("cc", "1.7.0"), ("log", "0.4.35")]);
        let (findings, drifted) = check_locks(MAIN, &fuzz, "0.79.0").unwrap();
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(
            findings[0].contains("cc 1.7.0") && findings[0].contains("1.11.3"),
            "{findings:?}"
        );
        assert!(
            findings[0].contains("cargo xtask fuzz-lock"),
            "{findings:?}"
        );
        assert_eq!(
            drifted,
            vec![Drift {
                name: "cc".into(),
                fuzz: "1.7.0".into(),
                main: vec!["1.11.3".into()],
            }]
        );
    }

    #[test]
    fn req_nfr_14_a_project_crate_at_an_old_version_is_found() {
        let fuzz = fuzz_lock(&[("openchuck-types", "0.49.0"), ("openchuck-fuzz", "0.1.0")]);
        let (findings, drifted) = check_locks(MAIN, &fuzz, "0.79.0").unwrap();
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(
            findings[0].contains("openchuck-types is at 0.49.0") && findings[0].contains("0.79.0"),
            "{findings:?}"
        );
        assert!(drifted.is_empty());
    }

    #[test]
    fn req_nfr_14_a_fuzz_pin_unlike_the_workspace_pin_is_found() {
        let workspace: toml::Table = toml::from_str(
            "toml = \"=1.2.2\"\nserde_json = { version = \"=1.0.154\" }\nrayon = \"=1.11.0\"\n",
        )
        .unwrap();
        let fuzz: toml::Table = toml::from_str(
            "[dependencies]\ntoml = \"=1.1.8\"\nserde_json = { version = \"=1.0.154\", features = [\"float_roundtrip\"] }\n\
             libfuzzer-sys = \"=0.4.13\"\nopenchuck-types = { path = \"../crates/openchuck-types\" }\n",
        )
        .unwrap();
        let findings = check_pins(&workspace, &fuzz);
        assert_eq!(findings.len(), 1, "{findings:?}");
        assert!(
            findings[0].contains("toml is pinned to 1.1.8") && findings[0].contains("1.2.2"),
            "{findings:?}"
        );
    }

    #[test]
    fn req_nfr_07_a_lock_file_that_is_not_toml_is_an_error() {
        assert!(check_locks(MAIN, "not = [toml", "0.79.0").is_err());
        assert!(check_locks("not = [toml", MAIN, "0.79.0").is_err());
    }

    #[test]
    fn req_nfr_14_the_repository_fuzz_lock_agrees_with_the_product() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let findings = check(&root).unwrap();
        assert!(findings.is_empty(), "{findings:#?}");
    }
}
