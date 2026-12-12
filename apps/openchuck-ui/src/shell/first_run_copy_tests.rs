// SPDX-License-Identifier: AGPL-3.0-or-later
//! The first run of the pre-release channel (decision record 0732 item 6, the owner's Q11 A): the
//! question, its two answers and what each leaves behind.

#![allow(clippy::unwrap_used)]

use eframe::egui::{Event, Modifiers, PointerButton};
use openchuck_app::first_run_copy::ANSWER_FILE;

use super::frame_tests::Rig;
use super::*;

/// A scratch folder holding a release's and a pre-release's application folders; the release has
/// a tool and a settings file.
fn folders(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = std::env::temp_dir().join(format!("oc-first-run-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let release = root.join("OpenChuckCAM");
    let own = root.join("OpenChuckCAM-Prerelease");
    std::fs::create_dir_all(release.join("tools")).unwrap();
    std::fs::write(release.join("tools/t1.toml"), "a tool\n").unwrap();
    std::fs::write(release.join("settings.toml"), "[interface]\n").unwrap();
    (root, release, own)
}

fn rig() -> Rig {
    let mut rig = Rig::new(Shell::with_settings(false, None, None), Vec::new());
    rig.settle();
    rig
}

/// Clicks the button painted with exactly `label`.
fn click(rig: &mut Rig, label: &str) {
    for _ in 0..3 {
        rig.frame(Vec::new());
    }
    let at = rig
        .text_rects()
        .iter()
        .rev()
        .find(|(t, _)| t == label)
        .map(|(_, r)| r.center())
        .unwrap_or_else(|| panic!("{label} is painted"));
    rig.frame(vec![Event::PointerMoved(at)]);
    let button = |pressed| Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    };
    rig.frame(vec![button(true)]);
    rig.frame(vec![button(false)]);
    rig.frame(Vec::new());
}

/// The question opens when the pre-release's folders are empty and the release's hold files.
#[test]
fn req_set_01_the_pre_release_asks_once_on_its_first_run() {
    let (root, release, own) = folders("asks");
    let mut rig = rig();
    rig.shell.offer_first_run_copy(&release, &own);
    assert!(matches!(
        rig.shell.dialog,
        Some(Dialog::FirstRunCopy { result: None, .. })
    ));
    for _ in 0..3 {
        rig.frame(Vec::new());
    }
    let shown: Vec<String> = rig.text_rects().into_iter().map(|(t, _)| t).collect();
    for text in [
        "Copy your machine profiles and tool library from OpenChuckCAM?",
        "Copy",
        "Start empty",
    ] {
        assert!(shown.iter().any(|t| t == text), "{text} in {shown:?}");
    }
    let _ = std::fs::remove_dir_all(root);
}

/// A release channel, or a first run with nothing to copy, never asks; nor while another dialog
/// is open.
#[test]
fn req_set_01_the_question_is_not_asked_when_there_is_nothing_to_ask() {
    let (root, release, own) = folders("never");
    let mut rig = rig();
    // The release's own folder is not offered itself.
    rig.shell.offer_first_run_copy(&release, &release);
    assert!(rig.shell.dialog.is_none());
    // Another dialog stays.
    rig.shell.dialog = Some(Dialog::Keys);
    rig.shell.offer_first_run_copy(&release, &own);
    assert_eq!(rig.shell.dialog, Some(Dialog::Keys));
    // A release with no tools and no machines has nothing to copy.
    rig.shell.dialog = None;
    std::fs::remove_dir_all(release.join("tools")).unwrap();
    rig.shell.offer_first_run_copy(&release, &own);
    assert!(rig.shell.dialog.is_none());
    let _ = std::fs::remove_dir_all(root);
}

/// **Copy** copies the tool library, not the settings, tells the user what it did, and the
/// question does not come again.
#[test]
fn req_set_01_copy_copies_the_library_says_so_and_is_not_asked_again() {
    let (root, release, own) = folders("copy");
    let mut rig = rig();
    rig.shell.offer_first_run_copy(&release, &own);
    click(&mut rig, "Copy");
    assert_eq!(
        std::fs::read_to_string(own.join("tools/t1.toml")).unwrap(),
        "a tool\n"
    );
    assert!(!own.join("settings.toml").exists());
    let Some(Dialog::FirstRunCopy {
        result: Some(text), ..
    }) = &rig.shell.dialog
    else {
        panic!("the result is shown: {:?}", rig.shell.dialog);
    };
    assert!(
        text.starts_with("Copied 0 machine profiles and 1 tool library file"),
        "{text}"
    );
    click(&mut rig, "Close");
    assert!(rig.shell.dialog.is_none());
    rig.shell.offer_first_run_copy(&release, &own);
    assert!(rig.shell.dialog.is_none(), "not asked again");
    assert_eq!(
        std::fs::read_to_string(release.join("tools/t1.toml")).unwrap(),
        "a tool\n"
    );
    let _ = std::fs::remove_dir_all(root);
}

/// **Start empty** copies nothing and keeps the answer, so the question does not come again.
#[test]
fn req_set_01_start_empty_copies_nothing_and_is_not_asked_again() {
    let (root, release, own) = folders("empty");
    let mut rig = rig();
    rig.shell.offer_first_run_copy(&release, &own);
    click(&mut rig, "Start empty");
    assert!(rig.shell.dialog.is_none());
    // Nothing of the release's is copied; the default tools (TL-12) were left out of start-up
    // while the question was pending and install now.
    assert!(!own.join("tools/t1.toml").exists());
    assert!(
        std::fs::read_dir(own.join("tools"))
            .unwrap()
            .next()
            .is_some(),
        "the default tools install after the answer"
    );
    assert!(own.join(ANSWER_FILE).is_file());
    rig.shell.offer_first_run_copy(&release, &own);
    assert!(rig.shell.dialog.is_none(), "not asked again");
    let _ = std::fs::remove_dir_all(root);
}

/// A copy that fails says so, writes no answer, and the question comes again at the next start.
#[test]
fn req_set_01_req_nfr_07_a_failed_copy_is_said_and_asked_again() {
    let (root, release, own) = folders("fail");
    std::fs::create_dir_all(&own).unwrap();
    // A file where the pre-release's `tools` folder should be: not empty of files, so the offer
    // is made directly.
    let mut rig = rig();
    rig.shell.dialog = Some(Dialog::FirstRunCopy {
        release: release.clone(),
        own: own.clone(),
        result: None,
    });
    std::fs::write(own.join("tools"), "a file\n").unwrap();
    click(&mut rig, "Copy");
    let Some(Dialog::FirstRunCopy {
        result: Some(text), ..
    }) = &rig.shell.dialog
    else {
        panic!("the result is shown: {:?}", rig.shell.dialog);
    };
    assert!(text.contains("could not be copied"), "{text}");
    assert!(text.contains("asked again"), "{text}");
    assert!(!own.join(ANSWER_FILE).exists());
    let _ = std::fs::remove_dir_all(root);
}

/// **Start empty** whose answer cannot be kept says so and installs nothing, so the question
/// comes again as the dialog promises.
#[test]
fn req_set_01_req_nfr_07_start_empty_says_when_the_answer_cannot_be_kept() {
    let (root, release, own) = folders("empty-fail");
    let mut rig = rig();
    rig.shell.offer_first_run_copy(&release, &own);
    // A folder where the answer file goes.
    std::fs::create_dir_all(own.join(ANSWER_FILE)).unwrap();
    click(&mut rig, "Start empty");
    let Some(Dialog::FirstRunCopy {
        result: Some(text), ..
    }) = &rig.shell.dialog
    else {
        panic!("the problem is shown: {:?}", rig.shell.dialog);
    };
    assert!(text.contains("could not be kept"), "{text}");
    assert!(text.contains("asked again"), "{text}");
    assert!(
        !own.join("tools").exists(),
        "no default tools were installed"
    );
    let _ = std::fs::remove_dir_all(root);
}

/// A failure installing the default tools after **Start empty** is shown, and a pre-release
/// tools folder that is a link is not written through into the release's (decision 0732).
#[cfg(unix)]
#[test]
fn req_set_01_req_tl_12_start_empty_shows_a_default_tools_failure_and_writes_through_no_link() {
    let (root, release, own) = folders("empty-link");
    std::fs::create_dir_all(&own).unwrap();
    std::os::unix::fs::symlink(release.join("tools"), own.join("tools")).unwrap();
    let before = std::fs::read_dir(release.join("tools")).unwrap().count();
    let mut rig = rig();
    rig.shell.dialog = Some(Dialog::FirstRunCopy {
        release: release.clone(),
        own: own.clone(),
        result: None,
    });
    click(&mut rig, "Start empty");
    let Some(Dialog::FirstRunCopy {
        result: Some(text), ..
    }) = &rig.shell.dialog
    else {
        panic!("the problem is shown: {:?}", rig.shell.dialog);
    };
    assert!(
        text.contains("default tools could not be installed"),
        "{text}"
    );
    assert_eq!(
        std::fs::read_dir(release.join("tools")).unwrap().count(),
        before
    );
    let _ = std::fs::remove_dir_all(root);
}

/// After **Copy**, a default tools failure is added to the report.
#[cfg(unix)]
#[test]
fn req_set_01_copy_adds_a_default_tools_failure_to_its_report() {
    let (root, release, own) = folders("copy-tools-fail");
    std::fs::create_dir_all(&own).unwrap();
    // A pre-release with a machines link only; tools are copied, then the default tools fail
    // because the tools folder is replaced by a link after the copy is made.
    std::fs::create_dir_all(own.join("tools")).unwrap();
    std::fs::write(own.join("tools/mine.toml"), "x\n").unwrap();
    let text = Shell::install_default_tools_after_answer(&own);
    assert!(text.is_none(), "{text:?}");
    std::fs::remove_dir_all(own.join("tools")).unwrap();
    std::os::unix::fs::symlink(release.join("tools"), own.join("tools")).unwrap();
    let text = Shell::install_default_tools_after_answer(&own).unwrap();
    assert!(text.contains("could not be installed"), "{text}");
    let _ = std::fs::remove_dir_all(root);
}
