// SPDX-License-Identifier: AGPL-3.0-or-later
//! Self-describing parameter schemas (OP-16, UI-07) and the common operation
//! parameters (OP-11 core; decision record 0018 item 7).
//!
//! A strategy publishes a [`ParameterSchema`]: each parameter's name, label,
//! unit, range, default and choices. The parameter panel is generated from it
//! (UI-07), and [`ParameterSchema::resolve`] checks a set of values against it,
//! fills in defaults and refuses unknown names, so an operation never runs
//! with a value its strategy does not understand.

use std::collections::BTreeMap;

use openchuck_types::units::{Degrees, FeedRate, Millimetres, Tolerance};

use crate::error::{PathError, Result};

/// A parameter value, as an operation stores it.
#[derive(Debug, Clone, PartialEq)]
pub enum ParameterValue {
    /// A whole number.
    Integer(i64),
    /// A number in the unit the schema gives.
    Number(f64),
    /// On or off.
    Flag(bool),
    /// Text, including a choice from a list.
    Text(String),
}

/// The unit a number is in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Unit {
    /// Millimetres.
    Millimetres,
    /// Degrees.
    Degrees,
    /// Millimetres per minute.
    MillimetresPerMinute,
    /// A plain number.
    None,
    /// Square millimetres: an area, such as a cut section.
    SquareMillimetres,
}

impl Unit {
    /// The unit's symbol for display, empty for a plain number.
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Millimetres => "mm",
            Self::Degrees => "deg",
            Self::MillimetresPerMinute => "mm/min",
            Self::None => "",
            Self::SquareMillimetres => "mm²",
        }
    }
}

/// What kind of value a parameter takes, with its range and default.
#[derive(Debug, Clone, PartialEq)]
#[non_exhaustive]
pub enum ParameterKind {
    /// A number in `unit`. `min` is exclusive when `min_exclusive` is set.
    /// No default means the value is required.
    Number {
        /// The unit.
        unit: Unit,
        /// Lowest value, if any.
        min: Option<f64>,
        /// True when `min` itself is not allowed.
        min_exclusive: bool,
        /// Highest value, if any (inclusive).
        max: Option<f64>,
        /// The default, if any.
        default: Option<f64>,
    },
    /// A whole number in `min..=max`.
    Integer {
        /// Lowest value.
        min: i64,
        /// Highest value.
        max: i64,
        /// The default, if any.
        default: Option<i64>,
    },
    /// On or off.
    Flag {
        /// The default.
        default: bool,
    },
    /// One of a fixed list of words.
    Choice {
        /// The allowed words, in display order.
        options: Vec<String>,
        /// The default, one of `options`.
        default: String,
    },
    /// A list of angles in degrees, typed as numbers separated by commas,
    /// semicolons or spaces. May be empty when `default` is.
    AngleList {
        /// The default text, possibly empty.
        default: String,
    },
    /// Ordered indexed-face rows: a finite A angle and optional plane offset
    /// per row. Stored as validated JSON text in the generic parameter map.
    IndexedFaces {
        /// Default row data, normally an empty array.
        default: String,
    },
    /// A length in millimetres, or the operation's tool's diameter, read at
    /// generation so it follows a change of tool (issue #854). Stored as a
    /// number or as the word [`TOOL_DIAMETER`]. `min` is inclusive.
    LengthOrTool {
        /// Lowest value, if any.
        min: Option<f64>,
        /// Highest value, if any (inclusive).
        max: Option<f64>,
        /// The default.
        default: LengthOrTool,
    },
}

/// The word a [`ParameterKind::LengthOrTool`] value is stored as when it is
/// the tool's diameter.
pub const TOOL_DIAMETER: &str = "tool_diameter";

/// A [`ParameterKind::LengthOrTool`] value.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LengthOrTool {
    /// The operation's tool's diameter, at generation.
    ToolDiameter,
    /// A length in millimetres.
    Millimetres(f64),
}

impl LengthOrTool {
    /// The value as an operation stores it.
    pub fn stored(self) -> ParameterValue {
        match self {
            Self::ToolDiameter => ParameterValue::Text(TOOL_DIAMETER.to_owned()),
            Self::Millimetres(v) => ParameterValue::Number(v),
        }
    }
}

/// One parameter of a strategy.
#[derive(Debug, Clone, PartialEq)]
pub struct ParameterSpec {
    /// The name stored in the operation (`stepover`).
    pub name: String,
    /// The label shown to the user (`Stepover`).
    pub label: String,
    /// What it does, in a sentence.
    pub description: String,
    /// Its kind, range and default.
    pub kind: ParameterKind,
}

/// Every parameter of a strategy, in display order.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ParameterSchema {
    /// The parameters.
    pub parameters: Vec<ParameterSpec>,
}

/// Values checked against a schema, with defaults filled in.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Parameters {
    values: BTreeMap<String, ParameterValue>,
    /// How freely a main pass may be interrupted for an extra one: not a
    /// value, but set by [`crate::strategy::generate`] when it makes an
    /// operation again.
    joins: Joins,
    /// Set by the strategy once it has interrupted one.
    interrupted: Interrupted,
}

/// A mark that a strategy has interrupted a main pass for an extra one. It
/// is shared by the copies of the [`Parameters`] a run is made with, so the
/// mark is there also where the strategy then refuses the operation
/// (decision record 0775; NFR-07). It says nothing about the values.
#[derive(Debug, Clone, Default)]
pub(crate) struct Interrupted(std::sync::Arc<std::sync::atomic::AtomicBool>);

impl Interrupted {
    /// Marks it.
    pub(crate) fn mark(&self) {
        self.0.store(true, std::sync::atomic::Ordering::Relaxed);
    }

    /// Whether it is marked.
    pub(crate) fn is_marked(&self) -> bool {
        self.0.load(std::sync::atomic::Ordering::Relaxed)
    }
}

impl PartialEq for Interrupted {
    fn eq(&self, _: &Self) -> bool {
        true
    }
}

/// Where a main pass may be interrupted for an extra one, for an operation
/// that asks for it (decision record 0775).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Joins {
    /// Wherever the links there and back seem clear.
    #[default]
    Anywhere,
    /// Only where the operation's own entry can also be made into every
    /// piece, should a link lift.
    WhereEntered,
    /// Nowhere.
    Nowhere,
}

impl ParameterSchema {
    /// The schema with the common parameters first, then `own`.
    pub fn with_common(own: Vec<ParameterSpec>) -> Self {
        let mut parameters = common_parameters();
        parameters.extend(own);
        Self { parameters }
    }

    /// The parameter called `name`.
    pub fn get(&self, name: &str) -> Option<&ParameterSpec> {
        self.parameters.iter().find(|p| p.name == name)
    }

    /// Checks `values` against the schema. Fails, naming the parameter, on an
    /// unknown name, a missing required value, a value of the wrong kind, a
    /// value out of range or a choice not in the list.
    pub fn resolve(&self, values: &BTreeMap<String, ParameterValue>) -> Result<Parameters> {
        if let Some(unknown) = values.keys().find(|k| self.get(k).is_none()) {
            return Err(PathError::parameter(
                unknown.clone(),
                "this strategy has no parameter of that name",
            ));
        }
        let mut out = BTreeMap::new();
        for spec in &self.parameters {
            let value = resolve_one(spec, values.get(&spec.name))?;
            out.insert(spec.name.clone(), value);
        }
        Ok(Parameters {
            values: out,
            joins: Joins::default(),
            interrupted: Interrupted::default(),
        })
    }
}

fn resolve_one(spec: &ParameterSpec, value: Option<&ParameterValue>) -> Result<ParameterValue> {
    let name = spec.name.as_str();
    let wrong = |expected: &str| PathError::parameter(name, format!("expected {expected}"));
    match &spec.kind {
        ParameterKind::Number {
            unit,
            min,
            min_exclusive,
            max,
            default,
        } => {
            let v = match value {
                None => default.ok_or_else(|| PathError::parameter(name, "a value is required"))?,
                Some(ParameterValue::Number(v)) => *v,
                // A whole number is written without a decimal point (decision 0008 item 6).
                #[allow(clippy::cast_precision_loss)]
                Some(ParameterValue::Integer(i)) => *i as f64,
                Some(_) => return Err(wrong("a number")),
            };
            if !v.is_finite() {
                return Err(PathError::parameter(
                    name,
                    "the value is not a finite number",
                ));
            }
            let unit = unit.symbol();
            if let Some(lo) = *min
                && (v < lo || (*min_exclusive && v <= lo))
            {
                let relation = if *min_exclusive {
                    "greater than"
                } else {
                    "at least"
                };
                return Err(PathError::parameter(
                    name,
                    format!("{v} {unit} must be {relation} {lo} {unit}"),
                ));
            }
            if let Some(hi) = *max
                && v > hi
            {
                return Err(PathError::parameter(
                    name,
                    format!("{v} {unit} must be at most {hi} {unit}"),
                ));
            }
            Ok(ParameterValue::Number(v))
        }
        ParameterKind::Integer { min, max, default } => {
            let v = match value {
                None => default.ok_or_else(|| PathError::parameter(name, "a value is required"))?,
                Some(ParameterValue::Integer(i)) => *i,
                Some(_) => return Err(wrong("a whole number")),
            };
            if v < *min || v > *max {
                return Err(PathError::parameter(
                    name,
                    format!("{v} must be from {min} to {max}"),
                ));
            }
            Ok(ParameterValue::Integer(v))
        }
        ParameterKind::Flag { default } => match value {
            None => Ok(ParameterValue::Flag(*default)),
            Some(ParameterValue::Flag(b)) => Ok(ParameterValue::Flag(*b)),
            Some(_) => Err(wrong("true or false")),
        },
        ParameterKind::AngleList { default } => {
            let v = match value {
                None => default.clone(),
                Some(ParameterValue::Text(t)) => t.clone(),
                Some(_) => return Err(wrong("a list of angles in degrees")),
            };
            parse_angles(&v).map_err(|reason| PathError::parameter(name, reason))?;
            Ok(ParameterValue::Text(v))
        }
        ParameterKind::IndexedFaces { default } => {
            let v = match value {
                None => default.clone(),
                Some(ParameterValue::Text(text)) => text.clone(),
                Some(_) => return Err(wrong("indexed angle and offset rows")),
            };
            crate::facing::selection::decode_rows(&v)?;
            Ok(ParameterValue::Text(v))
        }
        ParameterKind::LengthOrTool { min, max, default } => {
            let v = match value {
                // A default is checked as a value is (a number in range).
                None => match default {
                    LengthOrTool::ToolDiameter => {
                        return Ok(ParameterValue::Text(TOOL_DIAMETER.to_owned()));
                    }
                    LengthOrTool::Millimetres(v) => *v,
                },
                Some(ParameterValue::Text(t)) if t == TOOL_DIAMETER => {
                    return Ok(ParameterValue::Text(TOOL_DIAMETER.to_owned()));
                }
                Some(ParameterValue::Number(v)) => *v,
                #[allow(clippy::cast_precision_loss)]
                Some(ParameterValue::Integer(i)) => *i as f64,
                Some(_) => {
                    return Err(wrong(&format!(
                        "a length in mm or \"{TOOL_DIAMETER}\" (the tool's diameter)"
                    )));
                }
            };
            if !v.is_finite() {
                return Err(PathError::parameter(
                    name,
                    "the value is not a finite number",
                ));
            }
            if let Some(lo) = *min
                && v < lo
            {
                return Err(PathError::parameter(
                    name,
                    format!("{v} mm must be at least {lo} mm"),
                ));
            }
            if let Some(hi) = *max
                && v > hi
            {
                return Err(PathError::parameter(
                    name,
                    format!("{v} mm must be at most {hi} mm"),
                ));
            }
            Ok(ParameterValue::Number(v))
        }
        ParameterKind::Choice { options, default } => {
            let v = match value {
                None => default.clone(),
                Some(ParameterValue::Text(t)) => t.clone(),
                Some(_) => return Err(wrong(&format!("one of {}", options.join(", ")))),
            };
            if options.contains(&v) {
                Ok(ParameterValue::Text(v))
            } else {
                Err(PathError::parameter(
                    name,
                    format!("\"{v}\" is not one of {}", options.join(", ")),
                ))
            }
        }
    }
}

/// The most angles one list may hold.
pub const MAX_ANGLES: usize = 720;

/// Reads a list of angles in degrees: numbers separated by commas,
/// semicolons or spaces. Empty text is an empty list.
pub fn parse_angles(text: &str) -> std::result::Result<Vec<f64>, String> {
    let mut out = Vec::new();
    for word in text
        .split(|c: char| c == ',' || c == ';' || c.is_whitespace())
        .filter(|w| !w.is_empty())
    {
        let v = word
            .parse::<f64>()
            .ok()
            .filter(|v| v.is_finite())
            .ok_or_else(|| format!("'{word}' is not an angle in degrees"))?;
        out.push(v);
    }
    if out.len() > MAX_ANGLES {
        return Err(format!(
            "{} angles is more than the {MAX_ANGLES} allowed",
            out.len()
        ));
    }
    Ok(out)
}

impl Parameters {
    /// The same values for a new run, with main passes interrupted only as
    /// `joins` says and none interrupted yet.
    pub(crate) fn with_joins(&self, joins: Joins) -> Self {
        Self {
            joins,
            interrupted: Interrupted::default(),
            ..self.clone()
        }
    }

    /// Where a main pass may be interrupted.
    pub(crate) fn joins(&self) -> Joins {
        self.joins
    }

    /// The mark that a main pass has been interrupted.
    pub(crate) fn interrupted(&self) -> &Interrupted {
        &self.interrupted
    }

    /// The list of angles called `name`, in degrees.
    pub fn angles(&self, name: &str) -> Result<Vec<f64>> {
        parse_angles(self.text(name)?).map_err(|reason| PathError::parameter(name, reason))
    }

    /// The value called `name`.
    pub fn get(&self, name: &str) -> Option<&ParameterValue> {
        self.values.get(name)
    }

    /// The number called `name`.
    pub fn number(&self, name: &str) -> Result<f64> {
        match self.values.get(name) {
            Some(ParameterValue::Number(v)) => Ok(*v),
            _ => Err(PathError::parameter(name, "expected a number")),
        }
    }

    /// The length called `name`, in millimetres: its number, or
    /// `tool_diameter` where it is the tool's diameter
    /// ([`ParameterKind::LengthOrTool`]). A diameter that is not a finite
    /// number at least zero is refused by name.
    pub fn length_or_tool(&self, name: &str, tool_diameter: f64) -> Result<f64> {
        match self.values.get(name) {
            Some(ParameterValue::Number(v)) => Ok(*v),
            Some(ParameterValue::Text(t)) if t == TOOL_DIAMETER => {
                if tool_diameter.is_finite() && tool_diameter >= 0.0 {
                    Ok(tool_diameter)
                } else {
                    Err(PathError::parameter(
                        name,
                        "the tool has no diameter to take this value from",
                    ))
                }
            }
            _ => Err(PathError::parameter(
                name,
                format!("expected a length in mm or \"{TOOL_DIAMETER}\""),
            )),
        }
    }

    /// The whole number called `name`.
    pub fn integer(&self, name: &str) -> Result<i64> {
        match self.values.get(name) {
            Some(ParameterValue::Integer(v)) => Ok(*v),
            _ => Err(PathError::parameter(name, "expected a whole number")),
        }
    }

    /// The flag called `name`.
    pub fn flag(&self, name: &str) -> Result<bool> {
        match self.values.get(name) {
            Some(ParameterValue::Flag(v)) => Ok(*v),
            _ => Err(PathError::parameter(name, "expected true or false")),
        }
    }

    /// The text called `name`.
    pub fn text(&self, name: &str) -> Result<&str> {
        match self.values.get(name) {
            Some(ParameterValue::Text(v)) => Ok(v),
            _ => Err(PathError::parameter(name, "expected text")),
        }
    }

    /// Every value, in name order.
    pub fn iter(&self) -> impl Iterator<Item = (&str, &ParameterValue)> {
        self.values.iter().map(|(k, v)| (k.as_str(), v))
    }
}

/// Names of the common parameters.
pub mod names {
    /// Toolpath tolerance.
    pub const TOLERANCE: &str = "tolerance";
    /// Distance between passes.
    pub const STEPOVER: &str = "stepover";
    /// Material left on the surface.
    pub const STOCK_TO_LEAVE: &str = "stock_to_leave";
    /// Cutting feed at the contact point.
    pub const FEED: &str = "feed";
    /// Plunge feed.
    pub const PLUNGE_FEED: &str = "plunge_feed";
    /// Where links retract to.
    pub const RETRACT: &str = "retract";
    /// How far above the stock a rapid approach stops.
    pub const APPROACH_DISTANCE: &str = "approach_distance";
    /// The entry style (decision record 0026).
    pub const ENTRY: &str = "entry";
    /// Optional repeated descending ramp legs (decision 0242). Read and
    /// inactive since every ramp follows the toolpath (decision 0543 D1).
    pub const RAMP_BACK_AND_FORTH: &str = "ramp_back_and_forth";
    /// A single-point pass under a ramp is entered by a plunge instead of
    /// refusing the operation (decision 0543 D7).
    pub const ALLOW_SINGLE_POINT_PLUNGE: &str = "allow_single_point_plunge";
    /// A ring or spiral ramp that would need more than 10 turns at the ramp
    /// angle uses a steeper angle (decision 0543 section 4, point 3).
    pub const RAMP_STEEPER_NEAR_AXIS: &str = "ramp_steeper_near_axis";
    /// The steepest angle the steeper ramp near the axis may use, and a
    /// Limit tool load layer where the stock falls (decision record 0774).
    pub const RAMP_ANGLE_MAX: &str = "ramp_angle_max";
    /// Roughing rings round the rotary axis no wider than the face nub
    /// diameter are replaced by a plunge (decision 0543 section 4, point 3).
    pub const PLUNGE_FACE_NUBS: &str = "plunge_face_nubs";
    /// The widest nub plunged; zero means the tool's cutting diameter.
    pub const FACE_NUB_DIAMETER: &str = "face_nub_diameter";
    /// The largest depth per traverse of a back-and-forth ramp; zero means
    /// the tool's cutting radius, and more is held to it (decision
    /// 0695, Q9).
    pub const RAMP_DEPTH_PER_TRAVERSE: &str = "ramp_depth_per_traverse";
    /// Descent angle for ramp and helix entry.
    pub const RAMP_ANGLE: &str = "ramp_angle";
    /// The helix entry's circle, as a fraction of the tool diameter.
    pub const HELIX_DIAMETER: &str = "helix_diameter";
    /// The radius of a lead-in or lead-out arc; zero means the tool radius.
    pub const LEAD_RADIUS: &str = "lead_radius";
}

fn number(
    name: &str,
    label: &str,
    description: &str,
    unit: Unit,
    min: f64,
    min_exclusive: bool,
    default: Option<f64>,
) -> ParameterSpec {
    ParameterSpec {
        name: name.to_owned(),
        label: label.to_owned(),
        description: description.to_owned(),
        kind: ParameterKind::Number {
            unit,
            min: Some(min),
            min_exclusive,
            max: None,
            default,
        },
    }
}

/// The parameters every strategy has (OP-11 core). Feed, plunge feed and
/// stepover have no default here: the application fills them from the
/// tool's cutting data for the setup's material (TL-05) when the operation
/// does not set them.
pub fn common_parameters() -> Vec<ParameterSpec> {
    use names::*;
    vec![
        number(
            TOLERANCE,
            "Tolerance",
            "How far the toolpath may deviate from the ideal surface.",
            Unit::Millimetres,
            0.0,
            true,
            Some(Tolerance::DEFAULT.get().0),
        ),
        number(
            STEPOVER,
            "Stepover",
            "Distance between neighbouring passes, measured as the strategy states.",
            Unit::Millimetres,
            0.0,
            true,
            None,
        ),
        number(
            STOCK_TO_LEAVE,
            "Stock to leave",
            "Material left on the selected surfaces for a later operation.",
            Unit::Millimetres,
            0.0,
            false,
            Some(0.0),
        ),
        number(
            FEED,
            "Cutting feed",
            "Feed at the cutter contact point while cutting.",
            Unit::MillimetresPerMinute,
            0.0,
            true,
            None,
        ),
        number(
            PLUNGE_FEED,
            "Plunge feed",
            "Feed of the tool tip moving into the material.",
            Unit::MillimetresPerMinute,
            0.0,
            true,
            None,
        ),
        ParameterSpec {
            name: RETRACT.to_owned(),
            label: "Retract".to_owned(),
            description: "Links between passes retract to the safe cylinder, or to the safe Z."
                .to_owned(),
            kind: ParameterKind::Choice {
                options: vec!["clearance".to_owned(), "safe_z".to_owned()],
                default: "clearance".to_owned(),
            },
        },
        number(
            APPROACH_DISTANCE,
            "Approach distance",
            "A rapid approach stops this far above the stock; the rest is a plunge at the plunge feed.",
            Unit::Millimetres,
            0.0,
            false,
            Some(1.0),
        ),
        ParameterSpec {
            name: ENTRY.to_owned(),
            label: "Entry".to_owned(),
            description: "How the tool enters the cut. Plunge goes straight down: it takes the \
                          whole descent in one move on the tool's end, so its depth per traverse \
                          is the whole descent. Lead comes in from the side on a tangent arc, at \
                          the pass's depth. Ramp goes down at the Ramp angle back and forth over \
                          the pass's own path, each traverse no deeper than the Largest depth per \
                          traverse; round a whole ring it goes down round the ring. Helix goes \
                          down round a circle at the Ramp angle. On a ring or a spiral the lead \
                          arcs turn with the part, in the plane of the cut at the ring's X."
                .to_owned(),
            kind: ParameterKind::Choice {
                options: EntryStyle::ALL
                    .iter()
                    .map(|s| s.name().to_owned())
                    .collect(),
                default: EntryStyle::Plunge.name().to_owned(),
            },
        },
        ParameterSpec { name: RAMP_BACK_AND_FORTH.to_owned(), label: "Back-and-forth ramp (ramp entry only)".to_owned(), description: "No longer has an effect: every ramp now follows the pass's own toolpath, going back and forth over a line where it needs to. Kept so saved operations still open.".to_owned(), kind: ParameterKind::Flag { default: false } },
        ParameterSpec {
            name: ALLOW_SINGLE_POINT_PLUNGE.to_owned(),
            label: "Plunge where no ramp fits".to_owned(),
            description: "Some passes have no room for a ramp: a single point, a pass that starts with a stretch shorter than the shortest ramp (ten times the tolerance, never more than the tool radius), or a ring or spiral near the rotary axis whose ramp would take more than 10 turns even at the Maximum ramp angle. With this on, the tool plunges straight into such a pass instead of refusing the operation. A plunge takes the whole descent in one move on the tool's end, so its depth per traverse is that whole descent; a note names each such pass with its depth. A pass with room for a ramp is always ramped. The tool must be able to plunge (centre cutting).".to_owned(),
            kind: ParameterKind::Flag { default: false },
        },
        ParameterSpec {
            name: RAMP_STEEPER_NEAR_AXIS.to_owned(),
            label: "Steeper ramp near the axis".to_owned(),
            description: "Near the rotary axis a ramp round a ring, or back and forth over a spiral, needs many turns' length. With this on, a ring or spiral ramp that would need more than 10 turns at the Ramp angle uses a steeper angle, just enough to fit in 10 turns, never steeper than the Maximum ramp angle. A steeper angle takes more depth per millimetre of travel, and round a ring more depth per traverse: a heavier ramp in place of a plunge or a refusal. Lines are not affected. Check that the tool can enter at the steeper angle.".to_owned(),
            kind: ParameterKind::Flag { default: false },
        },
        ParameterSpec {
            name: RAMP_ANGLE_MAX.to_owned(),
            label: "Maximum ramp angle".to_owned(),
            description: "The steepest angle the steeper ramp near the axis may use, and so the most depth per millimetre of travel it may take there. Also the steepest a Limit tool load layer of a finishing operation may go down into uncut material where the stock falls, whatever the Entry. A value below the Ramp angle uses the Ramp angle.".to_owned(),
            kind: ParameterKind::Number {
                unit: Unit::Degrees,
                min: Some(0.0),
                min_exclusive: true,
                max: Some(45.0),
                default: Some(DEFAULT_RAMP_ANGLE_MAX),
            },
        },
        number(
            RAMP_DEPTH_PER_TRAVERSE,
            "Largest depth per traverse",
            "The deepest a ramp goes in one pass over the same place. A back-and-forth ramp \
             (over a line, a partial ring or a spiral) keeps its legs short enough, at the same \
             Ramp angle, and takes more of them instead. A whole ring whose one turn round \
             itself would go deeper is ramped back and forth over itself in the same way. 0 \
             uses the tool's cutting radius, and a larger value is held to it. A descent on the \
             rotary axis is not held to it. Above 0 it also holds the straight feed down to the \
             ramp's start, where the tool's edge may cut stock standing beside it: the ramp then \
             starts higher. At 0 that feed is not limited.",
            Unit::Millimetres,
            0.0,
            false,
            Some(0.0),
        ),
        ParameterSpec {
            name: PLUNGE_FACE_NUBS.to_owned(),
            label: "Plunge to remove face nubs".to_owned(),
            description: "Use this where the part comes to a point near the rotary axis (a pointed or tapering end, or a pin) with stock beyond it. There, roughing in rings narrows the stock round the axis to a nub no wider than the Face nub diameter, with nothing of the part inside it; with this on, the tool plunges at the axis while the part turns, to remove the nub, instead of ramping round ever smaller rings. It has no effect anywhere else. On a flat free end roughing makes no rings near the axis: face that end with a Facing operation in End mode before roughing. Only with Entry Ramp. The tool must be able to plunge (centre cutting), and it cuts with its full width.".to_owned(),
            kind: ParameterKind::Flag { default: false },
        },
        number(
            FACE_NUB_DIAMETER,
            "Face nub diameter",
            "The widest nub round the rotary axis that is plunged; 0 uses the tool's cutting \
             diameter, and a larger value is held to it.",
            Unit::Millimetres,
            0.0,
            false,
            Some(0.0),
        ),
        ParameterSpec {
            name: RAMP_ANGLE.to_owned(),
            label: "Ramp angle".to_owned(),
            description: "The slope of a ramp or helix entry to the horizontal, along the path the tool's tip really takes. It sets the depth taken per millimetre of travel: a steeper angle goes down sooner and gives a shorter ramp, while each traverse of a back-and-forth ramp stays no deeper than the Largest depth per traverse. Ramp and Helix use the same angle.".to_owned(),
            kind: ParameterKind::Number {
                unit: Unit::Degrees,
                min: Some(0.0),
                min_exclusive: true,
                max: Some(89.0),
                default: Some(DEFAULT_RAMP_ANGLE),
            },
        },
        number(
            HELIX_DIAMETER,
            "Helix diameter",
            "Diameter of the circle the tool centre follows in helix entry, as a fraction of the \
             tool diameter.",
            Unit::None,
            0.0,
            true,
            Some(DEFAULT_HELIX_DIAMETER),
        ),
        number(
            LEAD_RADIUS,
            "Lead radius",
            "Radius of the lead-in and lead-out arcs; 0 means the tool radius.",
            Unit::Millimetres,
            0.0,
            false,
            Some(0.0),
        ),
    ]
    .into_iter()
    // The lowest the tool tip may go, for every strategy (OP-30; decision
    // record 0772).
    .chain(crate::lowest_tip::specs())
    .collect()
}

/// The default ramp and helix descent angle, in degrees (decision record
/// 0026 item 6: a starting value, not verified on a machine).
pub const DEFAULT_RAMP_ANGLE: f64 = 3.0;

/// The default steepest angle of the steeper ramp near the axis, degrees
/// (decision 0543 section 4, point 3).
pub const DEFAULT_RAMP_ANGLE_MAX: f64 = 15.0;

/// The default helix circle, as a fraction of the tool diameter (decision
/// record 0026 item 6: a starting value, not verified on a machine).
pub const DEFAULT_HELIX_DIAMETER: f64 = 0.75;

/// How the tool enters the first cut point of a pass (OP-11; decision record
/// 0026).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryStyle {
    /// A rapid to the approach distance above the stock, then a straight
    /// plunge at the plunge feed.
    Plunge,
    /// Down beside the cut, then a quarter-circle arc tangent to the cut,
    /// with a matching arc out at the end of the pass.
    Lead,
    /// A straight descent at the ramp angle along the line of the cut.
    Ramp,
    /// A circle the tool centre follows downwards, leaving tangent to the
    /// cut.
    Helix,
}

impl EntryStyle {
    /// Every style, in the order the form offers them.
    pub const ALL: [Self; 4] = [Self::Plunge, Self::Lead, Self::Ramp, Self::Helix];

    /// The name an operation stores.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Plunge => "plunge",
            Self::Lead => "lead",
            Self::Ramp => "ramp",
            Self::Helix => "helix",
        }
    }

    fn parse(name: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|s| s.name() == name)
            .unwrap_or(Self::Plunge)
    }
}

/// The entry parameters, read from resolved values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EntryParameters {
    /// The style.
    pub style: EntryStyle,
    /// Descent angle of a ramp or helix.
    pub ramp_angle: Degrees,
    /// Enter a single-point pass under a ramp by a plunge instead of
    /// refusing (decision 0543 D7).
    pub allow_single_point_plunge: bool,
    /// A ring or spiral ramp that would need more than 10 turns uses a
    /// steeper angle, up to `ramp_angle_max` (decision 0543 section 4,
    /// point 3).
    pub steeper_near_axis: bool,
    /// The steepest angle of the steeper ramp near the axis.
    pub ramp_angle_max: Degrees,
    /// Roughing rings round the axis no wider than `face_nub_diameter` are
    /// replaced by a plunge (decision 0543 section 4, point 3).
    pub plunge_face_nubs: bool,
    /// The widest nub plunged; zero means the tool's cutting diameter.
    pub face_nub_diameter: Millimetres,
    /// The largest depth per traverse of a back-and-forth ramp; zero means
    /// the tool's cutting radius, and more is held to it (decision
    /// 0695, Q9).
    pub ramp_depth_per_traverse: Millimetres,
    /// The helix circle as a fraction of the tool diameter.
    pub helix_diameter: f64,
    /// Radius of the lead arcs, or zero for the tool radius.
    pub lead_radius: Millimetres,
}

impl EntryParameters {
    /// A straight plunge, the entry before decision record 0026.
    pub const PLUNGE: Self = Self {
        style: EntryStyle::Plunge,
        ramp_angle: Degrees(DEFAULT_RAMP_ANGLE),
        allow_single_point_plunge: false,
        steeper_near_axis: false,
        ramp_angle_max: Degrees(DEFAULT_RAMP_ANGLE_MAX),
        plunge_face_nubs: false,
        face_nub_diameter: Millimetres(0.0),
        ramp_depth_per_traverse: Millimetres(0.0),
        helix_diameter: DEFAULT_HELIX_DIAMETER,
        lead_radius: Millimetres(0.0),
    };

    /// Refuses a straight plunge for a tool that cannot cut straight down
    /// (OI-117; decision record 0033). The other styles are not refused here:
    /// their geometry is checked when the entry is built.
    pub fn check_tool(&self, can_plunge: bool) -> Result<()> {
        if self.style == EntryStyle::Plunge && !can_plunge {
            return Err(PathError::parameter(
                names::ENTRY,
                "this tool cannot cut straight down (it is not centre-cutting); choose ramp or \
                 helix entry, or state on the tool that it can plunge",
            ));
        }
        Ok(())
    }

    /// Reads the entry parameters from values resolved against a schema that
    /// includes the common parameters.
    pub fn read(p: &Parameters) -> Result<Self> {
        use names::*;
        Ok(Self {
            style: EntryStyle::parse(p.text(ENTRY)?),
            ramp_angle: Degrees(p.number(RAMP_ANGLE)?),
            allow_single_point_plunge: p.flag(ALLOW_SINGLE_POINT_PLUNGE)?,
            steeper_near_axis: p.flag(RAMP_STEEPER_NEAR_AXIS)?,
            ramp_angle_max: Degrees(p.number(RAMP_ANGLE_MAX)?),
            plunge_face_nubs: p.flag(PLUNGE_FACE_NUBS)?,
            face_nub_diameter: Millimetres(p.number(FACE_NUB_DIAMETER)?),
            ramp_depth_per_traverse: Millimetres(p.number(RAMP_DEPTH_PER_TRAVERSE)?),
            helix_diameter: p.number(HELIX_DIAMETER)?,
            lead_radius: Millimetres(p.number(LEAD_RADIUS)?),
        })
    }
}

/// Where links between passes go (OP-14).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Retract {
    /// The top of the safe cylinder: the height of its radius above the axis.
    Clearance,
    /// The safe Z.
    SafeZ,
}

/// The common parameters, read from resolved values.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CommonParameters {
    /// Toolpath tolerance.
    pub tolerance: Tolerance,
    /// Distance between passes.
    pub stepover: Millimetres,
    /// Material left on the surface.
    pub stock_to_leave: Millimetres,
    /// Cutting feed at the contact point.
    pub feed: FeedRate,
    /// Plunge feed.
    pub plunge_feed: FeedRate,
    /// Where links retract to.
    pub retract: Retract,
    /// How far above the stock a rapid approach stops.
    pub approach_distance: Millimetres,
}

impl CommonParameters {
    /// Reads the common parameters from values resolved against a schema
    /// that includes them.
    pub fn read(p: &Parameters) -> Result<Self> {
        use names::*;
        Ok(Self {
            tolerance: Tolerance::new(Millimetres(p.number(TOLERANCE)?))?,
            stepover: Millimetres(p.number(STEPOVER)?),
            stock_to_leave: Millimetres(p.number(STOCK_TO_LEAVE)?),
            feed: FeedRate(p.number(FEED)?),
            plunge_feed: FeedRate(p.number(PLUNGE_FEED)?),
            retract: match p.text(RETRACT)? {
                "safe_z" => Retract::SafeZ,
                _ => Retract::Clearance,
            },
            approach_distance: Millimetres(p.number(APPROACH_DISTANCE)?),
        })
    }
}

#[cfg(test)]
// The values are passed through unchanged, so they compare exactly.
#[allow(clippy::float_cmp)]
mod length_or_tool_tests {
    //! The length-or-Tool-diameter kind (issue #854; the owner's decision of
    //! 23 Nov 2026, relayed): a number in millimetres or the word
    //! `tool_diameter`, the operation's tool's diameter at generation.

    use super::*;

    fn schema(default: LengthOrTool) -> ParameterSchema {
        ParameterSchema {
            parameters: vec![ParameterSpec {
                name: "min_length".to_owned(),
                label: "Shortest cut".to_owned(),
                description: String::new(),
                kind: ParameterKind::LengthOrTool {
                    min: Some(0.0),
                    max: None,
                    default,
                },
            }],
        }
    }

    fn values(v: Option<ParameterValue>) -> BTreeMap<String, ParameterValue> {
        v.into_iter()
            .map(|v| ("min_length".to_owned(), v))
            .collect()
    }

    #[test]
    fn req_op_16_a_length_or_tool_value_resolves_to_a_number_or_the_tools_diameter() {
        let s = schema(LengthOrTool::Millimetres(0.0));
        let read = |v: Option<ParameterValue>| {
            s.resolve(&values(v))
                .and_then(|p| p.length_or_tool("min_length", 3.175))
        };
        // A number is itself; a whole number too.
        assert_eq!(read(Some(ParameterValue::Number(2.5))).unwrap(), 2.5);
        assert_eq!(read(Some(ParameterValue::Integer(4))).unwrap(), 4.0);
        // The word is the tool's diameter, whatever it is at generation.
        let word = Some(ParameterValue::Text(TOOL_DIAMETER.to_owned()));
        assert_eq!(read(word.clone()).unwrap(), 3.175);
        let p = s.resolve(&values(word)).unwrap();
        assert_eq!(p.length_or_tool("min_length", 6.0).unwrap(), 6.0);
        // A missing value takes the default, a number or the word.
        assert_eq!(read(None).unwrap(), 0.0);
        let by_tool = schema(LengthOrTool::ToolDiameter);
        let p = by_tool.resolve(&BTreeMap::new()).unwrap();
        assert_eq!(p.length_or_tool("min_length", 2.0).unwrap(), 2.0);
        assert_eq!(
            p.get("min_length"),
            Some(&ParameterValue::Text(TOOL_DIAMETER.to_owned()))
        );
    }

    #[test]
    fn req_nfr_07_a_length_or_tool_default_out_of_range_is_refused_by_name() {
        // CodeRabbit on #854: a default is checked as a value is.
        let s = schema(LengthOrTool::Millimetres(-1.0));
        let e = s.resolve(&BTreeMap::new()).expect_err("refused");
        assert!(e.to_string().contains("min_length"), "{e}");
        assert!(
            schema(LengthOrTool::ToolDiameter)
                .resolve(&BTreeMap::new())
                .is_ok()
        );
    }

    #[test]
    fn req_nfr_07_a_bad_length_or_tool_value_is_refused_by_name() {
        let s = schema(LengthOrTool::Millimetres(0.0));
        for bad in [
            ParameterValue::Number(-1.0),
            ParameterValue::Number(f64::NAN),
            ParameterValue::Text("diameter".to_owned()),
            ParameterValue::Flag(true),
        ] {
            let e = s
                .resolve(&values(Some(bad.clone())))
                .err()
                .unwrap_or_else(|| panic!("{bad:?} accepted"));
            assert!(e.to_string().contains("min_length"), "{bad:?}: {e}");
        }
        // A tool with no usable diameter is refused, not used.
        let p = s
            .resolve(&values(Some(ParameterValue::Text(
                TOOL_DIAMETER.to_owned(),
            ))))
            .unwrap();
        assert!(p.length_or_tool("min_length", f64::NAN).is_err());
        // Read as a plain number it is refused by name too.
        assert!(p.number("min_length").is_err());
    }
}
