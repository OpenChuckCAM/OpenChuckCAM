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
        enclosing_radius = enclosing_radius.max(radius(solid.bounds()));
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
