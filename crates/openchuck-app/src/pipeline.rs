// SPDX-License-Identifier: AGPL-3.0-or-later
//! The operation pipeline (architecture section 6). Each operation's
//! toolpath is generated in machining order (OP-01, slice 5); operations
//! after the first in a setup are generated against the stock the earlier
//! ones left, as the simulation carries it (SIM-06, slice 7); a simulation
//! report follows when asked for, and posting when a post is chosen (slice 6).

use std::path::Path;
use std::sync::Arc;

use openchuck_path::{Registry, StockModel};
use openchuck_project::Project;
use openchuck_types::ir::Toolpath;
use openchuck_types::job::JobContext;
use openchuck_types::stock::Stock;

use openchuck_project::id::OperationId;

use crate::AppError;
use crate::simulation::{SetupState, SimulationReport};

/// The progress stage of making the toolpaths, one step per operation.
pub const STAGE_GENERATE: &str = "regenerate";

/// The progress stage of the stock simulation's comparison with the part,
/// one step per setup, after the toolpaths (issue 214; decision record
/// 0168). The material removal itself runs with each operation, inside
/// [`STAGE_GENERATE`]. Both stages report one share of the whole run
/// (issue 201; [`RUN_PROGRESS_TOTAL`](crate::jobs::RUN_PROGRESS_TOTAL)).
pub const STAGE_SIMULATE: &str = "simulate the stock";

/// The part of the run its shares fill; the rest is the toolpath's check,
/// the model-file check and posting, after the last share, so the figure
/// reads the whole total only when the run is done (decision 0218).
const WORK_END: f64 = 0.99;

/// The part of an operation's share of the run its toolpath takes, when the
/// operation is also run through the stock simulation; the simulation takes
/// the rest. A rough estimate (issue 201): the figure moves with the work
/// inside each part, and never goes back.
const GENERATE_PART: f64 = 0.7;

/// The setup, stock and machine an operation's simulation needs.
pub(crate) fn setup_parts<'a>(
    project: &'a Project,
    operation: &openchuck_project::Operation,
) -> Result<
    (
        &'a openchuck_project::Setup,
        &'a openchuck_types::machine::MachineProfile,
    ),
    AppError,
> {
    let fail = |topic: &str, what: &str| AppError::refused(topic, &operation.name, what);
    let setup = project
        .setup(operation.setup)
        .ok_or_else(|| fail(crate::lead_in::topic::SETUP, "its setup is missing"))?;
    let machine = project.machine().ok_or_else(|| {
        fail(
            crate::lead_in::topic::MACHINE_PROFILE,
            "the project has no machine profile",
        )
    })?;
    Ok((setup, machine))
}
use crate::cache::PipelineCache;

/// What the application knows about one group of the toolpath that the
/// neutral IR does not carry (the IR's tags are names, which are not unique):
/// the operation and setup it came from and the tool as the simulation
/// sweeps it. One per group, in the same order as `Regeneration::toolpath`.
#[derive(Debug, Clone, PartialEq)]
pub struct GroupInfo {
    /// The operation that made the group.
    pub operation: OperationId,
    /// The setup it belongs to.
    pub setup: openchuck_project::id::SetupId,
    /// The tool's revolved profile.
    pub tool: openchuck_types::tool::RevolvedProfile,
    /// The bounds of the setup's placed part (bounding-box stock needs them
    /// when the stock is built again for playback).
    pub part_bounds: openchuck_types::geometry::Aabb,
    /// The operation's warnings: its path was made but does not meet a limit
    /// it sets (decision record 0175). They make the operation's state a
    /// warning and are listed in Messages and the results.
    pub warnings: Vec<openchuck_path::Notice>,
    /// The areas of the part the operation's strategy could not reach, with
    /// the surface points in each, largest first (OP-20; decision record
    /// 0515). They belong to this generation as its warnings do: a run that
    /// failed has none, and one that is out of date is not drawn from
    /// ([`crate::Application::operation_unreached`]).
    pub unreached: std::sync::Arc<[openchuck_path::Unreached]>,
    /// Facing inputs captured with this generation, shared with its cache.
    pub facing: Option<crate::facing::FacingVerification>,
    /// The rapid moves of the group the run's stock simulation found going
    /// deeper into the stock than one cell: a possible collision (decision
    /// records 0538 and 0661). Rapids no deeper are notes of the run. Empty
    /// when the run did not simulate the stock.
    pub rapid_cuts: Vec<openchuck_sim::RapidCut>,
    /// The setup's tabs that do not meet the part, as sentences (issue
    /// #963; decision 0733): a tab that holds nothing, which writing the
    /// files waits for the user to acknowledge. The same for every group of
    /// the setup.
    pub unheld_tabs: Vec<String>,
}

/// The result of regenerating a project.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Regeneration {
    /// Context-independent operation paths, before program links and A
    /// placement. File splitting must start here (decision 0241).
    pub canonical_toolpath: Toolpath,
    /// The toolpath of every operation, in machining order.
    pub toolpath: Toolpath,
    /// Where each group of `toolpath` came from, in the same order
    /// (playback and the display of toolpaths by operation, SIM-01, SIM-04).
    pub groups: Vec<GroupInfo>,
    /// Generated G-code files as (file name, contents), in output order.
    pub gcode: Vec<(String, String)>,
    /// Information about the toolpaths, each naming its operation, in order:
    /// the goal was met, with a compromise or a decision the user may want to
    /// know (decision 0536 section 1). Shown in the Results tab, and as
    /// `note:` on the command line. An operation's warnings are in its
    /// group (`groups[].warnings`), not here.
    pub notes: Vec<String>,
    /// The run's own warnings, not one operation's: material no tool can
    /// reach, a rapid that removes material, short blocks left in the
    /// program. Each may be a problem during machining (decision 0536
    /// section 1). Shown in the Results tab, and as `warning:` on the command
    /// line.
    pub warnings: Vec<String>,
    /// What the machine's feed limits did to each operation's feed, by
    /// operation, in machining order; only operations they slowed appear
    /// (issue 432). Read from the same notes as `notes`, which are unchanged
    /// (GC-07), and keyed by the operation's id, not its name (issue 418).
    pub feed_limits: Vec<(OperationId, crate::note_groups::FeedLimit)>,
    /// The load on each simulated operation's tool, measured against its
    /// limit (SIM-16), by operation, in machining order. An operation that was
    /// not simulated (the project skips the stock simulation, and no later
    /// operation of its setup needs its stock) has none.
    pub tool_loads: Vec<(OperationId, openchuck_sim::LoadSummary)>,
    /// What the G-code checks found for each file in `gcode` (GC-08, GC-11).
    pub reports: Vec<crate::posting::GcodeReport>,
    /// Controller short-block diagnostics from the selected post (GC-17).
    pub short_blocks: Vec<openchuck_post::ShortBlockReport>,
    /// Effective short-block configuration and per-field source, even when
    /// disabled or when no window is affected (GC-17).
    pub effective_short_blocks: Option<(
        openchuck_post::ShortBlockSettings,
        openchuck_post::ShortBlockSources,
    )>,
    /// The posted program's durations, including any intentional slowdown;
    /// the canonical strategy path and simulation retain their own timing.
    pub posted_toolpath: Option<Toolpath>,
    /// Programmed time by generated file, after short-block management.
    pub posted_file_seconds: std::collections::BTreeMap<String, f64>,
    /// Post and grouping that produced the posted files and times.
    pub posted_selection: Option<(
        crate::posting::PostSelection,
        crate::posting::OutputGrouping,
    )>,
    /// The material removal simulation, when one was asked for (slice 7).
    pub simulation: Option<crate::simulation::SimulationReport>,
    /// Operations whose toolpath was generated in this run.
    pub generated: Vec<OperationId>,
    /// Operations whose toolpath came from the cache because nothing it
    /// depends on, including the operations before it, changed.
    pub reused: Vec<OperationId>,
    /// Operations whose moves were run through their setup's stock
    /// simulation in this run. An operation's stock is simulated when a later
    /// operation of its setup is made on it (SIM-06) or a simulation is asked
    /// for, unless the cache holds the stock it leaves (decision record 0190).
    pub simulated: Vec<OperationId>,
    /// Setups whose final stock was compared with the part in this run. A
    /// setup whose final stock came from the cache keeps the comparison made
    /// with it and is not compared again (OI-627).
    pub compared: Vec<openchuck_project::id::SetupId>,
    /// The operation the run stopped after, when it was asked to generate up
    /// to and including one operation ("generate selected", specification
    /// section 16; decision record 0117, OI-351). The enabled operations after
    /// it are not in this run, and stay stale.
    pub stopped_after: Option<OperationId>,
    /// The project the run was made from. Stock playback and the deviation
    /// colours read the stock, the cell size and the part from here, so they
    /// match the run even if the project has been edited since.
    pub project: Arc<Project>,
    /// How many times a kept toolpath had been made again differently when
    /// the run was made (issue #999, decision 0711). A run from before a
    /// later replacement may hold a toolpath that was out of date, so it is
    /// not written, planned or previewed.
    pub replaced: u64,
    /// Each setup's stock as the libraries measured it in this run (SET-04;
    /// decision record 0748). An imported solid is read from its model file
    /// while the run is made, and kept here for the same reason the project
    /// is: so that playback, the deviation colours and the export checks
    /// measure what the run measured, whatever has changed since.
    pub stocks: std::collections::BTreeMap<openchuck_project::id::SetupId, Arc<Stock>>,
}

impl Regeneration {
    /// Each operation's warnings in this run, in machining order, each said
    /// once: in the one form of decision 0536 section 3 (`<Topic>
    /// (operation '<name>'[, tool '<tool>']): ...`) where the warning has a
    /// topic, as every warning of a path has, else after
    /// `Operation '<name>': ` (decision 0536 section 5). The operation is
    /// named as it is in `project`, or as it was in the run if it has since
    /// been removed.
    pub fn operation_warnings(&self, project: &Project) -> Vec<String> {
        let mut out = Vec::new();
        for group in &self.groups {
            let Some(operation) = project
                .operation(group.operation)
                .or_else(|| self.project.operation(group.operation))
            else {
                continue;
            };
            for warning in &group.warnings {
                out.push(crate::export::named(project, operation, warning));
            }
        }
        out
    }
}

/// How an operation's playback checkpoints are spaced while the pipeline
/// simulates it (decision record 0333): of `memory` bytes, `used` are held
/// by the checkpoints so far (`own` of them by this setup's), and each of
/// the `remaining` operations, this one included, must still keep the copy
/// after it, as must a replay its two; this operation's `moves` share the
/// rest equally with the operations after it. Gives the closest spacing in
/// moves the share allows (`None` for none inside; the checkpoints are also
/// spaced by replay time, issue #1183) and this setup's budget, so the
/// checkpoints of every setup together stay within `memory`.
fn checkpoint_share(
    memory: usize,
    used: usize,
    own: usize,
    stock_bytes: usize,
    remaining: usize,
    moves: usize,
) -> (Option<usize>, usize) {
    let stock_bytes = stock_bytes.max(1);
    let replay = stock_bytes.saturating_mul(2);
    let budget = own.saturating_add(memory.saturating_sub(used.saturating_add(replay)));
    let reserve = stock_bytes.saturating_mul(remaining.saturating_add(2));
    let share = memory.saturating_sub(used.saturating_add(reserve)) / remaining.max(1);
    let copies = share / stock_bytes;
    let every = (copies > 0).then(|| moves.div_ceil(copies + 1).max(1));
    (every, budget)
}

/// Regenerates every enabled operation of `project` (in the folder
/// `location`) in machining order. The first operation that cannot be
/// generated stops the run with its error: nothing is left out silently
/// (verification policy 8). A disabled operation is skipped as if it were
/// absent: no toolpath, no stock removal, no G-code (UI-06; decision record
/// 0029 item 10). `record` follows which operation is being made, for the
/// item states (decision record 0117).
#[allow(clippy::too_many_arguments)]
pub(crate) fn regenerate(
    location: &Path,
    project: &Project,
    registry: &Registry,
    post: Option<(
        &crate::posting::PostSelection,
        crate::posting::OutputGrouping,
    )>,
    simulate: bool,
    playback: Option<usize>,
    cache: &PipelineCache,
    record: &crate::overview::GenerationRecord,
    until: Option<OperationId>,
    force: bool,
    stocks: &crate::memo::ResolvedStocks,
    context: &JobContext<'_>,
) -> Result<Regeneration, AppError> {
    // Playback's checkpoints are kept only by a run that simulates every
    // operation it makes, within `playback` bytes (decision record 0333).
    record.begin_run();
    let playback = playback.filter(|_| simulate);
    context.check_cancelled()?;
    let mut operations: Vec<&openchuck_project::Operation> =
        project.operations().iter().filter(|o| o.enabled).collect();
    // Up to and including `until`: the operations before it are made (or
    // reused) because it cuts the stock they leave; the ones after are not.
    if let Some(last) = until {
        let operation = project
            .operation(last)
            .ok_or_else(|| AppError::UnknownOperation(last.to_string()))?;
        if !operation.enabled {
            return Err(AppError::refused(
                crate::lead_in::topic::OPERATION,
                &operation.name,
                "it is turned off, so it is not generated; turn it on first",
            ));
        }
        if let Some(end) = operations.iter().position(|o| o.id == last) {
            operations.truncate(end + 1);
        }
    }
    // The run's progress is one share of all its work (issue 201): one equal
    // share for each operation, then one for each setup compared with the
    // part. Each share is moved by the work done in it.
    let mut compared: Vec<openchuck_project::id::SetupId> = Vec::new();
    if simulate {
        for o in &operations {
            if !compared.contains(&o.setup) {
                compared.push(o.setup);
            }
        }
    }
    #[allow(clippy::cast_precision_loss)]
    let shares = (operations.len() + compared.len()).max(1) as f64;
    let progress = crate::jobs::RunProgress::new(context);
    progress.reach(STAGE_GENERATE, 0.0);
    #[allow(clippy::cast_precision_loss)]
    let share = |stage, at: usize, from: f64, to: f64| {
        let at = at as f64;
        progress.share(
            stage,
            (at + from) / shares * WORK_END,
            (at + to) / shares * WORK_END,
        )
    };
    let settings = project.simulation();
    let mut regeneration = Regeneration {
        project: Arc::new(project.clone()),
        stopped_after: until,
        replaced: cache.replaced(),
        ..Regeneration::default()
    };
    // Each setup's simulation so far. It is shared with the cache, which keeps
    // it as the stock an operation leaves, and copied only when the run
    // simulates on from a state the cache holds (decision record 0190).
    let mut setups: Vec<Arc<SetupState>> = Vec::new();
    // Disabled operations keep their cached results, so enabling one again
    // can reuse them; only removed operations are dropped.
    let ids: Vec<OperationId> = project.operations().iter().map(|o| o.id).collect();
    cache.retain_only(&ids);
    // With caching off, none of the hashing and keying is done.
    let caching = cache.versions() != 0;
    let generation = cache.generation();
    // The count of kept toolpaths made again differently, with this run's
    // own, for the key of its posted files (decision 0711).
    let mut replaced = cache.replaced();
    // The results this run has put, which a replacement keeps.
    let mut made_here: Vec<(OperationId, crate::cache::Key)> = Vec::new();
    let files = if caching {
        crate::cache::ModelFiles::read(location, project)
    } else {
        crate::cache::ModelFiles::default()
    };
    // Each setup's stock as the application read it (SET-04; decision
    // record 0748), shared with the run. One that could not be read is left
    // out, and the first operation that needs it says why.
    regeneration.stocks = stocks
        .0
        .iter()
        .filter_map(|(id, stock)| Some((*id, Arc::clone(stock.as_ref().ok()?))))
        .collect();
    let mut previous = None;
    // Each operation of the run by the key of its result, for reusing the
    // posted files (issue #698); `None` once one has no key.
    let mut keys: Option<Vec<(OperationId, crate::cache::Key)>> = caching.then(Vec::new);
    // The toolpath each of them stood for in this run, by identity (issue
    // #999): files posted from them are kept for these toolpaths only.
    let mut paths: Vec<crate::cache::PathId> = Vec::new();
    for (i, operation) in operations.iter().enumerate() {
        context.check_cancelled()?;
        // A failure from here to the next operation is this operation's.
        record.working_on(Some(operation.id));
        // Whether the stock this operation leaves is needed: a later
        // operation of its setup is made on it (SIM-06), or the run
        // simulates.
        let followed = operations
            .get(i + 1..)
            .unwrap_or_default()
            .iter()
            .any(|o| o.setup == operation.setup);
        let stocked = simulate || followed;
        let made_part = if stocked { GENERATE_PART } else { 1.0 };
        // The key chains from the operations before, which fixes the stock
        // they leave (SIM-06), so a hit is valid on carried stock too.
        let key = if caching {
            Some(crate::cache::operation_key(
                project, operation, previous, &files,
            )?)
        } else {
            None
        };
        keys = keys.and_then(|mut all| {
            all.push((operation.id, key?));
            Some(all)
        });
        let kept = key.and_then(|k| cache.get(operation.id, k));
        // "Regenerate all" makes every operation again and keeps what the
        // cache held only to compare (issue #559).
        let (hit, kept) = if force { (None, kept) } else { (kept, None) };
        let cached_path = hit.is_some();
        let (path, cached_stock) = if let Some(hit) = hit {
            regeneration.reused.push(operation.id);
            // A stock left by a run that kept no playback checkpoints (one
            // that did not simulate every operation) is simulated again
            // when this run keeps them (decision record 0333).
            let stock = hit
                .stock
                .filter(|s| playback.is_none() || s.keeps_checkpoints());
            (hit.path, stock)
        } else {
            let own = share(STAGE_GENERATE, i, 0.0, made_part);
            let within = context.with_progress(&own);
            // Only an operation that is made, or simulated, shows as running.
            record.doing(crate::overview::PipelineActivity::Generating);
            let carried = setups
                .iter()
                .find(|s| s.id == operation.setup)
                .map(|s| s.stock() as &dyn StockModel);
            let mut made = Arc::new(crate::operation::generate_operation_in_run(
                location,
                project,
                operation.id,
                registry,
                carried,
                regeneration.stocks.get(&operation.setup).map(AsRef::as_ref),
                &within,
            )?);
            if let Some((kept, key)) = kept.as_ref().zip(key)
                && *kept.path != *made
            {
                regeneration
                    .warnings
                    .push(not_noticed(&operation.name, key, &kept.path, &made));
            }
            // The files posted from the old toolpath are kept under a key
            // that is still equal: drop them, with or without a post chosen
            // now, so no later run takes them. A forced run with nothing
            // kept to compare (a result dropped for newer ones, or caching
            // off) cannot say the toolpath is the same, so it counts too:
            // the export dialog then posts again.
            if force && kept.as_ref().is_none_or(|kept| *kept.path != *made) {
                cache.replaced_differently(&made_here);
                replaced += 1;
            }
            if let Some(key) = key
                && files.unchanged(location, project, operation)
            {
                // A put that replaced a result another run had put under
                // this key counts as a replacement of this run's too.
                let (held, now) =
                    cache.put(operation.id, key, made, generation, replaced, &made_here);
                made = held;
                if let Some(now) = now {
                    replaced = now;
                }
                made_here.push((operation.id, key));
            }
            regeneration.generated.push(operation.id);
            (made, None)
        };
        previous = key;
        paths.push(crate::cache::PathId(Arc::clone(&path)));
        let setup_stock = regeneration.stocks.get(&operation.setup).cloned();
        let linked = crate::connections::connect(
            project,
            setup_stock.as_deref(),
            regeneration.toolpath.groups.last(),
            &path.group,
            path.part_bounds,
            context,
        )?;
        if let Some(facing) = &path.facing {
            facing.validate(&linked.group, context)?;
        }
        for note in &path.notes {
            regeneration
                .notes
                .push(crate::operation::operation_note(project, operation, note));
        }
        // The summary reads the path's feed-limit notes by their topic.
        let feed_notes: Vec<&str> = path
            .notes
            .iter()
            .filter(|n| n.topic.as_deref() == Some(openchuck_path::topic::FEED_LIMIT))
            .map(|n| n.text.as_str())
            .collect();
        if let Some(limit) = crate::note_groups::feed_limit_of(&feed_notes) {
            regeneration.feed_limits.push((operation.id, limit));
        }
        let mut rapid_cuts = Vec::new();
        // The limit the tool load is measured against (SIM-16).
        let load_limit = crate::tool_load::limit(project, operation);
        let mut load = None;
        if stocked {
            let mut index = setups.iter().position(|s| s.id == operation.setup);
            if let Some(stock) = cached_stock {
                // The stock this operation leaves is cached under its key,
                // which fixes everything simulated before it in the setup.
                match index.and_then(|at| setups.get_mut(at)) {
                    Some(slot) => *slot = stock,
                    None => {
                        setups.push(stock);
                        index = Some(setups.len() - 1);
                    }
                }
            } else {
                if cached_path {
                    // The path is reused, but the stock it leaves must be
                    // worked out again; the status bar says so.
                    record.doing(crate::overview::PipelineActivity::Resimulating);
                }
                let at = match index {
                    Some(at) => at,
                    None => {
                        let (setup, machine) = setup_parts(project, operation)?;
                        let stock = setup_stock.as_ref().ok_or_else(|| {
                            AppError::refused(
                                crate::lead_in::topic::STOCK,
                                &operation.name,
                                "its setup has no stock",
                            )
                        })?;
                        setups.push(Arc::new(SetupState::new(
                            setup.id,
                            &setup.name,
                            stock,
                            path.part_bounds,
                            machine,
                            settings,
                            playback.is_some(),
                        )?));
                        setups.len() - 1
                    }
                };
                index = Some(at);
                // A reused path leaves the whole share to the simulation.
                let from = if cached_path { 0.0 } else { made_part };
                let own = share(STAGE_GENERATE, i, from, 1.0);
                let within = context.with_progress(&own);
                if let Some(memory) = playback {
                    let used: usize = setups.iter().map(|s| s.checkpoint_bytes()).sum();
                    if let Some(state) = setups.get_mut(at) {
                        let (every, budget) = checkpoint_share(
                            memory,
                            used,
                            state.checkpoint_bytes(),
                            state.copy_bytes(),
                            operations.len() - i,
                            linked.group.segments.len(),
                        );
                        Arc::make_mut(state).space_checkpoints(every, budget);
                    }
                }
                if let Some(state) = setups.get_mut(at) {
                    Arc::make_mut(state).run(
                        operation.id,
                        &operation.name,
                        &linked.group,
                        &path.tool,
                        load_limit.as_ref().map(|l| l.value),
                        &within,
                    )?;
                    regeneration.simulated.push(operation.id);
                    if let Some(key) = key {
                        cache.put_stock(operation.id, key, Arc::clone(state), generation, replaced);
                    }
                }
            }
            // A rapid no deeper than one cell is within what the simulation
            // resolves: a note, with its depth; deeper, a warning (decision
            // record 0661, option C).
            let (deeper, within): (Vec<_>, Vec<_>) = index
                .and_then(|at| setups.get(at))
                .map(|s| s.last_rapid_cuts())
                .unwrap_or_default()
                .iter()
                .cloned()
                .partition(openchuck_sim::RapidCut::deeper_than_cell);
            for cut in &deeper {
                regeneration
                    .warnings
                    .push(crate::export::rapid_cut_text(&operation.name, cut));
            }
            for cut in &within {
                regeneration
                    .notes
                    .push(crate::export::rapid_contact_text(&operation.name, cut));
            }
            rapid_cuts = deeper;
            load = index
                .and_then(|at| setups.get(at))
                .and_then(|s| s.last_load())
                .cloned();
        }
        regeneration
            .canonical_toolpath
            .groups
            .push(path.group.clone());
        // The bottom of the Z travel, on every move of the linked path, for
        // the operation's tool (decision record 0673): a travel limit, so a
        // warning with nothing to acknowledge (decision record 0538).
        let mut warnings = path.warnings.clone();
        // The load on the tool, as the simulation measured it (SIM-16): a
        // warning past the limit, and the operation's figures as information.
        if let (Some(summary), Some(limit)) = (&load, &load_limit) {
            let flute = operation
                .tool
                .and_then(|id| project.tools().iter().find(|t| t.id == id))
                .map_or(0.0, |t| t.tool.flute_length.0);
            if crate::tool_load::warns(&operation.strategy)
                && let Some(warning) = crate::tool_load::warning(
                    summary,
                    limit,
                    &linked.group,
                    flute,
                    project
                        .setup(operation.setup)
                        .map_or_else(openchuck_types::position::WorkFrame::default, |s| {
                            openchuck_types::position::WorkFrame::of_setup(&s.frame)
                        }),
                )
            {
                warnings.push(warning);
            }
            regeneration.notes.push(crate::operation::operation_note(
                project,
                operation,
                &crate::tool_load::information(summary, limit),
            ));
            regeneration
                .tool_loads
                .push((operation.id, summary.clone()));
        }
        if let Some((machine, snapshot)) = project.machine().zip(
            operation
                .tool
                .and_then(|id| project.tools().iter().find(|t| t.id == id)),
        ) && let Some(found) =
            crate::setup::spindle_depth(machine, &snapshot.tool, &linked.group)
        {
            warnings.push(
                openchuck_path::Notice::warning(crate::setup::spindle_depth_text(
                    snapshot.controller.number,
                    &found,
                ))
                .about(crate::lead_in::topic::TOOL_LENGTH),
            );
        }
        regeneration.toolpath.groups.push(linked.group);
        regeneration.groups.push(GroupInfo {
            operation: operation.id,
            setup: operation.setup,
            tool: path.tool.clone(),
            part_bounds: path.part_bounds,
            warnings,
            unreached: std::sync::Arc::clone(&path.unreached),
            facing: path.facing.clone(),
            rapid_cuts,
            unheld_tabs: path.unheld_tabs.clone(),
        });
        // Everything this operation needs of its own is done; the run is
        // not, so it shows finalising until the run is committed (0517).
        record.finished(project, operation.id);
        share(STAGE_GENERATE, i, 0.0, 1.0).finish();
    }
    record.working_on(None);
    // The load on the tool over the whole job (SIM-16), and what was not
    // measured because the project skips the stock simulation.
    if let Some(line) = crate::tool_load::job_line(
        regeneration
            .tool_loads
            .iter()
            .filter_map(|(id, s)| project.operation(*id).map(|o| (o.name.as_str(), s))),
    ) {
        regeneration.notes.push(line);
    }
    if project.skip_stock_simulation() {
        regeneration.notes.push(crate::tool_load::not_measured());
    }
    // The comparisons made in this run, to keep with their stocks once the
    // run is known to be sound.
    let mut comparisons = Vec::new();
    if simulate {
        let mut report = SimulationReport {
            settings,
            setups: Vec::new(),
        };
        for (k, state) in setups.into_iter().enumerate() {
            let own = share(STAGE_SIMULATE, operations.len() + k, 0.0, 1.0);
            #[allow(clippy::cast_precision_loss)]
            progress.reach(
                STAGE_SIMULATE,
                (operations.len() + k) as f64 / shares * WORK_END,
            );
            context.check_cancelled()?;
            let within = context.with_progress(&own);
            let setup = project.setup(state.id);
            let part = setup
                .and_then(|s| s.part)
                .and_then(|id| project.models().iter().find(|m| m.id == id));
            // The held regions and tabs are part of what the stock is
            // compared with (SET-09, OP-21). A final stock taken from the
            // cache keeps its comparison, so the part is read and compared
            // only for a stock this run left (OI-627).
            // The setup's tools, which decide whether its material left can
            // be classified (issue 478).
            let smallest_tool = crate::simulation::smallest_tool(
                state
                    .operation_ids()
                    .iter()
                    .filter_map(|id| project.operation(*id))
                    .filter_map(|o| o.tool)
                    .filter_map(|t| project.tools().iter().find(|s| s.id == t))
                    .map(|s| &s.tool),
            );
            let made_stocks = &regeneration.stocks;
            let (compared_now, compared) = state.compare(
                || match (part, setup) {
                    (Some(model), Some(setup)) => {
                        Ok(Some(crate::workholding::setup_deviation_target(
                            setup,
                            made_stocks.get(&setup.id).map(AsRef::as_ref),
                            crate::model::setup_mesh(location, model, setup, &within)?,
                        )?))
                    }
                    _ => Ok(None),
                },
                settings,
                smallest_tool,
                &within,
            )?;
            if compared {
                regeneration.compared.push(state.id);
                // Kept with the stock only after the part files are checked
                // below, so a comparison made from a file that changed during
                // the run is never kept under a key made from the old one.
                if let (true, Some(made)) = (caching, &compared_now) {
                    comparisons.push((Arc::clone(&state), made.clone()));
                }
            }
            let mut state = Arc::unwrap_or_clone(state);
            state.rename(project);
            let finished = state.finish(compared_now);
            // Material no tool can reach is a warning, once per setup
            // (SIM-05, NFR-12; issue 478).
            if let Some(summary) = finished.reach.as_ref().and_then(|r| r.enclosed.as_ref()) {
                regeneration.warnings.push(summary.warning(&finished.setup));
            }
            // Closed pockets too small to measure: a warning here only when
            // they are a share of the surface that matters; the note is in
            // Messages whatever their share (issue 849).
            if let Some(summary) = finished
                .reach
                .as_ref()
                .and_then(|r| r.too_small)
                .filter(|t| t.is_warning())
            {
                let zero = project
                    .setups()
                    .iter()
                    .find(|s| s.id == finished.id)
                    .map_or(0.0, |s| s.frame.work_offset.x.0);
                regeneration
                    .warnings
                    .push(summary.message(&finished.setup, zero));
            }
            report.setups.push(finished);
            own.finish();
        }
        regeneration.simulation = Some(report);
    }
    // Every operation was keyed and made from the part files as they were at
    // the start. A file that changed since would leave results from two
    // snapshots side by side, so the run is refused instead.
    if caching && !files.parts_unchanged(location, project) {
        return Err(AppError::Cache(
            "a model file changed while regenerating; regenerate again".to_owned(),
        ));
    }
    for (state, compared) in comparisons {
        state.keep_comparison(compared);
    }
    regeneration.toolpath.validate()?;
    // The count after this run's own replacements; one made by another run
    // since leaves this run's toolpaths in doubt.
    regeneration.replaced = replaced;
    if let Some((selection, grouping)) = post {
        context.check_cancelled()?;
        let definition = selection.load()?;
        // The files posted from exactly these inputs, if they are kept: the
        // same bytes (GC-07), without posting the whole program again.
        let key = keys.map(|operations| crate::cache::PostedKey {
            operations,
            paths,
            project: Arc::clone(&regeneration.project),
            post: definition.clone(),
            grouping,
            generation,
            replaced,
        });
        // "Regenerate all" posts again too: a toolpath it made differently
        // under the same key must not take the files posted from the old
        // one (issues #559 and #698).
        let posted = match key
            .as_ref()
            .filter(|_| !force)
            .and_then(|k| cache.posted(k))
        {
            Some(kept) => Arc::unwrap_or_clone(kept),
            None => {
                let posted = crate::posting::post_toolpath_with(
                    &regeneration,
                    definition,
                    grouping,
                    context,
                )?;
                cache.put_posted(key, Arc::new(posted.clone()));
                posted
            }
        };
        regeneration.gcode = posted.files;
        regeneration.reports = posted.reports;
        regeneration.notes.extend(posted.notes);
        regeneration.warnings.extend(posted.warnings);
        regeneration.short_blocks = posted.short_blocks;
        regeneration.effective_short_blocks = posted.settings;
        regeneration.posted_toolpath = Some(posted.toolpath);
        regeneration.posted_file_seconds = posted.file_seconds;
        regeneration.posted_selection = Some((selection.clone(), grouping));
    }
    progress.reach(
        if simulate {
            STAGE_SIMULATE
        } else {
            STAGE_GENERATE
        },
        1.0,
    );
    Ok(regeneration)
}

/// The warning of "Regenerate all" for an operation whose toolpath came out
/// differently from the one kept for the same inputs (issue #559, record
/// 0711): a change the cache key did not notice, which is a fault to
/// report. It names the operation and gives what a report needs (the build,
/// the start of the key, the move counts and the first move that differs),
/// and nothing else from the project.
fn not_noticed(
    name: &str,
    key: crate::cache::Key,
    kept: &crate::operation::OperationPath,
    made: &crate::operation::OperationPath,
) -> String {
    let (before, after) = (&kept.group.segments, &made.group.segments);
    let first = if kept.group.start == made.group.start {
        before
            .iter()
            .zip(after.iter())
            .position(|(a, b)| a != b)
            .unwrap_or_else(|| before.len().min(after.len()))
            + 1
    } else {
        0
    };
    let key = key.to_string();
    format!(
        "Regenerate all (operation '{name}'): its toolpath came out differently from the one \
         kept, although nothing it is made from had changed, so a change was not noticed. \
         The new toolpath is the one used now. Please report it, with this message: build {}, \
         key {}, {} kept, {} now, first difference at move {first}.",
        env!("CARGO_PKG_VERSION"),
        key.get(..19).unwrap_or(&key),
        openchuck_path::counted(before.len(), "move", "moves"),
        openchuck_path::counted(after.len(), "move", "moves"),
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::indexing_slicing)]

    use std::sync::Mutex;

    use openchuck_path::{CutPoint, ParameterSchema, Parameters, Pass, Strategy, StrategyInput};
    use openchuck_types::job::{CancelToken, Progress, ProgressSink};
    use openchuck_types::units::{Degrees, Millimetres};

    /// While simulating with the setting on (decision record 0333), each
    /// operation gets an equal share of what is left of the memory, and
    /// every setup together stays within it. The spacing is the closest the
    /// share allows, with no floor in moves: the checkpoints are also spaced
    /// by replay time (issue #1183). The numbers are the owner's carving
    /// (lanes CARVEPERF and SIMPERF).
    #[test]
    fn req_sim_04_req_nfr_07_each_operation_shares_the_checkpoint_memory() {
        const MIB: usize = 1024 * 1024;
        let (memory, stock) = (1_536 * MIB, 7_000_000);
        // The roughing, first of two: the start copy is held already.
        let (every, budget) = checkpoint_share(memory, stock, stock, stock, 2, 12_217);
        // Half of what is left after the four copies still to keep: 112
        // copies, so 113 gaps.
        assert_eq!(every, Some(12_217_usize.div_ceil(113)));
        assert_eq!(budget, stock + memory - 3 * stock);
        // Say it kept 12 inside (by replay time) and one after it; the
        // finishing gets the rest.
        let used = stock + 13 * stock;
        let (every, budget) = checkpoint_share(memory, used, used, stock, 1, 287_000);
        let every = every.unwrap();
        assert!((1_300..=1_450).contains(&every), "{every}");
        // Its copies, the one after it and the replay's two fit.
        assert!(used + (287_000 / every + 1 + 2) * stock <= memory);
        assert!(budget >= used);
        // A second setup shares the same memory: what the first holds counts.
        let (_, budget) = checkpoint_share(memory, memory / 2, 0, stock, 1, 1_000);
        assert!(budget <= memory / 2);
        // No room for any inside: none, and never a wrap-around.
        assert_eq!(
            checkpoint_share(3 * stock, stock, stock, stock, 1, 50_000).0,
            None
        );
        assert_eq!(checkpoint_share(0, usize::MAX, 0, stock, 0, 10).0, None);
        assert_eq!(checkpoint_share(memory, 0, 0, 0, 1, 2_000).0, Some(1));
    }

    use super::*;
    use crate::overview::{GenerationRecord, PipelineActivity};
    use crate::test_project::TestProject;
    use crate::{Application, Command};

    /// One ring of cuts at model X = 0 (a test strategy, OP-16).
    #[derive(Debug)]
    struct OneRing;

    impl Strategy for OneRing {
        fn name(&self) -> &str {
            "one_ring"
        }
        fn label(&self) -> &str {
            "One ring"
        }

        fn description(&self) -> &str {
            "A strategy for tests."
        }
        fn schema(&self) -> ParameterSchema {
            ParameterSchema::with_common(Vec::new())
        }
        fn passes(
            &self,
            input: &StrategyInput<'_>,
            _: &Parameters,
            context: &JobContext<'_>,
        ) -> openchuck_path::Result<Vec<Pass>> {
            // Its own stages with their own counts, as the strategies report
            // them (issue 248).
            context.report("one ring: dropping the tool", 0, Some(37));
            context.report("one ring: fitting the path", 0, Some(1));
            let points = (0..=36)
                .filter_map(|i| {
                    let a = Degrees(10.0 * f64::from(i));
                    let line = input
                        .rotary
                        .tool_line(Millimetres(0.0), a, Millimetres(0.0));
                    let c = input.surface.drop_tool(input.tool, &line)?;
                    Some(CutPoint {
                        tip: c.tip,
                        a,
                        contact: c.contact,
                    })
                })
                .collect();
            Ok(vec![Pass {
                turn_above: None,
                proven: false,
                helical_pass_start: false,
                low_link: false,
                points,
                stock: None,
                rapids: Vec::new(),
                plunge_fed: Vec::new(),
            }])
        }
    }

    /// Notes what the record says the run is doing each time the run
    /// reports progress while it makes the toolpaths.
    struct Spy {
        record: Arc<GenerationRecord>,
        seen: Mutex<Vec<(OperationId, PipelineActivity)>>,
    }

    #[test]
    fn req_op_15_req_gc_05_pipeline_keeps_continuous_a_across_operations_and_cache() {
        let mut p = TestProject::new("continuous-program-a");
        p.app.register_strategy(Arc::new(OneRing)).unwrap();
        p.add_operation("First ring", "one_ring");
        p.add_operation("Second ring", "one_ring");
        let first = p.app.regenerate().unwrap();
        let end = first.toolpath.groups[0].segments.last().unwrap().end;
        assert_eq!(end.a, Degrees(360.0));
        assert_eq!(first.toolpath.groups[1].start, end);
        assert_eq!(
            first.toolpath.groups[1].segments.last().unwrap().end.a,
            Degrees(720.0)
        );
        let again = p.app.regenerate().unwrap();
        assert_eq!(first.toolpath, again.toolpath);
        assert_eq!(again.reused.len(), 2);
    }

    impl ProgressSink for Spy {
        fn report(&self, progress: Progress) {
            if progress.stage == STAGE_GENERATE
                && let Some(activity) = self.record.activity()
            {
                self.seen.lock().unwrap().push(activity);
            }
        }
    }

    /// Runs the pipeline with a simulation, as the Simulate job does, and
    /// returns the run with what the record said during the simulation.
    fn simulate(app: &Application) -> (Regeneration, Vec<(OperationId, PipelineActivity)>) {
        let spy = Spy {
            record: Arc::clone(&app.record),
            seen: Mutex::new(Vec::new()),
        };
        let cancel = CancelToken::new();
        let context = JobContext::new(&cancel, &spy);
        let run = regenerate(
            app.location(),
            app.project(),
            &app.strategies,
            None,
            true,
            None,
            &app.cache,
            &app.record,
            None,
            false,
            &app.resolved_stocks(),
            &context,
        )
        .unwrap();
        (run, spy.seen.into_inner().unwrap())
    }

    /// Decision 0711: a simulation that read the cache before a run made a
    /// toolpath again differently cannot attach its stock to the new path
    /// kept under the same key.
    #[test]
    fn req_gc_07_a_stock_from_before_a_replaced_toolpath_is_not_kept() {
        let mut p = TestProject::new("stock-across-replaced");
        p.app.register_strategy(Arc::new(OneRing)).unwrap();
        p.add_operation("Ring", "one_ring");
        simulate(&p.app);
        let cache = &p.app.cache;
        let (id, key, path, stock) = cache.a_stock().unwrap();
        // The simulation's run read these before the replacement.
        let (generation, replaced) = (cache.generation(), cache.replaced());
        // A forced run replaces the toolpath and keeps its own under the key.
        cache.replaced_differently(&[]);
        cache.put(id, key, path, generation, cache.replaced(), &[]);
        assert_eq!(cache.stocks_kept(), 0);
        cache.put_stock(id, key, stock, generation, replaced);
        assert_eq!(
            cache.stocks_kept(),
            0,
            "the earlier run's stock is not kept"
        );
    }

    /// The posted files of a run that made `paths`, under the count as it is.
    fn posted_under(
        p: &TestProject,
        paths: &[(
            OperationId,
            crate::cache::Key,
            Arc<crate::operation::OperationPath>,
        )],
    ) -> (crate::cache::PostedKey, Arc<crate::posting::PostedFiles>) {
        let cache = &p.app.cache;
        let key = crate::cache::PostedKey {
            operations: paths.iter().map(|(id, key, _)| (*id, *key)).collect(),
            paths: paths
                .iter()
                .map(|(_, _, path)| crate::cache::PathId(Arc::clone(path)))
                .collect(),
            project: Arc::new(p.app.project().clone()),
            post: crate::PostSelection::parse("linuxcnc").load().unwrap(),
            grouping: crate::posting::OutputGrouping::default(),
            generation: cache.generation(),
            replaced: cache.replaced(),
        };
        let files = Arc::new(crate::posting::PostedFiles {
            files: vec![("01.ngc".into(), "G0 X0\n".into())],
            reports: Vec::new(),
            notes: Vec::new(),
            warnings: Vec::new(),
            short_blocks: Vec::new(),
            toolpath: openchuck_types::ir::Toolpath::default(),
            file_seconds: std::collections::BTreeMap::new(),
            settings: None,
        });
        (key, files)
    }

    /// The same toolpath with one more note: a toolpath made differently
    /// under the same key.
    fn made_differently(
        path: &crate::operation::OperationPath,
    ) -> Arc<crate::operation::OperationPath> {
        let mut other = path.clone();
        other
            .notes
            .push(openchuck_path::Notice::information("made differently"));
        Arc::new(other)
    }

    /// Issue #999 gaps 1 and 2 (decision 0711): a forced run puts a toolpath
    /// that differs from the one a posting run put under the same key in the
    /// window after the forced run counted its replacement. The put itself
    /// is a replacement: the operations made after the old one, and the
    /// files posted from it, are dropped, so a forced run cancelled after
    /// this put leaves no dependent entry beside the new toolpath.
    #[test]
    fn req_gc_07_req_ui_09_a_put_over_a_different_path_drops_what_was_made_on_the_old_one() {
        let mut p = TestProject::new("put-over-different");
        p.app.register_strategy(Arc::new(OneRing)).unwrap();
        let first = p.add_operation("Ring", "one_ring");
        p.add_operation("Ring again", "one_ring");
        p.app.regenerate().unwrap();
        let cache = &p.app.cache;
        let kept = cache.entries_kept();
        assert_eq!(kept.len(), 2);
        let (_, key, path) = kept.iter().find(|(id, ..)| *id == first).unwrap().clone();
        // The forced run counted its replacement; the posting run, started
        // after, kept its own toolpath and the files it posted from it.
        cache.replaced_differently(&[]);
        let (generation, replaced) = (cache.generation(), cache.replaced());
        cache.put(first, key, Arc::clone(&path), generation, replaced, &[]);
        let dependent = kept.iter().find(|(id, ..)| *id != first).unwrap();
        let dependent_path = Arc::clone(&dependent.2);
        cache.put(
            dependent.0,
            dependent.1,
            dependent_path,
            generation,
            replaced,
            &[],
        );
        let (posted_key, files) = posted_under(&p, &[(first, key, Arc::clone(&path))]);
        cache.put_posted(Some(posted_key.clone()), files);
        assert!(cache.has_posted());
        assert_eq!(cache.entries_kept().len(), 2);
        // The forced run's put replaces that toolpath under the same key.
        let after = cache.put(
            first,
            key,
            made_differently(&path),
            generation,
            replaced,
            &[],
        );
        assert_eq!(after.1, Some(replaced + 1), "counted as a replacement");
        assert_eq!(cache.replaced(), replaced + 1);
        assert!(!cache.has_posted(), "the files posted from the old one");
        let now = cache.entries_kept();
        assert_eq!(now.len(), 1, "no dependent beside the replaced entry");
        assert_eq!(now[0].0, first);
        // The same toolpath again is not a replacement.
        assert_eq!(
            cache
                .put(
                    first,
                    key,
                    Arc::clone(&now[0].2),
                    generation,
                    replaced + 1,
                    &[]
                )
                .1,
            None
        );
        assert_eq!(cache.replaced(), replaced + 1);
        // The run's own earlier results are kept.
        let own = (dependent.0, dependent.1);
        cache.put(
            own.0,
            own.1,
            Arc::clone(&dependent.2),
            generation,
            replaced + 1,
            &[],
        );
        cache.put(
            first,
            key,
            made_differently(&now[0].2),
            generation,
            replaced + 1,
            &[own],
        );
        assert_eq!(cache.entries_kept().len(), 2);
    }

    /// Issue #999 gap 2 (CodeRabbit, Major): posted files are kept for the
    /// toolpaths they were posted from, not for any toolpath that has the
    /// same key.
    #[test]
    fn req_gc_07_posted_files_are_bound_to_the_paths_they_were_made_from() {
        let mut p = TestProject::new("posted-bound-to-paths");
        p.app.register_strategy(Arc::new(OneRing)).unwrap();
        let ring = p.add_operation("Ring", "one_ring");
        p.app.regenerate().unwrap();
        let cache = &p.app.cache;
        let (_, key, path) = cache.entries_kept().remove(0);
        let (posted_key, files) = posted_under(&p, &[(ring, key, Arc::clone(&path))]);
        cache.put_posted(Some(posted_key.clone()), files);
        assert!(cache.posted(&posted_key).is_some());
        // The same key and an equal toolpath that is not the one posted from.
        let other = crate::cache::PostedKey {
            paths: vec![crate::cache::PathId(Arc::new((*path).clone()))],
            ..posted_key
        };
        assert!(cache.posted(&other).is_none());
    }

    /// Issue #999 gap 3 (decision 0711, NFR-12): a run kept from before a
    /// forced run made a toolpath differently is not written, previewed or
    /// planned, and a plan made before it is not written; a run made after
    /// is.
    #[test]
    fn req_gc_07_req_nfr_12_output_from_a_run_kept_across_a_replaced_toolpath_is_refused() {
        let mut p = TestProject::new("output-across-replaced");
        p.app.register_strategy(Arc::new(OneRing)).unwrap();
        p.add_operation("Ring", "one_ring");
        let out = p.dir.join("out");
        p.app
            .set_post(Some(crate::PostSelection::Builtin("makera-z1".into())));
        let run = Arc::new(p.app.regenerate().unwrap());
        assert!(!run.gcode.is_empty());
        let plan = p.app.prepare_output(&out, &run).unwrap();
        assert!(p.app.output_preview(&run).is_ok());
        p.app.note_toolpath_replaced_for_tests();
        assert!(matches!(
            p.app.output_preview(&run),
            Err(crate::AppError::OutOfDate)
        ));
        assert!(matches!(
            p.app.prepare_output(&out, &run),
            Err(crate::AppError::OutOfDate)
        ));
        let report = p.app.write_output(&plan, false);
        assert!(!report.is_complete(), "a plan from before is refused");
        assert!(!out.exists(), "nothing written");
        // A run made after the replacement is current.
        let now = Arc::new(p.app.regenerate().unwrap());
        assert!(p.app.output_preview(&now).is_ok());
        assert!(p.app.prepare_output(&out, &now).is_ok());
    }

    #[test]
    fn req_nfr_04_req_ui_09_a_replayed_simulation_says_so_and_one_stock_is_kept_per_operation() {
        // Decision record 0190, the owner's choice B: one stock is kept per
        // operation, the latest. Going back to an earlier state reuses the
        // paths, but their stock is worked out again, and the status bar
        // says so; a reused operation is never said to be generating.
        let mut p = TestProject::new("replay");
        p.app.register_strategy(Arc::new(OneRing)).unwrap();
        let ring = p.add_operation("Ring", "one_ring");
        let next = p.add_operation("Ring again", "one_ring");
        let ids = [ring, next];

        let (first, seen) = simulate(&p.app);
        assert_eq!(first.generated, ids);
        assert_eq!(first.simulated, ids);
        assert!(seen.contains(&(ring, PipelineActivity::Generating)));
        assert_eq!(p.app.cache.stocks_kept(), 2);

        // Nothing changed: no simulation runs, so nothing is said.
        let (again, seen) = simulate(&p.app);
        assert_eq!(again.reused, ids);
        assert!(again.simulated.is_empty());
        assert!(seen.is_empty(), "{seen:?}");

        p.app
            .execute(Command::SetParameter {
                operation: ring,
                name: openchuck_path::params::names::STOCK_TO_LEAVE.into(),
                value: Some(openchuck_project::ParameterValue::Number(0.3)),
            })
            .unwrap();
        let (edited, _) = simulate(&p.app);
        assert_eq!(edited.generated, ids);
        // Each operation keeps one stock, the latest, though it keeps three
        // paths.
        assert_eq!(p.app.cache.stocks_kept(), 2);

        p.app.undo().unwrap();
        let (back, seen) = simulate(&p.app);
        assert!(back.generated.is_empty());
        assert_eq!(back.reused, ids);
        assert_eq!(back.simulated, ids);
        assert!(
            seen.contains(&(ring, PipelineActivity::Resimulating)),
            "{seen:?}"
        );
        assert!(
            !seen.iter().any(|(_, a)| *a == PipelineActivity::Generating),
            "{seen:?}"
        );
        assert_eq!(p.app.cache.stocks_kept(), 2);
        assert_eq!(
            PipelineActivity::Resimulating.text("Ring"),
            "Re-running the simulation for 'Ring'"
        );
        // Between runs, nothing is being done.
        assert_eq!(p.app.pipeline_activity(), None);
    }

    /// Keeps every progress report.
    #[derive(Default)]
    struct Reports(Mutex<Vec<Progress>>);

    impl ProgressSink for Reports {
        fn report(&self, progress: Progress) {
            self.0.lock().unwrap().push(progress);
        }
    }

    /// Runs the pipeline of `p` with a simulation, reporting to `sink`.
    fn run_with(
        p: &TestProject,
        sink: &dyn ProgressSink,
        cancel: &CancelToken,
    ) -> Result<Regeneration, AppError> {
        let context = JobContext::new(cancel, sink);
        regenerate(
            p.app.location(),
            p.app.project(),
            &p.app.strategies,
            None,
            true,
            None,
            &p.app.cache,
            &p.app.record,
            None,
            false,
            &p.app.resolved_stocks(),
            &context,
        )
    }

    #[test]
    fn req_ui_09_the_progress_is_one_share_of_the_whole_run_that_never_goes_back() {
        // Issue 201: the progress ran per stage and started again at the
        // next one. The run reports one share of all its work, with one
        // total from the first report to the last, through the toolpaths
        // and the comparison with the part. Issue 248 and decision 0195:
        // the strategies' and the stock simulation's own counts move it
        // within an operation's share, so a long operation is seen working,
        // but never change its total or move it back.
        let mut p = TestProject::new("progress");
        p.app.register_strategy(Arc::new(OneRing)).unwrap();
        p.add_operation("Ring", "one_ring");
        p.add_operation("Ring again", "one_ring");
        let reports = Reports::default();
        run_with(&p, &reports, &CancelToken::new()).unwrap();
        let reports = reports.0.into_inner().unwrap();
        let first = reports.first().unwrap();
        assert_eq!(first.done, 0, "{reports:?}");
        let mut done = 0;
        let mut seen_simulate = false;
        for r in &reports {
            assert_eq!(
                r.total,
                Some(crate::jobs::RUN_PROGRESS_TOTAL),
                "{reports:?}"
            );
            assert!(r.done >= done, "went back: {reports:?}");
            seen_simulate |= r.stage == STAGE_SIMULATE;
            if seen_simulate {
                assert_eq!(r.stage, STAGE_SIMULATE, "{reports:?}");
            } else {
                assert_eq!(r.stage, STAGE_GENERATE, "{reports:?}");
            }
            done = r.done;
        }
        assert!(seen_simulate);
        assert_eq!(done, crate::jobs::RUN_PROGRESS_TOTAL);
        // Two operations and one setup's comparison: three equal shares. The
        // work inside them moves the figure between their ends.
        let mut values: Vec<u64> = reports.iter().map(|r| r.done).collect();
        values.dedup();
        assert!(values.len() > 4, "{values:?}");
        let third = crate::jobs::RUN_PROGRESS_TOTAL / 3;
        assert!(values.iter().any(|v| *v > 0 && *v < third), "{values:?}");
        let comparison = reports.iter().find(|r| r.stage == STAGE_SIMULATE).unwrap();
        assert!(comparison.done >= 2 * third, "{reports:?}");
    }

    /// Cancels the run when the figure first reads the whole total.
    struct CancelAtTheEnd(CancelToken);

    impl ProgressSink for CancelAtTheEnd {
        fn report(&self, progress: Progress) {
            if progress.done == crate::jobs::RUN_PROGRESS_TOTAL {
                self.0.cancel();
            }
        }
    }

    #[test]
    fn req_ui_09_the_figure_reaches_the_total_only_when_the_run_is_done() {
        // CodeRabbit on pull request 281: the last share ended at the total,
        // so the run read 100 % while the toolpath was still checked and
        // posted. Decision 0218: 100 % means done. A run cancelled the moment
        // it reads the total has nothing left to cancel.
        let mut p = TestProject::new("progress-end");
        p.app.register_strategy(Arc::new(OneRing)).unwrap();
        p.add_operation("Ring", "one_ring");
        let post = crate::posting::PostSelection::Builtin("linuxcnc".to_owned());
        for simulate in [false, true] {
            p.app.cache.retain_only(&[]);
            let cancel = CancelToken::new();
            let sink = CancelAtTheEnd(cancel.clone());
            let context = JobContext::new(&cancel, &sink);
            let result = regenerate(
                p.app.location(),
                p.app.project(),
                &p.app.strategies,
                Some((&post, crate::posting::OutputGrouping::default())),
                simulate,
                None,
                &p.app.cache,
                &p.app.record,
                None,
                false,
                &p.app.resolved_stocks(),
                &context,
            );
            let regeneration = result.unwrap_or_else(|e| panic!("simulate {simulate}: {e}"));
            assert!(!regeneration.gcode.is_empty(), "simulate {simulate}");
            assert!(
                cancel.is_cancelled(),
                "simulate {simulate}: never read 100 %"
            );
        }
    }

    /// Cancels the run at the first report of `stage`.
    struct CancelAt {
        stage: &'static str,
        cancel: CancelToken,
    }

    impl ProgressSink for CancelAt {
        fn report(&self, progress: Progress) {
            if progress.stage == self.stage {
                self.cancel.cancel();
            }
        }
    }

    #[test]
    fn req_ui_09_a_run_can_be_cancelled_in_each_stage() {
        // Issue 201, the owner's answer 3: cancel stays available at every
        // stage, and works there.
        let mut p = TestProject::new("cancel");
        p.app.register_strategy(Arc::new(OneRing)).unwrap();
        p.add_operation("Ring", "one_ring");
        for stage in [STAGE_GENERATE, STAGE_SIMULATE] {
            let cancel = CancelToken::new();
            let sink = CancelAt {
                stage,
                cancel: cancel.clone(),
            };
            p.app.cache.retain_only(&[]);
            let result = run_with(&p, &sink, &cancel);
            assert!(
                result.as_ref().is_err_and(AppError::is_cancelled),
                "{stage}: {result:?}"
            );
        }
    }
}
