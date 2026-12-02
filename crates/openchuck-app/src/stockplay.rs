// SPDX-License-Identifier: AGPL-3.0-or-later
//! The stock at any point of the playback, from the simulator's checkpoints
//! (SIM-04, SIM-05; work breakdown slice 9 items 5 and 6; decision record
//! 0040).
//!
//! The pipeline's simulation keeps no checkpoints, because each is a copy of
//! the stock (decision 0025 item 7). Playback needs them, so it runs the
//! simulation again with checkpoints at the start, after each operation and
//! every so many moves ([`start_stock_playback`]), and then
//! [`StockPlayback::stock_at`] replays only from the nearest one to the point
//! asked for. Both run as jobs.
//!
//! [`start_stock_playback`]: crate::Application::start_stock_playback

use std::sync::{Arc, Mutex, PoisonError};

use openchuck_project::Project;
use openchuck_project::id::{ModelId, OperationId, SetupId};
use openchuck_sim::{
    Checkpoint, DeviationOptions, DexelStock, ReachClass, Simulator, stock_mesh, triangle_samples,
    triangle_worst,
};
use openchuck_types::job::{JobContext, Progress, ProgressSink};
use openchuck_types::mesh::TriangleMesh;
use openchuck_types::tool::RevolvedProfile;

use crate::pathview::{DeviationBands, deviation_bands_with};
use crate::playback::{Cursor, Timeline};
pub use crate::stock_surface::StockSurface;
use crate::stock_surface::SurfaceSamples;
use crate::{AppError, Application, JobHandle, Regeneration};

/// The memory playback's checkpoints may hold by default, in bytes: the
/// user's setting "Memory for playback checkpoints" changes it (decision
/// record 0322). A project whose setups could not keep the checkpoints they
/// must is refused with a hint to raise it or to coarsen the simulation cell.
pub const DEFAULT_PLAYBACK_MEMORY: usize = 1_536 * 1024 * 1024;

/// The memory the deviation points A and B may hold by default, in bytes:
/// the user's setting "Memory for deviation data" changes it (decision
/// 0747).
pub const DEFAULT_DEVIATION_MEMORY: usize = 1024 * 1024 * 1024;

/// The replay time between two checkpoints inside an operation (issue
/// #1183): one is kept once about this much simulation has passed since the
/// last, measured as the simulation runs, if the memory allows it. A jump
/// then replays about this long at most where the memory is enough.
pub(crate) const CHECKPOINT_REPLAY: std::time::Duration = std::time::Duration::from_millis(250);

struct SetupPlay {
    id: SetupId,
    /// Its checkpoints are the run's own (decision record 0333).
    from_run: bool,
    simulator: Simulator,
    /// The groups run on this setup's stock, in order, counted across all
    /// groups of the timeline.
    groups: Vec<usize>,
    model: Option<ModelId>,
    /// The sample index of this setup's final comparison, built the first
    /// time colours are made (issue #538), `None` inside when the run has no
    /// comparison for it.
    samples: std::sync::OnceLock<Option<SurfaceSamples>>,
    /// The coloured cut part at the end of this setup's program, made once
    /// and kept while the playback is (issue #454).
    finished: std::sync::OnceLock<Arc<StockSurface>>,
}

/// One of the two deviation points the user holds (decision 0747).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Mark {
    /// Point A.
    A,
    /// Point B.
    B,
}

impl Mark {
    /// Both points, A first.
    pub const BOTH: [Mark; 2] = [Mark::A, Mark::B];

    /// The point's letter.
    #[must_use]
    pub fn letter(self) -> char {
        match self {
            Mark::A => 'A',
            Mark::B => 'B',
        }
    }
}

/// What a held point keeps: where it is, the samples of its comparison, and
/// its cut part in the compact form (whole-triangle colours, no picker),
/// which is let go past the memory cap and made again when shown.
struct Held {
    cursor: Cursor,
    setup: SetupId,
    samples: Arc<SurfaceSamples>,
    compact: Option<Arc<StockSurface>>,
    /// The order points were held in, the older having the smaller number.
    order: u64,
}

impl Held {
    fn bytes(&self) -> usize {
        self.samples.memory_bytes() + self.compact.as_ref().map_or(0, |c| c.memory_bytes())
    }
}

/// The deviation points A and B and the cap on what they hold.
struct HeldPoints {
    a: Option<Held>,
    b: Option<Held>,
    next_order: u64,
    limit: usize,
}

impl HeldPoints {
    fn slot(&self, mark: Mark) -> &Option<Held> {
        match mark {
            Mark::A => &self.a,
            Mark::B => &self.b,
        }
    }

    fn slot_mut(&mut self, mark: Mark) -> &mut Option<Held> {
        match mark {
            Mark::A => &mut self.a,
            Mark::B => &mut self.b,
        }
    }

    fn bytes(&self) -> usize {
        self.a.iter().chain(self.b.iter()).map(Held::bytes).sum()
    }

    /// Holds `held` in the free place, else in the older point's (a third
    /// replaces the older). A job stopped by now holds nothing: the check is
    /// made here, before any place changes (decision 0747).
    fn hold(&mut self, held: Held, context: &JobContext<'_>) -> Result<Mark, AppError> {
        context.check_cancelled()?;
        let mark = Mark::BOTH
            .into_iter()
            .find(|m| self.slot(*m).is_none())
            .unwrap_or_else(|| {
                let order = |m: Mark| self.slot(m).as_ref().map(|h| h.order);
                if order(Mark::A) <= order(Mark::B) {
                    Mark::A
                } else {
                    Mark::B
                }
            });
        let order = self.next_order;
        self.next_order += 1;
        *self.slot_mut(mark) = Some(Held { order, ..held });
        self.enforce();
        Ok(mark)
    }

    /// Lets go of compact forms, the older point's first, until the points
    /// hold no more than the cap or only samples are left.
    fn enforce(&mut self) {
        let mut order: Vec<(u64, Mark)> = Mark::BOTH
            .into_iter()
            .filter_map(|m| self.slot(m).as_ref().map(|h| (h.order, m)))
            .collect();
        order.sort_by_key(|(order, _)| *order);
        for (_, mark) in order {
            if self.bytes() <= self.limit {
                return;
            }
            if let Some(held) = self.slot_mut(mark).as_mut() {
                held.compact = None;
            }
        }
    }
}

/// Keeps generated points from being held while it lives (see
/// [`StockPlayback::pause_point_commits`]).
#[doc(hidden)]
pub struct PointCommitPause<'a>(#[allow(dead_code)] std::sync::MutexGuard<'a, HeldPoints>);

impl std::fmt::Debug for PointCommitPause<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PointCommitPause")
    }
}

/// The simulation of every setup with its checkpoints, to give the stock at a
/// point of the playback.
pub struct StockPlayback {
    timeline: Arc<Timeline>,
    setups: Vec<SetupPlay>,
    /// The stock after the whole moves of the last cursor asked for, with
    /// the index of its setup: a checkpoint for the next request, so that
    /// playing forward replays only the moves since the last frame.
    kept: Mutex<Option<Arc<(usize, Checkpoint)>>>,
    /// How many sample indexes were built, for tests (issue #538).
    samples_built: std::sync::atomic::AtomicUsize,
    /// The deviation points A and B (decision 0747).
    points: Mutex<HeldPoints>,
}

impl std::fmt::Debug for StockPlayback {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StockPlayback")
            .field("setups", &self.setups.len())
            .finish_non_exhaustive()
    }
}

impl StockPlayback {
    /// The timeline this plays.
    pub fn timeline(&self) -> &Arc<Timeline> {
        &self.timeline
    }

    /// The stock at `cursor`, including the swept part of the current move.
    pub fn stock_at(
        &self,
        cursor: Cursor,
        context: &JobContext<'_>,
    ) -> Result<DexelStock, AppError> {
        let timeline = &self.timeline;
        let path = &timeline.run().toolpath;
        let (group, moves) = match timeline.locate(cursor.done) {
            Some(place) => place,
            None => {
                let last = path
                    .groups
                    .iter()
                    .rposition(|g| !g.segments.is_empty())
                    .unwrap_or(0);
                (last, path.groups.get(last).map_or(0, |g| g.segments.len()))
            }
        };
        let index = self
            .setups
            .iter()
            .position(|s| s.groups.contains(&group))
            .ok_or_else(|| AppError::Playback("no simulation covers this move".to_owned()))?;
        let setup = self
            .setups
            .get(index)
            .ok_or_else(|| AppError::Playback("no simulation covers this move".to_owned()))?;
        let local = setup
            .groups
            .iter()
            .position(|g| *g == group)
            .ok_or_else(|| AppError::Playback("no simulation covers this move".to_owned()))?;
        let infos = &timeline.run().groups;
        let groups: Vec<(&openchuck_types::ir::ToolpathGroup, &RevolvedProfile)> = setup
            .groups
            .iter()
            .filter_map(|g| Some((path.groups.get(*g)?, &infos.get(*g)?.tool)))
            .collect();
        // Replaying from any checkpoint gives the same stock (decision 0025
        // item 4), so the last request's stock is used when it is nearer.
        let kept = self
            .kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .filter(|k| k.0 == index);
        let stock = setup.simulator.stock_at_from(
            kept.as_deref().map(|k| &k.1),
            local,
            moves,
            &groups,
            context,
        )?;
        drop(kept);
        *self.kept.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new((
            index,
            Checkpoint {
                group: local,
                moves,
                stock: Arc::new(stock.pack()),
            },
        )));
        let Some(original) = path.groups.get(group) else {
            return Ok(stock);
        };
        let Some(segment) = original.segments.get(moves) else {
            return Ok(stock);
        };
        if cursor.fraction <= 0.0 {
            return Ok(stock);
        }
        let pose = timeline.sample(cursor)?;
        let start = moves
            .checked_sub(1)
            .and_then(|i| original.segments.get(i))
            .map_or(original.start, |s| s.end);
        let mut partial = *segment;
        partial.end = openchuck_types::ir::ToolPose {
            tip: pose.tip,
            axis: openchuck_types::geometry::UnitVec3::new(pose.axis)?,
            a: openchuck_types::units::Degrees(pose.a),
        };
        let fraction = cursor.fraction.clamp(0.0, 1.0);
        partial.duration.0 *= fraction;
        partial.contact_length.0 *= fraction;
        let partial = openchuck_types::ir::ToolpathGroup {
            rotary_reset_after: Vec::new(),
            tags: original.tags.clone(),
            start,
            segments: vec![partial],
        };
        let frame = timeline
            .work_frame(group)
            .ok_or_else(|| AppError::Playback("no frame covers this move".to_owned()))?;
        let mut simulator = Simulator::without_checkpoints(stock, &frame);
        let info = infos
            .get(group)
            .ok_or_else(|| AppError::Playback("no tool covers this move".to_owned()))?;
        simulator.run_group(&partial, &info.tool, context)?;
        Ok(simulator.into_stock())
    }

    /// The stock at `cursor` as a closed mesh for the viewport.
    pub fn mesh_at(
        &self,
        cursor: Cursor,
        context: &JobContext<'_>,
    ) -> Result<TriangleMesh, AppError> {
        Ok(stock_mesh(&self.stock_at(cursor, context)?))
    }

    /// The setups simulated, in the order their first operation runs.
    pub fn setups(&self) -> Vec<SetupId> {
        self.setups.iter().map(|s| s.id).collect()
    }

    /// The memory the checkpoints hold in all, in bytes.
    pub fn checkpoint_bytes(&self) -> usize {
        self.setups
            .iter()
            .map(|s| s.simulator.checkpoint_bytes())
            .sum()
    }

    /// True when every setup's checkpoints are those the run kept while it
    /// simulated ("Generate playback information with toolpath generation",
    /// decision record 0333), so nothing was simulated again.
    pub fn from_the_run(&self) -> bool {
        !self.setups.is_empty() && self.setups.iter().all(|s| s.from_run)
    }

    /// How many sample indexes have been built: none by preparing playback,
    /// one for each setup the first time its colours are made (issue #538).
    #[doc(hidden)]
    pub fn samples_built(&self) -> usize {
        self.samples_built
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Whether a sample index has been built, so the first colours of this
    /// playback are not waiting for it (decision 0740 item 3).
    pub fn index_built(&self) -> bool {
        self.samples_built() > 0
    }

    /// The sample index of the setup at `index`, built from the run's final
    /// comparison the first time it is asked for. `None` when the run has no
    /// comparison for that setup.
    fn samples(&self, index: usize) -> Option<&SurfaceSamples> {
        let setup = self.setups.get(index)?;
        setup
            .samples
            .get_or_init(|| {
                let run = self.timeline.run();
                let cell = run.project.simulation().cell.0;
                let built = run
                    .simulation
                    .as_ref()
                    .and_then(|r| r.setups.iter().find(|s| s.id == setup.id))
                    .and_then(|s| {
                        s.deviation.as_ref().map(|d| {
                            SurfaceSamples::with_reach(
                                &d.points,
                                s.reach.as_ref().map(|r| r.classes.as_slice()),
                                cell,
                            )
                        })
                    });
                if built.is_some() {
                    self.samples_built
                        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                built
            })
            .as_ref()
    }

    /// The last group of the setup at `index` that has moves: the one after
    /// which its stock is final, whatever empty operations follow it.
    fn last_group_with_moves(&self, index: usize) -> Option<usize> {
        let path = &self.timeline.run().toolpath;
        self.setups
            .get(index)?
            .groups
            .iter()
            .rev()
            .copied()
            .find(|g| path.groups.get(*g).is_some_and(|g| !g.segments.is_empty()))
    }

    /// The setup whose stock `cursor` shows, by its place in `setups`, and
    /// whether that stock is the setup's final one: every move of its last
    /// group done.
    fn setup_at(&self, cursor: Cursor) -> Result<(usize, bool), AppError> {
        let path = &self.timeline.run().toolpath;
        let (group, done_in_group) = match self.timeline.locate(cursor.done) {
            Some((group, moves)) => {
                let len = path.groups.get(group).map_or(0, |g| g.segments.len());
                let whole = moves + usize::from(cursor.fraction >= 1.0);
                (group, whole >= len)
            }
            None => (
                path.groups
                    .iter()
                    .rposition(|g| !g.segments.is_empty())
                    .unwrap_or(0),
                true,
            ),
        };
        let index = self
            .setups
            .iter()
            .position(|s| s.groups.contains(&group))
            .ok_or_else(|| AppError::Playback("no simulation covers this move".to_owned()))?;
        let last = self.last_group_with_moves(index) == Some(group);
        Ok((index, last && done_in_group))
    }

    /// Whether every setup with a comparison has its final coloured cut
    /// part ready, so turning colours on at the end shows them at once.
    pub fn colours_ready(&self) -> bool {
        let run = self.timeline.run();
        self.setups.iter().all(|setup| {
            setup.finished.get().is_some()
                || run
                    .simulation
                    .as_ref()
                    .and_then(|r| r.setups.iter().find(|s| s.id == setup.id))
                    .is_none_or(|s| s.deviation.is_none())
        })
    }

    /// The cursor at which the setup at `index` shows its final stock: the
    /// end of the program for the last setup, else the whole of its last
    /// move.
    fn final_cursor(&self, index: usize) -> Option<Cursor> {
        let path = &self.timeline.run().toolpath;
        let last = self.last_group_with_moves(index)?;
        let before: usize = path
            .groups
            .get(..last)?
            .iter()
            .map(|g| g.segments.len())
            .sum();
        let len = path.groups.get(last)?.segments.len();
        let end = before + len;
        Some(if end >= self.timeline.move_count() {
            Cursor {
                done: end,
                fraction: 0.0,
            }
        } else {
            Cursor {
                done: end.checked_sub(1)?,
                fraction: 1.0,
            }
        })
    }

    /// Makes and keeps the final coloured cut part of the setup at `index`,
    /// unless it is kept already or the run has no comparison for it.
    fn prepare_final(&self, index: usize, context: &JobContext<'_>) -> Result<(), AppError> {
        let Some(setup) = self.setups.get(index) else {
            return Ok(());
        };
        if setup.finished.get().is_some() {
            return Ok(());
        }
        let Some(cursor) = self.final_cursor(index) else {
            return Ok(());
        };
        let Some(samples) = self.samples(index) else {
            return Ok(());
        };
        context.check_cancelled()?;
        let mesh = self.mesh_at(cursor, context)?;
        let surface = StockSurface::new(mesh, setup.id, setup.model, Some(samples), true, context)?;
        let _ = setup.finished.set(Arc::new(surface));
        Ok(())
    }

    /// Whether the stock at `cursor` is the final cut part of its setup,
    /// the only one that carries deviation colours (issue #454).
    pub fn is_final(&self, cursor: Cursor) -> bool {
        self.setup_at(cursor).is_ok_and(|(_, finished)| finished)
    }

    fn points(&self) -> std::sync::MutexGuard<'_, HeldPoints> {
        self.points.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Holds the points' lock until the returned guard is dropped, so that a
    /// generation reaching its commit waits there: a test stops the job while
    /// it waits, with no dependence on scheduling (decision 0747).
    #[doc(hidden)]
    pub fn pause_point_commits(&self) -> PointCommitPause<'_> {
        PointCommitPause(self.points())
    }

    /// Where the point `mark` is, when it is held.
    pub fn held_cursor(&self, mark: Mark) -> Option<Cursor> {
        self.points().slot(mark).as_ref().map(|h| h.cursor)
    }

    /// The point held at exactly `cursor`, if any.
    pub fn mark_at(&self, cursor: Cursor) -> Option<Mark> {
        let points = self.points();
        Mark::BOTH
            .into_iter()
            .find(|m| points.slot(*m).as_ref().is_some_and(|h| h.cursor == cursor))
    }

    /// Lets go of the point `mark`, so it keeps nothing.
    pub fn release(&self, mark: Mark) {
        *self.points().slot_mut(mark) = None;
    }

    /// The memory the held points keep, in bytes.
    pub fn deviation_bytes(&self) -> usize {
        self.points().bytes()
    }

    /// Whether the point `mark` keeps its cut part in the compact form (it
    /// does not past the cap: only its samples are kept).
    pub fn compact_kept(&self, mark: Mark) -> bool {
        self.points()
            .slot(mark)
            .as_ref()
            .is_some_and(|h| h.compact.is_some())
    }

    /// Sets the cap on what the held points keep ("Memory for deviation
    /// data"), letting go of the compact forms the new cap does not fit.
    pub fn set_deviation_memory(&self, bytes: usize) {
        let mut points = self.points();
        points.limit = bytes;
        points.enforce();
    }

    /// Holds a generated point (see [`HeldPoints::hold`]). Returns the place
    /// taken.
    fn hold(&self, held: Held, context: &JobContext<'_>) -> Result<Mark, AppError> {
        self.points().hold(held, context)
    }

    /// How many checkpoints are kept in all.
    pub fn checkpoints(&self) -> usize {
        self.setups
            .iter()
            .map(|s| s.simulator.checkpoints().len())
            .sum()
    }
}

impl Application {
    /// Simulates `timeline`'s toolpath again with checkpoints, as a job, so
    /// that the stock at any move can be shown (SIM-04). The pipeline's own
    /// simulation keeps none (decision 0025 item 7). The checkpoints and the
    /// copies a replay holds never pass `memory` bytes (the user's setting;
    /// [`DEFAULT_PLAYBACK_MEMORY`] by default): they are kept about every
    /// [`CHECKPOINT_REPLAY`] of simulation, never closer than an even
    /// spacing that fills the memory (issue #1183), and one that would pass
    /// it is not kept (decision record 0322). Fails, naming the setting and the
    /// cell, when the copies at the start and after each operation would not
    /// fit.
    pub fn start_stock_playback(
        &self,
        timeline: Arc<Timeline>,
        memory: usize,
    ) -> JobHandle<StockPlayback> {
        self.jobs
            .submit("prepare playback", self.events_tx.clone(), move |context| {
                let run = Arc::clone(timeline.run());
                // The run's own project, not the current one: the stock, the
                // cell size and the machine must be those the run was made with.
                let project = Arc::clone(&run.project);
                let settings = project.simulation();
                let machine = project
                    .machine()
                    .ok_or_else(|| AppError::Playback("the project has no machine".to_owned()))?;
                // The groups of each setup, in order of first use.
                let mut plan: Vec<(SetupId, Vec<usize>)> = Vec::new();
                for (g, info) in run.groups.iter().enumerate() {
                    match plan.iter_mut().find(|(s, _)| *s == info.setup) {
                        Some((_, groups)) => groups.push(g),
                        None => plan.push((info.setup, vec![g])),
                    }
                }
                // Each setup's stock, and the copies that must be kept: the
                // start and after each operation, packed as checkpoints are,
                // and the replay's (the stock kept from the last request,
                // packed, and the one being replayed, unpacked).
                let mut stocks = Vec::new();
                let mut kept_bytes = 0usize;
                let (mut packed, mut working) = (0usize, 0usize);
                for (_, groups) in &plan {
                    let first = groups
                        .first()
                        .and_then(|g| run.groups.get(*g))
                        .ok_or_else(|| AppError::Playback("a group has no record".to_owned()))?;
                    let stock_definition = run.stocks.get(&first.setup).ok_or_else(|| {
                        AppError::Playback("the run recorded no stock for this setup".to_owned())
                    })?;
                    let stock = DexelStock::from_stock(
                        stock_definition,
                        Some(first.part_bounds),
                        settings.cell.0,
                    )?;
                    let bytes = stock.pack().memory_bytes();
                    packed = packed.max(bytes);
                    working = working.max(stock.memory_bytes());
                    kept_bytes = add_checkpoint_bytes(
                        kept_bytes,
                        groups.len() + 1,
                        bytes,
                        settings.cell.0,
                        memory,
                    )?;
                    stocks.push(stock);
                }
                let replay = packed.saturating_add(working);
                let kept_bytes =
                    add_checkpoint_bytes(kept_bytes, 1, replay, settings.cell.0, memory)?;
                let moves: usize = run.toolpath.groups.iter().map(|g| g.segments.len()).sum();
                // The copies inside share what is left after those kept.
                let every = checkpoint_spacing(memory.saturating_sub(kept_bytes), packed, 0, moves);
                // Progress is the moves simulated, of every group's.
                let total = moves as u64;
                let mut done = 0u64;
                context.report("prepare playback", 0, Some(total));
                let mut setups = Vec::new();
                // Every setup's simulator is kept, so the budget is shared:
                // each setup may use what the ones before it left.
                let mut held = replay;
                for ((id, groups), stock) in plan.into_iter().zip(stocks) {
                    // The run's own checkpoints, when it kept them while
                    // simulating every operation of this setup (decision
                    // record 0333): nothing is simulated again.
                    let reused = run
                        .simulation
                        .as_ref()
                        .and_then(|r| r.setups.iter().find(|s| s.id == id))
                        .filter(|s| s.operations.len() == groups.len())
                        .and_then(|s| {
                            Simulator::from_checkpoints(
                                machine,
                                s.checkpoints.clone(),
                                groups.len(),
                            )
                        });
                    let from_run = reused.is_some();
                    let mut simulator = match reused {
                        Some(simulator) => {
                            done += groups
                                .iter()
                                .filter_map(|g| run.toolpath.groups.get(*g))
                                .map(|g| g.segments.len() as u64)
                                .sum::<u64>();
                            context.report("prepare playback", done, Some(total));
                            simulator
                        }
                        None => Simulator::new(stock, machine, every)
                            .with_checkpoint_budget(memory.saturating_sub(held))
                            .with_checkpoint_replay(CHECKPOINT_REPLAY),
                    };
                    for g in groups.iter().filter(|_| !from_run) {
                        context.check_cancelled()?;
                        let (Some(path), Some(info)) =
                            (run.toolpath.groups.get(*g), run.groups.get(*g))
                        else {
                            continue;
                        };
                        let within = Within {
                            sink: context.progress,
                            before: done,
                            total,
                        };
                        simulator.run_group(
                            path,
                            &info.tool,
                            &JobContext::new(context.cancel, &within),
                        )?;
                        done += path.segments.len() as u64;
                        context.report("prepare playback", done, Some(total));
                    }
                    held = held.saturating_add(simulator.checkpoint_bytes());
                    setups.push(SetupPlay {
                        id,
                        from_run,
                        simulator,
                        groups,
                        model: project.setup(id).and_then(|s| s.part),
                        samples: std::sync::OnceLock::new(),
                        finished: std::sync::OnceLock::new(),
                    });
                }
                Ok(StockPlayback {
                    timeline,
                    setups,
                    kept: Mutex::new(None),
                    samples_built: std::sync::atomic::AtomicUsize::new(0),
                    points: Mutex::new(HeldPoints {
                        a: None,
                        b: None,
                        next_order: 0,
                        limit: DEFAULT_DEVIATION_MEMORY,
                    }),
                })
            })
    }

    /// Builds the stock at `cursor` as a mesh, as a job (replays from the
    /// nearest checkpoint).
    pub fn start_stock_at(
        &self,
        playback: &Arc<StockPlayback>,
        cursor: Cursor,
    ) -> JobHandle<TriangleMesh> {
        let playback = Arc::clone(playback);
        self.jobs
            .submit("stock at move", self.events_tx.clone(), move |context| {
                playback.mesh_at(cursor, context)
            })
    }

    /// The stock at `cursor` as a still frame, off the interface thread.
    /// With `colours`, the cut part at the end of a setup's program carries
    /// its final-result colours, drawn in pieces, and the surface has its
    /// picker; that cut part is made once and kept. Any other cut part is
    /// plain: its colours would be those of the end, not of this point (the
    /// owner's decision of 26 Nov 2026, issue #454). Without `colours` the
    /// surface is the mesh alone.
    pub fn start_stock_surface(
        &self,
        playback: &Arc<StockPlayback>,
        cursor: Cursor,
        colours: bool,
    ) -> JobHandle<Arc<StockSurface>> {
        self.stock_surface_job(playback, cursor, Some(colours))
    }

    /// The plain stock at `cursor`, for a frame shown while playback plays:
    /// no colours and no picker, so it is ready soonest and pointing at it
    /// finds nothing (decision record 0322; issue #454).
    pub fn start_playing_stock_surface(
        &self,
        playback: &Arc<StockPlayback>,
        cursor: Cursor,
    ) -> JobHandle<Arc<StockSurface>> {
        self.stock_surface_job(playback, cursor, None)
    }

    /// `still` is `None` for a playing frame, else whether colours are asked
    /// for.
    fn stock_surface_job(
        &self,
        playback: &Arc<StockPlayback>,
        cursor: Cursor,
        still: Option<bool>,
    ) -> JobHandle<Arc<StockSurface>> {
        let playback = Arc::clone(playback);
        self.jobs
            .submit("stock at move", self.events_tx.clone(), move |context| {
                let (index, finished) = playback.setup_at(cursor)?;
                let setup = playback.setups.get(index).ok_or_else(|| {
                    AppError::Playback("no simulation covers this move".to_owned())
                })?;
                if still == Some(true)
                    && finished
                    && let Some(kept) = setup.finished.get()
                {
                    return Ok(Arc::clone(kept));
                }
                let mesh = playback.mesh_at(cursor, context)?;
                let surface = match still {
                    None => StockSurface::plain(mesh, setup.id, setup.model, false),
                    Some(false) => StockSurface::plain(mesh, setup.id, setup.model, true),
                    Some(true) => {
                        let samples = if finished {
                            playback.samples(index)
                        } else {
                            None
                        };
                        StockSurface::new(mesh, setup.id, setup.model, samples, true, context)?
                    }
                };
                let surface = Arc::new(surface);
                if still == Some(true) && finished && surface.bands.is_some() {
                    return Ok(Arc::clone(setup.finished.get_or_init(|| surface)));
                }
                Ok(surface)
            })
    }

    /// Prepares the deviation data in the background: the sample index and
    /// the final coloured cut part of each setup, kept in `playback`, so
    /// they show at once when colours are turned on ("Prepare deviation data
    /// in the background", the owner's decision of 26 Nov 2026; issues #454
    /// and #538). It works on one thread, so it leaves the others free, and
    /// stops at its next check when cancelled.
    pub fn start_preparing_deviation(&self, playback: &Arc<StockPlayback>) -> JobHandle<()> {
        let playback = Arc::clone(playback);
        self.jobs.submit(
            "prepare deviation colours",
            self.events_tx.clone(),
            move |context| {
                let one = rayon::ThreadPoolBuilder::new()
                    .num_threads(1)
                    .build()
                    .map_err(|e| AppError::Playback(format!("no thread for the colours: {e}")))?;
                one.install(|| {
                    for index in 0..playback.setups.len() {
                        playback.prepare_final(index, context)?;
                    }
                    Ok(())
                })
            },
        )
    }

    /// "Generate current deviation data": measures the stock at `cursor`
    /// afresh against the finished part, and holds the result as point A or
    /// B of `playback` (the free one, else the older), as a job (the owner's
    /// decision of 26 Nov 2026, decision 0747). Gives the point taken. A
    /// generation stopped holds nothing.
    pub fn start_current_deviation(
        &self,
        playback: &Arc<StockPlayback>,
        cursor: Cursor,
    ) -> JobHandle<Mark> {
        let playback = Arc::clone(playback);
        let location = self.document.location.clone();
        self.jobs.submit(
            "generate deviation data",
            self.events_tx.clone(),
            move |context| {
                let (index, _) = playback.setup_at(cursor)?;
                let setup = playback.setups.get(index).ok_or_else(|| {
                    AppError::Playback("no simulation covers this move".to_owned())
                })?;
                let run = Arc::clone(playback.timeline.run());
                let setup_ref = run
                    .project
                    .setup(setup.id)
                    .ok_or_else(|| AppError::Playback("the setup has no part".to_owned()))?;
                let model = setup_ref
                    .part
                    .and_then(|id| run.project.models().iter().find(|m| m.id == id))
                    .ok_or_else(|| AppError::Playback("the setup has no part".to_owned()))?;
                let cell = run.project.simulation().cell.0;
                context.check_cancelled()?;
                let part = crate::model::setup_part(&location, model, setup_ref, context)?;
                // The file is read now: a part edited behind the application
                // is not the one the run was made with (decision 0492).
                if part.hash != model.hash {
                    return Err(AppError::PartChanged(model.label()));
                }
                let target = crate::workholding::setup_deviation_target(
                    setup_ref,
                    run.stocks.get(&setup_ref.id).map(AsRef::as_ref),
                    part.mesh,
                )?;
                let stock = playback.stock_at(cursor, context)?;
                context.check_cancelled()?;
                let options = DeviationOptions::for_cell(cell);
                let deviation = openchuck_sim::compare_classified(
                    &stock,
                    &target.mesh,
                    &options,
                    &|t, p, n| target.classify(t, p, n),
                    context,
                )?;
                let mesh = stock_mesh(&stock);
                drop(stock);
                context.check_cancelled()?;
                let samples = Arc::new(SurfaceSamples::with_reach(&deviation.points, None, cell));
                drop(deviation);
                // The compact form: whole-triangle colours, no picker.
                let compact =
                    StockSurface::new(mesh, setup.id, setup.model, Some(&samples), false, context)?;
                context.check_cancelled()?;
                playback.hold(
                    Held {
                        cursor,
                        setup: setup.id,
                        samples,
                        compact: Some(Arc::new(compact)),
                        order: 0,
                    },
                    context,
                )
            },
        )
    }

    /// The cut part of the held point `mark`: its compact form (colours by
    /// whole triangles, no picker), or with `refine` the full form (faces in
    /// pieces, and the picker), made from the point's samples. A compact
    /// form let go past the cap is made again, and kept only if the cap
    /// allows (decision 0747).
    pub fn start_held_surface(
        &self,
        playback: &Arc<StockPlayback>,
        mark: Mark,
        refine: bool,
    ) -> JobHandle<Arc<StockSurface>> {
        let playback = Arc::clone(playback);
        self.jobs.submit(
            "stock at deviation point",
            self.events_tx.clone(),
            move |context| {
                let (cursor, setup_id, samples, kept) = {
                    let points = playback.points();
                    let held = points.slot(mark).as_ref().ok_or_else(|| {
                        AppError::Playback(format!("point {} is not held", mark.letter()))
                    })?;
                    (
                        held.cursor,
                        held.setup,
                        Arc::clone(&held.samples),
                        held.compact.clone(),
                    )
                };
                if !refine && let Some(kept) = kept {
                    return Ok(kept);
                }
                let setup = playback
                    .setups
                    .iter()
                    .find(|s| s.id == setup_id)
                    .ok_or_else(|| {
                        AppError::Playback("no simulation covers this move".to_owned())
                    })?;
                let mesh = playback.mesh_at(cursor, context)?;
                let surface = Arc::new(StockSurface::new(
                    mesh,
                    setup.id,
                    setup.model,
                    Some(&samples),
                    refine,
                    context,
                )?);
                if !refine {
                    let mut points = playback.points();
                    let limit = points.limit;
                    let others: usize = points.bytes();
                    if let Some(held) = points.slot_mut(mark).as_mut()
                        && held.cursor == cursor
                        && held.compact.is_none()
                        && others + surface.memory_bytes() <= limit
                    {
                        held.compact = Some(Arc::clone(&surface));
                    }
                }
                Ok(surface)
            },
        )
    }

    /// Sorts the triangles of the part of `setup` into bands by the deviation
    /// the simulation found, as a job (SIM-05). `run` must have been made
    /// with a simulation.
    pub fn start_deviation_bands(
        &self,
        run: Arc<Regeneration>,
        setup: SetupId,
    ) -> JobHandle<(ModelId, DeviationBands)> {
        let document = self.document.clone();
        let kept = Arc::clone(&self.part_colours);
        self.jobs.submit(
            "colour by deviation",
            self.events_tx.clone(),
            move |context| {
                let report = run.simulation.as_ref().ok_or_else(|| {
                    AppError::Playback("the toolpath was generated without a simulation".to_owned())
                })?;
                let result = report
                    .setups
                    .iter()
                    .find(|s| s.id == setup)
                    .ok_or_else(|| {
                        AppError::Playback("the simulation did not cover this setup".to_owned())
                    })?;
                let deviation = result.deviation.as_ref().ok_or_else(|| {
                    AppError::Playback("this setup has no part to compare with".to_owned())
                })?;
                // The part as the run was made with it (see `Regeneration::project`).
                let setup_ref = run
                    .project
                    .setup(setup)
                    .ok_or_else(|| AppError::Playback("the setup has no part".to_owned()))?;
                let model = setup_ref
                    .part
                    .and_then(|id| run.project.models().iter().find(|m| m.id == id))
                    .ok_or_else(|| AppError::Playback("the setup has no part".to_owned()))?;
                // The file is read now, not as the run read it: colours made
                // for another file's triangles would be wrong, so a file
                // edited behind the application is refused (decision 0492),
                // kept colours included.
                // A file that cannot be read is left to the reading below,
                // which says why.
                let path = model.path.resolve(&document.location);
                let read = openchuck_project::ContentHash::of_file(&path).ok();
                if read.is_some_and(|hash| hash != model.hash) {
                    return Err(AppError::PartChanged(model.label()));
                }
                // The colours of the comparison and the part they were made
                // from, when the run kept both (issue #699, OI-881).
                let key = PartColoursKey::new(
                    setup,
                    deviation,
                    model,
                    setup_ref,
                    report.settings.cell.0,
                )?;
                if read.is_some()
                    && let Some(colours) = kept.find(&key)
                {
                    return Ok(colours);
                }
                let part = crate::model::setup_part(&document.location, model, setup_ref, context)?;
                // The file is read now, not as the run read it: colours made
                // for another file's triangles would be wrong, so a file
                // edited behind the application is refused (decision 0492).
                if part.hash != model.hash {
                    return Err(AppError::PartChanged(model.label()));
                }
                let mesh = part.mesh;
                let model_triangles = mesh.triangles.len();
                // The deviation was measured against the part with the held
                // regions and tabs; the colours are of the part's triangles,
                // which come first.
                let target = crate::workholding::setup_deviation_target(
                    setup_ref,
                    run.stocks.get(&setup_ref.id).map(AsRef::as_ref),
                    mesh.clone(),
                )?
                .mesh;
                let options = DeviationOptions::for_cell(report.settings.cell.0);
                // Pockets too small to measure have no value: the worst of a
                // triangle is of its other samples, and one with none is
                // drawn as not measured (issue 849).
                let without_small;
                let measured = match result.reach.as_ref() {
                    Some(r) if r.classes.contains(&ReachClass::TooSmall) => {
                        let mut copy = openchuck_sim::Deviation::clone(deviation);
                        for (p, c) in copy.points.iter_mut().zip(&r.classes) {
                            if *c == ReachClass::TooSmall {
                                p.on = openchuck_sim::SampleOn::Inside;
                            }
                        }
                        without_small = copy;
                        &without_small
                    }
                    _ => &**deviation,
                };
                let mut worst = triangle_worst(measured, &target, options.spacing)?;
                worst.truncate(model_triangles);
                let values: Vec<_> = worst
                    .iter()
                    .map(|w| {
                        w.and_then(|i| deviation.points.get(i))
                            .map(|p| (p.value, p.at_least))
                    })
                    .collect();
                // Material left that no tool reaches is its own band (issue
                // 478).
                let unreachable: Vec<bool> = worst
                    .iter()
                    .map(|w| {
                        w.zip(result.reach.as_ref())
                            .and_then(|(i, r)| r.classes.get(i))
                            .is_some_and(|c| *c == ReachClass::Enclosed)
                    })
                    .collect();
                let cell = report.settings.cell.0;
                let bands = deviation_bands_with(&values, &unreachable, cell);
                // A triangle whose own samples fall in more than one band is
                // drawn in pieces, each by its nearest own sample (decision
                // 0514).
                let ranges = triangle_samples(deviation, &target, options.spacing)?;
                let classes = result.reach.as_ref().map(|r| r.classes.as_slice());
                let enclosed =
                    |i: usize| classes.and_then(|c| c.get(i)) == Some(&ReachClass::Enclosed);
                let too_small =
                    |i: usize| classes.and_then(|c| c.get(i)) == Some(&ReachClass::TooSmall);
                let band_of_sample = |i: usize| {
                    deviation.points.get(i).map(|p| {
                        let value = (!too_small(i)).then_some((p.value, p.at_least));
                        crate::pathview::band_of(value, enclosed(i), cell)
                    })
                };
                let counted = |t: usize| {
                    ranges
                        .get(t)
                        .into_iter()
                        .flat_map(|r| r.clone())
                        .filter(|i| {
                            deviation
                                .points
                                .get(*i)
                                .is_some_and(openchuck_sim::DeviationPoint::counts)
                        })
                };
                let pieces = crate::pieces::refine(
                    &mesh,
                    &|t| {
                        let mut bands = counted(t).filter_map(band_of_sample);
                        let first = bands.next();
                        bands.any(|b| Some(b) != first)
                    },
                    &|t, point, _| {
                        counted(t)
                            .filter_map(|i| deviation.points.get(i).map(|p| (i, p)))
                            .min_by(|(i, a), (j, b)| {
                                a.point
                                    .distance(point)
                                    .total_cmp(&b.point.distance(point))
                                    .then(i.cmp(j))
                            })
                            .map_or((None, false), |(i, p)| {
                                (
                                    (!too_small(i)).then_some((p.value, p.at_least)),
                                    enclosed(i),
                                )
                            })
                    },
                    // Exactly, from the parent's own samples within a cell of
                    // the piece: a band narrower than the test points (the
                    // rim of a bore at an end) is still found.
                    Some(&|t, piece| {
                        let mut near = counted(t)
                            .filter(|i| {
                                deviation.points.get(*i).is_some_and(|p| {
                                    crate::pieces::distance_to_triangle(p.point, piece) <= cell
                                })
                            })
                            .filter_map(band_of_sample);
                        let first = near.next();
                        near.any(|b| Some(b) != first)
                    }),
                    crate::pieces::Limits::for_cell(cell),
                    context,
                )?;
                let colours = (model.id, crate::pieces::with_pieces(bands, pieces));
                kept.keep(key, colours.clone());
                Ok(colours)
            },
        )
    }
}

/// What the part's deviation colours of a setup were worked out from: the
/// comparison, by identity, and the part as the run read it (issue #699,
/// OI-881). A run that takes the comparison kept with a cached stock
/// (decision record 0217) holds the same comparison, so its colours are the
/// same and are not worked out again.
struct PartColoursKey {
    setup: SetupId,
    /// Held weakly, so kept colours never keep an old comparison alive; a
    /// comparison that is gone can never match, as its allocation is not
    /// reused while this is held.
    comparison: std::sync::Weak<openchuck_sim::Deviation>,
    /// The model and the setup as the run had them, which fix the part's
    /// triangles and their held regions and tabs.
    part: Vec<u8>,
    cell: f64,
}

impl PartColoursKey {
    fn new(
        setup: SetupId,
        comparison: &Arc<openchuck_sim::Deviation>,
        model: &openchuck_project::ModelRef,
        setup_ref: &openchuck_project::Setup,
        cell: f64,
    ) -> Result<Self, AppError> {
        let part = serde_json::to_vec(&(model, setup_ref))
            .map_err(|e| AppError::Playback(format!("cannot key the part's colours: {e}")))?;
        Ok(Self {
            setup,
            comparison: Arc::downgrade(comparison),
            part,
            cell,
        })
    }

    fn matches(&self, other: &Self) -> bool {
        self.setup == other.setup
            && std::sync::Weak::ptr_eq(&self.comparison, &other.comparison)
            && self.comparison.strong_count() > 0
            && self.part == other.part
            && self.cell.to_bits() == other.cell.to_bits()
    }
}

/// The part's deviation colours last worked out for each setup
/// ([`Application::start_deviation_bands`]): one entry a setup, replaced by
/// the next colours worked out for it.
#[derive(Default)]
pub(crate) struct PartColours {
    kept: Mutex<Vec<(PartColoursKey, (ModelId, DeviationBands))>>,
    made: std::sync::atomic::AtomicUsize,
}

impl std::fmt::Debug for PartColours {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PartColours").finish_non_exhaustive()
    }
}

impl PartColours {
    /// The kept colours for `key`, if any. Entries whose comparison is gone
    /// (its setup removed, or every run that measured it let go) can never be
    /// given again, so they are let go here (issue #995).
    fn find(&self, key: &PartColoursKey) -> Option<(ModelId, DeviationBands)> {
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|(k, _)| k.comparison.strong_count() > 0);
        kept.iter()
            .find(|(k, _)| k.matches(key))
            .map(|(_, colours)| colours.clone())
    }

    fn keep(&self, key: PartColoursKey, colours: (ModelId, DeviationBands)) {
        self.made.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let mut kept = self.kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.retain(|(k, _)| k.setup != key.setup && k.comparison.strong_count() > 0);
        kept.push((key, colours));
    }

    /// How many entries are kept.
    pub(crate) fn kept(&self) -> usize {
        self.kept
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// How many times the colours were worked out, not taken from here.
    pub(crate) fn made(&self) -> usize {
        self.made.load(std::sync::atomic::Ordering::Relaxed)
    }
}

/// Whether the part of `setup` is no longer the one `run` was made with
/// (decision 0492). The deviation colours the simulation measured belong to
/// that part's triangles, so a part that changed must not carry them.
///
/// The part has changed when the setup is gone from either project, when
/// the setup names another part or places it differently on the machine
/// (its frame), or when the part's model differs in its content hash, its
/// unit or its placement steps. The setup's other settings (stock, material,
/// clearance, holding) change the toolpath, not the part: the run is then out
/// of date and keeps its colours (owner's answer to question 2, case 1).
/// Where the file is stored and the name it is shown by are labels. The model
/// file on disk is checked by [`Application::start_deviation_bands`], which
/// reads it.
#[must_use]
pub fn part_changed_since(project: &Project, run: &Regeneration, setup: SetupId) -> bool {
    let (Some(then), Some(now)) = (run.project.setup(setup), project.setup(setup)) else {
        return true;
    };
    if then.part != now.part || then.frame != now.frame {
        return true;
    }
    let Some(id) = then.part else {
        return true;
    };
    let (Some(then), Some(now)) = (
        run.project.models().iter().find(|m| m.id == id),
        project.models().iter().find(|m| m.id == id),
    ) else {
        return true;
    };
    then.hash != now.hash || then.units != now.units || then.transform != now.transform
}

/// The progress of one group of "prepare playback", reported as moves of
/// every group's: `before` moves were simulated before it, of `total`.
struct Within<'a> {
    sink: &'a dyn ProgressSink,
    before: u64,
    total: u64,
}

impl ProgressSink for Within<'_> {
    fn report(&self, progress: Progress) {
        self.sink.report(Progress {
            stage: "prepare playback".to_owned(),
            done: self.before.saturating_add(progress.done).min(self.total),
            total: Some(self.total),
        });
    }

    fn wants_timings(&self) -> bool {
        self.sink.wants_timings()
    }

    fn timing(&self, stage: &str, elapsed: std::time::Duration) {
        self.sink.timing(stage, elapsed);
    }
}

/// Adds `copies` copies of a stock of `stock_bytes` (the checkpoints a setup
/// must keep, or the replay's) to the `kept` bytes counted before, and
/// refuses when the total passes `memory`: all the setups' simulators stay
/// in memory together.
fn add_checkpoint_bytes(
    kept: usize,
    copies: usize,
    stock_bytes: usize,
    cell: f64,
    memory: usize,
) -> Result<usize, AppError> {
    let total = kept.saturating_add(copies.saturating_mul(stock_bytes));
    if total > memory {
        return Err(AppError::Playback(format!(
            "stock playback would keep at least {:.0} MB of copies of the stock across the \
             setups (a stock of {:.0} MB), over the {:.0} MB of \"Memory for playback \
             checkpoints\" in Settings; raise that, make the simulation cell coarser (now \
             {cell} mm) or play the toolpath without the stock",
            total as f64 / 1e6,
            stock_bytes as f64 / 1e6,
            memory as f64 / 1e6,
        )));
    }
    Ok(total)
}

/// The moves between two checkpoints inside the operations, so that copies
/// of a stock of `stock_bytes` fill `memory` less the `kept` copies that must
/// be held anyway, over `moves` moves in all: the closest they may be, as
/// they are also spaced by replay time ([`CHECKPOINT_REPLAY`]). `None` when
/// no copy fits.
fn checkpoint_spacing(
    memory: usize,
    stock_bytes: usize,
    kept: usize,
    moves: usize,
) -> Option<usize> {
    if stock_bytes == 0 {
        return Some(1);
    }
    let copies = memory.checked_sub(kept.saturating_mul(stock_bytes))? / stock_bytes;
    if copies == 0 {
        return None;
    }
    Some(moves.div_ceil(copies + 1).max(1))
}

/// The operation a group came from, for a legend; kept here so a front end
/// need not reach into the run.
pub fn group_operation(run: &Regeneration, group: usize) -> Option<OperationId> {
    run.groups.get(group).map(|g| g.operation)
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::*;

    const MIB: usize = 1024 * 1024;

    fn point(done: usize) -> Held {
        Held {
            cursor: Cursor {
                done,
                fraction: 0.0,
            },
            setup: SetupId::new(),
            samples: Arc::new(SurfaceSamples::new(&[], 0.1)),
            compact: None,
            order: 0,
        }
    }

    /// A generation stopped before it holds changes no place, even with both
    /// held: the check is under the points lock (decision 0747).
    #[test]
    fn req_nfr_04_a_stopped_generation_replaces_no_held_point() {
        use openchuck_types::job::{CancelToken, NoProgress};
        let mut points = HeldPoints {
            a: None,
            b: None,
            next_order: 0,
            limit: DEFAULT_DEVIATION_MEMORY,
        };
        let live = CancelToken::new();
        let context = JobContext::new(&live, &NoProgress);
        assert_eq!(points.hold(point(1), &context).unwrap(), Mark::A);
        assert_eq!(points.hold(point(2), &context).unwrap(), Mark::B);
        let stopped = CancelToken::new();
        stopped.cancel();
        let context = JobContext::new(&stopped, &NoProgress);
        assert!(points.hold(point(3), &context).unwrap_err().is_cancelled());
        let done = |m| points.slot(m).as_ref().map(|h| h.cursor.done);
        assert_eq!((done(Mark::A), done(Mark::B)), (Some(1), Some(2)));
        assert_eq!(points.next_order, 2);
    }

    #[test]
    fn req_nfr_04_the_checkpoint_limit_counts_every_setup_together() {
        let budget = 1_536 * MIB;
        let half = budget / 2 + 1;
        // Each setup alone is within the limit ...
        let first = add_checkpoint_bytes(0, 1, half, 0.1, budget).unwrap();
        assert_eq!(first, half);
        // ... but the second one takes the total over it, and the refusal
        // names the setting and the cell.
        let error = add_checkpoint_bytes(first, 1, half, 0.1, budget).unwrap_err();
        let text = error.to_string();
        assert!(text.contains("across the setups"), "{text}");
        assert!(text.contains("Memory for playback checkpoints"), "{text}");
        assert!(text.contains("0.1 mm"), "{text}");
        // A total exactly at the limit is allowed, and huge counts do not wrap.
        assert!(add_checkpoint_bytes(0, 1, budget, 0.1, budget).is_ok());
        assert!(add_checkpoint_bytes(0, usize::MAX, 2, 0.1, budget).is_err());
    }

    #[test]
    fn req_sim_04_req_nfr_07_checkpoints_are_spaced_to_fill_the_memory_budget() {
        // The owner's carving (CARVEPERF's measurement): 290,548 moves, a
        // stock of 7 MB, 3 copies a setup must keep and 2 for the replay.
        let (moves, stock, kept) = (290_548, 7_000_000, 5);
        let at = |mb: usize| checkpoint_spacing(mb * MIB, stock, kept, moves).unwrap();
        // About 225 copies in 1,536 MB, so about 1,300 moves apart; about 70
        // in 512 MB, about 4,000 apart; about 1,220 in 8 GB, about 240 apart
        // (no floor in moves: they are also spaced by replay time).
        assert!((1_200..=1_400).contains(&at(1_536)), "{}", at(1_536));
        assert!((3_700..=4_300).contains(&at(512)), "{}", at(512));
        assert!((220..=260).contains(&at(8_192)), "{}", at(8_192));
        // More memory never spaces them further apart.
        let mut last = usize::MAX;
        for mb in (256..=8_192).step_by(256) {
            assert!(at(mb) <= last, "{mb} MB");
            last = at(mb);
        }
        // The copies inside fit what is left after those that must be kept.
        let every = at(1_536);
        assert!((moves / every + kept) * stock <= 1_536 * MIB);
        // A short job may keep one every few moves; replay time spaces them.
        assert_eq!(
            checkpoint_spacing(1_536 * MIB, stock, kept, 2_000),
            Some(2_000_usize.div_ceil(226))
        );
        // No room for any inside: only those that must be kept.
        assert_eq!(checkpoint_spacing(kept * stock, stock, kept, moves), None);
        assert_eq!(checkpoint_spacing(0, stock, kept, moves), None);
        assert_eq!(checkpoint_spacing(1_536 * MIB, 0, kept, moves), Some(1));
    }
}
