// SPDX-License-Identifier: AGPL-3.0-or-later
//! Application inputs to shared operation-boundary assembly (decision 0241).

use openchuck_path::program::{ConnectedGroup, ConnectionOptions, connect_group};

use openchuck_project::Project;
use openchuck_types::geometry::Aabb;
use openchuck_types::ir::{Toolpath, ToolpathGroup};
use openchuck_types::job::JobContext;
use openchuck_types::setup::PartExtent;
use openchuck_types::units::Millimetres;

use crate::{AppError, GroupInfo};

fn radius(bounds: Aabb) -> f64 {
    bounds
        .min
        .y
        .abs()
        .max(bounds.max.y.abs())
        .hypot(bounds.min.z.abs().max(bounds.max.z.abs()))
}

/// How far `solid` reaches from the rotary axis, at least. A mesh, such as
/// the held length of an imported blank, is measured at its own vertices:
/// the corner of its box is further out than any of it when the blank's
/// corners point along Y and Z, and would ask for a clearance the blank does
/// not need (decision record 0766 item 5). Any other solid keeps its box.
fn solid_radius(solid: &openchuck_path::Solid) -> f64 {
    match solid.as_mesh() {
        Some(mesh) => mesh
            .vertices
            .iter()
            .map(|p| p.y.hypot(p.z))
            .fold(0.0, f64::max),
        None => radius(solid.bounds()),
    }
}

pub(crate) fn connect(
    project: &Project,
    blank: Option<&openchuck_types::stock::Stock>,
    previous: Option<&ToolpathGroup>,
    next: &ToolpathGroup,
    part_bounds: Aabb,
    context: &JobContext<'_>,
) -> Result<ConnectedGroup, AppError> {
    let operation = project
        .operations()
        .iter()
        .find(|o| o.id.to_string() == next.tags.operation)
        .ok_or_else(|| {
            AppError::Post(format!(
                "operation '{}' of the toolpath is missing",
                next.tags.operation
            ))
        })?;
    let (setup, machine) = crate::pipeline::setup_parts(project, operation)?;
    let stock =
        blank.ok_or_else(|| AppError::Post("the setup has no stock for the connection".into()))?;
    let part = PartExtent {
        bounds: part_bounds,
        radius: Millimetres(radius(part_bounds)),
    };
    let stock = openchuck_path::stock_model(stock, Some(part_bounds))?;
    let mut enclosing_radius = radius(part_bounds).max(
        stock
            .max_radius()
            .ok_or_else(|| AppError::Post("the stock's enclosing radius is unknown".into()))?,
    );
    // Keep target, stock and protected geometry separate. The connection's
    // conservative envelope includes all three, independent of the selected
    // cutting region or intended stock outside a facing extent.
    for solid in crate::workholding::solids(&setup.workholding, blank, &part)? {
        enclosing_radius = enclosing_radius.max(solid_radius(&solid));
    }
    let options = ConnectionOptions {
        machine,
        clearance: crate::setup::effective_clearance(machine, setup, blank, Some(&part_bounds))
            .clearance,
        enclosing_radius,
        required_start_a: None,
    };
    connect_group(
        previous.filter(|g| g.tags.setup == next.tags.setup),
        next,
        &options,
        context,
    )
    .map_err(|e| match e {
        openchuck_path::PathError::Cancelled => AppError::Path(e),
        other => crate::operation::named_path(operation, other),
    })
}

#[cfg(test)]
thread_local! {
    /// How many files this thread has assembled (tests).
    static ASSEMBLES: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// How many files [`assemble`] has assembled on this thread: lets a test show that planning
/// the files does not assemble them again.
#[cfg(test)]
pub(crate) fn assembles_on_this_thread() -> usize {
    ASSEMBLES.with(std::cell::Cell::get)
}

/// Each setup's stock as a run measured it ([`crate::Regeneration::stocks`]).
pub(crate) type Stocks = std::collections::BTreeMap<
    openchuck_project::id::SetupId,
    std::sync::Arc<openchuck_types::stock::Stock>,
>;

/// Assemble one file from canonical operation groups. Metadata comes from
/// the same regeneration, never a fresh model read or a different project,
/// and so does each setup's stock (`stocks`).
pub(crate) fn assemble(
    project: &Project,
    stocks: &Stocks,
    groups: Vec<ToolpathGroup>,
    info: &[GroupInfo],
    context: &JobContext<'_>,
) -> Result<Toolpath, AppError> {
    #[cfg(test)]
    ASSEMBLES.with(|n| n.set(n.get() + 1));
    let mut result = Toolpath::default();
    for group in groups {
        context.check_cancelled()?;
        let data = info
            .iter()
            .find(|i| i.operation.to_string() == group.tags.operation)
            .ok_or_else(|| {
                AppError::Post(format!(
                    "operation '{}' has no generation geometry",
                    group.tags.operation
                ))
            })?;
        let linked = connect(
            project,
            stocks.get(&data.setup).map(AsRef::as_ref),
            result.groups.last(),
            &group,
            data.part_bounds,
            context,
        )?;
        if let Some(facing) = &data.facing {
            facing.validate(&linked.group, context)?;
        }
        result.groups.push(linked.group);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]
    use super::*;
    use openchuck_types::job::{CancelToken, NoProgress};
    #[test]
    fn req_nfr_04_req_ui_09_connection_preserves_cancellation_kind() {
        let mut p = crate::test_project::TestProject::new("cancel-connection");
        p.add_operation("Finish", "helical_finishing");
        let run = p.app.regenerate().unwrap();
        let cancel = CancelToken::new();
        cancel.cancel();
        let context = JobContext::new(&cancel, &NoProgress);
        let error = connect(
            p.app.project(),
            run.stocks.get(&run.groups[0].setup).map(AsRef::as_ref),
            None,
            &run.canonical_toolpath.groups[0],
            run.groups[0].part_bounds,
            &context,
        )
        .unwrap_err();
        assert!(error.is_cancelled(), "{error}");
    }

    /// GC-05, NFR-04: planning the files of a run that was posted with the same post and grouping
    /// reads the posted times and assembles nothing; with another post the times come from posting
    /// it, which assembles each file once and the plan not again.
    #[test]
    fn req_gc_05_req_nfr_04_planning_files_does_not_assemble_them_again() {
        let mut p = crate::test_project::TestProject::new("plan-no-assemble");
        p.add_operation("Finish", "helical_finishing");
        let selection = crate::PostSelection::Builtin("makera-z1".into());
        let grouping = crate::OutputGrouping::Setup;
        let run = p
            .app
            .start_regenerate_with_post(selection.clone(), grouping)
            .wait()
            .unwrap();
        let before = assembles_on_this_thread();
        let same = p.app.planned_files(&run, &selection, grouping).unwrap();
        assert_eq!(assembles_on_this_thread(), before, "same post: no assembly");
        let other = crate::PostSelection::Builtin("linuxcnc".into());
        let planned = p.app.planned_files(&run, &other, grouping).unwrap();
        assert_eq!(
            assembles_on_this_thread(),
            before + planned.len(),
            "another post: one assembly per file, made by posting"
        );
        assert!(same.iter().all(|f| f.programmed_seconds > 0.0));
    }
}

#[cfg(test)]
mod enclosing_tests {
    use super::*;
    use openchuck_path::Solid;
    use openchuck_types::geometry::Point3;
    use openchuck_types::mesh::TriangleMesh;

    /// A square bar along X, 40 mm across its flats, with its corners
    /// pointing along Y and Z when `turned`.
    fn bar(turned: bool) -> TriangleMesh {
        let h = 20.0_f64;
        let ring: [(f64, f64); 4] = if turned {
            let r = h * std::f64::consts::SQRT_2;
            [(r, 0.0), (0.0, r), (-r, 0.0), (0.0, -r)]
        } else {
            [(h, -h), (h, h), (-h, h), (-h, -h)]
        };
        let mut vertices = Vec::new();
        for x in [0.0, 10.0] {
            for (y, z) in ring {
                vertices.push(Point3::new(x, y, z));
            }
        }
        let mut triangles = Vec::new();
        for i in 0..4_u32 {
            let j = (i + 1) % 4;
            triangles.push([i, j, j + 4]);
            triangles.push([i, j + 4, i + 4]);
        }
        triangles.extend([[0, 2, 1], [0, 3, 2], [4, 5, 6], [4, 6, 7]]);
        TriangleMesh {
            vertices,
            triangles,
        }
    }

    /// The held length of an imported blank reaches as far from the axis as
    /// its own corners, whichever way the blank is turned about the axis
    /// (SET-04, SET-06, SET-09; decision record 0766 item 5): a square bar
    /// with its corners along Y and Z is no bigger than the same bar with
    /// its flats there, though its box is. A solid that is not a mesh keeps
    /// the corner of its box.
    #[test]
    fn req_set_06_req_set_09_a_mesh_solid_is_enclosed_at_its_own_corners() {
        let corner = 20.0 * std::f64::consts::SQRT_2;
        for turned in [false, true] {
            let solid = Solid::from_mesh(&bar(turned)).unwrap();
            assert!(
                (solid_radius(&solid) - corner).abs() < 1e-9,
                "{turned}: {}",
                solid_radius(&solid)
            );
        }
        let turned = Solid::from_mesh(&bar(true)).unwrap();
        assert!(radius(turned.bounds()) > 39.9);
        let cuboid = Solid::cuboid(Solid::from_mesh(&bar(false)).unwrap().bounds()).unwrap();
        assert!((solid_radius(&cuboid) - corner).abs() < 1e-9);
    }
}
