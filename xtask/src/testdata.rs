// SPDX-License-Identifier: AGPL-3.0-or-later
//! The test-data size policy (work breakdown slice 0 item 10, decision record 0004):
//! no file in `testdata/` above 1 MiB (bar the listed exceptions, each with a reason and a 2 MiB bound) and no more than 20 MiB in total.
//! Larger models are generated procedurally or, if ever needed, go to Git LFS
//! or a separate repository (architecture section 13, open).
//!
//! It also keeps the example and reference projects at the current project schema (issue #842):
//! every project folder under `testdata/examples/` and `testdata/projects/` states
//! `schema = <SCHEMA>` of `openchuck-project`, unless it is listed with a reason in
//! [`EXCEPTIONS_FILE`] (a test of the migration itself). `cargo xtask examples-resave` brings
//! them all forward in one step.

use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use serde::Deserialize;

use crate::Findings;

/// Largest single file.
pub const MAX_FILE_BYTES: u64 = 1024 * 1024;
/// Largest total.
pub const MAX_TOTAL_BYTES: u64 = 20 * 1024 * 1024;

/// Largest size a listed exception may reach.
pub const MAX_EXCEPTION_BYTES: u64 = 2 * 1024 * 1024;
/// Files allowed above [`MAX_FILE_BYTES`], each with its reason. They count toward the total and
/// stay under [`MAX_EXCEPTION_BYTES`].
pub const SIZE_EXCEPTIONS: &[(&str, &str)] = &[(
    "testdata/golden/examples/baluster_makera-z1.nc",
    "the tutorial piece's whole program as exact text, compared on three platforms (decision 0719); a smaller or generated file would not check the shipped example",
)];

/// Applies the policy to a list of (path, size) pairs.
pub fn check_sizes(files: &[(String, u64)]) -> Findings {
    let mut findings = Findings::new();
    let mut total = 0u64;
    for (path, size) in files {
        total = total.saturating_add(*size);
        let slashed = path.replace('\\', "/");
        if SIZE_EXCEPTIONS.iter().any(|(p, _)| *p == slashed) {
            if *size > MAX_EXCEPTION_BYTES {
                findings.push(format!(
                    "{path} is {size} bytes; even a listed exception may not pass {MAX_EXCEPTION_BYTES}"
                ));
            }
        } else if *size > MAX_FILE_BYTES {
            findings.push(format!(
                "{path} is {size} bytes; the limit per file is {MAX_FILE_BYTES} (generate it procedurally instead)"
            ));
        }
    }
    if total > MAX_TOTAL_BYTES {
        findings.push(format!(
            "testdata/ holds {total} bytes; the limit is {MAX_TOTAL_BYTES}"
        ));
    }
    findings
}

fn walk(dir: &Path, root: &Path, out: &mut Vec<(String, u64)>) -> Result<()> {
    for entry in std::fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))? {
        let entry = entry?;
        let path = entry.path();
        if path.is_dir() {
            walk(&path, root, out)?;
        } else {
            let shown = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            out.push((shown, entry.metadata()?.len()));
        }
    }
    Ok(())
}

/// The folders whose projects must be at the current schema.
pub const PROJECT_ROOTS: &[&str] = &["testdata/examples", "testdata/projects"];
/// Projects that stay at an older schema on purpose, each with its reason.
pub const EXCEPTIONS_FILE: &str = "testdata/migration-exceptions.toml";
/// Where the current schema is declared.
const SCHEMA_SOURCE: &str = "crates/openchuck-project/src/file.rs";

/// One project allowed to stay at an older schema.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Exception {
    /// The project folder, relative to the workspace root.
    pub path: String,
    /// The schema it stays at.
    pub schema: i64,
    /// Why it must stay (never empty).
    pub reason: String,
}

#[derive(Debug, Default, Deserialize)]
struct ExceptionFile {
    #[serde(default)]
    project: Vec<Exception>,
}

/// Parses the exceptions file.
pub fn parse_exceptions(text: &str) -> Result<Vec<Exception>> {
    let file: ExceptionFile = toml::from_str(text).context("cannot parse the exceptions file")?;
    Ok(file.project)
}

/// The current project schema, read from the source text of `file.rs`.
pub fn current_schema(source: &str) -> Option<i64> {
    let rest = source.split("pub const SCHEMA: i64 = ").nth(1)?;
    rest.split(';').next()?.trim().parse().ok()
}

/// The schema a `project.toml` states on its first line.
pub fn project_schema(text: &str) -> Option<i64> {
    text.lines()
        .next()?
        .strip_prefix("schema = ")?
        .trim()
        .parse()
        .ok()
}

/// Compares each project's schema (path, schema) with the current one.
pub fn check_schemas(
    current: i64,
    projects: &[(String, i64)],
    exceptions: &[Exception],
) -> Findings {
    let mut findings = Findings::new();
    for e in exceptions {
        if e.reason.trim().is_empty() {
            findings.push(format!("{EXCEPTIONS_FILE}: {} has no reason", e.path));
        }
        match projects.iter().find(|(p, _)| *p == e.path) {
            None => findings.push(format!(
                "{EXCEPTIONS_FILE}: {} is not a project folder; remove the entry",
                e.path
            )),
            Some((_, schema)) if *schema != e.schema => findings.push(format!(
                "{EXCEPTIONS_FILE}: {} is listed at schema {} but is at {schema}; update the entry",
                e.path, e.schema
            )),
            Some((_, schema)) if *schema >= current => findings.push(format!(
                "{EXCEPTIONS_FILE}: {} is at the current schema {current}; remove the entry",
                e.path
            )),
            Some(_) => {}
        }
    }
    for (path, schema) in projects {
        let excepted = exceptions.iter().any(|e| e.path == *path);
        if *schema > current {
            findings.push(format!(
                "{path} is at schema {schema}, newer than the current {current}"
            ));
        } else if *schema < current && !excepted {
            findings.push(format!(
                "{path} is at schema {schema}, not the current {current}; run `cargo xtask examples-resave` \
                 (or list it in {EXCEPTIONS_FILE} with a reason)"
            ));
        }
    }
    findings
}

/// Every project folder (one holding a `project.toml`) under [`PROJECT_ROOTS`], as a path
/// relative to `root` with `/` separators, sorted.
pub fn project_folders(root: &Path) -> Result<Vec<PathBuf>> {
    fn visit(dir: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        if dir.join("project.toml").is_file() {
            out.push(dir.to_path_buf());
            return Ok(());
        }
        for entry in
            std::fs::read_dir(dir).with_context(|| format!("cannot read {}", dir.display()))?
        {
            let path = entry?.path();
            if path.is_dir() {
                visit(&path, out)?;
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    for base in PROJECT_ROOTS {
        visit(&root.join(base), &mut out)?;
    }
    out.sort();
    Ok(out)
}

fn schema_findings(root: &Path) -> Result<Findings> {
    let source = std::fs::read_to_string(root.join(SCHEMA_SOURCE))
        .with_context(|| format!("cannot read {SCHEMA_SOURCE}"))?;
    let current = current_schema(&source)
        .with_context(|| format!("no `pub const SCHEMA` in {SCHEMA_SOURCE}"))?;
    let exceptions = read_exceptions(root)?;
    let mut projects = Vec::new();
    let mut findings = Findings::new();
    for folder in project_folders(root)? {
        let shown = folder
            .strip_prefix(root)
            .unwrap_or(&folder)
            .to_string_lossy()
            .replace('\\', "/");
        let text = std::fs::read_to_string(folder.join("project.toml"))?;
        match project_schema(&text) {
            Some(schema) => projects.push((shown, schema)),
            None => findings.push(format!(
                "{shown}/project.toml does not start with `schema = N`"
            )),
        }
    }
    findings.extend(check_schemas(current, &projects, &exceptions));
    Ok(findings)
}

/// The exceptions file: a missing file lists none, any other read error is passed up so an
/// unreadable file never makes every project eligible for migration.
fn read_exceptions(root: &Path) -> Result<Vec<Exception>> {
    match std::fs::read_to_string(root.join(EXCEPTIONS_FILE)) {
        Ok(text) => parse_exceptions(&text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e).with_context(|| format!("cannot read {EXCEPTIONS_FILE}")),
    }
}

/// The arguments of the migration example: `--skip` each excepted folder, then every folder.
pub fn resave_arguments(folders: &[PathBuf], exceptions: &[Exception], root: &Path) -> Vec<String> {
    let mut args = Vec::new();
    for e in exceptions {
        args.push("--skip".to_owned());
        args.push(root.join(&e.path).display().to_string());
    }
    args.extend(folders.iter().map(|f| f.display().to_string()));
    args
}

/// `cargo xtask examples-resave`: runs the `migrate_examples` example of `openchuck-cli` on
/// every project folder, leaving the excepted ones alone.
pub fn resave_examples(root: &Path) -> Result<()> {
    let exceptions = read_exceptions(root)?;
    let folders = project_folders(root)?;
    let status = std::process::Command::new("cargo")
        .current_dir(root)
        .args([
            "run",
            "--quiet",
            "--locked",
            "-p",
            "openchuck-cli",
            "--example",
            "migrate_examples",
            "--",
        ])
        .args(resave_arguments(&folders, &exceptions, root))
        .status()
        .context("cannot run cargo")?;
    anyhow::ensure!(status.success(), "the migration example failed");
    Ok(())
}

/// Checks `testdata/` under `root`.
pub fn check(root: &Path) -> Result<Findings> {
    let mut files = Vec::new();
    walk(&root.join("testdata"), root, &mut files)?;
    files.sort();
    let mut findings = check_sizes(&files);
    findings.extend(schema_findings(root)?);
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn req_nfr_08_oversized_test_data_is_found() {
        assert!(check_sizes(&[("testdata/a.stl".to_owned(), 10)]).is_empty());
        assert_eq!(
            check_sizes(&[("testdata/big.stl".to_owned(), MAX_FILE_BYTES + 1)]).len(),
            1
        );
        let many: Vec<_> = (0..21)
            .map(|i| (format!("testdata/{i}"), MAX_FILE_BYTES))
            .collect();
        assert_eq!(check_sizes(&many).len(), 1);
    }

    #[test]
    fn req_nfr_08_a_listed_large_file_is_allowed_up_to_its_bound() {
        let path = SIZE_EXCEPTIONS[0].0.to_owned();
        assert!(check_sizes(&[(path.clone(), MAX_FILE_BYTES + 1)]).is_empty());
        assert_eq!(
            check_sizes(&[(path.clone(), MAX_EXCEPTION_BYTES + 1)]).len(),
            1
        );
        // The walk shows a Windows path with backslashes.
        let windows = path.replace('/', "\\");
        assert!(check_sizes(&[(windows, MAX_FILE_BYTES + 1)]).is_empty());
        assert_eq!(
            check_sizes(&[("testdata/other.nc".to_owned(), MAX_FILE_BYTES + 1)]).len(),
            1
        );
        assert!(
            SIZE_EXCEPTIONS
                .iter()
                .all(|(_, why)| !why.trim().is_empty())
        );
    }

    fn exception(path: &str, schema: i64, reason: &str) -> Exception {
        Exception {
            path: path.to_owned(),
            schema,
            reason: reason.to_owned(),
        }
    }

    fn found(projects: &[(&str, i64)], exceptions: &[Exception]) -> Findings {
        let projects: Vec<_> = projects
            .iter()
            .map(|(p, s)| ((*p).to_owned(), *s))
            .collect();
        check_schemas(31, &projects, exceptions)
    }

    #[test]
    fn req_prj_04_the_schema_numbers_are_read() {
        assert_eq!(
            current_schema("x\npub const SCHEMA: i64 = 31;\ny"),
            Some(31)
        );
        assert_eq!(current_schema("nothing"), None);
        assert_eq!(project_schema("schema = 28\nname = \"a\"\n"), Some(28));
        assert_eq!(project_schema("name = \"a\"\n"), None);
    }

    #[test]
    fn req_prj_04_a_project_behind_the_current_schema_is_found() {
        assert!(found(&[("testdata/projects/a", 31)], &[]).is_empty());
        let behind = found(&[("testdata/projects/a", 17)], &[]);
        assert_eq!(behind.len(), 1);
        assert!(behind[0].contains("examples-resave"), "{behind:?}");
        assert_eq!(found(&[("testdata/projects/a", 32)], &[]).len(), 1);
    }

    #[test]
    fn req_prj_04_a_listed_exception_with_a_reason_is_allowed() {
        let ok = [exception(
            "testdata/projects/a",
            17,
            "tests the 17 to 31 migration",
        )];
        assert!(found(&[("testdata/projects/a", 17)], &ok).is_empty());
    }

    #[test]
    fn req_prj_04_a_stale_or_unjustified_exception_is_found() {
        let at = |s| [exception("testdata/projects/a", s, "why")];
        assert_eq!(found(&[("testdata/projects/a", 31)], &at(31)).len(), 1);
        assert_eq!(found(&[("testdata/projects/a", 20)], &at(17)).len(), 1);
        assert_eq!(found(&[], &at(17)).len(), 1);
        let none = [exception("testdata/projects/a", 17, "  ")];
        assert_eq!(found(&[("testdata/projects/a", 17)], &none).len(), 1);
    }

    #[test]
    fn req_prj_04_the_resave_arguments_skip_the_exceptions() {
        let root = Path::new("/r");
        let folders = vec![PathBuf::from("/r/testdata/projects/a")];
        let ex = [exception("testdata/projects/b", 17, "why")];
        // The excepted path is joined onto the root, so its separators follow the platform.
        let skipped = root.join("testdata/projects/b").display().to_string();
        assert_eq!(
            resave_arguments(&folders, &ex, root),
            ["--skip", skipped.as_str(), "/r/testdata/projects/a"]
        );
    }

    #[test]
    fn req_prj_04_an_unreadable_exceptions_file_is_an_error_not_an_empty_list() {
        let root = std::env::temp_dir().join(format!("xtask-exceptions-{}", std::process::id()));
        std::fs::remove_dir_all(&root).ok();
        // Missing: no exceptions.
        std::fs::create_dir_all(root.join("testdata")).unwrap();
        assert!(read_exceptions(&root).unwrap().is_empty());
        // Present but unreadable (a directory in its place): an error naming the file.
        std::fs::create_dir(root.join(EXCEPTIONS_FILE)).unwrap();
        let err = read_exceptions(&root).unwrap_err().to_string();
        assert!(err.contains(EXCEPTIONS_FILE), "{err}");
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn req_prj_04_the_exceptions_file_parses() {
        let text = "[[project]]\npath = \"testdata/projects/a\"\nschema = 17\nreason = \"r\"\n";
        assert_eq!(
            parse_exceptions(text).unwrap(),
            vec![exception("testdata/projects/a", 17, "r")]
        );
        assert!(parse_exceptions("# only comments\n").unwrap().is_empty());
        assert!(parse_exceptions("[[project]]\npath = 1").is_err());
    }

    #[test]
    fn req_prj_04_the_repository_examples_are_at_the_current_schema() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let findings = schema_findings(&root).unwrap();
        assert!(findings.is_empty(), "{findings:?}");
        assert!(project_folders(&root).unwrap().len() >= 15);
    }
}
