// SPDX-License-Identifier: AGPL-3.0-or-later
//! The update test of the Windows installer (decision 0718 item 19, OI-2289), for a Windows runner.
//!
//! It installs for real, in the current user's registry and `%APPDATA%`, so it runs only where `CI`
//! is set (a runner that is thrown away). It builds fixture installers (stand-in files for the
//! programs, so it needs no built application) and walks one story: install, plant the user's files,
//! try to update while a program is in use, try an older version, update, reinstall the same
//! version, fail an update half way, install the Pre-release channel beside, update it with an older
//! and a newer build, then remove both. Each step asserts what decision 0718 says; the first
//! assertion that fails stops the test with its message, after a best-effort clean-up.

use std::fs;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};

use super::{
    BuildOptions, Channel, PRERELEASE_GUID, RELEASE_GUID, REQUIRED, build, entries_named,
    reg_value, resolve_work,
};

/// The exit codes the installer script uses (packaging/windows/openchuckcam.nsi).
const IN_USE: i32 = 2;
const NEWER_INSTALLED: i32 = 3;
const WRITE_FAILED: i32 = 4;

const UNINSTALL: &str = r"HKCU\Software\Microsoft\Windows\CurrentVersion\Uninstall";

/// A stage: every required file with `content` in it, plus `extra` files (`\` separated).
fn stage(dir: &Path, content: &str, extra: &[&str]) -> Result<PathBuf> {
    fs::create_dir_all(dir)?;
    for name in REQUIRED {
        fs::write(dir.join(name), format!("{name} {content}\n"))?;
    }
    for rel in extra {
        let path = dir.join(rel.replace('\\', "/"));
        fs::create_dir_all(path.parent().context("no parent")?)?;
        fs::write(path, format!("{rel} {content}\n"))?;
    }
    Ok(dir.to_path_buf())
}

struct Installers<'a> {
    root: &'a Path,
    work: &'a Path,
}

/// What one fixture installer is made from.
struct Fixture<'a> {
    name: &'a str,
    channel: Channel,
    version: &'a str,
    time: u64,
    label: &'a str,
    content: &'a str,
    extra: &'a [&'a str],
}

fn fixture<'a>(
    name: &'a str,
    channel: Channel,
    version: &'a str,
    time: u64,
    label: &'a str,
    content: &'a str,
    extra: &'a [&'a str],
) -> Fixture<'a> {
    Fixture {
        name,
        channel,
        version,
        time,
        label,
        content,
        extra,
    }
}

impl Installers<'_> {
    fn make(&self, f: &Fixture) -> Result<PathBuf> {
        let stage = stage(
            &self.work.join(format!("stage-{}", f.name)),
            f.content,
            f.extra,
        )?;
        build(
            self.root,
            &BuildOptions {
                stage,
                channel: f.channel,
                version: f.version.to_owned(),
                commit_time: f.time,
                label: f.label.to_owned(),
                out: self.work.join(format!("{}.exe", f.name)),
            },
        )
    }
}

/// Runs `installer /S /D=dir` and returns its exit code. `/D` must come last and holds no quotes,
/// so the folders of this test hold no space.
fn install(installer: &Path, dir: &Path) -> Result<i32> {
    let status = Command::new(installer)
        .arg("/S")
        .arg(format!("/D={}", dir.display()))
        .status()
        .with_context(|| format!("running {}", installer.display()))?;
    status.code().context("the installer was ended by a signal")
}

fn reg(key: &str) -> Option<String> {
    let out = Command::new("reg").args(["query", key]).output().ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

fn read(path: &Path) -> Result<String> {
    fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))
}

/// Every file under `dir` (relative, `/`) with its text, and every folder (its name ends in `/`, no
/// text), sorted: a folder left empty shows too.
fn tree(dir: &Path) -> Vec<(String, String)> {
    fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
        let Ok(entries) = fs::read_dir(dir) else {
            return;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let rel = path
                .strip_prefix(base)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            if path.is_dir() {
                out.push((format!("{rel}/"), String::new()));
                walk(base, &path, out);
            } else {
                out.push((rel, fs::read_to_string(&path).unwrap_or_default()));
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, dir, &mut out);
    out.sort();
    out
}

fn names(files: &[(String, String)]) -> Vec<&str> {
    files.iter().map(|(n, _)| n.as_str()).collect()
}

/// Waits until `done` holds for `dir`: the uninstaller copies itself to a temporary place and returns
/// at once. When it never does, the error names what is still in the folder.
fn wait_removed(dir: &Path, what: &str, done: impl Fn() -> bool) -> Result<()> {
    let end = Instant::now() + Duration::from_secs(90);
    while !done() {
        ensure!(
            Instant::now() < end,
            "{} {what} within 90 seconds; it holds {:?}",
            dir.display(),
            names(&tree(dir))
        );
        std::thread::sleep(Duration::from_millis(500));
    }
    Ok(())
}

fn wait_gone(dir: &Path) -> Result<()> {
    wait_removed(dir, "was not removed", || !dir.exists())
}

fn start_uninstall(dir: &Path) -> Result<()> {
    let program = dir.join("uninstall.exe");
    ensure!(program.is_file(), "{} is missing", program.display());
    Command::new(&program).arg("/S").status()?;
    Ok(())
}

fn uninstall(dir: &Path) -> Result<()> {
    start_uninstall(dir)?;
    wait_gone(dir)
}

fn appdata(var: &str, name: &str) -> Result<PathBuf> {
    Ok(PathBuf::from(std::env::var(var).with_context(|| format!("{var} is not set"))?).join(name))
}

/// The user's data of both channels the test leaves a mark in, and removes at the end.
struct Sentinels(Vec<PathBuf>);

impl Sentinels {
    fn new() -> Result<Self> {
        let mut files = Vec::new();
        for folder in ["OpenChuckCAM", "OpenChuckCAM-Prerelease"] {
            files.push(
                appdata("APPDATA", folder)?
                    .join("machines")
                    .join("installer-test-sentinel.toml"),
            );
            files.push(
                appdata("LOCALAPPDATA", folder)?
                    .join("logs")
                    .join("installer-test-sentinel.log"),
            );
        }
        for f in &files {
            fs::create_dir_all(f.parent().context("no parent")?)?;
            fs::write(f, "the user's data\n")?;
        }
        Ok(Self(files))
    }

    fn check(&self) -> Result<()> {
        for f in &self.0 {
            ensure!(
                read(f)? == "the user's data\n",
                "{} was changed",
                f.display()
            );
        }
        Ok(())
    }
}

impl Drop for Sentinels {
    fn drop(&mut self) {
        for f in &self.0 {
            let _ = fs::remove_file(f);
        }
    }
}

pub fn run(root: &Path, work: &Path) -> Result<()> {
    ensure!(
        std::env::var_os("CI").is_some(),
        "the update test installs for real: run it only on a CI runner (CI is not set)"
    );
    // An ordinary absolute path (no `\\?\` form, no space), judged as resolved.
    let work = resolve_work(work)?;
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work)?;
    // The installer of each channel writes the log of its own registry name.
    let log_of = |channel: Channel| {
        appdata("TEMP", channel.setup_log_name())
            .or_else(|_| appdata("TMP", channel.setup_log_name()))
    };
    let (log, pre_log) = (log_of(Channel::Release)?, log_of(Channel::Prerelease)?);
    let installers = Installers { root, work: &work };
    let sentinels = Sentinels::new()?;
    let result = story(&installers, &sentinels, &work, &log, &pre_log);
    // Best-effort clean-up, whatever happened: remove both installs and their keys.
    for dir in ["release", "prerelease"] {
        let dir = work.join(dir);
        if dir.join("uninstall.exe").is_file() {
            let _ = Command::new(dir.join("uninstall.exe")).arg("/S").status();
            let _ = wait_gone(&dir);
        }
    }
    result
}

fn story(
    inst: &Installers,
    sentinels: &Sentinels,
    work: &Path,
    log: &Path,
    pre_log: &Path,
) -> Result<()> {
    let release_dir = work.join("release");
    let pre_dir = work.join("prerelease");
    let release_key = r"HKCU\Software\OpenChuckCAM";
    let guid_key = |guid: &str| format!(r"{UNINSTALL}\{guid}");

    // The fixture installers. Version 1.0.0 ships old-only.txt and files in folders; 1.1.0 ships
    // new-only.txt, one of those folders and none of the other files; 0.9.0 is older; 1.2.0 ships
    // blocked.txt, c-only.txt, a file in a new folder and the file in the folder 1.1.0 has too: when
    // 1.2.0 fails, that folder is emptied and removed, and must be made again for the old file.
    let v10 = inst.make(&fixture(
        "v10",
        Channel::Release,
        "1.0.0",
        1000,
        "1.0.0",
        "A",
        &[
            "old-only.txt",
            r"sub\old-sub.txt",
            r"sub\deep\er\old.txt",
            r"both\in\kept.txt",
        ],
    ))?;
    let v11 = inst.make(&fixture(
        "v11",
        Channel::Release,
        "1.1.0",
        2000,
        "1.1.0",
        "B",
        &["new-only.txt", r"both\in\kept.txt"],
    ))?;
    let v09 = inst.make(&Fixture {
        name: "v09",
        channel: Channel::Release,
        version: "0.9.0",
        time: 500,
        label: "0.9.0",
        content: "Z",
        extra: &[],
    })?;
    let v12 = inst.make(&fixture(
        "v12",
        Channel::Release,
        "1.2.0",
        3000,
        "1.2.0",
        "C",
        &[
            "blocked.txt",
            "c-only.txt",
            r"c-dir\deep\c.txt",
            r"both\in\kept.txt",
        ],
    ))?;

    // 1. Install 1.0.0.
    ensure!(
        install(&v10, &release_dir)? == 0,
        "the first install failed"
    );
    let files = tree(&release_dir);
    for name in REQUIRED.iter().copied().chain([
        "old-only.txt",
        "sub/old-sub.txt",
        "installed-files.txt",
        "uninstall.exe",
    ]) {
        ensure!(
            names(&files).contains(&name),
            "{name} was not installed: {:?}",
            names(&files)
        );
    }
    let q = reg(release_key).context("the install registered no settings key")?;
    ensure!(
        reg_value(&q, "Version").as_deref() == Some("1.0.0"),
        "registered version: {q}"
    );
    ensure!(reg(&guid_key(RELEASE_GUID)).is_some(), "no uninstall entry");

    // 2. The user's files: one in the install folder, the data of both channels.
    fs::write(release_dir.join("my-notes.txt"), "mine\n")?;
    let before = tree(&release_dir);

    // 3. A program in use: the update stops, says why in the log, and changes nothing.
    let _ = fs::remove_file(log);
    {
        let _lock = fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(release_dir.join("openchuck-ui.exe"))?;
        let code = install(&v11, &release_dir)?;
        ensure!(
            code == IN_USE,
            "an update with a program in use exited {code}, not {IN_USE}"
        );
    }
    ensure!(
        tree(&release_dir) == before,
        "an update stopped by a program in use changed the install"
    );
    ensure!(
        read(log)?.contains("in use"),
        "the log does not say why the update stopped"
    );

    // 4. An older version is refused on the Release channel and changes nothing.
    let code = install(&v09, &release_dir)?;
    ensure!(
        code == NEWER_INSTALLED,
        "an older installer exited {code}, not {NEWER_INSTALLED}"
    );
    ensure!(
        tree(&release_dir) == before,
        "the refused older installer changed the install"
    );

    // 5. Update to 1.1.0 over it.
    ensure!(install(&v11, &release_dir)? == 0, "the update failed");
    let files = tree(&release_dir);
    ensure!(
        read(&release_dir.join("openchuck-ui.exe"))?.contains(" B"),
        "the program is not the new one"
    );
    ensure!(
        names(&files).contains(&"new-only.txt"),
        "the new file was not installed"
    );
    ensure!(
        !names(&files)
            .iter()
            .any(|n| *n == "old-only.txt" || n.starts_with("sub/")),
        "a file or folder the new version no longer ships is still there: {:?}",
        names(&files)
    );
    ensure!(
        read(&release_dir.join("my-notes.txt"))? == "mine\n",
        "the user's file in the folder was touched"
    );
    ensure!(
        !release_dir.join(".update-backup").exists(),
        "the backup folder was left"
    );
    sentinels.check()?;
    let q = reg(release_key).context("settings key gone")?;
    ensure!(
        reg_value(&q, "Version").as_deref() == Some("1.1.0"),
        "registered version after the update: {q}"
    );
    let all = Command::new("reg")
        .args(["query", UNINSTALL, "/s", "/v", "DisplayName"])
        .output()?;
    let all = String::from_utf8_lossy(&all.stdout).into_owned();
    ensure!(
        entries_named(&all, "OpenChuckCAM") == 1,
        "expected one 'OpenChuckCAM' entry in Settings, Apps: {all}"
    );

    // 6. The same version again is a repair, and is allowed.
    ensure!(
        install(&v11, &release_dir)? == 0,
        "reinstalling the same version failed"
    );
    ensure!(
        read(&release_dir.join("my-notes.txt"))? == "mine\n",
        "the repair touched the user's file"
    );

    // 7. An update that fails half way puts the old install back: a folder stands where the new
    // version needs to write blocked.txt.
    let healthy = tree(&release_dir);
    fs::create_dir(release_dir.join("blocked.txt"))?;
    let code = install(&v12, &release_dir)?;
    ensure!(
        code == WRITE_FAILED,
        "an update that could not write a file exited {code}, not {WRITE_FAILED}"
    );
    fs::remove_dir(release_dir.join("blocked.txt"))?;
    ensure!(
        tree(&release_dir) == healthy,
        "the failed update did not leave the old install as it was:\nbefore {:?}\nafter  {:?}",
        names(&healthy),
        names(&tree(&release_dir))
    );
    ensure!(
        read(&release_dir.join("both").join("in").join("kept.txt"))?.contains(" B"),
        "the old file in a folder both versions ship was not put back"
    );
    let q = reg(release_key).context("settings key gone")?;
    ensure!(
        reg_value(&q, "Version").as_deref() == Some("1.1.0"),
        "the failed update changed the registered version: {q}"
    );

    // 8. The Pre-release channel beside the release: its own folder, key and entry; an update replaces
    // only its own; an older build replaces it too (and the log says the installed one was newer).
    let p1 = inst.make(&fixture(
        "p1",
        Channel::Prerelease,
        "1.1.0",
        5000,
        "nightly 1 (aaaaaaa)",
        "P1",
        &[],
    ))?;
    let p2 = inst.make(&fixture(
        "p2",
        Channel::Prerelease,
        "1.1.0",
        6000,
        "nightly 2 (bbbbbbb)",
        "P2",
        &[],
    ))?;
    let p0 = inst.make(&fixture(
        "p0",
        Channel::Prerelease,
        "1.1.0",
        4000,
        "nightly 0 (ccccccc)",
        "P0",
        &[],
    ))?;
    let release_now = tree(&release_dir);
    ensure!(
        install(&p1, &pre_dir)? == 0,
        "the Pre-release install failed"
    );
    ensure!(
        tree(&release_dir) == release_now,
        "installing the Pre-release channel changed the Release install"
    );
    ensure!(
        reg(&guid_key(PRERELEASE_GUID)).is_some() && reg(&guid_key(RELEASE_GUID)).is_some(),
        "the two channels do not each have an uninstall entry"
    );
    ensure!(
        install(&p2, &pre_dir)? == 0,
        "the Pre-release update failed"
    );
    ensure!(
        read(&pre_dir.join("openchuck-ui.exe"))?.contains(" P2"),
        "the Pre-release was not updated"
    );
    let _ = fs::remove_file(pre_log);
    ensure!(
        install(&p0, &pre_dir)? == 0,
        "an older Pre-release build was refused (it must never be)"
    );
    ensure!(
        read(&pre_dir.join("openchuck-ui.exe"))?.contains(" P0"),
        "the older Pre-release build did not replace the newer"
    );
    ensure!(
        read(pre_log)?.contains("newer"),
        "the log does not say the installed build was newer"
    );
    ensure!(
        tree(&release_dir) == release_now,
        "updating the Pre-release channel changed the Release install"
    );
    let q =
        reg(r"HKCU\Software\OpenChuckCAM-Prerelease").context("pre-release settings key gone")?;
    ensure!(
        reg_value(&q, "Label").as_deref() == Some("nightly 0 (ccccccc)"),
        "registered label: {q}"
    );
    let all = Command::new("reg")
        .args(["query", UNINSTALL, "/s", "/v", "DisplayName"])
        .output()?;
    let all = String::from_utf8_lossy(&all.stdout).into_owned();
    ensure!(
        entries_named(&all, "OpenChuckCAM Pre-release") == 1
            && entries_named(&all, "OpenChuckCAM") == 1,
        "expected one entry per channel: {all}"
    );

    // 9. Removal: the folder and the entries go, the user's data and files stay. A file of the
    // user's in the install folder keeps the folder, and is all that is left in it.
    fs::remove_file(release_dir.join("my-notes.txt"))?;
    uninstall(&release_dir)?;
    fs::write(pre_dir.join("my-notes.txt"), "mine\n")?;
    start_uninstall(&pre_dir)?;
    wait_removed(&pre_dir, "was not emptied of the installed files", || {
        names(&tree(&pre_dir)) == ["my-notes.txt"]
    })?;
    ensure!(
        read(&pre_dir.join("my-notes.txt"))? == "mine\n",
        "the removal changed the user's file"
    );
    fs::remove_dir_all(&pre_dir)?;
    ensure!(
        reg(release_key).is_none() && reg(r"HKCU\Software\OpenChuckCAM-Prerelease").is_none(),
        "a settings key was left"
    );
    ensure!(
        reg(&guid_key(RELEASE_GUID)).is_none() && reg(&guid_key(PRERELEASE_GUID)).is_none(),
        "an uninstall entry was left"
    );
    sentinels.check()?;
    if !work.join("release").exists() && !work.join("prerelease").exists() {
        println!("the update test passed");
        Ok(())
    } else {
        bail!("an install folder was left")
    }
}
