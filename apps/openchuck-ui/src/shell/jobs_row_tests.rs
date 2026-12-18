// SPDX-License-Identifier: AGPL-3.0-or-later
//! A running job's row in the Jobs tab with its time left (UI-09, UI-14):
//! the estimate never pushes Cancel out of view or takes its focus.
#![allow(clippy::unwrap_used, clippy::panic)]

use std::time::{Duration, Instant};

use eframe::egui;
use openchuck_app::{Event, JobId, Progress, RUN_PROGRESS_TOTAL};

use super::dock::DockTab;
use super::frame_tests::Rig;

/// A job id far from any the application gives out.
const JOB: JobId = JobId(1 << 40);

/// A job whose label is long: "Finding the unreachable areas on the part".
fn started() -> Event {
    Event::JobStarted {
        job: JOB,
        name: "unreachable areas".into(),
    }
}

fn progress(done: u64) -> Event {
    Event::JobProgress {
        job: JOB,
        progress: Progress {
            stage: "unreachable areas".into(),
            done,
            total: Some(RUN_PROGRESS_TOTAL),
        },
    }
}

/// A job that started a minute ago and is a fifth done, so its time left
/// is shown.
fn job_with_time_left(rig: &mut Rig) {
    let t0 = Instant::now() - Duration::from_secs(60);
    rig.shell.jobs.update_at([started()], t0);
    for s in 1..=59 {
        rig.shell.jobs.update_at(
            [progress(RUN_PROGRESS_TOTAL / 5 * s / 59)],
            t0 + Duration::from_secs(s),
        );
    }
    assert!(rig.shell.jobs.time_left_text(JOB).is_some());
}

/// The visible rectangle of the text `text`, if any of it is in view.
fn visible(rig: &Rig, text: &str) -> Option<egui::Rect> {
    rig.visible_text_rects()
        .into_iter()
        .find(|(t, _)| t == text)
        .map(|(_, r)| r)
}

/// In the narrowest dock the window keeps open (the smallest full-size
/// window, both side panels at their widest), a job with a long label and
/// its time left fill more than the row; Cancel stays wholly in view.
#[test]
fn req_ui_09_cancel_stays_in_view_beside_the_time_left() {
    let mut rig = Rig::cube("jobs-row-narrow", None);
    rig.size = egui::vec2(super::frame::COMPACT_WINDOW.x, 800.0);
    rig.shell.settings.project_panel.size = openchuck_app::settings::region::PROJECT.2;
    rig.shell.settings.inspector.size = openchuck_app::settings::region::INSPECTOR.2;
    // A fresh context, so the panels take those sizes.
    rig.ctx = egui::Context::default();
    rig.shell.dock_tab = DockTab::Jobs;
    job_with_time_left(&mut rig);
    rig.frame(Vec::new());
    rig.frame(Vec::new());
    let left = rig.shell.jobs.time_left_text(JOB).unwrap();
    assert!(rig.shows(&left), "the time left is drawn");
    let label = rig
        .text_rects()
        .into_iter()
        .find(|(t, _)| t == "Cancel")
        .map(|(_, r)| r)
        .expect("Cancel is drawn");
    let shown = visible(&rig, "Cancel").expect("Cancel is in view");
    assert!(
        (shown.width() - label.width()).abs() < 0.5,
        "Cancel is cut: {shown:?} of {label:?}"
    );
}

/// The time left appearing beside a focused Cancel does not take the
/// keyboard from it, and is itself a Tab stop.
#[test]
fn req_ui_09_req_ui_14_cancel_keeps_the_keyboard_when_the_time_left_appears() {
    let mut rig = Rig::cube("jobs-row-focus", None);
    rig.shell.dock_tab = DockTab::Jobs;
    // Started just now: no time left yet.
    rig.shell
        .jobs
        .update_at([started(), progress(1)], Instant::now());
    rig.frame(Vec::new());
    assert!(rig.shell.jobs.time_left_text(JOB).is_none());
    let mut on_cancel = false;
    for _ in 0..400 {
        rig.tab(false);
        let (Some(focused), Some(cancel)) = (rig.focused(), visible(&rig, "Cancel")) else {
            continue;
        };
        if focused.rect.contains(cancel.center()) {
            on_cancel = true;
            break;
        }
    }
    assert!(on_cancel, "Tab reached Cancel");
    // The same job, a minute in and a fifth done: the time left is shown.
    rig.shell.jobs = openchuck_app::JobLog::default();
    job_with_time_left(&mut rig);
    rig.frame(Vec::new());
    rig.frame(Vec::new());
    let left = rig.shell.jobs.time_left_text(JOB).unwrap();
    assert!(rig.shows(&left), "the time left is drawn");
    let cancel_now = visible(&rig, "Cancel").expect("Cancel is in view");
    let focused = rig.focused().expect("something has the keyboard");
    assert!(
        focused.rect.contains(cancel_now.center()),
        "Cancel lost the keyboard to {focused:?}"
    );
    // The time left is still a Tab stop of its own, just before Cancel.
    rig.tab(true);
    let at = visible(&rig, &left).expect("the time left is in view");
    let focused = rig.focused().expect("something has the keyboard");
    // In a wrapped row a label's text box starts at the row's left edge,
    // so the focused widget is the one over the text's right end.
    assert!(
        focused
            .rect
            .contains(at.right_center() - egui::vec2(1.0, 0.0))
            && !focused.rect.contains(cancel_now.center()),
        "Shift Tab from Cancel went to {focused:?}, the time left at {at:?}"
    );
}
