// SPDX-License-Identifier: AGPL-3.0-or-later
//! The texts of a project panel row never cover each other, however narrow
//! the panel is (UI-06, UI-16; specification section 6, "The name, cut with
//! an ellipsis"; issue #1318): the name gives way to the estimated time and
//! the chip, and the time gives way when next to nothing of the name would
//! be left. What a row leaves out is in its tooltip (UI-14).

#![allow(clippy::unwrap_used)]

use eframe::egui;
use openchuck_app::project::Item;
use openchuck_app::settings::region::PROJECT;

use super::frame_tests::Rig;
use super::*;

const LONG: &str = "Rough the outside of the baluster down to the tabs";

/// A generated project whose operation is called `name`, has tool number 104
/// and takes over ten hours (the machine's tool change is that slow), so its
/// time is as wide as a time gets.
fn rig(test: &str, name: &str) -> Rig {
    let mut rig = super::pending_edit_tests::generated(test);
    let app = rig.shell.app.as_mut().unwrap();
    let mut machine = app.project().machine().unwrap().clone();
    machine.tool_change_time = Some(openchuck_app::machining_time::Seconds(36_000.0));
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    let mut tool = app.project().tools()[0].clone();
    tool.controller.number = 104;
    app.execute(Command::Replace(Item::Tool(tool))).unwrap();
    let mut op = app.project().operations()[0].clone();
    op.name = name.to_owned();
    app.execute(Command::Replace(Item::Operation(op))).unwrap();
    rig.shell.generate(true);
    rig.settle();
    rig
}

/// Drags the panel's splitter until the panel is `width` wide.
fn widen(rig: &mut Rig, width: f32) {
    let edge = rig.panel_state("tree").unwrap().outer_rect.right();
    let y = 700.0;
    rig.drag(egui::pos2(edge - 2.0, y), egui::pos2(width, y));
    // Off the splitter, over nothing with a tooltip.
    rig.frame(vec![egui::Event::PointerMoved(egui::pos2(900.0, 500.0))]);
    for _ in 0..4 {
        rig.frame(Vec::new());
    }
    let got = rig.panel_state("tree").unwrap().outer_rect.width();
    assert!((got - width).abs() < 1.0, "the panel is {got} wide");
}

/// The operation's estimated time as the tree writes it (with one operation
/// it is the total as well).
fn time(rig: &mut Rig) -> String {
    let run = std::sync::Arc::clone(rig.shell.run.last().unwrap());
    openchuck_app::machining_time::time_text(rig.shell.estimate_cache.get(&run).total)
}

/// The texts painted in the project panel, with the rectangles of their
/// glyphs (a right-aligned text is not where its own position says).
fn panel_texts(rig: &Rig) -> Vec<(String, egui::Rect)> {
    let panel = rig.panel_state("tree").unwrap().outer_rect;
    rig.painted()
        .into_iter()
        .filter_map(|(text, whole, _)| Some((text?, whole)))
        .filter(|(_, r)| panel.contains(r.left_center()))
        .collect()
}

/// The texts on the operation's row, left to right.
fn operation_row(rig: &Rig) -> Vec<(String, egui::Rect)> {
    let texts = panel_texts(rig);
    let y = texts
        .iter()
        .find(|(t, _)| t == "T104")
        .expect("the tool number is drawn")
        .1
        .center()
        .y;
    let mut row: Vec<_> = texts
        .into_iter()
        .filter(|(_, r)| r.y_range().contains(y))
        .collect();
    row.sort_by(|a, b| a.1.left().total_cmp(&b.1.left()));
    row
}

fn assert_apart(rig: &Rig) {
    let panel = rig.panel_state("tree").unwrap().outer_rect;
    let texts = panel_texts(rig);
    for (i, (a, ra)) in texts.iter().enumerate() {
        assert!(ra.right() <= panel.right(), "{a:?} leaves the panel");
        for (b, rb) in &texts[i + 1..] {
            let shared = ra.intersect(*rb);
            assert!(
                shared.width() <= 0.5 || shared.height() <= 0.5,
                "{a:?} {ra:?} and {b:?} {rb:?} overlap in a panel {} wide",
                panel.width()
            );
        }
    }
}

#[test]
fn req_ui_06_req_ui_16_the_texts_of_the_tree_never_overlap_at_any_panel_width() {
    let mut rig = rig("tree-row-widths", LONG);
    for width in [PROJECT.1, 215.0, 230.0, PROJECT.0, 300.0, PROJECT.2] {
        widen(&mut rig, width);
        assert_apart(&rig);
        let row = operation_row(&rig);
        let name = row.iter().find(|(t, _)| t.contains(LONG)).unwrap();
        // Something of the name is left to read.
        assert!(name.1.width() >= 18.0, "{:?} at {width}", name.1);
        if width <= PROJECT.0 {
            assert!(rig.elided_texts().iter().any(|(t, _)| *t == name.0));
        }
    }
}

#[test]
fn req_ui_06_req_sim_08_the_times_stay_at_the_default_width_and_go_at_the_narrowest() {
    let mut rig = rig("tree-row-time", LONG);
    let text = time(&mut rig);
    assert!(text.starts_with("10:"), "{text}");
    let times = |rig: &Rig| panel_texts(rig).iter().filter(|(t, _)| *t == text).count();
    widen(&mut rig, PROJECT.0);
    assert_eq!(times(&rig), 2, "the header's total and the row's time");
    assert!(operation_row(&rig).iter().any(|(t, _)| *t == text));

    widen(&mut rig, PROJECT.1);
    assert_eq!(times(&rig), 0);
    // The tool number always stays.
    assert!(operation_row(&rig).iter().any(|(t, _)| t == "T104"));
}

/// The tooltip a row opens on keyboard focus gives what the row cut or left
/// out, and only that.
#[test]
fn req_ui_14_a_focused_row_tells_the_whole_name_and_the_time_it_left_out() {
    let mut rig = rig("tree-row-tip", LONG);
    let whole = format!("1 {LONG}");
    let id = rig.shell.app.as_ref().unwrap().project().operations()[0].id;
    // Whether the tooltip gives the name, and the time.
    let told = |rig: &mut Rig| {
        let row = rig
            .ctx
            .data(|d| d.get_temp::<egui::Id>(egui::Id::unique(("operation row focus", id))))
            .unwrap();
        rig.ctx.memory_mut(|m| m.request_focus(row));
        rig.frame(Vec::new());
        rig.frame(Vec::new());
        assert!(rig.shows("T104 · Ball end mill"), "the tool's tooltip");
        let names = rig.text_rects().iter().filter(|(t, _)| *t == whole).count();
        (names == 2, rig.shows("Estimated time 10:"))
    };
    widen(&mut rig, PROJECT.1);
    assert_eq!(told(&mut rig), (true, true));
    widen(&mut rig, PROJECT.0);
    assert_eq!(told(&mut rig), (true, false));

    // A time that no longer holds says so in words: the tooltip has no
    // italics to say it with (UI-11).
    let app = rig.shell.app.as_mut().unwrap();
    let mut machine = app.project().machine().unwrap().clone();
    machine.tool_change_time = Some(openchuck_app::machining_time::Seconds(12.0));
    app.execute(Command::SetMachine(Some(Box::new(machine))))
        .unwrap();
    rig.settle();
    widen(&mut rig, PROJECT.1);
    assert_eq!(told(&mut rig), (true, true));
    assert!(rig.shows("(out of date)"));

    let app = rig.shell.app.as_mut().unwrap();
    let mut op = app.project().operations()[0].clone();
    op.name = "Rough".to_owned();
    app.execute(Command::Replace(Item::Operation(op))).unwrap();
    rig.settle();
    widen(&mut rig, PROJECT.2);
    assert_eq!(told(&mut rig), (false, false));
}
