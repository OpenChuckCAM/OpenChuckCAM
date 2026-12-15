// SPDX-License-Identifier: AGPL-3.0-or-later
//! Neutral machine program and feed rules (GC-01, GC-04, GC-07, OP-13).
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    clippy::float_cmp,
    clippy::indexing_slicing
)]

use std::collections::BTreeMap;

use openchuck_post::{
    ConvertOptions, FeedRule, FeedWord, MoveMetrics, PostError, Step, ToolSetting,
    to_machine_program,
};
use openchuck_types::geometry::{Point3, UnitVec3};
use openchuck_types::ir::{MoveKind, PathTags, Segment, ToolPose, Toolpath, ToolpathGroup};
use openchuck_types::machine::MachineProfile;
use openchuck_types::units::{Degrees, FeedRate, Millimetres, Seconds};

fn pose(x: f64, y: f64, z: f64, a: f64) -> ToolPose {
    ToolPose {
        tip: Point3::new(x, y, z),
        axis: UnitVec3::Z,
        a: Degrees(a),
    }
}

fn seg(kind: MoveKind, end: ToolPose, duration: f64) -> Segment {
    let fed = kind.is_fed();
    Segment {
        kind,
        end,
        contact_feed: fed.then_some(FeedRate(300.0)),
        duration: Seconds(duration),
        contact_length: Millimetres(0.0),
    }
}

fn path(segments: Vec<Segment>) -> Toolpath {
    Toolpath {
        groups: vec![ToolpathGroup {
            rotary_reset_after: Vec::new(),
            tags: PathTags {
                operation: "op1".into(),
                setup: "s1".into(),
                tool: "t1".into(),
            },
            start: pose(0.0, 0.0, 30.0, 0.0),
            segments,
        }],
    }
}

fn options(rule: FeedRule) -> ConvertOptions<MachineProfile> {
    let mut tools = BTreeMap::new();
    tools.insert(
        "t1".to_string(),
        ToolSetting {
            number: 3,
            name: "4 mm ball".into(),
            spindle_rpm: 10000.0,
        },
    );
    ConvertOptions {
        short_blocks: Default::default(),
        feed_decimals: None,
        a_range: openchuck_types::machine::ARange::Continuous,
        safe_z: 30.0,
        frame: MachineProfile::example_x_rotary(),
        feed_rule: rule,
        max_feed: None,
        tools,
        decimals: None,
        operation_names: BTreeMap::new(),
        operation_spindle: BTreeMap::new(),
        combine_rotary_runs: false,
        timing: Default::default(),
    }
}

fn metrics(length: f64, delta_a: f64, end_radius: f64, duration: f64) -> MoveMetrics {
    MoveMetrics {
        length,
        delta_a,
        end_radius,
        contact_feed: 300.0,
        duration,
    }
}

fn per_minute(word: Option<FeedWord>) -> f64 {
    match word {
        Some(FeedWord::PerMinute(f)) => f,
        other => panic!("expected a per-minute feed, got {other:?}"),
    }
}

#[test]
fn req_gc_04_req_op_13_linuxcnc_rule_uses_xyz_length_or_a_travel() {
    // 10 mm in 2 s is 300 mm/min; an A-only move of 90 degrees in 3 s is 1800 deg/min.
    let f = per_minute(FeedRule::Linuxcnc.feed(&metrics(10.0, 45.0, 10.0, 2.0)));
    assert!((f - 300.0).abs() < 1e-9);
    let f = per_minute(FeedRule::Linuxcnc.feed(&metrics(0.0, 90.0, 10.0, 3.0)));
    assert!((f - 1800.0).abs() < 1e-9);
}

#[test]
fn req_gc_04_req_op_13_makera_rule_matches_the_firmware_formula() {
    // r = 10: P = 2 pi 10 + 30 = 92.83. Mixed, 10 mm and 90 degrees: max(10, 90 P / 360 = 23.2) = 23.2 mm.
    let p = 2.0 * std::f64::consts::PI * 10.0 + 30.0;
    let f = per_minute(FeedRule::Makera.feed(&metrics(10.0, 90.0, 10.0, 2.0)));
    assert!((f - 90.0 * p / 360.0 * 30.0).abs() < 1e-9, "{f}");
    // When the length is longer it wins.
    let f = per_minute(FeedRule::Makera.feed(&metrics(50.0, 90.0, 10.0, 2.0)));
    assert!((f - 1500.0).abs() < 1e-9);
    // A-only: dA * min(P, 360) / 360. A large radius caps P at 360.
    let f = per_minute(FeedRule::Makera.feed(&metrics(0.0, 90.0, 100.0, 3.0)));
    assert!((f - 90.0 * 20.0).abs() < 1e-9, "{f}");
}

#[test]
fn req_gc_04_inverse_time_and_contact_rules() {
    assert_eq!(
        FeedRule::InverseTime.feed(&metrics(10.0, 0.0, 10.0, 2.0)),
        Some(FeedWord::InverseTime(30.0))
    );
    assert_eq!(
        FeedRule::Contact.feed(&metrics(10.0, 0.0, 10.0, 2.0)),
        Some(FeedWord::PerMinute(300.0))
    );
    for rule in [
        FeedRule::Linuxcnc,
        FeedRule::Makera,
        FeedRule::InverseTime,
        FeedRule::Contact,
    ] {
        assert_eq!(FeedRule::parse(rule.name()), Some(rule));
        assert_eq!(
            rule.feed(&metrics(0.0, 0.0, 10.0, 1.0)),
            None,
            "no motion has no feed"
        );
    }
    assert_eq!(FeedRule::parse("g94"), None);
}

#[test]
fn req_gc_01_converts_moves_to_work_frame_positions_with_a() {
    let toolpath = path(vec![
        seg(MoveKind::Plunge, pose(5.0, 0.0, 12.0, 0.0), 1.0),
        seg(MoveKind::Cutting, pose(15.0, 0.0, 12.0, 0.0), 2.0),
    ]);
    let program = to_machine_program(&toolpath, &options(FeedRule::Linuxcnc)).unwrap();
    assert!(matches!(program.steps[0], Step::Comment { .. }));
    assert!(matches!(
        program.steps[1],
        Step::ToolChange { number: 3, .. }
    ));
    assert!(matches!(program.steps[2], Step::SpindleOn { rpm } if (rpm - 10000.0).abs() < 1e-9));
    let Step::Feed {
        kind: MoveKind::Cutting,
        feed,
        target,
    } = &program.steps[5]
    else {
        panic!("{:?}", program.steps);
    };
    assert_eq!(*feed, FeedWord::PerMinute(300.0));
    assert!((target.a).abs() < 1e-12);
}

#[test]
fn req_gc_01_req_op_15_a_physical_whole_turn_rapid_stays_motion() {
    let toolpath = path(vec![
        seg(MoveKind::Rapid, pose(0.0, 0.0, 30.0, 720.0), 0.5),
        seg(MoveKind::Rapid, pose(0.0, 0.0, 30.0, 740.0), 0.5),
    ]);
    let program = to_machine_program(&toolpath, &options(FeedRule::Linuxcnc)).unwrap();
    let physical = program
        .steps
        .iter()
        .filter(|s| matches!(s, Step::Rapid { target } if target.a == 720.0))
        .count();
    assert_eq!(physical, 1, "{:?}", program.steps);
    // A 20 degree turn is a real rapid.
    assert!(
        matches!(program.steps.last(), Some(Step::Rapid { target }) if (target.a - 740.0).abs() < 1e-12)
    );
}

#[test]
fn req_nfr_07_bad_input_is_refused_with_a_message() {
    let toolpath = path(vec![seg(MoveKind::Cutting, pose(5.0, 0.0, 12.0, 0.0), 1.0)]);
    let mut o = options(FeedRule::Linuxcnc);
    o.tools.clear();
    let e = to_machine_program(&toolpath, &o).unwrap_err();
    assert!(matches!(e, PostError::UnknownTool { .. }), "{e}");
    assert!(e.to_string().contains("t1"));

    let mut o = options(FeedRule::Linuxcnc);
    o.max_feed = Some(0.0);
    assert!(to_machine_program(&toolpath, &o).is_err());

    let zero = path(vec![seg(MoveKind::Cutting, pose(5.0, 0.0, 12.0, 0.0), 0.0)]);
    let e = to_machine_program(&zero, &options(FeedRule::Linuxcnc)).unwrap_err();
    assert!(e.to_string().contains("no duration"), "{e}");
}

#[test]
fn req_gc_04_max_feed_lowers_and_counts() {
    let toolpath = path(vec![seg(
        MoveKind::Cutting,
        pose(10.0, 0.0, 30.0, 0.0),
        1.0,
    )]);
    let mut o = options(FeedRule::Linuxcnc);
    o.max_feed = Some(400.0);
    let program = to_machine_program(&toolpath, &o).unwrap();
    assert_eq!(program.clamped_feeds, 1);
    assert!(
        matches!(program.steps.last(), Some(Step::Feed { feed: FeedWord::PerMinute(f), .. }) if (*f - 400.0).abs() < 1e-12)
    );
}

#[test]
fn req_gc_07_converting_twice_gives_the_same_program() {
    let toolpath = path(vec![
        seg(MoveKind::Cutting, pose(10.0, 3.0, 12.0, 33.0), 1.0),
        seg(MoveKind::Cutting, pose(12.0, 3.5, 12.0, 80.0), 1.0),
    ]);
    let a = to_machine_program(&toolpath, &options(FeedRule::Makera)).unwrap();
    let b = to_machine_program(&toolpath, &options(FeedRule::Makera)).unwrap();
    assert_eq!(a, b);
}

#[test]
fn req_gc_14_an_operation_spindle_speed_overrides_the_tools() {
    let toolpath = path(vec![seg(
        MoveKind::Cutting,
        pose(15.0, 0.0, 12.0, 0.0),
        2.0,
    )]);
    let mut o = options(FeedRule::Linuxcnc);
    o.operation_spindle.insert("op1".into(), 7500.0);
    let program = to_machine_program(&toolpath, &o).unwrap();
    assert!(matches!(program.steps[2], Step::SpindleOn { rpm } if (rpm - 7500.0).abs() < 1e-9));
    // Another operation's entry does not apply.
    let mut o = options(FeedRule::Linuxcnc);
    o.operation_spindle.insert("other".into(), 7500.0);
    let program = to_machine_program(&toolpath, &o).unwrap();
    assert!(matches!(program.steps[2], Step::SpindleOn { rpm } if (rpm - 10000.0).abs() < 1e-9));
    // A bad override is a clear error, never a spindle command.
    let mut o = options(FeedRule::Linuxcnc);
    o.operation_spindle.insert("op1".into(), 0.0);
    let err = to_machine_program(&toolpath, &o).unwrap_err().to_string();
    assert!(err.contains("op1") && err.contains("spindle"), "{err}");
}

#[test]
fn req_gc_09_req_gc_10_written_rotary_pose_respects_the_linear_rounding_budget() {
    // The original #324 model pose, independently transformed from its reported
    // machine coordinates. At written A the correct rounded Y is -0.017.
    let original = pose(
        21.558251369535647,
        38.606261929758226,
        -23.12048468371006,
        120.93751838129586,
    );
    let mut toolpath = path(vec![]);
    toolpath.groups[0].start = original;
    let mut opts = options(FeedRule::Makera);
    opts.frame.rotary_origin = Point3::ORIGIN;
    opts.decimals = Some((3, 3));
    let program = to_machine_program(&toolpath, &opts).unwrap();
    let target = program
        .steps
        .iter()
        .find_map(|step| {
            if let Step::Rapid { target } = step {
                Some(target)
            } else {
                None
            }
        })
        .unwrap();
    let (s, c) = target.a.to_radians().sin_cos();
    let actual = Point3::new(
        target.x,
        c * target.y + s * target.z,
        -s * target.y + c * target.z,
    );
    assert!(actual.distance(original.tip) <= 3.0_f64.sqrt() * 0.0005 + 1e-9);
    assert!((target.a - original.a.0).abs() <= 0.0005 + 1e-9);
}

#[test]
fn req_gc_01_req_gc_04_req_op_15_standalone_hosts_declare_local_clear_pass_boundaries_without_new_motion()
 {
    let mut marked = path(vec![
        seg(MoveKind::Cutting, pose(5.0, 0.0, 12.0, 720.0), 2.0),
        seg(MoveKind::Linking, pose(5.0, 0.0, 15.0, 720.0), 1.0),
        seg(MoveKind::Cutting, pose(10.0, 0.0, 12.0, 1440.0), 2.0),
    ]);
    // The host certifies an existing local-stock clear retract, below the
    // global safe Z. Neither arbitrary retracts nor final cuts imply resets.
    marked.groups[0].rotary_reset_after = vec![1];
    let mut unmarked = marked.clone();
    unmarked.groups[0].rotary_reset_after.clear();
    let mut config = options(FeedRule::Makera);
    config.frame.rotary_origin = Point3::ORIGIN;
    let before = to_machine_program(&unmarked, &config).unwrap();
    let after = to_machine_program(&marked, &config).unwrap();
    assert_eq!(
        after
            .steps
            .iter()
            .filter(|s| matches!(s,Step::RotaryBoundary {at} if at.a==720.0 && at.z==15.0))
            .count(),
        1
    );
    let physical: Vec<_> = after
        .steps
        .into_iter()
        .filter(|s| !matches!(s, Step::RotaryBoundary { .. }))
        .collect();
    assert_eq!(
        physical, before.steps,
        "explicit reset actions must add no physical positioning or feed change"
    );
    let mut limited = config;
    limited.a_range = openchuck_types::machine::ARange::Limited {
        min: Degrees(-2000.0),
        max: Degrees(2000.0),
    };
    assert_eq!(
        to_machine_program(&marked, &limited).unwrap().steps,
        before.steps,
        "a counter reset must not conceal limited physical travel"
    );
}

/// The feed word written for the one fed move of `toolpath`, as the program
/// holds it, with F written to one decimal and positions to three.
fn written_feed_of(toolpath: &Toolpath, rule: FeedRule) -> FeedWord {
    let mut o = options(rule);
    o.feed_decimals = Some(1);
    o.decimals = Some((3, 3));
    let program = to_machine_program(toolpath, &o).unwrap();
    let feeds: Vec<FeedWord> = program
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Feed { feed, .. } => Some(*feed),
            _ => None,
        })
        .collect();
    assert_eq!(feeds.len(), 1, "{feeds:?}");
    feeds[0]
}

/// Issue #998: a fed move's F word must not be rounded up, or the written
/// block is faster than the time the path gave it, and an axis the path
/// held to its limit (A, on a move whose X change is tiny) goes over it.
/// 0.031 mm in 0.1667 s is F11.158; written to four significant figures it
/// is F11.15, not the nearer F11.16 (the old F11.2, to three figures, was
/// 0.36 % faster than the path's time).
#[test]
fn req_gc_04_req_gc_08_a_feed_word_is_never_rounded_up() {
    let toolpath = path(vec![seg(
        MoveKind::Cutting,
        pose(0.031, 0.0, 30.0, 0.0),
        0.1667,
    )]);
    let FeedWord::PerMinute(f) = written_feed_of(&toolpath, FeedRule::Linuxcnc) else {
        panic!("expected a per-minute feed");
    };
    assert_eq!(openchuck_post::feed_str(f, 1), "11.15", "{f}");
    assert!(60.0 * 0.031 / f >= 0.1667, "{f}");
    // Inverse time: 60 / 4.8167 s is F12.45666; written as F12.45, not F12.46.
    let toolpath = path(vec![seg(
        MoveKind::Cutting,
        pose(10.0, 0.0, 30.0, 0.0),
        4.8167,
    )]);
    let FeedWord::InverseTime(f) = written_feed_of(&toolpath, FeedRule::InverseTime) else {
        panic!("expected an inverse-time feed");
    };
    assert_eq!(openchuck_post::feed_str(f, 1), "12.45", "{f}");
}

/// A feed that is already a written value stays as it is: 10 mm in 2 s is
/// F300 exactly, and float noise in working it out does not lower it by a
/// unit (GC-07: the same words as before for such moves).
#[test]
fn req_gc_04_req_gc_07_a_feed_already_on_a_written_value_is_kept() {
    for (length, seconds, text) in [
        (10.0, 2.0, "300.0"),
        (0.1, 0.006, "1000.0"),
        (7.0, 0.42, "1000.0"),
    ] {
        let toolpath = path(vec![seg(
            MoveKind::Cutting,
            pose(length, 0.0, 30.0, 0.0),
            seconds,
        )]);
        let FeedWord::PerMinute(f) = written_feed_of(&toolpath, FeedRule::Linuxcnc) else {
            panic!("expected a per-minute feed");
        };
        assert_eq!(
            openchuck_post::feed_str(f, 1),
            text,
            "{length} mm in {seconds} s: {f}"
        );
    }
}

/// Over a sweep of move times, the written F is never above the exact one
/// (beyond float noise), at most one unit of its last decimal below it, and
/// so at most 0.1 % below it (four significant figures).
#[test]
fn req_gc_04_req_gc_08_written_feeds_are_at_most_one_unit_lower() {
    for i in 1..400 {
        let seconds = 0.05 + f64::from(i) * 0.0137;
        let length = 0.031 * f64::from(1 + i % 7);
        let toolpath = path(vec![seg(
            MoveKind::Cutting,
            pose(length, 0.0, 30.0, 0.0),
            seconds,
        )]);
        let exact = 60.0 * length / seconds;
        let FeedWord::PerMinute(f) = written_feed_of(&toolpath, FeedRule::Linuxcnc) else {
            panic!("expected a per-minute feed");
        };
        let text = openchuck_post::feed_str(f, 1);
        let written: f64 = text.parse().unwrap();
        let places = text.split_once('.').map_or(0, |(_, d)| d.len());
        let unit = 10f64.powi(-i32::try_from(places).unwrap());
        assert!(
            written <= exact * (1.0 + 1e-10),
            "{length} mm in {seconds} s: {text} > {exact}"
        );
        assert!(
            written > exact - unit - 1e-9,
            "{length} mm in {seconds} s: {text} vs {exact}"
        );
        assert!(
            written >= exact * (1.0 - 0.001),
            "{length} mm in {seconds} s: {text} is more than 0.1 % below {exact}"
        );
    }
}

/// A feed too small to write even with the extra decimals a small F gets
/// (0.001 mm in 10^9 s is F6e-11) is refused with a clear message, not
/// written as F0 (NFR-07).
#[test]
fn req_nfr_07_a_feed_too_small_to_write_is_refused() {
    let toolpath = path(vec![seg(
        MoveKind::Cutting,
        pose(0.001, 0.0, 30.0, 0.0),
        1e9,
    )]);
    let mut o = options(FeedRule::Linuxcnc);
    o.feed_decimals = Some(1);
    let e = to_machine_program(&toolpath, &o).unwrap_err();
    assert!(e.to_string().contains("too small to write"), "{e}");
}

/// The comment texts of a program, in order.
fn comments(program: &openchuck_post::MachineProgram) -> Vec<String> {
    program
        .steps
        .iter()
        .filter_map(|s| match s {
            Step::Comment { text } => Some(text.clone()),
            _ => None,
        })
        .collect()
}

/// GC-06, SIM-08: each operation's comment gives its estimated time. By
/// hand: the first group turns A 90 degrees in 3 s (30 deg/s) at 60 deg/s²,
/// which loses 0.25 s starting and 0.25 s stopping, and starts with a tool
/// change of 20 s: 3 + 0.5 + 20 = 23.5, written as 24 s. The second group,
/// with the same tool, moves only in X for 4 s: 4 s, no tool change. With no
/// timing values the comments give the moves alone, 3 s and 4 s.
#[test]
fn req_gc_06_req_sim_08_the_operation_comment_gives_the_estimated_time() {
    let mut toolpath = path(vec![seg(
        MoveKind::Cutting,
        pose(0.0, 0.0, 30.0, 90.0),
        3.0,
    )]);
    let mut second = toolpath.groups[0].clone();
    second.tags.operation = "op2".into();
    second.start = pose(0.0, 0.0, 30.0, 90.0);
    second.segments = vec![seg(MoveKind::Cutting, pose(10.0, 0.0, 30.0, 90.0), 4.0)];
    toolpath.groups.push(second);

    let plain = to_machine_program(&toolpath, &options(FeedRule::Linuxcnc)).unwrap();
    let texts = comments(&plain);
    assert!(texts[0].ends_with(", about 3 s"), "{texts:?}");
    assert!(texts[1].ends_with(", about 4 s"), "{texts:?}");

    let mut timed = options(FeedRule::Linuxcnc);
    timed.timing = openchuck_types::timing::TimeLimits {
        rotary_acceleration: Some(openchuck_types::units::RotaryAcceleration(60.0)),
        tool_change: Some(Seconds(20.0)),
    };
    let estimated = to_machine_program(&toolpath, &timed).unwrap();
    let texts = comments(&estimated);
    assert!(texts[0].ends_with(", about 24 s"), "{texts:?}");
    assert!(texts[1].ends_with(", about 4 s"), "{texts:?}");
    // The estimate is written in a comment only: every move is the same.
    let moves = |p: &openchuck_post::MachineProgram| {
        p.steps
            .iter()
            .filter(|s| !matches!(s, Step::Comment { .. }))
            .cloned()
            .collect::<Vec<_>>()
    };
    assert_eq!(moves(&plain), moves(&estimated));
}
