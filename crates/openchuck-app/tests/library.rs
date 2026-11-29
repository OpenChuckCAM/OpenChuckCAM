// SPDX-License-Identifier: AGPL-3.0-or-later
//! The default library folders on each platform (SET-01, TL-01; OI-53;
//! decision record 0029 item 15).

#![allow(clippy::unwrap_used)]

use std::ffi::OsString;
use std::path::PathBuf;

use openchuck_app::library::{Platform, app_folder_from, config_folder_from, folders_in};

fn env<'a>(vars: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<OsString> + 'a {
    move |name| {
        vars.iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| OsString::from(v))
    }
}

#[cfg(unix)]
#[test]
fn req_set_01_req_tl_01_unix_and_macos_config_folders() {
    // XDG_CONFIG_HOME wins; otherwise ~/.config; relative values are ignored.
    let unix = |vars| config_folder_from(Platform::Unix, env(vars));
    assert_eq!(
        unix(&[("XDG_CONFIG_HOME", "/x/cfg"), ("HOME", "/home/p")]),
        Some(PathBuf::from("/x/cfg"))
    );
    assert_eq!(
        unix(&[("HOME", "/home/p")]),
        Some(PathBuf::from("/home/p/.config"))
    );
    assert_eq!(
        unix(&[("XDG_CONFIG_HOME", "relative"), ("HOME", "/home/p")]),
        Some(PathBuf::from("/home/p/.config"))
    );
    assert_eq!(unix(&[("XDG_CONFIG_HOME", "")]), None);
    assert_eq!(unix(&[]), None);
    assert_eq!(
        config_folder_from(Platform::MacOs, env(&[("HOME", "/Users/p")])),
        Some(PathBuf::from("/Users/p/Library/Application Support"))
    );
}

#[cfg(windows)]
#[test]
fn req_set_01_req_tl_01_windows_config_folder() {
    assert_eq!(
        config_folder_from(
            Platform::Windows,
            env(&[("APPDATA", r"C:\Users\p\AppData\Roaming")])
        ),
        Some(PathBuf::from(r"C:\Users\p\AppData\Roaming"))
    );
    assert_eq!(
        config_folder_from(Platform::Windows, env(&[("APPDATA", "rel")])),
        None
    );
}

#[test]
fn req_set_01_req_tl_01_default_folders_sit_under_the_app_folder() {
    if let Some(folders) = openchuck_app::library::default_folders() {
        assert!(folders.machines.ends_with("OpenChuckCAM/machines"));
        assert!(folders.tools.ends_with("OpenChuckCAM/tools"));
    }
}

#[test]
fn req_tl_12_installing_defaults_twice_into_a_folder_installs_nothing_the_second_time() {
    let dir = std::env::temp_dir().join(format!("openchuck-app-defaults-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let first = openchuck_app::library::install_default_tools(&dir).unwrap();
    assert_eq!(first.installed.len(), 77);
    let second = openchuck_app::library::install_default_tools(&dir).unwrap();
    assert!(second.installed.is_empty());
}

/// Decision 0732 (the owner's Q9): the release and the pre-release keep their machine profiles and
/// tool library, and so their settings file, in different folders under the configuration
/// folder, on every platform.
#[test]
fn req_set_01_req_tl_01_each_channel_has_its_own_library_and_settings_folders() {
    let home = if cfg!(windows) {
        r"C:\Users\p"
    } else {
        "/home/p"
    };
    let appdata = if cfg!(windows) {
        r"C:\Users\p\AppData\Roaming"
    } else {
        "/home/p"
    };
    for platform in [Platform::Unix, Platform::MacOs, Platform::Windows] {
        let vars = [
            ("HOME", home),
            ("XDG_CONFIG_HOME", appdata),
            ("APPDATA", appdata),
        ];
        let release = app_folder_from(platform, env(&vars), "OpenChuckCAM");
        let pre = app_folder_from(platform, env(&vars), "OpenChuckCAM-Prerelease");
        let (release, pre) = match (release, pre) {
            (Some(r), Some(p)) => (r, p),
            // Windows rules need an absolute APPDATA, Unix an absolute HOME: skip a host whose
            // path style makes the sample variable relative.
            _ => continue,
        };
        assert_ne!(release, pre);
        assert!(release.ends_with("OpenChuckCAM"));
        assert!(pre.ends_with("OpenChuckCAM-Prerelease"));
        let (r, p) = (folders_in(&release), folders_in(&pre));
        assert_eq!(r.machines, release.join("machines"));
        assert_eq!(p.tools, pre.join("tools"));
        // No folder of one channel sits inside the other's.
        for a in [&r.machines, &r.tools] {
            for b in [&p.machines, &p.tools] {
                assert!(!a.starts_with(b) && !b.starts_with(a), "{a:?} {b:?}");
            }
        }
        // The folder is under the platform's configuration folder, which an unset variable denies.
        assert_eq!(
            app_folder_from(platform, env(&[]), "OpenChuckCAM-Prerelease"),
            None
        );
    }
}

/// Decision 0732 item 4: a build that never names its channel keeps the release folders, so
/// nothing changes for a developer's build or for the tests.
#[test]
fn req_set_01_a_program_that_names_no_folder_uses_the_release_folder() {
    assert_eq!(openchuck_app::library::app_folder(), "OpenChuckCAM");
    assert_eq!(openchuck_app::library::APP_FOLDER, "OpenChuckCAM");
}

/// Decision 0732: the settings file and the acknowledgements file of this program are in the
/// application's folder, whose name is the release's unless the front end chose another.
#[test]
fn req_set_01_the_settings_files_are_in_the_application_folder() {
    let folder = std::path::Path::new(openchuck_app::library::app_folder());
    if let Some(settings) = openchuck_app::settings::SettingsFile::default_location() {
        assert!(settings.file().ends_with(folder.join("settings.toml")));
    }
    if let Some(acknowledgements) =
        openchuck_app::acknowledgement::Acknowledgements::default_location()
    {
        assert!(
            acknowledgements
                .file()
                .ends_with(folder.join("settings.toml"))
        );
    }
}
