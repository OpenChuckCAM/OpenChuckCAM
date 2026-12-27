// SPDX-License-Identifier: AGPL-3.0-or-later
//! The order of an operation's passes (OP-14, OP-15, SIM-08; issue #469;
//! decision record 0520).
//!
//! A strategy that cuts extra passes after its main ones (the turns at faces
//! across the rotary axis, decision record 0297, and the contours on surfaces
//! hidden from the drive, decision record 0368) gives them here as groups.
//! With [`BY_REGION`] each group is cut beside the main passes of its own
//! region along X, instead of after all of them, so the tool does not go
//! back along the part for them; with [`AFTER_MAIN`] they are cut after the
//! main passes, as before.
//!
//! Where the operation links its passes low, an extra pass is first cut from
//! within a main pass ([`join`], decision record 0775, issue #1167): the tool
//! leaves the main pass as it comes by, cuts the extra pass and goes on, with
//! no lift. The passes that cannot be reached so are then placed as below.
//!
//! What may not change is fixed by the strategy, not here: the main passes
//! keep their order, direction and way round, and every move of them is
//! still cut, a few of them twice. A turn keeps its way round (OP-15) and may
//! start elsewhere on itself; a contour on a hidden surface, which has no
//! direction of its own, may be cut from its other end. A group that is not
//! joined moves as one, so a turn split into pieces stays together, and never
//! goes before the first main pass. Every link is still made and checked by
//! the shared assembly (OP-14, SET-09).
//!
//! A group goes where the links it changes travel least along X, A the short
//! way round deciding a tie (the assembly fits each pass by whole turns to
//! the one before). The number of links does not change, so neither does the
//! time to leave, retract and enter: only the travel between passes does.
//! The new order is kept only when its links travel less along X in all, and
//! take no more than one hundredth of the operation's estimated time longer
//! than before (the owner's choice, decision record 0520; SIM-08): the
//! links' travel from the machine's rapid rates along X and in A, moving
//! together, and the estimate from the cutting at the programmed feed plus
//! each link out to the clearance radius and back. Otherwise the order is
//! as before.
//!
//! Deterministic (GC-07, NFR-06): the groups are placed one after another
//! in the order given, and a tie goes to the earliest place.

use std::sync::OnceLock;

use openchuck_types::machine::MaxFeeds;

use crate::assemble::LinkTest;
use crate::notice::{Notice, topic};
use crate::params::Joins;
use crate::params::{ParameterKind, ParameterSpec};
use crate::rotary::RotaryMapping;
use crate::strategy::{CutPoint, Pass, StrategyInput};

/// The parameter's name.
pub const PARAMETER: &str = "pass_order";
/// The extra passes are cut after the main ones, as before the option: the
/// default, so an operation saved without the parameter is unchanged.
pub const AFTER_MAIN: &str = "after_main";
/// Each extra pass is cut beside the main passes of its region, where that
/// saves time. A new operation is given this (decision record 0520).
pub const BY_REGION: &str = "by_region";

/// The parameter, for the strategies that have extra passes.
pub fn spec() -> ParameterSpec {
    ParameterSpec {
        name: PARAMETER.to_owned(),
        label: "Pass order".to_owned(),
        description: "By region: the turns at faces across the axis and the passes on hidden \
                      surfaces are cut beside the passes of their region, where that saves \
                      time between passes. With Links between passes set to stay low, they \
                      are cut from within the main passes wherever the tool can stay down, \
                      which it never does with Tangent arc entry. \
                      After main passes: they are cut after all the main passes, as before. \
                      The same surface is cut either way."
            .to_owned(),
        kind: ParameterKind::Choice {
            options: vec![BY_REGION.to_owned(), AFTER_MAIN.to_owned()],
            default: AFTER_MAIN.to_owned(),
        },
    }
}

/// The machine's rapid rates and the clearance radius, for the cost of a
/// link.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rates {
    /// Along X, mm per minute.
    x: f64,
    /// In A, degrees per minute.
    a: f64,
    /// Towards and away from the axis (the machine's Z), mm per minute.
    z: f64,
    /// The fastest A may turn while cutting, degrees per minute.
    turning: f64,
    /// The radius links retract to, mm (SET-06).
    clearance: f64,
}

impl Rates {
    /// The rapid rates of `feeds`. A rate that is not positive and finite
    /// counts as so slow that any move along that axis costs the most
    /// (NFR-07): the order then avoids it, and never divides by zero.
    pub(crate) fn of(feeds: &MaxFeeds, clearance: f64) -> Self {
        let rate = |r: f64| {
            if r.is_finite() && r > 0.0 {
                r
            } else {
                f64::MIN_POSITIVE
            }
        };
        Self {
            x: rate(feeds.rapid_linear.0),
            a: rate(feeds.rapid_rotary.0),
            z: rate(feeds.rapid_z.0),
            turning: rate(feeds.rotary.0),
            clearance: if clearance.is_finite() {
                clearance
            } else {
                0.0
            },
        }
    }

    /// Minutes for a link from `p` to `q`.
    fn link(self, p: End, q: End) -> f64 {
        let turn = (q.a - p.a).rem_euclid(360.0);
        let turn = turn.min(360.0 - turn);
        ((q.x - p.x).abs() / self.x).max(turn / self.a)
    }
}

/// Where a pass starts or ends: its tip's X, its A and its distance from
/// the rotary axis.
#[derive(Debug, Clone, Copy, PartialEq)]
struct End {
    x: f64,
    a: f64,
    r: f64,
}

/// The first and last of a run of passes that have points.
fn ends(passes: &[Pass]) -> Option<(End, End)> {
    let first = passes.iter().find_map(|p| p.points.first())?;
    let last = passes.iter().rev().find_map(|p| p.points.last())?;
    let end = |c: &crate::strategy::CutPoint| End {
        x: c.tip.x,
        a: c.a.0,
        r: c.tip.y.hypot(c.tip.z),
    };
    Some((end(first), end(last)))
}

/// Millimetres along X that count as much as one degree of A when two
/// places travel the same along X: a tie-break only.
const TIE: f64 = 1e-4;

/// How much longer the links may take in all, as a share of the cutting
/// time (the owner's choice: one per cent, decision record 0520).
const ALLOWANCE: f64 = 0.01;

impl End {
    /// The travel along X from `self` to `q`, with A as the tie-break.
    fn travel(self, q: End) -> f64 {
        let turn = (q.a - self.a).rem_euclid(360.0);
        (q.x - self.x).abs() + TIE * turn.min(360.0 - turn)
    }
}

/// The sum of `cost` over the links between consecutive blocks.
fn total(blocks: impl IntoIterator<Item = (End, End)>, cost: impl Fn(End, End) -> f64) -> f64 {
    let ends: Vec<(End, End)> = blocks.into_iter().collect();
    ends.windows(2)
        .map(|w| match w {
            [(_, p), (q, _)] => cost(*p, *q),
            _ => 0.0,
        })
        .sum()
}

/// The estimated minutes of `blocks`, no more than the assembled path
/// takes: each cut at `feed` or as fast as A may turn, whichever is slower,
/// and each link between passes out to the clearance radius, across and
/// back in, at the rapid rates. It is the base of the allowance only, so
/// the allowance is never more than one hundredth of the real time.
fn estimate(blocks: &[Vec<Pass>], rates: Rates, feed: f64) -> f64 {
    // Each pass's own ends, read in place: nothing is copied.
    let passes = blocks
        .iter()
        .flatten()
        .filter_map(|p| ends(std::slice::from_ref(p)));
    let radial = |p: End, q: End| {
        ((rates.clearance - p.r).max(0.0) + (rates.clearance - q.r).max(0.0)) / rates.z
    };
    cutting(blocks, rates, feed) + total(passes, |p, q| radial(p, q) + rates.link(p, q))
}

/// Minutes to cut `blocks`: each move at `feed` mm per minute along the
/// tips or at the fastest A may turn, whichever is slower; a feed that is
/// not positive and finite counts as no time (NFR-07).
fn cutting(blocks: &[Vec<Pass>], rates: Rates, feed: f64) -> f64 {
    let feed = if feed.is_finite() && feed > 0.0 {
        feed
    } else {
        f64::INFINITY
    };
    blocks
        .iter()
        .flatten()
        .map(|p| {
            p.points
                .windows(2)
                .map(|w| match w {
                    [a, b] => {
                        ((b.tip - a.tip).length() / feed).max((b.a.0 - a.a.0).abs() / rates.turning)
                    }
                    _ => 0.0,
                })
                .sum::<f64>()
        })
        .sum()
}

/// Passes cut beside their region, in their order.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Group {
    /// The passes.
    pub passes: Vec<Pass>,
    /// Whether each may be cut from either end: a contour on a hidden
    /// surface may, a turn at a face keeps the way the operation turns
    /// (OP-15), and so does a contour the tool leans along (OP-20).
    pub either_way: bool,
}

/// What joining the extra passes into the main ones needs to know: whether
/// the tool can stay down on the way (decision record 0775).
#[derive(Clone, Copy)]
pub(crate) struct Joining<'a> {
    /// The operation's surface, tool and rotary axis.
    pub input: &'a StrategyInput<'a>,
    /// Its common parameters, the stock to leave the one its entries and
    /// links are checked with.
    pub common: crate::params::CommonParameters,
    /// Its entry.
    pub entry: crate::params::EntryParameters,
    /// The part's faces outside its selection, if it has one.
    pub outside: Option<&'a dyn crate::surface::SurfaceSource>,
    /// Whether only pieces the entry can be made into are allowed
    /// ([`Joins::WhereEntered`]).
    pub entered: bool,
    /// Marked once a main pass is interrupted.
    pub interrupted: &'a crate::params::Interrupted,
}

impl<'a> Joining<'a> {
    /// What joining needs, or `None` where every link would lift: the
    /// operation does not ask for low links, or its entry is a tangent arc,
    /// which every pass keeps. `None` too where every main pass is to be cut
    /// whole ([`Joins::Nowhere`]). `leave` is
    /// the largest stock to leave of the operation, as the assembly takes it.
    pub(crate) fn asked(
        parameters: &'a crate::params::Parameters,
        input: &'a StrategyInput<'a>,
        leave: f64,
        outside: Option<&'a dyn crate::surface::SurfaceSource>,
    ) -> crate::Result<Option<Self>> {
        let entry = crate::params::EntryParameters::read(parameters)?;
        let mut common = crate::params::CommonParameters::read(parameters)?;
        common.stock_to_leave = openchuck_types::units::Millimetres(leave);
        let asked = crate::axial::low_links_asked(parameters)
            && parameters.joins() != Joins::Nowhere
            && crate::assemble::InTheCut::new(&entry, common.tolerance.get().0).ever();
        Ok(asked.then_some(Self {
            input,
            common,
            entry,
            outside,
            entered: parameters.joins() == Joins::WhereEntered,
            interrupted: parameters.interrupted(),
        }))
    }
}

/// The passes in their order, and what the order did, for the user.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Arranged {
    /// The passes, in cutting order.
    pub passes: Vec<Pass>,
    /// Notes saying what cutting by region did or why it did not, when it
    /// was asked for and there was something to move.
    pub notes: Vec<Notice>,
}

/// `main` then `groups`, in the order `order` (the parameter's value) asks
/// for, the cutting at `feed` mm per minute. `after_main` (and any value
/// but `by_region`) keeps them as given, with no note. With `joining` (the
/// operation asks for low links and its entry allows them) each extra pass is cut from within a main
/// pass where the tool can stay down on the way there and back
/// ([`join`]); without it no main pass is interrupted, since every link
/// would then lift.
pub(crate) fn arrange(
    order: &str,
    main: Vec<Pass>,
    groups: Vec<Group>,
    (rates, feed): (Rates, f64),
    joining: Option<Joining<'_>>,
) -> Arranged {
    if order != BY_REGION {
        return Arranged {
            passes: main
                .into_iter()
                .chain(groups.into_iter().flat_map(|g| g.passes))
                .collect(),
            notes: Vec::new(),
        };
    }
    let extra: usize = groups.iter().map(|g| g.passes.len()).sum();
    let (main, groups, joined) = match joining {
        Some(j) => join(main, groups, rates, feed, j),
        None => (
            main.into_iter().map(|p| vec![p]).collect(),
            groups.into_iter().map(|g| g.passes).collect(),
            0,
        ),
    };
    if let Some(j) = joining.filter(|_| joined > 0) {
        j.interrupted.mark();
    }
    let rest = by_region(main, groups, (rates, feed), joined > 0);
    let note = (joined > 0).then(|| joined_notice(joined, extra));
    Arranged {
        passes: rest.passes,
        notes: note.into_iter().chain(rest.notes).collect(),
    }
}

/// The note that `joined` of the `extra` passes are cut from within the main
/// ones.
fn joined_notice(joined: usize, extra: usize) -> Notice {
    Notice::information(format!(
        "pass order by region cuts {} of the {extra} at faces across the rotary axis and on \
         surfaces hidden from the drive from within the main passes: the tool leaves the main \
         pass, cuts the extra pass and goes on from about where it left",
        crate::words::counted(joined, "pass", "passes")
    ))
    .about(topic::PASS_ORDER)
}

/// The note where that was not kept, `why` saying what comes of cutting some
/// of the passes so (SIM-08, NFR-07).
pub(crate) fn kept_whole_note(why: &str) -> Notice {
    Notice::information(format!(
        "no main pass is interrupted for the passes at faces across the rotary axis and on \
         surfaces hidden from the drive: with some of them cut on the way, {why}"
    ))
    .about(topic::PASS_ORDER)
}

/// The most links tried for one extra pass, the quickest places first. A
/// count, so the result is the same on every run (GC-07, NFR-06).
const MOST_TRIED: usize = 1_024;

/// How far apart the places an extra pass may be cut from are along a main
/// pass, in tool radii.
const STOPS: f64 = 0.25;

/// The share of a millimetre, and of a degree, within which a turn ends
/// where it began.
const CLOSED: f64 = 1e-6;

/// A place on the main passes: the pass, the move that starts at its point
/// `index`, and how far along that move, as a fraction.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Place {
    pass: usize,
    index: usize,
    t: f64,
}

impl Place {
    fn compare(&self, other: &Self) -> std::cmp::Ordering {
        (self.pass, self.index)
            .cmp(&(other.pass, other.index))
            .then(self.t.total_cmp(&other.t))
    }
}

/// A place with the tool there and the minutes the main pass takes to reach
/// it from its start.
#[derive(Debug, Clone, Copy)]
struct Stop {
    place: Place,
    at: CutPoint,
    minutes: f64,
}

/// Where the main pass is left for some extra passes, and where it goes on
/// from: the same place or one the tool passed shortly before.
#[derive(Debug, Clone, Copy)]
struct Detour {
    leave: Place,
    resume: Place,
    /// The minutes of its two links and of the moves made twice.
    minutes: f64,
}

/// Extra passes cut from within a main pass, one after the other.
struct Joined {
    detour: Detour,
    /// Their places in the list of extra passes, each with the pass as it is
    /// then cut.
    passes: Vec<(usize, Pass)>,
}

/// Each pass of `groups` cut from within a main pass, where the tool can go
/// from it to the pass and back without lifting (OP-14, issue #1167,
/// decision record 0775).
///
/// The tool leaves the main pass at one place, cuts the extra pass and goes
/// on along the main pass from the place it left or one shortly before it.
/// So a contour round a thin bough is left for near one of its ends and come
/// back from near the other. The moves of the main pass between the two are
/// then made twice. The places are the ones that take least time for the two
/// links and those moves ([`Detours::find`]). Two contours side by side are
/// cut as a pair, down one and back along the other, where that takes less
/// time than cutting each alone, or where neither can be cut alone since one
/// of its ends lies too deep to go back from ([`pairs`]).
///
/// The main pass is cut in two at points on its own moves and every part of
/// it is still cut, so the surface left is the same. The assembly proves
/// each link in full and lifts where it cannot.
///
/// Gives the main passes, each cut into blocks (a stretch of it with the
/// passes cut at its end), the passes that found no place, in runs, and how
/// many found one.
fn join(
    main: Vec<Pass>,
    groups: Vec<Group>,
    rates: Rates,
    feed: f64,
    joining: Joining<'_>,
) -> (Vec<Vec<Pass>>, Vec<Vec<Pass>>, usize) {
    let radius = joining.input.tool.cutting_radius();
    let rotary = &joining.input.rotary;
    let test = LinkTest::new(
        joining.input,
        joining.common,
        &joining.entry,
        joining.outside,
    )
    .filter(|_| radius > 0.0 && feed.is_finite() && feed > 0.0);
    let Some(test) = test else {
        return (
            main.into_iter().map(|p| vec![p]).collect(),
            groups.into_iter().map(|g| g.passes).collect(),
            0,
        );
    };
    let stops = stops(rotary, &main, STOPS * radius, |p, q| {
        link_minutes(p, q, rates, feed)
    });
    let mut by_x: Vec<(f64, usize)> = stops.iter().map(|s| s.at.tip.x).zip(0..).collect();
    by_x.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let detours = Detours {
        gaps: stops.iter().map(|_| OnceLock::new()).collect(),
        stops,
        by_x,
        rates,
        feed,
        reach: crate::assemble::STAY_DOWN_REACH * radius,
        test,
    };
    let extra: Vec<Extra<'_>> = groups
        .iter()
        .enumerate()
        .flat_map(|(group, g)| {
            g.passes.iter().map(move |pass| Extra {
                pass,
                group,
                either_way: g.either_way,
                ends: OnceLock::new(),
            })
        })
        .collect();
    let mut alone = crate::parallel::map_in_order(&extra, |e| detours.alone(e));
    let mut at: Vec<Joined> = Vec::new();
    for ((i, j), joined) in pairs(&extra, &alone, &detours) {
        for k in [i, j] {
            if let Some(slot) = alone.get_mut(k) {
                *slot = None;
            }
        }
        at.push(joined);
    }
    at.extend(alone.into_iter().enumerate().filter_map(|(k, found)| {
        found.map(|(detour, pass)| Joined {
            detour,
            passes: vec![(k, pass)],
        })
    }));
    // In the order the main passes reach them; passes left for at one place
    // keep the order given.
    at.sort_by(|p, q| {
        let first = |j: &Joined| j.passes.first().map(|p| p.0);
        (p.detour.leave.compare(&q.detour.leave)).then(first(p).cmp(&first(q)))
    });
    let at = with_room(at, &main, rotary, &detours.test, joining.entered);
    let mut taken = vec![false; extra.len()];
    for (k, _) in at.iter().flat_map(|j| &j.passes) {
        if let Some(t) = taken.get_mut(*k) {
            *t = true;
        }
    }
    let mut taken = taken.into_iter();
    let left: Vec<Vec<Pass>> = groups
        .into_iter()
        .map(|g| {
            g.passes
                .into_iter()
                .filter(|_| !taken.next().unwrap_or(false))
                .collect::<Vec<Pass>>()
        })
        .flat_map(|g| runs(g, detours.reach))
        .collect();
    let joined = at.iter().map(|j| j.passes.len()).sum();
    let mut at = at.into_iter().peekable();
    let mut blocks: Vec<Vec<Pass>> = Vec::new();
    for (i, pass) in main.into_iter().enumerate() {
        let mut from: Option<Place> = None;
        while let Some(joined) = at.next_if(|j| j.detour.leave.pass == i) {
            let points = stretch(rotary, &pass, from, Some(joined.detour.leave));
            let extra = joined.passes.into_iter().map(|p| p.1);
            match blocks.last_mut() {
                // A second pass from the same place has nothing cut before it.
                Some(block) if points.len() < 2 && from.is_some() => block.extend(extra),
                _ => {
                    let piece = Pass {
                        points,
                        helical_pass_start: pass.helical_pass_start && from.is_none(),
                        ..pass.clone()
                    };
                    blocks.push(std::iter::once(piece).chain(extra).collect());
                }
            }
            from = Some(joined.detour.resume);
        }
        if from.is_none() {
            blocks.push(vec![pass]);
            continue;
        }
        let points = stretch(rotary, &pass, from, None);
        if points.len() > 1 {
            blocks.push(vec![Pass {
                points,
                helical_pass_start: false,
                ..pass
            }]);
        }
    }
    (blocks, left, joined)
}

/// Those of `at`, in the order the main passes reach them, that cut a main
/// pass only into pieces long enough for the operation's entry: where a link
/// has to lift after all, the tool enters such a piece anew, and a ramp into
/// one too short would be refused (OP-11, NFR-07).
///
/// With `entered`, the entry must also be made, on trial, into every piece
/// and every extra pass as it is then cut. That is not asked at first: a
/// turn against a shoulder has no room for a helix at all, and is cut only
/// since the tool goes on to it in the cut.
fn with_room(
    at: Vec<Joined>,
    main: &[Pass],
    rotary: &RotaryMapping,
    test: &LinkTest<'_>,
    entered: bool,
) -> Vec<Joined> {
    // Where the last main pass left is gone on with.
    let mut on: Option<Place> = None;
    at.into_iter()
        .filter(|joined| {
            let Detour { leave, resume, .. } = joined.detour;
            let Some(pass) = main.get(leave.pass) else {
                return false;
            };
            let from = on.filter(|f| f.pass == leave.pass);
            // No piece at all, between two detours from one place or after
            // the end of the pass, is no piece too short.
            let fits = |from, to| {
                let piece = stretch(rotary, pass, from, to);
                piece.len() < 2
                    || (test.has_room(&piece) && (!entered || test.may_enter(&piece, &[])))
            };
            let kept = fits(from, Some(leave))
                && fits(Some(resume), None)
                && (!entered
                    || joined
                        .passes
                        .iter()
                        .all(|(_, p)| test.may_enter(&p.points, &p.rapids)));
            if kept {
                on = Some(resume);
            }
            kept
        })
        .collect()
}

/// `passes` in runs, each starting within `reach` of where the one before
/// ended: what is left of a hidden area along the whole part is not carried
/// to one place.
fn runs(passes: Vec<Pass>, reach: f64) -> Vec<Vec<Pass>> {
    let mut out: Vec<Vec<Pass>> = Vec::new();
    for pass in passes {
        let last = out.last().and_then(|r| r.last()?.points.last());
        let near = match (last, pass.points.first()) {
            (Some(p), Some(q)) => p.tip.distance(q.tip) <= reach,
            _ => false,
        };
        match out.last_mut() {
            Some(run) if near => run.push(pass),
            _ => out.push(vec![pass]),
        }
    }
    out
}

/// Minutes for a straight move from `p` to `q` at `feed`, A going the short
/// way round no faster than it may turn.
fn link_minutes(p: &CutPoint, q: &CutPoint, rates: Rates, feed: f64) -> f64 {
    let turn = (q.a.0 - p.a.0).rem_euclid(360.0);
    (p.tip.distance(q.tip) / feed).max(turn.min(360.0 - turn) / rates.turning)
}

/// The point at `place` on `pass`, on the machine's own straight move.
fn point_at(rotary: &RotaryMapping, pass: &Pass, place: Place) -> Option<CutPoint> {
    let p = pass.points.get(place.index)?;
    if place.t <= 0.0 {
        return Some(*p);
    }
    let q = pass.points.get(place.index + 1)?;
    Some(crate::load_relief::blend(rotary, p, q, place.t))
}

/// The points of `pass` from one place to another, or from its start and to
/// its end.
fn stretch(
    rotary: &RotaryMapping,
    pass: &Pass,
    from: Option<Place>,
    to: Option<Place>,
) -> Vec<CutPoint> {
    if let (Some(f), Some(t)) = (from, to)
        && f == t
    {
        return Vec::new();
    }
    let mut points: Vec<CutPoint> = from
        .and_then(|f| point_at(rotary, pass, f))
        .into_iter()
        .collect();
    let first = from.map_or(0, |f| f.index + 1);
    let end = to.map_or(pass.points.len(), |t| t.index + 1);
    points.extend_from_slice(pass.points.get(first..end).unwrap_or(&[]));
    if let Some(t) = to.filter(|t| t.t > 0.0) {
        points.extend(point_at(rotary, pass, t));
    }
    points
}

/// The places on `main` where an extra pass may be cut, about `spacing` mm
/// apart along the tip, on its points and between them, and its end but not
/// its start.
/// A pass with moves of its own kind (a drilled hole's pecks, an entry at
/// the plunge feed) or its own stock is never interrupted.
fn stops(
    rotary: &RotaryMapping,
    main: &[Pass],
    spacing: f64,
    minutes: impl Fn(&CutPoint, &CutPoint) -> f64,
) -> Vec<Stop> {
    let mut out = Vec::new();
    for (i, pass) in main.iter().enumerate() {
        if !pass.rapids.is_empty() || !pass.plunge_fed.is_empty() || pass.stock.is_some() {
            continue;
        }
        let mut so_far = 0.0;
        let mut last: Option<CutPoint> = None;
        // The tip's travel since the last place taken.
        let mut since = 0.0;
        for (index, p) in pass.points.iter().enumerate() {
            let parts = pass
                .points
                .get(index + 1)
                .map_or(1.0, |q| (p.tip.distance(q.tip) / spacing).ceil());
            let parts = if parts.is_finite() {
                parts.clamp(1.0, 1.0e4) as usize
            } else {
                1
            };
            for k in 0..parts {
                let place = Place {
                    pass: i,
                    index,
                    t: k as f64 / parts as f64,
                };
                let Some(at) = point_at(rotary, pass, place) else {
                    continue;
                };
                so_far += last.map_or(0.0, |l| minutes(&l, &at));
                since += last.map_or(0.0, |l| l.tip.distance(at.tip));
                last = Some(at);
                let end = index + 1 == pass.points.len();
                if index + k > 0 && (end || since >= 0.5 * spacing) {
                    since = 0.0;
                    out.push(Stop {
                        place,
                        at,
                        minutes: so_far,
                    });
                }
            }
        }
    }
    out
}

/// `pass`, a whole turn that ends where it began, from its point `start`.
/// The same moves in the same way round (OP-15).
fn turn_from(pass: &Pass, start: usize) -> Pass {
    let round = match (pass.points.first(), pass.points.last()) {
        (Some(p), Some(q)) => q.a.0 - p.a.0,
        _ => 0.0,
    };
    let mut points = pass.points.get(start..).unwrap_or(&[]).to_vec();
    points.extend(
        pass.points
            .get(1..=start)
            .unwrap_or(&[])
            .iter()
            .map(|p| CutPoint {
                a: openchuck_types::units::Degrees(p.a.0 + round),
                ..*p
            }),
    );
    Pass {
        points,
        ..pass.clone()
    }
}

/// Whether `pass` is a whole turn that ends where it began.
fn is_turn(pass: &Pass) -> bool {
    match pass.points.as_slice() {
        [p, .., q] => {
            p.tip.distance(q.tip) <= CLOSED && ((q.a.0 - p.a.0).abs() - 360.0).abs() <= CLOSED
        }
        _ => false,
    }
}

/// An extra pass, its group and whether it may be cut from either end.
struct Extra<'a> {
    pass: &'a Pass,
    group: usize,
    either_way: bool,
    /// The stops near its first and its last point, once asked for.
    ends: OnceLock<Option<[EndStops; 2]>>,
}

/// What a detour from the main passes is chosen by.
struct Detours<'a> {
    /// In the order the main passes reach them.
    stops: Vec<Stop>,
    /// The gap to the part at each stop, once it has been asked for.
    gaps: Vec<OnceLock<f64>>,
    /// The X of each stop and its place in `stops`, by X.
    by_x: Vec<(f64, usize)>,
    rates: Rates,
    feed: f64,
    /// The longest link that stays down, mm.
    reach: f64,
    test: LinkTest<'a>,
}

/// The stops near one end of an extra pass, in the order the main passes
/// reach them.
struct EndStops {
    at: CutPoint,
    /// The gap to the part there, once it has been asked for.
    gap: OnceLock<f64>,
    stops: Vec<Near>,
}

/// A stop near an end of an extra pass, and the link between the two.
struct Near {
    /// Its place in the list of stops.
    stop: usize,
    minutes: f64,
    /// Whether the entry lets the tool go from the stop to the end.
    may_enter: bool,
    /// Whether the entry lets it go from the end back to the stop.
    may_exit: bool,
    /// Whether the link is clear of the part, once it has been asked.
    clear: OnceLock<bool>,
}

impl Near {
    /// Not known to meet the part.
    fn open(&self) -> bool {
        self.clear.get() != Some(&false)
    }
}

impl Detours<'_> {
    /// Minutes for a link that stays down; infinite beyond its reach.
    fn link(&self, p: &CutPoint, q: &CutPoint) -> f64 {
        if p.tip.distance(q.tip) <= self.reach {
            link_minutes(p, q, self.rates, self.feed)
        } else {
            f64::INFINITY
        }
    }

    /// Whether the tool may stay down between the stop with the place
    /// `stop` in the list and the end `at` of an extra pass.
    fn clear(&self, stop: usize, end: &EndStops) -> bool {
        let gap = self.gap(end);
        // Nothing links to an end that reads as inside the part.
        if self.test.rules_out(gap) {
            return false;
        }
        let (Some(s), Some(known)) = (self.stops.get(stop), self.gaps.get(stop)) else {
            return false;
        };
        let there = *known.get_or_init(|| self.test.end(&s.at));
        self.test.clear(&s.at, &end.at, (there, gap))
    }

    /// The gap to the part at an end of an extra pass.
    fn gap(&self, end: &EndStops) -> f64 {
        *end.gap.get_or_init(|| self.test.end(&end.at))
    }

    /// Minutes to lift from `p` to the clearance radius and come back down
    /// to `q`: a detour that takes longer is not worth making.
    fn lift(&self, p: &CutPoint, q: &CutPoint) -> f64 {
        let out = |c: &CutPoint| (self.rates.clearance - c.tip.y.hypot(c.tip.z)).max(0.0);
        (out(p) + out(q)) / self.rates.z
    }

    /// Where `extra` is cut from by itself, and the pass as it is then cut:
    /// the other way along where that is allowed and quicker, or from
    /// another of its points where it is a whole turn.
    fn alone(&self, extra: &Extra<'_>) -> Option<(Detour, Pass)> {
        let pass = extra.pass;
        let (first, last) = match pass.points.as_slice() {
            [first, .., last] => (first, last),
            _ => return None,
        };
        if is_turn(pass) {
            return self.turn(pass);
        }
        let [a, b] = self.ends(extra)?;
        let (detour, reversed) =
            self.find(a, b, self.lift(first, last), [true, extra.either_way])?;
        Some((detour, along(pass, reversed)))
    }

    /// The stops near the two ends of `extra`.
    fn ends<'e>(&self, extra: &'e Extra<'_>) -> Option<&'e [EndStops; 2]> {
        extra
            .ends
            .get_or_init(|| match extra.pass.points.as_slice() {
                [first, .., last] => Some([self.near(first), self.near(last)]),
                _ => None,
            })
            .as_ref()
    }

    /// Where a whole turn is cut from, starting at the point of it that is
    /// nearest in time to a main pass.
    fn turn(&self, pass: &Pass) -> Option<(Detour, Pass)> {
        let mut tries: Vec<(f64, usize, usize, EndStops)> = Vec::new();
        for (k, p) in pass.points.iter().enumerate().skip(1) {
            let mut near = self.near(p);
            let best = std::mem::take(&mut near.stops)
                .into_iter()
                .filter(|s| s.may_enter && s.may_exit)
                .min_by(|a, b| a.minutes.total_cmp(&b.minutes));
            if let Some(s) = best
                && 2.0 * s.minutes <= self.lift(p, p)
            {
                tries.push((s.minutes, k, s.stop, near));
            }
        }
        tries.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        tries.iter().take(MOST_TRIED).find_map(|(t, k, s, end)| {
            let place = self.stops.get(*s)?.place;
            self.clear(*s, end).then(|| {
                let detour = Detour {
                    leave: place,
                    resume: place,
                    minutes: 2.0 * t,
                };
                (detour, turn_from(pass, *k))
            })
        })
    }

    /// The stops within the reach of a link of `at`.
    fn near(&self, at: &CutPoint) -> EndStops {
        let from = |x: f64| self.by_x.partition_point(|&(sx, _)| sx < x);
        let (lo, hi) = (from(at.tip.x - self.reach), from(at.tip.x + self.reach));
        let mut stops: Vec<Near> = self
            .by_x
            .get(lo..hi)
            .unwrap_or(&[])
            .iter()
            .filter_map(|&(_, k)| {
                let stop = &self.stops.get(k)?.at;
                let minutes = self.link(stop, at);
                minutes.is_finite().then(|| Near {
                    stop: k,
                    minutes,
                    may_enter: self.test.entry_allows(stop, at),
                    may_exit: self.test.entry_allows(at, stop),
                    clear: OnceLock::new(),
                })
            })
            .collect();
        stops.sort_by_key(|s| s.stop);
        EndStops {
            at: *at,
            gap: OnceLock::new(),
            stops,
        }
    }

    /// The quickest detour from a main pass in to the end `first` and back
    /// from the end `last`, or the other way (then true is given with it),
    /// of those `ways` allows, that takes no more than `most` minutes and whose two
    /// links are clear of the part.
    fn find(
        &self,
        first: &EndStops,
        last: &EndStops,
        most: f64,
        ways: [bool; 2],
    ) -> Option<(Detour, bool)> {
        if [first, last]
            .iter()
            .any(|e| e.stops.is_empty() || self.test.rules_out(self.gap(e)))
        {
            return None;
        }
        for _ in 0..MOST_TRIED {
            let there = ways[0]
                .then(|| self.quickest(first, last, most).map(|q| (q, false)))
                .flatten();
            let other = ways[1]
                .then(|| self.quickest(last, first, most).map(|q| (q, true)))
                .flatten();
            let ((minutes, leave, resume), reversed) = match (there, other) {
                (Some(a), Some(b)) => {
                    if b.0.0 < a.0.0 {
                        b
                    } else {
                        a
                    }
                }
                (a, b) => a.or(b)?,
            };
            let (enter, exit) = if reversed {
                (last, first)
            } else {
                (first, last)
            };
            let clear = |end: &EndStops, k: usize| {
                let near = end.stops.get(k)?;
                near.clear
                    .get_or_init(|| self.clear(near.stop, end))
                    .then_some(self.stops.get(near.stop)?.place)
            };
            if let (Some(leave), Some(resume)) = (clear(enter, leave), clear(exit, resume)) {
                let detour = Detour {
                    leave,
                    resume,
                    minutes,
                };
                return Some((detour, reversed));
            }
        }
        None
    }

    /// The quickest way in to one end at a stop and back from the other to
    /// that stop or one before it on the same main pass, of the links the
    /// entry allows that way and not known to meet the part: the minutes and the two places in the lists of
    /// the ends. The moves between the two stops are made twice and count.
    fn quickest(
        &self,
        enter: &EndStops,
        exit: &EndStops,
        most: f64,
    ) -> Option<(f64, usize, usize)> {
        let mut best: Option<(f64, usize, usize)> = None;
        // The best stop to come back to so far: its minutes less the main
        // pass's there, its place in the list and its pass.
        let mut back: Option<(f64, usize, usize)> = None;
        let mut next = 0;
        for (k, stop) in enter.stops.iter().enumerate() {
            let Some(leave) = self.stops.get(stop.stop) else {
                continue;
            };
            while let Some(e) = exit.stops.get(next).filter(|e| e.stop <= stop.stop) {
                if let Some(s) = self.stops.get(e.stop).filter(|_| e.may_exit && e.open()) {
                    let cost = e.minutes - s.minutes;
                    if back.is_none_or(|b| b.2 != s.place.pass || cost < b.0) {
                        back = Some((cost, next, s.place.pass));
                    }
                }
                next += 1;
            }
            if let Some((b, r, _)) =
                back.filter(|b| b.2 == leave.place.pass && stop.may_enter && stop.open())
            {
                let all = stop.minutes + leave.minutes + b;
                if all <= most && best.is_none_or(|(t, ..)| all < t) {
                    best = Some((all, k, r));
                }
            }
        }
        best
    }
}

/// `pass`, or the same moves from its last point to its first.
fn along(pass: &Pass, reversed: bool) -> Pass {
    let mut pass = pass.clone();
    if reversed {
        pass.points.reverse();
    }
    pass
}

/// The most neighbours of an extra pass tried as the other of a pair, the
/// nearest first.
const MOST_NEIGHBOURS: usize = 6;

/// Pairs of passes of one group that are cut on one detour, down one and
/// back along the other, with where each pair is cut from. `alone` is the
/// detour of each by itself.
///
/// Only passes that may be cut from either end are paired. A pair is worth
/// what it saves against its two passes each alone, or lifted to where one
/// cannot be; the pairs that save most are taken first, and each pass is in
/// one pair at most.
fn pairs(
    extra: &[Extra<'_>],
    alone: &[Option<(Detour, Pass)>],
    detours: &Detours<'_>,
) -> Vec<((usize, usize), Joined)> {
    let ends = |k: usize| {
        extra
            .get(k)
            .filter(|e| e.either_way && !is_turn(e.pass))
            .and_then(|e| match e.pass.points.as_slice() {
                [first, .., last] => Some((first, last)),
                _ => None,
            })
    };
    // Each pair of neighbours once, joined at their nearest ends.
    let mut asked: Vec<(usize, usize, bool, bool)> = Vec::new();
    for (i, e) in extra.iter().enumerate() {
        let Some((p0, p1)) = ends(i) else { continue };
        let mut beside: Vec<(f64, usize, bool, bool)> = extra
            .iter()
            .enumerate()
            .skip(i + 1)
            .filter(|(_, f)| f.group == e.group)
            .filter_map(|(j, _)| ends(j).map(|q| (j, q)))
            .flat_map(|(j, (q0, q1))| {
                // Cut the first from `p0` unless reversed, and so the second.
                [
                    (detours.link(p1, q0), j, false, false),
                    (detours.link(p1, q1), j, false, true),
                    (detours.link(p0, q0), j, true, false),
                    (detours.link(p0, q1), j, true, true),
                ]
            })
            .filter(|b| b.0.is_finite())
            .collect();
        beside.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        asked.extend(
            beside
                .iter()
                .take(MOST_NEIGHBOURS)
                .map(|&(_, j, ri, rj)| (i, j, ri, rj)),
        );
    }
    // What a pass costs by itself, in minutes over cutting it.
    let cost = |k: usize| match (alone.get(k), ends(k)) {
        (Some(Some((d, _))), _) => d.minutes,
        (_, Some((p, q))) => detours.lift(p, q),
        _ => 0.0,
    };
    let made = crate::parallel::map_in_order(&asked, |&(i, j, ri, rj)| {
        let (p, q) = (extra.get(i)?, extra.get(j)?);
        let ([p0, p1], [q0, q1]) = (detours.ends(p)?, detours.ends(q)?);
        let (first, turn) = if ri { (p1, p0) } else { (p0, p1) };
        let (back, last) = if rj { (q1, q0) } else { (q0, q1) };
        let between = detours.link(&turn.at, &back.at);
        let most = cost(i) + cost(j) - between;
        let gaps = || (detours.gap(turn), detours.gap(back));
        // The entry may allow the link between the two only one way.
        let ways = [
            detours.test.entry_allows(&turn.at, &back.at),
            detours.test.entry_allows(&back.at, &turn.at),
        ];
        if most <= 0.0 || ways == [false, false] || !detours.test.clear(&turn.at, &back.at, gaps())
        {
            return None;
        }
        let (mut detour, reversed) = detours.find(first, last, most, ways)?;
        detour.minutes += between;
        let saved = cost(i) + cost(j) - detour.minutes;
        let mut passes = vec![
            (i, along(p.pass, reversed != ri)),
            (j, along(q.pass, reversed != rj)),
        ];
        if reversed {
            passes.reverse();
        }
        Some((saved, (i, j), Joined { detour, passes }))
    });
    let mut made: Vec<_> = made.into_iter().flatten().collect();
    made.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
    let mut taken = vec![false; extra.len()];
    made.into_iter()
        .filter(|(_, (i, j), _)| {
            let free =
                !taken.get(*i).copied().unwrap_or(true) && !taken.get(*j).copied().unwrap_or(true);
            if free {
                for k in [*i, *j] {
                    if let Some(t) = taken.get_mut(k) {
                        *t = true;
                    }
                }
            }
            free
        })
        .map(|(_, pair, joined)| (pair, joined))
        .collect()
}

/// Each group placed after the main pass (or group already placed) where
/// its links travel least along X, never before the first main pass; kept
/// as given unless that travels less in all within the time allowed.
///
/// `main` is the main passes in blocks: one pass each, or a stretch of a
/// main pass with the extra passes cut at its end ([`join`]).
///
/// With `others`, some extra passes were cut from within the main ones, and
/// what the user is told is of the others.
fn by_region(
    main: Vec<Vec<Pass>>,
    groups: Vec<Vec<Pass>>,
    (rates, feed): (Rates, f64),
    others: bool,
) -> Arranged {
    let extra = if others {
        "the other turns at faces across the rotary axis and other passes on surfaces hidden from \
         the drive"
    } else {
        "the turns at faces across the rotary axis and the passes on surfaces hidden from the drive"
    };
    // Nothing to move: the order is as given, at no cost.
    if groups.iter().all(|g| ends(g).is_none()) {
        return Arranged {
            passes: main.into_iter().chain(groups).flatten().collect(),
            notes: Vec::new(),
        };
    }
    // Every block once, the main passes first and then the groups; the two
    // orders are lists of indices into it, so no pass is copied.
    let main_count = main.len();
    let blocks: Vec<Vec<Pass>> = main.into_iter().chain(groups).collect();
    let block_ends: Vec<Option<(End, End)>> = blocks.iter().map(|b| ends(b)).collect();
    let end_of = |i: usize| block_ends.get(i).copied().flatten();
    let old: Vec<usize> = (0..blocks.len()).collect();
    // A main pass with no points cannot anchor a group: it keeps its place
    // and the groups go round it.
    let first = (0..main_count).position(|i| end_of(i).is_some());
    let mut placed: Vec<usize> = (0..main_count).collect();
    let mut moved = false;
    for group in main_count..blocks.len() {
        let (Some(first), Some((s, f))) = (first, end_of(group)) else {
            placed.push(group);
            continue;
        };
        let mut best: Option<(f64, usize)> = None;
        for at in first + 1..=placed.len() {
            let (before, after) = placed.split_at(at);
            let prev = before.iter().rev().find_map(|&b| end_of(b)).map(|e| e.1);
            let next = after.iter().find_map(|&b| end_of(b)).map(|e| e.0);
            let cost = match (prev, next) {
                (Some(p), Some(n)) => p.travel(s) + f.travel(n) - p.travel(n),
                (Some(p), None) => p.travel(s),
                _ => continue,
            };
            if best.is_none_or(|(c, _)| cost < c) {
                best = Some((cost, at));
            }
        }
        let at = best.map_or(placed.len(), |b| b.1);
        moved |= at != placed.len();
        placed.insert(at, group);
    }
    let in_order = |order: &[usize]| {
        order
            .iter()
            .filter_map(|&i| end_of(i))
            .collect::<Vec<(End, End)>>()
    };
    let (old_ends, placed_ends) = (in_order(&old), in_order(&placed));
    let time = |e: &[(End, End)]| total(e.iter().copied(), |p, q| rates.link(p, q));
    let x = |e: &[(End, End)]| total(e.iter().copied(), |p, q| (q.x - p.x).abs());
    let (x0, x1) = (x(&old_ends), x(&placed_ends));
    let longer = 60.0 * (time(&placed_ends) - time(&old_ends));
    let allowed = 60.0 * ALLOWANCE * estimate(&blocks, rates, feed);
    let (chosen, note) = if !moved || x1 >= x0 {
        (old, None)
    } else if longer <= allowed {
        // The time is the order's change, so a saving is a negative number:
        // it is said as a saving, never as a negative time.
        let change = if longer.abs() < 0.05 {
            "about the same time".to_owned()
        } else if longer < 0.0 {
            format!("about {:.1} s less", -longer)
        } else {
            format!("about {longer:.1} s more")
        };
        let note = format!(
            "{extra} are cut beside the passes of their region (pass order by region): the \
             tool travels {x1:.1} mm along the part between passes instead of {x0:.1} mm, and \
             the moves between passes take {change}"
        );
        (
            placed,
            Some(Notice::information(note).about(topic::PASS_ORDER)),
        )
    } else {
        let note = format!(
            "{extra} are cut after the main passes, although the pass order is by region: \
             beside their region the moves between passes would take about {longer:.1} s \
             longer, more than one hundredth of the operation's estimated time ({allowed:.1} s)"
        );
        (
            old,
            Some(Notice::information(note).about(topic::PASS_ORDER)),
        )
    };
    // Each block is moved out once, in the chosen order.
    let mut slots: Vec<Option<Vec<Pass>>> = blocks.into_iter().map(Some).collect();
    let passes = chosen
        .iter()
        .filter_map(|&i| slots.get_mut(i).and_then(Option::take))
        .flatten()
        .collect();
    Arranged {
        passes,
        notes: note.into_iter().collect(),
    }
}

/// `run` with `surface` in a bar of stock 40 mm along X and 20 mm square, and
/// a ball-end tool of 3 mm.
#[cfg(test)]
#[allow(clippy::unwrap_used)]
pub(crate) fn on_a_bar<R>(
    surface: &dyn crate::surface::SurfaceSource,
    run: impl FnOnce(&StrategyInput<'_>) -> R,
) -> R {
    let machine = openchuck_types::machine::MachineProfile::example_x_rotary();
    let tags = openchuck_types::ir::PathTags {
        operation: "op".into(),
        setup: "setup".into(),
        tool: "tool".into(),
    };
    let mm = openchuck_types::units::Millimetres;
    let ball = openchuck_types::tool::Tool {
        shape: openchuck_types::tool::ToolShape::BallEnd,
        diameter: mm(2.0 * 1.5),
        flute_length: mm(12.0),
        overall_length: mm(50.0),
        shank_diameter: mm(2.0 * 1.5),
        flute_count: 2,
        material: None,
        centre_cutting: None,
        stick_out: None,
    }
    .profile()
    .unwrap();
    let stock = crate::AnalyticStock::Box(openchuck_types::geometry::Aabb {
        min: openchuck_types::geometry::Point3::new(0.0, -10.0, -10.0),
        max: openchuck_types::geometry::Point3::new(40.0, 10.0, 10.0),
    });
    let input = StrategyInput {
        surface,
        stock: &stock,
        collision: &crate::AcceptAll,
        tool: &ball,
        rotary: RotaryMapping::of_profile(&machine),
        clearance: machine.clearance,
        max_feeds: machine.max_feeds,
        tags: &tags,
        facing: None,
        keep_out: &[],
        shank: None,
    };
    run(&input)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing, clippy::float_cmp)]

    use openchuck_types::geometry::Point3;
    use openchuck_types::machine::MachineProfile;
    use openchuck_types::units::Degrees;

    use super::*;
    use crate::params::{EntryParameters, EntryStyle};

    fn point(x: f64, a: f64) -> CutPoint {
        let tip = Point3::new(x, 0.0, 10.0);
        CutPoint {
            tip,
            a: Degrees(a),
            contact: tip,
        }
    }

    /// A pass along X from `x0` to `x1`, A turning from `a0` to `a1`.
    fn pass(x0: f64, x1: f64, a0: f64, a1: f64) -> Pass {
        Pass {
            points: (0..=10)
                .map(|i| {
                    let t = f64::from(i) / 10.0;
                    point(x0 + t * (x1 - x0), a0 + t * (a1 - a0))
                })
                .collect(),
            ..Pass::default()
        }
    }

    /// A whole turn at `x`, from `a`.
    fn turn(x: f64, a: f64) -> Pass {
        pass(x, x, a, a + 360.0)
    }

    fn arrange_passes(
        order: &str,
        main: Vec<Pass>,
        groups: Vec<Vec<Pass>>,
        rates: Rates,
        feed: f64,
    ) -> Vec<Pass> {
        whole(order, main, groups, rates, feed).passes
    }

    /// Arranged with every link lifting, so no main pass is interrupted.
    fn whole(
        order: &str,
        main: Vec<Pass>,
        groups: Vec<Vec<Pass>>,
        rates: Rates,
        feed: f64,
    ) -> Arranged {
        let groups = groups
            .into_iter()
            .map(|passes| Group {
                passes,
                either_way: false,
            })
            .collect();
        arrange(order, main, groups, (rates, feed), None)
    }

    /// A finishing feed, mm per minute.
    const FEED: f64 = 600.0;

    fn rates() -> Rates {
        Rates::of(&MachineProfile::example_x_rotary().max_feeds, 20.0)
    }

    fn label(p: &Pass) -> (f64, f64) {
        let (s, f) = ends(std::slice::from_ref(p)).unwrap();
        (s.x, f.x)
    }

    #[test]
    fn req_gc_07_after_main_keeps_the_order_as_given() {
        let main = vec![pass(0.0, 10.0, 0.0, 3600.0), pass(10.0, 20.0, 0.0, 3600.0)];
        let groups = vec![vec![turn(5.0, 0.0)], vec![turn(15.0, 0.0)]];
        let out = arrange_passes(AFTER_MAIN, main.clone(), groups.clone(), rates(), FEED);
        let expected: Vec<Pass> = main
            .into_iter()
            .chain(groups.into_iter().flatten())
            .collect();
        assert_eq!(out, expected);
        // An unknown value is not a reason to change a saved operation.
        let unknown = arrange_passes("other", expected.clone(), Vec::new(), rates(), FEED);
        assert_eq!(unknown, expected);
    }

    #[test]
    fn req_op_14_req_sim_08_a_turn_is_cut_between_the_main_passes_of_its_region() {
        // Three zones of a spiral, each ending at A 0 (by whole turns), and a
        // turn at the face between the first and the second, at A 0.
        let main = vec![
            pass(0.0, 10.0, 0.0, 3600.0),
            pass(10.0, 20.0, 0.0, 3600.0),
            pass(20.0, 30.0, 0.0, 3600.0),
        ];
        let groups = vec![vec![turn(10.0, 0.0)], vec![turn(20.0, 0.0)]];
        let out = arrange_passes(BY_REGION, main, groups, rates(), FEED);
        let xs: Vec<(f64, f64)> = out.iter().map(label).collect();
        assert_eq!(
            xs,
            vec![
                (0.0, 10.0),
                (10.0, 10.0),
                (10.0, 20.0),
                (20.0, 20.0),
                (20.0, 30.0)
            ]
        );
    }

    #[test]
    fn req_op_15_passes_keep_their_points_and_the_main_passes_their_order() {
        let main = vec![
            pass(0.0, 10.0, 0.0, 3600.0),
            pass(10.0, 20.0, 15.0, 3615.0),
            pass(20.0, 30.0, 40.0, 3640.0),
        ];
        // A group of two pieces of one turn, which must stay together.
        let groups = vec![
            vec![
                pass(20.0, 20.0, 40.0, 200.0),
                pass(20.0, 20.0, 220.0, 400.0),
            ],
            vec![turn(10.0, 15.0)],
        ];
        let out = arrange_passes(BY_REGION, main.clone(), groups.clone(), rates(), FEED);
        // Every pass is there once, unchanged (none reversed).
        assert_eq!(out.len(), 6);
        for p in main.iter().chain(groups.iter().flatten()) {
            assert_eq!(out.iter().filter(|q| *q == p).count(), 1);
        }
        // The main passes in their order.
        let at: Vec<usize> = main
            .iter()
            .map(|p| out.iter().position(|q| q == p).unwrap())
            .collect();
        assert!(at.windows(2).all(|w| w[0] < w[1]), "{at:?}");
        // The two pieces of the first group one after the other.
        let first = out.iter().position(|q| *q == groups[0][0]).unwrap();
        assert_eq!(out[first + 1], groups[0][1]);
        // Nothing before the first main pass.
        assert_eq!(out[0], main[0]);
    }

    #[test]
    fn req_sim_08_a_group_stays_after_the_main_passes_when_moving_it_saves_nothing() {
        // The turn is at the far end, where the main passes end: moving it
        // anywhere else costs more.
        let main = vec![pass(0.0, 10.0, 0.0, 3600.0), pass(10.0, 20.0, 0.0, 3600.0)];
        let groups = vec![vec![turn(20.0, 0.0)]];
        let out = arrange_passes(BY_REGION, main.clone(), groups.clone(), rates(), FEED);
        let expected: Vec<Pass> = main
            .into_iter()
            .chain(groups.into_iter().flatten())
            .collect();
        assert_eq!(out, expected);
    }

    #[test]
    fn req_sim_08_the_links_never_travel_further_nor_take_much_longer() {
        // Deterministic pseudo-random layouts, A included: whatever the
        // places chosen, the links travel no further along X in all, and
        // take no longer than one hundredth of the cutting time more.
        let mut seed: u64 = 0x9E37_79B9_7F4A_7C15;
        let mut next = move || {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            (seed >> 11) as f64 / (1_u64 << 53) as f64
        };
        let r = rates();
        let mut changed = 0;
        for _ in 0..200 {
            let main: Vec<Pass> = (0..5)
                .map(|k| {
                    let x = f64::from(k) * 8.0;
                    let a = 360.0 * next();
                    pass(x, x + 8.0 * next(), a, a + 720.0 * next())
                })
                .collect();
            let groups: Vec<Vec<Pass>> = (0..4)
                .map(|_| vec![turn(40.0 * next(), 360.0 * next())])
                .collect();
            let before: Vec<Vec<Pass>> = main
                .iter()
                .cloned()
                .map(|p| vec![p])
                .chain(groups.iter().cloned())
                .collect();
            let out = arrange_passes(BY_REGION, main, groups, r, FEED);
            let after: Vec<Vec<Pass>> = out.into_iter().map(|p| vec![p]).collect();
            let x =
                |b: &[Vec<Pass>]| total(b.iter().filter_map(|k| ends(k)), |p, q| (q.x - p.x).abs());
            let time =
                |b: &[Vec<Pass>]| total(b.iter().filter_map(|k| ends(k)), |p, q| r.link(p, q));
            assert!(x(&after) <= x(&before) + 1e-12);
            assert!(time(&after) <= time(&before) + ALLOWANCE * estimate(&before, r, FEED) + 1e-12);
            changed += usize::from(after != before);
        }
        assert!(changed > 50, "{changed}");
    }

    #[test]
    fn req_sim_08_a_place_that_costs_more_than_the_allowance_is_not_taken() {
        // The turn belongs between the two passes along X, but there it
        // would need A to turn half a turn twice; at a fast feed the cutting
        // time is short, so the allowance does not cover it.
        let main = vec![pass(0.0, 10.0, 0.0, 0.0), pass(10.0, 20.0, 0.0, 0.0)];
        let groups = vec![vec![pass(10.0, 10.0, 180.0, 180.0)]];
        let kept = arrange_passes(BY_REGION, main.clone(), groups.clone(), rates(), 1.0e6);
        let expected: Vec<Pass> = main
            .iter()
            .cloned()
            .chain(groups.iter().flatten().cloned())
            .collect();
        assert_eq!(kept, expected);
        // At a slow feed the same move is within it.
        let moved = arrange_passes(BY_REGION, main.clone(), groups.clone(), rates(), 1.0);
        assert_eq!(moved[1], groups[0][0]);
    }

    #[test]
    fn req_sim_08_the_note_says_what_the_order_did() {
        let main = vec![pass(0.0, 10.0, 0.0, 0.0), pass(10.0, 20.0, 0.0, 0.0)];
        let near = vec![vec![pass(10.0, 10.0, 0.0, 0.0)]];
        let after = whole(AFTER_MAIN, main.clone(), near.clone(), rates(), FEED);
        assert_eq!(after.notes, Vec::new());
        let moved = whole(BY_REGION, main.clone(), near, rates(), FEED);
        let note = moved.notes[0].text.clone();
        assert!(
            note.contains("travels 0.0 mm along the part between passes instead of 10.0 mm"),
            "{note}"
        );
        // A saving is said as a saving, never as a negative time.
        assert!(
            note.contains(" s less") && !note.contains("about -"),
            "{note}"
        );
        let far = vec![vec![pass(10.0, 10.0, 180.0, 180.0)]];
        let kept = whole(BY_REGION, main.clone(), far, rates(), 1.0e6);
        let note = kept.notes[0].text.clone();
        assert!(note.contains("are cut after the main passes"), "{note}");
        let last = vec![vec![pass(20.0, 20.0, 0.0, 0.0)]];
        assert_eq!(
            whole(BY_REGION, main, last, rates(), FEED).notes,
            Vec::new()
        );
    }

    #[test]
    fn req_gc_07_nothing_to_move_keeps_the_order_and_says_nothing() {
        // No groups, or groups with no points: the order is as given and
        // there is no note, by region or not.
        let main = vec![pass(0.0, 10.0, 0.0, 3600.0), pass(10.0, 20.0, 0.0, 3600.0)];
        for groups in [Vec::new(), vec![vec![Pass::default()], Vec::new()]] {
            let expected: Vec<Pass> = main
                .iter()
                .cloned()
                .chain(groups.iter().flatten().cloned())
                .collect();
            let out = whole(BY_REGION, main.clone(), groups, rates(), FEED);
            assert_eq!(out.passes, expected);
            assert_eq!(out.notes, Vec::new());
        }
    }

    #[test]
    fn req_nfr_07_passes_without_points_and_bad_rates_do_not_fail() {
        let main = vec![Pass::default(), pass(0.0, 10.0, 0.0, 360.0)];
        let groups = vec![vec![Pass::default()], vec![turn(5.0, 0.0)]];
        let mut feeds = MachineProfile::example_x_rotary().max_feeds;
        feeds.rapid_linear.0 = 0.0;
        feeds.rapid_rotary.0 = f64::NAN;
        let out = arrange_passes(
            BY_REGION,
            main,
            groups,
            Rates::of(&feeds, f64::NAN),
            f64::NAN,
        );
        assert_eq!(out.len(), 4);
        let out = arrange_passes(
            BY_REGION,
            Vec::new(),
            vec![vec![turn(5.0, 0.0)]],
            rates(),
            FEED,
        );
        assert_eq!(out.len(), 1);
    }

    #[test]
    fn req_op_15_a_is_measured_the_short_way_round() {
        let r = rates();
        let p = End {
            x: 0.0,
            a: 10.0,
            r: 0.0,
        };
        let q = End {
            x: 0.0,
            a: 3950.0,
            r: 0.0,
        }; // 350 degrees on, 20 back
        let back = End {
            x: 0.0,
            a: -10.0,
            r: 0.0,
        };
        assert!((r.link(p, q) - r.link(p, back)).abs() < 1e-12);
        assert!((p.travel(q) - p.travel(back)).abs() < 1e-12);
        assert!((p.travel(back) - 20.0 * TIE).abs() < 1e-12);
    }

    // Joining extra passes into the main ones (decision record 0775).

    /// A feed at which staying down for a few millimetres takes less time
    /// than lifting to the clearance and back, mm per minute.
    const FAST: f64 = 3_000.0;

    /// A bar 40 mm along X and 20 mm square whose top is at height 10 at A
    /// 0, with the ribs `(x0, x1, y0, y1)` standing 3 mm over it.
    fn bar(ribs: &[(f64, f64, f64, f64)]) -> openchuck_types::mesh::TriangleMesh {
        let square = |y0: f64, y1: f64, z0: f64, z1: f64| [(y0, z0), (y1, z0), (y1, z1), (y0, z1)];
        ribs.iter().fold(
            openchuck_testkit::parts::prism(&square(-10.0, 10.0, -10.0, 10.0), 0.0, 40.0, 2),
            |part, r| {
                openchuck_testkit::parts::join(&[
                    part,
                    openchuck_testkit::parts::prism(&square(r.2, r.3, 10.0, 13.0), r.0, r.1, 2),
                ])
            },
        )
    }

    fn entry(style: EntryStyle, ramp_angle: f64) -> EntryParameters {
        EntryParameters {
            style,
            ramp_angle: Degrees(ramp_angle),
            ..EntryParameters::PLUNGE
        }
    }

    fn common(tolerance: f64) -> crate::params::CommonParameters {
        let mm = openchuck_types::units::Millimetres;
        crate::params::CommonParameters {
            tolerance: openchuck_types::units::Tolerance::new(mm(tolerance)).unwrap(),
            stepover: mm(1.0),
            stock_to_leave: mm(0.0),
            feed: openchuck_types::units::FeedRate(FAST),
            plunge_feed: openchuck_types::units::FeedRate(FAST),
            retract: crate::params::Retract::Clearance,
            approach_distance: mm(1.0),
        }
    }

    /// `run` with what joining needs, on `part`, with a plunge entry.
    fn joining_on<R>(
        part: &openchuck_types::mesh::TriangleMesh,
        run: impl FnOnce(Joining<'_>) -> R,
    ) -> R {
        let surface = crate::MeshSurface::new(part).unwrap();
        super::on_a_bar(&surface, |input| {
            run(Joining {
                input,
                common: common(0.01),
                entry: EntryParameters::PLUNGE,
                outside: None,
                entered: true,
                interrupted: &crate::params::Interrupted::default(),
            })
        })
    }

    /// [`on_top`] with each point at a height of its own, (X, Y, Z).
    fn over(at: &[(f64, f64, f64)]) -> Pass {
        let mut pass = on_top(&at.iter().map(|p| (p.0, p.1)).collect::<Vec<_>>());
        for (p, at) in pass.points.iter_mut().zip(at) {
            p.tip.z = at.2;
        }
        pass
    }

    /// `main` and one group `extra` that may go either way, with `e`.
    fn entered(e: &EntryParameters, main: Pass, extra: Vec<Pass>) -> Arranged {
        joining_on(&bar(&[]), |j| {
            let group = Group {
                passes: extra,
                either_way: true,
            };
            let j = Joining { entry: *e, ..j };
            arrange(BY_REGION, vec![main], vec![group], (rates(), FAST), Some(j))
        })
    }

    #[test]
    fn req_op_11_req_op_14_no_main_pass_is_left_for_a_link_steeper_than_the_ramp() {
        let main = |z: f64| over(&[(0.0, 0.0, z), (40.0, 0.0, z)]);
        let extra = |z: f64| vec![over(&[(20.0, 2.0, z), (21.0, 2.0, z)])];
        let plunge = entry(EntryStyle::Plunge, 3.0);
        // 1 mm lower and 2 mm away, in clear air: down on the way in, then,
        // for a pass over the main one, down on the way back.
        for (m, e) in [(11.0, 10.0), (10.0, 11.0)] {
            assert_eq!(entered(&plunge, main(m), extra(e)).passes.len(), 3);
            for style in [EntryStyle::Ramp, EntryStyle::Helix] {
                let at = |angle| {
                    entered(&entry(style, angle), main(m), extra(e))
                        .passes
                        .len()
                };
                assert_eq!(at(3.0), 2, "{style:?} {m} {e}");
                assert_eq!(at(45.0), 3, "{style:?} {m} {e}");
            }
        }
        // Level, a ramp is as good as a plunge.
        let ramp = entry(EntryStyle::Ramp, 3.0);
        assert_eq!(entered(&ramp, main(10.0), extra(10.0)).passes.len(), 3);
        // A whole turn goes in and out at one place, so down one way.
        let mut turn = over(&[(20.0, 2.0, 11.0), (21.0, 2.0, 11.0), (20.0, 2.0, 11.0)]);
        turn.points[2].a = Degrees(360.0);
        assert!(is_turn(&turn));
        let turns = |e| entered(e, main(10.0), vec![turn.clone()]).passes.len();
        assert_eq!((turns(&plunge), turns(&ramp)), (3, 2));
    }

    #[test]
    fn req_op_11_req_op_14_a_pair_is_cut_the_way_the_ramp_allows() {
        // Two passes out from the main one and back; between them the way
        // from `a` to `b` is up and the other way steeply down. Else the two
        // ways are as good, and the one given first is cut first.
        let a = over(&[(20.0, 1.0, 10.0), (20.0, 9.0, 10.0)]);
        let b = over(&[(21.0, 1.0, 10.0), (21.0, 9.0, 11.0)]);
        let a_first = |e: &EntryParameters, given: [&Pass; 2]| {
            let main = over(&[(0.0, 0.0, 10.0), (40.0, 0.0, 10.0)]);
            let out = entered(e, main, given.into_iter().cloned().collect());
            let at = |x: f64| {
                let is = |p: &Pass| p.points.iter().all(|c| c.tip.x == x && c.tip.y > 0.5);
                out.passes.iter().position(is).unwrap()
            };
            // One detour: the two follow each other.
            assert_eq!(at(20.0).abs_diff(at(21.0)), 1, "{:?}", out.passes);
            assert_eq!(out.passes.len(), 4);
            at(20.0) < at(21.0)
        };
        let plunge = entry(EntryStyle::Plunge, 3.0);
        assert!(a_first(&plunge, [&a, &b]) && !a_first(&plunge, [&b, &a]));
        let ramp = entry(EntryStyle::Ramp, 3.0);
        assert!(a_first(&ramp, [&a, &b]) && a_first(&ramp, [&b, &a]));
    }

    #[test]
    fn req_op_11_req_nfr_07_no_piece_of_a_main_pass_is_too_short_to_ramp_into() {
        // At a tolerance of 0.05 mm a ramp needs 0.5 mm to go back and forth
        // over, and an operation with a shorter pass is refused. Contours
        // beside the start, beside the end and 0.4 mm apart would leave
        // shorter pieces.
        let main = || on_top(&[(0.0, 0.0), (40.0, 0.0)]);
        let extra = || -> Vec<Pass> {
            [0.2, 20.0, 20.4, 20.8, 39.7]
                .iter()
                .map(|&x| on_top(&[(x, 1.0), (x, 1.4), (x + 0.05, 1.0)]))
                .collect()
        };
        let pieces = |style| {
            let out = joining_on(&bar(&[]), |j| {
                let j = Joining {
                    common: common(0.05),
                    entry: entry(style, 3.0),
                    ..j
                };
                let group = Group {
                    passes: extra(),
                    either_way: false,
                };
                arrange(
                    BY_REGION,
                    vec![main()],
                    vec![group],
                    (rates(), FAST),
                    Some(j),
                )
            });
            assert!(cuts_the_whole_main(&out));
            let main = |p: &&Pass| p.points[0].tip.y == 0.0;
            let long: Vec<f64> = out
                .passes
                .iter()
                .filter(main)
                .map(|p| xs(p).1 - xs(p).0)
                .collect();
            // Every contour is still cut, once.
            assert_eq!(out.passes.len() - long.len(), 5);
            long
        };
        assert!(pieces(EntryStyle::Plunge).iter().any(|l| *l < 0.5));
        let ramped = pieces(EntryStyle::Ramp);
        assert!(ramped.len() > 1, "{ramped:?}");
        assert!(ramped.iter().all(|l| *l >= 0.5), "{ramped:?}");
    }

    #[test]
    fn req_op_11_req_nfr_07_a_pass_no_helix_fits_into_is_not_made_by_joining() {
        // A helix of 2.25 mm goes down to the left of the cut, so it meets a
        // rib 3 mm to that side that the cut itself runs clear of.
        let main = || on_top(&[(0.0, 0.0), (40.0, 0.0)]);
        let passes = |style, extra: Pass, ribs: &[(f64, f64, f64, f64)]| {
            joining_on(&bar(ribs), |j| {
                let j = Joining {
                    entry: entry(style, 3.0),
                    ..j
                };
                let group = Group {
                    passes: vec![extra],
                    either_way: true,
                };
                let out = arrange(
                    BY_REGION,
                    vec![main()],
                    vec![group],
                    (rates(), FAST),
                    Some(j),
                );
                assert!(cuts_the_whole_main(&out));
                out.passes
            })
        };
        // The rib stands where the main pass would be gone on with.
        let short = || on_top(&[(20.0, -2.0), (21.0, -2.0)]);
        let rib = [(17.0, 24.0, 3.0, 5.0)];
        assert_eq!(passes(EntryStyle::Plunge, short(), &rib).len(), 3);
        assert_eq!(passes(EntryStyle::Helix, short(), &[]).len(), 3);
        assert_eq!(passes(EntryStyle::Helix, short(), &rib).len(), 2);
        // A contour cut from its other end, beside a rib there. Left as it
        // is, it starts in the open.
        let long = || on_top(&[(20.0, -2.0), (30.0, -2.0)]);
        let rib = [(28.0, 32.0, -7.0, -5.0)];
        let turned = passes(EntryStyle::Plunge, long(), &rib);
        assert_eq!((turned.len(), xs(&turned[1])), (3, (30.0, 20.0)));
        assert_eq!(passes(EntryStyle::Helix, long(), &[]).len(), 3);
        let left = passes(EntryStyle::Helix, long(), &rib);
        assert_eq!((left.len(), xs(&left[1])), (2, (20.0, 30.0)));
    }

    #[test]
    fn req_op_11_req_nfr_07_a_spiral_is_not_gone_on_with_where_no_ramp_fits() {
        // A spiral down a cone from 8 mm to 0.3 mm from the axis. A ramp may
        // go 10 turns' length: 26 mm down at the wide end at 3 degrees, 2 mm
        // where the tip is 0.7 mm out, with 10 mm of stock over it there.
        let cone = openchuck_testkit::parts::revolve(&[(0.0, 8.0), (40.0, 0.3)], 90);
        let rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
        let along = |at: &mut dyn Iterator<Item = (f64, f64)>| Pass {
            points: at
                .map(|(x, a)| {
                    let at = crate::rotary::AxisPosition {
                        along: x,
                        across: 0.0,
                        height: 8.0 - 7.7 * x / 40.0 + 0.04,
                    };
                    let tip = rotary.to_model(at, Degrees(a));
                    CutPoint {
                        tip,
                        a: Degrees(a),
                        contact: tip,
                    }
                })
                .collect(),
            ..Pass::default()
        };
        // Whether a contour from `x` on, `long`, is cut from within the spiral.
        let joins = |e: EntryParameters, x: f64, long: f64| {
            joining_on(&cone, |j| {
                let main = along(&mut (0..=3_900).map(|k| {
                    let x = f64::from(k) / 100.0;
                    (x, 360.0 * x)
                }));
                let extra = along(&mut [(x, 90.0), (x + long, 90.0)].into_iter());
                let group = Group {
                    passes: vec![extra],
                    either_way: true,
                };
                let j = Joining { entry: e, ..j };
                let out = arrange(BY_REGION, vec![main], vec![group], (rates(), FAST), Some(j));
                assert_eq!(j.interrupted.is_marked(), out.passes.len() > 2);
                out.passes.len() > 2
            })
        };
        let ramp = entry(EntryStyle::Ramp, 3.0);
        let plunge = entry(EntryStyle::Plunge, 3.0);
        assert!(joins(plunge, 4.0, 2.0) && joins(plunge, 38.0, 2.0));
        assert!(joins(ramp, 4.0, 2.0));
        assert!(!joins(ramp, 30.0, 2.0) && !joins(ramp, 38.0, 2.0));
        // With a steeper ramp there allowed the entry is made, so nothing
        // stands in the way, until its legs are shorter than the tool's
        // radius: that is a plunge, for which a tool that cannot cut straight
        // down is refused (TL-04). So is a plunge where no ramp fits, and a
        // ramp over a contour shorter than the radius.
        let steeper = EntryParameters {
            steeper_near_axis: true,
            ..ramp
        };
        let plunged = EntryParameters {
            allow_single_point_plunge: true,
            ..ramp
        };
        assert!(joins(steeper, 30.0, 2.0) && !joins(steeper, 38.0, 2.0));
        assert!(!joins(plunged, 30.0, 2.0) && !joins(plunged, 38.0, 2.0));
        assert!(joins(plunge, 4.0, 0.5) && !joins(ramp, 4.0, 0.5));
    }

    #[test]
    fn req_sim_08_the_notes_agree_where_only_some_passes_are_joined() {
        // One contour beside the main pass is joined. Another at X 10 is
        // not: its A is half a turn away, which at this feed takes longer
        // than the allowance, or it is out of a link's reach.
        let main = vec![
            on_top(&[(0.0, 0.0), (10.0, 0.0)]),
            on_top(&[(10.0, 0.0), (40.0, 0.0)]),
        ];
        let near = on_top(&[(20.0, 1.0), (21.0, 1.0)]);
        let notes = |feed: f64, y: f64, a: f64| {
            let mut other = on_top(&[(10.0, y), (10.0, y + 0.5)]);
            for p in &mut other.points {
                p.a = Degrees(a);
            }
            let out = joined_at(feed, &[], main.clone(), vec![near.clone(), other], true);
            assert_eq!(out.notes.len(), 2, "{:?}", out.notes);
            assert!(out.notes[0].text.contains("cuts 1 pass of the 2 at faces"));
            out.notes[1].text.clone()
        };
        let kept = notes(1.0e6, 0.0, 180.0);
        assert!(kept.contains("are cut after the main passes"), "{kept}");
        assert!(kept.starts_with("the other turns at faces"), "{kept}");
        let moved = notes(FAST, 9.0, 0.0);
        assert!(moved.contains("are cut beside the passes of"), "{moved}");
        assert!(moved.starts_with("the other turns at faces"), "{moved}");
    }

    #[test]
    fn req_op_14_req_op_12_no_main_pass_is_left_over_a_held_region() {
        // The assembly lifts over what holds the part.
        let main = || on_top(&[(0.0, 0.0), (19.0, 0.0)]);
        let extra = || vec![on_top(&[(21.0, 0.5), (21.0, 1.0)])];
        let with = |keep_out: &[(f64, f64)]| {
            joining_on(&bar(&[]), |j| {
                let input = StrategyInput {
                    keep_out,
                    ..*j.input
                };
                let j = Joining { input: &input, ..j };
                let group = Group {
                    passes: extra(),
                    either_way: true,
                };
                arrange(
                    BY_REGION,
                    vec![main()],
                    vec![group],
                    (rates(), FAST),
                    Some(j),
                )
                .notes
            })
        };
        let joined = |n: &[Notice]| n.iter().any(|n| n.text.contains("from within"));
        assert!(joined(&with(&[])));
        assert!(!joined(&with(&[(19.5, 20.5)])));
    }

    #[test]
    fn req_op_11_req_op_14_only_an_entry_that_may_stay_down_joins() {
        use crate::Strategy;
        // A tangent arc keeps its own way in to every pass, so every link
        // lifts, in each strategy that has a pass order.
        let strategies: [&dyn Strategy; 3] = [
            &crate::HelicalFinishing,
            &crate::SimultaneousFinishing,
            &crate::RestMachining,
        ];
        for strategy in strategies {
            for style in EntryStyle::ALL {
                for height in ["low", "retract"] {
                    let text = |t: &str| crate::ParameterValue::Text(t.to_owned());
                    let number = |n: &str| (n.to_owned(), crate::ParameterValue::Number(1.0));
                    let values = [
                        number(crate::params::names::STEPOVER),
                        number(crate::params::names::FEED),
                        number(crate::params::names::PLUNGE_FEED),
                        (crate::params::names::ENTRY.to_owned(), text(style.name())),
                        (
                            crate::axial::parameter::LINK_HEIGHT.to_owned(),
                            text(height),
                        ),
                    ]
                    .into();
                    let p = strategy.resolve_parameters(&values).unwrap();
                    let asked = joining_on(&bar(&[]), |j| {
                        Joining::asked(&p, j.input, 0.0, None).unwrap().is_some()
                    });
                    let want = style != EntryStyle::Lead && height == "low";
                    assert_eq!(asked, want, "{} {style:?} {height}", strategy.name());
                }
            }
        }
    }

    /// A pass on the bar's top through `at`, (X, Y).
    fn on_top(at: &[(f64, f64)]) -> Pass {
        Pass {
            points: at
                .iter()
                .map(|&(x, y)| {
                    let tip = Point3::new(x, y, 10.0);
                    CutPoint {
                        tip,
                        a: Degrees(0.0),
                        contact: tip,
                    }
                })
                .collect(),
            ..Pass::default()
        }
    }

    /// `main` and one group `extra` by region on the bar with `ribs`.
    fn joined(
        ribs: &[(f64, f64, f64, f64)],
        main: Vec<Pass>,
        extra: Vec<Pass>,
        either_way: bool,
    ) -> Arranged {
        joined_at(FAST, ribs, main, extra, either_way)
    }

    /// [`joined`] with the cutting at `feed`.
    fn joined_at(
        feed: f64,
        ribs: &[(f64, f64, f64, f64)],
        main: Vec<Pass>,
        extra: Vec<Pass>,
        either_way: bool,
    ) -> Arranged {
        joining_on(&bar(ribs), |j| {
            let group = Group {
                passes: extra,
                either_way,
            };
            arrange(BY_REGION, main, vec![group], (rates(), feed), Some(j))
        })
    }

    fn xs(p: &Pass) -> (f64, f64) {
        (p.points[0].tip.x, p.points[p.points.len() - 1].tip.x)
    }

    /// Whether the passes along `y` 0 cut all of X 0 to 40, whole and in one
    /// direction, moves made twice allowed.
    fn cuts_the_whole_main(out: &Arranged) -> bool {
        let mut to = 0.0;
        for p in out.passes.iter().filter(|p| p.points[0].tip.y == 0.0) {
            let (a, b) = xs(p);
            if a > to + 1e-9 || p.points.windows(2).any(|w| w[1].tip.x < w[0].tip.x) {
                return false;
            }
            to = b;
        }
        (to - 40.0).abs() < 1e-9
    }

    #[test]
    fn req_op_14_req_op_12_an_extra_pass_is_cut_from_within_the_main_pass() {
        // Out to Y 3 and back 1 mm further on: its two ends are beside the
        // main pass, near X 20, in the middle of a 40 mm move.
        let main = vec![Pass {
            helical_pass_start: true,
            ..on_top(&[(0.0, 0.0), (40.0, 0.0)])
        }];
        let extra = on_top(&[(20.0, 1.0), (20.0, 4.0), (21.0, 4.0), (21.0, 1.0)]);
        let out = joined(&[], main.clone(), vec![extra.clone()], true);
        assert_eq!(out.passes.len(), 3, "{:?}", out.passes);
        // The main pass is left and gone on with beside the extra pass, not
        // at either of its ends, and all of it is still cut.
        assert!((xs(&out.passes[0]).1 - 20.5).abs() < 1.0);
        assert!((xs(&out.passes[2]).0 - 20.5).abs() < 1.0);
        assert!(cuts_the_whole_main(&out));
        let mut back = extra.points.clone();
        back.reverse();
        let cut = &out.passes[1].points;
        assert!(*cut == extra.points || *cut == back);
        // Only the first piece starts the traversal: the others would lift
        // for the controller's A counter (decision record 0247).
        let starts: Vec<bool> = out.passes.iter().map(|p| p.helical_pass_start).collect();
        assert_eq!(starts, [true, false, false]);
        // The user is told (SIM-08).
        assert!(
            out.notes[0].text.contains("cuts 1 pass of the 1 at faces"),
            "{:?}",
            out.notes
        );
        // Where every link lifts, no main pass is interrupted.
        let lifted = arrange_passes(BY_REGION, main, vec![vec![extra]], rates(), FEED);
        assert_eq!(lifted.len(), 2);
    }

    #[test]
    fn req_op_14_req_op_12_a_contour_is_left_for_at_one_end_and_come_back_from_at_the_other() {
        // 13 mm along the main pass: no one place on it is within a link's
        // reach (6 mm) of both ends.
        let extra = on_top(&[(14.0, 1.0), (27.0, 1.0)]);
        let main = || vec![on_top(&[(0.0, 0.0), (40.0, 0.0)])];
        let out = joined(&[], main(), vec![extra.clone()], true);
        // At a slow feed the moves cut twice take longer than a lift, and
        // the main pass is not left for it.
        let slow = joined_at(100.0, &[], main(), vec![extra.clone()], true);
        assert_eq!(slow.passes.len(), 2, "{:?}", slow.passes);
        assert_eq!(out.passes.len(), 3, "{:?}", out.passes);
        // The main pass goes on past it, the tool cuts it backwards and goes
        // on from near its start: a few millimetres are cut twice, none left.
        let (left, resumed) = (xs(&out.passes[0]).1, xs(&out.passes[2]).0);
        assert!(left > resumed, "{left} {resumed}");
        assert_eq!(xs(&out.passes[1]), (27.0, 14.0));
        assert!(cuts_the_whole_main(&out));
        // A pass that must keep its direction is never turned round (OP-15).
        let kept = joined(&[], main(), vec![extra], false);
        let own = kept.passes.iter().find(|p| p.points[0].tip.y != 0.0);
        assert_eq!(xs(own.unwrap()), (14.0, 27.0));
        assert!(cuts_the_whole_main(&kept));
    }

    #[test]
    fn req_op_14_two_contours_side_by_side_are_cut_down_one_and_back_along_the_other() {
        // Each leads 9 mm away from the main pass, where no link reaches
        // back from: alone, neither could be cut without lifting.
        let extra = vec![
            on_top(&[(20.0, 1.0), (20.0, 10.0)]),
            on_top(&[(20.8, 10.0), (20.8, 1.0)]),
        ];
        let main = vec![on_top(&[(0.0, 0.0), (40.0, 0.0)])];
        let alone = joined(&[], main.clone(), extra[..1].to_vec(), true);
        assert_eq!(alone.passes.len(), 2, "{:?}", alone.passes);
        let out = joined(&[], main, extra, true);
        assert_eq!(out.passes.len(), 4, "{:?}", out.passes);
        let ends = |p: &Pass| (p.points[0].tip.y, p.points[p.points.len() - 1].tip.y);
        assert_eq!(ends(&out.passes[1]), (1.0, 10.0));
        assert_eq!(ends(&out.passes[2]), (10.0, 1.0));
        assert!(cuts_the_whole_main(&out));
    }

    #[test]
    fn req_op_12_req_nfr_12_a_pass_behind_a_wall_is_not_joined() {
        // The wall stands 3 mm over the top, between the main pass and the
        // extra one, along all of the bar.
        let extra = on_top(&[(20.0, 5.0), (21.0, 5.0)]);
        let main = vec![on_top(&[(0.0, 0.0), (40.0, 0.0)])];
        assert_eq!(
            joined(&[], main.clone(), vec![extra.clone()], true)
                .passes
                .len(),
            3
        );
        let out = joined(
            &[(0.0, 40.0, 2.0, 3.0)],
            main.clone(),
            vec![extra.clone()],
            true,
        );
        assert_eq!(out.passes, vec![main[0].clone(), extra]);
        assert!(!out.notes.iter().any(|n| n.text.contains("from within")));
    }

    #[test]
    fn req_op_14_req_op_12_no_main_pass_is_left_for_an_end_no_link_may_reach() {
        // The far end stands 0.05 mm in the part, five times the tolerance:
        // the assembly refuses any link to it, so leaving the main pass for
        // it would only add a lift.
        let main = || vec![on_top(&[(0.0, 0.0), (40.0, 0.0)])];
        let mut extra = on_top(&[(20.0, 1.0), (21.0, 1.0)]);
        assert_eq!(
            joined(&[], main(), vec![extra.clone()], true).passes.len(),
            3
        );
        extra.points[1].tip.z -= 0.05;
        assert_eq!(
            joined(&[], main(), vec![extra.clone()], true).passes.len(),
            2
        );
        // Nor for a whole turn that stands so all round.
        let mut turn = on_top(&[(20.0, 1.0), (21.0, 1.0), (20.0, 1.0)]);
        turn.points[2].a = Degrees(360.0);
        assert!(is_turn(&turn));
        assert_eq!(
            joined(&[], main(), vec![turn.clone()], false).passes.len(),
            3
        );
        for p in &mut turn.points {
            p.tip.z -= 0.05;
        }
        assert_eq!(joined(&[], main(), vec![turn], false).passes.len(), 2);
    }

    #[test]
    fn req_op_15_a_turn_starts_where_the_main_pass_comes_by() {
        // Eight points round, starting on the far side from A 90.
        let t = turn(10.0, 0.0);
        let from = turn_from(&t, 3);
        assert!(is_turn(&t) && is_turn(&from));
        assert_eq!(from.points.len(), t.points.len());
        assert_eq!(from.points[0], t.points[3]);
        // The same way round all the way, a whole turn in all.
        assert!(from.points.windows(2).all(|w| w[1].a.0 > w[0].a.0));
        let round = from.points[from.points.len() - 1].a.0 - from.points[0].a.0;
        assert!((round - 360.0).abs() < 1e-9);
        assert!(!is_turn(&pass(0.0, 0.0, 0.0, 300.0)));
        // Joined, it is cut from the main pass's own angle there: a main
        // pass that stands at A 90 while a turn at A 0 to 360 is asked for.
        let round_bar = openchuck_testkit::parts::revolve(&[(0.0, 10.0), (40.0, 10.0)], 180);
        let at = |x: f64, a: f64| {
            let rotary = RotaryMapping::of_profile(&MachineProfile::example_x_rotary());
            let tip = rotary.to_model(
                crate::rotary::AxisPosition {
                    along: x,
                    across: 0.0,
                    height: 10.0,
                },
                Degrees(a),
            );
            CutPoint {
                tip,
                a: Degrees(a),
                contact: tip,
            }
        };
        let whole = Pass {
            points: (0..=36).map(|k| at(20.0, 10.0 * f64::from(k))).collect(),
            ..Pass::default()
        };
        let main = Pass {
            points: vec![at(0.0, 90.0), at(40.0, 90.0)],
            ..Pass::default()
        };
        let out = joining_on(&round_bar, |j| {
            let group = Group {
                passes: vec![whole],
                either_way: false,
            };
            arrange(BY_REGION, vec![main], vec![group], (rates(), FEED), Some(j))
        });
        assert_eq!(out.passes.len(), 3, "{:?}", out.passes);
        let cut = &out.passes[1].points;
        assert!((cut[0].a.0 - 90.0).abs() < 1e-9 && (cut[36].a.0 - 450.0).abs() < 1e-9);
    }

    #[test]
    fn req_op_14_passes_that_cannot_be_joined_go_beside_their_region_in_runs() {
        // Three passes far from the main one: two near each other, one not.
        let far = |x: f64| on_top(&[(x, 9.0), (x + 1.0, 9.0)]);
        let runs = runs(vec![far(2.0), far(4.0), far(30.0)], 6.0);
        let counts: Vec<usize> = runs.iter().map(Vec::len).collect();
        assert_eq!(counts, [2, 1]);
    }

    #[test]
    fn req_nfr_07_joining_with_a_bad_feed_or_no_points_changes_nothing() {
        let main = vec![on_top(&[(0.0, 0.0), (40.0, 0.0)])];
        let extra = on_top(&[(20.0, 1.0), (21.0, 1.0)]);
        joining_on(&bar(&[]), |j| {
            for feed in [0.0, f64::NAN] {
                let group = Group {
                    passes: vec![extra.clone()],
                    either_way: true,
                };
                let out = arrange(
                    BY_REGION,
                    main.clone(),
                    vec![group],
                    (rates(), feed),
                    Some(j),
                );
                assert_eq!(out.passes.len(), 2);
            }
            let group = Group {
                passes: vec![Pass::default(), on_top(&[(5.0, 1.0)])],
                either_way: true,
            };
            let out = arrange(
                BY_REGION,
                main.clone(),
                vec![group],
                (rates(), FEED),
                Some(j),
            );
            assert_eq!(out.passes.len(), 3);
        });
    }
}
