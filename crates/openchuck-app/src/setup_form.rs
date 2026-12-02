// SPDX-License-Identifier: AGPL-3.0-or-later
//! The Stock, Part position, and Work offset and clearance sections of the
//! setup inspector as a view model (SET-03, SET-05, SET-06; UI-07; interface
//! specification section 11.3; decision record 0114 C15).
//!
//! Each section is a list of rows with their values as text, and a typed
//! value is checked here, in plain words (section 15), before it becomes an
//! edited setup. The front end stores the edited setup with one undoable
//! command (`Command::Replace`), so the project is unchanged when a value is
//! refused.

use openchuck_project::{Setup, StockSpec};
use openchuck_types::geometry::{Aabb, Point3};
use openchuck_types::position::WorkFrame;

use crate::setup::{Clearance, MachineProfile, Millimetres, PartExtent, Stock, WorkOffsetRegister};

/// The stock's shape, as the segmented control offers it (11.3). Imported
/// stock is a solid the user picks from the project's models (SET-04;
/// decision record 0748).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StockShape {
    /// A cylinder on the rotary axis.
    Cylinder,
    /// A box in the model frame.
    Box,
    /// The model's bounding box plus an offset.
    Bounds,
    /// A solid imported from a model of the project (SET-04).
    Imported,
}

impl StockShape {
    /// The shapes, in the order of the control.
    pub const ALL: [Self; 4] = [Self::Cylinder, Self::Box, Self::Bounds, Self::Imported];

    /// The shape's name on the control.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Cylinder => "Cylinder",
            Self::Box => "Box",
            Self::Bounds => "Bounds",
            Self::Imported => "Imported",
        }
    }

    /// The shape of `stock`; `None` where the setup has none.
    pub fn of(stock: Option<&StockSpec>) -> Option<Self> {
        match stock? {
            StockSpec::Imported { .. } => Some(Self::Imported),
            StockSpec::Shape(Stock::Cylinder { .. }) => Some(Self::Cylinder),
            StockSpec::Shape(Stock::Box { .. }) => Some(Self::Box),
            StockSpec::Shape(Stock::OffsetBoundingBox { .. }) => Some(Self::Bounds),
            // `Stock` and `StockSpec` are both non-exhaustive: a shape this
            // build does not know is shown as no shape, never as the wrong
            // one.
            _ => None,
        }
    }
}

/// A value of the setup a row edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum SetupField {
    /// A cylinder's diameter.
    Diameter,
    /// A cylinder's length along X.
    Length,
    /// Where a cylinder starts along X.
    StartX,
    /// A box's lowest X, Y or Z (0, 1 or 2).
    BoxMin(usize),
    /// A box's highest X, Y or Z.
    BoxMax(usize),
    /// The offset added to the model's bounding box.
    BoundsOffset,
    /// The project model an imported stock is read from (SET-04).
    StockModel,
    /// The stock material.
    Material,
    /// How far this setup moves the part along X (decision record 0201).
    PartOffset,
    /// Model X of the work zero.
    WorkZeroX,
    /// The safe cylinder's radius.
    SafeRadius,
    /// The safe Z above the axis.
    SafeZ,
    /// The setup's own minimum clearance radius (decision record 0495).
    MinClearance,
    /// The margin Clearance from stock adds to the stock's radius.
    StockMargin,
}

impl SetupField {
    /// The fields a "Show setting" link can name, with their keys.
    const KEYED: [(Self, &'static str); 11] = [
        (Self::Diameter, "stock_diameter"),
        (Self::Length, "stock_length"),
        (Self::StartX, "stock_start_x"),
        (Self::BoundsOffset, "bounds_offset"),
        (Self::Material, "material"),
        (Self::PartOffset, "part_offset"),
        (Self::WorkZeroX, "work_zero_x"),
        (Self::SafeRadius, "safe_radius"),
        (Self::SafeZ, "safe_z"),
        (Self::MinClearance, "min_clearance"),
        (Self::StockMargin, "stock_margin"),
    ];

    /// This field's key in a "Show setting" link (decision record 0536
    /// section 4), or `None` for a box corner, which no message names.
    pub fn key(self) -> Option<&'static str> {
        Self::KEYED
            .iter()
            .find(|(field, _)| *field == self)
            .map(|(_, key)| *key)
    }

    /// The field a "Show setting" key names.
    pub fn from_key(key: &str) -> Option<Self> {
        Self::KEYED
            .iter()
            .find(|(_, k)| *k == key)
            .map(|(field, _)| *field)
    }
}

/// One row of a setup section.
#[derive(Debug, Clone, PartialEq)]
pub struct SetupRow {
    /// The value it edits.
    pub field: SetupField,
    /// The label.
    pub label: &'static str,
    /// What it is, for the label's tooltip.
    pub description: &'static str,
    /// The unit inside the field; empty for text.
    pub unit: &'static str,
    /// The value's text; empty when the setup does not set it.
    pub value: String,
    /// What applies while it is empty, with its source.
    pub hint: Option<String>,
    /// The allowed range in words.
    pub range: Option<&'static str>,
}

/// What a value taken from the machine is called wherever the interface shows
/// where it comes from (issue 189): one wording, so the same words appear in
/// the hint, the tooltips and the messages.
pub const MACHINE_SETTING: &str = "Machine setting";

fn mm(v: f64) -> String {
    format!("{v:.3}")
}

fn row(
    field: SetupField,
    label: &'static str,
    description: &'static str,
    value: Option<f64>,
    range: Option<&'static str>,
) -> SetupRow {
    SetupRow {
        field,
        label,
        description,
        unit: "mm",
        value: value.map(mm).unwrap_or_default(),
        hint: None,
        range,
    }
}

const AXES: [&str; 3] = ["X", "Y", "Z"];
const BOX_MIN: [&str; 3] = ["X from", "Y from", "Z from"];
const BOX_MAX: [&str; 3] = ["X to", "Y to", "Z to"];

fn component(p: Point3, axis: usize) -> f64 {
    match axis {
        0 => p.x,
        1 => p.y,
        _ => p.z,
    }
}

fn set_component(p: &mut Point3, axis: usize, v: f64) {
    match axis {
        0 => p.x = v,
        1 => p.y = v,
        _ => p.z = v,
    }
}

/// The value of a box's `axis` component as its field shows it: from the work
/// zero along X (decision 0699), as it is stored along Y and Z.
fn shown(frame: WorkFrame, p: Point3, axis: usize) -> f64 {
    let v = component(p, axis);
    if axis == 0 { frame.to_work(v) } else { v }
}

/// The stored value of a box's `axis` component typed as `v`: the inverse of
/// [`shown`].
fn stored(frame: WorkFrame, v: f64, axis: usize) -> f64 {
    if axis == 0 { frame.to_setup(v) } else { v }
}

/// The rows of the Stock section for the setup's stock, then the material.
pub fn stock_rows(models: &[openchuck_project::ModelRef], setup: &Setup) -> Vec<SetupRow> {
    // Start X and the box's X pair are shown from the setup's work zero
    // (decision 0699); they are stored from the rotary reference point.
    let frame = WorkFrame::of_setup(&setup.frame);
    let mut rows = Vec::new();
    match setup.stock.as_ref().and_then(StockSpec::as_shape) {
        Some(Stock::Cylinder {
            diameter,
            length,
            x_start,
        }) => {
            rows.push(row(
                SetupField::Diameter,
                "Diameter",
                "The stock's diameter.",
                Some(diameter.0),
                Some("above 0 mm"),
            ));
            rows.push(row(
                SetupField::Length,
                "Length",
                "The stock's length along the rotary axis.",
                Some(length.0),
                Some("above 0 mm"),
            ));
            rows.push(row(
                SetupField::StartX,
                "Start X",
                "Where the stock starts along the rotary axis, measured from the work zero (Zero \
                 at X). It moves the stock with its held regions, and the tabs placed from them; \
                 tabs placed by hand stay where they are on the part. It does not move the part \
                 or the work zero.",
                Some(frame.to_work(x_start.0)),
                None,
            ));
        }
        Some(Stock::Box { bounds }) => {
            for (axis, (from, to)) in BOX_MIN.into_iter().zip(BOX_MAX).enumerate() {
                rows.push(row(
                    SetupField::BoxMin(axis),
                    from,
                    "The box's lowest coordinate along this model axis.",
                    Some(shown(frame, bounds.min, axis)),
                    None,
                ));
                rows.push(row(
                    SetupField::BoxMax(axis),
                    to,
                    "The box's highest coordinate along this model axis.",
                    Some(shown(frame, bounds.max, axis)),
                    None,
                ));
            }
        }
        Some(Stock::OffsetBoundingBox { offset }) => rows.push(row(
            SetupField::BoundsOffset,
            "Offset",
            "Added to the model's bounding box on every side.",
            Some(offset.0),
            Some("at least 0 mm"),
        )),
        _ => {}
    }
    if let Some(id) = setup.stock.as_ref().and_then(StockSpec::model) {
        let named = models
            .iter()
            .find(|m| m.id == id)
            .map(openchuck_project::ModelRef::label);
        rows.push(SetupRow {
            field: SetupField::StockModel,
            label: "Solid",
            description: "The model this stock is read from: the blank as it really is, with \
                          its own units and placement. Pick one of the project's models.",
            unit: "",
            value: named.unwrap_or_else(|| "a model the project no longer holds".to_owned()),
            hint: Some("Choose a model".to_owned()),
            range: None,
        });
    }
    rows.push(SetupRow {
        field: SetupField::Material,
        label: "Material",
        description: "The stock material, such as Softwood. It chooses the tools' cutting data, matched by name ignoring capital letters and extra spaces. Pick one the tools already know, or type a new one.",
        unit: "",
        value: setup.material.clone().unwrap_or_default(),
        hint: Some("Not set".to_owned()),
        range: None,
    });
    rows
}

/// What the Model step's placement does, shown with the placement steps so
/// the two ways of moving a part are told apart (decision record 0201).
pub const PLACEMENT_EXPLAINED: &str = "The placement puts the model on the rotary axis and is \
     shared by every setup. To move the part along the axis in one setup only, use that \
     setup's Offset along X (Setup step, Part position).";

/// What the setup's offset along X does (decision record 0201).
pub const PART_OFFSET_EXPLAINED: &str = "Moves the part along the rotary axis in this setup \
     only, from where the Model step's placement puts it. The stock and the held regions stay \
     where they are. The automatic tabs move with the part; tabs you placed by hand and the \
     work zero stay where they are, so the toolpaths and the G-code move with the part. Use it \
     to choose where the part sits in the stock. To move the part in every \
     setup, change the placement in the Model step instead. To move the stock, change its Start \
     X (X from and X to for a box).";

/// What the setup's offset along X does when the stock is a bounding box,
/// which follows the placed part (issue #850; decision record 0201).
pub const PART_OFFSET_EXPLAINED_BOUNDS: &str = "Moves the part along the rotary axis in this \
     setup only, from where the Model step's placement puts it. A bounding-box stock follows \
     the part, so it moves with it; the held regions and the automatic tabs move with it; tabs \
     you placed by hand and the work zero stay where they are, so the toolpaths and the G-code \
     move with the part. To move the part in every setup, change the placement in the Model \
     step instead.";

/// What the read-only position row shows (decision record 0201).
pub const POSITION_EXPLAINED: &str = "Where the part is along the rotary axis in this setup: \
     the Model step's placement plus this setup's Offset along X, measured from the work \
     zero (Zero at X). Read only.";

/// The row of the Part position section (SET-05): how far this setup moves
/// the part along X.
pub fn part_position_rows(setup: &Setup) -> Vec<SetupRow> {
    vec![row(
        SetupField::PartOffset,
        "Offset along X",
        if crate::setup::stock_follows_part(setup.stock.as_ref().and_then(StockSpec::as_shape)) {
            PART_OFFSET_EXPLAINED_BOUNDS
        } else {
            PART_OFFSET_EXPLAINED
        },
        Some(setup.frame.part_offset.0),
        None,
    )]
}

/// The read-only position of the part in the setup (decision record 0201):
/// its X range as the setup places it, `extent`, or `None` while it is not
/// known.
pub fn position_on_axis(setup: &Setup, extent: Option<&PartExtent>) -> String {
    match extent {
        None => "The part is being read\u{2026}".to_owned(),
        // From the work zero (decision 0699).
        Some(e) => format!(
            "{} mm",
            WorkFrame::of_setup(&setup.frame).x_span(e.bounds.min.x, e.bounds.max.x)
        ),
    }
}

/// Where the position comes from, for the line under it: the placement's X
/// range and the setup's offset (decision record 0201).
pub fn position_breakdown(setup: &Setup, extent: Option<&PartExtent>) -> String {
    let offset = setup.frame.part_offset.0;
    match extent {
        None => format!("Placement + offset {} mm", mm(offset)),
        // The placement is before any setup moves the part: a model position.
        Some(e) => format!(
            "Placement {} to {} + offset {} mm",
            openchuck_types::position::model_x(e.bounds.min.x - offset),
            openchuck_types::position::model_x(e.bounds.max.x - offset)
                .trim_start_matches("model X "),
            mm(offset)
        ),
    }
}

/// The rows of the Work offset and clearance section (SET-05, SET-06): the
/// work zero along X, the safe radius and the safe Z. A clearance the setup
/// does not set is the Machine setting, given as the hint (issue 189).
pub fn clearance_rows(setup: &Setup, machine: Option<&MachineProfile>) -> Vec<SetupRow> {
    let own = setup.clearance;
    let from_machine = machine.map(|m| m.clearance);
    let hint = |v: Option<f64>| v.map(|v| format!("{} \u{b7} {MACHINE_SETTING}", mm(v)));
    let mut rows = vec![
        row(
            SetupField::WorkZeroX,
            "Zero at X",
            "Where the work zero (the program's X0) lies on the rotary axis, measured from the \
             machine's rotary reference point (X 0: the headstock face on the Makera Z1). It \
             moves only the program's X0: the stock, the held regions and the tabs stay where \
             they are, and so does the zero when the part is moved with Offset along X. The X \
             values of the stock, the held regions and the tabs are measured from this zero, so \
             the numbers shown for them change by the same amount.",
            Some(setup.frame.work_offset.x.0),
            None,
        ),
        SetupRow {
            hint: hint(from_machine.map(|c| c.radius.0)),
            ..row(
                SetupField::SafeRadius,
                "Safe radius",
                "The radius of the safe cylinder about the rotary axis that links keep \
                 outside. Empty uses the Machine setting.",
                own.map(|c| c.radius.0),
                Some("above 0 mm"),
            )
        },
        SetupRow {
            hint: hint(from_machine.map(|c| c.safe_z.0)),
            ..row(
                SetupField::SafeZ,
                "Safe Z",
                "The safe height above the rotary axis. Empty uses the Machine setting.",
                own.map(|c| c.safe_z.0),
                Some("at least the safe radius"),
            )
        },
    ];
    rows.push(SetupRow {
        hint: hint(machine.and_then(|m| m.min_clearance_radius).map(|r| r.0)),
        ..row(
            SetupField::MinClearance,
            "Minimum clearance",
            "The smallest safe radius that clears the chuck, the jaws, the headstock and the \
             tailstock used for this setup. A safe radius inside it is warned about. Empty uses \
             the Machine setting.",
            setup.clearance_rules.min_radius.map(|r| r.0),
            Some("above 0 mm"),
        )
    });
    if let Some(margin) = setup.clearance_rules.from_stock {
        rows.push(row(
            SetupField::StockMargin,
            "Margin over stock",
            "Clearance from stock grows the safe radius to the stock's radius plus this margin, \
             and to the minimum clearance, and lifts the safe Z to at least that radius. It \
             never lowers the clearance.",
            Some(margin.0),
            Some("0 mm or more"),
        ));
    }
    rows
}

/// Whether Clearance from stock is on (decision record 0495).
pub fn clearance_from_stock(setup: &Setup) -> bool {
    setup.clearance_rules.from_stock.is_some()
}

/// `setup` with Clearance from stock switched on, with the default margin
/// of 5 mm, or off (decision record 0495).
pub fn with_clearance_from_stock(setup: &Setup, on: bool) -> Setup {
    let mut edited = setup.clone();
    edited.clearance_rules.from_stock = on.then_some(crate::setup::DEFAULT_STOCK_MARGIN);
    edited
}

/// The line under the clearance rows: the safe radius and safe Z the
/// setup's toolpaths, links and program use, and why, when Clearance from
/// stock changes them (decision record 0495). `None` without a machine.
pub fn clearance_in_use(
    setup: &Setup,
    machine: Option<&MachineProfile>,
    stock: Option<&Stock>,
    part: Option<&PartExtent>,
) -> Option<String> {
    let machine = machine?;
    let effective =
        crate::setup::effective_clearance(machine, setup, stock, part.map(|p| &p.bounds));
    let c = effective.clearance;
    let mut line = format!(
        "In use: safe radius {} mm, safe Z {} mm",
        mm(c.radius.0),
        mm(c.safe_z.0)
    );
    if effective.from_stock {
        line.push_str(" (Clearance from stock)");
    }
    Some(line)
}

/// The work offset registers' names, in order, and the setup's.
pub fn registers(setup: &Setup) -> (Vec<&'static str>, usize) {
    let names = WorkOffsetRegister::ALL.iter().map(|r| r.name()).collect();
    let current = WorkOffsetRegister::ALL
        .iter()
        .position(|r| *r == setup.frame.work_offset.register)
        .unwrap_or(0);
    (names, current)
}

/// `setup` with the work offset register at `index` of
/// [`WorkOffsetRegister::ALL`].
pub fn with_register(setup: &Setup, index: usize) -> Setup {
    let mut edited = setup.clone();
    if let Some(r) = WorkOffsetRegister::ALL.get(index) {
        edited.frame.work_offset.register = *r;
    }
    edited
}

/// The stock of `shape`, made from `current` where it can be: a cylinder
/// keeps the length and start of a box and takes its larger side as the
/// diameter, a box keeps the cylinder's length and start and is as wide as
/// its diameter, and without either the stock is sized from `part` with 1 mm
/// to spare (or 20 by 30 mm with no part).
pub fn stock_of_shape(
    current: Option<&StockSpec>,
    shape: StockShape,
    part: Option<&PartExtent>,
    model: Option<openchuck_project::id::ModelId>,
) -> Option<StockSpec> {
    let (diameter, length, x_start) = match current.and_then(StockSpec::as_shape) {
        Some(Stock::Cylinder {
            diameter,
            length,
            x_start,
        }) => (diameter.0, length.0, x_start.0),
        Some(Stock::Box { bounds }) => (
            (bounds.max.y - bounds.min.y).max(bounds.max.z - bounds.min.z),
            bounds.max.x - bounds.min.x,
            bounds.min.x,
        ),
        _ => match part {
            Some(p) => (
                2.0 * p.radius.0 + 2.0,
                p.bounds.max.x - p.bounds.min.x + 2.0,
                p.bounds.min.x - 1.0,
            ),
            None => (20.0, 30.0, -15.0),
        },
    };
    let shaped = |stock| Some(StockSpec::shape(stock));
    match shape {
        StockShape::Cylinder => shaped(Stock::Cylinder {
            diameter: Millimetres(diameter),
            length: Millimetres(length),
            x_start: Millimetres(x_start),
        }),
        StockShape::Box => {
            let r = diameter / 2.0;
            shaped(Stock::Box {
                bounds: Aabb {
                    min: Point3::new(x_start, -r, -r),
                    max: Point3::new(x_start + length, r, r),
                },
            })
        }
        StockShape::Bounds => shaped(Stock::OffsetBoundingBox {
            offset: Millimetres(1.0),
        }),
        // An imported solid needs a model to read: the caller offers the
        // ones the project holds. Without one there is nothing to make, and
        // the setup keeps the stock it had.
        StockShape::Imported => model
            .map(StockSpec::imported)
            .or_else(|| current.filter(|c| c.model().is_some()).cloned()),
    }
}

/// `setup` with its stock of `shape` (one undoable command for the caller).
pub fn with_stock_shape(
    setup: &Setup,
    shape: StockShape,
    part: Option<&PartExtent>,
    model: Option<openchuck_project::id::ModelId>,
) -> Setup {
    let mut edited = setup.clone();
    if let Some(stock) = stock_of_shape(setup.stock.as_ref(), shape, part, model) {
        edited.stock = Some(stock);
    }
    edited
}

fn number(text: &str) -> Result<f64, String> {
    text.parse::<f64>()
        .ok()
        .filter(|v| v.is_finite())
        .ok_or_else(|| "Not a number.".to_owned())
}

fn positive(v: f64) -> Result<f64, String> {
    if v > 0.0 {
        Ok(v)
    } else {
        Err("Must be more than 0 mm.".to_owned())
    }
}

/// `setup` with `field` set from the typed `text`, or the reason it is
/// refused, in plain words (section 15). Empty text clears a value that may
/// be empty (the material, the setup's own clearance).
pub fn apply(
    setup: &Setup,
    machine: Option<&MachineProfile>,
    field: SetupField,
    text: &str,
) -> Result<Setup, String> {
    let text = text.trim();
    let mut edited = setup.clone();
    match field {
        SetupField::Material => {
            edited.material = (!text.is_empty()).then(|| text.to_owned());
            return Ok(edited);
        }
        SetupField::SafeRadius | SetupField::SafeZ if text.is_empty() => {
            edited.clearance = None;
            return Ok(edited);
        }
        SetupField::MinClearance if text.is_empty() => {
            edited.clearance_rules.min_radius = None;
            return Ok(edited);
        }
        _ if text.is_empty() => return Err("Needs a value.".to_owned()),
        _ => {}
    }
    let v = number(text)?;
    let frame = WorkFrame::of_setup(&setup.frame);
    // Only a shape has numbers to edit: an imported solid is the model it
    // names, and is changed by choosing another (SET-04).
    let shape = edited.stock.as_mut().and_then(|spec| match spec {
        StockSpec::Shape(stock) => Some(stock),
        _ => None,
    });
    match (field, shape) {
        (
            SetupField::Diameter,
            Some(Stock::Cylinder {
                diameter: target, ..
            }),
        )
        | (SetupField::Length, Some(Stock::Cylinder { length: target, .. })) => {
            *target = Millimetres(positive(v)?);
        }
        // A typed X is from the work zero; it is stored from the rotary
        // reference point (decision 0699).
        (SetupField::StartX, Some(Stock::Cylinder { x_start, .. })) => {
            *x_start = Millimetres(frame.to_setup(v));
        }
        (SetupField::BoxMin(axis), Some(Stock::Box { bounds })) => {
            let max = shown(frame, bounds.max, axis);
            if v >= max {
                return Err(format!(
                    "Must be less than {} to ({} mm).",
                    AXES.get(axis).copied().unwrap_or("X"),
                    mm(max)
                ));
            }
            set_component(&mut bounds.min, axis, stored(frame, v, axis));
        }
        (SetupField::BoxMax(axis), Some(Stock::Box { bounds })) => {
            let min = shown(frame, bounds.min, axis);
            if v <= min {
                return Err(format!(
                    "Must be more than {} from ({} mm).",
                    AXES.get(axis).copied().unwrap_or("X"),
                    mm(min)
                ));
            }
            set_component(&mut bounds.max, axis, stored(frame, v, axis));
        }
        (SetupField::BoundsOffset, Some(Stock::OffsetBoundingBox { offset })) => {
            if v < 0.0 {
                return Err("Must be 0 mm or more.".to_owned());
            }
            *offset = Millimetres(v);
        }
        (SetupField::MinClearance, _) => {
            edited.clearance_rules.min_radius = Some(Millimetres(positive(v)?));
        }
        (SetupField::StockMargin, _) => {
            if !v.is_finite() || v < 0.0 {
                return Err("Must be 0 mm or more.".to_owned());
            }
            edited.clearance_rules.from_stock = Some(Millimetres(v));
        }
        (SetupField::PartOffset, _) => edited.frame.part_offset = Millimetres(v),
        (SetupField::WorkZeroX, _) => edited.frame.work_offset.x = Millimetres(v),
        (SetupField::SafeRadius | SetupField::SafeZ, _) => {
            let base = setup
                .clearance
                .or_else(|| machine.map(|m| m.clearance))
                .unwrap_or(Clearance {
                    radius: Millimetres(v),
                    safe_z: Millimetres(v),
                });
            let mut c = base;
            if field == SetupField::SafeRadius {
                c.radius = Millimetres(positive(v)?);
                if c.radius.0 > c.safe_z.0 {
                    return Err(format!(
                        "Must not be above the safe Z ({} mm).",
                        mm(c.safe_z.0)
                    ));
                }
            } else {
                c.safe_z = Millimetres(positive(v)?);
                if c.safe_z.0 < c.radius.0 {
                    return Err(format!(
                        "Must not be below the safe radius ({} mm).",
                        mm(c.radius.0)
                    ));
                }
            }
            edited.clearance = Some(c);
        }
        _ => return Err("The stock changed; choose the value again.".to_owned()),
    }
    Ok(edited)
}

/// Why `edited`, the setup with a typed value in it, was refused, in the
/// one form (decision record 0536 section 3), for the field labelled `label`
/// ("Start X"). A tab or held region that would no longer fit is named, with
/// both ways out: change the value, or change the tab or held region and
/// Apply (issue #870). Any other refusal is said in the setup's words, never
/// with its ID or a field path.
pub fn refusal(edited: &Setup, label: &str, error: &openchuck_project::ProjectError) -> String {
    use crate::lead_in::{Context, in_form, topic};
    let context = Context::setup(edited.name.clone());
    let (path, reason) = match error {
        openchuck_project::ProjectError::Invalid(openchuck_types::Error::InvalidValue {
            field,
            reason,
        }) => (field.as_str(), reason.clone()),
        other => ("", other.to_string()),
    };
    let held = path.split_once(".workholding.").map(|(_, rest)| rest);
    let text = match held {
        Some(rest) if rest.starts_with("tabs[") => {
            let number = rest
                .trim_start_matches("tabs[")
                .split(']')
                .next()
                .and_then(|n| n.parse::<usize>().ok())
                .map_or(1, |n| n + 1);
            let item = format!("tab {number}");
            let what = reason.strip_prefix("the tab").map_or_else(
                || format!("{item}: {reason}"),
                |rest| format!("{item}{rest}"),
            );
            Some((
                topic::WORKHOLDING,
                format!(
                    "{what}. Change {label}, or move or remove {item} under Workholding and tabs \
                     and press Apply"
                ),
            ))
        }
        Some(rest) => {
            let item = if rest.starts_with("start") {
                "the held region at the start"
            } else {
                "the held region at the end"
            };
            Some((
                topic::WORKHOLDING,
                format!(
                    "{item} does not fit: {reason}. Change {label}, or change {item} under \
                     Workholding and tabs and press Apply"
                ),
            ))
        }
        None => None,
    };
    let (topic, text) = text.unwrap_or((topic::SETUP, format!("{label}: {reason}")));
    format!("{} Not applied.", in_form(topic, &context, &text))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use openchuck_project::id::SetupId;

    use super::*;

    /// The setup's stock where it is a shape.
    fn shape(setup: &Setup) -> Option<&Stock> {
        setup.stock.as_ref().and_then(StockSpec::as_shape)
    }

    fn setup() -> Setup {
        let mut s = Setup::new(SetupId::new(), "Setup 1");
        s.stock = Some(StockSpec::shape(Stock::Cylinder {
            diameter: Millimetres(26.0),
            length: Millimetres(32.0),
            x_start: Millimetres(-16.0),
        }));
        s
    }

    #[test]
    fn req_set_03_the_stock_rows_follow_its_shape_and_a_shape_change_keeps_its_size() {
        let s = setup();
        let rows = stock_rows(&[], &s);
        let labels: Vec<&str> = rows.iter().map(|r| r.label).collect();
        assert_eq!(labels, ["Diameter", "Length", "Start X", "Material"]);
        assert_eq!(rows[0].value, "26.000");
        let boxed = with_stock_shape(&s, StockShape::Box, None, None);
        assert_eq!(StockShape::of(boxed.stock.as_ref()), Some(StockShape::Box));
        assert_eq!(stock_rows(&[], &boxed).len(), 7);
        let back = with_stock_shape(&boxed, StockShape::Cylinder, None, None);
        assert_eq!(back.stock, s.stock);
        let bounds = with_stock_shape(&s, StockShape::Bounds, None, None);
        assert_eq!(stock_rows(&[], &bounds)[0].label, "Offset");
    }

    /// The two ways of moving a part are told apart in plain words, and the
    /// combined position is shown read-only (SET-05; issue #175, decision
    /// record 0201).
    #[test]
    fn req_set_05_the_offset_and_the_placement_are_told_apart_and_combined() {
        let mut s = setup();
        s.frame.part_offset = Millimetres(12.5);
        let rows = part_position_rows(&s);
        assert_eq!(rows[0].label, "Offset along X");
        assert_eq!(rows[0].value, "12.500");
        assert!(rows[0].description.contains("in this setup only"));
        assert!(rows[0].description.contains("Model step"));
        assert!(PLACEMENT_EXPLAINED.contains("shared by every setup"));
        assert!(PLACEMENT_EXPLAINED.contains("Offset along X"));
        let extent = PartExtent {
            bounds: Aabb {
                min: Point3::new(12.5, -5.0, -5.0),
                max: Point3::new(42.5, 5.0, 5.0),
            },
            radius: Millimetres(5.0),
        };
        assert_eq!(position_on_axis(&s, Some(&extent)), "X 12.500 to 42.500 mm");
        assert_eq!(
            position_breakdown(&s, Some(&extent)),
            "Placement model X 0.000 to 30.000 + offset 12.500 mm"
        );
        assert_eq!(position_on_axis(&s, None), "The part is being read\u{2026}");
        assert_eq!(position_breakdown(&s, None), "Placement + offset 12.500 mm");
        // From the work zero (decision 0699): a zero of 10 reads the range
        // 10 mm lower; the placement is a model position and says so.
        s.frame.work_offset.x = Millimetres(10.0);
        assert_eq!(position_on_axis(&s, Some(&extent)), "X 2.500 to 32.500 mm");
    }

    /// Decision 0699, WF-2b (question 2): the X fields of the stock are shown
    /// and typed from the setup's work zero and stored from the rotary
    /// reference point. A typed value comes back as typed; the validation says
    /// work X; changing Zero at X moves no stored value, only the numbers
    /// shown.
    #[test]
    fn req_ui_12_req_set_03_start_x_and_the_box_x_are_shown_and_typed_from_the_work_zero() {
        let mut s = setup();
        s.frame.work_offset.x = Millimetres(10.0);
        // Stored -16, shown from the work zero.
        assert_eq!(stock_rows(&[], &s)[2].value, "-26.000");
        let edited = apply(&s, None, SetupField::StartX, "-20").unwrap();
        let Some(Stock::Cylinder { x_start, .. }) = shape(&edited) else {
            panic!("a cylinder");
        };
        assert!((x_start.0 - -10.0).abs() < 1e-9, "stored {x_start:?}");
        assert_eq!(stock_rows(&[], &edited)[2].value, "-20.000");
        // A box: X from and X to are work X; Y and Z are not along the axis.
        let boxed = with_stock_shape(&s, StockShape::Box, None, None);
        let rows = stock_rows(&[], &boxed);
        assert_eq!(
            (rows[0].label, rows[0].value.as_str()),
            ("X from", "-26.000")
        );
        assert_eq!((rows[1].label, rows[1].value.as_str()), ("X to", "6.000"));
        assert_eq!(rows[2].value, rows[2].value.trim(), "Y is untouched");
        let moved = apply(&boxed, None, SetupField::BoxMin(0), "-30").unwrap();
        let Some(Stock::Box { bounds }) = shape(&moved) else {
            panic!("a box");
        };
        assert!((bounds.min.x - -20.0).abs() < 1e-9, "{bounds:?}");
        assert_eq!(
            apply(&boxed, None, SetupField::BoxMin(0), "7").unwrap_err(),
            "Must be less than X to (6.000 mm)."
        );
        assert_eq!(
            apply(&boxed, None, SetupField::BoxMax(0), "-27").unwrap_err(),
            "Must be more than X from (-26.000 mm)."
        );
        // Changing Zero at X moves nothing that is stored.
        let zeroed = apply(&s, None, SetupField::WorkZeroX, "25").unwrap();
        assert_eq!(zeroed.stock, s.stock);
        assert_eq!(stock_rows(&[], &zeroed)[2].value, "-41.000");
        // A zero of 0 reads as it always did.
        let plain = setup();
        assert_eq!(stock_rows(&[], &plain)[2].value, "-16.000");
        let typed = apply(&plain, None, SetupField::StartX, "-12").unwrap();
        assert_eq!(
            typed.stock,
            apply(&plain, None, SetupField::StartX, "-12")
                .unwrap()
                .stock
        );
        assert!(
            matches!(shape(&typed), Some(Stock::Cylinder { x_start, .. }) if (x_start.0 - -12.0).abs() < 1e-9)
        );
    }

    #[test]
    fn req_set_03_req_ui_07_a_typed_value_is_checked_in_plain_words() {
        let s = setup();
        let edited = apply(&s, None, SetupField::Diameter, "30").unwrap();
        assert_eq!(stock_rows(&[], &edited)[0].value, "30.000");
        assert_eq!(
            apply(&s, None, SetupField::Diameter, "0").unwrap_err(),
            "Must be more than 0 mm."
        );
        assert_eq!(
            apply(&s, None, SetupField::Length, "abc").unwrap_err(),
            "Not a number."
        );
        assert_eq!(
            apply(&s, None, SetupField::Length, "").unwrap_err(),
            "Needs a value."
        );
        let boxed = with_stock_shape(&s, StockShape::Box, None, None);
        assert_eq!(
            apply(&boxed, None, SetupField::BoxMin(0), "50").unwrap_err(),
            "Must be less than X to (16.000 mm)."
        );
        let m = apply(&s, None, SetupField::Material, " Oak ").unwrap();
        assert_eq!(m.material.as_deref(), Some("Oak"));
        assert_eq!(
            apply(&m, None, SetupField::Material, "").unwrap().material,
            None
        );
    }

    #[test]
    fn req_set_05_req_set_06_position_work_zero_and_clearance() {
        let s = setup();
        let moved = apply(&s, None, SetupField::PartOffset, "12.5").unwrap();
        assert_eq!(moved.frame.part_offset, Millimetres(12.5));
        let zero = apply(&s, None, SetupField::WorkZeroX, "-3").unwrap();
        assert_eq!(zero.frame.work_offset.x, Millimetres(-3.0));
        let (names, current) = registers(&s);
        assert_eq!(names[current], "G54");
        assert_eq!(registers(&with_register(&s, 2)).1, 2);
        // With no clearance of its own, the machine's is the hint and the
        // base of an edit.
        let z1 = crate::setup::builtin(crate::setup::MAKERA_Z1)
            .unwrap()
            .unwrap();
        let rows = clearance_rows(&s, Some(&z1));
        assert!(rows[1].value.is_empty());
        assert!(rows[1].hint.as_deref().unwrap().ends_with(MACHINE_SETTING));
        // Issue 189: every row that falls back to the machine says "Machine
        // setting", in the hint and in the tooltip, never "the machine's".
        // The minimum clearance (row 3) has a hint only when the machine
        // gives one; the Z1 does not (decision 0495, D4).
        for row in &rows[1..3] {
            assert!(row.hint.as_deref().unwrap().ends_with(MACHINE_SETTING));
            assert!(
                row.description.contains(MACHINE_SETTING),
                "{}",
                row.description
            );
            assert!(!row.description.contains("the machine's"));
        }
        let own = apply(&s, Some(&z1), SetupField::SafeRadius, "18").unwrap();
        let c = own.clearance.unwrap();
        assert_eq!(c.radius, Millimetres(18.0));
        assert_eq!(c.safe_z, z1.clearance.safe_z);
        let refused = apply(&own, Some(&z1), SetupField::SafeZ, "1").unwrap_err();
        assert_eq!(refused, "Must not be below the safe radius (18.000 mm).");
        // Empty goes back to the machine's.
        assert_eq!(
            apply(&own, Some(&z1), SetupField::SafeZ, "")
                .unwrap()
                .clearance,
            None
        );
    }

    #[test]
    fn req_set_03_box_and_bounds_values_are_checked_in_plain_words() {
        let s = setup();
        let boxed = with_stock_shape(&s, StockShape::Box, None, None);
        assert_eq!(
            apply(&boxed, None, SetupField::BoxMax(2), "-50").unwrap_err(),
            "Must be more than Z from (\u{2212}13.000 mm).".replace('\u{2212}', "-")
        );
        let wider = apply(&boxed, None, SetupField::BoxMax(1), "20").unwrap();
        assert_eq!(stock_rows(&[], &wider)[3].value, "20.000");
        let lower = apply(&boxed, None, SetupField::BoxMin(0), "-20").unwrap();
        assert_eq!(stock_rows(&[], &lower)[0].value, "-20.000");
        let bounds = with_stock_shape(&s, StockShape::Bounds, None, None);
        assert_eq!(
            apply(&bounds, None, SetupField::BoundsOffset, "-1").unwrap_err(),
            "Must be 0 mm or more."
        );
        let grown = apply(&bounds, None, SetupField::BoundsOffset, "2").unwrap();
        assert_eq!(stock_rows(&[], &grown)[0].value, "2.000");
        // A row of another shape than the stock's is refused, not misapplied.
        assert!(apply(&bounds, None, SetupField::Diameter, "3").is_err());
        // Sized from the part when there is no stock to keep.
        let part = PartExtent {
            bounds: Aabb {
                min: Point3::new(0.0, -4.0, -4.0),
                max: Point3::new(30.0, 4.0, 4.0),
            },
            radius: Millimetres(5.0),
        };
        let Some(Stock::Cylinder {
            diameter,
            length,
            x_start,
        }) = stock_of_shape(None, StockShape::Cylinder, Some(&part), None)
            .and_then(|s| s.as_shape().cloned())
        else {
            panic!("not a cylinder");
        };
        assert_eq!((diameter.0, length.0, x_start.0), (12.0, 32.0, -1.0));
        assert_eq!(StockShape::of(None), None);
        assert_eq!(StockShape::Box.name(), "Box");
    }

    /// The minimum clearance and Clearance from stock in the setup's
    /// clearance section (decision 0495, D1 and D3): the minimum falls back
    /// to the Machine setting; switching from stock on adds the margin row
    /// at 5 mm, and the line under the rows gives the clearance in use.
    #[test]
    fn req_set_06_req_ui_07_the_minimum_and_clearance_from_stock_in_the_setup_form() {
        let s = setup(); // stock radius 13
        let mut z1 = crate::setup::builtin(crate::setup::MAKERA_Z1)
            .unwrap()
            .unwrap();
        // Start from a machine without a minimum; the built-in Z1 gives 45
        // (decision 0649), set again below.
        z1.min_clearance_radius = None;
        let labels = |s: &Setup, m: &MachineProfile| -> Vec<&'static str> {
            clearance_rows(s, Some(m)).iter().map(|r| r.label).collect()
        };
        assert_eq!(
            labels(&s, &z1),
            ["Zero at X", "Safe radius", "Safe Z", "Minimum clearance"]
        );
        let rows = clearance_rows(&s, Some(&z1));
        // Decision 0699, question 2: changing Zero at X moves nothing but the
        // program's X0, and its tooltip says what stays where it is.
        assert!(
            rows[0]
                .description
                .contains("the stock, the held regions and the tabs stay where they are"),
            "{}",
            rows[0].description
        );
        assert_eq!(rows[3].hint, None);
        assert!(rows[3].description.contains(MACHINE_SETTING));
        z1.min_clearance_radius = Some(Millimetres(45.0));
        let rows = clearance_rows(&s, Some(&z1));
        assert_eq!(
            rows[3].hint.as_deref(),
            Some("45.000 \u{b7} Machine setting")
        );
        // The setup's own minimum, set and cleared; refused in plain words.
        let own = apply(&s, Some(&z1), SetupField::MinClearance, "30").unwrap();
        assert_eq!(own.clearance_rules.min_radius, Some(Millimetres(30.0)));
        assert_eq!(clearance_rows(&own, Some(&z1))[3].value, "30.000");
        let back = apply(&own, Some(&z1), SetupField::MinClearance, "").unwrap();
        assert_eq!(back.clearance_rules.min_radius, None);
        assert_eq!(
            apply(&s, Some(&z1), SetupField::MinClearance, "0").unwrap_err(),
            "Must be more than 0 mm."
        );
        // Clearance from stock: off by default; on with a 5 mm margin.
        assert!(!clearance_from_stock(&s));
        assert_eq!(
            clearance_in_use(
                &s,
                Some(&z1),
                s.stock.as_ref().and_then(StockSpec::as_shape),
                None
            )
            .unwrap(),
            "In use: safe radius 45.000 mm, safe Z 45.000 mm"
        );
        let on = with_clearance_from_stock(&s, true);
        assert!(clearance_from_stock(&on));
        assert_eq!(on.clearance_rules.from_stock, Some(Millimetres(5.0)));
        let rows = clearance_rows(&on, Some(&z1));
        assert_eq!(rows[4].label, "Margin over stock");
        assert_eq!(rows[4].value, "5.000");
        // The 45 mm minimum is the largest: radius and safe Z grow to it.
        assert_eq!(
            clearance_in_use(
                &on,
                Some(&z1),
                on.stock.as_ref().and_then(StockSpec::as_shape),
                None
            )
            .unwrap(),
            "In use: safe radius 45.000 mm, safe Z 45.000 mm (Clearance from stock)"
        );
        let wide = apply(&on, Some(&z1), SetupField::StockMargin, "40").unwrap();
        assert_eq!(
            clearance_in_use(
                &wide,
                Some(&z1),
                wide.stock.as_ref().and_then(StockSpec::as_shape),
                None
            )
            .unwrap(),
            "In use: safe radius 53.000 mm, safe Z 53.000 mm (Clearance from stock)"
        );
        for bad in ["-1", ""] {
            assert!(
                apply(&on, Some(&z1), SetupField::StockMargin, bad).is_err(),
                "{bad}"
            );
        }
        assert_eq!(
            apply(&on, Some(&z1), SetupField::StockMargin, "0")
                .unwrap()
                .clearance_rules
                .from_stock,
            Some(Millimetres(0.0))
        );
        let off = with_clearance_from_stock(&wide, false);
        assert_eq!(off.clearance_rules.from_stock, None);
        assert_eq!(clearance_rows(&off, Some(&z1)).len(), 4);
        assert_eq!(clearance_in_use(&s, None, None, None), None);
    }

    /// A setup value refused because the setup's tabs or held regions would
    /// no longer fit is said in the one form, names the tab or held region,
    /// and says both ways out, without the setup's ID or a field path (issue
    /// #870; decision record 0536 section 3).
    #[test]
    fn req_set_09_req_nfr_07_a_value_refused_for_the_tabs_names_the_tab_and_both_ways_out() {
        use openchuck_types::workholding::{HeldRegion, Tab, TabLayout, TabShape};
        let mut s = setup();
        s.stock = Some(StockSpec::shape(Stock::Cylinder {
            diameter: Millimetres(20.0),
            length: Millimetres(14.0),
            x_start: Millimetres(-7.0),
        }));
        s.workholding.tabs = vec![Tab {
            auto: None,
            x_start: Millimetres(-6.5),
            length: Millimetres(1.0),
            shape: TabShape::Cylinder {
                diameter: Millimetres(3.0),
            },
            layout: TabLayout::OnAxis,
        }];
        let moved = apply(&s, None, SetupField::StartX, "-5").unwrap();
        let error = openchuck_project::check_setup_values(&moved).unwrap_err();
        let text = refusal(&moved, "Start X", &error);
        assert_eq!(
            text,
            "Workholding (setup 'Setup 1'): tab 1 (X -6.500 to -5.500) is not inside the stock \
             (X -5.000 to 9.000). Change Start X, or move or remove tab 1 under Workholding and \
             tabs and press Apply. Not applied."
        );
        // A held region longer than the stock names the held region.
        let mut held = s.clone();
        held.workholding.tabs.clear();
        held.workholding.start = Some(HeldRegion {
            length: Millimetres(10.0),
            diameter: None,
        });
        let short = apply(&held, None, SetupField::Length, "8").unwrap();
        let error = openchuck_project::check_setup_values(&short).unwrap_err();
        let text = refusal(&short, "Length", &error);
        assert!(
            text.starts_with(
                "Workholding (setup 'Setup 1'): the held region at the start does not fit: \
                 10.000 mm is longer than the stock"
            ),
            "{text}"
        );
        assert!(
            text.ends_with(
                "Change Length, or change the held region at the start under Workholding and \
                 tabs and press Apply. Not applied."
            ),
            "{text}"
        );
        assert!(
            !text.contains("setup.") && !text.contains("Invalid"),
            "{text}"
        );
        // The held region at the end is named so.
        let mut end = s.clone();
        end.workholding.tabs.clear();
        end.workholding.end = Some(HeldRegion {
            length: Millimetres(10.0),
            diameter: None,
        });
        let short = apply(&end, None, SetupField::Length, "8").unwrap();
        let error = openchuck_project::check_setup_values(&short).unwrap_err();
        let text = refusal(&short, "Length", &error);
        assert!(
            text.contains("the held region at the end does not fit")
                && text.contains("change the held region at the end under Workholding"),
            "{text}"
        );
    }
}
