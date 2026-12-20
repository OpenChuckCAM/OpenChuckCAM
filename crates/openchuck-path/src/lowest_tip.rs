// SPDX-License-Identifier: AGPL-3.0-or-later
//! Lowest tool tip (OP-30; decision record 0768; issue #1309).
//!
//! An operation of any strategy can set the lowest point its tool tip may
//! reach, in millimetres in machine Z from the rotary axis (negative below
//! it). The shared services apply it once, to the strategy's passes before
//! they are assembled: every cut point whose tip would be lower is lifted
//! along the tool axis to the limit, with its contact point.
//!
//! Lifting never cuts into the part. The tool is always along machine Z, so
//! a lift moves the whole tool straight up, away from where it touched; and
//! under the monotone rule of the tool profile (decision record 0014) no tool
//! gets narrower going up, so no part of it moves into material it was not
//! already clear of. A lifted point no longer touches the surface: where it
//! is lifted by more than the operation's tolerance, the material it would
//! have cut is left, and those places are reported as unreached areas with a
//! warning.
//!
//! Off, the passes are returned unchanged, so an operation saved before the
//! setting existed keeps its program byte for byte (GC-07).

use crate::assemble::{MAX_UNREACHED_POINTS, Unreached, UnreachedReason};
use crate::notice::{Level, Notice, topic};
use crate::params::{ParameterKind, ParameterSpec, Parameters, Unit};
use crate::strategy::{Pass, StrategyInput};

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
                          take it lower, the tool is lifted straight up to that height, which \
                          never cuts into the part; any material that leaves is listed in a \
                          warning. Use it to keep the holder and collet of a long or tapered \
                          tool away from the stock."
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

/// Lifts every cut point of `passes` whose tip is below `limit` in machine Z
/// to it, along the tool axis, and reports where that leaves material
/// (lifts of more than `tolerance`). `stepover` sizes the areas reported.
pub(crate) fn apply(
    mut passes: Vec<Pass>,
    input: &StrategyInput<'_>,
    limit: f64,
    tolerance: f64,
    stepover: f64,
) -> Applied {
    let mut stretches: Vec<Stretch> = Vec::new();
    for pass in &mut passes {
        let mut open: Option<Stretch> = None;
        let mut previous: Option<openchuck_types::geometry::Point3> = None;
        for point in &mut pass.points {
            let height = input.rotary.to_axis(point.tip, point.a).height;
            let lift = limit - height;
            let contact = point.contact;
            if lift > 0.0 {
                let up = input.rotary.tool_axis(point.a).get() * lift;
                point.tip = point.tip + up;
                point.contact = point.contact + up;
            }
            if lift > tolerance {
                let step = previous.map_or(0.0, |p| (contact - p).length());
                let c = [contact.x, contact.y, contact.z];
                let s = open.get_or_insert_with(|| Stretch {
                    lo: c,
                    hi: c,
                    x: (point.tip.x, point.tip.x),
                    angles: Vec::new(),
                    length: 0.0,
                    lift: 0.0,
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
                s.x = (s.x.0.min(point.tip.x), s.x.1.max(point.tip.x));
                s.angles.push(point.a.0.rem_euclid(TURN));
                if s.points.is_empty() {
                    s.length = 0.0;
                } else {
                    s.length += step;
                }
                s.lift = s.lift.max(lift);
                s.points.push(contact);
            } else if let Some(s) = open.take() {
                stretches.push(s);
            }
            previous = Some(contact);
        }
        if let Some(s) = open.take() {
            stretches.push(s);
        }
    }
    let unreached = areas(stretches, stepover);
    let warning = warning(&unreached, limit);
    Applied {
        passes,
        unreached,
        warning,
    }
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
                area: s.length * stepover.max(0.0),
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
    use super::*;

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
