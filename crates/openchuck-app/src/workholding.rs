// SPDX-License-Identifier: AGPL-3.0-or-later
//! Workholding and retaining tabs in the application (SET-09, OP-21; work
//! breakdown slice 21c; decision records 0035, 0041, 0042 and 0045).
//!
//! The setup stores explicit dimensions (decision 0041). This module turns
//! them into the analytic solids of `openchuck-path` (the held regions and
//! each tab), which join the model's surface as the composite target of every
//! operation, the simulation and the deviation report; checks what needs the
//! part and the tool (tabs only in the head and tail zones, a tab not
//! shorter along X than the tool is wide, decision 0494); computes the default tabs of decision 0035
//! (OI-158); and builds the deviation target.
//!
//! Positions are model X, which is the rotary axis; angles about the axis run
//! from +Y towards +Z, as in the setup data.

use openchuck_path::{Solid, SurfaceSource};
use openchuck_sim::SampleOn;
use openchuck_types::geometry::{Point3, UnitVec3, Vec3};
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::setup::{PartExtent, SetupWarningKind};
use openchuck_types::stock::Stock;
use openchuck_types::units::Millimetres;
use openchuck_types::workholding::{
    Tab, TabLayout, TabShape, Workholding, check_tab_zones, tab_zones,
};

use crate::AppError;
use crate::operation::HELD_CLEARANCE;

/// The largest diameter of a default tab, in millimetres (decision 0035,
/// owner's answers to OI-158).
pub const DEFAULT_TAB_MAX_DIAMETER: f64 = 10.0;

/// The large end of a default frustum is this many times its small end
/// (decision 0045 item 3), or the stock's diameter if that is less.
pub const DEFAULT_TAB_END_RATIO: f64 = 2.0;

/// Triangles within this distance of a solid's surface count as on it when
/// the deviation target drops the faces inside the union (millimetres).
const SURFACE_TOLERANCE: f64 = 1e-6;

/// Segments around each solid in the deviation target (four triangles each).
const TARGET_SEGMENTS: u32 = 96;

fn refuse(message: impl Into<String>) -> AppError {
    AppError::Engine(openchuck_types::Error::invalid("workholding", message))
}

/// The analytic solids of `workholding`, in a fixed order: the held region at
/// the start, the one at the end, then each tab (those around the axis by
/// ascending angle) (SET-09, OP-21).
///
/// A held region spans the gripped length (SET-09; decision 0160). Where a
/// holding diameter is given it is a cylinder of that diameter about the
/// rotary axis, on any stock (on stock that is not round it must fit the
/// stock's smaller side). Without one it is the stock's own section: a
/// cylinder of the stock's diameter on round stock, else the box of its
/// section (box and bounding-box stock exactly, imported stock its bounding
/// box, which holds its outline). Fails with a message naming what to change
/// when a dimension cannot make a solid.
pub fn solids(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: &PartExtent,
) -> Result<Vec<Solid>, AppError> {
    Ok(labelled_solids(workholding, stock, part)?
        .into_iter()
        .map(|(_, solid)| solid)
        .collect())
}

/// [`solids`], each with a name for messages ("the held region at the start
/// of the stock", "tab 2").
pub fn labelled_solids(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: &PartExtent,
) -> Result<Vec<(String, Solid)>, AppError> {
    if workholding.is_empty() {
        return Ok(Vec::new());
    }
    // Automatic tabs where the part, the stock and the held regions put them
    // (decision record 0202).
    let resolved = workholding.resolved(stock, Some(part));
    let workholding = &resolved;
    let stock = stock.ok_or_else(|| refuse("the setup has held regions or tabs but no stock"))?;
    let bounds = stock.bounds(Some(part)).ok_or_else(|| {
        refuse("the stock's extent is not known, so held regions and tabs cannot be placed")
    })?;
    let axis = UnitVec3::X;
    let mut out = Vec::new();
    let (start, end) = workholding.held_intervals((bounds.min.x, bounds.max.x));
    for (name, region, interval) in [
        ("start", &workholding.start, start),
        ("end", &workholding.end, end),
    ] {
        let (Some(region), Some((lo, hi))) = (region, interval) else {
            continue;
        };
        let solid = match (region.diameter, stock) {
            (Some(d), Stock::Cylinder { .. }) => {
                Solid::cylinder(Point3::new(lo, 0.0, 0.0), axis, hi - lo, d.0 / 2.0)
            }
            (None, Stock::Cylinder { diameter, .. }) => {
                Solid::cylinder(Point3::new(lo, 0.0, 0.0), axis, hi - lo, diameter.0 / 2.0)
            }
            (Some(d), _) => {
                let inscribed = (bounds.max.y - bounds.min.y).min(bounds.max.z - bounds.min.z);
                if d.0 > inscribed + 1e-9 {
                    return Err(refuse(format!(
                        "the holding diameter {:.3} mm at the {name} of the stock is wider than \
                         the stock's smaller side ({inscribed:.3} mm)",
                        d.0
                    )));
                }
                Solid::cylinder(Point3::new(lo, 0.0, 0.0), axis, hi - lo, d.0 / 2.0)
            }
            // Imported stock is held by the blank itself over the gripped
            // length (decision record 0748 item 5).
            (None, Stock::Imported { mesh }) => Solid::between(mesh, lo, hi),
            (None, _) => Solid::cuboid(openchuck_types::geometry::Aabb {
                min: Point3::new(lo, bounds.min.y, bounds.min.z),
                max: Point3::new(hi, bounds.max.y, bounds.max.z),
            }),
        };
        out.push((
            format!("the held region at the {name} of the stock"),
            solid.map_err(AppError::from)?,
        ));
    }
    for (i, tab) in workholding.tabs.iter().enumerate() {
        let (r0, r1) = match tab.shape {
            TabShape::Cylinder { diameter } => (diameter.0 / 2.0, diameter.0 / 2.0),
            TabShape::Frustum {
                start_diameter,
                end_diameter,
            } => (start_diameter.0 / 2.0, end_diameter.0 / 2.0),
            _ => {
                return Err(refuse(format!(
                    "tab {} has a shape this version lacks",
                    i + 1
                )));
            }
        };
        let centres: Vec<(f64, f64)> = match tab.layout {
            TabLayout::OnAxis => vec![(0.0, 0.0)],
            TabLayout::AroundAxis {
                count,
                start_angle,
                radial_offset,
            } => (0..count)
                .map(|k| {
                    let angle =
                        (start_angle.0 + 360.0 * f64::from(k) / f64::from(count)).to_radians();
                    (radial_offset.0 * angle.cos(), radial_offset.0 * angle.sin())
                })
                .collect(),
            _ => {
                return Err(refuse(format!(
                    "tab {} has a layout this version lacks",
                    i + 1
                )));
            }
        };
        for (y, z) in centres {
            out.push((
                format!("tab {}", i + 1),
                Solid::frustum(Point3::new(tab.x_start.0, y, z), axis, tab.length.0, r0, r1)
                    .map_err(AppError::from)?,
            ));
        }
    }
    Ok(out)
}

/// Notes for the user about an operation's selection sets (the ones it cuts
/// in) that reach a held region or a tab: a triangle with a corner inside or
/// on one. Those are never cut, so the selection cuts less than it names
/// (SET-09, OP-21; UI-03). One note per set and solid, in set order.
pub fn selection_reach_notes(
    project: &openchuck_project::Project,
    operation: &openchuck_project::Operation,
    mesh: &TriangleMesh,
    solids: &[(String, Solid)],
) -> Vec<String> {
    use openchuck_project::SelectionTarget;
    let mut notes = Vec::new();
    for id in &operation.selections {
        let Some(set) = project.selection_sets().iter().find(|s| s.id == *id) else {
            continue;
        };
        let SelectionTarget::Triangles(triangles) = &set.target else {
            continue;
        };
        for (name, solid) in solids {
            let reaches = triangles.iter().any(|&t| {
                usize::try_from(t)
                    .ok()
                    .and_then(|t| mesh.triangle(t))
                    .is_some_and(|corners| corners.iter().any(|&p| solid.contains(p)))
            });
            if reaches {
                // A tab around the axis is several solids with one name.
                let note = format!(
                    "The selection '{}' reaches {name}, which is never machined. This operation \
                     leaves it uncut there.",
                    set.name
                );
                if !notes.contains(&note) {
                    notes.push(note);
                }
            }
        }
    }
    notes
}

/// The note for the first tab shorter along X than a tool of `tool_diameter`
/// is wide, naming the tool and the operation that uses it, or `None`
/// (OI-159; decision 0494; interface specification 11.7). The tabs of `skip`,
/// by their place in the list, are left out: automatic tabs whose stored
/// length is not where they are, because the stock or the part is unknown or
/// the end has no room for them (decision 0202 item 3).
fn narrow_tab_note(
    workholding: &Workholding,
    tool_diameter: f64,
    tool_name: &str,
    operation: &str,
    skip: &[usize],
) -> Option<WorkholdingFinding> {
    workholding.tabs.iter().enumerate().find_map(|(i, tab)| {
        let d = tab.length.0;
        let counts = !skip.contains(&i);
        (counts && d < tool_diameter - 1e-9).then(|| WorkholdingFinding {
            tab: Some(i),
            refuses: false,
            text: format!(
                "Tab {} is {d:.3} mm long along X, shorter than the tool \
                 {tool_name} ({tool_diameter:.3} mm) of {operation}. Where the held end and the \
                 part both stand beside the tab, the tool may be unable to cut the gap to \
                 shape; where the part is narrower than the tab, only a collar of stock may be \
                 left.",
                i + 1
            ),
        })
    })
}

/// A finding of a workholding check against the part and the tools, and the
/// tab it concerns, so the section can put it on that tab's row (interface
/// specification 11.7; OI-334 i).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkholdingFinding {
    /// The tab, from zero; `None` for a finding about the whole setup.
    pub tab: Option<usize>,
    /// The sentence, naming the tab by its number from 1.
    pub text: String,
    /// True when Apply stores nothing while it stands (a tab outside the end
    /// zones); false for one that is a warning only, stored with the
    /// workholding: a tab shorter than a tool (decision 0523, the owner's
    /// answer of 6 Nov 2026).
    pub refuses: bool,
}

impl std::fmt::Display for WorkholdingFinding {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.text)
    }
}

/// An operation as the messages name it: its number in machining order and
/// its name, "1 Rough" (interface specification 11.7).
pub fn operation_label(
    project: &openchuck_project::Project,
    operation: &openchuck_project::Operation,
) -> String {
    match project
        .operations()
        .iter()
        .position(|o| o.id == operation.id)
    {
        Some(i) => format!("{} {}", i + 1, operation.name),
        None => operation.name.clone(),
    }
}

/// A note for each operation of `setup` whose tool is wider than a tab of the
/// setup (OI-159). Operations without a tool, or with a profile that cannot be
/// built, are skipped; generation reports those.
pub(crate) fn narrow_tab_notes(
    project: &openchuck_project::Project,
    setup: &openchuck_project::Setup,
    stock: Option<&openchuck_types::stock::Stock>,
    part: Option<&PartExtent>,
) -> Vec<String> {
    narrow_tab_findings(project, setup, stock, part)
        .into_iter()
        .map(|f| f.text)
        .collect()
}

/// A tool of one of a setup's operations, as the workholding section compares
/// tabs with it (OI-159; interface specification 11.7).
#[derive(Debug, Clone, PartialEq)]
pub struct SetupTool {
    /// The tool with its controller number: "T2 Flat Ø6".
    pub tool: String,
    /// Its cutting diameter.
    pub diameter: f64,
    /// Its largest radius, its cutting profile or its shank: how far its
    /// middle keeps from a held region, before the 0.5 mm every tool keeps
    /// (decision 0161).
    pub reach: f64,
    /// The operation that uses it: "1 Rough".
    pub operation: String,
}

/// The tools of `setup`'s operations, in machining order. Operations without
/// a tool, or with a profile that cannot be built, are skipped; generation
/// reports those.
pub fn setup_tools(
    project: &openchuck_project::Project,
    setup: openchuck_project::id::SetupId,
) -> Vec<SetupTool> {
    project
        .operations()
        .iter()
        .filter(|o| o.setup == setup)
        .filter_map(|operation| {
            let snapshot = operation
                .tool
                .and_then(|id| project.tools().iter().find(|t| t.id == id))?;
            let profile = snapshot.tool.profile().ok()?;
            Some(SetupTool {
                tool: format!("T{} {}", snapshot.controller.number, snapshot.name),
                diameter: 2.0 * profile.cutting_radius(),
                reach: crate::operation::tool_reach(&profile, &snapshot.tool),
                operation: operation_label(project, operation),
            })
        })
        .collect()
}

/// [`narrow_tab_notes`] with the tab each concerns.
fn narrow_tab_findings(
    project: &openchuck_project::Project,
    setup: &openchuck_project::Setup,
    stock: Option<&openchuck_types::stock::Stock>,
    part: Option<&PartExtent>,
) -> Vec<WorkholdingFinding> {
    narrow_findings(
        &setup.workholding,
        stock,
        part,
        &setup_tools(project, setup.id),
    )
}

/// The automatic tabs of `workholding` whose stored length says nothing about
/// where they are, by their place in the list: all of them while the stock or
/// the part is unknown, else those that find no room at their end (listed by
/// [`Workholding::auto_tabs_without_room`]; only a warning of the zone check).
fn unresolved_tabs(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: Option<&PartExtent>,
) -> Vec<usize> {
    if stock.is_none() || part.is_none() {
        return workholding
            .tabs
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.auto.map(|_| i))
            .collect();
    }
    workholding
        .auto_tabs_without_room(stock, part)
        .into_iter()
        .map(|(i, _)| i)
        .collect()
}

/// The first note for each tool of `tools` that a tab of `workholding` is too
/// short for, with the tabs where they are (automatic ones resolved against
/// the stock and the part; decision 0202 item 3).
fn narrow_findings(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: Option<&PartExtent>,
    tools: &[SetupTool],
) -> Vec<WorkholdingFinding> {
    let resolved = workholding.resolved(stock, part);
    let skip = unresolved_tabs(workholding, stock, part);
    tools
        .iter()
        .filter_map(|t| narrow_tab_note(&resolved, t.diameter, &t.tool, &t.operation, &skip))
        .collect()
}

/// Whether a zone finding stops Apply and stores nothing: only a tab
/// outside the head and tail zones, which a decision names (decision
/// records 0523 item 5 and 0539 item 3). Every other kind is a warning, so a
/// kind added later warns until a decision makes it refuse.
fn refuses(kind: &SetupWarningKind) -> bool {
    matches!(kind, SetupWarningKind::TabOutsideEndZones { .. })
}

/// The row, from zero, of the tab a zone finding is about: the automatic
/// tab with no room, or the automatic tab that overlaps one placed by hand.
fn finding_tab(kind: &SetupWarningKind) -> Option<usize> {
    match kind {
        SetupWarningKind::AutoTabNoRoom { tab, .. } => tab.checked_sub(1),
        SetupWarningKind::TabsOverlap { auto_tab, .. } => auto_tab.checked_sub(1),
        _ => None,
    }
}

/// A zone finding's text, with its positions along X from the setup's work
/// zero as the other findings of its list are (decision record 0699).
fn finding_text(kind: SetupWarningKind, frame: openchuck_types::position::WorkFrame) -> String {
    openchuck_types::setup::SetupWarning {
        kind,
        unconfirmed: Vec::new(),
    }
    .text(frame)
}

/// What is wrong with the workholding of `setup` as it would be stored: tabs
/// outside the head and tail zones (OI-180), then tabs shorter along X than a tool of
/// its operations (OI-159). Reads and places the part for its extent; empty
/// when the setup has no part. `stock` is the setup's stock as the
/// application read it.
pub(crate) fn findings_of(
    root: &std::path::Path,
    project: &openchuck_project::Project,
    setup: &openchuck_project::Setup,
    stock: Option<&Stock>,
    context: &openchuck_types::job::JobContext<'_>,
) -> Result<Vec<WorkholdingFinding>, AppError> {
    let extent = match setup
        .part
        .and_then(|id| project.models().iter().find(|m| m.id == id))
    {
        Some(model) => {
            let mesh = crate::model::setup_mesh(root, model, setup, context)?;
            (openchuck_geom::part_extent(&mesh), mesh)
        }
        None => return Ok(Vec::new()),
    };
    let (extent, mesh) = extent;
    let frame = openchuck_types::position::WorkFrame::of_setup(&setup.frame);
    let mut found: Vec<WorkholdingFinding> =
        check_tab_zones(&setup.workholding, stock, extent.as_ref())
            .into_iter()
            .map(|kind| match kind {
                SetupWarningKind::TabOutsideEndZones { tab, x } => WorkholdingFinding {
                    tab: tab.checked_sub(1),
                    refuses: refuses(&kind),
                    text: format!(
                        "Tab {tab} ({}) is not wholly in the head or the tail zone. Tabs lie \
                         between the held region (or the end of the stock) and the part, or \
                         between the part and the other end.",
                        frame.x_span(x.0, x.1)
                    ),
                },
                // Every other finding is a warning: the workholding is stored
                // and the finding stays on its tab's row, as it is a warning
                // when generating (decision record 0539). Only a finding a
                // decision names refuses; a new kind warns until one does.
                other => WorkholdingFinding {
                    tab: finding_tab(&other),
                    refuses: refuses(&other),
                    text: finding_text(other, frame),
                },
            })
            .collect();
    // With the part's mesh the finding is judged by where the tool is boxed in
    // (decision 0733); a part with no extent has no tabs to judge it against.
    match &extent {
        Some(part) => found.extend(tab_length_findings(
            &setup.workholding,
            stock,
            part,
            &mesh,
            frame,
            &setup_tools(project, setup.id),
        )),
        None => found.extend(narrow_tab_findings(project, setup, stock, None)),
    }
    Ok(found)
}

/// [`selection_reach_notes`] for `operation` of `project`, reading and placing
/// its part. `stocks` is each setup's stock as the application read it.
pub(crate) fn reach_warnings_of(
    root: &std::path::Path,
    project: &openchuck_project::Project,
    operation: openchuck_project::id::OperationId,
    stocks: &crate::memo::ResolvedStocks,
    context: &openchuck_types::job::JobContext<'_>,
) -> Result<Vec<String>, AppError> {
    let operation = project
        .operation(operation)
        .ok_or_else(|| AppError::UnknownOperation(operation.to_string()))?;
    let Some(setup) = project.setup(operation.setup) else {
        return Ok(Vec::new());
    };
    if setup.workholding.is_empty() || operation.selections.is_empty() {
        return Ok(Vec::new());
    }
    let Some(model) = setup
        .part
        .and_then(|id| project.models().iter().find(|m| m.id == id))
    else {
        return Ok(Vec::new());
    };
    let mesh = crate::model::setup_mesh(root, model, setup, context)?;
    let part = openchuck_geom::part_extent(&mesh)
        .ok_or_else(|| refuse("the setup's part has no extent"))?;
    let solids = labelled_solids(&setup.workholding, stocks.read(setup.id)?, &part)?;
    Ok(selection_reach_notes(project, operation, &mesh, &solids))
}

/// What a setup report holds for the tabs that hold nothing, from the result
/// of reading the part for them (issue #1085, item 1): the sentences, and a
/// note when that read failed after the first read of the part (for its
/// extent) had not, so that a part that could not be read for the tabs does
/// not look like a part whose tabs all hold. When the first read had failed
/// too, its note already says so, and this adds none.
pub(crate) fn unheld_or_note(
    found: Result<Vec<String>, AppError>,
    setup_name: &str,
    part_was_read: bool,
) -> (Vec<String>, Option<String>) {
    match found {
        Ok(tabs) => (tabs, None),
        Err(_) if !part_was_read => (Vec::new(), None),
        Err(e) => (
            Vec::new(),
            Some(crate::lead_in::in_form(
                crate::lead_in::topic::MODEL_FILE,
                &crate::lead_in::Context::setup(setup_name),
                &format!(
                    "the part cannot be read for the tabs, so the tabs that hold nothing are not looked for: {e}"
                ),
            )),
        ),
    }
}

/// [`unheld_tabs`] for `setup` of `project`, reading and placing its part:
/// the sentences of the tabs that do not meet it (issue #963; decision 0733).
/// A setup with no tab, or no part, has none.
pub(crate) fn unheld_tabs_of(
    root: &std::path::Path,
    project: &openchuck_project::Project,
    setup: &openchuck_project::Setup,
    stock: Option<&Stock>,
    context: &openchuck_types::job::JobContext<'_>,
) -> Result<Vec<String>, AppError> {
    if setup.workholding.tabs.is_empty() {
        return Ok(Vec::new());
    }
    let Some(model) = setup
        .part
        .and_then(|id| project.models().iter().find(|m| m.id == id))
    else {
        return Ok(Vec::new());
    };
    let mesh = crate::model::setup_mesh(root, model, setup, context)?;
    let Some(part) = openchuck_geom::part_extent(&mesh) else {
        return Ok(Vec::new());
    };
    Ok(unheld_tabs(
        &setup.workholding,
        stock,
        &part,
        &mesh,
        openchuck_types::position::WorkFrame::of_setup(&setup.frame),
    )
    .into_iter()
    .map(|t| t.text)
    .collect())
}

/// The words every warning of a tab shorter than the tool starts with, so a
/// host can tell it apart (decision 0523).
pub const TAB_LENGTH_LEAD: &str = "Tab length: ";

/// The check that needs the part, made before generating (decision 0035,
/// owner's answers; OI-180): every tab lies wholly in the head zone or the
/// tail zone. The message names the tab and what to change. A tab shorter
/// than the tool is warned of, not refused ([`tab_length_notes_where`];
/// decision 0523, amending 0494 item 1).
pub fn check_for_tool(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: &PartExtent,
    frame: openchuck_types::position::WorkFrame,
) -> Result<(), AppError> {
    check_for_tool_where(workholding, stock, part, frame, &|_| true)
}

/// [`check_for_tool`] over the tabs `counts` keeps, as they are resolved
/// (issue #548; decision 0523, amending 0494 item 2): an operation limited
/// by selections checks only the tabs its path can touch
/// ([`path_reaches_tab`]), so a tab it never comes near does not refuse it.
pub fn check_for_tool_where(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: &PartExtent,
    frame: openchuck_types::position::WorkFrame,
    counts: &dyn Fn(&Tab) -> bool,
) -> Result<(), AppError> {
    let resolved = workholding.resolved(stock, Some(part));
    let counted = |number: usize| {
        number
            .checked_sub(1)
            .and_then(|i| resolved.tabs.get(i))
            .is_some_and(counts)
    };
    // An automatic tab with no room is only a warning: look past it.
    if let Some((tab, x)) = check_tab_zones(workholding, stock, Some(part))
        .into_iter()
        .find_map(|kind| match kind {
            SetupWarningKind::TabOutsideEndZones { tab, x } if counted(tab) => Some((tab, x)),
            _ => None,
        })
    {
        return Err(refuse(format!(
            "tab {tab} ({}) is not wholly in the head or the tail zone; tabs lie between the \
             held region (or the end of the stock) and the part, or between the part and the \
             other held region (or end of the stock)",
            frame.x_span(x.0, x.1)
        )));
    }
    Ok(())
}

/// A note for each tab `counts` keeps that is shorter along X than a tool of
/// `tool_diameter` is wide, worded by where the tool is boxed in (OP-21,
/// SET-09; decision 0733, amending decision 0494 item 1 and decision 0523
/// items 2 to 4). A short tab matters where the tool must go down into the
/// gap beside it between two walls: the held end and the part. Where the
/// part is narrower than the tab at its end, the tool has the whole part side
/// open and only a collar of stock may be left.
///
/// The measure: the part's section at its end face is cut from `mesh`
/// ([`Section`]), and for each degree of the tab's own turn the tool is boxed
/// in when the part reaches at least the tab's surface radius there, within
/// the tool's own half width either side of it, and the stock goes on past the
/// tab on the other side. Each note says whether that holds all round the
/// turn, over part of it, or nowhere, and is information: the path was made,
/// and what the user does about a collar is theirs to decide. Nothing in it
/// says the program is safe (NFR-12). A tab with no stock past it, where the
/// tool can leave over the end of the stock, is not boxed and is not reported.
pub fn tab_length_notes_where(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: &PartExtent,
    mesh: &TriangleMesh,
    frame: openchuck_types::position::WorkFrame,
    tool_diameter: f64,
    counts: &dyn Fn(&Tab) -> bool,
) -> Vec<String> {
    let tool_text = format!("the tool is wide ({tool_diameter:.3} mm)");
    tab_length_notes_indexed(
        workholding,
        stock,
        part,
        mesh,
        frame,
        tool_diameter,
        &tool_text,
        counts,
    )
    .into_iter()
    .map(|(_, note)| note)
    .collect()
}

/// [`tab_length_notes_where`] with the tab each note concerns (by its place in
/// the list, from zero), and `tool_text` as the words that name the tool
/// after "shorter than" (the operation's note says "the tool is wide (4.000
/// mm)", the section's names the tool and its operation).
#[allow(clippy::too_many_arguments)]
fn tab_length_notes_indexed(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: &PartExtent,
    mesh: &TriangleMesh,
    frame: openchuck_types::position::WorkFrame,
    tool_diameter: f64,
    tool_text: &str,
    counts: &dyn Fn(&Tab) -> bool,
) -> Vec<(usize, String)> {
    let resolved = workholding.resolved(stock, Some(part));
    // An automatic tab keeps its last-applied length when the part moves
    // (decision 0202 item 3): compare the length it has now, as the target
    // is built from it.
    let skip = unresolved_tabs(workholding, stock, Some(part));
    let stock_x = stock
        .and_then(|s| s.bounds(Some(part)))
        .map(|b| (b.min.x, b.max.x));
    let (part_low, part_high) = (part.bounds.min.x, part.bounds.max.x);
    let middle = 0.5 * (part_low + part_high);
    let mut head_wall: Option<Vec<f64>> = None;
    let mut tail_wall: Option<Vec<f64>> = None;
    let mut out = Vec::new();
    for (i, tab) in resolved.tabs.iter().enumerate() {
        if !(tab.length.0 < tool_diameter - 1e-9 && !skip.contains(&i) && counts(tab)) {
            continue;
        }
        let (lo, d) = (tab.x_start.0, tab.length.0);
        let hi = lo + d;
        let head = 0.5 * (lo + hi) < middle;
        // The stock goes on past the tab, away from the part.
        let held_beyond = stock_x.is_some_and(|(low, high)| {
            if head {
                low < lo - 1e-6
            } else {
                high > hi + 1e-6
            }
        });
        if !held_beyond {
            continue;
        }
        let wall = if head { &mut head_wall } else { &mut tail_wall };
        let reach = wall.get_or_insert_with(|| {
            let x = if head {
                part_low + crate::tab_section::INSIDE_FACE
            } else {
                part_high - crate::tab_section::INSIDE_FACE
            };
            crate::tab_section::Section::of(mesh, x).reach_by_angle()
        });
        // The tab's radius where it faces the part.
        let face_diameter = match tab.shape {
            TabShape::Cylinder { diameter } => diameter.0,
            TabShape::Frustum {
                start_diameter,
                end_diameter,
            } => {
                if head {
                    end_diameter.0
                } else {
                    start_diameter.0
                }
            }
            // A shape this check does not know is taken as wide as it gets.
            _ => tab.shape.max_diameter().0,
        };
        let boxing = tab_boxing(tab, 0.5 * face_diameter, reach, tool_diameter);
        let lead = format!(
            "{TAB_LENGTH_LEAD}tab {} ({}) is {d:.3} mm long along X, shorter than {tool_text}",
            i + 1,
            frame.x_span(lo, hi),
        );
        let advice = "The path was made: check it before running it";
        out.push((
            i,
            if boxing.boxed == 0 {
                format!(
                    "{lead}. The part is narrower than the tab there, so the tool is not boxed in, \
                 but a collar of stock about {d:.3} mm wide may be left beside the tab. \
                 {advice}"
                )
            } else if boxing.boxed == boxing.sector && boxing.sector == crate::tab_section::BINS {
                format!(
                    "{lead}, and the held end and the part both stand beside it all round the \
                 turn, so the tool is boxed in and may be unable to cut the gap to shape. A \
                 collar of stock about {d:.3} mm wide may be left. {advice}. Use a smaller \
                 tool, or make the tab longer"
                )
            } else {
                format!(
                    "{lead}, and the held end and the part stand beside it over about {} degrees \
                 of the turn (the rest is open), so the tool is boxed in there and may be \
                 unable to cut the gap to shape. A collar of stock about {d:.3} mm wide may \
                 be left over those angles. {advice}. Use a smaller tool, or make the tab \
                 longer",
                    boxing.boxed
                )
            },
        ));
    }
    out
}

/// The Workholding section's findings for the tabs shorter along X than the
/// tools of the setup's operations, judged by where the tool is boxed in as
/// the operation's note is (OI-2301; decision 0733). One finding for each
/// tab and tool of a different width, on the tab's row, naming the tool and
/// its operation; each is a note, never a refusal.
pub(crate) fn tab_length_findings(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: &PartExtent,
    mesh: &TriangleMesh,
    frame: openchuck_types::position::WorkFrame,
    tools: &[SetupTool],
) -> Vec<WorkholdingFinding> {
    let mut out: Vec<WorkholdingFinding> = Vec::new();
    for t in tools {
        let tool_text = format!(
            "the tool {} ({:.3} mm) of {}",
            t.tool, t.diameter, t.operation
        );
        for (i, note) in tab_length_notes_indexed(
            workholding,
            stock,
            part,
            mesh,
            frame,
            t.diameter,
            &tool_text,
            &|_| true,
        ) {
            // The section also shows an unapplied draft, where no path has
            // been made yet: leave out the operation note's sentence on it.
            let note = note.replace(". The path was made: check it before running it", "");
            let body = note.strip_prefix(TAB_LENGTH_LEAD).unwrap_or(&note);
            let mut chars = body.chars();
            let text: String = chars
                .next()
                .map(|c| c.to_uppercase().chain(chars).collect())
                .unwrap_or_default();
            out.push(WorkholdingFinding {
                tab: Some(i),
                refuses: false,
                text,
            });
        }
    }
    out
}

/// How much of a tab's turn the tool is boxed in over: the degrees the tab
/// covers about the rotary axis, and those among them where the part reaches
/// its surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Boxing {
    sector: usize,
    boxed: usize,
}

/// [`Boxing`] of `tab`, whose radius where it faces the part is `radius`,
/// against the part's `reach` at each degree (decision 0733). The tab's
/// surface radius along a ray at an angle is the far side of its disc; the
/// tool's half width on each side is the window the part is looked for in,
/// and where in doubt a degree counts as boxed.
fn tab_boxing(tab: &Tab, radius: f64, reach: &[f64], tool_diameter: f64) -> Boxing {
    let centres: Vec<(f64, f64)> = match tab.layout {
        TabLayout::AroundAxis {
            count,
            start_angle,
            radial_offset,
        } => (0..count)
            .map(|k| {
                let a =
                    (start_angle.0 + 360.0 * f64::from(k) / f64::from(count.max(1))).to_radians();
                (radial_offset.0 * a.cos(), radial_offset.0 * a.sin())
            })
            .collect(),
        _ => vec![(0.0, 0.0)],
    };
    let bins = reach.len();
    let mut boxing = Boxing {
        sector: 0,
        boxed: 0,
    };
    // The tab's surface radius along the ray at `degrees` from +Y towards +Z:
    // the far side of the disc the ray meets, or none when it meets none.
    let surface_along = |degrees: f64| -> f64 {
        let angle = degrees.to_radians();
        let u = (angle.cos(), angle.sin());
        centres
            .iter()
            .filter_map(|c| {
                let across = c.0 * u.1 - c.1 * u.0;
                (across.abs() <= radius)
                    .then(|| c.0 * u.0 + c.1 * u.1 + (radius * radius - across * across).sqrt())
            })
            .filter(|r| *r > 0.0)
            .fold(f64::NEG_INFINITY, f64::max)
    };
    for bin in 0..bins {
        let first = bin as f64;
        let mut surface = surface_along(first + 0.5);
        if !surface.is_finite() {
            // A disc small or far enough to lie between two midpoints still
            // stands in the bins it overlaps: look along the bin's edges and
            // along the rays through the disc centres that fall in it, and
            // where in doubt take the nearest surface, as the window does.
            let mut rays = vec![first, first + 1.0];
            rays.extend(centres.iter().filter_map(|c| {
                let at = c.1.atan2(c.0).to_degrees().rem_euclid(360.0);
                (c.0.hypot(c.1) > 0.0 && at >= first && at < first + 1.0).then_some(at)
            }));
            surface = rays
                .into_iter()
                .map(surface_along)
                .filter(|r| r.is_finite())
                .fold(f64::INFINITY, f64::min);
            if !surface.is_finite() {
                continue;
            }
        }
        boxing.sector += 1;
        let half = (0.5 * tool_diameter / surface.max(1e-9))
            .min(1.0)
            .asin()
            .to_degrees()
            .ceil()
            .min(90.0) as usize;
        let walled = (0..=2 * half).any(|k| {
            let at = (bin + bins + k - half) % bins;
            reach.get(at).is_some_and(|r| *r >= surface - 1e-6)
        });
        if walled {
            boxing.boxed += 1;
        }
    }
    boxing
}

/// A retaining tab that joins nothing (OP-21, SET-09; issue #963; decision
/// 0733), with the sentence that says so.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnheldTab {
    /// The tab, from zero, as the list resolves it.
    pub tab: usize,
    /// The sentence, naming the tab by its number from 1, in the work frame.
    pub text: String,
}

/// The tabs of `workholding` that do not meet the placed part at its end, so
/// hold nothing there (OP-21, SET-09; issue #963; decision 0733). A tab meets
/// the part when it reaches the part's end face along X and its disc overlaps
/// the part's section at the face (read just inside it, [`Section`]); one
/// short of the face, or beside it with the part standing off the tab's disc,
/// joins nothing, and the part may drop or shift when it is cut free. Tabs
/// round the axis count as one when none of their discs meets the section.
/// The message gives the tab's size and where the part is, never that the
/// setup is safe (NFR-12). A tab whose place depends on a part or stock that
/// is not known is left out, as the length check leaves it.
pub fn unheld_tabs(
    workholding: &Workholding,
    stock: Option<&Stock>,
    part: &PartExtent,
    mesh: &TriangleMesh,
    frame: openchuck_types::position::WorkFrame,
) -> Vec<UnheldTab> {
    let resolved = workholding.resolved(stock, Some(part));
    let skip = unresolved_tabs(workholding, stock, Some(part));
    let (part_low, part_high) = (part.bounds.min.x, part.bounds.max.x);
    let middle = 0.5 * (part_low + part_high);
    let mut head_section: Option<crate::tab_section::Section> = None;
    let mut tail_section: Option<crate::tab_section::Section> = None;
    let mut out = Vec::new();
    for (i, tab) in resolved.tabs.iter().enumerate() {
        if skip.contains(&i) {
            continue;
        }
        let (lo, d) = (tab.x_start.0, tab.length.0);
        let hi = lo + d;
        let head = 0.5 * (lo + hi) < middle;
        let end = if head { "head" } else { "tail" };
        let number = i + 1;
        let gap = if head { part_low - hi } else { lo - part_high };
        if gap > 1e-6 {
            let (verb, at) = if head {
                ("starts", part_low)
            } else {
                ("ends", part_high)
            };
            out.push(UnheldTab {
                tab: i,
                text: format!(
                    "Tab {number} ({}) does not meet the part: the part {verb} at {}, so the tab \
                     holds nothing and the part may drop or shift when it is cut free. Make the \
                     tab longer or move it.",
                    frame.x_span(lo, hi),
                    frame.x(at),
                ),
            });
            continue;
        }
        let slot = if head {
            &mut head_section
        } else {
            &mut tail_section
        };
        let section = slot.get_or_insert_with(|| {
            let x = if head {
                part_low + crate::tab_section::INSIDE_FACE
            } else {
                part_high - crate::tab_section::INSIDE_FACE
            };
            crate::tab_section::Section::of(mesh, x)
        });
        let face_diameter = match tab.shape {
            TabShape::Cylinder { diameter } => diameter.0,
            TabShape::Frustum {
                start_diameter,
                end_diameter,
            } => {
                if head {
                    end_diameter.0
                } else {
                    start_diameter.0
                }
            }
            _ => tab.shape.max_diameter().0,
        };
        let radius = 0.5 * face_diameter;
        let centres: Vec<(f64, f64)> = match tab.layout {
            TabLayout::AroundAxis {
                count,
                start_angle,
                radial_offset,
            } => (0..count)
                .map(|k| {
                    let a = (start_angle.0 + 360.0 * f64::from(k) / f64::from(count.max(1)))
                        .to_radians();
                    (radial_offset.0 * a.cos(), radial_offset.0 * a.sin())
                })
                .collect(),
            _ => vec![(0.0, 0.0)],
        };
        // The nearest any of the tab's discs comes to the part's section, as
        // the gap between the disc's edge and the part, 0 or less when it
        // meets it. A plane that misses the part leaves nothing to judge.
        let Some(nearest) = centres
            .iter()
            .filter_map(|c| section.distance_from(*c))
            .min_by(f64::total_cmp)
        else {
            continue;
        };
        if nearest <= radius + 1e-9 {
            continue;
        }
        let text = match tab.layout {
            TabLayout::AroundAxis { count, .. } if count > 1 => format!(
                "Tab {number} ({} round the axis, diameter {face_diameter:.3} mm) \
                 does not meet the part at its {end} end: the nearest of them is {:.3} mm short \
                 of the part there, so the tabs hold nothing and the part may drop or shift \
                 when it is cut free. Make the tabs wider or move them.",
                openchuck_path::counted(count as usize, "tab", "tabs"),
                nearest - radius,
            ),
            TabLayout::AroundAxis { .. } => format!(
                "Tab {number} (diameter {face_diameter:.3} mm, round the axis) does not meet \
                 the part at its {end} end: it is {:.3} mm short of the part there, so the tab \
                 holds nothing and the part may drop or shift when it is cut free. Make the \
                 tab wider or move it.",
                nearest - radius,
            ),
            _ => format!(
                "Tab {number} (diameter {face_diameter:.3} mm) does not meet the part at its \
                 {end} end: the part's nearest point there is {nearest:.3} mm from the axis, \
                 so the tab holds nothing there and the part may drop or shift when it is cut \
                 free. Make the tab wider or move it.",
            ),
        };
        out.push(UnheldTab { tab: i, text });
    }
    out
}

/// How far past a tab's farthest radius, mm, a tip may stand and still count
/// as reaching it: rounding in the drop onto the tab.
const TAB_REACH_SLACK: f64 = 0.01;

/// True when a fed move of `group` can touch `tab` with a tool whose largest
/// radius is `reach` (issue #548; decision 0523). The tool's body lies at or
/// above its tip along the tool axis (every tool profile rises from its
/// tip) and within `reach` of that axis, which is square to the rotary
/// axis; the tab lies within its farthest radius of the rotary axis. So a
/// tool can touch the tab only where its tip comes within `reach` of the
/// tab along X and no higher above the rotary axis, along the tool axis,
/// than the tab's farthest radius. Each fed move (cuts, plunges, leads and
/// fed links) is read from the pose before it, over the X range and the
/// lowest height of its two ends, which bounds the move; rapids are not
/// cuts. A pose that is not a finite number counts as touching (NFR-07).
pub fn path_reaches_tab(group: &openchuck_types::ir::ToolpathGroup, tab: &Tab, reach: f64) -> bool {
    // A layout this check does not know is taken as far out as the stock
    // could hold it: never a tab missed.
    let top = match tab.layout {
        TabLayout::OnAxis => 0.0,
        TabLayout::AroundAxis { radial_offset, .. } => radial_offset.0.abs(),
        _ => f64::INFINITY,
    } + 0.5 * tab.shape.max_diameter().0;
    let (lo, hi) = (tab.x_start.0 - reach, tab.x_start.0 + tab.length.0 + reach);
    let height = |pose: &openchuck_types::ir::ToolPose| {
        let axis = pose.axis.get();
        pose.tip.y * axis.y + pose.tip.z * axis.z
    };
    let mut from = &group.start;
    for segment in &group.segments {
        if segment.kind.is_fed() {
            let (x0, x1) = (
                from.tip.x.min(segment.end.tip.x),
                from.tip.x.max(segment.end.tip.x),
            );
            let low = height(from).min(height(&segment.end));
            if !(x0.is_finite() && x1.is_finite() && low.is_finite()) {
                return true;
            }
            if x1 >= lo && x0 <= hi && low <= top + TAB_REACH_SLACK {
                return true;
            }
        }
        from = &segment.end;
    }
    false
}

/// The tool of an operation as [`uncleared_tab_notes`] needs it (decision
/// 0503): its cutting radius, its largest radius (profile or shank), which
/// keeps it from a held region (decision 0161), the operation's stock to
/// leave. The note's lead-in names the operation and the tool.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ClearingTool {
    pub(crate) cutting_radius: f64,
    pub(crate) reach: f64,
    pub(crate) leave: f64,
    /// The setup's work zero, from which the note writes its X (decision
    /// 0699).
    pub(crate) frame: openchuck_types::position::WorkFrame,
}

/// A note for each zone between a held region and the part that holds a tab
/// and is too short for `tool` to cut down in, or none (OP-21, SET-09;
/// decision 0503; issue #511). The tool's middle keeps its largest radius and
/// [`HELD_CLEARANCE`] from the held region (decision 0161), and its cutting
/// radius and the stock to leave from the part's end, so the room it has is
/// the zone's length less the clearance, the stock to leave and what its
/// largest radius has over its cutting radius. Under the tool's cutting
/// diameter the tool lands on the part's end everywhere in the zone, and the
/// stock round the tab is left above it. A zone with no held region is not
/// reported: the tool can pass off the end of the stock there.
pub(crate) fn uncleared_tab_notes(
    workholding: &Workholding,
    stock: &Stock,
    part: &PartExtent,
    tool: &ClearingTool,
) -> Vec<String> {
    let Some(bounds) = stock.bounds(Some(part)) else {
        return Vec::new();
    };
    let (held_start, held_end) = workholding.held_intervals((bounds.min.x, bounds.max.x));
    let (part_lo, part_hi) = (part.bounds.min.x, part.bounds.max.x);
    let resolved = workholding.resolved(Some(stock), Some(part));
    let diameter = 2.0 * tool.cutting_radius;
    let zones = [
        held_start.map(|(_, hi)| (hi, part_lo)),
        held_end.map(|(lo, _)| (part_hi, lo)),
    ];
    zones
        .into_iter()
        .flatten()
        .filter(|(lo, hi)| hi > lo)
        .filter_map(|(lo, hi)| {
            let tabs: Vec<String> = resolved
                .tabs
                .iter()
                .enumerate()
                .filter(|(_, t)| t.x_start.0 < hi && t.x_start.0 + t.length.0 > lo)
                .map(|(i, _)| (i + 1).to_string())
                .collect();
            let (last, rest) = tabs.split_last()?;
            let wider = (tool.reach - tool.cutting_radius).max(0.0);
            let room = (hi - lo) - HELD_CLEARANCE - tool.leave - wider;
            if room >= diameter - 1e-9 {
                return None;
            }
            let (word, list) = if rest.is_empty() {
                ("tab", last.clone())
            } else {
                ("tabs", format!("{} and {last}", rest.join(", ")))
            };
            let clearance = format!("the {HELD_CLEARANCE:.3} mm it keeps from the held region");
            let leave = format!("the {:.3} mm stock to leave", tool.leave);
            let taken = if wider > 0.0 {
                format!(
                    "{clearance}, {leave} and the {wider:.3} mm its shank or body is wider \
                     than its cut"
                )
            } else {
                format!("{clearance} and {leave}")
            };
            // The lead-in names the operation and the tool (decision record
            // 0536 section 3), so the text does not.
            Some(format!(
                "the tool cannot cut down beside {word} {list}: between the held region and \
                 the part ({}) it is {diameter:.3} mm wide and has \
                 {room:.3} mm of room, once {taken} are taken off. It leaves the stock round \
                 the tab above it there. Use a smaller tool or less stock to leave, shorten \
                 the held region or move the part away from it, or clear it with a later \
                 operation. Check the program and the simulation before running it.",
                tool.frame.x_span(lo, hi)
            ))
        })
        .collect()
}

/// The radius of the part's section by the plane at `x`: the farthest from
/// the axis of the points where the mesh's edges cross the plane. Zero when
/// the part ends in a point there.
fn local_radius(mesh: &TriangleMesh, x: f64) -> f64 {
    let mut radius: f64 = 0.0;
    for t in 0..mesh.triangles.len() {
        let Some(corners) = mesh.triangle(t) else {
            continue;
        };
        for k in 0..3 {
            let (Some(a), Some(b)) = (corners.get(k), corners.get((k + 1) % 3)) else {
                continue;
            };
            if (a.x - x) * (b.x - x) > 0.0 {
                continue;
            }
            if (b.x - a.x).abs() <= f64::EPSILON {
                // An edge in the plane: both ends are on the section.
                radius = radius.max(a.y.hypot(a.z)).max(b.y.hypot(b.z));
            } else {
                let f = (x - a.x) / (b.x - a.x);
                let (y, z) = (a.y + f * (b.y - a.y), a.z + f * (b.z - a.z));
                radius = radius.max(y.hypot(z));
            }
        }
    }
    radius
}

/// The default tab of one zone, or why there is none (interface
/// specification 11.7; OI-334 e).
#[derive(Debug, Clone, PartialEq)]
pub enum ZoneDefault {
    /// The zone's default tab.
    Tab(Tab),
    /// The zone has no length: the held region (or the end of the stock)
    /// reaches the part.
    NoRoom,
    /// The part ends in a point at `x`, so there is no diameter to base a
    /// tab on.
    Point {
        /// Model X of the point.
        x: f64,
    },
    /// The stock leaves no room for a frustum of the tab's size.
    NoFit {
        /// The stock's diameter.
        stock_diameter: f64,
        /// The tab's small end.
        small: f64,
        /// Where the tab meets the part.
        x: f64,
    },
}

/// The default tab of each zone, head then tail, for the held regions of
/// `workholding` (its tabs are ignored), or `None` when the stock's extent is
/// not known (decision 0035, owner's answers; decision 0045 item 3).
///
/// Each runs the whole length of its zone, from the held region's inner edge
/// (or the end of the stock) to the part at the head and from the part to the
/// other held region (or the end of the stock) at the tail. The small end is
/// the smaller of 10 mm and half the part's diameter where the tab meets it;
/// the large end is [`DEFAULT_TAB_END_RATIO`] times that, at most the stock's
/// diameter. The part never lies in the zones, so a default can never enter
/// an avoid selection set (OP-02), which holds triangles of the part.
pub fn zone_defaults(
    workholding: &Workholding,
    stock: &Stock,
    mesh: &TriangleMesh,
    part: &PartExtent,
) -> Option<[ZoneDefault; 2]> {
    let (head, tail) = tab_zones(workholding, stock, part)?;
    let stock_diameter = stock
        .radius(Some(part))
        .map_or(f64::INFINITY, |r| 2.0 * r.0);
    let one = |is_head: bool, (lo, hi): (f64, f64)| {
        if hi - lo <= 1e-6 {
            return ZoneDefault::NoRoom;
        }
        let at = if is_head { hi } else { lo };
        let small = DEFAULT_TAB_MAX_DIAMETER.min(local_radius(mesh, at));
        if small <= 1e-6 {
            return ZoneDefault::Point { x: at };
        }
        let large = (small * DEFAULT_TAB_END_RATIO).min(stock_diameter);
        if large - small < openchuck_types::workholding::FRUSTUM_MIN_DIFFERENCE {
            return ZoneDefault::NoFit {
                stock_diameter,
                small,
                x: at,
            };
        }
        let (start_diameter, end_diameter) = if is_head {
            (large, small)
        } else {
            (small, large)
        };
        ZoneDefault::Tab(Tab {
            auto: None,
            x_start: Millimetres(lo),
            length: Millimetres(hi - lo),
            shape: TabShape::Frustum {
                start_diameter: Millimetres(start_diameter),
                end_diameter: Millimetres(end_diameter),
            },
            layout: TabLayout::OnAxis,
        })
    };
    Some([one(true, head), one(false, tail)])
}

/// The default tabs of decision 0035 (OI-158; owner's answers), as explicit
/// data to add to the setup: one in the head zone and one in the tail zone,
/// frustums with the small end on the part ([`zone_defaults`]). A zone with
/// no length (a held region reaching the part, or the stock ending at it)
/// gets none. Fails, saying so, when the setup already has tabs, the part
/// ends in a point, or the tab would not fit the stock.
pub fn default_tabs(
    workholding: &Workholding,
    stock: &Stock,
    mesh: &TriangleMesh,
    part: &PartExtent,
    frame: openchuck_types::position::WorkFrame,
) -> Result<Vec<Tab>, AppError> {
    if !workholding.tabs.is_empty() {
        return Err(refuse(
            "the setup already has tabs; remove them before adding the defaults",
        ));
    }
    let zones = zone_defaults(workholding, stock, mesh, part).ok_or_else(|| {
        refuse("the stock's extent is not known, so default tabs cannot be placed")
    })?;
    let mut tabs = Vec::new();
    for zone in zones {
        match zone {
            ZoneDefault::Tab(tab) => tabs.push(tab),
            ZoneDefault::NoRoom => {}
            ZoneDefault::Point { x } => {
                return Err(refuse(format!(
                    "the part comes to a point at {}, so there is no diameter to base a default \
                     tab on; add the tab by hand",
                    frame.x(x)
                )));
            }
            ZoneDefault::NoFit {
                stock_diameter,
                small,
                x,
            } => {
                return Err(refuse(format!(
                    "the stock ({stock_diameter:.3} mm across) leaves no room for a tab of \
                     {small:.3} mm at {}; add the tab by hand",
                    frame.x(x)
                )));
            }
        }
    }
    Ok(tabs)
}

/// The default tabs a setup can have, end by end: the tabs added, and for
/// each end that has none the reason, in words that follow "no default tab at
/// the head" or "...the tail" (issue 676).
#[derive(Debug, Clone, PartialEq)]
pub struct DefaultTabsReport {
    /// The tabs to add, head first, each with its end.
    pub created: Vec<(openchuck_types::workholding::TabEnd, Tab)>,
    /// The ends with no default tab, each with why.
    pub skipped: Vec<(openchuck_types::workholding::TabEnd, String)>,
}

/// As [`default_tabs`], but an end that cannot have a default tab is skipped
/// and said, not a refusal of the whole: the tabs of the ends that have one
/// are given, and each end without one is listed with the reason. Refused
/// when the setup already has tabs, when the stock's extent is not known, and
/// when neither end can have one (the refusal names both ends and why).
pub fn default_tabs_report(
    workholding: &Workholding,
    stock: &Stock,
    mesh: &TriangleMesh,
    part: &PartExtent,
    frame: openchuck_types::position::WorkFrame,
) -> Result<DefaultTabsReport, AppError> {
    use openchuck_types::workholding::TabEnd;
    if !workholding.tabs.is_empty() {
        return Err(refuse(
            "the setup already has tabs; remove them before adding the defaults",
        ));
    }
    let zones = zone_defaults(workholding, stock, mesh, part).ok_or_else(|| {
        refuse("the stock's extent is not known, so default tabs cannot be placed")
    })?;
    let mut report = DefaultTabsReport {
        created: Vec::new(),
        skipped: Vec::new(),
    };
    for (end, zone) in [TabEnd::Head, TabEnd::Tail].into_iter().zip(zones) {
        let held = match end {
            TabEnd::Head => workholding.start.is_some(),
            TabEnd::Tail => workholding.end.is_some(),
        };
        match zone {
            ZoneDefault::Tab(tab) => report.created.push((end, tab)),
            ZoneDefault::NoRoom => report.skipped.push((
                end,
                if held {
                    "the held region reaches the part".to_owned()
                } else {
                    "the stock ends at the part".to_owned()
                },
            )),
            ZoneDefault::Point { x } => report.skipped.push((
                end,
                format!(
                    "the part comes to a point at {}, so there is no diameter to base a tab on",
                    frame.x(x)
                ),
            )),
            ZoneDefault::NoFit {
                stock_diameter,
                small,
                x,
            } => report.skipped.push((
                end,
                format!(
                    "the stock ({stock_diameter:.3} mm across) leaves no room for a tab of \
                     {small:.3} mm at {}",
                    frame.x(x)
                ),
            )),
        }
    }
    if report.created.is_empty() {
        let why: Vec<String> = report
            .skipped
            .iter()
            .map(|(end, why)| format!("at the {} {why}", end.name()))
            .collect();
        return Err(refuse(format!(
            "neither end can have a default tab ({}); add the tabs by hand",
            why.join("; ")
        )));
    }
    Ok(report)
}

/// [`default_tabs_report`] for `setup` of `project`, reading and placing its
/// part. `stocks` is each setup's stock as the application read it.
pub(crate) fn default_tabs_report_of(
    root: &std::path::Path,
    project: &openchuck_project::Project,
    setup: openchuck_project::id::SetupId,
    stocks: &crate::memo::ResolvedStocks,
    context: &openchuck_types::job::JobContext<'_>,
) -> Result<DefaultTabsReport, AppError> {
    let setup = project
        .setup(setup)
        .ok_or_else(|| AppError::UnknownSetup(setup.to_string()))?;
    let model = setup
        .part
        .and_then(|id| project.models().iter().find(|m| m.id == id))
        .ok_or_else(|| refuse("the setup has no part"))?;
    let mesh = crate::model::setup_mesh(root, model, setup, context)?;
    let part = openchuck_geom::part_extent(&mesh)
        .ok_or_else(|| refuse("the setup's part has no extent"))?;
    default_tabs_report(
        &setup.workholding,
        stocks
            .read(setup.id)?
            .ok_or_else(|| refuse("the setup has no stock"))?,
        &mesh,
        &part,
        openchuck_types::position::WorkFrame::of_setup(&setup.frame),
    )
}

/// What the workholding section needs from a setup's placed part (interface
/// specification 11.7; decision record 0114 section C, OI-334 c, d and e): its
/// extent, for the head and tail zones, the end of a frustum that faces the
/// part and the checks, and the default tab of each zone for the stored held
/// regions.
#[derive(Debug, Clone, PartialEq)]
pub struct PartFacts {
    /// The placed part's extent.
    pub extent: PartExtent,
    /// The default tab of the head and the tail zone, or why there is none;
    /// `None` when the setup has no stock.
    pub defaults: Option<[ZoneDefault; 2]>,
}

/// [`PartFacts`] of `setup` of `project`, reading and placing its part.
/// `stocks` is each setup's stock as the application read it.
pub(crate) fn part_facts_of(
    root: &std::path::Path,
    project: &openchuck_project::Project,
    setup: openchuck_project::id::SetupId,
    stocks: &crate::memo::ResolvedStocks,
    context: &openchuck_types::job::JobContext<'_>,
) -> Result<PartFacts, AppError> {
    let setup = project
        .setup(setup)
        .ok_or_else(|| AppError::UnknownSetup(setup.to_string()))?;
    let model = setup
        .part
        .and_then(|id| project.models().iter().find(|m| m.id == id))
        .ok_or_else(|| refuse("the setup has no part"))?;
    let mesh = crate::model::setup_mesh(root, model, setup, context)?;
    let extent = openchuck_geom::part_extent(&mesh)
        .ok_or_else(|| refuse("the setup's part has no extent"))?;
    let defaults = stocks
        .read(setup.id)?
        .and_then(|stock| zone_defaults(&setup.workholding, stock, &mesh, &extent));
    Ok(PartFacts { extent, defaults })
}

/// [`default_tabs`] for `setup` of `project`, reading and placing its part.
/// `stocks` is each setup's stock as the application read it.
pub(crate) fn default_tabs_of(
    root: &std::path::Path,
    project: &openchuck_project::Project,
    setup: openchuck_project::id::SetupId,
    stocks: &crate::memo::ResolvedStocks,
    context: &openchuck_types::job::JobContext<'_>,
) -> Result<Vec<Tab>, AppError> {
    let setup = project
        .setup(setup)
        .ok_or_else(|| AppError::UnknownSetup(setup.to_string()))?;
    let model = setup
        .part
        .and_then(|id| project.models().iter().find(|m| m.id == id))
        .ok_or_else(|| refuse("the setup has no part"))?;
    let mesh = crate::model::setup_mesh(root, model, setup, context)?;
    let part = openchuck_geom::part_extent(&mesh)
        .ok_or_else(|| refuse("the setup's part has no extent"))?;
    default_tabs(
        &setup.workholding,
        stocks
            .read(setup.id)?
            .ok_or_else(|| refuse("the setup has no stock"))?,
        &mesh,
        &part,
        openchuck_types::position::WorkFrame::of_setup(&setup.frame),
    )
}

/// The comparison target of the deviation report (SIM-05): the part and the
/// held regions and tabs as one surface (SET-09, OP-21; decision 0045 item
/// 6), with what tells each sample of it what it lies on (decision 0194).
pub struct DeviationTarget {
    /// The model's triangles, then the triangles of each solid, with every
    /// triangle that lies wholly inside the union, by its centroid, turned
    /// into a degenerate one, so it takes no samples. The model's triangles
    /// keep their indices (the deviation colours of the part read the first
    /// `model.triangles.len()` entries).
    pub mesh: TriangleMesh,
    model_triangles: usize,
    solids: Vec<Solid>,
    /// Each solid's triangles in `mesh`: a held region of a box section has
    /// 12, a round solid `4 * TARGET_SEGMENTS`, and a held length of an
    /// imported blank its own.
    ranges: Vec<std::ops::Range<usize>>,
    /// The model's surface, for the samples on the solids.
    model: Option<openchuck_path::MeshSurface>,
    /// The model's triangles turned degenerate above, as they were, so its
    /// closed body can be given back ([`DeviationTarget::bodies`]).
    covered: Vec<(usize, [u32; 3])>,
}

impl std::fmt::Debug for DeviationTarget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DeviationTarget")
            .field("triangles", &self.mesh.triangles.len())
            .field("model_triangles", &self.model_triangles)
            .field("solids", &self.solids.len())
            .finish_non_exhaustive()
    }
}

impl DeviationTarget {
    /// The model's own surface, with no held regions or tabs: every sample
    /// is on the part.
    pub fn part_only(mesh: TriangleMesh) -> Self {
        Self {
            model_triangles: mesh.triangles.len(),
            mesh,
            solids: Vec::new(),
            ranges: Vec::new(),
            model: None,
            covered: Vec::new(),
        }
    }

    /// The closed bodies whose union the target's surface bounds: the
    /// model, whole, then each held region and tab (for the reach of the
    /// material left, issue 478).
    pub fn bodies(&self) -> Vec<TriangleMesh> {
        let mut model = TriangleMesh {
            vertices: self.mesh.vertices.clone(),
            triangles: self
                .mesh
                .triangles
                .get(..self.model_triangles)
                .map_or_else(Vec::new, <[_]>::to_vec),
        };
        for (t, original) in &self.covered {
            if let Some(slot) = model.triangles.get_mut(*t) {
                *slot = *original;
            }
        }
        std::iter::once(model)
            .chain(self.solids.iter().map(|s| s.mesh(TARGET_SEGMENTS)))
            .collect()
    }

    /// The target over `model` (whose surface is `model_surface`) and
    /// `solids`.
    pub fn new(
        model: &TriangleMesh,
        model_surface: openchuck_path::MeshSurface,
        solids: Vec<Solid>,
    ) -> Self {
        let mut mesh = model.clone();
        let model_triangles = mesh.triangles.len();
        let mut ranges = Vec::with_capacity(solids.len());
        for solid in &solids {
            let offset = u32::try_from(mesh.vertices.len()).unwrap_or(u32::MAX);
            let part = solid.mesh(TARGET_SEGMENTS);
            let first = mesh.triangles.len();
            mesh.vertices.extend(part.vertices);
            mesh.triangles.extend(
                part.triangles
                    .iter()
                    .map(|t| t.map(|i| i.saturating_add(offset))),
            );
            ranges.push(first..mesh.triangles.len());
        }
        let mut target = Self {
            mesh,
            model_triangles,
            solids,
            ranges,
            model: Some(model_surface),
            covered: Vec::new(),
        };
        for t in 0..target.mesh.triangles.len() {
            let Some([a, b, c]) = target.mesh.triangle(t) else {
                continue;
            };
            let Some(normal) = unit_normal(a, b, c) else {
                continue;
            };
            let centroid = Point3::new(
                (a.x + b.x + c.x) / 3.0,
                (a.y + b.y + c.y) / 3.0,
                (a.z + b.z + c.z) / 3.0,
            );
            if target.covered(t, centroid, normal)
                && let Some(slot) = target.mesh.triangles.get_mut(t)
            {
                let original = *slot;
                let v = slot[0];
                *slot = [v, v, v];
                if t < model_triangles {
                    target.covered.push((t, original));
                }
            }
        }
        target
    }

    /// What a sample at `point` on triangle `triangle`, of outward unit
    /// normal `normal`, lies on: inside the union (under a tab, or where a
    /// tab meets a held region) wherever another part holds it, else the
    /// face of a held region or tab, else the part (decision 0194). Decided
    /// at each sample, so a large triangle partly under a tab, kept by its
    /// centroid, takes no part where it is covered.
    pub fn classify(&self, triangle: usize, point: Point3, normal: Vec3) -> SampleOn {
        if self.covered(triangle, point, normal) {
            SampleOn::Inside
        } else if triangle < self.model_triangles {
            SampleOn::Part
        } else {
            SampleOn::Workholding
        }
    }

    /// Whether `point` on triangle `triangle` lies inside another part of the
    /// union: strictly inside it, or on its surface with that surface facing
    /// the triangle's own.
    fn covered(&self, triangle: usize, point: Point3, normal: Vec3) -> bool {
        // Which solid the triangle belongs to, so it is not tested against
        // itself.
        let own = self.ranges.iter().position(|r| r.contains(&triangle));
        let inside_solid = self.solids.iter().enumerate().any(|(i, s)| {
            own != Some(i) && inside(s.contains(point), s.project(point), point, normal)
        });
        let inside_model = own.is_some()
            && self.model.as_ref().is_some_and(|m| {
                m.project(point).is_some_and(|p| {
                    if p.point.distance(point) <= SURFACE_TOLERANCE {
                        p.normal.get().dot(normal) < -0.5
                    } else {
                        // Behind the nearest point's outward normal: inside.
                        (point - p.point).dot(p.normal.get()) < 0.0
                    }
                })
            });
        inside_solid || inside_model
    }
}

/// The outward unit normal of the triangle `a b c`, or `None` for a
/// degenerate one.
fn unit_normal(a: Point3, b: Point3, c: Point3) -> Option<Vec3> {
    let cross = (b - a).cross(c - a);
    let length = cross.length();
    if length.is_nan() || length <= 1e-18 {
        return None;
    }
    Some(cross * (1.0 / length))
}

/// The target the deviation report compares the stock with for `setup`: the
/// placed part's mesh alone when the setup holds nothing, else the
/// [`DeviationTarget`] over the part and the setup's solids. The part's own
/// triangles come first and keep their indices either way.
pub(crate) fn setup_deviation_target(
    setup: &openchuck_project::Setup,
    stock: Option<&openchuck_types::stock::Stock>,
    mesh: TriangleMesh,
) -> Result<DeviationTarget, AppError> {
    if setup.workholding.is_empty() {
        return Ok(DeviationTarget::part_only(mesh));
    }
    let part = openchuck_geom::part_extent(&mesh)
        .ok_or_else(|| refuse("the setup's part has no extent"))?;
    let solids = solids(&setup.workholding, stock, &part)?;
    let surface = openchuck_path::MeshSurface::new(&mesh)?;
    Ok(DeviationTarget::new(&mesh, surface, solids))
}

/// Whether a centroid is inside a part: strictly inside, or on the surface
/// with that surface's outward normal facing the triangle's own.
fn inside(
    contained: bool,
    nearest: Option<openchuck_path::surface::SurfacePoint>,
    centroid: Point3,
    normal: openchuck_types::geometry::Vec3,
) -> bool {
    if !contained {
        return false;
    }
    let Some(nearest) = nearest else {
        return true;
    };
    if nearest.point.distance(centroid) > SURFACE_TOLERANCE {
        return true;
    }
    nearest.normal.get().dot(normal) < -0.5
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use openchuck_types::geometry::Aabb;
    use openchuck_types::position::WorkFrame;
    use openchuck_types::workholding::{HeldRegion, TabEnd};

    /// CodeRabbit on #1058: every finding of a setup's list, the overlap of an
    /// automatic tab with one placed by hand too, writes X from the work zero.
    #[test]
    fn req_ui_25_an_overlap_finding_is_written_from_the_work_zero() {
        use openchuck_types::setup::SetupWarningKind as K;
        let kind = K::TabsOverlap {
            auto_tab: 1,
            hand_tab: 2,
            x: (12.0, 14.0),
        };
        let at_zero = super::finding_text(kind.clone(), WorkFrame::default());
        let moved = super::finding_text(kind, WorkFrame::new(10.0));
        assert!(at_zero.contains("12.000"), "{at_zero}");
        assert!(
            moved.contains("2.000") && moved.contains("4.000"),
            "{moved}"
        );
        assert!(!moved.contains("12.000"), "{moved}");
    }

    #[test]
    fn req_ui_25_a_new_zone_finding_warns_unless_named() {
        use openchuck_types::setup::SetupWarningKind as K;
        assert!(super::refuses(&K::TabOutsideEndZones {
            tab: 1,
            x: (0.0, 1.0)
        }));
        for kind in [
            K::AutoTabNoRoom {
                tab: 1,
                end: TabEnd::Head,
            },
            K::TabsOverlap {
                auto_tab: 1,
                hand_tab: 2,
                x: (0.0, 1.0),
            },
            K::NoStock,
            K::PartOutsideStock,
        ] {
            assert!(!super::refuses(&kind), "{kind:?} only warns");
        }
        assert_eq!(
            super::finding_tab(&K::TabsOverlap {
                auto_tab: 2,
                hand_tab: 1,
                x: (0.0, 1.0)
            }),
            Some(1)
        );
    }

    fn part(lo: f64, hi: f64) -> PartExtent {
        PartExtent {
            bounds: Aabb {
                min: Point3::new(lo, -8.0, -8.0),
                max: Point3::new(hi, 8.0, 8.0),
            },
            radius: Millimetres(8.0),
        }
    }

    /// A part of radius 8 over the extent `part` (the mesh the notes read).
    fn cylinder_part(part: &PartExtent) -> TriangleMesh {
        crate::tab_section::fixtures::prism(
            part.bounds.min.x,
            part.bounds.max.x,
            8.0,
            8.0,
            (0.0, 0.0),
            180,
        )
    }

    /// The tab-length notes with every tab counted, work zero 0, on a
    /// cylindrical part of radius 8 over `part`.
    fn tab_notes(w: &Workholding, stock: Option<&Stock>, part: &PartExtent, d: f64) -> Vec<String> {
        tab_length_notes_where(
            w,
            stock,
            part,
            &cylinder_part(part),
            openchuck_types::position::WorkFrame::default(),
            d,
            &|_| true,
        )
    }

    /// The first note of a tab shorter than a tool `d` wide, on every tab
    /// (decision 0494 item 1; information since decision 0733).
    fn short_warning(
        w: &Workholding,
        stock: Option<&Stock>,
        part: &PartExtent,
        d: f64,
    ) -> Option<String> {
        tab_notes(w, stock, part, d).into_iter().next()
    }

    fn stock() -> Stock {
        Stock::Cylinder {
            diameter: Millimetres(30.0),
            length: Millimetres(100.0),
            x_start: Millimetres(0.0),
        }
    }

    #[test]
    fn req_set_09_req_op_21_solids_follow_the_setup() {
        let w = Workholding {
            start: Some(HeldRegion {
                length: Millimetres(15.0),
                diameter: Some(Millimetres(20.0)),
            }),
            end: None,
            tabs: vec![
                Tab {
                    auto: None,
                    x_start: Millimetres(80.0),
                    length: Millimetres(6.0),
                    shape: TabShape::Cylinder {
                        diameter: Millimetres(6.0),
                    },
                    layout: TabLayout::OnAxis,
                },
                Tab {
                    auto: None,
                    x_start: Millimetres(90.0),
                    length: Millimetres(5.0),
                    shape: TabShape::Frustum {
                        start_diameter: Millimetres(4.0),
                        end_diameter: Millimetres(2.0),
                    },
                    layout: TabLayout::AroundAxis {
                        count: 3,
                        start_angle: openchuck_types::units::Degrees(90.0),
                        radial_offset: Millimetres(8.0),
                    },
                },
            ],
        };
        let solids = solids(&w, Some(&stock()), &part(20.0, 78.0)).unwrap();
        // One held region, one tab on the axis, three tabs around it.
        assert_eq!(solids.len(), 5);
        assert!((solids[0].volume() - std::f64::consts::PI * 100.0 * 15.0).abs() < 1e-9);
        // The first tab around the axis is at 90 degrees: +Z.
        let c = solids[2].base();
        assert!(c.y.abs() < 1e-9 && (c.z - 8.0).abs() < 1e-9, "{c:?}");
        assert!(Workholding::default().is_empty());
        assert!(
            super::solids(&Workholding::default(), None, &part(0.0, 1.0))
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn req_set_09_a_held_region_is_its_holding_diameter_else_the_stock_section() {
        // The owner's rule (decision 0160): a holding diameter gives a
        // cylinder on any stock; without one the held region is the stock's
        // own section over the gripped length.
        let boxed = Stock::Box {
            bounds: Aabb {
                min: Point3::new(0.0, -15.0, -12.0),
                max: Point3::new(100.0, 15.0, 12.0),
            },
        };
        let w = Workholding {
            start: Some(HeldRegion {
                length: Millimetres(5.0),
                diameter: Some(Millimetres(20.0)),
            }),
            end: Some(HeldRegion {
                length: Millimetres(8.0),
                diameter: None,
            }),
            ..Workholding::default()
        };
        let held = solids(&w, Some(&boxed), &part(10.0, 90.0)).unwrap();
        assert_eq!(held[0].as_cuboid(), None);
        assert!((held[0].base_radius() - 10.0).abs() < 1e-12);
        assert_eq!((held[0].base().x, held[0].top().x), (0.0, 5.0));
        assert_eq!(
            held[1].as_cuboid(),
            Some(Aabb {
                min: Point3::new(92.0, -15.0, -12.0),
                max: Point3::new(100.0, 15.0, 12.0),
            })
        );
        // A holding diameter wider than the box's smaller side is refused.
        let wide = Workholding {
            start: Some(HeldRegion {
                length: Millimetres(5.0),
                diameter: Some(Millimetres(25.0)),
            }),
            ..Workholding::default()
        };
        let error = solids(&wide, Some(&boxed), &part(10.0, 90.0)).unwrap_err();
        assert!(error.to_string().contains("smaller side"), "{error}");
        // Round stock: the holding diameter, else the stock's diameter.
        let round = solids(&w, Some(&stock()), &part(10.0, 90.0)).unwrap();
        assert_eq!(round[0].as_cuboid(), None);
        assert!((round[0].base_radius() - 10.0).abs() < 1e-12);
        assert_eq!(round[1].as_cuboid(), None);
    }

    /// The triangles of the part in [`owners_layout`]: 24 segments of two
    /// side triangles and two end-face triangles.
    const OWNERS_MODEL: usize = 96;

    /// The owner's layout in blisk_glitchy_generating (issue 248): box
    /// stock held 5 mm at its start by its own section, a tab of diameter
    /// 10 from X 5 to 10, and a part of radius 20 from X 10, whose end faces
    /// are fans of large triangles.
    fn owners_layout() -> DeviationTarget {
        layout_with_tab(5.0, 5.0, None)
    }

    /// [`owners_layout`] with the tab stored at `x_start` and `length`, and
    /// `auto` set or not.
    fn layout_with_tab(x_start: f64, length: f64, auto: Option<TabEnd>) -> DeviationTarget {
        let mesh = openchuck_testkit::parts::revolve(&[(10.0, 20.0), (60.0, 20.0)], 24);
        let boxed = Stock::Box {
            bounds: Aabb {
                min: Point3::new(0.0, -21.0, -20.0),
                max: Point3::new(60.0, 21.0, 20.0),
            },
        };
        let w = Workholding {
            start: Some(HeldRegion {
                length: Millimetres(5.0),
                diameter: None,
            }),
            end: None,
            tabs: vec![Tab {
                x_start: Millimetres(x_start),
                length: Millimetres(length),
                shape: TabShape::Cylinder {
                    diameter: Millimetres(10.0),
                },
                layout: TabLayout::OnAxis,
                auto,
            }],
        };
        let extent = openchuck_geom::part_extent(&mesh).unwrap();
        let solids = solids(&w, Some(&boxed), &extent).unwrap();
        let surface = openchuck_path::MeshSurface::new(&mesh).unwrap();
        DeviationTarget::new(&mesh, surface, solids)
    }

    /// The first triangle of `target` whose centroid satisfies `pick`.
    fn triangle_at(target: &DeviationTarget, pick: impl Fn(Point3) -> bool) -> usize {
        (0..target.mesh.triangles.len())
            .find(|&t| {
                target.mesh.triangle(t).is_some_and(|[a, b, c]| {
                    unit_normal(a, b, c).is_some()
                        && pick(Point3::new(
                            (a.x + b.x + c.x) / 3.0,
                            (a.y + b.y + c.y) / 3.0,
                            (a.z + b.z + c.z) / 3.0,
                        ))
                })
            })
            .unwrap()
    }

    #[test]
    fn req_sim_05_req_op_21_req_set_09_each_sample_says_what_it_lies_on() {
        // Decision 0194: whether a sample is on the part, on the face of a
        // held region or tab, or inside the finished part (under a tab) is
        // decided at the sample, not at its triangle's centre.
        let target = owners_layout();
        let minus_x = Vec3::new(-1.0, 0.0, 0.0);
        let plus_x = Vec3::new(1.0, 0.0, 0.0);
        // The part's end face at X 10: its fan triangles reach the axis, but
        // their centres lie at two thirds of the radius, outside the tab, so
        // they are kept whole.
        let face = triangle_at(&target, |c| (c.x - 10.0).abs() < 1e-9);
        assert!(face < OWNERS_MODEL);
        assert_eq!(
            target.classify(face, Point3::new(10.0, 1.0, 0.5), minus_x),
            SampleOn::Inside,
            "under the tab"
        );
        assert_eq!(
            target.classify(face, Point3::new(10.0, 12.0, 0.0), minus_x),
            SampleOn::Part,
            "beside the tab"
        );
        // The held region's face at X 5 under the tab is inside too; beside
        // it, it is the held region's own face.
        let held = triangle_at(&target, |c| (c.x - 5.0).abs() < 1e-9);
        assert!((OWNERS_MODEL..OWNERS_MODEL + 12).contains(&held), "{held}");
        assert_eq!(
            target.classify(held, Point3::new(5.0, 2.0, 1.0), plus_x),
            SampleOn::Inside
        );
        assert_eq!(
            target.classify(held, Point3::new(5.0, 15.0, 15.0), plus_x),
            SampleOn::Workholding
        );
        // The tab's wall is its own face.
        let wall = triangle_at(&target, |c| {
            c.x > 5.5 && c.x < 9.5 && (c.y.hypot(c.z) - 5.0).abs() < 0.1
        });
        assert_eq!(
            target.classify(wall, Point3::new(7.5, 0.0, 5.0), Vec3::new(0.0, 0.0, 1.0)),
            SampleOn::Workholding
        );
    }

    #[test]
    fn req_sim_05_req_set_09_a_held_length_of_an_imported_blank_is_compared_as_the_blank() {
        // Decision record 0748 item 5: a held region of imported stock is
        // the blank itself over the gripped length. On a round blank the
        // target's held region is round: it has a face where the blank has
        // material and nothing in the corner of the box round it.
        let mesh = openchuck_testkit::parts::revolve(&[(10.0, 15.0), (60.0, 15.0)], 24);
        let blank = Stock::Imported {
            mesh: openchuck_testkit::parts::revolve(&[(0.0, 20.0), (60.0, 20.0)], 48),
        };
        let w = Workholding {
            start: Some(HeldRegion {
                length: Millimetres(5.0),
                diameter: None,
            }),
            end: None,
            tabs: Vec::new(),
        };
        let extent = openchuck_geom::part_extent(&mesh).unwrap();
        let solids = solids(&w, Some(&blank), &extent).unwrap();
        assert_eq!(solids.len(), 1);
        assert!(solids[0].as_mesh().is_some());
        assert!(solids[0].contains(Point3::new(2.5, 17.0, 0.0)));
        assert!(!solids[0].contains(Point3::new(2.5, 19.0, 19.0)));
        // A 48-sided section of radius 20 over 5 mm.
        let section = 24.0 * 400.0 * (std::f64::consts::TAU / 48.0).sin();
        assert!((solids[0].volume() - 5.0 * section).abs() < 1e-6);

        let surface = openchuck_path::MeshSurface::new(&mesh).unwrap();
        let target = DeviationTarget::new(&mesh, surface, solids);
        let plus_x = Vec3::new(1.0, 0.0, 0.0);
        // Every triangle of the held region lies within the blank's radius.
        for t in mesh.triangles.len()..target.mesh.triangles.len() {
            let [a, b, c] = target.mesh.triangle(t).unwrap();
            for p in [a, b, c] {
                assert!(p.y.hypot(p.z) <= 20.0 + 1e-9, "{p:?}");
            }
        }
        let held = triangle_at(&target, |c| {
            (c.x - 5.0).abs() < 1e-9 && c.y.hypot(c.z) > 16.0
        });
        assert!(held >= mesh.triangles.len(), "{held}");
        assert_eq!(
            target.classify(held, Point3::new(5.0, 17.0, 0.0), plus_x),
            SampleOn::Workholding
        );
        // The part's own samples are never affected.
        let face = triangle_at(&target, |c| (c.x - 10.0).abs() < 1e-9);
        assert_eq!(
            target.classify(face, Point3::new(10.0, 12.0, 0.0), -plus_x),
            SampleOn::Part
        );
    }

    #[test]
    fn req_sim_05_req_op_21_an_automatic_tab_is_compared_where_it_is_resolved() {
        // Decision 0202: an automatic tab's stored place is not where it is;
        // the target holds the tab where the part, the stock and the held
        // region put it, X 5 to 10 at the head, as in the owner's layout.
        let target = layout_with_tab(40.0, 2.0, Some(TabEnd::Head));
        let face = triangle_at(&target, |c| (c.x - 10.0).abs() < 1e-9);
        assert_eq!(
            target.classify(face, Point3::new(10.0, 1.0, 0.5), Vec3::new(-1.0, 0.0, 0.0)),
            SampleOn::Inside,
            "under the resolved tab"
        );
        let wall = triangle_at(&target, |c| {
            c.x > 5.5 && c.x < 9.5 && (c.y.hypot(c.z) - 5.0).abs() < 0.1
        });
        assert_eq!(
            target.classify(wall, Point3::new(7.5, 0.0, 5.0), Vec3::new(0.0, 0.0, 1.0)),
            SampleOn::Workholding
        );
        // Nothing is left at the stored place, X 40 to 42, inside the part.
        assert!(
            (0..target.mesh.triangles.len())
                .filter_map(|t| target.mesh.triangle(t))
                .all(|[a, b, c]| [a, b, c]
                    .iter()
                    .all(|p| p.x < 39.0 || p.x > 43.0 || p.y.hypot(p.z) > 19.0)),
        );
    }

    #[test]
    fn req_sim_05_req_op_21_a_tab_after_a_box_held_region_is_tested_against_it() {
        // A held region of a box section has 12 triangles, not the 384 of a
        // round solid; the tab after it was taken as part of the box, never
        // tested against it, so its end face, buried in the held region's
        // face at X 5, was sampled as a surface of the finished part.
        let target = owners_layout();
        let ends: Vec<usize> = (0..target.mesh.triangles.len())
            .filter(|&t| {
                t >= OWNERS_MODEL + 12
                    && target
                        .mesh
                        .triangle(t)
                        .is_some_and(|[a, b, c]| [a, b, c].iter().all(|p| (p.x - 5.0).abs() < 1e-9))
            })
            .collect();
        // The tab's whole end disc at X 5 is dropped from the target.
        assert_eq!(ends.len(), 96);
        assert!(ends.iter().all(|&t| {
            target
                .mesh
                .triangles
                .get(t)
                .is_some_and(|[a, b, c]| a == b && b == c)
        }));
    }

    #[test]
    fn req_sim_05_the_reach_bodies_give_back_the_whole_part_under_a_tab() {
        // Issue 478: the part's triangles under a tab take no samples, so the
        // target turns them degenerate; the closed bodies the reach of the
        // material left is cast against must still be the whole part, and
        // each held region and tab.
        let mesh = openchuck_testkit::parts::revolve(&[(10.0, 20.0), (60.0, 20.0)], 24);
        let boxed = Stock::Box {
            bounds: Aabb {
                min: Point3::new(0.0, -21.0, -20.0),
                max: Point3::new(60.0, 21.0, 20.0),
            },
        };
        let w = Workholding {
            start: Some(HeldRegion {
                length: Millimetres(5.0),
                diameter: None,
            }),
            end: None,
            tabs: vec![Tab {
                x_start: Millimetres(5.0),
                length: Millimetres(5.0),
                // Wide enough to cover the centres of the end face's fan.
                shape: TabShape::Cylinder {
                    diameter: Millimetres(30.0),
                },
                layout: TabLayout::OnAxis,
                auto: None,
            }],
        };
        let extent = openchuck_geom::part_extent(&mesh).unwrap();
        let solids = solids(&w, Some(&boxed), &extent).unwrap();
        let count = solids.len();
        let surface = openchuck_path::MeshSurface::new(&mesh).unwrap();
        let target = DeviationTarget::new(&mesh, surface, solids);
        let covered = (0..mesh.triangles.len())
            .filter(|&t| {
                target
                    .mesh
                    .triangles
                    .get(t)
                    .is_some_and(|[a, b, c]| a == b && b == c)
            })
            .count();
        assert!(covered > 0, "the end face under the tab takes no samples");
        let bodies = target.bodies();
        assert_eq!(bodies.len(), 1 + count);
        assert_eq!(bodies[0].triangles, mesh.triangles);
        for body in &bodies {
            body.validate().unwrap();
        }
        // The part alone has one body, itself.
        let alone = DeviationTarget::part_only(mesh.clone()).bodies();
        assert_eq!(alone.len(), 1);
        assert_eq!(alone[0].triangles, mesh.triangles);
    }

    fn tab_of(length: f64, shape: TabShape, layout: TabLayout) -> Workholding {
        Workholding {
            tabs: vec![Tab {
                auto: None,
                x_start: Millimetres(80.0),
                length: Millimetres(length),
                shape,
                layout,
            }],
            ..Workholding::default()
        }
    }

    /// A pose with its tip at model `x`, `height` above the rotary axis
    /// along the tool axis, at A 0 with the tool along +Z.
    fn pose(x: f64, height: f64) -> openchuck_types::ir::ToolPose {
        openchuck_types::ir::ToolPose {
            tip: Point3::new(x, 0.0, height),
            axis: UnitVec3::new(Vec3::new(0.0, 0.0, 1.0)).unwrap(),
            a: openchuck_types::units::Degrees(0.0),
        }
    }

    /// A path from `start` through `moves`, each a pose and whether it is
    /// fed.
    fn group(
        start: openchuck_types::ir::ToolPose,
        moves: &[(openchuck_types::ir::ToolPose, bool)],
    ) -> openchuck_types::ir::ToolpathGroup {
        use openchuck_types::ir::{MoveKind, Segment, ToolpathGroup};
        ToolpathGroup {
            start,
            segments: moves
                .iter()
                .map(|&(end, fed)| Segment {
                    kind: if fed {
                        MoveKind::Cutting
                    } else {
                        MoveKind::Rapid
                    },
                    end,
                    contact_feed: None,
                    duration: openchuck_types::units::Seconds(0.0),
                    contact_length: Millimetres(0.0),
                })
                .collect(),
            rotary_reset_after: Vec::new(),
            tags: openchuck_types::ir::PathTags {
                operation: String::new(),
                setup: String::new(),
                tool: String::new(),
            },
        }
    }

    /// Issue #548: a tab on the axis 6 mm across (radius 3) from X 80 to 84,
    /// and a tool whose largest radius is 3. A path touches the tab only
    /// where a fed move's tip comes within the tool's radius of it along X
    /// and no higher above the axis than the tab's farthest radius: the
    /// tool's body is above its tip, and the tab is within 3 mm of the axis.
    #[test]
    fn req_op_21_a_path_reaches_a_tab_only_within_the_tool_and_the_tab() {
        let w = tab_of(
            4.0,
            TabShape::Cylinder {
                diameter: Millimetres(6.0),
            },
            TabLayout::OnAxis,
        );
        let tab = &w.tabs[0];
        let reaches = |moves: &[(openchuck_types::ir::ToolPose, bool)]| {
            path_reaches_tab(&group(pose(20.0, 10.0), moves), tab, 3.0)
        };
        // Finishing the part's side, 10 mm from the axis, right over the tab:
        // the tool never comes down to it.
        assert!(!reaches(&[
            (pose(70.0, 10.0), true),
            (pose(84.0, 10.0), true)
        ]));
        // A plunge, from a rapid above, down to the tab's top beside it within
        // the tool's radius: touches.
        let plunge = |x: f64, h: f64| reaches(&[(pose(x, 20.0), false), (pose(x, h), true)]);
        assert!(plunge(77.1, 3.0));
        assert!(plunge(86.9, 3.0));
        // Past the tool's radius along X, even at the axis: it does not.
        assert!(!plunge(76.9, 0.0));
        assert!(!plunge(87.1, 0.0));
        // Over the tab but above its top: it does not.
        assert!(!plunge(82.0, 3.1));
        // A fed move across the tab, low, from one side to the other, though
        // neither end is within reach: touches.
        assert!(reaches(&[
            (pose(60.0, 2.0), true),
            (pose(100.0, 2.0), true)
        ]));
        // A rapid is not a cut.
        assert!(!reaches(&[(pose(82.0, 2.0), false)]));
        // A fed move from where a rapid left the tool is read from there.
        assert!(reaches(&[
            (pose(82.0, 20.0), false),
            (pose(82.0, 2.0), true)
        ]));
        // A tab around the axis reaches its offset plus its radius.
        let around = tab_of(
            4.0,
            TabShape::Cylinder {
                diameter: Millimetres(2.0),
            },
            TabLayout::AroundAxis {
                count: 3,
                start_angle: openchuck_types::units::Degrees(0.0),
                radial_offset: Millimetres(6.0),
            },
        );
        let g = group(pose(82.0, 20.0), &[(pose(82.0, 6.9), true)]);
        assert!(path_reaches_tab(&g, &around.tabs[0], 3.0));
        let g = group(pose(82.0, 20.0), &[(pose(82.0, 7.1), true)]);
        assert!(!path_reaches_tab(&g, &around.tabs[0], 3.0));
    }

    /// Issue #548 (amends decision 0494 item 2, decision 0523): the tabs an
    /// operation's check reads are chosen by `counts`. A tab shorter than the
    /// tool that it leaves out is not warned of; one it keeps still is, with
    /// the same words; and with every tab counted (an operation with no
    /// region) the check is as before.
    #[test]
    fn req_op_21_a_tab_the_operation_cannot_touch_is_not_warned_of() {
        let w = tab_of(
            3.0,
            TabShape::Cylinder {
                diameter: Millimetres(12.0),
            },
            TabLayout::OnAxis,
        );
        let part = part(20.0, 78.0);
        let none = |_: &Tab| false;
        let all = |_: &Tab| true;
        let mesh = cylinder_part(&part);
        let frame = openchuck_types::position::WorkFrame::default();
        let notes = |counts: &dyn Fn(&Tab) -> bool| {
            tab_length_notes_where(&w, Some(&stock()), &part, &mesh, frame, 4.0, counts)
        };
        assert!(notes(&none).is_empty());
        let text = notes(&all).join("\n");
        assert!(
            text.contains("tab 1 (X 80.000 to 83.000) is 3.000 mm long along X"),
            "{text}"
        );
        assert!(
            text.contains("shorter than the tool is wide (4.000 mm)"),
            "{text}"
        );
        // A tab outside the end zones is left out the same way.
        let mut stray = w.clone();
        stray.tabs[0].x_start = Millimetres(40.0);
        stray.tabs[0].length = Millimetres(5.0);
        assert!(
            check_for_tool_where(&stray, Some(&stock()), &part, WorkFrame::default(), &none)
                .is_ok()
        );
        let text = check_for_tool_where(&stray, Some(&stock()), &part, WorkFrame::default(), &all)
            .unwrap_err()
            .to_string();
        assert!(
            text.contains("is not wholly in the head or the tail zone"),
            "{text}"
        );
    }

    /// OP-21, decision 0494 (amends 0035 item 6): the tab's length along X is
    /// compared with the tool's diameter, not the tab's diameter. A wide tab
    /// that is shorter than the tool is warned of (a refusal before decision
    /// 0523).
    #[test]
    fn req_op_21_a_tab_shorter_than_the_tool_is_warned_of_whatever_its_diameter() {
        let w = tab_of(
            3.0,
            TabShape::Cylinder {
                diameter: Millimetres(12.0),
            },
            TabLayout::OnAxis,
        );
        let part = part(20.0, 78.0);
        assert!(short_warning(&w, Some(&stock()), &part, 3.0).is_none());
        let error = short_warning(&w, Some(&stock()), &part, 4.0).unwrap();
        let text = error.to_string();
        assert!(text.contains("3.000 mm long along X"), "{text}");
        assert!(
            text.contains("shorter than the tool is wide (4.000 mm)"),
            "{text}"
        );
        assert!(!text.contains("across"), "{text}");
    }

    /// The notes for `w` on `mesh` (a part over `extent`) for a tool `d` wide,
    /// every tab counted, in a work frame zeroed at `zero`.
    fn notes_on(
        w: &Workholding,
        extent: &PartExtent,
        mesh: &TriangleMesh,
        zero: f64,
        d: f64,
    ) -> Vec<String> {
        tab_length_notes_where(
            w,
            Some(&stock()),
            extent,
            mesh,
            openchuck_types::position::WorkFrame::new(zero),
            d,
            &|_| true,
        )
    }

    fn cylinder_tab(length: f64, diameter: f64) -> Workholding {
        tab_of(
            length,
            TabShape::Cylinder {
                diameter: Millimetres(diameter),
            },
            TabLayout::OnAxis,
        )
    }

    /// Issue 848, decision 0733 (lane WORKHOLD-TABS): a short tab that the part
    /// and the held end stand beside all round the turn boxes the tool in; the
    /// note says so, gives the real gap and the collar, in the work frame, and
    /// is information that asks for no acknowledgement.
    #[test]
    fn req_op_21_a_short_tab_the_part_stands_beside_all_round_boxes_the_tool_in() {
        let extent = part(20.0, 78.0);
        let mesh = cylinder_part(&extent);
        // A 6 mm tab (radius 3) at X 80 to 83, the part 8 mm in radius; a
        // work zero of 10 mm, so the tab is at work X 70 to 73.
        let found = notes_on(&cylinder_tab(3.0, 6.0), &extent, &mesh, 10.0, 4.0);
        assert_eq!(found.len(), 1, "{found:?}");
        let text = &found[0];
        for words in [
            "Tab length: tab 1 (X 70.000 to 73.000) is 3.000 mm long along X, shorter than the \
             tool is wide (4.000 mm)",
            "stand beside it all round the turn, so the tool is boxed in",
            "A collar of stock about 3.000 mm wide may be left",
            "The path was made: check it before running it",
            "Use a smaller tool, or make the tab longer",
        ] {
            assert!(text.contains(words), "{words:?} not in {text:?}");
        }
        assert!(!text.contains("X 80"), "setup X leaked: {text}");
    }

    /// Issue 848: a cone's point ends at the tab. The part at the tab's face is
    /// narrower than the tab, so the tool has the whole part side open: not
    /// boxed in, only a collar of stock; the words say so and never say boxed.
    #[test]
    fn req_op_21_a_tab_the_part_is_narrower_than_does_not_box_the_tool_in() {
        let extent = part(20.0, 78.0);
        // A cone from 8 mm radius at X 20 to a 0.5 mm point at X 78.
        let cone = crate::tab_section::fixtures::prism(20.0, 78.0, 8.0, 0.5, (0.0, 0.0), 180);
        let found = notes_on(&cylinder_tab(0.012, 6.0), &extent, &cone, 0.0, 3.175);
        assert_eq!(found.len(), 1, "{found:?}");
        let text = &found[0];
        for words in [
            "tab 1 (X 80.000 to 80.012) is 0.012 mm long along X, shorter than the tool is wide \
             (3.175 mm)",
            "The part is narrower than the tab there, so the tool is not boxed in",
            "a collar of stock about 0.012 mm wide may be left beside the tab",
            "The path was made: check it before running it",
        ] {
            assert!(text.contains(words), "{words:?} not in {text:?}");
        }
        assert!(
            !text.contains("all round") && !text.contains("degrees"),
            "{text}"
        );
    }

    /// Issue 848, OI-2301 (decision 0733): the Workholding section's own note
    /// for a short tab is judged by where the tool is boxed in, as the
    /// operation's note is: where the part is narrower than the tab it does not
    /// advise a smaller tool, says no tool is boxed in, and names the tool and
    /// its operation and the tab's row.
    #[test]
    fn req_op_21_the_workholding_note_for_a_tab_the_part_is_narrower_than_is_not_boxed() {
        let extent = part(20.0, 78.0);
        let cone = crate::tab_section::fixtures::prism(20.0, 78.0, 8.0, 0.5, (0.0, 0.0), 180);
        let tools = [SetupTool {
            tool: "T1 O-flute".into(),
            diameter: 3.175,
            reach: 1.6,
            operation: "1 Rough".into(),
        }];
        let found = tab_length_findings(
            &cylinder_tab(0.012, 6.0),
            Some(&stock()),
            &extent,
            &cone,
            WorkFrame::default(),
            &tools,
        );
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].tab, Some(0));
        assert!(!found[0].refuses);
        let text = &found[0].text;
        for words in [
            "Tab 1 (X 80.000 to 80.012) is 0.012 mm long along X, shorter than the tool \
             T1 O-flute (3.175 mm) of 1 Rough",
            "The part is narrower than the tab there, so the tool is not boxed in",
            "a collar of stock about 0.012 mm wide may be left beside the tab",
        ] {
            assert!(text.contains(words), "{words:?} not in {text:?}");
        }
        assert!(
            !text.contains("Make the tab longer")
                && !text.contains("Tab length:")
                && !text.contains("The path was made"),
            "{text}"
        );
    }

    /// OI-2301: where the part does stand beside the tab all round, the
    /// section's note says the tool is boxed in and gives the advice; two
    /// tools of one width in two operations give one note per tool, and a
    /// tool the tab is long enough for gives none.
    #[test]
    fn req_op_21_the_workholding_note_for_a_boxed_in_tab_advises_and_names_each_tool() {
        let extent = part(20.0, 78.0);
        let mesh = cylinder_part(&extent);
        let tool = |name: &str, diameter: f64, operation: &str| SetupTool {
            tool: name.into(),
            diameter,
            reach: 1.0,
            operation: operation.into(),
        };
        let tools = [
            tool("T1 Flat", 4.0, "1 Rough"),
            tool("T2 Ball", 5.0, "2 Finish"),
            tool("T3 Fine", 2.0, "3 Detail"),
        ];
        let found = tab_length_findings(
            &cylinder_tab(3.0, 6.0),
            Some(&stock()),
            &extent,
            &mesh,
            WorkFrame::default(),
            &tools,
        );
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(found[0].text.contains("T1 Flat (4.000 mm) of 1 Rough"));
        assert!(found[1].text.contains("T2 Ball (5.000 mm) of 2 Finish"));
        for f in &found {
            assert!(f.text.contains("so the tool is boxed in"), "{f}");
            assert!(
                f.text
                    .contains("Use a smaller tool, or make the tab longer")
            );
            assert!(!f.text.contains("safe"), "{f}");
            assert!(!f.text.contains("The path was made"), "{f}");
        }
    }

    /// OI-2301: with no part mesh to judge by, the section's note says only
    /// what holds anyway and does not tell the user the tool cannot cut.
    #[test]
    fn req_op_21_the_note_without_the_part_does_not_claim_the_tool_is_boxed_in() {
        let note =
            narrow_tab_note(&cylinder_tab(3.0, 6.0), 4.5, "T1 Flat", "1 Rough", &[]).unwrap();
        assert!(
            note.text.starts_with(
                "Tab 1 is 3.000 mm long along X, shorter than the tool T1 Flat (4.500 mm) of \
                 1 Rough."
            ),
            "{note}"
        );
        assert!(!note.text.contains("Make the tab longer or use"), "{note}");
        assert!(
            note.text
                .contains("Where the held end and the part both stand")
        );
    }

    /// CodeRabbit on #1056 (issue #1085, item 1): a read of the part for the
    /// tabs that fails is told, not taken for "every tab holds".
    #[test]
    fn req_nfr_07_a_failed_read_for_the_tabs_is_a_note_not_an_empty_answer() {
        let failed = || Err(AppError::UnknownSetup("S".to_owned()));
        let (tabs, note) = super::unheld_or_note(failed(), "Setup 1", true);
        assert!(tabs.is_empty());
        let note = note.expect("a note");
        assert!(
            note.contains("Setup 1") && note.contains("not looked for"),
            "{note}"
        );
        // The first read had failed too: its own note says so, once.
        assert_eq!(
            super::unheld_or_note(failed(), "Setup 1", false),
            (Vec::new(), None)
        );
        // A read that worked adds nothing, with or without tabs found.
        let found = vec!["tab 1 holds nothing".to_owned()];
        assert_eq!(
            super::unheld_or_note(Ok(found.clone()), "Setup 1", true),
            (found, None)
        );
    }

    /// CodeRabbit on #1056 (issue #1085, item 5): a tiny tab disc far from the
    /// axis lies between the midpoints of two one-degree bins, so a count that
    /// tests each bin's midpoint finds it in no sector at all. A 0.1 mm tab
    /// 10 mm out, at 0 degrees, covers about half a degree either side of
    /// the ray it lies on, which is the edge between bins 359 and 0; the part
    /// that reaches 12 mm there boxes the tool in over it.
    #[test]
    fn req_op_21_a_tiny_tab_between_two_bin_midpoints_still_counts_its_sector() {
        let tab = tab_of(
            3.0,
            TabShape::Cylinder {
                diameter: Millimetres(0.1),
            },
            TabLayout::AroundAxis {
                count: 1,
                start_angle: openchuck_types::units::Degrees(0.0),
                radial_offset: Millimetres(10.0),
            },
        )
        .tabs[0];
        let reach = vec![12.0; crate::tab_section::BINS];
        let boxing = super::tab_boxing(&tab, 0.05, &reach, 3.0);
        assert!(boxing.sector >= 1, "{boxing:?}");
        assert_eq!(boxing.boxed, boxing.sector, "{boxing:?}");
    }

    /// Decision 0733: where only some angles of the part reach the tab, the
    /// note gives how many degrees of the turn the tool is boxed in over and
    /// says the rest is open.
    #[test]
    fn req_op_21_a_tab_the_part_reaches_over_part_of_the_turn_says_how_much() {
        let extent = part(20.0, 78.0);
        // A pin 6 mm in radius whose axis is 10 mm off the rotary axis: it
        // reaches 12 mm out (a 24 mm tab's radius) over about 60 degrees.
        let pin = crate::tab_section::fixtures::prism(20.0, 78.0, 6.0, 6.0, (10.0, 0.0), 360);
        let found = notes_on(&cylinder_tab(3.0, 24.0), &extent, &pin, 0.0, 4.0);
        assert_eq!(found.len(), 1, "{found:?}");
        let text = &found[0];
        assert!(
            text.contains("(the rest is open), so the tool is boxed in there"),
            "{text}"
        );
        assert!(
            text.contains("A collar of stock about 3.000 mm wide may be left over those angles")
        );
        let degrees: usize = text
            .split("over about ")
            .nth(1)
            .and_then(|rest| rest.split(' ').next())
            .and_then(|n| n.parse().ok())
            .unwrap_or_else(|| panic!("no degrees in {text}"));
        assert!((60..=100).contains(&degrees), "{degrees} degrees: {text}");
    }

    /// The head zone is judged the same way, at the part's low end.
    #[test]
    fn req_op_21_a_short_tab_in_the_head_zone_is_judged_at_the_parts_low_end() {
        let extent = part(20.0, 78.0);
        let mesh = cylinder_part(&extent);
        let mut w = cylinder_tab(3.0, 6.0);
        w.tabs[0].x_start = Millimetres(15.0);
        let found = notes_on(&w, &extent, &mesh, 0.0, 4.0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].contains("tab 1 (X 15.000 to 18.000)"), "{found:?}");
        assert!(found[0].contains("all round the turn"), "{found:?}");
        // A part that starts with a point has nothing at the tab's radius.
        let cone = crate::tab_section::fixtures::prism(20.0, 78.0, 0.5, 8.0, (0.0, 0.0), 180);
        let found = notes_on(&w, &extent, &cone, 0.0, 4.0);
        assert!(found[0].contains("not boxed in"), "{found:?}");
    }

    /// A tab at the very end of the stock has nothing past it: the tool can
    /// leave over the end, so it is not boxed in and nothing is said.
    #[test]
    fn req_op_21_a_short_tab_at_the_end_of_the_stock_is_not_reported() {
        let extent = part(20.0, 78.0);
        let mesh = cylinder_part(&extent);
        let mut w = cylinder_tab(3.0, 6.0);
        w.tabs[0].x_start = Millimetres(97.0);
        assert!(notes_on(&w, &extent, &mesh, 0.0, 4.0).is_empty());
    }

    /// Around-axis tabs are judged over the angles each covers: a tab 1 mm in
    /// radius at 3 mm out, and the part 8 mm in radius, is boxed in over the
    /// angles of its two discs and the rest is open.
    #[test]
    fn req_op_21_tabs_round_the_axis_are_judged_over_their_own_angles() {
        let extent = part(20.0, 78.0);
        let mesh = cylinder_part(&extent);
        let w = tab_of(
            3.0,
            TabShape::Cylinder {
                diameter: Millimetres(2.0),
            },
            TabLayout::AroundAxis {
                count: 2,
                start_angle: openchuck_types::units::Degrees(0.0),
                radial_offset: Millimetres(3.0),
            },
        );
        let found = notes_on(&w, &extent, &mesh, 0.0, 4.0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].contains("degrees of the turn (the rest is open)"),
            "{found:?}"
        );
        assert!(!found[0].contains("all round"), "{found:?}");
    }

    /// A tab at least as long as the tool says nothing, however the part
    /// stands, and the text never says the program is safe (NFR-12).
    #[test]
    fn req_op_21_req_nfr_12_a_long_enough_tab_says_nothing_and_the_note_claims_nothing() {
        let extent = part(20.0, 78.0);
        let mesh = cylinder_part(&extent);
        assert!(notes_on(&cylinder_tab(4.0, 6.0), &extent, &mesh, 0.0, 4.0).is_empty());
        let found = notes_on(&cylinder_tab(3.0, 6.0), &extent, &mesh, 0.0, 4.0);
        let text = found[0].to_lowercase();
        assert!(
            !text.contains("safe") && !text.contains("verified"),
            "{text}"
        );
    }

    fn unheld_on(
        w: &Workholding,
        extent: &PartExtent,
        mesh: &TriangleMesh,
        zero: f64,
    ) -> Vec<UnheldTab> {
        unheld_tabs(
            w,
            Some(&stock()),
            extent,
            mesh,
            openchuck_types::position::WorkFrame::new(zero),
        )
    }

    /// A pin 7.5 mm in radius whose axis is 10 mm off the rotary axis, the
    /// ends of the crankshaft of issue 834: its end face lies 2.5 to 17.5 mm
    /// from the axis.
    fn crank_pin() -> TriangleMesh {
        crate::tab_section::fixtures::prism(20.0, 78.0, 7.5, 7.5, (10.0, 0.0), 360)
    }

    /// Issue 963 (decision 0733): an on-axis tab narrower than the gap between
    /// the axis and an off-axis end misses it and holds nothing; the message
    /// gives the end, the tab's diameter and the part's nearest distance.
    #[test]
    fn req_op_21_req_set_09_an_on_axis_tab_narrower_than_an_off_axis_end_gap_holds_nothing() {
        let extent = part(20.0, 78.0);
        let mut w = cylinder_tab(3.0, 4.0);
        w.tabs[0].x_start = Millimetres(78.0);
        let found = unheld_on(&w, &extent, &crank_pin(), 0.0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].tab, 0);
        assert_eq!(
            found[0].text,
            "Tab 1 (diameter 4.000 mm) does not meet the part at its tail end: the part's \
             nearest point there is 2.500 mm from the axis, so the tab holds nothing there and \
             the part may drop or shift when it is cut free. Make the tab wider or move it."
        );
        // 8 mm across reaches 2.5 mm: it meets the end.
        w.tabs[0].shape = TabShape::Cylinder {
            diameter: Millimetres(8.0),
        };
        assert!(unheld_on(&w, &extent, &crank_pin(), 0.0).is_empty());
    }

    /// A part about the axis has its axis in the section: any tab on it meets.
    #[test]
    fn req_op_21_req_set_09_a_part_about_the_axis_is_met_by_any_tab_on_it() {
        let extent = part(20.0, 78.0);
        let mut w = cylinder_tab(3.0, 1.0);
        w.tabs[0].x_start = Millimetres(78.0);
        assert!(unheld_on(&w, &extent, &cylinder_part(&extent), 0.0).is_empty());
    }

    /// A tab short of the part's end, in the work frame, in either zone.
    #[test]
    fn req_op_21_req_set_09_a_tab_beyond_the_end_of_the_part_holds_nothing() {
        let extent = part(20.0, 78.0);
        let mesh = cylinder_part(&extent);
        // The tail tab at X 80 to 83; a work zero of 10 mm.
        let found = unheld_on(&cylinder_tab(3.0, 6.0), &extent, &mesh, 10.0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(
            found[0].text,
            "Tab 1 (X 70.000 to 73.000) does not meet the part: the part ends at X 68.000, so \
             the tab holds nothing and the part may drop or shift when it is cut free. Make \
             the tab longer or move it."
        );
        let mut head = cylinder_tab(2.0, 6.0);
        head.tabs[0].x_start = Millimetres(10.0);
        let found = unheld_on(&head, &extent, &mesh, 0.0);
        assert!(
            found[0].text.contains("the part starts at X 20.000"),
            "{found:?}"
        );
        // Touching the end is meeting it.
        head.tabs[0].x_start = Millimetres(18.0);
        assert!(unheld_on(&head, &extent, &mesh, 0.0).is_empty());
    }

    /// Tabs round the axis are judged by their discs: all missing is a
    /// finding, one meeting is none.
    #[test]
    fn req_op_21_req_set_09_tabs_round_the_axis_that_all_miss_are_told_of() {
        let extent = part(20.0, 78.0);
        let round = |offset: f64| {
            let mut w = tab_of(
                3.0,
                TabShape::Cylinder {
                    diameter: Millimetres(1.0),
                },
                TabLayout::AroundAxis {
                    count: 2,
                    start_angle: openchuck_types::units::Degrees(0.0),
                    radial_offset: Millimetres(offset),
                },
            );
            w.tabs[0].x_start = Millimetres(78.0);
            w
        };
        // The pin's face is 2.5 to 17.5 mm out along +Y. Discs at 1 mm out
        // (0.5 mm radius) stop 1.5 mm short of it.
        let found = unheld_on(&round(1.0), &extent, &crank_pin(), 0.0);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]
                .text
                .starts_with("Tab 1 (2 tabs round the axis, diameter 1.000 mm) does not meet the part at its tail end"),
            "{found:?}"
        );
        assert!(found[0].text.contains("1.000 mm short"), "{found:?}");
        // At 8 mm out one disc stands in the pin's face (the other, on the far
        // side, misses it): the tabs hold something.
        assert!(unheld_on(&round(8.0), &extent, &crank_pin(), 0.0).is_empty());
    }

    /// NFR-12: the finding never says the setup is safe, and a tab whose end
    /// has no section to judge (a plane that misses the part) is left out.
    #[test]
    fn req_nfr_12_req_op_21_the_unheld_tab_message_claims_nothing_and_a_missing_part_is_left_out() {
        let extent = part(20.0, 78.0);
        let mut w = cylinder_tab(3.0, 4.0);
        w.tabs[0].x_start = Millimetres(78.0);
        let text = unheld_on(&w, &extent, &crank_pin(), 0.0)[0]
            .text
            .to_lowercase();
        assert!(
            !text.contains("safe") && !text.contains("verified"),
            "{text}"
        );
        let elsewhere =
            crate::tab_section::fixtures::prism(200.0, 210.0, 7.5, 7.5, (10.0, 0.0), 90);
        assert!(unheld_on(&w, &extent, &elsewhere, 0.0).is_empty());
    }

    fn auto_head_tab(stored_length: f64) -> Workholding {
        Workholding {
            start: Some(HeldRegion {
                length: Millimetres(10.0),
                diameter: None,
            }),
            tabs: vec![Tab {
                auto: Some(TabEnd::Head),
                x_start: Millimetres(10.0),
                length: Millimetres(stored_length),
                shape: TabShape::Cylinder {
                    diameter: Millimetres(8.0),
                },
                layout: TabLayout::OnAxis,
            }],
            ..Workholding::default()
        }
    }

    fn one_ball_tool() -> [SetupTool; 1] {
        [SetupTool {
            tool: "T1 Ball".into(),
            diameter: 4.0,
            reach: 2.0,
            operation: "1 Rough".into(),
        }]
    }

    /// OP-21, decision 0202 item 3 and decision 0494: an automatic tab is
    /// compared with the tool where it is now, not at the length it was last
    /// applied with. Stored 8 mm long; the part now starts at X 12, so the
    /// head gap is 2 mm and a 4 mm tool does not fit: warned of when generating
    /// and found by the checks.
    #[test]
    fn req_op_21_an_automatic_tab_that_shrank_is_warned_of_at_its_resolved_length() {
        let shrunk = auto_head_tab(8.0);
        let near = part(12.0, 70.0);
        let error = short_warning(&shrunk, Some(&stock()), &near, 4.0).unwrap();
        assert!(
            error.to_string().contains("2.000 mm long along X"),
            "{error}"
        );
        let notes = narrow_findings(&shrunk, Some(&stock()), Some(&near), &one_ball_tool());
        assert_eq!(notes.len(), 1);
        assert!(notes[0].text.contains("2.000 mm long along X"), "{notes:?}");
    }

    /// The other way: stored 2 mm long; the part now starts at X 18, so the
    /// gap is 8 mm and the 4 mm tool fits.
    #[test]
    fn req_op_21_an_automatic_tab_that_grew_is_accepted_at_its_resolved_length() {
        let grown = auto_head_tab(2.0);
        let far = part(18.0, 70.0);
        assert!(short_warning(&grown, Some(&stock()), &far, 4.0).is_none());
        assert!(narrow_findings(&grown, Some(&stock()), Some(&far), &one_ball_tool()).is_empty());
    }

    /// CodeRabbit finding on pull request 460: with no part or no stock an
    /// automatic tab cannot be resolved, so its stored length says nothing
    /// and the findings skip it; a tab placed by hand is still compared.
    #[test]
    fn req_op_21_findings_wait_for_an_automatic_tab_to_be_resolvable() {
        let tools = one_ball_tool();
        let mut w = auto_head_tab(2.0);
        let manual = Tab {
            auto: None,
            x_start: Millimetres(80.0),
            length: Millimetres(3.0),
            shape: TabShape::Cylinder {
                diameter: Millimetres(6.0),
            },
            layout: TabLayout::OnAxis,
        };
        w.tabs.push(manual);
        let part = part(18.0, 70.0);
        // No part, then no stock: only the manual tab (the second, index 1) is found.
        for notes in [
            narrow_findings(&w, Some(&stock()), None, &tools),
            narrow_findings(&w, None, Some(&part), &tools),
        ] {
            assert_eq!(notes.len(), 1, "{notes:?}");
            assert_eq!(notes[0].tab, Some(1));
            assert!(notes[0].text.starts_with("Tab 2 is 3.000 mm"), "{notes:?}");
        }
        // With both, the automatic tab is resolved (8 mm gap) and fits, the
        // manual one is still short.
        let notes = narrow_findings(&w, Some(&stock()), Some(&part), &tools);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!(notes[0].tab, Some(1));
    }

    /// CodeRabbit finding on pull request 460: an automatic tab with no room
    /// (the held region reaches the part) keeps its stored length, which says
    /// nothing; it is only a warning of the zone check and is not compared with
    /// the tool, when generating or in the findings. A tab by hand still is.
    #[test]
    fn req_op_21_an_automatic_tab_with_no_room_is_not_compared_with_the_tool() {
        let mut w = auto_head_tab(2.0);
        // The grip runs to X 20 and the part starts at X 18: no head gap.
        w.start = Some(HeldRegion {
            length: Millimetres(20.0),
            diameter: None,
        });
        let part = part(18.0, 70.0);
        assert_eq!(
            w.auto_tabs_without_room(Some(&stock()), Some(&part)),
            vec![(0, TabEnd::Head)]
        );
        assert!(short_warning(&w, Some(&stock()), &part, 4.0).is_none());
        let tools = one_ball_tool();
        assert!(narrow_findings(&w, Some(&stock()), Some(&part), &tools).is_empty());
        // A short tab placed by hand, in the tail zone, is still warned of.
        w.tabs.push(Tab {
            auto: None,
            x_start: Millimetres(72.0),
            length: Millimetres(3.0),
            shape: TabShape::Cylinder {
                diameter: Millimetres(6.0),
            },
            layout: TabLayout::OnAxis,
        });
        let error = short_warning(&w, Some(&stock()), &part, 4.0).unwrap();
        assert!(
            error.contains("tab 2 (") && error.contains("is 3.000 mm long"),
            "{error}"
        );
        let notes = narrow_findings(&w, Some(&stock()), Some(&part), &tools);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert_eq!(notes[0].tab, Some(1));
    }

    /// The reverse: a thin tab that is long enough is accepted, for a
    /// cylinder and a frustum, on the axis and around it.
    #[test]
    fn req_op_21_a_thin_tab_at_least_as_long_as_the_tool_is_accepted() {
        let part = part(20.0, 78.0);
        let layouts = [
            TabLayout::OnAxis,
            TabLayout::AroundAxis {
                count: 2,
                start_angle: openchuck_types::units::Degrees(0.0),
                radial_offset: Millimetres(3.0),
            },
        ];
        for layout in layouts {
            for shape in [
                TabShape::Cylinder {
                    diameter: Millimetres(1.0),
                },
                TabShape::Frustum {
                    start_diameter: Millimetres(1.0),
                    end_diameter: Millimetres(2.0),
                },
            ] {
                let w = tab_of(4.0, shape, layout);
                // Length equal to the tool is long enough.
                assert!(short_warning(&w, Some(&stock()), &part, 4.0).is_none());
                assert!(short_warning(&w, Some(&stock()), &part, 4.5).is_some());
                assert!(narrow_tab_note(&w, 4.0, "a", "1 Rough", &[]).is_none());
                let note = narrow_tab_note(&w, 4.5, "T1 Flat", "1 Rough", &[]).unwrap();
                assert_eq!(
                    note.text,
                    "Tab 1 is 4.000 mm long along X, shorter than the tool T1 Flat \
                     (4.500 mm) of 1 Rough. Where the held end and the part both stand beside \
                     the tab, the tool may be unable to cut the gap to shape; where the part is \
                     narrower than the tab, only a collar of stock may be left."
                );
            }
        }
    }

    #[test]
    fn req_op_21_a_tab_across_the_part_is_refused() {
        let w = Workholding {
            tabs: vec![Tab {
                auto: None,
                x_start: Millimetres(40.0),
                length: Millimetres(5.0),
                shape: TabShape::Cylinder {
                    diameter: Millimetres(6.0),
                },
                layout: TabLayout::OnAxis,
            }],
            ..Workholding::default()
        };
        let error = check_for_tool(&w, Some(&stock()), &part(20.0, 78.0), WorkFrame::default())
            .unwrap_err();
        assert!(
            error.to_string().contains("head or the tail zone"),
            "{error}"
        );
    }

    /// An automatic tab with no room is a warning, not a refusal; a tab after
    /// it across the part is still refused (decision record 0202; OP-21).
    #[test]
    fn req_op_21_a_tab_across_the_part_after_an_automatic_tab_is_refused() {
        let cylinder = TabShape::Cylinder {
            diameter: Millimetres(6.0),
        };
        let w = Workholding {
            start: Some(HeldRegion {
                length: Millimetres(25.0),
                diameter: None,
            }),
            tabs: vec![
                Tab {
                    auto: Some(openchuck_types::workholding::TabEnd::Head),
                    x_start: Millimetres(10.0),
                    length: Millimetres(5.0),
                    shape: cylinder,
                    layout: TabLayout::OnAxis,
                },
                Tab {
                    auto: None,
                    x_start: Millimetres(40.0),
                    length: Millimetres(5.0),
                    shape: cylinder,
                    layout: TabLayout::OnAxis,
                },
            ],
            ..Workholding::default()
        };
        let after = part(20.0, 78.0);
        assert!(matches!(
            check_tab_zones(&w, Some(&stock()), Some(&after))[0],
            SetupWarningKind::AutoTabNoRoom { tab: 1, .. }
        ));
        let error = check_for_tool(&w, Some(&stock()), &after, WorkFrame::default()).unwrap_err();
        assert!(error.to_string().contains("tab 2"), "{error}");
        // The automatic tab itself is refused when the part has moved over
        // the position it keeps.
        let over = part(12.0, 78.0);
        let error = check_for_tool(&w, Some(&stock()), &over, WorkFrame::default()).unwrap_err();
        assert!(error.to_string().contains("tab 1"), "{error}");
    }

    /// The owner's blisk setup in numbers (issue #511): box stock X -8 to
    /// 56, 8 mm held at the start, an automatic head tab, the part from X 4.
    fn blisk_like() -> (Workholding, Stock, PartExtent) {
        let w = Workholding {
            start: Some(HeldRegion {
                length: Millimetres(8.0),
                diameter: None,
            }),
            tabs: vec![Tab {
                auto: Some(TabEnd::Head),
                x_start: Millimetres(0.0),
                length: Millimetres(4.0),
                shape: TabShape::Cylinder {
                    diameter: Millimetres(10.0),
                },
                layout: TabLayout::OnAxis,
            }],
            ..Workholding::default()
        };
        let stock = Stock::Cylinder {
            diameter: Millimetres(42.0),
            length: Millimetres(64.0),
            x_start: Millimetres(-8.0),
        };
        (w, stock, part(4.0, 54.0))
    }

    fn flat(leave: f64, reach: f64) -> ClearingTool {
        ClearingTool {
            cutting_radius: 1.5875,
            reach,
            leave,
            frame: WorkFrame::default(),
        }
    }

    /// Decision 0503 item 1 (issue #511): between the held region and the
    /// part there is 4 mm; less the 0.5 mm kept clear of the held region and
    /// the 0.5 mm stock to leave, 3 mm, less than the 3.175 mm tool, so the
    /// tool cannot cut down beside the tab and the operation says so.
    #[test]
    fn req_op_21_req_set_09_a_tool_with_no_room_beside_a_tab_is_reported() {
        let (w, stock, part) = blisk_like();
        let notes = uncleared_tab_notes(&w, &stock, &part, &flat(0.5, 1.5875));
        assert_eq!(notes.len(), 1, "{notes:?}");
        let text = &notes[0];
        for want in [
            "the tool cannot cut down beside tab 1",
            "X 0.000 to 4.000)",
            "3.000 mm",
            "it is 3.175 mm wide",
            "0.500 mm stock to leave",
            "smaller tool",
            "Check the program",
        ] {
            assert!(text.contains(want), "{want:?} not in {text}");
        }
    }

    /// Decision 0699, WF-2a: the places in the tab texts are written from the
    /// setup's work zero. The note's span, the zone refusal's span and the
    /// default tabs' skipped ends all move with it.
    #[test]
    fn req_ui_12_req_op_21_the_tab_texts_write_x_from_the_work_zero() {
        let (held, held_stock, held_part) = blisk_like();
        let tool = ClearingTool {
            frame: WorkFrame::new(10.0),
            ..flat(0.5, 1.5875)
        };
        let notes = uncleared_tab_notes(&held, &held_stock, &held_part, &tool);
        assert!(notes[0].contains("(X -10.000 to -6.000)"), "{notes:?}");
        let w = tab_of(
            5.0,
            TabShape::Cylinder {
                diameter: Millimetres(6.0),
            },
            TabLayout::OnAxis,
        );
        let mut stray = w;
        stray.tabs[0].x_start = Millimetres(40.0);
        let text = check_for_tool(
            &stray,
            Some(&stock()),
            &part(20.0, 78.0),
            WorkFrame::new(10.0),
        )
        .unwrap_err()
        .to_string();
        assert!(text.contains("tab 1 (X 30.000 to 35.000)"), "{text}");
    }

    /// With no stock to leave there is 3.5 mm, and the tool fits; with
    /// exactly the tool's width it fits too.
    #[test]
    fn req_op_21_req_set_09_a_tool_that_fits_beside_a_tab_is_not_reported() {
        let (w, stock, part) = blisk_like();
        assert!(uncleared_tab_notes(&w, &stock, &part, &flat(0.0, 1.5875)).is_empty());
        // 4 - 0.5 - leave = 3.175 exactly.
        let leave = 4.0 - HELD_CLEARANCE - 3.175;
        assert!(uncleared_tab_notes(&w, &stock, &part, &flat(leave, 1.5875)).is_empty());
    }

    /// A shank or profile wider than the cutting radius keeps the tool
    /// farther from the held region (decision 0161), so it takes room too.
    #[test]
    fn req_op_21_req_set_09_a_wider_shank_takes_room_beside_a_tab() {
        let (w, stock, part) = blisk_like();
        let notes = uncleared_tab_notes(&w, &stock, &part, &flat(0.0, 2.0875));
        assert_eq!(notes.len(), 1, "{notes:?}");
        // 4 - 0.5 - 0 - (2.0875 - 1.5875) = 3.
        assert!(notes[0].contains("has 3.000 mm of room"), "{notes:?}");
        assert!(
            notes[0].contains("stock to leave and the 0.500 mm its shank"),
            "{notes:?}"
        );
    }

    /// Two tabs in one zone (two short ones side by side) are named together
    /// in one note.
    #[test]
    fn req_op_21_req_set_09_tabs_sharing_a_zone_are_named_together() {
        let (mut w, stock, part) = blisk_like();
        let short = |x: f64| Tab {
            auto: None,
            x_start: Millimetres(x),
            length: Millimetres(2.0),
            shape: TabShape::Cylinder {
                diameter: Millimetres(10.0),
            },
            layout: TabLayout::OnAxis,
        };
        w.tabs = vec![short(0.0), short(2.0)];
        let notes = uncleared_tab_notes(&w, &stock, &part, &flat(0.5, 1.5875));
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("beside tabs 1 and 2:"), "{notes:?}");
    }

    /// The tail zone the same way, and no note where no held region bounds
    /// the zone (the tool can pass off the end of the stock) or where the
    /// zone has no tab.
    #[test]
    fn req_op_21_req_set_09_only_a_held_zone_with_a_tab_is_reported() {
        let stock = Stock::Cylinder {
            diameter: Millimetres(42.0),
            length: Millimetres(64.0),
            x_start: Millimetres(0.0),
        };
        let part = part(10.0, 54.0);
        let tail_tab = Tab {
            auto: None,
            x_start: Millimetres(54.0),
            length: Millimetres(4.0),
            shape: TabShape::Cylinder {
                diameter: Millimetres(10.0),
            },
            layout: TabLayout::OnAxis,
        };
        let held_end = Some(HeldRegion {
            length: Millimetres(6.0),
            diameter: None,
        });
        let tail = Workholding {
            end: held_end,
            tabs: vec![tail_tab],
            ..Workholding::default()
        };
        let notes = uncleared_tab_notes(&tail, &stock, &part, &flat(0.5, 1.5875));
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("(X 54.000 to 58.000)"), "{notes:?}");
        // No held region at the end: nothing keeps the tool back.
        let free = Workholding {
            tabs: vec![tail_tab],
            ..Workholding::default()
        };
        assert!(uncleared_tab_notes(&free, &stock, &part, &flat(0.5, 1.5875)).is_empty());
        // A held region but no tab in its zone: not this check's business.
        let bare = Workholding {
            end: held_end,
            ..Workholding::default()
        };
        assert!(uncleared_tab_notes(&bare, &stock, &part, &flat(0.5, 1.5875)).is_empty());
    }
}
