// SPDX-License-Identifier: AGPL-3.0-or-later
//! The first run of the pre-release channel (decision 0732 item 6, the owner's Q11 A).
//!
//! The pre-release channel keeps its machine profiles and tool library in folders of its own, so
//! it starts empty. When its folders are empty and the release's hold files, the program asks
//! once, never automatically, whether to copy the machine profiles and the tool library from the
//! release. This module decides when to ask, copies, and remembers the answer; the window that
//! asks is the front end's.
//!
//! What it never does: copy `settings.toml` (the export notice acknowledgements, the window and
//! the recent projects start fresh), write to the release's folders, overwrite a file, or follow
//! a symbolic link. Files are copied unchanged, so a file from a newer schema than this build
//! reads is copied as it is and refused when read, as it always is (decision 0703, issue #864);
//! [`CopyReport`] counts those.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use crate::library::{LibraryFolders, folders_in};

/// The file in the pre-release's own folder that remembers the answer.
pub const ANSWER_FILE: &str = "first-run-copy.toml";

/// What the user chose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Copy the machine profiles and the tool library from the release.
    Copy,
    /// Start empty.
    StartEmpty,
}

impl Answer {
    fn word(self) -> &'static str {
        match self {
            Self::Copy => "copy",
            Self::StartEmpty => "start-empty",
        }
    }
}

/// What a copy did, for the message that follows the prompt.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CopyReport {
    /// Machine profile files copied.
    pub machines: usize,
    /// Tool library files copied (tools and tool sets).
    pub tools: usize,
    /// Copied files this build cannot read, so they show as a problem in the library.
    pub unreadable: usize,
}

impl CopyReport {
    /// The sentence that tells the user what was copied and what this build cannot read.
    #[must_use]
    pub fn message(&self) -> String {
        let mut text = format!(
            "Copied {} and {} from OpenChuckCAM.",
            openchuck_path::counted(self.machines, "machine profile", "machine profiles"),
            openchuck_path::counted(self.tools, "tool library file", "tool library files"),
        );
        if self.unreadable > 0 {
            text.push_str(&format!(
                " {} found in the copied files (for example a file written by a newer version, which this version cannot read). The files were copied unchanged.",
                openchuck_path::counted(self.unreadable, "problem was", "problems were"),
            ));
        }
        text
    }
}

/// Whether `dir` holds any file, at any depth.
fn holds_a_file(dir: &Path) -> bool {
    let Ok(entries) = fs::read_dir(dir) else {
        return false;
    };
    entries.flatten().any(|entry| {
        entry
            .file_type()
            .is_ok_and(|kind| kind.is_file() || (kind.is_dir() && holds_a_file(&entry.path())))
    })
}

fn has_libraries(folders: &LibraryFolders) -> bool {
    holds_a_file(&folders.machines) || holds_a_file(&folders.tools)
}

/// Whether to ask now: no answer is kept in `own_app` (the pre-release's folder), its own machine
/// and tool folders hold no file, and the release's `release_app` folders hold some.
#[must_use]
pub fn offer_due(release_app: &Path, own_app: &Path) -> bool {
    release_app != own_app
        && !own_app.join(ANSWER_FILE).exists()
        && !has_libraries(&folders_in(own_app))
        && has_libraries(&folders_in(release_app))
}

/// Remembers `answer` in `own_app`, so the question is not asked again.
///
/// # Errors
///
/// The error of creating the folder or writing the file.
pub fn remember(own_app: &Path, answer: Answer) -> io::Result<()> {
    fs::create_dir_all(own_app)?;
    let text = format!(
        "# The answer to the first-run question: copy the release's machine profiles and tool library, or start empty.\nanswer = \"{}\"\n",
        answer.word()
    );
    // Written to a staging file of its own for this attempt (a name no other attempt or link
    // shares, created exclusively so nothing is written through a link) and renamed, so a failed
    // write never leaves a partial answer file that would count as an answer.
    static ATTEMPT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let attempt = ATTEMPT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let temp = own_app.join(format!(
        "{ANSWER_FILE}.{}-{attempt}.tmp",
        std::process::id()
    ));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temp)?;
    let saved = io::Write::write_all(&mut file, text.as_bytes())
        .and_then(|()| file.sync_all())
        .and_then(|()| {
            drop(file);
            fs::rename(&temp, own_app.join(ANSWER_FILE))
        });
    if saved.is_err() {
        let _ = fs::remove_file(&temp);
    }
    saved
}

/// An error when `path` is a symbolic link: nothing is written through it, because it may lead
/// into the release's folders (decision 0732).
fn refuse_link(path: &Path) -> io::Result<()> {
    if fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
        return Err(io::Error::other(format!(
            "{} is a symbolic link, so nothing is written through it",
            path.display()
        )));
    }
    Ok(())
}

/// Takes back the files a failed attempt made, and says so in `error` when one cannot be
/// removed, so the message never claims the folders are as they were when they are not.
fn roll_back(created: &[PathBuf], error: io::Error) -> io::Error {
    let left = created
        .iter()
        .filter(|file| fs::remove_file(file).is_err() && file.exists())
        .count();
    if left == 0 {
        error
    } else {
        io::Error::new(
            error.kind(),
            format!(
                "{error}; {} could not be taken back",
                openchuck_path::counted(left, "copied file", "copied files")
            ),
        )
    }
}

/// Copies the files of `from` into `to`, keeping the folders, unchanged. A file that exists in
/// `to` is left as it is, and a symbolic link is not followed or copied. `created` collects each
/// file as it is made, so a failure can take them back. A missing `from` is no files; any other
/// error reading it is an error, and a `to` that is a symbolic link is refused, so a copy cannot
/// write through it into another tree (the release's).
fn copy_tree(from: &Path, to: &Path, created: &mut Vec<PathBuf>) -> io::Result<usize> {
    let entries = match fs::read_dir(from) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(error) => return Err(error),
    };
    refuse_link(to)?;
    let mut copied = 0;
    for entry in entries {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copied += copy_tree(&entry.path(), &target, created)?;
        } else if kind.is_file() {
            fs::create_dir_all(to)?;
            let mut source = fs::File::open(entry.path())?;
            match fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&target)
            {
                Ok(mut file) => {
                    created.push(target);
                    io::copy(&mut source, &mut file)?;
                    copied += 1;
                }
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(copied)
}

/// Copies the release's machine profiles and tool library into the pre-release's folders and
/// remembers the answer. Nothing is written to `release_app`. The report counts the copied files
/// and those this build cannot read.
///
/// # Errors
///
/// The error of reading a source file or writing a copy; the files this attempt wrote are
/// removed and the answer is not remembered, so the question is asked again; the same when the
/// answer itself cannot be remembered. A symbolic link as `own_app` or as one of its folders is
/// refused.
pub fn copy_from_release(release_app: &Path, own_app: &Path) -> io::Result<CopyReport> {
    refuse_link(own_app)?;
    let (from, to) = (folders_in(release_app), folders_in(own_app));
    let mut created = Vec::new();
    let copied = copy_tree(&from.machines, &to.machines, &mut created)
        .and_then(|machines| Ok((machines, copy_tree(&from.tools, &to.tools, &mut created)?)));
    let (machines, tools) = match copied {
        Ok(counts) => counts,
        // Take back what this attempt wrote, a truncated file included, so the folders are as
        // they were and the question comes again.
        Err(error) => return Err(roll_back(&created, error)),
    };
    let machine_problems = openchuck_project::machines::list_library(&to.machines)
        .map_or(0, |list| {
            list.iter().filter(|(_, entry)| entry.is_err()).count()
        });
    let tool_problems = openchuck_project::tools::ToolLibrary::open(&to.tools)
        .map_or(0, |library| library.problems().len());
    // If the answer cannot be kept, the copy is taken back as well: the dialog promises another
    // offer, and a library that is no longer empty would end it.
    if let Err(error) = remember(own_app, Answer::Copy) {
        return Err(roll_back(&created, error));
    }
    Ok(CopyReport {
        machines,
        tools,
        unreadable: machine_problems + tool_problems,
    })
}

/// Installs the default tools (TL-12) into the pre-release's own library at start-up, except
/// while the first-run question is pending: they would make the library non-empty and the
/// question would never be asked. `None` when the question is pending. The default tools then
/// install after the answer ([`install_default_tools_after_answer`]).
#[must_use]
pub fn start_up_tools(
    release_app: &Path,
    own_app: &Path,
) -> Option<Result<openchuck_project::tools::InstallReport, openchuck_project::ProjectError>> {
    if offer_due(release_app, own_app) {
        return None;
    }
    if release_app == own_app {
        return Some(crate::library::install_default_tools(
            &folders_in(own_app).tools,
        ));
    }
    Some(install_default_tools_after_answer(own_app))
}

/// Installs the default tools into `own_app`'s library after the first-run answer; the ones a
/// copied library already holds or had before are left alone.
///
/// # Errors
///
/// The error of installing, or of a symbolic link where the folders should be.
pub fn install_default_tools_after_answer(
    own_app: &Path,
) -> Result<openchuck_project::tools::InstallReport, openchuck_project::ProjectError> {
    let tools = folders_in(own_app).tools;
    // A link here would take the default tools and the ledger into the folder it points at, the
    // release's tools folder included (decision 0732: never written).
    for path in [own_app, tools.as_path()] {
        refuse_link(path).map_err(|source| openchuck_project::ProjectError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    }
    crate::library::install_default_tools(&tools)
}

/// The release's and this channel's application folders, when the configuration folder is
/// found: where the first-run question looks.
#[must_use]
pub fn channel_folders() -> Option<(PathBuf, PathBuf)> {
    let folder_of = |name: &str| {
        crate::library::app_folder_from(
            crate::library::Platform::current(),
            |n| std::env::var_os(n),
            name,
        )
    };
    Some((
        folder_of(crate::library::APP_FOLDER)?,
        folder_of(crate::library::app_folder())?,
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicUsize, Ordering};

    /// A folder of its own under the system temporary folder, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(tag: &str) -> Self {
            static N: AtomicUsize = AtomicUsize::new(0);
            let dir = std::env::temp_dir().join(format!(
                "openchuck-first-run-{tag}-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::SeqCst)
            ));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
        fn release(&self) -> PathBuf {
            self.0.join("OpenChuckCAM")
        }
        fn own(&self) -> PathBuf {
            self.0.join("OpenChuckCAM-Prerelease")
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    /// Every file under `dir` and its text, sorted: what a folder holds.
    fn tree(dir: &Path) -> Vec<(String, String)> {
        let mut out = Vec::new();
        fn walk(base: &Path, dir: &Path, out: &mut Vec<(String, String)>) {
            let Ok(entries) = fs::read_dir(dir) else {
                return;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    walk(base, &path, out);
                } else {
                    let name = path
                        .strip_prefix(base)
                        .unwrap()
                        .to_string_lossy()
                        .replace('\\', "/");
                    out.push((name, fs::read_to_string(&path).unwrap_or_default()));
                }
            }
        }
        walk(dir, dir, &mut out);
        out.sort();
        out
    }

    /// A release with a machine profile, a tool, a tool set and its settings.
    fn release_with_files(s: &Scratch) {
        let r = s.release();
        write(
            &r.join("machines/mine.toml"),
            "not a profile this build reads\n",
        );
        write(&r.join("tools/t1.toml"), "tool one\n");
        write(&r.join("tools/tool-sets/mine.toml"), "set\n");
        write(&r.join("settings.toml"), "[interface]\nrecent = [\"/p\"]\n");
    }

    /// Decision 0732 item 6: the question is asked only when the pre-release has nothing of its
    /// own, the release has something, and no answer is kept.
    #[test]
    fn req_set_01_req_tl_01_the_offer_is_due_only_for_an_empty_pre_release_beside_a_release_with_files()
     {
        let s = Scratch::new("due");
        // The release has nothing: nothing to offer.
        assert!(!offer_due(&s.release(), &s.own()));
        release_with_files(&s);
        assert!(offer_due(&s.release(), &s.own()));
        // Only `settings.toml` in the release: it is never copied, so nothing to offer.
        let only_settings = Scratch::new("due-settings");
        write(&only_settings.release().join("settings.toml"), "x\n");
        assert!(!offer_due(&only_settings.release(), &only_settings.own()));
        // Empty folders of the release hold no file.
        let empty = Scratch::new("due-empty");
        fs::create_dir_all(empty.release().join("tools/tool-sets")).unwrap();
        fs::create_dir_all(empty.release().join("machines")).unwrap();
        assert!(!offer_due(&empty.release(), &empty.own()));
        // The pre-release has a machine profile of its own, or a tool: no offer.
        write(&s.own().join("machines/own.toml"), "x\n");
        assert!(!offer_due(&s.release(), &s.own()));
        fs::remove_dir_all(s.own()).unwrap();
        write(&s.own().join("tools/tool-sets/own.toml"), "x\n");
        assert!(!offer_due(&s.release(), &s.own()));
        // The release channel itself is never offered its own folders.
        assert!(!offer_due(&s.release(), &s.release()));
    }

    /// Decision 0732 item 6: after either answer the question is not asked again.
    #[test]
    fn req_set_01_the_offer_is_not_asked_again_after_an_answer() {
        for answer in [Answer::Copy, Answer::StartEmpty] {
            let s = Scratch::new("again");
            release_with_files(&s);
            assert!(offer_due(&s.release(), &s.own()));
            remember(&s.own(), answer).unwrap();
            assert!(!offer_due(&s.release(), &s.own()), "{answer:?}");
            let kept = fs::read_to_string(s.own().join(ANSWER_FILE)).unwrap();
            assert!(
                kept.contains(&format!("answer = \"{}\"", answer.word())),
                "{kept}"
            );
            // Start empty copies nothing.
            if answer == Answer::StartEmpty {
                assert!(tree(&s.own().join("machines")).is_empty());
            }
        }
    }

    /// Decision 0732 item 6: Copy copies the machine profiles, the tools and the tool sets,
    /// unchanged; never `settings.toml`; and writes nothing to the release's folders.
    #[test]
    fn req_set_01_req_tl_01_copy_copies_machines_and_tools_but_not_settings_and_leaves_the_release_alone()
     {
        let s = Scratch::new("copy");
        release_with_files(&s);
        let before = tree(&s.release());
        let report = copy_from_release(&s.release(), &s.own()).unwrap();
        assert_eq!((report.machines, report.tools), (1, 2));
        assert_eq!(
            tree(&s.own())
                .into_iter()
                .filter(|(name, _)| name != ANSWER_FILE)
                .collect::<Vec<_>>(),
            vec![
                (
                    "machines/mine.toml".to_owned(),
                    "not a profile this build reads\n".to_owned()
                ),
                ("tools/t1.toml".to_owned(), "tool one\n".to_owned()),
                ("tools/tool-sets/mine.toml".to_owned(), "set\n".to_owned()),
            ]
        );
        assert!(!s.own().join("settings.toml").exists());
        // The release's folders are exactly as they were.
        assert_eq!(tree(&s.release()), before);
        // The answer is kept, so it is not asked again.
        assert!(!offer_due(&s.release(), &s.own()));
    }

    /// A release with tools and no machine profiles (or the reverse) copies what it has.
    #[test]
    fn req_set_01_a_release_without_machine_profiles_copies_its_tools() {
        let s = Scratch::new("tools-only");
        write(&s.release().join("tools/t1.toml"), "tool one\n");
        assert!(offer_due(&s.release(), &s.own()));
        let report = copy_from_release(&s.release(), &s.own()).unwrap();
        assert_eq!((report.machines, report.tools), (0, 1));
        assert!(!s.own().join("machines").exists());
    }

    /// Decision 0732 item 6: a copied file this build cannot read is reported, and was copied as
    /// it was.
    #[test]
    fn req_set_01_req_nfr_07_the_report_counts_files_this_build_cannot_read() {
        let s = Scratch::new("unreadable");
        release_with_files(&s);
        let report = copy_from_release(&s.release(), &s.own()).unwrap();
        // The machine profile, the tool and the tool set of the sample are not valid files.
        assert!(report.unreadable >= 3, "{report:?}");
        let message = report.message();
        assert!(
            message.starts_with("Copied 1 machine profile and 2 tool library files"),
            "{message}"
        );
        assert!(message.contains("newer version"), "{message}");
        assert!(message.contains("copied unchanged"), "{message}");
        let none = CopyReport {
            machines: 2,
            tools: 0,
            unreadable: 0,
        };
        assert_eq!(
            none.message(),
            "Copied 2 machine profiles and 0 tool library files from OpenChuckCAM."
        );
    }

    /// Decision 0732 item 6: a copy never overwrites a file, and a symbolic link is not followed.
    #[test]
    fn req_set_01_a_copy_never_overwrites_and_never_follows_a_link() {
        let s = Scratch::new("never");
        release_with_files(&s);
        write(&s.own().join("tools/t1.toml"), "mine\n");
        // The pre-release holds a file, so the offer is not due; a direct copy still keeps it.
        assert!(!offer_due(&s.release(), &s.own()));
        let report = copy_from_release(&s.release(), &s.own()).unwrap();
        assert_eq!(report.tools, 1, "only the tool set was copied");
        assert_eq!(
            fs::read_to_string(s.own().join("tools/t1.toml")).unwrap(),
            "mine\n"
        );
        #[cfg(unix)]
        {
            let t = Scratch::new("link");
            release_with_files(&t);
            let outside = t.0.join("outside.toml");
            write(&outside, "secret\n");
            std::os::unix::fs::symlink(&outside, t.release().join("tools/link.toml")).unwrap();
            let report = copy_from_release(&t.release(), &t.own()).unwrap();
            assert_eq!(report.tools, 2);
            assert!(!t.own().join("tools/link.toml").exists());
        }
    }

    /// A missing source folder or an unwritable target is an error, and then the answer is not
    /// remembered so the question comes again.
    #[test]
    fn req_set_01_a_failed_copy_does_not_remember_an_answer() {
        let s = Scratch::new("fail");
        release_with_files(&s);
        // A file where the pre-release's `tools` folder should be.
        write(&s.own().join("tools"), "a file\n");
        let result = copy_from_release(&s.release(), &s.own());
        assert!(result.is_err());
        assert!(!s.own().join(ANSWER_FILE).exists());
    }

    /// Decision 0732 item 6, in the order the program starts: the default tools (TL-12) are not
    /// installed into a pre-release library that is about to be offered a copy, so they do not
    /// make it non-empty and hide the question; they install after the answer.
    #[test]
    fn req_set_01_req_tl_12_the_default_tools_wait_for_the_first_run_answer() {
        let s = Scratch::new("startup");
        release_with_files(&s);
        let release_before = tree(&s.release());
        // The program's start-up step comes before the window and its question.
        let report = start_up_tools(&s.release(), &s.own());
        assert!(
            report.is_none(),
            "no default tools while the offer is pending"
        );
        assert!(
            offer_due(&s.release(), &s.own()),
            "the question is still asked"
        );
        // After the answer the default tools install into the pre-release's own library.
        remember(&s.own(), Answer::StartEmpty).unwrap();
        let installed = install_default_tools_after_answer(&s.own()).unwrap();
        assert!(!installed.installed.is_empty(), "{installed:?}");
        assert!(has_libraries(&folders_in(&s.own())));
        // Nothing was written to the release.
        assert_eq!(tree(&s.release()), release_before);
        // With no offer pending, the start-up step installs them as it always did (TL-12).
        let plain = Scratch::new("startup-plain");
        let report = start_up_tools(&plain.release(), &plain.own());
        assert!(matches!(report, Some(Ok(r)) if !r.installed.is_empty()));
    }

    /// A copy that fails part way takes back what it wrote, so the folders are as they were and
    /// the question comes again: no partial library hides it, and no truncated file is left for a
    /// retry to skip.
    #[test]
    fn req_set_01_req_nfr_07_a_failed_copy_leaves_the_pre_release_as_it_was() {
        let s = Scratch::new("rollback");
        release_with_files(&s);
        write(&s.release().join("tools/sub/deep.toml"), "deep\n");
        // A file where the pre-release's `sub` folder must be: the copy fails after others.
        write(&s.own().join("tools/sub"), "in the way\n");
        let before = tree(&s.own());
        assert!(copy_from_release(&s.release(), &s.own()).is_err());
        assert_eq!(tree(&s.own()), before);
        // Without the obstacle the question is due again after a failure.
        let t = Scratch::new("rollback-due");
        release_with_files(&t);
        write(&t.release().join("tools/sub/deep.toml"), "deep\n");
        fs::create_dir_all(t.own().join("tools")).unwrap();
        write(&t.own().join("tools-obstacle"), "x\n");
        write(&t.own().join("machines"), "a file where the folder goes\n");
        assert!(copy_from_release(&t.release(), &t.own()).is_err());
        assert!(!t.own().join("tools/t1.toml").exists());
        assert!(!t.own().join(ANSWER_FILE).exists());
    }

    /// A source folder that cannot be read is an error, not "no files" (NFR-07).
    #[test]
    fn req_set_01_req_nfr_07_an_unreadable_source_folder_is_an_error() {
        let s = Scratch::new("unreadable");
        write(&s.release().join("tools"), "a file where the folder goes\n");
        write(&s.release().join("machines/m.toml"), "m\n");
        let result = copy_from_release(&s.release(), &s.own());
        assert!(result.is_err());
        assert!(tree(&s.own()).is_empty(), "{:?}", tree(&s.own()));
        assert!(!s.own().join(ANSWER_FILE).exists());
        // A source folder that is simply absent is fine: a release with no machine profiles.
        let t = Scratch::new("absent");
        write(&t.release().join("tools/t1.toml"), "t\n");
        assert_eq!(copy_from_release(&t.release(), &t.own()).unwrap().tools, 1);
    }

    /// A pre-release folder that is a symbolic link is not written through, so a copy cannot
    /// reach the release's tree (decision 0732: nothing is written to the release's folders).
    #[cfg(unix)]
    #[test]
    fn req_set_01_a_copy_does_not_write_through_a_link_in_the_pre_release() {
        let s = Scratch::new("destlink");
        release_with_files(&s);
        let target = s.0.join("elsewhere");
        fs::create_dir_all(&target).unwrap();
        fs::create_dir_all(s.own()).unwrap();
        std::os::unix::fs::symlink(&target, s.own().join("tools")).unwrap();
        let before = tree(&s.release());
        assert!(copy_from_release(&s.release(), &s.own()).is_err());
        assert!(tree(&target).is_empty(), "{:?}", tree(&target));
        assert_eq!(tree(&s.release()), before);
        // The same link pointing into the release's own tools folder.
        let t = Scratch::new("destlink-release");
        release_with_files(&t);
        fs::create_dir_all(t.own()).unwrap();
        std::os::unix::fs::symlink(t.release().join("tools"), t.own().join("tools")).unwrap();
        let before = tree(&t.release());
        assert!(copy_from_release(&t.release(), &t.own()).is_err());
        assert_eq!(tree(&t.release()), before);
    }

    /// A pre-release `tools` link is refused even when the release's tools sit only in a sub
    /// folder, and a link as the pre-release's own application folder is refused.
    #[cfg(unix)]
    #[test]
    fn req_set_01_a_link_is_refused_whatever_the_release_holds() {
        let s = Scratch::new("destlink-deep");
        write(&s.release().join("tools/tool-sets/mine.toml"), "set\n");
        let target = s.0.join("elsewhere");
        fs::create_dir_all(&target).unwrap();
        fs::create_dir_all(s.own()).unwrap();
        std::os::unix::fs::symlink(&target, s.own().join("tools")).unwrap();
        assert!(copy_from_release(&s.release(), &s.own()).is_err());
        assert!(tree(&target).is_empty(), "{:?}", tree(&target));
        let t = Scratch::new("ownlink");
        release_with_files(&t);
        let target = t.0.join("elsewhere");
        fs::create_dir_all(&target).unwrap();
        std::os::unix::fs::symlink(&target, t.own()).unwrap();
        assert!(copy_from_release(&t.release(), &t.own()).is_err());
        assert!(tree(&target).is_empty(), "{:?}", tree(&target));
    }

    /// Decision 0732: "Start empty" with a link where the pre-release's tools folder or
    /// application folder should be installs nothing through it, so the release's tools folder
    /// stays as it was.
    #[cfg(unix)]
    #[test]
    fn req_set_01_req_tl_12_default_tools_are_not_installed_through_a_link() {
        let s = Scratch::new("toollink");
        release_with_files(&s);
        let before = tree(&s.release());
        fs::create_dir_all(s.own()).unwrap();
        std::os::unix::fs::symlink(s.release().join("tools"), s.own().join("tools")).unwrap();
        assert!(install_default_tools_after_answer(&s.own()).is_err());
        assert!(matches!(
            start_up_tools(&s.release(), &s.own()),
            Some(Err(_)) | None
        ));
        assert_eq!(tree(&s.release()), before);
        let t = Scratch::new("applink");
        release_with_files(&t);
        let before = tree(&t.release());
        std::os::unix::fs::symlink(t.release(), t.own()).unwrap();
        assert!(install_default_tools_after_answer(&t.own()).is_err());
        assert_eq!(tree(&t.release()), before);
    }

    /// If the answer cannot be remembered after both copies, the copies are taken back, so the
    /// question is offered again as the dialog promises.
    #[test]
    fn req_set_01_req_nfr_07_a_copy_whose_answer_cannot_be_kept_is_taken_back() {
        let s = Scratch::new("answer");
        release_with_files(&s);
        // A folder where the answer file goes.
        fs::create_dir_all(s.own().join(ANSWER_FILE)).unwrap();
        let before = tree(&s.own());
        assert!(copy_from_release(&s.release(), &s.own()).is_err());
        assert_eq!(tree(&s.own()), before);
        assert!(!s.own().join("tools/t1.toml").exists());
    }

    /// A failed save of the answer leaves no answer file and no partial file, so the offer is
    /// made again.
    #[test]
    fn req_set_01_req_nfr_07_a_failed_save_leaves_no_answer_file() {
        let s = Scratch::new("atomic");
        fs::create_dir_all(s.own().join(ANSWER_FILE)).unwrap();
        assert!(remember(&s.own(), Answer::Copy).is_err());
        assert_no_staging_files(&s.own());
        let t = Scratch::new("atomic-ok");
        remember(&t.own(), Answer::StartEmpty).unwrap();
        assert!(t.own().join(ANSWER_FILE).is_file());
        assert_no_staging_files(&t.own());
    }

    /// No file of the staging kind is left in `dir`.
    fn assert_no_staging_files(dir: &Path) {
        let left: Vec<_> = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    /// Each save attempt stages in a file of its own, and a link planted at the old shared
    /// staging name is never written through into the release's folder.
    #[cfg(unix)]
    #[test]
    fn req_set_01_the_answer_is_staged_exclusively_and_never_through_a_link() {
        let s = Scratch::new("staging");
        release_with_files(&s);
        let before = tree(&s.release());
        fs::create_dir_all(s.own()).unwrap();
        std::os::unix::fs::symlink(
            s.release().join("machines/mine.toml"),
            s.own().join(format!("{ANSWER_FILE}.tmp")),
        )
        .unwrap();
        remember(&s.own(), Answer::StartEmpty).unwrap();
        assert_eq!(tree(&s.release()), before, "the release is untouched");
        assert!(s.own().join(ANSWER_FILE).is_file());
        // Two saves in a row both succeed: no shared staging name to consume.
        remember(&s.own(), Answer::Copy).unwrap();
        assert!(
            fs::read_to_string(s.own().join(ANSWER_FILE))
                .unwrap()
                .contains("copy")
        );
    }
}
