// SPDX-License-Identifier: AGPL-3.0-or-later
//! Where the user's machine and tool libraries live by default (SET-01,
//! TL-01; OI-53; decision record 0029 item 15): `OpenChuckCAM/machines` and
//! `OpenChuckCAM/tools` in the platform's configuration folder.
//!
//! | Platform | Configuration folder |
//! | --- | --- |
//! | Linux and other Unix | `$XDG_CONFIG_HOME`, else `$HOME/.config` |
//! | Windows | `%APPDATA%` |
//! | macOS | `$HOME/Library/Application Support` |
//!
//! The rule is a few lines over the environment, written here rather than
//! taken from the `dirs` crate, whose `option-ext` dependency is MPL-2.0 and
//! outside the licence allow list (decision record 0029 item 15). A relative
//! or empty variable is ignored, as the XDG specification asks.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The folder name under the configuration folder for the release channel, and for a build
/// that names no channel. A pre-release (a nightly or a release candidate) keeps its own
/// folder, set once at start-up with [`set_app_folder`] (decision 0732).
pub const APP_FOLDER: &str = "OpenChuckCAM";

/// The folder name the front end chose, when it has.
static APP_FOLDER_NAME: OnceLock<String> = OnceLock::new();

/// Why [`set_app_folder`] refused a name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FolderNameError {
    /// The name is empty, longer than 64 characters, or holds anything but ASCII letters,
    /// digits, `-` and `_` (so it can be no path, no `..` and no hidden name).
    Invalid(String),
    /// A different name was set already; the first one stays.
    AlreadySet(String),
}

impl std::fmt::Display for FolderNameError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Invalid(name) => write!(
                f,
                "'{name}' is not a folder name for the application's files: use up to 64 letters, digits, - and _"
            ),
            Self::AlreadySet(name) => {
                write!(
                    f,
                    "the application's folder name is already set to '{name}'"
                )
            }
        }
    }
}

impl std::error::Error for FolderNameError {}

/// Whether `name` is one plain folder name: 1 to 64 ASCII letters, digits, `-` or `_`.
fn is_folder_name(name: &str) -> bool {
    (1..=64).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Sets `name` in `cell` once. Setting the same name again is fine.
fn set_in(cell: &OnceLock<String>, name: &str) -> Result<(), FolderNameError> {
    if !is_folder_name(name) {
        return Err(FolderNameError::Invalid(name.to_owned()));
    }
    let set = cell.get_or_init(|| name.to_owned());
    if set == name {
        Ok(())
    } else {
        Err(FolderNameError::AlreadySet(set.clone()))
    }
}

/// Chooses the folder name the settings, the machine and tool libraries and the acknowledgements
/// live under, for this run of the program. The front end calls it once, first thing, with the
/// name of its release channel (decision 0732); until then, and in a build that never calls it,
/// the name is [`APP_FOLDER`]. It refuses a name that is not one plain folder name.
///
/// # Errors
///
/// [`FolderNameError`] when the name is not a plain folder name or a different one was set.
pub fn set_app_folder(name: &str) -> Result<(), FolderNameError> {
    set_in(&APP_FOLDER_NAME, name)
}

/// The folder name under the configuration folder: the one [`set_app_folder`] set, else
/// [`APP_FOLDER`].
pub fn app_folder() -> &'static str {
    APP_FOLDER_NAME.get().map_or(APP_FOLDER, String::as_str)
}

/// The application's configuration folder `name` on `platform`, reading variables with `var`.
/// `None` when the variables it needs are unset, empty or relative.
pub fn app_folder_from(
    platform: Platform,
    var: impl Fn(&str) -> Option<OsString>,
    name: &str,
) -> Option<PathBuf> {
    Some(config_folder_from(platform, var)?.join(name))
}

/// The library folders inside the application's configuration folder `base`.
pub fn folders_in(base: &Path) -> LibraryFolders {
    LibraryFolders {
        machines: base.join("machines"),
        tools: base.join("tools"),
    }
}

/// The default library folders.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryFolders {
    /// Machine profile files (SET-01).
    pub machines: PathBuf,
    /// The tool library (TL-01).
    pub tools: PathBuf,
}

/// The platforms whose rules differ.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Linux and other Unix systems (the XDG rule).
    Unix,
    /// Windows.
    Windows,
    /// macOS.
    MacOs,
}

impl Platform {
    /// The platform this program was built for.
    pub const fn current() -> Self {
        if cfg!(target_os = "windows") {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Unix
        }
    }
}

/// The configuration folder on `platform`, reading variables with `var`.
/// `None` when the variables it needs are unset, empty or relative.
pub fn config_folder_from(
    platform: Platform,
    var: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let absolute = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
    match platform {
        Platform::Unix => {
            absolute("XDG_CONFIG_HOME").or_else(|| absolute("HOME").map(|h| h.join(".config")))
        }
        Platform::Windows => absolute("APPDATA"),
        Platform::MacOs => absolute("HOME").map(|h| h.join("Library").join("Application Support")),
    }
}

/// The default library folders on this machine, or `None` when the
/// configuration folder cannot be found. The folders may not exist yet.
pub fn default_folders() -> Option<LibraryFolders> {
    let base = app_folder_from(
        Platform::current(),
        |name| std::env::var_os(name),
        app_folder(),
    )?;
    Some(folders_in(&base))
}

/// Installs the default tools (TL-12; decision record 0081) into the tool
/// library folder `dir`: the ones it has not had before, never overwriting or
/// restoring a tool. A second call installs nothing.
pub fn install_default_tools(
    dir: &std::path::Path,
) -> Result<openchuck_project::tools::InstallReport, openchuck_project::ProjectError> {
    openchuck_project::tools::ToolLibrary::open(dir)?.install_defaults()
}

/// [`install_default_tools`] for the default tool library folder. `None`
/// when the configuration folder cannot be found.
pub fn install_default_tools_in_default_folder()
-> Option<Result<openchuck_project::tools::InstallReport, openchuck_project::ProjectError>> {
    Some(install_default_tools(&default_folders()?.tools))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Decision 0732: a folder name is one plain name; nothing that is a path, a parent, a hidden
    /// name or empty is taken, so a channel can never point the program outside its own folder.
    #[test]
    fn req_set_01_the_application_folder_name_is_one_plain_name() {
        for good in ["OpenChuckCAM", "OpenChuckCAM-Prerelease", "a_b-1"] {
            assert!(is_folder_name(good), "{good}");
        }
        let long = "a".repeat(65);
        for bad in [
            "",
            ".",
            "..",
            "a/b",
            "a\\b",
            ".hidden",
            "a b",
            "C:",
            "é",
            "a.b",
            long.as_str(),
        ] {
            assert!(!is_folder_name(bad), "{bad:?}");
        }
        assert!(is_folder_name(&"a".repeat(64)));
    }

    /// Decision 0732: the name is set once; the same name again is fine, another is refused,
    /// and a refused name changes nothing.
    #[test]
    fn req_set_01_the_application_folder_is_set_once() {
        let cell = OnceLock::new();
        assert_eq!(
            set_in(&cell, "../x"),
            Err(FolderNameError::Invalid("../x".to_owned()))
        );
        assert!(cell.get().is_none());
        assert_eq!(set_in(&cell, "OpenChuckCAM-Prerelease"), Ok(()));
        assert_eq!(set_in(&cell, "OpenChuckCAM-Prerelease"), Ok(()));
        assert_eq!(
            set_in(&cell, "OpenChuckCAM"),
            Err(FolderNameError::AlreadySet(
                "OpenChuckCAM-Prerelease".to_owned()
            ))
        );
        assert_eq!(
            cell.get().map(String::as_str),
            Some("OpenChuckCAM-Prerelease")
        );
        let message = FolderNameError::Invalid("x y".to_owned()).to_string();
        assert!(message.contains("'x y'"), "{message}");
        let message = FolderNameError::AlreadySet("A".to_owned()).to_string();
        assert!(message.contains("already set to 'A'"), "{message}");
    }

    /// Decision 0732: the front end's call sets the name for the run; asking for the release's own
    /// name changes nothing for the other tests of this process, and a different name afterwards is
    /// refused, so the folders cannot change mid-run.
    #[test]
    fn req_set_01_the_front_ends_call_fixes_the_name_for_the_run() {
        assert_eq!(set_app_folder(APP_FOLDER), Ok(()));
        assert_eq!(app_folder(), APP_FOLDER);
        assert_eq!(
            set_app_folder("OpenChuckCAM-Prerelease"),
            Err(FolderNameError::AlreadySet(APP_FOLDER.to_owned()))
        );
        assert_eq!(app_folder(), APP_FOLDER);
    }
}
