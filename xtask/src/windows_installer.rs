// SPDX-License-Identifier: AGPL-3.0-or-later
//! `cargo xtask windows-installer`: the Windows installer (decision 0718, issue #697; NFR-02,
//! NFR-06, NFR-10, NFR-12).
//!
//! - `build` makes one NSIS installer from the staged Windows archive folder: it writes the list of
//!   the files it installs, the licence page and runs `makensis` on `packaging/windows/openchuckcam.nsi`.
//! - `check` holds a staged folder, its installer and the script to the rules of the record: the
//!   files that must be there, the permanent identities, a per-user install, no network call, and
//!   no wording that implies the G-code is verified.
//! - `update-test` is the proof on a Windows runner (OI-2289): two installers of different
//!   versions, an install, an update over it and a removal, with the user's files and data left
//!   alone. It runs only on Windows and only where `CI` is set, because it installs for real.

use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context, Result, bail, ensure};

use crate::Findings;

/// The Release channel's uninstall key (decision 0718 item 7): permanent.
pub const RELEASE_GUID: &str = "{BD1B9FE3-9CE0-4780-AF24-760FAD715CA8}";
/// The Pre-release channel's uninstall key (decision 0718 item 16): permanent.
pub const PRERELEASE_GUID: &str = "{145DA40E-DEF6-4D85-9CC6-CD48D6792E45}";
/// The script, relative to the repository root.
pub const SCRIPT: &str = "packaging/windows/openchuckcam.nsi";
/// The files a staged Windows archive folder must hold (decision 0003, NFR-10, OI-269).
pub const REQUIRED: [&str; 9] = [
    "openchuck-ui.exe",
    "openchuck-cli.exe",
    "openchuck-step-worker.exe",
    "README.txt",
    "LICENSE.txt",
    "OPENCASCADE-NOTICE.txt",
    "LICENSE_LGPL_21.txt",
    "OCCT_LGPL_EXCEPTION.txt",
    "TOOL-DATA-CREDITS.txt",
];

/// The licences and notices a staged folder holds, which the installer must carry too (NFR-10,
/// issue #1140).
pub const NOTICE_FILES: [&str; 5] = [
    "LICENSE.txt",
    "OPENCASCADE-NOTICE.txt",
    "LICENSE_LGPL_21.txt",
    "OCCT_LGPL_EXCEPTION.txt",
    "TOOL-DATA-CREDITS.txt",
];

/// A release channel (decision 0732).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Release,
    Prerelease,
}

impl Channel {
    /// The channel a name gives: `release` or `prerelease`.
    pub fn parse(name: &str) -> Result<Self> {
        match name {
            "release" => Ok(Self::Release),
            "prerelease" => Ok(Self::Prerelease),
            other => bail!("the channel is release or prerelease, not '{other}'"),
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Prerelease => "prerelease",
        }
    }

    /// The name of the log the installer of this channel writes in `%TEMP%` (the script's
    /// `${REG_NAME}-setup.log`): the two channels have a log each.
    #[cfg_attr(not(windows), allow(dead_code))]
    pub fn setup_log_name(self) -> &'static str {
        match self {
            Self::Release => "OpenChuckCAM-setup.log",
            Self::Prerelease => "OpenChuckCAM-Prerelease-setup.log",
        }
    }
}

/// `path` without the `\\?\` (verbatim) prefix Windows gives a canonical path: `makensis` and the
/// installer's `/D=` option do not read it. A UNC path keeps its `\\server\share` form.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn without_verbatim_prefix(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(unc) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{unc}"))
    } else if let Some(plain) = text.strip_prefix(r"\\?\") {
        PathBuf::from(plain)
    } else {
        path.to_path_buf()
    }
}

/// The work folder of the update test, as an ordinary absolute path with no space: the installer's
/// `/D=` option must come last and takes no quotes, so a space cannot be passed. The space is looked
/// for in the path as resolved, not as it was given.
#[cfg_attr(not(windows), allow(dead_code))]
pub fn resolve_work(work: &Path) -> Result<PathBuf> {
    let resolved = without_verbatim_prefix(&std::path::absolute(work)?);
    ensure!(
        !resolved.to_string_lossy().contains(' '),
        "the work folder {} holds a space; the installer's /D option cannot take one",
        resolved.display()
    );
    Ok(resolved)
}

/// What `build` needs.
#[derive(Debug, Clone)]
pub struct BuildOptions {
    /// The staged archive folder: what the installer installs.
    pub stage: PathBuf,
    pub channel: Channel,
    /// The workspace version, `X.Y.Z`.
    pub version: String,
    /// The commit time in seconds (the order of two builds with one version).
    pub commit_time: u64,
    /// What the Settings entry and the installer's messages call this build.
    pub label: String,
    /// The installer to write.
    pub out: PathBuf,
}

/// `X.Y.Z` as the four numbers a Windows version resource needs, `X.Y.Z.0`.
pub fn version_four(version: &str) -> Result<String> {
    let parts: Vec<&str> = version.split('.').collect();
    let numbers = parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) && p.len() < 6);
    ensure!(numbers, "'{version}' is not a version X.Y.Z");
    Ok(format!("{version}.0"))
}

/// The files under `stage`, as paths relative to it with `\`, sorted. A symbolic link or an empty
/// folder is refused, so the list is what the installer installs.
pub fn manifest(stage: &Path) -> Result<Vec<String>> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) -> Result<()> {
        for entry in std::fs::read_dir(dir).with_context(|| format!("reading {}", dir.display()))? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let path = entry.path();
            if kind.is_symlink() {
                bail!(
                    "{} is a symbolic link; the installer holds files only",
                    path.display()
                );
            }
            if kind.is_dir() {
                walk(base, &path, out)?;
            } else {
                let rel = path
                    .strip_prefix(base)
                    .with_context(|| format!("{} is not under the stage", path.display()))?;
                let rel: Vec<String> = rel
                    .components()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
                    .collect();
                out.push(rel.join("\\"));
            }
        }
        Ok(())
    }
    let mut out = Vec::new();
    walk(stage, stage, &mut out)?;
    ensure!(!out.is_empty(), "{} holds no file", stage.display());
    out.sort();
    Ok(out)
}

/// What the staged folder lacks, as findings.
pub fn stage_findings(stage: &Path) -> Findings {
    REQUIRED
        .iter()
        .filter(|name| !stage.join(name).is_file())
        .map(|name| format!("the staged archive folder has no {name}"))
        .collect()
}

/// The notices a list of installed files lacks (NFR-10). A name matches by its last part, whatever
/// the separators (`\` or `/`) or the case.
pub fn notice_findings(files: &[String]) -> Findings {
    let last: Vec<String> = files
        .iter()
        .map(|f| {
            f.rsplit(['\\', '/'])
                .next()
                .unwrap_or(f)
                .to_ascii_lowercase()
        })
        .collect();
    NOTICE_FILES
        .iter()
        .filter(|name| !last.contains(&name.to_ascii_lowercase()))
        .map(|name| format!("the installer does not carry {name} (NFR-10)"))
        .collect()
}

/// The file names in the output of `7z l -slt`: each `Path = ` line after the first block, which
/// names the archive itself.
pub fn parse_listing(output: &str) -> Vec<String> {
    output
        .lines()
        .filter_map(|l| l.strip_prefix("Path = "))
        .skip(1)
        .map(|p| p.trim().to_owned())
        .collect()
}

/// What the finished installer lacks: the notices, read with `lister` (7-Zip lists an NSIS installer).
pub fn installer_findings(lister: &str, installer: &Path) -> Findings {
    let listed = Command::new(lister)
        .args(["l", "-slt"])
        .arg(installer)
        .output();
    match listed {
        Ok(out) if out.status.success() => {
            notice_findings(&parse_listing(&String::from_utf8_lossy(&out.stdout)))
        }
        Ok(out) => vec![format!(
            "cannot list {} with {lister}: {}",
            installer.display(),
            out.status
        )],
        Err(e) => vec![format!(
            "cannot list {} with {lister}: {e} (install 7-Zip, or name it in SEVENZIP)",
            installer.display()
        )],
    }
}

/// The page the installer's licence step shows: the program's G-code notice first (NFR-12), then
/// the licence, then where the third-party notices are installed (NFR-10).
pub fn licence_text(notice: &str, licence: &str) -> String {
    format!(
        "{notice}\r\n\r\n{licence}\r\n\r\nThe notices and licences of the third-party software in OpenChuckCAM, including OpenCASCADE, are installed beside the program: OPENCASCADE-NOTICE.txt, LICENSE_LGPL_21.txt, OCCT_LGPL_EXCEPTION.txt and TOOL-DATA-CREDITS.txt.\r\n"
    )
}

/// The `-D` definitions of `makensis` for `options`, with the files `work` holds.
fn defines(options: &BuildOptions, root: &Path, work: &Path) -> Result<Vec<String>> {
    let four = version_four(&options.version)?;
    // NSIS reads these as text between quotes: a quote, a dollar or a backslash would end or
    // change them.
    ensure!(
        !options.label.is_empty() && !options.label.contains(['"', '$', '\\', '&', '\n', '\r']),
        "the build label '{}' holds a character the installer cannot show",
        options.label
    );
    let icon = root.join("apps/openchuck-ui/assets/icon/icon.ico");
    let mut out = vec![
        format!("-DCHANNEL={}", options.channel.word()),
        format!("-DPRODUCT_VERSION={}", options.version),
        format!("-DPRODUCT_VERSION_4={four}"),
        format!("-DCOMMIT_TIME={}", options.commit_time),
        format!("-DBUILD_LABEL={}", options.label),
        format!("-DSTAGE_DIR={}", options.stage.display()),
        format!("-DMANIFEST={}", work.join("installed-files.txt").display()),
        format!("-DLICENCE_FILE={}", work.join("licence.txt").display()),
        format!("-DOUT_FILE={}", options.out.display()),
    ];
    if icon.is_file() {
        out.push(format!("-DICON_FILE={}", icon.display()));
    }
    Ok(out)
}

/// Builds the installer of `options.stage`. `makensis` is found on `PATH`, or named in `MAKENSIS`.
pub fn build(root: &Path, options: &BuildOptions) -> Result<PathBuf> {
    // `makensis` runs in another folder: it is given whole paths, not verbatim (`\\?\`) ones.
    let options = &BuildOptions {
        stage: std::path::absolute(&options.stage)?,
        out: std::path::absolute(&options.out)?,
        ..options.clone()
    };
    let missing = stage_findings(&options.stage);
    ensure!(missing.is_empty(), "{}", missing.join("; "));
    let work = options.out.with_extension("work");
    std::fs::create_dir_all(&work)?;
    let files = manifest(&options.stage)?;
    let lacking = notice_findings(&files);
    ensure!(lacking.is_empty(), "{}", lacking.join("; "));
    std::fs::write(work.join("installed-files.txt"), files.join("\n") + "\n")?;
    let licence = std::fs::read_to_string(options.stage.join("LICENSE.txt"))
        .context("reading LICENSE.txt of the stage")?;
    let notice = crate::changelog::read_notice(root)?;
    std::fs::write(work.join("licence.txt"), licence_text(&notice, &licence))?;
    let makensis = std::env::var("MAKENSIS").unwrap_or_else(|_| "makensis".to_owned());
    let status = Command::new(&makensis)
        .args(["-V2", "-WX"])
        .args(defines(options, root, &work)?)
        .arg(root.join(SCRIPT))
        .status()
        .with_context(|| format!("running {makensis} (install NSIS, or name it in MAKENSIS)"))?;
    ensure!(status.success(), "{makensis} failed on {SCRIPT}");
    std::fs::remove_dir_all(&work)?;
    Ok(options.out.clone())
}

/// The text between each pair of double quotes of the script, which the installer shows or writes.
fn strings(script: &str) -> Vec<&str> {
    let mut out = Vec::new();
    for line in script.lines() {
        let line = line.trim_start();
        if line.starts_with(';') {
            continue;
        }
        let mut parts = line.split('"');
        parts.next();
        while let (Some(inside), Some(_)) = (parts.next(), parts.next().or(Some(""))) {
            out.push(inside);
        }
    }
    out
}

/// What is wrong with the installer script: a changed identity, an install that is not per user,
/// a network call, or wording that implies the G-code is verified (NFR-12).
pub fn script_findings(script: &str) -> Findings {
    let mut findings = Findings::new();
    for (what, guid) in [("Release", RELEASE_GUID), ("Pre-release", PRERELEASE_GUID)] {
        if !script.contains(&format!("!define APP_GUID \"{guid}\"")) {
            findings.push(format!(
                "the script does not define the {what} channel's permanent GUID {guid}"
            ));
        }
    }
    if !script.contains("RequestExecutionLevel user") {
        findings.push(
            "the script must ask for no administrator rights (RequestExecutionLevel user)".into(),
        );
    }
    for (needle, why) in [
        ("HKLM", "machine-wide registry keys"),
        ("HKEY_LOCAL_MACHINE", "machine-wide registry keys"),
        ("RequestExecutionLevel admin", "administrator rights"),
        ("RequestExecutionLevel highest", "administrator rights"),
        ("inetc", "a network plugin"),
        ("NSISdl", "a network plugin"),
        ("http://", "a network address"),
        ("https://", "a network address"),
        ("ExecShell", "starting other programs by name"),
    ] {
        if script
            .lines()
            .any(|l| !l.trim_start().starts_with(';') && l.contains(needle))
        {
            findings.push(format!("the script uses {why} ({needle}); the installer is per user and makes no network call"));
        }
    }
    for text in strings(script) {
        let lower = text.to_ascii_lowercase();
        for word in [
            "verified",
            "certified",
            "safe",
            "guarant",
            "validated",
            "approved",
            "trusted",
        ] {
            if lower.contains(word) {
                findings.push(format!(
                    "installer text says '{word}', which could imply the G-code or the program is checked: \"{text}\" (NFR-12)"
                ));
            }
        }
        if lower.contains("signed") && !lower.contains("not signed") {
            findings.push(format!(
                "installer text says 'signed' without 'not signed': \"{text}\""
            ));
        }
    }
    findings
}

/// What is wrong with the staged folder, the installer and the script.
pub fn check(root: &Path, stage: &Path, installer: &Path, version: &str) -> Result<Findings> {
    let mut findings = stage_findings(stage);
    version_four(version)?;
    let script =
        std::fs::read_to_string(root.join(SCRIPT)).with_context(|| format!("reading {SCRIPT}"))?;
    findings.extend(script_findings(&script));
    match std::fs::read(installer) {
        Ok(bytes) if bytes.len() > 10_000 && bytes.starts_with(b"MZ") => {
            // The installer itself carries the licences and notices (NFR-10).
            let lister = std::env::var("SEVENZIP").unwrap_or_else(|_| "7z".to_owned());
            findings.extend(installer_findings(&lister, installer));
        }
        Ok(_) => findings.push(format!("{} is not a Windows program", installer.display())),
        Err(e) => findings.push(format!("cannot read {}: {e}", installer.display())),
    }
    // The licence page the installer shows holds the notice (NFR-12).
    let notice = crate::changelog::read_notice(root)?;
    if !licence_text(&notice, "x").contains(&notice) {
        findings.push("the licence page does not hold the G-code notice".into());
    }
    Ok(findings)
}

// ------------------------------------------------------------------ the update test (OI-2289)

/// The value of `name` in the output of `reg query`, or None.
#[cfg(any(windows, test))]
pub fn reg_value(output: &str, name: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let mut parts = line.split_whitespace();
        (parts.next()? == name).then(|| {
            let _kind = parts.next();
            parts.collect::<Vec<_>>().join(" ")
        })
    })
}

/// How many entries of `reg query <Uninstall> /s /v DisplayName` have the display name `name`.
#[cfg(any(windows, test))]
pub fn entries_named(output: &str, name: &str) -> usize {
    output
        .lines()
        .filter(|l| reg_value(l, "DisplayName").as_deref() == Some(name))
        .count()
}

/// Runs the two-installer update test on this Windows runner (decision 0718 item 19).
pub fn update_test(root: &Path, work: &Path) -> Result<()> {
    #[cfg(windows)]
    {
        update_test_run::run(root, work)
    }
    #[cfg(not(windows))]
    {
        let _ = (root, work);
        bail!("the update test installs for real and runs only on Windows (OI-2289)")
    }
}

#[cfg(windows)]
mod update_test_run;

#[cfg(test)]
mod tests;
