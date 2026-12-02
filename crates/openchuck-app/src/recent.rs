// SPDX-License-Identifier: AGPL-3.0-or-later
//! The recent projects as the start card and File > Open recent show them
//! (UI-23, UI-15; issue #706, decision 0735, which amends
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
        // Windows paths are compared without regard to case, as Windows
        // does; others exactly, as their file systems do.
        let same = |a: &str, b: &str| {
            if sep == '\\' {
                a.eq_ignore_ascii_case(b)
            } else {
                a == b
            }
        };
        let under = text.len() > home.len()
            && text.is_char_boundary(home.len())
            && same(&text[..home.len()], &home)
            && text[home.len()..].starts_with(sep);
        if same(&text, &home) {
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

/// The time zone the last-opened times are said in: the computer's own,
/// or a fixed one for tests. It wraps the date library so that no caller
/// names it (decision 0735 item 3).
#[derive(Debug, Clone)]
pub struct LocalZone(jiff::tz::TimeZone);

impl LocalZone {
    /// The computer's time zone. When it cannot be found, UTC: the labels
    /// stay right in elapsed time and may name a neighbouring day.
    pub fn system() -> Self {
        Self(jiff::tz::TimeZone::system())
    }

    /// A zone by its IANA name, such as `Europe/London`; `None` when the
    /// computer's time zone database does not know it.
    pub fn named(name: &str) -> Option<Self> {
        jiff::tz::TimeZone::get(name).ok().map(Self)
    }

    /// A zone a fixed number of hours from UTC (no daylight saving).
    pub fn fixed_hours(hours: i8) -> Option<Self> {
        jiff::tz::Offset::from_hours(hours)
            .ok()
            .map(|offset| Self(jiff::tz::TimeZone::fixed(offset)))
    }
}

/// When an entry was last opened, as the list says it at `now`, both in
/// whole seconds since 1970, in the time zone `zone` (the owner's answer of
/// 28 Nov 2026, decision 0735 item 3):
///
/// - under a minute ago, "Just now" (and for a time after `now`, a clock
///   set back);
/// - under an hour ago, "5 min ago";
/// - earlier the same local day, "2 h ago";
/// - the local day before, "Yesterday";
/// - two to six local days before, the weekday, "Tuesday";
/// - earlier this year, "12 Nov"; in an earlier year, "12 Nov 2025".
///
/// Days are counted on the local calendar, so a project opened at 23:50
/// reads "15 min ago" at 00:05, and one opened at 22:00 reads "Yesterday".
pub fn opened_label(opened: u64, now: u64, zone: &LocalZone) -> String {
    const MINUTE: u64 = 60;
    const HOUR: u64 = 60 * MINUTE;
    let ago = now.saturating_sub(opened);
    if ago < MINUTE {
        return "Just now".to_owned();
    }
    if ago < HOUR {
        return format!("{} min ago", ago / MINUTE);
    }
    let local = |at: u64| {
        let at = i64::try_from(at).ok()?;
        let stamp = jiff::Timestamp::from_second(at).ok()?;
        Some(stamp.to_zoned_datetime(zone.0.clone()).date())
    };
    let (Some(then), Some(today)) = (local(opened), local(now)) else {
        // Out of the calendar's range: elapsed days, which need no calendar.
        return format!("{} days ago", ago / (24 * HOUR));
    };
    let days = then
        .until((jiff::Unit::Day, today))
        .map_or(i64::MAX, |span| i64::from(span.get_days()));
    match days {
        0 => format!("{} h ago", ago / HOUR),
        1 => "Yesterday".to_owned(),
        2..=6 => weekday(then.weekday()).to_owned(),
        _ if then.year() == today.year() => {
            format!("{} {}", then.day(), month(then.month()))
        }
        _ => format!("{} {} {}", then.day(), month(then.month()), then.year()),
    }
}

fn weekday(day: jiff::civil::Weekday) -> &'static str {
    use jiff::civil::Weekday;
    match day {
        Weekday::Monday => "Monday",
        Weekday::Tuesday => "Tuesday",
        Weekday::Wednesday => "Wednesday",
        Weekday::Thursday => "Thursday",
        Weekday::Friday => "Friday",
        Weekday::Saturday => "Saturday",
        Weekday::Sunday => "Sunday",
    }
}

fn month(month: i8) -> &'static str {
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    usize::try_from(month - 1)
        .ok()
        .and_then(|m| MONTHS.get(m))
        .copied()
        .unwrap_or("")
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

    /// A Unix path is case-sensitive: a folder that differs from the home
    /// folder only in case is another folder and is not shown under `~`.
    /// A Windows path is not: `c:\users\you` is the home folder `C:\Users\you`.
    #[test]
    fn req_ui_23_the_home_folder_is_matched_with_the_systems_case_rule() {
        assert_eq!(
            folder_forms(
                Path::new("/home/alice/cam/part"),
                Some(Path::new("/home/Alice"))
            ),
            ["/home/alice/cam", "/home/…/cam", "/…/cam"]
        );
        assert_eq!(
            folder_forms(
                Path::new("/home/alice/part"),
                Some(Path::new("/home/Alice"))
            ),
            ["/home/alice", "/…/alice"]
        );
        assert_eq!(
            folder_forms(
                Path::new(r"c:\users\you\cam\part"),
                Some(Path::new(r"C:\Users\you"))
            )
            .get(1)
            .map(String::as_str),
            Some(r"~\cam")
        );
    }

    /// Seconds since 1970 of a civil time in `zone`.
    fn local(zone: &str, y: i16, mo: i8, d: i8, h: i8, mi: i8) -> u64 {
        let tz = jiff::tz::TimeZone::get(zone).unwrap();
        let at = jiff::civil::date(y, mo, d)
            .at(h, mi, 0, 0)
            .to_zoned_datetime(tz)
            .unwrap();
        u64::try_from(at.timestamp().as_second()).unwrap()
    }

    #[test]
    fn req_ui_23_the_last_opened_time_is_said_in_words_on_the_local_calendar() {
        let utc = LocalZone::fixed_hours(0).unwrap();
        // Thursday 26 Nov 2026, 15:00 UTC.
        let now = local("UTC", 2026, 11, 26, 15, 0);
        let label = |ago: u64| opened_label(now - ago, now, &utc);
        assert_eq!(label(20), "Just now");
        assert_eq!(label(5 * 60), "5 min ago");
        assert_eq!(label(59 * 60), "59 min ago");
        assert_eq!(label(2 * 3600 + 10), "2 h ago");
        assert_eq!(label(15 * 3600), "15 h ago", "00:00 the same day");
        assert_eq!(label(16 * 3600), "Yesterday", "23:00 the day before");
        assert_eq!(label(2 * 86_400), "Tuesday");
        assert_eq!(label(6 * 86_400), "Friday");
        // The week boundary: seven days back is a date, not a weekday.
        assert_eq!(label(7 * 86_400), "19 Nov");
        assert_eq!(label(300 * 86_400), "30 Jan");
        assert_eq!(label(400 * 86_400), "22 Oct 2025");
        // Every weekday by its name: three days back from each day of a week.
        let days: Vec<String> = (0..7)
            .map(|d| opened_label(now + d * 86_400 - 3 * 86_400, now + d * 86_400, &utc))
            .collect();
        assert_eq!(
            days,
            [
                "Monday",
                "Tuesday",
                "Wednesday",
                "Thursday",
                "Friday",
                "Saturday",
                "Sunday"
            ]
        );
        // A clock set back never gives a negative time.
        assert_eq!(opened_label(now + 100, now, &utc), "Just now");
        // A time past the calendar's range says elapsed days, never panics.
        assert_eq!(
            opened_label(0, u64::MAX, &utc),
            format!("{} days ago", u64::MAX / 86_400)
        );
    }

    #[test]
    fn req_ui_23_just_after_midnight_counts_minutes_then_the_calendar() {
        let utc = LocalZone::fixed_hours(0).unwrap();
        let now = local("UTC", 2026, 11, 26, 0, 5);
        assert_eq!(
            opened_label(local("UTC", 2026, 11, 25, 23, 50), now, &utc),
            "15 min ago"
        );
        assert_eq!(
            opened_label(local("UTC", 2026, 11, 25, 22, 0), now, &utc),
            "Yesterday"
        );
        assert_eq!(
            opened_label(local("UTC", 2026, 11, 26, 0, 1), now, &utc),
            "4 min ago"
        );
        // New Year: the day before is Yesterday, a week back carries its year.
        let new_year = local("UTC", 2027, 1, 1, 9, 0);
        assert_eq!(
            opened_label(local("UTC", 2026, 12, 31, 9, 0), new_year, &utc),
            "Yesterday"
        );
        assert_eq!(
            opened_label(local("UTC", 2026, 12, 20, 9, 0), new_year, &utc),
            "20 Dec 2026"
        );
    }

    #[test]
    fn req_ui_23_the_day_is_the_local_one_not_utc() {
        // 26 Nov 2026 02:00 UTC is still 25 Nov in New York (UTC-5) and
        // already 26 Nov in Tokyo (UTC+9).
        let now = local("UTC", 2026, 11, 26, 2, 0);
        let opened = local("UTC", 2026, 11, 25, 20, 0);
        let new_york = LocalZone::fixed_hours(-5).unwrap();
        let tokyo = LocalZone::fixed_hours(9).unwrap();
        // New York: opened 15:00 on the 25th, now 21:00 on the 25th.
        assert_eq!(opened_label(opened, now, &new_york), "6 h ago");
        // Tokyo: opened 05:00 on the 26th, now 11:00 on the 26th.
        assert_eq!(opened_label(opened, now, &tokyo), "6 h ago");
        // Opened 23:00 UTC on the 25th: the 26th in Tokyo (same day), the
        // 25th in New York, where now is the 25th too.
        let late = local("UTC", 2026, 11, 25, 14, 0);
        assert_eq!(
            opened_label(late, now, &tokyo),
            "Yesterday",
            "23:00 on the 25th, now 11:00"
        );
        assert_eq!(opened_label(late, now, &new_york), "12 h ago");
    }

    #[test]
    fn req_ui_23_a_daylight_saving_day_is_one_calendar_day() {
        // London's clocks go back at 02:00 BST on 25 Oct 2026: that day has
        // 25 hours, and still one Yesterday.
        let Some(london) = LocalZone::named("Europe/London") else {
            return; // no time zone database on this computer
        };
        let now = local("Europe/London", 2026, 10, 26, 0, 30);
        assert_eq!(
            opened_label(local("Europe/London", 2026, 10, 25, 0, 10), now, &london),
            "Yesterday"
        );
        assert_eq!(
            opened_label(local("Europe/London", 2026, 10, 24, 23, 50), now, &london),
            "Saturday"
        );
        assert!(LocalZone::named("Nowhere/Atlantis").is_none());
        let _ = LocalZone::system();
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
        // A project at a drive's root is named by the root itself.
        let root = RecentProject {
            folder: r"D:\".into(),
            opened: None,
        };
        assert_eq!(root.name(), r"D:\");
    }
}
