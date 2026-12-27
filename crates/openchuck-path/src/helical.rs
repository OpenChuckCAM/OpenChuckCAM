// SPDX-License-Identifier: AGPL-3.0-or-later
//! Helical finishing on the whole model: the first wrap-family strategy
//! (OP-04; work breakdown slice 5 item 5, completed in slice 12; decision
//! record 0018 item 12).
//!
//! A vertical tool over the rotary axis follows a helix about it: A turns
//! once every `stepover` mm of X (the pitch), so the passes are `stepover`
//! apart along the axis. In the development of the cylinder (x, s = R A) the
//! helix is a straight line, which is why the strategy needs no 2D offset of
//! its own; the region offsets of [`crate::unroll`] arrive with selections in
//! slice 12. At each point the tool is dropped onto the surface
//! ([`crate::SurfaceSource::drop_tool`]), so the cutter rides the surface
//! whatever its shape.
//!
//! **Path fitting.** The machine moves in a straight line in X, Y, Z and A
//! between two points, so the points are chosen by bisection: a move is split
//! until the tool, at the middle of the move and at the middles of its halves
//! on the straight machine path, is within [`CHORD_FACTOR`] times the
//! toolpath tolerance of where the tool would be if dropped there, measured
//! **along the tool's contact normal** (the factor settles OI-08, decision
//! record 0018 item 12; the normal, decision 0113 item 4; the quarter points,
//! decision 0115). The angle step never exceeds `max_angle_step`.
//!
//! **Stock to leave** drops a tool grown by the amount
//! ([`crate::cutter::grow_profile`]), so the surface is left `stock_to_leave`
//! mm proud everywhere, and the cutter contact is taken on the original tool.
//!
//! Where the tool is over no material (past the ends of a part whose
//! surface does not reach under it) the pass is split there and the shared
//! services link the pieces.

use crate::notice::{Notice, topic};
use openchuck_types::geometry::Point3;
use std::collections::BTreeMap;

use openchuck_types::job::JobContext;
use openchuck_types::tool::profile::RevolvedProfile;
use openchuck_types::units::Degrees;

use crate::adaptive::{self, Counting, Family, Interval, Pose, Track};
use crate::cutter;
use crate::error::{PathError, Result};
use crate::extend::Extension;
use crate::faces;
use crate::params::{ParameterKind, ParameterSchema, ParameterSpec, Parameters, Unit, names};
use crate::region::RegionConstraint;
use crate::rotary::RotaryMapping;
use crate::scallop;
use crate::strategy::{LeaveZone, Pass, Strategy, StrategyInput, StrategyOutput};
use crate::wrap_fit::{Fit, ZoneFit, fit_region, region_index, region_spacing, zone_fits};

pub use crate::wrap_fit::CHORD_FACTOR;

/// The furthest apart, in millimetres of path at the part's largest radius,
/// that the points of a helix are when a region constraint applies.
pub const CONSTRAINED_SPACING: f64 = 0.1;

/// Most points one strategy run may make; a larger job is refused rather
/// than run out of memory (NFR-07).
const MAX_SEEDS: f64 = 5.0e6;

/// Helical finishing of the whole model.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HelicalFinishing;

/// The registry name of [`HelicalFinishing`].
pub const NAME: &str = "helical_finishing";

/// Parameter names specific to helical finishing.
pub mod parameter {
    /// Which way A turns as X increases: `positive` or `negative`.
    pub const ROTATION: &str = "rotation";
    /// A at the start of the helix, degrees.
    pub const START_ANGLE: &str = "start_angle";
    /// The largest A step between points, degrees.
    pub const MAX_ANGLE_STEP: &str = "max_angle_step";
    /// The cusp height a ball-end or bull-nose tool may leave, mm; 0 is off.
    pub const SCALLOP: &str = "scallop";
    /// The shape of the passes: [`HELIX`] or [`RINGS`] (decision record 0390).
    pub const PASS_SHAPE: &str = "pass_shape";
    /// One continuous helix: the default, as before the option.
    pub const HELIX: &str = "helix";
    /// One whole turn at a time at a fixed X, joined by steps along the part
    /// at the start angle.
    pub const RINGS: &str = "rings";
    /// How the tool moves from one ring to the next: [`SHARP`] or
    /// [`BLENDED`] (decision record 0545). Shown only with [`RINGS`].
    pub const RING_STEP: &str = "ring_step";
    /// A step along X with A held: the shape before decision record 0545,
    /// and the value of an operation saved without the setting.
    pub const SHARP: &str = "sharp";
    /// After each whole ring, a helix piece to the next ring over
    /// [`RING_BLEND_ANGLE`] degrees.
    pub const BLENDED: &str = "blended";
    /// How far A turns over a blended step, degrees: more than 0, at most
    /// 180 (decision record 0545 item 3).
    pub const RING_BLEND_ANGLE: &str = "ring_blend_angle";
    /// The default of [`RING_BLEND_ANGLE`], degrees.
    pub const DEFAULT_RING_BLEND_ANGLE: f64 = 45.0;
}

impl Strategy for HelicalFinishing {
    /// Exact contacts on a STEP part for a ball-end tool, on by default:
    /// measured within the limits of OI-835 (decision 0277).
    fn exact_contact(&self) -> Option<crate::contact::ExactContact> {
        Some(crate::contact::ExactContact::Ball)
    }

    fn cuts_in_layers(&self, parameters: &Parameters) -> bool {
        // With Finishing layers on, each layer is held to the flutes by the
        // Stepdown check (decision records 0345 and 0509).
        parameters
            .flag(crate::finishing::parameter::FINISHING_LAYERS)
            .unwrap_or(false)
    }

    fn name(&self) -> &str {
        NAME
    }

    fn label(&self) -> &str {
        "Helical finishing"
    }

    fn description(&self) -> &str {
        "Follows the surface in a spiral around the part as the tool moves along its length. Use it for a general finish on round shapes. Selections and gaps can split the spiral into separate cuts, and the tool may not reach tight inside corners."
    }

    fn schema(&self) -> ParameterSchema {
        crate::contact::with_switch(crate::contact::ExactContact::Ball, {
            ParameterSchema::with_common(
            vec![
                ParameterSpec {
                    name: parameter::ROTATION.to_owned(),
                    label: "Rotation".to_owned(),
                    description: "Which way A turns as X increases along the helix.".to_owned(),
                    kind: ParameterKind::Choice {
                        options: vec!["positive".to_owned(), "negative".to_owned()],
                        default: "positive".to_owned(),
                    },
                },
                ParameterSpec {
                    name: parameter::START_ANGLE.to_owned(),
                    label: "Start angle".to_owned(),
                    description: "A at the lowest X of the part, where the helix starts."
                        .to_owned(),
                    kind: ParameterKind::Number {
                        unit: Unit::Degrees,
                        min: None,
                        min_exclusive: false,
                        max: None,
                        default: Some(0.0),
                    },
                },
                ParameterSpec {
                    name: parameter::MAX_ANGLE_STEP.to_owned(),
                    label: "Largest angle step".to_owned(),
                    description: "The most A may turn between two points of the path; points are \
                              added where the surface needs them. With Finish to a point, the \
                              turns down to the rotary axis past a point have at most 3600 \
                              points a turn (0.1 degrees apart), however small this is."
                        .to_owned(),
                    kind: ParameterKind::Number {
                        unit: Unit::Degrees,
                        min: Some(0.0),
                        min_exclusive: true,
                        max: Some(90.0),
                        default: Some(5.0),
                    },
                },
                ParameterSpec {
                    name: parameter::SCALLOP.to_owned(),
                    label: "Scallop height".to_owned(),
                    description: "The largest cusp between turns, for ball-end and bull-nose \
                              tools. The pitch is the smaller of this and the stepover \
                              allows. 0 turns it off."
                        .to_owned(),
                    kind: ParameterKind::Number {
                        unit: Unit::Millimetres,
                        min: Some(0.0),
                        min_exclusive: false,
                        max: None,
                        default: Some(0.0),
                    },
                },
                pass_shape_spec(
                    "Spiral: one continuous spiral that moves along the part as it turns. Rings: \
                     one full turn at a time at a fixed place along the part, with a short step \
                     along the part between turns, at the start angle.",
                ),
            ]
            .into_iter()
            .chain(ring_step_specs())
            .chain(crate::extend::specs(false))
            .chain(crate::finishing::specs(true, true))
            .chain(std::iter::once(crate::finishing::point_spec()))
            .chain(adaptive::specs())
            .chain(std::iter::once(crate::order::spec()))
            .chain(std::iter::once(crate::axial::link_height_spec()))
            .collect(),
        )
        })
    }

    fn schema_for(
        &self,
        values: &BTreeMap<String, crate::params::ParameterValue>,
    ) -> ParameterSchema {
        ring_step_schema_for(
            adaptive::schema_for(
                crate::finishing::schema_for(self.schema(), values),
                values,
                parameter::SCALLOP,
            ),
            values,
        )
    }

    fn honours_region(&self) -> bool {
        true
    }

    fn parameter_warnings(&self, tool: &RevolvedProfile, parameters: &Parameters) -> Vec<String> {
        // With adaptive spacing on the height is measured with the tool
        // itself, so no closed form is needed (decision record 0239).
        if parameters
            .flag(adaptive::parameter::ADAPTIVE_SPACING)
            .unwrap_or(false)
        {
            return Vec::new();
        }
        parameters
            .number(parameter::SCALLOP)
            .ok()
            .and_then(|height| scallop::warning(tool, height))
            .into_iter()
            .collect()
    }

    fn honours_leave_zones(&self) -> bool {
        true
    }

    fn passes_in_zones(
        &self,
        input: &StrategyInput<'_>,
        region: Option<&RegionConstraint<'_>>,
        zones: &[LeaveZone<'_>],
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<StrategyOutput> {
        let (passes, notes, warnings) = passes(input, region, zones, parameters, context)?;
        Ok(StrategyOutput {
            passes,
            notices: crate::strategy::notices(warnings, notes),
            unreached: Vec::new(),
            shank_breaks: Vec::new(),
        })
    }

    fn passes(
        &self,
        input: &StrategyInput<'_>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<Vec<Pass>> {
        passes(input, None, &[], parameters, context).map(|(p, ..)| p)
    }

    fn passes_in_region(
        &self,
        input: &StrategyInput<'_>,
        region: &RegionConstraint<'_>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<Vec<Pass>> {
        passes(input, Some(region), &[], parameters, context).map(|(p, ..)| p)
    }

    fn passes_with_notes(
        &self,
        input: &StrategyInput<'_>,
        region: Option<&RegionConstraint<'_>>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<StrategyOutput> {
        let (passes, notes, warnings) = passes(input, region, &[], parameters, context)?;
        Ok(StrategyOutput {
            passes,
            notices: crate::strategy::notices(warnings, notes),
            unreached: Vec::new(),
            shank_breaks: Vec::new(),
        })
    }
}

/// The passes of one whole turn of A at constant `x`, from A `start` turning
/// by `sign`, with the tool across the rotary axis dropped onto the surface
/// as helical finishing drops it (`grown` by `leave`), no more than `step`
/// degrees between seeds, each part of the surface left its own stock where
/// `zones` gives one, cut only where `wanted` (when given) takes the
/// contact: a face's turn (decision record 0297), for helical finishing, the
/// simultaneous spiral and rest machining.
#[allow(clippy::too_many_arguments)]
pub(crate) fn turn_passes(
    input: &StrategyInput<'_>,
    region: Option<&RegionConstraint<'_>>,
    (grown, leave, zones): (&RevolvedProfile, f64, &[ZoneFit<'_>]),
    tolerance: f64,
    (x, start, sign): (f64, f64, f64),
    step: f64,
    wanted: Option<&(dyn Fn(Point3) -> bool + Send + Sync)>,
    context: &JobContext<'_>,
) -> Result<Vec<Pass>> {
    let n = (360.0 / step).ceil().max(1.0) as usize;
    let fit = Fit {
        input,
        drop_profile: grown,
        leave,
        zones,
        x0: x,
        length: 0.0,
        start,
        sign,
        total_angle: 360.0,
        chord: CHORD_FACTOR * tolerance,
        region,
        constrained: region.is_some_and(|r| !r.is_empty()),
        candidates: None,
        spacing: region_spacing(tolerance, CONSTRAINED_SPACING),
        thin: false,
        max_dt: 1.0 / n as f64,
        wanted,
        across: 0.0,
    };
    fit_region(&fit, n, "a turn at a face", context)
}

/// The point a face's turn at `x` cuts at A `a`, as [`turn_passes`] places
/// it (the same drop, stock to leave and region), or `None` where it cuts
/// nothing there: for a move of the turn halved to be checked again
/// (decision record 0729, the review of 2 Dec 2026 on `c7fa6a09`).
pub(crate) fn turn_point(
    input: &StrategyInput<'_>,
    region: Option<&RegionConstraint<'_>>,
    (grown, leave): (&RevolvedProfile, f64),
    tolerance: f64,
    x: f64,
    a: f64,
) -> Option<crate::strategy::CutPoint> {
    let fit = Fit {
        input,
        drop_profile: grown,
        leave,
        zones: &[],
        x0: x,
        length: 0.0,
        start: a,
        sign: 1.0,
        total_angle: 360.0,
        chord: CHORD_FACTOR * tolerance,
        region,
        constrained: region.is_some_and(|r| !r.is_empty()),
        candidates: None,
        spacing: region_spacing(tolerance, CONSTRAINED_SPACING),
        thin: false,
        max_dt: 1.0,
        wanted: None,
        across: 0.0,
    };
    fit.node(0.0).map(|n| fit.cut_point(&n))
}

/// The passes of helical finishing, limited to `region` when given, with
/// its notes and warnings: the faces across the axis it turned at, those a
/// held region kept it from, and its free ends.
fn passes(
    input: &StrategyInput<'_>,
    region: Option<&RegionConstraint<'_>>,
    zones: &[LeaveZone<'_>],
    parameters: &Parameters,
    context: &JobContext<'_>,
) -> Result<(Vec<Pass>, Vec<Notice>, Vec<Notice>)> {
    {
        let mut pitch = parameters.number(names::STEPOVER)?;
        let height = parameters.number(parameter::SCALLOP)?;
        let adaptive = adaptive::Settings::read(parameters, parameter::SCALLOP)?;
        // A tool with no closed form for a cusp is warned about
        // ([`Strategy::parameter_warnings`]) and the stepover alone is used.
        // With adaptive spacing on, the height is the Allowed excess and the
        // stepover is the widest pitch (decision record 0239).
        if height > 0.0
            && adaptive.is_none()
            && let Some(rho) = scallop::cusp_radius(input.tool)
        {
            pitch = pitch.min(scallop::straight_step(rho, height));
        }
        let tolerance = parameters.number(names::TOLERANCE)?;
        let leave = parameters.number(names::STOCK_TO_LEAVE)?;
        let sign = if parameters.text(parameter::ROTATION)? == "negative" {
            -1.0
        } else {
            1.0
        };
        let start = parameters.number(parameter::START_ANGLE)?;
        let mut step = parameters.number(parameter::MAX_ANGLE_STEP)?;
        let extension = Extension::read(input, parameters, "helical finishing")?;

        let bounds = input.surface.bounds();
        let (x0, x1) = (bounds.min.x, bounds.max.x);
        let length = x1 - x0;
        if length.is_nan() || length <= 0.0 {
            return Err(PathError::refused(
                crate::topic::HELICAL_FINISHING,
                "the part has no length along the rotary axis to finish".to_owned(),
            ));
        }
        // A region constraint can only be seen where the tool is dropped, so
        // its points are never further apart than `CONSTRAINED_SPACING` of
        // path: a feature of the selection narrower than that may be missed.
        let radius = [bounds.min.y, bounds.max.y, bounds.min.z, bounds.max.z]
            .into_iter()
            .fold(0.0_f64, |r, v| r.max(v.abs()));
        // With a selected region the pass is only fitted where it can reach
        // the region (decision record 0034 item 5); without one, or when the
        // region cannot be developed, points are never further apart than
        // `CONSTRAINED_SPACING` of path.
        let most_leave = zones.iter().fold(leave, |m, z| m.max(z.leave));
        let candidates = region_index(input, region, radius, most_leave, tolerance);
        // The operation's own largest step: where the constraint alone makes
        // the seeds finer, the runs between its edges are thinned back to the
        // points the chord limit needs, no further apart than this, so an
        // area to avoid does not multiply the moves of the rest of the part
        // (issue #608).
        let own_step = step;
        if region.is_some_and(|r| !r.is_empty()) && candidates.is_none() && radius > 0.0 {
            step = step.min((CONSTRAINED_SPACING / radius).to_degrees());
        }
        let thin = step < own_step;
        let turns = length / pitch;
        let total_angle = 360.0 * turns;
        let seeds = (total_angle / step).ceil().max(1.0);
        if seeds > MAX_SEEDS {
            return Err(PathError::Parameter {
                name: names::STEPOVER.to_owned(),
                reason: format!(
                    "{pitch} mm over {length:.1} mm of part needs {seeds:.0} points at {step} \
                     degrees; increase the stepover or the largest angle step"
                ),
            });
        }
        let seeds = seeds as usize;
        let grown = cutter::grow_profile(input.tool, leave)?;
        let zone_fits = zone_fits(zones, input.tool)?;
        let fit = Fit {
            input,
            drop_profile: &grown,
            leave,
            zones: &zone_fits,
            x0,
            length,
            start,
            sign,
            total_angle,
            chord: CHORD_FACTOR * tolerance,
            region,
            constrained: region.is_some_and(|r| !r.is_empty()),
            candidates: candidates.as_ref(),
            spacing: region_spacing(tolerance, CONSTRAINED_SPACING),
            thin,
            // The operation's own step as a share of the helix, uncapped,
            // so the rings keep that angle however short the part is.
            max_dt: if thin {
                own_step / total_angle
            } else {
                1.0 / seeds as f64
            },
            wanted: None,
            across: 0.0,
        };

        let rings = in_rings(parameters);
        let blend = ring_blend(parameters)?;
        // The faces across the axis, where the tool's side touches them
        // (decision record 0297).
        let found = faces::turns_to_the_ends(input, &grown, (x0, x1), tolerance, context)?;
        let turns: Vec<f64> = found.turns.iter().map(|t| t.x).collect();
        let helix = Helix {
            x0,
            x1,
            pitch,
            total: total_angle,
            start,
            sign,
            step,
            tolerance,
            leave,
            blended: blend.is_some(),
        };
        // Finish to a point (decision record 0695, Q2): past each end that
        // comes to a point the helix (or the rings) carries on at its pitch,
        // following the part down to the end's last drop. Fitted on its own,
        // so the passes over the part are as before; adaptive spacing
        // measures over it with the rest (Q2 (c) B).
        let pointed =
            crate::finishing::point_ends(input, &grown, &found.free, (region, zones), parameters);
        // The points past the point count towards the same limit as the
        // passes over the part, refused before any is fitted (CodeRabbit on
        // #956, issue #959).
        let (past, past_length) = pointed.iter().fold((0.0, 0.0), |(n, l), end| {
            let length = past_length(end, (x0, x1));
            (
                n + past_points(length, pitch, step, rings.then_some(blend)),
                l + length,
            )
        });
        if !(seeds as f64 + past).is_finite() || seeds as f64 + past > MAX_SEEDS {
            return Err(PathError::Parameter {
                name: names::STEPOVER.to_owned(),
                reason: format!(
                    "{pitch} mm over {length:.1} mm of part and {past_length:.1} mm past the \
                     point at {step} degrees is too many points ({:.0} in all); increase the \
                     stepover or the largest angle step",
                    seeds as f64 + past
                ),
            });
        }
        let mut pieces = Vec::with_capacity(pointed.len());
        for end in &pointed {
            pieces.push(point_piece(
                &fit,
                end,
                (x0, x1),
                (pitch, step),
                rings.then_some(blend),
                context,
            )?);
        }
        // The helix adaptive spacing measures: over the pieces too.
        let measured = pointed.iter().fold(helix, |h, end| {
            let (lo, hi) = if end.far {
                (h.x0, end.edge)
            } else {
                (end.edge, h.x1)
            };
            Helix {
                x0: lo,
                x1: hi,
                total: 360.0 * (hi - lo) / pitch,
                // Rings each start at the start angle wherever they are, so
                // only the helix's start moves with its X (CodeRabbit on
                // #956).
                start: if rings {
                    start
                } else {
                    start + sign * 360.0 * (lo - x0) / pitch
                },
                ..h
            }
        });
        let (passes, spaced, ring_note) = if rings {
            // Rings evenly spaced from end to end, no wider apart than the
            // pitch, with each face's turn among them (decision record 0390).
            // Over the part outside the held regions' bands, with a ring
            // at each band's edge (decision record 0550).
            let (span, inside) = ring_span((x0, x1), input.keep_out, &turns);
            let (xs, spacing) = ring_places(span, pitch, &inside);
            let (passes, each) = ring_passes(
                &fit,
                &xs,
                step,
                blend,
                adaptive.is_some(),
                "helical finishing",
                context,
            )?;
            let spaced = match adaptive {
                Some(settings) => {
                    let mut each = each.clone();
                    each.extend(pieces.iter().flat_map(|p| p.rings.iter().cloned()));
                    each.sort_by(|a, b| a.0.total_cmp(&b.0));
                    let all: Vec<Pass> = pieces
                        .iter()
                        .flat_map(|p| p.passes.iter().cloned())
                        .chain(passes.iter().cloned())
                        .collect();
                    Some(adaptive_passes(
                        input,
                        (region, zones, candidates.as_ref()),
                        &all,
                        Shape::Rings(&each),
                        measured,
                        settings,
                        context,
                    )?)
                }
                None => None,
            };
            let text = match blend {
                None => format!(
                    "helical finishing cut {}, no more than {spacing:.4} mm apart, each a \
                     whole turn at one place along the part, joined by steps along it at A {start}",
                    crate::counted(xs.len(), "ring", "rings")
                ),
                Some(_) => format!(
                    "helical finishing cut {}, no more than {spacing:.4} mm apart, each a \
                     whole turn at one place along the part{}",
                    crate::counted(xs.len(), "ring", "rings"),
                    blend_words(blend, spacing, radius)
                ),
            };
            let note = Notice::information(text).about(topic::RINGS);
            (passes, spaced, Some(note))
        } else {
            let passes = fit_region(&fit, seeds, "helical finishing", context)?;
            // Passes added between the wraps where more than the Allowed
            // excess is left (decision record 0239), cut after the helix.
            let spaced = match adaptive {
                Some(settings) => {
                    // The helix in order along X: the piece before the part,
                    // the part, the piece after it.
                    let all: Vec<Pass> = pieces
                        .iter()
                        .filter(|p| !p.end.far)
                        .flat_map(|p| p.passes.iter().cloned())
                        .chain(passes.iter().cloned())
                        .chain(
                            pieces
                                .iter()
                                .filter(|p| p.end.far)
                                .flat_map(|p| p.passes.iter().cloned()),
                        )
                        .collect();
                    Some(adaptive_passes(
                        input,
                        (region, zones, candidates.as_ref()),
                        &all,
                        Shape::Helix(&turns),
                        measured,
                        settings,
                        context,
                    )?)
                }
                None => None,
            };
            (passes, spaced, None)
        };
        // Past the stock, the pass carries on in its own motion (decision
        // record 0546): the spiral at its pitch, rings at their spacing.
        let mut extend_note = None;
        let mut passes = match extension {
            Some(e) => {
                let turning = if rings {
                    crate::extend::Turning::Rings {
                        spacing: {
                            let (span, inside) = ring_span((x0, x1), input.keep_out, &turns);
                            ring_places(span, pitch, &inside).1
                        },
                        sign,
                        blend,
                    }
                } else {
                    crate::extend::Turning::Helix { pitch, sign }
                };
                let (passes, note) =
                    e.run_out_turning(passes, input, (&grown, leave), (x0, x1), turning, step);
                extend_note = note.map(|t| Notice::information(t).about(topic::PAST_THE_ENDS));
                passes
            }
            None => passes,
        };
        let mut spaced_note = None;
        let mut spaced_warning = None;
        // Passes adaptive spacing added past a pointed end are cut with the
        // pieces, after the free ends' turns.
        let mut past = Vec::new();
        if let Some((added, outcome, settings)) = spaced {
            let (beyond, within): (Vec<Pass>, Vec<Pass>) = added.into_iter().partition(|p| {
                !pointed.is_empty()
                    && p.points
                        .iter()
                        .any(|c| c.tip.x > x1 + 1e-6 || c.tip.x < x0 - 1e-6)
            });
            past = beyond;
            passes.extend(within);
            spaced_note = Some(outcome.note(&settings));
            spaced_warning = outcome.warning(&settings, &settings.limits(), parameter::SCALLOP);
        }
        // One whole turn at each face across the axis, as its own pass, so
        // the helix is as before (decision record 0297), cut after the helix
        // or beside its region (decision record 0520). Rings already have
        // them in order.
        let mut order_notes = Vec::new();
        if !rings {
            let mut groups = Vec::with_capacity(turns.len());
            for &x in &turns {
                context.check_cancelled()?;
                let at = start + sign * 360.0 * (x - x0) / pitch;
                groups.push(turn_passes(
                    input,
                    region,
                    (&grown, leave, &zone_fits),
                    tolerance,
                    (x, at, sign),
                    step,
                    None,
                    context,
                )?);
            }
            let arranged = crate::order::arrange(
                parameters.text(crate::order::PARAMETER)?,
                passes,
                groups
                    .into_iter()
                    .map(|passes| crate::order::Group {
                        passes,
                        either_way: false,
                    })
                    .collect(),
                (
                    crate::order::Rates::of(&input.max_feeds, input.clearance.radius.0),
                    parameters.number(names::FEED)?,
                ),
                crate::order::Joining::asked(
                    parameters,
                    input,
                    most_leave,
                    region.and_then(|r| r.outside),
                )?,
            );
            passes = arranged.passes;
            order_notes = arranged.notes;
        }
        // Finishing layers above the passes made so far, when on (decision
        // record 0345).
        let (passes, layered) = crate::finishing::layers(input, passes, parameters)?;
        // Limit tool load's layers over the heavy stretches, when on
        // (OP-29).
        let relief = crate::load_relief::relieve(input, passes, parameters, context)?;
        let relief_points = relief.points;
        let mut passes = relief.passes;
        // The free ends, in layers down beside them (decision record 0344).
        let free = crate::finishing::free_ends(
            input,
            &grown,
            (&found.free, &found.unfaced, &found.loose),
            parameters,
            (start, sign, step),
        )?;
        // Limit tool load leaves the free ends' turns as they are: it says
        // where they pass its limit (OP-29).
        let free_load = crate::load_relief::unrelieved(
            input,
            &free.passes,
            parameters,
            "Face free ends' turns beside the end faces",
        );
        passes.extend(free.passes);
        let faced = free.faced;
        // Finish to a point (decision record 0695, Q2): past each end that
        // comes to a point, the spiral carries on at its pitch following the
        // part down, then whole turns take the tool to the rotary axis. Cut
        // after the free ends' turns, which take the stock beside the end.
        let stepdown = parameters
            .number(crate::finishing::parameter::STEPDOWN)
            .unwrap_or(0.0);
        // With Finishing layers on, the run past the point is cut in the
        // same layers, which stand at the same depths above each pass
        // (decision record 0345; CodeRabbit on #956).
        let run_past: Vec<Pass> = pieces
            .into_iter()
            .flat_map(|p| p.passes)
            .chain(past)
            .collect();
        let (run_past, _) = crate::finishing::layers(input, run_past, parameters)?;
        // The run past the point's layers count with the passes' towards the
        // operation's Most points for layers (CodeRabbit on #1136).
        let past_relief =
            crate::load_relief::relieve_after(input, run_past, parameters, relief_points, context)?;
        passes.extend(past_relief.passes);
        let mut turns_down = Vec::new();
        for end in &pointed {
            let top = crate::finishing::top_at_edge(input, &grown, leave, end);
            let at = start + sign * 360.0 * (end.edge - x0) / pitch;
            turns_down.extend(crate::finishing::turns_to_the_axis(
                input,
                end,
                top,
                stepdown,
                (at, sign, step),
                context,
            )?);
        }
        let point_load = crate::load_relief::unrelieved(
            input,
            &turns_down,
            parameters,
            "Finish to a point's turns down to the rotary axis",
        );
        passes.extend(turns_down);
        let notes = ring_note
            .into_iter()
            .chain(extend_note)
            .chain(faces::note(&turns))
            .chain(order_notes)
            .chain(spaced_note)
            .chain(layered)
            .chain(relief.note)
            .chain(past_relief.note)
            .chain(free.notes)
            .collect();
        let mut warnings = free.warnings;
        warnings.extend(relief.warnings);
        warnings.extend(past_relief.warnings);
        warnings.extend(free_load);
        warnings.extend(point_load);
        warnings.extend(crate::finishing::point_warnings(input, &pointed, &faced));
        warnings.extend(spaced_warning);
        warnings.extend(faces::held_warning(&found.held));
        warnings.extend(crate::finishing::across_axis_warning(
            region,
            "Helical finishing",
        ));
        // Every pass may be linked low when asked (decision 0521).
        crate::axial::mark_low_links_if_asked(parameters, &mut passes);
        Ok((passes, notes, warnings))
    }
}

/// The stretch Finish to a point adds past `end` (decision record 0695, Q2).
struct PointPiece {
    end: crate::finishing::PointEnd,
    /// Its passes, in order along the helix.
    passes: Vec<Pass>,
    /// With rings, each ring's own passes by X, for adaptive spacing.
    rings: Vec<Ring>,
}

/// The helix of `fit` (the part from `x0` to `x1` at `pitch`) carried on
/// past `end` from the part's end to the end's last drop, no more than
/// `step` degrees between seeds; or, with `rings` (the ring blend), rings no
/// more than `pitch` apart up to a ring at the last drop.
/// How far past the part `x0..x1` the finish carries on to `end`'s last
/// drop (Finish to a point), mm; 0 where it does not.
fn past_length(end: &crate::finishing::PointEnd, (x0, x1): (f64, f64)) -> f64 {
    let length = if end.far {
        end.edge - x1
    } else {
        x0 - end.edge
    };
    if length.is_finite() {
        length.max(0.0)
    } else {
        0.0
    }
}

/// The points `length` mm of helix (or of rings, `Some` with their blend)
/// at `pitch` and `step` degrees takes past a point, as [`point_piece`] and
/// [`ring_passes`] seed them: for rings, each ring and each step between
/// two, sharp or blended (CodeRabbit on #961, issue #967).
fn past_points(length: f64, pitch: f64, step: f64, rings: Option<Option<f64>>) -> f64 {
    if length <= 0.0 {
        return 0.0;
    }
    let Some(blend) = rings else {
        return (360.0 * length / pitch / step).ceil().max(2.0);
    };
    let gaps = (length / pitch).ceil().max(1.0);
    let around = (360.0 / step).ceil().max(1.0);
    let sharp = (length / gaps / CONSTRAINED_SPACING).ceil().max(1.0);
    let each_step = blend.map_or(sharp, |phi| sharp.max((phi / step).ceil().max(1.0)));
    gaps * around + (gaps - 1.0) * each_step
}

fn point_piece(
    fit: &Fit<'_>,
    end: &crate::finishing::PointEnd,
    (x0, x1): (f64, f64),
    (pitch, step): (f64, f64),
    rings: Option<Option<f64>>,
    context: &JobContext<'_>,
) -> Result<PointPiece> {
    let (from, to) = if end.far {
        (x1, end.edge)
    } else {
        (end.edge, x0)
    };
    let length = to - from;
    let mut piece = PointPiece {
        end: *end,
        passes: Vec::new(),
        rings: Vec::new(),
    };
    if length <= 0.0 {
        return Ok(piece);
    }
    if let Some(blend) = rings {
        let gaps = (length / pitch).ceil().max(1.0) as usize;
        let mut xs: Vec<f64> = (1..=gaps)
            .map(|k| {
                let t = k as f64 / gaps as f64;
                if end.far {
                    x1 + t * length
                } else {
                    x0 - t * length
                }
            })
            .collect();
        xs.sort_by(f64::total_cmp);
        let (passes, each) =
            ring_passes(fit, &xs, step, blend, true, "finishing to a point", context)?;
        piece.passes = passes;
        piece.rings = each;
        return Ok(piece);
    }
    let total_angle = 360.0 * length / pitch;
    let n = (total_angle / step).ceil().max(2.0);
    let stretch = Fit {
        x0: from,
        length,
        start: fit.start + fit.sign * 360.0 * (from - x0) / pitch,
        total_angle,
        max_dt: 1.0 / n,
        ..*fit
    };
    piece.passes = fit_region(&stretch, n as usize, "finishing to a point", context)?;
    Ok(piece)
}

/// The **Passes** setting (decision records 0390 and 0420): the same name,
/// label and choices wherever a strategy that cuts a spiral offers rings,
/// with `description` saying what the choice does in that strategy.
pub(crate) fn pass_shape_spec(description: &str) -> ParameterSpec {
    ParameterSpec {
        name: parameter::PASS_SHAPE.to_owned(),
        label: "Passes".to_owned(),
        description: description.to_owned(),
        kind: ParameterKind::Choice {
            options: vec![parameter::HELIX.to_owned(), parameter::RINGS.to_owned()],
            default: parameter::HELIX.to_owned(),
        },
    }
}

/// The **Steps between rings** and **Blend over** settings (decision record
/// 0545), the same wherever **Passes** is offered. A saved operation
/// without them has sharp steps; the application writes `blended` into a
/// new one.
pub(crate) fn ring_step_specs() -> [ParameterSpec; 2] {
    [
        ParameterSpec {
            name: parameter::RING_STEP.to_owned(),
            label: "Steps between rings".to_owned(),
            description: "Rings only. Sharp: step along the part with A held still, a square \
                          corner at each end of the step. Blended: after each whole ring, move \
                          to the next ring while A turns on by the Blend over angle, so the tool \
                          eases across instead of turning into the uncut wall; this keeps the \
                          load nearer the stepover."
                .to_owned(),
            kind: ParameterKind::Choice {
                options: vec![parameter::SHARP.to_owned(), parameter::BLENDED.to_owned()],
                default: parameter::SHARP.to_owned(),
            },
        },
        ParameterSpec {
            name: parameter::RING_BLEND_ANGLE.to_owned(),
            label: "Blend over".to_owned(),
            description: "Blended steps only. How far A turns while the tool moves from one \
                          ring to the next. A larger angle is a gentler step and a longer path."
                .to_owned(),
            kind: ParameterKind::Number {
                unit: crate::params::Unit::Degrees,
                min: Some(0.0),
                min_exclusive: true,
                max: Some(180.0),
                default: Some(parameter::DEFAULT_RING_BLEND_ANGLE),
            },
        },
    ]
}

/// Keeps **Steps between rings** only where `schema` still offers
/// **Passes** and `values` choose rings, and **Blend over** only where the
/// steps are blended (decision record 0545 item 1).
pub(crate) fn ring_step_schema_for(
    mut schema: ParameterSchema,
    values: &BTreeMap<String, crate::params::ParameterValue>,
) -> ParameterSchema {
    use crate::params::ParameterValue;
    let offered = schema.get(parameter::PASS_SHAPE).is_some()
        && matches!(values.get(parameter::PASS_SHAPE), Some(ParameterValue::Text(t)) if t == parameter::RINGS);
    let blended = offered
        && matches!(values.get(parameter::RING_STEP), Some(ParameterValue::Text(t)) if t == parameter::BLENDED);
    schema.parameters.retain(|p| {
        (p.name != parameter::RING_STEP || offered)
            && (p.name != parameter::RING_BLEND_ANGLE || blended)
    });
    schema
}

/// The blend angle when `parameters` choose rings with blended steps, in
/// degrees, or `None` for sharp steps (and for the spiral). The value was
/// checked against the schema's limits when the parameters were resolved;
/// it is checked again here, so a value that is not a number in range is
/// refused by name (NFR-07).
pub(crate) fn ring_blend(parameters: &Parameters) -> Result<Option<f64>> {
    let blended = in_rings(parameters)
        && matches!(
            parameters.get(parameter::RING_STEP),
            Some(crate::params::ParameterValue::Text(t)) if t == parameter::BLENDED
        );
    if !blended {
        return Ok(None);
    }
    let phi = match parameters.get(parameter::RING_BLEND_ANGLE) {
        Some(crate::params::ParameterValue::Number(n)) => *n,
        None => parameter::DEFAULT_RING_BLEND_ANGLE,
        Some(_) => f64::NAN,
    };
    if !(phi > 0.0 && phi <= 180.0) {
        return Err(PathError::Parameter {
            name: parameter::RING_BLEND_ANGLE.to_owned(),
            reason: format!("{phi} degrees is not more than 0 and at most 180"),
        });
    }
    Ok(Some(phi))
}

/// The words the ring notes add for the steps (decision record 0545 item
/// 6): with blended steps, the blend and the angle it makes with the ring,
/// `atan(s / (r·φ))` for a gap `s` at radius `r`, which is steeper nearer
/// the axis.
pub(crate) fn blend_words(blend: Option<f64>, gap: f64, radius: f64) -> String {
    match blend {
        Some(phi) => {
            let off = (gap / (radius.max(1e-9) * phi.to_radians()))
                .atan()
                .to_degrees();
            format!(
                "; steps between rings blended over {phi}°, {off:.0}° off the ring at a radius \
                 of {radius:.1} mm (steeper nearer the axis)"
            )
        }
        None => String::new(),
    }
}

/// Whether `parameters` choose rings. The value was checked against the
/// choices when the parameters were resolved, so anything but rings is the
/// spiral, as before the option; so is a schema with no **Passes** setting
/// (a strategy that only shares the code, such as the reference copy of an
/// earlier Facing).
pub(crate) fn in_rings(parameters: &Parameters) -> bool {
    matches!(
        parameters.get(parameter::PASS_SHAPE),
        Some(crate::params::ParameterValue::Text(t)) if t == parameter::RINGS
    )
}

/// The X range the rings of helical finishing and rest machining cover:
/// the part's `x0` to `x1` cut short at the held regions' keep-out bands
/// that cover its ends, so the rings start and end on a whole ring at a
/// band's edge, as roughing's do (decision record 0550, which amends 0390
/// item 3 and 0420 item 1; 0161). With no band, or one that leaves nothing,
/// the whole range, as before. With the faces across the axis (`turns`)
/// that are not inside a band: those within the range, and those past an
/// end that no band covers (the turn beside an end face beyond the
/// target's end, issue 404), as before 0550 (issue #750).
pub(crate) fn ring_span(
    (x0, x1): (f64, f64),
    keep_out: &[(f64, f64)],
    turns: &[f64],
) -> ((f64, f64), Vec<f64>) {
    let (lo, hi) = crate::simultaneous::outside_held(x0, x1, keep_out);
    let (span, cut) = if hi > lo {
        ((lo, hi), (lo > x0, hi < x1))
    } else {
        ((x0, x1), (false, false))
    };
    // A turn past an end is dropped only where a band shortened that end.
    let inside = turns
        .iter()
        .copied()
        .filter(|&t| (t >= span.0 || !cut.0) && (t <= span.1 || !cut.1))
        .collect();
    (span, inside)
}

/// Where the rings go between `x0` and `x1` (decision record 0390 item 3):
/// the length divided into equal gaps no wider than `pitch`, with a ring at
/// each end, and a ring at each X of `turns` (the faces across the axis,
/// decision record 0297) in X order. Gives the X of each ring and the
/// spacing of the equal gaps.
pub(crate) fn ring_places((x0, x1): (f64, f64), pitch: f64, turns: &[f64]) -> (Vec<f64>, f64) {
    let length = x1 - x0;
    let gaps = ((length / pitch) * (1.0 - 1e-12)).ceil().max(1.0);
    let spacing = length / gaps;
    let mut xs: Vec<f64> = (0..=gaps as usize)
        .map(|k| {
            if k == gaps as usize {
                x1
            } else {
                x0 + spacing * k as f64
            }
        })
        .chain(turns.iter().copied())
        .collect();
    xs.sort_by(f64::total_cmp);
    xs.dedup_by(|b, a| (*b - *a).abs() < 1e-9);
    (xs, spacing)
}

/// The rings of helical finishing at each X of `xs`, in order, each a whole
/// turn the way `fit` turns, joined by steps along the part at the start
/// angle (decision record 0390), or, with `blend` (decision record 0545),
/// by helix pieces over `blend` degrees, ring `i` starting `i·blend` further
/// round. `fit` is the helix's fit: the same tool, stock to leave, zones
/// and region. Gives the joined passes and, when `keep_each` (adaptive
/// spacing is on), each ring's own passes, by X, for adaptive spacing.
pub(crate) fn ring_passes(
    fit: &Fit<'_>,
    xs: &[f64],
    step: f64,
    blend: Option<f64>,
    keep_each: bool,
    label: &str,
    context: &JobContext<'_>,
) -> Result<(Vec<Pass>, Vec<Ring>)> {
    let around = (360.0 / step).ceil().max(1.0) as usize;
    let mut joined: Vec<Pass> = Vec::new();
    let mut each = Vec::with_capacity(xs.len());
    for (i, &x) in xs.iter().enumerate() {
        context.check_cancelled()?;
        // Sharp: every ring from the start angle, as before.
        let start = match blend {
            Some(phi) => fit.start + fit.sign * phi * i as f64,
            None => fit.start,
        };
        // A thinned fit keeps its own largest step round the ring too: the
        // helix's step in degrees is its `max_dt` of its whole angle.
        let max_dt = if fit.thin && fit.total_angle > 0.0 {
            (fit.max_dt * fit.total_angle / 360.0).max(1.0 / around as f64)
            // (`max_dt · total_angle` is the operation's own step, degrees.)
        } else {
            1.0 / around as f64
        };
        let ring = Fit {
            x0: x,
            length: 0.0,
            start,
            total_angle: 360.0,
            max_dt,
            ..*fit
        };
        let pieces = fit_region(&ring, around, label, context)?;
        if keep_each {
            join(&mut joined, pieces.clone());
            each.push((x, pieces));
        } else {
            join(&mut joined, pieces);
        }
        if let Some(&next) = xs.get(i + 1) {
            let length = next - x;
            let seeds = (length / CONSTRAINED_SPACING).ceil().max(1.0) as usize;
            let along = match blend {
                // A helix piece from the ring's end (its start, a whole turn
                // on) to the next ring's start: as many seeds as the step's,
                // and no fewer than the angle step needs.
                Some(phi) => {
                    let seeds = seeds.max((phi / step).ceil().max(1.0) as usize);
                    let piece = Fit {
                        x0: x,
                        length,
                        start,
                        total_angle: phi,
                        max_dt: 1.0 / seeds as f64,
                        ..*fit
                    };
                    (piece, seeds)
                }
                None => (
                    Fit {
                        x0: x,
                        length,
                        total_angle: 0.0,
                        max_dt: 1.0 / seeds as f64,
                        ..*fit
                    },
                    seeds,
                ),
            };
            join(&mut joined, fit_region(&along.0, along.1, label, context)?);
        }
    }
    Ok((joined, each))
}

/// Appends `pieces` to `passes`, continuing the last pass where a piece
/// starts where it ends (the same tip, A the same but for whole turns), so
/// a ring and the step after it are one cut.
pub(crate) fn join(passes: &mut Vec<Pass>, pieces: Vec<Pass>) {
    for piece in pieces {
        let meets = |last: &Pass| {
            let (Some(end), Some(start)) = (last.points.last(), piece.points.first()) else {
                return false;
            };
            let turns = (end.a.0 - start.a.0).rem_euclid(360.0);
            last.rapids.is_empty()
                && piece.rapids.is_empty()
                && (end.tip - start.tip).length() < 1e-9
                && !(1e-9..=360.0 - 1e-9).contains(&turns)
        };
        match passes.last_mut() {
            Some(last) if meets(last) => last.points.extend(piece.points.into_iter().skip(1)),
            _ => passes.push(piece),
        }
    }
}

/// A ring's X and its own passes.
pub(crate) type Ring = (f64, Vec<Pass>);

/// Which passes adaptive spacing works between.
enum Shape<'p> {
    /// The wraps of the helix, with the X of each face turn of decision
    /// record 0297, cut as its own pass.
    Helix(&'p [f64]),
    /// The rings, each with its X (decision record 0390).
    Rings(&'p [Ring]),
}

/// The helix of helical finishing, as adaptive spacing needs it.
#[derive(Debug, Clone, Copy)]
struct Helix {
    /// X where the helix starts, mm.
    x0: f64,
    /// X where the part ends, mm.
    x1: f64,
    /// X per turn, mm.
    pitch: f64,
    /// Degrees turned over the whole helix.
    total: f64,
    /// A at the start, degrees.
    start: f64,
    /// Which way A turns as X increases.
    sign: f64,
    /// The largest A step between seeds, degrees.
    step: f64,
    tolerance: f64,
    leave: f64,
    /// Rings with blended steps (decision record 0545): each ring starts
    /// further round than the start angle.
    blended: bool,
}

/// Helical finishing's passes as a family for adaptive spacing: across it,
/// the offset along X from the helix, mm (the next wrap is one pitch on);
/// along it, the degrees turned from the helix's start.
struct Wraps<'a> {
    fit: Fit<'a>,
    helix: Helix,
    /// Rings at constant X instead of the helix's wraps (decision record
    /// 0390): across, the offset along X from the helix's start; along, the
    /// degrees turned from the start angle.
    rings: bool,
    counters: &'a [Counting<'a>],
    rotary: RotaryMapping,
    pose_step: f64,
    window: f64,
    station: f64,
    margin: f64,
}

impl Family for Wraps<'_> {
    fn pose(&self, c: f64, s: f64) -> (f64, Degrees) {
        let h = &self.helix;
        if self.rings {
            return (h.x0 + c, Degrees(h.start + h.sign * s));
        }
        (
            h.x0 + c + h.pitch * s / 360.0,
            Degrees(h.start + h.sign * s),
        )
    }

    fn poses(&self, c: f64, pass: &Pass) -> Vec<Pose> {
        let h = self.helix;
        if self.rings {
            // A ring closes on itself, so the poses near its start are seen
            // again a turn on, and those near its end a turn back.
            // A blended ring starts further round than the start angle, so
            // its degrees are taken round one turn from the start angle.
            let poses = adaptive::machine_poses(&self.rotary, pass, self.pose_step, |_, a| {
                let s = h.sign * (a.0 - h.start);
                if h.blended { s.rem_euclid(360.0) } else { s }
            });
            let w = self.window;
            let again: Vec<Pose> = poses
                .iter()
                .filter_map(|p| {
                    if p.s < w {
                        Some(Pose {
                            s: p.s + 360.0,
                            ..*p
                        })
                    } else if p.s > 360.0 - w {
                        Some(Pose {
                            s: p.s - 360.0,
                            ..*p
                        })
                    } else {
                        None
                    }
                })
                .collect();
            return poses.into_iter().chain(again).collect();
        }
        // The helix itself, seen one pitch on, is the next wrap.
        let shift = if c >= h.pitch - 1e-9 { 360.0 } else { 0.0 };
        adaptive::machine_poses(&self.rotary, pass, self.pose_step, |_, a| {
            h.sign * (a.0 - h.start) - shift
        })
    }

    fn probe(&self, x: f64, a: Degrees) -> Option<(Point3, f64)> {
        let fit = Fit {
            x0: x,
            length: 0.0,
            start: a.0,
            total_angle: 0.0,
            max_dt: 1.0,
            ..self.fit
        };
        fit.node(0.0).map(|n| (n.contact.contact, n.leave))
    }

    fn fit(&self, c: f64, (from, to): (f64, f64), context: &JobContext<'_>) -> Result<Vec<Pass>> {
        let h = &self.helix;
        let turned = (to - from).abs();
        let seeds = ((turned / h.step).ceil() as usize).max(1);
        let pitch = if self.rings { 0.0 } else { h.pitch };
        let fit = Fit {
            x0: h.x0 + c + pitch * from / 360.0,
            length: pitch * (to - from) / 360.0,
            start: h.start + h.sign * from,
            total_angle: to - from,
            max_dt: 1.0 / seeds as f64,
            ..self.fit
        };
        fit_region(&fit, seeds, "helical finishing", context)
    }

    fn width(&self, dc: f64) -> f64 {
        dc.abs()
    }

    fn window(&self) -> f64 {
        self.window
    }

    fn station_step(&self) -> f64 {
        self.station
    }

    fn margin(&self) -> f64 {
        self.margin
    }

    fn queries(&self) -> u64 {
        self.counters.iter().map(Counting::count).sum()
    }

    fn probe_cost(&self) -> u64 {
        self.counters.len() as u64
    }
}

/// The passes adaptive spacing adds between the wraps of the helix `passes`
/// (decision record 0239), in order along X, with what it did. Below the
/// first wrap and above the last only one wrap passes, so nothing is
/// measured there; those stretches are as before.
fn adaptive_passes(
    input: &StrategyInput<'_>,
    (region, zones, candidates): (
        Option<&RegionConstraint<'_>>,
        &[LeaveZone<'_>],
        Option<&crate::candidates::DevIndex>,
    ),
    passes: &[Pass],
    shape: Shape<'_>,
    helix: Helix,
    settings: adaptive::Settings,
    context: &JobContext<'_>,
) -> Result<(Vec<Pass>, adaptive::Outcome, adaptive::Settings)> {
    // The measure and the added passes drop through counters, so their
    // geometry queries are limited (decision record 0239 item 8).
    let counters: Vec<Counting<'_>> = std::iter::once(input.surface)
        .chain(zones.iter().map(|z| z.surface))
        .map(Counting::new)
        .collect();
    let Some((first, rest)) = counters.split_first() else {
        return Err(PathError::refused(
            crate::topic::SURFACE,
            "no surface to finish".to_owned(),
        ));
    };
    let counted = StrategyInput {
        surface: first,
        ..*input
    };
    let counted_zones: Vec<LeaveZone<'_>> = zones
        .iter()
        .zip(rest)
        .map(|(z, c)| LeaveZone {
            surface: c,
            leave: z.leave,
        })
        .collect();
    let grown = cutter::grow_profile(input.tool, helix.leave)?;
    let zone_fits = zone_fits(&counted_zones, input.tool)?;
    let fit = Fit {
        input: &counted,
        drop_profile: &grown,
        leave: helix.leave,
        zones: &zone_fits,
        x0: helix.x0,
        length: 0.0,
        start: helix.start,
        sign: helix.sign,
        total_angle: 0.0,
        chord: CHORD_FACTOR * helix.tolerance,
        region,
        constrained: region.is_some_and(|r| !r.is_empty()),
        candidates,
        spacing: region_spacing(helix.tolerance, CONSTRAINED_SPACING),
        thin: false,
        max_dt: 1.0,
        wanted: None,
        across: 0.0,
    };
    let r = input.tool.cutting_radius();
    let reach = grown.cutting_radius();
    // The angles below are in degrees turned: a millimetre of arc is the
    // fewest degrees at the part's largest radius, and the most near the
    // axis, at the tool's tips' smallest radius.
    let radii = passes
        .iter()
        .flat_map(|p| &p.points)
        .map(|c| c.tip.y.hypot(c.tip.z));
    let (least, most) = radii.fold((f64::INFINITY, 0.0_f64), |(l, m), v| (l.min(v), m.max(v)));
    let near = (least - reach).max(reach).max(1e-3);
    let far = most.max(near);
    let station_mm = (0.5 * r).min(1.0);
    let family = Wraps {
        fit,
        helix,
        rings: matches!(shape, Shape::Rings(_)),
        counters: &counters,
        rotary: input.rotary,
        pose_step: adaptive::pose_step(r, settings.height),
        window: ((2.0 * reach + station_mm) / near).to_degrees().min(180.0),
        station: (station_mm / far).to_degrees().min(helix.step),
        margin: ((reach + station_mm) / near).to_degrees().min(180.0),
    };
    let points: u64 = passes
        .iter()
        .map(|p| p.points.len() as u64 + adaptive::LINK_POINTS)
        .sum();
    let (tracks, intervals) = match shape {
        Shape::Helix(turns) => {
            let tracks = vec![
                Track::new(&family, 0.0, passes.to_vec()),
                Track::new(&family, helix.pitch, passes.to_vec()),
            ];
            let spans = measured_spans(&helix, input.keep_out, turns, reach);
            let intervals = if spans.is_empty() {
                Vec::new()
            } else {
                vec![Interval {
                    lo: 0,
                    hi: 1,
                    spans,
                    level: 0,
                }]
            };
            (tracks, intervals)
        }
        // Each ring is a track, measured against the next one round the
        // whole turn.
        Shape::Rings(each) => {
            let tracks: Vec<Track> = each
                .iter()
                .map(|(x, ring)| Track::new(&family, x - helix.x0, ring.clone()))
                .collect();
            let intervals = (1..tracks.len())
                .map(|k| Interval {
                    lo: k - 1,
                    hi: k,
                    spans: vec![(0.0, 360.0)],
                    level: 0,
                })
                .collect();
            (tracks, intervals)
        }
    };
    let outcome = adaptive::refine(
        &family,
        tracks,
        intervals,
        input.tool,
        &settings,
        &settings.limits(),
        points,
        context,
    )?;
    let mut added: Vec<Pass> = outcome
        .tracks
        .iter()
        .skip(outcome.own)
        .flat_map(|t| t.passes.iter().cloned())
        .collect();
    let first_x = |p: &Pass| p.points.first().map_or(f64::INFINITY, |c| c.tip.x);
    added.sort_by(|p, q| first_x(p).total_cmp(&first_x(q)));
    Ok((added, outcome, settings))
}

/// Where adaptive spacing measures between the wraps of the helix, in
/// degrees turned from its start (OI-2198; decision 0695,
/// Q6). The gap at `s` lies between the wrap there and the next, from X
/// `x0 + pitch·s/360` one pitch on. It is measured only where that whole gap
/// is where the tool may cut and where the passes alone must leave the
/// material within the allowed excess:
///
/// - outside every held region's band (`keep_out`, decision 0161): passes
///   there are cut short afterwards, so material there is never the
///   helix's to leave, and a place there is not on the part the tool cuts;
/// - more than the tool's `reach` from each face turn of decision 0297
///   (`turns`): at a step wall a flat end's height jumps from one wrap to the
///   next, which no spacing removes, and the turn cuts that corner.
///
/// Up to the last whole wrap, as before (only one wrap passes beyond).
fn measured_spans(
    helix: &Helix,
    keep_out: &[(f64, f64)],
    turns: &[f64],
    reach: f64,
) -> Vec<(f64, f64)> {
    let last = helix.total - 360.0;
    if last <= 0.0 || helix.pitch <= 0.0 {
        return Vec::new();
    }
    let cuts = keep_out
        .iter()
        .copied()
        .chain(turns.iter().map(|&t| (t - reach, t + reach)));
    let mut open = vec![(helix.x0, helix.x1)];
    for (a, b) in cuts {
        open = open
            .into_iter()
            .flat_map(|(lo, hi)| {
                if b <= lo || a >= hi {
                    vec![(lo, hi)]
                } else {
                    [(lo, a.min(hi)), (b.max(lo), hi)]
                        .into_iter()
                        .filter(|(l, h)| h > l)
                        .collect()
                }
            })
            .collect();
    }
    let degrees = |x: f64| 360.0 * (x - helix.x0) / helix.pitch;
    open.into_iter()
        .map(|(lo, hi)| (degrees(lo).max(0.0), (degrees(hi) - 360.0).min(last)))
        .filter(|(from, to)| to > from)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{Helix, measured_spans, past_points, ring_span};

    /// Issue #967, item 2 (CodeRabbit on #961): in Rings mode the points
    /// past a point count the steps between its rings, as `ring_passes`
    /// seeds them: N rings of `360 / step` points, and N - 1 steps, a sharp
    /// one of `max(1, ceil(gap / 0.1))` seeds and a blended one of the
    /// larger of that and `ceil(blend / step)`. 1 mm past the point at a
    /// pitch of 0.25 mm and 10 degrees: 4 rings of 36 points, and 3 steps
    /// of 0.25 mm, 3 seeds each sharp and 9 each blended over 90 degrees.
    /// The helix is unchanged.
    #[test]
    #[allow(clippy::float_cmp)] // whole numbers of points, exact in f64
    fn req_nfr_07_the_points_past_a_point_count_the_steps_between_rings() {
        assert_eq!(past_points(1.0, 0.25, 10.0, Some(None)), 144.0 + 9.0);
        assert_eq!(past_points(1.0, 0.25, 10.0, Some(Some(90.0))), 144.0 + 27.0);
        assert_eq!(past_points(1.0, 0.25, 10.0, None), 144.0);
        // One ring: no step.
        assert_eq!(past_points(0.2, 0.25, 10.0, Some(Some(90.0))), 36.0);
        assert_eq!(past_points(0.0, 0.25, 10.0, Some(None)), 0.0);
    }

    fn helix(x0: f64, length: f64, pitch: f64) -> Helix {
        Helix {
            x0,
            x1: x0 + length,
            pitch,
            total: 360.0 * length / pitch,
            start: 0.0,
            sign: 1.0,
            step: 5.0,
            tolerance: 0.01,
            leave: 0.0,
            blended: false,
        }
    }

    /// OI-2198 (decision 0695, Q6): adaptive spacing
    /// measures a helix's gaps only where the whole gap is outside the held
    /// regions' bands and clear of each face turn by the tool's reach.
    #[test]
    #[allow(clippy::float_cmp)]
    fn req_op_04_req_set_09_the_helix_is_measured_only_outside_bands_and_face_turns() {
        // No band, no turn: every gap up to the last whole wrap, as before.
        let h = helix(0.0, 10.0, 1.0);
        assert_eq!(measured_spans(&h, &[], &[], 1.5), vec![(0.0, 3240.0)]);
        // A band over the start to X 4: gaps from X 4 on, so from 1440 degrees.
        assert_eq!(
            measured_spans(&h, &[(-5.0, 4.0)], &[], 1.5),
            vec![(1440.0, 3240.0)]
        );
        // A face turn at X 6 with a reach of 1: no gap that comes within the
        // reach of X 6, so gaps end by X 5 and start from X 7.
        assert_eq!(
            measured_spans(&h, &[], &[6.0], 1.0),
            vec![(0.0, 1440.0), (2520.0, 3240.0)]
        );
        // A band over everything: nothing is measured.
        assert!(measured_spans(&h, &[(-1.0, 11.0)], &[], 1.0).is_empty());
        // A helix of less than one turn: nothing to measure, as before.
        assert!(measured_spans(&helix(0.0, 0.5, 1.0), &[], &[], 1.0).is_empty());
    }

    /// Issue #750: a face's turn past an end of the part (issue 404, found
    /// by `faces::turns_to_the_ends`) is still a ring place where no held
    /// region covers that end, as before decision 0550; only a turn inside
    /// a band is dropped (0550 item 1).
    #[test]
    fn req_op_04_req_set_09_a_turn_past_an_end_no_band_covers_is_still_a_ring_place() {
        let turns = [-0.4, 5.0, 10.3];
        // No band: the whole range and every turn, past the ends too.
        let (span, inside) = ring_span((0.0, 10.0), &[], &turns);
        assert_eq!(span, (0.0, 10.0));
        assert_eq!(inside, turns.to_vec());
        // A band over the start: the turn inside it goes, the one past the
        // free end stays.
        let (span, inside) = ring_span((0.0, 10.0), &[(-5.0, 2.0)], &turns);
        assert_eq!(span, (2.0, 10.0));
        assert_eq!(inside, vec![5.0, 10.3]);
        // Bands over both ends.
        let (span, inside) = ring_span((0.0, 10.0), &[(-5.0, 2.0), (9.0, 15.0)], &turns);
        assert_eq!(span, (2.0, 9.0));
        assert_eq!(inside, vec![5.0]);
    }
}
