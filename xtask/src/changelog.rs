// SPDX-License-Identifier: AGPL-3.0-or-later
//! The changelog since the last release (decision record 0678): the nightly notes, the
//! pull request check and the release step.
//!
//! - `cargo xtask changelog nightly-notes --sha SHA --date YYYYMMDD [--repo OWNER/NAME] [--out FILE]`
//! - `cargo xtask changelog check-pr --base SHA [--head REV]` (the description in `$PR_BODY`)
//! - `cargo xtask changelog start-release VERSION`
//! - `cargo xtask changelog check-release VERSION`
//!
//! The changelog is the *Development version* section of `user-docs/src/release-notes.md`: one
//! top-level bullet per change that users could notice since the last release, in plain words. The
//! nightly pre-release notes are made from it; each pull request that changes what users see adds or
//! changes a bullet, or says `No user-visible change: <reason>` in its description; a release moves
//! the bullets into the version's own section and leaves the Development version empty. The bullets
//! are grouped under the `### ` headings of [`SECTIONS`], in that order (decision record 0704), and
//! every command keeps the groups.
//!
//! Generated G-code is the user's to verify before it is run on a machine (NFR-12): nothing written
//! here says otherwise, and the notes carry the program's own notice. The output is deterministic.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use anyhow::{Context, Result, bail};

use crate::Findings;

/// The release-notes page, relative to the workspace root.
pub const NOTES_PATH: &str = "user-docs/src/release-notes.md";
/// The heading of the changelog section.
const DEV_HEADING: &str = "Development version";
/// The latest user guide, where the guide's relative links point in the notes.
pub const GUIDE: &str = "https://openchuck.cam/latest/";
/// GitHub accepts a release body of 125,000 characters; the notes stay well below it.
pub const NOTES_LIMIT: usize = 60_000;
/// The crates published to crates.io (`docs/releasing.md`); a change to one needs its own
/// `CHANGELOG.md` entry (INT-07).
const FAMILY: [&str; 4] = [
    "openchuck-types",
    "openchuck-path",
    "openchuck-post",
    "openchuck-gcode",
];
/// The escape hatch, a line of its own in the pull request description.
const HATCH: &str = "no user-visible change:";
/// The start of the line that says the user guide was updated, or why not (issue #441).
const GUIDE_LINE: &str = "user guide:";
/// The first words of the comment `start-release` puts in a draft section.
const DRAFT_MARKER: &str = "<!-- release-notes draft";
/// The closing reminder of a section when the page has none to copy (NFR-12).
const REMINDER: &str = "Generated G-code must be verified by you before it is run on a machine. OpenChuckCAM \
does not guarantee that a program is safe or correct for any machine, tool or setup.";

/// The sections of the Development version, in their order (decision record 0704).
pub const SECTIONS: [&str; 8] = [
    "UI and workflow",
    "Models, setups and workholding",
    "Tools and tool libraries",
    "Operations and strategies",
    "Simulation",
    "G-code generation and posts",
    "Command line",
    "User guide and examples",
];

// --------------------------------------------------------------------------------------- parsing

/// One `## ` section: its heading text and its lines `[start, end)`, the heading included.
#[derive(Debug)]
struct Section {
    heading: String,
    start: usize,
    end: usize,
}

fn sections(lines: &[&str]) -> Vec<Section> {
    // A `## ` line inside an HTML comment is no heading.
    // Nor is one inside a fenced code block.
    let (commented, fenced) = masks(lines);
    let starts: Vec<usize> = lines
        .iter()
        .enumerate()
        .filter(|(i, l)| {
            !commented.get(*i).copied().unwrap_or(false)
                && !fenced.get(*i).copied().unwrap_or(false)
                && l.starts_with("## ")
        })
        .map(|(i, _)| i)
        .collect();
    starts
        .iter()
        .enumerate()
        .map(|(k, &start)| Section {
            heading: lines
                .get(start)
                .and_then(|l| l.get(3..))
                .unwrap_or("")
                .trim()
                .to_string(),
            start,
            end: starts.get(k + 1).copied().unwrap_or(lines.len()),
        })
        .collect()
}

/// A fence marker line: its character, its run length and whether only blanks follow the run.
/// None when the line is indented four or more columns (indented code) or has no run of three.
fn fence_marker(line: &str) -> Option<(char, usize, bool)> {
    let indent = line.chars().take_while(|&c| c == ' ').count();
    if indent > 3 {
        return None;
    }
    let rest = line.get(indent..)?;
    let c = rest.chars().next().filter(|c| *c == '`' || *c == '~')?;
    let run = rest.chars().take_while(|&x| x == c).count();
    if run < 3 {
        return None;
    }
    let after = rest.get(run..).unwrap_or("");
    Some((c, run, after.trim().is_empty()))
}

/// Whether a line opens a fence; a backtick fence's info string has no backtick, so
/// ```` ```x``` ```` is an inline code span.
fn fence_opener(line: &str) -> Option<(char, usize)> {
    let (c, run, _) = fence_marker(line)?;
    let after = line.trim_start().get(run..).unwrap_or("");
    (c != '`' || !after.contains('`')).then_some((c, run))
}

/// For each line, whether it is in an HTML comment and whether it is in a fenced code block (the
/// fence lines included). Both are read in one pass because each hides the other's markers: `<!--`
/// in a fence is code, and a fence in a comment is no fence. A closing fence has the opener's
/// character, at least its length and only blanks after it.
fn masks(lines: &[&str]) -> (Vec<bool>, Vec<bool>) {
    let mut commented = vec![false; lines.len()];
    let mut fenced = vec![false; lines.len()];
    let mut fence: Option<(char, usize)> = None;
    let mut i = 0;
    while i < lines.len() {
        let line = lines.get(i).copied().unwrap_or("");
        if let Some((open, len)) = fence {
            if let Some(flag) = fenced.get_mut(i) {
                *flag = true;
            }
            if fence_marker(line).is_some_and(|(c, run, bare)| c == open && run >= len && bare) {
                fence = None;
            }
            i += 1;
        } else if opens_comment(line) {
            let end = comment_end(lines, i, lines.len());
            for flag in commented.iter_mut().take(end + 1).skip(i) {
                *flag = true;
            }
            i = end + 1;
        } else {
            if let Some(opener) = fence_opener(line) {
                fence = Some(opener);
                if let Some(flag) = fenced.get_mut(i) {
                    *flag = true;
                }
            }
            i += 1;
        }
    }
    (commented, fenced)
}

/// The text without its fenced code blocks (the fence lines included); fenced text is literal code.
pub fn without_fenced_code(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let (_, fenced) = masks(&lines);
    lines
        .iter()
        .zip(fenced)
        .filter(|(_, f)| !f)
        .map(|(l, _)| *l)
        .collect::<Vec<_>>()
        .join("\n")
}

fn dev_section(lines: &[&str]) -> Option<Section> {
    sections(lines)
        .into_iter()
        .find(|s| s.heading == DEV_HEADING)
}

fn is_bullet(line: &str) -> bool {
    line.starts_with("- ") || line.starts_with("* ") || line.starts_with("+ ")
}

fn is_blank(line: &str) -> bool {
    line.trim().is_empty()
}

/// The `[first, last)` line spans of the top-level bullets between `start` and `end`. An entry goes
/// on over its continuation lines, and over blank lines when the next text is indented under it.
fn entry_spans(lines: &[&str], start: usize, end: usize) -> Vec<(usize, usize)> {
    let line = |i: usize| lines.get(i).copied().unwrap_or("");
    let mut spans = Vec::new();
    let mut i = start;
    while i < end {
        // An HTML comment block is no entry, and nothing in it is one (a commented-out bullet stays
        // in the Development version, with both of its comment markers).
        if opens_comment(line(i)) {
            i = comment_end(lines, i, end) + 1;
            continue;
        }
        if !is_bullet(line(i)) {
            i += 1;
            continue;
        }
        let first = i;
        i += 1;
        let mut last = i;
        while i < end {
            // Only an unindented comment ends the entry: an indented one is part of it. A heading
            // ends it too, even with no blank line before it.
            if is_bullet(line(i)) || line(i).starts_with("<!--") || line(i).starts_with('#') {
                break;
            }
            // An indented comment is part of the entry to its closing line, whatever it holds
            // (issue #912: a blank line then unindented text inside it must not end the entry).
            if opens_comment(line(i)) {
                i = comment_end(lines, i, end) + 1;
                last = i;
                continue;
            }
            if is_blank(line(i)) {
                let mut j = i;
                while j < end && is_blank(line(j)) {
                    j += 1;
                }
                if j < end && line(j).starts_with([' ', '\t']) {
                    i = j;
                    continue;
                }
                break;
            }
            i += 1;
            last = i;
        }
        spans.push((first, last));
    }
    spans
}

/// Whether a line starts an HTML comment.
fn opens_comment(line: &str) -> bool {
    line.trim_start().starts_with("<!--")
}

/// The line on which the HTML comment opened on line `start` closes (`end - 1` if it never does).
fn comment_end(lines: &[&str], start: usize, end: usize) -> usize {
    let first = lines.get(start).copied().unwrap_or("");
    let after_open = first
        .find("<!--")
        .map_or("", |at| first.get(at + 4..).unwrap_or(""));
    if after_open.contains("-->") {
        return start;
    }
    (start + 1..end)
        .find(|&j| lines.get(j).is_some_and(|l| l.contains("-->")))
        .unwrap_or(end.saturating_sub(1))
}

fn join(lines: &[&str], a: usize, b: usize) -> String {
    lines
        .get(a..b)
        .unwrap_or(&[])
        .join("\n")
        .trim_end()
        .to_string()
}

/// The bullets of the Development version section, each with its continuation lines.
pub fn development_entries(text: &str) -> Vec<String> {
    let lines: Vec<&str> = text.lines().collect();
    match dev_section(&lines) {
        Some(s) => entry_spans(&lines, s.start + 1, s.end)
            .into_iter()
            .map(|(a, b)| join(&lines, a, b))
            .collect(),
        None => Vec::new(),
    }
}

/// One section of the Development version: its heading (None for bullets above the first heading)
/// and its entries.
#[derive(Debug, PartialEq, Eq)]
pub struct Group {
    pub heading: Option<String>,
    pub entries: Vec<String>,
}

/// The name a heading line inside the Development version gives its section: the text of a
/// `### ` heading, or the whole line for a heading of another level (which is no known section).
fn group_heading(line: &str) -> Option<String> {
    if !line.starts_with('#') {
        return None;
    }
    Some(match line.strip_prefix("### ") {
        Some(name) => name.trim().to_string(),
        None => line.trim().to_string(),
    })
}

/// A section of the Development version: its heading and the line where it stands (None for the
/// bullets above the first heading), and the line spans of its entries.
struct RawGroup {
    heading: Option<(String, usize)>,
    spans: Vec<(usize, usize)>,
}

/// Every section of the Development version, empty ones included, in page order. The bullets above
/// the first heading are a group with no heading, given only when there are any.
fn raw_groups(lines: &[&str], dev: &Section) -> Vec<RawGroup> {
    // A heading inside an HTML comment is no section: the comment is skipped whole, as
    // `entry_spans` skips it, so a commented-out section stays hidden and in place.
    let mut headings: Vec<(usize, String)> = Vec::new();
    let mut i = dev.start + 1;
    while i < dev.end {
        let line = lines.get(i).copied().unwrap_or("");
        if opens_comment(line) {
            i = comment_end(lines, i, dev.end) + 1;
            continue;
        }
        if let Some(h) = group_heading(line) {
            headings.push((i, h));
        }
        i += 1;
    }
    let first = headings.first().map_or(dev.end, |(i, _)| *i);
    let mut groups = Vec::new();
    let top = entry_spans(lines, dev.start + 1, first);
    if !top.is_empty() {
        groups.push(RawGroup {
            heading: None,
            spans: top,
        });
    }
    for (k, (at, name)) in headings.iter().enumerate() {
        let end = headings.get(k + 1).map_or(dev.end, |(i, _)| *i);
        groups.push(RawGroup {
            heading: Some((name.clone(), *at)),
            spans: entry_spans(lines, at + 1, end),
        });
    }
    groups
}

/// The sections of the Development version that hold entries, in page order.
pub fn development_groups(text: &str) -> Vec<Group> {
    let lines: Vec<&str> = text.lines().collect();
    let Some(dev) = dev_section(&lines) else {
        return Vec::new();
    };
    raw_groups(&lines, &dev)
        .into_iter()
        .filter(|g| !g.spans.is_empty())
        .map(|g| Group {
            heading: g.heading.map(|(h, _)| h),
            entries: g.spans.iter().map(|&(a, b)| join(&lines, a, b)).collect(),
        })
        .collect()
}

/// The section names in their order, for messages.
fn section_list() -> String {
    SECTIONS.join("; ")
}

/// What is wrong with the headings of the Development version: one not in [`SECTIONS`], one given
/// twice, one out of order, or one with no bullets. Each sentence names the heading, not where it
/// is, so that a problem the base already had is recognised in the head.
pub fn section_problems(text: &str) -> Findings {
    let lines: Vec<&str> = text.lines().collect();
    let mut problems = Findings::new();
    let Some(dev) = dev_section(&lines) else {
        return problems;
    };
    let mut seen: BTreeSet<String> = BTreeSet::new();
    let mut highest: Option<usize> = None;
    for group in raw_groups(&lines, &dev) {
        let Some((name, _)) = group.heading else {
            continue;
        };
        match SECTIONS.iter().position(|s| *s == name) {
            None => problems.push(format!(
                "the {DEV_HEADING} section has a heading '{name}' that is not one of its sections: use one of \
                 these, as '### <name>': {}",
                section_list()
            )),
            Some(at) => {
                if !seen.insert(name.clone()) {
                    problems.push(format!(
                        "the section '{name}' is in the {DEV_HEADING} more than once: keep one heading, with all \
                         of its bullets under it"
                    ));
                } else if highest.is_some_and(|h| at < h) {
                    problems.push(format!(
                        "the section '{name}' is out of order: the sections of the {DEV_HEADING} go in this \
                         order: {}",
                        section_list()
                    ));
                }
                highest = Some(highest.map_or(at, |h| h.max(at)));
            }
        }
        if group.spans.is_empty() {
            problems.push(format!(
                "the section '{name}' has no bullets: remove its heading, or put its bullet under it"
            ));
        }
    }
    problems
}

/// `X.Y.Z` as numbers, or None.
fn version_key(v: &str) -> Option<(u64, u64, u64)> {
    let parts: Vec<&str> = v.split('.').collect();
    match parts.as_slice() {
        [a, b, c]
            if [a, b, c]
                .iter()
                .all(|p| !p.is_empty() && p.bytes().all(|x| x.is_ascii_digit())) =>
        {
            Some((a.parse().ok()?, b.parse().ok()?, c.parse().ok()?))
        }
        _ => None,
    }
}

/// The version a `## ` heading names: its first word when that is `X.Y.Z`, so `## 0.60.0` and
/// `## 0.60.0 (2026-11-23)` name the same release. One rule for every command.
fn heading_version(heading: &str) -> Option<&str> {
    heading
        .split_whitespace()
        .next()
        .filter(|v| version_key(v).is_some())
}

/// The highest version that has a `## X.Y.Z` section, or None before the first release.
pub fn latest_release(text: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    sections(&lines)
        .iter()
        .filter_map(|s| heading_version(&s.heading))
        .filter_map(|v| version_key(v).map(|k| (k, v.to_string())))
        .max()
        .map(|(_, v)| v)
}

// ---------------------------------------------------------------------------------- nightly notes

/// `a/./b/../c` as `a/c`, for a relative path.
fn normalise(path: &str) -> String {
    let mut parts: Vec<&str> = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                if parts.last().is_some_and(|p| *p != "..") {
                    parts.pop();
                } else {
                    parts.push("..");
                }
            }
            p => parts.push(p),
        }
    }
    parts.join("/")
}

/// Whether `target` starts with a URL scheme (`https:`, `mailto:`).
fn has_scheme(target: &str) -> bool {
    let Some(colon) = target.find(':') else {
        return false;
    };
    let scheme = target.get(..colon).unwrap_or("");
    let mut chars = scheme.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphabetic())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '.' | '-'))
}

fn rewrite_target(target: &str, guide: &str) -> String {
    if has_scheme(target) || target.starts_with('/') {
        return target.to_string();
    }
    let (path, frag) = match target.split_once('#') {
        Some((p, f)) => (p, Some(f)),
        None => (target, None),
    };
    let path = if path.is_empty() {
        "release-notes.md"
    } else {
        path
    };
    let path = match path.strip_suffix(".md") {
        Some(stem) => format!("{stem}.html"),
        None => path.to_string(),
    };
    let mut out = format!("{guide}{}", normalise(&path));
    if let Some(f) = frag.filter(|f| !f.is_empty()) {
        out.push('#');
        out.push_str(f);
    }
    out
}

/// Whether `rest`, what follows a link's destination, closes the link: `)` at once, or a title in
/// double quotes, single quotes or parentheses and then `)` (CommonMark), which is kept as it is.
fn link_end(rest: &str) -> bool {
    if rest.starts_with(')') {
        return true;
    }
    let title = rest.trim_start();
    if title.len() == rest.len() {
        return false;
    }
    let Some(close) = title.chars().next().and_then(|c| match c {
        '"' => Some('"'),
        '\'' => Some('\''),
        '(' => Some(')'),
        _ => None,
    }) else {
        return false;
    };
    let after_open = title.get(1..).unwrap_or("");
    after_open
        .find(close)
        .and_then(|close| after_open.get(close + 1..))
        .is_some_and(|tail| tail.trim_start().starts_with(')'))
}

/// Relative links of the guide's source, `](target)`, become links to the latest guide.
fn rewrite_links(text: &str, guide: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("](") {
        let (before, after) = rest.split_at(at + 2);
        out.push_str(before);
        let end = after.find(|c: char| c == ')' || c.is_whitespace());
        match end {
            Some(e) if e > 0 && link_end(after.get(e..).unwrap_or("")) => {
                out.push_str(&rewrite_target(after.get(..e).unwrap_or(""), guide));
                rest = after.get(e..).unwrap_or("");
            }
            _ => rest = after,
        }
    }
    out.push_str(rest);
    out
}

/// Whether an entry is a bug fix: its bold lead starts `Fixed:` (decision record 0704).
pub fn is_fix(entry: &str) -> bool {
    let text = entry
        .strip_prefix(['-', '*', '+'])
        .unwrap_or(entry)
        .trim_start();
    text.starts_with("**Fixed:")
}

/// A section's entries with its fixes last, each group in page order (decision record 0704).
fn fixes_last<T: AsRef<str>>(entries: Vec<T>) -> Vec<T> {
    let (fixes, others): (Vec<T>, Vec<T>) = entries.into_iter().partition(|e| is_fix(e.as_ref()));
    [others, fixes].into_iter().flatten().collect()
}

/// The name a section is shown with: a heading of another level loses its `#` marks.
fn section_name(heading: &str) -> &str {
    heading.trim_start_matches('#').trim()
}

/// The `### ` heading line of a section; a heading of another level is kept as written.
fn section_heading(name: &str) -> String {
    if name.starts_with('#') {
        name.to_string()
    } else {
        format!("### {name}")
    }
}

fn chars(s: &str) -> usize {
    s.chars().count()
}

/// The body of the rolling `nightly` pre-release, at most `limit` characters.
#[cfg(test)]
pub fn nightly_notes(
    text: &str,
    notice: &str,
    sha: &str,
    date: &str,
    repo: &str,
    guide: &str,
    limit: usize,
) -> Result<String> {
    nightly_notes_preparing(text, notice, sha, date, repo, guide, limit, None)
}

/// The version before `latest` that has a `## X.Y.Z` section: the last release while `latest` is
/// being prepared.
fn release_before(text: &str, latest: &str) -> Option<String> {
    let limit = version_key(latest)?;
    let lines: Vec<&str> = text.lines().collect();
    sections(&lines)
        .iter()
        .filter_map(|s| heading_version(&s.heading))
        .filter_map(|v| version_key(v).map(|k| (k, v.to_string())))
        .filter(|(k, _)| *k < limit)
        .max()
        .map(|(_, v)| v)
}

/// [`nightly_notes`], told which version is not released yet. `preparing` is the workspace
/// version when no release of it is out (decision 0717 item 8): when it is also the newest section
/// of the release notes, the notes say that version is being prepared and name the release before
/// it, and never call the unreleased version "the last release".
#[allow(clippy::too_many_arguments)]
pub fn nightly_notes_preparing(
    text: &str,
    notice: &str,
    sha: &str,
    date: &str,
    repo: &str,
    guide: &str,
    limit: usize,
    preparing: Option<&str>,
) -> Result<String> {
    let latest = latest_release(text);
    // Each entry with the section it is in, in page order, a section's fixes last.
    let entries: Vec<(Option<String>, String)> = development_groups(text)
        .into_iter()
        .flat_map(|g| {
            let heading = g.heading;
            fixes_last(g.entries)
                .into_iter()
                .map(move |e| (heading.clone(), rewrite_links(&e, guide)))
        })
        .collect();
    let notes_link = format!("{guide}release-notes.html#development-version");
    let mut head = vec![
        format!("Automatic development build of `main` at {sha}, built {date}."),
        String::new(),
        "**This is not a release.** It passed no release gate and may be incomplete or broken. It is \
         replaced by the next nightly build."
            .to_string(),
        String::new(),
        format!("**{notice}**"),
        String::new(),
        "## What has changed".to_string(),
        String::new(),
    ];
    let prepared = latest
        .as_deref()
        .filter(|v| preparing == Some(*v))
        .map(|v| (v.to_string(), release_before(text, v)));
    if let Some((v, before)) = &prepared {
        head.push(format!(
            "Version {v} is being prepared and is not released yet; its changes so far are in the [release notes of the latest user guide]({notes_link})."
        ));
        head.push(String::new());
        let since = match (before, entries.is_empty()) {
            (Some(p), false) => format!(
                "Changes since the last release, {p}: those in the section for {v}, and these since it was prepared:"
            ),
            (Some(p), true) => format!(
                "Nothing has been added since version {v} was prepared. Changes since the last release, {p}, are in the section for {v}."
            ),
            (None, false) => format!(
                "There has been no release yet. The changes since version {v} was prepared:"
            ),
            (None, true) => format!(
                "There has been no release yet. Nothing has been added since version {v} was prepared."
            ),
        };
        head.push(since);
    } else {
        match (&latest, entries.is_empty()) {
        (Some(v), false) => head.push(format!(
            "Changes since the last release, {v}, as listed in the [release notes of the latest user guide]({notes_link}):"
        )),
        (Some(v), true) => head.push(format!(
            "Nothing user-visible has changed since the last release, {v}. The [release notes]({notes_link}) of \
             the latest user guide list each release."
        )),
        (None, _) => head.push(format!(
            "There has been no release yet. The changes listed so far in the [release notes of the latest user guide]({notes_link}):"
        )),
        }
    }
    head.push(String::new());
    let crates: Vec<String> = FAMILY
        .iter()
        .map(|c| format!("[{c}](https://github.com/{repo}/blob/{sha}/crates/{c}/CHANGELOG.md)"))
        .collect();
    let tail = vec![
        String::new(),
        format!("Changes to the library crates, for developers, are in their changelogs: {}.", crates.join(", ")),
        String::new(),
        "## Downloads".to_string(),
        String::new(),
        "Each archive holds `openchuck-cli`, `openchuck-ui`, the licence, the third-party notices and a README. \
         `openchuckcam-nightly-*-examples.zip` holds the example projects. \
         `openchuckcam-nightly-*-x86_64-pc-windows-msvc-setup.exe` is the Windows installer for the Pre-release channel: it \
         installs beside a release without sharing its settings. The binaries and the installer are not signed: macOS \
         quarantines them and Windows SmartScreen may warn (see the README in each archive)."
            .to_string(),
        String::new(),
    ];
    // The notes with the first `kept` entries, each section folded (closed) with the number of its
    // entries listed in its title (a section with no entry kept is not shown), and a line for the
    // rest when any are left out.
    let render = |kept: usize| -> String {
        let mut runs: Vec<(&Option<String>, Vec<&String>)> = Vec::new();
        for (heading, entry) in entries.iter().take(kept) {
            match runs.last_mut() {
                Some((h, list)) if *h == heading => list.push(entry),
                _ => runs.push((heading, vec![entry])),
            }
        }
        let mut body: Vec<String> = Vec::new();
        for (heading, list) in runs {
            let lines = list.iter().map(|e| (*e).clone());
            match heading {
                Some(h) => {
                    body.extend([
                        String::new(),
                        format!(
                            "<details><summary><strong>{} ({})</strong></summary>",
                            section_name(h),
                            list.len()
                        ),
                        String::new(),
                    ]);
                    body.extend(lines);
                    body.extend([String::new(), "</details>".to_string(), String::new()]);
                }
                None => body.extend(lines),
            }
        }
        if kept < entries.len() {
            body.push(String::new());
            body.push(format!(
                "{} more changes are in the [release notes of the latest user guide]({notes_link}).",
                entries.len() - kept
            ));
        }
        let mut out = [head.clone(), body, tail.clone()].concat().join("\n");
        while out.contains("\n\n\n") {
            out = out.replace("\n\n\n", "\n\n");
        }
        out
    };
    // Every entry if they fit; otherwise as many as fit with the line for the rest, which is
    // counted with them: the first that fits, from the most entries down.
    let out = (0..=entries.len())
        .rev()
        .map(render)
        .find(|out| chars(out) <= limit);
    match out {
        Some(out) => Ok(out),
        None => bail!("the nightly notes cannot fit in {limit} characters"),
    }
}

/// The program's own G-code notice (`crates/openchuck-types/src/notice.rs`), as the guide reads it.
pub fn read_notice(root: &Path) -> Result<String> {
    let path = root.join("crates/openchuck-types/src/notice.rs");
    // A Windows checkout has CRLF line ends, which would hide the `\` that continues a line.
    let rust = std::fs::read_to_string(&path)
        .with_context(|| format!("reading {}", path.display()))?
        .replace("\r\n", "\n");
    let start = "VERIFY_GCODE_NOTICE: &str = \"";
    let Some(from) = rust.find(start).map(|i| i + start.len()) else {
        bail!("could not read VERIFY_GCODE_NOTICE from notice.rs");
    };
    let raw = rust.get(from..).unwrap_or("");
    let Some(to) = raw.find("\";") else {
        bail!("could not read VERIFY_GCODE_NOTICE from notice.rs");
    };
    // A backslash at the end of a line continues the string without the newline or the indent.
    let mut notice = String::new();
    let mut parts = raw.get(..to).unwrap_or("").split("\\\n");
    if let Some(first) = parts.next() {
        notice.push_str(first);
    }
    for part in parts {
        notice.push_str(part.trim_start());
    }
    Ok(notice)
}

/// Writes the nightly notes from the release notes at `root` to `out`, or returns them.
pub fn write_nightly_notes(
    root: &Path,
    sha: &str,
    date: &str,
    repo: &str,
    out: Option<&Path>,
    preparing: bool,
) -> Result<String> {
    let path = root.join(NOTES_PATH);
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let version = if preparing {
        Some(workspace_version(root)?)
    } else {
        None
    };
    let notes = nightly_notes_preparing(
        &text,
        &read_notice(root)?,
        sha,
        date,
        repo,
        GUIDE,
        NOTES_LIMIT,
        version.as_deref(),
    )?;
    if let Some(out) = out {
        std::fs::write(out, &notes).with_context(|| format!("writing {}", out.display()))?;
    }
    Ok(notes)
}

/// The workspace version in `Cargo.toml` at `root`.
fn workspace_version(root: &Path) -> Result<String> {
    let path = root.join("Cargo.toml");
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let table: toml::Table =
        toml::from_str(&text).with_context(|| format!("reading {}", path.display()))?;
    table
        .get("workspace")
        .and_then(|w| w.get("package"))
        .and_then(|p| p.get("version"))
        .and_then(toml::Value::as_str)
        .map(str::to_owned)
        .with_context(|| format!("no workspace version in {}", path.display()))
}

// ---------------------------------------------------------------------------- pull request check

/// Whether a change to this file can change what users see or download.
pub fn triggers(path: &str) -> bool {
    if path == NOTES_PATH {
        return false;
    }
    if path.starts_with("user-docs/src/") {
        // The screenshot records (CAPTURED.toml) are read by the checks, not shown to users.
        return !path.ends_with(".toml");
    }
    if path.starts_with("testdata/examples/") || path.starts_with("crates/openchuck-post/posts/") {
        return true;
    }
    let parts: Vec<&str> = path.splitn(4, '/').collect();
    match parts.as_slice() {
        ["apps", _, "src" | "assets", _] => true,
        ["crates", name, "src", _] => *name != "openchuck-testkit",
        _ => false,
    }
}

/// The library-family crate whose published contents this file is part of, or None.
pub fn family_crate(path: &str) -> Option<&'static str> {
    let parts: Vec<&str> = path.splitn(4, '/').collect();
    match parts.as_slice() {
        ["crates", name, folder, _] => FAMILY
            .iter()
            .find(|c| *c == name)
            .copied()
            .filter(|c| *folder == "src" || (*folder == "posts" && *c == "openchuck-post")),
        _ => None,
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// The first decision, open item or requirement number in `text` (numbers that mean nothing to
/// users; the owner's rule). Issue numbers (#577) are allowed.
pub fn internal_number(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let at = |i: usize| chars.get(i).copied();
    let boundary_before = |i: usize| i == 0 || at(i - 1).is_none_or(|c| !is_word(c));
    let boundary_after = |i: usize| at(i).is_none_or(|c| !is_word(c));
    let digits_from = |i: usize| {
        chars
            .get(i..)
            .unwrap_or(&[])
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count()
    };
    let lower: Vec<char> = chars.iter().map(|c| c.to_ascii_lowercase()).collect();
    for i in 0..chars.len() {
        if !boundary_before(i) {
            continue;
        }
        // "decision 0656", "records 0400": a word, white space, three or four digits.
        for word in ["decisions", "decision", "records", "record"] {
            let w: Vec<char> = word.chars().collect();
            if lower.get(i..i + w.len()) == Some(&w[..]) {
                let mut j = i + w.len();
                let space = chars
                    .get(j..)
                    .unwrap_or(&[])
                    .iter()
                    .take_while(|c| c.is_whitespace())
                    .count();
                if space == 0 {
                    continue;
                }
                j += space;
                let n = digits_from(j);
                if (3..=4).contains(&n) && boundary_after(j + n) {
                    return Some(chars.get(i..j + n).unwrap_or(&[]).iter().collect());
                }
            }
        }
        // "OI-933", and requirement IDs such as "GC-07" and "NFR-12": a prefix that
        // docs/requirements.md defines, a hyphen and two or three digits (an open item any number
        // of digits). Other capitals and a number, such as an ER-32 collet, are not caught.
        let caps = chars
            .get(i..)
            .unwrap_or(&[])
            .iter()
            .take_while(|c| c.is_ascii_uppercase())
            .count();
        if at(i + caps) == Some('-') {
            let n = digits_from(i + caps + 1);
            let end = i + caps + 1 + n;
            let open_item = chars.get(i..i + caps) == Some(&['O', 'I'][..]) && n >= 1;
            let prefix: String = chars.get(i..i + caps).unwrap_or(&[]).iter().collect();
            let requirement = (2..=3).contains(&n) && is_requirement_prefix(&prefix);
            if (open_item || requirement) && boundary_after(end) {
                return Some(chars.get(i..end).unwrap_or(&[]).iter().collect());
            }
        }
    }
    None
}

/// The requirement-ID prefixes that `docs/requirements.md` defines (`GC`, `NFR`, `UI` and so on),
/// read once. When the file cannot be read, any two to four capitals count, so nothing is missed.
fn requirement_prefixes() -> Option<&'static BTreeSet<String>> {
    static PREFIXES: OnceLock<Option<BTreeSet<String>>> = OnceLock::new();
    PREFIXES
        .get_or_init(|| {
            let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent()?;
            let text = std::fs::read_to_string(root.join("docs/requirements.md")).ok()?;
            let prefixes: BTreeSet<String> = text
                .lines()
                .filter_map(|l| l.strip_prefix("| "))
                .filter_map(|l| l.split_once('-'))
                .filter(|(p, rest)| {
                    (2..=4).contains(&p.len())
                        && p.bytes().all(|b| b.is_ascii_uppercase())
                        && rest.starts_with(|c: char| c.is_ascii_digit())
                })
                .map(|(p, _)| p.to_string())
                .collect();
            (!prefixes.is_empty()).then_some(prefixes)
        })
        .as_ref()
}

fn is_requirement_prefix(prefix: &str) -> bool {
    match requirement_prefixes() {
        Some(known) => known.contains(prefix),
        None => (2..=4).contains(&prefix.len()),
    }
}

fn squash(entry: &str) -> String {
    entry.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The reason given on an escape-hatch line of the description, if there is one.
fn hatch_reason(body: &str) -> Option<String> {
    body.lines().find_map(|line| {
        let plain: String = line
            .chars()
            .filter(|c| !matches!(c, '*' | '_' | '`'))
            .collect();
        let plain = plain.trim();
        let plain = match plain.strip_prefix(['-', '*', '+']) {
            Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
            _ => plain,
        };
        let lower = plain.to_lowercase();
        if !lower.starts_with(HATCH) {
            return None;
        }
        let reason = plain.get(HATCH.len()..).unwrap_or("").trim();
        (!reason.is_empty() && reason != "<reason>").then(|| reason.to_string())
    })
}

/// The reason given on a `User guide:` line of the description, if there is one. The placeholder
/// `<updated, or why not>` is not a reason.
fn guide_line(body: &str) -> Option<String> {
    body.lines().find_map(|line| {
        let plain: String = line
            .chars()
            .filter(|c| !matches!(c, '*' | '_' | '`'))
            .collect();
        let plain = plain.trim();
        let plain = match plain.strip_prefix(['-', '*', '+']) {
            Some(rest) if rest.starts_with(char::is_whitespace) => rest.trim_start(),
            _ => plain,
        };
        if !plain.to_lowercase().starts_with(GUIDE_LINE) {
            return None;
        }
        let reason = plain.get(GUIDE_LINE.len()..).unwrap_or("").trim();
        (!reason.is_empty() && !reason.starts_with('<')).then(|| reason.to_string())
    })
}

/// Whether a file is a page of the user guide, not the release notes (which the changelog rule
/// covers) and not a screenshot record.
fn is_guide_page(path: &str) -> bool {
    path.starts_with("user-docs/src/") && triggers(path)
}

/// The sentence to add when a change to the program, a post or an example says nothing about the
/// user guide: no guide page changed and the description has no `User guide:` line. Only
/// the files that are not themselves guide pages count as the change (issue #441).
fn guide_problem(files: &[String], body: &str) -> Option<String> {
    let changes_program = files
        .iter()
        .any(|f| triggers(f) && !f.starts_with("user-docs/src/"));
    if !changes_program || files.iter().any(|f| is_guide_page(f)) || guide_line(body).is_some() {
        return None;
    }
    Some(
        "this pull request changes the program, a post or an example, and neither changes a page of the user \
         guide (user-docs/src/) nor says why not: update the guide in the same change, or put a line \
         'User guide: <updated, or why not>' in the pull request description"
            .to_string(),
    )
}

fn plural_entries(n: usize) -> String {
    if n == 1 {
        "1 entry".to_string()
    } else {
        format!("{n} entries")
    }
}

/// What a pull request is missing, as plain sentences; empty when it passes.
pub fn pr_problems(files: &[String], base_text: &str, head_text: &str, body: &str) -> Findings {
    let old: BTreeSet<String> = development_entries(base_text)
        .iter()
        .map(|e| squash(e))
        .collect();
    let new_entries: Vec<String> = development_entries(head_text)
        .into_iter()
        .filter(|e| !old.contains(&squash(e)))
        .collect();
    let mut problems = Findings::new();
    let known: BTreeSet<&str> = SECTIONS.iter().copied().collect();
    for group in development_groups(head_text) {
        let place = match &group.heading {
            Some(h) if known.contains(h.as_str()) => continue,
            Some(h) => format!("is under '{h}', which is not one of the sections"),
            None => "is not under a section".to_string(),
        };
        for e in group.entries.iter().filter(|e| !old.contains(&squash(e))) {
            let first: String = e.lines().next().unwrap_or("").chars().take(80).collect();
            problems.push(format!(
                "the {DEV_HEADING} entry '{first}' {place}: put it at the end of the section it belongs to, \
                 one of these in this order: {}; if that section has no heading yet, add '### <name>' in that \
                 order",
                section_list()
            ));
        }
    }
    let had: BTreeSet<String> = section_problems(base_text).into_iter().collect();
    problems.extend(
        section_problems(head_text)
            .into_iter()
            .filter(|p| !had.contains(p)),
    );
    for e in &new_entries {
        if let Some(number) = internal_number(e) {
            let first: String = e.lines().next().unwrap_or("").chars().take(80).collect();
            problems.push(format!(
                "the Development version entry '{first}' carries the internal number '{number}': release notes \
                 carry no decision, open item or requirement numbers (issue numbers such as #577 are fine)"
            ));
        }
    }
    if hatch_reason(body).is_some() {
        return problems;
    }
    let mut visible: Vec<&String> = files.iter().filter(|f| triggers(f)).collect();
    visible.sort();
    if visible.is_empty() {
        return problems;
    }
    let crates: BTreeSet<&str> = visible.iter().filter_map(|f| family_crate(f)).collect();
    let missing: Vec<&str> = crates
        .into_iter()
        .filter(|c| {
            !files
                .iter()
                .any(|f| *f == format!("crates/{c}/CHANGELOG.md"))
        })
        .collect();
    problems.extend(guide_problem(files, body));
    if !new_entries.is_empty() && missing.is_empty() {
        return problems;
    }
    let mut shown: String = visible
        .iter()
        .take(10)
        .map(|f| f.as_str())
        .collect::<Vec<_>>()
        .join(", ");
    if visible.len() > 10 {
        shown.push_str(&format!(" and {} more", visible.len() - 10));
    }
    problems.push(format!(
        "this pull request changes files that can change what users see: {shown}"
    ));
    if new_entries.is_empty() {
        problems.push(format!(
            "add or change a bullet under '## {DEV_HEADING}' in {NOTES_PATH}: what changed, in plain words for \
             users, with no decision, open item or requirement numbers"
        ));
    }
    for c in missing {
        problems.push(format!(
            "{c} is published to crates.io: add an entry for this change to crates/{c}/CHANGELOG.md"
        ));
    }
    problems.push(
        "or, if users cannot notice the change, put a line 'No user-visible change: <reason>' in the pull request \
         description. The check reads the description when the pull request is opened, on each push and when it \
         is marked ready for review; editing the description alone does not run it again"
            .to_string(),
    );
    problems
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .args(args)
        .current_dir(root)
        .output()
        .with_context(|| format!("running git {}", args.join(" ")))?;
    if !out.status.success() {
        bail!(
            "git {}: {}",
            args.join(" "),
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The check of a pull request from `base` to `head` in the repository at `root`: the changes are
/// taken from their merge base, so what reached `main` after the branch was made is not counted.
pub fn check_pr(root: &Path, base: &str, head: &str, body: &str) -> Result<Findings> {
    let merge_base = git(root, &["merge-base", base, head])?.trim().to_string();
    // NUL-separated, so a name Git would quote (`café.md`) is read as it is; no rename detection,
    // so a file moved out of a covered folder counts as removed from it.
    let status = git(
        root,
        &[
            "diff",
            "--name-status",
            "--no-renames",
            "-z",
            &merge_base,
            head,
        ],
    )?;
    let mut files = Vec::new();
    let mut fields = status.split('\0').filter(|f| !f.is_empty());
    while let (Some(kind), Some(path)) = (fields.next(), fields.next()) {
        // A published crate's deleted changelog is not an entry for the crate. Any other deleted
        // file, a CHANGELOG.md in an example project included, is a change like any other.
        if kind == "D"
            && FAMILY
                .iter()
                .any(|c| path == format!("crates/{c}/CHANGELOG.md"))
        {
            continue;
        }
        files.push(path.to_string());
    }
    let show = |rev: &str| git(root, &["show", &format!("{rev}:{NOTES_PATH}")]).unwrap_or_default();
    Ok(pr_problems(&files, &show(&merge_base), &show(head), body))
}

// --------------------------------------------------------------------------------- the release

/// Whether a section's lines hold written text: a line that is not blank, not a heading and not
/// inside an HTML comment (which can run over several lines).
fn has_written_text(lines: &[&str]) -> bool {
    let mut in_comment = false;
    for line in lines {
        let mut rest = *line;
        let mut text = String::new();
        loop {
            if in_comment {
                match rest.find("-->") {
                    Some(end) => {
                        in_comment = false;
                        rest = rest.get(end + 3..).unwrap_or("");
                    }
                    None => break,
                }
            } else {
                match rest.find("<!--") {
                    Some(start) => {
                        text.push_str(rest.get(..start).unwrap_or(""));
                        in_comment = true;
                        rest = rest.get(start + 4..).unwrap_or("");
                    }
                    None => {
                        text.push_str(rest);
                        break;
                    }
                }
            }
        }
        let text = text.trim();
        if !text.is_empty() && !text.starts_with('#') {
            return true;
        }
    }
    false
}

/// At a release: the version has its own section, written (not `start-release`'s draft), and the
/// Development version has no entries left.
pub fn release_problems(text: &str, version: &str) -> Findings {
    let lines: Vec<&str> = text.lines().collect();
    let mut problems = Findings::new();
    let section = sections(&lines)
        .into_iter()
        .find(|s| heading_version(&s.heading) == Some(version));
    match section {
        None => problems.push(format!(
            "the release notes have no section headed {version}"
        )),
        Some(s)
            if lines
                .get(s.start..s.end)
                .unwrap_or(&[])
                .iter()
                .any(|l| l.contains(DRAFT_MARKER)) =>
        {
            problems.push(format!(
                "the section for {version} is still the draft made by start-release: write it, then delete the \
                 draft comment"
            ));
        }
        Some(s) if !has_written_text(lines.get(s.start + 1..s.end).unwrap_or(&[])) => {
            problems.push(format!(
                "the section for {version} has nothing written in it: write what changed, the known limitations \
                 and the known issues (docs/releasing.md)"
            ));
        }
        Some(_) => {}
    }
    let left = development_entries(text).len();
    if left > 0 {
        // Once the version has a section (a release candidate was prepared, decision 0717 item 8),
        // `start-release` would refuse it: the command that adds to the section is the flag.
        let has_section = sections(&lines)
            .iter()
            .any(|s| heading_version(&s.heading) == Some(version));
        let command = if has_section {
            format!("cargo xtask changelog start-release {version} --into-existing")
        } else {
            "cargo xtask changelog start-release".to_string()
        };
        problems.push(format!(
            "the {DEV_HEADING} section still has {}: move them into the section for {version} ({command} does it)",
            plural_entries(left)
        ));
    }
    problems
}

/// Moves the Development version entries into a new draft `## <version>` section above the newest
/// release; the Development version keeps its heading and paragraphs.
pub fn start_release(text: &str, version: &str) -> Result<String> {
    let Some(key) = version_key(version) else {
        bail!("'{version}' is not a version (X.Y.Z)");
    };
    if let Some(latest) = latest_release(text)
        && version_key(&latest).is_some_and(|l| key <= l)
    {
        if latest == version {
            bail!(
                "{version} is not newer than the last release, {latest}: it has a section already; to add the \
                 {DEV_HEADING}'s entries to it, run start-release {version} --into-existing"
            );
        }
        bail!("{version} is not newer than the last release, {latest}");
    }
    let lines: Vec<&str> = text.lines().collect();
    let Some(dev) = dev_section(&lines) else {
        bail!("the release notes have no '## {DEV_HEADING}' section");
    };
    let groups = raw_groups(&lines, &dev);
    let spans: Vec<(usize, usize)> = groups.iter().flat_map(|g| g.spans.clone()).collect();
    let headings: Vec<usize> = groups
        .iter()
        .filter_map(|g| g.heading.as_ref().map(|(_, at)| *at))
        .collect();
    let reminder = lines
        .get(dev.start..dev.end)
        .unwrap_or(&[])
        .iter()
        .rev()
        .find(|l| l.starts_with("Generated G-code"))
        .map_or(REMINDER.to_string(), |l| (*l).to_string());

    // The entries and the section headings move; the rest of the section stays.
    let dropped =
        |i: usize| headings.contains(&i) || spans.iter().any(|&(a, b)| (a..b).contains(&i));
    let kept: Vec<String> = (dev.start..dev.end)
        .filter(|&i| !dropped(i))
        .filter_map(|i| lines.get(i).map(|l| (*l).to_string()))
        .collect();

    let mut new = vec![
        format!("## {version}"),
        String::new(),
        format!(
            "{DRAFT_MARKER}: made by cargo xtask changelog start-release. Write the release's summary, the known \
             limitations, the unconfirmed Makera Z1 values and the known issues (docs/releasing.md), edit the \
             changes below for users (in each section, the fixes may go last), then delete this comment. -->"
        ),
        String::new(),
    ];
    // Each section that holds entries moves whole, in page order; bullets above the first heading
    // go under "What has changed".
    let mut moved = 0;
    for g in groups.iter().filter(|g| !g.spans.is_empty()) {
        let heading = g
            .heading
            .as_ref()
            .map_or("### What has changed".to_string(), |(h, _)| {
                section_heading(h)
            });
        new.extend([heading, String::new()]);
        let moved_entries: Vec<String> = g.spans.iter().map(|&(a, b)| join(&lines, a, b)).collect();
        new.extend(fixes_last(moved_entries));
        new.push(String::new());
        moved += g.spans.len();
    }
    if moved == 0 {
        new.extend([
            "### What has changed".to_string(),
            String::new(),
            "- Nothing user-visible has changed since the last release.".to_string(),
        ]);
    }
    new.extend([String::new(), reminder, String::new()]);

    let to_strings = |a: usize, b: usize| -> Vec<String> {
        lines
            .get(a..b)
            .unwrap_or(&[])
            .iter()
            .map(|l| (*l).to_string())
            .collect()
    };
    let first = sections(&lines)
        .iter()
        .filter(|s| heading_version(&s.heading).is_some() || s.heading == DEV_HEADING)
        .map(|s| s.start)
        .min()
        .unwrap_or(dev.start);
    let out: Vec<String> = if first < dev.start {
        [
            to_strings(0, first),
            new,
            to_strings(first, dev.start),
            kept,
            to_strings(dev.end, lines.len()),
        ]
        .concat()
    } else {
        [
            to_strings(0, dev.start),
            new,
            kept,
            to_strings(dev.end, lines.len()),
        ]
        .concat()
    };
    let mut result = out.join("\n");
    while result.contains("\n\n\n") {
        result = result.replace("\n\n\n", "\n\n");
    }
    Ok(format!("{}\n", result.trim_end_matches('\n')))
}

/// The `### ` headings of the `## <version>` section `[start, end)` that name one of the
/// [`SECTIONS`], with their line and their place in the order.
fn known_headings(
    lines: &[&str],
    commented: &[bool],
    start: usize,
    end: usize,
) -> Vec<(usize, usize)> {
    (start..end)
        .filter(|&i| !commented.get(i).copied().unwrap_or(false))
        .filter_map(|i| {
            let name = lines.get(i)?.strip_prefix("### ")?.trim();
            SECTIONS.iter().position(|s| *s == name).map(|k| (i, k))
        })
        .collect()
}

/// For each line, whether it is hidden from the heading and entry lookups: part of an HTML comment
/// (the opening line, the lines between and the closing line) or of a fenced code block. A line
/// there that starts with `#` is no heading.
fn comment_mask(lines: &[&str]) -> Vec<bool> {
    let (commented, fenced) = masks(lines);
    commented.iter().zip(fenced).map(|(c, f)| *c || f).collect()
}

/// The generated line of a version section that has no entries (see [`start_release`]).
const NOTHING_LINE: &str = "- Nothing user-visible has changed since the last release.";

/// The lines of the section `from..to` to drop once entries are merged into it: the generated
/// "Nothing user-visible" line, which is untrue then, and the `### What has changed` heading it
/// stood alone under.
fn placeholder_lines(lines: &[&str], commented: &[bool], from: usize, to: usize) -> Vec<usize> {
    let Some(at) = (from..to).find(|&i| {
        !commented.get(i).copied().unwrap_or(false)
            && lines.get(i).is_some_and(|l| l.trim() == NOTHING_LINE)
    }) else {
        return Vec::new();
    };
    let mut drop = vec![at];
    let heading = (from..at)
        .rev()
        .find(|&i| lines.get(i).is_some_and(|l| l.starts_with('#')));
    let next = (at + 1..to).find(|&i| lines.get(i).is_some_and(|l| l.starts_with('#')));
    if let Some(h) = heading
        && lines
            .get(h)
            .is_some_and(|l| l.trim() == "### What has changed")
        && (h + 1..at).all(|i| lines.get(i).is_some_and(|l| is_blank(l)))
        && (at + 1..next.unwrap_or(to)).all(|i| {
            lines
                .get(i)
                .is_some_and(|l| is_blank(l) || l.starts_with("Generated G-code"))
        })
    {
        drop.push(h);
    }
    drop
}

/// The line after the last written line of the part that starts at `from` and ends before `to`.
fn after_last_written(lines: &[&str], from: usize, to: usize) -> usize {
    (from..to)
        .rev()
        .find(|&i| lines.get(i).is_some_and(|l| !is_blank(l)))
        .map_or(from, |i| i + 1)
}

/// Adds the Development version entries to the section that already stands for `version` (made
/// by [`start_release`] for a release candidate, decision 0717 item 8) and empties the
/// Development version, so the writer runs it again before the final tag.
///
/// An entry goes under the section of the same name, after the entries already there, in the
/// order it stands in the Development version (a section's fixes are not moved to its end again:
/// the writer, and the guide's build, put them last). A section the version has not got yet is
/// added in the order of [`SECTIONS`], among the sections the version has. The writer's own text,
/// and every other section, is not touched. The version must be the newest section; a version
/// without a section is for [`start_release`].
pub fn start_release_into(text: &str, version: &str) -> Result<String> {
    let Some(key) = version_key(version) else {
        bail!("'{version}' is not a version (X.Y.Z)");
    };
    let lines: Vec<&str> = text.lines().collect();
    let Some(dev) = dev_section(&lines) else {
        bail!("the release notes have no '## {DEV_HEADING}' section");
    };
    match latest_release(text) {
        Some(latest) if latest == version => {}
        Some(latest) if version_key(&latest).is_some_and(|l| key < l) => bail!(
            "{version} is not the newest section of the release notes, {latest}: only the newest can be added to"
        ),
        _ => bail!(
            "the release notes have no section for {version} yet: run start-release {version} without --into-existing"
        ),
    }
    let Some(target) = sections(&lines)
        .into_iter()
        .find(|s| heading_version(&s.heading) == Some(version))
    else {
        bail!("the release notes have no section for {version}");
    };
    let groups = raw_groups(&lines, &dev);
    let with_entries: Vec<&RawGroup> = groups.iter().filter(|g| !g.spans.is_empty()).collect();
    if with_entries.is_empty() {
        return Ok(format!("{}\n", text.trim_end_matches('\n')));
    }
    let spans: Vec<(usize, usize)> = groups.iter().flat_map(|g| g.spans.clone()).collect();
    let headings: Vec<usize> = groups
        .iter()
        .filter_map(|g| g.heading.as_ref().map(|(_, at)| *at))
        .collect();
    let commented = comment_mask(&lines);
    let placeholder = placeholder_lines(&lines, &commented, target.start + 1, target.end);
    let dropped = |i: usize| {
        headings.contains(&i)
            || placeholder.contains(&i)
            || spans.iter().any(|&(a, b)| (a..b).contains(&i))
    };
    let heading_at = |i: usize| {
        !commented.get(i).copied().unwrap_or(false)
            && lines.get(i).is_some_and(|l| l.starts_with('#'))
    };

    // What to insert before which line of the page.
    let mut inserts: Vec<(usize, Vec<String>)> = Vec::new();
    // The reminder line closing the section, which new sections go before.
    let closing = (target.start..target.end).find(|&i| {
        !commented.get(i).copied().unwrap_or(false)
            && lines
                .get(i)
                .is_some_and(|l| l.starts_with("Generated G-code"))
    });
    for g in with_entries {
        let name = g
            .heading
            .as_ref()
            .map_or("What has changed", |(h, _)| section_name(h))
            .to_string();
        let entries: Vec<String> = g.spans.iter().map(|&(a, b)| join(&lines, a, b)).collect();
        let heading_line = section_heading(&name);
        // The version's own section of this name, if it has one.
        let own = (target.start + 1..target.end).find(|&i| {
            !commented.get(i).copied().unwrap_or(false)
                && lines.get(i).is_some_and(|l| l.trim() == heading_line)
        });
        if let Some(h) = own {
            let next = (h + 1..target.end)
                .find(|&i| heading_at(i))
                .unwrap_or_else(|| closing.unwrap_or(target.end));
            inserts.push((after_last_written(&lines, h + 1, next), entries));
            continue;
        }
        let place = SECTIONS.iter().position(|s| *s == name);
        let known = known_headings(&lines, &commented, target.start + 1, target.end);
        let mut block = vec![heading_line, String::new()];
        block.extend(entries);
        block.push(String::new());
        let before =
            place.and_then(|k| known.iter().find(|(_, other)| *other > k).map(|(i, _)| *i));
        if let Some(at) = before {
            inserts.push((at, block));
        } else if let Some(&(last, _)) = known.last() {
            // After the last known section: before the next heading of any kind, or the reminder.
            let next = (last + 1..target.end)
                .find(|&i| heading_at(i))
                .unwrap_or_else(|| closing.unwrap_or(target.end));
            let at = after_last_written(&lines, last + 1, next);
            let mut lead = vec![String::new()];
            lead.extend(block);
            inserts.push((at, lead));
        } else {
            let at = closing.unwrap_or(target.end);
            inserts.push((at, block));
        }
    }

    let mut out: Vec<String> = Vec::new();
    for i in 0..=lines.len() {
        for (at, block) in &inserts {
            if *at == i {
                out.extend(block.iter().cloned());
            }
        }
        if let Some(line) = lines.get(i)
            && !dropped(i)
        {
            out.push((*line).to_string());
        }
    }
    let mut result = out.join("\n");
    while result.contains("\n\n\n") {
        result = result.replace("\n\n\n", "\n\n");
    }
    Ok(format!("{}\n", result.trim_end_matches('\n')))
}

pub fn read_notes(root: &Path) -> Result<String> {
    let path = root.join(NOTES_PATH);
    std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))
}

/// `start-release` on the page at `root`; returns how many entries moved.
pub fn start_release_file(root: &Path, version: &str, into_existing: bool) -> Result<usize> {
    let text = read_notes(root)?;
    let new = if into_existing {
        start_release_into(&text, version)?
    } else {
        start_release(&text, version)?
    };
    let path = root.join(NOTES_PATH);
    std::fs::write(&path, new).with_context(|| format!("writing {}", path.display()))?;
    Ok(development_entries(&text).len())
}

/// The text under the `### <heading>` heading of the `## <version>` section, up to the next
/// heading, without HTML comments; None when the section or the heading is missing.
pub fn version_subsection(text: &str, version: &str, heading: &str) -> Option<String> {
    let lines: Vec<&str> = text.lines().collect();
    let (commented, fenced) = masks(&lines);
    let section = sections(&lines)
        .into_iter()
        .find(|s| heading_version(&s.heading) == Some(version))?;
    let wanted = format!("### {heading}");
    let start = (section.start..section.end).find(|&i| {
        !commented.get(i).copied().unwrap_or(false)
            && lines.get(i).is_some_and(|l| l.trim() == wanted)
    })?;
    let mut body = Vec::new();
    for i in start + 1..section.end {
        if commented.get(i).copied().unwrap_or(false) {
            continue;
        }
        let line = lines.get(i).copied().unwrap_or("");
        if !fenced.get(i).copied().unwrap_or(false) && line.starts_with('#') {
            break;
        }
        body.push(line);
    }
    Some(trim_blank_edges(&body.join("\n")))
}

/// The text without its blank lines at both ends; the indentation of its first line stays, since
/// four spaces before backticks make indented code, not a fence.
pub fn trim_blank_edges(text: &str) -> String {
    let lines: Vec<&str> = text.lines().collect();
    let first = lines.iter().position(|l| !l.trim().is_empty());
    let last = lines.iter().rposition(|l| !l.trim().is_empty());
    match (first, last) {
        (Some(a), Some(b)) => lines
            .get(a..=b)
            .unwrap_or(&[])
            .join("\n")
            .trim_end()
            .to_string(),
        _ => String::new(),
    }
}

/// `check-release` on the page at `root`.
pub fn check_release(root: &Path, version: &str) -> Result<Findings> {
    Ok(release_problems(&read_notes(root)?, version))
}

/// For the command line: the number of entries, in words.
pub fn entries_in_words(n: usize) -> String {
    plural_entries(n)
}

#[cfg(test)]
mod tests;
