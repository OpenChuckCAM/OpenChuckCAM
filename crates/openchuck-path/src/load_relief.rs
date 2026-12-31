// SPDX-License-Identifier: AGPL-3.0-or-later
//! Limit tool load: where a pass needs relieving, decided per zone and
//! never per stretch, so the relief makes smooth paths and never pecks at a
//! small heavy area (OP-29; decision record 0698, Q4, the owner's
//! requirement). Rules 1 to 3 of the record: stations along the pass with
//! the depth of the stock over it, a zone where the depth passes the
//! allowed depth, ended only below 80 % of it (hysteresis), zones less than
//! two tool diameters apart merged, and a zone shorter than three tool
//! diameters after merging left as it is and named (a spike is warned,
//! never pecked).
//!
//! The thresholds are fixed, not settings (the record's text).

use std::collections::{BTreeMap, VecDeque};

use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::job::JobContext;
use openchuck_types::units::Degrees;

use crate::error::{PathError, Result};
use crate::notice::{Notice, topic};
use crate::params::{
    DEFAULT_RAMP_ANGLE, DEFAULT_RAMP_ANGLE_MAX, ParameterKind, ParameterSchema, ParameterSpec,
    ParameterValue, Parameters, Unit, names,
};
use crate::rotary::{AxisPosition, RotaryMapping};
use crate::stock::StockModel;
use crate::strategy::{CutPoint, Pass, StrategyInput};

/// The fraction of the allowed depth a zone must fall below to end (rule 2).
pub const HYSTERESIS: f64 = 0.8;

/// Zones closer than this many tool diameters along the pass are merged
/// (rule 3).
pub const MERGE_GAP_DIAMETERS: f64 = 2.0;

/// A zone shorter than this many tool diameters after merging is not
/// relieved (rule 3).
pub const MIN_EXTENT_DIAMETERS: f64 = 3.0;

/// A station whose earlier cut is further than this many tool diameters
/// away cuts as a first pass does, with the whole diameter (rule 1).
pub const FRESH_WIDTH: f64 = 0.75;

/// The warning for cuts that Limit tool load leaves as the strategy makes
/// them, `what` (Face free ends' turns, Finish to a point's turns): they
/// step down by the Stepdown with up to the whole tool in the material, so
/// where that is past the depth the limit allows, the operation says so and
/// where they start (OP-29; CodeRabbit on #1136). `None` with Limit tool load off,
/// with no such cuts, or within the limit.
pub(crate) fn unrelieved(
    input: &StrategyInput<'_>,
    passes: &[Pass],
    parameters: &Parameters,
    what: &str,
) -> Option<Notice> {
    if !parameters.flag(parameter::LIMIT_TOOL_LOAD).unwrap_or(false) {
        return None;
    }
    let limit = parameters
        .number(parameter::TOOL_LOAD_LIMIT)
        .ok()
        .filter(|l| l.is_finite() && *l > 0.0)?;
    let stepdown = parameters
        .number(crate::finishing::parameter::STEPDOWN)
        .ok()
        .filter(|s| s.is_finite() && *s > 0.0)?;
    let diameter = 2.0 * input.tool.cutting_radius();
    if !(diameter.is_finite() && diameter > 0.0) {
        return None;
    }
    let flutes = input.tool.top();
    let flutes = if flutes.is_finite() && flutes > 0.0 {
        flutes
    } else {
        f64::INFINITY
    };
    // The depth the limit allows with the whole diameter cutting: the
    // limit over the diameter (rule 1).
    let allowed = (limit / diameter).min(flutes);
    if stepdown <= allowed {
        return None;
    }
    // Where: the start of these cuts at each end they are at, the lowest
    // and highest in X, named apart when they are more than a diameter
    // apart (both free ends, or a point at each end).
    let starts = || passes.iter().filter_map(|p| p.points.first());
    let low = starts().min_by(|p, q| p.tip.x.total_cmp(&q.tip.x))?;
    let high = starts().max_by(|p, q| p.tip.x.total_cmp(&q.tip.x))?;
    let place = |p: &CutPoint| format!("{}, A {:.1}°", crate::words::x(p.tip.x), p.a.value());
    let places = if high.tip.x - low.tip.x > diameter {
        format!("{} and from {}", place(low), place(high))
    } else {
        place(low)
    };
    Some(
        Notice::warning(format!(
            "Limit tool load does not relieve {what}: they step down by the Stepdown, \
             {stepdown} mm, with up to the whole tool in the material, past the {allowed:.3} mm \
             the largest cut section of {limit} mm² allows, from {places}. Take \
             a smaller Stepdown for this operation, or rough the ends first",
        ))
        .about(topic::TOOL_LOAD),
    )
}

/// `zone` in the parts that lie in each of `runs` (stretches of one width
/// along the pass, in order), with any part shorter than three tool
/// diameters joined to the part before it, or to the one after it where it
/// is the first: so a zone keeps its extent where the width the pass cuts
/// changes inside it (CodeRabbit on #1136), and parts long enough keep their
/// own layer counts.
pub(crate) fn parts(zone: &Zone, runs: &[(f64, f64)], diameter: f64) -> Vec<(f64, f64)> {
    let least = MIN_EXTENT_DIAMETERS * diameter;
    let mut out: Vec<(f64, f64)> = Vec::new();
    for &(from, to) in runs {
        let (a, b) = (from.max(zone.start), to.min(zone.end));
        if b <= a {
            continue;
        }
        match out.last_mut() {
            Some(last) if b - a < least => last.1 = b,
            _ => out.push((a, b)),
        }
    }
    if out.len() >= 2
        && let Some(&(a, b)) = out.first()
        && b - a < least
    {
        out.remove(0);
        if let Some(next) = out.first_mut() {
            next.0 = a;
        }
    }
    if out.is_empty() {
        out.push((zone.start, zone.end));
    }
    out
}

/// One pass as rules 1 to 3 find it on its own.
struct Plan {
    pass: Pass,
    stations: Vec<Station>,
    /// The depth allowed at each station, mm.
    allowed: Vec<f64>,
    /// Whether each station is in one of the pass's own zones.
    own: Vec<bool>,
    /// The stations at the middle of its short heavy stretches.
    short: Vec<usize>,
    /// Its runs of a first cut's and a later cut's stations, as stretches
    /// along it, mm: each has its own width (rule 1).
    runs: Vec<(f64, f64)>,
}

/// Rule 4 of the record: which stations of each pass are relieved once the
/// zones are made consistent across neighbouring passes. A station in a
/// zone of its own stays; a station with relieved stations of other passes
/// on both sides of it within a stepover and a half (a pass inside a run of
/// relieved passes) joins; and a zone is widened along its pass over the
/// stations next to it that have a relieved station of a neighbouring pass
/// within that reach, so the layer edges line up from pass to pass. A
/// station of the same pass counts as a neighbour only when it is more than
/// two diameters away along it (the turn before, on a spiral).
fn smooth(plans: &[Plan], diameter: f64, band: f64) -> Vec<Vec<bool>> {
    let mut widths: Vec<f64> = plans
        .iter()
        .flat_map(|p| p.stations.iter())
        .filter(|st| !st.fresh)
        .map(|st| st.width)
        .collect();
    widths.sort_by(f64::total_cmp);
    let stepover = widths.get(widths.len() / 2).copied().unwrap_or(diameter);
    let reach = 1.5 * stepover;
    let mut grid = Near::new(reach, band);
    let mut owners: BTreeMap<(i64, i64, i64), Vec<(usize, f64)>> = BTreeMap::new();
    for (i, plan) in plans.iter().enumerate() {
        for (st, own) in plan.stations.iter().zip(&plan.own) {
            if *own {
                grid.add(st.point.tip);
                if let Some(c) = grid.cell(st.point.tip) {
                    owners.entry(c).or_default().push((i, st.s));
                }
            }
        }
    }
    let neighbours = |i: usize, st: &Station| -> Vec<Point3> {
        let Some((cx, cy, cz)) = grid.cell(st.point.tip) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        for dx in -1..=1 {
            for dy in -1..=1 {
                for dz in -1..=1 {
                    let c = (cx + dx, cy + dy, cz + dz);
                    let (Some(tips), Some(whose)) = (grid.cells.get(&c), owners.get(&c)) else {
                        continue;
                    };
                    for (q, (j, s)) in tips.iter().zip(whose) {
                        let same = *j == i && (s - st.s).abs() <= 2.0 * diameter;
                        let p = st.point.tip;
                        let level = (q.y.hypot(q.z) - p.y.hypot(p.z)).abs();
                        if !same && level <= band && (*q - p).length() <= reach {
                            found.push(*q);
                        }
                    }
                }
            }
        }
        found
    };
    plans
        .iter()
        .enumerate()
        .map(|(i, plan)| {
            let mut marks = plan.own.clone();
            let mut beside = vec![false; plan.stations.len()];
            for (k, st) in plan.stations.iter().enumerate() {
                if plan.own.get(k).copied().unwrap_or(false) {
                    continue;
                }
                let near = neighbours(i, st);
                let p = st.point.tip;
                let between = near
                    .iter()
                    .any(|q1| near.iter().any(|q2| (*q1 - p).dot(*q2 - p) < 0.0));
                if between && let Some(m) = marks.get_mut(k) {
                    *m = true;
                }
                if let Some(b) = beside.get_mut(k) {
                    *b = !near.is_empty();
                }
            }
            // Widen each zone along the pass over the stations beside a
            // neighbour's zone, both ways.
            let n = marks.len();
            for k in 1..n {
                if marks.get(k - 1).copied().unwrap_or(false)
                    && beside.get(k).copied().unwrap_or(false)
                    && let Some(m) = marks.get_mut(k)
                {
                    *m = true;
                }
            }
            for k in (0..n.saturating_sub(1)).rev() {
                if marks.get(k + 1).copied().unwrap_or(false)
                    && beside.get(k).copied().unwrap_or(false)
                    && let Some(m) = marks.get_mut(k)
                {
                    *m = true;
                }
            }
            marks
        })
        .collect()
}

/// The stations along a pass are no further apart than this fraction of the
/// tool diameter (rule 1).
pub const STATION_FRACTION: f64 = 0.1;

/// A run of a pass, in millimetres along it, where the stock over the pass
/// is deep enough to relieve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Zone {
    /// Where the zone starts along the pass, mm.
    pub start: f64,
    /// Where it ends, mm.
    pub end: f64,
    /// The deepest stock over the pass in the zone, mm.
    pub deepest: f64,
}

/// A heavy stretch too short to relieve smoothly: left as it is and named in
/// the warning (rule 3).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spike {
    /// Where its middle is along the pass, mm.
    pub at: f64,
    /// That depth, mm.
    pub depth: f64,
}

/// The zones of one pass and the heavy stretches left as they are, from
/// `stations`: (distance along the pass, depth of the stock over it), in
/// order along the pass. `allowed` is the deepest stock the pass may cut in
/// one go there (the limit over the width it cuts), `diameter` the tool's.
/// Stations that are not finite numbers are passed over (NFR-07); an
/// `allowed` or `diameter` that is not a positive finite number gives
/// nothing to relieve.
#[must_use]
pub fn zones(stations: &[(f64, f64)], allowed: f64, diameter: f64) -> (Vec<Zone>, Vec<Spike>) {
    if !(allowed.is_finite() && allowed > 0.0 && diameter.is_finite() && diameter > 0.0) {
        return (Vec::new(), Vec::new());
    }
    // Rules 1 and 2: runs that start past `allowed` and end below 80 % of it.
    let mut raw: Vec<Zone> = Vec::new();
    let mut open: Option<Zone> = None;
    for &(s, depth) in stations
        .iter()
        .filter(|(s, d)| s.is_finite() && d.is_finite())
    {
        match open.as_mut() {
            None if depth > allowed => {
                open = Some(Zone {
                    start: s,
                    end: s,
                    deepest: depth,
                });
            }
            None => {}
            Some(z) if depth < HYSTERESIS * allowed => {
                raw.push(*z);
                open = None;
            }
            Some(z) => {
                z.end = s;
                z.deepest = z.deepest.max(depth);
            }
        }
    }
    raw.extend(open);
    // Rule 3: merge zones less than two diameters apart.
    let mut merged: Vec<Zone> = Vec::new();
    for z in raw {
        match merged.last_mut() {
            Some(last) if z.start - last.end < MERGE_GAP_DIAMETERS * diameter => {
                last.end = z.end;
                last.deepest = last.deepest.max(z.deepest);
            }
            _ => merged.push(z),
        }
    }
    // Rule 3: a zone shorter than three diameters is left and named.
    let mut kept = Vec::new();
    let mut spikes = Vec::new();
    for z in merged {
        if z.end - z.start < MIN_EXTENT_DIAMETERS * diameter {
            spikes.push(Spike {
                at: 0.5 * (z.start + z.end),
                depth: z.deepest,
            });
        } else {
            kept.push(z);
        }
    }
    (kept, spikes)
}

/// The number of layers over a zone (rule 5): its deepest stock over the
/// allowed depth, rounded up, the same along the whole zone; at least one.
/// Never capped: a zone that needs more layers than relief cuts over one
/// stretch ([`MOST_LAYERS`]) is refused, not cut in fewer, deeper layers
/// (CodeRabbit on #1136).
#[must_use]
pub fn layer_count(deepest: f64, allowed: f64) -> usize {
    if !(deepest.is_finite() && allowed.is_finite() && allowed > 0.0) {
        return 1;
    }
    let n = (deepest / allowed).ceil();
    if n <= 1.0 {
        1
    } else {
        // A float past `usize` saturates.
        n as usize
    }
}

/// The most layers relief cuts over one heavy stretch: a stretch that needs
/// more is refused with the setting to change (NFR-07).
pub const MOST_LAYERS: usize = 10_000;

/// The names of the Limit tool load settings.
pub mod parameter {
    /// Relieve heavy stretches in layers: on or off.
    pub const LIMIT_TOOL_LOAD: &str = "limit_tool_load";
    /// The largest cut section the relief holds each layer to, mm², which
    /// the host fills in from the operation or its tool (the Largest cut
    /// section of Tool load); required with Limit tool load on.
    pub const TOOL_LOAD_LIMIT: &str = "tool_load_limit";
    /// The most toolpath points the layers may add to the operation, a
    /// whole number from 100,000 to 50,000,000 (NFR-07; the owner's answer
    /// on #1136, 4 Dec 2026): shown with Limit tool load on.
    pub const RELIEF_POINTS: &str = "relief_points";
}

/// The Most points for layers an operation has when it gives none (and so
/// every operation saved before the setting).
pub const DEFAULT_RELIEF_POINTS: usize = 4_000_000;
/// The least Most points for layers.
const LEAST_RELIEF_POINTS: i64 = 100_000;
/// The largest Most points for layers: there is always a bound (NFR-07).
const LARGEST_RELIEF_POINTS: i64 = 50_000_000;

/// The Limit tool load settings of a finishing strategy's schema.
pub(crate) fn specs() -> Vec<ParameterSpec> {
    vec![
        ParameterSpec {
            name: parameter::LIMIT_TOOL_LOAD.to_owned(),
            label: "Limit tool load".to_owned(),
            description: "Where the stock over a pass is too deep for the tool's largest cut \
                          section, cut it first in equal layers along the tool axis, over the \
                          whole heavy stretch and a tool diameter beyond it, stepping down \
                          by a ramp. Decides the layers itself, so Finishing layers is not \
                          used with it."
                .to_owned(),
            kind: ParameterKind::Flag { default: false },
        },
        ParameterSpec {
            name: parameter::TOOL_LOAD_LIMIT.to_owned(),
            label: "Tool load limit".to_owned(),
            description: "The largest cut section each layer is held to, from the \
                          operation's or the tool's Largest cut section. Required with Limit \
                          tool load on."
                .to_owned(),
            kind: ParameterKind::Number {
                unit: Unit::SquareMillimetres,
                min: Some(0.0),
                min_exclusive: false,
                max: None,
                default: Some(0.0),
            },
        },
        ParameterSpec {
            name: parameter::RELIEF_POINTS.to_owned(),
            label: "Most points for layers".to_owned(),
            description: "The most toolpath points Limit tool load may add for its layers in \
                          this operation; past it, the operation stops with an error instead \
                          of using a great deal of memory. Raise it only if the computer has \
                          the memory to spare."
                .to_owned(),
            kind: ParameterKind::Integer {
                min: LEAST_RELIEF_POINTS,
                max: LARGEST_RELIEF_POINTS,
                default: Some(DEFAULT_RELIEF_POINTS as i64),
            },
        },
    ]
}

/// `schema` as it applies to `values`: with Limit tool load on its limit is
/// required and more than 0; off, the limit is left out.
pub(crate) fn schema_for(
    mut schema: ParameterSchema,
    values: &BTreeMap<String, ParameterValue>,
) -> ParameterSchema {
    if on_in(values) {
        if let Some(spec) = schema
            .parameters
            .iter_mut()
            .find(|p| p.name == parameter::TOOL_LOAD_LIMIT)
        {
            spec.kind = ParameterKind::Number {
                unit: Unit::SquareMillimetres,
                min: Some(0.0),
                min_exclusive: true,
                max: None,
                default: None,
            };
        }
    } else {
        schema
            .parameters
            .retain(|p| p.name != parameter::TOOL_LOAD_LIMIT && p.name != parameter::RELIEF_POINTS);
    }
    schema
}

/// Whether `values` turn Limit tool load on.
pub(crate) fn on_in(values: &BTreeMap<String, ParameterValue>) -> bool {
    matches!(
        values.get(parameter::LIMIT_TOOL_LOAD),
        Some(ParameterValue::Flag(true))
    )
}

/// What the relief made of an operation's passes.
pub(crate) struct Relief {
    /// The passes, each after the layers over its heavy stretches.
    pub(crate) passes: Vec<Pass>,
    /// For each of [`passes`](Self::passes), whether it is layers the relief
    /// added (not one of the strategy's own passes).
    pub(crate) layered: Vec<bool>,
    /// What was relieved, when anything was.
    pub(crate) note: Option<Notice>,
    /// The heavy stretches too short to relieve, and those roughing's
    /// halves could not keep within the limit, when there are any.
    pub(crate) warnings: Vec<Notice>,
    /// The points the layers added, with those added before (see
    /// [`relieve_after`]), against the operation's Most points for layers.
    pub(crate) points: usize,
}

/// One station along a pass: how far along it, the point there, the depth
/// of the stock over it, the width the pass cuts there and whether nothing
/// of the operation has cut within a tool diameter of it before.
struct Station {
    s: f64,
    point: CutPoint,
    depth: f64,
    width: f64,
    fresh: bool,
}

/// Limit tool load on `passes`, when on (OP-29; decision record 0698, Q4):
/// over each heavy stretch of a pass, layers in equal shares above it, cut
/// back and forth with ramps between them and no retract, before the pass
/// itself. Off, the passes come back as they are.
pub(crate) fn relieve(
    input: &StrategyInput<'_>,
    passes: Vec<Pass>,
    parameters: &Parameters,
    context: &JobContext<'_>,
) -> Result<Relief> {
    relieve_after(input, passes, parameters, 0, context)
}

/// [`relieve`] for more of an operation's passes, after layers of `already`
/// points: the operation's Most points for layers counts them all
/// (CodeRabbit's follow-up on #1136: helical finishing relieves its run past
/// a point after its passes).
pub(crate) fn relieve_after(
    input: &StrategyInput<'_>,
    passes: Vec<Pass>,
    parameters: &Parameters,
    already: usize,
    context: &JobContext<'_>,
) -> Result<Relief> {
    relieve_with(input, passes, parameters, None, already, context)
}

/// Limit tool load on rotary roughing's `passes` (decision record 0698, Q4
/// option C): a pass with a zone still past the limit is cut in two layers
/// at half its depth over the zone, under the same rules; where half is
/// still past it, the operation says so. Each pass's depth is read from the
/// stock as it is when the pass starts, and its neighbours are the passes
/// of its own layer.
pub(crate) fn relieve_roughing(
    input: &StrategyInput<'_>,
    passes: Vec<Pass>,
    parameters: &Parameters,
    stepdown: f64,
    context: &JobContext<'_>,
) -> Result<Relief> {
    relieve_with(input, passes, parameters, Some(stepdown), 0, context)
}

/// [`relieve`], or with `roughing` (its Stepdown, mm) roughing's two half
/// layers.
fn relieve_with(
    input: &StrategyInput<'_>,
    passes: Vec<Pass>,
    parameters: &Parameters,
    roughing: Option<f64>,
    already: usize,
    context: &JobContext<'_>,
) -> Result<Relief> {
    if !parameters.flag(parameter::LIMIT_TOOL_LOAD).unwrap_or(false) {
        return Ok(Relief {
            layered: vec![false; passes.len()],
            passes,
            note: None,
            warnings: Vec::new(),
            points: already,
        });
    }
    let limit = parameters.number(parameter::TOOL_LOAD_LIMIT)?;
    let diameter = 2.0 * input.tool.cutting_radius();
    if !(limit.is_finite() && limit > 0.0 && diameter.is_finite() && diameter > 0.0) {
        return Err(PathError::parameter(
            parameter::TOOL_LOAD_LIMIT,
            format!("must be a number more than 0 with a tool that cuts; it is {limit} mm²"),
        ));
    }
    let flutes = input.tool.top();
    let flutes = if flutes.is_finite() && flutes > 0.0 {
        flutes
    } else {
        f64::INFINITY
    };
    let slope = parameters
        .number(names::RAMP_ANGLE)
        .unwrap_or(DEFAULT_RAMP_ANGLE)
        .clamp(0.1, 89.0)
        .to_radians()
        .tan();
    // The steepest a layer may go down into uncut material where the stock
    // falls: the Maximum ramp angle, never less than the Ramp angle (the
    // owner's answer, decision record 0774).
    let steepest = parameters
        .number(names::RAMP_ANGLE_MAX)
        .unwrap_or(DEFAULT_RAMP_ANGLE_MAX)
        .clamp(0.1, 89.0)
        .to_radians()
        .tan()
        .max(slope);
    // The depth one pass may take (rule 1): the limit over the width it
    // cuts, the distance to the operation's earlier cut beside it (its
    // stepover) and the whole diameter where nothing of the operation has
    // cut within a diameter of it, on every pass, turning or not (the
    // owner's answer A to Q-TL2A-TURN: SIM-16 measures the cut along the
    // middle of the cutting edge in the material, so a cut's section is its
    // width times its depth); never more than the flutes.
    // A cut beside a station is one at about its distance from the rotary
    // axis: within half a diameter, or for roughing half its Stepdown, so a
    // layer above or below is not taken for a neighbour.
    let band = roughing.map_or(0.5 * diameter, |s| 0.5 * s.max(1e-6));
    let mut near = Near::new(diameter, band);
    // Rules 1 to 3, pass by pass: the stations, what each may take, and the
    // zones and short stretches each pass finds on its own.
    let mut plans: Vec<Plan> = Vec::with_capacity(passes.len());
    for pass in passes {
        context.check_cancelled()?;
        let stations = stations(input, &pass, diameter, &mut near, context)?;
        let mut allowed = Vec::with_capacity(stations.len());
        let mut runs = Vec::new();
        let mut start = 0;
        while start < stations.len() {
            let fresh = stations.get(start).is_some_and(|s| s.fresh);
            let end = stations
                .iter()
                .skip(start)
                .position(|s| s.fresh != fresh)
                .map_or(stations.len(), |k| start + k);
            let run = stations.get(start..end).unwrap_or_default();
            // A fresh run cuts the whole diameter; a run beside an earlier
            // cut, its stepover: the middle of its widths, so the few
            // stations where one turn meets the next do not set it.
            let width = if fresh {
                diameter
            } else {
                let mut widths: Vec<f64> = run.iter().map(|s| s.width).collect();
                widths.sort_by(f64::total_cmp);
                widths.get(widths.len() / 2).copied().unwrap_or(diameter)
            };
            allowed.extend(run.iter().map(|_| (limit / width).min(flutes)));
            // The run reaches to where the next one starts.
            let from = run.first().map_or(0.0, |st| st.s);
            let to = stations
                .get(end)
                .or_else(|| run.last())
                .map_or(from, |st| st.s);
            runs.push((from, to));
            start = end;
        }
        // The zones over the whole pass, on the depth as a share of what is
        // allowed at each station, against one, so a heavy stretch is not
        // cut short where the width the pass cuts changes (CodeRabbit on
        // #1136).
        let at: Vec<(f64, f64)> = stations
            .iter()
            .zip(&allowed)
            .map(|(st, a)| (st.s, st.depth / a))
            .collect();
        let (found, spiked) = zones(&at, 1.0, diameter);
        let own: Vec<bool> = stations
            .iter()
            .map(|st| found.iter().any(|z| st.s >= z.start && st.s <= z.end))
            .collect();
        let short: Vec<usize> = spiked
            .iter()
            .filter_map(|spike| stations.iter().position(|st| st.s >= spike.at))
            .collect();
        plans.push(Plan {
            pass,
            stations,
            allowed,
            own,
            short,
            runs,
        });
    }
    // Rule 4: across neighbouring passes.
    let relieve_at = smooth(&plans, diameter, band);
    // Rules 5 to 8: the layers over each zone, before its pass.
    let mut out = Vec::with_capacity(plans.len());
    let mut layered_at: Vec<bool> = Vec::with_capacity(plans.len());
    let (mut relieved, mut layers_made, mut spikes) = (0_usize, 0_usize, Vec::new());
    // The points the layers add, against the operation's Most points for
    // layers (NFR-07).
    let most_points = parameters
        .integer(parameter::RELIEF_POINTS)
        .ok()
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(DEFAULT_RELIEF_POINTS);
    let mut points_made = already;
    // Roughing's halves still past the limit: (X, A, half, allowed).
    let mut beyond: Vec<(f64, f64, f64, f64)> = Vec::new();
    for (plan, marks) in plans.into_iter().zip(relieve_at) {
        let Plan {
            mut pass,
            stations,
            allowed,
            short,
            runs,
            ..
        } = plan;
        // The zones once more, over the whole pass, on the stations marked.
        let at: Vec<(f64, f64)> = stations
            .iter()
            .zip(&marks)
            .map(|(st, m)| (st.s, if *m { 2.0 } else { 0.0 }))
            .collect();
        let found = zones(&at, 1.0, diameter).0;
        let inside = |s: f64| found.iter().any(|z| s >= z.start && s <= z.end);
        for k in short {
            if let (Some(st), Some(a)) = (stations.get(k), allowed.get(k))
                && !inside(st.s)
            {
                spikes.push((st.point.tip.x, st.point.a.value(), st.depth, *a));
            }
        }
        // Each zone in parts of one width, each with its own layer count;
        // a part shorter than three diameters joins its neighbour.
        let pieces: Vec<Zone> = found
            .iter()
            .flat_map(|z| {
                parts(z, &runs, diameter).into_iter().map(|(a, b)| Zone {
                    start: a,
                    end: b,
                    deepest: z.deepest,
                })
            })
            .collect();
        for zone in pieces {
            let within = || {
                stations
                    .iter()
                    .zip(&allowed)
                    .filter(|(st, _)| st.s >= zone.start && st.s <= zone.end)
            };
            let deepest = within().map(|(st, _)| st.depth).fold(0.0_f64, f64::max);
            let least = within().map(|(_, a)| *a).fold(f64::INFINITY, f64::min);
            // A zone that rule 4 brought in may be within the limit on its
            // own: it still takes two layers, so its edges line up with its
            // neighbours'.
            let n = match roughing {
                Some(_) => 2,
                None => layer_count(deepest, least).max(2),
            };
            if deepest <= 0.0 {
                continue;
            }
            if roughing.is_some() {
                // Each station's half against its own allowance (CodeRabbit
                // on #1136): the worst of those still past it, if any.
                let worst = within()
                    .filter(|(st, a)| st.depth / 2.0 > **a)
                    .max_by(|a, b| (a.0.depth / a.1).total_cmp(&(b.0.depth / b.1)))
                    .map(|(st, a)| (st.point.tip.x, st.point.a.value(), st.depth / 2.0, *a));
                beyond.extend(worst);
            }
            let (span, span_allowed): (Vec<&Station>, Vec<f64>) = stations
                .iter()
                .zip(&allowed)
                .filter(|(s, _)| s.s >= zone.start - diameter && s.s <= zone.end + diameter)
                .unzip();
            if n > MOST_LAYERS {
                return Err(PathError::parameter(
                    parameter::TOOL_LOAD_LIMIT,
                    format!(
                        "Limit tool load would cut the stock over these passes in {} where \
                         it is deepest, more than the {MOST_LAYERS} it cuts over one stretch. \
                         Set a larger Largest cut section for this operation, rough the part \
                         first in this setup, or take a smaller stepover",
                        crate::counted(n, "layer", "layers"),
                    ),
                ));
            }
            context.check_cancelled()?;
            let axis = |a: Degrees| input.rotary.tool_axis(a).get();
            let room = most_points.saturating_sub(points_made);
            // Finishing's layers follow the stock; roughing's half stands
            // level, at most half a Stepdown up (decision record 0774).
            let tops = if roughing.is_some() {
                vec![deepest; span.len()]
            } else {
                stock_heights(&span, diameter)
            };
            // Refused before making any where one traverse a layer is
            // already too many; the layers count the rest as they go.
            let layers = if span.len().saturating_mul(n - 1) > room {
                Some(Layers::TooMany)
            } else {
                layered(
                    &axis,
                    &span,
                    &tops,
                    &span_allowed,
                    n,
                    slope,
                    steepest,
                    diameter,
                    room,
                    context,
                )?
            };
            if matches!(layers, Some(Layers::TooMany)) {
                return Err(PathError::parameter(
                    parameter::RELIEF_POINTS,
                    format!(
                        "Limit tool load would cut the stock over these passes in {} or \
                         more where it is deepest, more points than the Most points for \
                         layers, {most_points}, allows. Raise it, set a larger Largest cut \
                         section for this operation, rough the part first in this setup, or \
                         take a smaller stepover",
                        crate::counted(n, "layer", "layers"),
                    ),
                ));
            }
            if let Some(Layers::Made(mut layered)) = layers {
                points_made += layered.points.len();
                // It cuts first: it starts what the pass started, from the
                // same stock, linked the same way.
                layered.helical_pass_start = pass.helical_pass_start;
                layered.stock.clone_from(&pass.stock);
                layered.low_link = pass.low_link;
                layered.turn_above = pass.turn_above;
                pass.helical_pass_start = false;
                // Where the layers end above where the pass itself starts,
                // the tool goes down there without a retract (Q4 rule 7;
                // CodeRabbit on #1136); elsewhere the pass is linked as the
                // strategy links its passes.
                if let (Some(end), Some(first)) = (layered.points.last(), pass.points.first())
                    && (end.tip - first.tip).length() <= diameter + deepest
                {
                    pass.low_link = true;
                }
                out.push(layered);
                layered_at.push(true);
                relieved += 1;
                layers_made += n - 1;
            }
        }
        out.push(pass);
        layered_at.push(false);
    }
    let note = (relieved > 0).then(|| {
        Notice::information(format!(
            "Limit tool load cut {} first, in {} above the passes, {}; the depths are read \
             from the stock as it is before this operation",
            crate::counted(relieved, "heavy stretch", "heavy stretches"),
            crate::counted(layers_made, "layer", "layers"),
            if beyond.is_empty() {
                format!("each no deeper than the largest cut section of {limit} mm² allows")
            } else {
                format!(
                    "planned to the largest cut section of {limit} mm², with some still past \
                     it (see the warning)"
                )
            },
        ))
        .about(topic::TOOL_LOAD)
    });
    let warning =
        spikes
            .iter()
            .max_by(|a, b| a.2.total_cmp(&b.2))
            .map(|&(x, a, depth, allowed)| {
                Notice::warning(format!(
                    "Limit tool load left {} shorter than three tool diameters as {}, the deepest \
                 with the tool tip at {}, A {a:.1}°, with {depth:.3} mm of stock over the pass where \
                 the largest cut section allows {allowed:.3} mm. Relieving so short a stretch \
                 would only peck at it; rough it first or lower the stepover there",
                    crate::counted(spikes.len(), "heavy stretch", "heavy stretches"),
                    if spikes.len() == 1 {
                        "it is"
                    } else {
                        "they are"
                    },
                    crate::words::x(x),
                ))
                .about(topic::TOOL_LOAD)
            });
    let past = beyond
        .iter()
        .max_by(|a, b| (a.2 / a.3).total_cmp(&(b.2 / b.3)))
        .map(|&(x, a, half, allowed)| {
            Notice::warning(format!(
                "Limit tool load could not keep {} within the largest cut section of {limit} \
                 mm²: cut in two layers of half the Stepdown, the worst with the tool tip at {}, A \
                 {a:.1}° still takes {half:.3} mm where {allowed:.3} mm is allowed. Take a \
                 smaller Stepdown or Stepover there",
                crate::counted(beyond.len(), "heavy stretch", "heavy stretches"),
                crate::words::x(x),
            ))
            .about(topic::TOOL_LOAD)
        });
    Ok(Relief {
        passes: out,
        layered: layered_at,
        note,
        warnings: warning.into_iter().chain(past).collect(),
        points: points_made,
    })
}

/// The stations along `pass`, no further apart than a tenth of the tool's
/// diameter (rule 1), with the depth of the stock over each and the width
/// cut there by `near`, which they then join.
fn stations(
    input: &StrategyInput<'_>,
    pass: &Pass,
    diameter: f64,
    near: &mut Near,
    context: &JobContext,
) -> Result<Vec<Station>> {
    let step = STATION_FRACTION * diameter;
    // The stock as it is when the pass starts, where the strategy tracks it.
    let stock: &dyn StockModel = pass.stock.as_ref().map_or(input.stock, |s| s.0.as_ref());
    let mut points: Vec<(f64, CutPoint)> = Vec::new();
    let mut s = 0.0;
    let mut checks = Checks::default();
    for pair in pass.points.windows(2) {
        let [p, q] = pair else { continue };
        let length = (q.tip - p.tip).length();
        if !length.is_finite() {
            continue;
        }
        if points.is_empty() {
            points.push((0.0, *p));
        }
        let parts = ((length / step).ceil() as usize).clamp(1, 1_000_000);
        for k in 1..=parts {
            checks.tick(context)?;
            let t = k as f64 / parts as f64;
            points.push((s + t * length, blend(&input.rotary, p, q, t)));
        }
        s += length;
    }
    let radius = 0.5 * diameter;
    let mut out: Vec<Station> = Vec::with_capacity(points.len());
    // A station joins `near` once the pass has gone two diameters on, so a
    // pass is not fresh only beside itself.
    let mut joined = 0;
    for (i, (s, point)) in points.into_iter().enumerate() {
        // A long pass still stops soon when the job is cancelled.
        if i % CANCEL_EVERY == 0 {
            context.check_cancelled()?;
        }
        while let Some(st) = out.get(joined) {
            if s - st.s <= 2.0 * diameter {
                break;
            }
            near.add(st.point.tip);
            joined += 1;
        }
        let depth = depth_over(input, stock, &point, radius);
        let nearest = near.nearest(point.tip);
        out.push(Station {
            s,
            point,
            depth,
            width: nearest.unwrap_or(diameter).min(diameter),
            fresh: nearest.is_none_or(|d| d > FRESH_WIDTH * diameter),
        });
    }
    for st in out.get(joined..).unwrap_or_default() {
        near.add(st.point.tip);
    }
    Ok(out)
}

/// The point a fraction `t` of the way along the straight move from `p` to
/// `q`. The move is straight in the machine's axes, so its points are
/// blended there, not along the chord in the part: on a large radius a
/// chord point lies inside the surface (CodeRabbit on #1169). A move with A
/// fixed is the same either way.
pub(crate) fn blend(rotary: &RotaryMapping, p: &CutPoint, q: &CutPoint, t: f64) -> CutPoint {
    // `q`'s A may be any whole-turn equivalent: blend towards the one
    // nearest `p`'s, or 5 and 365 degrees would meet at 185 (CodeRabbit on
    // #1169).
    let q_a = crate::rotary::nearest_turn(q.a, p.a);
    let a = Degrees(p.a.value() + (q_a.value() - p.a.value()) * t);
    let at = |from: Point3, to: Point3| {
        let (u, v) = (rotary.to_axis(from, p.a), rotary.to_axis(to, q_a));
        rotary.to_model(
            AxisPosition {
                along: u.along + (v.along - u.along) * t,
                across: u.across + (v.across - u.across) * t,
                height: u.height + (v.height - u.height) * t,
            },
            a,
        )
    };
    CutPoint {
        tip: at(p.tip, q.tip),
        a,
        contact: at(p.contact, q.contact),
    }
}

/// How deep the stock stands over the tool's end at `point`, along the tool
/// axis, over the disc of the tool's `radius`; zero where there is none.
fn depth_over(
    input: &StrategyInput<'_>,
    stock: &dyn StockModel,
    point: &CutPoint,
    radius: f64,
) -> f64 {
    let axis = input.rotary.tool_axis(point.a);
    match stock.top_over_disc(point.tip, axis, radius) {
        Some(top) if top.is_finite() => top.max(0.0),
        Some(_) => 0.0,
        None => {
            // A stock that cannot read a disc (rotary roughing's carried
            // stock) is read by rays down the tool axis across the disc: at
            // its centre and at points round it, half way out and at its
            // edge, taking the highest (CodeRabbit on #1136: the centre alone
            // misses a shoulder under the tool's edge).
            let up = axis.get();
            let Ok(down) = UnitVec3::new(up * -1.0) else {
                return 0.0;
            };
            // Across the disc: X, and the direction round the axis.
            let along = Vec3::new(1.0, 0.0, 0.0);
            let round = up.cross(along);
            let reach = 2.0 * (stock.max_radius().unwrap_or(0.0) + 1.0);
            let mut deepest = 0.0_f64;
            let mut read = |offset: Vec3| {
                let at = point.tip + offset;
                let length = reach + (at - Point3::ORIGIN).length();
                if let Some(d) = stock.ray_entry(at + up * length, down, length) {
                    deepest = deepest.max(length - d);
                }
            };
            read(Vec3::new(0.0, 0.0, 0.0));
            for ring in [0.5, 1.0] {
                for k in 0..DISC_RAYS {
                    let t = std::f64::consts::TAU * k as f64 / DISC_RAYS as f64;
                    read((along * t.cos() + round * t.sin()) * (ring * radius));
                }
            }
            deepest
        }
    }
}

/// The rays read round each ring of the disc where the stock answers no
/// disc query.
const DISC_RAYS: usize = 8;

/// How many steps of a loop go by between checks that the job is not
/// cancelled.
const CANCEL_EVERY: usize = 1024;

/// Counts a loop's steps and checks the job is not cancelled every
/// [`CANCEL_EVERY`] of them, so a long pass or traverse still stops soon
/// (CodeRabbit's follow-up on #1136).
#[derive(Default)]
struct Checks(usize);

impl Checks {
    fn tick(&mut self, context: &JobContext<'_>) -> Result<()> {
        self.0 += 1;
        if self.0.is_multiple_of(CANCEL_EVERY) {
            context.check_cancelled()?;
        }
        Ok(())
    }
}

/// The height of the stock over each station of `span` that the layers are
/// shares of, mm above the pass (decision record 0774): the highest reading
/// within [`STATION_FRACTION`] of the tool's `diameter` along the pass, so a
/// layer is up beside taller stock before the tool reaches it and comes
/// down only once clear of it. Where there is no stock over the pass (past
/// the end of the bar, or a gap), it runs on level from the nearest stock,
/// or straight between the stock either side: nothing is cut there.
fn stock_heights(span: &[&Station], diameter: f64) -> Vec<f64> {
    // A hair over, so the stations either side always count.
    let reach = STATION_FRACTION * diameter * (1.0 + 1e-6);
    let depth = |k: usize| span.get(k).map_or(0.0, |st| st.depth.max(0.0));
    // The highest within `reach` of each station: `window` holds the
    // stations that may yet be it, their depths falling.
    let mut window: VecDeque<usize> = VecDeque::new();
    let mut next = 0;
    let mut out: Vec<f64> = Vec::with_capacity(span.len());
    for st in span {
        while span.get(next).is_some_and(|n| n.s - st.s <= reach) {
            while window.back().is_some_and(|&b| depth(b) <= depth(next)) {
                window.pop_back();
            }
            window.push_back(next);
            next += 1;
        }
        while window
            .front()
            .and_then(|&f| span.get(f))
            .is_some_and(|f| st.s - f.s > reach)
        {
            window.pop_front();
        }
        out.push(window.front().map_or(0.0, |&f| depth(f)));
    }
    // The stations with no stock over them, from the stock either side.
    let mut before: Option<(f64, f64)> = None;
    let mut k = 0;
    while k < out.len() {
        let at = |k: usize| span.get(k).map_or(0.0, |st| st.s);
        if let Some(h) = out.get(k).copied().filter(|h| *h > 0.0) {
            before = Some((at(k), h));
            k += 1;
            continue;
        }
        let end = out
            .iter()
            .skip(k)
            .position(|h| *h > 0.0)
            .map_or(out.len(), |n| k + n);
        let after = out.get(end).map(|h| (at(end), *h));
        for j in k..end {
            let height = match (before, after) {
                (Some((s0, h0)), Some((s1, h1))) if s1 > s0 => {
                    h0 + (h1 - h0) * (at(j) - s0) / (s1 - s0)
                }
                (Some((_, h)), _) | (None, Some((_, h))) => h,
                (None, None) => 0.0,
            };
            if let Some(o) = out.get_mut(j) {
                *o = height;
            }
        }
        k = end;
    }
    out
}

/// What the layers over one heavy stretch came to.
enum Layers {
    /// The layers as one pass.
    Made(Pass),
    /// More points than there is room for.
    TooMany,
}

/// The layers over one heavy stretch `span` as one pass: `n - 1` layers above
/// the pass (the pass itself is the last), cut back and forth and never
/// retracting (rules 5 to 7). Each layer stands the same share of the way
/// from the pass to `tops` at every point: layer `k` is `(n - k) / n` of it.
/// With the height of the stock there ([`stock_heights`]) it stays within
/// the stock (decision record 0774). On level stock it goes
/// down into material by `slope` (rise over run). Where the stock falls,
/// gradually or by a step, it goes down into it no steeper than `steepest`,
/// except as far as an earlier traverse already cut, where it cuts nothing. `allowed` is the depth each station
/// may take, `axis` the tool axis at a rotary angle and `room` the most
/// points to make.
#[allow(clippy::too_many_arguments)]
fn layered(
    axis: &dyn Fn(Degrees) -> Vec3,
    span: &[&Station],
    tops: &[f64],
    allowed: &[f64],
    n: usize,
    slope: f64,
    steepest: f64,
    diameter: f64,
    room: usize,
    context: &JobContext,
) -> Result<Option<Layers>> {
    if span.len() < 2 || n < 2 {
        return Ok(None);
    }
    /// One station's stock as the layers cut it.
    struct Column<'a> {
        st: &'a Station,
        /// The height of the stock before the layers, mm above the pass.
        top: f64,
        /// The height it is cut to so far.
        left: f64,
        allowed: f64,
    }
    let mut columns: Vec<Column<'_>> = span
        .iter()
        .zip(tops)
        .zip(allowed)
        .map(|((st, top), allowed)| Column {
            st,
            top: *top,
            left: *top,
            allowed: *allowed,
        })
        .collect();
    let mut points: Vec<CutPoint> = Vec::new();
    let mut checks = Checks::default();
    let mut height: Option<f64> = None;
    for k in 1..n {
        let share = (n - k) as f64 / n as f64;
        let next = (n - k - 1) as f64 / n as f64;
        // Every traverse goes at least the ramp's fall over a diameter down
        // into a dip a diameter long, so one that long is cut down in this
        // many. A shorter one is not pecked at (rule 3): each layer after
        // passes level over it from the stock beside it, so it is cut down
        // with that stock.
        let deepest = columns.iter().map(|c| c.top).fold(0.0_f64, f64::max);
        let most = (deepest / n as f64 / (slope * diameter)).ceil() + 2.0;
        let mut traverse = 0.0;
        while traverse < most {
            traverse += 1.0;
            context.check_cancelled()?;
            // The station before: its place, its point and axis, and the
            // layer's height there.
            let mut last: Option<(f64, Point3, Vec3, f64)> = None;
            // How much of the stock's fall on this traverse the tool has
            // still to come down by.
            let mut behind = 0.0_f64;
            for c in &mut columns {
                checks.tick(context)?;
                let axis = axis(c.st.point.a);
                let tip = c.st.point.tip;
                let target = c.top * share;
                let h = match (height, last) {
                    // The first layer starts at its height, as the pass does.
                    (None, _) => target,
                    (Some(h), None) => h.max(target),
                    (Some(h), Some((s, from, from_axis, before))) => {
                        let run = (c.st.s - s).abs();
                        let fall = (before - target).max(0.0);
                        // How far the tool travels up there: more than along
                        // the pass, where it turns about the axis.
                        let travel = ((tip + axis * target) - (from + from_axis * target)).length();
                        // Down by what the stock has fallen and by the
                        // ramp, together no steeper than `steepest`; past
                        // that, only to what is cut already. The rest of
                        // the fall is made up further on.
                        behind += fall;
                        let ramp = run * slope;
                        let down = (behind + ramp).min(travel * steepest).max(ramp);
                        let to = (h - down).min(c.left).max(target);
                        behind = (behind - (h - to).max(0.0)).clamp(0.0, to - target);
                        to
                    }
                };
                last = Some((c.st.s, tip, axis, target));
                height = Some(h);
                c.left = c.left.min(h);
                let raised = CutPoint {
                    tip: tip + axis * h,
                    a: c.st.point.a,
                    contact: c.st.point.contact + axis * h,
                };
                if points.last().is_none_or(|p| p.tip != raised.tip) {
                    if points.len() >= room {
                        return Ok(Some(Layers::TooMany));
                    }
                    points.push(raised);
                }
            }
            columns.reverse();
            // What is left is not gone over again where the next cut can
            // take it within what is allowed. Stock no deeper than allowed
            // never needs it.
            if columns.iter().all(|c| {
                c.left <= c.top * share + 1e-9
                    || c.left - c.top * next <= c.allowed
                    || c.st.depth <= c.allowed
            }) {
                break;
            }
        }
    }
    Ok((points.len() >= 2).then(|| {
        Layers::Made(Pass {
            turn_above: None,
            proven: false,
            helical_pass_start: false,
            low_link: false,
            points,
            stock: None,
            rapids: Vec::new(),
            plunge_fed: Vec::new(),
        })
    }))
}

/// The tool tips the operation has cut so far, on a grid of cells `reach`
/// wide, to find how far a station is from the earlier cut beside it.
struct Near {
    reach: f64,
    /// How far from the rotary axis a tip may differ and still count.
    band: f64,
    cells: BTreeMap<(i64, i64, i64), Vec<Point3>>,
}

impl Near {
    fn new(reach: f64, band: f64) -> Self {
        Self {
            band,
            reach: if reach.is_finite() && reach > 0.0 {
                reach
            } else {
                1.0
            },
            cells: BTreeMap::new(),
        }
    }

    fn cell(&self, p: Point3) -> Option<(i64, i64, i64)> {
        let c = |v: f64| {
            let k = (v / self.reach).floor();
            (k.is_finite() && k.abs() < 1e15).then_some(k as i64)
        };
        Some((c(p.x)?, c(p.y)?, c(p.z)?))
    }

    fn add(&mut self, p: Point3) {
        if let Some(c) = self.cell(p) {
            self.cells.entry(c).or_default().push(p);
        }
    }

    /// The distance to the nearest tip within the reach, if any.
    fn nearest(&self, p: Point3) -> Option<f64> {
        let (i, j, k) = self.cell(p)?;
        let mut best: Option<f64> = None;
        for di in -1..=1 {
            for dj in -1..=1 {
                for dk in -1..=1 {
                    for q in self
                        .cells
                        .get(&(i + di, j + dj, k + dk))
                        .into_iter()
                        .flatten()
                    {
                        let d = (*q - p).length();
                        let level = (q.y.hypot(q.z) - p.y.hypot(p.z)).abs();
                        if d <= self.reach && level <= self.band && best.is_none_or(|b| d < b) {
                            best = Some(d);
                        }
                    }
                }
            }
        }
        best
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::float_cmp)]

    use super::*;

    #[test]
    fn req_op_29_a_point_between_the_ends_of_a_turning_move_stays_on_the_surface() {
        // CodeRabbit on #1169: a 5 degree move over a 100 mm radius. The
        // chord's middle lies 0.095 mm inside the surface; blended in the
        // machine's axes, the middle is on the radius.
        let rotary = RotaryMapping::of_profile(
            &openchuck_types::machine::MachineProfile::example_x_rotary(),
        );
        let on = |angle: f64| {
            let a = Degrees(angle);
            rotary.to_model(
                AxisPosition {
                    along: 5.0,
                    across: 0.0,
                    height: 100.0,
                },
                a,
            )
        };
        let (p, q) = (
            CutPoint {
                tip: on(0.0),
                a: Degrees(0.0),
                contact: on(0.0),
            },
            CutPoint {
                tip: on(5.0),
                a: Degrees(5.0),
                contact: on(5.0),
            },
        );
        let middle = blend(&rotary, &p, &q, 0.5);
        let radius = middle.tip.y.hypot(middle.tip.z);
        assert!((radius - 100.0).abs() < 1e-9, "{radius}");
        assert!((middle.a.value() - 2.5).abs() < 1e-12);
        // The same move with A written a turn on is the same blend.
        let turned = CutPoint {
            a: Degrees(365.0),
            ..q
        };
        let around = blend(&rotary, &p, &turned, 0.5);
        assert!((around.tip - middle.tip).length() < 1e-9);
        assert!((around.a.value() - 2.5).abs() < 1e-9);
        // Fixed A is the straight line between the ends.
        let fixed = blend(
            &rotary,
            &p,
            &CutPoint {
                a: Degrees(0.0),
                ..p
            },
            0.5,
        );
        assert!((fixed.tip - p.tip).length() < 1e-12);
    }

    #[test]
    fn req_op_29_a_zone_is_not_cut_short_where_the_width_it_cuts_changes() {
        // CodeRabbit on #1136: a heavy stretch 20 mm long with a 4 mm tool,
        // where the pass changes from a first cut to a cut beside an earlier
        // one at 11 mm: neither part reaches three diameters, so the zone is
        // kept whole, not left as two spikes.
        let zone = Zone {
            start: 0.0,
            end: 20.0,
            deepest: 3.0,
        };
        let runs = [(0.0, 11.0), (11.0, 20.0)];
        assert_eq!(parts(&zone, &runs, 4.0), vec![(0.0, 20.0)]);
        // Long enough parts keep their own layer counts.
        let long = Zone {
            start: 0.0,
            end: 40.0,
            deepest: 3.0,
        };
        let runs = [(-5.0, 25.0), (25.0, 45.0)];
        assert_eq!(parts(&long, &runs, 4.0), vec![(0.0, 25.0), (25.0, 40.0)]);
        // A short part between two long ones joins the one before it.
        let runs = [(-5.0, 18.0), (18.0, 22.0), (22.0, 45.0)];
        assert_eq!(parts(&long, &runs, 4.0), vec![(0.0, 22.0), (22.0, 40.0)]);
        // A short first part joins the one after it.
        let runs = [(-5.0, 5.0), (5.0, 45.0)];
        assert_eq!(parts(&long, &runs, 4.0), vec![(0.0, 40.0)]);
        // With no width read over it, the zone is kept whole.
        assert_eq!(parts(&long, &[], 4.0), vec![(0.0, 40.0)]);
    }

    #[test]
    fn req_nfr_07_a_long_loop_checks_for_cancelling_every_so_many_steps() {
        // CodeRabbit's follow-up on #1136: the sampling of a pass and each
        // traverse of the layers tick a counter that checks the job every
        // CANCEL_EVERY steps, so a pass or traverse of millions of steps
        // still stops soon after a cancel.
        use openchuck_types::job::{CancelToken, NoProgress};
        let cancel = CancelToken::new();
        let context = JobContext::new(&cancel, &NoProgress);
        let mut checks = Checks::default();
        for _ in 0..3 * CANCEL_EVERY {
            assert!(checks.tick(&context).is_ok());
        }
        cancel.cancel();
        let mut stopped = None;
        for k in 1..=CANCEL_EVERY {
            if checks.tick(&context).is_err() {
                stopped = Some(k);
                break;
            }
        }
        assert_eq!(stopped, Some(CANCEL_EVERY));
    }

    /// Stations every 0.1 mm along X over 10 mm at Z 10, with the stock
    /// `depth(x)` deep over each.
    fn stretch(depth: impl Fn(f64) -> f64) -> Vec<Station> {
        (0..=100)
            .map(|k| {
                let x = f64::from(k) * 0.1;
                let tip = Point3::new(x, 0.0, 10.0);
                Station {
                    s: x,
                    point: CutPoint {
                        tip,
                        a: Degrees(0.0),
                        contact: tip,
                    },
                    depth: depth(x),
                    width: 1.0,
                    fresh: false,
                }
            })
            .collect()
    }

    /// The layers over `stations` with a 1 mm tool, `allowed` everywhere, at
    /// a 3 degree Ramp angle and a 15 degree Maximum ramp angle, as (X,
    /// height over the pass); `None` past `room`
    /// points.
    fn layers_over(
        stations: &[Station],
        allowed: f64,
        n: usize,
        room: usize,
    ) -> Option<Vec<(f64, f64)>> {
        use openchuck_types::job::{CancelToken, NoProgress};
        let cancel = CancelToken::new();
        let context = JobContext::new(&cancel, &NoProgress);
        let span: Vec<&Station> = stations.iter().collect();
        let axis = |_: Degrees| Vec3::new(0.0, 0.0, 1.0);
        let allowed = vec![allowed; span.len()];
        let slope = 3.0_f64.to_radians().tan();
        let steepest = 15.0_f64.to_radians().tan();
        let tops = stock_heights(&span, 1.0);
        match layered(
            &axis, &span, &tops, &allowed, n, slope, steepest, 1.0, room, &context,
        )
        .unwrap()
        .unwrap()
        {
            Layers::Made(pass) => Some(
                pass.points
                    .iter()
                    .map(|p| (p.tip.x, p.tip.z - 10.0))
                    .collect(),
            ),
            Layers::TooMany => None,
        }
    }

    /// The deepest `points`, then the pass itself, cut at any station of the
    /// stock over `stations` ([`stretch`]).
    fn deepest_cut(stations: &[Station], points: &[(f64, f64)]) -> f64 {
        let mut left: Vec<f64> = stations.iter().map(|st| st.depth).collect();
        let mut deepest = 0.0_f64;
        for (x, h) in points {
            let l = &mut left[(x * 10.0).round() as usize];
            deepest = deepest.max(*l - h);
            *l = l.min(*h);
        }
        left.into_iter().fold(deepest, f64::max)
    }

    #[test]
    fn req_op_29_each_layer_is_its_share_of_the_stock_at_every_point() {
        // Decision record 0774: 12 mm deep at one end and 2 mm at the
        // other, falling steadily, 3 mm allowed: four layers, the pass the
        // last. No layer is above the stock, no cut takes more than is
        // allowed, and each layer reaches its share, or as near it as
        // leaves the next cut no more than is allowed.
        let depth = |x: f64| 12.0 - x;
        let stations = stretch(depth);
        let points = layers_over(&stations, 3.0, 4, 1_000_000).unwrap();
        assert!(deepest_cut(&stations, &points) <= 3.0 + 1e-9);
        for (x, h) in &points {
            // The reading is the highest within a tenth of the tool's
            // diameter, 0.1 mm here.
            assert!(*h <= depth(*x) + 0.1 + 1e-9, "{h} at {x}");
            assert!(*h >= 0.25 * depth(*x) - 1e-9, "{h} at {x}");
        }
        for k in 1..4 {
            let share = f64::from(4 - k) / 4.0;
            for x in [0.0, 4.0, 8.0] {
                let near = points
                    .iter()
                    .filter(|p| (p.0 - x).abs() < 1e-6)
                    .map(|p| (p.1 - share * depth(x)).abs())
                    .fold(f64::INFINITY, f64::min);
                let spare = 3.0 - 0.25 * depth(x);
                assert!(near <= 0.1 + spare, "layer {k} at {x}: {near} off");
            }
        }
    }

    #[test]
    fn req_op_29_gradual_dips_in_the_stock_take_no_more_traverses_than_level_stock() {
        // The stock rises and falls by up to 15 degrees: each layer follows
        // it at its own depth, so it takes the traverses level stock takes,
        // and does not go over the stretch again for the foot of every dip.
        let wavy = stretch(|x| 6.8 + 0.2 * (std::f64::consts::TAU * x / 6.0).cos());
        let level = stretch(|_| 7.0);
        let points = layers_over(&wavy, 2.0, 4, 1_000_000).unwrap();
        let on_level = layers_over(&level, 2.0, 4, 1_000_000).unwrap();
        assert!(
            points.len() <= on_level.len(),
            "{} points, {} on level stock",
            points.len(),
            on_level.len()
        );
        assert!(deepest_cut(&wavy, &points) <= 2.0);
    }

    #[test]
    fn req_op_29_a_layer_enters_falling_stock_no_steeper_than_the_maximum_ramp_angle() {
        // The owner's answer on decision record 0774: where the stock falls,
        // by a long steep slope or by small steps, a layer goes down into
        // uncut material no more steeply than the Maximum ramp angle, 15
        // degrees here. Below that it may only come down to what is cut.
        let steepest = 15.0_f64.to_radians().tan();
        let steep = |x: f64| 5.5 + 1.5 * (std::f64::consts::TAU * x / 6.0).cos();
        let steps = |x: f64| 7.0 - 0.2 * x.floor();
        for (name, stations) in [("steep", stretch(steep)), ("steps", stretch(steps))] {
            let points = layers_over(&stations, 2.0, 4, 1_000_000).unwrap();
            let mut left: Vec<f64> = stations.iter().map(|st| st.depth).collect();
            for pair in points.windows(2) {
                let [(x0, h0), (x, h)] = pair else { continue };
                let l = &mut left[(x * 10.0).round() as usize];
                if *h < *l - 1e-9 {
                    assert!(
                        h0 - h <= (x - x0).abs() * steepest + 1e-9,
                        "{name}: down {} into material at {x}",
                        h0 - h
                    );
                }
                *l = l.min(*h);
            }
            // The load is still held, and in a handful of traverses.
            assert!(deepest_cut(&stations, &points) <= 2.0 + 1e-9, "{name}");
            let traverses = points.len() as f64 / 101.0;
            assert!(traverses <= 18.0, "{name}: {traverses} traverses");
        }
    }

    #[test]
    fn req_op_29_a_layer_goes_into_material_no_steeper_than_the_maximum_ramp_angle_beside_a_step() {
        // 9 mm of stock that drops to 4 mm half way: the layers drop with
        // it, only to what is cut already, and go into the material below
        // at the Maximum ramp angle.
        let depth = |x: f64| if x < 5.0 { 9.0 } else { 4.0 };
        let stations = stretch(depth);
        let points = layers_over(&stations, 3.0, 3, 1_000_000).unwrap();
        assert!(deepest_cut(&stations, &points) <= 3.0 + 1e-9);
        let slope = 15.0_f64.to_radians().tan();
        let mut left: Vec<f64> = (0..=100).map(|k| if k <= 50 { 9.0 } else { 4.0 }).collect();
        let mut last: Option<(f64, f64)> = None;
        for (x, h) in points {
            let k = (x * 10.0).round() as usize;
            if let Some((x0, h0)) = last {
                let into = left[k].min(h0) - h;
                assert!(into <= (x - x0).abs() * slope + 1e-9, "{into} at {x}");
            }
            // Never above the stock, but for a tenth of a diameter beside
            // the step.
            assert!(h <= if x < 5.15 { 9.0 } else { 4.0 }, "{h} at {x}");
            left[k] = left[k].min(h);
            last = Some((x, h));
        }
    }

    #[test]
    fn req_op_29_a_dip_too_short_to_ramp_into_is_not_pecked_at() {
        // A dip 0.5 mm long, half the tool's diameter, between taller
        // stock: at the ramp its floor would take over a hundred traverses
        // a layer. The layers go on after a bounded number, each passing
        // level over the dip from the stock beside it, so no cut there is
        // deeper than allowed (but for the ramp's fall over the dip).
        for (dip, beside, n) in [(6.0, 60.0, 20), (6.0, 9.0, 3), (8.0, 9.0, 3)] {
            let stations = stretch(|x| if (5.0..5.5).contains(&x) { dip } else { beside });
            let points = layers_over(&stations, 3.0, n, 1_000_000).unwrap();
            let traverses = points.len() as f64 / 101.0;
            assert!(traverses < 60.0 * (n - 1) as f64, "{dip}: {traverses}");
            let deepest = deepest_cut(&stations, &points);
            assert!(deepest <= 3.0 + 0.5 * 0.0525, "{dip}: {deepest}");
        }
    }

    #[test]
    fn req_op_29_over_a_gap_in_the_stock_a_layer_runs_on_level() {
        // No stock before X 2, between X 5 and X 6, or after X 8: the
        // layers neither dive to the pass there nor climb out of it.
        let stations = stretch(|x| {
            if (2.0..5.0).contains(&x) || (6.0..8.0).contains(&x) {
                6.0
            } else {
                f64::NEG_INFINITY
            }
        });
        let points = layers_over(&stations, 3.0, 2, 1_000_000).unwrap();
        assert!(points.iter().all(|p| (p.1 - 3.0).abs() < 1e-9));
        // And with none at all there is nothing to stand on.
        let none = stretch(|_| 0.0);
        let span: Vec<&Station> = none.iter().collect();
        assert!(stock_heights(&span, 1.0).iter().all(|h| *h == 0.0));
    }

    #[test]
    fn req_op_29_req_nfr_07_the_layers_stop_at_the_points_they_may_make() {
        // CodeRabbit's follow-up on #1136: every ramp counts against Most
        // points for layers, and a cancelled job stops.
        use openchuck_types::job::{CancelToken, NoProgress};
        let stations = stretch(|_| 10.0);
        let points = layers_over(&stations, 1.0, 10, 1_000_000).unwrap();
        // Ramps and all: more than a traverse a layer.
        assert!(points.len() > 9 * 101, "{}", points.len());
        assert!(layers_over(&stations, 1.0, 10, points.len()).is_some());
        assert!(layers_over(&stations, 1.0, 10, points.len() - 1).is_none());
        let cancel = CancelToken::new();
        cancel.cancel();
        let context = JobContext::new(&cancel, &NoProgress);
        let span: Vec<&Station> = stations.iter().collect();
        let axis = |_: Degrees| Vec3::new(0.0, 0.0, 1.0);
        let allowed = vec![1.0; span.len()];
        assert!(
            layered(
                &axis, &span, &allowed, &allowed, 10, 0.05, 0.05, 1.0, 1_000_000, &context
            )
            .is_err()
        );
    }

    /// Stations every tenth of a 4 mm tool along 200 mm, with the depth
    /// `depth(s)`.
    fn along(depth: impl Fn(f64) -> f64) -> Vec<(f64, f64)> {
        (0..=2000)
            .map(|k| {
                let s = f64::from(k) * 0.1;
                (s, depth(s))
            })
            .collect()
    }

    #[test]
    fn req_op_29_a_narrow_rib_is_warned_and_not_relieved() {
        // A rib 6 mm long (1.5 diameters), three times the allowed depth.
        let stations = along(|s| {
            if (100.0..106.0).contains(&s) {
                3.0
            } else {
                0.5
            }
        });
        let (found, spikes) = zones(&stations, 1.0, 4.0);
        assert!(found.is_empty(), "{found:?}");
        assert_eq!(spikes.len(), 1);
        assert_eq!(spikes[0].depth, 3.0);
        assert!((100.0..106.0).contains(&spikes[0].at));
    }

    #[test]
    fn req_op_29_a_broad_band_is_one_zone() {
        let stations = along(|s| if (50.0..150.0).contains(&s) { 2.5 } else { 0.5 });
        let (found, spikes) = zones(&stations, 1.0, 4.0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(spikes.is_empty());
        assert!((found[0].start - 50.0).abs() < 0.11);
        assert!((found[0].end - 149.9).abs() < 0.11);
        assert_eq!(found[0].deepest, 2.5);
        assert_eq!(layer_count(found[0].deepest, 1.0), 3);
    }

    #[test]
    fn req_op_29_a_depth_wandering_about_the_threshold_does_not_toggle() {
        // Between 0.85 and 1.15 of the allowed depth over 100 mm: one zone,
        // since it never falls below 80 % (rule 2).
        let stations = along(|s| {
            if (50.0..150.0).contains(&s) {
                1.0 + 0.15 * (s * 3.0).sin()
            } else {
                0.2
            }
        });
        let (found, _) = zones(&stations, 1.0, 4.0);
        assert_eq!(found.len(), 1, "{found:?}");
    }

    #[test]
    fn req_op_29_zones_less_than_two_diameters_apart_are_merged() {
        // Two 20 mm bands 5 mm apart (1.25 diameters): one zone.
        let stations = along(|s| {
            if (40.0..60.0).contains(&s) || (65.0..85.0).contains(&s) {
                2.0
            } else {
                0.1
            }
        });
        let (merged, _) = zones(&stations, 1.0, 4.0);
        assert_eq!(merged.len(), 1, "{merged:?}");
        // 20 mm apart (5 diameters): two.
        let stations = along(|s| {
            if (40.0..60.0).contains(&s) || (80.0..100.0).contains(&s) {
                2.0
            } else {
                0.1
            }
        });
        assert_eq!(zones(&stations, 1.0, 4.0).0.len(), 2);
    }

    #[test]
    fn req_op_29_req_nfr_07_nonsense_gives_nothing_to_relieve() {
        let stations = vec![(0.0, f64::NAN), (1.0, 5.0), (f64::INFINITY, 5.0)];
        assert_eq!(zones(&stations, 0.0, 4.0), (Vec::new(), Vec::new()));
        assert_eq!(zones(&stations, 1.0, f64::NAN), (Vec::new(), Vec::new()));
        assert_eq!(layer_count(f64::NAN, 1.0), 1);
        assert_eq!(layer_count(0.5, 1.0), 1);
        // No cap: a count past what relief cuts is refused, not cut in
        // fewer, deeper layers (CodeRabbit on #1136).
        assert_eq!(layer_count(30.0, 0.001), 30_000);
    }
}
