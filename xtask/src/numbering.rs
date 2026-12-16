// SPDX-License-Identifier: AGPL-3.0-or-later
//! Numbering checks: decision record numbers, open item IDs, schema numbers and the version
//! (decision 0130 and its follow-on, issue #1254).
//!
//! A pull request takes each of these numbers from the tree it branched from, so two pull
//! requests open at the same time can take the same one, and a merge of the second keeps
//! both without a conflict. These checks compare three trees: the pull request's head, the
//! merge base, and the current tip of the target branch.
//!
//! - [`check_numbers`]: a record file or open item ID the branch adds (absent at the merge
//!   base) must be absent on the target tip and above its highest number (issue #1254, check 2).
//! - [`check_schemas`]: a schema constant or the workspace version that the branch raises must
//!   be exactly one step above the **target tip's** value, never lowered, and a raised project
//!   or machine schema comes with its migration step.
//! - [`check_accepted`]: every decision record the branch adds or changes is accepted by the
//!   project owner (its Status line, its added lines, its row in the decision index).
//!
//! The checks are pure functions of [`Tree`] snapshots, so the unit tests need no repository.
//! The uniqueness of record numbers inside one tree is in `registers.rs`.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use anyhow::{Context, Result, bail};

use crate::Findings;
use crate::registers::{DECISION_INDEX, OPEN_ITEMS};

/// The folder of the decision records.
const DECISIONS: &str = "docs/decisions";

/// The workspace manifest, which holds the version.
const MANIFEST: &str = "Cargo.toml";

/// Open item IDs from here up are provisional numbers a branch wrote before it had a real one
/// (the register once held nine, OI-9921 to OI-9997); they are not part of the sequence.
const PROVISIONAL_IDS: u32 = 9000;

/// A schema constant raised by hand: what it is called in a message, where it is declared,
/// its name, and the prefix of the migration step a raise needs (`schema_30_to_31`), if the
/// migration is in the same file.
struct SchemaConstant {
    label: &'static str,
    path: &'static str,
    name: &'static str,
    /// The prefix of the migration function names, and the list that must register them.
    migration: Option<(&'static str, &'static str)>,
}

const SCHEMAS: &[SchemaConstant] = &[
    SchemaConstant {
        label: "project schema",
        path: "crates/openchuck-project/src/file.rs",
        name: "SCHEMA",
        migration: Some(("schema", "MIGRATIONS")),
    },
    SchemaConstant {
        label: "machine schema",
        path: "crates/openchuck-project/src/machines.rs",
        name: "MACHINE_SCHEMA",
        migration: Some(("machine", "MACHINE_MIGRATIONS")),
    },
    SchemaConstant {
        label: "tool library schema",
        path: "crates/openchuck-project/src/tools/library.rs",
        name: "LIBRARY_SCHEMA",
        migration: Some(("library", "LIBRARY_MIGRATIONS")),
    },
    SchemaConstant {
        label: "tool set schema",
        path: "crates/openchuck-project/src/tools/library.rs",
        name: "TOOL_SET_SCHEMA",
        migration: None,
    },
    SchemaConstant {
        label: "tool profile schema",
        path: "crates/openchuck-project/src/tools/profile_file.rs",
        name: "PROFILE_SCHEMA",
        migration: None,
    },
    SchemaConstant {
        label: "post definition schema",
        path: "crates/openchuck-post/src/definition.rs",
        name: "SCHEMA",
        migration: None,
    },
];

/// The files of one tree that the checks read.
#[derive(Default, Clone)]
pub struct Tree {
    /// Decision record files (`NNNN-title.md`) and their text.
    pub records: BTreeMap<String, String>,
    /// The decision index.
    pub index: String,
    /// The open-items register.
    pub open_items: String,
    /// The text of the files named in [`SCHEMAS`], and of the workspace manifest.
    pub sources: BTreeMap<String, String>,
}

/// The four-digit number at the start of a record file name.
fn record_number(file: &str) -> Option<u32> {
    let (number, _) = file.split_once('-')?;
    (number.len() == 4 && number.bytes().all(|b| b.is_ascii_digit()))
        .then(|| number.parse().ok())
        .flatten()
}

fn is_record_file(name: &str) -> bool {
    name.ends_with(".md") && record_number(name).is_some()
}

impl Tree {
    /// The working tree under `root`.
    pub fn from_dir(root: &Path) -> Result<Self> {
        let read = |path: &str| {
            std::fs::read_to_string(root.join(path)).with_context(|| format!("cannot read {path}"))
        };
        let mut tree = Self {
            index: read(DECISION_INDEX)?,
            open_items: read(OPEN_ITEMS)?,
            ..Self::default()
        };
        let dir = root.join(DECISIONS);
        for entry in std::fs::read_dir(&dir).with_context(|| format!("cannot read {DECISIONS}"))? {
            let name = entry?.file_name().to_string_lossy().into_owned();
            if is_record_file(&name) {
                tree.records
                    .insert(name.clone(), read(&format!("{DECISIONS}/{name}"))?);
            }
        }
        tree.read_sources(read)?;
        Ok(tree)
    }

    /// The tree of commit `rev` in the repository at `root`.
    pub fn from_git(root: &Path, rev: &str) -> Result<Self> {
        let read = |path: &str| git(root, &["show", &format!("{rev}:{path}")]);
        let mut tree = Self {
            index: read(DECISION_INDEX)?,
            open_items: read(OPEN_ITEMS)?,
            ..Self::default()
        };
        let listing = git(
            root,
            &[
                "ls-tree",
                "-z",
                "--name-only",
                rev,
                &format!("{DECISIONS}/"),
            ],
        )?;
        for line in listing.split('\0').filter(|l| !l.is_empty()) {
            let name = line.rsplit('/').next().unwrap_or(line);
            if is_record_file(name) {
                tree.records.insert(name.to_owned(), read(line)?);
            }
        }
        tree.read_sources(read)?;
        Ok(tree)
    }

    fn read_sources(&mut self, read: impl Fn(&str) -> Result<String>) -> Result<()> {
        let mut paths: Vec<&str> = SCHEMAS.iter().map(|s| s.path).collect();
        paths.push(MANIFEST);
        paths.sort_unstable();
        paths.dedup();
        for path in paths {
            // A file a tree does not have yet reads as missing, not as a failure.
            if let Ok(text) = read(path) {
                self.sources.insert(path.to_owned(), text);
            }
        }
        Ok(())
    }

    /// The record numbers present, each with the first file that has it.
    fn record_numbers(&self) -> BTreeMap<u32, &str> {
        let mut numbers = BTreeMap::new();
        for file in self.records.keys() {
            if let Some(n) = record_number(file) {
                numbers.entry(n).or_insert(file.as_str());
            }
        }
        numbers
    }

    /// The numeric open item IDs with the line of each (the `OI-C` numbers of the first closed
    /// items are not in the sequence).
    fn item_ids(&self) -> BTreeMap<u32, usize> {
        let mut ids = BTreeMap::new();
        for (index, line) in self.open_items.lines().enumerate() {
            let Some(rest) = line.strip_prefix("| OI-") else {
                continue;
            };
            let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
            if let Ok(n) = digits.parse() {
                ids.entry(n).or_insert(index + 1);
            }
        }
        ids
    }

    /// The value of a schema constant, and its line.
    fn schema(&self, constant: &SchemaConstant) -> Option<(i64, usize)> {
        let (value, line) = self.schema_text(constant)?;
        Some((value?, line))
    }

    /// The line of a schema constant that is declared but whose value cannot be read.
    fn schema_unreadable(&self, constant: &SchemaConstant) -> Option<usize> {
        let (value, line) = self.schema_text(constant)?;
        value.is_none().then_some(line)
    }

    /// The declaration of a schema constant: its value up to the first `;` (`None` when it is
    /// not a number), and its line.
    fn schema_text(&self, constant: &SchemaConstant) -> Option<(Option<i64>, usize)> {
        let text = strip_comments(self.sources.get(constant.path)?);
        let wanted = format!("const {}:", constant.name);
        text.lines().enumerate().find_map(|(index, line)| {
            let line = line.trim_start();
            let line = line.strip_prefix("pub ").unwrap_or(line);
            if !line.starts_with(&wanted) {
                return None;
            }
            let value = line
                .split_once('=')
                .map(|(_, rest)| rest.split(';').next().unwrap_or("").trim());
            Some((value.and_then(|v| v.parse().ok()), index + 1))
        })
    }

    /// The workspace version (`None` inside when it cannot be read) and its line; `None` when
    /// the manifest has no workspace version at all.
    fn version(&self) -> Option<(Option<Version>, usize)> {
        let text = self.sources.get(MANIFEST)?;
        let Ok(table) = text.parse::<toml::Table>() else {
            return Some((None, 1));
        };
        let value = table.get("workspace")?.get("package")?.get("version")?;
        let mut in_package = false;
        let line = text
            .lines()
            .position(|line| {
                let line = line.trim();
                if line.starts_with('[') {
                    in_package = line == "[workspace.package]";
                }
                in_package && line.starts_with("version")
            })
            .map_or(1, |index| index + 1);
        Some((value.as_str().and_then(Version::parse), line))
    }
}

/// A release version, `major.minor.patch`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Version(u64, u64, u64);

impl Version {
    fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.').map(|p| p.parse::<u64>());
        let version = Self(
            parts.next()?.ok()?,
            parts.next()?.ok()?,
            parts.next()?.ok()?,
        );
        parts.next().is_none().then_some(version)
    }

    /// The next patch, minor and major releases after this one.
    fn next(self) -> [Self; 3] {
        [
            Self(self.0, self.1, self.2 + 1),
            Self(self.0, self.1 + 1, 0),
            Self(self.0 + 1, 0, 0),
        ]
    }
}

impl std::fmt::Display for Version {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}.{}.{}", self.0, self.1, self.2)
    }
}

/// Decision record numbers and open item IDs that the branch adds (checks 1 and 2 of the issue;
/// the uniqueness of numbers inside one tree is checked by `registers.rs`).
pub fn check_numbers(base: &Tree, head: &Tree, target: &Tree) -> Findings {
    let mut findings = Findings::new();

    let base_numbers = base.record_numbers();
    let target_numbers = target.record_numbers();
    let head_numbers = head.record_numbers();
    let target_top = target_numbers.keys().next_back().copied().unwrap_or(0);
    for (number, file) in &head_numbers {
        let number = *number;
        if base_numbers.contains_key(&number) {
            continue;
        }
        // The next number that neither the target nor the branch uses.
        let next = (target_top + 1..)
            .find(|n| !head_numbers.contains_key(n))
            .unwrap_or(target_top + 1);
        if let Some(taken) = target_numbers.get(&number) {
            findings.push(format!(
                "{DECISIONS}/{file}: record number {number:04} is already taken on the target branch by {taken}; use {next:04}, the next free number"
            ));
        } else if number <= target_top {
            findings.push(format!(
                "{DECISIONS}/{file}: record number {number:04} is not above the target branch's highest, {target_top:04}; use {next:04}, the next free number"
            ));
        }
    }

    let base_ids = base.item_ids();
    let target_ids = target.item_ids();
    // Provisional IDs (9000 and up) were never in the sequence, so they do not set its top.
    let target_top = target_ids
        .keys()
        .rev()
        .find(|id| **id < PROVISIONAL_IDS)
        .copied()
        .unwrap_or(0);
    let head_ids = head.item_ids();
    for (id, line) in &head_ids {
        let (id, line) = (*id, *line);
        if base_ids.contains_key(&id) {
            continue;
        }
        let next = (target_top + 1..)
            .find(|n| !head_ids.contains_key(n))
            .unwrap_or(target_top + 1);
        if id >= PROVISIONAL_IDS {
            findings.push(format!(
                "{OPEN_ITEMS}:{line}: OI-{id} is a provisional ID; take the next free one, OI-{next}, from the sequence"
            ));
        } else if target_ids.contains_key(&id) {
            findings.push(format!(
                "{OPEN_ITEMS}:{line}: OI-{id} is already taken on the target branch; use OI-{next}, the next free ID"
            ));
        } else if id <= target_top {
            findings.push(format!(
                "{OPEN_ITEMS}:{line}: OI-{id} is not above the target branch's highest, OI-{target_top}; use OI-{next}, the next free ID"
            ));
        }
    }
    // An ID whose digits do not fit a number is reported, not dropped from the checks.
    let base_lines: std::collections::BTreeSet<&str> = base.open_items.lines().collect();
    for (index, line) in head.open_items.lines().enumerate() {
        if base_lines.contains(line) {
            continue;
        }
        let Some(rest) = line.strip_prefix("| OI-") else {
            continue;
        };
        let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
        if !digits.is_empty() && digits.parse::<u32>().is_err() {
            findings.push(format!(
                "{OPEN_ITEMS}:{}: OI-{digits} is not a usable ID (too many digits); take the next free one from the sequence",
                index + 1
            ));
        }
    }
    findings
}

/// The Rust text without its `//` and `/* */` comments (strings are not told apart; the
/// migration names searched for are not in strings).
fn strip_comments(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find("//").into_iter().chain(rest.find("/*")).min() {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        if rest.starts_with("//") {
            rest = rest.find('\n').map_or("", |end| &rest[end..]);
        } else {
            let end = rest.find("*/").map_or(rest.len(), |end| end + 2);
            // Keep the line breaks so that line numbers still match the file.
            out.extend(rest[..end].chars().filter(|c| *c == '\n'));
            rest = &rest[end..];
            out.push(' ');
        }
    }
    out.push_str(rest);
    out
}

/// Whether the last entry of the list `name` (a `const` array in `text`, comments already
/// removed) is `step`: the newest migration comes last, so a step prepended to the list, or
/// listed anywhere but at the end, is not registered in the order that migrates old files.
fn registers(text: &str, name: &str, step: &str) -> bool {
    let Some(at) = text.find(&format!("const {name}")) else {
        return false;
    };
    let declaration = text[at..].split("];").next().unwrap_or("");
    let Some((_, list)) = declaration.split_once('=') else {
        return false;
    };
    let list = list.split_once('[').map_or(list, |(_, inner)| inner);
    list.rsplit(',')
        .map(str::trim)
        .find(|entry| !entry.is_empty())
        .and_then(|entry| {
            entry
                .rsplit(|c: char| !(c.is_alphanumeric() || c == '_'))
                .find(|word| !word.is_empty())
        })
        == Some(step)
}

/// Schema numbers and the version (check 4 of the issue): raised by one step from the target
/// branch's value, never lowered, and a raised project or machine schema has its migration.
pub fn check_schemas(base: &Tree, head: &Tree, target: &Tree) -> Findings {
    let mut findings = Findings::new();
    for constant in SCHEMAS {
        if let Some(line) = head.schema_unreadable(constant) {
            findings.push(format!(
                "{}:{line}: {} is declared but its value cannot be read; write it as `= <number>;`",
                constant.path, constant.label
            ));
            continue;
        }
        let (Some((now, line)), Some((was, _))) = (head.schema(constant), base.schema(constant))
        else {
            continue;
        };
        if now == was {
            continue;
        }
        let tip = target.schema(constant).map_or(was, |(v, _)| v);
        let at = format!("{}:{line}", constant.path);
        let label = constant.label;
        if now < was {
            findings.push(format!(
                "{at}: {label} is lowered from {was} to {now}; a schema number only goes up"
            ));
        } else if now <= tip {
            findings.push(format!(
                "{at}: {label} {now} is already taken on the target branch; use {}",
                tip + 1
            ));
        } else if now > tip + 1 {
            findings.push(format!(
                "{at}: {label} is raised from {tip} to {now}; raise it one step at a time, to {}",
                tip + 1
            ));
        } else if let Some((prefix, list)) = constant.migration {
            let step = format!("{prefix}_{}_to_{now}", now - 1);
            let text = strip_comments(head.sources.get(constant.path).map_or("", String::as_str));
            let text = text.as_str();
            if !text.contains(&format!("fn {step}(")) {
                findings.push(format!(
                    "{at}: {label} {now} has no migration from {}: add `{step}` and its test",
                    now - 1
                ));
            } else if !registers(text, list, &step) {
                findings.push(format!(
                    "{at}: {label} {now} has `{step}` but {list} does not list it as its last entry, so old files would not be migrated in order"
                ));
            }
        }
    }

    let head_version = head.version();
    if let Some((None, line)) = head_version {
        findings.push(format!(
            "{MANIFEST}:{line}: the workspace version cannot be read; write it as `version = \"major.minor.patch\"`"
        ));
    } else if let (Some((Some(now), line)), Some((Some(was), _))) = (head_version, base.version())
        && now != was
    {
        let tip = target.version().and_then(|(v, _)| v).unwrap_or(was);
        let at = format!("{MANIFEST}:{line}");
        let options = tip.next().map(|v| v.to_string()).join(", ");
        if now < was {
            findings.push(format!(
                "{at}: the workspace version is lowered from {was} to {now}; a version only goes up"
            ));
        } else if now <= tip {
            findings.push(format!(
                "{at}: version {now} is already taken on the target branch; use one of {options}"
            ));
        } else if !tip.next().contains(&now) {
            findings.push(format!(
                "{at}: version {now} is more than one release after the target branch's {tip}; use one of {options}"
            ));
        }
    }
    findings
}

/// Wordings that say a record, or a part of one, still waits for the project owner (or was
/// not accepted).
const NOT_YET: &[&str] = &[
    "not accepted",
    "not yet accepted",
    "not been accepted",
    "not yet reviewed",
    "not reviewed",
    "has not reviewed",
    "awaiting the project owner",
    "awaiting the owner",
    "awaiting review",
    "for the project owner's review",
    "for the project owner\u{2019}s review",
    "pending the project owner",
    "pending review",
    "awaits the owner",
    "awaits the project owner",
    "waits for the owner",
    "waiting for the owner",
    "waits for the project owner",
    "waiting for the project owner",
];

/// Bold labels that start a dated follow-up appended to a Status line ("**Added 13 Dec 2026:**").
const FOLLOW_UP_LABELS: &[&str] = &["**added", "**amended", "**updated", "**follow-up"];

/// The lower-case text of a line without its history: what follows "Originally:" is what the
/// record said before the owner accepted it, up to a dated follow-up label, which is judged.
fn current(text: &str) -> String {
    let lower = text.to_lowercase();
    let Some((now, history)) = lower.split_once("originally:") else {
        return lower;
    };
    let follow_up = FOLLOW_UP_LABELS
        .iter()
        .filter_map(|label| history.find(label))
        .chain(plain_follow_up(history))
        .chain(second_proposed(history))
        .min();
    match follow_up {
        Some(at) => format!("{now}{}", &history[at..]),
        None => now.to_owned(),
    }
}

/// Where an unbolded dated follow-up label ("Added 13 Dec 2026", "Follow-up on 13 Dec") starts in
/// the history text: a label word at the start of a sentence, followed by a date.
fn plain_follow_up(history: &str) -> Option<usize> {
    ["added", "amended", "updated", "follow-up"]
        .iter()
        .flat_map(|word| history.match_indices(word))
        .filter(|&(at, word)| {
            let before = history[..at].trim_end_matches(' ');
            let starts = before.is_empty() || before.ends_with(['.', '*', ';', ':', ',']);
            let after = history[at + word.len()..].trim_start_matches([' ', ':']);
            let after = after
                .strip_prefix("on ")
                .or_else(|| after.strip_prefix("of "))
                .unwrap_or(after);
            starts && after.starts_with(|c: char| c.is_ascii_digit())
        })
        .map(|(at, _)| at)
        .min()
}

/// Where a second "Proposed by lane" starts in the history text. The first one is the record's
/// original Status; a second one is a follow-up that was added later, whatever it is labelled.
fn second_proposed(history: &str) -> Option<usize> {
    history
        .match_indices("proposed by lane")
        .nth(1)
        .map(|(at, _)| at)
}

fn says_not_yet(lower: &str) -> bool {
    NOT_YET.iter().any(|phrase| lower.contains(phrase))
}

/// Whether a line (already lower-cased, without its history) says the owner accepted it, and
/// does not also say that something waits.
fn says_accepted(lower: &str) -> bool {
    lower.contains("accepted by the project owner") && !says_not_yet(lower)
}

/// Whether a Status text is an accepted one. The whole text is judged: it starts with Accepted
/// or Superseded by, or says the project owner accepted it ("Proposed by lane X. Accepted by the
/// project owner on ..."); nothing in it says that a part waits for the owner, and nothing after
/// the acceptance is Proposed. What follows "Originally:" is history and is not judged.
fn status_is_accepted(status: &str) -> bool {
    let lower = current(status.trim());
    if says_not_yet(&lower) {
        return false;
    }
    let start = if lower.starts_with("accepted") {
        "accepted".len()
    } else if lower.starts_with("superseded by") {
        "superseded by".len()
    } else if let Some(at) = lower.find("accepted by the project owner") {
        at + "accepted by the project owner".len()
    } else {
        return false;
    };
    let rest = &lower[start..];
    let rest = match first_date(&lower) {
        Some(accepted_on) => drop_attributions(rest, accepted_on),
        None => rest.to_owned(),
    };
    !says_proposed(&rest)
}

/// A date as (year, month, day) from "10 dec 2026" (lower case), for comparing.
fn parse_date(text: &str) -> Option<(u32, u32, u32)> {
    let mut words = text.split_whitespace();
    let day = words.next()?.parse().ok()?;
    let month = words
        .next()?
        .trim_matches(|c: char| !c.is_alphanumeric())
        .get(..3)?;
    let month = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ]
    .iter()
    .position(|m| *m == month)? as u32
        + 1;
    let year = words
        .next()?
        .trim_matches(|c: char| !c.is_ascii_digit())
        .parse()
        .ok()?;
    Some((year, month, day))
}

/// The first date in lower-case text.
fn first_date(lower: &str) -> Option<(u32, u32, u32)> {
    let starts = lower
        .char_indices()
        .filter(|(i, c)| {
            c.is_ascii_digit() && !lower[..*i].ends_with(|p: char| p.is_alphanumeric())
        })
        .map(|(i, _)| i);
    starts.into_iter().find_map(|i| parse_date(&lower[i..]))
}

/// The text without its historical attributions: "proposed by lane X on <date>" with a date that
/// is not after the day the owner accepted is who proposed the record and when, not a pending
/// follow-up. An undated one, or one dated after the acceptance, stays.
fn drop_attributions(text: &str, accepted_on: (u32, u32, u32)) -> String {
    const MARK: &str = "proposed by lane";
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(MARK) {
        out.push_str(&rest[..at]);
        let after = &rest[at + MARK.len()..];
        // "proposed by lane <name> on <date>"
        let dated = after
            .trim_start()
            .split_once(char::is_whitespace)
            .and_then(|(_, tail)| tail.trim_start().strip_prefix("on "))
            .and_then(|date| parse_date(date).map(|d| (date, d)));
        match dated {
            Some((date, d)) if d <= accepted_on => {
                // Skip the three words of the date.
                let mut end = 0;
                for _ in 0..3 {
                    let tail = &date[end..];
                    let skipped = tail.len() - tail.trim_start().len();
                    let word = tail
                        .trim_start()
                        .split(char::is_whitespace)
                        .next()
                        .unwrap_or("");
                    end += skipped + word.len();
                }
                rest = &date[end..];
            }
            _ => {
                out.push_str(MARK);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

/// Whether an added line still waits for the project owner: it says so, or it is a Proposed
/// line, heading or follow-up, and does not say the owner accepted it. History after
/// "Originally:" is not judged.
fn awaits_owner(line: &str) -> bool {
    let lower = current(line);
    // A Markdown heading marker is not part of what the heading says.
    let lower = match lower.trim_start().strip_prefix('#') {
        Some(rest) => rest.trim_start_matches('#').trim_start().to_owned(),
        None => lower,
    };
    let plain = lower
        .trim()
        .trim_start_matches(['-', '*', ' '])
        .trim_start_matches("status:")
        .trim_start_matches(['*', ' ']);
    if says_not_yet(&lower) {
        return true;
    }
    !says_accepted(&lower) && (plain.starts_with("proposed") || says_proposed(&lower))
}

/// Whether lower-case text marks something as Proposed: "Proposed by lane X", or a sentence or
/// label that starts with "Proposed". Ordinary prose ("proposed by the coordinator", "is
/// proposed in Q3") is not a pending marker.
fn says_proposed(lower: &str) -> bool {
    lower.contains("proposed by lane")
        || lower
            .split(['.', ':', '*', ';', ',', '(', ')'])
            .any(|part| part.trim().starts_with("proposed"))
}

/// The Status line of a record and its line number.
fn status_line(text: &str) -> Option<(usize, &str)> {
    text.lines()
        .enumerate()
        .find_map(|(i, l)| Some((i + 1, l.strip_prefix("- **Status:**")?.trim())))
}

/// Every record the branch adds or changes is accepted (check 3 of the issue).
pub fn check_accepted(base: &Tree, head: &Tree) -> Findings {
    let mut findings = Findings::new();
    for (file, text) in &head.records {
        let before = base.records.get(file);
        if before.is_some_and(|b| b == text) {
            continue;
        }
        let at = |line: usize| format!("{DECISIONS}/{file}:{line}");
        match status_line(text) {
            Some((line, status)) if !status_is_accepted(status) => findings.push(format!(
                "{}: the Status is not accepted yet; a pull request that adds or changes a record waits for the project owner to accept it (Status: \"Accepted by the project owner on <date>\")",
                at(line)
            )),
            Some(_) => {}
            None => findings.push(format!("{}: the record has no `- **Status:**` line", at(1))),
        }
        let first_status = status_line(text).map(|(line, _)| line);
        // A line is added when it occurs more often than before, so a new line equal to a
        // historical one is still checked.
        let mut old: BTreeMap<&str, usize> = BTreeMap::new();
        for line in before.map_or("", String::as_str).lines() {
            *old.entry(line).or_default() += 1;
        }
        for (index, line) in text.lines().enumerate() {
            let known = old.get_mut(line).is_some_and(|n| {
                let seen = *n > 0;
                *n = n.saturating_sub(1);
                seen
            });
            if !known && awaits_owner(line) && Some(index + 1) != first_status {
                findings.push(format!(
                    "{}: an added line still waits for the project owner (\"{}\"); say \"Accepted by the project owner on <date>\" once they have",
                    at(index + 1),
                    line.trim().chars().take(60).collect::<String>()
                ));
            }
        }
        let Some(number) = record_number(file) else {
            continue;
        };
        let prefix = format!("| [{number:04}](");
        if let Some(row) = head.index.lines().find(|l| l.starts_with(&prefix)) {
            let last = row
                .trim_end()
                .trim_end_matches('|')
                .rsplit('|')
                .next()
                .unwrap_or("");
            // Judged like the Status line: what follows "Originally:" is history.
            let lower = current(last);
            if says_not_yet(&lower) {
                findings.push(format!(
                    "{DECISION_INDEX}: the row of record {number:04} still waits for the project owner (it says \"not yet\", \"not accepted\" or that the owner awaits)"
                ));
            } else if !(lower.contains("accepted") || lower.contains("superseded")) {
                findings.push(format!(
                    "{DECISION_INDEX}: the row of record {number:04} does not say Accepted"
                ));
            }
        }
    }
    findings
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

/// The trees to compare: the head (the working tree unless `head` names a commit), the merge
/// base of the head and `target`, and the tip of `target`. On a push to the target itself (the
/// head is the merge base) the previous commit stands for both. `None` when `target` is not
/// available, as in a checkout without it.
pub fn trees(
    root: &Path,
    head: Option<&str>,
    target: &str,
    before: Option<&str>,
) -> Result<Option<[Tree; 3]>> {
    let rev = |name: &str| {
        git(
            root,
            &["rev-parse", "--verify", &format!("{name}^{{commit}}")],
        )
    };
    let Ok(tip) = rev(target) else {
        return Ok(None);
    };
    let tip = tip.trim().to_owned();
    let head_rev = rev(head.unwrap_or("HEAD"))?.trim().to_owned();
    let mut base = git(root, &["merge-base", &head_rev, &tip])?
        .trim()
        .to_owned();
    let mut tip_rev = tip;
    // A push to the target: the commit the branch stood at before the push is the base and the
    // tip, so every commit of a multi-commit push is checked, not only the last one. A new
    // branch (all-zero `before`) or a commit this clone lacks falls back to the parent.
    let before = before.filter(|b| !b.is_empty() && !b.bytes().all(|c| c == b'0'));
    let before = before
        .and_then(|b| rev(b).ok())
        .map(|b| b.trim().to_owned());
    if head.is_some()
        && let Some(before) = before
        && before != head_rev
    {
        base = before.clone();
        tip_rev = before;
    } else if head.is_some() && base == head_rev {
        let Ok(parent) = rev(&format!("{head_rev}^")) else {
            return Ok(None);
        };
        base = parent.trim().to_owned();
        tip_rev = base.clone();
    }
    let head_tree = match head {
        Some(_) => Tree::from_git(root, &head_rev)?,
        None => Tree::from_dir(root)?,
    };
    Ok(Some([
        Tree::from_git(root, &base)?,
        head_tree,
        Tree::from_git(root, &tip_rev)?,
    ]))
}

/// The record numbers, open item IDs, schema numbers and version of the head against the base and
/// the target tip.
pub fn check(
    root: &Path,
    head: Option<&str>,
    target: &str,
    before: Option<&str>,
) -> Result<Findings> {
    let Some([base, head, tip]) = trees(root, head, target, before)? else {
        eprintln!("numbering: {target} is not available here, so the history checks are skipped");
        return Ok(Findings::new());
    };
    let mut findings = check_numbers(&base, &head, &tip);
    findings.extend(check_schemas(&base, &head, &tip));
    Ok(findings)
}

/// The pull request number in a merge queue branch name,
/// `refs/heads/gh-readonly-queue/<base branch>/pr-<number>-<commit>`; `None` for any other ref.
pub fn queue_pull_request(queue_ref: &str) -> Option<u32> {
    let (before, last) = queue_ref.rsplit_once('/')?;
    let before = before.strip_prefix("refs/heads/").unwrap_or(before);
    if !before.starts_with("gh-readonly-queue/") {
        return None;
    }
    let (number, commit) = last.strip_prefix("pr-")?.split_once('-')?;
    if commit.is_empty() || !number.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    number.parse().ok()
}

/// The head commit of the pull request a merge queue branch was built for, fetched from
/// `origin` (GitHub keeps it at `refs/pull/<number>/head`). An error when the ref is not a queue
/// branch or the head cannot be fetched, so a queue run never passes for want of it.
pub fn queue_change(root: &Path, queue_ref: &str) -> Result<String> {
    let Some(number) = queue_pull_request(queue_ref) else {
        bail!(
            "`{queue_ref}` is not a merge queue branch (gh-readonly-queue/<base>/pr-<number>-<commit>)"
        );
    };
    let local = "refs/xtask/queue-change";
    git(
        root,
        &[
            "fetch",
            "--quiet",
            "--no-tags",
            "origin",
            &format!("+refs/pull/{number}/head:{local}"),
        ],
    )
    .with_context(|| format!("fetching the head of pull request {number}"))?;
    Ok(git(
        root,
        &["rev-parse", "--verify", &format!("{local}^{{commit}}")],
    )?
    .trim()
    .to_owned())
}

/// The numbering checks of a merge queue run (decision 0764). The queue commit holds the entries
/// ahead of it, so a schema number or version that an entry ahead also took looks unchanged
/// there. The queued pull request is checked at its own head instead, as its pull request run
/// checked it, with the commit the queue commit was built on as the target.
pub fn check_queued(root: &Path, queue_ref: &str, built_on: Option<&str>) -> Result<Findings> {
    let Some(built_on) = built_on.filter(|b| !b.is_empty()) else {
        bail!("a merge queue run needs --before, the commit the queue commit was built on");
    };
    let head = queue_change(root, queue_ref)?;
    if trees(root, Some(&head), built_on, None)?.is_none() {
        bail!("commit {built_on}, which the queue commit was built on, is not in this clone");
    }
    check(root, Some(&head), built_on, None)
}

/// Every record the head adds or changes (against the merge base) is accepted.
pub fn check_records_accepted(
    root: &Path,
    head: Option<&str>,
    target: &str,
    before: Option<&str>,
) -> Result<Findings> {
    let Some([base, head, _]) = trees(root, head, target, before)? else {
        eprintln!("accepted: {target} is not available here, so the records are not compared");
        return Ok(Findings::new());
    };
    Ok(check_accepted(&base, &head))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree(records: &[u32], ois: &[u32], schema: i64, version: &str) -> Tree {
        let mut t = Tree::default();
        for n in records {
            t.records.insert(
                format!("{n:04}-title.md"),
                format!("# {n:04}\n\n- **Status:** Accepted by the project owner on 1 Dec 2026.\n"),
            );
            t.index
                .push_str(&format!("| [{n:04}]({n:04}-title.md) | T | Accepted |\n"));
        }
        t.open_items = ois
            .iter()
            .map(|n| format!("| OI-{n} | An item | 0001 | open | | |\n"))
            .collect();
        t.sources.insert(
            "crates/openchuck-project/src/file.rs".into(),
            format!(
                "pub const SCHEMA: i64 = {schema};\nconst MIGRATIONS: &[Migration] = &[schema_{0}_to_{schema}];\nfn schema_{0}_to_{schema}(x: u8) {{}}\n",
                schema - 1
            ),
        );
        t.sources.insert(
            MANIFEST.into(),
            format!("[workspace]\n[workspace.package]\nversion = \"{version}\"\n"),
        );
        t
    }

    // A new record number that main has given out since the branch started.
    #[test]
    fn a_new_record_number_main_already_has_is_found() {
        let base = tree(&[759], &[], 31, "0.90.0");
        let mut head = base.clone();
        head.records.insert("0760-x.md".into(), String::new());
        let target = tree(&[759, 760], &[], 31, "0.90.0");
        let f = check_numbers(&base, &head, &target);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("0760-x.md"), "{f:?}");
        assert!(
            f[0].contains("already taken") && f[0].contains("use 0761"),
            "{f:?}"
        );
    }

    #[test]
    fn a_new_record_number_below_mains_highest_is_found_even_if_unused() {
        let base = tree(&[759], &[], 31, "0.90.0");
        let mut head = base.clone();
        head.records.insert("0755-x.md".into(), String::new());
        let target = tree(&[759, 761], &[], 31, "0.90.0");
        let f = check_numbers(&base, &head, &target);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("not above") && f[0].contains("0761") && f[0].contains("use 0762"),
            "{f:?}"
        );
    }

    #[test]
    fn a_new_record_above_mains_highest_and_an_old_one_pass() {
        let base = tree(&[758, 759], &[], 31, "0.90.0");
        let mut head = base.clone();
        head.records.insert("0760-x.md".into(), String::new());
        // Main has moved on without taking 0760; a record of the base need not be above anything.
        let target = tree(&[758, 759], &[], 31, "0.90.0");
        assert!(check_numbers(&base, &head, &target).is_empty());
        let target = tree(&[758, 759, 760], &[], 31, "0.90.0");
        let head = base.clone();
        assert!(check_numbers(&base, &head, &target).is_empty());
    }

    #[test]
    fn a_new_open_item_main_has_or_a_provisional_one_is_found() {
        let base = tree(&[], &[2345], 31, "0.90.0");
        let mut head = tree(&[], &[2345, 2346], 31, "0.90.0");
        let target = tree(&[], &[2345, 2346], 31, "0.90.0");
        let f = check_numbers(&base, &head, &target);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("OI-2346 is already taken") && f[0].contains("use OI-2347"));
        head = tree(&[], &[2345, 9921], 31, "0.90.0");
        let f = check_numbers(&base, &head, &target);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("OI-9921") && f[0].contains("provisional"),
            "{f:?}"
        );
        // Below main's highest, though unused on main: not above the highest.
        let head = tree(&[], &[2345, 2300], 31, "0.90.0");
        let f = check_numbers(&base, &head, &target);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("OI-2300 is not above") && f[0].contains("use OI-2347"),
            "{f:?}"
        );
        let head = tree(&[], &[2345, 2347], 31, "0.90.0");
        assert!(check_numbers(&base, &head, &target).is_empty());
    }

    #[test]
    fn a_new_oi_above_main_with_the_c_numbers_ignored() {
        let base = tree(&[], &[5], 31, "0.90.0");
        let mut head = base.clone();
        head.open_items
            .push_str("| OI-C1 | Adoption | 0002 | d | e |\n| OI-6 | n | 1 | open | | |\n");
        assert!(check_numbers(&base, &head, &base).is_empty());
    }

    #[test]
    fn a_schema_raised_by_one_from_main_passes() {
        let base = tree(&[], &[], 31, "0.90.0");
        let head = tree(&[], &[], 32, "0.90.0");
        assert!(check_schemas(&base, &head, &base).is_empty());
        // Unchanged on the branch while main moved: pass.
        let target = tree(&[], &[], 32, "0.90.0");
        assert!(check_schemas(&base, &base, &target).is_empty());
    }

    #[test]
    fn a_schema_main_overtook_is_found() {
        let base = tree(&[], &[], 31, "0.90.0");
        let head = tree(&[], &[], 32, "0.90.0");
        let target = tree(&[], &[], 32, "0.90.0");
        let f = check_schemas(&base, &head, &target);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("project schema 32 is already taken") && f[0].contains("use 33"));
        assert!(f[0].starts_with("crates/openchuck-project/src/file.rs:1:"));
        // Bumping to 33 with its migration passes.
        let head = tree(&[], &[], 33, "0.90.0");
        assert!(check_schemas(&base, &head, &target).is_empty());
    }

    #[test]
    fn a_schema_lowered_or_skipped_is_found() {
        let base = tree(&[], &[], 31, "0.90.0");
        let f = check_schemas(&base, &tree(&[], &[], 30, "0.90.0"), &base);
        assert!(f[0].contains("lowered from 31 to 30"), "{f:?}");
        let f = check_schemas(&base, &tree(&[], &[], 33, "0.90.0"), &base);
        assert!(
            f[0].contains("raised from 31 to 33") && f[0].contains("to 32"),
            "{f:?}"
        );
    }

    #[test]
    fn a_raised_schema_needs_its_migration() {
        let base = tree(&[], &[], 31, "0.90.0");
        let mut head = tree(&[], &[], 32, "0.90.0");
        let file = head
            .sources
            .get_mut("crates/openchuck-project/src/file.rs")
            .unwrap();
        *file = "pub const SCHEMA: i64 = 32;\n".into();
        let f = check_schemas(&base, &head, &base);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("no migration from 31") && f[0].contains("schema_31_to_32"));
    }

    #[test]
    fn a_migration_that_is_not_in_the_list_is_found() {
        let path = "crates/openchuck-project/src/file.rs";
        let base = tree(&[], &[], 31, "0.90.0");
        let mut head = tree(&[], &[], 32, "0.90.0");
        let unlisted = "pub const SCHEMA: i64 = 32;\nconst MIGRATIONS: &[Migration] = &[\n    schema_30_to_31,\n];\nfn schema_31_to_32() {}\n";
        head.sources.insert(path.into(), unlisted.into());
        let f = check_schemas(&base, &head, &base);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("MIGRATIONS does not list it") && f[0].contains("schema_31_to_32"));
        head.sources.insert(
            path.into(),
            unlisted.replace("schema_30_to_31,", "schema_30_to_31,\n    schema_31_to_32,"),
        );
        assert!(check_schemas(&base, &head, &base).is_empty());
    }

    #[test]
    fn a_new_migration_must_be_the_last_entry_of_each_list() {
        let cases = [
            (
                "crates/openchuck-project/src/file.rs",
                "SCHEMA",
                "MIGRATIONS",
                "schema",
            ),
            (
                "crates/openchuck-project/src/machines.rs",
                "MACHINE_SCHEMA",
                "MACHINE_MIGRATIONS",
                "machine",
            ),
            (
                "crates/openchuck-project/src/tools/library.rs",
                "LIBRARY_SCHEMA",
                "LIBRARY_MIGRATIONS",
                "library",
            ),
        ];
        for (path, constant, list, prefix) in cases {
            let source = |n: i64, entries: &str| {
                format!(
                    "pub const {constant}: i64 = {n};\nconst {list}: &[Migration] = &[{entries}];\nfn {prefix}_{}_to_{n}() {{}}\n",
                    n - 1
                )
            };
            let old = format!("{prefix}_1_to_2, {prefix}_2_to_3");
            let mut base = Tree::default();
            base.sources.insert(path.into(), source(3, &old));
            let mut head = base.clone();
            let new = format!("{prefix}_3_to_4");
            head.sources
                .insert(path.into(), source(4, &format!("{new}, {old}")));
            let f = check_schemas(&base, &head, &base);
            assert_eq!(f.len(), 1, "{prefix} prepended: {f:?}");
            assert!(f[0].contains("last entry"), "{f:?}");
            head.sources
                .insert(path.into(), source(4, &format!("{old}, {new}")));
            assert!(check_schemas(&base, &head, &base).is_empty(), "{prefix}");
            head.sources
                .insert(path.into(), source(4, &format!("{old},\n    {new},\n")));
            assert!(
                check_schemas(&base, &head, &base).is_empty(),
                "{prefix} trailing comma"
            );
        }
    }

    #[test]
    fn a_commented_out_schema_declaration_is_not_the_schema() {
        let base = tree(&[], &[], 31, "0.90.0");
        let mut head = tree(&[], &[], 32, "0.90.0");
        head.sources.insert(
            PROJECT_FILE.into(),
            "// pub const SCHEMA: i64 = 99;\n/* pub const SCHEMA: i64 = 98;\n*/\npub const SCHEMA: i64 = 32; // live\nconst MIGRATIONS: &[Migration] = &[schema_31_to_32];\nfn schema_31_to_32() {}\n".into(),
        );
        assert!(check_schemas(&base, &head, &base).is_empty());
        // The line number is the live declaration's line in the file.
        head.sources.insert(
            PROJECT_FILE.into(),
            "// pub const SCHEMA: i64 = 99;\n/* a\nb */\npub const SCHEMA: i64 = 40;\n".into(),
        );
        let f = check_schemas(&base, &head, &base);
        assert!(f[0].contains("file.rs:4:"), "{f:?}");
    }

    #[test]
    fn a_suggested_number_is_unused_in_the_branch_too() {
        let base = tree(&[759], &[], 31, "0.90.0");
        let mut head = base.clone();
        head.records.insert("0760-x.md".into(), String::new());
        head.records.insert("0761-y.md".into(), String::new());
        let target = tree(&[759, 760], &[], 31, "0.90.0");
        let f = check_numbers(&base, &head, &target);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("use 0762"), "{f:?}");

        let base = tree(&[], &[10], 31, "0.90.0");
        let head = tree(&[], &[10, 11, 12], 31, "0.90.0");
        let target = tree(&[], &[10, 11], 31, "0.90.0");
        let f = check_numbers(&base, &head, &target);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("OI-11") && f[0].contains("use OI-13"),
            "{f:?}"
        );
    }

    #[test]
    fn an_open_item_id_too_large_for_a_number_is_reported() {
        let base = tree(&[], &[10], 31, "0.90.0");
        let mut head = base.clone();
        head.open_items.push_str(
            "| OI-99999999999 | Huge | 0001 | open | | |\n| OI-C12 | Old | 0001 | closed | | |\n",
        );
        let f = check_numbers(&base, &head, &base);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("OI-99999999999") && f[0].contains(":2:"),
            "{f:?}"
        );
        // Already in the base: not reported again.
        assert!(check_numbers(&head, &head, &head).is_empty());
    }

    #[test]
    fn a_proposed_markdown_heading_on_an_accepted_record_is_pending() {
        let base = with_record("0277-x.md", OLD, "| [0277](0277-x.md) | T | Accepted |\n");
        for added in [
            "## Proposed",
            "### Proposed by lane X",
            "# Proposed follow-up",
        ] {
            let head = with_record("0277-x.md", &format!("{OLD}\n{added}\n"), &base.index);
            assert_eq!(check_accepted(&base, &head).len(), 1, "{added}");
        }
        for added in [
            "## Verification",
            "### The rule proposed by the coordinator",
            "# Accepted by the project owner on 1 Dec 2026",
        ] {
            let head = with_record("0277-x.md", &format!("{OLD}\n{added}\n"), &base.index);
            assert!(check_accepted(&base, &head).is_empty(), "{added}");
        }
    }

    #[test]
    fn the_library_schema_needs_its_listed_migration() {
        let path = "crates/openchuck-project/src/tools/library.rs";
        let source = |n: i64, list: &str| {
            format!(
                "pub const LIBRARY_SCHEMA: i64 = {n};\nconst LIBRARY_MIGRATIONS: [Migration; 2] = [{list}];\nfn library_{}_to_{n}() {{}}\n",
                n - 1
            )
        };
        let mut base = Tree::default();
        base.sources
            .insert(path.into(), source(3, "a, library_2_to_3"));
        let mut head = base.clone();
        head.sources
            .insert(path.into(), source(4, "a, library_2_to_3"));
        let f = check_schemas(&base, &head, &base);
        assert!(
            f[0].contains("LIBRARY_MIGRATIONS does not list it") && f[0].contains("library_3_to_4"),
            "{f:?}"
        );
        head.sources
            .insert(path.into(), "pub const LIBRARY_SCHEMA: i64 = 4;\n".into());
        let f = check_schemas(&base, &head, &base);
        assert!(f[0].contains("no migration from 3"), "{f:?}");
        head.sources
            .insert(path.into(), source(4, "library_2_to_3, library_3_to_4"));
        assert!(check_schemas(&base, &head, &base).is_empty());
    }

    #[test]
    fn the_other_schema_constants_are_read_from_their_files() {
        let mut base = Tree::default();
        let text = |n: i64| {
            format!("const TOOL_SET_SCHEMA: i64 = {n};\npub const LIBRARY_SCHEMA: i64 = 3;\n")
        };
        base.sources.insert(
            "crates/openchuck-project/src/tools/library.rs".into(),
            text(1),
        );
        let mut head = base.clone();
        head.sources.insert(
            "crates/openchuck-project/src/tools/library.rs".into(),
            text(3),
        );
        let f = check_schemas(&base, &head, &base);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("tool set schema is raised from 1 to 3"),
            "{f:?}"
        );
    }

    #[test]
    fn the_version_goes_one_release_up_from_main() {
        let base = tree(&[], &[], 31, "0.90.0");
        for ok in ["0.90.1", "0.91.0", "1.0.0"] {
            let head = tree(&[], &[], 31, ok);
            assert!(check_schemas(&base, &head, &base).is_empty(), "{ok}");
        }
        let f = check_schemas(&base, &tree(&[], &[], 31, "0.92.0"), &base);
        assert!(
            f[0].contains("more than one release") && f[0].contains("0.91.0"),
            "{f:?}"
        );
        let f = check_schemas(&base, &tree(&[], &[], 31, "0.89.0"), &base);
        assert!(f[0].contains("lowered"), "{f:?}");
        // A bump made against a stale base: main took 0.91.0 meanwhile.
        let target = tree(&[], &[], 31, "0.91.0");
        let f = check_schemas(&base, &tree(&[], &[], 31, "0.91.0"), &target);
        assert!(
            f[0].contains("already taken") && f[0].contains("0.92.0"),
            "{f:?}"
        );
        assert!(check_schemas(&base, &tree(&[], &[], 31, "0.92.0"), &target).is_empty());
    }

    #[test]
    fn a_tree_without_the_files_is_not_a_failure() {
        let empty = Tree::default();
        assert!(check_schemas(&empty, &empty, &empty).is_empty());
        assert_eq!(Version::parse("1.2"), None);
        assert_eq!(Version::parse("1.2.3.4"), None);
        assert_eq!(Version::parse("1.x.3"), None);
    }

    fn with_record(file: &str, text: &str, row: &str) -> Tree {
        let mut t = Tree::default();
        t.records.insert(file.into(), text.into());
        t.index = row.into();
        t
    }

    const OLD: &str = "# 0277\n\n- **Status:** Accepted by the project owner on 1 Dec 2026.\n";

    #[test]
    fn an_added_record_that_is_proposed_is_found() {
        let base = Tree::default();
        let head = with_record(
            "0761-x.md",
            "# 0761\n\n- **Status:** Proposed by lane X.\n",
            "| [0761](0761-x.md) | T | Proposed |\n",
        );
        let f = check_accepted(&base, &head);
        assert!(
            f.iter()
                .any(|m| m.starts_with("docs/decisions/0761-x.md:3:")),
            "{f:?}"
        );
        assert!(
            f.iter()
                .any(|m| m.contains("row of record 0761 does not say Accepted")),
            "{f:?}"
        );
    }

    #[test]
    fn a_proposed_note_with_the_owners_acceptance_passes() {
        let head = with_record(
            "0761-x.md",
            "# 0761\n\n- **Status:** Proposed by lane X. Accepted by the project owner on 11 Dec 2026.\n",
            "| [0761](0761-x.md) | T | Accepted by the project owner on 11 Dec 2026 (proposed by lane X) |\n",
        );
        assert!(check_accepted(&Tree::default(), &head).is_empty());
        let head = with_record(
            "0761-x.md",
            "# 0761\n\n- **Status:** Accepted by the project owner on 11 Dec 2026.\n",
            "| [0761](0761-x.md) | T | Superseded by 0770 |\n",
        );
        assert!(check_accepted(&Tree::default(), &head).is_empty());
        let head = with_record(
            "0761-x.md",
            "# 0761\n\n- **Status:** Superseded by [0770](0770-y.md).\n",
            "| [0761](0761-x.md) | T | Superseded by 0770 |\n",
        );
        assert!(check_accepted(&Tree::default(), &head).is_empty());
    }

    #[test]
    fn a_follow_up_to_an_accepted_record_that_awaits_the_owner_is_found() {
        let base = with_record("0277-x.md", OLD, "| [0277](0277-x.md) | T | Accepted |\n");
        let text = format!(
            "{OLD}\n## Follow-up\n\nProposed, awaiting the project owner's review. Branch x.\n"
        );
        let head = with_record("0277-x.md", &text, &base.index);
        let f = check_accepted(&base, &head);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].starts_with("docs/decisions/0277-x.md:7:"), "{f:?}");
        // The same follow-up, accepted.
        let text = format!(
            "{OLD}\n## Follow-up\n\nProposed. Accepted by the project owner on 11 Dec 2026. Branch x.\n"
        );
        let head = with_record("0277-x.md", &text, &base.index);
        assert!(check_accepted(&base, &head).is_empty());
        // A status line of the follow-up that waits is found too.
        let text = format!(
            "{OLD}\n## Follow-up\n\n- **Status:** proposed on 6 Dec 2026, for the project owner's review.\n"
        );
        let head = with_record("0277-x.md", &text, &base.index);
        let f = check_accepted(&base, &head);
        assert!(f.iter().any(|m| m.contains("0277-x.md:7:")), "{f:?}");
    }

    fn status_of(status: &str) -> Vec<String> {
        let text = format!("# 0761\n\n- **Status:** {status}\n");
        let head = with_record(
            "0761-x.md",
            &text,
            "| [0761](0761-x.md) | T | Accepted by the project owner on 1 Dec 2026 |\n",
        );
        check_accepted(&Tree::default(), &head)
    }

    #[test]
    fn a_status_that_negates_or_only_part_accepts_is_found() {
        for status in [
            "Proposed by lane X; not yet accepted by the project owner.",
            "Proposed by lane X. It is not accepted by the project owner.",
            "Accepted by the project owner on 1 Dec 2026. The follow-up awaits the owner, not yet reviewed.",
            "Accepted by the project owner on 1 Dec 2026. **Added 13 Dec 2026:** *Verification (SE-4)*, Proposed by lane X.",
            "Accepted by the project owner on 1 Dec 2026, relayed. Proposed by lane X on 13 Dec 2026.",
            "Accepted by the project owner on 1 Dec 2026, relayed. Proposed by lane X.",
        ] {
            assert!(!status_of(status).is_empty(), "{status}");
        }
        for status in [
            "Accepted by the project owner on 1 Dec 2026. Originally: Proposed by lane X; not yet reviewed by the project owner.",
            "Proposed by lane X. Accepted by the project owner on 1 Dec 2026, relayed (decision 0049).",
            "Superseded by [0770](0770-y.md).",
            "Accepted by the project owner on 10 Dec 2026, relayed by the coordinator (decision 0049). Proposed by lane CISPEED on 9 Dec 2026; item 2 built to the owner's ruling Q-057, relayed.",
            "Accepted by the project owner on 1 Dec 2026, relayed. Proposed by lane X on 1 Nov 2026.",
        ] {
            assert!(
                status_of(status).is_empty(),
                "{status}: {:?}",
                status_of(status)
            );
        }
    }

    #[test]
    fn ordinary_prose_about_something_proposed_is_not_a_pending_marker() {
        let status = "Accepted by the project owner on 1 Dec 2026. The rule proposed by the coordinator is in item 2; the cap is proposed in Q3.";
        assert!(status_of(status).is_empty(), "{:?}", status_of(status));
        let base = with_record("0277-x.md", OLD, "| [0277](0277-x.md) | T | Accepted |\n");
        let text = format!(
            "{OLD}\nThe split was proposed by the coordinator; a limit is proposed in Q3.\n"
        );
        let head = with_record("0277-x.md", &text, &base.index);
        assert!(check_accepted(&base, &head).is_empty());
    }

    #[test]
    fn a_dated_follow_up_after_the_history_is_judged() {
        let history = "Accepted by the project owner on 6 Dec 2026. Originally: Proposed by lane X; not yet reviewed.";
        for tail in [
            " **Added 13 Dec 2026:** *Verification (SE-4)*, Proposed by lane X; not yet reviewed by the project owner.",
            " **Amended 7 Dec 2026:** the raise is Proposed by lane X.",
        ] {
            assert!(!status_of(&format!("{history}{tail}")).is_empty(), "{tail}");
        }
        let accepted =
            " **Added 13 Dec 2026:** the sweep, accepted by the project owner on 14 Dec 2026.";
        assert!(status_of(&format!("{history}{accepted}")).is_empty());
    }

    #[test]
    fn waiting_for_the_owner_and_unbolded_follow_up_labels_are_found() {
        let history = "Accepted by the project owner on 6 Dec 2026, relayed (decision 0049). Originally: Proposed by lane SIM-UX.";
        for tail in [
            " Added 13 Dec 2026: Verification (SE-4), Proposed by lane X.",
            " *Verification (SE-4)*, added 13 Dec 2026, Proposed by lane X",
            " Follow-up on 13 Dec 2026: the sweep is a proposal that waits for the owner.",
        ] {
            assert!(!status_of(&format!("{history}{tail}")).is_empty(), "{tail}");
        }
        let waits = "Accepted by the project owner on 6 Dec 2026. **Added 13 Dec 2026:** the SE-4 sweep is proposed by SIMUL-EDGE and waits for the owner.";
        assert!(!status_of(waits).is_empty());
        for awaits in [
            "and awaits the owner.",
            "and awaits the project owner's review.",
        ] {
            let status = format!(
                "Accepted by the project owner on 6 Dec 2026. **Added 13 Dec 2026:** the SE-4 sweep is proposed by SIMUL-EDGE {awaits}"
            );
            assert!(!status_of(&status).is_empty(), "{awaits}");
        }
        assert!(status_of(history).is_empty());
        let base = with_record("0277-x.md", OLD, "| [0277](0277-x.md) | T | Accepted |\n");
        for added in [
            "The split waits for the project owner.",
            "The cap is waiting for the owner.",
            "This follow-up is proposed; the sweep awaits the owner.",
            "This follow-up waiting for the project owner to review.",
        ] {
            let head = with_record("0277-x.md", &format!("{OLD}\n{added}\n"), &base.index);
            assert!(!check_accepted(&base, &head).is_empty(), "{added}");
        }
    }

    #[test]
    fn a_second_proposed_after_the_history_is_a_pending_follow_up() {
        let history = "Accepted by the project owner on 6 Dec 2026, relayed (decision 0049). Originally: Proposed by lane SIM-UX.";
        for tail in [
            " New 13 Dec 2026: Verification (SE-4), Proposed by lane X.",
            " Verification (SE-4) Proposed by lane X",
        ] {
            assert!(!status_of(&format!("{history}{tail}")).is_empty(), "{tail}");
        }
        assert!(status_of(history).is_empty());
        let base = with_record("0277-x.md", OLD, "| [0277](0277-x.md) | T | Accepted |\n");
        let added = format!("{OLD} Originally: Proposed by lane A. New 1 Dec: Proposed by lane B.");
        let head = with_record("0277-x.md", &format!("{OLD}\n{added}\n"), &base.index);
        assert!(!check_accepted(&base, &head).is_empty());
    }

    #[test]
    fn other_wordings_of_a_pending_follow_up_are_found() {
        let base = with_record("0277-x.md", OLD, "| [0277](0277-x.md) | T | Accepted |\n");
        for added in [
            "## Verification (SE-4), proposed by lane X",
            "This follow-up is Proposed by lane X.",
            "The owner has not yet reviewed this record.",
            "Proposed.",
        ] {
            let text = format!("{OLD}\n{added}\n");
            let head = with_record("0277-x.md", &text, &base.index);
            assert_eq!(check_accepted(&base, &head).len(), 1, "{added}");
        }
        for added in [
            "## Verification (SE-4), accepted by the project owner on 11 Dec 2026",
            "Proposed by lane X on 7 Dec. Accepted by the project owner on 11 Dec 2026.",
            "Accepted by the project owner on 11 Dec 2026. Originally: Proposed by lane X, not yet reviewed.",
            "A follow-up was written on 7 Dec 2026.",
        ] {
            let text = format!("{OLD}\n{added}\n");
            let head = with_record("0277-x.md", &text, &base.index);
            assert!(check_accepted(&base, &head).is_empty(), "{added}");
        }
    }

    #[test]
    fn a_record_the_branch_does_not_touch_is_not_checked() {
        let proposed = "# 0001\n\n- **Status:** Proposed by lane X.\n";
        let base = with_record(
            "0001-x.md",
            proposed,
            "| [0001](0001-x.md) | T | Proposed |\n",
        );
        assert!(check_accepted(&base, &base.clone()).is_empty());
        // A record with no Status line is found.
        let head = with_record("0002-x.md", "# 0002\n", "");
        assert!(check_accepted(&base, &head)[0].contains("no `- **Status:**` line"));
    }

    fn git_ok(root: &Path, args: &[&str]) {
        let out = Command::new("git")
            .args(args)
            .current_dir(root)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn write_repo(root: &Path, record: Option<&str>, schema: i64) {
        let write = |path: &str, text: &str| {
            let p = root.join(path);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write(MANIFEST, "[workspace.package]\nversion = \"0.90.0\"\n");
        write(
            "crates/openchuck-project/src/file.rs",
            &format!(
                "pub const SCHEMA: i64 = {schema};\nconst MIGRATIONS: &[Migration] = &[schema_{0}_to_{schema}];\nfn schema_{0}_to_{schema}(){{}}\n",
                schema - 1
            ),
        );
        write(OPEN_ITEMS, "| OI-1 | i | s | open | | |\n");
        write(
            &format!("{DECISIONS}/0001-a.md"),
            "- **Status:** Accepted by the project owner on 1 Dec 2026.\n",
        );
        let mut index = String::from("| [0001](0001-a.md) | T | Accepted |\n");
        if let Some(name) = record {
            write(
                &format!("{DECISIONS}/{name}"),
                "- **Status:** Accepted by the project owner on 1 Dec 2026.\n",
            );
            index.push_str(&format!("| [{}]({name}) | T | Accepted |\n", &name[..4]));
        }
        write(DECISION_INDEX, &index);
    }

    // The trees come from git: a branch from main, main moves on, the head is the branch tip.
    #[test]
    fn trees_come_from_the_merge_base_the_head_and_the_target_tip() {
        let root = std::env::temp_dir().join(format!("xtask-numbering-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        git_ok(&root, &["init", "-q", "-b", "main"]);
        git_ok(&root, &["config", "user.name", "t"]);
        git_ok(&root, &["config", "user.email", "t@example.com"]);
        write_repo(&root, None, 31);
        git_ok(&root, &["add", "-A"]);
        git_ok(&root, &["commit", "-q", "-m", "base"]);
        git_ok(&root, &["checkout", "-q", "-b", "branch"]);
        write_repo(&root, Some("0002-branch.md"), 32);
        git_ok(&root, &["add", "-A"]);
        git_ok(&root, &["commit", "-q", "-m", "branch"]);
        git_ok(&root, &["checkout", "-q", "main"]);
        write_repo(&root, Some("0002-main.md"), 32);
        git_ok(&root, &["add", "-A"]);
        git_ok(&root, &["commit", "-q", "-m", "main"]);

        let findings = check(&root, Some("branch"), "main", None).unwrap();
        let text = findings.join("\n");
        assert!(
            text.contains("0002-branch.md") && text.contains("use 0003"),
            "{text}"
        );
        assert!(
            text.contains("project schema 32 is already taken"),
            "{text}"
        );
        // On main itself, the previous commit stands for the base and the target.
        let on_main = check(&root, Some("main"), "main", None).unwrap();
        assert!(on_main.is_empty(), "{on_main:?}");
        // The working tree as the head: a clean checkout of main compares with its own tip.
        assert!(check(&root, None, "main", None).unwrap().is_empty());
        assert!(
            check_records_accepted(&root, Some("branch"), "main", None)
                .unwrap()
                .is_empty()
        );
        // A push of two commits to main: the second does not touch what the first added.
        git_ok(&root, &["checkout", "-q", "main"]);
        let before = String::from_utf8(
            Command::new("git")
                .current_dir(&root)
                .args(["rev-parse", "HEAD"])
                .output()
                .unwrap()
                .stdout,
        )
        .unwrap();
        let before = before.trim();
        write_repo(&root, Some("0002-main.md"), 34);
        git_ok(&root, &["add", "-A"]);
        git_ok(&root, &["commit", "-q", "-m", "skips 33"]);
        git_ok(&root, &["commit", "-q", "--allow-empty", "-m", "second"]);
        // Against the parent alone the second commit looks unchanged.
        assert!(check(&root, Some("main"), "main", None).unwrap().is_empty());
        // Against the push's before commit the skipped schema is found.
        let f = check(&root, Some("main"), "main", Some(before))
            .unwrap()
            .join("\n");
        assert!(
            f.contains("project schema") && f.contains("one step at a time"),
            "{f}"
        );
        // An all-zero before (a new branch) falls back to the parent.
        let zeros = "0".repeat(40);
        assert!(
            check(&root, Some("main"), "main", Some(&zeros))
                .unwrap()
                .is_empty()
        );
        // A target that does not exist skips the history checks.
        assert!(
            check(&root, None, "origin/nowhere", None)
                .unwrap()
                .is_empty()
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    // The queue branch names the pull request; anything else is not a queue branch.
    #[test]
    fn a_queue_branch_names_its_pull_request() {
        let sha = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            queue_pull_request(&format!("refs/heads/gh-readonly-queue/main/pr-1289-{sha}")),
            Some(1289)
        );
        // A base branch with a slash in its name, and the short form of the ref.
        assert_eq!(
            queue_pull_request(&format!("gh-readonly-queue/release/2026.2/pr-7-{sha}")),
            Some(7)
        );
        for not_one in [
            "",
            "refs/heads/main",
            "refs/heads/gh-readonly-queue/main/pr--abc",
            "refs/heads/gh-readonly-queue/main/pr-12",
            "refs/heads/gh-readonly-queue/main/pr-x12-abc",
            "refs/heads/gh-readonly-queue/main/1289-abc",
            "refs/heads/feature/pr-12-abc",
        ] {
            assert_eq!(queue_pull_request(not_one), None, "{not_one}");
        }
    }

    // Two queued pull requests that took one schema number: the second one's queue commit has
    // the same value as the commit it was built on, so only its own head shows the raise.
    #[test]
    fn a_queued_change_is_checked_at_its_own_head_against_the_entries_ahead() {
        let root =
            std::env::temp_dir().join(format!("xtask-numbering-queue-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let sha = |name: &str| {
            let out = Command::new("git")
                .current_dir(&root)
                .args(["rev-parse", name])
                .output()
                .unwrap();
            String::from_utf8(out.stdout).unwrap().trim().to_owned()
        };
        let commit = |message: &str| {
            git_ok(&root, &["add", "-A"]);
            git_ok(&root, &["commit", "-q", "-m", message]);
        };
        git_ok(&root, &["init", "-q", "-b", "main"]);
        git_ok(&root, &["config", "user.name", "t"]);
        git_ok(&root, &["config", "user.email", "t@example.com"]);
        git_ok(&root, &["remote", "add", "origin", "."]);
        write_repo(&root, None, 31);
        commit("base");
        // Pull request 7 raises the schema to 32 from the base; so did the entry ahead of it.
        git_ok(&root, &["checkout", "-q", "-b", "second"]);
        write_repo(&root, None, 32);
        commit("second takes 32");
        git_ok(&root, &["update-ref", "refs/pull/7/head", "HEAD"]);
        git_ok(&root, &["checkout", "-q", "main"]);
        write_repo(&root, None, 32);
        commit("first takes 32 (squashed entry ahead)");
        let built_on = sha("HEAD");
        git_ok(
            &root,
            &["commit", "-q", "--allow-empty", "-m", "second, squashed"],
        );
        let queue_commit = sha("HEAD");

        // The queue commit against the commit it was built on shows no raise at all.
        assert!(
            check(&root, Some(&queue_commit), "main", Some(&built_on))
                .unwrap()
                .is_empty()
        );
        // The pull request's own head against the commit the queue commit was built on does.
        let queue_ref = format!("refs/heads/gh-readonly-queue/main/pr-7-{built_on}");
        let head = queue_change(&root, &queue_ref).unwrap();
        assert_eq!(head, sha("second"));
        let found = check(&root, Some(&head), &built_on, None)
            .unwrap()
            .join("\n");
        assert!(
            found.contains("project schema 32 is already taken") && found.contains("use 33"),
            "{found}"
        );

        // A pull request that raises it one step from the entry ahead passes.
        git_ok(&root, &["checkout", "-q", "-b", "third", &built_on]);
        write_repo(&root, None, 33);
        commit("third takes 33");
        git_ok(&root, &["update-ref", "refs/pull/8/head", "HEAD"]);
        let queue_ref = format!("refs/heads/gh-readonly-queue/main/pr-8-{built_on}");
        let head = queue_change(&root, &queue_ref).unwrap();
        assert!(
            check(&root, Some(&head), &built_on, None)
                .unwrap()
                .is_empty()
        );

        // The whole queue check: pull request 8 passes, pull request 7 does not, and it needs
        // the commit the queue commit was built on.
        assert!(
            check_queued(&root, &queue_ref, Some(&built_on))
                .unwrap()
                .is_empty()
        );
        let seven = format!("refs/heads/gh-readonly-queue/main/pr-7-{built_on}");
        let found = check_queued(&root, &seven, Some(&built_on))
            .unwrap()
            .join("\n");
        assert!(
            found.contains("project schema 32 is already taken"),
            "{found}"
        );
        for none in [None, Some("")] {
            let e = check_queued(&root, &seven, none).unwrap_err().to_string();
            assert!(e.contains("needs --before"), "{e}");
        }
        let zeros = "0".repeat(40);
        let e = check_queued(&root, &seven, Some(&zeros))
            .unwrap_err()
            .to_string();
        assert!(e.contains("is not in this clone"), "{e}");

        // A ref that is not a queue branch, or a pull request the remote does not have, is an
        // error: the check never passes for want of its input.
        let not_queue = queue_change(&root, "refs/heads/main")
            .unwrap_err()
            .to_string();
        assert!(
            not_queue.contains("not a merge queue branch"),
            "{not_queue}"
        );
        let missing = format!("refs/heads/gh-readonly-queue/main/pr-99-{built_on}");
        let missing = format!("{:#}", queue_change(&root, &missing).unwrap_err());
        assert!(missing.contains("pull request 99"), "{missing}");
        let _ = std::fs::remove_dir_all(&root);
    }

    const PROJECT_FILE: &str = "crates/openchuck-project/src/file.rs";

    #[test]
    fn a_schema_value_with_a_trailing_comment_is_still_checked() {
        let base = tree(&[], &[], 31, "0.90.0");
        let mut head = tree(&[], &[], 33, "0.90.0");
        head.sources.insert(
            PROJECT_FILE.into(),
            "pub const SCHEMA: i64 = 33; // bump\nconst MIGRATIONS: &[Migration] = &[schema_32_to_33];\nfn schema_32_to_33() {}\n".into(),
        );
        let f = check_schemas(&base, &head, &base);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("raised from 31 to 33"), "{f:?}");
    }

    #[test]
    fn a_declared_schema_that_cannot_be_read_is_found() {
        let base = tree(&[], &[], 31, "0.90.0");
        let mut head = tree(&[], &[], 32, "0.90.0");
        head.sources.insert(
            PROJECT_FILE.into(),
            "pub const SCHEMA: i64 = NEXT;\n".into(),
        );
        let f = check_schemas(&base, &head, &base);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("cannot be read"), "{f:?}");
    }

    #[test]
    fn a_commented_out_migration_is_not_a_migration() {
        let base = tree(&[], &[], 31, "0.90.0");
        let mut head = tree(&[], &[], 32, "0.90.0");
        let source = |list: &str, function: &str| {
            format!(
                "pub const SCHEMA: i64 = 32;\nconst MIGRATIONS: &[Migration] = &[\n    schema_30_to_31,\n    {list}\n];\n{function}\n"
            )
        };
        head.sources.insert(
            PROJECT_FILE.into(),
            source("schema_31_to_32,", "fn schema_31_to_32() {}"),
        );
        assert!(check_schemas(&base, &head, &base).is_empty());
        for list in ["// schema_31_to_32,", "/* schema_31_to_32, */"] {
            head.sources
                .insert(PROJECT_FILE.into(), source(list, "fn schema_31_to_32() {}"));
            let f = check_schemas(&base, &head, &base);
            assert_eq!(f.len(), 1, "{list}: {f:?}");
            assert!(f[0].contains("does not list it"), "{list}: {f:?}");
        }
        head.sources.insert(
            PROJECT_FILE.into(),
            source("schema_31_to_32,", "// fn schema_31_to_32() {}"),
        );
        let f = check_schemas(&base, &head, &base);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("no migration from 31"), "{f:?}");
    }

    #[test]
    fn a_version_with_a_trailing_comment_is_read_and_a_bad_one_is_found() {
        let base = tree(&[], &[], 31, "0.90.0");
        let mut head = base.clone();
        head.sources.insert(
            MANIFEST.into(),
            "[workspace]\n[workspace.package]\nversion = \"0.92.0\" # next release\n".into(),
        );
        let f = check_schemas(&base, &head, &base);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(
            f[0].contains("0.92.0")
                && f[0].contains("more than one release")
                && f[0].contains(":3:"),
            "{f:?}"
        );
        head.sources.insert(
            MANIFEST.into(),
            "[workspace]\n[workspace.package]\nversion = \"next\"\n".into(),
        );
        let f = check_schemas(&base, &head, &base);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("cannot be read"), "{f:?}");
    }

    #[test]
    fn a_new_pending_line_equal_to_a_historical_one_is_checked() {
        let old = "# 0277\n\n- **Status:** Accepted by the project owner on 1 Dec 2026.\n\n## History\n\nProposed by lane X.\n";
        let base = with_record("0277-x.md", old, "| [0277](0277-x.md) | T | Accepted |\n");
        let text = format!("{old}\n## Follow-up\n\nProposed by lane X.\n");
        let head = with_record("0277-x.md", &text, &base.index);
        let f = check_accepted(&base, &head);
        assert_eq!(f.len(), 1, "{f:?}");
        assert!(f[0].contains("still waits"), "{f:?}");
        // The historical line alone, unchanged, is not added.
        let head = with_record("0277-x.md", &format!("{old}\nA typo fix.\n"), &base.index);
        assert!(check_accepted(&base, &head).is_empty());
    }

    #[test]
    fn an_index_status_that_says_not_accepted_is_found() {
        let base = with_record("0277-x.md", OLD, "| [0277](0277-x.md) | T | Accepted |\n");
        for cell in [
            "Not Accepted",
            "Not yet accepted",
            "Accepted by lane X, not yet reviewed",
        ] {
            let index = format!("| [0277](0277-x.md) | T | {cell} |\n");
            let head = with_record("0277-x.md", &format!("{OLD}\nA fix.\n"), &index);
            let f = check_accepted(&base, &head);
            assert_eq!(f.len(), 1, "{cell}: {f:?}");
            assert!(
                f[0].contains("still waits for the project owner"),
                "{cell}: {f:?}"
            );
        }
        let index = "| [0277](0277-x.md) | T | Proposed |\n";
        let head = with_record("0277-x.md", &format!("{OLD}\nA fix.\n"), index);
        assert!(check_accepted(&base, &head)[0].contains("does not say Accepted"));
        // The history after "Originally:" is not judged, as on the Status line; pending
        // wording in the current part is, and the message names it.
        let index = "| [0277](0277-x.md) | T | Accepted by the project owner on 1 Dec 2026. Originally: Proposed by lane X; not yet reviewed by the project owner. |\n";
        let head = with_record("0277-x.md", &format!("{OLD}\nA fix.\n"), index);
        assert!(check_accepted(&base, &head).is_empty());
        let index = "| [0277](0277-x.md) | T | Accepted by the project owner on 1 Dec 2026. Added 13 Dec 2026: the sweep awaits the owner. |\n";
        let head = with_record("0277-x.md", &format!("{OLD}\nA fix.\n"), index);
        let f = check_accepted(&base, &head);
        assert!(
            f.len() == 1 && f[0].contains("waits for the project owner"),
            "{f:?}"
        );
        // A row that mentions "Proposed" in the past is accepted.
        let index = "| [0277](0277-x.md) | T | Accepted (Proposed by lane X first) |\n";
        let head = with_record("0277-x.md", &format!("{OLD}\nA fix.\n"), index);
        assert!(check_accepted(&base, &head).is_empty());
    }

    #[test]
    fn non_ascii_record_file_names_are_read_from_git() {
        let root =
            std::env::temp_dir().join(format!("xtask-numbering-utf8-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        git_ok(&root, &["init", "-q", "-b", "main"]);
        git_ok(&root, &["config", "user.name", "t"]);
        git_ok(&root, &["config", "user.email", "t@example.com"]);
        write_repo(&root, None, 31);
        let name = "0999-D\u{e9}cision caf\u{e9}.md";
        std::fs::write(
            root.join(DECISIONS).join(name),
            "- **Status:** Accepted by the project owner on 1 Dec 2026.\n",
        )
        .unwrap();
        git_ok(&root, &["add", "-A"]);
        git_ok(&root, &["commit", "-q", "-m", "base"]);
        let tree = Tree::from_git(&root, "HEAD").unwrap();
        let _ = std::fs::remove_dir_all(&root);
        assert!(tree.records.contains_key(name), "{:?}", tree.records.keys());
    }

    #[test]
    fn the_repository_trees_read() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let tree = Tree::from_dir(&root).unwrap();
        assert!(tree.record_numbers().len() > 300);
        assert!(tree.item_ids().contains_key(&1));
        for constant in SCHEMAS {
            assert!(
                tree.schema(constant).is_some(),
                "{} is not found",
                constant.name
            );
        }
        assert!(tree.version().is_some());
        // Each raised-by-hand schema with migrations has its latest step listed.
        for constant in SCHEMAS {
            if let (Some((prefix, list)), Some((now, _))) =
                (constant.migration, tree.schema(constant))
            {
                let step = format!("{prefix}_{}_to_{now}", now - 1);
                assert!(
                    registers(&tree.sources[constant.path], list, &step),
                    "{step}"
                );
            }
        }
        // The checks on the tree against itself pass.
        assert!(check_numbers(&tree, &tree, &tree).is_empty());
        assert!(check_schemas(&tree, &tree, &tree).is_empty());
        assert!(check_accepted(&tree, &tree).is_empty());
    }
}
