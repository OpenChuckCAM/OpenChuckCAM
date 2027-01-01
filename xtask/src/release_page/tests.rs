// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tests of the release page text (NFR-12; issue #833).

use super::*;

const NOTICE: &str = "Generated G-code must be verified by the user before it is run on a machine. \
OpenChuckCAM does not guarantee that a program is safe or correct for any machine, tool or setup.";

fn notes(before: &str) -> String {
    format!(
        "# Release notes\n\n## 1.2.3\n\nA release.\n\n### Before you use it\n\n{before}\n\n### Known limitations\n\n- A thing.\n\n## 1.2.2\n\nOlder.\n\n### Before you use it\n\nOld text.\n"
    )
}

fn inputs<'a>(release_notes: &'a str, candidate: Option<&'a str>) -> Inputs<'a> {
    Inputs {
        version: "1.2.3",
        candidate,
        sha: "abc123",
        name: "openchuckcam-1.2.3",
        repo: "Owner/Repo",
        tag: "app-v1.2.3",
        notice: NOTICE,
        release_notes,
    }
}

fn template() -> String {
    std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join(TEMPLATE_PATH),
    )
    .unwrap()
}

#[test]
fn req_nfr_12_page_has_the_notice_word_for_word() {
    let n = notes("The Z1 feed limit is unconfirmed.");
    let page = render(&template(), &inputs(&n, None)).unwrap();
    assert!(page.contains(&format!("**{NOTICE}**")));
}

#[test]
fn issue_833_page_has_headings_and_the_notes_text() {
    let n = notes("The Z1 feed limit is unconfirmed.");
    let page = render(&template(), &inputs(&n, None)).unwrap();
    for heading in [
        "## Before you use it",
        "## Downloads",
        "## The programs are not signed or notarised",
    ] {
        assert!(page.contains(heading), "{heading}");
    }
    assert!(page.contains("The Z1 feed limit is unconfirmed."));
    assert!(!page.contains("Old text."));
    assert!(page.starts_with("OpenChuckCAM 1.2.3, built from abc123."));
    assert!(page.contains(
        "](https://github.com/Owner/Repo/blob/app-v1.2.3/user-docs/src/release-notes.md)"
    ));
    assert!(page.contains("openchuckcam-1.2.3-examples.zip"));
}

#[test]
fn issue_833_page_makes_no_quality_claim_and_names_no_internal_id() {
    let n = notes("Some values are unconfirmed.");
    let page = render(&template(), &inputs(&n, None)).unwrap();
    assert!(!page.to_lowercase().contains("release gate"));
    assert!(!page.contains("passed"));
    assert!(changelog::internal_number(&page).is_none());
}

#[test]
fn issue_833_internal_number_in_the_notes_text_is_refused() {
    let n = notes("Recorded in decision 0106.");
    let problems = render(&template(), &inputs(&n, None)).unwrap_err();
    assert!(problems.iter().any(|p| p.contains("decision 0106")));
}

#[test]
fn issue_833_missing_before_text_is_refused() {
    let problems = render(
        &template(),
        &inputs("# Release notes\n\n## 1.2.3\n\nText.\n", None),
    )
    .unwrap_err();
    assert!(problems.iter().any(|p| p.contains("Before you use it")));
}

#[test]
fn issue_833_relative_link_in_before_text_is_refused() {
    let n = notes("See [limits](start/limitations.md).");
    assert!(render(&template(), &inputs(&n, None)).is_err());
}

#[test]
fn issue_777_candidate_page_says_pre_release_and_release_page_does_not() {
    let n = notes("Unconfirmed values.");
    let rc = render(&template(), &inputs(&n, Some("2"))).unwrap();
    assert!(rc.starts_with("OpenChuckCAM 1.2.3 release candidate 2, built from abc123."));
    assert!(rc.contains("a pre-release for testing, not the release"));
    assert!(rc.contains("\"release candidate 2\" in Help > About"));
    let release = render(&template(), &inputs(&n, None)).unwrap();
    assert!(!release.contains("release candidate"));
}

#[test]
fn issue_833_unfilled_placeholder_is_refused() {
    let n = notes("Unconfirmed values.");
    let problems = render(
        "{{WHAT}} {{OTHER}}\n{{NOTICE}} {{BEFORE}}",
        &inputs(&n, None),
    )
    .unwrap_err();
    assert!(problems.iter().any(|p| p.contains("{{OTHER}}")));
}

#[test]
fn issue_833_template_without_the_notice_is_refused() {
    let n = notes("Unconfirmed values.");
    let problems = render("{{WHAT}} {{BEFORE}}", &inputs(&n, None)).unwrap_err();
    assert!(problems.iter().any(|p| p.contains("notice")));
}

#[test]
fn issue_1247_reference_style_relative_link_in_before_text_is_refused() {
    let n = notes("See [the limits][limits].\n\n[limits]: start/limitations.md");
    let problems = render(&template(), &inputs(&n, None)).unwrap_err();
    assert!(problems.iter().any(|p| p.contains("full web address")));
}

#[test]
fn issue_1247_reference_style_absolute_link_in_before_text_is_kept() {
    let n = notes("See [the limits][limits].\n\n[limits]: https://example.org/limits");
    let page = render(&template(), &inputs(&n, None)).unwrap();
    assert!(page.contains("[limits]: https://example.org/limits"));
}

#[test]
fn issue_1247_placeholder_text_in_before_text_is_not_expanded() {
    let n = notes("Write {{VERSION}} and {{NAME}} as typed.");
    let page = render(&template(), &inputs(&n, None)).unwrap();
    assert!(page.contains("Write {{VERSION}} and {{NAME}} as typed."));
}

#[test]
fn issue_1247_placeholder_text_in_the_notice_is_not_expanded_either() {
    let n = notes("Unconfirmed values.");
    let mut i = inputs(&n, None);
    i.notice = "Verify G-code {{VERSION}}.";
    let page = render("{{NOTICE}} {{WHAT}}", &i).unwrap();
    assert!(page.starts_with("Verify G-code {{VERSION}}."));
}

#[test]
fn issue_1247_dry_run_preview_links_notes_at_the_commit_when_there_is_no_tag() {
    let yml = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join(".github/workflows/release.yml"),
    )
    .unwrap();
    let start = yml.find("- name: Release page text").unwrap();
    let step = &yml[start..];
    let end = step[1..]
        .find("      - name:")
        .map_or(step.len(), |e| e + 1);
    let step = &step[..end];
    assert!(step.contains("--tag \"${TAG:-$SHA}\""), "{step}");
}

#[test]
fn issue_1247_a_footnote_definition_is_no_relative_link() {
    let n = notes("Values are unconfirmed[^1].\n\n[^1]: Measured on one machine only.");
    assert!(render(&template(), &inputs(&n, None)).is_ok());
    let n = notes("Values are unconfirmed[^1].\n\n[^1]: See [it](start/limits.md).");
    assert!(render(&template(), &inputs(&n, None)).is_err());
}

#[test]
fn issue_1247_a_fenced_second_level_heading_line_stays_in_the_before_text() {
    let n = notes("Run:\n\n```sh\n## step 2\ncargo xtask check\n```\n\nThen read the warning.");
    let page = render(&template(), &inputs(&n, None)).unwrap();
    assert!(page.contains("## step 2\ncargo xtask check\n```\n\nThen read the warning."));
}

#[test]
fn issue_1248_a_link_in_fenced_code_is_no_relative_link() {
    let n = notes("Example:\n\n```md\n[x]: local.txt\nSee [it](start/limits.md).\n```\n\nRead it.");
    assert!(render(&template(), &inputs(&n, None)).is_ok());
    let n = notes("Example:\n\n```md\n[x]: local.txt\n```\n\nSee [it](start/limits.md).");
    assert!(render(&template(), &inputs(&n, None)).is_err());
}

#[test]
fn issue_1250_indented_backticks_do_not_hide_a_later_relative_link() {
    let n = notes("    ```\n\nSee [it](start/limits.md).");
    assert!(render(&template(), &inputs(&n, None)).is_err());
}

fn workflow(name: &str) -> String {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows");
    std::fs::read_to_string(dir.join(name)).unwrap()
}

/// The published page links to the guide of its own version, which the release adds to the site.
#[test]
fn issue_1333_the_published_page_gives_the_address_of_its_own_guide() {
    let yml = workflow("release.yml");
    let start = yml
        .find("- name: Note the guide's manifest in the release notes")
        .unwrap();
    let step = &yml[start..];
    let step = &step[..step.find("gh release edit").unwrap()];
    assert!(step.contains("https://openchuck.cam/v$VERSION/"), "{step}");
}

/// The command that reads the notice for an archive's README gives the notice word for word
/// (NFR-12), whichever line ends the checkout has: on Windows they are CRLF.
#[cfg(unix)]
#[test]
fn issue_1333_req_nfr_12_the_readme_notice_is_whole_with_either_line_end() {
    let yml = workflow("build-archives.yml");
    let command = yml
        .lines()
        .map(str::trim)
        .find(|l| l.starts_with("notice=$(perl "))
        .unwrap();
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let expected = crate::changelog::read_notice(&root).unwrap();
    let file = "crates/openchuck-types/src/notice.rs";
    let lf = std::fs::read_to_string(root.join(file))
        .unwrap()
        .replace("\r\n", "\n");
    for (ends, source) in [("lf", lf.clone()), ("crlf", lf.replace('\n', "\r\n"))] {
        let dir = std::env::temp_dir().join(format!("xtask-notice-{ends}-{}", std::process::id()));
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, source).unwrap();
        let out = std::process::Command::new("bash")
            .arg("-c")
            .arg(format!("{command}\nprintf %s \"$notice\""))
            .current_dir(&dir)
            .output()
            .unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(out.status.success(), "{ends}: {out:?}");
        assert_eq!(String::from_utf8(out.stdout).unwrap(), expected, "{ends}");
    }
}
