// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lowest tool tip (OP-30; decision record 0772; issue #1309).
//!
//! An operation of any strategy can set the lowest point its tool tip may
//! reach, in millimetres in machine Z from the rotary axis (negative below
//! it). The shared services apply it once, to the strategy's passes before
//! they are assembled: every cut point whose tip would be lower is lifted
//! along the tool axis to the limit.
//!
//! **Keeping the surface** (the owner's answer to Q-138). Where the point's
//! contact is on a straight piece of the tool's profile (the taper of a
//! tapered tool, the side of a cylindrical one) and stays on it after the
//! lift, the tool also moves across its axis so it slides along that
//! piece's own line: the contact stays on the tool with the same normal, so
//! the same surface point is still cut, at the same height. The moved tool
//! and every move to and from it are checked against the part as the
//! strategies place their points (the tool dropped along its axis touches
//! no higher than its tip, within the tolerance; with leave zones, each
//! zone's grown tool on its own surface); where a check fails, the
//! point is lifted only. Where the tip's own shape (a ball, a corner radius,
//! a flat end) does the cutting, no slide keeps the surface.
//!
//! **Lifting only.** A point that is not kept is lifted, with its contact
//! point, and needs no check: the tool is always along machine Z, so a lift
//! moves the whole tool straight up, away from where it touched; and under
//! the monotone rule of the tool profile (decision record 0014) no tool gets
//! narrower going up, so no part of it moves into material it was not
//! already clear of. A lifted point no longer touches the surface: where it
//! is lifted by more than the operation's tolerance, the material it would
//! have cut is left, and those places are reported as unreached areas with a
//! warning.
//!
//! Off, the passes are returned unchanged, so an operation saved before the
//! setting existed keeps its program byte for byte (GC-07).

use crate::assemble::{MAX_UNREACHED_POINTS, Unreached, UnreachedReason};
use crate::cutter::ToolLine;
use crate::notice::{Level, Notice, topic};
use crate::params::{ParameterKind, ParameterSpec, Parameters, Unit};
use crate::simultaneous::hidden::{ShankDisc, shank_disc};
use crate::strategy::{LeaveZone, Pass, StrategyInput};
use crate::surface::SurfaceSource;
use crate::wrap_fit::ZoneFit;
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::tool::profile::RevolvedProfile;
use openchuck_types::units::Degrees;

/// The names of the Lowest tip settings.
pub mod parameter {
    /// Hold the tip at or above the lowest tip Z: on or off.
    pub const LIMIT_TIP_Z: &str = "limit_tip_z";
    /// The lowest point the tool tip may reach, in millimetres in machine Z
    /// from the rotary axis (negative below it).
    pub const LOWEST_TIP_Z: &str = "lowest_tip_z";
}

/// The Lowest tip settings, among the common parameters of every strategy.
pub(crate) fn specs() -> Vec<ParameterSpec> {
    vec![
        ParameterSpec {
            name: parameter::LIMIT_TIP_Z.to_owned(),
            label: "Limit tip depth".to_owned(),
            description: "Keep the tool tip at or above the Lowest tip Z. Where a pass would \
                          take it lower, the tool is lifted to that height; where its tapered or \
                          straight side was cutting, it also moves sideways so that side keeps \
                          cutting the same surface, checked clear of the part. Where the tip \
                          itself was cutting, the material left is listed in a warning. Use it \
                          to keep the holder and collet of a long or tapered tool away from the \
                          stock."
                .to_owned(),
            kind: ParameterKind::Flag { default: false },
        },
        ParameterSpec {
            name: parameter::LOWEST_TIP_Z.to_owned(),
            label: "Lowest tip Z".to_owned(),
            description: "The lowest point the tool tip may reach while Limit tip depth is on, \
                          measured in machine Z from the rotary axis: 0 is the axis's height, \
                          a negative value is below it. The same at every A."
                .to_owned(),
            kind: ParameterKind::Number {
                unit: Unit::Millimetres,
                min: None,
                min_exclusive: false,
                max: None,
                default: Some(0.0),
            },
        },
    ]
}

/// The lowest tip Z the operation sets, or `None` when Limit tip depth is
/// off.
pub(crate) fn limit(parameters: &Parameters) -> crate::Result<Option<f64>> {
    if !parameters.flag(parameter::LIMIT_TIP_Z).unwrap_or(false) {
        return Ok(None);
    }
    parameters.number(parameter::LOWEST_TIP_Z).map(Some)
}

/// A stretch of one pass whose points were lifted by more than the
/// tolerance.
struct Stretch {
    lo: [f64; 3],
    hi: [f64; 3],
    x: (f64, f64),
    /// The A angles of its points, in 0..360, for the arc they span.
    angles: Vec<f64>,
    length: f64,
    lift: f64,
    /// How wide the stretch is across its path: the stepover, or for a
    /// stretch of a flank's contact line, the length of line left.
    width: f64,
    points: Vec<openchuck_types::geometry::Point3>,
}

impl Stretch {
    fn near(&self, other: &Self, gap: f64) -> bool {
        (0..3).all(|k| {
            self.lo
                .get(k)
                .zip(other.hi.get(k))
                .is_some_and(|(l, h)| *l <= h + gap)
                && other
                    .lo
                    .get(k)
                    .zip(self.hi.get(k))
                    .is_some_and(|(l, h)| *l <= h + gap)
        })
    }

    fn absorb(&mut self, other: Self) {
        for k in 0..3 {
            if let (Some(l), Some(h), Some(ol), Some(oh)) = (
                self.lo.get(k).copied(),
                self.hi.get(k).copied(),
                other.lo.get(k).copied(),
                other.hi.get(k).copied(),
            ) {
                if let Some(slot) = self.lo.get_mut(k) {
                    *slot = l.min(ol);
                }
                if let Some(slot) = self.hi.get_mut(k) {
                    *slot = h.max(oh);
                }
            }
        }
        self.x = (self.x.0.min(other.x.0), self.x.1.max(other.x.1));
        self.angles.extend(other.angles);
        self.length += other.length;
        self.lift = self.lift.max(other.lift);
        self.width = self.width.max(other.width);
        self.points.extend(other.points);
    }
}

/// What applying the limit made of an operation's passes.
pub(crate) struct Applied {
    /// The passes, with every tip at or above the limit.
    pub passes: Vec<Pass>,
    /// Where a lift of more than the tolerance leaves material, largest
    /// first.
    pub unreached: Vec<Unreached>,
    /// The warning that lists them, when there are any.
    pub warning: Option<Notice>,
}

/// How one cut point stands against the limit.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Plan {
    /// At or above the limit: unchanged.
    Untouched,
    /// Lifted along the tool axis by the amount, no longer touching where
    /// it touched.
    Lifted(f64),
    /// Lifted by the amount and moved across the tool axis by the vector, so
    /// the same straight flank of the tool still touches the same point of
    /// the part (a vector of zero for a straight side, which a lift alone
    /// keeps touching).
    Kept(f64, Vec3, Option<Left>),
}

/// The lower end of a flank's contact line that the lift leaves above the
/// flank's own lower end: a tool lifted by `lift` along its own flank still
/// cuts the line, but not the part of it that slides off the flank's lower
/// end onto the tip.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Left {
    /// How much of the line, in height along the tool axis, is left.
    height: f64,
    /// From the contact point to the middle of the part left.
    to: Vec3,
    /// The length of the part left, along the line.
    length: f64,
}

/// What a strategy adds to how the limit is applied to its passes.
#[derive(Default)]
pub(crate) struct Extras<'a> {
    /// For a strategy whose cut is a line along the flank (swarf): for each
    /// pass, for each point, half the height of that line along the tool
    /// axis, about the contact point. Empty: every cut is a point.
    pub lines: &'a [Vec<f64>],
    /// Surfaces besides the part that a slid tool must stay clear of: the
    /// avoid, check and watched sets and the faces next to the selection.
    pub guards: Vec<&'a dyn SurfaceSource>,
    /// The operation's stock to leave: a slid tool is checked grown by it,
    /// so it cuts none of the allowance. With `zones`, it applies to the
    /// guard surfaces only.
    pub leave: f64,
    /// Parts of the surface with their own stock to leave (leave zones).
    /// Where there are any, they take the part's place in the check, as they
    /// do when the strategy places a point: each zone's surface with the tool
    /// grown by that zone's amount.
    pub zones: &'a [LeaveZone<'a>],
    /// How far the contact is from the tool's own surface, along the surface
    /// normal: the stock to leave of a strategy whose contact is on the bare
    /// face (swarf).
    pub contact_offset: f64,
}

/// What proves a slid tool clear: the tool grown by the stock to leave
/// dropped on the part (or on each leave zone, grown by its own amount) and
/// on the guard surfaces, and the held regions.
struct Guard<'a> {
    input: &'a StrategyInput<'a>,
    tolerance: f64,
    leave: f64,
    /// The tool grown by `leave`; `None` where it cannot be grown (a slid
    /// pose cannot then be proven, so none is kept).
    grown: Option<RevolvedProfile>,
    /// The leave zones, each with its grown tool; empty for the whole part
    /// with `leave`, `None` where a zone's tool cannot be grown.
    zones: Option<Vec<ZoneFit<'a>>>,
    guards: &'a [&'a dyn SurfaceSource],
}

impl<'a> Guard<'a> {
    fn new(
        input: &'a StrategyInput<'a>,
        tolerance: f64,
        leave: f64,
        zones: &[LeaveZone<'a>],
        guards: &'a [&'a dyn SurfaceSource],
    ) -> Self {
        Self {
            input,
            tolerance,
            leave,
            grown: crate::cutter::grow_profile(input.tool, leave).ok(),
            zones: crate::wrap_fit::zone_fits(zones, input.tool).ok(),
            guards,
        }
    }
}

impl Guard<'_> {
    /// Whether a tip at `x` along X, or a move over `lo..=hi`, reaches into
    /// a held region.
    fn held(&self, lo: f64, hi: f64) -> bool {
        !self.input.keep_out.is_empty()
            && crate::strategy::held_end(
                self.input.keep_out,
                crate::strategy::part_middle(self.input),
                lo,
                hi,
            )
            .is_some()
    }
}

/// Lifts every cut point of `passes` whose tip is below `limit` in machine Z
/// to it, keeps cutting the surface where the tool's straight flank cut it
/// and the moved tool is proven clear of the part, and reports where the
/// rest leaves material (lifts of more than `tolerance`). `stepover` sizes
/// the areas reported.
///
/// `lines` is for a strategy whose cut is a line along the flank, not a
/// point (swarf): for each pass, for each point, half the height of that
/// line along the tool axis, measured about the contact point. A flank that
/// is slid along itself still cuts the line, but its lower part slides off
/// the flank's lower end; that part is reported as left. An empty slice, or
/// a point with no entry, is a point cut.
pub(crate) fn apply(
    passes: Vec<Pass>,
    input: &StrategyInput<'_>,
    limit: f64,
    tolerance: f64,
    stepover: f64,
    extras: Extras<'_>,
) -> Applied {
    let guard = Guard::new(input, tolerance, extras.leave, extras.zones, &extras.guards);
    let lines = extras.lines;
    let contact_offset = extras.contact_offset;
    // Each pass is planned alone, so the result is the same at any thread
    // count (NFR-06).
    let numbered: Vec<(usize, &Pass)> = passes.iter().enumerate().collect();
    let planned: Vec<(Vec<Plan>, Vec<f64>)> =
        crate::parallel::map_each_in_order(&numbered, |(n, pass)| {
            let halves = lines.get(*n).map_or(&[][..], Vec::as_slice);
            let plans = plan_pass(pass, &guard, limit, halves, contact_offset);
            (plans, halves.to_vec())
        });
    let mut stretches: Vec<Stretch> = Vec::new();
    let mut out = Vec::with_capacity(planned.len());
    for (pass, (plans, halves)) in passes.into_iter().zip(planned) {
        let mut open: Option<Stretch> = None;
        let mut previous: Option<Point3> = None;
        for (i, (point, plan)) in pass.points.iter().zip(&plans).enumerate() {
            let half = halves.get(i).copied().unwrap_or(0.0);
            // Where the part is left uncut, and by how much: a lifted point
            // leaves the surface where the tool touched it; a kept point on
            // a line leaves the part of the line below the flank's end.
            let left = match *plan {
                Plan::Lifted(lift) if lift > tolerance => {
                    let width = if half > 0.0 { 2.0 * half } else { stepover };
                    Some((point.contact, lift, width))
                }
                Plan::Kept(_, _, Some(l)) if l.height > tolerance => {
                    Some((point.contact + l.to, l.height, l.length))
                }
                _ => None,
            };
            match left {
                Some((contact, amount, width)) => {
                    let step = previous.map_or(0.0, |p| (contact - p).length());
                    let c = [contact.x, contact.y, contact.z];
                    let s = open.get_or_insert_with(|| Stretch {
                        lo: c,
                        hi: c,
                        x: (contact.x, contact.x),
                        angles: Vec::new(),
                        length: 0.0,
                        lift: 0.0,
                        width: 0.0,
                        points: Vec::new(),
                    });
                    for (k, v) in c.iter().enumerate() {
                        if let Some(l) = s.lo.get_mut(k) {
                            *l = l.min(*v);
                        }
                        if let Some(h) = s.hi.get_mut(k) {
                            *h = h.max(*v);
                        }
                    }
                    s.x = (s.x.0.min(contact.x), s.x.1.max(contact.x));
                    s.angles.push(point.a.0.rem_euclid(TURN));
                    if s.points.is_empty() {
                        s.length = 0.0;
                    } else {
                        s.length += step;
                    }
                    s.lift = s.lift.max(amount);
                    s.width = s.width.max(width);
                    s.points.push(contact);
                    previous = Some(contact);
                }
                None => {
                    if let Some(s) = open.take() {
                        stretches.push(s);
                    }
                    previous = Some(point.contact);
                }
            }
        }
        if let Some(s) = open.take() {
            stretches.push(s);
        }
        out.push(moved(&pass, &plans, input));
    }
    let unreached = areas(stretches, stepover);
    let warning = warning(&unreached, limit);
    Applied {
        passes: out,
        unreached,
        warning,
    }
}

/// `pass` with each point moved as its plan says: lifted along the tool
/// axis, with its contact point where it is lifted only, and also moved
/// across the axis where it is kept, its contact point staying on the part.
fn moved(pass: &Pass, plans: &[Plan], input: &StrategyInput<'_>) -> Pass {
    let mut pass = pass.clone();
    for (point, plan) in pass.points.iter_mut().zip(plans) {
        let up = |lift: f64| input.rotary.tool_axis(point.a).get() * lift;
        match *plan {
            Plan::Untouched => {}
            Plan::Lifted(lift) => {
                point.tip = point.tip + up(lift);
                point.contact = point.contact + up(lift);
            }
            Plan::Kept(lift, across, _) => point.tip = point.tip + up(lift) + across,
        }
    }
    pass
}

/// Each point's plan. A point below the limit by more than the tolerance
/// whose contact is on a straight flank of the tool that the lift leaves
/// it on is kept where the moved tool is proven clear of the part, and so
/// is every move to and from it; any other point below the limit is
/// lifted, which needs no proof (see the module's text).
fn plan_pass(
    pass: &Pass,
    guard: &Guard<'_>,
    limit: f64,
    halves: &[f64],
    contact_offset: f64,
) -> Vec<Plan> {
    let (input, tolerance) = (guard.input, guard.tolerance);
    let mut plans: Vec<Plan> = pass
        .points
        .iter()
        .enumerate()
        .map(|(i, point)| {
            let lift = limit - input.rotary.to_axis(point.tip, point.a).height;
            if lift <= 0.0 {
                return Plan::Untouched;
            }
            if lift <= tolerance {
                return Plan::Lifted(lift);
            }
            let axis = input.rotary.tool_axis(point.a);
            let Some(shift) = flank_shift(
                input.tool,
                point.tip,
                axis.get(),
                point.contact,
                lift,
                tolerance,
                halves.get(i).copied().unwrap_or(0.0),
                contact_offset,
            ) else {
                return Plan::Lifted(lift);
            };
            let across = shift.across;
            let tip = point.tip + axis.get() * lift + across;
            if across.length() > 0.0
                && (guard.held(tip.x, tip.x) || !pose_clear(guard, tip, point.tip, axis))
            {
                return Plan::Lifted(lift);
            }
            Plan::Kept(lift, across, shift.left)
        })
        .collect();
    // A move with a moved end is proven; where it is not, its moved ends
    // are lifted instead, and the moves beside them proven again, until
    // every move with a moved end is proven. Each round only lifts, so it
    // ends.
    let tip = |i: usize, plans: &[Plan]| -> Option<(Point3, Degrees, bool)> {
        let point = pass.points.get(i)?;
        let up = |lift: f64| input.rotary.tool_axis(point.a).get() * lift;
        Some(match *plans.get(i)? {
            Plan::Untouched => (point.tip, point.a, false),
            Plan::Lifted(lift) => (point.tip + up(lift), point.a, false),
            Plan::Kept(lift, across, _) => (
                point.tip + up(lift) + across,
                point.a,
                across.length() > 0.0,
            ),
        })
    };
    let mut proven = vec![false; pass.points.len().saturating_sub(1)];
    loop {
        let mut changed = false;
        for i in 0..proven.len() {
            let (Some(a), Some(b)) = (tip(i, &plans), tip(i + 1, &plans)) else {
                continue;
            };
            if !(a.2 || b.2) || proven.get(i).copied().unwrap_or(true) {
                continue;
            }
            let was = |k: usize| pass.points.get(k).map(|p| (p.tip, p.a));
            let (Some(w0), Some(w1)) = (was(i), was(i + 1)) else {
                continue;
            };
            if move_clear(guard, (w0, w1), (a.0, a.1), (b.0, b.1)) {
                if let Some(slot) = proven.get_mut(i) {
                    *slot = true;
                }
                continue;
            }
            for (j, end) in [(i, a), (i + 1, b)] {
                if end.2
                    && let Some(plan) = plans.get_mut(j)
                    && let Plan::Kept(lift, _, _) = *plan
                {
                    *plan = Plan::Lifted(lift);
                    changed = true;
                    // The moves beside it are proven again.
                    for k in [j.wrapping_sub(1), j] {
                        if let Some(slot) = proven.get_mut(k) {
                            *slot = false;
                        }
                    }
                }
            }
        }
        if !changed {
            return plans;
        }
    }
}

/// How the tool moves to keep a flank's contact, and what that leaves.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Shift {
    /// How far across the tool axis it moves.
    across: Vec3,
    /// The part of a contact line the move leaves uncut, if any.
    left: Option<Left>,
}

/// How far across the tool axis the tool at `tip` along `axis` must move,
/// once lifted by `lift`, for the straight piece of its profile that touches
/// `contact` to touch it still: the tool slides along that piece's own line,
/// which keeps the point on it with the same normal, so the same surface is
/// cut. Lifting by `lift` along the axis takes the tool `lift` times the
/// piece's slope (its widening per millimetre of height) across, towards the
/// contact. `None` where the contact is not on a straight piece within
/// `tolerance`, the piece is flat (the tool's end), or the lift would carry
/// the contact past the piece's lower end onto the tip: there the tip's own
/// shape cuts, and no slide keeps that surface.
///
/// `half` is half the height, along the axis, of the line the flank cuts
/// about `contact` (zero for a point). The slide keeps the whole of that line
/// on the piece's own line, but the tool has moved up along it, so the part
/// of the line that was within `lift` of the piece's lower end slides off it
/// onto the tip: that part is [`Shift::left`]. The move is kept while any
/// of the line stays on the piece.
#[allow(clippy::too_many_arguments)]
fn flank_shift(
    profile: &openchuck_types::tool::profile::RevolvedProfile,
    tip: Point3,
    axis: Vec3,
    contact: Point3,
    lift: f64,
    tolerance: f64,
    half: f64,
    offset: f64,
) -> Option<Shift> {
    use openchuck_types::tool::profile::ProfilePiece;
    let w0 = contact - tip;
    let h0 = w0.dot(axis);
    let radial0 = w0 - axis * h0;
    let rho0 = radial0.length();
    if rho0 <= f64::EPSILON {
        return None;
    }
    let near = tolerance.max(1e-6);
    profile.pieces().iter().find_map(|piece| {
        let ProfilePiece::Line { start, end } = *piece else {
            return None;
        };
        let (s, e) = (
            (start.radius.0, start.height.0),
            (end.radius.0, end.height.0),
        );
        let ((r0, z0), (r1, z1)) = if s.1 <= e.1 { (s, e) } else { (e, s) };
        if z1 - z0 <= f64::EPSILON {
            return None;
        }
        let slope = (r1 - r0) / (z1 - z0);
        // A contact on the bare face stands `offset` off the tool's own
        // surface, along its outward normal here.
        let out = (radial0 * (1.0 / rho0) - axis * slope) * (1.0 / slope.hypot(1.0));
        let w = w0 - out * offset;
        let h = w.dot(axis);
        let radial = w - axis * h;
        let rho = radial.length();
        if rho <= f64::EPSILON {
            return None;
        }
        let on = h >= z0 - near && h <= z1 + near && (r0 + slope * (h - z0) - rho).abs() <= near;
        // The top of the line must stay on the piece.
        if !on || h + half - lift < z0 {
            return None;
        }
        // What of the line slides off the lower end: from its lower end
        // up to the end of the piece.
        let height = (z0 - (h - half - lift)).clamp(0.0, 2.0 * half);
        let left = (half > 0.0 && height > near).then(|| {
            let down = half - 0.5 * height;
            Left {
                height,
                to: -(axis * down) - radial * (slope * down / rho),
                length: height * slope.hypot(1.0),
            }
        });
        Some(Shift {
            across: radial * (lift * slope / rho),
            left,
        })
    })
}

/// How far the tool at `tip` along `axis` cuts into the part, the guard
/// surfaces and the allowance: the tool grown by the stock to leave, dropped
/// along its own axis from the spindle side onto each surface, as the
/// strategies place their points, first touches with its tip this far above
/// `tip` (negative where it stands clear). With leave zones, each zone's
/// surface is met by the tool grown by that zone's amount, and the highest
/// counts, so no zone's amount stands for another's. The drop meets the
/// whole surface in the tool's column, so a tool that would cut anything
/// there, or into its allowance, reads above zero. Infinite where a tool
/// cannot be grown.
fn cut_into(guard: &Guard<'_>, tip: Point3, axis: UnitVec3) -> f64 {
    highest(guard, |surface, tool, leave| {
        let line = ToolLine {
            origin: tip + axis.get() * -leave,
            axis,
        };
        surface.drop_tool(tool, &line).map(|c| c.offset)
    })
}

/// As [`cut_into`], for the shank where it is wider than the cutting part:
/// its disc ([`shank_disc`]), grown by the same stock to leave, dropped on
/// the same surfaces from where the shank starts. Negative infinity without
/// such a shank; infinite for one that cannot be measured.
fn shank_into(guard: &Guard<'_>, tip: Point3, axis: UnitVec3) -> f64 {
    let shank = guard.input.shank;
    highest(guard, |surface, tool, leave| {
        // The drop takes the tool above its profile as a cylinder of its
        // end radius, so any length of disc measures the whole shank.
        match shank_disc(tool, shank, leave, 1.0) {
            ShankDisc::None => None,
            ShankDisc::Invalid => Some(f64::INFINITY),
            ShankDisc::Disc(disc, height) => {
                let line = ToolLine {
                    origin: tip + axis.get() * (height - leave),
                    axis,
                };
                surface.drop_tool(&disc, &line).map(|c| c.offset)
            }
        }
    })
}

/// The highest `measure` over every surface the guard protects, each with
/// the grown tool and the stock to leave it is protected with. Infinite
/// where a tool cannot be grown.
fn highest(
    guard: &Guard<'_>,
    measure: impl Fn(&dyn SurfaceSource, &RevolvedProfile, f64) -> Option<f64>,
) -> f64 {
    let (Some(tool), Some(zones)) = (guard.grown.as_ref(), guard.zones.as_ref()) else {
        return f64::INFINITY;
    };
    let part = zones
        .is_empty()
        .then(|| measure(guard.input.surface, tool, guard.leave))
        .flatten();
    zones
        .iter()
        .filter_map(|z| measure(z.surface, &z.profile, z.leave))
        .chain(part)
        .chain(
            guard
                .guards
                .iter()
                .filter_map(|&surface| measure(surface, tool, guard.leave)),
        )
        .fold(f64::NEG_INFINITY, f64::max)
}

/// Whether the slid tool's shank stands clear within the tolerance, and its
/// cutting part cuts no more than the tolerance, or than
/// the strategy's own tool at `original` (a tip, along the same axis) did:
/// a strategy's own positions may sit up to its own tolerance in the part,
/// which a steep wall shows many times larger along the axis. What the
/// strategy's tool did is counted for at most [`OWN_CUT`] tolerances.
fn pose_clear(guard: &Guard<'_>, tip: Point3, original: Point3, axis: UnitVec3) -> bool {
    let own = cut_into(guard, original, axis).min(OWN_CUT * guard.tolerance);
    cut_into(guard, tip, axis) <= guard.tolerance.max(own)
        && shank_into(guard, tip, axis) <= guard.tolerance
}

/// The most, in tolerances along the tool axis, that a strategy's own tool
/// is allowed to have cut for a slid tool to cut as much: a steep wall turns
/// a tolerance's cut across it into up to ten times that along the axis (a
/// 6 degree draft).
const OWN_CUT: f64 = 10.0;

/// The most poses a move is checked at between its ends.
const MAX_MOVE_POSES: usize = 64;

/// Whether the machine's straight move from the tip `from` (model frame,
/// at its A) to `to` stands clear of the part within `tolerance`: checked
/// as [`pose_clear`] at poses along it no more than a quarter of the tool's
/// cutting radius apart, the machine's X, Y, Z and A moving together in
/// proportion. The ends are checked by the caller.
fn move_clear(
    guard: &Guard<'_>,
    original: ((Point3, Degrees), (Point3, Degrees)),
    from: (Point3, Degrees),
    to: (Point3, Degrees),
) -> bool {
    let input = guard.input;
    let rotary = input.rotary;
    let ((t0, a0), (t1, a1)) = (from, to);
    let ((o0, b0), (o1, b1)) = original;
    let (q0, q1) = (rotary.to_axis(o0, b0), rotary.to_axis(o1, b1));
    if guard.held(t0.x.min(t1.x), t0.x.max(t1.x)) {
        return false;
    }
    let (p0, p1) = (rotary.to_axis(t0, a0), rotary.to_axis(t1, a1));
    let furthest = p0.across.hypot(p0.height).max(p1.across.hypot(p1.height));
    let radius = input.tool.cutting_radius().max(f64::EPSILON);
    let travel = (p1.along - p0.along)
        .hypot(p1.across - p0.across)
        .hypot(p1.height - p0.height)
        + (a1.0 - a0.0).to_radians().abs() * (furthest + radius);
    let poses = ((travel / (0.25 * radius)).ceil() as usize).clamp(2, MAX_MOVE_POSES);
    (1..poses).all(|k| {
        let f = k as f64 / poses as f64;
        let a = Degrees(a0.0 + (a1.0 - a0.0) * f);
        let at = crate::rotary::AxisPosition {
            along: p0.along + (p1.along - p0.along) * f,
            across: p0.across + (p1.across - p0.across) * f,
            height: p0.height + (p1.height - p0.height) * f,
        };
        let was = crate::rotary::AxisPosition {
            along: q0.along + (q1.along - q0.along) * f,
            across: q0.across + (q1.across - q0.across) * f,
            height: q0.height + (q1.height - q0.height) * f,
        };
        let b = Degrees(b0.0 + (b1.0 - b0.0) * f);
        pose_clear(
            guard,
            rotary.to_model(at, a),
            rotary.to_model(was, b),
            rotary.tool_axis(a),
        )
    })
}

/// The stretches joined into areas where they lie within one and a half
/// stepovers of each other, largest first.
fn areas(stretches: Vec<Stretch>, stepover: f64) -> Vec<Unreached> {
    let gap = 1.5 * stepover.max(0.0);
    let mut joined: Vec<Stretch> = Vec::new();
    for s in stretches {
        let mut s = s;
        // Join every area this stretch touches, then keep looking: a
        // stretch can bridge two areas found apart.
        while let Some(i) = joined.iter().position(|j| j.near(&s, gap)) {
            let j = joined.swap_remove(i);
            s.absorb(j);
        }
        joined.push(s);
    }
    let mut out: Vec<Unreached> = joined
        .into_iter()
        .map(|mut s| {
            let a = arc(&mut s.angles);
            let stride = s.points.len().div_ceil(MAX_UNREACHED_POINTS).max(1);
            Unreached {
                x: s.x,
                a,
                area: s.length * s.width.max(0.0),
                reason: UnreachedReason::BelowLowestTip { lift: s.lift },
                points: s.points.into_iter().step_by(stride).collect(),
            }
        })
        .collect();
    out.sort_by(|p, q| {
        q.area
            .total_cmp(&p.area)
            .then(p.x.0.total_cmp(&q.x.0))
            .then(p.a.0.total_cmp(&q.a.0))
    });
    out
}

/// One whole turn of the rotary axis, in degrees.
const TURN: f64 = 360.0;

/// Angles left with no gap between them wider than this are taken as
/// all the way round.
const ALL_ROUND_GAP: f64 = 10.0;

/// The smallest arc holding every angle (each in 0..360), as
/// `(start, end)` with the start in 0..360 and the end up to one turn
/// past it, so an area across A 0 is reported there and not as nearly
/// a whole turn.
fn arc(angles: &mut [f64]) -> (f64, f64) {
    angles.sort_by(f64::total_cmp);
    let (Some(&first), Some(&last)) = (angles.first(), angles.last()) else {
        return (0.0, 0.0);
    };
    // The widest gap between neighbours, the one across 360 included.
    let mut gap = first + TURN - last;
    let mut after = first;
    for w in angles.windows(2) {
        if let [lo, hi] = w
            && hi - lo > gap
        {
            gap = hi - lo;
            after = *hi;
        }
    }
    if gap <= ALL_ROUND_GAP {
        return (0.0, TURN);
    }
    (after, after + TURN - gap)
}

/// The most areas a warning names; the rest are counted.
const LISTED: usize = 5;

/// The warning naming the areas left by the limit.
fn warning(areas: &[Unreached], limit: f64) -> Option<Notice> {
    if areas.is_empty() {
        return None;
    }
    let count = crate::words::counted(areas.len(), "area", "areas");
    let mut list: Vec<String> = areas
        .iter()
        .take(LISTED)
        .map(|u| {
            let lift = match u.reason {
                UnreachedReason::BelowLowestTip { lift } => lift,
                _ => 0.0,
            };
            let place = if u.a.1 - u.a.0 >= 360.0 - 1e-9 {
                "all round".to_owned()
            } else {
                format!("near A {:.0}", (0.5 * (u.a.0 + u.a.1)).rem_euclid(360.0))
            };
            format!(
                "{} {place} ({:.1} mm2), up to {lift:.3} mm",
                crate::words::x_span(u.x.0, u.x.1),
                u.area
            )
        })
        .collect();
    let more = areas.len().saturating_sub(LISTED);
    if more > 0 {
        list.push(format!("and {more} smaller"));
    }
    Some(Notice {
        level: Level::Warning,
        topic: Some(topic::LOWEST_TIP.to_owned()),
        segment: None,
        text: format!(
            "the tool tip was held at or above the Lowest tip Z of {limit:.3} mm from the rotary \
             axis, so {count} of the part may be left uncut by up to the amount given: {}; \
             finish them with another operation or tool, or lower the limit, then check them \
             in the simulation before running the program",
            list.join(", ")
        ),
        setting: Some(parameter::LOWEST_TIP_Z.to_owned()),
        acknowledgement: None,
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use crate::rotary::{AxisPosition, RotaryMapping};
    use crate::stock::{AcceptAll, AnalyticStock};
    use crate::strategy::CutPoint;
    use openchuck_types::machine::MachineProfile;
    use openchuck_types::tool::profile::ProfilePiece;
    use openchuck_types::tool::{Tool, ToolShape};
    use openchuck_types::units::Millimetres;

    fn tool(shape: ToolShape) -> RevolvedProfile {
        Tool {
            shape,
            diameter: Millimetres(6.0),
            flute_length: Millimetres(40.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(6.0),
            flute_count: 2,
            material: None,
            centre_cutting: Some(true),
            stick_out: None,
        }
        .profile()
        .unwrap()
    }

    /// The tapered ball of issue #1309: 0.5 mm tip radius, 4 degrees.
    fn tapered() -> RevolvedProfile {
        tool(ToolShape::TaperedBall {
            tip_radius: Millimetres(0.5),
            taper_half_angle: Degrees(4.0),
        })
    }

    /// The radius of the tapered ball's taper at height `h` above its tip.
    fn taper_radius(profile: &RevolvedProfile, h: f64) -> f64 {
        profile
            .pieces()
            .iter()
            .find_map(|p| match *p {
                ProfilePiece::Line { start, end } if end.radius.0 > start.radius.0 => {
                    let k = (end.radius.0 - start.radius.0) / (end.height.0 - start.height.0);
                    Some(start.radius.0 + k * (h - start.height.0))
                }
                _ => None,
            })
            .unwrap()
    }

    #[test]
    fn req_op_30_only_a_straight_flank_slides_and_its_slide_keeps_the_contact() {
        // Decision record 0772 item 4: a contact on a straight piece of the
        // profile that the lift leaves it on slides along that piece's line,
        // lift times its slope across; the contact stays on the tool.
        let profile = tapered();
        let axis = Vec3::new(0.0, 0.0, 1.0);
        let tip = Point3::new(0.0, 0.0, -20.0);
        let slope = 4.0f64.to_radians().tan();
        let contact = tip + Vec3::new(taper_radius(&profile, 20.0), 0.0, 20.0);
        let across = flank_shift(&profile, tip, axis, contact, 15.0, 0.01, 0.0, 0.0)
            .unwrap()
            .across;
        assert!((across.x - 15.0 * slope).abs() < 1e-9, "{across:?}");
        assert!(across.y.abs() < 1e-12 && across.z.abs() < 1e-12);
        let moved = tip + axis * 15.0 + across;
        let clear =
            crate::cutter::clearance_at(&profile, moved, UnitVec3::new(axis).unwrap(), contact);
        assert!(
            clear.abs() < 1e-9,
            "the moved tool is {clear} mm from the contact"
        );
        // A contact line of 6 mm height about the contact (swarf's ruling):
        // lifted by 15 its lower end is still on the taper, nothing is left;
        // by 19.5 the lower end has slid off the taper's end onto the tip,
        // and that part of the line is left, below the contact; by 24 no
        // part of the line is on the taper, so no slide keeps it.
        let at = |lift: f64| flank_shift(&profile, tip, axis, contact, lift, 0.01, 3.0, 0.0);
        assert!(at(15.0).unwrap().left.is_none());
        let left = at(19.5).unwrap().left.unwrap();
        assert!(left.height > 2.5 && left.height < 6.0, "{left:?}");
        assert!(left.to.z < 0.0, "the part left is below the contact");
        assert_eq!(at(24.0).map(|s| s.across), None);
        // A lift that would carry the contact off the taper, onto the ball.
        let low = tip + Vec3::new(taper_radius(&profile, 2.0), 0.0, 2.0);
        assert_eq!(
            flank_shift(&profile, tip, axis, low, 5.0, 0.01, 0.0, 0.0),
            None
        );
        // The ball's own contact: the tip cuts, no slide keeps it.
        let ball = tip + Vec3::new(0.3, 0.0, 0.1);
        assert_eq!(
            flank_shift(&profile, tip, axis, ball, 5.0, 0.01, 0.0, 0.0),
            None
        );
        // A contact on the tool's axis has no side to slide towards.
        assert_eq!(
            flank_shift(&profile, tip, axis, tip, 5.0, 0.01, 0.0, 0.0),
            None
        );
        // A flat end mill: its side keeps the contact with no move across;
        // its flat end cannot.
        let flat = tool(ToolShape::FlatEnd);
        let side = tip + Vec3::new(3.0, 0.0, 10.0);
        assert_eq!(
            flank_shift(&flat, tip, axis, side, 5.0, 0.01, 0.0, 0.0).map(|s| s.across),
            Some(Vec3::ZERO)
        );
        let end = tip + Vec3::new(1.0, 0.0, 0.0);
        assert_eq!(
            flank_shift(&flat, tip, axis, end, 5.0, 0.01, 0.0, 0.0),
            None
        );
    }

    #[test]
    fn req_op_30_req_op_12_a_slide_that_would_cut_the_part_is_lifted_only() {
        // Decision record 0772 item 4: a slid position, and every move to
        // and from one, is checked clear of the part; where either cuts it,
        // the point is lifted only. The part is a small block where the slid
        // tool would stand (or move), which neither the tool as given nor
        // the lifted tool meets.
        let profile = tapered();
        let machine = MachineProfile::example_x_rotary();
        let rotary = RotaryMapping::of_profile(&machine);
        let a = Degrees(0.0);
        let at = |along: f64, across: f64, height: f64| {
            rotary.to_model(
                AxisPosition {
                    along,
                    across,
                    height,
                },
                a,
            )
        };
        let up = rotary.tool_axis(a).get();
        let side = at(0.0, 1.0, 0.0) - at(0.0, 0.0, 0.0);
        let point = |along: f64| {
            let tip = at(along, 0.0, -20.0);
            CutPoint {
                tip,
                a,
                contact: tip + up * 20.0 + side * taper_radius(&profile, 20.0),
            }
        };
        let slid = 15.0 * 4.0f64.to_radians().tan();
        // A block 0.6 mm square round where the slid tip stands at `along`.
        let block = |along: f64| {
            let c = at(along, slid, -5.0);
            let section = [(-0.3, -0.3), (0.3, -0.3), (0.3, 0.3), (-0.3, 0.3)]
                .map(|(dy, dz)| (c.y + dy, c.z + dz));
            crate::MeshSurface::new(&openchuck_testkit::parts::prism(
                &section,
                c.x - 0.3,
                c.x + 0.3,
                2,
            ))
            .unwrap()
        };
        let stock = AnalyticStock::Cylinder {
            radius: 36.0,
            x_start: -20.0,
            x_end: 20.0,
        };
        let tags = openchuck_types::ir::PathTags {
            operation: "op".into(),
            setup: "setup".into(),
            tool: "tool".into(),
        };
        let plans_with = |surface: &crate::MeshSurface,
                          pass: &Pass,
                          guards: &[&dyn SurfaceSource],
                          leave: f64,
                          keep_out: &[(f64, f64)]| {
            let input = StrategyInput {
                surface,
                stock: &stock,
                collision: &AcceptAll,
                tool: &profile,
                rotary,
                clearance: machine.clearance,
                max_feeds: machine.max_feeds,
                tags: &tags,
                facing: None,
                keep_out,
                shank: None,
            };
            let guard = Guard::new(&input, 0.01, leave, &[], guards);
            plan_pass(pass, &guard, -5.0, &[], 0.0)
        };
        let plans =
            |surface: &crate::MeshSurface, pass: &Pass| plans_with(surface, pass, &[], 0.0, &[]);
        let kept = |p: &Plan| matches!(p, Plan::Kept(lift, v, _) if (lift - 15.0).abs() < 1e-9 && (v.length() - slid).abs() < 1e-9);
        let lifted = |p: &Plan| matches!(p, Plan::Lifted(lift) if (lift - 15.0).abs() < 1e-9);
        // One point. Away from the block it is kept; with the block where it
        // would slide to, it is lifted only.
        let one = Pass {
            points: vec![point(0.0)],
            ..Pass::default()
        };
        assert!(kept(&plans(&block(-10.0), &one)[0]));
        assert!(lifted(&plans(&block(0.0), &one)[0]));
        // Two points 10 mm apart, the block halfway between: each place is
        // clear, the move between them is not, so both are lifted only.
        let two = Pass {
            points: vec![point(0.0), point(10.0)],
            ..Pass::default()
        };
        let far = plans(&block(-10.0), &two);
        assert!(far.iter().all(kept), "{far:?}");
        let between = plans(&block(5.0), &two);
        assert!(between.iter().all(lifted), "{between:?}");
        // A guard surface (a neighbour, avoid or check face) is met like the
        // part: clear of the slid tool, the point is kept; where the slid
        // tool would stand, it is lifted only.
        let (far_block, near_block) = (block(-10.0), block(0.0));
        let far_guard: [&dyn SurfaceSource; 1] = [&far_block];
        let near_guard: [&dyn SurfaceSource; 1] = [&near_block];
        assert!(kept(&plans_with(&far_block, &one, &far_guard, 0.0, &[])[0]));
        assert!(lifted(
            &plans_with(&far_block, &one, &near_guard, 0.0, &[])[0]
        ));
        // Stock to leave: a block 0.14 mm from the slid tool is clear, and
        // not once the tool is grown by 0.3 mm, which would cut the
        // allowance.
        let beside = {
            let c = at(0.0, slid + 0.9, -5.0);
            let section = [(-0.3, -0.3), (0.3, -0.3), (0.3, 0.3), (-0.3, 0.3)]
                .map(|(dy, dz)| (c.y + dy, c.z + dz));
            crate::MeshSurface::new(&openchuck_testkit::parts::prism(
                &section,
                c.x - 0.3,
                c.x + 0.3,
                2,
            ))
            .unwrap()
        };
        let guard_beside: [&dyn SurfaceSource; 1] = [&beside];
        assert!(kept(
            &plans_with(&far_block, &one, &guard_beside, 0.0, &[])[0]
        ));
        assert!(lifted(
            &plans_with(&far_block, &one, &guard_beside, 0.3, &[])[0]
        ));
        // A held region the slid tip would stand in (the slide is along
        // X here): lifted only; with the held region clear of it, kept.
        let along_x = {
            let tip = at(0.0, 0.0, -20.0);
            let x = at(1.0, 0.0, 0.0) - at(0.0, 0.0, 0.0);
            Pass {
                points: vec![CutPoint {
                    tip,
                    a,
                    contact: tip + up * 20.0 + x * taper_radius(&profile, 20.0),
                }],
                ..Pass::default()
            }
        };
        let none: [&dyn SurfaceSource; 0] = [];
        assert!(kept(
            &plans_with(&far_block, &along_x, &none, 0.0, &[(8.0, 9.0)])[0]
        ));
        assert!(lifted(
            &plans_with(&far_block, &along_x, &none, 0.0, &[(0.5, 3.0)])[0]
        ));
    }

    /// A 3 mm tapered ball, its cutting end well inside its 6 mm shank.
    fn short_flute() -> RevolvedProfile {
        Tool {
            shape: ToolShape::TaperedBall {
                tip_radius: Millimetres(0.5),
                taper_half_angle: Degrees(4.0),
            },
            diameter: Millimetres(3.0),
            flute_length: Millimetres(20.0),
            overall_length: Millimetres(50.0),
            shank_diameter: Millimetres(6.0),
            flute_count: 2,
            material: None,
            centre_cutting: Some(true),
            stick_out: None,
        }
        .profile()
        .unwrap()
    }

    /// What one lowest-tip unit test places a tool against.
    struct Scene {
        profile: RevolvedProfile,
        rotary: RotaryMapping,
        machine: MachineProfile,
        stock: AnalyticStock,
        tags: openchuck_types::ir::PathTags,
    }

    impl Scene {
        fn new(profile: RevolvedProfile) -> Self {
            let machine = MachineProfile::example_x_rotary();
            Self {
                profile,
                rotary: RotaryMapping::of_profile(&machine),
                machine,
                stock: AnalyticStock::Cylinder {
                    radius: 36.0,
                    x_start: -20.0,
                    x_end: 20.0,
                },
                tags: openchuck_types::ir::PathTags {
                    operation: "op".into(),
                    setup: "setup".into(),
                    tool: "tool".into(),
                },
            }
        }

        fn at(&self, along: f64, across: f64, height: f64) -> Point3 {
            self.rotary.to_model(
                AxisPosition {
                    along,
                    across,
                    height,
                },
                Degrees(0.0),
            )
        }

        fn input<'a>(
            &'a self,
            surface: &'a crate::MeshSurface,
            shank: Option<crate::strategy::Shank>,
        ) -> StrategyInput<'a> {
            StrategyInput {
                surface,
                stock: &self.stock,
                collision: &AcceptAll,
                tool: &self.profile,
                rotary: self.rotary,
                clearance: self.machine.clearance,
                max_feeds: self.machine.max_feeds,
                tags: &self.tags,
                facing: None,
                keep_out: &[],
                shank,
            }
        }

        /// A block 0.6 mm square along X, about `(along, across, height)`.
        fn block(&self, along: f64, across: f64, height: f64) -> crate::MeshSurface {
            let c = self.at(along, across, height);
            let section = [(-0.3, -0.3), (0.3, -0.3), (0.3, 0.3), (-0.3, 0.3)]
                .map(|(dy, dz)| (c.y + dy, c.z + dz));
            crate::MeshSurface::new(&openchuck_testkit::parts::prism(
                &section,
                c.x - 0.3,
                c.x + 0.3,
                2,
            ))
            .unwrap()
        }
    }

    #[test]
    fn req_op_30_req_op_20_a_slide_that_would_put_the_shank_in_the_part_is_lifted_only() {
        // The shank is wider than the taper where the flutes end, and a slide
        // moves it across with the tool: it is checked like the cutting part.
        let scene = Scene::new(short_flute());
        let profile = scene.profile.clone();
        let shank = crate::strategy::Shank {
            radius: 3.0,
            height: 20.0,
        };
        assert!(profile.cutting_radius() < 2.0);
        let up = scene.rotary.tool_axis(Degrees(0.0)).get();
        let side = scene.at(0.0, 1.0, 0.0) - scene.at(0.0, 0.0, 0.0);
        let point = |along: f64| {
            let tip = scene.at(along, 0.0, -20.0);
            CutPoint {
                tip,
                a: Degrees(0.0),
                contact: tip + up * 12.0 + side * taper_radius(&profile, 12.0),
            }
        };
        let slid = 8.0 * 4.0f64.to_radians().tan();
        // Where only the slid shank reaches: the block spans 2.6 to 3.2 mm
        // from the slid axis, the cutting end reaches 1.5 mm and the shank
        // 3 mm. The shank of the tool as given stops short of it.
        let beside = |along: f64| scene.block(along, slid + 2.9, 14.0);
        let plans = |surface: &crate::MeshSurface,
                     pass: &Pass,
                     shank: Option<crate::strategy::Shank>,
                     leave: f64| {
            let input = scene.input(surface, shank);
            let guard = Guard::new(&input, 0.01, leave, &[], &[]);
            plan_pass(pass, &guard, -12.0, &[], 0.0)
        };
        let kept = |p: &Plan| matches!(p, Plan::Kept(..));
        let lifted = |p: &Plan| matches!(p, Plan::Lifted(_));
        let one = Pass {
            points: vec![point(0.0)],
            ..Pass::default()
        };
        assert!(kept(&plans(&beside(0.0), &one, None, 0.0)[0]));
        assert!(lifted(&plans(&beside(0.0), &one, Some(shank), 0.0)[0]));
        assert!(kept(&plans(&beside(-10.0), &one, Some(shank), 0.0)[0]));
        // Along a move between two slid points, too.
        let two = Pass {
            points: vec![point(0.0), point(10.0)],
            ..Pass::default()
        };
        assert!(
            plans(&beside(-10.0), &two, Some(shank), 0.0)
                .iter()
                .all(kept)
        );
        assert!(
            plans(&beside(5.0), &two, Some(shank), 0.0)
                .iter()
                .all(lifted)
        );
        // The shank leaves the stock to leave as the cutting part does.
        let near = scene.block(0.0, slid + 3.5, 14.0);
        assert!(kept(&plans(&near, &one, Some(shank), 0.0)[0]));
        assert!(lifted(&plans(&near, &one, Some(shank), 0.4)[0]));
    }

    #[test]
    fn req_op_30_req_op_11_a_shank_wider_by_less_than_the_stock_to_leave_still_keeps_it() {
        // A shank 0.2 mm wider than the cutting part, with 0.4 mm to leave:
        // the grown cutting part does not stand for the grown shank.
        let scene = Scene::new(short_flute());
        let profile = scene.profile.clone();
        let cutter = profile.cutting_radius();
        let shank = crate::strategy::Shank {
            radius: cutter + 0.2,
            height: 20.0,
        };
        let up = scene.rotary.tool_axis(Degrees(0.0)).get();
        let side = scene.at(0.0, 1.0, 0.0) - scene.at(0.0, 0.0, 0.0);
        let tip = scene.at(0.0, 0.0, -20.0);
        let pass = Pass {
            points: vec![CutPoint {
                tip,
                a: Degrees(0.0),
                contact: tip + up * 12.0 + side * taper_radius(&profile, 12.0),
            }],
            ..Pass::default()
        };
        let slid = 8.0 * 4.0f64.to_radians().tan();
        // The block's near face is 0.5 mm outside the cutting radius from
        // the slid axis: clear of the grown cutting part, 0.1 mm inside
        // what the shank must leave.
        let block = scene.block(0.0, slid + cutter + 0.5 + 0.3, 14.0);
        let plans = |shank: Option<crate::strategy::Shank>| {
            let input = scene.input(&block, shank);
            let guard = Guard::new(&input, 0.01, 0.4, &[], &[]);
            plan_pass(&pass, &guard, -12.0, &[], 0.0)
        };
        assert!(matches!(plans(None)[0], Plan::Kept(..)));
        assert!(matches!(plans(Some(shank))[0], Plan::Lifted(_)));
    }

    #[test]
    fn req_op_30_the_area_left_is_placed_at_the_uncut_surface_not_the_tool_tip() {
        // The tool stands beside what it cuts, so a lifted point's tip and
        // the surface it leaves are at different X.
        let scene = Scene::new(tapered());
        let along_x = scene.at(1.0, 0.0, 0.0) - scene.at(0.0, 0.0, 0.0);
        let points = [0.0, 1.0]
            .map(|along| {
                let tip = scene.at(along, 0.0, -20.0);
                CutPoint {
                    tip,
                    a: Degrees(0.0),
                    contact: tip + along_x * 0.4,
                }
            })
            .to_vec();
        let surface = scene.block(-10.0, 0.0, 0.0);
        let input = scene.input(&surface, None);
        let pass = Pass {
            points,
            ..Pass::default()
        };
        let applied = apply(vec![pass], &input, -5.0, 0.01, 1.0, Extras::default());
        let x = applied.unreached[0].x;
        assert!(
            (x.0 - 0.4).abs() < 1e-9 && (x.1 - 1.4).abs() < 1e-9,
            "{x:?}"
        );
    }

    #[test]
    fn req_op_30_an_area_across_a_0_is_reported_across_a_0() {
        // Passes either side of A 0, given as 358 and 2 or as 315 and 0.
        assert_eq!(arc(&mut [2.0, 358.0, 0.0, 359.0]), (358.0, 362.0));
        assert_eq!(arc(&mut [0.0, 315.0]), (315.0, 360.0));
        // An area away from A 0 keeps its plain range, one angle its own.
        assert_eq!(arc(&mut [100.0, 90.0, 95.0]), (90.0, 100.0));
        assert_eq!(arc(&mut [42.0]), (42.0, 42.0));
        // Angles round the whole turn with no wide gap are all round.
        let mut round: Vec<f64> = (0..72).map(|i| f64::from(i) * 5.0).collect();
        assert_eq!(arc(&mut round), (0.0, 360.0));
        assert_eq!(arc(&mut []), (0.0, 0.0));
    }
}
