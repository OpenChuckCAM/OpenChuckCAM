// SPDX-License-Identifier: AGPL-3.0-or-later
//! The recent projects as the start card and File > Open recent show them
//! (UI-23, UI-15; issue #706, decision record RECENT-LIST-1, which amends
//! decision 0697 item 1).
//!
//! Each entry is a project folder and the time it was last opened, kept in
//! the per-user settings, never in the project. A folder that is gone is
//! kept and shown as missing until the user removes it or locates it. The
//! folder is shown shortened: the home folder as `~`, then folders taken out
//! of the middle, always keeping the drive or share and the last folder.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// One recent project: its folder, and when it was last opened in whole
/// seconds since 1970 (UTC). A settings file written before the time was
/// kept holds the folder alone, and reads with no time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "Stored", into = "Stored")]
pub struct RecentProject {
    /// The project folder.
    pub folder: PathBuf,
    /// When it was last opened, in seconds since 1970 (UTC); `None` for an
    /// entry kept before times were.
    pub opened: Option<u64>,
}

/// How an entry is written: a table with the folder and the time; an older
/// file's bare folder string still reads.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(untagged)]
enum Stored {
    Entry {
        folder: PathBuf,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        opened: Option<u64>,
    },
    Folder(PathBuf),
}

impl From<Stored> for RecentProject {
    fn from(stored: Stored) -> Self {
        match stored {
            Stored::Entry { folder, opened } => Self { folder, opened },
            Stored::Folder(folder) => Self {
                folder,
                opened: None,
            },
        }
    }
}

impl From<RecentProject> for Stored {
    fn from(entry: RecentProject) -> Self {
        Self::Entry {
            folder: entry.folder,
            opened: entry.opened,
        }
    }
}

impl RecentProject {
    /// An entry for `folder` opened at `at`.
    pub fn new(folder: PathBuf, at: SystemTime) -> Self {
        Self {
            folder,
            opened: Some(seconds(at)),
        }
    }

    /// The project's name as the list shows it: its folder's name.
    pub fn name(&self) -> String {
        let text = shown(&self.folder);
        let trimmed = text.trim_end_matches(['\\', '/']);
        match trimmed.rfind(['\\', '/']) {
            Some(at) if at + 1 < trimmed.len() => trimmed[at + 1..].to_owned(),
            _ => text,
        }
    }
}

/// The folder that holds the project at `folder`, as shown: everything
/// before its last separator, keeping a root's own separator (`C:\`, `/`).
/// It reads the text, so a Windows path splits the same on every system.
pub fn parent_shown(folder: &Path) -> String {
    let text = shown(folder);
    let trimmed = text.trim_end_matches(['\\', '/']);
    match trimmed.rfind(['\\', '/']) {
        Some(0) => trimmed[..1].to_owned(),
        Some(at) if trimmed[..at].ends_with(':') => trimmed[..=at].to_owned(),
        Some(at) => trimmed[..at].to_owned(),
        None => text,
    }
}

/// `at` in whole seconds since 1970; a time before 1970 reads as 0.
pub fn seconds(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}

/// A path as it is shown: the Windows `\\?\` prefix taken off (and
/// `\\?\UNC\` turned back into `\\`).
pub fn shown(path: &Path) -> String {
    let text = path.display().to_string();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        format!(r"\\{rest}")
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        rest.to_owned()
    } else {
        text
    }
}

/// The ways to show the folder that holds the project at `folder`, longest
/// first, for the caller to take the first that fits: the whole parent
/// path, then with the home folder as `~`, then with folders taken out of
/// the middle one at a time, ending with the root and the last folder
/// around one `…`. The drive or share and the last folder are always kept.
pub fn folder_forms(folder: &Path, home: Option<&Path>) -> Vec<String> {
    let full = parent_shown(folder);
    let sep = if full.contains('\\') { '\\' } else { '/' };
    let mut forms = vec![full.clone()];
    let mut text = full;
    if let Some(home) = home.map(shown).filter(|h| !h.is_empty()) {
        let under = text.len() > home.len()
            && text.is_char_boundary(home.len())
            && text[..home.len()].eq_ignore_ascii_case(&home)
            && text[home.len()..].starts_with(sep);
        if text.eq_ignore_ascii_case(&home) {
            text = "~".to_owned();
            forms.push(text.clone());
        } else if under {
            text = format!("~{}", &text[home.len()..]);
            forms.push(text.clone());
        }
    }
    // The root kept in front: "~", "C:", "", or "\\server\share".
    let parts: Vec<&str> = text.split(sep).collect();
    let keep = if text.starts_with(r"\\") { 4 } else { 1 };
    if parts.len() > keep + 1 {
        let (head, rest) = parts.split_at(keep);
        if let Some((last, middle)) = rest.split_last() {
            for kept in (0..middle.len()).rev() {
                let mut shorter: Vec<&str> = head.to_vec();
                shorter.extend(middle.iter().take(kept));
                shorter.push("…");
                shorter.push(last);
                forms.push(shorter.join(&sep.to_string()));
            }
        }
    }
    forms.dedup();
    forms
}

/// When an entry was last opened, as the list says it at `now`: "Just now",
/// "5 min ago", "2 h ago", "1 day ago" up to "6 days ago", then "2 weeks
/// ago", "3 months ago" and "1 year ago". It counts elapsed time only, so
/// it is right in every time zone. A time in the future (a clock set back)
/// reads as "Just now".
pub fn opened_label(opened: u64, now: SystemTime) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    const DAY: u64 = 24 * HOUR;
    let ago = seconds(now).saturating_sub(opened);
    let plural = |n: u64, unit: &str| {
        if n == 1 {
            format!("1 {unit} ago")
        } else {
            format!("{n} {unit}s ago")
        }
    };
    match ago {
        a if a < MINUTE => "Just now".to_owned(),
        a if a < HOUR => format!("{} min ago", a / MINUTE),
        a if a < DAY => format!("{} h ago", a / HOUR),
        a if a < 7 * DAY => plural(a / DAY, "day"),
        a if a < 30 * DAY => plural(a / (7 * DAY), "week"),
        a if a < 365 * DAY => plural(a / (30 * DAY), "month"),
        a => plural(a / (365 * DAY), "year"),
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn req_ui_23_the_folder_is_shortened_home_first_then_from_the_middle() {
        let home = Path::new(r"C:\Users\you");
        let forms = folder_forms(
            Path::new(r"C:\Users\you\Documents\OpenChuckCAM\Projects\2026\demo-shaft"),
            Some(home),
        );
        assert_eq!(
            forms,
            [
                r"C:\Users\you\Documents\OpenChuckCAM\Projects\2026",
                r"~\Documents\OpenChuckCAM\Projects\2026",
                r"~\Documents\OpenChuckCAM\…\2026",
                r"~\Documents\…\2026",
                r"~\…\2026",
            ]
        );
    }

    #[test]
    fn req_ui_23_a_share_keeps_its_server_and_share_and_the_prefix_is_never_shown() {
        let forms = folder_forms(
            Path::new(r"\\workshop-nas\shared\cam\projects\2025\lamp-column"),
            None,
        );
        assert_eq!(
            forms.first().unwrap(),
            r"\\workshop-nas\shared\cam\projects\2025"
        );
        assert_eq!(forms.last().unwrap(), r"\\workshop-nas\shared\…\2025");
        let forms = folder_forms(Path::new(r"\\?\D:\Jobs\flange-adapter"), None);
        assert_eq!(forms, [r"D:\Jobs"]);
        let unc = folder_forms(Path::new(r"\\?\UNC\nas\cam\job\part"), None);
        assert_eq!(unc.first().unwrap(), r"\\nas\cam\job");
    }

    #[test]
    fn req_ui_23_unix_paths_shorten_the_same_way() {
        let forms = folder_forms(
            Path::new("/home/you/cam/turning/long-folder/drive-roller"),
            Some(Path::new("/home/you")),
        );
        assert_eq!(
            forms,
            [
                "/home/you/cam/turning/long-folder",
                "~/cam/turning/long-folder",
                "~/cam/…/long-folder",
                "~/…/long-folder",
            ]
        );
        // A project right in the home folder, and one at the root.
        assert_eq!(
            folder_forms(Path::new("/home/you/part"), Some(Path::new("/home/you"))),
            ["/home/you", "~"]
        );
        assert_eq!(folder_forms(Path::new("/part"), None), ["/"]);
        // A folder that only starts like the home folder is not under it.
        assert_eq!(
            folder_forms(
                Path::new("/home/yourself/part"),
                Some(Path::new("/home/you"))
            ),
            ["/home/yourself", "/…/yourself"]
        );
    }

    #[test]
    fn req_ui_23_the_last_opened_time_is_said_in_elapsed_words() {
        let now = at(100_000_000);
        let label = |ago: u64| opened_label(100_000_000 - ago, now);
        assert_eq!(label(20), "Just now");
        assert_eq!(label(5 * 60), "5 min ago");
        assert_eq!(label(2 * 3600 + 10), "2 h ago");
        assert_eq!(label(26 * 3600), "1 day ago");
        assert_eq!(label(6 * 86_400), "6 days ago");
        assert_eq!(label(15 * 86_400), "2 weeks ago");
        assert_eq!(label(95 * 86_400), "3 months ago");
        assert_eq!(label(400 * 86_400), "1 year ago");
        assert_eq!(label(800 * 86_400), "2 years ago");
        // A clock set back never gives a negative time.
        assert_eq!(opened_label(100_000_100, now), "Just now");
    }

    #[test]
    fn req_ui_15_an_older_bare_folder_entry_still_reads_with_no_time() {
        #[derive(Deserialize, Serialize)]
        struct File {
            recent: Vec<RecentProject>,
        }
        let old: File = toml::from_str(r#"recent = ["/cam/a", "/cam/b"]"#).unwrap();
        assert_eq!(
            old.recent,
            [
                RecentProject {
                    folder: "/cam/a".into(),
                    opened: None
                },
                RecentProject {
                    folder: "/cam/b".into(),
                    opened: None
                },
            ]
        );
        let new = File {
            recent: vec![RecentProject::new("/cam/a".into(), at(1_800_000_000))],
        };
        let text = toml::to_string(&new).unwrap();
        let back: File = toml::from_str(&text).unwrap();
        assert_eq!(back.recent, new.recent);
        assert_eq!(new.recent[0].name(), "a");
        let windows = RecentProject {
            folder: r"\\?\C:\cam\demo-shaft".into(),
            opened: None,
        };
        assert_eq!(windows.name(), "demo-shaft");
        assert_eq!(parent_shown(&windows.folder), r"C:\cam");
        assert_eq!(parent_shown(Path::new(r"C:\demo-shaft")), r"C:\");
        assert_eq!(parent_shown(Path::new("/demo-shaft")), "/");
        assert_eq!(parent_shown(Path::new("demo-shaft")), "demo-shaft");
    }
}
