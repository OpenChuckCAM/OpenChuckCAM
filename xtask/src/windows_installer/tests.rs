// SPDX-License-Identifier: AGPL-3.0-or-later
//! Tests of the Windows installer's tools (decision 0718, OI-2289; NFR-02, NFR-06, NFR-10, NFR-12).

#![allow(clippy::unwrap_used)]

use super::*;

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn script() -> String {
    std::fs::read_to_string(root().join(SCRIPT)).unwrap()
}

/// A scratch folder of its own, removed when dropped.
struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "oc-installer-{tag}-{}-{}",
            std::process::id(),
            N.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A staged archive folder with every required file and one in a folder.
fn stage(dir: &Path) -> PathBuf {
    let stage = dir.join("stage");
    std::fs::create_dir_all(stage.join("sub")).unwrap();
    for name in REQUIRED {
        std::fs::write(stage.join(name), format!("{name}\n")).unwrap();
    }
    std::fs::write(stage.join("sub").join("extra.txt"), "extra\n").unwrap();
    stage
}

fn options(dir: &Path, channel: Channel, out: &str) -> BuildOptions {
    BuildOptions {
        stage: stage(dir),
        channel,
        version: "0.79.0".into(),
        commit_time: 1_764_432_000,
        label: "0.79.0".into(),
        out: dir.join(out),
    }
}

/// Decision 0718 items 7 and 16: the two uninstall keys are permanent. The script, the record and
/// these constants say the same, so one cannot change without the others.
#[test]
fn req_nfr_02_the_installer_keeps_its_permanent_identities() {
    let script = script();
    assert!(
        script_findings(&script).is_empty(),
        "{:?}",
        script_findings(&script)
    );
    let record =
        std::fs::read_to_string(root().join("docs/decisions/0718-windows-installer.md")).unwrap();
    for guid in [RELEASE_GUID, PRERELEASE_GUID] {
        assert!(script.contains(guid), "{guid} in the script");
        assert!(record.contains(guid), "{guid} in decision 0718");
    }
    assert_ne!(RELEASE_GUID, PRERELEASE_GUID);
    // A changed GUID is a finding.
    let changed = script.replace(RELEASE_GUID, "{00000000-0000-0000-0000-000000000000}");
    assert!(
        script_findings(&changed)
            .iter()
            .any(|f| f.contains("permanent GUID"))
    );
}

/// Decision 0718 items 1 and 14: per user, no machine-wide key, no network call.
#[test]
fn req_nfr_02_the_installer_is_per_user_and_makes_no_network_call() {
    let script = script();
    assert!(script.contains("RequestExecutionLevel user"));
    for bad in [
        "WriteRegStr HKLM \"Software\\x\" \"a\" \"b\"",
        "RequestExecutionLevel admin",
        "inetc::get \"x\" \"y\"",
        "NSISdl::download \"x\" \"y\"",
        "File \"https://example.org/x\"",
        "ExecShell \"open\" \"x\"",
    ] {
        let text = format!("{script}\n{bad}\n");
        assert!(!script_findings(&text).is_empty(), "{bad} was accepted");
    }
    let without = script.replace("RequestExecutionLevel user", "");
    assert!(
        script_findings(&without)
            .iter()
            .any(|f| f.contains("administrator"))
    );
    // A comment may name them.
    let commented = format!("{script}\n; no HKLM, no https:// here\n");
    assert!(script_findings(&commented).is_empty());
}

/// NFR-12: no installer text implies the G-code or the program is verified, and the installer is
/// not described as signed.
#[test]
fn req_nfr_12_the_installer_says_nothing_that_implies_the_gcode_is_checked() {
    for bad in [
        "MessageBox MB_OK \"Your G-code is verified.\"",
        "DetailPrint \"Safe to run\"",
        "DetailPrint \"Certified build\"",
        "DetailPrint \"We guarantee the result\"",
        "DetailPrint \"A signed installer\"",
    ] {
        let text = format!("{}\n{bad}\n", script());
        assert!(!script_findings(&text).is_empty(), "{bad} was accepted");
    }
    // The script's own sentence says the installer is not signed.
    assert!(script().contains("not signed"));
    // The licence page holds the program's notice first, then the licence.
    let notice = crate::changelog::read_notice(&root()).unwrap();
    let page = licence_text(&notice, "THE LICENCE");
    assert!(page.starts_with(&notice));
    assert!(page.contains("THE LICENCE") && page.contains("OPENCASCADE-NOTICE.txt"));
}

/// The list of what is installed: relative paths with `\`, sorted, folders included; a stage with
/// no file or with a symbolic link is refused.
#[test]
fn req_nfr_02_the_file_list_is_what_the_stage_holds() {
    let scratch = Scratch::new("manifest");
    let stage = stage(&scratch.0);
    let files = manifest(&stage).unwrap();
    assert_eq!(files.len(), REQUIRED.len() + 1);
    assert!(files.windows(2).all(|w| w[0] < w[1]), "sorted: {files:?}");
    assert!(files.contains(&"sub\\extra.txt".to_owned()));
    assert!(files.contains(&"openchuck-ui.exe".to_owned()));
    let empty = scratch.0.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    assert!(manifest(&empty).is_err());
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(stage.join("README.txt"), stage.join("link.txt")).unwrap();
        assert!(
            manifest(&stage)
                .unwrap_err()
                .to_string()
                .contains("symbolic link")
        );
    }
}

/// NFR-10: a stage without the notice, a licence or a program is refused.
#[test]
fn req_nfr_10_a_stage_must_hold_the_programs_and_every_notice() {
    let scratch = Scratch::new("required");
    let stage = stage(&scratch.0);
    assert!(stage_findings(&stage).is_empty());
    for name in REQUIRED {
        let moved = stage.join(format!("{name}.moved"));
        std::fs::rename(stage.join(name), &moved).unwrap();
        let findings = stage_findings(&stage);
        assert_eq!(findings.len(), 1, "{name}: {findings:?}");
        assert!(findings[0].contains(name));
        std::fs::rename(moved, stage.join(name)).unwrap();
    }
}

#[test]
fn req_nfr_02_a_version_is_three_numbers() {
    assert_eq!(version_four("0.79.0").unwrap(), "0.79.0.0");
    assert_eq!(version_four("2026.2.1").unwrap(), "2026.2.1.0");
    for bad in [
        "0.79",
        "0.79.0.1",
        "a.b.c",
        "0.79.0-rc1",
        "",
        "1..2",
        "100000.0.0",
    ] {
        assert!(version_four(bad).is_err(), "{bad}");
    }
}

/// Decision 0718: the channels are `release` and `prerelease`, nothing else.
#[test]
fn req_nfr_02_the_channel_is_release_or_prerelease() {
    assert_eq!(Channel::parse("release").unwrap(), Channel::Release);
    assert_eq!(Channel::parse("prerelease").unwrap(), Channel::Prerelease);
    for bad in ["nightly", "Release", "", "pre-release"] {
        assert!(Channel::parse(bad).is_err(), "{bad}");
    }
}

/// A label the script cannot show is refused before `makensis` is run.
#[test]
fn req_nfr_07_a_label_with_a_special_character_is_refused() {
    let scratch = Scratch::new("label");
    for label in ["", "a\"b", "a$b", "a\\b", "a&b", "a\nb"] {
        let mut o = options(&scratch.0, Channel::Release, "x.exe");
        o.label = label.into();
        assert!(defines(&o, &root(), &scratch.0).is_err(), "{label:?}");
    }
    let good = options(&scratch.0, Channel::Prerelease, "x.exe");
    let defs = defines(&good, &root(), &scratch.0).unwrap();
    assert!(defs.contains(&"-DCHANNEL=prerelease".to_owned()));
    assert!(defs.contains(&"-DPRODUCT_VERSION_4=0.79.0.0".to_owned()));
    assert!(defs.iter().any(|d| d.starts_with("-DICON_FILE=")));
}

/// Whether NSIS is installed; the compile tests are skipped where it is not.
fn have_makensis() -> bool {
    if Command::new("makensis").arg("-VERSION").output().is_err() {
        eprintln!("makensis is not installed: the compile test is skipped");
        return false;
    }
    true
}

/// The script compiles for both channels with `makensis` (skipped where NSIS is not installed),
/// and the same inputs give the same installer, byte for byte (NFR-06). This test never lists the
/// installer, so it does not need 7-Zip.
#[test]
fn req_nfr_06_the_installer_builds_for_both_channels_and_the_same_inputs_give_the_same_bytes() {
    if !have_makensis() {
        return;
    }
    let scratch = Scratch::new("build");
    let mut sizes = Vec::new();
    for channel in [Channel::Release, Channel::Prerelease] {
        let a = build(
            &root(),
            &options(&scratch.0, channel, &format!("{}-a.exe", channel.word())),
        )
        .unwrap();
        let b = build(
            &root(),
            &options(&scratch.0, channel, &format!("{}-b.exe", channel.word())),
        )
        .unwrap();
        let (bytes_a, bytes_b) = (std::fs::read(&a).unwrap(), std::fs::read(&b).unwrap());
        assert!(bytes_a.starts_with(b"MZ"));
        assert_eq!(bytes_a, bytes_b, "{channel:?} is not reproducible");
        sizes.push(bytes_a.len());
    }
    assert_ne!(sizes[0], 0);
    // A different version is a different installer.
    let mut other = options(&scratch.0, Channel::Release, "c.exe");
    other.version = "0.80.0".into();
    other.label = "0.80.0".into();
    let c = build(&root(), &other).unwrap();
    let a = scratch.0.join("release-a.exe");
    assert_ne!(std::fs::read(c).unwrap(), std::fs::read(a).unwrap());
}

/// The checks pass on an installer built for each channel. They list the installer with 7-Zip
/// (`SEVENZIP`, default `7z`), so this test is skipped where that lister is missing; the
/// reproducibility test above does not depend on it.
#[test]
fn req_nfr_02_the_checks_pass_on_the_installers_built_for_both_channels() {
    if !have_makensis() {
        return;
    }
    let lister = std::env::var("SEVENZIP").unwrap_or_else(|_| "7z".to_owned());
    if Command::new(&lister).output().is_err() {
        eprintln!("{lister} is not installed: the installer's listing is not checked");
        return;
    }
    let scratch = Scratch::new("build-check");
    for channel in [Channel::Release, Channel::Prerelease] {
        let a = build(
            &root(),
            &options(&scratch.0, channel, &format!("{}.exe", channel.word())),
        )
        .unwrap();
        let stage = scratch.0.join("stage");
        let findings = check(&root(), &stage, &a, "0.79.0").unwrap();
        assert!(findings.is_empty(), "{channel:?}: {findings:?}");
    }
}

/// `check` reports a staged folder that lacks a file and an installer that is not a program.
#[test]
fn req_nfr_02_check_reports_a_missing_file_and_a_file_that_is_no_installer() {
    let scratch = Scratch::new("check");
    let stage = stage(&scratch.0);
    let fake = scratch.0.join("fake.exe");
    std::fs::write(&fake, "not a program").unwrap();
    let findings = check(&root(), &stage, &fake, "0.79.0").unwrap();
    assert!(
        findings.iter().any(|f| f.contains("not a Windows program")),
        "{findings:?}"
    );
    assert!(
        check(&root(), &stage, &scratch.0.join("missing.exe"), "0.79.0")
            .unwrap()
            .iter()
            .any(|f| f.contains("cannot read"))
    );
    std::fs::remove_file(stage.join("OPENCASCADE-NOTICE.txt")).unwrap();
    let findings = check(&root(), &stage, &fake, "0.79.0").unwrap();
    assert!(
        findings
            .iter()
            .any(|f| f.contains("OPENCASCADE-NOTICE.txt"))
    );
    assert!(check(&root(), &stage, &fake, "not-a-version").is_err());
}

/// The helpers the update test reads the registry with.
#[test]
fn req_nfr_02_the_update_test_reads_reg_query_output() {
    let out = "\r\nHKEY_CURRENT_USER\\Software\\OpenChuckCAM\r\n    InstallDir    REG_SZ    C:\\Users\\r unner\\x y\r\n    Version    REG_SZ    1.1.0\r\n";
    assert_eq!(reg_value(out, "Version").as_deref(), Some("1.1.0"));
    assert_eq!(
        reg_value(out, "InstallDir").as_deref(),
        Some("C:\\Users\\r unner\\x y")
    );
    assert_eq!(reg_value(out, "Label"), None);
    let uninstall = "HKEY_CURRENT_USER\\...\\Uninstall\\{A}\r\n    DisplayName    REG_SZ    OpenChuckCAM\r\nHKEY_CURRENT_USER\\...\\Uninstall\\{B}\r\n    DisplayName    REG_SZ    OpenChuckCAM Pre-release\r\nHKEY_CURRENT_USER\\...\\Uninstall\\{C}\r\n    DisplayName    REG_SZ    OpenChuckCAM\r\n";
    assert_eq!(entries_named(uninstall, "OpenChuckCAM"), 2);
    assert_eq!(entries_named(uninstall, "OpenChuckCAM Pre-release"), 1);
    assert_eq!(entries_named("", "OpenChuckCAM"), 0);
}

/// Off Windows the update test says it cannot run, and does not touch anything.
#[cfg(not(windows))]
#[test]
fn req_nfr_02_the_update_test_does_not_run_off_windows() {
    let err = update_test(&root(), &std::env::temp_dir())
        .unwrap_err()
        .to_string();
    assert!(err.contains("only on Windows"), "{err}");
}

/// The text of `Function <name>` in the script, up to its `FunctionEnd`, with LF line ends: a
/// Windows checkout may give the script CRLF ones (no `.gitattributes` rule fixes them).
fn function_body(script: &str, name: &str) -> String {
    let script = script.replace("\r\n", "\n");
    let start = script
        .find(&format!("Function {name}\n"))
        .unwrap_or_else(|| panic!("no Function {name} in the script"));
    let rest = &script[start..];
    rest[..rest.find("FunctionEnd").unwrap()].to_owned()
}

/// The helper reads the script the same with CRLF line ends, as a Windows checkout may give it.
#[test]
fn req_nfr_02_the_script_tests_read_a_crlf_script_the_same() {
    let lf = script().replace("\r\n", "\n");
    let crlf = lf.replace('\n', "\r\n");
    assert_ne!(lf, crlf);
    assert_eq!(
        function_body(&lf, "RestoreOld"),
        function_body(&crlf, "RestoreOld")
    );
}

/// Decision 0718 items 9 and 13 (CodeRabbit on #1093): a failed update that already wrote the new
/// version's list of installed files over the old one puts the old list back with the old files,
/// or the next update and the removal would read the wrong list.
#[test]
fn req_nfr_02_a_failed_update_puts_the_old_list_of_files_back() {
    let restore = function_body(&script(), "RestoreOld");
    assert!(
        restore.contains(
            r#"CopyFiles /SILENT "$INSTDIR\${BACKUP_DIR}\${MANIFEST_NAME}" "$INSTDIR\${MANIFEST_NAME}""#
        ),
        "RestoreOld does not copy the backed-up list of files back:\n{restore}"
    );
    // And the copy comes before the backup folder is removed.
    let copy = restore.find("CopyFiles").unwrap();
    let remove = restore.find("RMDir /r").unwrap();
    assert!(
        copy < remove,
        "the list is put back after the backup is gone"
    );
}

/// Decision 0718 items 9 and 20 (issue #1348): NSIS's error flag is sticky, so a loop that reads a
/// list of files to the error at its end clears the flag before each read. Without that, the first
/// folder that could not be removed ended the uninstaller's loop and left the program installed.
#[test]
fn req_nfr_02_every_loop_over_a_list_of_files_clears_the_error_flag_before_it_reads() {
    let script = script();
    let lines: Vec<&str> = script.lines().map(str::trim).collect();
    let reads: Vec<usize> = (0..lines.len())
        .filter(|&i| lines[i].starts_with("FileRead "))
        .collect();
    assert!(reads.len() >= 4, "the script's loops were not found");
    for i in reads {
        assert_eq!(lines[i - 1], "ClearErrors", "before line {}", i + 1);
        assert!(
            lines[i + 1].starts_with("IfErrors "),
            "after line {}",
            i + 1
        );
    }
}

/// The installer writes its log to `%TEMP%\<registry name>-setup.log`; the update test reads the
/// log of the channel it installed (CodeRabbit on #1093: the Pre-release step read the Release's).
#[test]
fn req_nfr_02_the_update_test_reads_the_log_of_the_channel_it_installed() {
    let script = script();
    for (channel, define) in [
        (Channel::Release, "OpenChuckCAM"),
        (Channel::Prerelease, "OpenChuckCAM-Prerelease"),
    ] {
        assert!(
            script.contains(&format!("!define REG_NAME \"{define}\"")),
            "the script's registry name of {channel:?} is not {define}"
        );
        assert_eq!(channel.setup_log_name(), format!("{define}-setup.log"));
    }
    assert!(script.contains(r#"FileOpen $9 "$TEMP\${REG_NAME}-setup.log" a"#));
    assert_ne!(
        Channel::Release.setup_log_name(),
        Channel::Prerelease.setup_log_name()
    );
}

/// `makensis` and the installer's `/D=` take ordinary paths, not the `\\?\` form `canonicalize`
/// gives on Windows; and the space check looks at the path as it is resolved (CodeRabbit on #1093).
#[test]
fn req_nfr_02_the_update_test_work_folder_is_an_ordinary_path_without_a_space() {
    assert_eq!(
        without_verbatim_prefix(Path::new(r"\\?\C:\work\x")),
        PathBuf::from(r"C:\work\x")
    );
    assert_eq!(
        without_verbatim_prefix(Path::new(r"\\?\UNC\srv\share\x")),
        PathBuf::from(r"\\srv\share\x")
    );
    assert_eq!(
        without_verbatim_prefix(Path::new(r"C:\plain")),
        PathBuf::from(r"C:\plain")
    );
    // Whether a path is taken depends on the machine's own temp and working folders having no
    // space (a checkout under a user name with a space has one): assert by whether they do.
    let has_space = |p: &Path| p.to_string_lossy().contains(' ');
    let scratch = Scratch::new("work");
    let ok = resolve_work(&scratch.0.join("installer-test"));
    if has_space(&scratch.0) {
        assert!(ok.is_err(), "a temp folder with a space was taken");
    } else {
        let ok = ok.unwrap();
        assert!(ok.is_absolute() && !has_space(&ok));
    }
    // A space in the path as resolved is refused, in an absolute and in a relative path.
    let err = resolve_work(&scratch.0.join("with space")).unwrap_err();
    assert!(err.to_string().contains("space"), "{err}");
    assert!(resolve_work(Path::new("relative with space")).is_err());
    // A relative path is resolved before it is judged: against a working folder with a space it is
    // refused, though its own name has none.
    let rel = resolve_work(Path::new("relative-ok"));
    if has_space(&std::env::current_dir().unwrap()) {
        assert!(
            rel.is_err(),
            "a relative path under a folder with a space was taken"
        );
    } else {
        let rel = rel.unwrap();
        assert!(rel.is_absolute(), "{}", rel.display());
    }
}

/// NFR-10: the licence and notice files an installer must carry are the stage's notices, not its
/// programs or README.
#[test]
fn req_nfr_10_the_notice_files_are_the_licences_and_notices_of_the_stage() {
    assert_eq!(
        NOTICE_FILES,
        [
            "LICENSE.txt",
            "OPENCASCADE-NOTICE.txt",
            "LICENSE_LGPL_21.txt",
            "OCCT_LGPL_EXCEPTION.txt",
            "TOOL-DATA-CREDITS.txt",
        ]
    );
    for name in NOTICE_FILES {
        assert!(REQUIRED.contains(&name), "{name}");
    }
}

/// NFR-10: a list of files that lacks a notice is reported, whatever its separators or case.
#[test]
fn req_nfr_10_a_file_list_without_a_notice_is_refused() {
    let full: Vec<String> = REQUIRED.iter().map(|s| s.to_string()).collect();
    assert!(notice_findings(&full).is_empty());
    let nested: Vec<String> = NOTICE_FILES
        .iter()
        .map(|s| format!("$INSTDIR\\{}", s.to_lowercase()))
        .collect();
    assert!(notice_findings(&nested).is_empty());
    for name in NOTICE_FILES {
        let without: Vec<String> = full.iter().filter(|f| *f != name).cloned().collect();
        let findings = notice_findings(&without);
        assert_eq!(findings.len(), 1, "{name}: {findings:?}");
        assert!(findings[0].contains(name));
    }
    // A name that only ends like a notice (`NOT-LICENSE.txt`) is not that notice.
    let fake = vec!["NOT-LICENSE.txt".to_string()];
    assert_eq!(notice_findings(&fake).len(), NOTICE_FILES.len());
}

/// NFR-10: the file list the installer is built from is held to the notices before `makensis` runs.
#[test]
fn req_nfr_10_a_manifest_without_a_notice_is_a_finding() {
    let scratch = Scratch::new("manifest-notice");
    let stage = stage(&scratch.0);
    assert!(notice_findings(&manifest(&stage).unwrap()).is_empty());
    std::fs::remove_file(stage.join("TOOL-DATA-CREDITS.txt")).unwrap();
    let findings = notice_findings(&manifest(&stage).unwrap());
    assert_eq!(findings.len(), 1);
    assert!(findings[0].contains("TOOL-DATA-CREDITS.txt"));
}

/// The names `7z l -slt` prints, one `Path = ` line each; the first block is the archive itself.
#[test]
fn req_nfr_10_the_listing_of_an_installer_is_read_from_7z_output() {
    let out = "7-Zip 23.01\n\n--\nPath = setup.exe\nType = Nsis\n\n----------\nPath = LICENSE.txt\nSize = 3\n\nPath = sub\\a.txt\nSize = 1\n\n";
    assert_eq!(
        parse_listing(out),
        vec!["LICENSE.txt".to_string(), "sub\\a.txt".to_string()]
    );
    assert!(parse_listing("nothing here").is_empty());
}

/// NFR-10: the finished installer is listed and a missing notice fails the check. The lister is a
/// stand-in script here; the release workflow uses 7-Zip.
#[cfg(unix)]
#[test]
fn req_nfr_10_check_lists_the_installer_and_reports_a_missing_notice() {
    use std::os::unix::fs::PermissionsExt;
    let scratch = Scratch::new("listing");
    let stage = stage(&scratch.0);
    let installer = scratch.0.join("setup.exe");
    let mut bytes = b"MZ".to_vec();
    bytes.resize(20_000, 0);
    std::fs::write(&installer, bytes).unwrap();
    let lister = |name: &str, files: &[&str]| {
        let path = scratch.0.join(name);
        let mut body =
            String::from("#!/bin/sh\nprintf -- '--\\nPath = setup.exe\\n\\n----------\\n'\n");
        for f in files {
            body.push_str(&format!("printf 'Path = {f}\\n\\n'\n"));
        }
        std::fs::write(&path, body).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    let all = lister("all.sh", &REQUIRED);
    assert!(installer_findings(all.to_str().unwrap(), &installer).is_empty());
    let short: Vec<&str> = REQUIRED
        .iter()
        .copied()
        .filter(|n| *n != "OCCT_LGPL_EXCEPTION.txt")
        .collect();
    let some = lister("some.sh", &short);
    let findings = installer_findings(some.to_str().unwrap(), &installer);
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert!(findings[0].contains("OCCT_LGPL_EXCEPTION.txt"));
    // A lister that is not there is a finding too: the check never passes without looking.
    let findings = installer_findings("/nonexistent/7z", &installer);
    assert_eq!(findings.len(), 1);
    assert!(findings[0].contains("cannot list"));
    let _ = stage;
}

/// One step of a workflow job, from its `- name:` line to the next step or job: the text of the
/// workflow file, as GitHub reads it. `None` when no step has that name.
fn workflow_step(workflow: &str, name: &str) -> Option<String> {
    let start = format!("- name: {name}");
    let mut lines = workflow.lines().skip_while(|l| l.trim() != start);
    let first = lines.next()?;
    let indent = first.len() - first.trim_start().len();
    let mut step = vec![first];
    for line in lines {
        let trimmed = line.trim_start();
        let depth = line.len() - trimmed.len();
        if !trimmed.is_empty() && !trimmed.starts_with('#') && depth <= indent {
            break;
        }
        step.push(line);
    }
    Some(step.join("\n"))
}

/// The lines of a step that are not comments: a command that is only mentioned in a `#` comment
/// does not run, so the workflow test must not count it.
fn live_lines(step: &str) -> String {
    step.lines()
        .filter(|l| !l.trim_start().starts_with('#'))
        .map(|l| l.split_once(" #").map_or(l, |(code, _)| code))
        .collect::<Vec<_>>()
        .join("\n")
}

fn workflow(name: &str) -> String {
    std::fs::read_to_string(root().join(".github/workflows").join(name)).unwrap()
}

/// Decision 0718 items 4, 5 and 19 (OI-2289): every Windows build, nightly and release alike,
/// builds the installer and holds it to `check`; every build that is not a nightly (a release and
/// a dry run of the release workflow) also runs the update test on the runner; and neither step
/// may fail quietly, because an installer that fails its own check must not ship.
#[test]
fn req_nfr_02_every_windows_build_checks_its_installer_and_a_release_runs_the_update_test() {
    let archives = workflow("build-archives.yml");

    let build = workflow_step(&archives, "Build the installer (Windows)")
        .expect("build-archives.yml has no step that builds the installer");
    let build = live_lines(&build);
    assert!(
        build.contains("if: runner.os == 'Windows'\n"),
        "the installer is built on every Windows build, nightly included:\n{build}"
    );
    assert!(
        build.contains("cargo xtask windows-installer build "),
        "{build}"
    );
    assert!(
        build.contains("cargo xtask windows-installer check "),
        "{build}"
    );
    assert!(!build.contains("continue-on-error"), "{build}");

    let update = workflow_step(
        &archives,
        "Test installing, updating and removing (Windows, not nightly)",
    )
    .expect("build-archives.yml has no step that runs the update test");
    let update = live_lines(&update);
    assert!(
        update.contains("if: runner.os == 'Windows' && inputs.kind != 'nightly'\n"),
        "the update test runs on every Windows build that is not a nightly:\n{update}"
    );
    assert!(
        update.contains("cargo xtask windows-installer update-test "),
        "{update}"
    );
    assert!(!update.contains("continue-on-error"), "{update}");
    assert!(
        archives.find("- name: Build the installer (Windows)")
            < archives.find("- name: Test installing, updating and removing"),
        "the update test runs after the installer is built (it needs MAKENSIS)"
    );

    // The release workflow passes its own kind (release or dry-run), never a literal nightly, so
    // a release and a dry run reach the update test.
    let release = live_lines(&workflow("release.yml"));
    assert!(release.contains("uses: ./.github/workflows/build-archives.yml"));
    assert!(release.contains("kind: ${{ needs.plan.outputs.kind }}"));
    assert!(release.contains("kind=release") && release.contains("kind=dry-run"));
    assert!(!release.contains("kind: nightly"));
}

/// The step reader of the workflow test: a step ends at the next step, a comment at the step's
/// depth does not end it early, and a name that is not there is `None`.
#[test]
fn req_nfr_02_a_workflow_step_is_read_from_its_name_to_the_next_step() {
    let text = "jobs:\n  a:\n    steps:\n      - name: One\n        if: x\n        run: |\n          echo one\n\n          echo more\n      # a comment\n      - name: Two\n        run: two\n  b:\n    runs-on: y\n";
    let one = workflow_step(text, "One").unwrap();
    assert!(one.contains("echo more") && one.contains("if: x"), "{one}");
    assert!(!one.contains("Two"), "{one}");
    let two = workflow_step(text, "Two").unwrap();
    assert!(
        two.contains("run: two") && !two.contains("runs-on"),
        "{two}"
    );
    assert!(workflow_step(text, "Three").is_none());
}

/// A command that is only in a comment does not run: the live lines of a step leave comment lines
/// out, so the workflow test fails when a command is commented out (issue #1251).
#[test]
fn req_nfr_02_a_commented_out_installer_command_does_not_count() {
    let text = "jobs:\n  a:\n    steps:\n      - name: One\n        run: |\n          # cargo xtask windows-installer check --installer x.exe\n            # cargo xtask windows-installer build\n          echo hi\n      - name: Two\n        run: |\n          cargo xtask windows-installer check --installer x.exe\n";
    let one = live_lines(&workflow_step(text, "One").unwrap());
    assert!(!one.contains("cargo xtask windows-installer"), "{one}");
    assert!(one.contains("echo hi"));
    let two = live_lines(&workflow_step(text, "Two").unwrap());
    assert!(
        two.contains("cargo xtask windows-installer check "),
        "{two}"
    );
}

/// Comments of any kind do not change what the workflow test sees (issue #1251): a command or a
/// `kind=` assignment that is only in a comment is not there, and a comment that mentions
/// `kind: nightly` does not put it there.
#[test]
fn req_nfr_02_comments_in_a_workflow_do_not_count_whole_line_or_trailing() {
    let text = "      # kind=dry-run is set below\n      run: echo kind=release # kind=dry-run\n      # kind: nightly was removed\n";
    let live = live_lines(text);
    assert!(live.contains("kind=release"), "{live}");
    assert!(!live.contains("kind=dry-run"), "{live}");
    assert!(!live.contains("kind: nightly"), "{live}");
}
