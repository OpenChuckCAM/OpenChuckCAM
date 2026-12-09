// SPDX-License-Identifier: AGPL-3.0-or-later
//! The text of a release's GitHub page, made from the template `.github/release-page.md` and the
//! release notes (NFR-12; issue #833). The page names no decision, open item or requirement number,
//! says what the release's limitations are by pointing at the release notes, and carries the
//! program's G-code notice word for word.

use std::path::Path;

use anyhow::{Context, Result};

use crate::Findings;
use crate::changelog;

/// The template, relative to the repository root.
pub const TEMPLATE_PATH: &str = ".github/release-page.md";

/// What the page is made from.
pub struct Inputs<'a> {
    pub version: &'a str,
    /// The release candidate's number, for a pre-release.
    pub candidate: Option<&'a str>,
    pub sha: &'a str,
    /// The archives' name, `openchuckcam-<version>[-rc<N>]`.
    pub name: &'a str,
    /// `OWNER/NAME`.
    pub repo: &'a str,
    pub tag: &'a str,
    /// The program's G-code notice.
    pub notice: &'a str,
    /// The release notes page.
    pub release_notes: &'a str,
}

/// The sentence that says what the release is.
fn what(inputs: &Inputs) -> String {
    match inputs.candidate {
        Some(n) => format!(
            "OpenChuckCAM {} release candidate {n}, built from {}.",
            inputs.version, inputs.sha
        ),
        None => format!(
            "OpenChuckCAM {}, built from {}.",
            inputs.version, inputs.sha
        ),
    }
}

/// Keeps or drops the `{{#candidate}}` ... `{{/candidate}}` blocks.
fn conditional(template: &str, keep: bool) -> String {
    let mut out = String::new();
    let mut inside = false;
    for line in template.lines() {
        match line.trim() {
            "{{#candidate}}" => inside = true,
            "{{/candidate}}" => inside = false,
            _ if inside && !keep => {}
            _ => {
                out.push_str(line);
                out.push('\n');
            }
        }
    }
    out
}

/// The text the release notes' section for this version gives under `### Before you use it`.
fn before_text(release_notes: &str, version: &str) -> Result<String, String> {
    changelog::version_subsection(release_notes, version, "Before you use it")
        .filter(|t| !t.trim().is_empty())
        .ok_or_else(|| {
            format!(
                "the release notes' section for {version} has no `### Before you use it` text: write what to know \
                 first and which Makera Z1 values are unconfirmed (docs/releasing.md)"
            )
        })
}

/// The page, or what is wrong with its inputs.
pub fn render(template: &str, inputs: &Inputs) -> Result<String, Findings> {
    let mut problems = Findings::new();
    let before = match before_text(inputs.release_notes, inputs.version) {
        Ok(text) => text,
        Err(problem) => {
            problems.push(problem);
            String::new()
        }
    };
    if before.contains("](") && before.split("](").skip(1).any(|t| !t.starts_with("http")) {
        problems.push(
            "the `Before you use it` text has a link that is not a full web address; the release page is not \
             inside the guide"
                .to_string(),
        );
    }
    let notes_url = format!(
        "https://github.com/{}/blob/{}/{}",
        inputs.repo,
        inputs.tag,
        changelog::NOTES_PATH
    );
    let candidate = inputs.candidate.unwrap_or("");
    let page = conditional(template, inputs.candidate.is_some())
        .replace("{{WHAT}}", &what(inputs))
        .replace("{{NOTICE}}", inputs.notice)
        .replace("{{BEFORE}}", before.trim())
        .replace("{{NOTES_URL}}", &notes_url)
        .replace("{{NAME}}", inputs.name)
        .replace("{{VERSION}}", inputs.version)
        .replace("{{CANDIDATE}}", candidate);
    if let Some(left) = page.find("{{") {
        problems.push(format!(
            "the template has a placeholder that nothing fills: {}",
            page.get(left..).unwrap_or("").lines().next().unwrap_or("")
        ));
    }
    if let Some(number) = changelog::internal_number(&page) {
        problems.push(format!(
            "the release page names \"{number}\": a decision, open item or requirement number means nothing to users"
        ));
    }
    if !page.contains(inputs.notice) {
        problems.push("the release page lacks the G-code notice word for word".to_string());
    }
    if problems.is_empty() {
        Ok(page)
    } else {
        Err(problems)
    }
}

/// Renders the page for the repository at `root`, reading the template, the notice and the notes.
pub fn render_file(root: &Path, inputs: &Inputs) -> Result<Result<String, Findings>> {
    let path = root.join(TEMPLATE_PATH);
    let template =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    Ok(render(&template, inputs))
}

#[cfg(test)]
mod tests;
