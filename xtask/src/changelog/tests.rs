// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tests of the changelog flow (decision record 0678; NFR-12; NFR-19; INT-07; decision
//! 0400 section R). Each test is named after the record (`changelog_flow`) or the requirement.

use std::path::{Path, PathBuf};
use std::process::Command;

use super::*;

/// The changelog rule's tests are about the changelog: their descriptions carry the user guide line
/// (issue #441), which the tests of that line at the end of this file leave out.
fn pr_problems(files: &[String], base: &str, head: &str, body: &str) -> Findings {
    super::pr_problems(
        files,
        base,
        head,
        &format!("{body}\nUser guide: no change, a test of the changelog rule\n"),
    )
}

const NOTICE: &str = "Generated G-code must be verified by the user before it is run on a machine. \
OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup.";
const SHA: &str = "0123456789abcdef0123456789abcdef01234567";
const REPO: &str = "OpenChuckCAM/OpenChuckCAM";
const INTRO: &str = "The *latest* version of this guide describes the nightly build, the \
[development build](start/install.md#download-a-development-build) made each night from the main branch.";
const TAIL: &str = "Generated G-code must be verified by you before it is run on a machine. OpenChuckCAM \
does not guarantee that a program is safe or correct for any machine, tool or setup.";

/// A release-notes page shaped like `user-docs/src/release-notes.md`. Bullets given with no
/// heading of their own go under the first section (decision record 0704), as a page on `main` has
/// them; `page` gives the lines exactly as written.
fn notes_with(dev: &[&str], releases: &[&str]) -> String {
    let heading = format!("### {}", SECTIONS[0]);
    let grouped: Vec<&str> = if !dev.is_empty() && !dev.iter().any(|l| l.starts_with('#')) {
        [&[heading.as_str(), ""][..], dev].concat()
    } else {
        dev.to_vec()
    };
    page(&grouped, releases)
}

/// The page with the Development version lines exactly as given.
fn page(dev: &[&str], releases: &[&str]) -> String {
    let mut out: Vec<String> = vec![
        "# Release notes".into(),
        String::new(),
        "What changed.".into(),
        String::new(),
    ];
    for v in releases {
        out.extend([
            format!("## {v}"),
            String::new(),
            format!("The {v} release."),
            String::new(),
            "### Known limitations".into(),
            String::new(),
            "- **Old.** An old limitation.".into(),
            String::new(),
            TAIL.into(),
            String::new(),
        ]);
    }
    out.extend([
        "## Development version".into(),
        String::new(),
        INTRO.into(),
        String::new(),
    ]);
    out.extend(dev.iter().map(|e| (*e).to_string()));
    if !dev.is_empty() {
        out.push(String::new());
    }
    out.extend([TAIL.into(), String::new()]);
    out.join("\n")
}

fn notes(dev: &[&str]) -> String {
    notes_with(dev, &["0.55.0"])
}

fn files(list: &[&str]) -> Vec<String> {
    list.iter().map(|f| (*f).to_string()).collect()
}

// ------------------------------------------------------------------------------- the entries

#[test]
fn changelog_flow_entries_are_the_bullets_of_the_development_section() {
    let text = notes(&[
        "- **Keyboard.** Tab follows reading order.",
        "- **Facing.** Works on a STEP part.",
    ]);
    assert_eq!(
        development_entries(&text),
        vec![
            "- **Keyboard.** Tab follows reading order.",
            "- **Facing.** Works on a STEP part."
        ]
    );
}

#[test]
fn changelog_flow_bullets_of_released_sections_are_not_entries() {
    assert!(development_entries(&notes(&[])).is_empty());
}

#[test]
fn changelog_flow_an_entry_keeps_its_continuation_lines_and_sub_bullets() {
    let text = notes(&[
        "- **Facing.** Works on a STEP part,",
        "  bounded from its exact faces.",
        "  - Flat and round shapes.",
        "- **Two.** Second.",
    ]);
    let entries = development_entries(&text);
    assert_eq!(entries.len(), 2);
    assert!(entries[0].contains("bounded from its exact faces."));
    assert!(entries[0].contains("  - Flat and round shapes."));
}

#[test]
fn changelog_flow_an_indented_paragraph_after_a_blank_line_stays_in_its_entry() {
    let text = notes(&["- **A.** One.", "", "  More about A.", "- **B.** Two."]);
    let entries = development_entries(&text);
    assert_eq!(entries.len(), 2);
    assert!(entries[0].ends_with("  More about A."));
}

#[test]
fn changelog_flow_no_development_section_means_no_entries() {
    assert!(development_entries("# Release notes\n\n## 0.55.0\n\n- a\n").is_empty());
}

#[test]
fn changelog_flow_latest_release_is_the_highest_version_heading() {
    assert_eq!(
        latest_release(&notes_with(&[], &["0.60.0", "0.55.0"])).as_deref(),
        Some("0.60.0")
    );
    assert_eq!(
        latest_release(&notes_with(&[], &["0.9.0", "0.10.0"])).as_deref(),
        Some("0.10.0")
    );
    assert_eq!(latest_release(&notes_with(&[], &[])), None);
}

// --------------------------------------------------------------------------- nightly notes

fn make(text: &str) -> String {
    nightly_notes(text, NOTICE, SHA, "20261123", REPO, GUIDE, NOTES_LIMIT).expect("notes")
}

#[test]
fn changelog_flow_notes_list_the_development_entries_since_the_last_release() {
    let out = make(&notes(&["- **Keyboard.** Tab follows reading order."]));
    assert!(out.contains("since the last release, 0.55.0"), "{out}");
    assert!(out.contains("- **Keyboard.** Tab follows reading order."));
    assert!(out.contains(&format!("`main` at {SHA}")));
    assert!(out.contains("https://openchuck.cam/latest/release-notes.html#development-version"));
}

#[test]
fn req_nfr_12_notes_carry_the_gcode_notice_and_say_it_is_not_a_release() {
    let out = make(&notes(&["- **A.** One."]));
    assert!(out.contains(&format!("**{NOTICE}**")));
    assert!(out.contains("**This is not a release.**"));
    let rest = out.to_lowercase().replace(&NOTICE.to_lowercase(), "");
    for phrase in ["safe to run", "ready to run", "verified safe", "guaranteed"] {
        assert!(!rest.contains(phrase), "{phrase}");
    }
}

#[test]
fn changelog_flow_an_empty_section_says_nothing_user_visible_changed() {
    let out = make(&notes(&[]));
    assert!(
        out.contains("Nothing user-visible has changed since the last release, 0.55.0."),
        "{out}"
    );
    assert!(!out.contains("\n\n\n"));
}

#[test]
fn changelog_flow_no_release_yet_says_so() {
    let out = make(&notes_with(&["- **A.** One."], &[]));
    assert!(out.contains("There has been no release yet"));
    assert!(out.contains("- **A.** One."));
}

#[test]
fn changelog_flow_relative_guide_links_point_at_the_latest_guide() {
    let out = make(&notes(&[
        "- **Keys.** See [Keyboard](reference/keyboard.md) and \
         [install](start/install.md#download-a-development-build), \
         [issue](https://github.com/x/y/issues/1), [up](./a/../b/c.md) and [here](#development-version).",
    ]));
    assert!(
        out.contains("[Keyboard](https://openchuck.cam/latest/reference/keyboard.html)"),
        "{out}"
    );
    assert!(out.contains(
        "(https://openchuck.cam/latest/start/install.html#download-a-development-build)"
    ));
    assert!(out.contains("[issue](https://github.com/x/y/issues/1)"));
    assert!(out.contains("[up](https://openchuck.cam/latest/b/c.html)"));
    assert!(
        out.contains("[here](https://openchuck.cam/latest/release-notes.html#development-version)")
    );
}

#[test]
fn changelog_flow_issue_references_are_kept() {
    assert!(make(&notes(&["- **Keys.** Fixed (#577, #578)."])).contains("(#577, #578)"));
}

#[test]
fn changelog_flow_library_changelogs_are_linked_at_the_built_commit() {
    let out = make(&notes(&["- **A.** One."]));
    for c in [
        "openchuck-types",
        "openchuck-path",
        "openchuck-post",
        "openchuck-gcode",
    ] {
        assert!(out.contains(&format!(
            "https://github.com/{REPO}/blob/{SHA}/crates/{c}/CHANGELOG.md"
        )));
    }
}

#[test]
fn changelog_flow_notes_are_bounded_and_say_where_the_rest_is() {
    let entries: Vec<String> = (0..200)
        .map(|i| format!("- **Entry {i}.** {}", "words ".repeat(40)))
        .collect();
    let refs: Vec<&str> = entries.iter().map(String::as_str).collect();
    let out =
        nightly_notes(&notes(&refs), NOTICE, SHA, "20261123", REPO, GUIDE, 6000).expect("notes");
    assert!(out.chars().count() <= 6000);
    assert!(out.contains("- **Entry 0.**"));
    assert!(!out.contains("- **Entry 199.**"));
    assert!(out.contains(" more changes are in the [release notes"));
}

#[test]
fn changelog_flow_a_limit_too_small_for_the_fixed_text_is_an_error() {
    assert!(nightly_notes(&notes(&[]), NOTICE, SHA, "d", REPO, GUIDE, 500).is_err());
}

#[test]
fn changelog_flow_notes_are_deterministic() {
    let text = notes(&["- **A.** One.", "- **B.** Two."]);
    assert_eq!(make(&text), make(&text));
}

#[test]
fn changelog_flow_the_default_limit_is_below_githubs() {
    const { assert!(NOTES_LIMIT <= 100_000) };
}

// --------------------------------------------------------------------- pull request check

/// The table of example diffs: (changed files, adds a Development entry, escape hatch, passes).
const DIFFS: &[(&[&str], bool, Option<&str>, bool)] = &[
    // Docs and registers only: never triggered.
    (
        &["docs/decisions/0700-x.md", "docs/open-items.md"],
        false,
        None,
        true,
    ),
    (&["AGENTS.md", "CLAUDE.md", "README.md"], false, None, true),
    (
        &["docs/releasing.md", ".github/workflows/ci.yml"],
        false,
        None,
        true,
    ),
    // A crate changelog alone (a lane's changelog-only edit): not triggered.
    (&["crates/openchuck-app/CHANGELOG.md"], false, None, true),
    (
        &[
            "crates/openchuck-path/CHANGELOG.md",
            "Cargo.toml",
            "Cargo.lock",
        ],
        false,
        None,
        true,
    ),
    // Tests, benches, examples, the test kit, xtask and testdata outside the examples.
    (
        &[
            "crates/openchuck-path/tests/foo.rs",
            "crates/openchuck-app/tests/integration.rs",
        ],
        false,
        None,
        true,
    ),
    (
        &[
            "crates/openchuck-testkit/src/lib.rs",
            "xtask/src/records.rs",
            "testdata/golden/a.ngc",
        ],
        false,
        None,
        true,
    ),
    (
        &[
            "crates/openchuck-path/benches/b.rs",
            "crates/openchuck-post/examples/e.rs",
        ],
        false,
        None,
        true,
    ),
    // The release notes alone (the thing being added).
    (&["user-docs/src/release-notes.md"], true, None, true),
    // The screenshot records are read by the checks, not shown to users.
    (
        &[
            "user-docs/src/tutorial/images/CAPTURED.toml",
            "user-docs/src/examples/images/flutes/CAPTURED.toml",
        ],
        false,
        None,
        true,
    ),
    // A new or retaken screenshot is a change to the guide.
    (
        &["user-docs/src/tutorial/images/step-1.png"],
        false,
        None,
        false,
    ),
    // The guide's tools and theme are not the guide's text.
    (
        &["user-docs/tools/check.py", "user-docs/theme/style.css"],
        false,
        None,
        true,
    ),
    // Application source and assets: triggered; an entry or the escape hatch passes.
    (&["apps/openchuck-ui/src/app.rs"], false, None, false),
    (
        &[
            "apps/openchuck-ui/src/app.rs",
            "user-docs/src/release-notes.md",
        ],
        true,
        None,
        true,
    ),
    (
        &["apps/openchuck-ui/src/app.rs"],
        false,
        Some("No user-visible change: internal refactor"),
        true,
    ),
    (&["apps/openchuck-ui/assets/icon.png"], false, None, false),
    (&["apps/openchuck-cli/src/main.rs"], false, None, false),
    // An application crate (not the library family): an entry is enough.
    (
        &[
            "crates/openchuck-app/src/lib.rs",
            "user-docs/src/release-notes.md",
        ],
        true,
        None,
        true,
    ),
    // A library-family crate: an entry and that crate's changelog.
    (
        &[
            "crates/openchuck-path/src/lib.rs",
            "user-docs/src/release-notes.md",
        ],
        true,
        None,
        false,
    ),
    (
        &[
            "crates/openchuck-path/src/lib.rs",
            "user-docs/src/release-notes.md",
            "crates/openchuck-path/CHANGELOG.md",
        ],
        true,
        None,
        true,
    ),
    (
        &[
            "crates/openchuck-path/src/lib.rs",
            "crates/openchuck-path/CHANGELOG.md",
        ],
        false,
        None,
        false,
    ),
    (
        &["crates/openchuck-path/src/lib.rs"],
        false,
        Some("No user-visible change: a private helper"),
        true,
    ),
    // The built-in posts belong to openchuck-post.
    (
        &[
            "crates/openchuck-post/posts/z1.toml",
            "user-docs/src/release-notes.md",
            "crates/openchuck-post/CHANGELOG.md",
        ],
        true,
        None,
        true,
    ),
    (
        &[
            "crates/openchuck-post/posts/z1.toml",
            "user-docs/src/release-notes.md",
        ],
        true,
        None,
        false,
    ),
    // The example projects (the examples download) and the guide's pages.
    (
        &["testdata/examples/baluster/project.ocp"],
        false,
        None,
        false,
    ),
    (&["user-docs/src/start/install.md"], false, None, false),
    (
        &["user-docs/src/start/install.md"],
        false,
        Some("No user-visible change: a typo in the guide"),
        true,
    ),
];

fn run_rule(changed: &[&str], adds_entry: bool, hatch: Option<&str>) -> Findings {
    let base = notes(&["- **Old.** Already there."]);
    let head = if adds_entry {
        notes(&["- **Old.** Already there.", "- **New.** Something new."])
    } else {
        base.clone()
    };
    let body = match hatch {
        Some(h) => format!("## Summary\n\nWork.\n\n{h}\n"),
        None => "## Summary\n\nWork.\n".to_string(),
    };
    pr_problems(&files(changed), &base, &head, &body)
}

#[test]
fn changelog_flow_the_table_of_example_diffs() {
    assert_eq!(DIFFS.len(), 27);
    for (changed, adds, hatch, ok) in DIFFS {
        let problems = run_rule(changed, *adds, *hatch);
        assert_eq!(
            problems.is_empty(),
            *ok,
            "{changed:?} {hatch:?}: {problems:?}"
        );
    }
}

#[test]
fn changelog_flow_a_changed_entry_counts_as_an_entry() {
    let base = notes(&["- **Facing.** Works on STL."]);
    let head = notes(&["- **Facing.** Works on STL and STEP."]);
    assert!(pr_problems(&files(&["apps/openchuck-ui/src/a.rs"]), &base, &head, "").is_empty());
}

#[test]
fn changelog_flow_removing_an_entry_is_not_an_entry() {
    let base = notes(&["- **A.** One.", "- **B.** Two."]);
    let head = notes(&["- **A.** One."]);
    assert!(!pr_problems(&files(&["apps/openchuck-ui/src/a.rs"]), &base, &head, "").is_empty());
}

#[test]
fn changelog_flow_the_escape_hatch_needs_a_reason() {
    for body in [
        "No user-visible change:",
        "No user-visible change:   ",
        "No user-visible change",
        "- No user-visible change: <reason>",
    ] {
        assert!(
            !pr_problems(
                &files(&["apps/openchuck-ui/src/a.rs"]),
                &notes(&[]),
                &notes(&[]),
                body
            )
            .is_empty(),
            "{body}"
        );
    }
}

#[test]
fn changelog_flow_the_escape_hatch_may_be_a_bullet_or_bold() {
    for body in [
        "- No user-visible change: tests only",
        "**No user-visible change:** tests only",
        "no user-visible change: tests only",
        "  * No user-visible change: tests only",
        "Summary.\r\nNo user-visible change: tests only\r\n",
    ] {
        assert!(
            pr_problems(
                &files(&["apps/openchuck-ui/src/a.rs"]),
                &notes(&[]),
                &notes(&[]),
                body
            )
            .is_empty(),
            "{body}"
        );
    }
}

#[test]
fn changelog_flow_the_escape_hatch_inside_a_sentence_does_not_count() {
    let body = "This says there is No user-visible change: really, but not on a line of its own.";
    assert!(
        !pr_problems(
            &files(&["apps/openchuck-ui/src/a.rs"]),
            &notes(&[]),
            &notes(&[]),
            body
        )
        .is_empty()
    );
}

#[test]
fn changelog_flow_the_failure_names_the_files_the_fix_and_the_escape_hatch() {
    let text = pr_problems(
        &files(&["crates/openchuck-path/src/lib.rs"]),
        &notes(&[]),
        &notes(&[]),
        "",
    )
    .join("\n");
    for needle in [
        "crates/openchuck-path/src/lib.rs",
        "## Development version",
        "user-docs/src/release-notes.md",
        "crates/openchuck-path/CHANGELOG.md",
        "No user-visible change: <reason>",
        "marked ready for review",
    ] {
        assert!(text.contains(needle), "{needle} not in {text}");
    }
}

#[test]
fn changelog_flow_a_long_list_of_files_is_shortened() {
    let many: Vec<String> = (0..15)
        .map(|i| format!("apps/openchuck-ui/src/f{i:02}.rs"))
        .collect();
    let text = pr_problems(&many, &notes(&[]), &notes(&[]), "").join("\n");
    assert!(text.contains("and 5 more"), "{text}");
}

#[test]
fn changelog_flow_an_entry_must_not_carry_internal_numbers() {
    let changed = files(&[
        "apps/openchuck-ui/src/a.rs",
        "user-docs/src/release-notes.md",
    ]);
    for entry in [
        "- **A.** Fixed (decision 0656).",
        "- **A.** See Decisions 0400 and later.",
        "- **A.** Closes OI-933.",
        "- **A.** Meets GC-07.",
        "- **A.** As NFR-12 says.",
    ] {
        let problems = pr_problems(&changed, &notes(&[]), &notes(&[entry]), "");
        assert!(
            problems.iter().any(|p| p.contains("internal")),
            "{entry}: {problems:?}"
        );
    }
    for entry in [
        "- **A.** Fixed (#577).",
        "- **A.** The decision 12 times.",
        "- **A.** Spindle at 12000 rpm on an M3-5 screw, A-12 degrees, GCODE-1.",
        "- **A.** Bolts of size AB-1234.",
    ] {
        assert!(
            pr_problems(&changed, &notes(&[]), &notes(&[entry]), "").is_empty(),
            "{entry}"
        );
    }
}

#[test]
fn changelog_flow_internal_numbers_fail_even_with_the_escape_hatch() {
    let changed = files(&["user-docs/src/release-notes.md"]);
    let problems = pr_problems(
        &changed,
        &notes(&[]),
        &notes(&["- **A.** (OI-1)."]),
        "No user-visible change: x",
    );
    assert_eq!(problems.len(), 1);
}

#[test]
fn changelog_flow_an_untouched_old_entry_with_numbers_is_not_this_pull_requests_problem() {
    let changed = files(&[
        "apps/openchuck-ui/src/a.rs",
        "user-docs/src/release-notes.md",
    ]);
    let base = notes(&["- **Old.** (decision 0001)."]);
    let head = notes(&["- **Old.** (decision 0001).", "- **New.** Fine."]);
    assert!(pr_problems(&changed, &base, &head, "").is_empty());
}

// ------------------------------------------------------------------------------- the release

#[test]
fn changelog_flow_a_release_with_its_section_and_an_empty_development_version_passes() {
    assert!(release_problems(&notes_with(&[], &["0.60.0", "0.55.0"]), "0.60.0").is_empty());
}

#[test]
fn changelog_flow_a_release_with_development_entries_left_fails() {
    let problems = release_problems(
        &notes_with(&["- **A.** One."], &["0.60.0", "0.55.0"]),
        "0.60.0",
    );
    assert!(
        problems
            .iter()
            .any(|p| p.contains("Development version") && p.contains("1 entry")),
        "{problems:?}"
    );
}

#[test]
fn changelog_flow_a_release_without_its_section_fails() {
    let problems = release_problems(&notes(&[]), "0.60.0");
    assert!(
        problems.iter().any(|p| p.contains("0.60.0")),
        "{problems:?}"
    );
}

#[test]
fn changelog_flow_a_draft_section_not_yet_edited_fails() {
    let drafted = start_release(&notes(&["- **A.** One."]), "0.60.0").expect("drafted");
    let problems = release_problems(&drafted, "0.60.0");
    assert!(problems.iter().any(|p| p.contains("draft")), "{problems:?}");
}

#[test]
fn changelog_flow_start_release_matches_the_fixture() {
    let before = include_str!("release-notes-before.md");
    let expected = include_str!("release-notes-after-0.60.0.md");
    assert_eq!(start_release(before, "0.60.0").expect("drafted"), expected);
}

#[test]
fn changelog_flow_start_release_empties_the_development_version_and_keeps_its_text() {
    let after =
        start_release(&notes(&["- **A.** One.", "- **B.** Two."]), "0.60.0").expect("drafted");
    assert!(development_entries(&after).is_empty());
    assert!(after.contains(INTRO));
    assert!(after.trim_end().ends_with(TAIL));
    assert_eq!(latest_release(&after).as_deref(), Some("0.60.0"));
    let new = after.find("## 0.60.0").expect("new section");
    let old = after.find("## 0.55.0").expect("old section");
    assert!(new < old);
    let section = after.get(new..old).expect("section");
    assert!(section.contains("- **A.** One."));
    assert!(section.contains("- **B.** Two."));
    assert!(section.contains(TAIL));
}

#[test]
fn changelog_flow_start_release_with_nothing_to_move_says_so() {
    let after = start_release(&notes(&[]), "0.60.0").expect("drafted");
    assert!(after.contains("- Nothing user-visible has changed since the last release."));
}

#[test]
fn changelog_flow_start_release_refuses_an_existing_or_older_version() {
    for v in ["0.55.0", "0.54.0", "next", "1.2", "1.2.3.4"] {
        assert!(start_release(&notes(&["- **A.** One."]), v).is_err(), "{v}");
    }
}

#[test]
fn changelog_flow_start_release_refuses_a_page_with_no_development_section() {
    assert!(start_release("# Release notes\n\n## 0.55.0\n\n- a\n", "0.60.0").is_err());
}

// ------------------------------------------------- the candidate cycle (decision 0717 item 8)

/// `after` (a page with a version section made by `start-release`) with `bullet` added under
/// `section` of the Development version, as a pull request merged after the candidate adds it.
fn add_dev(after: &str, section: &str, bullet: &str) -> String {
    let at = format!("{INTRO}\n");
    assert!(after.contains(&at));
    after.replacen(&at, &format!("{at}\n### {section}\n\n{bullet}\n"), 1)
}

/// The lines of the `## <version>` section of `text`.
fn version_section<'a>(text: &'a str, version: &str) -> &'a str {
    let start = text.find(&format!("## {version}\n")).expect("section");
    let end = text
        .get(start + 3..)
        .and_then(|rest| rest.find("\n## "))
        .map_or(text.len(), |i| start + 3 + i);
    text.get(start..end).expect("section text")
}

#[test]
fn changelog_flow_start_release_into_existing_adds_the_entries_last_in_their_section() {
    let first = start_release(&notes(&["- **A.** One."]), "0.60.0").expect("drafted");
    let later = add_dev(&first, SECTIONS[0], "- **B.** Two.");
    let merged = start_release_into(&later, "0.60.0").expect("merged");
    assert!(development_entries(&merged).is_empty());
    let section = version_section(&merged, "0.60.0");
    let a = section.find("- **A.** One.").expect("first entry");
    let b = section.find("- **B.** Two.").expect("later entry");
    assert!(a < b, "the later entry goes last in its section");
    assert_eq!(section.matches(&format!("### {}", SECTIONS[0])).count(), 1);
    // The Development version keeps its text, the old releases are untouched, nothing is lost.
    assert!(merged.contains(INTRO));
    assert!(merged.trim_end().ends_with(TAIL));
    assert_eq!(latest_release(&merged).as_deref(), Some("0.60.0"));
    assert_eq!(
        version_section(&merged, "0.55.0"),
        version_section(&later, "0.55.0")
    );
    assert_eq!(merged.matches("- **A.** One.").count(), 1);
    assert_eq!(merged.matches("- **B.** Two.").count(), 1);
}

#[test]
fn changelog_flow_start_release_into_existing_keeps_the_sections_order_and_the_writers_text() {
    let first = start_release(
        &notes_with(&["### Simulation", "", "- **S.** Sim."], &["0.55.0"]),
        "0.60.0",
    )
    .expect("drafted");
    // The writer has added a known-limitations section of their own and a line of summary.
    let written = first.replacen(
        &format!("{TAIL}\n"),
        &format!("### Known limitations\n\n- **Mine.** A limitation I wrote.\n\n{TAIL}\n"),
        1,
    );
    let later = add_dev(
        &add_dev(&written, SECTIONS[0], "- **U.** Window."),
        SECTIONS[6],
        "- **C.** Command.",
    );
    let later = later.replace(
        "### Command line\n\n- **C.** Command.\n\n### UI and workflow\n\n- **U.** Window.",
        "### UI and workflow\n\n- **U.** Window.\n\n### Command line\n\n- **C.** Command.",
    );
    let merged = start_release_into(&later, "0.60.0").expect("merged");
    let section = version_section(&merged, "0.60.0");
    let ui = section.find("### UI and workflow").expect("ui");
    let sim = section.find("### Simulation").expect("sim");
    let cli = section.find("### Command line").expect("cli");
    let known = section.find("### Known limitations").expect("known");
    assert!(ui < sim && sim < cli && cli < known, "{section}");
    assert!(section.contains("- **Mine.** A limitation I wrote."));
    assert!(development_entries(&merged).is_empty());
}

/// Decision 0717 item 8 (CodeRabbit on #1093): the generated "Nothing user-visible" line is untrue
/// once entries are merged into the version's section, so it goes, with its heading when nothing
/// else stands under it.
#[test]
fn changelog_flow_start_release_into_existing_drops_the_generated_nothing_user_visible_line() {
    let first = start_release(&notes(&[]), "0.60.0").expect("drafted");
    assert!(
        first.contains("Nothing user-visible has changed"),
        "{first}"
    );
    let later = add_dev(&first, SECTIONS[0], "- **B.** Two.");
    let merged = start_release_into(&later, "0.60.0").expect("merged");
    let section = version_section(&merged, "0.60.0");
    assert!(section.contains("- **B.** Two."), "{section}");
    assert!(!section.contains("Nothing user-visible"), "{section}");
    assert!(
        !section.contains("### What has changed"),
        "an empty heading is left: {section}"
    );
    // With nothing merged (an empty Development version) the draft is left as it is.
    let untouched = start_release_into(&first, "0.60.0").expect("nothing to merge");
    assert!(untouched.contains("Nothing user-visible has changed"));
}

/// A line that starts with `#` inside an HTML comment is no heading: a section merged in goes
/// after the comment, never inside it (CodeRabbit on #1093).
#[test]
fn changelog_flow_start_release_into_existing_does_not_take_a_heading_inside_a_comment() {
    for (note, new_entry) in [
        // A line starting with `#` ends the search for the next heading too early.
        ("<!-- writer note\n# not a heading\n-->", SECTIONS[6]),
        // A commented-out heading of the section the entry belongs to is not that section.
        ("<!-- was:\n### Command line\n-->", SECTIONS[6]),
    ] {
        let first = start_release(&notes(&["- **A.** One."]), "0.60.0").expect("drafted");
        let written = first.replacen(&format!("{TAIL}\n"), &format!("{note}\n\n{TAIL}\n"), 1);
        assert!(written.contains(note), "the comment was not placed");
        let later = add_dev(&written, new_entry, "- **C.** Command.");
        let merged = start_release_into(&later, "0.60.0").expect("merged");
        let section = version_section(&merged, "0.60.0");
        assert!(
            section.contains(note),
            "the comment was broken up: {section}"
        );
        let end = section.find(note).unwrap() + note.len();
        let entry = section.find("- **C.** Command.").expect("entry merged");
        assert!(
            entry >= end,
            "the entry went into or before the comment: {section}"
        );
        // Its real heading stands once, outside the comment.
        let real = section.rfind("### Command line").expect("real heading");
        assert!(real >= end && real < entry, "{section}");
    }
}

/// A reminder line inside an HTML comment is not the section's closing reminder: a section merged
/// in goes before the real one, never into the comment (CodeRabbit on #1093).
#[test]
fn changelog_flow_start_release_into_existing_does_not_take_a_commented_reminder_for_the_closing_one()
 {
    let note = "<!-- old reminder:\nGenerated G-code was an old wording.\n-->";
    let first = start_release(&notes(&["- **A.** One."]), "0.60.0").expect("drafted");
    let written = first.replacen(
        "Generated G-code",
        &format!("{note}\n\nGenerated G-code"),
        1,
    );
    assert!(written.contains(note), "the comment was not placed");
    let later = add_dev(&written, SECTIONS[6], "- **C.** Command.");
    let merged = start_release_into(&later, "0.60.0").expect("merged");
    let section = version_section(&merged, "0.60.0");
    assert!(
        section.contains(note),
        "the comment was broken up: {section}"
    );
    let end = section.find(note).unwrap() + note.len();
    let entry = section.find("- **C.** Command.").expect("entry merged");
    assert!(entry >= end, "the entry went into the comment: {section}");
}

/// A version heading inside an HTML comment is no section of the page (CodeRabbit on #1093,
/// outside the diff).
#[test]
fn changelog_flow_a_version_heading_inside_a_comment_is_no_section() {
    let text = page(&["<!-- an old draft:", "## 0.99.0", "-->"], &["0.55.0"]);
    assert_eq!(latest_release(&text).as_deref(), Some("0.55.0"), "{text}");
    assert!(
        sections(&text.lines().collect::<Vec<_>>())
            .iter()
            .all(|s| s.heading != "0.99.0"),
        "the commented heading is a section"
    );
}

#[test]
fn changelog_flow_start_release_into_existing_refuses_what_it_cannot_merge() {
    let first = start_release(&notes(&["- **A.** One."]), "0.60.0").expect("drafted");
    let later = add_dev(&first, SECTIONS[0], "- **B.** Two.");
    // A version older than the newest section is still refused, as is a version with no section.
    for v in ["0.55.0", "0.54.0"] {
        let err = start_release_into(&later, v).unwrap_err().to_string();
        assert!(err.contains("newest"), "{v}: {err}");
    }
    let err = start_release_into(&later, "0.61.0")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("no section") && err.contains("without --into-existing"),
        "{err}"
    );
    for v in ["next", "1.2", "1.2.3.4"] {
        assert!(start_release_into(&later, v).is_err(), "{v}");
    }
    assert!(start_release_into("# Release notes\n\n## 0.55.0\n\n- a\n", "0.55.0").is_err());
    // Without the flag the same version is refused too, and the message names the flag.
    let err = start_release(&later, "0.60.0").unwrap_err().to_string();
    assert!(err.contains("--into-existing"), "{err}");
    // Nothing to move: the page comes back as it was.
    assert_eq!(
        start_release_into(&first, "0.60.0").expect("nothing"),
        first
    );
}

#[test]
fn changelog_flow_start_release_into_existing_is_repeatable() {
    let first = start_release(&notes(&["- **A.** One."]), "0.60.0").expect("drafted");
    let second = start_release_into(&add_dev(&first, SECTIONS[0], "- **B.** Two."), "0.60.0")
        .expect("merged");
    let third = start_release_into(&add_dev(&second, SECTIONS[0], "- **C.** Three."), "0.60.0")
        .expect("merged again");
    let section = version_section(&third, "0.60.0");
    let at = |t: &str| section.find(t).expect(t);
    assert!(at("- **A.**") < at("- **B.**") && at("- **B.**") < at("- **C.**"));
}

#[test]
fn changelog_flow_check_release_points_at_the_command_for_the_candidate_cycle() {
    let first = start_release(&notes(&["- **A.** One."]), "0.60.0").expect("drafted");
    let written = first.replace(DRAFT_MARKER, "<!-- ");
    let later = add_dev(&written, SECTIONS[0], "- **B.** Two.");
    let problems = release_problems(&later, "0.60.0");
    let text = problems.join("\n");
    assert!(
        text.contains("start-release 0.60.0 --into-existing"),
        "{text}"
    );
    // Before the version has a section the first preparation is the command.
    let none = release_problems(&notes(&["- **A.** One."]), "0.60.0").join("\n");
    assert!(
        none.contains("changelog start-release does it") || none.contains("start-release 0.60.0"),
        "{none}"
    );
    assert!(!none.contains("--into-existing"), "{none}");
}

#[test]
fn changelog_flow_the_command_merges_into_an_existing_section() {
    let repo = Repo::new("into-existing");
    start_release_file(repo.root(), "0.60.0", false).expect("first");
    let text = std::fs::read_to_string(repo.root().join(NOTES_PATH)).expect("read");
    repo.write(NOTES_PATH, &add_dev(&text, SECTIONS[0], "- **B.** Two."));
    assert_eq!(
        start_release_file(repo.root(), "0.60.0", true).expect("merged"),
        1
    );
    let after = std::fs::read_to_string(repo.root().join(NOTES_PATH)).expect("read");
    assert!(development_entries(&after).is_empty());
    assert!(version_section(&after, "0.60.0").contains("- **B.** Two."));
}

#[test]
fn changelog_flow_nightly_notes_say_a_version_is_being_prepared() {
    let first = start_release(&notes(&["- **A.** One."]), "0.60.0").expect("drafted");
    let later = add_dev(&first, SECTIONS[0], "- **B.** Two.");
    let make_for = |text: &str, preparing: Option<&str>| {
        nightly_notes_preparing(
            text,
            NOTICE,
            SHA,
            "20261123",
            REPO,
            GUIDE,
            NOTES_LIMIT,
            preparing,
        )
        .expect("notes")
    };
    let notes_text = make_for(&later, Some("0.60.0"));
    assert!(
        notes_text.contains("Version 0.60.0 is being prepared"),
        "{notes_text}"
    );
    assert!(notes_text.contains("0.55.0"), "the last release is named");
    assert!(
        !notes_text.contains("since the last release, 0.60.0"),
        "{notes_text}"
    );
    assert!(notes_text.contains("- **B.** Two."));
    // Released (or no word about it): the older wording, with the newest section as the release.
    let released = make_for(&later, None);
    assert!(
        released.contains("Changes since the last release, 0.60.0"),
        "{released}"
    );
    // A version that is not the newest section is not being prepared.
    let other = make_for(&later, Some("0.55.0"));
    assert!(
        other.contains("Changes since the last release, 0.60.0"),
        "{other}"
    );
    // Nothing added since the preparation.
    let quiet = make_for(&first, Some("0.60.0"));
    assert!(
        quiet.contains("Version 0.60.0 is being prepared"),
        "{quiet}"
    );
    assert!(quiet.contains("Nothing has been added since"), "{quiet}");
    // No earlier release at all.
    let only = start_release(&notes_with(&["- **A.** One."], &[]), "0.60.0").expect("drafted");
    let first_ever = make_for(&only, Some("0.60.0"));
    assert!(
        first_ever.contains("Version 0.60.0 is being prepared"),
        "{first_ever}"
    );
    assert!(first_ever.contains("no release yet"), "{first_ever}");
}

// ---------------------------------------------------------- the commands, on a throwaway repository

struct Repo {
    dir: PathBuf,
}

impl Repo {
    fn new(name: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("xtask-changelog-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("temp dir");
        let repo = Self { dir };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "user.email", "t@example.invalid"]);
        repo.git(&["config", "user.name", "t"]);
        repo.git(&["config", "commit.gpgsign", "false"]);
        // The developer's own hooks (a global core.hooksPath) must not run on these fixture commits.
        std::fs::create_dir_all(repo.dir.join(".no-hooks")).expect("hooks dir");
        repo.git(&["config", "core.hooksPath", ".no-hooks"]);
        repo.write(NOTES_PATH, &notes(&["- **Old.** Already there."]));
        repo.write(
            "crates/openchuck-types/src/notice.rs",
            "pub const VERIFY_GCODE_NOTICE: &str = \"Generated G-code must be verified by the user before it is run on a machine. \\\n    OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup.\";\n",
        );
        repo.commit("base");
        repo
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git")
            .args(args)
            .current_dir(&self.dir)
            .output()
            .expect("git");
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    }

    fn write(&self, rel: &str, text: &str) {
        let path = self.dir.join(rel);
        std::fs::create_dir_all(path.parent().expect("parent")).expect("dir");
        std::fs::write(path, text).expect("write");
    }

    fn commit(&self, message: &str) -> String {
        self.git(&["add", "."]);
        self.git(&["commit", "-q", "-m", message]);
        self.git(&["rev-parse", "HEAD"])
    }

    fn root(&self) -> &Path {
        &self.dir
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn changelog_flow_check_pr_fails_then_passes_with_an_entry() {
    let repo = Repo::new("check-pr");
    let base = repo.git(&["rev-parse", "HEAD"]);
    repo.write("apps/openchuck-ui/src/a.rs", "fn a() {}\n");
    repo.commit("code");
    let problems = check_pr(repo.root(), &base, "HEAD", "Work.").expect("check");
    assert!(
        problems
            .iter()
            .any(|p| p.contains("apps/openchuck-ui/src/a.rs")),
        "{problems:?}"
    );
    assert!(
        check_pr(
            repo.root(),
            &base,
            "HEAD",
            "No user-visible change: internal"
        )
        .expect("check")
        .is_empty()
    );
    repo.write(
        NOTES_PATH,
        &notes(&["- **Old.** Already there.", "- **New.** New."]),
    );
    repo.commit("entry");
    assert!(
        check_pr(repo.root(), &base, "HEAD", "User guide: no change, a test")
            .expect("check")
            .is_empty()
    );
}

#[test]
fn changelog_flow_check_pr_reads_only_the_pull_requests_own_changes() {
    let repo = Repo::new("merge-base");
    repo.git(&["checkout", "-q", "-b", "lane"]);
    repo.write("docs/x.md", "x\n");
    repo.commit("docs");
    repo.git(&["checkout", "-q", "main"]);
    repo.write("apps/openchuck-ui/src/a.rs", "fn a() {}\n");
    let main = repo.commit("other lane");
    repo.git(&["checkout", "-q", "lane"]);
    assert!(
        check_pr(repo.root(), &main, "HEAD", "")
            .expect("check")
            .is_empty()
    );
}

#[test]
fn changelog_flow_check_pr_with_an_unknown_base_is_an_error() {
    let repo = Repo::new("bad-base");
    assert!(check_pr(repo.root(), "no-such-commit", "HEAD", "").is_err());
}

#[test]
fn changelog_flow_nightly_notes_command_writes_the_file() {
    let repo = Repo::new("nightly");
    let out = repo.root().join("notes.md");
    write_nightly_notes(repo.root(), SHA, "20261123", REPO, Some(&out), false).expect("notes");
    let text = std::fs::read_to_string(&out).expect("read");
    assert!(text.contains("- **Old.** Already there."));
    assert!(text.contains(NOTICE));
}

/// A Windows checkout has CRLF line ends: the notice, which the Windows installer's licence page
/// shows, is still whole, with no backslash where its lines are joined (NFR-12).
#[test]
fn issue_1333_req_nfr_12_the_notice_is_whole_in_a_crlf_checkout() {
    let repo = Repo::new("notice-crlf");
    let file = "crates/openchuck-types/src/notice.rs";
    let lf = std::fs::read_to_string(repo.root().join(file)).expect("notice.rs");
    assert!(lf.contains("\\\n"), "the fixture continues a line");
    repo.write(file, &lf.replace('\n', "\r\n"));
    assert_eq!(read_notice(repo.root()).expect("notice"), NOTICE);
}

#[test]
fn changelog_flow_the_notice_is_read_from_the_program() {
    let repo = Repo::new("notice");
    assert_eq!(read_notice(repo.root()).expect("notice"), NOTICE);
    repo.write("crates/openchuck-types/src/notice.rs", "// nothing here\n");
    assert!(read_notice(repo.root()).is_err());
}

#[test]
fn changelog_flow_start_release_command_writes_and_check_release_reads() {
    let repo = Repo::new("release");
    assert_eq!(
        start_release_file(repo.root(), "0.60.0", false).expect("moved"),
        1
    );
    let problems = check_release(repo.root(), "0.60.0").expect("check");
    assert!(problems.iter().any(|p| p.contains("draft")), "{problems:?}");
    let again = start_release_file(repo.root(), "0.60.0", false);
    assert!(again.is_err_and(|e| e.to_string().contains("0.60.0")));
}

#[test]
fn changelog_flow_the_real_release_notes_parse() {
    // The page in this repository: a Development version section and a released version.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("root");
    let text = std::fs::read_to_string(root.join(NOTES_PATH)).expect("release notes");
    assert!(latest_release(&text).is_some());
    let notice = read_notice(root).expect("notice");
    let out =
        nightly_notes(&text, &notice, SHA, "20261123", REPO, GUIDE, NOTES_LIMIT).expect("notes");
    assert!(out.contains(&notice));
}

#[test]
fn changelog_flow_the_first_release_takes_the_section_above_the_development_version() {
    let after = start_release(
        &notes_with(&["- **A.** One.", "- **B.** Two."], &[]),
        "0.1.0",
    )
    .expect("drafted");
    let new = after.find("## 0.1.0").expect("new section");
    let dev = after.find("## Development version").expect("dev section");
    assert!(new < dev);
    assert!(development_entries(&after).is_empty());
    let problems = release_problems(
        &notes_with(&["- **A.** One.", "- **B.** Two."], &["0.1.0"]),
        "0.1.0",
    );
    assert!(
        problems.iter().any(|p| p.contains("2 entries")),
        "{problems:?}"
    );
}

// ------------------------------------------------- the review of the released pull request

#[test]
fn changelog_flow_notes_fit_any_limit_with_the_omission_line_counted() {
    let entries: Vec<String> = (0..60)
        .map(|i| format!("- **Entry {i}.** {}", "words ".repeat(i % 7 * 5 + 3)))
        .collect();
    let refs: Vec<&str> = entries.iter().map(String::as_str).collect();
    let text = notes(&refs);
    // From the smallest limit that holds the fixed text and the line for the rest, upwards. A larger
    // limit never fails where a smaller one fits, so the smallest is found by halving.
    let fits = |l: usize| nightly_notes(&text, NOTICE, SHA, "20261123", REPO, GUIDE, l).is_ok();
    let (mut low, mut high) = (0_usize, 9000_usize);
    assert!(fits(high));
    while low + 1 < high {
        let mid = (low + high) / 2;
        if fits(mid) { high = mid } else { low = mid }
    }
    let smallest = high;
    assert!(!fits(smallest - 1));
    for limit in (smallest..9000).step_by(23) {
        let out = nightly_notes(&text, NOTICE, SHA, "20261123", REPO, GUIDE, limit)
            .unwrap_or_else(|e| panic!("limit {limit}: {e}"));
        assert!(out.chars().count() <= limit, "limit {limit}");
        let kept = out.matches("- **Entry ").count();
        if kept < 60 {
            assert!(
                out.contains(&format!("{} more changes are in", 60 - kept)),
                "limit {limit}"
            );
        }
    }
}

#[test]
fn changelog_flow_a_plus_bullet_is_an_entry() {
    let entries = development_entries(&notes(&["+ **A.** One.", "- **B.** Two."]));
    assert_eq!(entries, vec!["+ **A.** One.", "- **B.** Two."]);
}

#[test]
fn changelog_flow_a_dated_version_heading_is_the_same_release() {
    let text = notes_with(&["- **A.** One."], &["0.60.0 (2026-11-23)"]);
    assert_eq!(latest_release(&text).as_deref(), Some("0.60.0"));
    assert!(start_release(&text, "0.60.0").is_err());
    assert!(release_problems(&notes_with(&[], &["0.60.0 (2026-11-23)"]), "0.60.0").is_empty());
}

#[test]
fn changelog_flow_a_link_with_a_title_is_rewritten_and_keeps_its_title() {
    let out = make(&notes(&[
        "- **Keys.** See [Keyboard](reference/keyboard.md \"Keyboard reference\").",
    ]));
    assert!(
        out.contains("[Keyboard](https://openchuck.cam/latest/reference/keyboard.html \"Keyboard reference\")"),
        "{out}"
    );
}

#[test]
fn changelog_flow_only_the_requirement_prefixes_of_the_requirements_are_internal() {
    let changed = files(&[
        "apps/openchuck-ui/src/a.rs",
        "user-docs/src/release-notes.md",
    ]);
    for entry in [
        "- **A.** Support ER-32 collets.",
        "- **A.** An M6-20 screw, an AB-12 part.",
    ] {
        assert!(
            pr_problems(&changed, &notes(&[]), &notes(&[entry]), "").is_empty(),
            "{entry}"
        );
    }
    for entry in [
        "- **A.** Meets GC-07.",
        "- **A.** UI-14.",
        "- **A.** SUG-03.",
        "- **A.** OI-5.",
    ] {
        assert!(
            !pr_problems(&changed, &notes(&[]), &notes(&[entry]), "").is_empty(),
            "{entry}"
        );
    }
}

#[test]
fn changelog_flow_a_release_section_with_nothing_written_fails() {
    let empty = "# Release notes\n\n## 0.60.0\n\n<!-- a comment\nover two lines -->\n\n### What has changed\n\n\
                 ## 0.55.0\n\nWritten.\n\n## Development version\n\nIntro.\n";
    let problems = release_problems(empty, "0.60.0");
    assert!(
        problems.iter().any(|p| p.contains("nothing written")),
        "{problems:?}"
    );
    let bare = notes_with(&[], &["0.55.0"]).replace(
        "## Development version",
        "## 0.60.0\n\n## Development version",
    );
    let problems = release_problems(&bare, "0.60.0");
    assert!(
        problems.iter().any(|p| p.contains("nothing written")),
        "{problems:?}"
    );
}

#[test]
fn changelog_flow_a_deleted_crate_changelog_is_not_an_entry() {
    let repo = Repo::new("deleted-changelog");
    repo.write("crates/openchuck-path/CHANGELOG.md", "# Changelog\n");
    let base = repo.commit("changelog");
    repo.write("crates/openchuck-path/src/lib.rs", "pub fn a() {}\n");
    repo.write(
        NOTES_PATH,
        &notes(&["- **Old.** Already there.", "- **New.** New."]),
    );
    repo.git(&["rm", "-q", "crates/openchuck-path/CHANGELOG.md"]);
    repo.commit("delete the changelog");
    let problems = check_pr(repo.root(), &base, "HEAD", "").expect("check");
    assert!(
        problems
            .iter()
            .any(|p| p.contains("crates/openchuck-path/CHANGELOG.md")),
        "{problems:?}"
    );
}

#[test]
fn changelog_flow_a_file_moved_out_of_the_examples_is_a_change_to_them() {
    let repo = Repo::new("rename");
    repo.write(
        "testdata/examples/sample/project.ocp",
        "a project with enough text to be a rename\n",
    );
    let base = repo.commit("example");
    repo.git(&[
        "mv",
        "testdata/examples/sample/project.ocp",
        "testdata/archive-project.ocp",
    ]);
    repo.commit("move");
    let problems = check_pr(repo.root(), &base, "HEAD", "").expect("check");
    assert!(
        problems
            .iter()
            .any(|p| p.contains("testdata/examples/sample/project.ocp")),
        "{problems:?}"
    );
}

#[test]
fn changelog_flow_a_file_name_git_would_quote_is_read_as_it_is() {
    let repo = Repo::new("quoted");
    let base = repo.git(&["rev-parse", "HEAD"]);
    repo.write("user-docs/src/café.md", "# Café\n");
    repo.commit("page");
    let problems = check_pr(repo.root(), &base, "HEAD", "").expect("check");
    assert!(
        problems.iter().any(|p| p.contains("user-docs/src/café.md")),
        "{problems:?}"
    );
}

// ------------------------------------------- follow-up #879, folded into the CI-fix push

#[test]
fn changelog_flow_a_commented_out_entry_is_not_an_entry() {
    let text = notes(&[
        "- **A.** One.",
        "<!--",
        "- **Hidden.** Not yet.",
        "-->",
        "- **B.** Two.",
    ]);
    assert_eq!(
        development_entries(&text),
        vec!["- **A.** One.", "- **B.** Two."]
    );
    assert!(!make(&text).contains("Hidden"));
    let after = start_release(&text, "0.60.0").expect("drafted");
    let dev = after
        .get(after.find("## Development version").expect("dev")..)
        .expect("dev");
    assert!(
        dev.contains("<!--") && dev.contains("- **Hidden.** Not yet.") && dev.contains("-->"),
        "{dev}"
    );
    let new = after
        .get(after.find("## 0.60.0").expect("new")..after.find("## 0.55.0").expect("old"))
        .expect("new");
    assert!(
        new.contains("- **A.** One.") && new.contains("- **B.** Two.") && !new.contains("Hidden"),
        "{new}"
    );
}

#[test]
fn changelog_flow_an_indented_comment_stays_inside_its_entry() {
    let text = notes(&[
        "- **A.** One,",
        "  <!-- a note for reviewers -->",
        "  and its continuation.",
        "- **B.** Two.",
    ]);
    assert_eq!(
        development_entries(&text),
        vec![
            "- **A.** One,\n  <!-- a note for reviewers -->\n  and its continuation.",
            "- **B.** Two."
        ]
    );
}

#[test]
fn changelog_flow_start_release_takes_an_entry_with_an_indented_comment_whole() {
    let text = notes(&[
        "- **A.** One,",
        "  <!-- a note for reviewers -->",
        "  and its continuation.",
        "- **B.** Two.",
    ]);
    let after = start_release(&text, "0.60.0").expect("drafted");
    let dev = after
        .get(after.find("## Development version").expect("dev")..)
        .expect("dev");
    assert!(
        !dev.contains("continuation") && !dev.contains("a note for reviewers"),
        "{dev}"
    );
    let new = after
        .get(after.find("## 0.60.0").expect("new")..after.find("## 0.55.0").expect("old"))
        .expect("new");
    assert!(new.contains("  and its continuation."), "{new}");
}

/// Issue #912: an indented comment that holds a blank line followed by unindented text.
const MULTI_LINE_COMMENT: [&str; 7] = [
    "- **A.** One,",
    "  <!-- a note for reviewers",
    "",
    "unindented text inside the comment",
    "  -->",
    "  and its continuation.",
    "- **B.** Two.",
];

#[test]
fn changelog_flow_an_indented_multi_line_comment_stays_inside_its_entry() {
    let text = notes(&MULTI_LINE_COMMENT);
    assert_eq!(
        development_entries(&text),
        vec![
            "- **A.** One,\n  <!-- a note for reviewers\n\nunindented text inside the comment\n  -->\n  and its continuation.",
            "- **B.** Two."
        ]
    );
}

#[test]
fn changelog_flow_start_release_takes_an_entry_with_an_indented_multi_line_comment_whole() {
    let text = notes(&MULTI_LINE_COMMENT);
    let after = start_release(&text, "0.60.0").expect("drafted");
    let dev = after
        .get(after.find("## Development version").expect("dev")..)
        .expect("dev");
    assert!(
        !dev.contains("-->") && !dev.contains("continuation") && !dev.contains("unindented text"),
        "{dev}"
    );
    let new = after
        .get(after.find("## 0.60.0").expect("new")..after.find("## 0.55.0").expect("old"))
        .expect("new");
    assert!(
        new.contains("unindented text inside the comment\n  -->\n  and its continuation."),
        "{new}"
    );
}

#[test]
fn changelog_flow_only_a_published_crates_deleted_changelog_is_ignored() {
    let repo = Repo::new("moved-changelog");
    repo.write(
        "testdata/examples/sample/CHANGELOG.md",
        "# The sample's history, long enough to move\n",
    );
    let base = repo.commit("example changelog");
    repo.git(&[
        "mv",
        "testdata/examples/sample/CHANGELOG.md",
        "testdata/archive-CHANGELOG.md",
    ]);
    repo.commit("move");
    let problems = check_pr(repo.root(), &base, "HEAD", "").expect("check");
    assert!(
        problems
            .iter()
            .any(|p| p.contains("testdata/examples/sample/CHANGELOG.md")),
        "{problems:?}"
    );
}

#[test]
fn changelog_flow_a_link_with_a_title_in_parentheses_is_rewritten() {
    let out = make(&notes(&[
        "- **Keys.** See [Keyboard](reference/keyboard.md (Keyboard reference)).",
    ]));
    assert!(
        out.contains(
            "[Keyboard](https://openchuck.cam/latest/reference/keyboard.html (Keyboard reference))"
        ),
        "{out}"
    );
}

// ------------------------------------------- the sections of the Development version (record 0704)

/// A Development version with the given `(heading, bullets)` groups, written as `### heading`.
fn grouped(groups: &[(&str, &[&str])]) -> String {
    let mut dev: Vec<String> = Vec::new();
    for (heading, bullets) in groups {
        dev.push(format!("### {heading}"));
        dev.push(String::new());
        dev.extend(bullets.iter().map(|b| (*b).to_string()));
        dev.push(String::new());
    }
    let refs: Vec<&str> = dev.iter().map(String::as_str).collect();
    page(&refs, &["0.55.0"])
}

const UI: &str = "UI and workflow";
const OPS: &str = "Operations and strategies";
const SIM: &str = "Simulation";
const GCODE: &str = "G-code generation and posts";

#[test]
fn changelog_sections_the_list_holds_the_owners_four_in_the_programs_order() {
    assert!((6..=9).contains(&SECTIONS.len()), "{SECTIONS:?}");
    let at = |name: &str| SECTIONS.iter().position(|s| *s == name).expect(name);
    assert!(at(UI) < at(OPS) && at(OPS) < at(SIM) && at(SIM) < at(GCODE));
    let unique: BTreeSet<&str> = SECTIONS.iter().copied().collect();
    assert_eq!(unique.len(), SECTIONS.len());
}

#[test]
fn changelog_sections_entries_are_grouped_under_their_headings() {
    let text = grouped(&[
        (UI, &["- **Keys.** One.", "- **Dialogs.** Two."]),
        (OPS, &["- **Facing.** Three,", "  on two lines."]),
    ]);
    let groups = development_groups(&text);
    assert_eq!(groups.len(), 2);
    assert_eq!(groups[0].heading.as_deref(), Some(UI));
    assert_eq!(
        groups[0].entries,
        vec!["- **Keys.** One.", "- **Dialogs.** Two."]
    );
    assert_eq!(groups[1].heading.as_deref(), Some(OPS));
    assert_eq!(
        groups[1].entries,
        vec!["- **Facing.** Three,\n  on two lines."]
    );
    // Every entry, in page order, whatever its section.
    assert_eq!(development_entries(&text).len(), 3);
}

#[test]
fn changelog_sections_bullets_before_the_first_heading_have_no_section() {
    let text = page(
        &[
            "- **Flat.** One.",
            "",
            "### Simulation",
            "",
            "- **Load.** Two.",
        ],
        &["0.55.0"],
    );
    let groups = development_groups(&text);
    assert_eq!(groups[0].heading, None);
    assert_eq!(groups[0].entries, vec!["- **Flat.** One."]);
    assert_eq!(groups[1].heading.as_deref(), Some(SIM));
}

#[test]
fn changelog_sections_a_heading_right_after_a_bullet_ends_it() {
    let text = page(
        &[
            "### UI and workflow",
            "",
            "- **Keys.** One.",
            "### Simulation",
            "- **Load.** Two.",
        ],
        &["0.55.0"],
    );
    let groups = development_groups(&text);
    assert_eq!(groups[0].entries, vec!["- **Keys.** One."]);
    assert_eq!(groups[1].entries, vec!["- **Load.** Two."]);
}

fn changed_page() -> Vec<String> {
    files(&["apps/openchuck-ui/src/a.rs", NOTES_PATH])
}

#[test]
fn changelog_sections_a_new_bullet_in_any_known_section_passes() {
    for section in SECTIONS {
        let base = grouped(&[(UI, &["- **Old.** Already there."])]);
        let head = if section == UI {
            grouped(&[(UI, &["- **Old.** Already there.", "- **New.** New."])])
        } else {
            grouped(&[
                (UI, &["- **Old.** Already there."]),
                (section, &["- **New.** New."]),
            ])
        };
        let problems = pr_problems(&changed_page(), &base, &head, "");
        assert!(problems.is_empty(), "{section}: {problems:?}");
    }
}

#[test]
fn changelog_sections_a_new_bullet_outside_a_section_fails_and_names_the_sections() {
    let base = grouped(&[(UI, &["- **Old.** Already there."])]);
    let head = page(
        &[
            "- **New.** Flat.",
            "",
            "### UI and workflow",
            "",
            "- **Old.** Already there.",
        ],
        &["0.55.0"],
    );
    let problems = pr_problems(&changed_page(), &base, &head, "").join("\n");
    assert!(problems.contains("- **New.** Flat."), "{problems}");
    for section in SECTIONS {
        assert!(problems.contains(section), "{section} not in {problems}");
    }
}

#[test]
fn changelog_sections_a_new_bullet_under_an_unknown_heading_fails() {
    let base = grouped(&[(UI, &["- **Old.** Already there."])]);
    let head = grouped(&[
        (UI, &["- **Old.** Already there."]),
        ("Misc", &["- **New.** New."]),
    ]);
    let problems = pr_problems(&changed_page(), &base, &head, "").join("\n");
    assert!(problems.contains("Misc"), "{problems}");
    assert!(problems.contains("- **New.** New."), "{problems}");
}

#[test]
fn changelog_sections_a_misplaced_bullet_fails_even_with_the_escape_hatch() {
    let base = grouped(&[(UI, &["- **Old.** Already there."])]);
    let head = page(
        &[
            "- **New.** Flat.",
            "",
            "### UI and workflow",
            "",
            "- **Old.** Already there.",
        ],
        &["0.55.0"],
    );
    let problems = pr_problems(&changed_page(), &base, &head, "No user-visible change: x");
    assert_eq!(problems.len(), 1, "{problems:?}");
}

#[test]
fn changelog_sections_a_repeated_or_out_of_order_heading_fails() {
    let base = grouped(&[(UI, &["- **A.** One."])]);
    let repeated = grouped(&[
        (UI, &["- **A.** One."]),
        (OPS, &["- **B.** Two."]),
        (UI, &["- **C.** Three."]),
    ]);
    let problems = pr_problems(&changed_page(), &base, &repeated, "").join("\n");
    assert!(problems.contains("more than once"), "{problems}");
    let order = grouped(&[(OPS, &["- **B.** Two."]), (UI, &["- **A.** One."])]);
    let problems = pr_problems(&changed_page(), &base, &order, "").join("\n");
    assert!(problems.contains("order"), "{problems}");
}

#[test]
fn changelog_sections_a_heading_with_no_bullets_fails() {
    let base = grouped(&[(UI, &["- **A.** One."])]);
    let head = grouped(&[(UI, &["- **A.** One.", "- **B.** Two."]), (SIM, &[])]);
    let problems = pr_problems(&changed_page(), &base, &head, "").join("\n");
    assert!(
        problems.contains("Simulation") && problems.contains("no bullets"),
        "{problems}"
    );
}

#[test]
fn changelog_sections_problems_already_on_the_base_are_not_this_pull_requests() {
    // A flat bullet and an unknown heading that the base already has, and the pull request leaves.
    let dev_base = ["- **Flat.** Old.", "", "### Misc", "", "- **Odd.** Old."];
    let base = page(&dev_base, &["0.55.0"]);
    let head = page(
        &[
            &dev_base[..],
            &["", "### Simulation", "", "- **New.** New."],
        ]
        .concat(),
        &["0.55.0"],
    );
    // The unknown heading comes before a known one, which is no new problem either.
    let problems = pr_problems(&changed_page(), &base, &head, "");
    assert!(problems.is_empty(), "{problems:?}");
}

#[test]
fn changelog_sections_the_notes_keep_the_sections_in_order() {
    let out = make(&grouped(&[
        (UI, &["- **Keys.** One."]),
        (OPS, &["- **Facing.** Two."]),
    ]));
    let ui = out
        .find(&format!(
            "<details><summary><strong>{UI} (1)</strong></summary>\n\n- **Keys.** One.\n\n</details>"
        ))
        .expect("UI section");
    let ops = out
        .find(&format!(
            "<details><summary><strong>{OPS} (1)</strong></summary>\n\n- **Facing.** Two.\n\n</details>"
        ))
        .expect("ops section");
    assert!(ui < ops, "{out}");
    assert!(!out.contains(SIM));
    assert!(
        !out.contains("### "),
        "the sections fold instead of being headings: {out}"
    );
    assert!(!out.contains("<details open"), "closed by default: {out}");
    assert!(!out.contains("\n\n\n"));
}

#[test]
fn changelog_sections_bullets_with_no_section_come_first_in_the_notes() {
    let out = make(&page(
        &[
            "- **Flat.** One.",
            "",
            "### Simulation",
            "",
            "- **Load.** Two.",
        ],
        &["0.55.0"],
    ));
    let flat = out.find("- **Flat.** One.").expect("flat");
    let sim = out.find("<summary><strong>Simulation (1)").expect("sim");
    assert!(flat < sim, "{out}");
}

#[test]
fn changelog_sections_a_section_left_out_of_shortened_notes_loses_its_heading() {
    let many: Vec<String> = (0..100)
        .map(|i| format!("- **Entry {i}.** {}", "words ".repeat(40)))
        .collect();
    let refs: Vec<&str> = many.iter().map(String::as_str).collect();
    let text = grouped(&[(UI, &refs), (SIM, &["- **Last.** Load."])]);
    let out = nightly_notes(&text, NOTICE, SHA, "20261123", REPO, GUIDE, 6000).expect("notes");
    assert!(out.chars().count() <= 6000);
    // The count is of the bullets listed; the line after the list counts the rest.
    let listed = out.matches("- **Entry ").count();
    assert!(
        out.contains(&format!(
            "<summary><strong>{UI} ({listed})</strong></summary>"
        )),
        "{out}"
    );
    assert!(!out.contains(SIM), "{out}");
    assert_eq!(
        out.matches("<details>").count(),
        out.matches("</details>").count()
    );
    assert!(out.contains(" more changes are in the [release notes"));
}

#[test]
fn changelog_sections_start_release_moves_the_sections_whole_and_in_order() {
    let text = grouped(&[
        (UI, &["- **Keys.** One."]),
        (
            OPS,
            &[
                "- **Fixed: a marker.** Three.",
                "- **Facing.** Two.",
                "- **Fixed: a label.** Four.",
            ],
        ),
    ]);
    let after = start_release(&text, "0.60.0").expect("drafted");
    let new = after.find("## 0.60.0").expect("new");
    let old = after.find("## 0.55.0").expect("old");
    let section = after.get(new..old).expect("section");
    let ui = section
        .find(&format!("### {UI}\n\n- **Keys.** One."))
        .expect("ui");
    let ops = section
        .find(&format!(
            "### {OPS}\n\n- **Facing.** Two.\n- **Fixed: a marker.** Three.\n- **Fixed: a label.** Four."
        ))
        .expect("ops");
    assert!(ui < ops, "{section}");
    let dev = after
        .get(after.find("## Development version").expect("dev")..)
        .expect("dev");
    assert!(!dev.contains("### "), "{dev}");
    assert!(development_groups(&after).is_empty());
}

#[test]
fn changelog_sections_the_real_release_notes_are_all_in_known_sections() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("root");
    let text = std::fs::read_to_string(root.join(NOTES_PATH)).expect("release notes");
    assert!(
        section_problems(&text).is_empty(),
        "{:?}",
        section_problems(&text)
    );
    for group in development_groups(&text) {
        let heading = group.heading.unwrap_or_default();
        assert!(
            SECTIONS.contains(&heading.as_str()),
            "{heading}: {:?}",
            group.entries
        );
    }
}

#[test]
fn changelog_sections_a_heading_of_another_level_is_no_section_and_moves_as_written() {
    let text = page(
        &[
            "### Simulation",
            "",
            "- **Load.** One.",
            "",
            "#### Notes",
            "",
            "- **Odd.** Two.",
        ],
        &["0.55.0"],
    );
    let problems = section_problems(&text).join("\n");
    assert!(problems.contains("'#### Notes'"), "{problems}");
    let after = start_release(&text, "0.60.0").expect("drafted");
    assert!(after.contains("#### Notes\n\n- **Odd.** Two."), "{after}");
    let out = make(&text);
    assert!(
        out.contains("<summary><strong>Notes (1)</strong></summary>\n\n- **Odd.** Two."),
        "{out}"
    );
}

#[test]
fn changelog_sections_a_page_with_no_development_version_has_no_sections_or_problems() {
    let text = "# Release notes\n\n## 0.55.0\n\n### Fixed\n\n- a\n";
    assert!(development_groups(text).is_empty());
    assert!(section_problems(text).is_empty());
}

#[test]
fn changelog_sections_the_fixes_of_a_section_are_listed_last_in_the_notes() {
    let out = make(&grouped(&[(
        OPS,
        &[
            "- **Fixed: a marker.** One.",
            "- **Facing.** Two,",
            "  on two lines.",
            "- **Fixed: a label.** Three.",
            "- **Swarf.** Four.",
        ],
    )]));
    let want = format!(
        "<details><summary><strong>{OPS} (4)</strong></summary>\n\n- **Facing.** Two,\n  on two lines.\n\
         - **Swarf.** Four.\n- **Fixed: a marker.** One.\n- **Fixed: a label.** Three.\n\n</details>"
    );
    assert!(out.contains(&want), "{out}");
}

#[test]
fn changelog_sections_a_fix_is_a_bullet_whose_bold_lead_starts_fixed() {
    for fix in [
        "- **Fixed: a marker.** One.",
        "* **Fixed: x**",
        "+ **Fixed:** y",
    ] {
        assert!(is_fix(fix), "{fix}");
    }
    for not in [
        "- **Facing.** Fixed: a marker.",
        "- Fixed: no bold lead.",
        "- **Fixed** without a colon.",
        "- **Fixes.** Several.",
    ] {
        assert!(!is_fix(not), "{not}");
    }
}

#[test]
fn changelog_sections_the_user_guide_build_folds_the_same_sections() {
    // The guide's build (user-docs/tools/build.py, Python, run without the Rust toolchain) folds the
    // sections on the release notes page: its list of names must be this one.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("root");
    let build = std::fs::read_to_string(root.join("user-docs/tools/build.py")).expect("build.py");
    let start = build
        .find("SECTIONS = (")
        .expect("a SECTIONS tuple in build.py");
    let body = build
        .get(start..)
        .and_then(|b| b.split(')').next())
        .expect("tuple");
    let names: Vec<&str> = body.split('"').skip(1).step_by(2).collect();
    assert_eq!(names, SECTIONS.to_vec());
}

// A heading inside an HTML comment is no section (CodeRabbit on #985): a commented-out section and
// its bullet stay hidden, and stay in the Development version with both comment markers.
fn with_commented_section() -> String {
    page(
        &[
            "### UI and workflow",
            "",
            "- **Keys.** One.",
            "",
            "<!--",
            "### Simulation",
            "",
            "- **Hidden.** Not yet.",
            "-->",
        ],
        &["0.55.0"],
    )
}

#[test]
fn changelog_sections_a_commented_section_is_not_published_in_the_notes() {
    let text = with_commented_section();
    let out = make(&text);
    assert!(!out.contains("Hidden"), "{out}");
    assert!(!out.contains(SIM), "{out}");
    assert!(out.contains(&format!("<summary><strong>{UI} (1)</strong></summary>")));
    assert_eq!(development_groups(&text).len(), 1);
    assert!(
        section_problems(&text).is_empty(),
        "{:?}",
        section_problems(&text)
    );
}

#[test]
fn changelog_sections_start_release_leaves_a_commented_section_whole() {
    let after = start_release(&with_commented_section(), "0.60.0").expect("drafted");
    let dev = after
        .get(after.find("## Development version").expect("dev")..)
        .expect("dev");
    assert!(
        dev.contains("<!--\n### Simulation\n\n- **Hidden.** Not yet.\n-->"),
        "{dev}"
    );
    let new = after
        .get(..after.find("## 0.55.0").expect("old"))
        .expect("new");
    assert!(!new.contains("Hidden"), "{new}");
    assert!(!new.contains("-->\n\nGenerated"), "{new}");
}

// ------------------------------------------------------------------ the user guide line (issue #441)

fn guide_run(changed: &[&str], body: &str) -> Findings {
    let base = notes(&["- **Old.** Already there."]);
    let head = notes(&["- **Old.** Already there.", "- **New.** Something new."]);
    super::pr_problems(&files(changed), &base, &head, body)
}

#[test]
fn changelog_flow_guide_a_program_change_needs_the_guide_line_or_a_guide_page() {
    let code = &["apps/openchuck-ui/src/a.rs"];
    let problems = guide_run(code, "## Summary\n\nWork.\n").join("\n");
    assert!(problems.contains("User guide"), "{problems}");
    // A guide page changed in the same pull request answers it.
    assert!(
        guide_run(
            &[
                "apps/openchuck-ui/src/a.rs",
                "user-docs/src/reference/settings.md"
            ],
            "",
        )
        .is_empty()
    );
    // So does a line that says it, in any of the usual list and emphasis forms.
    for line in [
        "User guide: updated, the settings page",
        "- **User guide:** updated, the settings page",
        "user guide: no change needed, an internal rename",
    ] {
        assert!(
            guide_run(code, &format!("Work.\n\n{line}\n")).is_empty(),
            "{line}"
        );
    }
}

#[test]
fn changelog_flow_guide_the_line_needs_a_reason_not_the_placeholder() {
    let code = &["crates/openchuck-app/src/a.rs"];
    for line in [
        "User guide:",
        "User guide: <updated, or why not>",
        "User guide:   ",
    ] {
        assert!(
            !guide_run(code, &format!("{line}\n")).is_empty(),
            "{line:?}"
        );
    }
}

#[test]
fn changelog_flow_guide_the_release_notes_alone_do_not_count_as_a_guide_page() {
    let problems = guide_run(
        &[
            "apps/openchuck-ui/src/a.rs",
            "user-docs/src/release-notes.md",
        ],
        "",
    );
    assert!(!problems.is_empty());
}

#[test]
fn changelog_flow_guide_the_no_user_visible_change_line_is_enough() {
    assert!(
        guide_run(
            &["apps/openchuck-ui/src/a.rs"],
            "No user-visible change: an internal rename\n",
        )
        .is_empty()
    );
}

#[test]
fn changelog_flow_guide_a_change_that_is_only_to_the_guide_needs_no_line() {
    assert!(guide_run(&["user-docs/src/start/install.md"], "").is_empty());
}

#[test]
fn changelog_flow_guide_the_message_says_what_to_do() {
    let problems = guide_run(&["apps/openchuck-ui/src/a.rs"], "").join("\n");
    assert!(
        problems.contains("'User guide: <updated, or why not>'"),
        "{problems}"
    );
}

#[test]
fn issue_1247_version_subsection_keeps_a_fenced_shell_comment() {
    let text = "# Release notes\n\n## 1.2.3\n\n### Before you use it\n\nRun:\n\n```sh\n# check first\ncargo xtask check\n```\n\nThen read the warning.\n\n### Known limitations\n\n- A thing.\n";
    let body = version_subsection(text, "1.2.3", "Before you use it").unwrap();
    assert!(body.contains("# check first"), "{body}");
    assert!(body.contains("Then read the warning."), "{body}");
    assert!(!body.contains("Known limitations"), "{body}");
}

#[test]
fn issue_1247_a_fenced_second_level_heading_does_not_end_the_version_section() {
    let text = "# Release notes\n\n## 1.2.3\n\n### Before you use it\n\n```sh\n## step 2\ncargo xtask check\n```\n\nThen read the warning.\n\n## 1.2.2\n\nOlder.\n";
    let body = version_subsection(text, "1.2.3", "Before you use it").unwrap();
    assert!(body.contains("cargo xtask check\n```"), "{body}");
    assert!(body.ends_with("Then read the warning."), "{body}");
}

#[test]
fn issue_1247_a_one_line_triple_backtick_code_span_is_no_fence() {
    let text = "# Release notes\n\n## Development version\n\n```cargo xtask check``` must pass first.\n\n## 1.2.3\n\n### Before you use it\n\n```cargo xtask check``` must pass first.\n\nRead on.\n\n## 1.2.2\n\nOlder.\n";
    let lines: Vec<&str> = text.lines().collect();
    let headings: Vec<String> = sections(&lines).into_iter().map(|s| s.heading).collect();
    assert_eq!(headings, ["Development version", "1.2.3", "1.2.2"]);
    let body = version_subsection(text, "1.2.3", "Before you use it").unwrap();
    assert!(body.ends_with("Read on."), "{body}");
    assert!(!body.contains("Older."), "{body}");
}

#[test]
fn issue_1247_a_literal_comment_opener_in_a_fence_does_not_hide_the_closing_fence() {
    let text = "# Release notes\n\n## 1.2.3\n\n### Before you use it\n\n```html\n<!-- an example\n```\n\nRead on.\n\n<!-- real comment -->\n\n## 1.2.2\n\nOlder.\n";
    let lines: Vec<&str> = text.lines().collect();
    let headings: Vec<String> = sections(&lines).into_iter().map(|s| s.heading).collect();
    assert_eq!(headings, ["1.2.3", "1.2.2"]);
    let body = version_subsection(text, "1.2.3", "Before you use it").unwrap();
    assert!(body.contains("<!-- an example\n```\n\nRead on."), "{body}");
    assert!(!body.contains("Older."), "{body}");
}

#[test]
fn issue_1247_an_indented_code_line_with_backticks_is_no_fence_opener() {
    let text = "# Release notes\n\n## 1.2.3\n\n### Before you use it\n\nExample:\n\n    ```\n\nRead on.\n\n## 1.2.2\n\nOlder.\n";
    let lines: Vec<&str> = text.lines().collect();
    let headings: Vec<String> = sections(&lines).into_iter().map(|s| s.heading).collect();
    assert_eq!(headings, ["1.2.3", "1.2.2"]);
    let body = version_subsection(text, "1.2.3", "Before you use it").unwrap();
    assert!(body.ends_with("Read on."), "{body}");
}

#[test]
fn issue_1247_a_closing_fence_matches_the_opener_in_length_and_has_no_text() {
    // A shorter run, or a run with text after it, does not close a four-backtick fence.
    let text = "# Release notes\n\n## 1.2.3\n\n### Before you use it\n\n````md\n```\n```text\n## inside\n````\n\nRead on.\n\n## 1.2.2\n\nOlder.\n";
    let lines: Vec<&str> = text.lines().collect();
    let headings: Vec<String> = sections(&lines).into_iter().map(|s| s.heading).collect();
    assert_eq!(headings, ["1.2.3", "1.2.2"]);
    let body = version_subsection(text, "1.2.3", "Before you use it").unwrap();
    assert!(body.contains("## inside\n````\n\nRead on."), "{body}");
    assert!(!body.contains("Older."), "{body}");
}

#[test]
fn issue_1247_a_fenced_example_heading_is_not_a_merge_target() {
    let released = "# Release notes\n\n## Development version\n\n### Simulation\n\n- **New.** A new thing.\n\n## 1.2.3\n\n### Before you use it\n\n```html\n<!-- example\n### Simulation\n```\n\n<!-- real comment -->\n\n### What has changed\n\n- Old.\n\n## 1.2.2\n\nOlder.\n";
    let lines: Vec<&str> = released.lines().collect();
    let hidden = comment_mask(&lines);
    let at = released
        .lines()
        .position(|l| l == "### Simulation")
        .unwrap();
    let fenced_at = released
        .lines()
        .enumerate()
        .filter(|(_, l)| *l == "### Simulation")
        .nth(1)
        .unwrap()
        .0;
    assert!(!hidden[at]);
    assert!(hidden[fenced_at]);
}

#[test]
fn issue_1247_indented_backticks_at_the_start_of_the_before_text_stay_indented() {
    let text = "# Release notes\n\n## 1.2.3\n\n### Before you use it\n\n    ```\n\nRead on.\n\n## 1.2.2\n\nOlder.\n";
    let body = version_subsection(text, "1.2.3", "Before you use it").unwrap();
    assert!(body.starts_with("    ```"), "{body}");
}
