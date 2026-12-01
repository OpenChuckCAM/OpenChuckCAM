// SPDX-License-Identifier: AGPL-3.0-or-later
//! Facing: the stock cut down to a flat face at chosen A positions, or round
//! to a diameter, over its whole length, with the option to carry the passes
//! past its ends and sides (OP-24; decision record 0212 part B item 4).
//!
//! Facing is built on rotary roughing's layers and remaining-stock field
//! ([`crate::roughing`]): the layers run from the top of the stock down to
//! the face, a node is cut only where material stands above the tool, and
//! where the part with its stock to leave rises above the face the tool
//! follows it (OP-12). Unlike roughing it covers the whole stock rather than
//! the part's length, and it takes no selections.

pub mod coverage;
pub mod description;
pub mod end;
pub mod extents;
pub mod geometry;
pub mod held;
pub mod motion;
pub mod plan;
pub mod selection;
mod validation;

use openchuck_types::job::JobContext;

use crate::error::Result;
use crate::params::{
    ParameterKind, ParameterSchema, ParameterSpec, ParameterValue, Parameters, Unit,
};
use crate::roughing::parameter as roughing;
use crate::strategy::{Pass, Strategy, StrategyGroup, StrategyInput, StrategyOutput};
use std::collections::BTreeMap;

/// The registry name of [`Facing`].
pub const NAME: &str = "facing";

/// Parameter names specific to facing.
pub mod parameter {
    /// [`FLAT`], [`ROUND`], [`END`] or [`BOX`].
    pub const SHAPE: &str = "shape";
    /// Flat: the face's distance from the rotary axis; round: the diameter.
    pub const SIZE: &str = "size";
    /// Flat: the A positions to face at, degrees.
    pub const ANGLES: &str = "angles";
    /// A flat face at each listed A.
    pub const FLAT: &str = "flat";
    /// The stock turned down to a diameter.
    pub const ROUND: &str = "round";
    /// Face the end opposite the sole held end.
    pub const END: &str = "end";
    /// Selected indexed box sides and ordered arbitrary A faces.
    pub const BOX: &str = "box";
    /// Whole stock, part or part-and-tabs coverage.
    pub const EXTENT: &str = "extent";
    /// Nonnegative extent margin, separate from stock-edge extension.
    pub const MARGIN: &str = "extent_margin";
    /// Full steps with remainder, or equal depth layers, for new sides only.
    pub const LAYERS: &str = "layer_distribution";
    /// Ordered angle/offset rows, stored as validated JSON text.
    pub const ARBITRARY: &str = "arbitrary_faces";
}

/// Facing of the stock (OP-24).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Facing;

impl Strategy for Facing {
    fn limits_descent_feed(&self, parameters: &Parameters) -> bool {
        // Flat and Round rough the stock in layers; End and Box sides cut
        // at one height per pass (decision record 0548).
        matches!(
            parameters.text(parameter::SHAPE),
            Ok(parameter::FLAT | parameter::ROUND)
        )
    }

    fn cuts_in_layers(&self, _parameters: &Parameters) -> bool {
        // Facing holds its Stepdown and each End view to the flutes itself
        // (decision records 0252 and 0504).
        true
    }

    fn name(&self) -> &str {
        NAME
    }

    fn label(&self) -> &str {
        "Facing"
    }

    fn description(&self) -> &str {
        "Prepares stock with longitudinal flat faces or a round diameter, the end opposite the held end, or selected box sides at indexed or arbitrary A angles. Choose whole stock, part, or part plus tabs for coverage. Holding and tabs stay protected."
    }

    fn group(&self) -> StrategyGroup {
        StrategyGroup::Roughing
    }

    fn schema(&self) -> ParameterSchema {
        let own = crate::roughing::RotaryRoughing.schema();
        let borrowed = [
            roughing::STEPDOWN,
            roughing::MAX_ANGLE_STEP,
            roughing::START_ANGLE,
            roughing::MIN_CUT,
        ]
        .into_iter()
        .filter_map(|name| own.get(name).cloned());
        let mut parameters = vec![
            ParameterSpec {
                name: parameter::SHAPE.to_owned(),
                label: "Shape".to_owned(),
                description: "Flat: a flat face at each angle you list, the part held still. \
                              Round: the stock turned down to a cylinder as the part turns. \
                              End: the end opposite the sole held end. \
                              Box: selected standard sides and ordered arbitrary A faces."
                    .to_owned(),
                kind: ParameterKind::Choice {
                    options: vec![
                        parameter::FLAT.to_owned(),
                        parameter::ROUND.to_owned(),
                        parameter::END.to_owned(),
                        parameter::BOX.to_owned(),
                    ],
                    default: parameter::FLAT.to_owned(),
                },
            },
            ParameterSpec {
                name: parameter::SIZE.to_owned(),
                label: "Finished size".to_owned(),
                description: "Flat: how far the face is from the rotary axis. Round: the \
                              diameter to turn the stock down to."
                    .to_owned(),
                kind: ParameterKind::Number {
                    unit: Unit::Millimetres,
                    min: Some(0.0),
                    min_exclusive: true,
                    max: None,
                    default: None,
                },
            },
            ParameterSpec {
                name: parameter::ANGLES.to_owned(),
                label: "Angles".to_owned(),
                description: "Flat: the A positions to face at, in degrees, separated by \
                              commas, in the order to cut them."
                    .to_owned(),
                kind: ParameterKind::AngleList {
                    default: "0".to_owned(),
                },
            },
        ];
        parameters.extend(new_specs());
        parameters.extend(borrowed);
        parameters.push(crate::helical::pass_shape_spec(
            "Round: Spiral turns each layer down in one continuous spiral that moves along the \
             stock as it turns. Rings cuts each layer one full turn at a time at a fixed place \
             along the stock, with a short step along it between turns.",
        ));
        parameters.extend(crate::helical::ring_step_specs());
        // End and Box passes carry no stock of their own, so they link at
        // the retract height unless asked to stay low (decision 0496's
        // choice; issue #499, the owner's decision D1: retract by default).
        parameters.push(crate::axial::link_height_spec());
        parameters.extend(crate::extend::specs(true));
        parameters.extend(crate::adaptive::specs());
        parameters.push(crate::adaptive::allowed_excess_spec());
        ParameterSchema::with_common(parameters)
    }

    fn schema_for(&self, values: &BTreeMap<String, ParameterValue>) -> ParameterSchema {
        let shape = match values.get(parameter::SHAPE) {
            Some(ParameterValue::Text(s)) => s.as_str(),
            _ => parameter::FLAT,
        };
        let new = matches!(shape, parameter::END | parameter::BOX);
        let mut schema = self.schema();
        schema.parameters.retain(|spec| {
            let name = spec.name.as_str();
            if new
                && matches!(
                    name,
                    parameter::SIZE | parameter::ANGLES | roughing::MIN_CUT
                )
            {
                return false;
            }
            if shape == parameter::BOX
                && matches!(name, roughing::MAX_ANGLE_STEP | roughing::START_ANGLE)
            {
                return false;
            }
            // Only the round shape cuts a spiral (decision record 0420).
            if name == roughing::PASS_SHAPE {
                return shape == parameter::ROUND;
            }
            if name == crate::axial::parameter::LINK_HEIGHT {
                return new;
            }
            if name == parameter::LAYERS || name == parameter::ARBITRARY {
                return shape == parameter::BOX;
            }
            for side in ["positive_z", "positive_y", "negative_z", "negative_y"] {
                if name == side {
                    return shape == parameter::BOX;
                }
                let selected = matches!(values.get(side), Some(ParameterValue::Flag(true)));
                if name == format!("{side}_from_part") {
                    return shape == parameter::BOX && selected;
                }
                if name == format!("{side}_offset") {
                    return shape == parameter::BOX
                        && selected
                        && matches!(
                            values.get(&format!("{side}_from_part")),
                            Some(ParameterValue::Flag(false))
                        );
                }
            }
            true
        });
        for spec in &mut schema.parameters {
            if spec.name.ends_with("_offset")
                && let ParameterKind::Number { default, .. } = &mut spec.kind
            {
                *default = None;
            }
        }
        if shape == parameter::END {
            for spec in &mut schema.parameters {
                // Stepover is across the tool and Stepdown along it, as the
                // tool's cutting data defines them (decision record 0547).
                if spec.name == crate::params::names::STEPOVER {
                    spec.label = "Stepover (slice thickness along X)".into();
                    spec.description = "The most the end is cut back along X in one slice: a width across the tool, distributed equally to the exact end target. At most the tool's diameter.".into();
                }
                if spec.name == roughing::STEPDOWN {
                    spec.label = "Stepdown (band along the tool)".into();
                    spec.description = "The most each band reaches along the tool: a depth along the flutes. At most the flute length.".into();
                }
            }
        }
        if shape == parameter::ROUND {
            for spec in &mut schema.parameters {
                if spec.name == parameter::MARGIN {
                    spec.label = "Axial margin".into();
                }
            }
        }
        // Adaptive spacing for the flat shape's lines along the axis only
        // (decision record 0239 item 2; OI-1453).
        let schema = crate::adaptive::schema_for_lines(schema, values, shape == parameter::FLAT);
        // Steps between rings only with Rings (decision record 0545).
        crate::helical::ring_step_schema_for(schema, values)
    }

    fn passes(
        &self,
        input: &StrategyInput<'_>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<Vec<Pass>> {
        self.output(input, parameters, context).map(|o| o.passes)
    }

    /// The passes, with flat Facing's adaptive spacing note and warning
    /// (decision record 0239; OI-1453).
    fn passes_with_notes(
        &self,
        input: &StrategyInput<'_>,
        region: Option<&crate::region::RegionConstraint<'_>>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<StrategyOutput> {
        match region {
            Some(region) => Ok(StrategyOutput {
                passes: self.passes_in_region(input, region, parameters, context)?,
                notices: Vec::new(),
                unreached: Vec::new(),
                shank_breaks: Vec::new(),
            }),
            None => self.output(input, parameters, context),
        }
    }

    fn validate_path(
        &self,
        input: &StrategyInput<'_>,
        parameters: &Parameters,
        path: &crate::GeneratedPath,
        context: &JobContext<'_>,
    ) -> Result<()> {
        if !needs_verification(parameters)? {
            return Ok(());
        }
        let setup = validation::input(input, context)?;
        self.validate_group(setup, parameters, &path.group, context)
    }
}

impl Facing {
    /// Facing's passes, with flat Facing's adaptive spacing note and
    /// warning (decision record 0239; OI-1453).
    fn output(
        &self,
        input: &StrategyInput<'_>,
        parameters: &Parameters,
        context: &JobContext<'_>,
    ) -> Result<StrategyOutput> {
        if matches!(
            parameters.text(parameter::SHAPE)?,
            parameter::END | parameter::BOX
        ) {
            let setup = validation::input(input, context)?;
            if parameters.text(crate::extend::parameter::EXTEND)? != crate::extend::parameter::NO
                || parameters.flag(crate::extend::parameter::EXTEND_SIDES)?
            {
                return Err(crate::error::PathError::refused(
                    crate::topic::FACING_EXTENT,
                    "Stock-edge extension for this new Facing construction is not yet supported; no distance was reinterpreted. Disable extension or use legacy Flat/Round.",
                ));
            }
            let mut notices = Vec::new();
            let mut passes = if parameters.text(parameter::SHAPE)? == parameter::END {
                let plan =
                    end::plan_end(setup, &end::EndFacingParameters::read(parameters)?, context)?;
                if let Some(note) = above_area_note(&plan, parameters)? {
                    notices.push(note);
                }
                plan.passes
            } else {
                // Box faces up to the host's keep-out and says where; End
                // faces the end away from the grip and is not affected.
                held::check_host(setup, input.keep_out)?;
                let passes = plan::plan_box_sides(
                    setup,
                    &plan::BoxFacingParameters::read(parameters)?,
                    context,
                )?
                .passes;
                notices.extend(held_notes(
                    setup,
                    parameters,
                    &passes,
                    input.stock.max_radius(),
                )?);
                passes
            };
            if low_links(parameters)? {
                for pass in &mut passes {
                    pass.low_link = true;
                }
            }
            return Ok(StrategyOutput {
                passes,
                notices,
                unreached: Vec::new(),
                shank_breaks: Vec::new(),
            });
        }
        let round = parameters.text(parameter::SHAPE)? == parameter::ROUND;
        let size = parameters.number(parameter::SIZE)?;
        let level = if round { 0.5 * size } else { size };
        let scope = if restricted(parameters)? {
            let setup = input.facing.ok_or_else(|| {
                crate::error::PathError::refused(
                    crate::topic::FACING,
                    "Facing requires whole-setup geometry for this mode",
                )
            })?;
            if setup.projection_error.is_none() {
                return Err(crate::error::PathError::refused(
                    crate::topic::FACING_EXTENT,
                    "Facing extent requires an established whole-source projection bound",
                ));
            }
            held::check_host(setup, input.keep_out)?;
            let description = description::describe(setup, parameters)?;
            Some(match description.geometry {
                description::FacingGeometry::Flat { faces } => crate::roughing::FacingScope::Flat(
                    faces.into_iter().map(|f| f.coverage).collect(),
                ),
                description::FacingGeometry::Round { x_extent, .. } => {
                    crate::roughing::FacingScope::Round(x_extent)
                }
                _ => {
                    return Err(crate::error::PathError::refused(
                        crate::topic::FACING,
                        "Legacy Facing coverage does not match the selected mode",
                    ));
                }
            })
        } else {
            None
        };
        let mut output =
            crate::roughing::face(input, parameters, round, level, scope.as_ref(), context)?;
        // Round's links that turn A do so above the whole setup's reach, so
        // that Facing's rapid check proves them clear (issue #880, the
        // owner's answer A); whole-turn rings, which do not turn A between
        // passes, and links already above it are unchanged.
        if let (Some(crate::roughing::FacingScope::Round(_)), Some(setup)) =
            (scope.as_ref(), input.facing)
        {
            let reach = motion::enclosing_radius(setup, context)?
                + crate::params::CommonParameters::read(parameters)?
                    .approach_distance
                    .0;
            for pass in &mut output.passes {
                pass.turn_above = Some(reach);
            }
        }
        if scope.is_some()
            && let Some(setup) = input.facing
        {
            output.notices.extend(held_notes(
                setup,
                parameters,
                &output.passes,
                input.stock.max_radius(),
            )?);
        }
        Ok(output)
    }

    /// Recheck actual assembled or connected nominal motion using the SAME
    /// whole setup and resolved settings retained with generation. This is
    /// independent of candidate pass counts. It does not certify post words,
    /// controller rounding or a different tool/geometry supplied by a host.
    /// Legacy Whole-stock/zero-margin paths retain their existing checks.
    pub fn validate_group(
        &self,
        setup: &plan::FacingSetup<'_>,
        parameters: &Parameters,
        group: &openchuck_types::ir::ToolpathGroup,
        context: &JobContext<'_>,
    ) -> Result<()> {
        if !needs_verification(parameters)? {
            return Ok(());
        }
        validation::validate_setup(setup, context)?;
        crate::params::EntryParameters::read(parameters)?.check_tool(setup.tool.can_plunge())?;
        match parameters.text(parameter::SHAPE)? {
            parameter::END => validation::end(setup, parameters, group, context),
            parameter::BOX => validation::box_sides(setup, parameters, group, context),
            _ => validation::legacy(setup, parameters, group, context),
        }
    }
}

/// End and Box links between passes stay low where they can (decision 0496;
/// issue #499). A saved operation without the choice retracts, as before.
/// The information note for the bands End facing adds above the requested
/// area (decision record 0547, question 4): how many passes, and about how
/// long they take at the cutting feed, from their own lengths. None when
/// there are none.
fn above_area_note(
    plan: &end::EndPassPlan,
    parameters: &Parameters,
) -> Result<Option<crate::Notice>> {
    if plan.passes_above_area.is_empty() {
        return Ok(None);
    }
    let feed = parameters.number(crate::params::names::FEED)?;
    let length: f64 = plan
        .passes_above_area
        .iter()
        .filter_map(|i| plan.passes.get(*i))
        .map(|pass| {
            pass.points
                .windows(2)
                .map(|w| match w {
                    [a, b] => a.tip.distance(b.tip),
                    _ => 0.,
                })
                .sum::<f64>()
        })
        .sum();
    let minutes = if feed > 0. { length / feed } else { 0. };
    let count = plan.passes_above_area.len();
    Ok(Some(
        crate::Notice::information(format!(
            "the stock rises above the requested area, so {count} {} from the stock's top down \
             to the area {} added, each no deeper than the Stepdown (band along the tool); \
             they take about {:.0} s more at the cutting feed",
            if count == 1 { "pass" } else { "passes" },
            if count == 1 { "is" } else { "are" },
            60. * minutes
        ))
        .about(crate::notice::topic::STOCK_ABOVE_THE_AREA),
    ))
}

/// The information notes on what Facing leaves unfaced beside a held
/// region, face by face (decision 0685): where it stops, why and
/// how much of the requested extent is left. None when nothing is.
///
/// Legacy Flat's are read from its `passes`, as its completion check reads
/// them from the assembled path (`description::describe_path`).
fn held_notes(
    setup: &plan::FacingSetup<'_>,
    parameters: &Parameters,
    passes: &[Pass],
    stock_radius: Option<f64>,
) -> Result<Vec<crate::Notice>> {
    let geometry = description::describe(setup, parameters)?.geometry;
    let (faces, flat) = match geometry {
        description::FacingGeometry::Flat { mut faces } => {
            let tolerance = parameters.number(crate::params::names::TOLERANCE)?;
            let bound = validation::flat_bound(setup, parameters)?;
            for face in faces.iter_mut().filter(|f| !f.unfaced.is_empty()) {
                let mut segments = Vec::new();
                for pass in passes {
                    for w in pass.points.windows(2) {
                        let [a, b] = w else { continue };
                        if a.a != face.target.angle || b.a != face.target.angle {
                            continue;
                        }
                        let p = face.target.plane.coordinates(a.tip)?;
                        let q = face.target.plane.coordinates(b.tip)?;
                        if p[2].max(q[2]) <= face.target.offset + tolerance
                            && (p[1] - q[1]).abs() < 1e-10
                            && (p[2] - q[2]).abs() < 1e-10
                        {
                            segments.push(([p[0], p[1]], [q[0], q[1]]));
                        }
                    }
                }
                held::measure_flat(face, &segments, bound);
            }
            (faces, true)
        }
        description::FacingGeometry::Box { faces } => (faces, false),
        description::FacingGeometry::Round {
            unfaced,
            above,
            diameter,
            x_extent,
        } => {
            let faced = description::faced_span(x_extent, &unfaced);
            let mut notes = held::notes(&[("round".into(), unfaced)], false);
            let leave = parameters.number(crate::params::names::STOCK_TO_LEAVE)?;
            let stepover = parameters.number(crate::params::names::STEPOVER)?;
            notes.extend(above_note(
                &above,
                faced,
                diameter,
                leave,
                stepover,
                stock_radius,
            ));
            return Ok(notes);
        }
        description::FacingGeometry::End { .. } => return Ok(Vec::new()),
    };
    let faces: Vec<(String, Vec<held::Unfaced>)> = faces
        .into_iter()
        .map(|f| (format!("at A {:.3}°", f.target.angle.0), f.unfaced))
        .collect();
    Ok(held::notes(&faces, flat))
}

/// The note for Round's stretches where the part with its stock to leave
/// stands above the finished radius (issue #996, the owner's answer O3):
/// where, how far the part reaches, and what to change to face it all.
fn above_note(
    above: &[description::PartAbove],
    faced: (f64, f64),
    diameter: f64,
    leave: f64,
    stepover: f64,
    stock_radius: Option<f64>,
) -> Option<crate::Notice> {
    if above.is_empty() {
        return None;
    }
    // The stretches as the completion check leaves them: widened, clipped
    // to the faced span and joined where they meet (issue #1013).
    let left = description::unfaced_above(faced, above, description::above_grow(leave, stepover));
    let spans: Vec<String> = left
        .iter()
        .map(|a| crate::words::x_span(a.x.0, a.x.1))
        .collect();
    let spans = match spans.as_slice() {
        [one] => one.clone(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
        [] => String::new(),
    };
    let reach = left.iter().map(|a| a.reach).fold(0.0, f64::max);
    // Rounded up to 0.01 mm, so that the size it names faces it all; a part
    // that only touches a size (to a float's rounding) is faced at it.
    let size = (2.0 * (reach - description::TOUCH) * 100.0).ceil() / 100.0;
    // A size at or above the stock's own diameter faces nothing, so none is
    // suggested then (the owner's answer C on the wording).
    let what = match stock_radius {
        Some(r) if size >= 2.0 * r - description::TOUCH => {
            "To face it all, lower Stock to leave.".to_owned()
        }
        _ => format!(
            "To face it all, set Finished size to at least {size:.3} mm, or lower Stock to leave."
        ),
    };
    Some(
        crate::Notice::information(format!(
            "Round facing leaves {spans} unfaced at the finished diameter of {diameter:.3} mm: \
             the part with its stock to leave stands up to {reach:.3} mm from the rotary axis \
             there, above the finished radius of {:.3} mm, so the tool does not cut there. {what}",
            0.5 * diameter
        ))
        .about(crate::notice::topic::FACING),
    )
}

fn low_links(parameters: &Parameters) -> Result<bool> {
    use crate::axial::parameter::{LINK_HEIGHT, LOW};
    Ok(parameters.get(LINK_HEIGHT).is_some() && parameters.text(LINK_HEIGHT)? == LOW)
}

fn needs_verification(parameters: &Parameters) -> Result<bool> {
    Ok(matches!(
        parameters.text(parameter::SHAPE)?,
        parameter::END | parameter::BOX
    ) || restricted(parameters)?)
}

fn restricted(parameters: &Parameters) -> Result<bool> {
    Ok(parameters.text(parameter::EXTENT)? != "whole_stock"
        || parameters.number(parameter::MARGIN)? != 0.)
}

fn new_specs() -> Vec<ParameterSpec> {
    let choice = |name: &str, label: &str, description: &str, options: &[&str], default: &str| {
        ParameterSpec {
            name: name.into(),
            label: label.into(),
            description: description.into(),
            kind: ParameterKind::Choice {
                options: options.iter().map(|s| (*s).into()).collect(),
                default: default.into(),
            },
        }
    };
    let mut specs=vec![
        choice(parameter::EXTENT,"Coverage extent","Part is the entire placed part's projected bounding outline; Part plus tabs includes their bounds while preserving every tab. Beside a held region the face stops where the whole tool keeps 0.5 mm clear of the grip; the notes say where and how much is left unfaced.",&["whole_stock","part","part_plus_tabs"],"whole_stock"),
        ParameterSpec {name:parameter::MARGIN.into(),label:"Extent margin".into(),description:"Extra coverage beyond each projected edge; zero by default. Round uses an axial margin at both ends. Independent of stock-edge extension.".into(),kind:ParameterKind::Number {unit:Unit::Millimetres,min:Some(0.0),min_exclusive:false,max:None,default:Some(0.0)}},
        choice(parameter::LAYERS,"Layer distribution","Full stepdown uses the selected depth with a shorter final pass. Equal stepdowns distributes the depth equally without exceeding the selected maximum.",&["full","equal"],"full"),
        ParameterSpec {name:parameter::ARBITRARY.into(),label:"Arbitrary A faces".into(),description:"Additional indexed A angles and per-face offsets in user order, after selected standard faces. Move rows or explicitly sort by displayed A.".into(),kind:ParameterKind::IndexedFaces {default:"[]".into()}},
    ];
    for (side, label) in [
        ("positive_z", "+Z"),
        ("positive_y", "+Y"),
        ("negative_z", "−Z"),
        ("negative_y", "−Y"),
    ] {
        specs.push(ParameterSpec {
            name: side.into(),
            label: format!("Face {label}"),
            description: format!(
                "Select the box's {label} face; its machine A follows the configured rotary sense."
            ),
            kind: ParameterKind::Flag { default: false },
        });
        specs.push(ParameterSpec {name:format!("{side}_from_part"),label:format!("{label}: part plus allowance"),description:"Derive the target from the whole placed part plus existing stock to leave. Clear to enter an explicit offset.".into(),kind:ParameterKind::Flag {default:true}});
        specs.push(ParameterSpec {name:format!("{side}_offset"),label:format!("{label} plane offset"),description:"Target plane position from the rotary axis, with allowance already included. It is not the cutter-centre position.".into(),kind:ParameterKind::Number {unit:Unit::Millimetres,min:None,min_exclusive:false,max:None,default:Some(0.0)}});
    }
    specs
}

#[cfg(test)]
mod above_note_tests {
    use super::{above_note, description::PartAbove};

    fn text(reach: f64, stock_radius: Option<f64>) -> String {
        let above = [PartAbove {
            x: (31.0, 36.0),
            reach,
        }];
        above_note(&above, (0.0, 63.0), 22.0, 1.0, 2.0, stock_radius)
            .unwrap()
            .text
    }

    #[test]
    fn req_op_24_req_nfr_07_round_facing_names_only_stretches_within_its_faced_span() {
        // Issue #1013 item 1: a stretch at the start of the faced span X 10 to
        // 40 is named from X 10, where facing starts, not from before it; two
        // stretches whose widenings meet are named as one.
        let near = |x0: f64, x1: f64| PartAbove {
            x: (x0, x1),
            reach: 11.5,
        };
        let t = crate::words::plain(
            &above_note(
                &[near(10.0, 11.0), near(20.0, 21.0), near(25.0, 26.0)],
                (10.0, 40.0),
                22.0,
                1.0,
                2.0,
                Some(12.0),
            )
            .unwrap()
            .text,
        );
        assert!(
            t.starts_with(
                "Round facing leaves X 10.000 to 14.051 and X 16.949 to 29.051 unfaced at the \
                 finished diameter of 22.000 mm"
            ),
            "{t}"
        );
    }

    #[test]
    fn req_op_24_req_nfr_07_round_facing_names_the_size_that_faces_it_all() {
        // Issue #996, the owner's answer C: below the stock's diameter, the
        // note names the Finished size that faces it all.
        let t = text(11.5, Some(12.0));
        assert!(
            t.ends_with(
                "so the tool does not cut there. To face it all, set Finished size to at least \
                 23.000 mm, or lower Stock to leave."
            ),
            "{t}"
        );
    }

    #[test]
    fn req_op_24_req_nfr_07_round_facing_names_no_size_at_or_above_the_stock() {
        // At or above the stock's own diameter nothing would be faced, so no
        // size is named; the boundary, exactly the stock's diameter, too.
        for reach in [12.0, 12.5] {
            let t = text(reach, Some(12.0));
            assert!(
                t.ends_with(
                    "so the tool does not cut there. To face it all, lower Stock to leave."
                ),
                "{reach}: {t}"
            );
        }
        // Without a known stock radius the size is named.
        assert!(text(12.0, None).contains("at least 24.000 mm"));
    }
}
